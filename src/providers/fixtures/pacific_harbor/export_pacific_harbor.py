#!/usr/bin/env python3
"""Freeze NOAA CO-OPS/NCEI 2025-07-30 minutes and an ETOPO 2022 Hawaii crop."""
import argparse
import csv
import statistics
from decimal import Decimal
from pathlib import Path
from struct import pack

IDS = (1611400, 1612340, 1615680, 1617760)
NODATA = -32768

def waves(src, out):
    released = []
    baseline = []
    for sid in IDS:
        obs = {}
        for line in (src / f"hawaii-{sid}.txt").read_text().splitlines():
            f = line.split()
            if f[1:4] != ["2025", "7", "30"]:
                continue
            assert len(f) == 10
            hours, minutes, seconds = map(int, f[4:7])
            index = hours * 60 + minutes
            assert index not in obs and seconds == 0
            raw, tide, res = map(Decimal, f[7:10])
            if any(abs(q) >= 100 for q in (raw, tide, res)):
                obs[index] = NODATA
            else:
                assert abs(raw - tide - res) <= Decimal("0.0001")
                obs[index] = int(res * 10000)
                assert NODATA < obs[index] <= 32767
        assert len(obs) == 1440
        baseline.append(int(2 * statistics.median(obs[i] for i in range(240) if obs[i] != NODATA)))
        released.extend(obs[i] for i in range(1440))
        print(sid, "baseline x20000:", baseline[-1],
              "missing minutes:", [i for i,d in obs.items() if d == NODATA])
    (out / "hawaii-residual.i16le").write_bytes(pack(f"<{len(released)}h", *released))
    (out / "baseline.i32le").write_bytes(pack("<4i", *baseline))

def relief(src, out):
    with (src / "etopo.csv").open(newline="") as f:
        reader = csv.reader(f)
        assert next(reader) == ["latitude","longitude","z"]
        next(reader)
        rows = [(float(y),float(x),float(z)) for y,x,z in reader]
    ys = sorted(set(y for y,_,_ in rows))
    xs = sorted(set(x for _,x,_ in rows))
    assert len(rows) == len(ys)*len(xs)
    grid = {(y,x):z for y,x,z in rows}
    vals = [round(grid[y,x]) for y in reversed(ys) for x in xs]
    (out / "hawaii-etopo.i16le").write_bytes(pack(f"<{len(vals)}h", *vals))
    print("relief:", len(xs),len(ys), "W/E/S/N:",xs[0],xs[-1],ys[0],ys[-1],"limits:",min(vals),max(vals))

def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("input",type=Path)
    parser.add_argument("output",type=Path)
    args = parser.parse_args()
    args.output.mkdir(parents=True,exist_ok=True)
    waves(args.input,args.output)
    relief(args.input,args.output)

if __name__ == "__main__":
    main()
