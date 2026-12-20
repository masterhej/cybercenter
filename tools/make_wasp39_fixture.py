"""Produce selected native WASP-39b transmission bins; never resample them."""
import csv
import re
import sys
from decimal import Decimal as D
from pathlib import Path

import h5py

NIR = [
    ("nirhiss", "nirHiss_transmission_spectrum_R_300_order_1.h5"),
    ("spoon", "supreme-SPOON_transmission_spectrum_R_300_order_1.h5"),
]
WMIN, WMAX = D("1.13"), D("1.65")


def jwst(path):
    with h5py.File(path, "r") as f:
        units = f["header"].attrs
        assert units["units_wavelength"] == units["units_wavelength_err"] == "micron"
        assert units["units_transit_depth"] == units["units_transit_depth_err"] == "ppm"
        columns = [f[f"{name}_order_1"] for name in (
            "wavelength", "wavelength_err", "transit_depth", "transit_depth_err", "quality_flags"
        )]
        for wave, half, depth, error, quality in zip(*columns, strict=True):
            wave, half, depth, error = map(lambda x: D(str(x)), (wave, half, depth, error))
            if wave.is_finite() and WMIN <= wave <= WMAX and quality == 0:
                yield wave, half, depth, error



def hubble(raw):
    # Match exact high-precision author rows to Wakeford 2018 Table 1 G141.
    # The compilation contains several facilities. Do not select by wavelength alone.
    report = (raw / "wakeford-columns.txt").read_text()
    chunk = report.split("– G141 –", 1)[1].split("move common-mode", 1)[0]
    source_rows = [tuple(map(D, m.groups())) for m in re.finditer(
        r"^\s*(1\.\d{4})\s+(0\.\d{4})\s+(0\.\d{5})\s+(\d{3})(?:\s|$)",
        chunk, re.MULTILINE)]
    assert len(source_rows) == 28, len(source_rows)
    with (raw / "WASP-39b_Wakeford_2018_AJ.csv").open(newline="") as f:
        rows = [tuple(map(D, row)) for row in list(csv.reader(f))[1:] if row]
    for center, total_width, ratio, error in source_rows:
        matches = [r for r in rows if abs(r[0] - center) <= D(".00015")]
        assert len(matches) == 1, (center, matches)
        wave, half_width, radius, radius_error = matches[0]
        assert abs(total_width - 2 * half_width) <= D(".00015")
        assert abs(radius - ratio) <= D(".00005"), (center, radius, ratio)
        assert abs(radius_error * 10**6 - error) <= D("10.0")
        yield wave, half_width, radius**2 * 10**6, 2 * radius * radius_error * 10**6


def build(raw, output):
    items = [(key, sorted(jwst(raw/name))) for key, name in NIR]
    items.append(("hubble", sorted(hubble(raw))))
    with output.open("w", newline="") as dest:
        writer = csv.writer(dest, lineterminator="\n")
        writer.writerow(("series", "center_um", "half_width_um", "depth_ppm", "reported_error_ppm"))
        for key, rows in items:
            assert len({r[0] for r in rows}) == len(rows) and len(rows) > 25
            for wave, half, depth, error in rows:
                assert all(n.is_finite() and n > 0 for n in (wave, half, depth, error))
                assert WMIN <= wave <= WMAX and half < D(".015") and 20000 < depth < 23000
                writer.writerow((key, f"{wave:.8f}", f"{half:.8f}", f"{depth:.6f}", f"{error:.6f}"))
            nearest = [min(rows, key=lambda r: abs(r[0] - D(t))) for t in ("1.2782", "1.4006")]
            print(key, len(rows), [(round(a, 8), round(c, 2), round(d, 2)) for a,_,c,d in nearest])


if __name__ == "__main__":
    build(Path(sys.argv[1]), Path(sys.argv[2]))
