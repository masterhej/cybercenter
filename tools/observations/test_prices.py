"""Offline unit tests for tools/observations/prices.py."""

import csv
import io
import math
import re
import struct
import tempfile
import unittest
import zlib
from pathlib import Path
from zipfile import ZipFile, ZipInfo

import prices
from annual import YEARS
from io_data import FIXTURES

EXPECTED_SERIES = [
    ("PA.NUS.GDP.PLI", "GDP-PLI", False),
    ("PA.NUS.PRVT.PLI", "HH-PLI", False),
    ("NY.GDP.PCAP.PP.KD", "GDP-PPP", False),
    ("NY.GNP.PCAP.PP.KD", "GNI-PPP", False),
    ("NY.GDP.DEFL.KD.ZG", "Deflat", True),
]
CAVEAT_TERMS = (
    "US=100",
    "constant 2021 international dollars",
    "December 2026 WDI",
    "annual % change in the local-currency implicit GDP deflator",
    "Both PLIs lack WLD throughout 1990-2025",
    "GNI-PPP lacks it in 1990 and 2025",
    "equal-weight median of reporting economies",
)


def write_wdi_zip(
    path,
    codes,
    *,
    date_time=(2026, 12, 18, 0, 0, 0),
    licenses=None,
    omit_series=(),
    values=None,
):
    licenses = licenses or {}
    omit_series = set(omit_series)
    values = values or {}

    series_buf = io.StringIO(newline="")
    series_writer = csv.writer(series_buf, lineterminator="\n")
    series_writer.writerow(["Series Code", "Indicator Name", "Source", "License Type"])
    for code in codes:
        if code in omit_series:
            continue
        series_writer.writerow(
            [
                code,
                f"Name for {code}",
                f"World Bank\nSource for {code}",
                licenses.get(code, "CC BY-4.0"),
            ]
        )

    csv_buf = io.StringIO(newline="")
    csv_writer = csv.writer(csv_buf, lineterminator="\n")
    csv_writer.writerow(["Country Code", "Indicator Code", *(str(y) for y in YEARS)])
    grouped = {}
    for (code, country, year), val in values.items():
        grouped.setdefault((code, country), {})[year] = val
    for (code, country), by_year in grouped.items():
        row = [country, code] + [
            "" if y not in by_year else str(by_year[y]) for y in YEARS
        ]
        csv_writer.writerow(row)

    with ZipFile(path, "w") as archive:
        archive.writestr(
            ZipInfo("WDISeries.csv", date_time=date_time),
            series_buf.getvalue().encode("utf-8"),
        )
        archive.writestr(
            ZipInfo("WDICSV.csv", date_time=date_time),
            csv_buf.getvalue().encode("utf-8"),
        )


