#!/usr/bin/env python3
"""Export the PDS elevation crop and EarthScope 1 s raw-count envelopes.

Input: first 8192 bytes and rows [4500, 5200) of the HiRISE IMG,
plus the three-channel EarthScope window documented in sources.md.
Use the adjacent output files as little-endian signed 16-bit fixtures.
"""
import argparse
from collections import Counter
from datetime import datetime, timezone
from pathlib import Path
import re
from struct import Struct

CHANNELS = ("BHU", "BHV", "BHW")
SECONDS = 1792
START = datetime(2021, 12, 24, 22, 35, 8, tzinfo=timezone.utc)
N = 144
STRIDE = 3
Y0, X0 = 4634, 3095  # 0-based PDS file coordinates
REFERENCE = -3940  # Display seed, not a measured rim level.
CELL = Struct("<h")
SAMPLE = Struct("<f")
BIN = Struct("<hhh")


def terrain(folder, output):
    header = (folder / "terrain.head").read_text(encoding="ascii")
    for key, value in (
        ("RECORD_BYTES", "26428"), ("^IMAGE", "2"), ("LINE_SAMPLES", "6607"),
        ("LINES", "11583"), ("SAMPLE_TYPE", "PC_REAL"), ("SCALING_FACTOR", "1.0"),
        ("MAP_SCALE", "1.0039498991581"), ("MISSING_CONSTANT", "16#FF7FFFFB#"),
    ):
        assert re.search(rf"^ *{re.escape(key)} *= *{re.escape(value)}(?:\s|$)", header, re.M), key
    content = (folder / "terrain-4500-5200.bin").read_bytes()
    assert len(content) == 700 * 26428
    with (output / "crater-3m.i16le").open("wb") as out:
        levels = []
        for y in range(Y0, Y0 + N * STRIDE, STRIDE):
            for x in range(X0, X0 + N * STRIDE, STRIDE):
                off = ((y - 4500) * 6607 + x) * 4
                (z,) = SAMPLE.unpack_from(content, off)
                assert -3962.03 <= z <= -3925.66
                out.write(CELL.pack(round((z - REFERENCE) * 100)))
                levels.append((z, y, x))
    print("crater samples:", len(levels), "min / max (z, row, col):", min(levels), max(levels))


def waveform(folder, output):
    bins = {c: [[] for _ in range(SECONDS)] for c in CHANNELS}
    last = {}
    block_n = 0
    cf = Counter()
    channel = None
    with (folder / "waveform.geocsv").open(encoding="utf-8") as source:
        for ln in source:
            if ln.startswith("# SID:"):
                assert block_n == 0
                sid = ln.strip().split()[-1]
                assert sid in {f"XB_ELYSE_02_{c}" for c in CHANNELS}
                channel = sid[-3:]
                cf[channel] += 1
            elif ln.startswith("# sample_count:"):
                block_n = int(ln.split()[-1])
            elif ln.startswith("# sample_rate_hz:"):
                assert float(ln.split()[-1]) == 20
            elif ln.startswith("# field_unit:"):
                assert ln.strip().endswith("UTC, Counts")
            elif ln.startswith("2021-12-24T"):
                assert channel is not None and block_n > 0
                timestamp, sample = ln.split(",")
                t = datetime.fromisoformat(timestamp)
                if channel in last:
                    assert (t - last[channel]).total_seconds() in (0.049, 0.05, 0.051)
                last[channel] = t
                sec = int((t - START).total_seconds())
                assert START <= t and 0 <= sec < SECONDS
                bins[channel][sec].append(int(sample))
                block_n -= 1
    assert len(last) == len(CHANNELS) and block_n == 0
    with (output / "elyse-counts-1s.i16le").open("wb") as out:
        for c in CHANNELS:
            assert all(len(row) == 20 for row in bins[c])
            print(c, "blocks:", cf[c], "samples:", sum(map(len, bins[c])),
                  "min", min(min(row) for row in bins[c]), "max", max(max(row) for row in bins[c]))
        for i in range(SECONDS):
            for c in CHANNELS:
                row = bins[c][i]
                out.write(BIN.pack(len(row), min(row), max(row)))


def main():
    ap = argparse.ArgumentParser(description=__doc__)
    ap.add_argument("input", type=Path)
    ap.add_argument("output", type=Path)
    args = ap.parse_args()
    args.output.mkdir(parents=True, exist_ok=True)
    terrain(args.input, args.output)
    waveform(args.input, args.output)


if __name__ == "__main__":
    main()
