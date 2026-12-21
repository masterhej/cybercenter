#!/usr/bin/env python3
"""Freeze USGS single-plane finite faults, moment rates and first-week ComCat records."""
import argparse
import csv
import datetime as dt
from hashlib import sha256
import json
import math
from pathlib import Path
import re
from urllib.parse import urlencode
from urllib.request import urlopen
import zlib

USGS = "https://earthquake.usgs.gov/"
DAY = 86_400_000
EVENTS = [
    ("kilauea-2018", "hv70116556", "Kilauea", "Hawaii, USA"),
    ("tehuantepec-2017", "us2000ahv0", "Tehuantepec", "Mexico"),
    ("michoacan-2022", "us7000i9bw", "Michoacan", "Mexico"),
    ("nippes-2021", "us6000f65h", "Nippes", "Haiti"),
    ("muisne-2016", "us20005j32", "Muisne", "Ecuador"),
    ("atiquipa-2024", "us6000n8tq", "Atiquipa", "Peru"),
    ("illapel-2015", "us20003k7a", "Illapel", "Chile"),
    ("drake-2025", "us7000pwkn", "Drake Passage", "Southern Ocean"),
    ("al-haouz-2023", "us7000kufc", "Al Haouz", "Morocco"),
    ("samos-2020", "us7000c7y0", "Samos", "Greece, Aegean Sea"),
    ("zagros-2017", "us2000bmcg", "Zagros Mountains", "Iran / Iraq border"),
    ("tibet-2025", "us6000pi9w", "Tibetan Plateau", "Tibet, China"),
    ("kamchatka-2025", "us7000qdyl", "Eastern Kamchatka", "Russia"),
    ("kumamoto-2016", "us20005iis", "Kumamoto", "Japan"),
    ("noto-2024", "us6000m0xl", "Noto Peninsula", "Japan"),
    ("hyuganada-2024", "us6000nith", "Hyuganada Sea", "Japan"),
    ("hualien-2024", "us7000m9g4", "Hualien", "Taiwan"),
    ("luzon-2022", "us6000i5rd", "Northern Luzon", "Philippines"),
    ("mindanao-2023", "us7000lff4", "Mindanao", "Philippines"),
    ("palu-2018", "us1000h3p4", "Palu", "Indonesia"),
    ("flores-2021", "us6000gc2a", "Flores Sea", "Indonesia"),
    ("tari-2018", "us2000d7q6", "Tari", "Papua New Guinea"),
    ("gisborne-2016", "us10006jbi", "Offshore Gisborne", "New Zealand"),
    ("tonga-2025", "us7000pntq", "Pangai", "Tonga"),
    ("vanuatu-2024", "us7000nzf3", "Port Vila", "Vanuatu"),
    ("malango-2022", "us7000irfb", "Malango", "Solomon Islands"),
]


def iso(t):
    return dt.datetime.fromtimestamp(t / 1000, dt.timezone.utc).isoformat(timespec="milliseconds")[:23]


def fault(data):
    def field(key):
        return float(re.search(r"\b" + key + r"\s*=\s*([-.\d]+)", data)[1])

    assert field("Nsg") == 1
    cols, rows = int(field("Nx")), int(field("Nz"))
    assert "SLIP RAKE TRUP RISE" in data
    cells = []
    for line in data.splitlines():
        if not line.strip() or line.lstrip().startswith("%"):
            continue
        lat, lon, _, _, depth, slip, rake, onset, rise, _ = map(float, line.split())
        assert depth >= 0 and slip >= 0 and onset >= 0 and rise >= 0
        cells.append([lat, lon, depth, slip, rake, onset, rise])
    assert len(cells) == cols * rows
    assert all(a[2] < b[2] for a, b in zip(cells, cells[cols:]))
    a, b = cells[0], cells[cols - 1]
    bearing = math.degrees(math.atan2((b[1] - a[1]) * math.cos(math.radians(a[0])), b[0] - a[0]))
    assert abs((bearing - field("STRK") + 180) % 360 - 180) < 1
    return dict(cells=cells, cols=cols, rows=rows, width=field("WID"), strike=field("STRK"))


