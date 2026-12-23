"""Rebuild the offline Cybercenter atlas from public sources.

Run from the repo root with Python 3 and Pillow. Cache the inputs under
target/atlas-dev so that partial downloads can be resumed and inspected.
No network calls are needed by cargo or by the instruments.
"""

import csv
import hashlib
import io
import itertools
import json
import math
import re
import struct
import time
import zipfile
import zlib
from pathlib import Path
from urllib.request import urlopen

CACHE = Path("target/atlas-dev")
OUT = Path("src/providers/fixtures/atlas")
COAST = [
    "9414290",
    "1611400",
    "1612340",
    "1617760",
    "1630000",
    "1770000",
    "8410140",
    "8418150",
    "8443970",
    "8447930",
    "8452660",
    "8518750",
    "8534720",
    "8574680",
    "8638610",
    "8665530",
    "8724580",
    "8726520",
    "8729840",
    "8761724",
    "8771450",
    "9410170",
    "9410660",
    "9419750",
    "9439040",
    "9447130",
    "9450460",
    "9452210",
    "9455920",
    "9755371",
]
REGIONS = {
    "GLOBE": "global",
    "NHEM": "northern_hemisphere",
    "SHEM": "southern_hemisphere",
}


def get(name, url):
    dest = CACHE / name
    if not dest.exists():
        dest.parent.mkdir(parents=True, exist_ok=True)
        for attempt in range(4):
            try:
                with urlopen(url, timeout=60) as response:
                    data = response.read()
                    assert len(data) > 100 and not data.startswith(b"<"), url
                    dest.write_bytes(data)
                    break
            except OSError:
                if attempt == 3:
                    raise
                time.sleep(2**attempt)
        time.sleep(0.4)
    return dest.read_bytes()


def tide(site):
    url = (
        "https://api.tidesandcurrents.noaa.gov/api/prod/datagetter?"
        "product=monthly_mean&application=cybercenter&begin_date=19000101"
        f"&end_date=20251231&datum=MSL&station={site}&time_zone=gmt&units=metric&format=json"
    )
    product = json.loads(get(f"{site}.raw", url))
    assert product["metadata"]["id"] == site
    return product["data"]


def hadobs(tag, period):
    region = REGIONS[tag]
    blend = "HadCRUT.5.2.0.0"
    land = "CRUTEM.5.2.0.0"
    urls = {
        "blend": f"hadcrut5/data/{blend}/analysis/diagnostics/{blend}.analysis.summary_series.{region}.{period}.csv",
        "land": f"crutem5/data/{land}/diagnostics/{land}.summary_series.{region}.{period}.csv",
        "ocean": f"hadsst4/data/data/HadSST.4.2.0.0_{period}_{tag}.csv",
    }
    for i, (key, path) in enumerate(urls.items()):
        raw = get(
            f"{key}-{tag}-{period}.csv", "https://www.metoffice.gov.uk/hadobs/" + path
        )
        rows = csv.reader(io.StringIO(raw.decode()))
        next(rows)
        for fields in rows:
            if key == "ocean":
                p = 1 if period == "annual" else 2
                year, month = int(fields[0]), 0 if p == 1 else int(fields[1])
                value, uncertainty = fields[p : p + 2]
                if not value or not uncertainty:
                    continue
                lo = float(value) - float(uncertainty)
                hi = float(value) + float(uncertainty)
            else:
                stamp, value, lo, hi = fields[:4]
                year, month = int(stamp[:4]), int(stamp[5:7] or 0)
            if year < 2026 and value:
                yield i, year, month, value, lo, hi


