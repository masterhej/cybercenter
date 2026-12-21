"""Build byte-exact monthly air flask fixture from four NOAA GML text files."""
import struct
import sys
from decimal import Decimal
from pathlib import Path

stations = ["brw", "mlo", "smo", "spo"]
source = Path(sys.argv[1])
output = Path(sys.argv[2])
data = []
for site in stations:
    months = {}
    for line in (source / f"{site}.txt").read_text().splitlines():
        if not line.strip() or line.startswith("#"):
            continue
        name, y, m, value = line.split()
        key = int(y), int(m)
        v = Decimal(value) * 100
        assert name.lower() == site and key not in months and 1 <= key[1] <= 12
        assert int(v) == v and 20000 < v < 60000
        months[key] = int(v)
    data.extend(months.get((y,m),0) for y in range(1976,2026) for m in range(1,13))
output.write_bytes(struct.pack(f"<{len(data)}H", *data))
