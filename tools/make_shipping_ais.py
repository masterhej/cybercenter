"""Reduce official AIS downloads for Ocean Cargo Radar and Harbor Basin."""
import argparse
import ast
import csv
import hashlib
import io
import json
from pathlib import Path
import re
import subprocess

ROOT = Path(__file__).resolve().parents[1] / "src/providers"
FIXTURES = ROOT / "fixtures/ocean_ais"
INDEX = ROOT / "ocean_ais/regions.rs"
NOAA_PREFIX = "76815b78c15d7d74965ff688b32aa4abc9fba780f8e2b810fc130a8a574878a6"


def regions(group):
    source = INDEX.read_text(encoding="utf-8").split(f"const {group}:", 1)[1].split("];", 1)[0]
    rows = re.findall(r'Area::new\("([^"]+)".*?, (Fintraffic|Kystverket|Noaa\(\d+\)), (\[[^\]]+\])\)', source)
    if len(rows) != source.count("Area::new(") or not rows:
        raise ValueError(f"Check region rows in {INDEX}")
    return [(key, feed, ast.literal_eval(bounds)) for key, feed, bounds in rows]


def write(output, filename, data):
    (output / filename).write_text(json.dumps(data, separators=(",", ":")) + "\n")


def inside(rect, position):
    west, south, east, north = rect
    x, y = position
    return west <= x <= east and south <= y <= north


def keep(row, *fields):
    return {key: row[key] for key in fields if key in row}


FIRST_JULY = 19
JULY_PREFIX = "49de0b346bea494912a0d345ab4fe1365de094cba4fa53b920f535214b1650c2"


def read_noaa(path, july=False):
    # This is an intentionally truncated, digest-pinned Zstandard stream.
    if hashlib.sha256(path.read_bytes()).hexdigest() != (JULY_PREFIX if july else NOAA_PREFIX):
        raise ValueError("Check the date, byte range and checksum of this AIS sample")
    raw = subprocess.run(["zstd", "-dc", str(path)], capture_output=True).stdout
    complete = raw.rsplit(b"\n", 1)[0].decode()
    if len(complete) < 9_000_000:
        raise ValueError("Short decompressed prefix")
    return csv.DictReader(io.StringIO(complete))


def cargo(row, day):
    if not (row["vessel_type"] or "").isdigit() or not 70 <= int(row["vessel_type"]) < 90:
        return False
    if not (row["vessel_name"] and row["sog"] and row["cog"]):
        return False
    return (len(row["mmsi"]) == 9 and row["base_date_time"] <= day + " 00:20:00"
            and 0 <= float(row["sog"]) < 102.3 and 0 <= float(row["cog"]) < 360)


def tracks_in(rows, area, day):
    tracks = {}
    for row in rows:
        pos = (float(row["longitude"]), float(row["latitude"]))
        if not inside(area, pos):
            continue
        track = tracks.setdefault(row["mmsi"], {
            "mmsi": int(row["mmsi"]), "name": row["vessel_name"],
            "ship_type": int(row["vessel_type"]), "fixes": {}
        })
        track["fixes"][row["base_date_time"]] = [*pos, float(row["sog"]), float(row["cog"])]
    for record in tracks.values():
        fixes = [[time, *fix] for time, fix in sorted(record["fixes"].items())]
        if len(fixes) >= 6 and fixes[-1][0] >= day + " 00:17:00":
            yield {**record, "fixes": fixes}


def rank(track):
    # Favor tracks with multiple underway reports and then the longest series.
    fixes = track["fixes"]
    return (-sum(f[3] >= 1 for f in fixes), -len(fixes), track["mmsi"])


def replay(path, output, july=False):
    day = "2025-07-15" if july else "2025-01-15"
    rows = [r for r in read_noaa(path, july) if cargo(r, day)]
    tracks = []
    for label, feed, bounds in regions("SECTORS"):
        if not feed.startswith("Noaa"):
            continue
        if (int(feed[5:-1]) >= FIRST_JULY) != july:
            continue
        selected = sorted(tracks_in(rows, bounds, day), key=rank)[:14]
        if len(selected) < 3:
            raise ValueError(f"Too few complete tracks in {label}")
        print(label, len(selected))
        tracks.extend({"region": int(feed[5:-1]), **t} for t in selected)
    write(output, "noaa-" + day.replace("-", "") + ".json", tracks)


def finnish(packet, areas, table):
    selected = []
    for feature in packet["features"]:
        point, p = feature["geometry"], feature["properties"]
        if p["mmsi"] not in table or not any(inside(a, point["coordinates"]) for a in areas):
            continue
        selected.append({"geometry": point, "properties":
                         keep(p, "mmsi", "timestampExternal", "sog", "cog", "heading")})
    return {**keep(packet, "type", "dataUpdatedTime"), "features": selected}


def metadata(src):
    fields = ("mmsi", "shipType", "name", "referencePointA", "referencePointB")
    data = json.loads((src / "vessels.json").read_bytes())
    return {p["mmsi"]: keep(p, *fields) for p in data if 60 <= (p.get("shipType") or 0) < 90}


def fintraffic(src, output):
    table = metadata(src)
    areas = [a for _, feed, a in regions("SECTORS") + regions("BASINS") if feed == "Fintraffic"]
    packets = [finnish(json.loads((src / name).read_bytes()), areas, table)
               for name in ("first.json", "second.json")]
    ids = {f["properties"]["mmsi"] for packet in packets for f in packet["features"]}
    data = {"vessels": [table[m] for m in sorted(ids)], "packets": packets}
    print("Fintraffic", len(ids), [p["dataUpdatedTime"] for p in packets])
    write(output, "baltic-capture.json", data)


def norway(src, output):
    areas = [a for _, feed, a in regions("BASINS") if feed == "Kystverket"]
    packet = json.loads((src / "kyst.json").read_bytes())
    selected = []
    for feature in packet["features"]:
        p = feature["properties"]
        track = feature["geometry"]["coordinates"]
        if not track or not 60 <= (p.get("ship_type") or 0) < 90:
            continue
        if any(inside(a, track[-1]) for a in areas):
            selected.append({"geometry": {"type": "LineString", "coordinates": track[-2:]},
                             "properties": keep(p, "mmsi", "ship_type", "ship_name",
                                                "date_time_utc", "speed", "cog")})
    as_of = max(f["properties"]["date_time_utc"] for f in selected)
    print("Kystverket", len(selected), as_of)
    write(output, "harbor-capture.json", {"type": "FeatureCollection", "features": selected,
                                        "dataUpdatedTime": as_of + "Z"})


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("inputs", type=Path, help="download folder (see fixture README)")
    parser.add_argument("--output", type=Path, default=FIXTURES)
    parser.add_argument("--only", choices=("noaa", "july", "fintraffic", "norway"))
    args = parser.parse_args()
    if args.only in (None, "noaa"):
        replay(args.inputs / "noaa.zst", args.output)
    if args.only in (None, "july"):
        replay(args.inputs / "july.zst", args.output, True)
    if args.only in (None, "fintraffic"):
        fintraffic(args.inputs, args.output)
    if args.only in (None, "norway"):
        norway(args.inputs, args.output)
