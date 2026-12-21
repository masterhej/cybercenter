"""Rebuild regional GPS replays from NGL and Natural Earth. See the fixture README."""
import argparse
import csv
from datetime import timedelta
from hashlib import sha256
from io import BytesIO
import math
from pathlib import Path
import re
from tempfile import TemporaryDirectory
from urllib.request import urlopen
from zipfile import ZipFile
import zlib

import shapefile
from shapely.geometry import box, shape

from make_cascadia_gps_coast import digest as LAND_DIGEST, rings
from make_cascadia_gps_fixture import START, END, EPOCH, export

NGL = "https://geodesy.unr.edu/"
NE = "https://naturalearth.s3.amazonaws.com/10m_physical/"
LAKE_DIGEST = "0803a06f9c3cb4671d89b68c48b142aad9366ba40f665245e12a913fbc61722a"
# Map in decimal degrees, followed by grid spacing. Station order is also
# the display order. The second station opens by default.
GROUPS = [
    ("southcentral-alaska", "Southcentral Alaska", "Alaska",
     (-152.5, 59.61, -145.4, 61.99, 1.0),
     "KEN5 Kenai", "TSEA Anchorage", "CHI5 Cape Hinchinbrook", "POT5 Potato Point"),
    ("oregon", "Oregon and Columbia", "Oregon / Washington",
     (-124.92, 43.84, -120.59, 46.16, 0.5),
     "NEWP Newport", "CORV Corvallis", "GWN5 Appleton", "REDM Redmond"),
    ("sf-bay", "San Francisco Bay", "California",
     (-123.39, 37.00, -121.56, 38.10, 0.25),
     "FARB Farallon Islands", "BRIB Briones", "PPT5 Pigeon Point", "LUTZ San Jose"),
    ("los-angeles", "Los Angeles", "California",
     (-118.72, 33.60, -117.48, 34.38, 0.2),
     "CSN1 Northridge", "JPLM JPL Mesa", "CLAR Claremont", "PVEP Palos Verdes"),
    ("texas-gulf", "Texas Gulf Coast", "Texas",
     (-98.60, 27.40, -93.80, 30.73, 0.5),
     "TXAU Austin", "TXHU Houston", "ARP7 Aransas Pass", "GAL7 Galveston"),
    ("northern-gulf", "Northern Gulf", "Texas / Louisiana / Mississippi",
     (-96.95, 29.1, -88.25, 33.3, 1.0),
     "PATT Palestine", "ENG5 English Turn", "VIC5 Vicksburg", "NDBC Stennis"),
    ("superior", "Lake Superior", "Wisconsin / Michigan",
     (-93.60, 43.55, -85.0, 48.27, 1.0),
     "STP5 St Paul 5 WI", "WIS5 Wisconsin Point", "KEW5 Upper Keweenaw", "STB5 Sturgeon Bay"),
    ("michigan-huron", "Michigan and Huron", "Wisconsin / Michigan",
     (-89.5, 41.87, -81.58, 46.31, 1.0),
     "MIL1 Milwaukee", "CHB5 Cheboygan", "SAG5 Saginaw", "DET5 Detroit"),
    ("carolinas", "South Atlantic", "Georgia / Carolinas",
     (-82.78, 31.5, -75.7, 35.44, 1.0),
     "SAV5 Savannah 5 GA", "CHA1 Charleston", "COLA Columbia", "FMC1 Fort Macon"),
    ("chesapeake", "Chesapeake Bay", "Maryland / Delaware",
     (-77.54, 38.29, -75.04, 39.46, 0.25),
     "GAIT Gaithersburg", "USNA Annapolis", "HNPT Horn Point", "DNRC Dover"),
    ("new-york-bight", "New York Bight", "Delaware / New Jersey / New York",
     (-76.01, 39.28, -72.29, 41.15, 0.5),
     "RED5 Reedy Point", "SHK5 Sandy Hook", "NJI2 Newark", "MOR5 Moriches"),
    ("new-england", "New England", "Maine / Massachusetts",
     (-72.55, 42.27, -67.16, 45.27, 0.5),
     "WES2 Westford", "BRU5 Brunswick", "BARH Bar Harbor", "ORO1 Orono"),
]


def source(args, name, url):
    path = args.raw / name
    if args.download and not path.exists():
        with urlopen(url, timeout=60) as response:
            path.write_bytes(response.read())
    return path.read_bytes()


def shapes(args, kind, digest):
    name = "ne_10m_" + kind
    archive = source(args, name + ".zip", NE + name + ".zip")
    if sha256(archive).hexdigest() != digest:
        raise ValueError(f"Expected pinned Natural Earth {kind} file")
    with ZipFile(BytesIO(archive)) as f:
        reader = shapefile.Reader(shp=BytesIO(f.read(name + ".shp")),
                                  shx=BytesIO(f.read(name + ".shx")))
        return [shape(item.__geo_interface__) for item in reader.iterShapes()]


