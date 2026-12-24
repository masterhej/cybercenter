"""Horizon planet-science observation builders: ocean heat, glaciers, snow, paleoclimate."""

import csv
import io
import math
import re
from datetime import date, timedelta
from pathlib import PurePosixPath
from zipfile import ZipFile

from io_data import emit, get, rec

NCEI_OCEAN_BASE = "https://www.ncei.noaa.gov/data/oceans/woa/DATA_ANALYSIS/"
OCEAN_START_YEAR = 1955
OCEAN_DEEP_START_YEAR = 2005
OCEAN_END_YEAR = 2025
OCEAN_BASINS = (
    ("w", "world", "World", "Global Ocean"),
    ("a", "atlantic", "Atlantic", "Atlantic Ocean"),
    ("p", "pacific", "Pacific", "Pacific Ocean"),
    ("i", "indian", "Indian", "Indian Ocean"),
)

WGMS_AMCE_URL = "https://wgms.ch/downloads/wgms-amce-2026-02-10.zip"
WGMS_AMCE_DOI = "https://doi.org/10.5904/wgms-amce-2026-02-10"
GLACIER_START_YEAR = 1976
GLACIER_END_YEAR = 2025
RGI_REGIONS = {
    "ALA": "Alaska",
    "WNA": "Western Canada and US",
    "ACN": "Arctic Canada North",
    "ACS": "Arctic Canada South",
    "GRL": "Greenland Periphery",
    "ISL": "Iceland",
    "SJM": "Svalbard and Jan Mayen",
    "SCA": "Scandinavia",
    "RUA": "Russian Arctic",
    "ASN": "North Asia",
    "CEU": "Central Europe",
    "CAU": "Caucasus and Middle East",
    "ASC": "Central Asia",
    "ASW": "South Asia West",
    "ASE": "South Asia East",
    "TRP": "Low Latitudes",
    "SA1": "Southern Andes (Patagonia)",
    "SA2": "Southern Andes (Central)",
    "NZL": "New Zealand",
    "ANT": "Antarctic and Subantarctic",
}

SNOW_CDR_URL = (
    "https://www.ncei.noaa.gov/data/snow-cover-extent/access/"
    "nhsce_v01r01_19661004_20261130.nc"
)
SNOW_START_YEAR = 1967
SNOW_END_YEAR = 2025
SNOW_REGIONS = (
    ("nh-land", "Northern Hemisphere", "NH Land (incl. Greenland)"),
    ("eurasia", "Eurasia", "NH Land (lon >= -11 deg)"),
    ("north-america", "North America", "NH Land (lon < -11 deg, incl. Greenland)"),
)

PAGES2K_URL = (
    "https://www.ncei.noaa.gov/pub/data/paleo/pages2k/"
    "neukom2019temp/pages2k_ngeo19_recons.nc"
)
PAGES2K_METHODS = (
    ("LMRv2.1", "lmr-v2-1"),
    ("BHM", "bhm"),
    ("DA", "da"),
    ("CPS", "cps"),
    ("OIE", "oie"),
    ("PAI", "pai"),
    ("PCR", "pcr"),
    ("M08", "m08"),
)

MILLER_URL = "https://doi.pangaea.de/10.1594/PANGAEA.923139?format=textfile"
MILLER_DOI = "https://doi.org/10.1594/PANGAEA.923139"
STERN_URL = "https://doi.pangaea.de/10.1594/PANGAEA.891137?format=textfile"
STERN_DOI = "https://doi.org/10.1594/PANGAEA.891137"
STERN_BASINS = (
    ("stern-2018-int-na", "Intermediate North Atlantic", "North Atlantic"),
    ("stern-2018-deep-na", "Deep North Atlantic", "North Atlantic"),
    ("stern-2018-int-sa", "Intermediate South Atlantic", "South Atlantic"),
    ("stern-2018-deep-sa", "Deep South Atlantic", "South Atlantic"),
    ("stern-2018-int-pac", "Intermediate Pacific", "Pacific Ocean"),
    ("stern-2018-deep-pac", "Deep Pacific", "Pacific Ocean"),
    ("stern-2018-deep-ind", "Deep Indian", "Indian Ocean"),
)


