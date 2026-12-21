"""Extract monthly TEU lanes from official port tables. Needs curl and pdftotext."""
import argparse
import csv
import datetime as dt
import hashlib
import io
import json
import re
import subprocess
from collections import defaultdict
from decimal import Decimal
from itertools import product
from pathlib import Path
from xml.etree import ElementTree
from zipfile import ZipFile


YEARS = range(2019, 2026)
YOKOHAMA = "https://www.city.yokohama.lg.jp/city-info/yokohamashi/yokohamako/kkihon/tokei/"
ESTAT_IDS = ("31909819", "31917650", "32059434", "32170294", "40024002", "40146718", "40251292")
URLS = {
    "nws.xlsx": "https://s3.us-west-2.amazonaws.com/nwseaportalliance.com.if-us-west-2-or/s3fs-public/2026-07/NWSA%20Historical%20Cargo%20Stats.xlsx",
    "houston.pdf": "https://porthouston.com/wp-content/uploads/2026/12/Container-Volume-TEU-stats-in-depth-November-2026.pdf",
    "savannah.pdf": "https://gaports.com/wp-content/uploads/2026/10/Monthly-TEU-Throughput-September-2026.pdf",
    "va.xlsx": "https://wp.portofvirginia.com/wp-content/uploads/2026/12/Port-of-Virginia-Website-Statistics.xlsx",
    "maryland.csv": "https://opendata.maryland.gov/resource/2ir4-626w.csv",
    "tw.csv": "https://www.twport.com.tw/fapi/opendata?id=13878",
    "chile.csv": "https://www.observatoriologistico.cl/conecta-api/download/csv/4190",
    "nz.html": "https://mot-analytics.gitlab.io/insights-and-analytics/figs/containers/figs-dashboard/main.html",
    **{f"yok{y}.zip": f"{YOKOHAMA}ypopendata/YP_opendata_{y}.files/containers_{y}.zip"
       for y in range(2019, 2025)},
    "yok25.xlsx": YOKOHAMA + "geppou-ichiran.files/0127_20260501.xlsx",
    **{f"j{y}.xlsx": f"https://www.e-stat.go.jp/stat-search/file-download?statInfId=0000{n}&fileKind=0"
       for y, n in zip(YEARS, ESTAT_IDS, strict=True)},
    "koper.json": "https://pxweb.stat.si/SiStatData/api/v1/en/Data/2219407S.px",
    "sg.json": "https://data.gov.sg/api/action/datastore_search?resource_id=d_da030f7028200d19ffcbe4a2d71af39c&limit=500",
    "hk.csv": "https://www.hkmpdb.gov.hk/document/HKP_KTCT-stat_csv1%28EN%29.csv",
    "fi.json": "https://pxdata.stat.fi/PxWeb/api/v1/en/StatFin/uvliik/12iy.px",
}
TAIWAN = {"高雄港": "kaohsiung", "基隆港": "keelung", "臺中港": "taichung", "臺北港": "taipei"}
FIGS = {
    "Port of Tauranga": "tauranga", "Napier Port": "napier", "CentrePort": "wellington",
    "Port Nelson": "nelson", "Lyttelton": "lyttelton", "Port Otago": "otago", "South Port": "bluff",
}
# Explicit sets prevent incomplete terminal histories silently altering totals.
CHILE = {
    "Arica": ("arica", ["TPA"]),
    "Iquique": ("iquique", ["EPI", "ITI"]),
    "Antofagasta": ("antofagasta-ati", ["ATI"]),
    "Valparaíso": ("valparaiso", ["TPS", "TPV"]),
    "San Antonio": ("san-antonio", ["STI", "DPWORLD", "PANUL", "SITIO9"]),
    "Talcahuano/San Vicente": ("talcahuano", ["TTP", "SVTI"]),
    "Austral": ("punta-arenas-cat", ["CAT"]),
}
MLIT = {
    "東京": "tokyo", "名古屋": "nagoya", "大阪": "osaka", "神戸": "kobe",
    "博多": "hakata", "北九州": "kitakyushu", "清水": "shimizu", "苫小牧": "tomakomai",
    "四日市": "yokkaichi", "広島": "hiroshima", "新潟": "niigata", "仙台塩釜": "sendai-shiogama",
    "水島": "mizushima", "川崎": "kawasaki", "志布志": "shibushi", "三島川之江": "mishima-kawanoe",
    "福山": "fukuyama", "伏木富山": "fushiki-toyama", "金沢": "kanazawa", "伊万里": "imari",
    "秋田": "akita", "千葉": "chiba", "下関": "shimonoseki", "高松": "takamatsu",
    "松山": "matsuyama", "大分": "oita", "八戸": "hachinohe", "敦賀": "tsuruga",
    "岩国": "iwakuni", "直江津": "naoetsu", "堺泉北": "sakai-senboku", "茨城": "ibaraki",
    "境": "sakai", "今治": "imabari", "釧路": "kushiro", "小名浜": "onahama",
    "八代": "yatsushiro", "細島": "hososhima", "三河": "mikawa", "酒田": "sakata",
    "川内": "sendai", "三田尻中関": "mitajiri-nakanoseki", "舞鶴": "maizuru", "徳島小松島": "tokushima-komatsushima",
    "小樽": "otaru", "高知": "kochi", "熊本": "kumamoto", "長崎": "nagasaki",
    "浜田": "hamada", "釜石": "kamaishi",
}
MONTHS = "Jan Feb Mar Apr May Jun Jul Aug Sep Oct Nov Dec".split()
DATES = [f"{y}-{m:02}" for y in YEARS for m in range(1, 13)]
FINNISH_PORTS = {"FIHKO": "hanko", "FIKEM": "kemi", "FIKOK": "kokkola", "FIOUL": "oulu"}
PORTS = ["seattle-tacoma", "houston", "savannah", "virginia", "baltimore",
         *TAIWAN.values(), *FIGS.values(), *(port for port, _ in CHILE.values()),
         "yokohama", *MLIT.values(), "koper", "singapore", "hong-kong", *FINNISH_PORTS.values()]
