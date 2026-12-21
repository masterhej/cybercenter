#!/usr/bin/env python3
"""Freeze NOAA tide residuals and terrain for Pacific Harbor (Python 3.10+)."""
import argparse
import csv
import hashlib
import json
import math
import statistics
import urllib.request
import zlib
from decimal import Decimal
from pathlib import Path

EVENT = "https://www.ngdc.noaa.gov/hazard/data/DART/20250729_kamchatka/"
STATIONS = "https://api.tidesandcurrents.noaa.gov/mdapi/prod/webapi/stations.json?type=waterlevels"
GRID = "https://coastwatch.pfeg.noaa.gov/erddap/griddap/ETOPO_2022_v1_15s.csv?z"
# Short map labels are local to the replay, not official station codes.
GROUPS = {
    "hawaii": "NAW HNL KAH HIL",
    "oahu": "PHB HNL MOK",
    "hawaii-island": "KAW HIL",
    "midway": "MID",
    "guam": "APR PBY",
    "pago-pago": "PPG",
    "kwajalein": "KWA",
    "wake": "WAK",
    "socal": "SAN LAJ LAX SMO",
    "central-california": "SBA PSL MON SFO",
    "sf-bay": "SFO RED ALA RIC",
    "san-pablo": "RIC MAR PCH",
    "north-california": "PRE ARN NSP CRC",
    "oregon": "POR CHA NEW GAR",
    "columbia": "AST CAP TOK WES",
    "juan-de-fuca": "LAP NEA ANG TOW",
    "salish": "TAC TOW FRI",
    "alexander": "KET PAX SIT ELF",
    "yakutat": "ELF SKA YAK",
    "kenai": "COR VAL SEW SEL",
    "kodiak": "SEL KOD ALI",
    "alaska-peninsula": "SNP KIN",
    "andreanof": "ADA ATK",
}
LABELS = {
    1611400: "NAW Nawiliwili", 1612340: "HNL Honolulu", 1612401: "PHB Pearl Harbor",
    1612480: "MOK Mokuoloe", 1615680: "KAH Kahului", 1617433: "KAW Kawaihae",
    1617760: "HIL Hilo", 1619910: "MID Sand Island", 1630000: "APR Apra Harbor",
    1631428: "PBY Pago Bay", 1770000: "PPG Pago Pago", 1820000: "KWA Kwajalein",
    1890000: "WAK Wake Island", 9410170: "SAN San Diego", 9410230: "LAJ La Jolla",
    9410660: "LAX Los Angeles", 9410840: "SMO Santa Monica", 9411340: "SBA Santa Barbara",
    9412110: "PSL Port San Luis", 9413450: "MON Monterey", 9414290: "SFO San Francisco",
    9414523: "RED Redwood City", 9414750: "ALA Alameda", 9414863: "RIC Richmond",
    9415020: "PRE Point Reyes", 9415102: "MAR Martinez", 9415144: "PCH Port Chicago",
    9416841: "ARN Arena Cove", 9418767: "NSP North Spit", 9419750: "CRC Crescent City",
    9431647: "POR Port Orford", 9432780: "CHA Charleston", 9435380: "NEW South Beach",
    9437540: "GAR Garibaldi", 9439040: "AST Astoria", 9440581: "CAP Cape Disappointment",
    9440910: "TOK Toke Point", 9441102: "WES Westport", 9442396: "LAP La Push",
    9443090: "NEA Neah Bay", 9444090: "ANG Port Angeles", 9444900: "TOW Port Townsend",
    9446484: "TAC Tacoma", 9449880: "FRI Friday Harbor", 9450460: "KET Ketchikan",
    9451054: "PAX Port Alexander", 9451600: "SIT Sitka", 9452400: "SKA Skagway",
    9452634: "ELF Elfin Cove", 9453220: "YAK Yakutat", 9454050: "COR Cordova",
    9454240: "VAL Valdez", 9455090: "SEW Seward", 9455500: "SEL Seldovia",
    9457292: "KOD Kodiak Island", 9457804: "ALI Alitak", 9459450: "SNP Sand Point",
    9459881: "KIN King Cove", 9461380: "ADA Adak Island", 9461710: "ATK Atka",
}


