#!/usr/bin/env python3
"""Build the north-up ETOPO 2022 15 arc-second canyon atlas (NumPy required)."""
import argparse
from hashlib import sha256
import math
from pathlib import Path
import struct
import time
import urllib.error
import urllib.request

import numpy as np

WIDTH, HEIGHT = 144, 112
URL = "https://coastwatch.pfeg.noaa.gov/erddap/griddap/ETOPO_2022_v1_15s.csv?z"
# In display order. West, south, east, north are the outer edges in degrees.
REGIONS = [
    ('monterey', -122.8, 36.28, -121.68, 37.08),
    ('hudson', -74.15, 38.65, -71.65, 40.6),
    ('astoria', -125.45, 45.79, -123.9, 46.64),
    ('zhemchug', -175.5, 57.51, -172.66, 58.67),
    ('gully', -60.1, 43.78, -58.4, 44.72),
    ('guayanilla', -67.2, 17.34, -66.3, 18.1),
    ('banderas', -106.2, 20.15, -105.15, 20.9),
    ('nazare', -10.58, 39.14, -9.0, 40.08),
    ('var', 6.86, 43.18, 7.78, 43.79),
    ('congo', 10.73, -6.63, 12.45, -5.32),
    ('kayar', -18.41, 14.95, -17.03, 15.98),
    ('indus', 66.4, 22.68, 67.98, 23.76),
    ('tenryu', 136.88, 33.57, 138.6, 34.81),
    ('perth', 114.31, -32.51, 115.86, -31.48),
    ('hokitika', 169.11, -42.99, 171.0, -41.93),
    ('biobio', -74.33, -37.18, -73.04, -36.41),
    ('sao-francisco', -36.61, -11.0, -35.93, -10.48),
    ('drygalski', -13.6, -70.23, -9.21, -69.04),
]


def selection(lo, hi, origin):
    # Zero-based source cell indices, inclusive. Avoid an extra border at
    # exact multiples of 1/240 degree after binary floating-point rounding.
    start = math.floor((lo - origin) * 240 + 1e-7)
    stop = math.ceil((hi - origin) * 240 - 1e-7) - 1
    return f"%5B{start}:1:{stop}%5D"


def fetch(path, url):
    if path.exists():
        return
    for attempt in range(3):
        try:
            with urllib.request.urlopen(url, timeout=120) as stream:
                data = stream.read()
            path.write_bytes(data)
            return
        except urllib.error.HTTPError as exc:
            if attempt == 2 or exc.code not in {429, 502, 503, 504}:
                raise
            time.sleep(3 * (attempt + 1))


def weights(lo, hi, size, centers):
    edges = np.linspace(lo, hi, size + 1)[:, None]
    left = np.maximum(edges[:-1], centers - 0.5 / 240)
    right = np.minimum(edges[1:], centers + 0.5 / 240)
    fractions = np.maximum(0, right - left) * size / (hi - lo)
    assert np.allclose(fractions.sum(axis=1), 1)
    return fractions


def crop(path, west, south, east, north):
    data = np.loadtxt(path, delimiter=",", skiprows=2)
    xs, ys = np.unique(data[:, 1]), np.unique(data[:, 0])
    z = data[:, 2].reshape(len(ys), len(xs))
    assert np.all(xs == data[:, 1].reshape(z.shape))
    assert np.all(ys[:, None] == data[:, 0].reshape(z.shape))
    assert np.isfinite(z).all() and np.abs(z).max() < 12000
    x = weights(west, east, WIDTH, xs)
    y = weights(south, north, HEIGHT, ys)[::-1]
    # Match the original Float32 area-averaged raster before rounding.
    return np.rint((y @ z @ x.T).astype("float32")).astype("<i2")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("output", type=Path)
    parser.add_argument("--cache", type=Path, default=Path("target/canyon-input"))
    args = parser.parse_args()
    args.cache.mkdir(parents=True, exist_ok=True)
    args.output.parent.mkdir(parents=True, exist_ok=True)
    hashes = []
    payload = bytearray(struct.pack("<4sHH", b"ET01", WIDTH, HEIGHT))
    for name, w, s, e, n in REGIONS:
        path = args.cache / f"{name}.csv"
        fetch(path, URL + selection(s, n, -90) + selection(w, e, -180))
        hashes.append(f"{sha256(path.read_bytes()).hexdigest()}  {path.name}")
        elevations = crop(path, w, s, e, n)
        print(name, elevations.min(), elevations.max())
        payload.extend(elevations.tobytes())
    args.output.write_bytes(payload)
    args.output.with_name("sources.sha256").write_text("\n".join(hashes) + "\n")


if __name__ == "__main__":
    main()