FINLAND = {
    "satama_2_20200101": list(FINNISH_PORTS),
    "suunta_10_20200101": ["SSS", "001", "000"],  # Total, import, export
    "liikennetyyppi_2_20200101": ["SSS"],  # All types of foreign shipping traffic
    "timeperiod_m": [date.replace("-", "M") for date in DATES],
    "contentscode": ["teut"],
}
KOPER = {
    "SMER PROMETA LADJE": ["1", "2"],  # Vessel arrivals and departures
    "VRSTA PROMETA": ["0"], "VRSTA BLAGA": ["00"],  # All traffic, all goods
    "VRSTA TOVORA": ["3", "31", "32", "33", "34", "3X"],  # All, sizes, unknown
    "MESEC": [date.replace("-", "M") for date in DATES],
    "MERITVE": ["2", "3", "4"],  # Total, empty and full units
}


def sheet(path, number):
    """Read the published cell values, preserving fractional TEU."""
    with ZipFile(path) as z:
        labels = ["".join(e.itertext()) for e in ElementTree.fromstring(z.read("xl/sharedStrings.xml"))]
        root = ElementTree.fromstring(z.read(f"xl/worksheets/sheet{number}.xml"))
    for r in root.findall(".//{*}row"):
        cells = {}
        for c in r.findall("{*}c"):
            v = c.findtext("{*}v")
            if v is not None:
                column = c.get("r").rstrip("0123456789")
                cells[column] = labels[int(v)] if c.get("t") == "s" else v
        if cells:
            yield cells


def nwsa(path):
    rows = sheet(path, 1)
    columns = {int(v): col for col, v in next(rows).items()}
    for month in MONTHS:
        block = [next(rows) for _ in range(7)]
        names = ["International Imports Full", "International Imports Empty",
                 "International Exports Full", "International Exports Empty",
                 "Domestic - Alaska", "Domestic - Hawaii", "Total TEUs"]
        if block[0]["A"] != month or [row["B"] for row in block] != names:
            raise ValueError(f"Unexpected NWSA table in {month}")
        for year in YEARS:
            values = [Decimal(r[columns[year]]) for r in block]
            # Total also includes domestic traffic, which has no load split here.
            if abs(sum(values[:-1]) - values[-1]) > Decimal("0.00001"):
                raise ValueError(f"NWSA total {month} {year}")
            yield "seattle-tacoma", f"{year}-{MONTHS.index(month)+1:02}", values[:4], False