def monthly():
    # Store only reported months. Month zero denotes a publisher's annual value.
    records = []

    def add(site, metric, year, month, value, low=None, high=None):
        point = float(value)
        if low is None:
            low = high = point
        assert 0 <= month <= 12 and 1850 <= year <= 2026
        assert -10 < float(low) <= point <= float(high) < 1000
        records.append(
            struct.pack(
                "<BBHfff",
                site,
                metric,
                year * 13 + month,
                point,
                float(low),
                float(high),
            )
        )

    for i, tag in enumerate(REGIONS):
        for period in ("annual", "monthly"):
            for row in hadobs(tag, period):
                add(i, *row)
    solar = get(
        "solar.raw",
        "https://services.swpc.noaa.gov/json/solar-cycle/observed-solar-cycle-indices.json",
    )
    for row in json.loads(solar):
        year, month = map(int, row["time-tag"].split("-"))
        for i, key in enumerate(("observed_swpc_ssn", "smoothed_swpc_ssn")):
            if year >= 1997 and row[key] >= 0:
                add(3, i, year, month, row[key])
    # Keep the live selector and history IDs, names and coordinates identical.
    places = Path("src/coastal_view/places.rs").read_text(encoding="utf-8")
    stations = re.findall(r'^\s*(tide!\("([0-9]+)".*)$', places, re.MULTILINE)
    lookup = {v: k for k, v in stations}
    for i, site in enumerate(COAST):
        count = 0
        for row in tide(site):
            if row["inferred"] != "0":
                continue
            for j, key in enumerate(("MSL", "MHW", "MLW")):
                if row[key] and row[key] != "null":
                    add(i + 4, j, int(row["year"]), int(row["month"]), row[key])
                    count += 1
        assert count >= 720, (site, count)
    assert len({r[:4] for r in records}) == len(records)
    (OUT / "monthly.z").write_bytes(zlib.compress(b"".join(sorted(records)), 9))
    (OUT / "stations.inc").write_text(
        "&[\n"
        + "".join(f"    historical({lookup[s].rstrip(',')}),\n" for s in COAST)
        + "]\n",
        encoding="utf-8",
        newline="\n",
    )
    print(len(records), "reported monthly and annual values")


