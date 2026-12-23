"""Climate histories, weather profiles, migration and archived generation."""

import csv
import itertools
import json
import math
import zipfile
from datetime import UTC, datetime, timedelta

from hydro import dates
from io_data import emit, get, rec


def valid(value):
    if value is not None and str(value).strip() and math.isfinite(float(value)):
        return float(value)


def cores():
    base = "https://www.ncei.noaa.gov/pub/data/paleo/icecore/antarctica/"
    for key, file, title, fields in [
        (
            "spi",
            "sp19age",
            "Ice age",
            [
                (1, "Ice age", "yr BP"),
                (4, "Total uncertainty", "yr"),
                (5, "Density", "g/cm3"),
                (7, "Layer ice eq", "m"),
            ],
        ),
        (
            "spg",
            "sp19gasage",
            "Gas age",
            [
                (1, "Gas age", "yr BP"),
                (4, "Uncertainty", "yr"),
                (5, "Delta age", "yr"),
                (6, "Delta uncertainty", "yr"),
            ],
        ),
        (
            "spa",
            "sp19accum",
            "Accumulation",
            [
                (4, "Water equivalent", "m/yr"),
                (3, "Ice equivalent", "m/yr"),
                (1, "Ice age", "yr BP"),
                (5, "Nitrate", "ppb"),
            ],
        ),
    ]:
        url = base + file + ".txt"
        raw = get(key, url).read_text(encoding="latin1").splitlines()
        rows = [line.split("\t") for line in raw if line and line[0].isdigit()]
        tracks = [
            (name, unit, [valid(r[j]) if len(r) > j else None for r in rows])
            for j, name, unit in fields
        ]
        x = [float(r[0]) for r in rows]
        yield rec(
            key,
            title,
            "South Pole",
            "SPICEcore / SP19",
            url,
            "Native depths in m. Years before 1950, negative values after 1950. Chronologies have different depth grids.",
            "m",
            x,
            [r[0] for r in rows],
            tracks,
            (-90.0, 0.0),
            shape="Profile",
        )


def flasks():
    url = "https://gml.noaa.gov/aftp/data/trace_gases/co2/flask/surface/co2_surface-flask_ccgg_text.zip"
    z = zipfile.ZipFile(get("flasks", url))
    for code, title in [("azr", "Terceira"), ("asc", "Ascension")]:
        t = {}
        path = (
            "co2_surface-flask_ccgg_text/co2_"
            + code
            + "_surface-flask_1_ccgg_month.txt"
        )
        for row in z.read(path).decode().splitlines():
            if row.startswith("#") or not row.strip():
                continue
            _, y, m, value = row.split()
            if float(value) > 0:
                t[int(y) * 12 + int(m) - 1] = float(value)
        x = range(min(t), max(t) + 1)
        growth = [
            round(t[i] - t[i - 12], 2) if i in t and i - 12 in t else None for i in x
        ]
        yield rec(
            code,
            title,
            "Atlantic",
            "NOAA GML / " + code.upper(),
            url,
            "Surface flasks / monthly dry air CO2. Change requires the same month one year earlier.",
            "Month",
            x,
            [f"{i // 12}-{i % 12 + 1:02}" for i in x],
            [("CO2", "ppm", [t.get(i) for i in x]), ("12 mo change", "ppm", growth)],
        )


def aerosol():
    url = "https://aeronet.gsfc.nasa.gov/cgi-bin/print_web_data_v3?site=Palangkaraya&year=2015&month=9&day=1&year2=2015&month2=9&day2=14&AOD20=1&AVG=10&if_no_html=1"
    with get("smoke", url).open() as f:
        for _ in range(5):
            next(f)
        data = {}
        for row in csv.DictReader(f):
            day = datetime.strptime(row["Date(dd:mm:yyyy)"], "%d:%m:%Y")
            time = datetime.strptime(row["Time(hh:mm:ss)"], "%H:%M:%S")
            t = time.hour * 3600 + time.minute * 60 + time.second
            data.setdefault(day, {})[t] = row
    for day, samples in sorted(data.items()):
        stamps = sorted(samples)
        if len(stamps) < 8:
            continue
        # A later direct-sun sample can be on the other side of a night.
        # Insert missing slots for display only. Never interpolate optical depth.
        holes = [
            s
            for a, b in itertools.pairwise(stamps)
            if b - a > 1800
            for s in range(a + 900, b - 899, 900)
        ]
        stamps = sorted(stamps + holes)
        tracks = []
        for nm in (440, 500, 675, 870, 1020):
            key = f"AOD_{nm}nm"
            values = [float(samples[t][key]) if t in samples else -999 for t in stamps]
            if sum(x > -1 for x in values) > 4:
                tracks.append(
                    (f"{nm} nm", "AOD", [x if x > -1 else None for x in values])
                )
        if not tracks:
            continue
        labels = [(day + timedelta(seconds=t)).strftime("%H:%M:%S") for t in stamps]
        yield rec(
            str(day.date()),
            "Palangkaraya / " + str(day.date()),
            "Indonesia",
            "NASA AERONET / Herizal",
            url,
            "Level 2.0 direct sun. Shared optical depth scale. Breaks over 30 min shown as gaps.",
            "UTC",
            stamps,
            labels,
            tracks,
            (-2.22799, 113.94624),
            overlay=True,
        )


