#!/usr/bin/env python3
"""Build the Las Vegas Landsat 9 Collection 2 L2 surface temperature sample."""
import argparse
import json
from pathlib import Path
import struct
from urllib.request import urlopen

import numpy as np
from osgeo import gdal

HOST = "https://planetarycomputer.microsoft.com"
ITEMS = ("LC09_L2SP_039035_20240708_02_T1", "LC09_L2SP_039035_20240724_02_T1")
WEST, NORTH, STEP = 645000, 4021250, 250
WIDTH, HEIGHT = 200, 140
MISSING = -32768


def get_json(url):
    with urlopen(url, timeout=30) as res:
        return json.load(res)


def warp(item, token, key, dst_type, nodata):
    url = item["assets"][key]["href"] + "?" + token
    # First read the source on a common, aligned 25 m grid. Nearest neighbour
    # keeps individual integer QA fields intact. Aggregate in one common step.
    raster = gdal.Warp(
        "", "/vsicurl/" + url, format="MEM", dstSRS="EPSG:32611",
        outputBounds=(WEST, NORTH - STEP * HEIGHT, WEST + STEP * WIDTH, NORTH),
        xRes=25, yRes=25, resampleAlg="near", outputType=dst_type, dstNodata=nodata,
    )
    return raster.ReadAsArray()


def plate(item, token):
    temp = warp(item, token, "lwir11", gdal.GDT_UInt16, 0)
    flags = warp(item, token, "qa_pixel", gdal.GDT_UInt16, 1)
    err = warp(item, token, "qa", gdal.GDT_Int16, -9999)
    dist = warp(item, token, "cdist", gdal.GDT_Int16, -9999)
    # USGS: QA_PIXEL bits 0..5 identify fill, dilated cloud, high-confidence
    # cirrus/cloud/shadow and snow. ST_QA is 0.01 K, ST_CDIST is 0.01 km.
    good = (temp != 0) & ((flags & 63) == 0) & (err >= 0) & (err <= 300) & (dist >= 100)
    celsius = temp.astype(np.float64) * 0.00341802 + 149.0 - 273.15
    good &= (celsius > -70) & (celsius < 100)
    rows = (HEIGHT, STEP // 25, WIDTH, STEP // 25)
    support = good.reshape(rows).sum(axis=(1, 3))
    summed = np.where(good, celsius, 0).reshape(rows).sum(axis=(1, 3))
    values = np.full((HEIGHT, WIDTH), MISSING, dtype="<i2")
    ok = support >= 50
    values[ok] = np.rint(summed[ok] / support[ok] * 10).astype("<i2")
    return values


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("output", type=Path)
    args = parser.parse_args()
    gdal.UseExceptions()
    gdal.SetConfigOption("GDAL_DISABLE_READDIR_ON_OPEN", "EMPTY_DIR")
    token = get_json(HOST + "/api/sas/v1/token/landsateuwest/landsat-c2")["token"]
    payload = bytearray(struct.pack("<4sHH", b"ST01", WIDTH, HEIGHT))
    for ident in ITEMS:
        item = get_json(HOST + "/api/stac/v1/collections/landsat-c2-l2/items/" + ident)
        values = plate(item, token)
        valid = values[values != MISSING]
        if len(valid) < WIDTH * HEIGHT // 2:
            raise ValueError(f"{ident}: insufficient valid scene coverage")
        print(ident, item["properties"]["datetime"], len(valid), valid.min(), valid.max(),
              flush=True)
        payload.extend(values.tobytes(order="C"))
    args.output.write_bytes(payload)


if __name__ == "__main__":
    main()
