"""Freeze both Energinet bidding zones for Grid Pulse's 2026-10-04 UTC demo."""

import argparse
from datetime import datetime, timedelta
import hashlib
import json
from pathlib import Path
from urllib.request import urlopen
import zlib

URL = (
    "https://api.energidataservice.dk/dataset/CO2EmisProg"
    "?start=2026-10-04&end=2026-10-06&timezone=utc&limit=1152"
)
DIGEST = "a19a2214ecb70f25f5a31724ba8fa479fb1b09bc00e6cf420ac170fd8ca63e27"
OUT = Path("src/providers/fixtures/grid_pulse/denmark.json.z")


def load(path):
    if path is None:
        with urlopen(URL, timeout=30) as stream:
            payload = stream.read()
    else:
        payload = path.read_bytes()
    if hashlib.sha256(payload).hexdigest() != DIGEST:
        raise ValueError("Unexpected Energinet revision. Check the source before updating.")
    return json.loads(payload)


def extract(data):
    start = datetime(2026, 10, 4)
    expected = {
        (zone, (start + timedelta(minutes=5 * i)).isoformat())
        for i in range(576) for zone in ("DK1", "DK2")
    }
    if data["dataset"] != "CO2EmisProg":
        raise ValueError("Expected the forecast product")
    for record in data["records"]:
        expected.remove((record["PriceArea"], record["Minutes5UTC"]))
        if not 0 <= record["CO2Emission"] <= 2000:
            raise ValueError("Invalid forecast")
        del record["Minutes5DK"]
    if expected:
        raise ValueError("Missing demo records")
    subset = {"dataset": data["dataset"], "records": data["records"]}
    return zlib.compress(json.dumps(subset, separators=(",", ":")).encode("ascii"), 9)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--raw", type=Path, help="use a saved Energinet response")
    parser.add_argument("--output", type=Path, default=OUT)
    args = parser.parse_args()
    args.output.write_bytes(extract(load(args.raw)))