# One inventory drives the data offsets, source panel, and in-app metric labels.
# The last column is the display unit. Indices use the WDI 2014-16 base.
SHORT_LABELS = {
    "PEOPLE": "People Growth Density Urban 0-14 15-64 65+ Depend. Births",
    "ACCESS": "Water Hygiene Power Cooking Online Fixed Mobile",
    "HEALTH": "Life Female Male Infant Age<5 Health Doctors Nurses Beds DPT Measles",
    "ECONOMY": "Growth GDP GDP/hd CPI Exports Imports Trade Agro. Indust. Service",
    "ENERGY": "Renew. RE-elec Fossil Coal Hydro Nuclear Use/hd MJ/GDP",
    "LAND": "Forest Farming Arable Yield Food Crops Parks",
    "WATER": "Stress Flow/hd Farming Homes Indust. GDP/m3",
    "TRANSIT": "Air-pax Air-tkm Flights TEU Routes Rail-t Rail-p",
    "WORK": "Jobless Youth Active Working Farms Indust. Service Workers",
    "SCHOOL": "Finish Lower Primary Second. Higher Absent Pupils Funding Liter.",
    "SCIENCE": "R&D Staff Papers Patents Hi-tech",
    "FISH": "Fishery Farmed Capture Marine",
    "GASES": "GHG/hd Total CO2/hd CO2 CH4 N2O PM2.5",
    "CAPITAL": "Account Balance FDI Savings Capital Spend",
}
NOTES = {
    "WORK": "ILO modeled rates. Youth means ages 15-24. Employment shares use the employed population.",
    "SCHOOL": "Gross enrollment and completion rates can exceed 100%. Pupils per teacher covers primary school.",
    "SCIENCE": "Patents are applications by residents. High technology is a share of manufactured exports.",
    "FISH": "FAO fisheries include inland production. Marine protection uses territorial waters only.",
    "GASES": "GHG in AR5 CO2 equivalents excludes land use, land-use change and forestry. PM2.5 is annual exposure.",
    "CAPITAL": "All measures as shares of GDP. Household spending includes non-profit institutions serving households.",
}
BALANCES = {
    "BN.CAB.XOKA.GD.ZS",
    "NE.RSB.GNFS.ZS",
    "BX.KLT.DINV.WD.GD.ZS",
    "NY.GNS.ICTR.ZS",
}
GROUPS = """
@PEOPLE IND
SP.POP.TOTL Population | people
SP.POP.GROW Population growth | %/yr
EN.POP.DNST Population density | /km2
SP.URB.TOTL.IN.ZS Urban population | %
SP.POP.0014.TO.ZS Ages 0-14 | %
SP.POP.1564.TO.ZS Ages 15-64 | %
SP.POP.65UP.TO.ZS Ages 65+ | %
SP.POP.DPND Age dependency | % of 15-64
SP.DYN.TFRT.IN Fertility | births/woman
@ACCESS KEN
SH.H2O.BASW.ZS Basic drinking water | %
SH.STA.BASS.ZS Basic sanitation | %
EG.ELC.ACCS.ZS Electricity access | %
EG.CFT.ACCS.ZS Clean cooking | %
IT.NET.USER.ZS Internet users | %
IT.NET.BBND.P2 Fixed broadband | /100 people
IT.CEL.SETS.P2 Mobile subscriptions | /100 people
@HEALTH JPN
SP.DYN.LE00.IN Life expectancy | yr
SP.DYN.LE00.FE.IN Female life expectancy | yr
SP.DYN.LE00.MA.IN Male life expectancy | yr
SP.DYN.IMRT.IN Infant mortality | /1k births
SH.DYN.MORT Under-5 mortality | /1k births
SH.XPD.CHEX.GD.ZS Health spending | % GDP
SH.MED.PHYS.ZS Physicians | /1k people
SH.MED.NUMW.P3 Nurses and midwives | /1k people
SH.MED.BEDS.ZS Hospital beds | /1k people
SH.IMM.IDPT DPT immunization | % age 12-23 mo
SH.IMM.MEAS Measles immunization | % age 12-23 mo
@ECONOMY USA
NY.GDP.MKTP.KD.ZG Real GDP growth | %/yr
NY.GDP.MKTP.CD GDP | USD
NY.GDP.PCAP.CD GDP per capita | USD
FP.CPI.TOTL.ZG Consumer inflation | %/yr
NE.EXP.GNFS.ZS Exports | % GDP
NE.IMP.GNFS.ZS Imports | % GDP
NE.TRD.GNFS.ZS Trade | % GDP
NV.AGR.TOTL.ZS Agriculture value added | % GDP
NV.IND.TOTL.ZS Industry value added | % GDP
NV.SRV.TOTL.ZS Services value added | % GDP
@ENERGY DEU
EG.FEC.RNEW.ZS Renewable consumption | % final
EG.ELC.RNEW.ZS Renewables | % power
EG.ELC.FOSL.ZS Oil, gas and coal | % power
EG.ELC.COAL.ZS Coal | % power
EG.ELC.HYRO.ZS Hydroelectric | % power
EG.ELC.NUCL.ZS Nuclear | % power
EG.USE.ELEC.KH.PC Electricity use | kWh/person
EG.EGY.PRIM.PP.KD Energy intensity | MJ/2021 PPP $
@LAND BRA
AG.LND.FRST.ZS Forest | % land
AG.LND.AGRI.ZS Agriculture | % land
AG.LND.ARBL.ZS Arable | % land
AG.YLD.CREL.KG Cereal yield | kg/ha
AG.PRD.FOOD.XD Food production | index
AG.PRD.CROP.XD Crop production | index
ER.LND.PTLD.ZS Protected areas | % land
@WATER EGY
ER.H2O.FWST.ZS Water stress | %
ER.H2O.INTR.PC Internal freshwater | m3/person
ER.H2O.FWAG.ZS Agriculture | % drawn
ER.H2O.FWDM.ZS Domestic | % drawn
ER.H2O.FWIN.ZS Industry | % drawn
ER.GDP.FWTL.M3.KD Water productivity | 2015 USD/m3
@TRANSIT AUS
IS.AIR.PSGR Air passengers | people
IS.AIR.GOOD.MT.K1 Air freight | M tonne-km
IS.AIR.DPRT Carrier departures | flights
IS.SHP.GOOD.TU Container traffic | TEU
IS.RRS.TOTL.KM Rail lines | route-km
IS.RRS.GOOD.MT.K6 Rail freight | M tonne-km
IS.RRS.PASG.KM Rail passengers | M pax-km
@WORK ESP
SL.UEM.TOTL.ZS Unemployment | % labor force
SL.UEM.1524.ZS Youth unemployment | % force 15-24
SL.TLF.CACT.ZS Participation | % age 15+
SL.EMP.TOTL.SP.ZS Employed | % age 15+
SL.AGR.EMPL.ZS Agriculture | % jobs
SL.IND.EMPL.ZS Industry | % jobs
SL.SRV.EMPL.ZS Services | % jobs
SL.TLF.TOTL.IN Labor force | people
@SCHOOL IDN
SE.PRM.CMPT.ZS Primary completion | % age group
SE.SEC.CMPT.LO.ZS Lower secondary completion | % age group
SE.PRM.ENRR Primary enrollment | % gross
SE.SEC.ENRR Secondary enrollment | % gross
SE.TER.ENRR Tertiary enrollment | % gross
SE.PRM.UNER.ZS Out of primary school | % age group
SE.PRM.ENRL.TC.ZS Primary pupil ratio | pupils/teacher
SE.XPD.TOTL.GD.ZS Education spending | % GDP
SE.ADT.LITR.ZS Adult literacy | % age 15+
@SCIENCE KOR
GB.XPD.RSDV.GD.ZS R&D spending | % GDP
SP.POP.SCIE.RD.P6 Researchers | /M people
IP.JRN.ARTC.SC Science & tech articles | papers
IP.PAT.RESD Resident applications | patents
TX.VAL.TECH.MF.ZS High-tech exports | % mfg exports
@FISH NOR
ER.FSH.PROD.MT Fisheries output | tonnes
ER.FSH.AQUA.MT Aquaculture | tonnes
ER.FSH.CAPT.MT Capture fisheries | tonnes
ER.MRN.PTMR.ZS Protected marine area | % waters
@GASES CAN
EN.GHG.ALL.PC.CE.AR5 GHG per person | t CO2e
EN.GHG.ALL.MT.CE.AR5 Greenhouse gases | Mt CO2e
EN.GHG.CO2.PC.CE.AR5 CO2 per person | t CO2e
EN.GHG.CO2.MT.CE.AR5 Carbon dioxide | Mt CO2e
EN.GHG.CH4.MT.CE.AR5 Methane | Mt CO2e
EN.GHG.N2O.MT.CE.AR5 Nitrous oxide | Mt CO2e
EN.ATM.PM25.MC.M3 Annual PM2.5 exposure | ug/m3
@CAPITAL JPN
BN.CAB.XOKA.GD.ZS Current account | % GDP
NE.RSB.GNFS.ZS Goods & services balance | % GDP
BX.KLT.DINV.WD.GD.ZS FDI net inflows | % GDP
NY.GNS.ICTR.ZS Gross savings | % GDP
NE.GDI.TOTL.ZS Capital formation | % GDP
NE.CON.PRVT.ZS Household consumption | % GDP
"""
WB = "https://api.worldbank.org/v2/"
NE = "https://naturalearth.s3.amazonaws.com/50m_cultural/ne_50m_admin_0_countries.zip"
WIDTH = 2880


