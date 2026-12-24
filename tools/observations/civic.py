"""Eurostat JSON-stat tables. Slice named dimensions, including sparse flags."""

import json
import re

from io_data import emit, get, rec

API = "https://ec.europa.eu/eurostat/api/dissemination/statistics/1.0/data/"
WEB = "https://ec.europa.eu/eurostat/databrowser/view/"
CREDIT = "Eurostat / European Union"
ANNUAL = list(map(str, range(1990, 2026)))
FILTERS = {
    "tour_occ_nim": "&nace_r2=I551-I553&unit=NR&sinceTimePeriod=2015-01&untilTimePeriod=2025-12",
    "tour_occ_nin2m": "&nace_r2=I551-I553&unit=NR&c_resid=TOTAL&sinceTimePeriod=2015-01&untilTimePeriod=2025-12",
    "rail_pa_quartal": "&sinceTimePeriod=2015-Q1",
}


class Cube:
    def __init__(self, code):
        self.code = code
        path = get(f"es-{code}.json", API + code + "?lang=en" + FILTERS.get(code, ""))
        self.table = json.loads(path.read_bytes())
        self.geo = self.table["dimension"]["geo"]["category"]["label"]
        self.url = WEB + code + "/default/table?lang=en"
        self.axes = {}
        stride = 1
        for axis in reversed(self.table["id"]):
            index = self.table["dimension"][axis]["category"]["index"]
            self.axes[axis] = {key: i * stride for key, i in index.items()}
            stride *= len(index)
        self.flags = self.table.get("status", {})

    def read(self, allow_negative=False, **selection):
        if selection.keys() - self.axes.keys():
            raise ValueError(selection)
        offset = 0
        for axis, index in self.axes.items():
            if axis in selection:
                if selection[axis] not in index:
                    if axis not in {"geo", "time"}:
                        raise ValueError(axis, selection[axis])
                    return None
                offset += index[selection[axis]]
            elif len(index) != 1:
                raise ValueError(self.code, axis)
        key = str(offset)
        # A break also marks the beginning of a new time series segment.
        # Blanking the break observation prevents linking incompatible years.
        flag = self.flags.get(key, "")
        if flag in ("m", "|C", "u", "n") or "b" in flag:
            return None
        if flag not in ("", "e", "p", "ep", "i"):
            raise ValueError(self.code, flag)
        value = self.table["value"].get(key)
        if value is not None and not allow_negative and value < 0:
            raise ValueError(self.code, key, value)
        return value, flag


def rows(
    cube,
    dates,
    specs,
    axis,
    note,
    *,
    places=None,
    region=False,
    overlay=True,
    min_count=8,
):
    for code, title in (places or cube.geo).items():
        if not re.fullmatch("[A-Z]{2}[A-Z0-9]{2}" if region else "[A-Z]{2}", code):
            continue
        if region and code[:2] not in cube.geo:
            continue
        series = []
        for table, name, unit, extra in specs:
            readings = []
            for date in dates:
                dims = dict(extra, geo=code)
                if region:
                    dims.update(month="M" + date[-2:], time=date[:4])
                else:
                    dims.update(time=date)
                readings.append(table.read(**dims) or (None, ""))
            values, flags = zip(*readings)
            if sum(v is not None for v in values) >= min_count:
                series.append((name, unit, values, flags))
        if not series:
            continue
        row = rec(
            code,
            title,
            cube.geo[code[:2]] + " / NUTS 2" if region else "Europe / " + code,
            CREDIT + " / " + ", ".join(dict.fromkeys(c.code for c, *_ in specs)),
            cube.url,
            note,
            axis,
            # Numeric calendar coordinates survive switching between national
            # (2015-) and regional (2020-) series, even at a missing sample.
            [int(d[:4]) * 12 + int(d[-2:]) - 1 for d in dates]
            if axis == "Month"
            else range(len(dates)),
            dates,
            [(n, u, v) for n, u, v, _ in series],
            overlay=overlay,
        )
        for field, (*_, flags) in zip(row["series"], series, strict=True):
            if any(flags):
                field["flags"] = flags
        yield row


