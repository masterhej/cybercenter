"""Clip Natural Earth 1:10m land, lakes and rivers to all AIS chart extents."""
import argparse
import hashlib
from pathlib import Path

import shapefile
from shapely import STRtree, box, get_parts, make_valid, union_all
from shapely.geometry import shape

from make_shipping_ais import FIXTURES, regions

DIGESTS = {
    "land": "e547d749445eaa0964aba76738090ec88f5e63c4585122170f98c67a7ea922dc",
    "lakes": "0803a06f9c3cb4671d89b68c48b142aad9366ba40f665245e12a913fbc61722a",
    "rivers_lake_centerlines": "ded71b01870855ccfe19b51f2ec14c9bb48fae23c0e9f3c11974d426433b5c38",
}


def dataset(folder, key):
    src = folder / f"ne_10m_{key}.zip"
    if hashlib.sha256(src.read_bytes()).hexdigest() != DIGESTS[key]:
        raise ValueError(f"Unexpected Natural Earth archive: {src}")
    return shapefile.Reader(str(src))


def shapes(folder, key):
    with dataset(folder, key) as reader:
        features = (shape(s.__geo_interface__) for s in reader.iterShapes())
        return STRtree([part for f in features for part in get_parts(f)])


def rivers(folder):
    result = {}
    named = {"Columbia": "columbia", "Mississippi": "mississippi", "St. Clair": "huron-erie",
             "Delaware": "delaware", "Saint Johns": "jacksonville"}
    with dataset(folder, "rivers_lake_centerlines") as reader:
        for record in reader.iterRecords(fields=["name"]):
            if record.name in named:
                line = shape(reader.shape(record.oid).__geo_interface__)
                result.setdefault(named[record.name], []).append(line)
    return result


def parts(geometry, target):
    if geometry.is_empty:
        return
    if geometry.geom_type == target:
        yield geometry
    elif hasattr(geometry, "geoms"):
        for feature in geometry.geoms:
            yield from parts(feature, target)


def cropped(tree, boundary):
    hits = sorted(tree.query(boundary))
    pieces = [tree.geometries[i] for i in hits]
    return union_all([(g if g.is_valid else make_valid(g)).intersection(boundary) for g in pieces])


def chart_bounds(rect, harbor):
    if not harbor:
        return box(*rect)
    # Margin beyond the fixes. Basin::chart_edges masks these cut lines.
    west, south, east, north = rect
    dx, dy = (east - west) / 4, (north - south) / 2
    return box(west - dx, south - dy, east + dx, north + dy)


def path(line):
    return " ".join(f"{round(x*10000)},{round(y*10000)}" for x, y in line.coords) + "\n"


def charts(path_out, group, land, lakes, lines):
    with path_out.open("w", newline="\n") as dst:
        for name, _, rect in regions(group):
            crop = chart_bounds(rect, group == "BASINS")
            coast = cropped(land, crop).difference(cropped(lakes, crop))
            epsilon = min(0.016, (rect[2] - rect[0]) / 680)
            polygons = list(parts(coast.simplify(epsilon), "Polygon"))
            if not polygons:
                raise ValueError(f"Missing coast for {name}")
            dst.write("#\n")
            for polygon in polygons:
                dst.write(path(polygon.exterior))
                for hole in polygon.interiors:
                    dst.write(path(hole))
            for river in lines.get(name, []):
                for line in parts(river.intersection(crop).simplify(epsilon / 2), "LineString"):
                    dst.write(">" + path(line))


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("inputs", type=Path)
    parser.add_argument("--output", type=Path, default=FIXTURES)
    args = parser.parse_args()
    layers = shapes(args.inputs, "land"), shapes(args.inputs, "lakes"), rivers(args.inputs)
    charts(args.output / "coasts.txt", "SECTORS", *layers)
    charts(args.output / "harbor-coast.txt", "BASINS", *layers)