def _parse_optional_float(token, *, sentinel=None):
    text = token.strip()
    if not text or text.lower() in {"nan", "na", "null", "inf", "-inf"}:
        return None
    value = float(text)
    if not math.isfinite(value):
        return None
    if sentinel is not None and abs(value) >= sentinel:
        return None
    return value


def parse_ocean_table(text, *, start_year=1955, end_year=2025, with_se=True):
    """Parse a NOAA NCEI WOA basin yearly .dat file into year->value mappings."""
    values = {}
    errors = {}
    min_cols = 3 if with_se else 2
    for raw in text.splitlines():
        line = raw.strip()
        if not line or line.startswith("#"):
            continue
        parts = line.split()
        if parts[0].upper() == "YEAR":
            continue
        if len(parts) < min_cols:
            raise ValueError(f"Short ocean row: {line!r}")
        year = int(float(parts[0]))
        if not start_year <= year <= end_year:
            continue
        if year in values:
            raise ValueError(f"Duplicate year {year} in ocean table")
        values[year] = _parse_optional_float(parts[1], sentinel=999.0)
        if with_se:
            errors[year] = _parse_optional_float(parts[2], sentinel=999.0)
    return values, errors


def build_ocean_basin_record(
    place_id, name, region, url, h700_text, h2000_text, temp_text, salt_text
):
    """Assemble one basin record for ocean_heat without coordinates or pentads."""
    years = list(range(OCEAN_START_YEAR, OCEAN_END_YEAR + 1))
    h700, se700 = parse_ocean_table(
        h700_text, start_year=OCEAN_START_YEAR, end_year=OCEAN_END_YEAR, with_se=True
    )
    h2000, se2000 = parse_ocean_table(
        h2000_text,
        start_year=OCEAN_DEEP_START_YEAR,
        end_year=OCEAN_END_YEAR,
        with_se=True,
    )
    temp, _ = parse_ocean_table(
        temp_text, start_year=OCEAN_START_YEAR, end_year=OCEAN_END_YEAR, with_se=False
    )
    salt, _ = parse_ocean_table(
        salt_text,
        start_year=OCEAN_DEEP_START_YEAR,
        end_year=OCEAN_END_YEAR,
        with_se=False,
    )
    return rec(
        place_id,
        name,
        region,
        "NOAA NCEI / WOA Data Analysis",
        url,
        "Yearly 0-700 m heat and temperature from 1955; yearly 0-2000 m heat and 0-700 m salinity start in 2005 (earlier years blank, never pentads). Independent scales.",
        "Year",
        years,
        [str(y) for y in years],
        [
            ("0-700 m heat", "10^22 J", [h700.get(y) for y in years]),
            ("0-700 m SE", "10^22 J", [se700.get(y) for y in years]),
            ("0-2000 m heat", "10^22 J", [h2000.get(y) for y in years]),
            ("0-2000 m SE", "10^22 J", [se2000.get(y) for y in years]),
            ("0-700 m temp", "deg C", [temp.get(y) for y in years]),
            ("0-700 m salt", "PSS", [salt.get(y) for y in years]),
        ],
    )


def ocean_heat():
    records = []
    for code, place_id, name, region in OCEAN_BASINS:
        url_700 = f"{NCEI_OCEAN_BASE}3M_HEAT_CONTENT/DATA/basin/yearly/h22-{code}0-700m.dat"
        url_2000 = f"{NCEI_OCEAN_BASE}3M_HEAT_CONTENT/DATA/basin/yearly/h22-{code}0-2000m.dat"
        url_temp = f"{NCEI_OCEAN_BASE}3M_HEAT_CONTENT/DATA/basin/yearly_mt/T-dC-{code}0-700m.dat"
        url_salt = f"{NCEI_OCEAN_BASE}SAL_ANOM/DATA/basin/yearly_ms/S-pss-{code}0-700m.dat"
        records.append(
            build_ocean_basin_record(
                place_id,
                name,
                region,
                url_700,
                get(f"ohc-700m-{code}.dat", url_700).read_text(encoding="utf-8"),
                get(f"ohc-2000m-{code}.dat", url_2000).read_text(encoding="utf-8"),
                get(f"ocean-t-700m-{code}.dat", url_temp).read_text(encoding="utf-8"),
                get(f"ocean-s-700m-{code}.dat", url_salt).read_text(encoding="utf-8"),
            )
        )
    return records


