"""Build the Eurostat quarterly port fixture. See port_flow/EUROSTAT.md for sources."""
import argparse
import csv
import hashlib
import io
import itertools
import json
from pathlib import Path
import subprocess
import zlib


API = "https://ec.europa.eu/eurostat/api/dissemination/statistics/1.0/data/"
TABLE = "https://ec.europa.eu/eurostat/databrowser/view/mar_go_qm_c2026/default/table?lang=en"
PERIODS = tuple(f"{year}-Q{q}" for year in range(2019, 2026) for q in range(1, 5))
# Eurostat's maritime metadata documents both reporting changes from 2022 Q1.
PREDECESSORS = {
    "BE_0BE003": ("BE_0BEANR", "BE_0BEZEE"),
    "FR_1FR001": ("FR_1FRLEH", "FR_1FRURO"),
}
COUNTRIES = {
    "BE": "Belgium", "BG": "Bulgaria", "CY": "Cyprus", "DE": "Germany",
    "DK": "Denmark", "EL": "Greece", "ES": "Spain", "FI": "Finland",
    "FR": "France", "HR": "Croatia", "IE": "Ireland", "IT": "Italy",
    "LT": "Lithuania", "LV": "Latvia", "MT": "Malta", "NL": "Netherlands",
    "NO": "Norway", "PL": "Poland", "PT": "Portugal", "RO": "Romania",
    "SE": "Sweden", "SI": "Slovenia", "TR": "Türkiye",
}
# Frozen directory in display order. Each source ID after the coordinates
# identifies the representative harbor or locality in the credited gazetteer.
PORTS = {
    "NL_0NLRTM": ("Rotterdam", 51.9, 4.48333),  # WPI 31140
    "BE_0BE003": ("Antwerp-Bruges", 51.21667, 4.4),  # WPI 31250
    "DE_1DEHAM": ("Hamburg", 53.55, 9.93333),  # WPI 30780
    "ES_2ESVLC": ("Valencia", 39.45, -0.31667),  # WPI 38480
    "ES_2ESALG": ("Algeciras", 36.13333, -5.43333),  # WPI 38310
    "DE_1DEBRV": ("Bremerhaven", 53.53333, 8.58333),  # WPI 30810
    "EL_0GRPIR": ("Piraeus", 37.93333, 23.65),  # WPI 42230
    "IT_0ITGIT": ("Gioia Tauro", 38.444, 15.89),  # WPI 40115
    "ES_2ESBCN": ("Barcelona", 41.35, 2.16667),  # WPI 38550
    "TR_2TRAMB": ("Ambarli", 40.96667, 28.7),  # WPI 43388
    "FR_1FR001": ("HAROPA", 49.48333, 0.11667),  # WPI 35840
    "PL_0PLGDN": ("Gdansk", 54.35, 18.66667),  # WPI 28710
    "TR_2TRIZT": ("Izmit", 40.76667, 29.91667),  # WPI 44620
    "TR_2TRTEK": ("Tekirdag", 40.98333, 27.51667),  # WPI 43390
    "IT_0ITGOA": ("Genoa", 44.40667, 8.86139),  # WPI 39470
    "TR_2TRMER": ("Mersin", 36.8, 34.63333),  # WPI 44860
    "PT_0PTSIE": ("Sines", 37.95, -8.86667),  # WPI 38005
    "TR_2TRALI": ("Aliaga", 38.83333, 26.93333),  # WPI 43334
    "ES_2ESLPA": ("Las Palmas", 28.15, -15.41667),  # WPI 38170
    "FR_2FRMRS": ("Marseille", 43.31667, 5.36667),  # WPI 38810
    "LT_0LTKLJ": ("Klaipeda", 55.71667, 21.11667),  # WPI 28660
    "SI_0SIKOP": ("Koper (quarterly)", 45.55, 13.73333),  # WPI 40860
    "DE_1DEWVN": ("Wilhelmshaven", 53.53333, 8.16667),  # WPI 30910
    "IT_0ITSPE": ("La Spezia", 44.1, 9.83333),  # WPI 39520
    "PL_0PLGDY": ("Gdynia", 54.53333, 18.55),  # WPI 28740
    "IE_0IEDUB": ("Dublin", 53.35, -6.25),  # WPI 34480
    "SE_2SEGOT": ("Gothenburg", 57.70972, 11.95472),  # WPI 24020
    "EL_0GRSKG": ("Thessaloniki", 40.63333, 22.93333),  # WPI 42530
    "TR_2TRGEM": ("Gemlik", 40.41667, 29.11667),  # WPI 43340
    "TR_2TRISK": ("Iskenderun", 36.6, 36.16667),  # WPI 44880
    "RO_0ROCND": ("Constanta", 44.16667, 28.65),  # WPI 43560
    "DK_0DKAAR": ("Aarhus", 56.15, 10.21667),  # WPI 30260
    "FR_1FRDKK": ("Dunkerque", 51.05, 2.38333),  # WPI 35730
    "IT_0ITNAP": ("Naples", 40.833, 14.275),  # WPI 39960
    "PT_0PTLEI": ("Leixoes", 41.18333, -8.7),  # WPI 37950
    "ES_2ESSCT": ("Santa Cruz de Tenerife", 28.46667, -16.23333),  # WPI 38160
    "IT_0ITTRS": ("Trieste", 45.651, 13.746),  # WPI 40820
    "FI_0FI002": ("HaminaKotka", 60.46667, 26.96667),  # WPI 28230
    "IT_0ITVCE": ("Venice", 45.41667, 12.43333),  # WPI 40760
    "NL_0NLMOE": ("Moerdijk", 51.70167, 4.62639),  # GeoNames 2750769 Moerdijk
    "HR_0HRRJK": ("Rijeka", 45.33333, 14.43333),  # WPI 41010
    "IT_0ITLIV": ("Livorno", 43.542, 10.29),  # WPI 39590
    "LV_0LVRIX": ("Riga", 56.95, 24.1),  # WPI 28610
    "PT_0PTLIS": ("Lisbon", 38.7, -9.16667),  # WPI 37990
    "FI_0FIHEL": ("Helsinki", 60.16667, 24.96667),  # WPI 28190
    "IT_0ITSAL": ("Salerno", 40.66667, 14.75),  # WPI 40040
    "ES_1ESBIO": ("Bilbao", 43.35, -3.05),  # WPI 37400
    "CY_0CYLMS": ("Limassol", 34.64889, 33.01972),  # WPI 44950
    "FR_5REPDG": ("Port Reunion", -20.93333, 55.31667),  # WPI 47690
    "ES_2ESAGP": ("Malaga", 36.71667, -4.41667),  # WPI 38370
    "IT_0ITCAG": ("Cagliari", 39.19, 9.102),  # WPI 39210
    "IT_0ITRAN": ("Ravenna", 44.495, 12.291),  # WPI 40720
    "IT_0ITSVN": ("Savona", 44.31667, 8.5),  # WPI 39440
    "ES_1ESVGO": ("Vigo", 42.23333, -8.71667),  # WPI 37900
    "IE_0IEORK": ("Cork", 51.85, -8.26667),  # WPI 34360
    "SE_1SEHEL": ("Helsingborg", 56.03528, 12.68778),  # WPI 24120
    "NO_0NOOSL": ("Oslo", 59.89806, 10.74556),  # WPI 23810
    "ES_2ESCAD": ("Cadiz", 36.53333, -6.3),  # WPI 38290
    "TR_2TRIZM": ("Izmir", 38.45472, 27.14639),  # WPI 44750
    "IT_0ITAOI": ("Ancona", 43.629, 13.494),  # WPI 40660
    "FR_4GPPTP": ("Pointe-a-Pitre", 16.23333, -61.53333),  # WPI 11450
    "FI_0FIRAU": ("Rauma", 61.125, 21.44611),  # WPI 27780
    "ES_2ESALC": ("Alicante", 38.33333, -0.48333),  # WPI 38440
    "SE_1SEGVX": ("Gavle", 60.68333, 17.16667),  # WPI 25590
    "FR_4MQFDF": ("Fort-de-France", 14.6, -61.06667),  # WPI 11550
    "IT_0ITCVV": ("Civitavecchia", 42.102, 11.771),  # WPI 39810
    "NL_0NLZSP": ("Zeeland Seaports", 51.45, 3.6),  # WPI 31210
    "DK_0DKFRC": ("Fredericia", 55.56667, 9.76667),  # WPI 30170
    "PT_0PTSET": ("Setubal", 38.51667, -8.9),  # WPI 38000
    "ES_1ESSDR": ("Santander", 43.46667, -3.78333),  # WPI 37470
    "ES_2ESSVQ": ("Sevilla", 37.36667, -6.0),  # WPI 38270
    "BG_0BGBOJ": ("Burgas", 42.48333, 27.48333),  # WPI 43500
    "ES_2ESHUV": ("Huelva", 37.25, -6.95),  # WPI 38220
    "PT_0PTPDL": ("Ponta Delgada", 37.73333, -25.66667),  # WPI 38100
    "BG_0BGVAR": ("Varna", 43.18333, 27.96667),  # WPI 43510
    "PT_0PTCNL": ("Canical", 32.7367, -16.73294),  # GeoNames 11821831 Porto Caniçal
    "FR_1FRNTE": ("Nantes Saint-Nazaire", 47.2, -1.56667),  # WPI 36900
    "DK_0DKCPH": ("Copenhagen", 55.7, 12.61667),  # WPI 29230
    "DE_2DELBC": ("Lubeck", 53.88333, 10.7),  # WPI 28890
    "IT_0ITMDC": ("Marina di Carrara", 44.027, 10.047),  # WPI 39550
    "PL_0PLSZZ": ("Szczecin", 53.41667, 14.55),  # WPI 28823
    "ES_2ESCAS": ("Castellon", 39.96667, 0.01667),  # WPI 38500
    "SE_1SENRK": ("Norrkoping", 58.58333, 16.2),  # WPI 25190
    "NO_0NOGVL": ("Porsgrunn group", 59.14722, 9.65389),  # WPI 23670
    "TR_2TRAYT": ("Antalya", 36.83333, 30.61667),  # WPI 44820
    "ES_2ESPMI": ("Palma de Mallorca", 39.56667, 2.63333),  # WPI 38630
    "TR_1TRSSX": ("Samsun", 41.3, 36.35),  # WPI 44450
    "IT_0ITBRI": ("Bari", 41.146, 16.846),  # WPI 40530
    "ES_1ESGIJ": ("Gijon", 43.55, -5.66667),  # WPI 37560
    "MT_0MTMAR": ("Marsaxlokk", 35.82667, 14.54833),  # WPI 40340
    "NO_0NOMSS": ("Moss", 59.44056, 10.65528),  # WPI 23830
    "NO_0NOAES": ("Alesund", 62.46667, 6.16667),  # WPI 23120
    "NO_0NOFRK": ("Fredrikstad", 59.17917, 10.95278),  # WPI 23840
    "NL_0NLAMS": ("Amsterdam", 52.36667, 4.9),  # WPI 31060
    "NO_0NOLAR": ("Larvik", 59.03806, 10.03111),  # WPI 23700
    "IE_0IEWAT": ("Waterford", 52.26667, -7.11667),  # WPI 34400
    "ES_1ESMPG": ("Marin-Pontevedra", 42.4, -8.7),  # WPI 37860
    "PT_0PTPRV": ("Praia da Vitoria", 38.71667, -27.05),  # WPI 38095
    "ES_2ESCAR": ("Cartagena", 37.58333, -0.98333),  # WPI 38430
    "NO_0NOHAU": ("Haugesund", 59.41222, 5.25361),  # WPI 23440
    "NO_0NOKRS": ("Kristiansand", 58.13889, 8.01278),  # WPI 23550
    "DE_1DECUX": ("Cuxhaven", 53.86667, 8.71667),  # WPI 30800
    "ES_1ESVIL": ("Vilagarcia de Arousa", 42.6, -8.76667),  # WPI 37830
    "HR_0HRPLE": ("Ploce", 43.05, 17.43333),  # WPI 41410
    "NO_0NOMJF": ("Mosjoen", 65.85889, 13.17083),  # WPI 22920
    "NO_0NOSVG": ("Stavanger", 58.96667, 5.75),  # WPI 23480
    "NO_0NOBGO": ("Bergen", 60.40278, 5.29861),  # WPI 23160
    "DK_0DKKAL": ("Kalundborg", 55.68333, 11.1),  # WPI 29490
    "TR_1TRTZX": ("Trabzon", 41.01667, 39.76667),  # WPI 44390
    "ES_1ESFRO": ("Ferrol", 43.48333, -8.23333),  # WPI 37740
    "SE_1SESTO": ("Stockholm", 59.33333, 18.05),  # WPI 25380
    "IT_0ITPMO": ("Palermo", 38.119, 13.38),  # WPI 40130
    "NO_0NOTRD": ("Trondheim / Flakk", 63.44833, 10.40167),  # WPI 23090
    "BE_0BEGNE": ("Ghent", 51.06667, 3.73333),  # WPI 31270
    "EL_0GRHER": ("Heraklion", 35.35, 25.15),  # WPI 43130
    "ES_2ESLEI": ("Almeria", 36.83333, -2.46667),  # WPI 38390
    "FR_1FRBOD": ("Bordeaux", 44.86667, -0.56667),  # WPI 37190
    "EL_0GRLAV": ("Lavrio", 37.7, 24.06667),  # WPI 42120
    "DE_2DEKEL": ("Kiel", 54.31667, 10.13333),  # WPI 28930
    "ES_2ESTAR": ("Tarragona", 41.1, 1.23333),  # WPI 38540
    "FR_1FRBES": ("Brest", 48.38333, -4.5),  # WPI 36460
    "IT_0ITPZL": ("Pozzallo", 36.71667, 14.85),  # WPI 40230
    "SE_1SEAHU": ("Ahus", 55.9275, 14.32806),  # WPI 24300
    "EL_0GRVOL": ("Volos", 39.35444, 22.94028),  # WPI 42470
    "FI_0FITOR": ("Tornio", 65.76667, 24.16667),  # WPI 27400
    "NO_0NOKSU": ("Kristiansund / Grip", 63.11389, 7.73861),  # WPI 23100
    "PT_0PTHOR": ("Horta", 38.53333, -28.63333),  # WPI 38080
    "NO_0NOMAY": ("Maloy", 61.93333, 5.11667),  # WPI 23125
    "DK_0DKAAL": ("Aalborg", 57.05, 9.93333),  # WPI 30400
    "PT_0PTCDP": ("Cais do Pico", 38.5292, -28.31958),  # GeoNames 9781906 Porto do Cais do Pico
    "PT_0PTFDF": ("Figueira da Foz", 40.15, -8.85),  # WPI 37980
    "NO_0NOSVE": ("Svelgen", 61.76976, 5.29544),  # GeoNames 3135132 Svelgen
    "PT_0PTVEL": ("Velas", 38.67921, -28.20346),  # GeoNames 11821395 Porto das Velas
    "DE_1DEEME": ("Emden", 53.33333, 7.18333),  # WPI 30950
    "NO_0NODRM": ("Drammen", 59.73333, 10.25),  # WPI 23780
    "LV_0LVLPX": ("Liepaja", 56.51667, 21.01667),  # WPI 28640
    "TR_2TRIST": ("Istanbul", 41.01667, 28.96667),  # WPI 43420
    "IT_0ITCTA": ("Catania", 37.5, 15.1),  # WPI 40270
    "DE_1DEAGE": ("Wangerooge", 53.77536, 7.86737),  # GeoNames 13496594 Westanleger
    "DE_1DEWMD": ("Wittmund", 53.70636, 7.80746),  # GeoNames 3208489 Harlesiel
    "ES_3ESCEU": ("Ceuta", 35.9, -5.31667),  # WPI 45730
    "NO_0NOFRO": ("Floro / Flora", 61.60389, 5.03083),  # WPI 23130
    "PT_0PTVDP": ("Vila do Porto", 36.93333, -25.15),  # WPI 38110
    "ES_4ESMLN": ("Melilla", 35.28978, -2.92868),  # GeoNames 8631063 Puerto de Melilla
    "PT_0PTPXO": ("Porto Santo", 33.06112, -16.31284),  # GeoNames 11821789 Porto Santo
    "DE_1DENOE": ("Norddeich", 53.61349, 7.16043),  # GeoNames 2862136 Norddeich
    "NO_0NOEGE": ("Egersund", 58.43861, 5.98639),  # WPI 23490
    "PT_0PTPRG": ("Praia da Graciosa", 39.05262, -27.97034),  # GeoNames 9845534 La Graciosa Port
    "DE_1DEBRE": ("Bremen", 53.13333, 8.76667),  # WPI 30900
    "DE_2DERSK": ("Rostock", 54.1, 12.13333),  # WPI 28860
    "DE_1DENRD": ("Norderney", 53.7, 7.16667),  # GeoNames 2862040 Hafen von Norderney
    "PT_0PTFNC": ("Funchal", 32.63333, -16.91667),  # WPI 38130
    "DE_1DE76Y": ("Esens", 53.67271, 7.57835),  # GeoNames 2950982 Bensersiel
    "DE_1DELGO": ("Langeoog", 53.74552, 7.48175),  # GeoNames 2880861 Langeoog
    "DE_1DEJUI": ("Juist", 53.67787, 6.99575),  # GeoNames 2894569 Juist
    "DE_1DEBMR": ("Baltrum", 53.72306, 7.36707),  # GeoNames 11876268 Hafen Baltrum
    "NO_0NOHFT": ("Hammerfest", 70.66667, 23.66667),  # WPI 20920
    "FI_0FITKU": ("Turku", 60.45, 22.23333),  # WPI 27820
}
ALIASES = {
    "BE003": "Antwerpen, Anvers, Zeebrugge, Brugge, BEANR, BEZEE",
    "FR001": "FRLEH, FRURO",
    "FRDKK": "Dunkirk", "NLAMS": "IJmuiden, Velsen", "NLZSP": "Vlissingen, Terneuzen",
    "TRAMB": "Ambarlı, Istanbul", "TRIZT": "İzmit, Kocaeli", "TRTEK": "Tekirdağ",
    "TRALI": "Aliağa", "TRISK": "İskenderun", "TRIZM": "İzmir", "TRIST": "İstanbul",
    "LTKLJ": "Klaipėda", "LVRIX": "Rīga", "LVLPX": "Liepāja", "ROCND": "Constanța",
    "GRPIR": "Πειραιάς, Pireas", "PLGDN": "Gdańsk", "HRPLE": "Ploče",
    "SEGOT": "Goteborg", "DKCPH": "Kobenhavn", "SIKOP": "Capodistria",
    "DEWMD": "Harlesiel", "DE76Y": "Bensersiel", "ESSVQ": "Seville",
    "ESLPA": "Gran Canaria, Canary Islands", "ESSCT": "Canary Islands",
    "PTCNL": "Madeira", "REPDG": "Pointe des Galets, Le Port",
    "NOGVL": "Grenland, Heroya", "FI002": "Hamina, Kotka",
}
SCOPE = {
    "BE003": "Antwerp + Zeebrugge, reported jointly from 2022",
    "FR001": "Le Havre + Rouen, reported jointly from 2022",
    "NLZSP": "Vlissingen + Terneuzen", "NLAMS": "incl. IJmuiden and Velsen",
    "MTMAR": "international traffic", "NOGVL": "seven port areas",
}


