"""Generate canonical Yosemite daily discharge and 3DEP relief fixtures."""
import csv
from datetime import date, timedelta
from decimal import Decimal
import json
import math
from pathlib import Path
import struct
import sys

from PIL import Image

STATIONS = ("11264500", "11266500")
MONTHS = 122
WINDOWS = tuple(date(y, 4, 1) for y in (2022, 2023))


def observations(raw, output):
    with (output / "merced-daily-2022-2023.csv").open("w", newline="") as handle:
        sink = csv.writer(handle, lineterminator="\n")
        sink.writerow(("station", "date", "mean_cfs", "usgs_qualifier"))
        for site in STATIONS:
            docs = json.loads((raw / (site + ".json")).read_text())["features"]
            reports = {}
            for event in docs:
                p = event["properties"]
                assert p["monitoring_location_id"] == "USGS-" + site
                assert (p["parameter_code"], p["statistic_id"], p["unit_of_measure"]) == (
                    "00060", "00003", "ft^3/s"
                )
                now = date.fromisoformat(p["time"])
                if not any(start <= now < start + timedelta(days=MONTHS) for start in WINDOWS):
                    continue
                assert now not in reports and p["approval_status"] == "Approved"
                val = Decimal(p["value"])
                assert val.is_finite() and 0 <= val < 9000
                flags = {None: "", ("ESTIMATED",): "EST", ("ESTIMATED", "ICE"): "EST_ICE"}
                code = flags[tuple(sorted(p["qualifier"])) if p["qualifier"] else None]
                reports[now] = (p["value"], code)
            for start in WINDOWS:
                for day in range(MONTHS):
                    now = start + timedelta(days=day)
                    sink.writerow((site, now, *reports.get(now, ("", ""))))


def terrain(raw, output):
    with Image.open(raw / "relief.tif") as src:
        assert src.mode == "F" and src.size == (240, 120)
        dx, dy, _ = src.tag_v2[33550]
        _, _, _, west, north, _ = src.tag_v2[33922]
        for a, b in [(west, -119.716), (north, 37.7825), (dx, .0007125), (dy, .0007125)]:
            assert math.isclose(a, b)
        pix = src.load()
        z = []
        for y in range(0, 120, 2):
            for x in range(0, 240, 2):
                a = [pix[x+i, y+j] for i in (0, 1) for j in (0, 1)]
                assert all(math.isfinite(p) and 900 < p < 3000 for p in a)
                z.append(round(sum(a) / 4))
        (output / "merced-3dep-120x60.i16le").write_bytes(struct.pack(f"<{len(z)}h", *z))


if __name__ == "__main__":
    raw, output = map(Path, sys.argv[1:])
    output.mkdir(parents=True, exist_ok=True)
    observations(raw, output)
    terrain(raw, output)
