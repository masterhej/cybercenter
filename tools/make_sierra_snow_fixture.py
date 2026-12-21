"""Rebuild the regional snow replays from NRCS SNOTEL and USGS 3DEP."""
import argparse
import csv
import hashlib
import io
import json
import math
import struct
from datetime import date, timedelta
from decimal import Decimal
from pathlib import Path
from urllib.request import urlopen

from PIL import Image

FIRST = date(2021, 10, 1)
DAYS = 730
METADATA = "https://wcc.sc.egov.usda.gov/awdbRestApi/services/v1/stations?stationTriplets=*:*:SNTL"
REPORT = ("https://wcc.sc.egov.usda.gov/reportGenerator/view_csv/customSingleStationReport/daily/"
          "{}%7Cid=%22%22%7Cname/2021-10-01,2023-09-30/WTEQ::value,SNWD::value")
TERRAIN = ("https://elevation.nationalmap.gov/arcgis/rest/services/3DEPElevation/ImageServer/"
           "exportImage?bbox={}&bboxSR=4326&imageSR=4326&size=192%2C192&format=tiff"
           "&pixelType=F32&interpolation=RSP_BilinearInterpolation&f=image")

# ID, name, states, requested WGS84 bbox, shared chart ceilings, SNOTEL IDs, card labels.
# Order the stations around the initial view to follow the four callout lines.
REGIONS = [
    ("sierra", "Sierra Nevada", "California & Nevada", (-121.1, 37.8, -118.9, 39.65),
     (80, 200), (428, 652, 462, 846), ("CSS LAB", "MT ROSE", "EBBETTS", "VA LAKES")),
    ("washington", "Washington Cascades", "Washington", (-122.6, 46, -120.6, 48),
     (90, 180), (777, 908, 791, 679), ("SPIRIT", "ALPINE", "STEVENS", "PARADISE")),
    ("oregon", "Oregon Cascades", "Oregon", (-123.2, 43.5, -121.2, 45.5),
     (70, 180), (529, 584, 651, 815), ("HOLLAND", "LITTLE", "MT HOOD", "3 CREEKS")),
    ("rockies", "Colorado Rockies", "Colorado", (-107.4, 38.5, -105.4, 40.5),
     (60, 160), (737, 709, 322, 842), ("SCHOFIELD", "RABBIT", "BEAR LK", "VAIL")),
    ("sanjuan", "San Juan Mountains", "Colorado", (-108.5, 36.9, -106.7, 38.7),
     (50, 160), (905, 589, 874, 713), ("MANCOS", "LONE", "WOLF CR", "RED MTN")),
    ("utah", "Wasatch & Uintas", "Utah", (-112, 39.8, -110, 41.8),
     (80, 200), (766, 634, 521, 435), ("SNOWBIRD", "CRISTO", "HEWINTA", "DANIELS")),
    ("alaska", "Southcentral Alaska", "Alaska", (-151, 60, -148.5, 62.5),
     (50, 140), (966, 1070, 1091, 954), ("KENAI", "HILLSIDE", "INDEP", "TURNAGAIN")),
    ("yellowstone", "Greater Yellowstone", "Montana & Wyoming", (-111.5, 43.5, -109.2, 45.8),
     (40, 120), (577, 924, 326, 822), ("LEWIS", "W YELLOW", "BEARTOOTH", "TOGWOTEE")),
    ("idaho", "Central Idaho", "Idaho", (-115.9, 43.3, -113.9, 45.3),
     (50, 160), (830, 439, 627, 490), ("TRINITY", "DEADWOOD", "MILL CR", "GALENA")),
    ("montana", "Glacier to Missoula", "Montana", (-115, 46.7, -112.8, 48.9),
     (50, 120), (510, 613, 646, 783), ("HAND CR", "MANY GL", "MOSS", "SLEEPING")),
    ("arizona", "Rim & White Mountains", "Arizona", (-111, 33.1, -108.5, 35.6),
     (30, 60), (519, 1271, 310, 511), ("HEBER", "HAWLEY", "BALDY", "HANNAGAN")),
    ("newmexico", "Northern New Mexico", "New Mexico", (-107, 35, -105, 37),
     (30, 80), (708, 532, 1168, 922), ("QUEMAZON", "HOPEWELL", "TAOS", "SANTA FE")),
    ("nevada", "Great Basin", "Nevada", (-117, 39, -114.4, 41.6),
     (50, 140), (417, 1136, 527, 443), ("CORRAL", "TOE JAM", "HOLE MTN", "DIAMOND")),
    ("blackhills", "Eastern WY & Black Hills", "Wyoming & South Dakota", (-106.75, 41.8, -103.25, 45.3),
     (20, 80), (389, 982, 920, 872), ("CASPER", "COLE", "N RAPID", "WINDY")),
]