def gauge(fetch, station, sid, label):
    path = f"c{sid}_20250727to20250804_resid.txt"
    obs = [None] * 1440
    seen = set()
    for line in fetch(path, EVENT + path).read_text().splitlines():
        fields = line.split()
        if fields[1:4] != ["2025", "7", "30"]:
            continue
        hours, minutes, seconds = map(int, fields[4:7])
        t = hours * 60 + minutes
        assert t not in seen and seconds == 0 and 0 <= t < 1440
        seen.add(t)
        raw, tide, res = map(Decimal, fields[7:10])
        if any(abs(q) >= 100 for q in (raw, tide, res)):
            continue  # NOAA fill values
        assert abs(raw - tide - res) <= Decimal("0.0001")
        assert int(res * 10000) == res * 10000
        obs[t] = int(res * 10000)
    valid = [t for t, v in enumerate(obs) if v is not None]
    ref = int(2 * statistics.median(v for v in obs[:240] if v is not None))
    short, name = label.split(" ", 1)
    return dict(id=sid, name=name.upper(), short=short, lon=station["lng"], lat=station["lat"],
                reference=ref, readings=obs, low=min(valid, key=obs.__getitem__),
                high=max(valid, key=obs.__getitem__))


def selection(group, sites):
    if group == "hawaii":  # Retain exactly the original Hawaii crop.
        return "%5B(18.88):10:(22.32)%5D%5B(-160.25):10:(-154.7)%5D"
    # ERDDAP ascending axes, 240 pixel-centred ETOPO nodes per degree.
    # Fit sites with a margin. Approximate equal sample spacing in km.
    x, y = ([s[axis] for s in sites] for axis in ("lon", "lat"))
    aspect = math.cos(math.radians((min(y) + max(y)) / 2))
    step = 240 * max((max(y) - min(y)) / 41, aspect * (max(x) - min(x)) / 67) / 0.71

    def axis(coords, zero, stride, span):
        mid = ((min(coords) + max(coords)) / 2 - zero) * 240 - 0.5
        start = round(mid - stride * span / 2)
        return f"%5B{start}:{stride}:{start + stride * span}%5D"

    return axis(y, -90, max(1, round(step)), 41) + axis(x, -180, max(1, round(step / aspect)), 67)


def coast(fetch, group, indices, gauges):
    sites = [gauges[i] for i in indices]
    path = fetch(group + ".csv", GRID + selection(group, sites))
    with path.open(newline="") as file:
        rows = csv.reader(file)
        assert next(rows) == ["latitude", "longitude", "z"]
        next(rows)
        points = [(float(y), float(x), round(float(z))) for y, x, z in rows]
    ys = sorted({y for y, _, _ in points})
    xs = sorted({x for _, x, _ in points})
    assert (len(xs), len(ys)) == ((134, 83) if group == "hawaii" else (68, 42))
    for s in sites:
        assert xs[0] < s["lon"] < xs[-1] and ys[0] < s["lat"] < ys[-1]
    grid = {(y, x): z for y, x, z in points}
    relief = [grid[y, x] for y in reversed(ys) for x in xs]
    peak = max(abs(2 * s["readings"][s[k]] - s["reference"]) for s in sites for k in ("low", "high"))
    limit = next(v for v in (0.1, 0.15, 0.2, 0.25, 0.3, 0.5, 0.75, 1, 1.5, 2) if v * 20000 >= peak)
    print(group, limit, min(relief), max(relief), selection(group, sites))
    return dict(id=group, indices=indices, limit=limit, bounds=[xs[0], xs[-1], ys[0], ys[-1]],
                nx=len(xs), ny=len(ys), relief=relief)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("cache", type=Path)
    parser.add_argument("output", type=Path)
    args = parser.parse_args()
    args.cache.mkdir(parents=True, exist_ok=True)
    args.output.mkdir(parents=True, exist_ok=True)
    hashes = []

    def fetch(name, url):
        path = args.cache / name
        if not path.exists():
            with urllib.request.urlopen(url, timeout=60) as response:
                path.write_bytes(response.read())
        hashes.append(f"{hashlib.sha256(path.read_bytes()).hexdigest()}  {name}")
        return path

    metadata = json.loads(fetch("stations.json", STATIONS).read_bytes())
    stations = {int(s["id"]): s for s in metadata["stations"] if s["id"].isdigit()}
    gauges = [gauge(fetch, stations[i], i, label) for i, label in LABELS.items()]
    lookup = {s["short"]: i for i, s in enumerate(gauges)}
    assert len(gauges) == len(lookup) == 60
    assert set(" ".join(GROUPS.values()).split()) == set(lookup)
    coasts = [coast(fetch, key, [lookup[s] for s in names.split()], gauges)
              for key, names in GROUPS.items()]
    data = json.dumps(dict(gauges=gauges, coasts=coasts), separators=(",", ":")).encode()
    (args.output / "pacific.json.z").write_bytes(zlib.compress(data, 9))
    (args.output / "sources.sha256").write_text("\n".join(hashes) + "\n")
    print("Valid station-minutes:", sum(1440 - s["readings"].count(None) for s in gauges))


if __name__ == "__main__":
    main()
