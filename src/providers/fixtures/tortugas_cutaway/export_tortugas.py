#!/usr/bin/env python3
"""Export 600 m NOAA COPC crops and measured class-wise point statistics."""
import argparse
import csv
import hashlib
from pathlib import Path
import shutil
from urllib.request import urlopen
import zlib

import laspy
import numpy as np

SIDE = 600
G = SIDE // 10
CLASSES = (2, 26, 27)
BASE = "https://noaa-nos-coastal-lidar-pds.s3.amazonaws.com/laz/geoid18"


def inputs(source, site, download):
    with Path(__file__).with_name("tiles.csv").open() as f:
        rows = [row for row in csv.DictReader(f) if row["site"] == site]
    assert len(rows) == 4
    for row in rows:
        name = row["tile"]
        path = source / name
        if download and not path.exists():
            path.parent.mkdir(parents=True, exist_ok=True)
            with urlopen(f"{BASE}/{row['dataset']}/{name}", timeout=180) as r:
                with path.open("wb") as dst:
                    shutil.copyfileobj(r, dst)
        with path.open("rb") as f:
            assert hashlib.file_digest(f, "sha256").hexdigest() == row["sha256"], name
        yield path, row


def data(source, site, download):
    results = {c: [] for c in CLASSES}
    for filename, row in inputs(source, site, download):
        with laspy.open(filename) as reader:
            crs = reader.header.parse_crs().name
            assert f"NAD83(2011) / UTM zone {row['zone']}N" in crs and "NAVD88 height" in crs
            for p in reader.chunk_iterator(500_000):
                x = np.asarray(p.x) - int(row["east"])
                y = np.asarray(p.y) - int(row["north"])
                use = (x >= 0) & (x < SIDE) & (y >= 0) & (y < SIDE)
                use &= ~np.asarray(p.withheld, dtype=bool)
                z = np.asarray(p.z)
                cl = np.asarray(p.classification)
                for c in CLASSES:
                    keep = use & (cl == c)
                    q = np.stack((x[keep], y[keep], z[keep]), axis=1)
                    assert np.isfinite(q).all() and (np.abs(q[:, 2]) < 327).all()
                    results[c].append(q)
    return {c: np.concatenate(v) for c, v in results.items()}


def group(points, size):
    dim = SIDE // size
    x, y = np.floor(points[:, :2] / size).astype(np.int32).T
    group = y * dim + x
    order = np.lexsort((points[:, 2], group))
    counts = np.bincount(group, minlength=dim*dim)
    assert counts.max() < 65536
    begin = np.cumsum(counts) - counts
    ix = np.flatnonzero(counts)
    return order, counts, begin, ix


def stats(points):
    order, counts, begin, valid = group(points, 10)
    top = np.zeros((G*G, 4), dtype="<i2")
    top[:, 0] = counts.astype("<u2").view("<i2")
    for j, percent in enumerate((10, 50, 90), 1):
        kth = ((counts[valid] - 1) * percent + 50) // 100
        top[valid, j] = np.rint(points[order[begin[valid]+kth], 2] * 100).astype("<i2")
    return top


def cloud(points, delta):
    order, counts, begin, valid = group(points, 5)
    select = points[order[begin[valid] + (counts[valid]-1)//2]]
    coords = np.rint(select * [10., 10., 100.]).astype("<i2")
    coords[:, :2] = np.minimum(coords[:, :2], SIDE*10 - 1)
    if delta:
        # Keep the original Garden Key triples. Other tiles store the same
        # values as six byte planes of consecutive east, north and z deltas.
        coords[1:] -= coords[:-1]
        return coords.view("u1").T.tobytes()
    return coords.tobytes()


def produce(source, output, site, download):
    delta = site != "garden"
    if delta:
        source, output = source / site, output / site
    output.mkdir(parents=True, exist_ok=True)
    tables = []
    for c, points in data(source, site, download).items():
        tables.append(stats(points))
        payload = cloud(points, delta)
        print(site, c, len(points), "returns", len(payload)//6, "glyphs", flush=True)
        (output / f"cloud-{c}.z").write_bytes(zlib.compress(payload, 9))
    (output / "surface-stats.z").write_bytes(zlib.compress(np.stack(tables).tobytes(), 9))


if __name__ == "__main__":
    a = argparse.ArgumentParser(description=__doc__)
    a.add_argument("input", type=Path)
    a.add_argument("output", type=Path)
    a.add_argument("--download", action="store_true", help="Fetch missing tiles")
    a.add_argument("--site", default="garden", help="Site ID in tiles.csv, or all")
    args = a.parse_args()
    with Path(__file__).with_name("tiles.csv").open() as f:
        sites = list(dict.fromkeys(row["site"] for row in csv.DictReader(f)))
    for site in sites if args.site == "all" else [args.site]:
        produce(args.input, args.output, site, args.download)
