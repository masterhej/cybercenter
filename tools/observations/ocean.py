"""Pacific wave records at native sample times. No resampling across instruments."""

import gzip
import html
import itertools
import re
from datetime import UTC, datetime, timedelta

import numpy as np
from hydro import dates
from io_data import emit, get, rec
from netCDF4 import Dataset

REPORT = "https://www.ncei.noaa.gov/products/natural-hazards/tsunamis-earthquakes-volcanoes/tsunamis/recent-significant-events/kamchatka-jul-2025-tsunami-dart-summary"
START = datetime(2025, 7, 29, 22)
END = datetime(2025, 7, 31, 12)


def tsunami():
    index = get("dartindex", REPORT).read_text(encoding="utf-8")
    urls = {
        re.search(r"/(?:dart|c)(\d+)_", u)[1]: u
        for u in re.findall('https[^"]+txt', index)
        if "kamchatka/" in u
    }
    locs = re.findall(
        r"<td>([0-9]+)</td>\s*<td>([^<]*)</td>\s*<td>([^<]*)</td>\s*<td>([^<]*)</td>",
        index,
    )
    seen = set()
    for code, name, lat, lon in sorted(locs, key=lambda r: r[0] != "46407"):
        if code in seen or code not in urls:
            continue
        seen.add(code)
        buoy = len(code) == 5
        url = urls[code]
        points = {}
        for line in get("d" + code, url).read_text(encoding="utf-8").splitlines():
            a = line.split()
            if len(a) < 10:
                continue
            time = datetime(*map(int, a[1:7]))
            if not START <= time <= END:
                continue
            raw, tide, value = map(float, a[7:10])
            if abs(raw - tide - value) > 0.00021 or abs(value) > 15:
                continue
            sample = (value, raw, tide)
            # Event and background transmissions can disagree at a mode switch.
            points[time] = (
                (None, None, None)
                if time in points and points[time] != sample
                else sample
            )
        if len(points) < 15:
            continue
        # A long interruption is represented by a null slot, not a line.
        times = sorted(points)
        for prev, cur in itertools.pairwise(times):
            if (cur - prev).total_seconds() > (900 if buoy else 360):
                points[prev + (cur - prev) / 2] = (None, None, None)
        times = sorted(points)
        fields = [
            ("Residual", "m"),
            ("Water column" if buoy else "Gauge", "m"),
            ("Tide fit", "m"),
        ]
        tracks = [
            (n, u, [points[t][j] for t in times]) for j, (n, u) in enumerate(fields)
        ]
        label = " ".join(html.unescape(name).split())
        lat, lon = map(html.unescape, (lat, lon))
        if float(lon) > 180:
            lon = float(lon) - 360
        note = "Kamchatka / July 2025. Residual = measured minus fitted tide. Native UTC intervals. Independent station zeros."
        yield rec(
            "n" + code,
            ("DART " + code if buoy else label),
            label if buoy else "Coast",
            "NOAA NCEI / " + code,
            url,
            note,
            "UTC",
            [(t - START).total_seconds() for t in times],
            [t.strftime("%m-%d %H:%M:%S") for t in times],
            tracks,
            (lat, lon),
        )


def bottom():
    url = "https://www.ngdc.noaa.gov/thredds/fileServer/dart_bpr/rawdata/46404/46404_20250524to20251030.nc"
    with Dataset(get("dartbpr", url)) as d:
        x = d["time"][:]
        seconds = START.replace(tzinfo=UTC).timestamp()
        idx = np.flatnonzero(
            (x >= seconds) & (x <= seconds + (END - START).total_seconds())
        )
        t = (x[idx] - seconds).astype(float).tolist()
        tracks = []
        for k, n, u in [
            ("seafloor_pressure_abs_raw", "Pressure", "dbar"),
            ("temperature", "Temperature", "K"),
        ]:
            data = d[k][0, idx]
            if data.count() < 20:
                continue
            tracks.append(
                (n, u, [float(v) if not np.ma.is_masked(v) else None for v in data])
            )
        if tracks:
            yield rec(
                "bpr-46404",
                "46404 recorder",
                "Recovered",
                "NOAA NCEI BPR",
                url,
                "Raw bottom measurements in native units. Compare time, not amplitude, with the processed residual.",
                "UTC",
                t,
                [(START + timedelta(seconds=v)).strftime("%m-%d %H:%M:%S") for v in t],
                tracks,
                (d["lat"][0], d["lon"][0]),
            )


