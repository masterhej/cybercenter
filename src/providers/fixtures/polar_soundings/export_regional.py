"""Freeze NOAA GML 100 m profiles for seven stations, plus two partial columns."""
import argparse
import csv
from datetime import date, datetime
from decimal import Decimal
from hashlib import sha256
from pathlib import Path
import re
import struct
from urllib.request import urlopen
import zlib

STATIONS = {
    "sum": "Summit%2C%20Greenland",
    "hih": "Hilo%2C%20Hawaii",
    "bld": "Boulder%2C%20Colorado",
    "smo": "Pago%20Pago%2C%20American%20Samoa",
    "thd": "Trinidad%20Head%2C%20California",
    "suv": "Suva%2C%20Fiji",
    "hva": "Huntsville%2C%20Alabama",
}
ROOT = "https://gml.noaa.gov/aftp/data/ozwv/Ozonesonde/"
MISSING = -32768


def source(record, raw, download):
    name = record["file"]
    site = record["site"]
    path = raw / name
    if download and not path.exists():
        url = f"{ROOT}{STATIONS[site]}/100%20Meter%20Average%20Files/{name}"
        with urlopen(url, timeout=30) as stream:
            path.write_bytes(stream.read())
    data = path.read_bytes()
    assert sha256(data).hexdigest() == record["sha256"], name
    return data.decode()


def identity(text, name):
    fid, year, month, day, _ = name.split("_")
    stamp = date(int(year), int(month), int(day))
    time = re.search(r"^Launch Time\s*:\s*(\d+:\d+:\d+) GMT", text, re.M)[1]
    assert re.search(r"^Flight Number\s*:\s*(\w+)", text, re.M)[1] == fid.upper()
    launch_date = re.search(r"^Launch Date\s*:\s*(.+)", text, re.M)[1].strip()
    assert datetime.strptime(launch_date, "%d %B %Y").date() == stamp
    return fid.upper(), stamp.isoformat(), time


def bins(text):
    rows = {}
    for line in text.splitlines():
        row = line.split()
        if len(row) != 14 or not row[0].isdigit():
            continue
        h = int(row[0])
        if 40 <= h <= 340:
            assert h == Decimal(row[2]) * 10 and h not in rows
            rows[h] = row
    return rows


def layers(rows):
    # Column 10 is cumulative ozone in atmosphere-centimetres. Require
    # complete 4.0–20.0 km ozone observations in the selected flights.
    for h in range(40, 201):
        assert 0 <= Decimal(rows[h][7]) < 30
        assert 0 <= Decimal(rows[h][9]) < 1
    a, b, c = [Decimal(rows[h][9]) * 1000 for h in (40, 120, 200)]
    assert a < b < c
    return f"{c-b:.1f}", f"{b-a:.1f}"


def sample(row):
    if row is None:
        return [MISSING] * 3
    ozone, temp, uncertainty = (Decimal(row[j]) for j in (7, 4, 13))
    reading = MISSING if ozone == Decimal("99.90") else round(ozone * 100)
    heat = MISSING if temp == Decimal("999.9") else round(temp * 10)
    if reading == MISSING or uncertainty in (Decimal("99.999"), Decimal("99999")):
        return reading, heat, MISSING
    return reading, heat, round(uncertainty * 10)


def pack(site, records, args, metadata):
    data = bytearray()
    assert len(records) == 18
    for record in records:
        text = source(record, args.raw, args.download)
        rows = bins(text)
        metadata.writerow((site, *identity(text, record["file"]), *layers(rows)))
        for h in range(40, 341):
            data.extend(struct.pack("<hhh", *sample(rows.get(h))))
    (args.out / f"{site}.z").write_bytes(zlib.compress(data, 9))


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("raw", type=Path)
    parser.add_argument("out", type=Path)
    parser.add_argument("--download", action="store_true", help="fetch missing input files")
    args = parser.parse_args()
    args.raw.mkdir(parents=True, exist_ok=True)
    args.out.mkdir(parents=True, exist_ok=True)
    with Path(__file__).with_name("regional_flights.csv").open() as stream:
        flights = list(csv.DictReader(stream))
    with (args.out / "regional.csv").open("w", newline="") as stream:
        metadata = csv.writer(stream, lineterminator="\n")
        metadata.writerow(("station", "id", "date", "utc", "12-20km_DU", "4-12km_DU"))
        for site in STATIONS:
            pack(site, [r for r in flights if r["site"] == site], args, metadata)


if __name__ == "__main__":
    main()
