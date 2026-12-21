#!/usr/bin/env python3
"""Join EPICA Dome C products only by exact bag, top depth, and EDC3 ice age."""
import argparse
import csv
from decimal import Decimal
from hashlib import sha256
from pathlib import Path

ROOT = "https://www.ncei.noaa.gov/pub/data/paleo/icecore/antarctica/epica_domec"
PROXY = "edc3deuttemp2007.txt"
CLOCK = "edc3-timescale.txt"
COUNT = 5800


def rows(path, header, spans):
    lines = path.read_text(encoding="latin-1").splitlines()
    start, = (i for i, line in enumerate(lines) if header(line.split()))
    out = []
    for line in lines[start + 1:]:
        if not line.strip():
            continue
        vals = tuple(line[lo:hi].strip() for lo, hi in spans)
        if not vals[0].isdigit():
            raise ValueError(f"Unexpected record: {line!r}")
        out.append(vals)
    if len(out) != COUNT:
        raise ValueError(f"Expected {COUNT} samples, got {len(out)}")
    return out


def number(text, lo, hi, missing=()):
    if text in missing:
        return ""
    d = Decimal(text)
    if not d.is_finite() or not lo <= d <= hi:
        raise ValueError(f"Out-of-range value: {text!r}")
    return text


def output_rows(out, name, header, records):
    with (out / name).open("w", newline="", encoding="ascii") as file:
        writer = csv.writer(file, lineterminator="\n")
        writer.writerow(header)
        writer.writerows(records)


def build(raw, out):
    p, t = raw / PROXY, raw / CLOCK
    proxy = rows(p, lambda h: h == ["Bag", "ztop", "Age", "Deuterium", "Temperature"],
                 [(0, 5), (5, 19), (19, 37), (37, 51), (51, None)])
    times = rows(t, lambda h: h == ["Bag", "Depth", "Ice", "Age", "Air", "Age"],
                 [(0, 5), (5, 19), (19, 35), (35, None)])
    samples = []
    for idx, ((bag, depth, ice, isotope, temp), (bt, dt, it, gas)) in enumerate(zip(proxy, times), 1):
        key = (Decimal(idx), Decimal("0.55") * (idx - 1))
        if (Decimal(bag), Decimal(depth)) != key:
            raise ValueError(f"Unexpected bag spacing at {idx}")
        if tuple(map(Decimal, (bag, depth, ice))) != tuple(map(Decimal, (bt, dt, it))):
            raise ValueError(f"Chronology and proxy do not match at bag {idx}")
        number(ice, -50, 802000)
        d = number(isotope, -500, -300, missing=("",))
        k = number(temp, -20, 20, missing=("",))
        g = number(gas, 0, 800000, missing=("NaN",))
        if g and Decimal(g) >= Decimal(ice):
            raise ValueError(f"Modeled air must be younger than ice at bag {idx}")
        samples.append((bag, depth, ice, g, d, k))
    if any(Decimal(a[2]) >= Decimal(b[2]) for a, b in zip(samples, samples[1:])):
        raise ValueError("Ice age not strictly increasing")
    out.mkdir(parents=True, exist_ok=True)
    output_rows(out, "samples.csv", ("bag", "top_m", "ice_yr_bp", "air_yr_bp", "delta_d_permille", "delta_temp_c"), samples)
    output_rows(out, "sources.csv", ("file", "url", "raw_sha256"),
                ((name, f"{ROOT}/{name}", sha256((raw / name).read_bytes()).hexdigest()) for name in (PROXY, CLOCK)))


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("raw", type=Path)
    parser.add_argument("out", type=Path)
    args = parser.parse_args()
    build(args.raw, args.out)
