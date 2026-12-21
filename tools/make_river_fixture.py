"""Capture one UTC day of agency responses for the River Gauge picker.

Keep the original response shapes, measurement IDs, quality, values and
timestamps. Both archive and live observations use the same Rust decoders.
"""
import argparse
from collections import defaultdict
from datetime import date, datetime, timedelta, timezone
import hashlib
import json
from pathlib import Path
import time
from urllib.parse import quote
from urllib.request import Request, urlopen
import xml.etree.ElementTree as et
import zlib

DAY = date(2026, 12, 20)
START = f"{DAY}T00:00:00Z"
END = f"{DAY + timedelta(days=1)}T00:00:00Z"
USGS = "https://api.waterdata.usgs.gov/ogcapi/v1/collections"
ECCC = "https://api.weather.gc.ca/collections"
PEGEL = "https://www.pegelonline.wsv.de/webservices/rest-api/v2/stations"
HUB = "https://hubeau.eaufrance.fr/api/v2/hydrometrie"
EA = "https://environment.data.gov.uk/flood-monitoring/id/stations"
WMIP = "https://water-monitoring.information.qld.gov.au/"
SMHI = "https://opendata-download-hydroobs.smhi.se/api/version/1.0/parameter/2"
OPW = "https://waterlevel.ie"
CHMI = "https://opendata.chmi.cz/hydrology"
HBRC = "https://data.hbrc.govt.nz/Envirodata/EMAR.hts?"
FOEN = "https://data.bafu.admin.ch/api"
RWS = "https://ddapi20-waterwebservices.rijkswaterstaat.nl/ONLINEWAARNEMINGENSERVICES/OphalenWaarnemingen"
NAVD88 = {"04294500", "04233500", "04240495", "09379900"}
ALIASES = {
    "01646500": "Washington DC",
    "01104500": "Boston",
    "05532500": "Chicago",
    "01358000": "Troy Albany",
    "04233500": "Finger Lakes",
    "09379900": "Colorado River",
    "09427500": "Colorado River",
    "11092450": "LA",
    "12113390": "Seattle",
    "CA-02OA016": "Montreal",
    "CA-02HC003": "Toronto",
    "DE-2730010": "Koeln",
    "DE-906": "Bodensee",
    "DE-23800745": "Heidelberg",
    "DE-10062000": "Regensburg",
    "UK-3400TH": "London",
    "IE-22071": "Killarney",
    "SE-2365": "Gotland",
    "CH-2028": "Lake Geneva",
    "CH-2026": "Lake Geneva",
    "CH-2027": "Lake Geneva",
    "CH-2207": "Lake Lucerne",
    "CH-2025": "Lake Lucerne",
    "CH-2209": "Lake Zurich",
    "CH-2014": "Lake Zurich",
    "CH-2022": "Lake Maggiore",
    "CH-2101": "Lake Lugano",
    "CH-2021": "Lake Lugano",
    "CH-2032": "Lake Constance",
    "CH-2043": "Lake Constance",
    "CH-2154": "Lake Neuchatel",
    "CH-2208": "Lake Biel",
    "CH-2093": "Lake Thun",
    "CH-2023": "Lake Brienz",
    "CH-2017": "Lake Zug",
    "CH-2288": "Rhine Falls",
    "NL-lobith_bovenrijn_tolkamer": "Rhine Rijn",
    "NL-arnhem_nederrijn": "Rhine Rijn",
    "NL-maastricht_sintpieter": "Meuse",
    "NL-maastricht_borgharen_maas_beneden": "Meuse",
    "NL-venlo": "Meuse",
}
PROVINCES = {
    "BC": "British Columbia", "AB": "Alberta", "SK": "Saskatchewan", "MB": "Manitoba",
    "ON": "Ontario", "QC": "Quebec", "NB": "New Brunswick", "PE": "Prince Edward Island",
    "NS": "Nova Scotia", "NL": "Newfoundland and Labrador", "YT": "Yukon",
    "NT": "Northwest Territories", "NU": "Nunavut",
}


def subset(row, names):
    return {key: row[key] for key in names.split()}


