#!/usr/bin/env python3
"""Copy the selected published ZTF DR1 observations, in reproducible chronological order."""
import csv
import math
import pathlib
import sys

IDS = ("ZTF18aaxdrjn", "ZTF18aaumeys", "ZTF18aabstmw")
FIELDS = ("time", "band", "flux", "flux_err", "zp", "flags", "zpsys")


def build(root, output):
    writer = csv.writer(output, lineterminator="\n")
    writer.writerow(("object", *FIELDS))
    for index, name in enumerate(IDS):
        with (root / "dr1/lightcurves" / (name + ".csv")).open() as source:
            reader = csv.DictReader(source)
            assert tuple(reader.fieldnames) == FIELDS
            records = sorted(reader, key=lambda r: (float(r["time"]), r["band"]))
        assert records
        for r in records:
            assert r["band"] in ("p48g", "p48r", "p48i") and r["zpsys"] == "ab"
            assert all(math.isfinite(float(r[key])) for key in ("time", "flux", "flux_err", "zp", "flags"))
            assert float(r["flux_err"]) > 0
            writer.writerow((index, *(r[k] for k in FIELDS)))


if __name__ == "__main__":
    build(pathlib.Path(sys.argv[1]), sys.stdout)
