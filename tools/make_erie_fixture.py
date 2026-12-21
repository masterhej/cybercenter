#!/usr/bin/env python3
"""Rebuild the Great Lakes storm replay from NOAA CO-OPS, without interpolation."""
import argparse
import csv
from datetime import datetime, timedelta
from hashlib import sha256
import json
from pathlib import Path
from urllib.parse import urlencode
from urllib.request import urlopen

# Readout shows the fourth station minus the first at the same UTC instant.
LAKES = {
    "Erie": ("9063085", "9063063", "9063053", "9063020"),
    "Superior": ("9099064", "9099090", "9099018", "9099004"),
    "Michigan": ("9087077", "9087044", "9087096", "9087031"),
    "Huron": ("9075080", "9075099", "9075065", "9075014"),
    "Ontario": ("9052076", "9052058", "9052030", "9052000"),
}
# These product queries returned an explicit "No data" message for this period.
NO_WIND = {"9099090", "9052076", "9052058", "9052000"}
START = datetime(2022, 12, 22)
STEP = timedelta(minutes=6)
COUNT = 960
API = "https://api.tidesandcurrents.noaa.gov/api/prod/datagetter"
SHORE = "https://raw.githubusercontent.com/nvkelso/natural-earth-vector/v5.1.2/geojson/ne_10m_lakes.geojson"
METADATA = "https://api.tidesandcurrents.noaa.gov/mdapi/prod/webapi/stations/{}.json"
HEADERS = {
    "water_level": ["Date Time", "Water Level", "Sigma", "O or I (for verified)", "F", "R", "L", "Quality"],
    "wind": ["Date Time", "Speed", "Direction", "Direction", "Gust", "X", "R"],
}
FIELDS = {
    "water_level": ((1, 0, 200),),
    "wind": ((1, 0, 100), (2, 0, 360), (4, 0, 120)),
}


def request_url(product, station):
    args = {
        "product": product,
        "application": "cybercenter",
        "begin_date": "20221222",
        "end_date": "20221225",
        "units": "metric",
        "time_zone": "gmt",
        "format": "csv",
        "station": station,
    }
    if product == "water_level":
        args["datum"] = "IGLD"
    return f"{API}?{urlencode(args)}"


def inputs(stations):
    for station in stations:
        for product, prefix in (("water_level", ""), ("wind", "wind_")):
            yield station, product, request_url(product, station), f"{prefix}{station}.csv"
    yield "", "shore", SHORE, "ne_lakes.json"
    for station in stations:
        yield station, "metadata", METADATA.format(station), f"meta_{station}.json"


def download(raw, stations):
    raw.mkdir(parents=True, exist_ok=True)
    for _, _, url, filename in inputs(stations):
        path = raw / filename
        if not path.exists():
            with urlopen(url, timeout=60) as response:
                path.write_bytes(response.read())


def reading(row, product, path):
    if len(row) != len(HEADERS[product]):
        raise ValueError(f"Unexpected NOAA column count in {path}")
    accepted = (
        row[3:] == ["0", "0", "0", "0", "v"]
        if product == "water_level"
        else row[5:] == ["0", "0"]
    )
    values = tuple(row[col] for col, _, _ in FIELDS[product])
    if not accepted or not all(values):
        return ("",) * len(values)
    for col, minimum, maximum in FIELDS[product]:
        if not minimum <= float(row[col]) <= maximum:
            raise ValueError(f"Reading outside storage limits at {row[0]} in {path}")
    return values


def check_product(rows, path, product):
    if [f.strip() for f in next(rows)] != HEADERS[product]:
        raise ValueError(f"Unexpected NOAA product header in {path}")
    if product == "wind" and path.stem.removeprefix("wind_") in NO_WIND:
        if not next(rows)[0].startswith("Error: No data was found.") or list(rows):
            raise ValueError(f"Expected NOAA no-data message in {path}")
        return False
    return True