class Capture:
    def __init__(self, path, download):
        self.path = path
        path.mkdir(parents=True, exist_ok=True)
        self.download = download
        self.sources = []
        self.usgs = defaultdict(list)
        self.us_meta = {}
        self.de = {}
        self.fr = {}
        self.uk = {}
        self.au = defaultdict(list)
        self.hbrc = []
        self.ch = defaultdict(list)
        self.rws_flow = []

    def read_bytes(self, name, url, body=None):
        file = self.path / name
        if self.download and not file.exists():
            print(name, url)
            request = Request(url, body, {"Content-Type": "application/json"}) if body else url
            with urlopen(request, timeout=90) as response:
                file.write_bytes(response.read())
            time.sleep(1)
        body = file.read_bytes()
        self.sources.append(f"{hashlib.sha256(body).hexdigest()}  {name}")
        return body

    def read(self, name, url):
        return json.loads(self.read_bytes(name, url))

    def prepare(self, ids):
        for i in range(0, len(ids), 80):
            numbers = ",".join(ids[i:i+80])
            doc = self.read(f"us-meta-{i}", f"{USGS}/monitoring-locations/items?"
                            f"monitoring_location_number={numbers}&limit=500&f=json")
            for row in doc["features"]:
                if row["properties"]["agency_code"] == "USGS":
                    self.us_meta[row["properties"]["monitoring_location_number"]] = row
        for i in range(0, len(ids), 14):
            sites = ",".join("USGS-" + k for k in ids[i:i+14])
            doc = self.read("US-" + ids[i], f"{USGS}/continuous/items?monitoring_location_id={sites}"
                            f"&parameter_code=00060,00065,62615&time={START}/{END}&limit=10000&f=json")
            assert len(doc["features"]) < 10000
            for row in doc["features"]:
                p = row["properties"]
                site = p["monitoring_location_id"].removeprefix("USGS-")
                if p["parameter_code"] in ("00060", "62615" if site in NAVD88 else "00065"):
                    fields = ("time_series_id monitoring_location_id parameter_code time "
                              "value unit_of_measure approval_status")
                    self.usgs[site].append({"properties": subset(p, fields)})
        self.de = {s["number"]: s for s in self.read("de", f"{PEGEL}.json?includeTimeseries=true")}
        fr = self.read("fr3", f"{HUB}/referentiel/stations?en_service=true&size=10000&fields="
                       "code_site,libelle_site,libelle_station,code_station,latitude_station,longitude_station")
        self.fr = {s["code_station"]: s for s in fr["data"]}
        uk = self.read("uk", f"{EA}?parameter=flow")
        self.uk = {s["notation"]: s for s in uk["items"]}
        self.se = {s["key"]: s for s in self.read("swe-2", f"{SMHI}.json")["station"]}
        self.ie = {s["properties"]["ref"]: s for s in self.read("ie-geo", f"{OPW}/geojson/")["features"]}
        cz = self.read("cz3", f"{CHMI}/now/metadata/meta3.json")["data"]["data"]
        fields = cz["header"].split(",")
        self.cz = {s[1]: dict(zip(fields, s, strict=True)) for s in cz["values"]}
        stages = self.read_bytes("hbrc-ilist", HBRC + "service=Hilltop&request=SiteList&Measurement=Stage&Location=LatLong")
        flows = self.read_bytes("hbrc-flow", HBRC + "Service=Hilltop&Request=SiteList&Measurement=Flow&Location=LatLong")
        self.nz = {s.get("Name"): s for s in et.fromstring(stages).findall("Site")}
        self.nz_flow = {s.get("Name") for s in et.fromstring(flows).findall("Site")}

    def queensland(self, ids):
        for variable, unit in (("100.00", "Metres"), ("140.00", "Cumecs")):
            params = dict(site_list=",".join(ids), datasource="AT", varfrom="100.00",
                          varto=variable, start_time=f"{DAY:%Y%m%d}100000",
                          end_time=f"{DAY+timedelta(days=1):%Y%m%d}100000",
                          data_type="point", interval="hour", multiplier="1")
            args = dict(function="get_ts_traces", version="2", params=params)
            url = WMIP + "cgi/webservice.exe?" + quote(json.dumps(args, separators=(",", ":")))
            doc = self.read("au" + variable[:3], url)
            assert doc["error_num"] == 0 and doc["licence"] == "CC_40_BY"
            for row in doc["return"]["traces"]:
                assert row["site"] in ids and row["error_num"] == 0 and row["trace"]
                assert row["site_details"]["org_name"] == "Qld Water Monitoring"
                assert row["site_details"]["timezone"] == "10.0"
                assert row["varfrom_details"]["variable"] == "100.00"
                assert row["varto_details"]["variable"] == variable
                assert row["varto_details"]["units"] == unit
                self.au[row["site"]].append(row)

    def foen(self, ids):
        def query(name, fields):
            body = json.dumps({"query": "{water { observations {" + fields + "} }}"}).encode()
            doc = json.loads(self.read_bytes(name, FOEN, body))
            assert not doc.get("errors")
            return doc["data"]["water"]["observations"]

        fields = ('stations(where:{status:{_eq:"Aufgebaut"}},limit:1000)'
                  '{no name siteName riverName latitude longitude}')
        self.foen_meta = {s["no"]: s for s in query("ch-meta", fields)["stations"]}
        for i in range(0, len(ids), 10):
            sites = ids[i:i+10]
            fields = ('data_10min_mean(where:{station:{no:{_in:' + json.dumps(sites, separators=(",", ":"))
                      + '}},parameterName:{_in:["W","Q"]},timestamp:{_gte:"' + START + '",_lt:"' + END + '"}})'
                      + '{station{no} parameterName unitSymbol timestamp value releaseState}')
            rows = query("ch-" + sites[0], fields)["data_10min_mean"]
            for row in rows:
                number = row["station"]["no"]
                assert number in sites
                assert row["unitSymbol"] in {"Q": ("m3/s", "m³/s"), "W": ("m ü.M.",)}[row["parameterName"]]
                self.ch[number].append(row)

    def us(self, site, region):
        station = self.us_meta[site]
        lon, lat = station["geometry"]["coordinates"]
        p = station["properties"]
        detail = "NAVD 88 elevation (ft)" if site in NAVD88 else "flow (cfs) or stage (ft)"
        url = f"https://waterdata.usgs.gov/monitoring-location/USGS-{site}/"
        aliases = f"{p['state_name']} {p['monitoring_location_name']}"
        assert any(i["properties"]["value"] is not None for i in self.usgs[site])
        return (lat, lon, f"{region}, USA", f"USGS {site} / {detail}", url, aliases,
                {"features": self.usgs[site]})

    def ca(self, site, region):
        doc = self.read("CA-" + site, f"{ECCC}/hydrometric-realtime/items?f=json&"
                        f"STATION_NUMBER={site}&limit=1500&datetime={START}/{END}")
        assert 0 < len(doc["features"]) < 1500
        first = doc["features"][0]
        lon, lat = first["geometry"]["coordinates"]
        assert first["properties"]["PROV_TERR_STATE_LOC"] == region
        rows = [subset(i["properties"], "STATION_NUMBER DATETIME LEVEL DISCHARGE")
                for i in doc["features"]]
        assert all(r["STATION_NUMBER"] == site for r in rows)
        url = f"{ECCC}/hydrometric-stations/items/{site}?f=html"
        detail = "level (m)" if all(r["DISCHARGE"] is None for r in rows) else "flow (m3/s) and level (m)"
        aliases = f"{PROVINCES[region]} {first['properties']['STATION_NAME']}"
        return (lat, lon, f"{region}, Canada", f"ECCC {site} / {detail}", url, aliases,
                {"features": [{"properties": row} for row in rows]})

    def de_station(self, site):
        station = self.de[site]
        data = {}
        for row in station["timeseries"]:
            key = row["shortname"]
            if key in ("Q", "W"):
                assert row["unit"] == {"Q": "m³/s", "W": "cm"}[key]
                data[key] = self.read(f"DE-{site}-{key}", f"{PEGEL}/{site}/{key}/measurements.json?"
                                      f"start={START}&end={END}")
        assert data["W"]
        name = f"{station['water']['longname']} {station['longname']}"
        detail = "flow (m3/s) and level (m)" if "Q" in data else "level (m)"
        return (station["latitude"], station["longitude"], "Germany", f"WSV {site} / {detail}",
                f"https://www.pegelonline.wsv.de/gast/stammdaten?pegelnr={site}",
                f"Deutschland Pegelonline {name}", data)

    def fr_station(self, site, region):
        station = self.fr[site]
        doc = self.read("FR-" + site, f"{HUB}/observations_tr?code_entite={site}&"
                        f"date_debut_obs={START}&date_fin_obs={END}&size=3000&fields="
                        "code_station,grandeur_hydro,date_obs,resultat_obs,code_qualification_obs")
        assert 0 < doc["count"] == len(doc["data"])
        assert all(r["code_station"] == site for r in doc["data"])
        detail = "flow (m3/s) and level (m)" if any(r["grandeur_hydro"] == "Q"
                                                  for r in doc["data"]) else "level (m)"
        region = {"FR": "France", "Guiana": "French Guiana"}.get(region, f"{region}, FR")
        return (station["latitude_station"], station["longitude_station"], region,
                f"Hub'Eau {site} / {detail}", f"https://www.hydro.eaufrance.fr/stationhydro/{site}/synthese",
                f"France {station['libelle_station']}", {"data": doc["data"]})

    def uk_station(self, site):
        station = self.uk[site]
        doc = self.read("UK-" + site, f"{EA}/{site}/readings?startdate={DAY}&enddate={DAY}")
        items = [subset(r, "dateTime measure value") for r in doc["items"]]
        assert items and all(r["measure"].rsplit("/", 1)[1].startswith(site + "-") for r in items)
        flow = [r["measure"] for r in items if "-flow-" in r["measure"]]
        interval = "15 min mean" if any("-Mean-" in f for f in flow) else "instant"
        detail = f"{interval} flow (m3/s) and stage (m)" if flow else "stage (m)"
        return (station["lat"], station["long"], "England, UK", f"EA {site} / {detail}",
                f"{EA}/{site}.html", f"Environment Agency {station['riverName']}", {"items": items})

    def sweden(self, site):
        station = self.se[site]
        url = f"{SMHI}/station/{site}"
        doc = self.read(f"SE-{site}", f"{url}/period/latest-day/data.json")
        assert doc["parameter"]["key"] == "2" and doc["parameter"]["unit"] == "m³/s"
        assert doc["station"]["key"] == site and station["active"]
        assert doc["station"]["owner"] == station["owner"] == "SMHI"
        start = int(datetime.combine(DAY, datetime.min.time(), timezone.utc).timestamp()) * 1000
        rows = [r for r in doc["value"] if start <= r["date"] <= start + 86_400_000]
        assert rows and all(r["quality"] == "O" for r in rows)
        basin = station["catchmentName"].title()
        return (station["latitude"], station["longitude"], "Sweden",
                f"SMHI {site} / 15 min flow (m3/s) / {basin} basin",
                f"{url}.json", f"Sverige Vattenföring {basin}",
                {**subset(doc, "parameter station"), "value": rows})

    def swiss_network(self, site, area):
        fields = self.foen_meta[site]
        rows = self.ch[site]
        assert any(r["parameterName"] == "W" for r in rows)
        flow = "flow (m3/s), " if any(r["parameterName"] == "Q" for r in rows) else ""
        country = "Liechtenstein" if area == "LI" else "Switzerland"
        aliases = f"BAFU {fields['riverName']} {fields['name']}"
        if fields["riverName"] == "Rhein":
            aliases += " Rhine"
        return (fields["latitude"], fields["longitude"], country,
                f"FOEN {site} / 10 min means / {flow}elevation (m ASL)",
                f"https://www.hydrodaten.admin.ch/en/seen-und-fluesse/stations/{site}",
                aliases, {"data": {"water": {"observations": {"data_10min_mean": rows}}}})

    def rws_channel(self, site, channel):
        params = {"Locatie": {"Code": site}, "AquoPlusWaarnemingMetadata": {
            "AquoMetadata": {"Compartiment": {"Code": "OW"}, "Grootheid": {"Code": channel}}},
            "Periode": {"Begindatumtijd": START.replace("Z", ".000+00:00"),
                        "Einddatumtijd": END.replace("Z", ".000+00:00")}}
        doc = json.loads(self.read_bytes(f"NL-{site}-{channel}", RWS, json.dumps(params).encode()))
        assert doc["Succesvol"]
        datum, unit = ("NAP", "cm") if channel == "WATHTE" else ("NVT", "m3/s")
        series, = [s for s in doc["WaarnemingenLijst"]
                   if s["AquoMetadata"]["ProcesType"] == "meting"
                   and s["AquoMetadata"]["Hoedanigheid"]["Code"] == datum]
        location = series["Locatie"]
        assert location["Code"] == site and location["Coordinatenstelsel"] == "ETRS89"
        meta = series["AquoMetadata"]
        assert meta["Grootheid"]["Code"] == channel and meta["Eenheid"]["Code"] == unit
        assert meta["Compartiment"]["Code"] == "OW"
        codes = "Grootheid Hoedanigheid Eenheid Compartiment WaardeBepalingsMethode"
        details = {k: subset(meta[k], "Code") for k in codes.split()}
        details["ProcesType"] = meta["ProcesType"]
        points = [{"Meetwaarde": subset(p["Meetwaarde"], "Waarde_Numeriek"),
                   "Tijdstip": p["Tijdstip"], "WaarnemingMetadata": subset(
                       p["WaarnemingMetadata"], "Kwaliteitswaardecode Bemonsteringshoogte")}
                  for p in series["MetingenLijst"]]
        assert points and all(p["WaarnemingMetadata"]["Kwaliteitswaardecode"] == "00" for p in points)
        return {"Locatie": location, "AquoMetadata": details, "MetingenLijst": points}

    def netherlands(self, site, area):
        code = site.replace("_", ".")
        height = self.rws_channel(code, "WATHTE")
        station = height["Locatie"]
        assert height["AquoMetadata"]["WaardeBepalingsMethode"]["Code"] in ("other:F007", "other:F155")
        records = [height]
        detail = "10 min elevation (m NAP)"
        if area == "NLQ":
            flow = self.rws_channel(code, "Q")
            method = flow["AquoMetadata"]["WaardeBepalingsMethode"]["Code"]
            assert method in ("other:F006", "other:F230", "other:F103")
            self.rws_flow.append(f'    ("NL-{site}", "{method}"),')
            interval = "10 min mean" if method == "other:F103" else "rated"
            detail += f", {interval} flow (m3/s)"
            records.append(flow)
        return (station["Lat"], station["Lon"], "Netherlands", f"RWS {code} / {detail}",
                "https://waterinfo.rws.nl/publiek/waterhoogte",
                f"Nederland Rijkswaterstaat {station['Naam']}",
                {"Succesvol": True, "WaarnemingenLijst": records})

    def ireland(self, site, county):
        # OPW permits republication of references 00001–41000 only.
        assert len(site) == 5 and 1 <= int(site) <= 41000
        ref = site.zfill(10)
        station = self.ie[ref]
        lon, lat = station["geometry"]["coordinates"]
        raw = self.read_bytes(f"IE-{site}", f"{OPW}/data/week/{site}_0001.csv")
        header, *rows = raw.decode("utf-8").splitlines()
        assert header in ("datetime,value", "datetime,value,backup_value")
        rows = [r for r in rows if r.startswith(f"{DAY} ")]
        assert rows
        return (lat, lon, f"{county}, Ireland", f"OPW {site} / staff gauge level (m)",
                f"{OPW}/{ref}/0001/day/", f"Office of Public Works {station['properties']['name']}",
                "\n".join([header, *rows]))

    def czechia(self, site):
        station = self.cz[site]
        key = station["objID"]
        assert key == f"0-203-1-{site}" and station["PROVOZOVATEL"].startswith("ČHMÚ ")
        doc = self.read(f"CZ-{site}", f"{CHMI}/recent/data/{DAY:%Y%m%d}_{key}.json")
        gauge, = doc["objList"]
        assert gauge["objID"] == key
        gauge["tsList"] = [t for t in gauge["tsList"] if t["tsConID"] in ("H", "Q")]
        assert gauge["tsList"]
        for series in gauge["tsList"]:
            assert series["unit"] == {"H": "CM", "Q": "M3_S"}[series["tsConID"]]
        detail = "flow (m3/s) and level (m)" if len(gauge["tsList"]) == 2 else "level (m)"
        river = station["STREAM_NAME"]
        aliases = {"Labe": "Elbe", "Odra": "Oder", "Vltava": "Moldau"}.get(river, "")
        if station["STATION_NAME"].startswith("Praha"):
            aliases += " Prague"
        return (station["GEOGR1"], station["GEOGR2"], "Czechia",
                f"CHMI {site} / {detail}", f"{CHMI}/now/data/{key}.json",
                f"Czech Republic Česko {station['PROVOZOVATEL']} {aliases}".strip(), doc)

    def new_zealand(self, key, label):
        name = label.replace(" / ", " River at ")
        station = self.nz[name]
        has_flow = name in self.nz_flow
        records = {}
        for channel in ["Stage", "Flow"] if has_flow else ["Stage"]:
            url = (HBRC + f"service=Hilltop&request=GetData&Site={quote(name, safe='')}&"
                   f"Measurement={channel}%5BWater%20Level%5D&From={DAY}T12:00:00"
                   f"&To={DAY + timedelta(days=1)}T12:00:00&Format=WML2")
            raw = self.read_bytes(f"{key}-{channel}", url)
            root = et.fromstring(raw)
            prop = "{http://www.w3.org/1999/xlink}title"
            assert root.findtext(".//{*}name") == "HBRC"
            assert root.find(".//{*}featureOfInterest").get(prop) == name
            assert root.find(".//{*}observedProperty").get(prop) == channel
            assert root.find(".//{*}uom").get("code") == {"Stage": "mm", "Flow": "l/s"}[channel]
            assert root.findtext(".//{*}time") == f"{DAY}T12:00:00+12:00"
            records[channel] = raw.decode()
        self.hbrc.append(f'    ("{key}", "{name}", {str(has_flow).lower()}),')
        detail = "rated flow (m3/s) and level (m)" if has_flow else "level (m)"
        return (float(station.findtext("Latitude")), float(station.findtext("Longitude")),
                "Hawke's Bay, New Zealand", f"HBRC {name} / {detail}",
                "https://www.hbrc.govt.nz/our-council/open-data/time-series-data/",
                f"Hawke's Bay Regional Council {name}", records)

    def site(self, key, region, label):
        if key.isdigit():
            return self.us(key, region)
        country, site = key.split("-")
        if country == "AU":
            height, flow = self.au[site]
            fields = height["site_details"]
            assert fields == flow["site_details"]
            return (float(fields["latitude"]), float(fields["longitude"]), f"{region}, Australia",
                    f"WMIP {site} / rated flow (m3/s) and level (m)", WMIP,
                    f"Queensland {fields['name']}",
                    {"error_num": 0, "return": {"traces": [height, flow]}})
        if country == "CA":
            return self.ca(site, region)
        if country == "DE":
            return self.de_station(site)
        if country == "FR":
            return self.fr_station(site, region)
        if country == "SE":
            return self.sweden(site)
        if country == "IE":
            return self.ireland(site, region)
        if country == "CZ":
            return self.czechia(site)
        if country == "CH":
            return self.swiss_network(site, region)
        if country == "NL":
            return self.netherlands(site, region)
        if country == "NZ":
            return self.new_zealand(key, label)
        assert country == "UK"
        return self.uk_station(site)


