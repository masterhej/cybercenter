"""Export observed daily North America-frame NGL solutions, with no imputation."""
from csv import writer
from datetime import date, timedelta
from decimal import Decimal as D
from pathlib import Path
from statistics import mean
import sys

SITES = ["NANO", "ALBH", "SEDR", "NEAH"]
EPOCH = date(1858, 11, 17)
START = date(1999, 7, 1)
END = date(1999, 10, 15)
EARLY = (date(1999, 8, 1), date(1999, 8, 7))
LATE = (date(1999, 9, 17), date(1999, 9, 23))


def read(path, site):
    rows = {}
    with path.open() as f:
        h = next(f).split()
        assert h[0:4] == ["site", "YYMMMDD", "yyyy.yyyy", "__MJD"]
        assert h[7:13] == ["_e0(m)", "__east(m)", "____n0(m)", "_north(m)", "u0(m)", "____up(m)"]
        assert h[14:17] == ["sig_e(m)", "sig_n(m)", "sig_u(m)"]
        for line in f:
            r = line.split()
            when = EPOCH + timedelta(days=int(r[3]))
            if not START <= when <= END:
                continue
            assert r[0] == site and when not in rows
            absolute = tuple(D(r[i]) + D(r[i + 1]) for i in (7, 9, 11))
            sigma = tuple(D(x) * 1000 for x in r[14:17])
            assert all(x.is_finite() for x in (*absolute, *sigma))
            assert all(s > 0 for s in sigma)
            rows[when] = absolute, sigma
    return rows


def export(raw, out, station_ids=SITES):
    sites = {s: read(raw / f"{s}.NA.tenv3", s) for s in station_ids}
    joint = set.intersection(*(set(rows) for rows in sites.values()))
    early = sorted(d for d in joint if EARLY[0] <= d <= EARLY[1])
    late = sorted(d for d in joint if LATE[0] <= d <= LATE[1])
    assert early and late
    print("Shared early", *(d.isoformat() for d in early))
    print("Shared late", *(d.isoformat() for d in late))
    with out.open("w", newline="") as f:
        w = writer(f, lineterminator="\n")
        w.writerow(["site", "date", "comparison", "east_mm", "north_mm", "up_mm", "formal_e_mm", "formal_n_mm", "formal_u_mm"])
        for site, data in sites.items():
            baseline = tuple(mean(data[d][0][i] for d in early) for i in range(3))
            print(site, len(data), [round((mean(data[d][0][i] for d in late)-b)*1000,4) for i,b in enumerate(baseline)])
            for day in sorted(data):
                c = "A" if day in early else "B" if day in late else ""
                absolute, sigma = data[day]
                relative = tuple((x - b) * 1000 for x,b in zip(absolute,baseline))
                w.writerow([site, day.isoformat(), c, *(f"{x:.6f}" for x in relative), *(f"{x:.3f}" for x in sigma)])


if __name__ == "__main__":
    export(Path(sys.argv[1]), Path(sys.argv[2]))
