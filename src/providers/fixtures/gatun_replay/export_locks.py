"""Build the 2024 navigation replay. See README for inputs."""
import argparse
import calendar
from collections import defaultdict
import csv
from datetime import UTC, date, datetime, time, timedelta
from decimal import Decimal, ROUND_HALF_UP
from functools import cache
import gzip
from hashlib import sha256
import json
import math
from pathlib import Path
import re
import struct
import tarfile
from time import sleep
from urllib.error import URLError
from urllib.request import Request, urlopen
import zlib

import numpy as np
import rasterio


HERE = Path(__file__).parent
FIRST = date(2024, 3, 1)
DAYS = [FIRST + timedelta(days=i) for i in range(245)]
MONTHS = range(3, 11)
SEAWAY = {"welland": "buffalo", "seaway": "ogden"}
COLUMBIA = {"co01": "bon", "co24": "mcn"}

# Lock ID, PHyC station, tar header offset and member length in stations_FJ.tar.
FRANCE = {
    "fr25": ("ECL_NB025", "J840231001", 390540288, 376622),
    "fr21": ("ECL_NB021", "J850231003", 351580672, 351930),
    "fr12": ("ECL_V12", "J770061001", 482445824, 362418),
    "fr13": ("ECL_V13", "J770061002", 1026666496, 357517),
    "fr237": ("ECL_NB237", "J382183001", 16733696, 517838),
}

SITES = [*SEAWAY, "mi06", "mi15", "mi27", "il07", "il08", "oh42", "oh52",
         "mk01", "mk13", *COLUMBIA, *FRANCE]


def download(request):
    for attempt in range(4):
        try:
            with urlopen(request, timeout=120) as response:
                if request.has_header("Range") and response.status != 206:
                    raise ValueError("The server did not honor the station byte range.")
                return response.read()
        except (TimeoutError, URLError):
            if attempt == 3:
                raise
            sleep(2 ** attempt)


def member(request, site):
    """Request only one station-year from the 1 GiB national archive."""
    _, station, offset, size = FRANCE[site]
    request.add_header("Range", f"bytes={offset}-{offset + 512 + size - 1}")
    request.add_header("Accept-Encoding", "identity")
    block = download(request)
    header = tarfile.TarInfo.frombuf(block[:512], "utf8", "strict")
    names = {f"stations_FJ/{station}/2024_{kind}.csv.gz" for kind in ("H", "HQ")}
    if header.name not in names or header.size != size:
        raise ValueError(f"PHyC archive has changed. Check the offset for {station}.")
    assert len(block) == size + 512
    return block[512:]


@cache
def bretagne(raw):
    """Monthly boat passages. No directional or vessel-class detail."""
    stations = {}
    with (raw / "FRstations.csv").open() as f:
        for r in csv.DictReader(f, delimiter=";"):
            stations[r["cdentite"]] = r
    ids = {lock: station for lock, station, _, _ in FRANCE.values()}
    totals = {}
    with (raw / "br.csv").open(encoding="utf-8-sig") as f:
        for r in csv.DictReader(f, delimiter=";"):
            lock = r["id_ecluse"]
            if r["annee"] != "2024" or lock not in ids:
                continue
            lat, lon = map(float, r["Geo Point"].split(","))
            gauge = stations[ids[lock]]
            distance = math.hypot(lat - float(gauge["lat"]),
                                  (lon - float(gauge["lon"])) * math.cos(math.radians(lat)))
            assert distance * 111_200 < 50
            key = (lock, r["mois3"])
            assert key not in totals
            totals[key] = int(r["trafic"])
    return totals


def measured(r):
    return (r["hauteur"] and r["methh"] == "0" and r["qualh"] in {"16", "20"}
            and r["conth"] == "0" and r["statuth"] in {"4", "8", "12", "16"})


def stages(path, station):
    samples = defaultdict(dict)
    with gzip.open(path, "rt") as f:
        for r in csv.DictReader(f, delimiter=";"):
            assert r["cdentite"] == station
            if measured(r):
                stamp = datetime.fromisoformat(r["dtmesure"])
                day = samples[stamp.date()]
                assert stamp.time() not in day
                day[stamp.time()] = int(r["hauteur"])
    if station == "J382183001":
        # Tidal lock. Retain the observed high only on complete UTC days.
        schedule = {time(h, m) for h in range(24) for m in range(0, 60, 5)}
        return {d: max(day.values()) for d, day in samples.items() if day.keys() == schedule}
    return {d: day[time(12)] for d, day in samples.items() if time(12) in day}