def _glacier_record(archive, member, *, is_global):
    if is_global:
        place_id, name, region = "global", "Global", "All RGI regions"
    else:
        code = PurePosixPath(member).stem
        if code not in RGI_REGIONS:
            raise ValueError(f"Unknown RGI region code: {code!r}")
        place_id, name, region = f"rgi-{code.lower()}", RGI_REGIONS[code], f"RGI {code}"
    required = {"year", "gt", "gt_sigma", "mwe", "mwe_sigma"}
    by_year = {}
    with archive.open(member) as raw:
        reader = csv.DictReader(io.TextIOWrapper(raw, encoding="utf-8-sig"))
        fields = set(reader.fieldnames or ())
        if not required <= fields:
            raise ValueError(f"{member} missing columns: {sorted(required - fields)}")
        for row in reader:
            year = int(row["year"].strip())
            if not GLACIER_START_YEAR <= year <= GLACIER_END_YEAR:
                continue
            if year in by_year:
                raise ValueError(f"Duplicate year {year} in {member}")
            by_year[year] = (
                _parse_optional_float(row["gt"]),
                _parse_optional_float(row["gt_sigma"]),
                _parse_optional_float(row["mwe"]),
                _parse_optional_float(row["mwe_sigma"]),
            )
    if not by_year:
        raise ValueError(f"No glacier rows in {member}")
    years = list(range(min(by_year), max(by_year) + 1))
    empty = (None, None, None, None)
    cols = [by_year.get(y, empty) for y in years]
    return rec(
        place_id,
        name,
        region,
        "WGMS / AMCE 2026-02-10",
        WGMS_AMCE_DOI,
        "Annual mass-change estimates. Hydrological years differ by hemisphere. Positive values indicate mass gain; sigmas are magnitudes. Independent scales.",
        "Year",
        years,
        [str(y) for y in years],
        [
            ("Mass change", "Gt", [c[0] for c in cols]),
            ("Mass sigma", "Gt", [c[1] for c in cols]),
            ("Specific balance", "m w.e.", [c[2] for c in cols]),
            ("Balance sigma", "m w.e.", [c[3] for c in cols]),
        ],
    )


def parse_glacier_zip(zip_path, *, expect_all_regions=False):
    """Parse global.csv and sorted region/*.csv from a WGMS AMCE zip archive."""
    with ZipFile(zip_path) as archive:
        names = [
            n
            for n in archive.namelist()
            if not n.startswith("__MACOSX/")
            and not PurePosixPath(n).name.startswith(".")
        ]
        globals_found = [
            n
            for n in names
            if PurePosixPath(n).name == "global.csv"
            and len(PurePosixPath(n).parts) <= 2
        ]
        if len(globals_found) != 1:
            raise ValueError(f"Expected 1 global.csv, found {globals_found!r}")
        regions = sorted(
            (
                n
                for n in names
                if len(PurePosixPath(n).parts) in (2, 3)
                and PurePosixPath(n).parts[-2] == "region"
                and PurePosixPath(n).suffix == ".csv"
            ),
            key=lambda n: PurePosixPath(n).stem,
        )
        if not regions:
            raise ValueError("No region/*.csv entries found in WGMS AMCE zip")
        if expect_all_regions:
            found_codes = {PurePosixPath(n).stem for n in regions}
            if found_codes != set(RGI_REGIONS):
                raise ValueError(
                    f"RGI region mismatch: {sorted(found_codes ^ set(RGI_REGIONS))}"
                )
        records = [_glacier_record(archive, globals_found[0], is_global=True)]
        records.extend(
            _glacier_record(archive, member, is_global=False) for member in regions
        )
        return records


