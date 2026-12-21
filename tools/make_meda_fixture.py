#!/usr/bin/env python3
"""Generate 10-minute LMST medians from the exact NASA MEDA PDS archive products."""

import csv
import hashlib
import math
import statistics
import sys
from collections import defaultdict
from pathlib import Path

ROOT = "https://atmos.nmsu.edu/PDS/data/PDS4/Mars2020/mars2020_meda"
SOLS = (300, 310, 350, 390)
SOURCES = (
    ("data_derived_env", "DER_PS__________________P01", ("PRESSURE",)),
    (
        "data_calibrated_env",
        "CAL_ATS_________________P01",
        tuple(f"ATS_LOCAL_TEMP{i}" for i in range(1, 6)),
    ),
)
MIN_SAMPLES = 30


def aggregate(path, sol, fields):
    bins = defaultdict(list)
    with path.open(newline="") as file:
        for record in csv.DictReader(file):
            day, time = record["LMST"].strip().split("M")
            hour, minute = map(int, time.split(":")[:2])
            if int(day) != sol or not (0 <= hour < 24 and 0 <= minute < 60):
                continue
            index = hour * 6 + minute // 10
            for column in fields:
                raw = record[column].strip()
                if not raw:
                    continue
                value = float(raw)
                # Physically plausible bounds catch sentinels, not outlier trimming.
                low, high = (200, 1200) if column == "PRESSURE" else (140, 350)
                if math.isfinite(value) and low <= value <= high:
                    bins[column, index].append(value)
    return bins


def generate(directory, out):
    out.mkdir(parents=True, exist_ok=True)
    provenance = ["product_url,sha256"]
    with (out / "meda-lmst.csv").open("w", newline="") as file:
        writer = csv.writer(file, lineterminator="\n")
        writer.writerow(("sol", "bin", "sensor", "count", "median"))
        for sol in SOLS:
            for collection, name, fields in SOURCES:
                product = f"WE__{sol:04d}___________{name}.CSV"
                path = directory / product
                url = f"{ROOT}/{collection}/sol_0300_0419/sol_{sol:04d}/{product}"
                provenance.append(f"{url},{hashlib.sha256(path.read_bytes()).hexdigest()}")
                grouped = aggregate(path, sol, fields)
                for field in fields:
                    for index in range(144):
                        values = grouped[field, index]
                        if len(values) >= MIN_SAMPLES:
                            writer.writerow(
                                (sol, index, field, len(values), f"{statistics.median(values):.3f}")
                            )
    (out / "sources.csv").write_text("\n".join(provenance) + "\n")


if __name__ == "__main__":
    if len(sys.argv) != 3:
        sys.exit("usage: make_meda_fixture.py PRODUCT_DIRECTORY OUTPUT_DIRECTORY")
    generate(Path(sys.argv[1]), Path(sys.argv[2]))