def compass():
    base = "https://www.ndbc.noaa.gov/data/historical/"
    blocks = []
    freq = None
    for j, (folder, suffix) in enumerate(
        zip(["swden", "swdir", "swdir2", "swr1", "swr2"], "wdijk")
    ):
        url = base + folder + "/46035" + suffix + "2024.txt.gz"
        with gzip.open(get("nd" + str(j), url)) as f:
            axis = [float(i) for i in f.readline().split()[5:]]
            block = np.loadtxt(f)
        if blocks:
            assert axis == freq and np.array_equal(block[:, :5], blocks[0][:, :5])
        blocks.append(block)
        freq = axis
    # Require positive spectral density and valid moments. Keep the highest
    # density spectrum from each UTC week, no averaging of wrapped angles.
    best = {}
    for i, row in enumerate(blocks[0]):
        t = datetime(*map(int, row[:5]))
        score = max(row[5:])
        if score >= 999 or score <= 0:
            continue
        k = t.isocalendar().week
        if k not in best or score > best[k][0]:
            best[k] = (score, i, t)
    for _, i, t in sorted(best.values(), reverse=True):
        tracks = []
        for j, (name, unit) in enumerate(
            [
                ("Density", "m2/Hz"),
                ("Mean from", "deg"),
                ("Principal", "deg"),
                ("R1", "x 0.01"),
                ("R2", "x 0.01"),
            ]
        ):
            row = blocks[j][i, 5:]
            valid = (row >= 0) & (row < [999, 360, 360, 101, 101][j])
            tracks.append(
                (name, unit, [float(n) if ok else None for n, ok in zip(row, valid)])
            )
        note = "NDBC 46035 / North up, degrees clockwise. Mean and principal directions at selected frequency. R1/R2 in hundredths."
        yield rec(
            "ndbc-" + t.strftime("%Y%m%d%H%M"),
            "Bering / " + t.strftime("%Y-%m-%d %H:%M"),
            "UTC",
            "NOAA NDBC",
            base + "swden/46035w2024.txt.gz",
            note,
            "Hz",
            freq,
            [str(v) for v in freq],
            tracks,
            (57.034, -177.468),
            shape="Compass",
        )


def reefs():
    files = {
        "coral": "gbr_central",
        "gbrn": "gbr_northern",
        "gbrs": "gbr_southern",
        "hawreef": "hawaii",
        "prreef": "puerto_rico",
        "flreef": "florida_keys",
    }
    days = dates(datetime(2020, 1, 1), datetime(2026, 1, 1))
    for key, area in files.items():
        url = "https://coralreefwatch.noaa.gov/product/vs/data/" + area + ".txt"
        lines = get(key, url).read_text(encoding="utf-8").splitlines()
        data = {}
        for line in lines:
            row = line.split()
            if len(row) != 10 or not row[0].isdigit():
                continue
            stamp = datetime(*map(int, row[:3]))
            data[stamp] = list(map(float, row))
        fields = []
        for j, n, u in [
            (8, "Heat stress", "deg C wk"),
            (9, "7d alert code", "code"),
            (5, "HotSpot SST", "deg C"),
            (6, "SST anomaly", "deg C"),
            (7, "HotSpot", "deg C"),
        ]:
            v = [
                data[t][j] if t in data and -20 < data[t][j] < 70 else None
                for t in days
            ]
            assert sum(x is not None for x in v) > 2000
            fields.append((n, u, v))
        title = lines[1].strip()
        note = "Seven-day maximum code 0 none, 1 watch, 2 warning, 3-7 alert levels 1-5. Satellite heat stress, no coral counts."
        yield rec(
            area,
            title,
            "Regional",
            "NOAA Coral Reef Watch",
            url,
            note,
            "Date",
            range(len(days)),
            [str(d.date()) for d in days],
            fields,
            (lines[7], lines[4]),
        )


if __name__ == "__main__":
    emit("compass", compass())
    emit("reefs", reefs())
    emit("wavefront", list(tsunami()) + list(bottom()))
