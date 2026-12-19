#!/usr/bin/env python3
"""Pack NOAA ETOPO 2022 elevation subsets for a small offline display."""
import argparse
from pathlib import Path
import struct

import numpy as np
from osgeo import gdal

URL = ("https://www.ngdc.noaa.gov/mgg/global/relief/ETOPO2022/data/15s/"
       "15s_surface_elev_gtif/ETOPO_2022_v1_15s_{tile}_surface.tif")
REGIONS = (
    ("N45W135", (-122.80, 36.28, -121.68, 37.08)),
    ("N45W075", (-74.15, 38.65, -71.65, 40.60)),
)
WIDTH, HEIGHT = 144, 112


def main():
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("output", type=Path)
    p.add_argument("--tiles", type=Path, help="offline input folder with {tile}.tif names")
    args = p.parse_args()
    gdal.UseExceptions()
    gdal.SetConfigOption("GDAL_DISABLE_READDIR_ON_OPEN", "EMPTY_DIR")
    output = bytearray(struct.pack("<4sHH", b"ET01", WIDTH, HEIGHT))
    for tile, extent in REGIONS:
        source = str(args.tiles / (tile + ".tif")) if args.tiles else "/vsicurl/" + URL.format(tile=tile)
        original = gdal.Open(source)
        _, dx, _, _, _, dy = original.GetGeoTransform()
        if abs(dx - 1/240) > 1e-9 or abs(dy + 1/240) > 1e-9:
            raise ValueError(f"{tile}: unexpected source pixel spacing")
        data = gdal.Warp("", original, format="MEM", dstSRS="EPSG:4326",
                         outputBounds=extent, width=WIDTH, height=HEIGHT, resampleAlg="average",
                         outputType=gdal.GDT_Float32, dstNodata=-99999).ReadAsArray()
        if not np.all(np.isfinite(data)) or np.any((data < -10000) | (data > 9000)):
            raise ValueError(f"{tile}: missing or invalid elevation cells")
        rounded = np.rint(data).astype("<i2")
        print(tile, int(rounded.min()), int(rounded.max()), flush=True)
        output.extend(rounded.tobytes())
    args.output.write_bytes(output)


if __name__ == "__main__":
    main()