def load(path, product):
    withheld = ("",) * len(FIELDS[product])
    with path.open(newline="", encoding="utf-8-sig") as stream:
        rows = iter(csv.reader(stream))
        if not check_product(rows, path, product):
            return [withheld] * COUNT
        data = {}
        for raw in rows:
            row = [f.strip() for f in raw]
            elapsed = datetime.fromisoformat(row[0]) - START
            index, remainder = divmod(elapsed, STEP)
            if remainder or not 0 <= index < COUNT or index in data:
                raise ValueError(f"Unexpected or duplicate timestamp {row[0]} in {path}")
            data[index] = reading(row, product, path)
    if not any(any(values) for values in data.values()):
        raise ValueError(f"No valid observations in {path}")
    return [data.get(index, withheld) for index in range(COUNT)]


def geometry(lakes, lake, output):
    geom, = [f["geometry"] for f in lakes if f["properties"].get("name") == f"Lake {lake}"]
    if geom["type"] != "Polygon":
        raise ValueError(f"Expected one Lake {lake} polygon")
    with (output / "shore.csv").open("w", newline="", encoding="utf-8") as file:
        writer = csv.writer(file, lineterminator="\n")
        writer.writerow(("ring", "lon", "lat"))
        for ring, points in enumerate(geom["coordinates"]):
            if len(points) < 4 or points[0] != points[-1]:
                raise ValueError(f"Unclosed Lake {lake} ring")
            for lon, lat in points:
                writer.writerow((ring, lon, lat))
    lon, lat = zip(*geom["coordinates"][0])
    return min(lon), max(lon), min(lat), max(lat)


def gauges(raw, stations, bounds, output):
    west, east, south, north = bounds
    with (output / "stations.csv").open("w", newline="", encoding="utf-8") as file:
        writer = csv.writer(file, lineterminator="\n")
        writer.writerow(("station", "name", "lon", "lat"))
        for station in stations:
            obj, = json.loads((raw / f"meta_{station}.json").read_bytes())["stations"]
            lon, lat = obj["lng"], obj["lat"]
            if obj["id"] != station or not west - .05 < lon < east + .05 or not south - .05 < lat < north + .05:
                raise ValueError(f"Unexpected NOAA metadata for {station}")
            # Omit a redundant ", Lake Superior" suffix in the readout.
            writer.writerow((station, obj["name"].split(",")[0], lon, lat))


def build(raw, output, lake, lakes):
    stations = LAKES[lake]
    products = {}
    sources = []
    for station, product, url, filename in inputs(stations):
        path = raw / filename
        if product in HEADERS:
            products[station, product] = load(path, product)
        sources.append((station, product, url, sha256(path.read_bytes()).hexdigest()))
    output.mkdir(parents=True, exist_ok=True)
    bounds = geometry(lakes, lake, output)
    gauges(raw, stations, bounds, output)
    with (output / "sources.csv").open("w", newline="", encoding="utf-8") as file:
        writer = csv.writer(file, lineterminator="\n")
        writer.writerow(("station", "product", "source_url", "raw_sha256"))
        writer.writerows(sources)
    with (output / "observations.csv").open("w", newline="", encoding="utf-8") as file:
        writer = csv.writer(file, lineterminator="\n")
        columns = ("igld_m", "speed_ms", "from_deg_true", "gust_ms")
        writer.writerow(["utc"] + [f"{station}_{column}" for station in stations for column in columns])
        for index in range(COUNT):
            row = [(START + STEP * index).strftime("%Y-%m-%dT%H:%MZ")]
            for station in stations:
                row += products[station, "water_level"][index]
                row += products[station, "wind"][index]
            writer.writerow(row)


if __name__ == "__main__":
    cli = argparse.ArgumentParser(description=__doc__)
    cli.add_argument("raw", type=Path, help="Directory for unmodified NOAA and Natural Earth responses")
    cli.add_argument("output", type=Path)
    cli.add_argument("--download", action="store_true", help="Fetch any missing source files")
    cli.add_argument("--lake", choices=LAKES, help="Rebuild a single lake (default all)")
    args = cli.parse_args()
    selected = [args.lake] if args.lake else LAKES
    if args.download:
        for name in selected:
            download(args.raw, LAKES[name])
    features = json.loads((args.raw / "ne_lakes.json").read_bytes())["features"]
    for name in selected:
        dest = args.output if name == "Erie" else args.output / name.lower()
        build(args.raw, dest, name, features)
