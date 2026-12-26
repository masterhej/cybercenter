"""Build the fourth annual WDI chunk (Price Levels & PPP) from the pinned bulk release."""

import re
import zlib
from pathlib import Path
from zipfile import ZipFile

from annual import TOUR, AnnualArchive
from indicators import BULK, CREDIT, GROUPS as INDICATOR_GROUPS, tables
from io_data import FIXTURES, OUT, get

ROOT = Path(__file__).resolve().parents[2]
ATLAS_INDICATORS_MD = ROOT / "docs/atlas-indicators.md"
INDICATOR_URL = re.compile(
    r"https?://data\.worldbank\.org/indicator/([A-Z0-9]+(?:\.[A-Z0-9]+)+)"
)
INDICATOR_TICK = re.compile(r"`([A-Z][A-Z0-9]*(?:\.[A-Z0-9]+)+)`")

# A leading minus on a short code enables signed ranking colors. No
# substitution of zeros, interpolation or rebasing across survey vintages.
PRICE_CAVEAT = (
    "GDP and household price level indices (PLIs) compare PPP with market exchange rates (US=100). "
    "GDP and GNI per person use constant 2021 international dollars "
    "(December 2026 WDI release, superseding 2017 PPP metadata). "
    "Deflat measures annual % change in the local-currency implicit GDP deflator, "
    "distinct from PPP levels, real GDP growth and CPI/HICP. "
    "The comparison line uses WDI World (WLD) where available by metric and year. "
    "Both PLIs lack WLD throughout 1990-2025 and GNI-PPP lacks it in 1990 and 2025. "
    "GDP-PPP and Deflat have full WLD coverage. Missing WLD values use the equal-weight median of reporting economies."
)
GROUPS = f"""
@PRICES CHE
{PRICE_CAVEAT}
PA.NUS.GDP.PLI GDP-PLI | GDP price level | US=100
PA.NUS.PRVT.PLI HH-PLI | Household price level | US=100
NY.GDP.PCAP.PP.KD GDP-PPP | GDP per person, PPP | 2021 PPP $
NY.GNP.PCAP.PP.KD GNI-PPP | GNI per person, PPP | 2021 PPP $
NY.GDP.DEFL.KD.ZG -Deflat | GDP deflator inflation | %/yr
"""


def parse_groups(spec):
    return spec.strip().removeprefix("@").split("\n@")


def group_codes(spec):
    return [
        line.split()[0]
        for group in parse_groups(spec)
        for line in group.splitlines()[2:]
    ]


def parse_price_group(spec=GROUPS):
    groups = parse_groups(spec)
    if len(groups) != 1:
        raise ValueError(f"Expected exactly 1 price group, got {len(groups)}")
    header, caveat, *lines = groups[0].splitlines()
    key, default = header.split()
    entries = []
    for line in lines:
        item, label, unit = line.split(" | ")
        code, short = item.split()
        is_signed = short.startswith("-")
        if is_signed:
            short = short[1:]
        if len(short) > 7:
            raise ValueError(f"Short label exceeds 7 characters: {short!r}")
        entries.append((code, short, is_signed, label, unit))
    return key, default, caveat, entries


def prior_wdi_chunks(docs_path=ATLAS_INDICATORS_MD):
    text = Path(docs_path).read_text(encoding="utf-8")
    docs_codes = sorted(
        set(INDICATOR_URL.findall(text)) | set(INDICATOR_TICK.findall(text))
    )
    tourism_codes = ["ST.INT." + suffix for suffix, *_ in TOUR]
    indicator_codes = group_codes(INDICATOR_GROUPS)
    return (docs_codes, tourism_codes, indicator_codes)


def used_wdi_codes(docs_path=ATLAS_INDICATORS_MD):
    docs_codes, tourism_codes, indicator_codes = prior_wdi_chunks(docs_path)
    return set(docs_codes) | set(tourism_codes) | set(indicator_codes)


def check_no_duplicates(codes, prior_codes):
    seen = set()
    repeated = []
    for code in codes:
        if code in seen and code not in repeated:
            repeated.append(code)
        seen.add(code)
    if repeated:
        raise ValueError(f"Duplicate WDI indicator codes: {', '.join(repeated)}")
    overlap = sorted(set(codes) & set(prior_codes))
    if overlap:
        raise ValueError(
            f"WDI indicator codes already used in prior chunks: {', '.join(overlap)}"
        )


def prior_flags_len(fixtures=FIXTURES):
    obs = Path(fixtures) / "observations"
    return len(zlib.decompress((obs / "flags.z").read_bytes())) + len(
        zlib.decompress((obs / "indicators-flags.z").read_bytes())
    )


def build(zip_path=None, out=None, docs_path=None):
    key, default, caveat, entries = parse_price_group()
    codes = [code for code, *_ in entries]
    docs_file = ATLAS_INDICATORS_MD if docs_path is None else Path(docs_path)
    all_seen = set()
    for chunk in (*prior_wdi_chunks(docs_file), codes):
        check_no_duplicates(chunk, all_seen)
        all_seen.update(chunk)
    atlas = AnnualArchive.from_atlas()
    # Price levels follow the FAO/tourism and supplemental indicator blocks.
    atlas.base += prior_flags_len()
    archive_path = (
        get("atlas-wdi-20261218.zip", BULK) if zip_path is None else Path(zip_path)
    )
    with ZipFile(archive_path) as archive:
        if archive.getinfo("WDICSV.csv").date_time[:3] != (2026, 12, 18):
            raise ValueError("WDI edition changed, check licensing and coverage")
        meta, rows = tables(archive, set(codes))
    docs = [
        "# Horizon World Development Indicators",
        "",
        "World Bank, December 2026 bulk edition, [CC BY 4.0](https://creativecommons.org/licenses/by/4.0/). Each map uses published annual values for 1990–2025 where available. Missing economy observations stay blank.",
        "",
        caveat,
        "",
    ]
    links, fields, signed = [], [], set()
    for code, short, is_signed, label, unit in entries:
        if is_signed:
            signed.add(short)
        links.append("https://data.worldbank.org/indicator/" + code)
        fields.append((label, short, unit, rows[code]))
        docs.extend(
            [
                f"## [{meta[code]['Indicator Name']}]({links[-1]})",
                "",
                f"`{code}` · {' '.join(meta[code]['Source'].split())}",
                "",
            ]
        )
    atlas.add_group(
        key,
        default,
        provider="WDI",
        tag="World Bank / annual indicators",
        credit=CREDIT,
        caveat=caveat,
        links=links,
        tables=fields,
        signed=signed,
    )
    atlas.groups.extend(
        ["#[cfg(test)]", f"const PRICE_GROUPS: &[Group] = &[{key}];"]
    )
    target = OUT if out is None else Path(out)
    atlas.write(target, "prices", "prices-flags")
    (target / "horizon-series.md").write_text(
        "\n".join(docs), encoding="utf-8", newline="\n"
    )


if __name__ == "__main__":
    build()
