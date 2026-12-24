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


HORIZON = {
    "ocean_heat": (
        "Signal",
        "NOAA NCEI / Global Ocean Heat and Salt Content / Public Domain.",
        "Yearly 0-700 m from 1955; yearly 0-2000 m begins 2005 (earlier years blank, never spliced with 5-year means). Independent scales.",
        "https://www.ncei.noaa.gov/products/ocean-heat-salt-sea-level",
        "https://www.ncei.noaa.gov/access/global-ocean-heat-content/basin_heat_data.html",
    ),
    "glacier_regions": (
        "Signal",
        "World Glacier Monitoring Service / Annual Mass-Change Estimates / 2026-02-10. CC BY 4.0.",
        "Global and 20 GTN-G/RGI regions (Southern Andes split into Patagonia SA1 and Central SA2), 1976-2025. Hydrological years differ by hemisphere. Mass change in Gt and specific balance in m w.e. with magnitude sigmas.",
        "https://wgms.ch/mass_change_estimates/",
        "https://doi.org/10.5904/wgms-amce-2026-02-10",
    ),
    "snow_cover": (
        "Seasons",
        "NOAA NCEI / Northern Hemisphere Snow Cover Extent CDR v01r01 (C00756). No use restrictions.",
        "Monthly mean snow-covered land area (1967-2025), including Greenland in NH and North America masks. Missing 1968-71 months remain gaps.",
        "https://www.ncei.noaa.gov/products/climate-data-records/snow-cover-extent",
        "https://www.ncei.noaa.gov/data/snow-cover-extent/access/",
    ),
    "common_era": (
        "Signal",
        "NOAA WDS Paleoclimatology / PAGES2k Global Common Era Reconstructions (Neukom et al. 2019).",
        "Annual May-April proxy reconstructions (1-2000 CE) relative to 1961-1990. Median and 2.5th-97.5th percentile bounds share one scale. Never spliced with instrumental records.",
        "https://www.ncei.noaa.gov/access/metadata/landing-page/bin/iso?id=noaa-recon-26872",
        "https://www.ncei.noaa.gov/pub/data/paleo/pages2k/neukom2019temp/",
    ),
    "deep_time": (
        "Signal",
        "PANGAEA Proxy Archives: Miller et al. 2020 (CC BY 4.0) and Stern & Lisiecki 2018 (CC BY 3.0).",
        "Proxy records only (no climate model simulations). Geological age in ka BP (1950) runs toward present; Stern & Lisiecki chronology assumes constant radiocarbon reservoir age. Higher benthic d18O (VPDB) indicates colder ocean / larger ice volume.",
        "https://doi.org/10.1594/PANGAEA.923139",
        "https://doi.org/10.1594/PANGAEA.891137",
    ),
    "consumer_prices": euro(
        "prc_hicp_manr",
        "Monthly HICP annual rate of change (%) across headline, food, energy, services and core. Shared scale. Rates are independent of index base year.",
        "Signal",
    ),
    "housing_space": euro(
        "ilc_lvho05a",
        "EU-SILC overcrowding rate (%) for total population by income threshold (60% of national median). Shared scale.",
        "Signal",
    ),
    "green_economy": euro(
        "env_ac_egss1",
        "Environmental goods and services employment (FTE) vs general-government environmental protection expenditure (COFOG GF05, % GDP). Independent scales.",
        "Volume",
        WEB + "gov_10a_exp/default/table?lang=en",
    ),
    "cultural_work": euro(
        "cult_emp_sex",
        "Cultural employment headcount (thousands) and shares of total, female and male employment (%). Independent scales.",
        "Volume",
    ),
}
