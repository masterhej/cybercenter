"""Reproducible fixture exporter: calibrated EarthScope 5L pressure, no gap-filling."""
import csv
from pathlib import Path

import numpy as np
from obspy import UTCDateTime, read, read_inventory

START = UTCDateTime("2018-07-16T21:37:00Z")
RATE = 400
DT_NS = 1_000_000_000 // RATE
COUNT = 96
STEP = 10
SIZE = RATE * STEP
LOW, HIGH = 0.5, 12.0
SITES = ("FIS8", "HLE7")
W = np.hanning(SIZE)
ALL_HZ = np.fft.rfftfreq(SIZE, 1 / RATE)
BAND = (ALL_HZ >= LOW) & (ALL_HZ <= HIGH)
HZ = ALL_HZ[BAND]


def extract(path, station):
    code = f"5L.{station}.01.CDF"
    result = np.full((COUNT * SIZE,), np.nan)
    for tr in read(str(path / f"{station}-event.mseed")):
        assert tr.id == code and tr.stats.sampling_rate == RATE
        q, r = divmod(tr.stats.starttime.ns - START.ns, DT_NS)
        assert not r
        a = max(0, q)
        b = min(len(result), q + tr.stats.npts)
        if a < b:
            assert np.isnan(result[a:b]).all(), "duplicate fragments must not be silently averaged"
            result[a:b] = tr.data[a - q:b - q]
    windows = result.reshape(COUNT, SIZE)
    valid = np.isfinite(windows).all(axis=1)
    inv = read_inventory(str(path / f"{station}.xml"))
    response = inv.get_response(code, START)
    assert response.instrument_sensitivity.input_units.lower() == "pa"
    gain = response.get_evalresp_response_for_frequencies(HZ, output="DEF")
    assert np.isfinite(gain).all() and np.all(abs(gain) > 0)
    data = windows[valid]
    y = np.fft.rfft((data - data.mean(axis=1)[:, None]) * W, axis=1)[:, BAND] / gain
    power = 2. * np.abs(y) ** 2 / (RATE * np.sum(W * W))
    assert np.isfinite(power).all() and np.all(power > 0)
    z = np.full((COUNT, len(HZ)), -32768, dtype="<i2")
    z[valid] = np.rint(100 * np.log10(power)).astype("<i2")
    rms = np.full(COUNT, np.nan)
    rms[valid] = np.sqrt(power.sum(axis=1) * RATE / SIZE)
    return z, rms


if __name__ == "__main__":
    import sys

    source, target = map(Path, sys.argv[1:])
    target.mkdir(parents=True, exist_ok=True)
    spectra = []
    with (target / "rms.csv").open("w", newline="") as f:
        w = csv.writer(f, lineterminator="\n")
        w.writerow(["station", "start_utc", "rms_pa"])
        for site in SITES:
            spectrum, amplitude = extract(source, site)
            spectra.append(spectrum)
            for i, value in enumerate(amplitude):
                w.writerow([site, (START + STEP * i).strftime("%H:%M:%S"),
                            f"{value:.9f}" if np.isfinite(value) else ""])
    (target / "pressure-db10.i16le").write_bytes(b"".join(a.tobytes() for a in spectra))