def history(data):
    lines = data.splitlines()
    if lines[0].startswith("dt:"):
        lines = lines[2:]
    t, rates = zip(*(map(float, line.split()) for line in lines if line.strip()))
    interval = round(t[1] * 1000)
    assert interval in (10, 200, 400)
    assert all(abs(time * 1000 - i * interval) < 1 for i, time in enumerate(t))
    assert min(rates) >= 0 and max(rates) > 0
    # Keep published cadence through the end of the pulse. Trim trailing
    # zero padding only. Encode normalized amplitude as ppm differences.
    last = max(i for i, value in enumerate(rates) if value > 0)
    end = min(len(t) - 1, math.ceil((t[last] + 1) / 10) * 10000 // interval)
    peak = max(rates)
    values = [round(value / peak * 1_000_000) for value in rates[:end + 1]]
    return dict(interval=interval, increments=[a - b for a, b in zip(values, [0] + values)])


def catalog(fetch, event, origin, x, y, cells):
    params = dict(format="geojson", starttime=iso(origin+1000), endtime=iso(origin+7*DAY))
    for field, value, col in [("latitude", y, 0), ("longitude", x, 1)]:
        coords = [c[col] for c in cells]
        params["min"+field] = math.floor(min(value-.7, min(coords)-.25)*10)/10
        params["max"+field] = math.ceil(max(value+.7, max(coords)+.25)*10)/10
    params.update(minmagnitude=2.5, eventtype="earthquake", orderby="time-asc")
    url = USGS + "fdsnws/event/1/query?" + urlencode(params)
    features = json.loads(fetch(event+".cat", url))["features"]
    quakes = []
    for f in features:
        p = f["properties"]
        assert p["net"] in ("us", "hv") and p["type"] == "earthquake"
        assert f["id"] != event and p["mag"] >= 2.5
        t = p["time"] - origin
        assert 1000 <= t <= 7 * DAY
        quakes.append([f["id"], t, *f["geometry"]["coordinates"], p["mag"]])
    assert quakes[0][1] < DAY and len(quakes) < 20000
    assert all(a[1] <= b[1] for a, b in zip(quakes, quakes[1:]))
    bounds = [params[k] for k in ("minlongitude", "maxlongitude", "minlatitude", "maxlatitude")]
    return dict(bounds=bounds, quakes=quakes)


def archive(fetch, key, event, name, region):
    url = USGS + "earthquakes/feed/v1.0/detail/" + event + ".geojson"
    detail = json.loads(fetch(event + ".json", url))
    p = detail["properties"]
    model = p["products"]["finite-fault"][0]
    assert model["source"] == "us" and detail["id"] == event
    x, y, _ = detail["geometry"]["coordinates"]
    contents = model["contents"]
    f = fault(fetch(event+".fsp", contents["complete_inversion.fsp"]["url"]))
    h = history(fetch(event+".mr", contents["moment_rate.mr"]["url"]))
    q = catalog(fetch, event, p["time"], x, y, f["cells"])
    assert max(s[5] for s in f["cells"]) <= (len(h["increments"])-1) * h["interval"] / 1000
    a = dict(id=key, origin=p["time"], magnitude=p["mag"], main=[x, y], **f, **h, **q)
    print(key, f["cols"], f["rows"], len(h["increments"]), len(q["quakes"]), q["bounds"])
    return a


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("cache", type=Path)
    parser.add_argument("output", type=Path)
    args = parser.parse_args()
    args.cache.mkdir(parents=True, exist_ok=True)
    args.output.mkdir(parents=True, exist_ok=True)
    manifest = []

    def fetch(name, url):
        path = args.cache / name
        if not path.exists():
            with urlopen(url, timeout=90) as stream:
                path.write_bytes(stream.read())
        data = path.read_bytes()
        manifest.append([name, sha256(data).hexdigest(), url])
        return data.decode()

    models = [archive(fetch, *spec) for spec in EVENTS]
    payload = json.dumps(models, separators=(",", ":"), allow_nan=False).encode()
    (args.output / "ruptures.json.z").write_bytes(zlib.compress(payload, 9))
    with (args.output / "ruptures.csv").open("w", newline="") as out:
        writer = csv.writer(out, lineterminator="\n")
        writer.writerow(["file","sha256","url"])
        writer.writerows(manifest)


if __name__ == "__main__":
    main()
