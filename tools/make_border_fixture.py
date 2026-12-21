"""Freeze inbound BTS port counts. See border_replay/README.md for the exact query."""
import csv
import hashlib
import sys
from pathlib import Path

YEARS = (2019, 2020, 2025)
MODES = ("Trucks", "Personal Vehicle Passengers", "Pedestrians")
SHA = "be00e33b295ac9270afffc8c0d71768bd075b4e6d883f819efba1f4d2f1f3a12"


def make(source, output):
    assert hashlib.sha256(source.read_bytes()).hexdigest() == SHA, "BTS snapshot differs"
    keys = {}
    ports = {}
    with source.open(newline="") as input_file:
        for row in csv.DictReader(input_file):
            code, measure = row["port_code"], row["measure"]
            key = code, measure, row["date"][:7]
            assert measure in MODES and key not in keys
            value = int(row["value"])
            assert value >= 0
            keys[key] = value
            info = tuple(row[f] for f in ("port_name", "state", "border"))
            assert ports.setdefault(code, info) == info
    assert len(keys) == 9340 and len(ports) == 115
    output.mkdir(exist_ok=True, parents=True)
    with (output / "monthly.csv").open("w", newline="") as target:
        writer = csv.writer(target, lineterminator="\n")
        writer.writerow(("port_code", "port", "state", "border", "measure", "year", *(f"{m:02}" for m in range(1, 13))))
        for code in sorted(ports):
            for mode in MODES:
                for year in YEARS:
                    months = (keys.get((code, mode, f"{year}-{m:02}"), "") for m in range(1, 13))
                    writer.writerow((code, *ports[code], mode, year, *months))


if __name__ == "__main__":
    make(Path(sys.argv[1]), Path(sys.argv[2]))