def check_status(values):
    li, le, loaded, ei, ee, empty, total = values
    return [li, ei, le, ee], (loaded - li - le, empty - ei - ee, total - loaded - empty)


def virginia(path):
    rows = sheet(path, 7)
    heading = next(rows)
    if [heading[c] for c in "ABCDEFGH"] != [
        "Date", "Export Loads", "Import Loads", "Total Loads",
        "Export Empties", "Import Empties", "Total Empties", "Total TEUs",
    ]:
        raise ValueError("Virginia Data sheet")
    for r in rows:
        date = dt.date(1899, 12, 30) + dt.timedelta(days=int(r["A"]))
        if date.year in YEARS:
            values, gaps = check_status([Decimal(r[c]) for c in "CBDFEGH"])
            if any(gaps):
                raise ValueError(f"Virginia total {date}")
            yield "virginia", date.strftime("%Y-%m"), values, False


def baltimore(path):
    keys = ["imported_loaded_teus", "export_loaded_teus", "total_loaded_teus",
            "import_empty_teus", "export_empty_teus", "total_empty_teus", "total_teus"]
    exceptions = {"2020-02": (1, 0, 0), "2021-12": (0, 0, 3247)}
    with path.open(encoding="utf-8-sig", newline="") as f:
        for r in csv.DictReader(f):
            month = r["month"][:7]
            if month in DATES:
                values, gaps = check_status([Decimal(r[k]) for k in keys])
                if gaps != exceptions.get(month, (0, 0, 0)):
                    raise ValueError(f"Baltimore total {month}")
                yield "baltimore", month, values, any(gaps)


def pdf_lines(path):
    text = subprocess.check_output(["pdftotext", "-layout", path, "-"], encoding="utf-8")
    return text.replace(",", "").splitlines()


def houston(path):
    for line in pdf_lines(path):
        match = re.fullmatch(r"\s*([A-Za-z]{3})-(\d\d)\s+([\d ]+)", line)
        if match and 2000 + int(match[2]) in YEARS:
            month = f"20{match[2]}-{MONTHS.index(match[1])+1:02}"
            values, gaps = check_status(map(int, match[3].split()))
            if max(map(abs, gaps)) > 1:
                raise ValueError(f"Houston total {month}")
            yield "houston", month, values, any(gaps)


def savannah(path):
    rows = {}
    for line in pdf_lines(path):
        match = re.fullmatch(r"\s*(?:(\d{4}) )?(Import|Export|Total) (Full|Empty|Total|All) +([\d ]+)", line)
        if not match:
            continue
        if match[1]:
            rows = {}
            year = int(match[1])
        if year not in YEARS:
            continue
        rows[match[2], match[3]] = [int(v) for v in match[4].split()]
        if ("Total", "All") in rows:
            yield from savannah_year(year, rows)


def savannah_year(year, rows):
    for m in range(12):
        li, ei, imports, le, ee, exports, full, empty, total = [
            rows[direction, status][m] for direction in ("Import", "Export", "Total")
            for status in ("Full", "Empty", "All" if direction == "Total" else "Total")
        ]
        values = [li, ei, le, ee]
        gaps = (imports - li - ei, exports - le - ee, full - li - le,
                empty - ei - ee, total - full - empty, total - imports - exports)
        if max(map(abs, gaps)) > 1:
            raise ValueError(f"Savannah total {year}-{m+1:02}")
        yield "savannah", f"{year}-{m+1:02}", values, any(gaps)


def taiwan(path):
    with path.open(encoding="utf-8-sig", newline="") as f:
        for r in csv.DictReader(f):
            if r["港口別"] in TAIWAN and int(r["年月"][:4]) in YEARS:
                values = [Decimal(r[k]) for k in ("進港", "出港")]
                if sum(values) != Decimal(r["總計"]):
                    raise ValueError(f"Taiwan total {r}")
                month = r["年月"][:4] + "-" + r["年月"][4:]
                yield TAIWAN[r["港口別"]], month, values, False


def figures(path):
    """Use only the FIGS dashboard's public Download table."""
    html = path.read_text(encoding="utf-8")
    for table in re.findall(r'<script type="application/json" data-for="[^"]*">(.+?)</script>', html):
        data = json.loads(table)["x"]
        if isinstance(data, dict) and "Full Teu" in data.get("container", ""):
            return zip(*data["data"], strict=True)
    raise ValueError("Missing FIGS table")


