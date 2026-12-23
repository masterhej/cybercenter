"""Monthly World Bank commodity prices in nominal USD, December 2026 issue."""

import re

from io_data import emit, get, rec
from workbook import sheet

URL = "https://thedocs.worldbank.org/en/doc/74e8be41ceb20fa0da750cda2f6b9e4e-0050012026/related/CMO-Historical-Data-Monthly.xlsx"
# Select only comparable physical units within each view. The source's
# footnoted series (**) are omitted rather than assuming reuse rights.
SELECTIONS = (
    (
        "crude",
        "Crude oil",
        "$/bbl",
        [
            "Crude oil, Brent",
            "Crude oil, WTI",
            "Crude oil, Dubai",
            "Crude oil, average",
        ],
    ),
    (
        "gas",
        "Natural gas",
        "$/mmbtu",
        ["Natural gas, US", "Natural gas, Europe", "Liquefied natural gas, Japan"],
    ),
    (
        "metals",
        "Industrial metals",
        "$/mt",
        ["Copper", "Nickel", "Aluminum", "Lead", "Tin", "Zinc"],
    ),
    ("precious", "Precious metals", "$/troy oz", ["Gold", "Platinum", "Silver"]),
    ("grains", "Grain", "$/mt", ["Wheat, US SRW", "Wheat, US HRW", "Maize", "Barley"]),
    (
        "rice",
        "Rice",
        "$/mt",
        ["Rice, Thai 5%", "Rice, Thai 25%", "Rice, Thai A.1", "Rice, Viet Namese 5%"],
    ),
    (
        "oils",
        "Vegetable oils",
        "$/mt",
        [
            "Palm oil",
            "Soybean oil",
            "Rapeseed oil",
            "Sunflower oil",
            "Coconut oil",
            "Palm kernel oil",
        ],
    ),
    (
        "beans",
        "Coffee and cocoa",
        "$/kg",
        ["Cocoa", "Coffee, Arabica", "Coffee, Robusta"],
    ),
    (
        "tea",
        "Tea auctions",
        "$/kg",
        ["Tea, Colombo", "Tea, Kolkata", "Tea, Mombasa", "Tea, avg 3 auctions"],
    ),
    ("sugar", "Sugar", "$/kg", ["Sugar, world", "Sugar, US", "Sugar, EU"]),
    ("fertilizer", "Fertilizers", "$/mt", ["DAP", "TSP", "Urea", "Phosphate rock"]),
)


def build():
    rows = sheet(get("pink.xlsx", URL), 2)
    title, _, _, issue, header, units = [next(rows) for _ in range(6)]
    assert "Pink Sheet" in title["A"] and "December 02, 2026" in issue["A"]
    columns = {v.strip(): k for k, v in header.items()}
    prices = {}
    for row in rows:
        if re.fullmatch(r"(199\d|20[01]\d|202[0-5])M\d\d", row.get("A", "")):
            key = row["A"].replace("M", "-")
            assert key not in prices
            prices[key] = row
    dates = [
        f"{year}-{month:02d}" for year in range(1990, 2026) for month in range(1, 13)
    ]
    assert list(prices) == dates
    for code, title, unit, fields in SELECTIONS:
        series = []
        for name in fields:
            key = columns[name]
            assert units[key].strip() == "(" + unit + ")", (name, units[key])
            values = [row.get(key, "") for row in prices.values()]
            label = (
                name.removeprefix("Crude oil, ")
                .removeprefix("Natural gas, ")
                .replace("Liquefied natural gas, Japan", "Japan LNG")
            )
            series.append(
                (
                    label,
                    unit,
                    [
                        None if v in {"", "…", "..", "...", "#VALUE!"} else float(v)
                        for v in values
                    ],
                )
            )
        yield rec(
            code,
            title,
            "Global markets",
            "World Bank / Pink Sheet / 2 Dec 2026",
            URL,
            "Monthly averages in nominal US dollars. Compare quotes within this market on one scale.",
            "Month",
            range(1990 * 12, 2026 * 12),
            dates,
            series,
            overlay=True,
            aliases=" ".join(fields),
        )


if __name__ == "__main__":
    emit("benchmarks", build())
