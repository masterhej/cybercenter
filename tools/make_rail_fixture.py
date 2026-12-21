#!/usr/bin/env python3
"""Select original sample fixes and recorded commercial stops for IC 945."""

import csv
import hashlib
import json
import math
import sys
from collections import defaultdict
from datetime import datetime, timezone
from pathlib import Path

API = "https://rata.digitraffic.fi/api/v1"
DATES = ("2026-12-17", "2026-12-18", "2026-12-19")
STATIONS = ("HKI", "PSL", "LPV", "KR", "SLO", "KUT", "TKU")
SPAN = 128 * 60  # Seconds from the common 06:35 UTC schedule; ends 08:43.
TRAIN = 945


def clock(s, origin):
    seconds = (datetime.fromisoformat(s.replace("Z", "+00:00")) - origin).total_seconds()
    assert seconds.is_integer(), "This fixture format preserves whole source seconds only"
    return int(seconds)


def trip(day, timetable, fixes):
    origin = datetime.fromisoformat(day + "T06:35:00").replace(tzinfo=timezone.utc)
    train, = timetable
    key = lambda row: (row["trainNumber"], row["departureDate"]) == (TRAIN, day)
    assert key(train) and train["operatorShortCode"] == "vr" and train["trainType"] == "IC"
    assert not train["cancelled"] and not train["runningCurrently"]
    events = []
    for s in train["timeTableRows"]:
        if not s.get("commercialStop"):
            continue
        station = STATIONS.index(s["stationShortCode"])
        tag = {"ARRIVAL": "A", "DEPARTURE": "D"}[s["type"]]
        planned, actual = (clock(s[name], origin) for name in ("scheduledTime", "actualTime"))
        events.append((day, station, tag, planned, actual))
    assert [r[1:3] for r in events] == [(0, "D")] + [
        (j, tag) for j in range(1, 6) for tag in ("A", "D")
    ] + [(6, "A")]
    assert all(0 <= s[3] <= SPAN and 0 <= s[4] <= SPAN for s in events)
    begin, end = events[0][4], events[-1][4]
    times = defaultdict(set)
    for f in fixes:
        if not key(f) or f.get("isGpsLocation") is not True:
            continue
        t = clock(f["timestamp"], origin)
        if begin <= t <= end:
            assert f["location"]["type"] == "Point"
            lon, lat = f["location"]["coordinates"]
            speed = f["speed"]
            assert 22 <= lon <= 25 and 60 <= lat <= 61 and 0 <= speed <= 230
            times[t].add((lon, lat, speed))
    bins = defaultdict(list)
    for t, vals in sorted(times.items()):
        if len(vals) != 1:
            continue
        x, y, v = next(iter(vals))
        bins[(t - begin) // 10].append((t, x, y, v))
    selected = []
    for b, vals in sorted(bins.items()):
        t, x, y, v = min(vals, key=lambda p: (abs(p[0] - (begin + 10*b + 5)), p[0]))
        connect = False
        if selected:
            _, pt, px, py, _, _ = selected[-1]
            delta = t - pt
            dist = 111.195 * math.hypot((x-px)*math.cos(math.radians((y+py)/2)), y-py)
            connect = delta <= 25 and dist * 3600 <= 230 * delta
        selected.append((day, t, x, y, v, int(connect)))
    assert len(selected) >= 500
    return events, selected


def main(src, out):
    out.mkdir(parents=True, exist_ok=True)
    sources = []

    def read(file_name, url):
        data = (src / file_name).read_bytes()
        sources.append((url, hashlib.sha256(data).hexdigest()))
        return json.loads(data)

    def write(name, header, rows):
        with (out / name).open("w", newline="") as f:
            c = csv.writer(f, lineterminator="\n")
            c.writerow(header)
            c.writerows(rows)

    station_json = read("stations.json", f"{API}/metadata/stations")
    lookup = {s["stationShortCode"]: s for s in station_json}
    events, positions = [], []
    for d in DATES:
        a, b = trip(
            d,
            read(f"{d}-trains.json", f"{API}/trains/{d}/{TRAIN}"),
            read(f"{d}-train-locations.json", f"{API}/train-locations/{d}/{TRAIN}"),
        )
        events.extend(a)
        positions.extend(b)
    stations = []
    for code in STATIONS:
        s = lookup[code]
        assert s["passengerTraffic"]
        stations.append((code, s["longitude"], s["latitude"]))
    write("stations.csv", ("code", "lon", "lat"), stations)
    write("stops.csv", ("date", "station", "event", "planned_elapsed_s", "actual_elapsed_s"), events)
    write("fixes.csv", ("date", "elapsed_s", "lon", "lat", "speed_kmh", "connect_previous"), positions)
    write("sources.csv", ("url", "raw_sha256"), sources)


if __name__ == "__main__":
    if len(sys.argv) != 3:
        sys.exit("usage: make_rail_fixture.py PRODUCT_DIRECTORY OUTPUT_DIRECTORY")
    main(Path(sys.argv[1]), Path(sys.argv[2]))
