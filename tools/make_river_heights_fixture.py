#!/usr/bin/env python3
"""Freeze measured RiverSP-D passes and SWORD 17b centerlines for the SWOT viewer."""
import argparse
import csv
from datetime import datetime, timedelta
from hashlib import sha256
import io
import json
import math
from pathlib import Path
from statistics import median
import time
from urllib.request import urlopen
import zlib

SITES = Path(__file__).resolve().parents[1] / "src/providers/fixtures/lake_heights/rivers.csv"
START = "2023-07-01T00:00:00Z"
END = "2026-12-20T00:00:00Z"
COLLECTION = "SWOT_L2_HR_RiverSP_D"
VERSION = "17b"
FIELDS = ("reach_id,time_str,wse,wse_u,width,width_u,reach_q,reach_q_b,ice_clim_f,ice_dyn_f,partial_f,"
          "n_good_nod,obs_frac_n,p_n_nodes,p_length,p_width,p_lon,p_lat,river_name,collection_shortname,"
          "crid,sword_version,cycle_id,pass_id")
UNITS = {"wse": "m", "wse_u": "m", "width": "m", "width_u": "m", "p_length": "m",
         "obs_frac_n": "1", "p_lon": "degrees_east", "p_lat": "degrees_north"}
PASS_FIELDS = ("wse", "wse_u", "width", "partial_f", "ice_dyn_f", "width_u", "obs_frac_n",
               "cycle_id", "pass_id", "reach_q")


def url(reach, start=START, end=END, output="csv", fields=FIELDS):
    return ("https://soto.podaac.earthdatacloud.nasa.gov/hydrocron/v1/timeseries?feature=Reach"
            f"&feature_id={reach}&start_time={start}&end_time={end}&output={output}"
            f"&fields={fields}&collection_name={COLLECTION}")


def geometry_url(reach, timestamp):
    # Geometry repeats on every pass. One day is enough to retrieve the
    # reference centerline, independently of the measurement table.
    day = datetime.fromisoformat(timestamp[:10])
    return url(reach, f"{day.date()}T00:00:00Z", f"{(day + timedelta(days=1)).date()}T00:00:00Z",
               "geojson", "reach_id,time_str,sword_version,collection_shortname,geometry")


def response(args, name, address):
    path = args.raw / name
    if args.download and not path.exists():
        with urlopen(address, timeout=90) as stream:
            data = stream.read()
        if not json.loads(data).get("hits"):
            raise ValueError(f"No observations at {address}")
        path.write_bytes(data)
        time.sleep(0.4)
    return json.loads(path.read_bytes())


def eligible(row):
    # NASA's Version D notes, issue 390, explain the near-universal Q1.
    # Only allow the three pixel-derived suspect flags, retaining Q1 as such.
    quality, flags = int(row["reach_q"]), int(row["reach_q_b"])
    if not ((quality == 0 and flags == 0) or
            (quality == 1 and flags > 0 and flags & ~(2 | 4 | 8) == 0)):
        return False
    if row["ice_clim_f"] != "0" or row["ice_dyn_f"] not in ("-999", "0"):
        return False
    if row["time_str"] == "no_data" or row["partial_f"] != "0":
        return False
    if any(not (value.isdigit() and 1 <= int(value) <= 999)
           for value in (row["cycle_id"], row["pass_id"])):
        return False
    nodes, count = int(row["n_good_nod"]), int(row["p_n_nodes"])
    coverage = float(row["obs_frac_n"])
    if not (8 <= nodes <= count and .8 <= coverage <= 1
            and abs(nodes / count - coverage) <= .00001):
        return False
    wse, wse_u, width, width_u = (float(row[x]) for x in ("wse", "wse_u", "width", "width_u"))
    return (-500 <= wse <= 6000 and 0 <= wse_u <= .25 and 0 < width <= 100000
            and 0 <= width_u <= .2 * width)


def observations(payload, site):
    body = payload["results"]["csv"]
    rows = list(csv.DictReader(io.StringIO(body)))
    reach = site["reach_id"]
    if len(rows) != payload["hits"] or not reach.endswith("1"):
        raise ValueError(f"Expected a complete river reach table for {reach}")
    instants = {}
    for row in rows:
        if (row["reach_id"] != reach or row["collection_shortname"] != COLLECTION
                or any(row[field + "_units"] != unit for field, unit in UNITS.items())):
            raise ValueError(f"Unexpected product metadata or units for {reach}")
        if row["sword_version"] != VERSION or not eligible(row):
            continue
        t = row["time_str"]
        if not START <= t < END or row["river_name"] != site["source_name"]:
            raise ValueError(f"Unexpected date or source name for {reach}")
        # Omit instants with conflicting measurements. Collapse exact repeats.
        key = tuple(row[field] for field in PASS_FIELDS)
        instants.setdefault(t, {})[key] = row
    samples = [next(iter(group.values())) for _, group in sorted(instants.items()) if len(group) == 1]
    if len(samples) < 24 or {s["time_str"][:4] for s in samples} != {"2023", "2024", "2025", "2026"}:
        raise ValueError(f"Insufficient coverage for {reach}")
    if median(float(s["width"]) for s in samples) < 50:
        raise ValueError(f"Reach too narrow for the archive selection: {reach}")
    stations = {(s["p_lon"], s["p_lat"], s["p_length"]) for s in samples}
    if len(stations) != 1:
        raise ValueError(f"Reference reach changed for {reach}")
    return samples, len(rows), len(instants) - len(samples), sha256(body.encode()).hexdigest()