def french_record(raw, site):
    lock, station, _, _ = FRANCE[site]
    start = 3 if site == "fr25" else 4
    months = range(start, start + 8)
    readings = stages(raw / f"{site}.gz", station)
    levels = [readings.get(date(2024, m, d)) for m in months
              for d in range(1, calendar.monthrange(2024, m)[1] + 1)]
    assert levels.count(None) <= 5
    assert all(-32768 < h < 32768 for h in levels if h is not None)
    totals = bretagne(raw)
    traffic = [[totals[lock, f"2024-{m:02}"], 0, 0] for m in months]
    return [0 if h is None else h + 32768 for h in levels], traffic


def fetch(raw):
    """Cache only the public API/report inputs, never the Seaway publication."""
    with (HERE / "lock_sources.csv").open() as f:
        for row in csv.DictReader(f):
            path = raw / row["filename"]
            url = row["url"]
            if path.suffix == ".html":
                # The report's 'ago' argument is relative to the server month.
                today = date.today()
                month = int(path.stem[-2:])
                ago = (today.year - 2024) * 12 + today.month - month
                url = url.split("ago=")[0] + f"ago={ago}"
            if not path.exists():
                request = Request(url)
                if path.suffix == ".json":
                    request.add_header("Accept", "application/json;version=2")
                data = member(request, path.stem) if path.suffix == ".gz" else download(request)
                path.write_bytes(data)
            if sha256(path.read_bytes()).hexdigest() != row["sha256"]:
                print("Source differs from snapshot, check for revisions:", path)


def noaa(path):
    with path.open() as f:
        rows = csv.reader(f)
        assert [x.strip() for x in next(rows)] == ["Date Time", "Water Level", "I", "L"]
        return {date.fromisoformat(t[:10]): Decimal(level)
                for t, level, inferred, flag in rows
                if level and inferred == flag == "0"}


def cwms(path):
    data = json.loads(path.read_text(), parse_float=Decimal)
    assert data["units"] == "ft"
    assert data["total"] == len(data["values"])
    levels = {}
    for ms, value, quality in data["values"]:
        stamp = datetime.fromtimestamp(ms / 1000, UTC)
        if stamp.time().isoformat() == "12:00:00" and value is not None and quality in (0, 3):
            assert stamp.date() not in levels
            levels[stamp.date()] = value
    return levels


def forebay(raw, station):
    levels = {}
    for m in MONTHS:
        text = (raw / f"{station}{m:02}.html").read_text()
        assert f"<h2>{calendar.month_name[m]} 2024</h2>" in text
        assert re.findall(r"<th [^>]*>([^<]*)</th>", text)[9] == "Average Forebay Elevation"
        for line in text.splitlines():
            cells = re.findall(r"<td[^>]*>([^<]*)</td>", line)
            if cells and cells[0].strip().isdigit() and cells[9].strip():
                levels[date(2024, m, int(cells[0]))] = Decimal(cells[9])
    assert len(levels) == len(DAYS)
    return levels


def water(raw, site):
    if site in SEAWAY:
        levels = noaa(raw / f"{SEAWAY[site]}.csv")
    elif site in COLUMBIA:
        levels = forebay(raw, COLUMBIA[site])
    else:
        levels = cwms(raw / f"{site}.json")
    assert 240 <= len(levels) <= len(DAYS)
    assert all(0 < v < 655.35 for v in levels.values())
    return [int((Decimal(levels[d]) * 100).to_integral_value(rounding=ROUND_HALF_UP))
            if d in levels else 0 for d in DAYS]


def seaway(site):
    rows = {}
    with (HERE / "seaway.csv").open() as f:
        for section, month, up, ub, down, db, total in list(csv.reader(f))[1:]:
            if site == section:
                row = [int(up), int(down), int(ub) + int(db)]
                assert sum(row) == int(total) and month not in rows
                rows[month] = row
    return [rows[f"2024-{m:02}"] for m in MONTHS]


