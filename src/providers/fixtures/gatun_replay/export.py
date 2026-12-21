"""Reproduce the compact record from the ACP calendar-day history and NOAA subset."""
from datetime import date, timedelta
from decimal import Decimal
from pathlib import Path
import csv
import struct
import sys
import zlib

water, terrain, output = map(Path, sys.argv[1:])
first, end = date(2024, 1, 1), date(2024, 9, 1)
levels = {}
with water.open() as f:
    for row in csv.DictReader(f):
        d = date.fromisoformat(row["DATE_LOG"])
        if not first <= d < end:
            continue
        s = row["GATUN_LAKE_LEVEL(FEET)"]
        if s.strip():
            v = Decimal(s) * 100
            assert d not in levels and int(v) == v and 1000 <= v < 10000
            levels[d] = int(v)
n = (end - first).days
(output / "levels.bin").write_bytes(
    struct.pack(f"<{n}H", *(levels.get(first + timedelta(days=i), 0) for i in range(n)))
)
with terrain.open() as f:
    r = csv.reader(f)
    assert next(r) == ["latitude", "longitude", "z"]
    next(r)
    p = [(Decimal(a), Decimal(b), round(float(z))) for a, b, z in r]
    lat = sorted({x[0] for x in p})
    lon = sorted({x[1] for x in p})
    assert (len(lon), len(lat)) == (101, 86)
    assert [(a, b) for a, b, _ in p] == [(a, b) for a in lat for b in lon]
    output.joinpath("relief.z").write_bytes(
        zlib.compress(struct.pack(f"<{len(p)}h", *(z for _, _, z in p)), 9)
    )
print(f"{len(levels)} readings / {n} calendar dates")
