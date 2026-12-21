"""Clip Natural Earth 1:10m (v5.1.1) land to Cascadia or Harbor Basin."""
import argparse
import hashlib
import io
from pathlib import Path
import zipfile

import shapefile
from shapely.geometry import box, shape

SECTORS = [(-125.25, 47.95, -121.85, 49.60, 0.0035)]
HARBOR = [(19.5, 58.4, 28.7, 61.8, 0.005)]
digest = "e547d749445eaa0964aba76738090ec88f5e63c4585122170f98c67a7ea922dc"

def rings(geom):
    if geom.geom_type == "Polygon":
        yield geom.exterior.coords
        yield from (r.coords for r in geom.interiors)
    elif hasattr(geom, "geoms"):
        for g in geom.geoms:
            yield from rings(g)

def make(src, out, sectors=SECTORS):
    data = src.read_bytes()
    if hashlib.sha256(data).hexdigest() != digest:
        raise ValueError("use the pinned Natural Earth 5.1.1 land archive")
    with zipfile.ZipFile(io.BytesIO(data)) as z:
        reader = shapefile.Reader(shp=io.BytesIO(z.read("ne_10m_land.shp")),
                                  shx=io.BytesIO(z.read("ne_10m_land.shx")))
        polygons = [shape(part.__geo_interface__) for part in reader.iterShapes()]
    with out.open("w", newline="\n") as dst:
        for west, south, east, north, epsilon in sectors:
            crop = box(west, south, east, north)
            dst.write("#\n")
            for land in polygons:
                if not land.intersects(crop):
                    continue
                section = land.intersection(crop).simplify(epsilon, preserve_topology=True)
                for ring in rings(section):
                    dst.write(" ".join(f"{round(x * 10000)},{round(y * 10000)}" for x, y in ring) + "\n")

if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("archive", type=Path)
    parser.add_argument("destination", type=Path)
    parser.add_argument("--harbor", action="store_true")
    args = parser.parse_args()
    make(args.archive, args.destination, HARBOR if args.harbor else SECTORS)