def grain(path, site):
    groups = {m: {} for m in MONTHS}
    with path.open() as f:
        for r in csv.DictReader(f):
            lock = r["river"].lower() + r["lock"].zfill(2)
            m, crop = int(r["month"]), r["commodity"]
            if (lock != site or m not in MONTHS or r["direction"] != "DOWN"
                    or crop == "FERTILIZER"):
                continue
            assert r["year"] == "2024" and crop not in groups[m]
            groups[m][crop] = int(r["tonnage"])
    assert all(set(g) == {"CORN", "SOYBEANS", "WHEAT", "OTHER"} for g in groups.values())
    return [[g["CORN"], g["SOYBEANS"], g["WHEAT"] + g["OTHER"]] for g in groups.values()]


def terrain(path):
    with path.open() as f:
        r = csv.reader(f)
        assert next(r) == ["latitude", "longitude", "z"]
        next(r)
        pts = [(float(y), float(x), round(float(z))) for y, x, z in r]
    lat, lon, heights = zip(*pts)
    x, y = sorted(set(lon)), sorted(set(lat))
    assert (len(x), len(y)) == (101, 86)
    assert list(zip(lat, lon)) == [(j, i) for j in y for i in x]
    return (x[0], y[0], x[-1], y[-1]), struct.pack("<8686h", *heights)


def read_tile(image, w, s, e, n, i, j):
    # The 3° WorldCover tiles have 12,000 pixels/degree. Window in native cells.
    span = 36000
    tile = f"N{j * 3:02d}W{-i * 3:03d}"
    url = ("https://esa-worldcover.s3.eu-central-1.amazonaws.com/v200/2021/map/"
           f"ESA_WorldCover_10m_2021_v200_{tile}_Map.tif")
    x0, x1 = max(w, i * span), min(e, (i + 1) * span)
    y0, y1 = max(s, j * span), min(n, (j + 1) * span)
    window = rasterio.windows.Window(x0 - i * span, (j + 1) * span - y1, x1 - x0, y1 - y0)
    with rasterio.open(url) as src:
        assert src.shape == (span, span)
        image[y0-s:y1-s, x0-w:x1-w] = src.read([1], window=window)[0, ::-1]


def coverage(path, bounds):
    # One fractional water coverage per rendered two-cell face, south to north.
    if not path.exists():
        w, s, e, n = [round(v * 12000) for v in bounds]
        image = np.zeros((n - s, e - w), dtype=np.uint8)
        for i in range(w // 36000, (e - 1) // 36000 + 1):
            for j in range(s // 36000, (n - 1) // 36000 + 1):
                read_tile(image, w, s, e, n, i, j)
        assert image.min() > 0
        k = image.shape[1] // 50
        rows = (image == 80).reshape(len(image), 50, k).sum(axis=2)
        counts = np.add.reduceat(rows, np.arange(0, len(rows), k), axis=0)
        counts[-1] *= 2  # last face is half-height
        np.save(path, np.rint(counts * 255 / (k * k)).astype("u1"))
    mask = np.load(path)
    assert mask.shape == (43, 50) and mask.dtype == np.uint8
    return mask.tobytes()


def record(raw, site):
    bounds, relief = terrain(raw / f"{site}.csv")
    mask = coverage(raw / f"{site}.npy", bounds)
    if site in FRANCE:
        levels, traffic = french_record(raw, site)
    else:
        levels = water(raw, site)
        traffic = seaway(site) if site in SEAWAY else grain(raw / "grain.csv", site)
    assert all(sum(t) > 0 and min(t) >= 0 for t in traffic)
    print(site, len(levels) - levels.count(0), "samples,", sum(map(sum, traffic)), "total")
    header = struct.pack(f"<8s4f{len(levels)}H", site.encode("ascii"), *bounds, *levels)
    return header + b"".join(struct.pack("<3I", *t) for t in traffic) + relief + mask


if __name__ == "__main__":
    cli = argparse.ArgumentParser(description=__doc__)
    cli.add_argument("raw", type=Path)
    cli.add_argument("output", type=Path)
    args = cli.parse_args()
    args.raw.mkdir(parents=True, exist_ok=True)
    fetch(args.raw)
    with rasterio.Env(GDAL_DISABLE_READDIR_ON_OPEN="EMPTY_DIR", GDAL_HTTP_MAX_RETRY="2"):
        data = b"".join(record(args.raw, site) for site in SITES)
    print("Uncompressed SHA-256", sha256(data).hexdigest())
    args.output.write_bytes(zlib.compress(data, 9))
