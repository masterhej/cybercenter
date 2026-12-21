#!/usr/bin/env python3
"""Build the offline SWOT LakeSP Version D atlas using only the standard library."""
import argparse
import csv
from datetime import datetime
from hashlib import sha256
import io
import json
import math
from pathlib import Path
from statistics import median
from urllib.request import urlopen
import zlib

SITES = Path(__file__).resolve().parents[1] / "src/providers/fixtures/lake_heights/lakes.csv"
SHORE = "https://raw.githubusercontent.com/nvkelso/natural-earth-vector/v5.1.2/geojson/ne_10m_lakes.geojson"
COLLECTION = "SWOT_L2_HR_LakeSP_D"
START = "2023-07-01T00:00:00Z"
END = "2026-12-20T00:00:00Z"
FIELDS = ("lake_id,time_str,wse,wse_u,area_detct,area_total,quality_f,partial_f,ice_clim_f,"
          "ice_dyn_f,collection_shortname,crid,PLD_version,p_lon,p_lat,lake_name")
UNITS = ["m", "m", "km^2", "km^2", "degrees_east", "degrees_north"]


def url(lake_id):
    return (f"https://soto.podaac.earthdatacloud.nasa.gov/hydrocron/v1/timeseries?feature=PriorLake"
            f"&feature_id={lake_id}&start_time={START}&end_time={END}&output=csv"
            f"&fields={FIELDS}&collection_name={COLLECTION}")


def source(args, filename, address):
    path = args.raw / filename
    if args.download and not path.exists():
        with urlopen(address, timeout=90) as stream:
            content = stream.read()
        json.loads(content)
        path.write_bytes(content)
    return path.read_bytes()


def hydrocron(content, lake_id):
    response = json.loads(content)
    body = response["results"]["csv"]
    table = csv.DictReader(io.StringIO(body))
    rows = list(table)
    if len(rows) != response["hits"] or not rows:
        raise ValueError(f"Incomplete Hydrocron result for {lake_id}")
    for row in rows:
        units = [row[f"{field}_units"] for field in ("wse", "wse_u", "area_detct", "area_total", "p_lon", "p_lat")]
        if row["lake_id"] != lake_id or row["collection_shortname"] != COLLECTION or units != UNITS:
            raise ValueError(f"Unexpected units, collection or identifier for {lake_id}")
    # The wrapper includes a variable server runtime. Hash the CSV payload.
    return rows, sha256(body.encode()).hexdigest()


def eligible(row):
    if row["quality_f"] != "0" or row["ice_clim_f"] != "0" or row["ice_dyn_f"] not in ("0", "-999"):
        return False
    if row["partial_f"] not in ("0", "1") or row["time_str"] == "no_data":
        return False
    wse, uncertainty, detected = (float(row[k]) for k in ("wse", "wse_u", "area_detct"))
    return -500 <= wse <= 6000 and 0 <= uncertainty <= .25 and detected >= 1


def unique_times(rows):
    # Duplicate granules can repeat an instant. Keep one copy of identical
    # measurements, omit the instant entirely when the values disagree.
    by_time = {}
    fields = ("wse", "wse_u", "area_detct", "partial_f", "ice_dyn_f", "PLD_version")
    for row in filter(eligible, rows):
        t = row["time_str"]
        if not START <= t < END:
            raise ValueError(f"Unexpected observation time {t}")
        key = tuple(row[field] for field in fields)
        by_time.setdefault(t, {})[key] = row
    unique = [next(iter(group.values())) for _, group in sorted(by_time.items()) if len(group) == 1]
    return unique, sum(len(group) > 1 for group in by_time.values())


def select(rows):
    unique, conflicts = unique_times(rows)
    maximum = max(float(r["area_detct"]) for r in unique)
    samples = [r for r in unique if float(r["area_detct"]) * 3 >= maximum]
    years = {r["time_str"][:4] for r in samples}
    if len(samples) < 24 or years != {"2023", "2024", "2025", "2026"}:
        raise ValueError("Insufficient coverage")
    return samples, len(unique), conflicts


def contains(ring, x, y):
    return sum((b > y) != (d > y) and x < a + (y-b)*(c-a)/(d-b)
               for (a,b), (c,d) in zip(ring, ring[1:])) % 2


