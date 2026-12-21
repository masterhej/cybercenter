"""Rebuild the original seven-hour NCEI Tohoku pressure window from station texts."""
import argparse
from datetime import datetime, timezone
from decimal import Decimal
import hashlib
import json
from pathlib import Path
import urllib.request


START = datetime(2011, 3, 11, 5, tzinfo=timezone.utc)
END = START.replace(hour=12)
BASE = "https://www.ngdc.noaa.gov/hazard/data/DART/20110311_honshu/"
# Latitudes, longitudes and installation depths from NCEI's March 2011 event table.
STATIONS = [
    (21418, 38.718, 148.698, 5500, "137061048c0d92b459f9e4ce865193bddf063309841e1876070a63bf3a269333"),
    (21401, 42.617, 152.583, 5264, "718c43572bbcfa71ee0d46e0d081a06b46b567cb939086c0c75a9461b1ed3dca"),
    (21413, 30.528, 152.123, 5874, "6a2716807cc3af2a25bc7ba109e697b6623cf4955a661a083ce2788399f0b007"),
]


def readings(data):
    for row in data.decode('ascii').splitlines():
        cols = row.split()
        time = datetime(*map(int, cols[1:7]), tzinfo=timezone.utc)
        if START <= time <= END:
            values = [None if v == 9999 else int(v * 100000) for v in map(Decimal, cols[7:10])]
            yield [int((time - START).total_seconds()), *values]


def station(args, site, lat, lon, depth, checksum):
    url = f"{BASE}dart{site}_20110301to20110320_meter.txt"
    path = args.raw / f"{site}.txt"
    if args.download and not path.exists():
        with urllib.request.urlopen(url, timeout=45) as response:
            path.write_bytes(response.read())
    data = path.read_bytes()
    if hashlib.sha256(data).hexdigest() != checksum:
        raise ValueError(f"Source digest changed for DART {site}")
    return dict(id=site, lat=lat, lon=lon, station_depth_m=depth, sha256=checksum, url=url,
                samples=list(readings(data)))


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("raw", type=Path)
    parser.add_argument("out", type=Path)
    parser.add_argument("--download", action="store_true", help="retrieve the three missing NCEI texts")
    args = parser.parse_args()
    args.raw.mkdir(parents=True, exist_ok=True)
    args.out.parent.mkdir(parents=True, exist_ok=True)
    archive = dict(schema=1, archive="https://doi.org/10.7289/V5F18WNS", utc_start=START.isoformat(),
                   utc_end=END.isoformat(), units="1e-5 m equivalent water column",
                   stations=[station(args, *row) for row in STATIONS])
    args.out.write_bytes((json.dumps(archive, separators=(",", ":")) + "\n").encode("ascii"))


if __name__ == "__main__":
    main()