def download(cache, end_year):
    code = f"mar_go_qm_c{end_year}"
    path = cache / f"{end_year}.json"
    if not path.exists():
        url = f"{API}{code}?lang=en&par_mar=TOTAL&cargo=TOTAL"
        raw = subprocess.check_output(["curl", "-fsSL", "--retry", "3", url])
        json.loads(raw)
        path.write_bytes(raw)
    raw = path.read_bytes()
    print(hashlib.sha256(raw).hexdigest(), code)
    return json.loads(raw)


def cells(table):
    """Resolve the JSON-stat sparse array using the supplied dimension indices."""
    if table["source"] != "ESTAT" or table.get("status"):
        raise ValueError("Review source or new observation flags before rebuilding")
    axes = {}
    for key, size in zip(table["id"], table["size"], strict=True):
        index = table["dimension"][key]["category"]["index"]
        if sorted(index.values()) != list(range(size)):
            raise ValueError(f"Non-contiguous dimension {key}")
        axes[key] = sorted(index, key=index.get)
    fixed = {"freq": ["Q"], "par_mar": ["TOTAL"], "cargo": ["TOTAL"], "unit": ["TEU"]}
    if any(axes[key] != labels for key, labels in fixed.items()):
        raise ValueError("Expected quarterly TEU for all partners and all container types")
    for i, values in enumerate(itertools.product(*axes.values())):
        if str(i) in table["value"]:
            yield dict(zip(axes, values)), table["value"][str(i)]


