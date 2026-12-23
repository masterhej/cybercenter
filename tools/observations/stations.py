"""Replays with station-local references, measurement depths and availability."""

import datetime as dt
import json
import math
import re
import zipfile

from hydro import dates
from io_data import emit, get, rec

PSM = "https://psmsl.org/data/obtaining/"
VLM = "https://geodesy.unr.edu/vlm/GPS_VLM_at_TideGauges_LongTable.txt"


def levels():
    z = zipfile.ZipFile(get("psmsl.zip", PSM + "rlr.monthly.data/rlr_monthly.zip"))
    vlm = get("vlm", VLM).read_text(encoding="utf-8").splitlines()
    gps = {
        line.split()[1]: vlm[i + 1].split()[1:]
        for i, line in enumerate(vlm[:-1])
        if line.startswith(">>") and vlm[i + 1].startswith("##")
    }
    locations = [
        [c.strip() for c in s.split(";")]
        for s in z.read("rlr_monthly/filelist.txt").decode("utf8").splitlines()
    ]
    for code, lat, lon, title, _, _, flag in sorted(
        locations, key=lambda a: (a[0] != "202", a[3])
    ):
        if flag != "N":
            continue
        rows = z.read("rlr_monthly/data/" + code + ".rlrdata").decode().splitlines()
        table = {}
        for row in rows:
            t, n, missing, quality = row.split(";")
            if int(quality) != 0 or int(missing) != 0 or int(n) == -99999:
                continue
            month = int(float(t) * 12)
            if month < 2026 * 12:
                table[month] = int(n)
        # At least 22.5 complete years' worth of months within the 1991-2020 reference.
        ref = [x for m, x in table.items() if 1991 * 12 <= m < 2021 * 12]
        if len(ref) < 270 or len(table) < 480:
            continue
        mean = sum(ref) / len(ref)
        span = range(min(table), max(table) + 1)
        labels = [f"{m // 12}-{1 + m % 12:02}" for m in span]
        anomaly = [round(table[i] - mean, 2) if i in table else None for i in span]
        absolutes = [table.get(i) for i in span]
        extra = ""
        if code in gps:
            x, y, v, e, *_ = map(float, gps[code])
            if (
                abs(float(lat) - y) < 0.01
                and abs(float(lon) - x) < 0.01
                and math.isfinite(v + e)
                and abs(v) < 100
                and 0 < e < 10
            ):
                extra = f"NGL uplift {v:+.2f} +/- {e:.2f} mm/yr, separate. "
        note = (
            extra
            + f"Local datum. Anomaly from {len(ref)} months in 1991-2020. Unflagged complete months only."
        )
        yield rec(
            "psmsl-" + code,
            re.sub(r"\bIii\b", "III", title.title()),
            "Local RLR",
            "PSMSL / " + code,
            PSM + "stations/" + code + ".php",
            note,
            "Month",
            span,
            labels,
            [("Relative anomaly", "mm", anomaly), ("RLR level", "mm", absolutes)],
            (lat, lon),
        )


SCAN = "https://wcc.sc.egov.usda.gov/awdbRestApi/services/v1/data?stationTriplets=SITE&elements=SMS:-2,SMS:-4,SMS:-8,SMS:-20,SMS:-40&duration=DAILY&beginDate=2025-01-01&endDate=2025-12-31"


def islands():
    sites = json.loads(
        get(
            "scan",
            "https://wcc.sc.egov.usda.gov/awdbRestApi/services/v1/stations?stationTriplets=*:*:SCAN",
        ).read_bytes()
    )
    days = list(map(str, dates(dt.date(2025, 1, 1), dt.date(2026, 1, 1))))
    for s in sites:
        if s["stationId"] not in [
            "2066",
            "2188",
            "2045",
            "2052",
            "2097",
            "2102",
            "15",
            "2232",
            "2238",
            "2101",
            "2099",
        ] or s["stateCode"] not in ["HI", "PR"]:
            continue
        code = s["stationTriplet"]
        url = SCAN.replace("SITE", code)
        d = json.loads(get("v" + s["stationId"], url).read_bytes())[0]
        assert d["stationTriplet"] == code
        tracks = []
        for block in d["data"]:
            item = block["stationElement"]
            assert item["storedUnitCode"] == "pct" and item["elementCode"] == "SMS"
            depth = -item["heightDepth"]
            raw = {
                r["date"]: r["value"]
                for r in block["values"]
                if r.get("value") is not None and 0 <= r["value"] <= 100
            }
            if len(raw) >= 120:
                tracks.append((depth, [raw.get(t) for t in days]))
        if not tracks:
            continue
        yield rec(
            "scan-" + s["stationId"],
            s["name"],
            s["stateCode"],
            "USDA NRCS / " + code,
            url,
            "Daily soil moisture at sensor depth in inches / 2025 local station days. No gap filling.",
            "Date",
            range(len(days)),
            days,
            [(str(depth) + " in", "%", series) for depth, series in sorted(tracks)],
            (s["latitude"], s["longitude"]),
            overlay=True,
        )


