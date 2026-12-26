"""Third observation edition: planet records, paleoclimate, and European indicators."""

from civic import WEB

EU = "Eurostat / European Union. Selected series and adapted dates. Eurostat bears no responsibility for these changes."
FLAGS = "A break or withheld value leaves a gap. e estimated, p provisional, i imputed."


def euro(table, detail, shape="Signal", *extra_urls):
    return (
        shape,
        EU,
        detail + " " + FLAGS,
        WEB + table + "/default/table?lang=en",
        *extra_urls,
    )


OCEAN_NOTE = (
    "Annual heat content anomalies (with SE) and mean temperature and salinity anomalies "
    "use independent scales. Salt shows mean salinity anomaly, not salt mass. "
    "0-700 m heat and temperature start in 1955. 0-2000 m heat and 0-700 m salinity "
    "start in 2005 without five-year averages. World is estimated separately. "
    "Basin values are non-additive."
)
GLACIER_NOTE = (
    "Glacier mass change (Gt) and specific balance (m w.e.) with sigma magnitudes "
    "use independent scales. Positive values mean gain. Greenland and Antarctic ice "
    "sheets are excluded. Derived sea-level equivalents (mmsle) are omitted. "
    "Labels give the hydrological end year (NH Oct-Sep, SH Apr-Mar, low latitudes "
    "Jan-Dec). Glacier Balance shares the WGMS FoG 2026-02-10 source."
)
SNOW_NOTE = (
    "Monthly mean snow-covered land area (million km2, 1967-2025) comes from weekly CDR grids "
    "based on weekly charts before June 1999 and daily IMS thereafter. NH and North "
    "America include Greenland, so their areas differ in scope from monthly tables "
    "excluding Greenland."
)
COMMON_ERA_NOTE = (
    "Global proxy temperature anomalies relative to 1961-1990 (1-2000 CE). "
    "Ensemble median and 2.5th-97.5th percentile bounds share one scale. Bounds "
    "show each method's 95% ensemble uncertainty, neither thermometer error, "
    "inter-method spread, nor regional timing. "
    "Seven Neukom et al. (2019) methods and LMRv2.1 share proxy inputs and are "
    "not independent. NOAA describes May-April, Morice et al. (2025) April-March. "
    "Years remain unshifted. No instrumental splice."
)
STERN_NOTE = (
    "Stern & Lisiecki benthic d18O (VPDB), pointwise SE and counts use separate scales. "
    "Points count contributing data points in overlapping age windows, not unique cores. "
    "SE excludes chronology uncertainty under the constant radiocarbon reservoir age "
    "assumption. Higher d18O suggests colder deep water or more ice."
)
HICP_NOTE = (
    "Monthly HICP year-on-year rates (%) share one scale and cannot be added. "
    "The completed 1997-2025 series uses legacy ECOICOP v1. ECOICOP v2 reclassifies "
    "items. Rates differ from index levels and weights. Eurostat publishes EU/EA aggregates."
)
HOUSING_NOTE = (
    "EU-SILC overcrowding (% of people in eligible private households) uses one scale. "
    "All covers everyone eligible. Income groups split at 60% of national median "
    "equivalised disposable income. This relative threshold defines groups, not a poverty rate. EU/EA are population-weighted aggregates. "
    "Survey year can differ from the income period. Missing inputs and break years "
    "(including IE 2019-2020) are omitted."
)
GREEN_NOTE = (
    "EGSS employment in domestic production units (FTE, 2000-2023) and general-government "
    "environmental protection spending (COFOG GF05, % GDP) use separate scales. "
    "Legacy CEPA/CReMA differs from CEP. FTE differs from resident survey headcounts. "
    "Net ESA 2010 outlays can be negative and differ from economy-wide EPEA."
)
CULTURE_NOTE = (
    "EU-LFS cultural employment counts people by main job (thousands) on a separate "
    "scale from shares (%) of total, female and male employment. NACE Rev.2/ISCO-08 "
    "defines scope. The 2025 recalculation covers 2011 onward. FR includes Mayotte "
    "from 2024. The 2026 NACE Rev.2.1 update is pending."
)


HORIZON = {
    "ocean_heat": (
        "Signal",
        "NOAA NCEI / Global Ocean Heat and Salt Content / Public Domain.",
        OCEAN_NOTE,
        "https://www.ncei.noaa.gov/products/ocean-heat-salt-sea-level",
        "https://www.ncei.noaa.gov/access/global-ocean-heat-content/basin_heat_data.html",
    ),
    "glacier_regions": (
        "Signal",
        "World Glacier Monitoring Service / Annual Mass-Change Estimates / 2026-02-10. CC BY 4.0.",
        GLACIER_NOTE + " Global and 20 GTN-G/RGI regions, 1976-2025 (Patagonia SA1, Central Andes SA2).",
        "https://wgms.ch/mass_change_estimates/",
        "https://doi.org/10.5904/wgms-amce-2026-02-10",
    ),
    "snow_cover": (
        "Seasons",
        "NOAA NCEI / Northern Hemisphere Snow Cover Extent CDR v01r01 (C00756). No use restrictions.",
        SNOW_NOTE + " Missing months in 1968-71 remain gaps. W/S steps regions.",
        "https://www.ncei.noaa.gov/products/climate-data-records/snow-cover-extent",
        "https://www.ncei.noaa.gov/data/snow-cover-extent/access/",
    ),
    "common_era": (
        "Signal",
        "NOAA WDS Paleoclimatology / PAGES2k Global Common Era Reconstructions (Neukom et al. 2019).",
        COMMON_ERA_NOTE,
        "https://www.ncei.noaa.gov/access/metadata/landing-page/bin/iso?id=noaa-recon-26872",
        "https://www.ncei.noaa.gov/pub/data/paleo/pages2k/neukom2019temp/",
    ),
    "deep_time": (
        "Signal",
        "PANGAEA Proxy Archives: Miller et al. 2020 (CC BY 4.0) and Stern & Lisiecki 2018 (CC BY 3.0).",
        "Proxy sea level (m) and isotope records run toward the present in ka BP (1950). " + STERN_NOTE,
        "https://doi.org/10.1594/PANGAEA.923139",
        "https://doi.org/10.1594/PANGAEA.891137",
    ),
    "consumer_prices": euro(
        "prc_hicp_manr",
        HICP_NOTE,
        "Signal",
    ),
    "housing_space": euro(
        "ilc_lvho05a",
        HOUSING_NOTE,
        "Signal",
    ),
    "green_economy": euro(
        "env_ac_egss1",
        GREEN_NOTE,
        "Volume",
        WEB + "gov_10a_exp/default/table?lang=en",
    ),
    "cultural_work": euro(
        "cult_emp_sex",
        CULTURE_NOTE,
        "Volume",
    ),
}