def new_zealand(path):
    sums = defaultdict(lambda: [0, 0])
    for _, year, _, date, trade, _, name, teu, full, _ in figures(path):
        if year not in YEARS or name not in FIGS:
            continue
        if not 0 <= full <= teu or int(date[4:]) != year:
            raise ValueError(f"FIGS {date} {name}")
        month = f"{year}-{MONTHS.index(date[:3])+1:02}"
        values = sums[FIGS[name], month, trade]
        values[0] += full
        values[1] += teu - full
    for port in FIGS.values():
        for date in DATES:
            values = []
            for direction in ("Import", "Export"):
                # Absent directions never become zero.
                if (port, date, direction) not in sums:
                    raise ValueError(f"FIGS {port} {date} {direction}")
                values.extend(sums[port, date, direction])
            yield port, date, values, False


def chile_terminals(path):
    # P048 reports box counts. Discharged and loaded boxes can include cabotage.
    directions = {"Desembarque": 0, "Embarque": 2}
    status = {"Lleno": 0, "Vacío": 1}
    groups = defaultdict(dict)
    with path.open(encoding="utf-8-sig", newline="") as f:
        for r in csv.DictReader(f):
            company, terminal = r["Empresa portuaria"], r["Terminal"]
            if company not in CHILE or int(r["Año"]) not in YEARS:
                continue
            if terminal not in CHILE[company][1] or r["Operación"] in ("Falsos", "Re-estiba"):
                continue
            month = f"{int(r['Año'])}-{int(r['Mes']):02}"
            lane = directions[r["Operación"]] + status[r["Condición del contenedor"]]
            size = {"20": 1, "40": 2}[r["Tamaño de contenedor"]]
            box = r["Tipo de contenedor"]
            cell = (lane, size, box)
            values = groups[company, terminal, month]
            if cell in values or box not in ("Dry", "Reefer"):
                raise ValueError(f"Unexpected P048 record: {r}")
            values[cell] = size * int(r["Número de contenedores"])
    return groups


def chile(path):
    groups = chile_terminals(path)
    for company, (port, terminals) in CHILE.items():
        for month in DATES:
            lanes = [0, 0, 0, 0]
            for terminal in terminals:
                values = groups[company, terminal, month]
                if len(values) != 16:
                    raise ValueError(f"Expected 2 directions x 2 states x 2 sizes x 2 types at {terminal} {month}")
                for (lane, _, _), n in values.items():
                    lanes[lane] += n
            yield port, month, lanes, False


def yokohama_year(path, year):
    # Foreign trade only (1). Discharge (2), loading (1). Full (1), empty (2).
    totals = defaultdict(Decimal)
    with ZipFile(path) as z:
        table, = z.namelist()  # The 2022 archive omits the year in the filename.
        rows = csv.reader(io.TextIOWrapper(z.open(table), encoding="utf-8-sig", newline=""))
        if "TEU" not in next(rows)[9]:
            raise ValueError(f"Yokohama units {year}")
        for y, month, trade, direction, status, *_, teu in rows:
            if int(y) != year or trade not in ("1", "2"):
                raise ValueError(f"Yokohama year or trade code {y} {trade}")
            if trade == "1":
                totals[month, direction, status] += Decimal(teu.replace(",", ""))
    # Pop each cell so missing and extra categories both fail validation.
    months = [[totals.pop((f"{m:02}", d, s)) for d in "21" for s in "12"] for m in range(1, 13)]
    if totals:
        raise ValueError(f"Unexpected Yokohama categories {year}")
    return months


def foreign_lanes(row):
    total, foreign, exports, le, ee, imports, li, ei, domestic = [Decimal(row[c]) for c in "BCDEFGHIJ"]
    if (li + ei, le + ee, imports + exports, foreign + domestic) != (imports, exports, foreign, total):
        raise ValueError(f"Yokohama subtotals {row['A']}")
    return [li, ei, le, ee]