def geography():
    raw = get("map.raw", NE)
    assert (
        hashlib.sha256(raw).hexdigest()
        == "5fed433373581fa648920435f937d95f2d3c0200e067409c6478dcdf1b853139"
    )
    z = zipfile.ZipFile(io.BytesIO(raw))
    d, shape = [
        z.read(next(s for s in z.namelist() if s.endswith(ext)))
        for ext in ("dbf", "shp")
    ]
    n, h, length = struct.unpack_from("<IHH", d, 4)
    keys = [
        (d[i : i + 11].split(b"\0")[0].decode(), d[i + 16])
        for i in range(32, h - 1, 32)
    ]
    pos = 100
    for i in range(n):
        row = {}
        off = h + i * length + 1
        for key, width in keys:
            row[key] = d[off : off + width].strip().decode()
            off += width
        num, words = struct.unpack_from(">II", shape, pos)
        assert num == i + 1 and struct.unpack_from("<I", shape, pos + 8)[0] == 5
        count, points = struct.unpack_from("<II", shape, pos + 44)
        offsets = struct.unpack_from(f"<{count}I", shape, pos + 52) + (points,)
        off = pos + 52 + count * 4
        rings = []
        for a, b in itertools.pairwise(offsets):
            coords = struct.iter_unpack("<dd", shape[off + a * 16 : off + b * 16])
            rings.append(
                [
                    ((lon + 180) * WIDTH / 360, (90 - lat) * WIDTH / 360)
                    for lon, lat in coords
                ]
            )
        yield row, rings
        pos += 8 + words * 2


