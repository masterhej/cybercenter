"""Offline unit tests for tools/observations/climate_records.py."""

import importlib.util
import sys
import tempfile
import types
import unittest
from datetime import date
from pathlib import Path
from unittest import mock
from zipfile import ZipFile

import climate_records
import horizon_books
import pack


def _validate_group(group, rows):
    shape = horizon_books.HORIZON[group][0]
    for row in rows:
        candidate = {**row, "shape": shape}
        pack.validate(candidate)


def _ocean_dat(header, start, end, fn, *, with_se=True):
    lines = [header]
    for y in range(start, end + 1):
        val, se = fn(y)
        if with_se:
            lines.append(f"{y}.500 {val} {se} 0.0 0.0 0.0 0.0")
        else:
            lines.append(f"{y}.500 {val} 0.0 0.0 0.0")
    return "\n".join(lines) + "\n"


def _write_glacier_zip(path, codes, *, prefix=""):
    header = (
        "year,area_km2,mwe,mwe_sigma,mwe_cumsum,gt,gt_sigma,"
        "gt_cumsum,gt_cumsum_sigma,mmsle,mmsle_sigma,mmsle_cumsum,mmsle_cumsum_sigma"
    )
    with ZipFile(path, "w") as zf:
        g_rows = [
            header,
            "1975,700000,-0.1,0.2,-0.1,-70,140,-70,140,0.2,0.4,0.2,0.4",
            "1976,700000,-0.2,0.2,-0.3,-140,140,-210,200,0.4,0.4,0.6,0.6",
            "1977,699000,,0.2,-0.3,-100,130,-310,240,0.3,0.4,0.9,0.7",
            "1978,698000,-0.4,0.3,-0.7,-280,210,-590,320,0.8,0.6,1.7,0.9",
        ]
        zf.writestr(f"{prefix}global.csv", "\ufeff" + "\n".join(g_rows) + "\n")
        for i, code in enumerate(codes):
            rows = [
                header,
                f"1976,10000,-0.{i % 5 + 1},0.1,-0.1,-{i + 10},5,-{i + 10},5,0.1,0.02,0.1,0.02",
                f"1977,9990,-0.{i % 5 + 2},0.1,-0.3,-{i + 15},6,-{i + 25},8,0.12,0.02,0.22,0.03",
            ]
            zf.writestr(f"{prefix}region/{code}.csv", "\n".join(rows) + "\n")


class _FakeVar:
    def __init__(self, data, **attrs):
        self._data = data
        self.shape = data.shape
        for key, value in attrs.items():
            setattr(self, key, value)

    def __getitem__(self, item):
        return self._data[item]


class _FakeDataset:
    def __init__(self, variables):
        self._variables = variables

    def __getitem__(self, key):
        return self._variables[key]

    def __enter__(self):
        return self

    def __exit__(self, *_):
        return False