def glacier_regions():
    return parse_glacier_zip(
        get("wgms-amce-2026-02-10.zip", WGMS_AMCE_URL), expect_all_regions=True
    )


def _parse_days_origin(units):
    match = re.match(r"days since (\d{4}-\d{2}-\d{2})", units.strip())
    if not match:
        raise ValueError(f"Unsupported CF time units: {units!r}")
    return date.fromisoformat(match.group(1))


def build_snow_cover_records(monthly_samples):
    """Build the 3 monthly Seasons records (1967-01..2025-12) from weekly samples."""
    months = [
        (y, m)
        for y in range(SNOW_START_YEAR, SNOW_END_YEAR + 1)
        for m in range(1, 13)
    ]
    x = list(range(SNOW_START_YEAR * 12, (SNOW_END_YEAR + 1) * 12))
    labels = [f"{y}-{m:02d}" for y, m in months]
    records = []
    for region_id, name, region_label in SNOW_REGIONS:
        bucket = monthly_samples.get(region_id, {})
        values = []
        for ym in months:
            samples = bucket.get(ym, ())
            values.append(
                round(sum(samples) / len(samples), 3) if len(samples) >= 3 else None
            )
        records.append(
            rec(
                region_id,
                name,
                region_label,
                "NOAA NCEI / Snow Cover CDR v01r01",
                SNOW_CDR_URL,
                "Monthly mean snow-covered land area from weekly CDR grids (C00756). Months with fewer than 3 valid weeks (>=90% land coverage) stay blank.",
                "Month",
                x,
                labels,
                [("Extent", "M km2", values)],
            )
        )
    return records


def snow_cover():
    import numpy as np
    from netCDF4 import Dataset

    path = get("nhsce_v01r01_19661004_20261130.nc", SNOW_CDR_URL)
    samples = {region_id: {} for region_id, _, _ in SNOW_REGIONS}
    with Dataset(path) as ds:
        origin = _parse_days_origin(getattr(ds["time"], "units", ""))
        time_vals = ds["time"][:]
        land = np.asarray(np.ma.filled(ds["land"][:], 0), dtype=bool)
        area = np.asarray(np.ma.filled(ds["area"][:], 0.0), dtype=np.float64)
        lon = np.asarray(np.ma.filled(ds["longitude"][:], np.nan), dtype=np.float64)
        sce_var = ds["snow_cover_extent"]
        if not (land.shape == area.shape == lon.shape == sce_var.shape[1:]):
            raise ValueError("Snow CDR grid shapes do not match")
        masks = {
            "nh-land": land,
            "eurasia": land & (lon >= -11.0),
            "north-america": land & (lon < -11.0),
        }
        totals = {key: int(np.count_nonzero(mask)) for key, mask in masks.items()}
        if any(total == 0 for total in totals.values()):
            raise ValueError(f"Empty snow region mask: {totals!r}")
        for idx, raw_day in enumerate(time_vals):
            if np.ma.is_masked(raw_day):
                continue
            day = origin + timedelta(days=int(raw_day))
            if not SNOW_START_YEAR <= day.year <= SNOW_END_YEAR:
                continue
            frame = sce_var[idx]
            frame_mask = np.ma.getmaskarray(frame)
            snow_cells = np.asarray(np.ma.getdata(frame) == 1, dtype=bool)
            valid_land = (~frame_mask) & land
            ym = (day.year, day.month)
            for key, rmask in masks.items():
                valid_count = int(np.count_nonzero(valid_land & rmask))
                if valid_count / totals[key] >= 0.9:
                    area_mkm2 = (
                        float(
                            np.sum(
                                area[snow_cells & valid_land & rmask],
                                dtype=np.float64,
                            )
                        )
                        / 1e6
                    )
                    samples[key].setdefault(ym, []).append(area_mkm2)
    return build_snow_cover_records(samples)


