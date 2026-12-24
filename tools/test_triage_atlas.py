"""Synthetic unit tests for tools/triage_atlas.py."""

import tempfile
import unittest
from pathlib import Path
from unittest import mock

from tools import triage_atlas

SOURCE_INDEX_URL = "https://data.worldbank.org/country/AFG"


def build_atlas(
    *,
    counts,
    supplement=(),
    water_core=(),
    water_regional=(),
    atmosphere=(),
    earth=(),
    society_core=(),
    society_expansion=(),
    civic_core=(),
    civic_batch3=(),
    civic_batch4=(),
    science=(),
):
    total = sum(counts.values())
    table_rows = [
        f"| {label} | {counts[area]:,} |" for area, label, *_ in triage_atlas.SECTIONS
    ]
    parts = [
        "## Catalogue scale",
        "",
        "| Catalogue area | Count |",
        "| --- | ---: |",
        *table_rows,
        f"| **Total** | **{total:,}** |",
        "",
        "### 3. Complementary expansion candidates",
        *supplement,
        "",
        "# Inland water, oceans",
        *water_core,
        "## Regional water and ocean coverage",
        *water_regional,
        "## Water measurement and integration crosswalk",
        "",
        "# Atmosphere, climate",
        *atmosphere,
        "## Atmosphere, vertical/spectral fields",
        "",
        "# Earth, geology",
        *earth,
        "",
        "# Society, economics",
        *society_core,
        "## Civic, culture and sustainability expansion",
        *society_expansion,
        "## Statistical crosswalk and source-priority guide",
        "",
        "# Regional localization, public civic places",
        *civic_core,
        "## Civic places, recreation, accessibility",
        *civic_batch3,
        "## Civic places and public-life statistics",
        *civic_batch4,
        "",
        "# Specialist scientific observation",
        *science,
        "",
        "# Geographic authority directory",
    ]
    return "\n".join(parts) + "\n"


def by_id(rows):
    return {row[4]: row for row in rows}


def write_and_parse(tmp_dir, text):
    atlas_path = Path(tmp_dir) / "atlas.md"
    atlas_path.write_text(text, encoding="utf-8")
    return list(triage_atlas.records(atlas_path))


