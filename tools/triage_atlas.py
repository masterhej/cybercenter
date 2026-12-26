"""Index the supplied 22, 24, or 26 December 2026 research atlas without republishing it.

python3 tools/triage_atlas.py path/to/cybercenter-global-data-atlas.md
Add --rows for TSV suitable for sorting and filtering by destination. This
is an offline routing index, not evidence of verified source permissions.
"""

import argparse
import collections
import csv
import html
import re
import sys
from pathlib import Path

# Use chapter headings and the editor's own counts. An inserted correction
# must not silently shift the identity of a numbered entry in another chapter.
WATER = "# Inland water, oceans"
SOCIETY = "# Society, economics"
SCIENCE = "# Specialist scientific observation"
FRANCE_SDES = r"\*\*One distinct documented historical archive:\**\s*France SDES\b"
CANDIDATE_ID = r"Candidate ID (CC-[A-Z0-9-]+) \|"
SECTIONS = [
    (
        "Supplement",
        "Supplemental digital/scientific sources",
        "### 3. Complementary expansion candidates",
        WATER,
        r"^(DIG|SCI)-",
        "Reference",
    ),
    (
        "Water",
        "Water and oceans",
        WATER,
        "## Water measurement and integration crosswalk",
        r"^(?:[A-Z0-9-]+\. .*http|### [A-Z][A-Z0-9-]*\d+\s+[\u2014\u2013-] |\*\*[A-Z]{2,}[A-Z0-9-]*\d+[.\u2014\u2013\s-]|\| [A-Z]{2,}[A-Z0-9-]*\d+ \||[A-Z]{2,}[A-Z0-9-]*\d+(?:\.|\s+[\u2014\u2013-]) )",
        "Ocean / Rivers & basins",
    ),
    (
        "Atmosphere",
        "Atmosphere and natural space science",
        "# Atmosphere, climate",
        "## Atmosphere, vertical/spectral fields",
        rf"^(?:\|? ?[A-Z-]+\d*-?[A-Z]*\d+|### (?:ATM|CA)-[A-Z0-9-]*\d+[A-Z0-9-]*(?:\s+[\u2014\u2013-]|\s+[A-Z])|{FRANCE_SDES})",
        "Weather & Climate",
    ),
    (
        "Earth",
        "Earth and biosphere",
        "# Earth, geology",
        SOCIETY,
        r"^(?:\| E[A-Z-]*\d+ |### EC-[A-Z0-9-]+\s+[\u2014\u2013-] )",
        "Earth & Physics",
    ),
    (
        "Society",
        "Society and economics",
        SOCIETY,
        "## Statistical crosswalk and source-priority guide",
        r"^(?:\| (?:[A-Z0-9-]+\d+|\d+[. |])|### (?:CS|SA)(?:-[A-Z0-9-]+|[A-Z0-9-]*\d[A-Z0-9-]*)(?:\s+[\u2014\u2013-]|\s+[A-Z])|\*\*CS-[A-Z0-9-]+\s+[\u2014\u2013-] )",
        "World & Society",
    ),
    (
        "Civic",
        "Civic places and aggregate mobility",
        "# Regional localization, public civic places",
        SCIENCE,
        rf"^(?:\d+\. |- CC-|{CANDIDATE_ID}|### (?:CC-[A-Z0-9-]+|LV|MN)\s+[\u2014\u2013-] )",
        "Place context",
    ),
    (
        "Science",
        "Specialist natural science and public research metadata",
        SCIENCE,
        "# Geographic authority directory",
        r"^(?:\| [A-Z0-9-]+\d+|### (?:SCI|S)[A-Z0-9-]+\s+[\u2014\u2013-] |## S\d+-\d+\s+[\u2014\u2013-] |\*\*SCI-[A-Z0-9-]+\s+[\u2014\u2013-] )",
        "Reference",
    ),
]


