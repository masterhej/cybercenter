#!/usr/bin/env python3
"""Rebuild the coral, ethanol and GDP archives. Requires pdftotext for BEA."""
from collections import defaultdict
from datetime import date, timedelta
from decimal import Decimal
import csv
import hashlib
import html
import json
from pathlib import Path
import re
import struct
import subprocess
import sys
import time
from urllib.request import Request, urlopen
import zlib

CRW = "https://coralreefwatch.noaa.gov/product/vs/"
EIA = "https://www.eia.gov/dnav/pet/hist/LeafHandler.ashx?f=W&n=PET&s=W_EPOOXE_"
BEA = "https://www.bea.gov/sites/default/files/2025-06/gdp1q25-3rd.pdf"
REGIONS = {
    "OtherAtlanticOceanStations": "Atlantic Ocean",
    "EasternAtlantic": "Eastern Atlantic",
    "Florida": "Florida, USA",
    "GulfofAmerica": "Gulf of Mexico",
    "Caribbean": "Caribbean",
    "Brazil": "Brazil",
    "EasternPacific": "Eastern Pacific",
    "Polynesia": "Polynesia",
    "USPacificRemoteIslands": "US Pacific Islands",
    "Micronesia": "Micronesia",
    "Melanesia": "Melanesia",
    "EastAsia": "East Asia",
    "OtherSoutheastAsiaStations": "Southeast Asia",
    "CoralTriangle": "Coral Triangle",
    "GreatBarrierReef": "Great Barrier Reef, Australia",
    "OtherAustraliaStations": "Australia",
    "MiddleEast": "Middle East",
    "SouthAsia": "South Asia",
    "WesternIndianOcean": "Western Indian Ocean",
}
NAMES = {"puerto_rico": "USA Borinquen", "guam": "USA", "hawaii": "USA Hawaii",
         "trinadade_martim_vaz": "Trindade"}
SOURCES = {}


def capture(filename, url):
    file = RAW / filename
    if not file.exists():
        if "--download" not in sys.argv:
            raise FileNotFoundError(file)
        file.parent.mkdir(parents=True, exist_ok=True)
        time.sleep(0.6)
        req = Request(url, headers={"User-Agent": "Cybercenter archive (github.com/masterhej/cybercenter)"})
        with urlopen(req, timeout=60) as src:
            body = src.read()
        assert len(body) > 3000, url
        file.write_bytes(body)
    SOURCES[filename] = hashlib.sha256(file.read_bytes()).hexdigest()
    return file


def csv_file(name, header, rows):
    with (OUT / name).open("w", newline="", encoding="utf-8") as output:
        w = csv.writer(output, lineterminator="\n")
        w.writerow(header.split(","))
        w.writerows(rows)


def sites():
    listing = capture("crw-list.html", CRW + "data.php").read_text()
    sections = defaultdict(list)
    pattern = r'<a name="([^"]+)"|href="data/([a-zA-Z0-9_.-]+)\.txt"'
    for anchor, key in re.findall(pattern, listing):
        if anchor:
            group = anchor
        else:
            sections[key].append(REGIONS[group])
    assert len(sections) == 214 and sum(map(len, sections.values())) == 219
    return sections


def integer(text, scale):
    value = Decimal(text) * scale
    assert value == int(value)
    return int(value)


def readings(lines):
    rows = []
    for line in lines:
        if not line.startswith(("2023 ", "2024 ")):
            continue
        f = line.split()
        d = date(*map(int, f[:3]))
        assert d == date(2023, 1, 1) + timedelta(days=len(rows))
        low, high, sst = [integer(x, 100) for x in f[3:6]]
        heat = integer(f[8], 10000)
        assert 0 < low <= sst <= high <= 4500 and 0 <= heat <= 1_000_000
        rows.append((low, high, sst, heat))
    assert len(rows) == 731
    return rows


def pack(values):
    # Column order, little-endian deltas. NOAA publishes the temperatures
    # in hundredths of a degree Celsius and the accumulated heat to 0.0001 C-weeks.
    encoded = bytearray()
    for column, fmt in zip(zip(*values), ("<h", "<h", "<h", "<i"), strict=True):
        previous = 0
        for value in column:
            encoded.extend(struct.pack(fmt, value - previous))
            previous = value
    return zlib.compress(encoded, 9)


