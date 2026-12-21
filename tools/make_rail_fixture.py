#!/usr/bin/env python3
"""Select original GPS fixes and commercial stops from completed Fintraffic trips."""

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
# Service, start of UTC axis, axis minutes, expected commercial calls in order.
SERVICES = (
    ("945", "06:35", 128, "HKI PSL LPV KR SLO KUT TKU"),
    ("21", "04:20", 355, "HKI PSL TKL TPE SK KHA KOK YV OL"),
    ("401", "03:05", 105, "OL KEM TRI TOR HPA"),
    ("150", "05:15", 220, "JY JÄS OV TPE TKL PSL HKI"),
    ("723", "09:40", 140, "PM VAR HNV VIH VNJ JNS"),
    ("2", "05:00", 155, "IMR LR KV LH TKL PSL HKI"),
    ("1661", "08:00", 45, "LH VLH NSL UKÄ KA KRA KV"),
    ("461", "06:10", 100, "TPE TSO NOA KRU VMA KKI HVA PRI"),
    ("910", "07:10", 105, "TPE TL HP LM TKU"),
    ("8039", "05:33", 18, "HKI PSL ILA HPL VMO PJM MÄK LPV"),
)


def clock(s, origin):
    seconds = (datetime.fromisoformat(s.replace("Z", "+00:00")) - origin).total_seconds()
    assert seconds.is_integer(), "This fixture format preserves whole source seconds only"
    return int(seconds)


def log(train, codes, origin, span):
    assert train["operatorShortCode"] == "vr"
    assert not train["cancelled"] and not train["runningCurrently"]
    events = []
    for row in train["timeTableRows"]:
        if not row.get("commercialStop"):
            continue
        assert not row["cancelled"]
        station = codes.index(row["stationShortCode"])
        tag = {"ARRIVAL": "A", "DEPARTURE": "D"}[row["type"]]
        planned, actual = (clock(row[name], origin) for name in ("scheduledTime", "actualTime"))
        assert 0 <= planned <= span and 0 <= actual <= span
        events.append((station, tag, planned, actual))
    last = len(codes) - 1
    expected = [(0, "D")] + [(j, tag) for j in range(1, last) for tag in ("A", "D")] + [(last, "A")]
    assert [r[:2] for r in events] == expected
    assert all(a[3] <= b[3] for a, b in zip(events, events[1:]))
    return events


def locations(fixes, origin, key, begin, end):
    times = defaultdict(set)
    for f in fixes:
        if (f["trainNumber"], f["departureDate"]) != key or f.get("isGpsLocation") is not True:
            continue
        t = clock(f["timestamp"], origin)
        if begin <= t <= end:
            assert f["location"]["type"] == "Point"
            lon, lat = f["location"]["coordinates"]
            speed = f["speed"]
            assert 21 <= lon <= 30 and 60 <= lat <= 66 and 0 <= speed <= 230
            times[t].add((lon, lat, speed))
    bins = defaultdict(list)
    for t, vals in sorted(times.items()):
        if len(vals) == 1:
            bins[(t - begin) // 10].append((t, *next(iter(vals))))
    return bins


def sample(bins, begin):
    selected = []
    for b, vals in sorted(bins.items()):
        t, x, y, v = min(vals, key=lambda p: (abs(p[0] - (begin + 10*b + 5)), p[0]))
        connect = False
        if selected:
            pt, px, py, _, _ = selected[-1]
            delta = t - pt
            dist = 111.195 * math.hypot((x-px)*math.cos(math.radians((y+py)/2)), y-py)
            connect = delta <= 25 and dist * 3600 <= 230 * delta
        selected.append((t, x, y, v, int(connect)))
    return selected


def main(src, out):
    out.mkdir(parents=True, exist_ok=True)
    sources = []

    def read(path):
        name = "stations.json" if path == "metadata/stations" else path.replace("/", "-") + ".json"
        data = (src / name).read_bytes()
        sources.append((f"{API}/{path}", hashlib.sha256(data).hexdigest()))
        return json.loads(data)

    def write(name, header, rows):
        with (out / name).open("w", encoding="utf-8", newline="") as f:
            c = csv.writer(f, lineterminator="\n")
            c.writerow(header)
            c.writerows(rows)

    lookup = {s["stationShortCode"]: s for s in read("metadata/stations")}
    stations, events, positions = [], [], []
    for service, start, minutes, route in SERVICES:
        codes = route.split()
        number = int(service)
        for code in codes:
            s = lookup[code]
            assert s["passengerTraffic"]
            name = s["stationName"].removesuffix(" asema")
            stations.append((service, start, minutes, code, name, s["longitude"], s["latitude"]))
        for day in DATES:
            origin = datetime.fromisoformat(day + "T" + start).replace(tzinfo=timezone.utc)
            train, = read(f"trains/{day}/{number}")
            assert train["departureDate"] == day
            assert train["trainNumber"] == number
            stops = log(train, codes, origin, minutes * 60)
            begin, end = stops[0][-1], stops[-1][-1]
            raw = read(f"train-locations/{day}/{number}")
            fixes = sample(locations(raw, origin, (number, day), begin, end), begin)
            assert len(fixes) >= (end - begin) / 20
            events.extend((service, day, train["trainType"], *r) for r in stops)
            positions.extend((service, day, *r) for r in fixes)
    write("stations.csv", ("service", "origin_utc", "span_min", "code", "name", "lon", "lat"), stations)
    write("stops.csv", ("service", "date", "train_type", "station", "event", "planned_elapsed_s", "actual_elapsed_s"), events)
    write("fixes.csv", ("service", "date", "elapsed_s", "lon", "lat", "speed_kmh", "connect_previous"), positions)
    write("sources.csv", ("url", "raw_sha256"), sources)


if __name__ == "__main__":
    if len(sys.argv) != 3:
        sys.exit("usage: make_rail_fixture.py PRODUCT_DIRECTORY OUTPUT_DIRECTORY")
    main(Path(sys.argv[1]), Path(sys.argv[2]))
