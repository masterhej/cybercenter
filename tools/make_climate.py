"""Fetch the fixed CRU-CY release and build an independent ODbL 1.0 database.
Run from the checkout with Python 3.10+ and requests. The database is
separate from the code and the other archives. See docs/country-climate.md.
"""

import re
import struct
import threading
import time
import zlib
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path

import requests

ROOT = "https://crudata.uea.ac.uk/cru/data/hrg/cru_ts_4.10/crucy.2606161920.v4.10/countries/"
CACHE = Path("target/atlas-dev/cru")
OUT = Path("src/providers/fixtures/atlas")
NAMES = ("tmp", "pre", "wet", "frs", "tmn", "tmx")
PREFIX = "crucy.v4.10.1901.2025."
WORKER = threading.local()


def fetch(path):
    file = CACHE / (path + "list.html" if path.endswith("/") else path)
    if file.exists():
        return file.read_text(encoding="ascii")
    if not hasattr(WORKER, "client"):
        WORKER.client = requests.Session()
    file.parent.mkdir(exist_ok=True, parents=True)
    for delay in (1, 3, 9, 25):
        time.sleep(0.35)
        try:
            reply = WORKER.client.get(ROOT + path, timeout=35)
            reply.raise_for_status()
            data = reply.content.decode("ascii")
            if path.endswith("/") or len(data.splitlines()) == 129:
                file.write_bytes(reply.content)
                return data
        except requests.RequestException:
            pass
        time.sleep(delay)
    raise ValueError(path)


def download():
    with ThreadPoolExecutor(max_workers=2) as pool:
        indexes = list(pool.map(fetch, (name + "/" for name in NAMES)))
        lists = [
            re.findall(
                r'href="crucy\.v4\.10\.1901\.2025\.([A-Za-z0-9_+-]+)\.'
                + key
                + r'\.per"',
                page,
            )
            for page, key in zip(indexes, NAMES)
        ]
        names = ["USA"] + sorted(set(lists[0]) - {"USA"})
        assert len(set(names)) == 292 and all(
            len(s) == len(names) and set(s) == set(names) for s in lists
        ), [len(s) for s in lists]
        jobs = [f"{key}/{PREFIX}{site}.{key}.per" for site in names for key in NAMES]
        for i, text in enumerate(pool.map(fetch, jobs)):
            if i % 100 == 0:
                print(i, len(jobs), text.splitlines()[1].strip(), flush=True)
    return names


TITLES = {
    "USA": "United States",
    "all": "All land",
    "Sao_Tome_+_Principe": "Sao Tome and Principe",
    "Bosnia-Herzegovinia": "Bosnia and Herzegovina",
    "Vanatu": "Vanuatu",
}
ALIASES = {
    "USA": "America US",
    "United_Kingdom": "Britain UK",
    "Czech_Republic": "Czechia",
    "Swaziland": "Eswatini",
    "East_Timor": "Timor-Leste",
    "Ivory_Coast": "Cote d'Ivoire",
    "Burma": "Myanmar",
    "Turkey": "Turkiye",
}
UNITS = (
    "degrees Celsius",
    "mm/month",
    "days",
    "days",
    "degrees Celsius",
    "degrees Celsius",
)
LABELS = (
    "Mean Temperature",
    "Precipitation",
    "Rain Days",
    "Ground Frost Frequency",
    "Minimum Temperature",
    "Maximum Temperature",
)


def records(site, key):
    rows = fetch(f"{key}/{PREFIX}{site}.{key}.per").splitlines()
    i = NAMES.index(key)
    header = [v.split("=")[1].strip() for v in rows[1].split(":")]
    assert header == [("All" if site == "all" else site[:20]), LABELS[i], UNITS[i]], (
        site,
        key,
        header,
    )
    assert "1901.2025" in rows[2] and "-999.0" in rows[2]
    assert rows[3].split()[-1] == "ANN" and len(rows) == 129
    for y, line in enumerate(rows[4:], 1901):
        fields = line.split()
        assert int(fields[0]) == y and len(fields) == 18
        for col in [17, *range(1, 13)]:
            raw = round(float(fields[col]) * 10)
            if raw == -9990:
                yield 65535
            else:
                assert -1000 <= raw < 64535
                yield raw + 1000


def write_archive(names):
    tables = [
        "// Selected CRU-CY v4.10 data. ODbL 1.0 / DbCL 1.0. See NOTICE.",
        "const AREAS: &[Place] = &[",
    ]
    blob = bytearray()
    offsets = [0]
    valid = 0
    for site in names:
        title = TITLES.get(site, site.replace("_", " "))
        aliases = (site + " " + ALIASES.get(site, "")).strip()
        ident = site.replace("+", "and")
        region = "Land average" if site == "all" else "CRU-CY area"
        tables.append(
            f'    Place::new("CY-{ident}", "{title}", "{region}", "Land climate / 1901-2025 / CRU-CY 4.10", CRU).aliases("{aliases}"),'
        )
        for key in NAMES:
            raw = list(records(site, key))
            count = sum(x != 65535 for x in raw)
            assert count > 0, (site, key)
            valid += count
            blob.extend(zlib.compress(struct.pack("<1625H", *raw), 9))
            offsets.append(len(blob))
    tables.append("];")
    tables.append("const OFFSET: &[usize] = &[")
    for i in range(0, len(offsets), 12):
        tables.append("    " + ", ".join(map(str, offsets[i : i + 12])) + ",")
    tables.append("];")
    (OUT / "climate.z").write_bytes(blob)
    (OUT / "climate.inc").write_text(
        "\n".join(tables) + "\n", encoding="utf-8", newline="\n"
    )
    print(len(names), valid, "source values", len(blob), "bytes")


if __name__ == "__main__":
    write_archive(download())
