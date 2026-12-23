"""Freight, inland traffic and regional activity. No inferred zeros."""

import csv
import io
import itertools
import json
import zipfile
from collections import defaultdict
from datetime import date, timedelta
from urllib.parse import quote

from hydro import dates
from io_data import CACHE, cached, emit, get, rec, remember


def rows(title, url):
    with get(title, url).open(encoding="utf8") as f:
        yield from csv.DictReader(f)


def socrata(domain, key, field):
    q = quote("date>='2019-01-01" + field + "' AND date<'2026-01-01" + field + "'")
    return "https://" + domain + "/resource/" + key + ".csv?$limit=120000&$where=" + q


def barges():
    url = socrata("agtransport.usda.gov", "w6ip-grsn", "T00:00:00.000")
    table = defaultdict(dict)
    for r in rows("lock.csv", url):
        k = (r["direction"], r["type"], r["date"][:10])
        assert k not in table[r["lock"]]
        table[r["lock"]][k] = int(r["barge_count"])
    labels = [
        str(d) for d in dates(date(2019, 1, 5), date(2026, 1, 3), timedelta(days=7))
    ]
    for key, name, region in [
        ("Miss Locks 27", "Locks 27", "Mississippi"),
        ("Ohio Olmsted", "Olmsted", "Ohio"),
        ("Ark Lock 1", "Lock 1", "Arkansas"),
    ]:
        points = table[key]

        def cell(direction, t, points=points):
            return [points.get((direction, t, d)) for d in labels]

        grain = cell("Down", "Grain, Loaded")
        other = cell("Down", "Non-Grain, Loaded")
        down = [
            a + b if a is not None and b is not None else None
            for a, b in zip(grain, other)
        ]
        series = [
            ("Down loaded", down),
            ("Up loaded", cell("Up", "Loaded")),
            ("Down empty", cell("Down", "Empty")),
            ("Up empty", cell("Up", "Empty")),
            ("Down grain", grain),
            ("Down other loads", other),
        ]
        yield rec(
            region.lower(),
            name,
            region + " River",
            "USDA AMS",
            url,
            "Weekly movements. Down loaded = grain + other loaded. A barge can pass multiple locks.",
            "Week",
            range(len(labels)),
            labels,
            [(n, "barges", v) for n, v in series],
        )


def border():
    url = "https://data.bts.gov/resource/keg4-3bc2.csv?$limit=100000&$where=date%3E%3D%272019-01-01%27%20AND%20date%3C%272026-01-01%27"
    table = defaultdict(dict)
    places = {}
    for r in rows("borders", url):
        code = r["port_code"]
        places[code] = r
        k = (r["measure"], r["date"][:7])
        assert k not in table[code]
        table[code][k] = int(r["value"]) if r["value"] else None
    labels = [f"{y}-{m:02}" for y in range(2019, 2026) for m in range(1, 13)]
    for code, r in sorted(
        places.items(), key=lambda p: (p[1]["port_name"] != "Laredo", p[1]["port_name"])
    ):
        series = []
        for key in ["Trucks", "Trains", "Personal Vehicles", "Buses", "Pedestrians"]:
            v = [table[code].get((key, d)) for d in labels]
            if sum(n is not None for n in v) >= 12 and any(v):
                series.append((key, "entries", v))
        if series:
            note = (
                r["border"]
                + " / Inbound only. An empty month has no published count for that mode."
            )
            yield rec(
                code,
                r["port_name"],
                r["state"],
                "BTS / CBP " + code,
                url,
                note,
                "Month",
                range(len(labels)),
                labels,
                series,
                (r["latitude"], r["longitude"]),
            )


