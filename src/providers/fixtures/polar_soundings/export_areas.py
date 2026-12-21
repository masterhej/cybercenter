"""Join NASA's daily ozone-hole area to the actual UTC dates in launches.csv."""

import csv
from decimal import Decimal
from pathlib import Path
import re
import sys


def load_year(raw, year):
    table = raw / f"to3areas_{year}_toms+omi+omps.txt"
    rows = {}
    for line in table.read_text().splitlines():
        if row := re.match(r"^\s*(\d{4}-\d\d-\d\d)\s+([-.\d]+)(?:\s|$)", line):
            day, value = row.groups()
            if day in rows or not day.startswith(f"{year}-"):
                raise ValueError(f"Unexpected or duplicate date {day} in {table}")
            rows[day] = Decimal(value)
    if len(rows) < 365:
        raise ValueError(f"Incomplete area table {table}")
    return rows


def build(raw, out):
    areas = {**load_year(raw, 2019), **load_year(raw, 2020)}
    rows = []
    with (out / "launches.csv").open(newline="") as f:
        for _, day, _ in csv.reader(f):
            # The UTC date is the key. The 2020 area series omits Feb 29.
            area = areas.get(day)
            if area is None or not area.is_finite() or area < 0:
                raise ValueError(f"No valid NASA area on launch date {day}")
            rows.append((day, f"{area:.2f}"))
    if len(rows) != 18 or len(dict(rows)) != 18:
        raise ValueError("Expected 18 distinct launch dates")
    with (out / "areas.csv").open("w", newline="") as f:
        writer = csv.writer(f, lineterminator="\n")
        writer.writerow(("date", "million_km2"))
        writer.writerows(rows)


if __name__ == "__main__":
    if len(sys.argv) != 3:
        raise SystemExit("Usage: export_areas.py NASA_DIR OUTPUT_DIR")
    build(Path(sys.argv[1]), Path(sys.argv[2]))