def simplify(points, tolerance=6):
    """Keep turns to 0.06% of the plot span with Douglas-Peucker."""
    last = len(points) - 1
    keep = {0, last}
    spans = [(0, last)]
    while spans:
        start, end = spans.pop()
        x, y = points[start]
        dx, dy = points[end][0] - x, points[end][1] - y
        norm = dx * dx + dy * dy
        split, largest = None, tolerance
        for pos in range(start + 1, end):
            u, v = points[pos][0] - x, points[pos][1] - y
            t = max(0, min((dx * u + dy * v) / norm, 1)) if norm else 0
            distance = math.hypot(u - t * dx, v - t * dy)
            if distance > largest:
                split, largest = pos, distance
        if split is not None:
            keep.add(split)
            spans.extend(((start, split), (split, end)))
    return [points[i] for i in sorted(keep)]


def centerline(payload, first):
    features = payload["results"]["geojson"]["features"]
    if len(features) != payload["hits"]:
        raise ValueError("Incomplete centerline response")
    matches = [feature["geometry"] for feature in features if all(
        feature["properties"][key] == first[key]
        for key in ("reach_id", "time_str", "sword_version", "collection_shortname"))]
    if not matches or matches[0]["type"] != "LineString" or any(g != matches[0] for g in matches):
        raise ValueError("Missing or ambiguous SWORD centerline")
    points = matches[0]["coordinates"]
    xs, ys = zip(*points)
    lon, lat = float(first["p_lon"]), float(first["p_lat"])
    if not (min(xs) <= lon <= max(xs) and min(ys) <= lat <= max(ys)):
        raise ValueError("Reference point outside centerline bounds")
    cx, cy = (min(xs) + max(xs)) / 2, (min(ys) + max(ys)) / 2
    cos_lat = math.cos(math.radians(cy))
    scale = 10000 / max((max(xs) - min(xs)) * cos_lat, max(ys) - min(ys))
    projected = [(round((x - cx) * cos_lat * scale), round((cy - y) * scale)) for x, y in points]
    if projected[0] == projected[-1]:
        raise ValueError("Unexpected closed reach")
    path = " ".join(f"{x},{y}" for x, y in simplify(projected))
    digest = sha256(json.dumps(points, separators=(",", ":")).encode()).hexdigest()
    return path, digest


def encode(samples, path):
    lines = [samples[0]["reach_id"], path, ""]
    for row in samples:
        t = row["time_str"]
        elapsed = datetime.fromisoformat(t[:-1]) - datetime(2023, 1, 1)
        lines.append(",".join([t, str(int(elapsed.total_seconds())), *(row[k] for k in PASS_FIELDS)]))
    return zlib.compress("\n".join(lines).encode(), 9)


def build(args):
    args.raw.mkdir(parents=True, exist_ok=True)
    args.output.mkdir(parents=True, exist_ok=True)
    with SITES.open(encoding="utf-8") as stream:
        sites = list(csv.DictReader(stream))
    if any(len({s[key] for s in sites}) != len(sites) for key in ("id", "reach_id")):
        raise ValueError("Duplicate site identifier")
    data, offsets, catalog, provenance = bytearray(), [0], [], []
    for site in sites:
        reach = site["reach_id"]
        measurements = response(args, f"station-{reach}.json", url(reach))
        samples, hits, conflicts, digest = observations(measurements, site)
        first = samples[0]
        start, end = first["time_str"], samples[-1]["time_str"]
        geo_url = geometry_url(reach, start)
        shape = response(args, f"line-{reach}.json", geo_url)
        path, shape_digest = centerline(shape, first)
        data.extend(encode(samples, path))
        offsets.append(len(data))
        entries = ", ".join(json.dumps(site[k]) for k in ("id", "name", "region"))
        aliases = json.dumps("river " + site["aliases"], ensure_ascii=False)
        catalog.append(f'    Place::new({entries}, "{len(samples)} passes / {start[:7]} to {end[:7]}", '
                       f'source!("{reach}")).coords({first["p_lat"]}, {first["p_lon"]}).aliases({aliases}),\n')
        provenance.append([site["id"], reach, digest, shape_digest, hits, conflicts,
                           len(samples), sum(r["reach_q"] == "0" for r in samples), start, end,
                           first["p_length"], round(median(float(r["wse"]) for r in samples), 5),
                           round(median(float(r["width"]) for r in samples), 7)])
    (args.output / "rivers.z").write_bytes(data)
    with (args.output / "rivers.in").open("w", encoding="utf-8", newline="\n") as file:
        prefix, suffix = url("IDENTIFIER").split("IDENTIFIER")
        file.write("// Generated by tools/make_river_heights_fixture.py\n")
        file.write(f'macro_rules! source {{ ($reach:literal) => {{ concat!("{prefix}", $reach, "{suffix}") }} }}\n')
        file.write("pub(crate) const PLACES: &[Place] = &[\n")
        file.writelines(catalog)
        file.write("];\n")
        file.write(f"pub(crate) const OFFSETS: &[usize] = &{offsets};\n")
    with (args.output / "river_sources.csv").open("w", encoding="utf-8", newline="") as file:
        writer = csv.writer(file, lineterminator="\n")
        writer.writerow(["id", "reach_id", "csv_sha256", "coordinates_sha256", "hits",
                         "conflicting_times", "kept", "q0", "start_utc", "end_utc", "reach_length_m",
                         "median_wse_m", "median_width_m"])
        writer.writerows(provenance)
    print(f"{len(sites)} reaches, {sum(r[6] for r in provenance)} observations, {len(data)} bytes")


if __name__ == "__main__":
    cli = argparse.ArgumentParser(description=__doc__)
    cli.add_argument("raw", type=Path)
    cli.add_argument("output", type=Path)
    cli.add_argument("--download", action="store_true", help="Fetch missing source files")
    build(cli.parse_args())