def finnish_rail():
    base = "https://rata.digitraffic.fi/api/v1/"
    stations = {
        r["stationShortCode"]: r["stationName"]
        for r in json.loads(get("stations", base + "metadata/stations").read_bytes())
    }
    for i in range(6, -1, -1):
        day = "2026-12-" + str(i + 11)
        url = base + "trains/" + day + "/106"
        data = json.loads(
            get("train" if i == 6 else "train" + str(i), url).read_bytes()
        )[0]
        stops = defaultdict(dict)
        for r in data["timeTableRows"]:
            if r["trainStopping"] and not r["cancelled"] and r.get("actualTime"):
                stops[r["stationShortCode"]][r["type"]] = r["differenceInMinutes"]
        a = [s.get("ARRIVAL") for s in stops.values()]
        b = [s.get("DEPARTURE") for s in stops.values()]
        recovery = [i - j if None not in [i, j] else None for i, j in zip(a, b)]
        note = "Train 106 / stopping points in travel order. Positive recovery = minutes regained at a stop."
        yield rec(
            day,
            "Train 106 / " + day,
            "Finland",
            "Fintraffic / CC BY 4.0",
            url,
            note,
            "Stop",
            range(len(stops)),
            [stations[s] for s in stops],
            [
                ("Arrival delay", "min", a),
                ("Departure delay", "min", b),
                ("Dwell recovery", "min", recovery),
            ],
            overlay=True,
        )


def gdp():
    url = "https://apps.bea.gov/regional/zip/SAGDP.zip"
    table = defaultdict(list)
    codes = {
        "1": "All industries",
        "12": "Manufacturing",
        "11": "Construction",
        "36": "Transport & storage",
        "45": "Information",
        "83": "Government",
    }
    with (
        zipfile.ZipFile(get("stateGDP", url)) as z,
        z.open("SAGDP9__ALL_AREAS_1997_2025.csv") as raw,
    ):
        reader = csv.DictReader(
            io.TextIOWrapper(raw, encoding="latin1"), skipinitialspace=True
        )
        years = reader.fieldnames[8:]
        for r in reader:
            code = r["GeoFIPS"]
            if (
                not code.isdigit()
                or int(code) > 56000
                or code == "00000"
                or r["LineCode"] not in codes
            ):
                continue
            assert r["Unit"] == "Millions of chained 2017 dollars"
            v = [float(r[y]) if r[y] and "(" not in r[y] else None for y in years]
            if any(v):
                table[(code, r["GeoName"])].append(
                    (codes[r["LineCode"]], "M 2017 USD", v)
                )
    assert len(table) == 51
    for (code, name), series in table.items():
        yield rec(
            code,
            name,
            "United States",
            "BEA SAGDP9 / Sep 2026",
            url,
            "Real value added by industry. Millions of chained 2017 USD. Components are nonadditive.",
            "Year",
            map(int, years),
            years,
            series,
        )


EU = "https://ec.europa.eu/eurostat/api/dissemination/statistics/1.0/data/mar_go_qm_cYEAR?lang=en&rep_mar=SITE&cargo=TOTAL"
PORTS = [
    "NL_0NLRTM",
    "BE_0BE003",
    "DE_1DEHAM",
    "DE_1DEBRV",
    "ES_2ESBCN",
    "FI_0FIHEL",
    "FI_0FI002",
    "FI_0FIRAU",
    "FI_0FITKU",
    "FI_0FITOR",
]
FI_URL = "https://pxdata.stat.fi/PxWeb/api/v1/en/StatFin/uvliik/12iy.px"


def cells(d):
    axes = []
    for k in d["id"]:
        order = d["dimension"][k]["category"]["index"]
        axes.append(sorted(order, key=order.get))
    values = d["value"]
    for i, k in enumerate(itertools.product(*axes)):
        v = values.get(str(i)) if isinstance(values, dict) else values[i]
        if v is not None and not d.get("status", {}).get(str(i)):
            yield k, v