def report_rows(text, site):
    assert f"SNOTEL {site}:" in text or f"({site})" in text
    rows = csv.reader(line for line in text.splitlines() if line and not line.startswith("#"))
    headings = next(rows)
    assert headings[0] == "Date" and all("Start of Day" in h for h in headings[1:])
    assert "Snow Water Equivalent (in)" in headings[1] and "Snow Depth (in)" in headings[2]
    return rows


def snow(text, site, limits, writer):
    n = 0
    for d, swe, depth in report_rows(text, site):
        assert date.fromisoformat(d) == FIRST + timedelta(days=n)
        for value, limit in zip((swe, depth), limits):
            assert not value or 0 <= Decimal(value) <= limit
        writer.writerow((site, d, swe, depth))
        n += 1
    assert n == DAYS


def terrain(blob, bounds):
    with Image.open(io.BytesIO(blob)) as src:
        assert src.mode == "F" and src.size == (192, 192)
        dx, dy, _ = src.tag_v2[33550]
        _, _, _, west, north, _ = src.tag_v2[33922]
        w, s, e, n = bounds
        span = e - w
        assert math.isclose(west, w) and math.isclose(north, (s+n+span)/2)
        assert all(math.isclose(step * 192, span) for step in (dx, dy))
        data = src.load()
        pixels = []
        for y in range(0, 192, 2):
            for x in range(0, 192, 2):
                g = [data[x+i, y+j] for i in range(2) for j in range(2)]
                assert all(math.isfinite(z) and -500 < z < 4500 for z in g)
                pixels.append(round(sum(g) / 4))
        return struct.pack(f"<{len(pixels)}h", *pixels), (west, north, span)


def export(raw, out, download):
    hashes = []

    def read(name, url):
        path = raw / name
        if download and not path.exists():
            with urlopen(url, timeout=60) as src:
                path.write_bytes(src.read())
        blob = path.read_bytes()
        hashes.append(f"{hashlib.sha256(blob).hexdigest()}  {name}")
        return blob

    raw.mkdir(parents=True, exist_ok=True)
    out.mkdir(parents=True, exist_ok=True)
    stations = {st["stationId"]: st for st in json.loads(read("all.json", METADATA))
                if st["operator"] == "NRCS"}
    reports = io.StringIO()
    writer = csv.writer(reports, lineterminator="\n")
    writer.writerow(("station_id", "station_date", "swe_in", "snow_depth_in"))
    dem = bytearray()
    places = ["// Generated by tools/make_sierra_snow_fixture.py.",
              "pub(crate) const PLACES: &[crate::places::Place] = &["]
    areas = ["const AREAS: &[Area] = &["]
    for key, title, states, bbox, limits, ids, labels in REGIONS:
        url = TERRAIN.format("%2C".join(f"{v:g}" for v in bbox))
        tile, (west, north, span) = terrain(read(key + ".tif", url), bbox)
        dem.extend(tile)
        areas.append(f"    Area {{ west: {west:g}f64, north: {north:g}f64, span: {span:g}f64, "
                     f"limits: [{limits[0]}., {limits[1]}.], sites: [")
        aliases = []
        for site, short in zip(ids, labels, strict=True):
            st = stations[str(site)]
            report = read(f"{site}.csv", REPORT.format(st["stationTriplet"]))
            snow(report.decode(), site, limits, writer)
            name = "CENTRAL SIERRA SNOW LAB" if site == 428 else st["name"].upper()
            aliases.append(f"{st['stateCode']} {site} {st['name']}")
            lon, lat = st["longitude"], st["latitude"]
            if key == "sierra":  # Preserve the original station page resolution.
                lon, lat = (round(v*60)/60 for v in (lon, lat))
            assert west < lon < west+span and north-span < lat < north
            areas.append(f'        Site {{ id: "{site}", name: {json.dumps(name)}, short: "{short}", '
                         f'alt_ft: {int(st["elevation"])}, lon: {lon}, lat: {lat} }},')
        areas.append("    ] },")
        places.append(f'    crate::places::Place::new("{key}", "{title}", "{states}, USA", '
                      f'"4 SNOTEL sites / SWE & snow depth / WY 2022-23", URL)\n'
                      f'        .coords({north-span/2:.4f}, {west+span/2:.4f})'
                      f'.aliases({json.dumps(" ".join(aliases))}),')
    (out / "stations.rs").write_text("\n".join(places + ["];",""] + areas + ["];",""]))
    (out / "sierra-snotel-daily.csv").write_text(reports.getvalue())
    (out / "sierra-3dep-96.i16le").write_bytes(dem)
    (out / "sources.sha256").write_text("\n".join(hashes)+"\n")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("raw", type=Path)
    parser.add_argument("out", type=Path)
    parser.add_argument("--download", action="store_true", help="Fetch missing source files")
    export(**vars(parser.parse_args()))
