"""Repack an archived NESO regional forecast using the single-region API schema."""

import argparse
from datetime import datetime, timedelta, timezone
import hashlib
import json
from pathlib import Path
from urllib.request import urlopen
import zlib

URL = "https://api.carbonintensity.org.uk/regional/intensity/2026-10-04T00:00Z/fw48h"
DIGEST = "7953937965892dc45d6b01bf4f19ced47d7d5133ab190e4a658da38585291b09"
START = datetime(2026, 10, 4, tzinfo=timezone.utc)
OUT = Path("src/providers/fixtures/grid_pulse/region.json.z")


def load(path):
    if path is None:
        with urlopen(URL, timeout=30) as stream:
            payload = stream.read()
    else:
        payload = path.read_bytes()
    if hashlib.sha256(payload).hexdigest() != DIGEST:
        raise ValueError("Unexpected NESO data revision. Check the source before updating.")
    return json.loads(payload)["data"]


def check_mix(fuels):
    if len({f["fuel"] for f in fuels}) != 9 or len(fuels) != 9:
        raise ValueError("Expected nine distinct fuel shares")
    values = [f["perc"] for f in fuels]
    if not all(0 <= x <= 100 for x in values) or abs(sum(values) - 100) > 0.5:
        raise ValueError("Invalid regional shares")


def point(slot, region, index):
    stamp = START + timedelta(minutes=30 * index)
    fmt = "%Y-%m-%dT%H:%MZ"
    if slot["from"] != stamp.strftime(fmt) or slot["to"] != (stamp + timedelta(minutes=30)).strftime(fmt):
        raise ValueError("Unexpected forecast interval")
    value = region["intensity"]["forecast"]
    if type(value) is not int or not 0 <= value <= 2000:
        raise ValueError("Invalid intensity forecast")
    row = {"from": slot["from"], "to": slot["to"], "intensity": {"forecast": value}}
    check_mix(region["generationmix"])
    row["generationmix"] = region["generationmix"]
    return row


def extract(slots):
    if len(slots) != 97:
        raise ValueError("Expected one preceding interval and 96 forecast periods")
    regions = [{"regionid": i, "data": []} for i in range(1, 18)]
    for index, slot in enumerate(slots[1:]):
        by_id = {r["regionid"]: r for r in slot["regions"]}
        if len(slot["regions"]) != 18 or set(by_id) != set(range(1, 19)):
            raise ValueError("Incomplete or duplicate regions")
        for output in regions:
            output["data"].append(point(slot, by_id[output["regionid"]], index))
    return zlib.compress(json.dumps(regions, separators=(",", ":")).encode("ascii"), 9)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--raw", type=Path, help="saved NESO response instead of a new download")
    parser.add_argument("--output", type=Path, default=OUT)
    args = parser.parse_args()
    args.output.write_bytes(extract(load(args.raw)))