def partners():
    periods = [f"{y}-Q{q}" for y in range(2023, 2026) for q in range(1, 5)]
    for port in PORTS:
        table = defaultdict(dict)
        for year in [2024, 2026]:
            url = EU.replace("SITE", port).replace("YEAR", str(year))
            d = json.loads(get(port + str(year), url).read_bytes())
            names = d["dimension"]["par_mar"]["category"]["label"]
            title = d["dimension"]["rep_mar"]["category"]["label"][port]
            assert d["id"] == [
                "freq",
                "par_mar",
                "direct",
                "cargo",
                "loadstat",
                "unit",
                "rep_mar",
                "time",
            ]
            for (freq, partner, direction, cargo, load, unit, p, when), val in cells(d):
                assert (unit, p, freq, cargo) == ("TEU", port, "Q", "TOTAL")
                if when in periods and partner not in (
                    "TOTAL",
                    "UNK",
                    "UNK_NSP",
                    "AGG_NSP",
                ):
                    table[partner][direction, load, when] = val
        good = []
        for code, values in table.items():
            series = []
            for direction, load, name in [
                ("TOTAL", "TOTAL", "Both ways"),
                ("IN", "TOTAL", "Inbound"),
                ("OUT", "TOTAL", "Outbound"),
                ("TOTAL", "EMPTY", "Empty"),
            ]:
                v = [values.get((direction, load, d)) for d in periods]
                if sum(n is not None for n in v) >= 3:
                    series.append((name, "TEU", v))
            if (
                len(series) >= 2
                and series[0][0] == "Both ways"
                and sum(v is not None for v in series[0][2]) >= 8
            ):
                good.append((sum(i or 0 for i in series[0][2]), code, series))
        for total, code, series in sorted(good, reverse=True):
            if total <= 0:
                continue
            note = "Partner area, not a named port. 2023-25, total containers include empty TEU. Missing quarters left blank."
            yield rec(
                (port + "-" + code).lower(),
                title + " / " + names[code],
                port[:2],
                "Eurostat / " + code,
                url,
                note,
                "Quarter",
                range(12),
                periods,
                series,
            )


def finnish_port_table():
    """Keep the response as the measured input on both cold and warm builds."""
    path = CACHE / "finn.json"
    if path.is_file():
        return json.loads(remember(path).read_bytes())

    import requests

    opts = []
    for variable in json.loads(cached("finn", FI_URL).read_bytes())["variables"]:
        code = variable["code"]
        args = variable["values"]
        if "liikenne" in code:
            args = ["SSS"]
        elif "timep" in code:
            args = [s for s in args if "2019" <= s < "2026"]
        elif "cont" in code:
            args = ["teut"]
        opts.append({"code": code, "selection": {"filter": "item", "values": args}})
    response = requests.post(
        FI_URL,
        json={"query": opts, "response": {"format": "json-stat2"}},
        timeout=60,
    )
    response.raise_for_status()
    table = json.loads(response.content)
    if not {"id", "dimension", "value"} <= table.keys():
        raise ValueError("Missing Finnish port table dimensions or values")
    tmp = path.with_suffix(".json.part")
    tmp.write_bytes(response.content)
    tmp.replace(path)
    remember(path)
    return table


def finland():
    d = finnish_port_table()
    table = defaultdict(dict)
    for (port, direction, scope, month, unit), v in cells(d):
        assert unit == "teut" and scope == "SSS"
        table[port][direction, month] = v
    names = d["dimension"][d["id"][0]]["category"]["label"]
    months = [f"{y}M{i:02}" for y in range(2019, 2026) for i in range(1, 13)]
    for port, values in table.items():
        if port == "SSSSS" or len(values) != 252:
            continue
        series = [
            (label, "TEU", [values[code, m] for m in months])
            for code, label in [
                ("SSS", "Foreign traffic"),
                ("001", "Imports"),
                ("000", "Exports"),
            ]
        ]
        assert all(abs(a - b - c) <= 1 for a, b, c in zip(*(x[2] for x in series)))
        yield rec(
            port.lower(),
            names[port],
            "Finland",
            "Statistics Finland / 12iy",
            FI_URL,
            "Foreign shipping, includes transit. Published monthly total can differ from imports plus exports by one TEU.",
            "Month",
            range(len(months)),
            [m.replace("M", "-") for m in months],
            series,
        )


if __name__ == "__main__":
    for k, func in [
        ("barges", barges),
        ("entries", border),
        ("stops", finnish_rail),
        ("production", gdp),
        ("finnish", finland),
        ("partners", partners),
    ]:
        emit(k, func())