def ordered(items, first):
    return sorted(items, key=lambda r: (r["id"] != first, r["name"]))


def months(start):
    return [
        f"{year}-{month:02}" for year in range(start, 2026) for month in range(1, 13)
    ]


def main():
    annual = Cube("tour_occ_nim")
    regions = Cube("tour_occ_nin2m")
    note = "Guest nights in commercial lodging. Domestic and foreign refer to residence. Breaks and low-reliability values omitted."
    visits = rows(
        annual,
        months(2015),
        [
            (
                annual,
                label,
                "nights",
                {"c_resid": key, "unit": "NR", "nace_r2": "I551-I553"},
            )
            for key, label in [
                ("TOTAL", "Total"),
                ("DOM", "Residents"),
                ("FOR", "Visitors"),
            ]
        ],
        "Month",
        note,
        min_count=72,
    )
    local = rows(
        regions,
        months(2020),
        [
            (
                regions,
                "Total",
                "nights",
                {"c_resid": "TOTAL", "unit": "NR", "nace_r2": "I551-I553"},
            )
        ],
        "Month",
        "All guests, commercial lodging. NUTS 2 region. Compare the same month across years.",
        region=True,
        min_count=48,
    )
    emit("nights", ordered(visits, "HR") + ordered(local, "ES70"))
    rail = Cube("rail_pa_quartal")
    quarters = [f"{y}-Q{q}" for y in range(2015, 2026) for q in range(1, 5)]
    emit(
        "passengers",
        ordered(
            rows(
                rail,
                quarters,
                [
                    (rail, "Journeys", "k pax", {"unit": "THS_PAS"}),
                    (rail, "Distance", "M pax-km", {"unit": "MIO_PKM"}),
                ],
                "Quarter",
                "Quarterly detailed reporting. Separate scales for passengers and passenger distance.",
                overlay=False,
                min_count=20,
            ),
            "DE",
        ),
    )
    for table, group, axis, columns, unit, first in [
        (
            "tran_hv_psmod",
            "travel",
            "vehicle",
            [("CAR", "Car"), ("TRN", "Rail"), ("BUS_TOT", "Coach / bus")],
            "% pax-km",
            "CH",
        ),
        (
            "tran_hv_frmod",
            "freight",
            "tra_mode",
            [("ROAD", "Road"), ("RAIL", "Rail"), ("IWW", "Waterway")],
            "% t-km",
            "NL",
        ),
    ]:
        cube = Cube(table)
        emit(
            group,
            ordered(
                rows(
                    cube,
                    [d for d in ANNUAL if d in cube.axes["time"]],
                    [
                        (cube, name, unit, {axis: key, "unit": "PC"})
                        for key, name in columns
                    ],
                    "Year",
                    "Inland transport shares by distance. Rounded modes need not sum to 100%. Breaks omitted.",
                ),
                first,
            ),
        )
    circular = Cube("sdg_12_41")
    recycling = Cube("sdg_11_60")
    years = [
        d for d in ANNUAL if d in circular.axes["time"] or d in recycling.axes["time"]
    ]
    emit(
        "reuse",
        ordered(
            rows(
                circular,
                years,
                [
                    (circular, "Circular use", "%", {"unit": "PC"}),
                    (recycling, "Waste recycled", "%", {"unit": "PC"}),
                ],
                "Year",
                "Secondary materials as a share of material use vs recycled share of municipal waste. Different denominators.",
                places=circular.geo | recycling.geo,
            ),
            "NL",
        ),
    )
    heat = Cube("sdg_07_60")
    emit(
        "heating",
        ordered(
            rows(
                heat,
                [d for d in ANNUAL if d in heat.axes["time"]],
                [
                    (heat, label, "%", {"unit": "PC", "rskpovth": code})
                    for label, code in [
                        ("All", "TOTAL"),
                        ("Below 60%", "B_60"),
                        ("Above 60%", "A_60"),
                    ]
                ],
                "Year",
                "People unable to heat home adequately. Income split at 60% of national median equivalised income.",
            ),
            "PT",
        ),
    )


if __name__ == "__main__":
    main()
