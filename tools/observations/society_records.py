"""Eurostat Horizon series: consumer prices, housing space, green economy, cultural work."""

import json

import civic
from io_data import emit, get

QUERIES = {
    "prc_hicp_manr": (
        "?lang=en&coicop=CP00&coicop=CP01&coicop=NRG&coicop=SERV"
        "&coicop=TOT_X_NRG_FOOD&sinceTimePeriod=1997-01&untilTimePeriod=2025-12"
    ),
    "ilc_lvho05a": "?lang=en&age=TOTAL&sex=T&unit=PC&sinceTimePeriod=2003&untilTimePeriod=2025",
    "env_ac_egss1": (
        "?lang=en&nace_r2=TOTAL&ceparema=TOTAL&na_item=EMP_DC"
        "&ty=TOT_EGSS&unit=FTE&sinceTimePeriod=2000&untilTimePeriod=2025"
    ),
    "gov_10a_exp": (
        "?lang=en&cofog99=GF05&na_item=TE&sector=S13"
        "&unit=PC_GDP&sinceTimePeriod=2000&untilTimePeriod=2025"
    ),
    "cult_emp_sex": "?lang=en&sinceTimePeriod=2011&untilTimePeriod=2025",
}


def normalize_flag(flag):
    """Map Eurostat status flags into pack.validate's allowed set or None (gap)."""
    if not flag:
        return ""
    if any(ch in flag for ch in "bcumnzsC:|"):
        return None
    cleaned = flag.replace("d", "")
    if not cleaned:
        return ""
    if not set(cleaned) <= {"e", "p", "i"}:
        return None
    if "e" in cleaned and "p" in cleaned:
        return "ep"
    for code in ("e", "p", "i"):
        if code in cleaned:
            return code
    return ""


class FilteredCube(civic.Cube):
    """Eurostat JSON-stat cube with explicit query filters and normalized flags."""

    def __init__(self, code, query=None, *, allow_negative=False):
        self.code = code
        self.allow_negative = allow_negative
        if query is None:
            query = QUERIES.get(code, "?lang=en" + civic.FILTERS.get(code, ""))
        path = get(f"es-{code}.json", civic.API + code + query)
        self.table = json.loads(path.read_bytes())
        self.geo = self.table["dimension"]["geo"]["category"]["label"]
        self.url = civic.WEB + code + "/default/table?lang=en"
        self.axes = {}
        stride = 1
        for axis in reversed(self.table["id"]):
            index = self.table["dimension"][axis]["category"]["index"]
            self.axes[axis] = {key: i * stride for key, i in index.items()}
            stride *= len(index)
        self.flags = self.table.get("status") or {}

    def read(self, allow_negative=None, **selection):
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
        flag = normalize_flag(self.flags.get(key, ""))
        if flag is None:
            return None
        value = self.table["value"].get(key)
        if value is None:
            return None
        signed = self.allow_negative if allow_negative is None else allow_negative
        if not signed and value < 0:
            raise ValueError(self.code, key, value)
        return value, flag


def build_consumer_prices(hicp):
    """Build monthly HICP annual rate series (1997-01..2025-12) on a shared % scale."""
    specs = [
        (hicp, label, "%", {"coicop": key})
        for key, label in [
            ("CP00", "All items"),
            ("CP01", "Food"),
            ("NRG", "Energy"),
            ("SERV", "Services"),
            ("TOT_X_NRG_FOOD", "Core"),
        ]
    ]
    note = (
        "Monthly HICP annual rate of change (%) across headline, food, energy, "
        "services, and core (excluding energy, food, alcohol and tobacco). "
        "Shared scale; breaks and withheld values omitted."
    )
    items = civic.rows(
        hicp,
        civic.months(1997),
        specs,
        "Month",
        note,
        overlay=True,
        min_count=120,
    )
    return civic.ordered(
        (r for r in items if any(s["name"] == "All items" for s in r["series"])),
        "DE",
    )


def build_housing_space(overcrowding):
    """Build EU-SILC overcrowding rates by income threshold on a shared % scale."""
    dates = [
        d for d in civic.ANNUAL if d >= "2003" and d in overcrowding.axes["time"]
    ]
    specs = [
        (
            overcrowding,
            label,
            "%",
            {"age": "TOTAL", "sex": "T", "unit": "PC", "rskpovth": key},
        )
        for key, label in [
            ("TOTAL", "All"),
            ("B_60", "Below 60%"),
            ("A_60", "Above 60%"),
        ]
    ]
    note = (
        "EU-SILC overcrowding rate (%) for the total population, split at 60% of "
        "national median equivalised disposable income. Shared scale; breaks and "
        "withheld values omitted."
    )
    return civic.ordered(
        civic.rows(overcrowding, dates, specs, "Year", note, overlay=True, min_count=8),
        "IT",
    )


def build_green_economy(egss, gov):
    """Pair EGSS employment (FTE) with COFOG GF05 spending (% GDP) on separate scales."""
    dates = [
        d
        for d in civic.ANNUAL
        if d >= "2000" and (d in egss.axes["time"] or d in gov.axes["time"])
    ]
    specs = [
        (
            egss,
            "Green jobs",
            "FTE",
            {
                "nace_r2": "TOTAL",
                "ceparema": "TOTAL",
                "na_item": "EMP_DC",
                "ty": "TOT_EGSS",
                "unit": "FTE",
            },
        ),
        (
            gov,
            "Env. spending",
            "% GDP",
            {
                "cofog99": "GF05",
                "na_item": "TE",
                "sector": "S13",
                "unit": "PC_GDP",
            },
        ),
    ]
    note = (
        "Environmental goods and services sector (EGSS) employment in FTE vs "
        "general-government environmental protection expenditure (COFOG GF05) as "
        "% of GDP (net ESA 2010 outlays can be negative). Separate scales; breaks "
        "and withheld values omitted."
    )
    items = civic.rows(
        egss,
        dates,
        specs,
        "Year",
        note,
        places=egss.geo | gov.geo,
        overlay=False,
        min_count=6,
    )
    return sorted(items, key=lambda r: (r["id"] != "DE", len(r["series"]) < 2, r["name"]))


def build_cultural_work(culture):
    """Build cultural employment headcount and sex-specific employment shares."""
    dates = [d for d in civic.ANNUAL if d >= "2011" and d in culture.axes["time"]]
    specs = [
        (culture, "Cultural jobs", "k jobs", {"unit": "THS_PER", "sex": "T"}),
        (culture, "All share", "% emp", {"unit": "PC_EMP", "sex": "T"}),
        (culture, "Female share", "% emp", {"unit": "PC_EMP", "sex": "F"}),
        (culture, "Male share", "% emp", {"unit": "PC_EMP", "sex": "M"}),
    ]
    note = (
        "Cultural employment headcount (thousands of persons) and shares: "
        "% of total employment (All), % of female employment (Female), and "
        "% of male employment (Male). Separate scales; breaks and withheld "
        "values omitted."
    )
    return civic.ordered(
        civic.rows(culture, dates, specs, "Year", note, overlay=False, min_count=6),
        "FR",
    )


def main():
    emit(
        "consumer_prices",
        build_consumer_prices(FilteredCube("prc_hicp_manr", allow_negative=True)),
    )
    emit("housing_space", build_housing_space(FilteredCube("ilc_lvho05a")))
    emit(
        "green_economy",
        build_green_economy(
            FilteredCube("env_ac_egss1"),
            FilteredCube("gov_10a_exp", allow_negative=True),
        ),
    )
    emit("cultural_work", build_cultural_work(FilteredCube("cult_emp_sex")))


if __name__ == "__main__":
    main()
