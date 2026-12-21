#!/usr/bin/env python3
"""Rebuild Lake Erie replay from the NOAA CO-OPS CSVs, without interpolation."""
import argparse
import csv
from datetime import datetime, timedelta
from hashlib import sha256
import json
from pathlib import Path
from urllib.parse import urlencode

STATIONS = ("9063085", "9063063", "9063053", "9063020")  # west to east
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


def load(path, product):
    fields = {
        "water_level": ((1, 0, 200),),
        "wind": ((1, 0, 100), (2, 0, 360), (4, 0, 120)),
    }[product]
    withheld = ("",) * len(fields)
    with path.open(newline="", encoding="utf-8-sig") as stream:
        rows = iter(csv.reader(stream))
        if [f.strip() for f in next(rows)] != HEADERS[product]:
            raise ValueError(f"Unexpected NOAA product header in {path}")
        data = {}
        for raw in rows:
            row = [f.strip() for f in raw]
            if len(row) != len(HEADERS[product]):
                raise ValueError(f"Unexpected NOAA column count in {path}")
            elapsed = datetime.fromisoformat(row[0]) - START
            index, remainder = divmod(elapsed, STEP)
            if remainder or not 0 <= index < COUNT or index in data:
                raise ValueError(f"Unexpected or duplicate timestamp {row[0]} in {path}")
            accepted = (
                row[3:] == ["0", "0", "0", "0", "v"]
                if product == "water_level"
                else row[5:] == ["0", "0"]
            )
            readings = tuple(row[col] for col, _, _ in fields)
            if not accepted or not all(readings):
                data[index] = withheld
                continue
            for (col, minimum, maximum) in fields:
                if not minimum <= float(row[col]) <= maximum:
                    raise ValueError(f"Reading outside storage limits at {row[0]} in {path}")
            data[index] = readings
    return [data.get(index, withheld) for index in range(COUNT)]



def geometry(raw, output):
    shore = raw / "ne_lakes.json"
    lakes = json.loads(shore.read_bytes())
    erie, = [f["geometry"] for f in lakes["features"] if f["properties"].get("name") == "Lake Erie"]
    if erie["type"] != "Polygon":
        raise ValueError("Expected one Lake Erie polygon")
    with (output / "shore.csv").open("w", newline="", encoding="utf-8") as file:
        writer = csv.writer(file, lineterminator="\n")
        writer.writerow(("ring", "lon", "lat"))
        for ring, points in enumerate(erie["coordinates"]):
            if len(points) < 4 or points[0] != points[-1]:
                raise ValueError("Unclosed Lake Erie ring")
            for lon, lat in points:
                if not -84 < lon < -78 or not 41 < lat < 44:
                    raise ValueError("Unexpected coordinates outside Lake Erie")
                writer.writerow((ring, lon, lat))

    with (output / "stations.csv").open("w", newline="", encoding="utf-8") as file:
        writer = csv.writer(file, lineterminator="\n")
        writer.writerow(("station", "name", "lon", "lat"))
        sources = [("", "shore", SHORE, sha256(shore.read_bytes()).hexdigest())]
        last_lon = -180
        for station in STATIONS:
            path = raw / f"meta_{station}.json"
            obj, = json.loads(path.read_bytes())["stations"]
            lon, lat = obj["lng"], obj["lat"]
            if obj["id"] != station or not last_lon < lon < -78 or not 41 < lat < 44:
                raise ValueError("Unexpected NOAA station metadata")
            last_lon = lon
            writer.writerow((station, obj["name"], lon, lat))
            sources.append((station, "metadata", METADATA.format(station), sha256(path.read_bytes()).hexdigest()))
    return sources


def build(raw, output):
    products = {}
    sources = []
    for station in STATIONS:
        for product, prefix in (("water_level", ""), ("wind", "wind_")):
            path = raw / f"{prefix}{station}.csv"
            products[station, product] = load(path, product)
            sources.append(
                (station, product, request_url(product, station), sha256(path.read_bytes()).hexdigest())
            )
    output.mkdir(parents=True, exist_ok=True)
    sources.extend(geometry(raw, output))
    with (output / "sources.csv").open("w", newline="", encoding="utf-8") as file:
        writer = csv.writer(file, lineterminator="\n")
        writer.writerow(("station", "product", "source_url", "raw_sha256"))
        writer.writerows(sources)
    with (output / "observations.csv").open("w", newline="", encoding="utf-8") as file:
        writer = csv.writer(file, lineterminator="\n")
        columns = ("igld_m", "speed_ms", "from_deg_true", "gust_ms")
        writer.writerow(
            ["utc"]
            + [f"{station}_{column}" for station in STATIONS for column in columns]
        )
        for index in range(COUNT):
            row = [(START + STEP * index).strftime("%Y-%m-%dT%H:%MZ")]
            for station in STATIONS:
                row += products[station, "water_level"][index]
                row += products[station, "wind"][index]
            writer.writerow(row)


if __name__ == "__main__":
    cli = argparse.ArgumentParser(description=__doc__)
    cli.add_argument("raw", type=Path, help="Station-number CSVs and wind_STATION.csv")
    cli.add_argument("output", type=Path)
    args = cli.parse_args()
    build(args.raw, args.output)
