"""Build the Collision Spectrum archive from CERN Open Data record 700 (CC0)."""
import csv
from decimal import Decimal
import hashlib
import math
from pathlib import Path
import sys
import io
import zlib

# 48 uniform-width bins in each view; endpoints in GeV/c².
VIEWS = [(2, 110), (2, 4.4), (8, 12.8), (60, 108)]
N = 48
REFERENCE = (146436, 90862225)
HEADER = "Run Event Type1 E1 px1 py1 pz1 pt1 eta1 phi1 Q1 Type2 E2 px2 py2 pz2 pt2 eta2 phi2 Q2 M".split()


def build(source, output):
    counts = [[[0] * N for _ in range(3)] for _ in VIEWS]
    examples = {}
    keys, duplicates = set(), 0
    totals = [0, 0, 0]
    max_resid = 0
    excluded_examples = 0
    with source.open(newline="") as handle:
        stream = csv.reader(handle)
        assert [x.strip() for x in next(stream)] == HEADER
        for row in stream:
            assert len(row) == len(HEADER)
            run, event = map(int, row[:2])
            assert run > 0 and event > 0
            ident = (run, event)
            duplicates += ident in keys
            keys.add(ident)
            mass = float(row[20])
            fixed_mass = Decimal(row[20])
            assert 2 <= mass <= 110
            assert {row[2], row[11]} <= {"G", "T", "S"} and "G" in (row[2], row[11])
            q1, q2 = int(row[10]), int(row[19])
            assert abs(q1) == abs(q2) == 1
            a, b = [list(map(float, row[i:i + 7])) for i in (3, 12)]
            for p in (a, b):
                assert all(map(math.isfinite, p)) and p[0] > 0 and p[4] > 0
                assert abs(math.hypot(*p[1:3]) - p[4]) < 0.02
            recomputed = math.sqrt(max(0, (a[0] + b[0])**2 - sum((x+y)**2 for x,y in zip(a[1:4], b[1:4]))))
            max_resid = max(max_resid, abs(mass - recomputed))
            excluded_examples += abs(mass - recomputed) > .01
            subsets = 1 + (q1 != q2) + (q1 != q2 and row[2] == row[11] == "G")
            for f in range(subsets):
                totals[f] += 1
            for v, (lo, hi) in enumerate(VIEWS):
                if not (lo <= mass < hi or v == 0 and mass == hi):
                    continue
                step = (hi - lo) / N
                lo_exact, hi_exact = Decimal(str(lo)), Decimal(str(hi))
                bin_idx = min(N - 1, int((fixed_mass - lo_exact) * N / (hi_exact - lo_exact)))
                center = lo + (bin_idx + .5) * step
                angle = math.degrees(math.acos(max(-1., min(1., sum(x*y for x,y in zip(a[1:4], b[1:4])) / math.hypot(*a[1:4]) / math.hypot(*b[1:4])))))
                for f in range(subsets):
                    counts[v][f][bin_idx] += 1
                    if abs(mass - recomputed) > .01:
                        continue
                    # Keep a representative nearest the center, plus the narrowest and
                    # widest examples. In the opening window use CERN's canonical row.
                    for mode, metric in enumerate((abs(mass-center), angle, -angle)):
                        rank = (metric, run, event)
                        if mode == 0 and ident == REFERENCE:
                            rank = (-1000, run, event)
                        name = (v, f, bin_idx, mode)
                        if name not in examples or rank < examples[name][0]:
                            examples[name] = rank, row
    assert totals[0] == 100_000 and len(keys) + duplicates == totals[0]
    assert duplicates == 0
    assert excluded_examples == 149
    assert totals == [100000, 63946, 41798]
    output.mkdir(parents=True, exist_ok=True)
    with (output/"bins.csv").open("w", newline="") as out:
        writer = csv.writer(out, lineterminator="\n")
        for v, view in enumerate(counts):
            for f, bins in enumerate(view):
                writer.writerow((v, f, *bins))
    out = io.StringIO(newline="")
    writer = csv.writer(out, lineterminator="\n")
    for key, (_, row) in sorted(examples.items()):
        writer.writerow((*key, *row))
    (output/"examples.z").write_bytes(zlib.compress(out.getvalue().encode("ascii"), 9))
    print("SHA256", hashlib.sha256(source.read_bytes()).hexdigest())
    print("Rows by filter:", totals, "repeated run/event IDs:", duplicates, "rows withheld from vector examples:", excluded_examples, "max mass residual GeV:", max_resid)
    for (lo,hi), view in zip(VIEWS, counts):
        print(lo,hi, [sum(a) for a in view], [max(a) for a in view], [a.index(max(a)) for a in view])


if __name__ == "__main__":
    build(Path(sys.argv[1]), Path(sys.argv[2]))
