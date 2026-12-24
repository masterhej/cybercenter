"""Validate observation pages before embedding independent zlib streams."""

import json
import math
import re
import zlib
from itertools import pairwise

from io_data import CACHE, OUT

# The catalog supplies titles, tags and search. This is the per-group source card.
sources = {
    "assessment": (
        "Signal",
        "IPCC AR6 WGI / Figure 2.11c / CEDA 20211207. CC BY 4.0.",
        "Global annual anomalies relative to 1850-1900. Inputs overlap across analyses.",
        "https://catalogue.ceda.ac.uk/uuid/b953c9c8b41d4339b2a0a80fdc3cb840/",
    ),
    "floats": (
        "Profile",
        "Argo GDAC / delayed-mode core profiles. See the selected float and cycle.",
        "Adjusted temperature, pressure and practical salinity with flags 1 or 2. Depth axis is pressure.",
        "https://doi.org/10.17882/42182",
    ),
    "standards": (
        "Prism",
        "STScI / CALSPEC reference spectra, including model extensions.",
        "Flux and nonzero errors converted from FLAM to Jy. Shapes use separate scales. Colors encode position in each wavelength range.",
        "https://www.stsci.edu/hst/instrumentation/reference-data-for-calibration-and-tools/astronomical-catalogs/calspec",
    ),
    "daily": (
        "Signal",
        "NOAA NCEI / GHCN-Daily, 2021-2025. US station days.",
        "Daily extrema and precipitation. These station series have no homogenization for instrument or site changes.",
        "https://www.ncei.noaa.gov/pub/data/ghcn/daily/readme.txt",
    ),
    "potomac": (
        "Signal",
        "NOAA National Water Prediction Service / Potomac gauge network.",
        "Observed stage and flow. Use station-local datums. The Williamsport observer reports daily.",
        "https://api.water.noaa.gov/nwps/v1/gauges/BRKM2/riverflow",
    ),
    "straits": (
        "Signal",
        "NOAA CO-OPS / six-minute verified water levels. 22-25 Dec 2022.",
        "IGLD 1985 for the St Clair and Detroit waterway. Anchorage and Cape Hatteras use local MLLW.",
        "https://tidesandcurrents.noaa.gov/datum_options.html",
    ),
    "snow": (
        "Signal",
        "Environment and Climate Change Canada / CanSWE v8, Open Government Licence - Canada.",
        "Automated sites with 450 or more paired days in Oct 2021 to Sep 2023. QC flags omitted.",
        "https://zenodo.org/records/19075529",
    ),
    "relative": (
        "Signal",
        "Permanent Service for Mean Sea Level, Dec 17 2026. Holgate et al. 2013. NGL vertical rates per Hammond et al. 2021.",
        "Gauge-local RLR only. Complete unflagged months. NGL vertical rate and formal uncertainty shown separately at matched coordinates.",
        "https://psmsl.org/data/obtaining/",
    ),
    "islands": (
        "Signal",
        "USDA NRCS / Soil Climate Analysis Network / Hawaii and Puerto Rico.",
        "Unfilled daily soil moisture by sensor depth. Shared percent scale.",
        "https://www.nrcs.usda.gov/resources/data-and-reports/soil-climate-analysis-network",
    ),
    "seasons": (
        "Signal",
        "Environment Agency, Open Government Licence v3. Environment and Climate Change Canada, Open Government Licence Canada. Greater Wellington, CC BY 4.0.",
        "Shared discharge scale for both years. Flagged samples omitted.",
        "https://environment.data.gov.uk/hydrology/doc/reference",
    ),
    "fields": (
        "Signal",
        "USGS Geomagnetism / one-minute horizontal field, November 2025.",
        "Shared scale. Planetary Kp reached 8.667 on Nov 12 and at most 1.333 on Nov 14. GFZ, Matzka et al. 2021, CC BY 4.0.",
        "https://geomag.usgs.gov/ws/docs",
    ),
    "barges": (
        "Volume",
        "USDA Agricultural Marketing Service / weekly barge movements, 2019–25.",
        "Grain and non-grain loads are components of the downbound total. Counts are passages, independent of tonnage.",
        "https://agtransport.usda.gov/d/w6ip-grsn",
    ),
    "entries": (
        "Volume",
        "US Bureau of Transportation Statistics / Customs and Border Protection.",
        "Inbound counts by transport mode. Separate from passengers, weight and value. Single-mode ports show just that series.",
        "https://data.bts.gov/d/keg4-3bc2",
    ),
    "stops": (
        "Signal",
        "Fintraffic / Digitraffic rail, CC BY 4.0, Dec 11–17 2026.",
        "Shared delay scale. Only timed stops. Endpoints with no paired time have no recovery estimate.",
        "https://www.digitraffic.fi/en/railway-traffic/",
    ),
    "production": (
        "Signal",
        "Bureau of Economic Analysis / SAGDP9, September 2026 release.",
        "Real state GDP in millions of chained 2017 USD. Industries are selected and must not be summed.",
        "https://www.bea.gov/data/gdp/gdp-state",
    ),
    "finnish": (
        "Volume",
        "Statistics Finland, foreign shipping traffic, table 12iy. CC BY 4.0.",
        "Monthly foreign trade in TEU, all traffic types including transit. Imports and exports round independently.",
        "https://pxdata.stat.fi/PxWeb/pxweb/en/StatFin/StatFin__uvliik/12iy.px/",
    ),
    "partners": (
        "Volume",
        "Eurostat mar_go_qm_c2024 and c2026. Adapted from European Union data. Eurostat bears no responsibility for these changes.",
        "Country and coastal partner areas overlap. Do not sum them. Empty containers are a subset. Missing flows stay blank.",
        "https://ec.europa.eu/eurostat/databrowser/view/mar_go_qm_c2026/default/table?lang=en",
    ),
    "wavefront": (
        "Signal",
        "NOAA NCEI / July 2025 Kamchatka. DART and NOS residuals plus station 46404's recovered recorder.",
        "Switch locations to compare nearest samples at actual UTC times. Mode conflicts and interruptions are blank.",
        "https://www.ncei.noaa.gov/products/natural-hazards/tsunamis-earthquakes-volcanoes/tsunamis/recent-significant-events/kamchatka-jul-2025-tsunami-dart-summary",
    ),
    "compass": (
        "Compass",
        "NOAA NDBC / Central Bering Sea 46035, historical spectral tapes, 2024.",
        "Weekly strongest spectral bin, with all five tables on the same frequency axis. R1 and R2 in archive hundredths.",
        "https://www.ndbc.noaa.gov/station_history.php?station=46035",
    ),
    "byron": (
        "Prism",
        "NSW Government DCCEEW / delayed National Wave Archive. CC BY 4.0, via AODN.",
        "Each seventh midnight scan. Shape relative to the peak, first and second Fourier moment magnitudes. Uncalibrated absolute units omitted.",
        "https://thredds.aodn.org.au/thredds/catalog/Department_of_Planning_and_Environment-New_South_Wales/WAVE-BUOYS/DELAYED/WAVE-SPECTRA/BYRON/catalog.html",
    ),
    "mooring": (
        "Signal",
        "USGS / Monterey Canyon Coordinated Canyon Experiment 2015-2017, MS1.",
        "Hourly bin means. Turbidity and temperature at named heights above bed. Horizontal speed is the first measured ADCP bin.",
        "https://doi.org/10.5066/F7FT8J7Q",
    ),
    "reefs": (
        "Signal",
        "NOAA Coral Reef Watch / regional virtual stations, 2020-25.",
        "The seven-day maximum code is categorical. Codes 3 to 7 correspond to alert levels 1 through 5.",
        "https://coralreefwatch.noaa.gov/product/vs/description.php",
    ),
    "winters": (
        "Signal",
        "Canadian Ice Service, lakewide winter peaks. NOAA GLSEA and NOAA GLERL daily indicators.",
        "Separate windows and products. Daily curves within each panel share a scale. Canadian peak weeks span 48 winters.",
        "https://www.canada.ca/en/environment-climate-change/services/ice-forecasts-observations/latest-conditions/climatology/great-lakes-coverage-graph-1972-2016.html",
    ),
    "array": (
        "Signal",
        "Alaska Volcano Observatory network / EarthScope FDSN. 24 Feb 2022 at Pavlof.",
        "One calibrated pressure scale for six simultaneous infrasound sensors. The time label is the start of each ten-second window.",
        "https://doi.org/10.1016/j.jvolgeores.2025.108465",
    ),
    "planes": (
        "Fault",
        "USGS finite fault inversion products / FSP subfault centers, local east and north, depth positive down.",
        "Each point belongs to its published segment. The lower chart follows file order with breaks between segments.",
        "https://earthquake.usgs.gov/data/finitefault/",
    ),
    "noto": (
        "Signal",
        "USGS Noto Peninsula inversion and two descending resampled ALOS-2 interferograms.",
        "A shared scale compares radar with the model projected into the published look direction. Longitude varies along the latitude axis.",
        "https://earthquake.usgs.gov/earthquakes/eventpage/us6000m0xl/finite-fault",
    ),
    "gps": (
        "Signal",
        "Nevada Geodetic Laboratory / JPLM IGS20 rapid five-minute solutions.",
        "Station positions relative to reported means. Real sample times in UTC. Horizontal and vertical errors are formal sigmas.",
        "https://geodesy.unr.edu/gps_timeseries/readmes/README_kenv.txt",
    ),
    "trop": (
        "Signal",
        "Nevada Geodetic Laboratory / JPLM SINEX troposphere, sampled days in 2026.",
        "Use the source epoch in seconds of day. East and north gradients omitted. This archive is separate from ground motion.",
        "https://geodesy.unr.edu/gps_timeseries/readmes/README_trop2.txt",
    ),
    "energy": (
        "Signal",
        "NESO, GB Carbon Intensity API, RTE éCO2mix via ODRÉ, Bundesnetzagentur SMARD.de. UTC 14–20 July 2025.",
        "Each source keeps its reporting interval, signs and units. No total across these electrical systems.",
        "https://www.neso.energy/data-portal/historic-generation-mix",
    ),
    "migration": (
        "Signal",
        "Aloft BALTRAD VPTS / CC0. Estimates derived from weather radar using vol2bird.",
        "Two dated snapshots of migration. Density requires all ten altitude layers. Missing coverage does not imply zero birds.",
        "https://aloftdata.eu/vpts-csv/",
    ),
    "winds": (
        "Signal",
        "NOAA NCEI Integrated Global Radiosonde Archive / Jan-Nov 2026.",
        "Zonal and meridional winds from exact pressure levels at 00 UTC. No interpolation over missing launches.",
        "https://www.ncei.noaa.gov/products/weather-balloon/integrated-global-radiosonde-archive",
    ),
    "cores": (
        "Profile",
        "NOAA Paleoclimatology / SPICEcore SP19 depth-age models and accumulation.",
        "Native SP19 ice and gas sampling levels. Pressure-style section increases downwards in metres. Age before 1950.",
        "https://doi.org/10.5194/cp-15-1793-2019",
    ),
    "flasks": (
        "Signal",
        "NOAA Global Monitoring Laboratory / surface-flask monthly CO2.",
        "Atlantic station histories include periods without sampling. Year-on-year growth uses only published month pairs.",
        "https://gml.noaa.gov/aftp/data/trace_gases/co2/flask/surface/",
    ),
    "smoke": (
        "Signal",
        "NASA AERONET / station PI Herizal. Level 2.0 direct-sun data at Palangkaraya, Sep 2015.",
        "Shared optical depth scale by wavelength. Aerosol optical depth alone cannot identify a pollutant or quantify surface exposure.",
        "https://aeronet.gsfc.nasa.gov/print_web_data_help_v3.html",
    ),
}


