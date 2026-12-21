"""Freeze two 96-hour NOAA USCRN Hourly02 archives, keeping source gaps."""
from datetime import datetime, timedelta
from decimal import Decimal
from pathlib import Path
import struct
import sys

path, out = map(Path, sys.argv[1:])
part = bytearray()
for name, wban, start in (("durham", "03758", "2018-09-14T01"),
                          ("tucson", "53131", "2021-07-01T01")):
    t0 = datetime.fromisoformat(start)
    rows = {}
    for line in path.joinpath(name + ".txt").read_text().splitlines():
        r = line.split()
        assert len(r) == 38 and r[0] == wban
        dt = datetime.strptime(r[1]+r[2], "%Y%m%d%H%M")
        if t0 <= dt < t0 + timedelta(hours=96):
            assert dt not in rows
            rows[dt] = r
    for i in range(96):
        row = rows[t0 + timedelta(hours=i)]
        for j, s, sentinel in [(12, 10, "-9999.0")] + [
                (j, 1000 if j < 33 else 10, "-99.000" if j < 33 else "-9999.0")
                for j in range(28, 38)]:
            v = Decimal(row[j])
            n = -32768 if v == Decimal(sentinel) else int(v * s)
            assert n == -32768 or n == v*s
            part.extend(struct.pack("<h", n))
out.write_bytes(part)