class PricesTests(unittest.TestCase):
    def test_group_contract_and_short_labels(self):
        key, default, caveat, entries = prices.parse_price_group()
        self.assertEqual(key, "PRICES")
        self.assertEqual(default, "CHE")
        for term in CAVEAT_TERMS:
            self.assertIn(term, caveat)
        self.assertEqual(
            [(code, short, is_signed) for code, short, is_signed, *_ in entries],
            EXPECTED_SERIES,
        )
        for _, short, *_ in entries:
            self.assertLessEqual(len(short), 7)

        bad_spec = (
            "@PRICES CHE\n"
            "Caveat.\n"
            "AA.BB.CC TOOLONG8 | Label | unit\n"
        )
        with self.assertRaisesRegex(ValueError, "TOOLONG8"):
            prices.parse_price_group(bad_spec)

    def test_used_wdi_codes_covers_all_prior_chunks(self):
        docs_codes, tourism_codes, indicator_codes = prices.prior_wdi_chunks()
        self.assertEqual(len(docs_codes), 104)
        self.assertEqual(len(tourism_codes), 6)
        self.assertEqual(len(indicator_codes), 84)
        self.assertEqual(len(indicator_codes), len(set(indicator_codes)))
        self.assertFalse(set(docs_codes) & set(tourism_codes))
        self.assertFalse(set(docs_codes) & set(indicator_codes))
        self.assertFalse(set(tourism_codes) & set(indicator_codes))
        self.assertIn("NY.GDP.PCAP.CD", docs_codes)
        self.assertIn("ST.INT.ARVL", tourism_codes)
        self.assertIn("SI.POV.GINI", indicator_codes)

        prior = prices.used_wdi_codes()
        self.assertEqual(len(prior), 194)
        price_codes = [code for code, *_ in prices.parse_price_group()[3]]
        prices.check_no_duplicates(price_codes, prior)

        with tempfile.TemporaryDirectory() as tmp:
            custom_md = Path(tmp) / "docs.md"
            custom_md.write_text(
                "See `AB.CDE.FG1` and https://data.worldbank.org/indicator/XY.Z12.34 "
                "(ignore `flags.z` and `v1.2.3`).\n",
                encoding="utf-8",
            )
            extracted = prices.used_wdi_codes(custom_md)
            self.assertTrue(
                {"AB.CDE.FG1", "XY.Z12.34", "ST.INT.ARVL", "SI.POV.GINI"} <= extracted
            )
            self.assertNotIn("flags.z", extracted)
            self.assertNotIn("v1.2.3", extracted)

    def test_check_no_duplicates_rejects_repeats_and_cross_chunk_overlaps(self):
        prior = prices.used_wdi_codes()
        cases = [
            (["PA.NUS.GDP.PLI", "PA.NUS.GDP.PLI"], "PA.NUS.GDP.PLI"),
            (["NY.GDP.PCAP.CD"], "NY.GDP.PCAP.CD"),
            (["ST.INT.ARVL"], "ST.INT.ARVL"),
            (["SI.POV.GINI"], "SI.POV.GINI"),
        ]
        for codes, offending in cases:
            with self.subTest(offending=offending):
                with self.assertRaisesRegex(ValueError, re.escape(offending)):
                    prices.check_no_duplicates(codes, prior)

    def test_build_checks_edition_date_and_license(self):
        codes = [code for code, *_ in EXPECTED_SERIES]
        sample_values = {("PA.NUS.GDP.PLI", "CHE", 2024): 120.0}
        with tempfile.TemporaryDirectory() as tmp:
            tmp_path = Path(tmp)
            out = tmp_path / "out"

            bad_date = tmp_path / "bad-date.zip"
            write_wdi_zip(
                bad_date,
                codes,
                date_time=(2026, 12, 16, 0, 0, 0),
                values=sample_values,
            )
            with self.assertRaisesRegex(ValueError, "WDI edition changed"):
                prices.build(zip_path=bad_date, out=out)

            bad_license = tmp_path / "bad-license.zip"
            write_wdi_zip(
                bad_license,
                codes,
                licenses={"PA.NUS.GDP.PLI": "CC BY-NC-4.0"},
                values=sample_values,
            )
            with self.assertRaisesRegex(ValueError, "Missing or unlicensed"):
                prices.build(zip_path=bad_license, out=out)

            missing = tmp_path / "missing.zip"
            write_wdi_zip(
                missing,
                codes,
                omit_series=("NY.GDP.DEFL.KD.ZG",),
                values=sample_values,
            )
            with self.assertRaisesRegex(ValueError, "Missing or unlicensed"):
                prices.build(zip_path=missing, out=out)

    def test_prior_flags_len_and_build_outputs_align(self):
        world_inc = (FIXTURES / "atlas/world.inc").read_text(encoding="utf-8")
        economies = re.findall(r'^\s*economy!\("([A-Z0-9]+)"', world_inc, re.MULTILINE)
        stride = (len(economies) + 1) * len(YEARS)
        annual_len = (
            len(zlib.decompress((FIXTURES / "atlas/annual.z").read_bytes())) // 8
        )
        flags_len = len(
            zlib.decompress((FIXTURES / "observations/flags.z").read_bytes())
        )
        ind_flags_len = len(
            zlib.decompress(
                (FIXTURES / "observations/indicators-flags.z").read_bytes()
            )
        )
        self.assertEqual(prices.prior_flags_len(FIXTURES), flags_len + ind_flags_len)
        self.assertEqual(annual_len + flags_len + ind_flags_len, 1_710_864)

        codes = [code for code, *_ in EXPECTED_SERIES]
        values = {
            ("PA.NUS.GDP.PLI", "CHE", 2024): 123.4,
            ("PA.NUS.GDP.PLI", "USA", 2024): 100.0,
            ("PA.NUS.GDP.PLI", "WLD", 2024): 78.5,
            ("PA.NUS.PRVT.PLI", "CHE", 2024): 135.2,
            ("NY.GDP.PCAP.PP.KD", "CHE", 2024): 84000.0,
            ("NY.GNP.PCAP.PP.KD", "USA", 2024): 76000.0,
            ("NY.GDP.DEFL.KD.ZG", "CHE", 2024): -1.25,
        }
        with tempfile.TemporaryDirectory() as tmp:
            tmp_path = Path(tmp)
            zip_path = tmp_path / "atlas-wdi-20261218.zip"
            out = tmp_path / "out"
            write_wdi_zip(zip_path, codes, values=values)

            prices.build(zip_path=zip_path, out=out)

            for name in ("prices.inc", "prices.z", "prices-flags.z", "horizon-series.md"):
                self.assertTrue((out / name).is_file(), name)

            inc = (out / "prices.inc").read_text(encoding="utf-8")
            self.assertIn("pub(super) const PRICES: Group = {", inc)
            self.assertIn("const SITES: [usize;2] = [", inc)
            self.assertIn("#[cfg(test)]\nconst PRICE_GROUPS: &[Group] = &[PRICES];", inc)
            self.assertNotIn("const PRICES: &[Group]", inc)

            metrics = re.findall(
                r'Metric \{ label:"([^"]+)",short:"([^"]+)",unit:"([^"]+)",signed:(true|false),offset:(\d+) \}',
                inc,
            )
            self.assertEqual(len(metrics), 5)
            self.assertEqual(
                [short for _, short, *_ in metrics],
                [short for _, short, _ in EXPECTED_SERIES],
            )
            self.assertEqual(
                [signed == "true" for _, _, _, signed, _ in metrics],
                [is_signed for _, _, is_signed in EXPECTED_SERIES],
            )
            offsets = [int(offset) for *_, offset in metrics]
            self.assertEqual(offsets, [1_710_864 + i * stride for i in range(5)])
            for _, short, *_ in metrics:
                self.assertLessEqual(len(short), 7)

            raw_vals = zlib.decompress((out / "prices.z").read_bytes())
            raw_flags = zlib.decompress((out / "prices-flags.z").read_bytes())
            self.assertEqual(len(raw_vals), 5 * stride * 8)
            self.assertEqual(len(raw_flags), 5 * stride)
            self.assertEqual(set(raw_flags), {ord(" ")})

            vals = struct.unpack(f"<{len(raw_vals) // 8}d", raw_vals)
            che = economies.index("CHE")
            usa = economies.index("USA")
            wld = len(economies)
            y2024 = 2024 - 1990
            y2023 = 2023 - 1990
            self.assertAlmostEqual(vals[0 * stride + che * len(YEARS) + y2024], 123.4)
            self.assertAlmostEqual(vals[0 * stride + usa * len(YEARS) + y2024], 100.0)
            self.assertAlmostEqual(vals[0 * stride + wld * len(YEARS) + y2024], 78.5)
            self.assertTrue(math.isnan(vals[0 * stride + che * len(YEARS) + y2023]))
            self.assertAlmostEqual(vals[4 * stride + che * len(YEARS) + y2024], -1.25)

            total_values = annual_len + flags_len + ind_flags_len + len(vals)
            total_flags = flags_len + ind_flags_len + len(raw_flags)
            self.assertEqual(
                offsets[0] - (total_values - total_flags),
                flags_len + ind_flags_len,
            )

            md = (out / "horizon-series.md").read_text(encoding="utf-8")
            self.assertIn("CC BY 4.0", md)
            self.assertIn(prices.parse_price_group()[2], md)
            self.assertIn("World Bank Source for PA.NUS.GDP.PLI", md)
            self.assertTrue(md.endswith("\n"))
            for code, *_ in EXPECTED_SERIES:
                self.assertIn(f"`{code}`", md)
                self.assertIn(f"https://data.worldbank.org/indicator/{code}", md)


if __name__ == "__main__":
    unittest.main()