def quoted(x):
    return json.dumps(x, ensure_ascii=False)


SHAPES = {
    "Signal",
    "Profile",
    "Prism",
    "Volume",
    "Radar",
    "Fault",
    "Compass",
    "Lines",
    "Chirp",
    "Seasons",
}
F32_MAX = float.fromhex("0x1.fffffep127")


def check_groups(emitted, groups=sources):
    """Never silently pack stale JSON left behind by an earlier build."""
    missing = groups.keys() - emitted
    extra = emitted - groups.keys()
    if missing or extra:
        raise ValueError(
            f"Observation group mismatch. Missing {sorted(missing)}, unexpected {sorted(extra)}"
        )


def finite(number):
    # JSON booleans are Python integers, but the reader requires JSON numbers.
    return type(number) in (int, float) and math.isfinite(number)


def text(value):
    return isinstance(value, str) and value.strip() and value.isprintable()


def validate_geometry(row):
    key, shape = row["id"], row["shape"]
    if shape not in SHAPES:
        raise ValueError(f"{key} has unknown shape {shape!r}")
    if shape not in {"Radar", "Fault"}:
        if "points" in row:
            raise ValueError(f"{key} has points without a geometry view")
        return
    points = row.get("points", [])
    if len(points) != len(row["x"]):
        raise ValueError(f"{key} needs one point per observation")
    for i, point in enumerate(points):
        # Rust stores (east, north, depth, segment) as (f32, f32, f32, u8).
        if len(point) != 4 or not all(
            finite(v) and abs(v) <= F32_MAX for v in point[:3]
        ):
            raise ValueError(f"{key} has invalid coordinates at point {i}")
        segment = point[3]
        if type(segment) is not int or not 0 <= segment <= 255:
            raise ValueError(f"{key} has invalid segment at point {i}")