def export(raw, out, download):
    capture = Capture(raw, download)
    selection = [line.split(" ", 2) for line in (out / "selection.txt").read_text().splitlines()]
    assert len({key for key, _, _ in selection}) == len(selection)
    capture.prepare([key for key, _, _ in selection if key.isdigit()])
    capture.queensland([key[3:] for key, _, _ in selection if key.startswith("AU-")])
    capture.foen([key[3:] for key, _, _ in selection if key.startswith("CH-")])
    places = ["// Generated by tools/make_river_fixture.py.",
              "pub(crate) const PLACES: &[crate::places::Place] = &["]
    packed = bytearray()
    ranges = ["const RANGES: &[std::ops::Range<usize>] = &["]
    stage_only = []
    for key, area, label in selection:
        lat, lon, region, detail, url, aliases, data = capture.site(key, area, label)
        assert -90 < lat < 90 and -180 <= lon <= 180
        aliases = (aliases + " " + ALIASES.get(key, "")).strip()
        args = ", ".join(json.dumps(x, ensure_ascii=False) for x in (key, label, region, detail, url))
        places.append(f"    crate::places::Place::new({args})\n"
                      f"        .coords({lat:.6f}, {lon:.6f}).aliases({json.dumps(aliases, ensure_ascii=False)}),")
        if key.startswith("DE-") and "Q" not in data:
            stage_only.append(key)
        start = len(packed)
        body = data if isinstance(data, str) else json.dumps(data, separators=(",", ":"), allow_nan=False)
        packed.extend(zlib.compress(body.encode(), 9))
        ranges.append(f"    {start}..{len(packed)}, // {key}")
    metadata = [f'const ARCHIVE_DAY: &str = "{DAY}";',
                f'const NAVD88: &[&str] = &{json.dumps(sorted(NAVD88))};',
                f'const WSV_LEVEL_ONLY: &[&str] = &{json.dumps(stage_only)};',
                'const RWS_FLOW: &[(&str, &str)] = &[', *capture.rws_flow, '];',
                'const HBRC: &[(&str, &str, bool)] = &[', *capture.hbrc, '];']
    (out / "stations.rs").write_text("\n".join(places + ["];", ""] + ranges + ["];", ""] + metadata + [""]))
    (out / "observations.z").write_bytes(packed)
    (out / "sources.sha256").write_text("\n".join(capture.sources) + "\n")
    print(f"{len(selection)} gauges, {len(packed)} compressed bytes")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("raw", type=Path)
    parser.add_argument("out", type=Path)
    parser.add_argument("--download", action="store_true", help="Fetch missing files into raw")
    export(**vars(parser.parse_args()))
