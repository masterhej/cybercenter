"""Hydrologic years, first-of-month groundwater samples and ocean field records."""

import csv
import hashlib
import io
import json
import time
from collections import defaultdict
from datetime import date
from zipfile import ZipFile

from io_data import emit, get, rec

OGC = "https://api.waterdata.usgs.gov/ogcapi/v0/collections/"
FOG = "https://wgms.ch/downloads/DOI-WGMS-FoG-2026-02-10.zip"
BATS = "https://datadocs.bco-dmo.org/file/M7y34XQFy0E9D/893182_v8_bats_primary_production.csv"
HOT = "https://datadocs.bco-dmo.org/file/XY4AqAYiGJgrXw/737393_v4_hot_particle_flux.csv"
CPC = "https://www.cpc.ncep.noaa.gov/data/indices/ersst5.nino.mth.91-20.ascii"


def paced(name, url):
    from io_data import CACHE

    if not (CACHE / name).is_file():
        time.sleep(2)
    return json.loads(get(name, url).read_bytes())


def wells():
    dates = [f"{y}-{m:02d}" for y in range(2019, 2026) for m in range(1, 13)]
    sites = defaultdict(dict)
    for month in dates:
        day = month + "-01"
        url = (
            OGC
            + f"daily/items?parameter_code=72019&statistic_id=00003&datetime={day}&limit=5000&f=json"
        )
        page = paced(f"usgs-{day}.json", url)
        assert len(page["features"]) == page["numberReturned"] < 5000
        for feature in page["features"]:
            row = feature["properties"]
            if (
                row["approval_status"] != "Approved"
                or row["qualifier"]
                or row["value"] is None
            ):
                continue
            assert (
                row["parameter_code"],
                row["statistic_id"],
                row["unit_of_measure"],
                row["time"],
            ) == ("72019", "00003", "ft", day)
            series = sites[(row["monitoring_location_id"], row["time_series_id"])]
            assert month not in series
            series[month] = float(row["value"])
    # A 72-month minimum also prevents combining distinct deployments with the same site code.
    selected = {}
    for (site, _), series in sites.items():
        if len(series) >= 72:
            assert site not in selected
            selected[site] = series
    names = {}
    keys = sorted(selected)
    for start in range(0, len(keys), 70):
        ids = ",".join(keys[start : start + 70])
        digest = hashlib.sha256(ids.encode()).hexdigest()[:16]
        meta = paced(
            "wells-" + digest + ".json",
            OGC + f"monitoring-locations/items?f=json&id={ids}&limit=100",
        )
        for feature in meta["features"]:
            site = feature["properties"]["id"]
            assert site in selected and site not in names
            names[site] = feature
    assert names.keys() == selected.keys()
    for site in keys:
        feature = names[site]
        info = feature["properties"]
        lon, lat = feature["geometry"]["coordinates"][:2]
        name = " ".join(
            info["monitoring_location_name"].removeprefix("Local number, ").split()
        )
        state = info["state_name"]
        county = info["county_name"] or ""
        yield rec(
            site,
            name,
            state + " / US",
            "USGS / " + site,
            "https://waterdata.usgs.gov/monitoring-location/" + site + "/",
            "First day of each month only. Approved daily mean depth below land surface. Larger values mean deeper water.",
            "Month",
            range(2019 * 12, 2026 * 12),
            dates,
            [("Day 1 depth", "ft", [selected[site].get(m) for m in dates])],
            (lat, lon),
            aliases=county + " " + state,
        )


def glaciers():
    def rows(z, name):
        with z.open("data/" + name + ".csv") as f:
            yield from csv.DictReader(io.TextIOWrapper(f, encoding="utf-8-sig"))

    groups = defaultdict(dict)
    with ZipFile(get("wgms-fog.zip", FOG)) as z:
        assert json.loads(z.read("datapackage.json"))["version"] == "2026-02-10"
        sites = {r["id"]: r for r in rows(z, "glacier")}
        for r in rows(z, "mass_balance"):
            if not r["annual_balance"]:
                continue
            series = groups[r["glacier_id"]]
            year = int(r["year"])
            assert year not in series
            series[year] = r
    for code, series in sorted(groups.items(), key=lambda item: -len(item[1])):
        if len(series) < 10:
            continue
        site = sites[code]
        years = list(range(min(series), max(series) + 1))
        fields = []
        for key, name in [
            ("annual_balance", "Net"),
            ("winter_balance", "Winter"),
            ("summer_balance", "Summer"),
            ("annual_balance_unc", "Net uncertainty"),
        ]:
            values = [series.get(y, {}).get(key) for y in years]
            if sum(bool(v) for v in values) >= 2:
                fields.append(
                    (name, "m w.e.", [float(v) if v else None for v in values])
                )
        yield rec(
            "wgms-" + code,
            site["short_name"].title(),
            site["country"]
            + " / "
            + site["gtng_region"].split("_", 1)[-1].replace("_", " ").title(),
            "WGMS / " + code,
            "https://doi.org/10.5904/wgms-fog-2026-02-10",
            "Hydrological year. Positive balance is gain in metres of water equivalent. Seasons and net uncertainty where reported.",
            "Year",
            years,
            list(map(str, years)),
            fields,
            (float(site["latitude"]), float(site["longitude"])),
            aliases=site["glims_id"],
            overlay=True,
        )