def inventory(lines):
    """Read the candidate totals without counting the appended audits twice."""
    heading = lines.index("## Catalogue scale")
    start = next(
        i
        for i in range(heading, len(lines))
        if lines[i].startswith("| Catalogue area |")
    )
    counts = {}
    for row in lines[start + 2 :]:
        if not row.startswith("|"):
            break
        name, *_, count = row.strip("|").replace("**", "").split("|")
        counts[name.strip()] = int(count.replace(",", ""))
    total = counts.pop("Total")
    if sum(counts.values()) != total or counts.keys() != {s[1] for s in SECTIONS}:
        raise ValueError("Review the chapter list and headline candidate totals")
    return counts


def boundaries(lines):
    titles = [(n, t) for n, t in enumerate(lines, 1) if t.startswith("#")]

    def locate(prefix):
        matches = [n for n, t in titles if t.startswith(prefix)]
        if len(matches) != 1:
            raise ValueError(f"Expected exactly one heading starting with {prefix!r}")
        return matches[0]

    return locate


# Anchors identify the selected product family or measured variable. Other
# national editions of a series stay in research until independently checked.
SELECTED = {
    "ATM-11": "Weather / hourly",
    "ATM-14": "Weather Diary",
    "ATM-23": "Upper Winds",
    "ATM-24": "Upper Winds",
    "ATM-199": "Smoke Spectra",
    "ATM-CAN004": "Climate Assessment",
    "WAT-05": "River Seasons",
    "W3-063": "Lake Seasons",
    "W3-064": "Lake Seasons / Great Lakes Ice",
    "WAT-41": "Argo Profiles",
    "WAT-46": "Wave Spectrum Replay / Wave Compass",
    "WAT-51": "Coastal History",
    "WAT-60": "Coral Thermal Memory / Reef Heat",
    "121": "International Tourism",
    "122": "International Tourism",
    "ATM-CAN008": "Temperature Record",
    "ATM-CAN030": "Temperature Record",
    "ATM-CAN031": "Temperature Record",
    "WAT-37": "Freshwater Use",
    "E62": "Land and Food / Crop Harvest / Farm Inputs",
    "CIV-35": "Transport Atlas",
    "CIV-39": "Transport Atlas",
    "WAT-49": "Sea Level Record / Waterway Levels",
    "SPC-01": "Sunspot Cycle",
    "DIG-01": "Basic Services",
    "DIG-02": "Basic Services",
    "ATM-CAL031": "Country Climate",
    "W4-030": "Ocean Sections",
    "WAT-62": "Fisheries",
    "E120": "Emissions Atlas",
    "SCI-C-A26": "Stellar Spectra",
    "SCI-04": "Atomic Lines",
    "SCI-06": "Merger Waves",
    "SCI3-36": "Daylight",
    "CIV-02": "Daylight",
    "CIV-03": "Daylight",
    "CIV-07": "City Growth",
    "CIV-15": "Travel Modes / Freight Modes",
    "CIV-16": "Rail Volumes / Freight Modes",
    "CIV-40": "Freight Modes",
    "CIV-61": "Travel Modes",
    "CIV-III-43": "Guest Nights",
    "125": "Guest Nights",
    "CW-AS-001": "Material Cycles",
    "176": "Material Cycles",
    "178": "Material Cycles",
    "E30": "Glacier Balance",
    "WAT-03": "Groundwater",
    "W4-032": "Sinking Particles",
    "W4-033": "Ocean Production",
    "ATM-46": "Pacific Bands",
    "CS-Z13": "Bank Access",
    "CS-Z35": "Nutrition",
}
for label, ids in [
    ("Population Atlas", [1, 2, 3, 5, 10]),
    ("Population Atlas / City Growth", [9]),
    ("Population Flows", [6, 7]),
    ("Income & Reserves", [16, 46, 108]),
    ("Public Finance", [42, 43, 44, 45]),
    ("Goods Trade", [49, 50]),
    ("Commodity Prices", [52, 53, 54, 55, 56, 57]),
    ("Nutrition", [76]),
    ("Income Shares", [102, 103]),
    ("Health Atlas", [8, 73, 75, 78, 79]),
    ("National Accounts", [13, 14, 15, 17, 18]),
    ("Energy Mix", [67, 68, 71]),
    ("Energy Balance", [64]),
    ("Energy Mix / Energy Balance", [65]),
    ("Basic Services", [69, 70]),
    ("Basic Services / Safe Water", [81, 82]),
    ("Safe Water", [83]),
    ("Basic Services / Digital Access", [95, 96, 97]),
    ("Employment", [26, 27, 28, 29, 32]),
    ("Trade & Investment", [24, 47, 48, 51]),
    ("Education", [84, 85, 86, 87, 88, 89]),
    ("Research & Innovation", [91, 92]),
]:
    SELECTED.update({f"SOC-{i:02}": label for i in ids})

