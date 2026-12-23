"""Source-model centers, paired LOS acquisitions, GPS and pressure."""

import gzip
import math
import re
import sys
import zipfile
from datetime import UTC, datetime, timedelta

import numpy as np
from io_data import emit, get, rec
from scipy.interpolate import RegularGridInterpolator

FSP = "https://earthquake.usgs.gov/product/finite-fault/"
SOURCES = [
    ("seis", "Pazarcik", "Türkiye / 2023", "us6000jllz_1/us/1676951251912/"),
    ("kaik", "Kaikoura", "New Zealand / 2016", "us1000778i/us/1539813034137/"),
    ("mand", "Mandalay", "Myanmar / 2025", "us7000pn9s_1/us/1766012962527/"),
    ("kam", "Kamchatka", "Russia / 2025", "us6000qw60_1/us/1763589364802/"),
]


def faults():
    for code, title, region, uri in SOURCES:
        url = FSP + uri + "complete_inversion.fsp"
        data = get(code, url).read_text(encoding="utf-8")
        segments = re.split(r"^% SEGMENT # ", data, flags=re.MULTILINE)[1:]
        assert len(segments) == int(re.search(r"Nsg\s*=\s*(\d+)", data)[1]) > 1
        points = []
        labels = []
        rows = []
        for j, seg in enumerate(segments):
            table = [
                [float(n) for n in line.split()]
                for line in seg.splitlines()[1:]
                if line.strip() and not line.startswith("%")
            ]
            assert len(table) == int(re.search(r"Nsbfs\s*=\s*(\d+)", seg)[1])
            # Some FSP headers describe the first center as the top depth.
            # Use each point's published center and east/north coordinates directly.
            for i, row in enumerate(table):
                lat, lon, x, y, z, slip, _, _, _, _ = row
                assert -90 < lat < 90 and z >= 0 and slip >= 0
                points.append((x, y, z, j))
                labels.append(f"P{j + 1} / {i + 1}  {lat:.3f} {lon:.3f}")
                rows.append(row)
        fields = [
            (5, "Slip", "m"),
            (4, "Depth", "km"),
            (7, "Rupture time", "s"),
            (8, "Rise time", "s"),
            (6, "Rake", "deg"),
        ]
        note = f"{len(segments)} modeled planes / exact subfault centers. Depth positive down. Horizontal east and north in km."
        yield rec(
            code,
            title,
            region,
            "USGS finite fault",
            url,
            note,
            "Cell",
            range(len(rows)),
            labels,
            [(n, u, [r[k] for r in rows]) for k, n, u in fields],
            shape="Fault",
            points=points,
        )


def noto():
    base = FSP + "us6000m0xl_1/us/1704922177476/"
    grid = np.loadtxt(get("noto", base + "surface_deformation.disp"))
    x, y = np.unique(grid[:, 0]), np.unique(grid[:, 1])
    assert len(x) * len(y) == len(grid)
    values = grid[np.lexsort((grid[:, 0], grid[:, 1])), 3:6].reshape(len(y), len(x), 3)
    project = RegularGridInterpolator((y, x), values, bounds_error=True)
    url = base + "resampled_interferograms.zip"
    with zipfile.ZipFile(get("interfero.zip", url)) as z:
        for path in z.namelist():
            a = np.loadtxt(z.open(path))
            assert np.allclose(np.linalg.norm(a[:, 3:6], axis=1), 1, atol=0.002)
            a = a[np.argsort(a[:, 1])]
            model = (project(a[:, [1, 0]]) * a[:, 3:6]).sum(axis=1)
            labels = [f"{lat:.4f} N {lon:.4f} E" for lon, lat in a[:, :2]]
            note = "ALOS-2 / toward satellite negative. Bilinear USGS model projected onto look vector. No ramp removed."
            key = path.split("-")[-1].split("_")[0]
            yield rec(
                key,
                "Noto / " + key,
                "Japan",
                "USGS / " + path[6:23],
                url,
                note,
                "Point",
                range(len(a)),
                labels,
                [
                    ("InSAR", "m", a[:, 2]),
                    ("Model", "m", model.round(6)),
                    ("Observed - model", "m", (a[:, 2] - model).round(6)),
                ],
                overlay=True,
                shape="Radar",
                points=[
                    ((x - 137) * 88.9, (y - 37) * 111.2, 0.0, 0) for x, y in a[:, :2]
                ],
            )


