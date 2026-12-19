#!/usr/bin/env python3
"""Export quality-zero Q2 long cadence photometry. Requires astropy and numpy."""
import argparse
from pathlib import Path
import struct
from urllib.request import urlretrieve
import numpy as np
from astropy.io import fits

SOURCE = "https://archive.stsci.edu/pub/kepler/lightcurves"
TARGETS = [("011446443", 2.470613377, 122.763305),
           ("011904151", .837491225, 131.575)]
SUFFIX = "2009259160929_llc.fits"

def export(path, period, epoch):
    with fits.open(path) as f:
        t = f[1].data
        clock = t["TIME"]
        flux = t["PDCSAP_FLUX"]
        ok = np.isfinite(clock) & np.isfinite(flux) & (t["SAP_QUALITY"] == 0)
        assert f[0].header["QUARTER"] == 2
        assert f[1].header["BJDREFI"] == 2454833
        orbit = np.rint((clock[ok] - epoch) / period).astype(int)
        minutes = (clock[ok] - epoch - orbit * period) * 1440
        base = np.median(flux[ok][np.abs(minutes) >= 120])
        ppm = (flux[ok].astype(float) / base - 1) * 1e6
        values = bytearray()
        for n in range(orbit.min(), orbit.max() + 1):
            mask = (orbit == n) & (np.abs(minutes) <= 240)
            if mask.sum() < 10:
                continue
            values += struct.pack("<fH", epoch + n * period, mask.sum())
            for m, p in zip(minutes[mask], ppm[mask]):
                values += struct.pack("<hi", round(float(m)*100), round(float(p)))
        return values

def main():
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("downloads", type=Path)
    p.add_argument("out", type=Path)
    a = p.parse_args()
    a.downloads.mkdir(parents=True, exist_ok=True)
    data = bytearray(b"KTR1")
    for kic, period, epoch in TARGETS:
        path = a.downloads / (kic + ".fits")
        if not path.exists():
            urlretrieve(f"{SOURCE}/{kic[:4]}/{kic}/kplr{kic}-{SUFFIX}", path)
        part = export(path, period, epoch)
        data += struct.pack("<I", len(part)) + part
    a.out.write_bytes(data)

if __name__ == "__main__":
    main()
