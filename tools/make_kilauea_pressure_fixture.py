"""Export synchronized EarthScope infrasound pairs, preserving gaps and native rates."""
import argparse
import csv
import hashlib
from pathlib import Path
from urllib.request import urlretrieve

import numpy as np
from obspy import UTCDateTime, read, read_inventory

COUNT = 96
STEP = 10
LOW, HIGH = 0.5, 12.0
# UTC start, then (SEED id, sampling rate) in display order.
EVENTS = (
    ("2018-07-16T21:37:00", (("5L.FIS8.01.CDF", 400), ("5L.HLE7.01.CDF", 400))),
    ("2023-09-25T13:34:25", (("AV.SSLS..BDF", 50), ("AV.SSLN..BDF", 50))),
    ("2021-05-26T04:58:25", (("AV.ADKI.01.HDF", 100), ("AV.GSMY..BDF", 50))),
    ("2022-02-24T17:44:25", (("AV.HAG..BDF", 50), ("AV.PV6A..BDF", 50))),
)


def inputs(source, start, code, download):
    net, station, loc, chan = code.split(".")
    fmt = "%Y-%m-%dT%H:%M:%S"
    query = (f"net={net}&sta={station}&loc={loc or '--'}&cha={chan}"
             f"&starttime={start.strftime(fmt)}&endtime={(start + STEP * COUNT).strftime(fmt)}")
    data, xml = source / f"{station}-event.mseed", source / f"{station}.xml"
    if download:
        base = "https://service.iris.edu/fdsnws"
        urlretrieve(f"{base}/dataselect/1/query?{query}", data)
        urlretrieve(f"{base}/station/1/query?{query}&level=response", xml)
    return data, xml


def extract(data_file, xml, code, start, rate):
    size = rate * STEP
    result = np.full((COUNT * size,), np.nan)
    # Pavlof samples are 8 ms into each 20 ms interval across the array.
    # Keep native times within half-open windows. Reject any phase change.
    phase_ns = 8_000_000 if code in ("AV.HAG..BDF", "AV.PV6A..BDF", "AV.PN7A..BDF",
                            "AV.PS1A..BDF", "AV.PS4A..BDF", "AV.PVV..BDF") else 0
    for tr in read(str(data_file)):
        assert tr.id == code and tr.stats.sampling_rate == rate
        q, r = divmod(tr.stats.starttime.ns - start.ns, 1_000_000_000 // rate)
        assert r == phase_ns
        a = max(0, q)
        b = min(len(result), q + tr.stats.npts)
        if a < b:
            assert np.isnan(result[a:b]).all(), "duplicate fragments must not be silently averaged"
            result[a:b] = tr.data[a - q:b - q]
    windows = result.reshape(COUNT, size)
    valid = np.isfinite(windows).all(axis=1)
    inv = read_inventory(str(xml))
    response = inv.get_response(code, start)
    assert inv.get_response(code, start + COUNT * STEP - 1 / rate) is response
    assert response.instrument_sensitivity.input_units.lower() == "pa"
    taper = np.hanning(size)
    frequencies = np.fft.rfftfreq(size, 1 / rate)
    band = (frequencies >= LOW) & (frequencies <= HIGH)
    hz = frequencies[band]
    assert len(hz) == 116
    gain = response.get_evalresp_response_for_frequencies(hz, output="DEF")
    assert np.isfinite(gain).all() and np.all(abs(gain) > 0)
    data = windows[valid]
    y = np.fft.rfft((data - data.mean(axis=1)[:, None]) * taper, axis=1)[:, band] / gain
    power = 2. * np.abs(y) ** 2 / (rate * np.sum(taper * taper))
    assert np.isfinite(power).all() and np.all(power > 0)
    z = np.full((COUNT, len(hz)), -32768, dtype="<i2")
    z[valid] = np.rint(100 * np.log10(power)).astype("<i2")
    rms = np.full(COUNT, np.nan)
    rms[valid] = np.sqrt(power.sum(axis=1) * rate / size)
    return z, rms


def export(source, target, download):
    source.mkdir(parents=True, exist_ok=True)
    target.mkdir(parents=True, exist_ok=True)
    spectra, checksums = [], []
    with (target / "rms.csv").open("w", newline="") as f:
        w = csv.writer(f, lineterminator="\n")
        w.writerow(["station", "start_utc", "rms_pa"])
        for stamp, pair in EVENTS:
            start = UTCDateTime(stamp)
            for code, rate in pair:
                files = inputs(source, start, code, download)
                spectrum, amplitude = extract(*files, code, start, rate)
                spectra.append(spectrum)
                for file in files:
                    checksums.append(f"{hashlib.sha256(file.read_bytes()).hexdigest()}  {file.name}\n")
                for i, value in enumerate(amplitude):
                    w.writerow([code.split(".")[1], (start + STEP * i).strftime("%H:%M:%S"),
                                f"{value:.9f}" if np.isfinite(value) else ""])
    (target / "pressure-db10.i16le").write_bytes(b"".join(a.tobytes() for a in spectra))
    (target / "sources.sha256").write_text("".join(checksums))


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("source", type=Path)
    parser.add_argument("target", type=Path)
    parser.add_argument("--download", action="store_true", help="refresh raw inputs from EarthScope")
    export(**vars(parser.parse_args()))