def pavlof():
    yield from array_window(False)
    yield from array_window(True)


def array_window(earlier):
    sys.path.insert(0, "tools")
    from make_kilauea_pressure_fixture import UTCDateTime, extract

    start = UTCDateTime("2022-02-24T17:44:25") - (960 if earlier else 0)
    fmt = "%Y-%m-%dT%H:%M:%S"
    suffix = "0" if earlier else ""
    series = []
    base = "https://service.iris.edu/fdsnws/"
    for k in ["PN7A", "PS1A", "PS4A", "PVV", "HAG", "PV6A"]:
        query = f"net=AV&sta={k}&loc=--&cha=BDF&starttime={start.strftime(fmt)}&endtime={(start + 960).strftime(fmt)}"
        wave = get("p" + suffix + k, base + "dataselect/1/query?" + query)
        meta = get(
            "x" + suffix + k, base + "station/1/query?" + query + "&level=response"
        )
        _, v = extract(wave, meta, "AV." + k + "..BDF", start, 50)
        series.append((k, "Pa", [round(n, 8) if np.isfinite(n) else None for n in v]))
    times = [(start + 10 * i).strftime("%H:%M:%S") for i in range(96)]
    note = "24 Feb 2022 / 10 s RMS windows from 50 Hz pressure. Instrument response removed, 0.5-12 Hz."
    yield rec(
        "av-20220224-pre" if earlier else "av-20220224",
        "Pavlof / 17:28 UTC" if earlier else "Pavlof / 17:44 UTC",
        "Alaska",
        "AV / EarthScope",
        "https://doi.org/10.1016/j.jvolgeores.2025.108465",
        note,
        "UTC",
        range(-960, 0, 10) if earlier else range(0, 960, 10),
        times,
        series,
        overlay=True,
    )


def gps():
    url = "https://geodesy.unr.edu/gps_timeseries/IGS20/rapids_5min/kenv/JPLM/JPLM.2026.kenv.zip"
    with zipfile.ZipFile(get("usgps", url)) as z:
        for name in sorted(z.namelist()):
            day = name.split(".")[2]
            if not 296 <= int(day) <= 353:
                continue
            values = {}
            for line in gzip.decompress(z.read(name)).decode().splitlines()[1:]:
                fields = line.split()
                if not fields:
                    continue
                assert len(fields) == 17 and fields[0] == "JPLM"
                # File epoch is GPS time. GPS-UTC was 18 s across this subset.
                stamp = datetime(*map(int, fields[3:6]), tzinfo=UTC) + timedelta(
                    seconds=int(fields[7]) - 18
                )
                assert stamp not in values
                values[stamp] = list(map(float, fields[11:17]))
            if len(values) < 240:
                continue
            start = datetime(2026, 1, 1, tzinfo=UTC) + timedelta(
                days=int(day) - 1, seconds=-18
            )
            times = [start + timedelta(seconds=i * 300) for i in range(288)]
            assert set(values).issubset(times)
            series = []
            for j, field in enumerate(
                ["East", "North", "Up", "East sigma", "North sigma", "Up sigma"]
            ):
                series.append(
                    (
                        field,
                        "mm",
                        [
                            round(values[t][j] * 1000, 4)
                            if t in values and math.isfinite(values[t][j])
                            else None
                            for t in times
                        ],
                    )
                )
            yield rec(
                "jplm-" + day,
                "JPLM / GPS day " + day,
                "California",
                "NGL IGS20 rapid",
                url,
                "5 min position minus daily mean. UTC = GPS time minus 18 s. Formal sigmas are separate.",
                "UTC",
                range(288),
                [t.strftime("%Y-%m-%d %H:%M:%S") for t in times],
                series,
            )


if __name__ == "__main__":
    for k, f in [("array", pavlof), ("planes", faults), ("noto", noto), ("gps", gps)]:
        emit(k, f())
