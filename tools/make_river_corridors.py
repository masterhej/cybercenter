"""Build offline USGS paired river archives. See providers/fixtures/merced/README.md."""
import argparse
import csv
from datetime import date, timedelta
from decimal import Decimal
import hashlib
import io
import json
import math
from pathlib import Path
import struct
import urllib.parse
import urllib.request
import zlib

from PIL import Image


API = "https://api.waterdata.usgs.gov/ogcapi/v1/collections/"
DEM = "https://elevation.nationalmap.gov/arcgis/rest/services/3DEPElevation/ImageServer/"
# Gauge order is shared with the display. Each archive includes both IDs
# so a stale fixture or transposition fails validation when decoded.
PAIRS = """
yellowstone 06191500 06192500
grand-canyon 09380000 09402500
glenwood 09070500 09085100
snake 13011000 13013650
columbia 12436500 12438000
willamette 14171600 14174000
virgin 09406000 09408150
kenai 15258000 15266110
halawa 16226200 16226400
manati 50031000 50035000
winooski 04286000 04290500
rio-grande 08374550 08375300
guadalupe 08165500 08166200
missouri 06893000 06894650
platte 06768000 06770200
st-paul 05331000 05331580
st-louis 05587450 07010000
wisconsin 05404000 05407000
cuyahoga 04206425 04208000
french-broad 03451500 03453500
cumberland 03431500 03431790
ohio 03292494 03294500
maumee 04182900 04183000
chattahoochee 02335000 02336000
suwannee 02319500 02320500
hudson 01318500 01327750
delaware 01434000 01438500
susquehanna 01538700 01540500
potomac 01638500 01646500
connecticut 01172010 01184000
kennebec 01042500 01046500
kanawha 03193000 03198000
""".strip().splitlines()
DAYS = [date(year, 4, 1) + timedelta(days=i) for year in (2022, 2023) for i in range(122)]
FLAGS = {
    (): "",
    ("ESTIMATED",): "EST",
    ("REVISED",): "REV",
    ("ESTIMATED", "REVISED"): "EST_REV",
    ("EQUIP", "ESTIMATED"): "EST_EQUIP",
    ("FORCEINTERPOLATION",): "INTERP",
}


def source(args, name, url):
    path = args.raw / name
    if args.download and not path.exists():
        with urllib.request.urlopen(url, timeout=90) as response:
            path.write_bytes(response.read())
    return path.read_bytes()


def features(data):
    doc = json.loads(data)
    assert not any(link["rel"] == "next" for link in doc["links"])
    assert doc["numberReturned"] == len(doc["features"])
    return doc["features"]


def stations(args, sites):
    url = API + "monitoring-locations/items?id=" + ",".join(sites) + "&limit=100&f=json"
    data = source(args, "stations.json", url)
    points = {}
    for site in features(data):
        p = site["properties"]
        assert p["agency_code"] == "USGS" and p["site_type_code"] == "ST"
        assert site["geometry"]["type"] == "Point"
        points[p["id"]] = site["geometry"]["coordinates"]
    assert set(points) == set(sites)
    return points


def bounds(points):
    # Leave ~1/6 at either end of the longer gauge separation. Round
    # the centre once so that the GeoTIFF pixels stay square in degrees.
    (x, y), (u, v) = points
    width = math.ceil(max(3 * abs(y - v), 1.5 * abs(x - u)) * 1000) / 1000
    lon, lat = round((x + u) / 2, 6), round((y + v) / 2, 6)
    return lon - width / 2, lat - width / 4, lon + width / 2, lat + width / 4


def terrain(args, name, box):
    coords = urllib.parse.quote(",".join(f"{p:.6f}" for p in box))
    url = (DEM + "exportImage?bbox=" + coords + "&bboxSR=4326&imageSR=4326&size=240%2C120"
           "&format=tiff&pixelType=F32&interpolation=RSP_BilinearInterpolation&f=image")
    buf = source(args, name + ".tif", url)
    with Image.open(io.BytesIO(buf)) as image:
        assert image.mode == "F" and image.size == (240, 120)
        keys = image.tag_v2[34735]
        assert (2048, 0, 1, 4326) in zip(*[iter(keys[4:])] * 4)
        dx, dy, _ = image.tag_v2[33550]
        _, _, _, west, north, _ = image.tag_v2[33922]
        extents = (west, north - 120 * dy, west + 240 * dx, north)
        assert all(abs(a - b) < 1e-9 for a, b in zip(extents, box))
        pixels = image.load()
        z = []
        for y in range(0, 120, 2):
            for x in range(0, 240, 2):
                block = [pixels[x + i, y + j] for i in (0, 1) for j in (0, 1)]
                assert all(-100 < p < 6500 for p in block)
                z.append(round(sum(block) / 4))
    return struct.pack("<7200h", *z), hashlib.sha256(buf).hexdigest()


def readings(data, sites):
    table = {}
    for item in features(data):
        p = item["properties"]
        site = p["monitoring_location_id"]
        assert item["geometry"]["coordinates"] == sites[site]
        assert (p["parameter_code"], p["statistic_id"], p["unit_of_measure"]) == (
            "00060", "00003", "ft^3/s"
        )
        day = date.fromisoformat(p["time"])
        if day not in DAYS:
            continue
        assert (site, day) not in table and p["approval_status"] == "Approved"
        q = Decimal(p["value"])
        assert q.is_finite() and 0 <= q < 1_000_000
        table[site, day] = (p["value"], FLAGS[tuple(sorted(p["qualifier"] or ()))])
    return table


def export(args, name, sites):
    url = (API + "daily/items?monitoring_location_id=" + ",".join(sites) +
           "&parameter_code=00060&statistic_id=00003&limit=1000&f=json&time=2022-04-01%2F2023-07-31")
    data = source(args, name + ".json", url)
    rows = readings(data, sites)
    box = bounds(sites.values())
    dem, dem_hash = terrain(args, name, box)
    text = io.StringIO()
    writer = csv.writer(text, lineterminator="\n")
    west, _, east, north = box
    writer.writerow([west, north, east - west, *sum(sites.values(), [])])
    writer.writerow(["station", "date", "mean_cfs", "usgs_qualifier"])
    for site in sites:
        for day in DAYS:
            writer.writerow([site[5:], day, *rows.get((site, day), ("", ""))])
    # Separate low and high bytes for lossless compression of broad plateaus.
    packed = zlib.compress(dem[::2] + dem[1::2] + text.getvalue().encode("ascii"), 9)
    (args.output / (name + ".z")).write_bytes(packed)
    return [name, *sites, *(f"{p:.6f}" for p in box), len(rows),
            hashlib.sha256(data).hexdigest(), dem_hash]


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("raw", type=Path)
    parser.add_argument("output", type=Path)
    parser.add_argument("--download", action="store_true", help="download missing originals")
    args = parser.parse_args()
    args.raw.mkdir(parents=True, exist_ok=True)
    args.output.mkdir(parents=True, exist_ok=True)
    pairs = {name: ("USGS-" + a, "USGS-" + b) for name, a, b in map(str.split, PAIRS)}
    points = stations(args, [site for pair in pairs.values() for site in pair])
    results = [export(args, name, {s: points[s] for s in pair}) for name, pair in pairs.items()]
    with (args.output / "corridors.csv").open("w", newline="") as handle:
        writer = csv.writer(handle, lineterminator="\n")
        writer.writerow(["id", "a", "b", "west", "south", "east", "north", "reports",
                         "daily_sha256", "terrain_sha256"])
        writer.writerows(results)


if __name__ == "__main__":
    main()