def yokohama(folder):
    # P14 gives four annual totals for every year and provisional monthly figures for 2025.
    rows = {r["A"].strip().replace("　", ""): r for r in sheet(folder / "yok25.xlsx", 13) if "A" in r}
    for year, era in zip(YEARS, "元２３４５６７", strict=True):
        if year == 2025:
            months = [foreign_lanes(rows[f"{m}月"]) for m in range(1, 13)]
        else:
            months = yokohama_year(folder / f"yok{year}.zip", year)
        if list(map(sum, zip(*months, strict=True))) != foreign_lanes(rows[f"令和{era}年"]):
            raise ValueError(f"Yokohama annual lanes {year}")
        for month, lanes in enumerate(months, 1):
            yield "yokohama", f"{year}-{month:02}", lanes, False


def mlit_date(year, month):
    # Japan changed from Heisei to Reiwa on 1 May 2019.
    if year == 2019:
        era = "平成31" if month < 5 else "令和元"
    else:
        era = f"令和{year - 2018}"
    return f"{era}年{month}月"


def mlit_months(rows, year):
    if not any("TEU" in v for row in rows[:7] for v in row.values()):
        raise ValueError(f"MLIT units {year}")
    headings = rows[3 if year == 2019 else 5]
    dates = rows[2 if year == 2019 else 3]
    columns = list(headings)[list(headings).index("D"):]
    for month in range(1, 13):
        block = columns[5 * (month - 1):5 * month]
        names = [headings[c].replace("　", "")[:2] for c in block]
        if names != ["合計", "輸出", "輸入", "移出", "移入"] or not dates[block[0]].startswith(mlit_date(year, month)):
            raise ValueError(f"MLIT headings {year}-{month}")
        yield f"{year}-{month:02}", block


def japan(folder):
    for year in YEARS:
        rows = list(sheet(folder / f"j{year}.xlsx", 6 if year == 2019 else 4))
        ports = [row for row in rows if row.get("C") in MLIT]
        for date, block in mlit_months(rows, year):
            for row in ports:
                total, exports, imports, local_out, local_in = [int(row[c]) for c in block]
                if total != exports + imports + local_out + local_in or min(imports, exports) <= 0:
                    raise ValueError(f"MLIT {date} {row['C']}")
                yield MLIT[row["C"]], date, [imports, exports], False


def px_query(dimensions):
    query = [{"code": key, "selection": {"filter": "item", "values": labels}}
             for key, labels in dimensions.items()]
    return json.dumps({"query": query, "response": {"format": "json-stat2"}})


def px_cells(path, dimensions):
    data = json.loads(path.read_bytes())
    if data["id"] != list(dimensions) or data["size"] != list(map(len, dimensions.values())):
        raise ValueError(f"Unexpected PxWeb axes in {path}")
    if data.get("status"):
        raise ValueError(f"Check observation status codes in {path}")
    for key, labels in dimensions.items():
        if data["dimension"][key]["category"]["index"] != {v: i for i, v in enumerate(labels)}:
            raise ValueError(f"Unexpected PxWeb dimension {key}")
    return dict(zip(product(*dimensions.values()), data["value"], strict=True))


def koper_lanes(cells, month, direction):
    counts = []
    for size in KOPER["VRSTA TOVORA"]:
        total, empty, full = [cells[direction, "0", "00", size, month, m] for m in KOPER["MERITVE"]]
        if total != empty + full or min(empty, full) < 0:
            raise ValueError(f"Koper load totals {month} {direction} {size}")
        counts.append((full, empty))
    # Eurostat maritime cargo codes 31, 32, 33, 34 convert to 1, 2, 1.5, 2.25 TEU.
    for total, small, large, middle, long, unknown in zip(*counts, strict=True):
        if unknown != 0 or total != small + large + middle + long:
            raise ValueError(f"Koper size totals {month} {direction}")
        yield small + 2 * large + Decimal("1.5") * middle + Decimal("2.25") * long


def koper(path):
    cells = px_cells(path, KOPER)
    for month in KOPER["MESEC"]:
        lanes = [v for d in KOPER["SMER PROMETA LADJE"] for v in koper_lanes(cells, month, d)]
        yield "koper", month.replace("M", "-"), lanes, False


