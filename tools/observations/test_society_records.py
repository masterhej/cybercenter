"""Offline unit tests for tools/observations/society_records.py."""

import json
import tempfile
import unittest
from pathlib import Path
from unittest import mock

import civic
import pack
import society_records
from horizon_books import HORIZON


def make_jsonstat(dims, geo_labels, entries, status=None):
    """Build a minimal Eurostat JSON-stat payload with sparse value/status dicts."""
    dim_ids = list(dims)
    dimension = {}
    index_map = {}
    for axis in dim_ids:
        keys = list(dims[axis])
        index_map[axis] = {key: i for i, key in enumerate(keys)}
        category = {"index": index_map[axis]}
        if axis == "geo":
            category["label"] = dict(geo_labels)
        dimension[axis] = {"category": category}
    strides = {}
    stride = 1
    for axis in reversed(dim_ids):
        strides[axis] = stride
        stride *= len(dims[axis])
    values = {}
    flags = {}
    for coords, value in entries:
        offset = sum(index_map[axis][coords[axis]] * strides[axis] for axis in dim_ids)
        key = str(offset)
        values[key] = value
        if status:
            tkey = tuple(coords[axis] for axis in dim_ids)
            if tkey in status:
                flags[key] = status[tkey]
    table = {
        "id": dim_ids,
        "size": [len(dims[axis]) for axis in dim_ids],
        "dimension": dimension,
        "value": values,
    }
    if flags:
        table["status"] = flags
    return table


def write_fixture(directory, code, payload):
    path = Path(directory) / f"es-{code}.json"
    path.write_text(json.dumps(payload), encoding="utf-8")
    return path


def hicp_fixture():
    dates = civic.months(1997)
    coicops = ["CP00", "CP01", "NRG", "SERV", "TOT_X_NRG_FOOD"]
    geos = {
        "DE": "Germany",
        "FR": "France",
        "AT": "Austria",
        "EU27_2020": "European Union",
    }
    entries = []
    status = {}
    kept_flags = {0: "e", 1: "p", 2: "pe", 3: "d", 4: "de", 5: "i"}
    blank_flags = {
        6: "b",
        7: "be",
        8: "bp",
        9: "bu",
        10: "c",
        11: "|C",
        12: "u",
        13: "m",
        14: "n",
        15: "z",
        16: "s",
    }
    for i, date in enumerate(dates):
        for coicop in coicops:
            val = -0.2 if (coicop == "CP00" and i == 0) else (-0.7 if (coicop == "NRG" and i == 0) else 2.0 + (i % 5) * 0.1)
            coords = {"freq": "M", "coicop": coicop, "geo": "DE", "time": date}
            entries.append((coords, val))
            if coicop == "CP00":
                key = ("M", coicop, "DE", date)
                if i in kept_flags:
                    status[key] = kept_flags[i]
                elif i in blank_flags:
                    status[key] = blank_flags[i]
        for coicop in coicops:
            entries.append(({"freq": "M", "coicop": coicop, "geo": "EU27_2020", "time": date}, 1.8))
    for i, date in enumerate(dates[:130]):
        for coicop in coicops:
            entries.append(({"freq": "M", "coicop": coicop, "geo": "FR", "time": date}, 1.5 + (i % 3) * 0.2))
        if i < 119:
            entries.append(({"freq": "M", "coicop": "CP00", "geo": "AT", "time": date}, 1.4))
        entries.append(({"freq": "M", "coicop": "NRG", "geo": "AT", "time": date}, 3.1))
    return make_jsonstat(
        {
            "freq": ["M"],
            "coicop": coicops,
            "geo": list(geos),
            "time": dates,
        },
        geos,
        entries,
        status,
    )