def load(cache):
    data, names = {}, {}
    for year in range(2020, 2027, 2):
        table = download(cache, year)
        names.update(table["dimension"]["rep_mar"]["category"]["label"])
        for row, value in cells(table):
            period = row["time"]
            if period not in PERIODS:
                continue
            point = data.setdefault((row["rep_mar"], period), {})
            lane = row["direct"], row["loadstat"]
            if lane in point:
                raise ValueError(f"Duplicate cell {row}")
            point[lane] = value
    return data, names


def readings(data, port, period):
    raw = data[port, period]
    if any(value for (direction, _), value in raw.items() if direction == "UNK"):
        raise ValueError(f"Unassigned direction in {port} {period}")
    result = {}
    for direction in ("IN", "OUT", "TOTAL"):
        total, empty = raw[direction, "TOTAL"], raw[direction, "EMPTY"]
        if not (isinstance(total, int) and isinstance(empty, int) and 0 <= empty <= total):
            raise ValueError(f"Invalid TEU in {port} {period} {direction}")
        result[direction] = total, empty
    return result


def record(data, port, period):
    codes = PREDECESSORS.get(port, (port,)) if period < "2022-Q1" else (port,)
    rows = [readings(data, code, period) for code in codes]
    lanes = []
    for direction in ("IN", "OUT"):
        total, empty = map(sum, zip(*(row[direction] for row in rows)))
        lanes.extend([total - empty, empty])
    if not sum(lanes):
        raise ValueError(f"No movement in {port} {period}")
    # Test each constituent so opposing discrepancies never cancel on a merger.
    mismatch = any(a + b != combined for row in rows
                   for a, b, combined in zip(row["IN"], row["OUT"], row["TOTAL"]))
    return (*lanes, int(mismatch))


