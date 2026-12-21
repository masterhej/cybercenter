"""Extract paired NOAA Great Lakes ice charts and published daily percentages."""

import argparse
import csv
from decimal import Decimal
from pathlib import Path
import struct
from zipfile import ZipFile
import zlib

N = 1024
YEARS = (2014, 2024)
DAYS = range(1, 29)
# NOAA IDs 1..6, in metadata order. The five keyboard stops are original
# (column, row) pairs, west to east. Keep Superior's original Feb 19 pin.
LAKES = {
    "superior": [(38, 346), (161, 274), (260, 292), (415, 315), (464, 363)],
    "michigan": [(286, 543), (308, 761), (372, 451), (377, 667), (446, 436)],
    "huron": [(503, 430), (563, 602), (574, 543), (686, 537), (759, 498)],
    "erie": [(585, 795), (608, 771), (649, 752), (746, 716), (804, 715)],
    "ontario": [(804, 634), (850, 654), (942, 589), (993, 585), (1002, 613)],
    "st-clair": [(592, 738), (597, 728), (601, 733), (607, 738), (614, 739)],
}
HEADER = [
    [b"ncols", b"1024"],
    [b"nrows", b"1024"],
    [b"xllcorner", b"-10288021.9553"],
    [b"yllcorner", b"4675974.1583"],
    [b"cellsize", b"1800"],
]


def grid(data):
    rows = [line.split() for line in data.splitlines()]
    assert len(rows) == N and all(len(row) == N for row in rows)
    return rows


def degrees(value):
    scaled = Decimal(value.decode()) * 100000
    assert scaled == int(scaled)
    return int(scaled)


def geography(source):
    with ZipFile(source / "coords.zip") as z:
        ids = bytes(int(i) for row in grid(z.read("1024_lake_ids.txt")) for i in row)
        latitude = grid(z.read("1024_latgrid.txt"))
        longitude = grid(z.read("1024_longrid.txt"))
    assert set(ids) == set(range(len(LAKES) + 1))
    assert all(len(set(row)) == 1 for row in latitude)
    assert all(row == longitude[0] for row in longitude)
    return ids, [degrees(row[0]) for row in latitude], list(map(degrees, longitude[0]))


def crop(lake_id, sites, cells, ids, lat, lon):
    # Keep the original ten-cell margin, scaled down on tiny Lake St. Clair.
    x, y = zip(*[(p % N, p // N) for p in cells])
    pad = min(10, (max(y) - min(y)) // 10)
    x0, x1 = max(0, min(x) - pad), min(N, max(x) + 1 + pad)
    y0, y1 = max(0, min(y) - pad), min(N, max(y) + 1 + pad)
    w, h = x1 - x0, y1 - y0
    mask = b"".join(ids[j * N + x0:j * N + x1] for j in range(y0, y1))
    pins = [(j - y0) * w + i - x0 for i, j in sites]
    assert all(mask[p] == lake_id for p in pins)
    assert mask.count(lake_id) == len(cells) < 65534
    axes = lat[y0:y1] + lon[x0:x1]
    print(lake_id, "crop", x0, y0, w, h, "cells", len(cells))
    return struct.pack("<HH5I", w, h, *pins) + mask + struct.pack(f"<{w+h}i", *axes)


def chart(z, year, day):
    name = f"g{year}02{day:02}.ct"
    *header, data = z.read(name).split(b"\n", 7)
    assert [line.split() for line in header[:5]] == HEADER, name
    assert header[5].split() in ([b"NODATA_value", b"-99"], [b"NODATA_value", b"-9999"])
    field, agency = header[6].split(maxsplit=1)
    agency = agency.strip()
    assert field == b"source" and agency in (b"US National Ice Center", b"GLERL Temporal Interpolation")
    return [s for row in grid(data) for s in row], int(agency == b"GLERL Temporal Interpolation")


def extract(source, target):
    ids, lat, lon = geography(source)
    cells = {lake: [i for i, idx in enumerate(ids) if idx == k] for k, lake in enumerate(LAKES, 1)}
    frames = {lake: bytearray() for lake in LAKES}
    flags = {}
    for year in YEARS:
        with ZipFile(source / f"grid{year}.zip") as z:
            for day in DAYS:
                values, flags[year, day] = chart(z, year, day)
                for lake, positions in cells.items():
                    # A missing value or land disagreement must fail, never become zero.
                    frame = bytes(int(values[p]) for p in positions)
                    assert max(frame) <= 100, (year, day, lake)
                    frames[lake].extend(frame)
    for k, (lake, sites) in enumerate(LAKES.items(), 1):
        prefix = crop(k, sites, cells[lake], ids, lat, lon)
        (target / f"{lake}.z").write_bytes(zlib.compress(prefix + frames[lake], 9))
    return flags


def coastwatch(source, year):
    rows = (source / f"g{year - 1}_{year}_ice.dat").read_text().splitlines()
    header = next(s.split() for s in rows if s.strip().startswith("Year"))
    column = header.index("St.Clr")
    # Day 32 is Feb 1 in both years. Exclude the leap day in 2024.
    data = [s.split() for s in rows if s.strip().startswith(str(year))]
    return {int(row[1]) - 31: row[column] for row in data}


def daily(source, lake, year):
    if lake == "st-clair":
        return coastwatch(source, year)
    rows = (source / f"{lake[:3]}.txt").read_text().splitlines()
    column = rows[0].split().index(str(year)) + 1
    return {int(s[4:6]): s.split()[column] for s in rows if s.startswith("Feb-")}


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("source", type=Path)
    parser.add_argument("target", type=Path)
    args = parser.parse_args()
    args.target.mkdir(parents=True, exist_ok=True)
    flags = extract(args.source, args.target)
    with (args.target / "published.csv").open("w", newline="") as f:
        writer = csv.writer(f, lineterminator="\n")
        writer.writerow(["lake", "day", "2014", "2024", "interp_2014", "interp_2024"])
        for lake in LAKES:
            series = [daily(args.source, lake, year) for year in YEARS]
            for day in DAYS:
                pair = [values[day] for values in series]
                assert all(0 <= float(value) <= 100 for value in pair)
                writer.writerow([lake, day, *pair, *(flags[year, day] for year in YEARS)])


if __name__ == "__main__":
    main()
