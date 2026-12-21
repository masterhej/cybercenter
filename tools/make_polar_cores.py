"""Pack NOAA/WDS Vostok GT4 and AICC2012 depths for the ice-core viewer."""
import argparse
import csv
from decimal import Decimal
from hashlib import sha256
from pathlib import Path
import struct
import zlib

ROOT = "https://www.ncei.noaa.gov/pub/data/paleo/icecore/antarctica/"
MISSING = -100_000_000
FILES = {
    "vostok": (3311, "vostok/gt4nat-noaa.txt", "vostok/deutnat-noaa.txt"),
    "taldice": (1439, "aicc2012taldice-noaa.txt"),
    "edml": (1564, "aicc2012edml-noaa.txt"),
    "ngrip": (3075, "aicc2012ngrip-noaa.txt"),
}


def table(raw, path, manifest):
    name = Path(path).name
    data = (raw / name).read_bytes()
    manifest.writerow((name, ROOT + path, sha256(data).hexdigest()))
    lines = data.decode().splitlines()
    return csv.DictReader((line for line in lines if not line.startswith("#")), delimiter="\t")


def gt4(clocks, isotope):
    for ages, record in zip(clocks, isotope, strict=True):
        for key in ("depth_m", "ice_ageBP"):
            assert ages[key] == record[key]
        yield (ages["depth_m"], ages["ice_ageBP"], ages["gas_ageBP"],
               record["deltaTS"], record["deltaD"])


def aicc(records):
    for row in records:
        yield (row["depth_m"], row["age_calBPice"], row["age_calBPgas"],
               row["ice_accum_mie"], row["thinfunc"])


def encode(row, model):
    # Depth in centimetres, ages in hundredths of a year, the final two
    # fields in 0.01 units on GT4 or 0.0001 units on AICC2012.
    if row[2] in ("", "NaN"):
        row = (*row[:2], str(MISSING // 100), *row[3:])
    scale = 100 if model == "vostok" else 10000
    values = [Decimal(text) * mult for text, mult in zip(row, (100, 100, 100, scale, scale))]
    assert all(v.is_finite() and v == int(v) for v in values)
    assert values[2] == MISSING or values[2] < values[1]
    return list(map(int, values))


def write_site(target, site, count, tables):
    rows = gt4(*tables) if site == "vostok" else aicc(*tables)
    points = [encode(row, site) for row in rows]
    assert len(points) == count
    assert all(a[0] < b[0] and a[1] < b[1] for a, b in zip(points, points[1:]))
    # Store first differences by field. Empty gas ages remain distinct from zero.
    packed = bytearray()
    for column in zip(*points):
        previous = 0
        for value in column:
            packed.extend(struct.pack("<i", value - previous))
            previous = value
    (target / f"{site}.z").write_bytes(zlib.compress(packed, 9))


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("raw", type=Path)
    parser.add_argument("out", type=Path)
    args = parser.parse_args()
    args.out.mkdir(parents=True, exist_ok=True)
    with (args.out / "polar_sources.csv").open("w", newline="") as stream:
        manifest = csv.writer(stream, lineterminator="\n")
        manifest.writerow(("file", "url", "raw_sha256"))
        for site, (count, *paths) in FILES.items():
            tables = [table(args.raw, path, manifest) for path in paths]
            write_site(args.out, site, count, tables)


if __name__ == "__main__":
    main()
