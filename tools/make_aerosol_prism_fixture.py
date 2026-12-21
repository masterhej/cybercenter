"""Extract unaveraged NASA AERONET V3 direct-sun L2.0 point measurements."""
import csv
import sys
from datetime import datetime, timedelta
from decimal import Decimal
from pathlib import Path

# Each 14-hour UTC window spans a single local daylight session. Keep the
# original clock format in the fixture, ordered by full UTC date and time.
SOURCE = (
    ("GSFC", "2023-06-06T10", 71),
    ("Wallops", "2023-06-06T10", 105),
    ("Cape_San_Juan", "2020-06-22T10", 77),
    ("Ilorin", "2020-01-08T05", 86),
    ("Kanpur", "2022-11-05T00", 105),
    ("Beijing", "2019-03-01T22", 48),
    ("Alta_Floresta", "2019-08-28T09", 42),
    ("Tamanrasset_INM", "2020-06-16T04", 65),
    ("Lille", "2022-03-22T05", 80),
    ("Fowlers_Gap", "2019-12-17T20", 77),
)
BANDS = (440, 500, 675, 870, 1020)
FIELDS = (*[f"AOD_{band}nm" for band in BANDS], "440-870_Angstrom_Exponent")


def measurement(text):
    number = Decimal(text)
    if not number.is_finite():
        raise ValueError(text)
    return "" if number == -999 else text


def reports(stream, site, start):
    product = [next(stream).rstrip() for _ in range(5)]
    if product[:3] != [
        "AERONET Data Download (Version 3 Direct Sun)",
        "AERONET Version 3",
        "Version 3: AOD Level 2.0",
    ]:
        raise ValueError(f"Unexpected product for {site}")
    rows = {}
    for row in csv.DictReader(stream):
        stamp = datetime.strptime(
            row["Date(dd:mm:yyyy)"] + " " + row["Time(hh:mm:ss)"], "%d:%m:%Y %H:%M:%S"
        )
        if not start <= stamp < start + timedelta(hours=14):
            continue
        if row["AERONET_Site"] != site or row["Data_Quality_Level"] != "lev20":
            raise ValueError(f"Unexpected site or quality at {site} {stamp}")
        if stamp in rows:
            raise ValueError(f"Duplicate observation at {site} {stamp}")
        rows[stamp] = [measurement(row[field]) for field in FIELDS]
    return [(site, stamp.time().isoformat(), *rows[stamp]) for stamp in sorted(rows)]


def extract(directory, target):
    rows = []
    for site, start, count in SOURCE:
        with (directory / f"{site}.csv").open(newline="", encoding="utf-8") as stream:
            window = reports(stream, site, datetime.fromisoformat(start))
        if len(window) != count:
            raise ValueError(f"{site} expected {count} reports, got {len(window)}")
        rows.extend(window)
    with target.open("w", newline="", encoding="ascii") as out:
        writer = csv.writer(out, lineterminator="\n")
        writer.writerow(("site", "time_utc", *FIELDS))
        writer.writerows(rows)


if __name__ == "__main__":
    extract(Path(sys.argv[1]), Path(sys.argv[2]))
