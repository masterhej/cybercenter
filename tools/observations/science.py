"""Historical IPCC report, adjusted float profiles and CALSPEC standards."""

import csv
from datetime import datetime, timedelta
from pathlib import Path

import numpy as np
from astropy.io import fits
from io_data import emit, get, rec
from netCDF4 import Dataset

FIG = "https://dap.ceda.ac.uk/badc/ar6_wg1/data/ch_02/ch2_fig11/v20211207/"
CAT = "https://catalogue.ceda.ac.uk/uuid/b953c9c8b41d4339b2a0a80fdc3cb840/"


def ipcc():
    def columns(file):
        rows = list(
            csv.reader(get(file, FIG + file).read_text(encoding="utf-8").splitlines())
        )
        data = [r for r in rows if r and r[0].isdigit() and len(r[0]) == 4]
        assert [int(r[0]) for r in data] == list(range(1850, 2021))
        return list(zip(*data))

    panel = columns("Figure_2_11c-lower_panel.csv")
    surface = columns("Figure_2_11c-land_and_ocean_time_series.csv")
    series = [
        ("HadCRUT5", panel[1]),
        ("NOAA", panel[2]),
        ("Berkeley", panel[3]),
        ("Kadow", panel[4]),
        ("Land", surface[1]),
        ("Sea surface", surface[2]),
        ("HadCRUT5 lower", panel[6]),
        ("HadCRUT5 upper", panel[7]),
    ]
    rows = [
        (name, "deg C", [float(n) if n else None for n in data])
        for name, data in series
    ]
    note = "AR6 WGI Fig 2.11c / 1850-1900 baseline. Shared observations. Bounds apply only to HadCRUT5."
    for key, name, indexes in [
        ("analyses", "Global analyses", [0, 1, 2, 3]),
        ("components", "Land and ocean", [0, 4, 5]),
        ("bounds", "HadCRUT5 interval", [0, 6, 7]),
    ]:
        yield rec(
            key,
            name,
            "Global",
            "IPCC AR6 / 2021",
            CAT,
            note,
            "Year",
            range(1850, 2021),
            panel[0],
            [rows[i] for i in indexes],
            overlay=True,
        )


def argo():
    regions = [
        "Hawaii",
        "Iceland",
        "Kuroshio",
        "Indian Ocean",
        "Bay of Bengal",
        "Gulf of Mexico",
        "Canaries",
        "Drake Passage",
        "Equatorial Pacific",
        "Samoa",
        "Tasman Sea",
        "Norwegian Sea",
        "Cape of Good Hope",
        "Malta",
        "Gulf Stream",
        "Peru",
    ]
    listing = (
        Path(__file__).with_name("argo.txt").read_text(encoding="utf-8").splitlines()
    )
    for area, line in zip(regions, listing, strict=True):
        file, url = line.split()
        with Dataset(get(file, url)) as f:
            assert f["DATA_MODE"][0] == b"D"
            if f["POSITION_QC"][0] not in [b"1", b"2"] or f["JULD_QC"][0] not in [
                b"1",
                b"2",
            ]:
                continue
            stamp = (datetime(1950, 1, 1) + timedelta(days=float(f["JULD"][0]))).date()
            loc = (f["LATITUDE"][0], f["LONGITUDE"][0])

            def field(name):
                a = f[name + "_ADJUSTED"][0].filled(np.nan)
                mask = np.isin(f[name + "_ADJUSTED_QC"][0].filled(b"9"), [b"1", b"2"])
                return np.where(mask, a, np.nan)

            p = field("PRES")
            idx = np.flatnonzero(np.isfinite(p) & (p >= 0))
            if len(idx) < 3:
                continue
            # Only upcast monotone pressure levels, no synthetic values in a QC hole.
            idx = idx[np.r_[True, np.diff(np.maximum.accumulate(p[idx])) > 0]]
            x = [float(v) for v in p[idx]]
            series = []
            for code, name, unit in [
                ("TEMP", "Temperature", "deg C"),
                ("PSAL", "Salinity", "PSS-78"),
            ]:
                v = field(code)[idx]
                if np.isfinite(v).sum() > 2:
                    series.append(
                        (name, unit, [float(q) if np.isfinite(q) else None for q in v])
                    )
            if not series:
                continue
            pin = url.split("/")[-1][1:-3]
            yield rec(
                pin.replace("_", "-"),
                area,
                str(stamp),
                "Argo / " + pin,
                url,
                "Delayed mode / adjusted QC 1 and 2 only / pressure increases downwards / drifting float",
                "dbar",
                x,
                [f"{y:.2f}" for y in x],
                series,
                loc,
            )


def stars():
    files = {
        "alpha_lyr_stis_012": "Vega",
        "sirius_stis_005": "Sirius",
        "18sco_stis_006": "18 Sco",
        "g191b2b_stiswfcnic_004": "G191-B2B",
        "gd153_stiswfcnic_004": "GD 153",
        "gd71_stiswfcnic_004": "GD 71",
        "sun_reference_stis_002": "Sun",
    }
    for key, title in files.items():
        url = f"https://ssb.stsci.edu/trds/calspec/{key}.fits"
        with fits.open(get(key + ".fits", url)) as f:
            table = f[1]
            assert table.columns.units[:2] == ["ANGSTROMS", "FLAM"]
            d = table.data
            for name, left, right in [
                ("Optical", 3000, 10000),
                ("Infrared", 53000, 300000),
            ]:
                m = (d.WAVELENGTH >= left) & (d.WAVELENGTH <= right)
                if m.sum() < 3:
                    continue
                wave = d.WAVELENGTH[m].astype(float)
                series = []
                for col, lab in [
                    ("FLUX", "Flux density"),
                    ("STATERROR", "Statistical error"),
                    ("SYSERROR", "Systematic error"),
                ]:
                    if col not in table.columns.names:
                        continue
                    # FLAM (erg/s/cm^2/Angstrom) to flux per Hz in Jy.
                    jy = d[col][m].astype(float) * wave**2 * 1e23 / 2.99792458e18
                    valid = (d.DATAQUAL[m] == 1) & np.isfinite(jy)
                    if not valid.any() or np.all(jy[valid] == 0):
                        continue
                    series.append(
                        (
                            lab,
                            "Jy",
                            [float(v) if ok else None for ok, v in zip(valid, jy)],
                        )
                    )
                x = (wave * 1e-4).tolist()
                yield rec(
                    key.split("_stis")[0].replace("_", "-") + "-" + name.lower(),
                    title + " / " + name,
                    "CALSPEC",
                    "STScI / CALSPEC",
                    url,
                    "Reference spectrum includes model extensions. Native sampling. DATAQUAL = 1. Color represents wavelength.",
                    "um",
                    x,
                    [f"{v:.6f}" for v in x],
                    series,
                )


if __name__ == "__main__":
    emit("assessment", ipcc())
    emit("floats", argo())
    emit("standards", stars())
