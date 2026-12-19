#!/usr/bin/env python3
"""Retrieve matched NASA Ozone Watch maps and daily numeric records."""
import argparse
from concurrent.futures import ThreadPoolExecutor
from datetime import date, timedelta
from io import BytesIO
from pathlib import Path
import re
import struct
from urllib.parse import quote
from urllib.request import urlopen

from PIL import Image

HOST = "https://ozonewatch.gsfc.nasa.gov"
YEARS = (2019, 2023)
DAYS = ((9, 1), (9, 10), (9, 21), (10, 1), (10, 20))
N = 61
MISSING = -32768


def get(path):
    with urlopen(HOST + quote(path, safe="/?=&+%."), timeout=30) as response:
        return response.read()


def frame(task):
    year, month, day = task
    iso = f"{year}-{month:02d}-{day:02d}"
    site = get(f"/Scripts/big_image.php?date={iso}&hem=S").decode()
    matches = re.findall(r'src="(/ozone_maps/[^"]+716X716[^"]+LSH\.PNG)"', site)
    if len(matches) != 1 or f"OZONE_D{iso}_" not in matches[0]:
        raise ValueError(f"{iso}: source map missing or unexpected: {matches!r}")
    im = Image.open(BytesIO(get(matches[0])))
    if im.size != (716, 716):
        raise ValueError(f"{iso}: unexpected dimensions {im.size}")
    im = im.convert("RGB").resize((256, 256), Image.Resampling.LANCZOS)
    out = BytesIO()
    im.save(out, "JPEG", quality=91, optimize=True, subsampling=0)
    print(iso, matches[0], flush=True)
    return out.getvalue()


def records(year, col):
    name = f"to3{col}_{year}_toms+omi+omps.txt"
    raw = get(f"/meteorology/figures/ozone/{name}").decode()
    lines = re.findall(r"^(\d{4}-\d{2}-\d{2})\s+(-?\d+(?:\.\d+)?)", raw, re.M)
    if len(lines) < 365:
        raise ValueError(f"{year}: incomplete NASA {col} series")
    factor = 100 if col == "areas" else 10
    return {day: (MISSING if float(n) == -9999 else round(float(n) * factor))
            for day, n in lines}


def main():
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("folder", type=Path)
    args = p.parse_args()
    args.folder.mkdir(parents=True, exist_ok=True)
    with ThreadPoolExecutor(max_workers=4) as pool:
        maps = pool.map(frame, [(year, *day) for day in DAYS for year in YEARS])
        payload = bytearray(b"OZM1")
        for jpeg in maps:
            payload.extend(struct.pack("<I", len(jpeg)))
            payload.extend(jpeg)
    legend = Image.open(BytesIO(get("/images/ozone_legend_full.png"))).convert("RGB")
    if legend.size != (429, 85):
        raise ValueError(f"unexpected NASA legend dimensions {legend.size}")
    payload.extend(bytes(channel for x in range(30, 399) for channel in legend.getpixel((x, 12))))
    tables = bytearray(b"OZT1")
    for y in YEARS:
        area, minimum = records(y, "areas"), records(y, "mins")
        for day in range(N):
            key = (date(y, 9, 1) + timedelta(days=day)).isoformat()
            tables.extend(struct.pack("<hh", area[key], minimum[key]))
    (args.folder / "maps.bin").write_bytes(payload)
    (args.folder / "daily.bin").write_bytes(tables)


if __name__ == "__main__":
    main()