def pacific():
    values = {}
    for row in get("nino-ersst5.txt", CPC).read_text().splitlines()[1:]:
        y, m, *v = row.split()
        if 1950 <= int(y) <= 2025:
            assert len(v) == 8 and all(-20 < float(t) < 40 for t in v)
            key = int(y) * 12 + int(m) - 1
            assert key not in values
            values[key] = list(map(float, v))
    x = list(range(1950 * 12, 2026 * 12))
    assert set(x) == values.keys()
    for i, name in [(3, "3.4"), (0, "1+2"), (1, "3"), (2, "4")]:
        yield rec(
            "nino" + name.replace(".", "").replace("+", ""),
            "Nino " + name,
            "Tropical Pacific",
            "NOAA CPC / ERSSTv5",
            CPC,
            "Monthly sea surface temperatures and departures from 1991-2020. Single months do not define an ENSO event.",
            "Month",
            x,
            [f"{k // 12}-{k % 12 + 1:02d}" for k in x],
            [
                (label, "C", [values[k][2 * i + j] for k in x])
                for j, label in [(1, "Anomaly"), (0, "SST")]
            ],
        )


def ocean():
    # Retain the measured depth per bottle. Each cruise is a profile, not a fixed-depth interpolation.
    profiles = defaultdict(dict)
    with get("bats_prod.csv", BATS).open(encoding="utf-8-sig") as f:
        for r in csv.DictReader(f):
            if r["QF1_Depth"] != "2" or not r["Depth"]:
                continue
            series = profiles[(r["Cruise_num"], r["Date"], r["Cast_num"])]
            depth = float(r["Depth"])
            # 1037501005 has two different verified pp readings at 40.1 m.
            # Retain the depth as a gap instead of choosing one bottle value.
            if depth in series:
                assert r["ID"] == series[depth]["ID"] == "1037501005" and depth == 40.1
                r = {**r, "QF10_pp": "9", "QF3_Temp": "9", "QF4_Sal": "9"}
            series[depth] = r
    for (code, day, cast), profile in sorted(
        profiles.items(), key=lambda v: v[0][1], reverse=True
    ):
        x = sorted(profile)
        fields = []
        for key, flag, label, unit in [
            ("pp", "QF10_pp", "Production", "mg C/m3/d"),
            ("Temp", "QF3_Temp", "Temperature", "C"),
            ("Sal", "QF4_Sal", "Salinity", "PSS-78"),
        ]:
            values = [
                float(profile[d][key])
                if profile[d][flag] == "2" and profile[d][key]
                else None
                for d in x
            ]
            if sum(v is not None for v in values) >= 5:
                fields.append((label, unit, values))
        if not fields or fields[0][0] != "Production":
            continue
        lead = profile[x[0]]
        coords = (
            (float(lead["Latitude_CTD_in"]), float(lead["Longitude_CTD_in"]))
            if lead["Latitude_CTD_in"] and lead["Longitude_CTD_in"]
            else None
        )
        yield rec(
            f"bats-{code}-{cast}",
            day + " / " + code,
            "Bermuda / Sargasso Sea",
            "BATS / BCO-DMO v8",
            "https://doi.org/10.26008/1912/bco-dmo.893182.8",
            "Verified bottle depths. Production is mean light minus dark incubation per cubic metre per day. Independent scales.",
            "m",
            x,
            [f"{d:g}" for d in x],
            fields,
            coords,
        )


def traps():
    series = defaultdict(dict)
    with get("hot_flux.csv", HOT).open(encoding="utf-8-sig") as f:
        for r in csv.DictReader(f):
            if r["Treatment"] != "I":
                continue
            depth = r["Depth"]
            day = r["Start_ISO_DateTime_UTC"][:10]
            assert day not in series[depth]
            series[depth][day] = r
    for depth, table in sorted(series.items(), key=lambda pair: -len(pair[1])):
        if len(table) < 12:
            continue
        days = sorted(table)
        fields = []
        for name in ("Carbon", "Nitrogen", "Phosphorus", "Mass", "Silica"):
            values = [table[day][name + "_flux"] for day in days]
            if sum(bool(v) for v in values) > 10:
                fields.append(
                    (name, "mg/m2/d", [float(v) if v else None for v in values])
                )
        yield rec(
            "hot-" + depth,
            "ALOHA / " + depth + " m",
            "Hawaii / Pacific",
            "HOT / BCO-DMO v4",
            "https://doi.org/10.26008/1912/bco-dmo.737393.4",
            "Mean sinking flux by deployment start date. Individually sampled traps only. Separate scales. Site marker is nominal.",
            "Date",
            [date.fromisoformat(d).toordinal() for d in days],
            days,
            fields,
            (22.75, -158.0),
        )


if __name__ == "__main__":
    emit("glaciers", glaciers())
    emit("basins", pacific())
    emit("bats", ocean())
    emit("traps", traps())
    emit("wells", sorted(wells(), key=lambda r: (r["region"], r["name"])))
