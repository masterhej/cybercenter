"""Extract one UTC day of NOAA NDBC water columns and published station details."""
import argparse
import csv
from datetime import datetime
from decimal import Decimal
import hashlib
from pathlib import Path
import re
import urllib.request
import zlib


DAY = "2026-12-09"
SITES = {
    "21415": "ATTU",
    "21420": "SE MIYAZAKI",
    "32413": "NW LIMA",
    "41421": "N ST THOMAS",
    "41425": "SW BERMUDA",
    "42407": "S PUERTO RICO",
    "42409": "S NEW ORLEANS",
    "44403": "SABLE ISLAND BANK",
    "46402": "S DUTCH HARBOR",
    "46403": "SE SHUMAGIN",
    "46404": "W ASTORIA",
    "46407": "NEWPORT",
    "46408": "NIKOLSKI",
    "46409": "SE KODIAK",
    "46410": "S CORDOVA",
    "46411": "MENDOCINO",
    "46413": "SSE ADAK",
    "46414": "SE CHIRIKOF",
    "46415": "SW JUNEAU",
    "46416": "W VANCOUVER",
    "46419": "NW SEATTLE",
    "51407": "HAWAII",
    "51425": "NW APIA",
    "52401": "NE SAIPAN",
    "52402": "SE SAIPAN",
    "52404": "N PHILIPPINE SEA",
    "52405": "S PHILIPPINE SEA",
    "52406": "NE SOLOMON",
}


def station(args, site):
    path = args.raw / f"station-{site}.html"
    if args.download and not path.exists():
        url = (f"https://www.ndbc.noaa.gov/station_page.php?station={site}"
               f"&type=1&startdate={DAY}&enddate={DAY}")
        with urllib.request.urlopen(url, timeout=45) as response:
            path.write_bytes(response.read())
    text = path.read_text(encoding="latin1")
    assert f"Station {site}" in text and "Owned and maintained by National Data Buoy Center" in text
    assert "DART" in text
    lat, ns, lon, ew = re.search(r"<b>([\d.]+) ([NS]) ([\d.]+) ([WE]) ", text).groups()
    depth = int(re.search(r"Water depth:</b> (\d+) m", text).group(1))
    return [site, SITES[site], float(lat) * (-1 if ns == "S" else 1),
            float(lon) * (-1 if ew == "W" else 1), depth], text


def samples(text):
    body = re.search(r'<textarea name="data"[^>]+>(.*?)</textarea>', text, re.S).group(1)
    rows = []
    for line in body.splitlines():
        if line.startswith("#") or not line.strip():
            continue
        fields = line.split()
        assert len(fields) == 8
        stamp = datetime(*map(int, fields[:6]))
        assert stamp.date().isoformat() == DAY
        assert fields[6] == "1" and stamp.minute % 15 == 0 and stamp.second == 0
        assert 100 < Decimal(fields[7]) < 9000
        rows.append(" ".join(fields))
    assert len(rows) == len({r[:19] for r in rows}) and 1 <= len(rows) <= 96
    return "\n".join(sorted(rows))


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("raw", type=Path)
    parser.add_argument("output", type=Path)
    parser.add_argument("--download", action="store_true", help="download missing NOAA station pages")
    args = parser.parse_args()
    args.raw.mkdir(parents=True, exist_ok=True)
    args.output.mkdir(parents=True, exist_ok=True)
    meta, data = [], []
    for site in SITES:
        info, text = station(args, site)
        records = samples(text)
        data.append(site + "\n" + records)
        meta.append([*info, len(records.splitlines()), hashlib.sha256(records.encode("ascii")).hexdigest()])
    with (args.output / "ndbc-stations.csv").open("w", newline="") as handle:
        writer = csv.writer(handle, lineterminator="\n")
        writer.writerow(["id", "name", "latitude", "longitude", "depth_m", "records", "rows_sha256"])
        writer.writerows(meta)
    (args.output / f"ndbc-{DAY}.z").write_bytes(zlib.compress("\n\n".join(data).encode("ascii"), 9))


if __name__ == "__main__":
    main()
