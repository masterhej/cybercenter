#!/usr/bin/env python3
"""Convert saved NOAA CO-OPS, Kartverket, Queensland and NDBC responses into small offline demo fixtures."""
import argparse
import csv
from datetime import UTC, datetime
from decimal import Decimal
from hashlib import sha256
import json
from pathlib import Path
import re
import xml.etree.ElementTree as ET
import zlib

SRC = Path(__file__).resolve().parents[1] / "src"
END = int(datetime(2026, 12, 21, 8, tzinfo=UTC).timestamp())


def stations(view, prefix):
    catalog = (SRC / view / "places.rs").read_text()
    ids = re.findall(rf'{prefix}!\(\s*"(\d+)"', catalog)
    assert ids and len(ids) == len(set(ids))
    return ids


def pack(path, data):
    text = json.dumps(data, separators=(",", ":"), allow_nan=False)
    path.write_bytes(zlib.compress(text.encode("ascii"), 9))


def heights(rows, count):
    start = END - 86400
    result = [None] * count
    for row in rows:
        timestamp = int(datetime.fromisoformat(row["t"]).replace(tzinfo=UTC).timestamp())
        i, remainder = divmod(timestamp - start, 360)
        assert not remainder and 0 <= i < count and result[i] is None
        assert row.get("q", "p") == "p"
        if row["v"]:
            mm = Decimal(row["v"]) * 1000
            assert abs(mm) <= 100000 and mm == int(mm)
            result[i] = int(mm)
    assert sum(x is not None for x in result) >= 200
    return result


def tide(station, read):
    obs = json.loads(read(station + ".water_level"))
    pred = json.loads(read(station + ".predictions"))
    assert obs["metadata"]["id"] == station
    return heights(obs["data"], 241), heights(pred["predictions"], 361)


def no_series(location, kind, flag, count):
    series = location.find(f"data[@type='{kind}']")
    assert series.get("unit") == "cm" and series.get("reflevelcode") == "CD"
    result = [None] * count
    for sample in series.findall("waterlevel"):
        # A prediction in the observation series does not count as a reading.
        if sample.get("flag") != flag:
            continue
        time = datetime.fromisoformat(sample.get("time"))
        assert time.tzinfo is not None
        i, offset = divmod(int(time.timestamp()) - END + 86400, 600)
        if not 0 <= i < count:
            continue
        mm = Decimal(sample.get("value")) * 10
        assert not offset and result[i] is None
        assert abs(mm) <= 100000 and mm == int(mm)
        result[i] = int(mm)
    assert sum(x is not None for x in result) >= 140
    return result


def norway(read):
    def xml(name):
        credit = "Kartverket / Norwegian Mapping Authority, Hydrographic Service"
        return ET.fromstring(read(f"tides/{name}.xml", credit))

    permanent = {e.get("code") for e in xml("stations").iter("location")
                 if e.get("type") == "PERM"}
    catalog = (SRC / "coastal_view/places.rs").read_text()
    levels = {}
    for code in re.findall(r'kartverket!\(\s*"([A-Z]{3})"', catalog):
        location = xml(code).find("stationdata/location")
        assert code in permanent and location.get("code") == code
        levels["NO-" + code] = (no_series(location, "observation", "obs", 145),
                                no_series(location, "prediction", "pre", 217))
    assert levels
    return levels


def australian_mm(text):
    value = Decimal(text) * 1000
    if value == -99000:
        return None
    assert abs(value) < 99000 and value == int(value)
    return int(value)


def australian_sample(row):
    t = int(row["Seconds"])
    local = datetime.fromisoformat(row["DateTime"] + "+10:00")
    assert local.timestamp() == t
    obs, pred, res = map(australian_mm, (row["Water Level"], row["Prediction"], row["Residual"]))
    if obs is not None and pred is not None:
        assert abs(obs - pred - res) <= 1
    return obs, pred


def queensland(read):
    catalog = (SRC / "coastal_view/places.rs").read_text()
    codes = re.findall(r'australia!\(\s*"([a-zA-Z]+)"', catalog)
    assert codes and len(set(codes)) == len(codes)
    levels = {"AU-" + code: ([None] * 145, [None] * 145) for code in codes}
    data = read("tides/storm.csv", "Queensland Government / Coastal Data System")
    for row in csv.DictReader(data.splitlines()[1:], skipinitialspace=True):
        key = "AU-" + row["Site"]
        t = int(row["Seconds"])
        if key not in levels or not END - 86400 <= t <= END:
            continue
        slot, remainder = divmod(t - END + 86400, 600)
        obs, pred = levels[key]
        assert not remainder and obs[slot] is None and pred[slot] is None
        obs[slot], pred[slot] = australian_sample(row)
    assert all(None not in vals for pair in levels.values() for vals in pair)
    return levels


def sample(row, t):
    height = float(row["WVHT"])
    period = float(row["DPD"]) if row["DPD"] != "MM" else 0
    bearing = int(row["MWD"]) if row["MWD"] != "MM" else -1
    assert 0 <= height <= 80
    return dict(time=t, meters=height,
               dom_period=period if 0.1 <= period <= 100 else None,
               from_deg=bearing if 0 <= bearing <= 360 else None)


def waves(station, owner, read):
    lines = read(station + "_5day.txt", owner).splitlines()
    columns = lines[0].split()
    units = dict(zip(columns, lines[1].split(), strict=True))
    assert (units["WVHT"], units["DPD"], units["MWD"]) == ("m", "sec", "degT")
    hours = [None] * 24
    for line in lines[2:]:
        tokens = line.split()
        row = dict(zip(columns, tokens, strict=True))
        t = int(datetime(*map(int, tokens[:5]), tzinfo=UTC).timestamp())
        slot = 23 - (END - t + 3599) // 3600
        if t > END or slot < 0 or row["WVHT"] == "MM":
            continue
        if hours[slot] and t <= hours[slot]["time"]:
            continue
        hours[slot] = sample(row, t)
    assert sum(x is not None for x in hours) >= 12
    return dict(station=station, hours=hours)


def extract(raw, out):
    sources = []

    def read(name, owner="NOAA CO-OPS"):
        data = (raw / name).read_bytes()
        sources.append((name, owner, sha256(data).hexdigest()))
        return data.decode("utf-8")

    out.mkdir(parents=True, exist_ok=True)
    owners = {e.attrib["id"]: e.attrib["owner"]
              for e in ET.fromstring(read("activestations.xml", "NOAA NDBC"))}
    gauges = {s["id"] for s in json.loads(read("stations.json"))["stations"] if s["tidal"]}
    ids = stations("coastal_view", "tide")
    assert set(ids) <= gauges
    pack(out / "levels.json.zlib", {s: tide(s, read) for s in ids})
    pack(out / "waves.json.zlib", {s: waves(s, owners[s], read) for s in stations("wave_view", "wave")})
    pack(out / "norway.json.zlib", norway(read))
    pack(out / "queensland.json.zlib", queensland(read))
    with (out / "sources.csv").open("w", newline="", encoding="utf-8") as file:
        writer = csv.writer(file, lineterminator="\n")
        writer.writerow(("file", "credit", "raw_sha256"))
        writer.writerows(sources)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("raw", type=Path)
    parser.add_argument("out", type=Path, nargs="?", default=SRC / "providers/fixtures/coastal")
    args = parser.parse_args()
    extract(args.raw, args.out)