def borders(ids):
    from PIL import Image, ImageDraw

    out = Image.new("L", (WIDTH, WIDTH // 2))
    centers = {}
    for row, rings in geography():
        keys = [row[k] for k in ("WB_A3", "ISO_A3", "ADM0_A3")]
        code = next((k for k in keys if k in ids), {"KOS": "XKX"}.get(row["ADM0_A3"]))
        index = ids.index(code) + 2 if code else 1
        if code and (code not in centers or row["ADM0_A3"] == code):
            centers[code] = float(row["LABEL_Y"]), float(row["LABEL_X"])
        # Exterior rings are clockwise in image space. Cut holes out of the
        # record mask before compositing so enclaves survive either draw order.
        mask = Image.new("1", out.size)
        painter = ImageDraw.Draw(mask)
        for ring in rings:
            exterior = (
                sum(a * d - b * c for (a, b), (c, d) in itertools.pairwise(ring)) > 0
            )
            painter.polygon(ring, int(exterior))
        out.paste(index, (0, 0, *out.size), mask)
    (OUT / "borders.z").write_bytes(zlib.compress(out.tobytes(), 9))
    assert set(ids) - centers.keys() == {"GIB"}
    return centers


def source(code):
    meta = json.loads(
        get(f"wdi/{code}.json", WB + f"sources/2/series/{code}/metadata?format=json")
    )
    if "source" in meta:
        meta = {
            r["id"]: r["value"]
            for r in meta["source"][0]["concept"][0]["variable"][0]["metatype"]
        }
    assert meta["License_Type"] == "CC BY-4.0", code
    data = get(
        f"wdi/{code}.raw",
        WB
        + f"country/all/indicator/{code}?format=json&date=1990:2025&per_page=20000&source=2",
    )
    header, rows = json.loads(data)
    assert header["pages"] == 1 and header["total"] == len(rows)
    values = {}
    for r in rows:
        assert 1990 <= int(r["date"]) <= 2025
        assert r["indicator"]["id"] == code and not r["obs_status"]
        if r["value"] is not None and r["countryiso3code"]:
            k = r["countryiso3code"], int(r["date"])
            assert k not in values and math.isfinite(r["value"]), k
            values[k] = r["value"]
    return meta, header["lastupdated"], values


def world():
    header, entries = json.loads(get("co.raw", WB + "country?format=json&per_page=400"))
    assert header["pages"] == 1
    countries = {r["id"]: r for r in entries if r["region"]["id"] != "NA"}
    ids = sorted(countries, key=lambda k: countries[k]["name"])
    assert len(ids) == 217 and "WLD" not in ids and len(set(ids)) == len(ids)
    centers = borders(ids)
    aliases = {
        "GBR": "UK Britain England",
        "USA": "America US",
        "KOR": "South Korea",
        "PRK": "North Korea",
        "TUR": "Turkey",
        "EGY": "Egypt",
        "CIV": "Ivory Coast",
        "VNM": "Vietnam",
        "RUS": "Russia",
        "CHN": "PRC",
        "COD": "DRC Congo Kinshasa",
    }
    fallback = {
        s: (float(a), float(b))
        for s, a, b in (
            l.split()
            for l in Path("assets/countries.txt")
            .read_text(encoding="utf-8")
            .splitlines()
        )
    }
    # Labels for small dependencies without a representative Natural Earth point.
    fallback.update({"GI": (36.14, -5.35)})
    generated = [
        "// Generated by tools/make_atlas.py",
        "const ECONOMIES: &[Economy] = &[",
    ]
    for code in ids:
        row = countries[code]
        name, region = row["name"], row["region"]["value"].strip()
        lat, lon = centers[code] if code in centers else fallback[row["iso2Code"]]
        alias = (row["iso2Code"] + " " + aliases.get(code, "")).strip()
        generated.append(
            f'    economy!("{code}", "{name}", "{region}", "{alias}", {lat:.3f}, {lon:.3f}),'
        )
    generated.append("];")
    credits = [
        "# World Development Indicators",
        "",
        "World Bank, World Development Indicators (WDI), [CC BY 4.0](https://creativecommons.org/licenses/by/4.0/).",
        (
            "Selected years and economies, compacted for offline use. Dates below identify the API release. "
            "Each linked indicator has its original definition and attribution."
        ),
        "",
    ]
    blob = bytearray()
    for group in GROUPS.strip().lstrip("@").split("\n@"):
        heading, *lines = group.splitlines()
        key, default = heading.split()
        supported = set()
        metrics, links = [], []
        for line, short in zip(lines, SHORT_LABELS[key].split(), strict=True):
            code, label = line.split(" ", 1)
            title, unit = label.split(" | ")
            meta, update, data = source(code)
            link = "https://data.worldbank.org/indicator/" + code
            credits += [
                f"## [{meta['IndicatorName']}]({link})",
                "",
                f"{code} · {update}",
                "",
                " ".join(meta["Source"].split()),
                "",
            ]
            links.append(f'"{link}"')
            signed = str(code in BALANCES or unit == "%/yr").lower()
            metrics.append(
                f'Metric {{ label: "{title}", short:"{short}", unit: "{unit}", signed: {signed}, offset: {len(blob) // 8} }}'
            )
            for c in ids + ["WLD"]:
                for year in range(1990, 2026):
                    if (c, year) in data:
                        supported.add(c)
                    blob.extend(struct.pack("<d", data.get((c, year), math.nan)))
        if key in NOTES:
            links.insert(0, json.dumps(NOTES[key]))
        selected = [ids.index(c) for c in ids if c in supported and c != default]
        selected = [ids.index(default)] + selected
        assert default in supported and len(selected) == len(set(selected))
        print(key, len(selected))
        generated.extend(
            [
                f"pub(super) const {key}: Group = {{",
                f"    const SITES:[usize;{len(selected)}] = {selected};",
                '    Group { provider: "WDI", sites: &SITES, places: &places(SITES),',
                "    metrics: &[\n        " + ",\n        ".join(metrics) + ",\n    ],",
                "    sources: &[CREDIT, COVERAGE, COLOR_KEY, "
                + ", ".join(links)
                + ", MAP],",
                "}};",
            ]
        )
    generated.append("#[cfg(test)]")
    generated.append("const GROUPS: &[Group] = &[" + ", ".join(SHORT_LABELS) + "];")
    (OUT / "world.inc").write_text(
        "\n".join(generated) + "\n", encoding="utf-8", newline="\n"
    )
    (OUT / "annual.z").write_bytes(zlib.compress(blob, 9))
    Path("docs/atlas-indicators.md").write_text(
        "\n".join(credits), encoding="utf-8", newline="\n"
    )


if __name__ == "__main__":
    OUT.mkdir(parents=True, exist_ok=True)
    world()
    monthly()