def coastline(feature, lon, lat):
    geo = feature["geometry"]
    rings = geo["coordinates"]
    if geo["type"] != "Polygon" or sum(contains(r, lon, lat) for r in rings) % 2 != 1:
        raise ValueError(f"PLD point outside {feature['properties']['name']}")
    xs, ys = zip(*rings[0])
    cx, cy = (max(xs)+min(xs))/2, (max(ys)+min(ys))/2
    cos_lat = math.cos(math.radians(cy))
    scale = 10000 / max((max(xs)-min(xs))*cos_lat, max(ys)-min(ys))
    for ring in rings:
        vertices = [(round((x-cx)*cos_lat*scale), round((cy-y)*scale)) for x,y in ring]
        yield " ".join(f"{x},{z}" for x,z in vertices)


def encode(samples, feature):
    # Use one prior database revision per series. Pass UTC and the NASA
    # measurements remain in the original precision, including rounded zeros.
    first = samples[0]
    coast = coastline(feature, float(first["p_lon"]), float(first["p_lat"]))
    lines = [first["lake_id"], *coast, ""]
    for r in samples:
        t = r["time_str"]
        days = (datetime.fromisoformat(t[:-1]) - datetime(2023, 1, 1)).total_seconds()
        lines.append(f"{t},{int(days)},{r['wse']},{r['wse_u']},{r['area_detct']},{r['partial_f']},{r['ice_dyn_f']}")
    return zlib.compress("\n".join(lines).encode(), 9)


def catalog_entry(site, samples):
    name = site["name"]
    region = site["region"]
    kind = "reservoir" if "Reservoir" in name else "lake"
    first = samples[0]
    start, end = first["time_str"][:7], samples[-1]["time_str"][:7]
    return (f'    Place::new("{site["id"]}", "{name}", "{region}", '
            f'"{len(samples)} heights / {start} to {end}", source!("{site["lake_id"]}"))'
            f'.coords({first["p_lat"]}, {first["p_lon"]}).aliases("{kind}"),\n')


def atlas(args, sites, lakes):
    table = []
    blocks = bytearray()
    offsets = [0]
    entries = []
    for site in sites:
        lake_id = site["lake_id"]
        content = source(args, f"nasa-{lake_id}.json", url(lake_id))
        rows, digest = hydrocron(content, lake_id)
        samples, unique, conflicts = select([row for row in rows if row["PLD_version"] == "202"])
        blocks.extend(encode(samples, lakes[site["ne_id"]]))
        offsets.append(len(blocks))
        entries.append(catalog_entry(site, samples))
        table.append((site["id"], url(lake_id), digest, len(rows), unique, conflicts, len(samples),
                      sum(int(r["partial_f"]) for r in samples), samples[0]["time_str"],
                      samples[-1]["time_str"], round(median(float(r["wse"]) for r in samples), 4)))
    return blocks, offsets, entries, table


def build(args):
    args.output.mkdir(parents=True, exist_ok=True)
    args.raw.mkdir(parents=True, exist_ok=True)
    shore = source(args, "ne_lakes.json", SHORE)
    lakes = {str(f["properties"]["ne_id"]): f for f in json.loads(shore)["features"]}
    with SITES.open(encoding="utf-8") as stream:
        sites = list(csv.DictReader(stream))
    blocks, offsets, entries, table = atlas(args, sites, lakes)
    (args.output / "passes.z").write_bytes(blocks)
    with (args.output / "catalog.in").open("w", encoding="utf-8", newline="\n") as file:
        file.write("// Generated by tools/make_lake_heights_fixture.py\n")
        prefix, suffix = url("IDENTIFIER").split("IDENTIFIER")
        file.write(f'macro_rules! source {{ ($lake:literal) => {{ concat!("{prefix}", $lake, "{suffix}") }} }}\n')
        file.write("pub(crate) const PLACES: &[Place] = &[\n")
        file.writelines(entries)
        file.write("];\n")
        file.write(f"pub(crate) const OFFSETS: &[usize] = &{offsets};\n")
    with (args.output / "sources.csv").open("w", encoding="utf-8", newline="") as file:
        writer = csv.writer(file, lineterminator="\n")
        writer.writerow(["id", "url", "sha256", "hits", "unique_eligible", "conflicts", "kept",
                         "partial", "start_utc", "end_utc", "median_m"])
        writer.writerow(["shore", SHORE, sha256(shore).hexdigest()] + [""] * 8)
        writer.writerows(table)
    print(f"{len(sites)} lakes, {sum(row[6] for row in table)} observations, {len(blocks)} bytes")


if __name__ == "__main__":
    cli = argparse.ArgumentParser(description=__doc__)
    cli.add_argument("raw", type=Path)
    cli.add_argument("output", type=Path)
    cli.add_argument("--download", action="store_true", help="Fetch missing source files")
    build(cli.parse_args())
