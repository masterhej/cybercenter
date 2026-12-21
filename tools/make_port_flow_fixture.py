"""Validate Port of Los Angeles calendar tables and preserve lane amounts exactly."""
import argparse
import csv
from decimal import Decimal
from pathlib import Path

LANES = ("loaded_import", "empty_import", "loaded_export", "empty_export")
# Differences are published subtotal minus sum of parts, in hundredths of a TEU.
# None is a malformed total in the source, preserved in the transcription.
DIFFERENCES = {
    "2020-07": (0, 5, 0),
    "2020-11": (0, 0, None),
    "2022-11": (0, 10000, -10000),
    "2025-03": (0, 200, -200),
    "2025-10": (300, 400, -700),
}


def cents(number):
    value = Decimal(number) * 100
    if not value.is_finite() or value < 0 or value != int(value):
        raise ValueError(number)
    return int(value)


def check_month(row):
    month = row["month"]
    imports = cents(row["total_import"])
    exports = cents(row["total_export"])
    total = row["total_teu"]
    if total == "889.,748.15" and month == "2020-11":
        gap = None
    else:
        gap = cents(total) - imports - exports
    values = [cents(row[key]) for key in LANES]
    gaps = imports - sum(values[:2]), exports - sum(values[2:]), gap
    if gaps != DIFFERENCES.get(month, (0, 0, 0)):
        raise ValueError(f"Unexpected monthly differences for {month}: {gaps}")
    return values


def build(folder):
    with (folder / "portla-transcribed.csv").open(newline="") as f:
        rows = list(csv.DictReader(f))
    with (folder / "portla-totals.csv").open(newline="") as f:
        totals = list(csv.DictReader(f))
    if len(totals) != 7 or len(rows) != 84:
        raise ValueError("Expected seven calendar years")
    output = []
    for index, year in enumerate(range(2019, 2026)):
        yearly = [0] * 4
        for offset in range(12):
            row = rows[12 * index + offset]
            if row["month"] != f"{year}-{offset+1:02d}":
                raise ValueError("Month order")
            monthly = check_month(row)
            yearly = [a + b for a, b in zip(yearly, monthly)]
            output.append((row["month"], *(f"{Decimal(row[k]):.2f}" for k in LANES),
                           int(row["month"] in DIFFERENCES)))
        annual = totals[index]
        differences = [a - cents(annual[key]) for a, key in zip(yearly, LANES)]
        expected = [0, 0, 0, -5 if year == 2020 else 0]
        if annual["year"] != str(year) or differences != expected:
            raise ValueError(f"Annual differences for {year}: {differences}")
        if sum(yearly) - cents(annual["total_teu"]) != sum(expected):
            raise ValueError(f"Annual total for {year}")
    with (folder / "portla-flow.csv").open("w", newline="") as f:
        writer = csv.writer(f, lineterminator="\n")
        writer.writerow(("month", *LANES, "flag"))
        writer.writerows(output)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("folder", type=Path)
    build(parser.parse_args().folder)