def housing_fixture():
    years = [str(y) for y in range(2003, 2026)]
    levels = ["TOTAL", "A_60", "B_60"]
    geos = {"IT": "Italy", "PL": "Poland", "ES": "Spain", "EA20": "Euro area"}
    entries = []
    status = {}
    for i, year in enumerate(years):
        for level in levels:
            if i < 18:
                entries.append(
                    (
                        {
                            "freq": "A",
                            "unit": "PC",
                            "rskpovth": level,
                            "age": "TOTAL",
                            "sex": "T",
                            "geo": "IT",
                            "time": year,
                        },
                        10.0 + i * 0.2,
                    )
                )
                if level == "TOTAL" and i in {2, 5, 8}:
                    status[("A", "PC", level, "TOTAL", "T", "IT", year)] = {
                        2: "b",
                        5: "bu",
                        8: "be",
                    }[i]
            if i < 10:
                entries.append(
                    (
                        {
                            "freq": "A",
                            "unit": "PC",
                            "rskpovth": level,
                            "age": "TOTAL",
                            "sex": "T",
                            "geo": "PL",
                            "time": year,
                        },
                        25.0 - i * 0.5,
                    )
                )
            if i < 7:
                entries.append(
                    (
                        {
                            "freq": "A",
                            "unit": "PC",
                            "rskpovth": level,
                            "age": "TOTAL",
                            "sex": "T",
                            "geo": "ES",
                            "time": year,
                        },
                        6.0 + i * 0.1,
                    )
                )
            entries.append(
                (
                    {
                        "freq": "A",
                        "unit": "PC",
                        "rskpovth": level,
                        "age": "TOTAL",
                        "sex": "T",
                        "geo": "EA20",
                        "time": year,
                    },
                    14.0,
                )
            )
    return make_jsonstat(
        {
            "freq": ["A"],
            "unit": ["PC"],
            "rskpovth": levels,
            "age": ["TOTAL"],
            "sex": ["T"],
            "geo": list(geos),
            "time": years,
        },
        geos,
        entries,
        status,
    )


def egss_fixture():
    years = [str(y) for y in range(2008, 2023)]
    geos = {
        "DE": "Germany",
        "AT": "Austria",
        "FR": "France",
        "BE": "Belgium",
        "EU27_2020": "European Union",
    }
    entries = []
    for i, year in enumerate(years):
        if i < 10:
            entries.append((("DE", year), 300000.0 + i * 1000.0))
            entries.append((("EU27_2020", year), 4000000.0))
        if i < 8:
            entries.append((("AT", year), 180000.0 + i * 500.0))
        if i < 7:
            entries.append((("FR", year), 450000.0 + i * 2000.0))
        if i < 5:
            entries.append((("BE", year), 95000.0 + i * 100.0))
    return make_jsonstat(
        {
            "freq": ["A"],
            "nace_r2": ["TOTAL"],
            "ceparema": ["TOTAL"],
            "na_item": ["EMP_DC"],
            "ty": ["TOT_EGSS"],
            "unit": ["FTE"],
            "geo": list(geos),
            "time": years,
        },
        geos,
        [
            (
                {
                    "freq": "A",
                    "nace_r2": "TOTAL",
                    "ceparema": "TOTAL",
                    "na_item": "EMP_DC",
                    "ty": "TOT_EGSS",
                    "unit": "FTE",
                    "geo": geo,
                    "time": year,
                },
                val,
            )
            for (geo, year), val in entries
        ],
    )


