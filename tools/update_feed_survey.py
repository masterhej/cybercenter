#!/usr/bin/env python3
"""Merge curated research links with the current Places export and reading list.

Run from the checkout with a catalog JSON export on standard input. Keep
"Survey" in the Listed in column for hand-curated topics and references.
Other rows and usage counts are generated. See docs/location-sources.md.
"""
import argparse
import csv
import html
import io
import json
import os
import re
import sys
from collections import defaultdict
from pathlib import Path
from urllib.parse import parse_qs, urlsplit

ROOT = Path(__file__).resolve().parents[1]
WORLDDATA = Path(os.environ.get("WORLDDATA_ROOT", ROOT.parent / "worlddata"))
FIXTURES = WORLDDATA / "fixtures"
DOCS = ROOT / "docs"
SURVEY = DOCS / "feed-survey.csv"
FIELDS = ("Topic", "Reference", "Host", "Source URL", "Listed in", "Channels",
          "Feed choices", "Archive choices", "Local choices")
JOIN = " / "


def curated():
    rows = {}
    with SURVEY.open(encoding="utf-8", newline="") as src:
        for r in csv.DictReader(src):
            if "Survey" in r["Listed in"].split(JOIN):
                link = r["Source URL"]
                if link in rows or not r["Reference"] or not r["Topic"]:
                    raise ValueError(f"Duplicate or incomplete survey entry for {link}")
                rows[link] = (r["Topic"], r["Reference"])
    if not rows:
        raise ValueError("No curated survey entries found")
    return rows


def named_links(file):
    result = {}
    topic = "Locations"
    for line in file.read_text(encoding="utf-8").splitlines():
        if line.startswith("## "):
            topic = line[3:]
        for name, url in re.findall(r"\[([^\[\]]+)\]\(<?(https://[^\s>)]+)>?\)", line):
            result.setdefault(html.unescape(url), (topic, name.replace(chr(96), "")))
    return result


def place_index(items):
    groups = defaultdict(list)
    keys = set()
    for p in items:
        key = (p["kind"], p["id"])
        if key in keys or p["access"] not in ("FEED", "ARCHIVE", "LOCAL"):
            raise ValueError(f"Duplicate or unknown selection {key}")
        keys.add(key)
        groups[p["source"]].append(p)
    if not groups:
        raise ValueError("Empty Places export")
    return groups


def unique(strings):
    return JOIN.join(sorted(set(strings)))


def describe(places):
    topics = unique(group for p in places for _, group in p["paths"])
    names = unique(f'{p["name"]} ({p["region"]})' for p in places)
    return topics, names if len(names) <= 180 else f'{places[0]["channel"]} ({len(places)} selections)'


def host(link):
    parts = urlsplit(link)
    params = {name.lower() for name in parse_qs(parts.query)}
    if (parts.scheme != "https" or not parts.hostname or parts.username is not None
            or params.intersection({"key", "token", "access_token", "apikey", "api_key"})):
        raise ValueError("Expected a public HTTPS source URL")
    return parts.hostname


def render(catalog):
    surveyed = curated()
    locations = place_index(catalog)
    review = named_links(DOCS / "source-decisions.md")
    guide = named_links(DOCS / "location-sources.md")
    atlas = FIXTURES / "atlas"
    guide.update(named_links(DOCS / "global-atlas.md"))
    guide.update(named_links(DOCS / "country-climate.md"))
    guide.update(named_links(atlas / "README.md"))
    guide.update(named_links(atlas.parent / "observations" / "README.md"))
    for index in (DOCS / "atlas-indicators.md", atlas.parent / "observations" / "world-series.md"):
        for link, (_, name) in named_links(index).items():
            if link.startswith("https://data.worldbank.org/indicator/"):
                guide[link] = ("World Development Indicators", name)
    notes = set(guide)
    for readme in FIXTURES.glob("*/README.md"):
        text = readme.read_text(encoding="utf-8")
        notes.update(html.unescape(u) for u in re.findall(r'https://[^\s)>\x60"\]]+', text))
    records = []
    for link in surveyed.keys() | locations.keys() | review.keys() | guide.keys():
        choices = locations.get(link, [])
        title = surveyed.get(link) or (describe(choices) if choices else None)
        topic, label = title or review.get(link) or guide[link]
        places = [("Survey", surveyed), ("Places", locations), ("Source notes", notes),
                  ("Source review", review)]
        listed = JOIN.join(name for name, refs in places if link in refs)
        channels = unique(p["channel"] for p in choices)
        feed = sum(p["access"] == "FEED" for p in choices)
        archive = sum(p["access"] == "ARCHIVE" for p in choices)
        row = (topic, label, host(link), link, listed, channels, feed, archive, len(choices) - feed - archive)
        if any(re.search(r"^\s*[=+@-]|[\t\r\n]", value) for value in row[:6]):
            raise ValueError(f"Unexpected spreadsheet field for {link}")
        records.append(row)
    buf = io.StringIO()
    writer = csv.writer(buf, lineterminator="\n")
    writer.writerow(FIELDS)
    writer.writerows(sorted(records, key=lambda r: (r[0].casefold(), r[2], r[1].casefold(), r[3])))
    return buf.getvalue()


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--check", action="store_true", help="fail if the published index is stale")
    args = parser.parse_args()
    table = render(json.load(sys.stdin.buffer))
    if args.check:
        if SURVEY.read_text(encoding="utf-8") != table:
            sys.exit("docs/feed-survey.csv needs refreshing")
    else:
        temp = SURVEY.with_suffix(".csv.tmp")
        temp.write_text(table, encoding="utf-8", newline="\n")
        temp.replace(SURVEY)