def build_common_era_record(method, place_id, years, median, lower, upper):
    """Assemble one PAGES2k method record with shared-scale percentile bounds."""
    if len(years) < 2 or not (
        len(years) == len(median) == len(lower) == len(upper)
    ):
        raise ValueError(f"Mismatched Common Era lengths for {method}")
    for i, year in enumerate(years):
        med, lo, hi = median[i], lower[i], upper[i]
        if med is None and lo is None and hi is None:
            continue
        if med is None or lo is None or hi is None or not (lo <= med <= hi):
            raise ValueError(
                f"{method} percentile invariant violated at year {year}: "
                f"{lo!r}, {med!r}, {hi!r}"
            )
    return rec(
        place_id,
        method,
        "Global / PAGES2k",
        "NOAA WDS / PAGES2k (Neukom et al. 2019)",
        PAGES2K_URL,
        "Annual May-April proxy reconstruction relative to 1961-1990 (1-2000 CE). Ensemble median and 2.5th-97.5th percentile bounds; no instrumental splice.",
        "Year",
        years,
        [str(y) for y in years],
        [
            ("Median", "deg C", median),
            ("2.5th pct", "deg C", lower),
            ("97.5th pct", "deg C", upper),
        ],
        overlay=True,
    )


def common_era():
    import numpy as np
    from netCDF4 import Dataset

    path = get("pages2k_ngeo19_recons.nc", PAGES2K_URL)
    records = []
    with Dataset(path) as ds:
        raw_years = np.asarray(np.ma.filled(ds["year"][:], np.nan), dtype=np.float64)
        if not np.isfinite(raw_years).all() or not all(
            float(v).is_integer() for v in raw_years
        ):
            raise ValueError("Invalid PAGES2k year axis")
        years = [int(v) for v in raw_years]
        if years != list(range(1, 2001)):
            raise ValueError("Expected PAGES2k years 1..2000")
        for method, place_id in PAGES2K_METHODS:
            arr = np.asarray(np.ma.filled(ds[method][:], np.nan), dtype=np.float64)
            if arr.ndim != 2 or arr.shape[0] != len(years):
                raise ValueError(f"Unexpected shape for {method}: {arr.shape!r}")
            arr = np.where(np.isfinite(arr), arr, np.nan)
            has_data = np.isfinite(arr).any(axis=1)
            median = [None] * len(years)
            lower = [None] * len(years)
            upper = [None] * len(years)
            if has_data.any():
                pcts = np.nanpercentile(arr[has_data], [50.0, 2.5, 97.5], axis=1)
                for row_idx, med, lo, hi in zip(
                    np.flatnonzero(has_data), pcts[0], pcts[1], pcts[2], strict=True
                ):
                    idx = int(row_idx)
                    median[idx] = round(float(med), 3)
                    lower[idx] = round(float(lo), 3)
                    upper[idx] = round(float(hi), 3)
            records.append(
                build_common_era_record(method, place_id, years, median, lower, upper)
            )
    return records


def _pangaea_rows(text):
    lines = text.lstrip("\ufeff").splitlines()
    end = next((i for i, line in enumerate(lines) if line.strip() == "*/"), None)
    if end is None:
        raise ValueError("Missing PANGAEA header terminator '*/'")
    data_lines = [line for line in lines[end + 1 :] if line.strip()]
    if len(data_lines) < 2:
        raise ValueError("PANGAEA table missing header or data rows")
    header = [col.strip() for col in data_lines[0].split("\t")]
    rows = [line.split("\t") for line in data_lines[1:]]
    return header, rows


def _normalize_age(raw_age):
    age = float(raw_age.strip())
    if not math.isfinite(age) or age < 0:
        raise ValueError(f"Invalid geological age: {raw_age!r}")
    return 0.0 if age == 0 else age


def _dedup_by_age(entries):
    by_age = {}
    for age, values in entries:
        if age in by_age:
            if by_age[age] != values:
                raise ValueError(f"Conflicting readings at age {age:g} ka BP")
            continue
        by_age[age] = values
    ages = sorted(by_age, reverse=True)
    x = [0.0 if age == 0 else -age for age in ages]
    labels = [f"{age:g}" for age in ages]
    return x, labels, [by_age[age] for age in ages]


