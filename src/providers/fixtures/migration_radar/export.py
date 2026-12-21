"""Generate fixtures from Aloft CSV v1.0 daily archives and NOAA ETOPO 2022."""
import csv
from datetime import datetime, timezone
from math import isfinite
from pathlib import Path
import struct
import sys
import zlib

SITES = ("deeis", "frbor", "nldhl", "bewid")
NIGHT = (2, 4)
BINS = range(800, 2800, 200)
TIMES = range(0, 12 * 3600, 15 * 60)
raw, topo, out = map(Path, sys.argv[1:])

def num(v):
    v = v.strip()
    return float(v) if v not in ("", "NA") else float("nan")

dataset = bytearray()
for d in NIGHT:
    start = datetime(2016, 10, d, 18, tzinfo=timezone.utc)
    for site in SITES:
        scans = {}
        for day in (d, d + 1):
            with (raw / f"{site}-{day:02}.csv").open() as f:
                for row in csv.DictReader(f):
                    assert row.get("height_reference", "sea") == "sea"
                    assert abs(num(row["rcs"]) - 11) < 1e-9
                    seconds = int((datetime.fromisoformat(row["datetime"]) - start).total_seconds())
                    height = int(row["height"])
                    if not 0 <= seconds < 12 * 3600 or height not in BINS:
                        continue
                    scan = scans.setdefault(seconds, {})
                    assert height not in scan
                    scan[height] = row
        for time in TIMES:
            second = min(scans, key=lambda s: (abs(s - time), s))
            exists = abs(second - time) <= 450
            dataset.extend(struct.pack("<H", second if exists else 65535))
            for h in BINS:
                row = scans[second].get(h) if exists else None
                if row is None:
                    dataset.extend(struct.pack("<HHH", 65535, 65535, 65535))
                    continue
                density, speed, bearing = (num(row[k]) for k in ("dens", "ff", "dd"))
                # The angular coverage flag applies to the velocity fit, not to density.
                valid_motion = row["gap"].strip() == "FALSE" and density > 0 and isfinite(speed) and isfinite(bearing)
                dd = round(bearing * 10) % 3600 if valid_motion else 65535
                ff = round(speed * 100) if valid_motion else 65535
                dens = round(density * 10) if isfinite(density) and density >= 0 else 65535
                assert 0 <= dens <= 65535 and 0 <= ff <= 65535
                dataset.extend(struct.pack("<HHH", dens, ff, dd))
(out / "observations.z").write_bytes(zlib.compress(dataset, 9))
with topo.open() as f:
    r = csv.reader(f)
    assert next(r) == ["latitude", "longitude", "z"]
    next(r)
    points = [(float(a), float(b), round(float(z))) for a,b,z in r]
    lat = sorted({p[0] for p in points})
    lon = sorted({p[1] for p in points})
    assert len(points) == len(lat)*len(lon)
    assert [(a,b) for a,b,_ in points] == [(a,b) for a in lat for b in lon]
    print("ETOPO bounds", len(lon), len(lat), lon[0], lon[-1], lat[0], lat[-1])
    top = [h for _,_,h in points]
    (out / "relief.z").write_bytes(zlib.compress(struct.pack(f"<{len(top)}h", *top), 9))