def reef():
    groups = sites()
    blob = bytearray()
    offsets = [0]
    table = []
    for key in sorted(groups, key=lambda k: (k != "puerto_rico", k)):
        file = capture(f"reef/{key}.txt", CRW + f"data/{key}.txt")
        lines = file.read_text(encoding="latin1").splitlines()
        name = lines[1].strip()
        lon = float(lines[4])
        lat = float(lines[7])
        assert name and -90 <= lat <= 90 and -180 <= lon <= 180
        records = readings(lines)
        if key == "puerto_rico":
            def source_record(i, row):
                return [(date(2023, 1, 1) + timedelta(days=i)).isoformat(),
                        *(f"{v/100:.4f}" for v in row[:3]), f"{row[3]/10000:.4f}"]
            csv_file("coral_thermal_memory.csv",
                     "date,sst_min_c,sst_max_c,selected_sst_c,published_degree_c_weeks",
                     (source_record(i, row) for i, row in enumerate(records)))
        blob.extend(pack(records))
        offsets.append(len(blob))
        aliases = " ".join(groups[key][1:] + [NAMES.get(key, "")]).strip()
        quote = lambda x: json.dumps(x, ensure_ascii=False)
        table.append(f"    reef!({quote(key)}, {quote(name)}, {quote(groups[key][0])}, "
                     f"{lat}, {lon}, {quote(aliases)}),")
    (OUT / "reefs.z").write_bytes(blob)
    (OUT / "reefs.in").write_text("&[\n" + "\n".join(table) + "\n]\n")
    (OUT / "reef-offsets.in").write_text("&" + json.dumps(offsets) + "\n")
    print(len(table), "coral regions,", len(blob), "compressed bytes")


def eia(area, code, units):
    key = f"{code}_{area}_{units}"
    name = "W_EPOOXE_" + key + ".html"
    text = capture(name, EIA + key).read_text(encoding="latin1")
    months = re.findall(r"<td class='B6'>(.*?)</td>(.*?)</tr>", text, re.I | re.S)
    rows = {}
    for label, cells in months:
        year = html.unescape(label).strip()[:4]
        if year not in ("2024", "2025"):
            continue
        values = [html.unescape(t).strip() for t in re.findall(
            r"<td class='B[35]'>(.*?)</td>", cells, re.I | re.S)]
        for day, quantity in zip(values[::2], values[1::2]):
            if not day:
                continue
            d = date.fromisoformat(year + "-" + day.replace("/", "-"))
            assert d not in rows and d.weekday() == 4
            rows[d] = int(quantity.replace(",", ""))
    assert sorted(rows) == [date(2024, 1, 5) + timedelta(weeks=i) for i in range(104)]
    return rows


def ethanol():
    header = "date,production_thousand_bbl_day,stocks_thousand_bbl"
    districts = []
    for area in ("NUS", "R10", "R20", "R30", "R40", "R50"):
        prod = eia(area, "YOP", "MBBLD")
        stocks = eia(area, "SAE", "MBBL")
        rows = [(t, prod[t], stocks[t]) for t in sorted(prod)]
        if area == "NUS":
            csv_file("ethanol_flow_stock.csv", header, rows)
        else:
            districts.extend((area, *row) for row in rows)
    csv_file("ethanol_regions.csv", "district," + header, districts)


def gdp():
    pdf = capture("bea.pdf", BEA)
    lines = subprocess.check_output(
        ["pdftotext", "-layout", "-f", "8", "-l", "8", str(pdf), "-"], text=True).splitlines()
    assert any("Table 2. Contributions to Percent Change" in s for s in lines)

    def quarters(number):
        i = next(i for i, line in enumerate(lines) if re.match(rf"^\s*{number}\s", line))
        line = lines[i+1] if number == 50 else lines[i]
        cells = re.findall(r"-?\d+\.\d+", line)
        assert len(cells) == 19, (number, cells)
        return cells[3:]  # skip annual 2022, 2023 and 2024 columns

    series = [1, 2, 3, 14, 26, 27, 40, 43, 44, 47, 50, 51, 58, 41, 42]
    rows = []
    for i, row in enumerate(zip(*(quarters(n) for n in series), strict=True), 1):
        quarter = f"{2021+i//4}-Q{1+i%4}"
        v = list(map(Decimal, row))
        for parent, left, right in [(1,2,3), (4,5,6), (7,8,9), (10,11,12), (6,13,14)]:
            assert abs(v[parent]-v[left]-v[right]) <= Decimal("0.01")
        assert abs(v[0]-sum(v[j] for j in (1,4,7,10))) <= Decimal("0.07")
        rows.append([quarter, *row])
    csv_file("real_gdp_expenditure.csv",
             "quarter,gdp_pct_saar,consumption_pp,goods_pp,services_pp,investment_pp,"
             "fixed_investment_pp,private_inventory_pp,net_exports_pp,exports_pp,imports_pp,"
             "government_pp,federal_pp,state_local_pp,farm_pp,nonfarm_pp", rows)


if __name__ == "__main__":
    if len(sys.argv) < 3:
        sys.exit("usage: make_rd6_fixtures.py RAW_DIR OUTPUT_DIR [--download]")
    RAW = Path(sys.argv[1])
    OUT = Path(sys.argv[2])
    OUT.mkdir(exist_ok=True, parents=True)
    reef()
    ethanol()
    gdp()
    (OUT / "sources.sha256").write_text("".join(
        f"{sha}  {key}\n" for key, sha in sorted(SOURCES.items())))