def place(port, label):
    name, lat, lon = PORTS[port]
    code = port[4:]
    region = COUNTRIES[port[:2]]
    detail = "Eurostat inward and outward TEU / quarterly 2019–2025"
    if code in SCOPE:
        detail = f"Eurostat quarterly TEU 2019–2025 / {SCOPE[code]}"
    aliases = [code, ALIASES.get(code), label if label != name else None]
    fields = [f"eu-{code.lower()}", name, region, detail, TABLE]
    args = ", ".join(json.dumps(text, ensure_ascii=False) for text in fields)
    tags = json.dumps(", ".join(filter(None, aliases)), ensure_ascii=False)
    return f"    Place::new({args})\n        .coords({lat}, {lon}).aliases({tags}),\n"


def build(cache):
    data, names = load(cache)
    directory = ["[\n"]
    stream = io.StringIO()
    writer = csv.writer(stream, lineterminator="\n")
    writer.writerow("port_id period in_loaded in_empty out_loaded out_empty flag".split())
    seen = set()
    for port in PORTS:
        key = "eu-" + port[4:].lower()
        if key in seen:
            raise ValueError(f"Repeated port {key}")
        seen.add(key)
        directory.append(place(port, names[port]))
        for period in PERIODS:
            writer.writerow([key, period, *record(data, port, period)])
    raw = stream.getvalue().encode()
    print(hashlib.sha256(raw).hexdigest(), "uncompressed quarterly CSV")
    return zlib.compress(raw, 9), "".join(directory + ["]\n"]).encode()


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("cache", type=Path)
    parser.add_argument("output", type=Path)
    args = parser.parse_args()
    args.cache.mkdir(parents=True, exist_ok=True)
    payload, places = build(args.cache)
    args.output.mkdir(parents=True, exist_ok=True)
    (args.output / "eu-quarters.z").write_bytes(payload)
    (args.output / "eu-places.in").write_bytes(places)