class ClimateRecordsTests(unittest.TestCase):
    def test_ocean_heat_parses_four_basins_and_masks_pre_2005(self):
        with tempfile.TemporaryDirectory() as tmp:
            tmp_path = Path(tmp)
            urls = []

            def fake_get(name, url):
                urls.append(url)
                p = tmp_path / name
                if name.startswith("ohc-700m-"):
                    text = _ocean_dat(
                        "YEAR WO WOse NH NHse SH SHse",
                        1954,
                        2026,
                        lambda y: (
                            ("-999.999", "1.5")
                            if y == 1960
                            else ("NaN", "1.5")
                            if y == 1961
                            else (f"{(y - 1980) * 0.5:.3f}", "1.700")
                        ),
                    )
                elif name.startswith("ohc-2000m-"):
                    text = _ocean_dat(
                        "YEAR WO WOse NH NHse SH SHse",
                        2004,
                        2025,
                        lambda y: (f"{(y - 2000) * 1.2:.3f}", "2.100"),
                    )
                elif name.startswith("ocean-t-700m-"):
                    text = _ocean_dat(
                        "YEAR WO WOse NH NHse SH SHse",
                        1955,
                        2025,
                        lambda y: (f"{(y - 1990) * 0.01:.3f}", "0.020"),
                        with_se=False,
                    )
                else:
                    text = _ocean_dat(
                        "YEAR WO WOse NH NHse SH SHse",
                        2004,
                        2025,
                        lambda y: (f"{(y - 2005) * 0.002:.4f}", "0.001"),
                        with_se=False,
                    )
                p.write_text(text, encoding="utf-8")
                return p

            with mock.patch.object(climate_records, "get", side_effect=fake_get):
                rows = climate_records.ocean_heat()

        self.assertEqual([r["id"] for r in rows], ["world", "atlantic", "pacific", "indian"])
        self.assertEqual(len(urls), 16)
        self.assertTrue(all("pentad" not in u.lower() for u in urls))
        _validate_group("ocean_heat", rows)
        for detail in (rows[0]["note"], horizon_books.HORIZON["ocean_heat"][2]):
            self.assertIn("salinity start in 2005", detail)
            self.assertIn("non-additive", detail)
        for row in rows:
            self.assertNotIn("lat", row)
            self.assertNotIn("lon", row)
            self.assertNotIn("overlay", row)
            self.assertEqual(row["x"], list(range(1955, 2026)))
            self.assertEqual(
                [(s["name"], s["unit"]) for s in row["series"]],
                [
                    ("0-700 m heat anom", "10^22 J"),
                    ("0-700 m SE", "10^22 J"),
                    ("0-2000 m heat anom", "10^22 J"),
                    ("0-2000 m SE", "10^22 J"),
                    ("0-700 m temp anom", "deg C"),
                    ("0-700 m salt anom", "PSS"),
                ],
            )
            h700 = row["series"][0]["values"]
            h2000 = row["series"][2]["values"]
            se2000 = row["series"][3]["values"]
            salt = row["series"][5]["values"]
            self.assertIsNone(h700[1960 - 1955])
            self.assertIsNone(h700[1961 - 1955])
            self.assertTrue(all(v is None for v in h2000[:50]))
            self.assertTrue(all(v is None for v in se2000[:50]))
            self.assertTrue(all(v is None for v in salt[:50]))
            self.assertEqual((h2000[50], se2000[50], salt[50]), (6.0, 2.1, 0.0))

    def test_ocean_table_rejects_duplicate_year(self):
        text = "YEAR WO WOse\n1955.500 1.0 0.5\n1955.500 2.0 0.5\n"
        with self.assertRaises(ValueError):
            climate_records.parse_ocean_table(text)

    def test_glacier_regions_parses_global_and_all_19_regions(self):
        codes = list(climate_records.RGI_REGIONS)
        with tempfile.TemporaryDirectory() as tmp:
            zip_path = Path(tmp) / "wgms-amce-2026-02-10.zip"
            _write_glacier_zip(zip_path, codes)
            with mock.patch.object(climate_records, "get", return_value=zip_path):
                rows = climate_records.glacier_regions()

        self.assertEqual(len(rows), 21)
        self.assertEqual(rows[0]["id"], "global")
        expected_ids = [f"rgi-{c.lower()}" for c in sorted(codes)]
        self.assertEqual([r["id"] for r in rows[1:]], expected_ids)
        _validate_group("glacier_regions", rows)
        for detail in (rows[0]["note"], horizon_books.HORIZON["glacier_regions"][2]):
            self.assertIn("NH Oct-Sep", detail)
            self.assertIn("SH Apr-Mar", detail)
            self.assertIn("WGMS FoG 2026-02-10", detail)
        self.assertEqual(rows[0]["x"], [1976, 1977, 1978])
        self.assertIsNone(rows[0]["series"][2]["values"][1])
        for row in rows:
            self.assertNotIn("lat", row)
            self.assertNotIn("lon", row)
            self.assertNotIn("overlay", row)
            self.assertEqual(
                [(s["name"], s["unit"]) for s in row["series"]],
                [
                    ("Mass change", "Gt"),
                    ("Mass sigma", "Gt"),
                    ("Specific balance", "m w.e."),
                    ("Balance sigma", "m w.e."),
                ],
            )
            self.assertTrue(all("mmsle" not in s["name"].lower() for s in row["series"]))

    def test_glacier_zip_rejects_missing_or_unknown_regions(self):
        with tempfile.TemporaryDirectory() as tmp:
            partial = Path(tmp) / "partial.zip"
            _write_glacier_zip(partial, ["ALA", "CEU"], prefix="wgms/")
            rows = climate_records.parse_glacier_zip(partial)
            self.assertEqual([r["id"] for r in rows], ["global", "rgi-ala", "rgi-ceu"])
            with self.assertRaises(ValueError):
                climate_records.parse_glacier_zip(partial, expect_all_regions=True)
            unknown = Path(tmp) / "unknown.zip"
            _write_glacier_zip(unknown, ["ZZZ"])
            with self.assertRaises(ValueError):
                climate_records.parse_glacier_zip(unknown)

    def test_snow_cover_builder_preserves_gaps_and_seasons_contract(self):
        missing = {
            (1968, 7),
            *((1969, m) for m in range(6, 11)),
            *((1971, m) for m in range(7, 10)),
        }
        samples = {key: {} for key, _, _ in climate_records.SNOW_REGIONS}
        for y in range(1967, 2026):
            for m in range(1, 13):
                if (y, m) in missing:
                    if (y, m) == (1968, 7):
                        for key in samples:
                            samples[key][(y, m)] = [10.0, 10.5]
                    continue
                samples["nh-land"][(y, m)] = [20.1236, 20.1236, 20.1238, 20.1238]
                samples["eurasia"][(y, m)] = [12.0, 12.2, 12.4]
                samples["north-america"][(y, m)] = [8.0, 8.1, 8.2]
        rows = climate_records.build_snow_cover_records(samples)
        _validate_group("snow_cover", rows)
        for detail in (rows[0]["note"], horizon_books.HORIZON["snow_cover"][2]):
            self.assertIn("weekly CDR grids", detail)
            self.assertIn("daily IMS", detail)
            self.assertIn("include Greenland", detail)
        self.assertEqual(
            [r["id"] for r in rows], ["nh-land", "eurasia", "north-america"]
        )
        for row in rows:
            self.assertEqual(len(row["x"]), 708)
            self.assertEqual(row["x"], list(range(1967 * 12, 2026 * 12)))
            self.assertEqual(row["labels"][0], "1967-01")
            self.assertEqual(row["labels"][-1], "2025-12")
            self.assertEqual(len(row["series"]), 1)
            self.assertEqual(row["series"][0]["name"], "Extent")
            self.assertEqual(row["series"][0]["unit"], "M km2")
            self.assertNotIn("lat", row)
            self.assertNotIn("lon", row)
            by_label = dict(zip(row["labels"], row["series"][0]["values"], strict=True))
            for y, m in missing:
                self.assertIsNone(by_label[f"{y}-{m:02d}"])
        self.assertEqual(rows[0]["series"][0]["values"][0], 20.124)

    def test_parse_days_origin(self):
        self.assertEqual(
            climate_records._parse_days_origin("days since 1966-10-03 00:00:00"),
            date(1966, 10, 3),
        )
        with self.assertRaises(ValueError):
            climate_records._parse_days_origin("hours since 1966-10-03")

    def test_common_era_builder_enforces_shared_scale_and_bounds(self):
        years = list(range(1, 2001))
        rows = []
        for method, place_id in climate_records.PAGES2K_METHODS:
            med = [None if y == 100 else round(-0.2 + y * 0.0001, 3) for y in years]
            lo = [None if v is None else round(v - 0.3, 3) for v in med]
            hi = [None if v is None else round(v + 0.3, 3) for v in med]
            rows.append(
                climate_records.build_common_era_record(
                    method, place_id, years, med, lo, hi
                )
            )
        _validate_group("common_era", rows)
        for detail in (rows[0]["note"], horizon_books.HORIZON["common_era"][2]):
            self.assertIn("LMRv2.1", detail)
            self.assertIn("May-April", detail)
            self.assertIn("April-March", detail)
        self.assertEqual(
            [r["id"] for r in rows],
            ["lmr-v2-1", "bhm", "da", "cps", "oie", "pai", "pcr", "m08"],
        )
        for row in rows:
            self.assertTrue(row["overlay"])
            self.assertNotIn("lat", row)
            self.assertNotIn("lon", row)
            self.assertEqual(row["x"], years)
            self.assertEqual(row["labels"][0], "1")
            self.assertEqual(row["labels"][-1], "2000")
            self.assertEqual(
                [(s["name"], s["unit"]) for s in row["series"]],
                [
                    ("Median", "deg C"),
                    ("2.5th pct", "deg C"),
                    ("97.5th pct", "deg C"),
                ],
            )
            self.assertIsNone(row["series"][0]["values"][99])
        with self.assertRaises(ValueError):
            climate_records.build_common_era_record(
                "BHM", "bhm", [1, 2], [0.5, 0.0], [0.6, -0.2], [0.9, 0.2]
            )

    def test_deep_time_parses_miller_and_stern_lisiecki(self):
        miller_tsv = (
            "\ufeff/* DATA DESCRIPTION:\nCitation: Miller et al. 2020\n*/\n"
            "Age [ka BP]\tSea lev rel [m]\n"
            "0\t0.0\n"
            "20\t-120.5\n"
            "20\t-120.5\n"
            "10\t-40.2\n"
            "30\t\n"
        )
        basin_headers = "\t".join(
            f"d18O [per mil] ({name})\tPoints [#] ({name})\tstd e [+-] ({name})"
            for _, name, _ in climate_records.STERN_BASINS
        )
        row_0 = "0\t" + "\t".join(
            f"{3.2 + i * 0.1:.2f}\t{10 + i}\t{0.05 + i * 0.01:.2f}" for i in range(7)
        )
        row_10 = "10\t" + "\t".join(
            f"{3.8 + i * 0.1:.2f}\t{12 + i}\t{0.06 + i * 0.01:.2f}" for i in range(7)
        )
        row_20_vals = []
        for i in range(7):
            if i == 6:
                row_20_vals.extend(["", "", ""])
            else:
                row_20_vals.extend([f"{4.5 + i * 0.1:.2f}", str(8 + i), "0.09"])
        row_20 = "20\t" + "\t".join(row_20_vals)
        stern_tsv = (
            "/* DATA DESCRIPTION:\nCitation: Stern & Lisiecki 2018\n*/\n"
            f"Age [ka BP]\t{basin_headers}\n{row_10}\n{row_0}\n{row_20}\n"
        )
        with tempfile.TemporaryDirectory() as tmp:
            miller_path = Path(tmp) / "miller.tsv"
            stern_path = Path(tmp) / "stern.tsv"
            miller_path.write_text(miller_tsv, encoding="utf-8")
            stern_path.write_text(stern_tsv, encoding="utf-8")
            lookup = {
                "pangaea-923139.tsv": miller_path,
                "pangaea-891137.tsv": stern_path,
            }
            with mock.patch.object(
                climate_records, "get", side_effect=lambda name, _url: lookup[name]
            ):
                rows = climate_records.deep_time()

        self.assertEqual(len(rows), 8)
        _validate_group("deep_time", rows)
        for detail in (rows[1]["note"], horizon_books.HORIZON["deep_time"][2]):
            self.assertIn("overlapping age windows", detail)
            self.assertIn("pointwise SE", detail)
            self.assertIn("chronology uncertainty", detail)
        miller = rows[0]
        self.assertEqual(miller["id"], "miller-2020-sea-level")
        self.assertEqual(miller["axis"], "ka BP")
        self.assertEqual(miller["x"], [-20.0, -10.0, 0.0])
        self.assertEqual(miller["labels"], ["20", "10", "0"])
        self.assertEqual(miller["series"][0]["values"], [-120.5, -40.2, 0.0])
        for row in rows[1:]:
            self.assertEqual(row["axis"], "ka BP")
            self.assertNotIn("overlay", row)
            self.assertNotIn("lat", row)
            self.assertNotIn("lon", row)
            self.assertEqual(
                [(s["name"], s["unit"]) for s in row["series"]],
                [
                    ("Benthic d18O", "per mil"),
                    ("Std error", "per mil"),
                    ("Points", "count"),
                ],
            )
            self.assertTrue(all(not lbl.startswith("-") for lbl in row["labels"]))
        deep_ind = rows[-1]
        self.assertEqual(deep_ind["x"], [-10.0, 0.0])
        self.assertEqual(deep_ind["series"][1]["values"][1], 0.11)
        self.assertEqual(deep_ind["series"][2]["values"][1], 16)

    def test_deep_time_rejects_conflicting_duplicate_age(self):
        tsv = "*/\nAge [ka BP]\tSea lev rel [m]\n10\t-40.0\n10\t-41.0\n"
        with self.assertRaises(ValueError):
            climate_records.parse_miller_2020(tsv)

    def test_stern_lisiecki_accepts_unicode_delta_headers_and_rejects_malformed(self):
        row_0 = "0\t" + "\t".join(
            f"{3.2 + i * 0.1:.2f}\t{10 + i}\t{0.05 + i * 0.01:.2f}" for i in range(7)
        )
        row_10 = "10\t" + "\t".join(
            f"{3.8 + i * 0.1:.2f}\t{12 + i}\t{0.06 + i * 0.01:.2f}" for i in range(7)
        )
        for token in ("\u03b418O [\u2030]", "\u03b418o [\u2030]"):
            with self.subTest(token=token):
                basin_headers = "\t".join(
                    f"{token} ({name})\tPoints [#] ({name})\tstd e [\u00b1] ({name})"
                    for _, name, _ in climate_records.STERN_BASINS
                )
                stern_tsv = (
                    "/* DATA DESCRIPTION:\nCitation: Stern & Lisiecki 2018\n*/\n"
                    f"Age [ka BP]\t{basin_headers}\n{row_10}\n{row_0}\n"
                )
                rows = climate_records.parse_stern_lisiecki_2018(stern_tsv)
                self.assertEqual(len(rows), 7)
                _validate_group("deep_time", rows)
                self.assertEqual(
                    [r["id"] for r in rows],
                    [place_id for place_id, _, _ in climate_records.STERN_BASINS],
                )
                self.assertEqual(rows[0]["x"], [-10.0, 0.0])
                self.assertEqual(rows[0]["labels"], ["10", "0"])
                self.assertEqual(rows[0]["series"][0]["values"], [3.8, 3.2])
                self.assertEqual(rows[0]["series"][1]["values"], [0.06, 0.05])
                self.assertEqual(rows[0]["series"][2]["values"], [12, 10])

        bad_headers = (
            ("d13C [\u2030]", "Points [#]", "std e [\u00b1]"),
            ("\u03b418O [\u2030]", "Count [#]", "std e [\u00b1]"),
            ("\u03b418O [\u2030]", "Points [#]", "err [\u00b1]"),
        )
        for bad_triple in bad_headers:
            with self.subTest(bad_triple=bad_triple):
                cols = [
                    f"{bad_triple[0]} ({name})\t{bad_triple[1]} ({name})\t{bad_triple[2]} ({name})"
                    if i == 0
                    else f"\u03b418O [\u2030] ({name})\tPoints [#] ({name})\tstd e [\u00b1] ({name})"
                    for i, (_, name, _) in enumerate(climate_records.STERN_BASINS)
                ]
                bad_tsv = "*/\nAge [ka BP]\t" + "\t".join(cols) + f"\n{row_0}\n"
                with self.assertRaises(ValueError):
                    climate_records.parse_stern_lisiecki_2018(bad_tsv)

    def test_horizon_books_shapes_match_contract(self):
        self.assertIn("W/S steps regions.", horizon_books.HORIZON["snow_cover"][2])
        expected = {
            "ocean_heat": "Signal",
            "glacier_regions": "Signal",
            "snow_cover": "Seasons",
            "common_era": "Signal",
            "deep_time": "Signal",
        }
        for key, shape in expected.items():
            self.assertEqual(horizon_books.HORIZON[key][0], shape)

    @unittest.skipUnless(
        importlib.util.find_spec("numpy") is not None, "numpy not installed"
    )
    def test_snow_cover_with_mock_netcdf(self):
        import numpy as np

        origin = date(1966, 10, 3)
        days = []
        frames = []
        for y in range(1967, 2026):
            for m in range(1, 13):
                for d in (4, 11, 18, 25):
                    days.append((date(y, m, d) - origin).days)
                    if (y, m) == (1968, 7):
                        frames.append(np.ma.masked_all((2, 2), dtype=np.int8))
                    else:
                        data = np.array([[1, 0], [1, 1]], dtype=np.int8)
                        frames.append(np.ma.array(data, mask=False))
        days.append((date(2026, 1, 5) - origin).days)
        frames.append(np.ma.array(np.ones((2, 2), dtype=np.int8), mask=False))

        variables = {
            "time": _FakeVar(
                np.array(days, dtype=np.int32), units="days since 1966-10-03"
            ),
            "land": _FakeVar(np.array([[1, 1], [1, 0]], dtype=np.int8)),
            "area": _FakeVar(np.full((2, 2), 2_000_000.0, dtype=np.float64)),
            "longitude": _FakeVar(np.array([[-20.0, 10.0], [30.0, 40.0]])),
            "snow_cover_extent": _FakeVar(np.ma.stack(frames)),
        }
        fake_nc = types.SimpleNamespace(Dataset=lambda _path: _FakeDataset(variables))
        with (
            mock.patch.dict(sys.modules, {"netCDF4": fake_nc}),
            mock.patch.object(
                climate_records, "get", return_value=Path("unused-snow.nc")
            ),
        ):
            rows = climate_records.snow_cover()

        _validate_group("snow_cover", rows)
        by_id = {r["id"]: r for r in rows}
        self.assertEqual(by_id["nh-land"]["series"][0]["values"][0], 4.0)
        self.assertEqual(by_id["eurasia"]["series"][0]["values"][0], 2.0)
        self.assertEqual(by_id["north-america"]["series"][0]["values"][0], 2.0)
        jul_1968 = by_id["nh-land"]["labels"].index("1968-07")
        self.assertIsNone(by_id["nh-land"]["series"][0]["values"][jul_1968])

    @unittest.skipUnless(
        importlib.util.find_spec("numpy") is not None, "numpy not installed"
    )
    def test_common_era_with_mock_netcdf(self):
        import numpy as np

        variables = {"year": _FakeVar(np.arange(1, 2001, dtype=np.int32))}
        for idx, (method, _) in enumerate(climate_records.PAGES2K_METHODS):
            arr = np.tile(np.linspace(-0.5, 0.5, 11), (2000, 1)) + idx * 0.01
            arr[49, :] = np.nan
            arr[10, 0] = np.inf
            variables[method] = _FakeVar(arr)
        fake_nc = types.SimpleNamespace(Dataset=lambda _path: _FakeDataset(variables))
        with (
            mock.patch.dict(sys.modules, {"netCDF4": fake_nc}),
            mock.patch.object(
                climate_records, "get", return_value=Path("unused-pages2k.nc")
            ),
        ):
            rows = climate_records.common_era()

        _validate_group("common_era", rows)
        self.assertEqual(len(rows), 8)
        self.assertIsNone(rows[0]["series"][0]["values"][49])
        self.assertEqual(rows[0]["series"][0]["values"][0], 0.0)
        self.assertEqual(rows[0]["series"][1]["values"][0], -0.475)
        self.assertEqual(rows[0]["series"][2]["values"][0], 0.475)
