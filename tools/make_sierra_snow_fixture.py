"""Reproduce Sierra Snowpack Replay fixtures from the frozen NRCS/USGS downloads."""
import csv
import math
import struct
import sys
from datetime import date, timedelta
from decimal import Decimal
from pathlib import Path

from PIL import Image

SITES = [(428, 'css-lab.csv'), (652, '652.csv'), (462, '462.csv'), (846, '846.csv')]
FIRST = date(2021, 10, 1)
DAYS = 730


def snow(raw, out):
    with (out / "sierra-snotel-daily.csv").open("w", newline="") as dest:
        writer = csv.writer(dest, lineterminator="\n")
        writer.writerow(("station_id", "station_date", "swe_in", "snow_depth_in"))
        for site, name in SITES:
            text = (raw / name).read_text()
            assert f"({site})" in text
            rows = csv.reader(line for line in text.splitlines() if line and not line.startswith("#"))
            headings = next(rows)
            assert headings[0] == "Date" and all("Start of Day" in h for h in headings[1:])
            assert "Snow Water Equivalent (in)" in headings[1] and "Snow Depth (in)" in headings[2]
            n = 0
            for d, swe, depth in rows:
                assert date.fromisoformat(d) == FIRST + timedelta(days=n)
                for value in (swe, depth):
                    assert not value or Decimal(value).is_finite() and Decimal(value) >= 0
                writer.writerow((site, d, swe, depth))
                n += 1
            assert n == DAYS


def terrain(raw, out):
    with Image.open(raw / "relief.tif") as src:
        assert src.mode == "F" and src.size == (192, 192)
        dx, dy, _ = src.tag_v2[33550]
        _, _, _, west, north, _ = src.tag_v2[33922]
        assert math.isclose(west, -121.1) and math.isclose(north, 39.825)
        assert all(math.isclose(step * 192, 2.2) for step in (dx, dy))
        data = src.load()
        pixels = []
        for y in range(0, 192, 2):
            for x in range(0, 192, 2):
                g = [data[x+i, y+j] for i in range(2) for j in range(2)]
                assert all(math.isfinite(z) and -500 < z < 4500 for z in g)
                pixels.append(round(sum(g) / 4))
        (out / "sierra-3dep-96.i16le").write_bytes(struct.pack(f"<{len(pixels)}h", *pixels))


if __name__ == "__main__":
    raw, out = map(Path, sys.argv[1:])
    out.mkdir(parents=True, exist_ok=True)
    snow(raw, out)
    terrain(raw, out)
