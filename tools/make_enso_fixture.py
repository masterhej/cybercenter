#!/usr/bin/env python3
"""Export verified monthly ERSSTv6 rectilinear grids; requires netCDF4/numpy."""
from pathlib import Path
import sys

import netCDF4 as nc
import numpy as np

src, dst = map(Path, sys.argv[1:])
dst.mkdir(parents=True, exist_ok=True)
lon = np.arange(126, 294, 2)
lat = np.arange(28, -30, -2)
months = [9, 10, 11, 12, 1, 2, 3]


def check(v):
    assert v.units in ("degC", "degree_Celsius", "degrees C")
    a = np.ma.asarray(v[:])
    return np.ma.masked_invalid(a).filled(np.nan)


def export(path, grid):
    assert grid.shape == (7, 29, 84)
    ok = np.isfinite(grid)
    assert np.all((grid[ok] > -2) & (grid[ok] < 36))
    out = np.full(grid.shape, -32768, dtype="<i2")
    out[ok] = np.rint(grid[ok] * 100).astype(np.int16)
    path.write_bytes(out.tobytes())


for y in (1997, 2015, 2023):
    with nc.Dataset(src / f"{y}-wide.nc") as d:
        assert np.array_equal(d["lat"][:], lat)
        assert np.array_equal(d["lon"][:], lon)
        t = d["time"]
        dates = nc.num2date(t[:], t.units, t.calendar)
        assert [(a.year, a.month, a.day) for a in dates] == [
            (y + (m < 9), m, 1) for m in months]
        export(dst / f"{y}.bin", check(d["sst"]))
with nc.Dataset(src / "climatology.nc") as d:
    assert d["time"].climo_period == "1991/01/01 - 2020/12/31"
    js = [list(d["lat"][:]).index(x) for x in lat]
    is_ = [list(d["lon"][:]).index(x) for x in lon]
    a = check(d["sst"])
    export(dst / "climatology.bin", a[np.ix_([m - 1 for m in months], js, is_)])