def parse_miller_2020(text):
    """Parse Miller et al. 2020 (PANGAEA.923139) sea-level proxy TSV."""
    header, rows = _pangaea_rows(text)
    if (
        len(header) != 2
        or "age" not in header[0].lower()
        or "sea lev" not in header[1].lower()
    ):
        raise ValueError(f"Unexpected Miller 2020 header: {header!r}")
    entries = []
    for cols in rows:
        if len(cols) != 2:
            raise ValueError(f"Unexpected Miller 2020 row length: {cols!r}")
        age = _normalize_age(cols[0])
        val = _parse_optional_float(cols[1])
        if val is not None:
            entries.append((age, val))
    if not entries:
        raise ValueError("No valid Miller 2020 rows")
    x, labels, values = _dedup_by_age(entries)
    return rec(
        "miller-2020-sea-level",
        "Miller 2020 sea level",
        "Global",
        "Miller et al. 2020 / PANGAEA.923139 (CC BY 4.0)",
        MILLER_DOI,
        "Cenozoic proxy-based relative sea-level reconstruction (no model simulations). Age in ka BP runs toward present.",
        "ka BP",
        x,
        labels,
        [("Sea level", "m", values)],
    )


def parse_stern_lisiecki_2018(text):
    """Parse Stern & Lisiecki 2018 (PANGAEA.891137) regional benthic d18O TSV."""
    header, rows = _pangaea_rows(text)
    expected_cols = 1 + 3 * len(STERN_BASINS)
    if len(header) != expected_cols or "age" not in header[0].lower():
        raise ValueError(f"Unexpected Stern & Lisiecki header: {header!r}")
    for k in range(len(STERN_BASINS)):
        d18o_header = header[1 + 3 * k].lower()
        if (
            ("d18o" not in d18o_header and "\u03b418o" not in d18o_header)
            or "points" not in header[2 + 3 * k].lower()
            or "std" not in header[3 + 3 * k].lower()
        ):
            raise ValueError(f"Unexpected basin triple header at index {k}: {header!r}")
    records = []
    for k, (place_id, name, region) in enumerate(STERN_BASINS):
        entries = []
        for cols in rows:
            if len(cols) != expected_cols:
                raise ValueError(
                    f"Unexpected Stern & Lisiecki row length: {len(cols)}"
                )
            age = _normalize_age(cols[0])
            d18o = _parse_optional_float(cols[1 + 3 * k])
            cores_raw = _parse_optional_float(cols[2 + 3 * k])
            cores = (
                int(cores_raw)
                if cores_raw is not None and cores_raw.is_integer()
                else cores_raw
            )
            se = _parse_optional_float(cols[3 + 3 * k])
            if d18o is None and se is None and cores is None:
                continue
            entries.append((age, (d18o, se, cores)))
        if not entries:
            raise ValueError(f"No valid rows for {name}")
        x, labels, triples = _dedup_by_age(entries)
        d18o_vals, se_vals, core_vals = zip(*triples, strict=True)
        records.append(
            rec(
                place_id,
                name,
                region,
                "Stern & Lisiecki 2018 / PANGAEA.891137 (CC BY 3.0)",
                STERN_DOI,
                "Regional benthic d18O stack (VPDB), formal standard error, and core count. Age in ka BP runs toward present (chronology assumes constant radiocarbon reservoir age). Higher d18O indicates colder deep ocean or larger ice volume.",
                "ka BP",
                x,
                labels,
                [
                    ("Benthic d18O", "per mil", d18o_vals),
                    ("Std error", "per mil", se_vals),
                    ("Cores", "count", core_vals),
                ],
            )
        )
    return records


def deep_time():
    miller_text = get("pangaea-923139.tsv", MILLER_URL).read_text(encoding="utf-8-sig")
    stern_text = get("pangaea-891137.tsv", STERN_URL).read_text(encoding="utf-8-sig")
    return [parse_miller_2020(miller_text), *parse_stern_lisiecki_2018(stern_text)]


if __name__ == "__main__":
    emit("ocean_heat", ocean_heat())
    emit("glacier_regions", glacier_regions())
    emit("snow_cover", snow_cover())
    emit("common_era", common_era())
    emit("deep_time", deep_time())
