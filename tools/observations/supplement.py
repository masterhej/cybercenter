"""Instrument-specific measurements with explicit calibration and reference checks."""

import gzip
import zipfile
import zlib
from collections import defaultdict
from datetime import UTC, datetime, timedelta

import numpy as np
from io_data import CACHE, cached, emit, get, rec, remember
from netCDF4 import Dataset, num2date

ZIP = "https://www.sciencebase.gov/catalog/file/get/5a74c1fce4b00f54eb1c828f?f=__disk__0b%2Fbf%2F9e%2F0bbf9eb5966daa50ea8a227f107d307d6642fb80"


def file_for(name):
    from inflate64 import Inflater

    path = CACHE / name
    if not path.exists():
        # Only the consumed members belong in the manifest.
        with zipfile.ZipFile(cached("cce1", ZIP, timeout=1800)) as f:
            info = f.getinfo(name)
            if info.compress_type == 9:
                import struct

                f.fp.seek(info.header_offset)
                header = struct.unpack("<4s5H3I2H", f.fp.read(30))
                f.fp.seek(header[-2] + header[-1], 1)
                data = Inflater().inflate(f.fp.read(info.compress_size))
            else:
                data = f.read(info)
            assert zlib.crc32(data) == info.CRC
            path.write_bytes(data)
    return remember(path)