def coast(land, lakes, bounds):
    west, south, east, north, _ = bounds
    crop = box(west, south, east, north)
    tolerance = (east - west) / 1450
    water = [lake for lake in lakes if lake.intersects(crop)]
    lines = []
    for polygon in land:
        if not polygon.intersects(crop):
            continue
        visible = polygon.intersection(crop)
        for lake in water:
            visible = visible.difference(lake)
        for ring in rings(visible.simplify(tolerance, preserve_topology=True)):
            lines.append(" ".join(f"{round(x * 10000)},{round(y * 10000)}" for x, y in ring))
    assert lines
    return ("\n".join(lines) + "\n").encode("ascii")


def steps(args):
    url = NGL + "NGLStationPages/steps.txt"
    excluded = set()
    for row in source(args, "steps.txt", url).decode("ascii").splitlines():
        fields = row.split()
        if len(fields) < 2:
            continue
        stamp = fields[1]
        if stamp.startswith(("99JUL", "99AUG", "99SEP")) or "99OCT01" <= stamp <= "99OCT15":
            excluded.add(fields[0])
    return excluded


def site_data(args, code):
    name = f"{code}.NA.tenv3"
    path = "gps_timeseries/IGS20/tenv3/NA/" + name
    page = source(args, code + ".sta", NGL + f"NGLStationPages/stations/{code}.sta")
    assert path.encode("ascii") in page
    source(args, code + ".atr", NGL + f"NGLStationPages/attributions/{code}.atr")
    doi = re.search(r'href="https?://doi.org/(10\.[^"]+)"', page.decode("utf-8", "ignore"))
    data = source(args, name, NGL + path)
    rows = []
    for raw in data.splitlines()[1:]:
        fields = raw.split()
        when = EPOCH + timedelta(days=int(fields[3]))
        if START <= when <= END:
            assert len(fields) == 23 and fields[0] == code.encode("ascii")
            month = ("JUL", "AUG", "SEP", "OCT")[when.month - 7]
            assert fields[1].decode("ascii") == f"99{month}{when.day:02}"
            assert all(0 < float(x) < 9.99999 for x in fields[14:17])
            rows.append(raw)
    assert 90 <= len(rows) <= 107
    # Use the first observed location for map geometry, rounded to 5 decimals.
    coords = [tuple(map(float, row.split()[20:22])) for row in rows]
    lat, lon = coords[0]
    assert all(abs(y - lat) < 0.0001 and abs(x - lon) < 0.0001 for y, x in coords)
    assert len({row.split()[6] for row in rows}) == 1
    digest = sha256(b"\n".join(rows) + b"\n").hexdigest()
    return round(lat, 5), round(lon, 5), len(rows), digest, doi[1] if doi else ""


def region(args, group, outlines, excluded, manifest):
    key, name, region, bounds, *stations = group
    west, south, east, north, step = bounds
    assert (north - south) / ((east - west) * math.cos(math.radians((south + north) / 2))) < 2.1 / 2.6
    lines = [f'    ("{key}", "{name}", "{region}", [{west}, {south}, {east}, {north}, {step}],']
    ids = []
    for station in stations:
        code, label = station.split(" ", 1)
        assert code not in excluded and code not in ids
        ids.append(code)
        lat, lon, count, digest, doi = site_data(args, code)
        assert west < lon < east and south < lat < north
        manifest.writerow([key, code, label, lat, lon, count, digest, doi])
        lines.append(f'        ("{code}", "{label.upper()}", {lat:.5f}, {lon:.5f}),')
    lines.append("    ),")
    with TemporaryDirectory() as temp:
        csv_file = Path(temp) / "positions.csv"
        export(args.raw, csv_file, ids)
        csv_data = csv_file.read_bytes()
    for suffix, content in (("daily", csv_data), ("coast", coast(*outlines, bounds))):
        (args.out / f"{key}.{suffix}.z").write_bytes(zlib.compress(content, 9))
    return "\n".join(lines)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("raw", type=Path)
    parser.add_argument("out", type=Path)
    parser.add_argument("--download", action="store_true", help="download uncached source files")
    args = parser.parse_args()
    args.raw.mkdir(exist_ok=True, parents=True)
    args.out.mkdir(exist_ok=True, parents=True)
    excluded = steps(args)
    maps = (shapes(args, "land", LAND_DIGEST), shapes(args, "lakes", LAKE_DIGEST))
    catalog = ["// Generated by tools/make_cascadia_gps_regions.py", "regions! {"]
    with (args.out / "regions.csv").open("w", newline="") as f:
        writer = csv.writer(f, lineterminator="\n")
        writer.writerow(["group", "station", "location", "lat", "lon", "days", "tenv3_window_sha256", "station_doi"])
        for group in GROUPS:
            catalog.append(region(args, group, maps, excluded, writer))
    catalog.append("}")
    (args.out / "regions.in").write_bytes(("\n".join(catalog) + "\n").encode("ascii"))


if __name__ == "__main__":
    main()