class TriageAtlasTests(unittest.TestCase):
    def test_legacy_10250_style_atlas(self):
        counts = {
            "Supplement": 1,
            "Water": 2,
            "Atmosphere": 1,
            "Earth": 1,
            "Society": 2,
            "Civic": 4,
            "Science": 1,
        }
        text = build_atlas(
            counts=counts,
            supplement=["DIG-01. Basic services https://example.org/dig"],
            water_core=["1. River flow https://example.org/w1"],
            water_regional=["W3-063. Lake seasons https://example.org/w3"],
            atmosphere=["ATM-11. Hourly weather https://example.org/atm"],
            earth=["| E30 | Glaciers | https://example.org/e30 |"],
            society_core=[
                "| 15 | Price levels | https://example.org/s15 |",
                "| 18 | Consumer prices | https://example.org/s18 |",
            ],
            civic_core=["51. Cultural work https://example.org/c51"],
            civic_batch3=["43. Guest nights https://example.org/c43"],
            civic_batch4=[
                "1. Parks CC-A01 https://example.org/cca01",
                "- CC-B01 Trails https://example.org/ccb01",
            ],
            science=["| SCI-C-A26 | Spitzer spectra | https://example.org/sci |"],
        )
        legacy_selected = {
            "DIG-01": "Basic Services",
            "W3-063": "Lake Seasons",
            "ATM-11": "Weather / hourly",
            "E30": "Glacier Balance",
            "SOC-15": "National Accounts",
            "SOC-18": "National Accounts",
            "CIV-III-43": "Guest Nights",
            "CC-A01": "Place context",
            "SCI-C-A26": "Stellar Spectra",
        }
        legacy_existing = {"WAT-01": "River Gauges & Lakes"}
        with (
            tempfile.TemporaryDirectory() as tmp,
            mock.patch.object(triage_atlas, "SELECTED", legacy_selected),
            mock.patch.object(triage_atlas, "EXISTING", legacy_existing),
        ):
            rows = write_and_parse(tmp, text)
        indexed = by_id(rows)
        self.assertEqual(len(rows), 12)
        self.assertEqual(
            set(indexed),
            {
                "DIG-01",
                "WAT-01",
                "W3-063",
                "ATM-11",
                "E30",
                "SOC-15",
                "SOC-18",
                "CIV-51",
                "CIV-III-43",
                "CC-A01",
                "CC-B01",
                "SCI-C-A26",
            },
        )
        self.assertEqual(indexed["SOC-15"][1:3], ("selected family", "National Accounts"))
        self.assertEqual(indexed["SOC-18"][1:3], ("selected family", "National Accounts"))
        self.assertEqual(indexed["WAT-01"][1:3], ("existing coverage", "River Gauges & Lakes"))

    def test_horizon_10513_style_formats_and_noise_rejection(self):
        counts = {
            "Supplement": 1,
            "Water": 13,
            "Atmosphere": 6,
            "Earth": 3,
            "Society": 10,
            "Civic": 6,
            "Science": 7,
        }
        text = build_atlas(
            counts=counts,
            supplement=["DIG-01. Basic services https://example.org/dig"],
            water_regional=[
                "### QC checkpoint",
                "### Material productivity",
                "**One distinct record: not indexed**",
                "**Two distinct records: not indexed**",
                "**Excluded follow-up:** skipped",
                "### B09-B15: range summary",
                "### B09\u2013B15: en-dash range summary",
                "### Non-additive audit",
                "### CW-AGGARCH54-01 \u2014 Ocean archive",
                "### CW-DEPTHAGGREGATE1-001 \u2014 NOAA NCEI ocean heat",
                f"- Source: {SOURCE_INDEX_URL}",
                "",
                "### CW-AGGARCH55-01 \u2014 Miller 2020 deep time",
                "### CW-AGGARCH56-02 \u2014 Stern 2018 deep time",
                "### W-DEPTH-HIST01 \u2014 Historical ocean depth",
                "**CW-OPTICS-001. Optics dataset**",
                "**CW-BIOGEO-001 \u2014 Biogeochem dataset**",
                "**CW-OPTAGG-001 \u2014 Optical aggregate**",
                "| CW-ARCHIVE47-001 | Archive one |",
                "| CW-ARCHIVE47-002 | Archive two |",
                "CW-COUNTRYAGGREGATE4-001. Defra water statistics",
                "https://www.gov.uk/example-defra",
                "",
                "CW-BIOAGGREGATE1-001 \u2014 Seifert & Hauck marine dataset",
                "CW-AT-004. Green economy https://example.org/green",
            ],
            atmosphere=[
                "### ATM-01 to ATM-05: range",
                "### CA-50 notes",
                "### ATM-NOTES \u2014 Audit note",
                "### QC checkpoint",
                "### ATM-VCLIM1-001 \u2014 Vertical climate",
                "### ATM-CAI006 \u2014 PAGES2k Common Era",
                "### ATM-AGGARCH60-01 \u2014 Archive 60",
                "### CA-50-01 Japan climate archive",
                "### CA-52-01 Canada climate archive",
                "## Historical national climate archives54 (23 Dec 2026)",
                "**One distinct documented historical archive: France SDES, historical record**",
            ],
            earth=[
                "### EC-01 to EC-05: range",
                "### QC checkpoint",
                "| E31 | WGMS glaciers |",
                "### EC-AGG09 \u2014 Aggregate nine",
                "### EC-AGGARCH85-01 \u2014 Archive eighty-five",
            ],
            society_core=[
                "| 15 | Price levels |",
                "| 18 | Consumer prices |",
                "| 19 | HICP |",
            ],
            society_expansion=[
                "### CS-01 to CS-05: range",
                "### SAMPLE Notes",
                "### QC checkpoint",
                "| CS-Z01 | Price levels PPP |",
                "### CS-CA47-02 \u2014 Society archive",
                "### SA48-SK \u2014 Slovakia series",
                "### SA54-EE1 Estonia \u2014 Statistics Estonia",
                "### SA84-JP1 \u2014 Japan series",
                "**CS-TU01 \u2014 Time use**",
                "**CS-CAG06 \u2014 Civic aggregate**",
            ],
            civic_core=["51. Cultural work https://example.org/c51"],
            civic_batch4=[
                "### CC-A01 to CC-A10: range heading",
                "### B09-B15: hyphen range heading",
                "### B09\u2013B15: en-dash range heading",
                "### QC checkpoint",
                "Candidate ID CC-DEM01 | UN DESA demographic series",
                "### CC-CULT1-01 \u2014 Cultural record",
                "### CC-CA86-01 \u2014 Civic archive",
                "### LV \u2014 Latvia BIB010",
                "### MN \u2014 Mongolia NSO",
            ],
            science=[
                "### S01-S05: range",
                "### S01 to S05: range",
                "### QC checkpoint",
                "### SCI-48A \u2014 Science 48A",
                "### SCI-52B \u2014 Science 52B",
                "### S54-01 \u2014 Science 54",
                "### S86-01 \u2014 Science 86",
                "## S53-01 \u2014 C IV emission catalog",
                "**SCI-AGG5-01 \u2014 Aggregate five**",
                "**SCI-AGG47-02 \u2014 Aggregate forty-seven**",
            ],
        )
        with (
            tempfile.TemporaryDirectory() as tmp,
            mock.patch.object(triage_atlas, "SELECTED", {}),
            mock.patch.object(triage_atlas, "EXISTING", {}),
        ):
            rows = write_and_parse(tmp, text)
        indexed = by_id(rows)
        self.assertEqual(len(rows), 46)
        self.assertEqual(
            set(indexed),
            {
                "DIG-01",
                "CW-AGGARCH54-01",
                "CW-DEPTHAGGREGATE1-001",
                "CW-AGGARCH55-01",
                "CW-AGGARCH56-02",
                "W-DEPTH-HIST01",
                "CW-OPTICS-001",
                "CW-BIOGEO-001",
                "CW-OPTAGG-001",
                "CW-ARCHIVE47-001",
                "CW-ARCHIVE47-002",
                "CW-COUNTRYAGGREGATE4-001",
                "CW-BIOAGGREGATE1-001",
                "CW-AT-004",
                "ATM-VCLIM1-001",
                "ATM-CAI006",
                "ATM-AGGARCH60-01",
                "CA-50-01",
                "CA-52-01",
                "CA-54-01",
                "E31",
                "EC-AGG09",
                "EC-AGGARCH85-01",
                "SOC-15",
                "SOC-18",
                "SOC-19",
                "CS-Z01",
                "CS-CA47-02",
                "SA48-SK",
                "SA54-EE1",
                "SA84-JP1",
                "CS-TU01",
                "CS-CAG06",
                "CIV-51",
                "CC-DEM01",
                "CC-CULT1-01",
                "CC-CA86-01",
                "LV",
                "MN",
                "SCI-48A",
                "SCI-52B",
                "S54-01",
                "S86-01",
                "S53-01",
                "SCI-AGG5-01",
                "SCI-AGG47-02",
            },
        )
        self.assertEqual(indexed["CW-DEPTHAGGREGATE1-001"][6], SOURCE_INDEX_URL)
        self.assertEqual(indexed["CW-DEPTHAGGREGATE1-001"][7], SOURCE_INDEX_URL)
        self.assertEqual(
            indexed["CW-COUNTRYAGGREGATE4-001"][6], "https://www.gov.uk/example-defra"
        )
        self.assertEqual(indexed["CW-ARCHIVE47-001"][6], "")
        self.assertFalse(indexed["CW-AGGARCH54-01"][5].startswith("#"))
        self.assertFalse(indexed["S53-01"][5].startswith("#"))

    def test_selected_1224_thresholds_and_end_to_end(self):
        legacy = triage_atlas.selected_for(10250)
        horizon = triage_atlas.selected_for(10513)
        self.assertEqual(legacy["SOC-15"], "National Accounts")
        self.assertEqual(legacy["SOC-18"], "National Accounts")
        for key in (
            "CW-DEPTHAGGREGATE1-001",
            "E31",
            "ATM-CAI006",
            "CW-AGGARCH55-01",
            "CW-AGGARCH56-02",
            "SOC-19",
            "CW-AT-004",
            "CIV-51",
            "CS-Z01",
        ):
            self.assertNotIn(key, legacy)
            self.assertIn(key, horizon)

        expected = {
            "CW-DEPTHAGGREGATE1-001": "Ocean Heat & Salt",
            "E31": "Global Glacier Mass",
            "ATM-CAI006": "Common Era Climate",
            "CW-AGGARCH55-01": "Deep Time Oceans",
            "CW-AGGARCH56-02": "Deep Time Oceans",
            "SOC-19": "Consumer Prices",
            "CW-AT-004": "Green Economy",
            "CIV-51": "Cultural Work",
            "CS-Z01": "Price Levels & PPP",
            "SOC-18": "National Accounts / Consumer Prices",
            "SOC-15": "National Accounts / Price Levels & PPP",
        }
        earth_filler = [f"| E{i} | Filler |" for i in range(100, 10600)]
        counts = {
            "Supplement": 1,
            "Water": 4,
            "Atmosphere": 1,
            "Earth": 1 + len(earth_filler),
            "Society": 4,
            "Civic": 1,
            "Science": 1,
        }
        text = build_atlas(
            counts=counts,
            supplement=["DIG-01. Basic services https://example.org/dig"],
            water_regional=[
                "### CW-DEPTHAGGREGATE1-001 \u2014 Ocean heat",
                "### CW-AGGARCH55-01 \u2014 Deep time one",
                "### CW-AGGARCH56-02 \u2014 Deep time two",
                "CW-AT-004. Green economy https://example.org/green",
            ],
            atmosphere=["### ATM-CAI006 \u2014 Common Era"],
            earth=["| E31 | Glacier regions |", *earth_filler],
            society_core=[
                "| 15 | Price levels |",
                "| 18 | Consumer prices |",
                "| 19 | HICP |",
            ],
            society_expansion=["| CS-Z01 | PPP prices |"],
            civic_core=["51. Cultural work"],
            science=["| SCI-1 | Placeholder |"],
        )
        base_selected = {
            "SOC-15": "National Accounts",
            "SOC-18": "National Accounts",
        }
        with (
            tempfile.TemporaryDirectory() as tmp,
            mock.patch.object(triage_atlas, "SELECTED", base_selected),
            mock.patch.object(triage_atlas, "EXISTING", {}),
        ):
            rows = write_and_parse(tmp, text)
        self.assertEqual(len(rows), 10513)
        indexed = by_id(rows)
        for code, route in expected.items():
            self.assertEqual(indexed[code][1:3], ("selected family", route))

    def test_multiline_url_extraction_and_source_index(self):
        counts = {
            "Supplement": 0,
            "Water": 9,
            "Atmosphere": 0,
            "Earth": 0,
            "Society": 0,
            "Civic": 1,
            "Science": 1,
        }
        text = build_atlas(
            counts=counts,
            water_regional=[
                "### CW-MULTI-001 \u2014 Contiguous bullets",
                f"- Primary: {SOURCE_INDEX_URL}",
                f"- Duplicate: {SOURCE_INDEX_URL}",
                "- Secondary: https://example.org/notes?a=1#top",
                "",
                "Unrelated trailing prose https://example.org/should-not-leak",
                "### CW-MULTI-002 \u2014 Blank line after heading",
                "",
                "- Source: https://example.org/after-blank",
                "",
                "Unrelated trailing prose https://example.org/after-second-blank",
                "### CW-MULTI-003 \u2014 URL-less bullet then unrelated",
                "- Notes: pending review",
                "",
                "Unrelated prose https://example.org/unrelated",
                "### CW-MULTI-004 \u2014 Empty heading before next",
                "",
                "### CW-MULTI-005 \u2014 Next heading",
                "- Source: https://example.org/next-heading",
                "### CW-MULTI-006 \u2014 Inline URL https://example.org/inline",
                "- Extra: https://example.org/extra-ignored",
                "CW-PLAIN-001. Plain entry without URL",
                "https://example.org/plain-next-line",
                "",
                "Unrelated https://example.org/plain-unrelated",
                "| CW-TABLE-001 | No URL in row |",
                "| CW-TABLE-002 | https://example.org/table-two |",
            ],
            civic_batch4=[
                "Candidate ID CC-DEM01 | UN DESA",
                "- Source: https://example.org/cc-dem01",
            ],
            science=[
                "## S53-01 \u2014 C IV emission",
                "- Source: https://example.org/s53-01",
            ],
        )
        with (
            tempfile.TemporaryDirectory() as tmp,
            mock.patch.object(triage_atlas, "SELECTED", {}),
            mock.patch.object(triage_atlas, "EXISTING", {}),
        ):
            rows = write_and_parse(tmp, text)
        indexed = by_id(rows)
        self.assertEqual(
            indexed["CW-MULTI-001"][6],
            f"{SOURCE_INDEX_URL} https://example.org/notes?a=1#top",
        )
        self.assertEqual(indexed["CW-MULTI-001"][7], SOURCE_INDEX_URL)
        self.assertEqual(indexed["CW-MULTI-002"][6], "https://example.org/after-blank")
        self.assertEqual(indexed["CW-MULTI-003"][6], "")
        self.assertEqual(indexed["CW-MULTI-004"][6], "")
        self.assertEqual(indexed["CW-MULTI-005"][6], "https://example.org/next-heading")
        self.assertEqual(indexed["CW-MULTI-006"][6], "https://example.org/inline")
        self.assertEqual(indexed["CW-PLAIN-001"][6], "https://example.org/plain-next-line")
        self.assertEqual(indexed["CW-TABLE-001"][6], "")
        self.assertEqual(indexed["CW-TABLE-002"][6], "https://example.org/table-two")
        self.assertEqual(indexed["CC-DEM01"][6], "https://example.org/cc-dem01")
        self.assertEqual(indexed["S53-01"][6], "https://example.org/s53-01")

    def test_duplicate_id_raises(self):
        counts = {
            "Supplement": 0,
            "Water": 2,
            "Atmosphere": 0,
            "Earth": 0,
            "Society": 0,
            "Civic": 0,
            "Science": 0,
        }
        text = build_atlas(
            counts=counts,
            water_regional=[
                "### CW-AGGARCH54-01 \u2014 First",
                "### CW-AGGARCH54-01 \u2014 Duplicate",
            ],
        )
        with (
            tempfile.TemporaryDirectory() as tmp,
            mock.patch.object(triage_atlas, "SELECTED", {}),
            mock.patch.object(triage_atlas, "EXISTING", {}),
        ):
            with self.assertRaisesRegex(
                ValueError, "Repeated atlas identifier CW-AGGARCH54-01"
            ):
                write_and_parse(tmp, text)

    def test_count_mismatch_raises(self):
        counts = {
            "Supplement": 0,
            "Water": 2,
            "Atmosphere": 0,
            "Earth": 0,
            "Society": 0,
            "Civic": 0,
            "Science": 0,
        }
        text = build_atlas(
            counts=counts,
            water_regional=["### CW-AGGARCH54-01 \u2014 Only one"],
        )
        with (
            tempfile.TemporaryDirectory() as tmp,
            mock.patch.object(triage_atlas, "SELECTED", {}),
            mock.patch.object(triage_atlas, "EXISTING", {}),
        ):
            with self.assertRaisesRegex(ValueError, "Water expected 2 rows, found 1"):
                write_and_parse(tmp, text)


if __name__ == "__main__":
    unittest.main()
