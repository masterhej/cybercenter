"""Lakewide indicators with source-specific periods and footprints."""

import csv
import re
from datetime import date, timedelta

from io_data import FIXTURES, emit, get, rec


def lakes():
    url = "https://www.canada.ca/en/environment-climate-change/services/ice-forecasts-observations/latest-conditions/climatology/great-lakes-coverage-graph-1972-2016.html"
    cells = re.findall(
        r"<td[^>]*>([^<>]+)<", get("canlake", url).read_text(encoding="utf-8")
    )
    years = []
    labels = []
    maxima = []
    timing = []
    for year, stamp, value in zip(*[iter(cells)] * 3, strict=True):
        start = int(year[:4])
        day = date.fromisoformat(stamp)
        assert day.year == start + 1 and 0 < float(value) <= 1
        years.append(start + 1)
        labels.append(stamp)
        maxima.append(round(float(value) * 100, 2))
        timing.append((day - date(start, 12, 1)).days)
    assert years == list(range(1973, 2021))
    yield rec(
        "basin",
        "Great Lakes / winter peaks",
        "1972-2020",
        "Canadian Ice Service",
        url,
        "Peak week by winter. Published total concentration. Dates identify peak weeks rather than daily extremes.",
        "Date",
        years,
        labels,
        [("Total concentration", "%", maxima), ("Timing", "days from Dec 1", timing)],
    )
    names = ["Superior", "Michigan", "Huron", "Erie", "Ontario", "St. Clair"]
    url = "https://apps.glerl.noaa.gov/coastwatch/ftp/glsea/avgtemps/2013/glsea-temps2013_1024.dat"
    rows = [
        line.split()
        for line in get("water2013", url).read_text(encoding="utf-8").splitlines()
        if line.strip().startswith("2013 ")
    ]
    assert [int(r[1]) for r in rows] == list(range(1, 366))
    temps = [
        (
            name,
            "deg C",
            [
                float(row[j + 2]) if -2 <= float(row[j + 2]) < 40 else None
                for row in rows
            ],
        )
        for j, name in enumerate(names)
    ]
    yield rec(
        "glsea-2013",
        "Surface temperatures",
        "2013",
        "NOAA GLSEA",
        url,
        "Lakewide daily surface estimates. Common temperature scale. No overlap with the February replays.",
        "Date",
        range(365),
        [str(date(2013, 1, 1) + timedelta(days=d)) for d in range(365)],
        temps,
        overlay=True,
    )
    with (FIXTURES / "superior_ice/published.csv").open() as f:
        rows = list(csv.DictReader(f))
    for y in [2014, 2024]:
        tracks = [
            (name, "%", [float(r[str(y)]) for r in rows if r["lake"] == key])
            for name, key in zip(
                names, ["superior", "michigan", "huron", "erie", "ontario", "st-clair"]
            )
        ]
        assert all(len(v) == 28 for _, _, v in tracks)
        yield rec(
            "six-" + str(y),
            "Six lakes / February " + str(y),
            "Great Lakes",
            "NOAA GLERL",
            "https://doi.org/10.7265/krkb-f591",
            "Published lake percentages. Each basin has its own water area. No unweighted basin average.",
            "Date",
            range(28),
            [str(date(y, 2, i + 1)) for i in range(28)],
            tracks,
            overlay=True,
        )


if __name__ == "__main__":
    emit("winters", lakes())
