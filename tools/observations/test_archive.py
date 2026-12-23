"""Offline checks for the observation archive and its input manifest."""

import json
import math
import struct
import sys
import tempfile
import unittest
from pathlib import Path
from unittest.mock import Mock, patch

import io_data
import pack
import traffic
from annual import YEARS, AnnualArchive


def example():
    return io_data.rec(
        "sample",
        "Gauge",
        "Region",
        "Provider",
        "https://example.org/series",
        "Reported levels",
        "Year",
        [2020, 2021, 2022],
        ["2020", "2021", "2022"],
        [("Height", "m", [0, None, 5])],
        shape="Signal",
    )


class ArchiveTests(unittest.TestCase):
    def test_annual_values_and_flags_use_the_same_year_and_economy_order(self):
        archive = AnnualArchive(["USA", "FRA"], 0)
        supported = archive.add_series(
            "Visits",
            {("FRA", YEARS[0]): (0, "E"), ("WLD", YEARS[-1]): (17, "A")},
        )
        self.assertEqual(supported, {"FRA", "WLD"})
        values = [v for (v,) in struct.iter_unpack("<d", archive.values)]
        self.assertEqual(len(values), 3 * len(YEARS))
        self.assertEqual(len(archive.flags), len(values))
        self.assertTrue(math.isnan(values[0]))
        self.assertEqual(archive.flags[0], ord(" "))
        self.assertEqual((values[len(YEARS)], archive.flags[len(YEARS)]), (0, ord("E")))
        self.assertEqual((values[-1], archive.flags[-1]), (17, ord("A")))

    def test_invalid_flags_cannot_shift_the_rest_of_the_archive(self):
        archive = AnnualArchive(["USA"], 0)
        with self.assertRaisesRegex(ValueError, "Unknown flag"):
            archive.add_series("Visits", {("USA", YEARS[0]): (9, "AA")})
        self.assertEqual(len(archive.flags), 0)

    def test_reader_requires_ordered_axes_and_numeric_measurements(self):
        row = example()
        pack.validate(row)
        for axis in ([1, 1, 2], [0, True, 2], [0, 2**53, 2**53 + 1]):
            with self.subTest(axis=axis), self.assertRaisesRegex(ValueError, "axis"):
                pack.validate(dict(row, x=axis))
        for values in ([1, None, None], [True, 2, 3], [1, 2, float("nan")]):
            row["series"][0]["values"] = values
            with (
                self.subTest(values=values),
                self.assertRaisesRegex(ValueError, "Height"),
            ):
                pack.validate(row)

    def test_points_must_fit_the_rust_geometry_types(self):
        row = example()
        row.update(shape="Fault", points=[[1, 2, 3, 255]] * 3)
        pack.validate(row)
        for point in (
            [1e100, 0, 0, 0],
            [0, 1, 2, 1.5],
            [0, 1, 2, True],
            [0, 1, 2, 256],
        ):
            row["points"][0] = point
            with (
                self.subTest(point=point),
                self.assertRaisesRegex(ValueError, "point 0"),
            ):
                pack.validate(row)

    def test_missing_or_unregistered_groups_cannot_reuse_stale_outputs(self):
        expected = set(pack.sources)
        pack.check_groups(expected)
        with self.assertRaisesRegex(ValueError, "energy"):
            pack.check_groups(expected - {"energy"})
        with self.assertRaisesRegex(ValueError, "unknown"):
            pack.check_groups(expected | {"unknown"})

    def test_a_second_builder_cannot_overwrite_an_emitted_group(self):
        with (
            patch.object(io_data, "EMITTED", {"energy"}),
            self.assertRaisesRegex(ValueError, "energy"),
        ):
            io_data.emit("energy", [example()])

    def test_finnish_port_inputs_are_independent_of_download_cache(self):
        table = {"id": ["port"], "dimension": {"port": {}}, "value": [42]}
        requests = Mock()
        response = requests.post.return_value
        response.content = json.dumps(table).encode()
        with tempfile.TemporaryDirectory() as directory:
            cache = Path(directory)
            (cache / "finn").write_text('{"variables": []}')
            with (
                patch.object(io_data, "CACHE", cache),
                patch.object(traffic, "CACHE", cache),
                patch.object(io_data, "INPUTS", set()),
                patch.dict(sys.modules, requests=requests),
            ):
                for _ in range(2):
                    io_data.INPUTS.clear()
                    self.assertEqual(traffic.finnish_port_table(), table)
                    self.assertEqual(io_data.INPUTS, {cache / "finn.json"})
                requests.post.assert_called_once()


if __name__ == "__main__":
    unittest.main()
