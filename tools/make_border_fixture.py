"""Freeze selected Bureau of Transportation Statistics port/month series."""
import csv
import hashlib
import sys
from pathlib import Path

YEARS = (2019, 2020, 2025)
PORTS = ("3004", "3801", "3802", "0901", "2504", "2506", "2604", "2402", "2304")
MODES = ("Trucks", "Personal Vehicle Passengers", "Pedestrians")
SHA = "5d3ce6f9920adde2532aab21b7b2e0082e101d384d42a285eb550421eccd10a0"

def make(source, output):
    assert hashlib.sha256(source.read_bytes()).hexdigest() == SHA, "BTS snapshot differs"
    keys = {}
    ports = {}
    with source.open(newline="") as input_file:
        for row in csv.DictReader(input_file):
            code, measure = row["port_code"], row["measure"]
            key = code, measure, row["date"][:7]
            assert code in PORTS and key not in keys
            value = int(row["value"])
            assert value >= 0
            keys[key] = value
            info = tuple(row[f] for f in ("port_name", "state", "border"))
            assert ports.setdefault(code, info) == info
    assert len(keys) == 5126
    output.mkdir(exist_ok=True, parents=True)
    with (output / "monthly.csv").open("w", newline="") as target:
        writer = csv.writer(target, lineterminator="\n")
        writer.writerow(("port_code", "port", "state", "border", "measure", "year", *(f"{m:02}" for m in range(1, 13))))
        for code in PORTS:
            for mode in MODES:
                for year in YEARS:
                    writer.writerow((code, *ports[code], mode, year, *(keys.get((code, mode, f"{year}-{m:02}"), "") for m in range(1, 13))))

if __name__ == "__main__":
    make(Path(sys.argv[1]), Path(sys.argv[2]))