def validate_series(row):
    key, fields = row["id"], row["series"]
    if not 1 <= len(fields) <= 6 or (row["shape"] == "Compass" and len(fields) != 5):
        raise ValueError(f"{key} has the wrong field count for {row['shape']}")
    overlay = row.get("overlay", False)
    if not isinstance(overlay, bool) or (
        overlay and len({s["unit"] for s in fields}) != 1
    ):
        raise ValueError(f"{key} needs compatible units for a shared scale")
    for field in fields:
        name = field["name"]
        if not text(name) or not text(field["unit"]):
            raise ValueError(f"{key} needs a field name and unit")
        values = field["values"]
        if "flags" in field:
            flags = field["flags"]
            if len(flags) != len(values) or any(
                f not in {"", "e", "p", "ep", "i"} for f in flags
            ):
                raise ValueError(f"{key} has invalid quality flags")
        if row["shape"] == "Chirp":
            bands = field.get("power", [])
            if len(bands) != 81 or any(
                len(band) != len(values)
                or any(type(v) is not int or not 0 <= v <= 255 for v in band)
                for band in bands
            ):
                raise ValueError(f"{key} needs an 81-bin spectrum at every sample")
        if "power" in field and row["shape"] != "Chirp":
            raise ValueError(f"{key} unexpected frequency data")

        if len(values) != len(row["x"]):
            raise ValueError(f"{key} has mismatched lengths for {name}")
        if sum(v is not None for v in values) < 2 or not all(
            v is None or finite(v) for v in values
        ):
            raise ValueError(f"{key} needs finite readings or null gaps for {name}")