def gov_fixture():
    years = [str(y) for y in range(2000, 2024)]
    geos = {
        "DE": "Germany",
        "AT": "Austria",
        "ES": "Spain",
        "BE": "Belgium",
        "EU27_2020": "European Union",
    }
    entries = []
    for i, year in enumerate(years):
        if i < 10:
            entries.append((("DE", year), 0.6 + i * 0.01))
            entries.append((("EU27_2020", year), 0.8))
        if i < 8:
            entries.append((("AT", year), 0.4 + i * 0.01))
        if i < 7:
            entries.append((("ES", year), -0.3 if i == 6 else 0.9 + i * 0.01))
        if i < 5:
            entries.append((("BE", year), 1.1 + i * 0.01))
    return make_jsonstat(
        {
            "freq": ["A"],
            "unit": ["PC_GDP"],
            "sector": ["S13"],
            "cofog99": ["GF05"],
            "na_item": ["TE"],
            "geo": list(geos),
            "time": years,
        },
        geos,
        [
            (
                {
                    "freq": "A",
                    "unit": "PC_GDP",
                    "sector": "S13",
                    "cofog99": "GF05",
                    "na_item": "TE",
                    "geo": geo,
                    "time": year,
                },
                val,
            )
            for (geo, year), val in entries
        ],
    )


def cultural_fixture():
    years = [str(y) for y in range(2011, 2026)]
    geos = {
        "FR": "France",
        "DE": "Germany",
        "MT": "Malta",
        "EU27_2020": "European Union",
    }
    entries = []
    for i, year in enumerate(years):
        for unit, sex, base in [
            ("THS_PER", "T", 900.0),
            ("PC_EMP", "T", 3.5),
            ("PC_EMP", "F", 3.6),
            ("PC_EMP", "M", 3.4),
        ]:
            if i < 10:
                entries.append(({"freq": "A", "sex": sex, "unit": unit, "geo": "FR", "time": year}, base + i * 0.1))
                entries.append(({"freq": "A", "sex": sex, "unit": unit, "geo": "EU27_2020", "time": year}, base))
            if i < 8:
                entries.append(({"freq": "A", "sex": sex, "unit": unit, "geo": "DE", "time": year}, base + 0.5 + i * 0.1))
            if i < 5:
                entries.append(({"freq": "A", "sex": sex, "unit": unit, "geo": "MT", "time": year}, base - 0.2))
    return make_jsonstat(
        {
            "freq": ["A"],
            "sex": ["T", "M", "F"],
            "unit": ["THS_PER", "PC_EMP"],
            "geo": list(geos),
            "time": years,
        },
        geos,
        entries,
    )