# Additions and multi-channel updates introduced for the 24 December 2026
# (10,513-record) atlas edition. Applied only when total >= 10,513 so the
# 22 December 2026 (10,250-record) edition stays backwards-compatible.
SELECTED_1224 = {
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


def selected_for(total):
    """Return the active selection map for a 10,250- or 10,513-record atlas."""
    if total >= 10513:
        return {**SELECTED, **SELECTED_1224}
    return SELECTED

# Match the description with hosts stripped. Retain more than one potential
# destination, including for discovery portals.
ROUTES = [
    (
        r"twilight|sunrise|sunset|solar position|day length|daylight|time ?zone",
        "Sky & daylight",
    ),
    (
        r"modal split|touris|accommodation|guest nights|overnight stays|passenger.km",
        "Travel & stays",
    ),
    (
        r"urban(iz|is| growth)|agglomeration|remittances|migration rate|internet access",
        "Cities & population",
    ),
    (
        r"household (energy|utilities)|sanitation|drinking.water|handwashing|heating|energy poverty|material use|municipal waste",
        "Homes & utilities",
    ),
    (
        r"food insecurity|food security|child nutrition|malnutrition|undernourish|stunting|food supply",
        "Food & health",
    ),
    (
        r"inequality|income share|poverty|financial inclusion|global findex|bank account|cash machines",
        "Income & banking",
    ),
    (
        r"atomic spectra|emission lines|gravitational wave|interferomet(er|ry)|binary.*merger|gwosc",
        "Earth & Physics",
    ),
    (
        r"plankton|sinking particle|carbon flux|primary production|marine biogeochem|N[ií][ñn]o|\bENSO\b",
        "Ocean climate & life",
    ),
    (
        r"commodit(y|ies)|fuel (use|price)|fertili[sz]er|energy (use|import|balance)|material flows?|resource rents",
        "Materials & fuel",
    ),
    (
        r"tide gauge|sea.level|tidal|tides\b|coastal water levels?",
        "Tides & waves / Sea Level Record",
    ),
    (
        r"sunspot|space weather|solar cycle|geomagnetic|solar wind|aurora|solar radio",
        "Space weather",
    ),
    (
        r"stellar|galax|astronom|star cluster|brown dwarf|supernova|infrared spectra",
        "Deep space",
    ),
    (
        r"\bship(ping|s)?\b|freight|container port|railway|\btransit\b|transport|aviation",
        "Logistics",
    ),
    (
        r"hydrometr|streamflow|discharge|groundwater|river |reservoir|lakes?\b",
        "Rivers & basins",
    ),
    (r"wave spectrum|ocean wave|sea.state|buoy", "Tides & waves"),
    (r"exoplanet|extrasolar|transit spectrum", "Exoplanets"),
    (r"asteroid|lunar|martian|meteorite|planetary surface", "Solar system"),
    (r"salinity|hydrographic|ocean profile|\bargo\b|water.column", "Currents & ice"),
    (
        r"coral|reef|sea surface temp|ocean heat|aqua[ -]?culture|fisher(y|ies)|fishstat",
        "Ocean climate & life",
    ),
    (r"snow|glacier|sea ice|ice sheet|ice cover", "Water & ice"),
    (
        r"air quality|aerosol|ozone|pollutant|emissions|greenhouse gas|PM2\.5|\bGHG\b",
        "Air quality",
    ),
    (
        r"temperature|precipitation|rainfall|climatolog|weather|visibility|cloud cover|dew point",
        "Weather & Climate",
    ),
    (r"earthquake|volcan|seismic", "Geohazards"),
    (
        r"crop|forest|agricultur|land use|land cover|freshwater|electricity|renewable",
        "Land & resources",
    ),
    (
        r"internet use|population|fertility|mortalit|life expectanc|sanitation|drinking water|health|broadband|mobile subscriptions|immuni[sz]ation",
        "People & services",
    ),
    (
        r"gdp|national accounts|inflation|consumer price|exports|trade|direct investment|current.account|gross savings",
        "Economy & transport",
    ),
    (
        r"employment|labou?r force|literacy|educati|school|pupil|research(er density| spending)|patent applications",
        "Work & education",
    ),
]
MATCHERS = [(re.compile(r, re.IGNORECASE), t) for r, t in ROUTES]
CATALOG = re.compile(
    r"catalog(?:ue)?|directory|portal|bibliograph|metadata|registry|repository|data discovery|gazetteer",
    re.IGNORECASE,
)
EXISTING = {
    "ATM-130": "Temperature Record",
    "ATM-15": "Soil Pulse",
    "E80": "River Valley Replay + Snowpack Replay",
    "WAT-06": "River Gauges & Lakes",
    "WAT-07": "River Gauges & Lakes",
    "W3-021": "River Gauges & Lakes",
    "WAT-01": "River Gauges & Lakes",
    "WAT-02": "River Valley Replay",
    "WAT-04": "River Gauges & Lakes",
    "W3-017": "River Gauges & Lakes",
    "WAT-45": "Wave Watch",
    "SPC-02": "Solar Activity",
    "SPC-06": "Solar Activity",
    "WAT-26": "SWOT Water Levels",
    "WAT-53": "Polar Ice",
    "SPC-04": "Auroral Oval",
    "SPC-14": "Transit Lab",
    "SCI-02": "Collision Spectrum",
}


def anchor(area, no, line, limits):
    if area == "Atmosphere" and re.match(FRANCE_SDES, line):
        return "CA-54-01"
    if area == "Civic" and (match := re.match(CANDIDATE_ID, line)):
        return match.group(1)
    head = line.lstrip("#*|- ").split("|")[0].strip()
    if area == "Water" and no < limits["water"] and line[0].isdigit():
        return "WAT-" + head.split(".", 1)[0].zfill(2)
    if area == "Civic" and no < limits["civic3"] and line[0].isdigit():
        return "CIV-" + head.split(".", 1)[0].zfill(2)
    if area == "Civic" and line[0].isdigit():
        # Two expansions restart at 1, then three add a printed CC identifier.
        if match := re.search(r"\bCC-[ABC]\d+\b", line):
            return match.group()
        batch = "III" if no < limits["civic4"] else "IV"
        return f"CIV-{batch}-" + head.split(".", 1)[0].zfill(2)
    if area == "Society" and no < limits["society"]:
        return "SOC-" + head.split(".", 1)[0]
    return re.split(r"[\s\u2014\u2013:]+", head, maxsplit=1)[0].rstrip(".*,;")


def links(line):
    # Keep query strings and fragment identifiers. Some product pages use
    # them to distinguish measurements on the same publisher's website.
    found = []
    for raw in re.findall(r'https?://[^\s<>"|]+', line):
        url = html.unescape(raw).rstrip(".,;]*")
        while url.endswith(")") and url.count(")") > url.count("("):
            url = url[:-1]
        if url not in found:
            found.append(url)
    return found


def block_links(lines, n, end, pattern):
    """Collect URLs from a candidate line and, when empty, its body lines."""
    head = lines[n - 1]
    found = links(head)
    if found or head.startswith("|"):
        return found
    is_heading = head.startswith(("### ", "## "))
    saw_body = False
    for nxt in lines[n : end - 1]:
        if not nxt.strip():
            if is_heading and not saw_body:
                continue
            break
        if nxt.startswith("#") or pattern.match(nxt):
            break
        saw_body = True
        for url in links(nxt):
            if url not in found:
                found.append(url)
    return found


def decide(code, text, fallback, selected=None):
    chosen = SELECTED if selected is None else selected
    if code in chosen:
        return "selected family", chosen[code]
    if code in EXISTING:
        return "existing coverage", EXISTING[code]
    routes = [target for pattern, target in MATCHERS if pattern.search(text)]
    if CATALOG.search(text):
        return "discovery only", " + ".join(routes) or fallback
    if routes:
        return "topic overlap", " + ".join(routes)
    return "no clear fit", fallback


def records(path):
    lines = path.read_text(encoding="utf-8").splitlines()
    counts = inventory(lines)
    selected = selected_for(sum(counts.values()))
    locate = boundaries(lines)
    limits = {
        "water": locate("## Regional water and ocean coverage"),
        "civic3": locate("## Civic places, recreation, accessibility"),
        "civic4": locate("## Civic places and public-life statistics"),
        "society": locate("## Civic, culture and sustainability expansion"),
    }
    index = Path(__file__).resolve().parents[1] / "docs/feed-survey.csv"
    with index.open(encoding="utf-8", newline="") as source:
        existing = {r["Source URL"] for r in csv.DictReader(source)}
    seen = set()
    for area, label, opening, stop, pattern, fallback in SECTIONS:
        start, end, expected = locate(opening), locate(stop), counts[label]
        compiled = re.compile(pattern)
        rows = []
        for n in range(start, end):
            line = lines[n - 1]
            if not compiled.match(line):
                continue
            code = anchor(area, n, line, limits)
            if code in seen:
                raise ValueError(f"Repeated atlas identifier {code} at line {n}")
            seen.add(code)
            name = re.sub(r"\[([^\]]+)\]\(https?://[^)]*\)", r"\1", line)
            name = (
                re.sub(r"https?://\S+", "", name)
                .replace("*", "")
                .lstrip("#")
                .strip("- |")
                .strip()
            )
            status, target = decide(code, name, fallback, selected)
            name = name[:150].strip()
            urls = block_links(lines, n, end, compiled)
            overlap = [u for u in urls if u in existing]
            rows.append(
                (area, status, target, n, code, name, " ".join(urls), " ".join(overlap))
            )
        if len(rows) != expected:
            raise ValueError(f"{area} expected {expected} rows, found {len(rows)}")
        yield from rows
    if missing := (selected.keys() | EXISTING.keys()) - seen:
        raise ValueError(f"Unmatched triage references: {sorted(missing)}")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("atlas", type=Path)
    parser.add_argument("--rows", action="store_true")
    args = parser.parse_args()
    rows = list(records(args.atlas))
    writer = csv.writer(sys.stdout, delimiter="\t", lineterminator="\n")
    if args.rows:
        writer.writerow(
            [
                "section",
                "decision",
                "route",
                "line",
                "source_id",
                "excerpt",
                "links",
                "in_source_index",
            ]
        )
        writer.writerows(sorted(rows, key=lambda r: (r[1], r[2], r[3])))
    else:
        counts = collections.Counter((r[0], r[1]) for r in rows)
        actions = sorted({r[1] for r in rows})
        writer.writerow(["section", *actions, "total"])
        for area, *_ in SECTIONS:
            expected = sum(counts[area, a] for a in actions)
            writer.writerow([area, *[counts[area, a] for a in actions], expected])
        writer.writerow(
            ["Total", *[sum(r[1] == a for r in rows) for a in actions], len(rows)]
        )