def validate(row):
    key = row["id"]
    if not re.fullmatch("[a-zA-Z0-9_-]+", key):
        raise ValueError(f"Invalid place ID {key!r}")
    if not re.fullmatch(r"https://\S+", row["url"]):
        raise ValueError(f"{key} needs a source URL")
    for k in ("name", "region", "note", "credit", "axis"):
        if not text(row[k]):
            raise ValueError(f"{key} has invalid {k}")
    if "lat" in row or "lon" in row:
        lat, lon = row.get("lat"), row.get("lon")
        if not (
            finite(lat) and finite(lon) and -90 <= lat <= 90 and -180 <= lon <= 180
        ):
            raise ValueError(f"{key} has invalid station coordinates")
    x, labels = row["x"], row["labels"]
    if len(labels) != len(x) or len(x) < 2 or not all(map(text, labels)):
        raise ValueError(f"{key} needs one label per sample on a nontrivial axis")
    if not all(map(finite, x)) or not all(a < b for a, b in pairwise(map(float, x))):
        raise ValueError(f"{key} needs a strictly increasing finite axis")
    if row["shape"] == "Seasons" and (
        len(x) < 24
        or len(x) % 12
        or x[0] % 12
        or any(b != a + 1 for a, b in pairwise(x))
    ):
        raise ValueError(f"{key} needs at least two whole calendar years")
    if row["shape"] == "Chirp" and any(b - a != x[1] - x[0] for a, b in pairwise(x)):
        raise ValueError(f"{key} needs a uniformly sampled detector clock")
    validate_geometry(row)
    validate_series(row)