def winds():
    days = dates(datetime(2026, 1, 1), datetime(2026, 12, 1))
    for f, code, name in [
        ("res", "CAM00071924", "Resolute"),
        ("sap", "JAM00047412", "Sapporo"),
        ("hilo", "USM00091285", "Hilo"),
    ]:
        url = (
            "https://www.ncei.noaa.gov/data/integrated-global-radiosonde-archive/access/data-y2d/"
            + code
            + "-data-beg2026.txt.zip"
        )
        z = zipfile.ZipFile(get(f + ".zip", url))
        table = {}
        for row in z.read(z.namelist()[0]).decode().splitlines():
            if row.startswith("#"):
                parts = row.split()
                day = datetime(*map(int, parts[1:4]))
                accept = parts[4] == "00"
                loc = (float(parts[-2]) / 10000, float(parts[-1]) / 10000)
                continue
            if not accept or len(row) < 51:
                continue
            p, d, s = int(row[9:15]), int(row[40:45]), int(row[46:51])
            if p not in (85000, 50000, 25000) or d < 0 or s < 0:
                continue
            table[(day, p)] = (
                -math.sin(math.radians(d)) * s * 0.1,
                -math.cos(math.radians(d)) * s * 0.1,
            )
        tracks = []
        for p in [50000, 85000, 25000]:
            for j, label in enumerate(["East", "North"]):
                values = [
                    round(table[t, p][j], 2) if (t, p) in table else None for t in days
                ]
                if sum(v is not None for v in values) > 60:
                    tracks.append((label + f" {p // 100} hPa", "m/s", values))
        yield rec(
            code.lower(),
            name,
            "00 UTC",
            "NOAA IGRA / " + code,
            url,
            "Jan-Nov 2026 soundings. Positive components toward east or north. Exact reported pressure levels only.",
            "Date",
            range(len(days)),
            [str(d.date()) for d in days],
            tracks,
            loc,
        )


BIRD_SITES = [
    "seang",
    "selek",
    "sehem",
    "sehuv",
    "bejab",
    "bewid",
    "fivan",
    "nldhl",
    "frbor",
]


def migration():
    for site in BIRD_SITES:
        records = []
        for day in ["20200515", "20200820"]:
            url = f"https://aloftdata.s3-eu-west-1.amazonaws.com/baltrad/daily/{site}/2020/{site}_vpts_{day}.csv"
            path = get(site + day, url)
            with path.open() as f:
                data = {}
                for row in csv.DictReader(f):
                    height = int(row["height"])
                    if not 800 <= height < 2800:
                        continue
                    time = datetime.fromisoformat(row["datetime"])
                    minute = time.hour * 60 + time.minute
                    n = valid(row["dens"])
                    if n is not None and n >= 0:
                        data.setdefault(minute, {})[height] = n
            loc = (float(row["radar_latitude"]), float(row["radar_longitude"]))
            records.append(data)
        # Keep exact UTC minute bins, including missing slots at the native interval.
        delta = math.gcd(*(t for d in records for t in d))
        x = range(0, 1440, delta)
        tracks = []
        for label, data in zip(["May 15", "Aug 20"], records):
            density, coverage = [], []
            for t in x:
                sample = data.get(t, {})
                coverage.append(len(sample) if t in data else None)
                density.append(
                    round(sum(sample.values()) / 10, 3) if len(sample) == 10 else None
                )
            tracks.extend(
                [
                    (label + " density", "birds/km3", density),
                    (label + " coverage", "layers", coverage),
                ]
            )
        if min(sum(n is not None for n in t[-1]) for t in tracks) < 8:
            continue
        yield rec(
            site,
            site.upper(),
            "Europe / 2020",
            "Aloft / BALTRAD",
            url,
            "Two sample days. Mean estimated density requires all ten 200 m layers from 800-2800 m. Coverage counts layers.",
            "UTC",
            x,
            [f"{t // 60:02}:{t % 60:02}" for t in x],
            tracks,
            loc,
        )