def finland(path):
    cells = px_cells(path, FINLAND)
    for code, port in FINNISH_PORTS.items():
        for month in FINLAND["timeperiod_m"]:
            total, imports, exports = [cells[code, d, "SSS", month, "teut"]
                                       for d in FINLAND["suunta_10_20200101"]]
            gap = total - imports - exports
            if min(imports, exports) <= 0 or abs(gap) > 1:
                raise ValueError(f"StatFin 12iy {port} {month}")
            yield port, month.replace("M", "-"), [imports, exports], bool(gap)


def singapore(path):
    # MPA reports thousands of TEU. Check the 2024–25 conversion against MPA's annual release.
    records = json.loads(path.read_bytes())["result"]["records"]
    annual = defaultdict(Decimal)
    for row in records:
        if row["month"] in DATES:
            total = Decimal(row["container_throughput"]) * 1000
            annual[row["month"][:4]] += total
            yield "singapore", row["month"], [total], False
    for year, millions in [("2024", "41.12"), ("2025", "44.66")]:
        if round(annual[year] / 1_000_000, 2) != Decimal(millions):
            raise ValueError(f"Singapore MPA conversion {year}")


def hong_kong(path):
    annual, monthly = {}, defaultdict(int)
    with path.open(encoding="utf-8-sig", newline="") as f:
        rows = csv.reader(f)
        if next(rows)[4] != "Total ( '000 TEUs)":
            raise ValueError("Hong Kong total units")
        for year, month, kwai, other, total, *_ in rows:
            if int(year) not in YEARS:
                continue
            # Independently rounded terminal groups can differ by one thousand TEU.
            if abs(int(total) - int(kwai) - int(other)) > 1:
                raise ValueError(f"Hong Kong terminal totals {year} {month}")
            if month == "All":
                annual[int(year)] = int(total)
            else:
                monthly[int(year)] += int(total)
                yield "hong-kong", f"{year}-{MONTHS.index(month)+1:02}", [int(total) * 1000], False
    for year in YEARS:
        if abs(annual[year] - monthly[year]) > 6:
            raise ValueError(f"Hong Kong annual total {year}")


def extract(folder):
    readers = {
        "nws.xlsx": nwsa, "houston.pdf": houston, "savannah.pdf": savannah,
        "va.xlsx": virginia, "maryland.csv": baltimore, "tw.csv": taiwan, "nz.html": new_zealand,
        "chile.csv": chile, "koper.json": koper, "sg.json": singapore, "hk.csv": hong_kong,
        "fi.json": finland,
    }
    queries = {"koper.json": KOPER, "fi.json": FINLAND}
    for name, url in URLS.items():
        path = folder / name
        if not path.exists():
            params = []
            if name in queries:
                params = ["-H", "Content-Type: application/json", "--data-binary", px_query(queries[name])]
            path.write_bytes(subprocess.check_output(
                ["curl", "-fsSL", "--max-time", "90", "--retry", "2", *params, url]
            ))
        print(hashlib.sha256(path.read_bytes()).hexdigest(), name)
    for name, reader in readers.items():
        yield from reader(folder / name)
    yield from yokohama(folder)
    yield from japan(folder)


def build(folder):
    rows = sorted(extract(folder), key=lambda r: (PORTS.index(r[0]), r[1]))
    if [(p, m) for p, m, _, _ in rows] != [(p, m) for p in PORTS for m in DATES]:
        raise ValueError("Expected 84 consecutive months per port")
    out = io.StringIO()
    w = csv.writer(out, lineterminator="\n")
    w.writerow(("port", "month", "loaded_in", "empty_in", "loaded_out",
                "empty_out", "inbound", "outbound", "total_only", "flag"))
    for port, month, values, flag in rows:
        if any(v < 0 or v * 100 != int(v * 100) for v in values):
            raise ValueError(f"Invalid TEU {port} {month}")
        fields = [f"{v:.2f}" for v in values]
        offset = {4: 0, 2: 4, 1: 6}[len(fields)]
        fields = [""] * offset + fields + [""] * (7 - offset - len(fields))
        w.writerow([port, month, *fields, int(flag)])
    return out.getvalue().encode("ascii")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("cache", type=Path, help="download missing sources here")
    parser.add_argument("output", type=Path)
    args = parser.parse_args()
    args.cache.mkdir(parents=True, exist_ok=True)
    archive = build(args.cache)
    print(hashlib.sha256(archive).hexdigest(), args.output)
    args.output.write_bytes(archive)
