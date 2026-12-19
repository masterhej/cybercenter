#!/usr/bin/env python3
"""Prepare two historical Marine Cadastre annual AIS coverage plates.

Run with Python GDAL and NumPy. Reads only COG windows over HTTPS.
Each output bin is the maximum of the valid source-cell counts inside it,
not the number of unique vessels or the total crossings of the larger bin.
"""
import argparse
import math
import pathlib
import struct

import numpy as np
from osgeo import gdal

PRODUCT = ("https://ocmgeodatastor1.blob.core.windows.net/marinecadastre/"
           "ais/aistransit/ais-transit-count-{year}.tif")
YEARS = (2023, 2024)
SECTORS = ((-120.0, 32.0, -116.0, 35.0), (-75.0, 39.5, -71.0, 42.0))
WIDTH, HEIGHT = 160, 100


def collect(source, bounds):
    actual = source.GetSpatialRef()
    # NOAA's MapServer explicitly declares WKID 3857. Its TIFFs name
    # Pseudo-Mercator but lack a CRS authority code; certain GDAL versions
    # therefore resolve that legacy GeoTIFF encoding to ellipsoidal Mercator.
    if actual.GetName() != "WGS 84 / Pseudo-Mercator":
        raise ValueError("unexpected NOAA source projection")
    x0, dx, rx, y0, ry, dy = source.GetGeoTransform()
    if (dx, dy, rx, ry) != (100.0, -100.0, 0.0, 0.0):
        raise ValueError("unexpected NOAA source cell geometry")
    west, south, east, north = bounds
    mercator = lambda lat: 6378137 * math.asinh(math.tan(math.radians(lat)))
    rad = lambda lon: 6378137 * math.radians(lon)
    left = math.floor((rad(west) - x0) / dx)
    right = math.ceil((rad(east) - x0) / dx)
    top = math.floor((mercator(north) - y0) / dy)
    bottom = math.ceil((mercator(south) - y0) / dy)
    if not (0 <= left < right <= source.RasterXSize
            and 0 <= top < bottom <= source.RasterYSize):
        raise ValueError("map sector outside source grid")
    band = source.GetRasterBand(1)
    if band.GetNoDataValue() != 0 or band.DataType != gdal.GDT_UInt32:
        raise ValueError("unexpected NOAA source nodata marker or type")

    cols = x0 + dx * (np.arange(left, right) + 0.5)
    rows = y0 + dy * (np.arange(top, bottom) + 0.5)
    lon = np.rad2deg(cols / 6378137)
    lat = np.rad2deg(np.arctan(np.sinh(rows / 6378137)))
    bx = np.floor((lon - west) / (east - west) * WIDTH).astype(int)
    by = np.floor((north - lat) / (north - south) * HEIGHT).astype(int)
    good_x, good_y = (bx >= 0) & (bx < WIDTH), (by >= 0) & (by < HEIGHT)
    plate = np.zeros((HEIGHT, WIDTH), dtype=np.uint32)
    tile_rows = 256
    for start in range(0, bottom - top, tile_rows):
        count = min(tile_rows, bottom - top - start)
        data = band.ReadAsArray(left, top + start, right - left, count)
        section = slice(start, start + count)
        keep = good_y[section]
        np.maximum.at(
            plate,
            (by[section][keep, None], bx[None, good_x]),
            data[keep, :][:, good_x],
        )
    return plate


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("output", type=pathlib.Path)
    parser.add_argument("--source", default="/vsicurl/" + PRODUCT,
                        help="GDAL path template containing {year}")
    args = parser.parse_args()
    gdal.UseExceptions()
    gdal.SetConfigOption("GDAL_DISABLE_READDIR_ON_OPEN", "EMPTY_DIR")
    payload = bytearray(struct.pack("<4sHHHH", b"AIS1", WIDTH, HEIGHT,
                                    len(YEARS), len(SECTORS)))
    for year in YEARS:
        source = gdal.Open(args.source.format(year=year))
        for index, bounds in enumerate(SECTORS):
            plate = collect(source, bounds)
            if not np.any(plate > 0):
                raise ValueError("NOAA source window has no valid cells")
            print(year, index, np.count_nonzero(plate), int(plate.max()), flush=True)
            payload.extend(plate.astype("<u4").tobytes())
    args.output.write_bytes(payload)


if __name__ == "__main__":
    main()
