"""Freeze NOAA .l100 source rows (4.0–34.0 km) and official 12–20 km DU."""
import csv
from decimal import Decimal
from pathlib import Path
import re
import struct
import sys
import zlib

raw, out = map(Path, sys.argv[1:])
manifest = Path(__file__).with_name("flights.txt").read_text()
data = bytearray()
summary = bytearray()
meta = []
with (raw / "history.csv").open() as f:
    history = list(csv.DictReader(f))
for pair in manifest.splitlines():
    for name in pair.split():
        fid, year, mo, day, _ = name.split("_")
        source = (raw / name).read_text()
        time = re.search(r"^Launch Time\s*:\s*(\d+:\d+:\d+) GMT", source, re.M)[1]
        rows = {}
        for line in source.splitlines():
            a = line.split()
            if len(a) != 14 or not a[0].isdigit():
                continue
            alt = Decimal(a[2])
            if not Decimal(4) <= alt <= Decimal(34):
                continue
            h = int(alt * 10)
            assert h not in rows and h == alt*10
            rows[h] = a
        matches = [r for r in history if [r["year"], int(r["MO"]), int(r["Day"])] ==
                   [year, int(mo), int(day)]]
        assert len(matches) == 1
        source_du = Decimal(matches[0]["12_20DU"])
        assert 0 <= source_du < 200
        summary.extend(struct.pack("<h", int(source_du*10)))
        meta.append(f"{fid.upper()},{year}-{mo}-{day},{time}")
        for h in range(40, 341):
            a = rows.get(h)
            vals = []
            for j, scale, sentinel in [(7,100,"99.9"), (4,10,"999.9"), (13,10,"99999.0")]:
                v = Decimal(a[j]) if a else Decimal(sentinel)
                vals.append(-32768 if v == Decimal(sentinel) else round(v*scale))
            data.extend(struct.pack("<hhh", *vals))
(out / "profiles.z").write_bytes(zlib.compress(data, 9))
(out / "du.bin").write_bytes(summary)
(out / "launches.csv").write_text("\n".join(meta) + "\n")
