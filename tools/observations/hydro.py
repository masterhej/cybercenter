"""Public station observations. Keep holes, datum labels and local days intact."""

import csv
import hashlib
import io
import json
import zipfile
import zlib
from collections import defaultdict
from datetime import date, datetime, timedelta

from io_data import FIXTURES, emit, get, rec

GHCN = "https://www.ncei.noaa.gov/pub/data/ghcn/daily/"
SITES = [
    "USW00023234",
    "USW00094728",
    "USW00094846",
    "USW00023174",
    "USW00026451",
    "USW00024233",
    "USW00021504",
    "USW00012839",
    "USW00003017",
    "USW00013881",
    "USW00022521",
    "USW00023183",
    "USW00012960",
    "USW00024033",
    "USW00025309",
    "USW00013967",
    "USW00013876",
    "USW00014739",
]
SNOW = "https://zenodo.org/records/19075529"
NWPS = "https://api.water.noaa.gov/nwps/v1/gauges/"
COOPS = "https://api.tidesandcurrents.noaa.gov/api/prod/datagetter?"
GL = ["9014098", "9014070", "9034052", "9044049", "9044020"]


def dates(first, stop, step=timedelta(days=1)):
    return [first + step * i for i in range((stop - first) // step)]


def daily():
    days = dates(date(2021, 1, 1), date(2026, 1, 1))
    names = {
        s[:11]: s
        for s in get("ghcnmeta", GHCN + "ghcnd-stations.txt")
        .read_text(encoding="utf-8")
        .splitlines()
        if s[:11] in SITES
    }
    elements = {
        "TMAX": ("Daily high", "deg C", 10),
        "TMIN": ("Daily low", "deg C", 10),
        "PRCP": ("Precipitation", "mm", 10),
        "SNWD": ("Snow depth", "mm", 1),
    }
    for code in SITES:
        meta = names[code]
        url = GHCN + "all/" + code + ".dly"
        data = defaultdict(dict)
        for row in get(code + ".dly", url).read_text(encoding="utf-8").splitlines():
            kind = row[17:21]
            if kind not in elements or row[11:15] not in [
                "2021",
                "2022",
                "2023",
                "2024",
                "2025",
            ]:
                continue
            for i in range(31):
                cell = row[21 + 8 * i : 29 + 8 * i]
                # No rejected, trace or accumulated multi-day values.
                if cell[6] != " " or cell[5] in "TP" or int(cell[:5]) == -9999:
                    continue
                day = date(int(row[11:15]), int(row[15:17]), i + 1)
                data[kind][day] = int(cell[:5]) / elements[kind][2]
        assert min(len(data[k]) for k in ["TMAX", "TMIN"]) > len(days) * 0.9
        series = [
            (n, u, [data[k].get(day) for day in days])
            for k, (n, u, _) in elements.items()
            if data[k] and max(data[k].values()) > 0
        ]
        title = (
            meta[41:71]
            .strip()
            .title()
            .replace("Ny City Cntrl Park", "New York Central Park")
            .replace(" Intl Ap", " Intl")
            .replace(" Ap", " Airport")
            .replace("Ohare", "O'Hare")
        )
        yield rec(
            code.lower(),
            title,
            meta[38:40] + " / US",
            "NOAA GHCN-D / " + code,
            url,
            "Local station days / 2021-25 / raw, no station-move adjustments. Trace or flagged days omitted.",
            "Date",
            range(len(days)),
            map(str, days),
            series,
            (meta[12:20], meta[21:30]),
        )


def snow():
    days = dates(date(2021, 10, 1), date(2023, 10, 1))
    labels = list(map(str, days))
    archive = get(
        "canswe.zip",
        SNOW.replace("org/records", "org/api/records")
        + "/files/CanSWE-CanEEN_1928-2025_v8.zip/content",
    )
    assert (
        hashlib.md5(archive.read_bytes()).hexdigest()
        == "8da577c2f2d7505c1b80d998cea7ac1f"
    )
    data = defaultdict(dict)
    with zipfile.ZipFile(archive) as z, z.open(z.namelist()[0]) as f:
        for row in csv.DictReader(io.TextIOWrapper(f)):
            if labels[0] <= row["time"] <= labels[-1] and row["type_mes"] == "2":
                data[row["station_id"]][row["time"]] = row

    def keep(r, field):
        if (
            r.get("qc_flag_" + field) == "b''"
            and r[field] not in ("", "nan")
            and float(r[field]) >= 0
        ):
            return float(r[field])

    for code, records in sorted(
        data.items(), key=lambda a: (a[0] != "BCE-2G03P", a[0])
    ):
        pair = [[keep(records.get(d, {}), k) for d in labels] for k in ("snw", "snd")]
        if sum(a is not None and b is not None for a, b in zip(*pair)) < 450:
            continue
        r = next(iter(records.values()))
        note = f"{r['source']} / {code} / {float(r['elevation']):.0f} m. Dated samples, depths in m. Missing or QC flags left blank."
        yield rec(
            code.lower(),
            r["station_name"].strip().title(),
            "Canada",
            "CanSWE v8 / " + code,
            SNOW,
            note,
            "Date",
            range(len(days)),
            labels,
            [("Snow water", "mm", pair[0]), ("Snow depth", "m", pair[1])],
            (r["lat"], r["lon"]),
        )


# NWPS stageflow is rolling. Freeze only the observation columns and station
# metadata needed for this interval, excluding forecasts and service fields.
POTOMAC = FIXTURES / "observations" / "potomac-input.json.z"


def capture_potomac():
    network = json.loads(
        get("net", NWPS + "BRKM2/riverflow").read_text(encoding="utf-8")
    )
    ordered = network["upstream"] + [network["startingPoint"]] + network["downstream"]
    snapshot = []
    for site in ordered:
        code = site["LID"]
        url = NWPS + code
        meta = json.loads(get(code + "meta", url).read_text(encoding="utf-8"))
        obs = json.loads(get(code, url + "/stageflow").read_text(encoding="utf-8"))[
            "observed"
        ]
        assert (obs["primaryUnits"], obs["secondaryUnits"]) == ("ft", "kcfs")
        data = {
            row["validTime"]: {k: row.get(k) for k in ("primary", "secondary")}
            for row in obs["data"]
            if "2026-11-24" <= row["validTime"] < "2026-12-23"
            and row["validTime"].endswith(":00:00Z")
        }
        assert data
        snapshot.append(
            [
                {"LID": code, "Name": site["Name"]},
                {k: meta[k] for k in ("state", "usgsId", "latitude", "longitude")},
                data,
            ]
        )
    POTOMAC.write_bytes(
        zlib.compress(json.dumps(snapshot, separators=(",", ":")).encode(), 9)
    )


def potomac():
    hours = dates(datetime(2026, 11, 24), datetime(2026, 12, 23), timedelta(hours=1))
    anchor = hours[0]
    for site, meta, values in json.loads(zlib.decompress(POTOMAC.read_bytes())):
        code = site["LID"]
        url = NWPS + code
        times = [h for h in hours if code != "WLLM2" or h.hour == 11]
        series = []
        for key, name, unit in [
            ("primary", "Local stage", "ft"),
            ("secondary", "Discharge", "kcfs"),
        ]:
            nums = [values.get(t.isoformat() + "Z", {}).get(key) for t in times]
            nums = [v if v is not None and v > -900 else None for v in nums]
            if sum(q is not None for q in nums) >= 2:
                series.append((name, unit, nums))
        name = (
            site["Name"]
            .split(" at ")[-1]
            .replace("Potomac River near Washington DC (Little Falls)", "Little Falls")
        )
        note = "Potomac River / Nov-Dec 2026 / hourly UTC except Williamsport at 11 UTC. Local zeros differ. Observations only."
        yield rec(
            code.lower(),
            name,
            meta["state"]["abbreviation"],
            "NOAA NWPS / " + code,
            url,
            note,
            "UTC",
            [(h - anchor).total_seconds() / 3600 for h in times],
            [h.strftime("%Y-%m-%d %H:%M") for h in times],
            series,
            (meta["latitude"], meta["longitude"]),
            aliases=("USGS " + meta["usgsId"]) if meta["usgsId"] else "NWPS " + code,
        )


def tides():
    for code in GL + ["9455920", "8654467"]:
        lake = code in GL
        ref = "IGLD" if lake else "MLLW"
        url = (
            COOPS
            + f"product=water_level&application=cybercenter&begin_date=20221222&end_date=20221225&units=metric&time_zone=gmt&format=csv&station={code}&datum={ref}"
        )
        meta = json.loads(
            get(
                "loc" + code,
                f"https://api.tidesandcurrents.noaa.gov/mdapi/prod/webapi/stations/{code}.json",
            ).read_text(encoding="utf-8")
        )["stations"][0]
        rows = list(
            csv.reader(
                get(("level" if lake else "tide") + code, url)
                .read_text(encoding="utf-8")
                .splitlines()
            )
        )
        times = dates(
            datetime(2022, 12, 22), datetime(2022, 12, 26), timedelta(minutes=6)
        )
        labels = [h.strftime("%Y-%m-%d %H:%M") for h in times]
        valid = {
            r[0]: float(r[1])
            for r in rows[1:]
            if r[7].strip() == "v"
            and all(n.strip() == "0" for n in r[3:7])
            and r[1].strip()
        }
        assert len(valid) > 900
        height = [valid.get(t) for t in labels]
        note = (
            "IGLD 1985 / Great Lakes" if lake else "MLLW / local tidal datum"
        ) + " / Verified 6 min UTC. Departure relative to first sample."
        yield rec(
            code,
            meta["name"],
            "IGLD 1985" if lake else "MLLW",
            "NOAA CO-OPS / " + code,
            url,
            note,
            "UTC",
            range(960),
            labels,
            [
                ("Water level", "m", height),
                (
                    "Departure",
                    "m",
                    [None if h is None else round(h - height[0], 3) for h in height],
                ),
            ],
            (meta["lat"], meta["lng"]),
        )


if __name__ == "__main__":
    emit("daily", daily())
    emit("potomac", potomac())
    emit("straits", tides())
    emit("snow", snow())