class SocietyRecordsTest(unittest.TestCase):
    def setUp(self):
        self.tmpdir = tempfile.TemporaryDirectory()
        self.addCleanup(self.tmpdir.cleanup)
        self.files = {
            "es-prc_hicp_manr.json": write_fixture(self.tmpdir.name, "prc_hicp_manr", hicp_fixture()),
            "es-ilc_lvho05a.json": write_fixture(self.tmpdir.name, "ilc_lvho05a", housing_fixture()),
            "es-env_ac_egss1.json": write_fixture(self.tmpdir.name, "env_ac_egss1", egss_fixture()),
            "es-gov_10a_exp.json": write_fixture(self.tmpdir.name, "gov_10a_exp", gov_fixture()),
            "es-cult_emp_sex.json": write_fixture(self.tmpdir.name, "cult_emp_sex", cultural_fixture()),
        }
        self.fetched = []

    def fake_get(self, name, url):
        self.fetched.append((name, url))
        return self.files[name]

    def validate_group(self, group, rows):
        shape = HORIZON[group][0]
        for row in rows:
            pack.validate(dict(row, shape=shape))

    def test_normalize_flag(self):
        self.assertEqual(society_records.normalize_flag(""), "")
        self.assertEqual(society_records.normalize_flag(None), "")
        self.assertEqual(society_records.normalize_flag("e"), "e")
        self.assertEqual(society_records.normalize_flag("p"), "p")
        self.assertEqual(society_records.normalize_flag("ep"), "ep")
        self.assertEqual(society_records.normalize_flag("pe"), "ep")
        self.assertEqual(society_records.normalize_flag("i"), "i")
        self.assertEqual(society_records.normalize_flag("d"), "")
        self.assertEqual(society_records.normalize_flag("de"), "e")
        self.assertEqual(society_records.normalize_flag("dp"), "p")
        self.assertEqual(society_records.normalize_flag("dep"), "ep")
        self.assertEqual(society_records.normalize_flag("di"), "i")
        for blank in ("b", "be", "bp", "bu", "bd", "c", "|C", "u", "m", "n", "z", "s", ":", "x"):
            with self.subTest(flag=blank):
                self.assertIsNone(society_records.normalize_flag(blank))

    def test_consumer_prices(self):
        with mock.patch.object(society_records, "get", side_effect=self.fake_get):
            cube = society_records.FilteredCube("prc_hicp_manr", allow_negative=True)
            rows = society_records.build_consumer_prices(cube)
        self.assertEqual([r["id"] for r in rows], ["DE", "FR"])
        de = rows[0]
        self.assertTrue(de["overlay"])
        self.assertEqual(de["axis"], "Month")
        self.assertEqual(len(de["labels"]), 348)
        self.assertEqual(de["labels"][0], "1997-01")
        self.assertEqual(de["labels"][-1], "2025-12")
        self.assertEqual(de["x"][0], 1997 * 12)
        self.assertEqual(de["x"][-1], 2025 * 12 + 11)
        self.assertEqual(
            [(s["name"], s["unit"]) for s in de["series"]],
            [
                ("All items", "%"),
                ("Food & non-alc.", "%"),
                ("Energy", "%"),
                ("Services", "%"),
                ("Core", "%"),
            ],
        )
        headline = de["series"][0]
        energy = de["series"][2]
        self.assertEqual(headline["values"][0], -0.2)
        self.assertEqual(energy["values"][0], -0.7)
        self.assertEqual(headline["flags"][:6], ("e", "p", "ep", "", "e", "i"))
        self.assertTrue(all(v is None for v in headline["values"][6:17]))
        self.assertTrue(all(f == "" for f in headline["flags"][6:17]))
        with self.assertRaises(ValueError):
            cube.read(allow_negative=False, coicop="CP00", geo="DE", time="1997-01")
        self.validate_group("consumer_prices", rows)

    def test_housing_space(self):
        with mock.patch.object(society_records, "get", side_effect=self.fake_get):
            cube = society_records.FilteredCube("ilc_lvho05a")
            rows = society_records.build_housing_space(cube)
        self.assertEqual([r["id"] for r in rows], ["IT", "PL"])
        it = rows[0]
        self.assertTrue(it["overlay"])
        self.assertEqual(
            [(s["name"], s["unit"]) for s in it["series"]],
            [("All", "%"), ("Below 60%", "%"), ("Above 60%", "%")],
        )
        for detail in (it["note"], HORIZON["housing_space"][2]):
            self.assertIn("people in eligible private households", detail)
            self.assertIn("population-weighted", detail)
            self.assertIn("EU/EA", detail)
            self.assertIn("60% of national median", detail)
            self.assertIn("IE 2019-2020", detail)
        total = it["series"][0]
        self.assertIsNone(total["values"][2])
        self.assertIsNone(total["values"][5])
        self.assertIsNone(total["values"][8])
        self.assertIsNotNone(total["values"][0])
        self.validate_group("housing_space", rows)

    def test_housing_rejects_negative_values(self):
        payload = make_jsonstat(
            {
                "freq": ["A"],
                "unit": ["PC"],
                "rskpovth": ["TOTAL"],
                "age": ["TOTAL"],
                "sex": ["T"],
                "geo": ["IT"],
                "time": ["2020"],
            },
            {"IT": "Italy"},
            [
                (
                    {
                        "freq": "A",
                        "unit": "PC",
                        "rskpovth": "TOTAL",
                        "age": "TOTAL",
                        "sex": "T",
                        "geo": "IT",
                        "time": "2020",
                    },
                    -1.0,
                )
            ],
        )
        path = write_fixture(self.tmpdir.name, "neg", payload)
        with mock.patch.object(society_records, "get", return_value=path):
            cube = society_records.FilteredCube("ilc_lvho05a")
        with self.assertRaises(ValueError):
            cube.read(
                unit="PC",
                rskpovth="TOTAL",
                age="TOTAL",
                sex="T",
                geo="IT",
                time="2020",
            )

    def test_green_economy(self):
        with mock.patch.object(society_records, "get", side_effect=self.fake_get):
            egss = society_records.FilteredCube("env_ac_egss1")
            gov = society_records.FilteredCube("gov_10a_exp", allow_negative=True)
            rows = society_records.build_green_economy(egss, gov)
        self.assertEqual([r["id"] for r in rows], ["DE", "AT", "FR", "ES"])
        de, at, fr, es = rows
        self.assertFalse(de["overlay"])
        self.assertEqual(de["labels"][0], "2000")
        self.assertEqual(de["labels"][-1], "2023")
        self.assertEqual(
            [(s["name"], s["unit"]) for s in de["series"]],
            [("EGSS FTE", "FTE"), ("Env. spending", "% GDP")],
        )
        self.assertEqual(
            [(s["name"], s["unit"]) for s in at["series"]],
            [("EGSS FTE", "FTE"), ("Env. spending", "% GDP")],
        )
        self.assertEqual([(s["name"], s["unit"]) for s in fr["series"]], [("EGSS FTE", "FTE")])
        self.assertEqual([(s["name"], s["unit"]) for s in es["series"]], [("Env. spending", "% GDP")])
        self.assertAlmostEqual(es["series"][0]["values"][6], -0.3)
        self.assertIsNone(de["series"][0]["values"][0])
        self.assertIsNotNone(de["series"][1]["values"][0])
        self.assertEqual(de["series"][0]["values"][8], 300000.0)
        self.assertAlmostEqual(de["series"][1]["values"][8], 0.68)
        self.assertIsNone(de["series"][0]["values"][-1])
        self.assertIsNone(de["series"][1]["values"][-1])
        self.assertIn("env_ac_egss1", de["credit"])
        self.assertIn("gov_10a_exp", de["credit"])
        self.validate_group("green_economy", rows)

    def test_cultural_work(self):
        with mock.patch.object(society_records, "get", side_effect=self.fake_get):
            cube = society_records.FilteredCube("cult_emp_sex")
            rows = society_records.build_cultural_work(cube)
        self.assertEqual([r["id"] for r in rows], ["FR", "DE"])
        fr = rows[0]
        self.assertFalse(fr["overlay"])
        self.assertEqual(
            [(s["name"], s["unit"]) for s in fr["series"]],
            [
                ("Cultural emp.", "k persons"),
                ("All share", "% emp"),
                ("Female share", "% emp"),
                ("Male share", "% emp"),
            ],
        )
        self.assertIn("% of total employment", fr["note"])
        self.assertIn("% of female employment", fr["note"])
        self.assertIn("% of male employment", fr["note"])
        self.validate_group("cultural_work", rows)

    def test_main_emits_all_four_groups_with_filtered_queries(self):
        emitted = {}
        original_filters = dict(civic.FILTERS)
        with (
            mock.patch.object(society_records, "get", side_effect=self.fake_get),
            mock.patch.object(society_records, "emit", side_effect=emitted.__setitem__),
        ):
            society_records.main()
        self.assertEqual(
            set(emitted),
            {"consumer_prices", "housing_space", "green_economy", "cultural_work"},
        )
        self.assertEqual(civic.FILTERS, original_filters)
        self.assertEqual(len(self.fetched), 5)
        self.assertEqual(
            {name: url for name, url in self.fetched},
            {
                f"es-{code}.json": civic.API + code + query
                for code, query in society_records.QUERIES.items()
            },
        )
        for group, rows in emitted.items():
            self.validate_group(group, rows)


if __name__ == "__main__":
    unittest.main()