def generation():
    start = datetime(2025, 7, 14)
    times = dates(start, start + timedelta(days=7), timedelta(minutes=30))
    stamps = [t.strftime("%m-%d %H:%M") for t in times]

    def page(code, name, credit, url, note, tracks):
        return rec(
            code,
            name,
            "July 2025",
            credit,
            url,
            note,
            "UTC",
            range(0, 10080, 30),
            stamps,
            tracks,
        )

    url = "https://api.neso.energy/dataset/88313ae5-94e4-4ddc-a790-593554d8c6b9/resource/f93d1835-75bc-43e5-84ad-12472b180a98/download/df_fuel_ckan.csv"
    with get("gb", url).open() as f:
        hist = {
            r["DATETIME"]: r
            for r in csv.DictReader(f)
            if "2025-07-14" <= r["DATETIME"] < "2025-07-21"
        }
    fields = ["GAS", "WIND", "WIND_EMB", "SOLAR", "NUCLEAR", "STORAGE"]
    tracks = [
        (
            key.replace("WIND_EMB", "Embedded wind").title(),
            "MW",
            [float(hist[t.isoformat()][key]) for t in times],
        )
        for key in fields
    ]
    yield page(
        "gb",
        "Great Britain / output",
        "NESO",
        url,
        "14-20 July 2025. Storage is pumped output. Batteries belong to Other, outside these six fuel categories.",
        tracks,
    )
    url = "https://api.carbonintensity.org.uk/generation/2025-07-14T00:00Z/2025-07-21T00:00Z"
    raw = json.loads(get("gbraw", url).read_bytes())["data"]
    d = {v["from"]: {p["fuel"]: p["perc"] for p in v["generationmix"]} for v in raw}
    tracks = [
        (
            k.title(),
            "% share",
            [d.get(t.strftime("%Y-%m-%dT%H:%MZ"), {}).get(k) for t in times],
        )
        for k in ["gas", "wind", "solar", "nuclear", "biomass", "imports"]
    ]
    yield page(
        "gb-share",
        "Great Britain / mix",
        "Carbon Intensity",
        url,
        "14-20 July 2025. Published national shares. Compare reported intervals. Sources classify embedded wind differently.",
        tracks,
    )
    url = "https://odre.opendatasoft.com/api/explore/v2.1/catalog/datasets/eco2mix-regional-cons-def/exports/json?where=date_heure%20%3E%3D%20date'2025-07-14T00%3A00%3A00Z'%20AND%20date_heure%20%3C%20date'2025-07-21T00%3A00%3A00Z'"
    table = {}
    names = {}
    for row in json.loads(get("france", url).read_bytes()):
        k = row["code_insee_region"]
        names[k] = row["libelle_region"]
        t = datetime.fromisoformat(row["date_heure"])
        assert t.utcoffset() == timedelta(0)
        table.setdefault(k, {})[t.replace(tzinfo=None)] = row
    for key, area in sorted(table.items()):
        assert len(area) == 336
        tracks = []
        for col, label in [
            ("consommation", "Demand"),
            ("eolien", "Wind"),
            ("solaire", "Solar"),
            ("pompage", "Pumping"),
            ("stockage_batterie", "Battery in"),
            ("destockage_batterie", "Battery out"),
        ]:
            v = [valid(area[t][col]) for t in times]
            if any(v):
                tracks.append((label, "MW", v))
        yield page(
            "fr-" + key,
            names[key],
            "RTE / ODRÉ",
            url,
            "France / 14-20 July 2025. Pumping and battery flows follow their reported signs. Zero-only series omitted.",
            tracks,
        )

    yield from germany()


def germany():
    times = dates(
        datetime(2025, 7, 14, tzinfo=UTC),
        datetime(2025, 7, 21, tzinfo=UTC),
        timedelta(minutes=15),
    )
    series = []
    for num, kind in [
        (4068, "Solar"),
        (4067, "Onshore wind"),
        (1225, "Offshore wind"),
        (4071, "Gas"),
        (4066, "Biomass"),
        (1223, "Lignite"),
    ]:
        table = {}
        for ts in [1752444000000, 1753048800000]:
            url = f"https://www.smard.de/app/chart_data/{num}/DE/{num}_DE_quarterhour_{ts}.json"
            table.update(json.loads(get(f"de{num}-{ts}", url).read_bytes())["series"])
        values = [table[int(t.timestamp() * 1000)] for t in times]
        series.append((kind, "MWh", values))
    yield rec(
        "de",
        "Germany / output",
        "July 2025",
        "Bundesnetzagentur / SMARD",
        "https://www.smard.de/home/downloadcenter/download-marktdaten/",
        "14-20 July 2025. Energy per 15 minutes. Other pages may report MW or shares.",
        "UTC",
        range(0, 10080, 15),
        [t.strftime("%m-%d %H:%M") for t in times],
        series,
    )


if __name__ == "__main__":
    for k, builder in [
        ("energy", generation),
        ("migration", migration),
        ("winds", winds),
        ("cores", cores),
        ("flasks", flasks),
        ("smoke", aerosol),
    ]:
        emit(k, builder())