def pack(groups=sources, name="records"):
    prefix = "" if name == "records" else name.upper() + "_"
    data = bytearray()
    offsets = [0]
    lines = ["// Generated by tools/observations/pack.py"]
    for key, (shape, *card) in groups.items():
        rows = json.loads((CACHE.parent / "sets" / (key + ".json")).read_bytes())
        if not rows or len({r["id"] for r in rows}) != len(rows):
            raise ValueError(f"{key} needs observations with distinct place IDs")
        print(
            key,
            len(rows),
            sum(
                sum(v is not None for v in s["values"])
                for r in rows
                for s in r["series"]
            ),
        )
        # Published coordinates are decimal degrees. 6.283 E is a measured
        # longitude, unrelated to the nearest mathematical constant.
        browse = {"elements": "Species", "wells": "Well", "snow_cover": "Region"}.get(
            key
        )
        if browse and not all(len(row["series"]) == 1 for row in rows):
            raise ValueError(f"{key} must keep its fields accessible")
        if key == "glaciers":
            lines.append(
                "#[allow(clippy::approx_constant)] // Published longitude 6.283 E."
            )
        lines.extend(
            [
                f"pub(super) const {key.upper()}: Group = Group {{",
                f"    book: &{prefix}BOOK,",
                '    browse: Some("' + browse + '"),'
                if browse
                else "    browse: None,",
                f"    first: {len(offsets) - 1},",
                "    places: &[",
            ]
        )
        for row in rows:
            row.setdefault("shape", shape)
            validate(row)
            info = [row.pop(k) for k in ("id", "name", "region")]
            info.extend([row["credit"] + " / " + row["note"], row.pop("url")])
            line = "        Place::new(" + ", ".join(map(quoted, info)) + ")"
            if "lat" in row:
                line += f".coords({float(row.pop('lat'))!r}, {float(row.pop('lon'))!r})"
            if "aliases" in row:
                line += ".aliases(" + quoted(row.pop("aliases")) + ")"
            lines.append(line + ",")
            data.extend(
                zlib.compress(
                    json.dumps(
                        row, ensure_ascii=False, separators=(",", ":"), allow_nan=False
                    ).encode(),
                    9,
                )
            )
            offsets.append(len(data))
        lines.extend(["    ],", "    sources: &["])
        for s in card + [
            "A/D sample, W/S field, V aligned tracks, F peak. Zoom or click the overview strip to navigate.",
            "Gaps are missing readings. Tracks scale independently unless the source card specifies a shared scale.",
        ]:
            lines.append("        " + quoted(s) + ",")
        lines.extend(["    ],", "};"])
    lines.extend(
        [
            "#[cfg(test)]",
            f"const {prefix}GROUPS:&[Group]=&["
            + ", ".join(k.upper() for k in groups)
            + "];",
        ]
    )
    lines.append(
        f"const {prefix}OFFSETS: &[usize] = &[" + ", ".join(map(str, offsets)) + "];"
    )
    OUT.mkdir(parents=True, exist_ok=True)
    (OUT / f"{name}.inc").write_text(
        "\n".join(lines) + "\n", encoding="utf-8", newline="\n"
    )
    (OUT / f"{name}.z").write_bytes(data)


if __name__ == "__main__":
    pack()