def seasonal():
    labels = [
        d.strftime("%m-%d") for d in dates(dt.date(2022, 4, 1), dt.date(2022, 8, 1))
    ]
    fr = "https://api.weather.gc.ca/collections/hydrometric-daily-mean/items?f=json&STATION_NUMBER=08MF005&datetime=2022-04-01%2F2023-07-31&limit=500"
    th = "https://environment.data.gov.uk/hydrology/id/measures/8496ce69-482c-406a-a2f0-ac418ef8f099-flow-m-86400-m3s-qualified/readings.json?mineq-date=2022-04-01&maxeq-date=2023-07-31&_view=full"
    ca = [
        q["properties"] for q in json.loads(get("fraser", fr).read_bytes())["features"]
    ]
    uk = json.loads(get("thames", th).read_bytes())["items"]
    for code, name, region, credit, url, table, coords in [
        (
            "hope",
            "Fraser at Hope",
            "British Columbia",
            "ECCC / 08MF005",
            fr,
            {r["DATE"]: (r["DISCHARGE"], r["DISCHARGE_SYMBOL_EN"]) for r in ca},
            (49.38596, -121.45424),
        ),
        (
            "kingston",
            "Thames at Kingston",
            "England",
            "Environment Agency",
            th,
            {
                r["date"]: (
                    r["value"],
                    None if r["quality"] == "Good" else r["quality"],
                )
                for r in uk
            },
            None,
        ),
    ]:
        tracks = []
        for year in ["2022", "2023"]:
            v = [table[year + "-" + d] for d in labels]
            tracks.append(
                (year, "m3/s", [round(n, 3) if not flag else None for n, flag in v])
            )
        note = "April to July daily discharge / separate years. Estimated or ice-affected readings are gaps."
        yield rec(
            code,
            name,
            region,
            credit,
            url,
            note,
            "Date",
            range(len(labels)),
            labels,
            tracks,
            coords,
            overlay=True,
        )

    # The Hutt sites share a local clock. June is outside daylight saving.
    import xml.etree.ElementTree as ET

    for station in ("Taita Gorge", "Birchville"):
        tracks = []
        site = "Hutt River at " + station
        for year in (2024, 2025):
            url = f"https://hilltop.gw.govt.nz/Data.hts?Service=Hilltop&Request=GetData&Site={site.replace(' ', '%20')}&Measurement=Flow&From={year}-06-01&To={year}-07-01"
            root = ET.parse(get(f"hutt-{station[0]}{year}", url))
            assert (
                root.findtext("Agency") == "GWRC"
                and root.find("Measurement").get("SiteName") == site
            )
            assert (
                root.findtext(".//ItemName") == "Flow"
                and root.findtext(".//Units") == "m³/sec"
            )
            readings = {
                dt.datetime.fromisoformat(r.findtext("T")): float(r.findtext("I1"))
                for r in root.findall(".//E")
                if r.findtext("I1")
            }
            times = dates(
                dt.datetime(year, 6, 1),
                dt.datetime(year, 7, 1),
                dt.timedelta(minutes=5),
            )
            assert len(readings) >= len(times) * 0.9 and min(readings.values()) >= 0
            tracks.append(
                (
                    str(year),
                    "m3/s",
                    [round(readings[t], 3) if t in readings else None for t in times],
                )
            )
        yield rec(
            "hutt-" + station.split()[0].lower(),
            site,
            "New Zealand",
            "Greater Wellington / CC BY 4.0",
            url,
            "June discharge every 5 minutes / Hilltop local clock. Each year shown separately. Provisional.",
            "Local",
            [i * 5 for i in range(len(times))],
            [t.strftime("%m-%d %H:%M") for t in times],
            tracks,
            overlay=True,
        )


def magnetic():
    for day, label in [(12, "Storm"), (14, "Quiet")]:
        series = []
        for code, name in [("HON", "Honolulu"), ("GUA", "Guam")]:
            url = f"https://geomag.usgs.gov/ws/data/?id={code}&starttime=2025-11-{day}T00:00:00Z&endtime=2025-11-{day + 1}T00:00:00Z&elements=H,D,Z&sampling_period=60&format=json"
            d = json.loads(get("hdz" + code + str(day), url).read_bytes())
            labels = [t[11:16] for t in d["times"][:1440]]
            assert (
                len(set(labels)) == 1440
                and labels[0] == "00:00"
                and labels[-1] == "23:59"
            )
            value = d["values"][0]
            assert value["metadata"]["element"] == "H"
            values = value["values"][:1440]
            assert all(n and 10000 < n < 60000 for n in values)
            series.append((name, "nT", [round(n - values[0], 3) for n in values]))
        date = f"2025-11-{day}"
        yield rec(
            date,
            label + " / " + date,
            "Pacific",
            "USGS HON + GUA",
            url,
            "Horizontal intensity relative to 00 UTC at each site. Kp is planetary. No local storm rating.",
            "UTC",
            range(1440),
            labels,
            series,
            overlay=True,
        )


if __name__ == "__main__":
    emit("islands", islands())
    emit("seasons", seasonal())
    emit("fields", magnetic())
    emit("relative", levels())