def mooring():
    for phase in ["A", "C"]:
        tracks = []
        for suffix, kind in [
            ("01tu", "Trb_980"),
            ("05tu" if phase == "A" else "06tu", "Trb_980"),
            ("02pt", "T_28"),
            ("08aqd" if phase == "A" else "10aqd", "u_1205"),
        ]:
            name = "CCE15M1" + phase + suffix + ".nc"
            with Dataset(file_for(name)) as d:
                assert d["time"].units == "True Julian Day"
                a = np.asarray(d["time"][:], dtype=np.float64)
                t = (a - 2440588) * 86400 + np.asarray(
                    d["time2"][:], dtype=np.float64
                ) * 0.001
                clock = (t // 3600).astype(int)
                height = int(d.initial_instrument_height)
                v = d[kind]
                y = v[:].astype(float).filled(np.nan).reshape(len(t), -1)[:, 0]
                if kind == "u_1205":
                    assert v.units == "cm/s"
                    z = (
                        d["v_1206"][:]
                        .astype(float)
                        .filled(np.nan)
                        .reshape(len(t), -1)[:, 0]
                    )
                    y = np.hypot(y, z) * 0.01
                    title = "Speed / bin 1"
                    unit = "m/s"
                else:
                    title = (
                        "Turbidity" if kind == "Trb_980" else "Temp"
                    ) + f" / {height} m"
                    unit = v.units
                loc = float(d["lat"][0]), float(d["lon"][0])
                ok = np.isfinite(y) & (np.abs(y) < 1e12)
                bins = defaultdict(list)
                for i, n in zip(clock[ok], y[ok]):
                    bins[i].append(n)
                tracks.append(
                    (
                        title,
                        unit,
                        {i: float(round(np.mean(a), 5)) for i, a in bins.items()},
                    )
                )
        first = max(min(t) for _, _, t in tracks)
        last = min(max(t) for _, _, t in tracks)
        hours = range(first, last + 1)
        t = [datetime.fromtimestamp(h * 3600, UTC) for h in hours]
        note = "Hourly means. Heights above bed. Speed at first bin of 10 m ADCP. No inferred flow direction."
        yield rec(
            "ms1" + phase,
            "Monterey / MS1 " + phase,
            str(t[0].year),
            "USGS CCE15",
            "https://doi.org/10.5066/F7FT8J7Q",
            note,
            "UTC",
            hours,
            [i.strftime("%Y-%m-%d %Hh") for i in t],
            [(name, u, [a.get(i) for i in hours]) for name, u, a in tracks],
            loc,
        )


def byron():
    for item in [
        "by0 https://thredds.aodn.org.au/thredds/fileServer/Department_of_Planning_and_Environment-New_South_Wales/WAVE-BUOYS/DELAYED/WAVE-SPECTRA/BYRON/NSW_20240201_BYRON_DM_WAVE-SPECTRA_END-20240529.nc",
        "by1 https://thredds.aodn.org.au/thredds/fileServer/Department_of_Planning_and_Environment-New_South_Wales/WAVE-BUOYS/DELAYED/WAVE-SPECTRA/BYRON/NSW_20240529_BYRON_DM_WAVE-SPECTRA_END-20240723.nc",
        "by2 https://thredds.aodn.org.au/thredds/fileServer/Department_of_Planning_and_Environment-New_South_Wales/WAVE-BUOYS/DELAYED/WAVE-SPECTRA/BYRON/NSW_20250122_BYRON_DM_WAVE-SPECTRA_END-20250313.nc",
    ]:
        fn, url = item.split()
        with Dataset(get(fn, url)) as d:
            axis = d["FREQUENCY"][:].astype(float)
            assert all(
                d[k].dimensions == ("FREQUENCY", "TIME")
                for k in ("A1", "A2", "B1", "B2", "ENERGY")
            )
            t = num2date(d["TIME"][:], d["TIME"].units)
            indexes = [
                i for i, stamp in enumerate(t) if stamp.hour == 0 and stamp.minute == 0
            ]
            for i in indexes[::7]:
                # Source magnitude and units are ambiguous. Retain only relative
                # spectral shape and dimensionless concentration from the moments.
                energy, a, b, c, e = [
                    d[k][:, i].astype(float).filled(np.nan)
                    for k in ["ENERGY", "A1", "B1", "A2", "B2"]
                ]
                if not np.isfinite(energy).all() or min(energy) < 0 or max(energy) == 0:
                    continue
                title = t[i].strftime("%Y-%m-%d")

                def moment(x, y):
                    return [
                        round(float(n), 5) if 0 <= n <= 1 else None
                        for n in np.hypot(x, y)
                    ]

                tracks = [
                    ("Shape", "% peak", np.round(energy / max(energy) * 100, 4)),
                    ("R1", "ratio", moment(a, b)),
                    ("R2", "ratio", moment(c, e)),
                ]
                note = "Byron Bay / 00 UTC. Energy relative to this scan's peak. No absolute energy or direction inferred."
                yield rec(
                    title,
                    "Byron Bay / " + title,
                    "NSW",
                    "DCCEEW / AODN",
                    url,
                    note,
                    "Hz",
                    axis,
                    [f"{v:.5f}" for v in axis],
                    tracks,
                    shape="Prism",
                )


def atmosphere():
    url = "https://geodesy.unr.edu/gps_timeseries/IGS20/trop/JPLM/JPLM.2026.trop.zip"
    with zipfile.ZipFile(get("gpstrop", url)) as z:
        for key in sorted(z.namelist()):
            day = key.split(".")[2]
            if int(day) > 311 or int(day) % 14 != 0:
                continue
            data = gzip.decompress(z.read(key)).decode()
            lines = (
                data.split("+TROP/SOLUTION")[1].split("-TROP/SOLUTION")[0].splitlines()
            )
            table = {}
            for line in lines:
                if line.strip().startswith("JPLM"):
                    fields = line.split()
                    table[int(fields[1].split(":")[-1])] = list(map(float, fields[2:]))
            if len(table) < 240:
                continue
            x = range(0, 86400, 300)
            fields = [
                (0, "Zenith delay", "mm"),
                (1, "Formal sigma", "mm"),
                (2, "Wet delay", "mm"),
                (7, "Water vapor", "kg/m2"),
                (9, "Mean temp", "K"),
            ]
            tracks = [
                (
                    n,
                    u,
                    [
                        table[i][j] if i in table and abs(table[i][j]) < 9999 else None
                        for i in x
                    ],
                )
                for j, n, u in fields
            ]
            date = datetime(2026, 1, 1) + timedelta(days=int(day) - 1)
            yield rec(
                "trop-" + day,
                "JPLM / " + str(date.date()),
                "California",
                "NGL / SINEX TRO",
                url,
                "Native five-minute epochs, seconds of day. Atmospheric delay, independent of station displacement.",
                "s",
                x,
                [str(i) for i in x],
                tracks,
            )


if __name__ == "__main__":
    emit("mooring", mooring())
    emit("byron", byron())
    emit("trop", atmosphere())
