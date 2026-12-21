#!/usr/bin/env python3
"""Freeze matched wind-wave / swell examples from NOAA NDBC rolling files."""
import argparse
from datetime import datetime, timedelta
from hashlib import sha256
from pathlib import Path
from zlib import compress

from make_wave_spectrum_fixture import PAIR, ROOT, collect, csvout, value

ARCHIVE = Path(__file__).resolve().parents[1] / "src/providers/fixtures/wave_spectrum"
BINS = tuple((ARCHIVE / "bins.csv").read_text().splitlines()[1:])
STATIONS = """
41004 41025 41040 41043 41046 41048 42001 42035 42055 42056 42058
44007 44013 44065 46025 46029 46035 46072 46077 46085 51000 51001 51004
""".split()


def density(fields):
    cut, row = fields
    pairs = PAIR.findall(row)
    if PAIR.sub("", row).strip() or tuple(hz for _, hz in pairs) != BINS:
        raise ValueError("Spectral axis changed")
    return ("" if cut == "9.999" else value(cut, 0.01, 1),
            *(value(v, 0, 1000) for v, _ in pairs))


def partition(fields):
    wave = " ".join(fields).split()
    if len(wave) != 10:
        raise ValueError("Unexpected NDBC wave summary")
    return tuple(value(v, 0, 35) for v in wave[:5])


def read(path, parse):
    rows = {}
    for utc, fields in collect(path):
        if utc in rows:
            raise ValueError(f"Duplicate {utc} in {path}")
        rows[utc] = parse(fields)
    return rows


def candidates(rows, summaries, wind, exclude):
    # Anchor on a complete exact-time partition. The nearest midnight
    # is the middle of a two-day window.
    for utc in rows.keys() & summaries.keys():
        if "" in summaries[utc]:
            continue
        _, swell_m, _, wind_m, _ = map(float, summaries[utc])
        margin = (wind_m - swell_m) if wind else (swell_m - wind_m)
        if margin <= 0:
            continue
        t = datetime.fromisoformat(utc)
        start = t.replace(hour=0, minute=0) - timedelta(days=int(t.hour < 12))
        end = start + timedelta(days=2)
        if exclude and start < exclude[1] and end > exclude[0]:
            continue
        yield round(margin, 2), utc, start, end


def select(rows, summaries, wind, exclude=None):
    windows = candidates(rows, summaries, wind, exclude)
    for _, ref, start, end in sorted(windows, reverse=True):
        lo, hi = (t.isoformat(timespec="minutes") for t in (start, end))
        times = sorted(t for t in rows if lo <= t < hi)
        if len(times) >= 80:
            return start, end, ref, times
    raise ValueError("No suitable 48-hour window")


def render(station, rows, summaries, window):
    start, end, reference, times = window
    stamps = [t.isoformat(timespec="minutes") for t in (start, end)] + [reference]
    yield "@" + station + "," + ",".join(t + "Z" for t in stamps)
    for utc in times:
        cut, *values = rows[utc]
        summary = summaries.get(utc, ("",) * 5)
        yield ",".join((utc + "Z", cut, str(int(utc in summaries)), *summary, *values))


def extract(raw, out):
    out.mkdir(exist_ok=True, parents=True)
    sources, lines = [], []
    for station in STATIONS:
        spectrum = raw / f"{station}.data_spec"
        summary = raw / f"{station}.spec"
        for path in (spectrum, summary):
            sources.append((path.name, f"{ROOT}/{path.name}", sha256(path.read_bytes()).hexdigest()))
        rows = read(spectrum, density)
        summaries = read(summary, partition)
        wind = select(rows, summaries, True)
        swell = select(rows, summaries, False, wind)
        for window in (wind, swell):
            lines.extend(render(station, rows, summaries, window))
    (out / "replays.csv.zlib").write_bytes(compress(("\n".join(lines) + "\n").encode("ascii"), 9))
    csvout(out, "replay-sources.csv", ("file", "url", "raw_sha256"), sources)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("raw", type=Path)
    parser.add_argument("out", type=Path, nargs="?", default=ARCHIVE)
    args = parser.parse_args()
    extract(args.raw, args.out)
