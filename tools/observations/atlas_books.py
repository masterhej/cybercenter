"""Second atlas edition, sharing the measurement archive format with field records."""

from benchmarks import URL as PINK
from civic import WEB
from signal_lab import CATALOG, NIST
from water_records import CPC

EU = "Eurostat / European Union. Selected series and adapted dates. Eurostat bears no responsibility for these changes."
FLAGS = "A break or withheld value leaves a gap. e estimated, p provisional, i imputed."


def euro(table, detail, shape="Signal"):
    return (shape, EU, detail + " " + FLAGS, WEB + table + "/default/table?lang=en")


BOOKS = {
    "nights": euro(
        "tour_occ_nim",
        "Guest nights by residence since 2015. Regional totals start in 2020. Lodging codes I551-I553.",
        "Seasons",
    )
    + (WEB + "tour_occ_nin2m/default/table?lang=en",),
    "passengers": euro(
        "rail_pa_quartal",
        "Detailed quarterly rail returns, 2015-25. Passenger counts and passenger-km have independent scales.",
        "Volume",
    ),
    "travel": euro(
        "tran_hv_psmod", "Inland passenger shares of passenger-km. Shared scale."
    ),
    "freight": euro(
        "tran_hv_frmod", "Inland freight shares of tonne-km. Shared scale."
    ),
    "heating": euro(
        "sdg_07_60",
        "Survey responses split by income relative to the national median. Shared scale.",
    ),
    "reuse": euro(
        "sdg_12_41",
        "Circular material use and municipal recycling have different denominators. Shared percentage scale.",
    )
    + (WEB + "sdg_11_60/default/table?lang=en",),
    "benchmarks": (
        "Signal",
        "World Bank / Commodity Price Data (Pink Sheet) / December 2026.",
        "Monthly nominal USD, 1990-2025. Shared scale within a market. mt is metric tonne. Prices are historical averages.",
        PINK,
    ),
    "wells": (
        "Seasons",
        "USGS Water Data / parameter 72019, statistic 00003, 2019-25.",
        "Each month shows only its first day's approved and unqualified mean. Depth in feet below the local land surface. No common vertical datum.",
        "https://api.waterdata.usgs.gov/",
    ),
    "glaciers": (
        "Signal",
        "World Glacier Monitoring Service / Fluctuations of Glaciers / 2026-02-10. CC BY 4.0.",
        "At least ten annual balances. Each glacier follows its own reported hydrological year. One scale in metres of water equivalent. Uncertainty is a magnitude.",
        "https://doi.org/10.5904/wgms-fog-2026-02-10",
    ),
    "basins": (
        "Seasons",
        "NOAA CPC / ERSSTv5 / Pacific Nino regions, 1950-2025.",
        "Sea surface temperature and anomaly from the 1991-2020 monthly mean in degrees Celsius. Independent scales.",
        CPC,
    ),
    "bats": (
        "Profile",
        "Bermuda Atlantic Time-series Study / BCO-DMO 893182 v8. CC BY 4.0.",
        "Light minus dark production. Only acceptable flag 2. Profiles keep their own measured depths and scales. One conflicting bottle is a gap.",
        "https://doi.org/10.26008/1912/bco-dmo.893182.8",
    ),
    "traps": (
        "Signal",
        "Hawaii Ocean Time-series / BCO-DMO 737393 v4. CC BY 4.0.",
        "Start of deployment in UTC. Flux from individual trap replicates. Distinct scales per material. The marker is Station ALOHA.",
        "https://doi.org/10.26008/1912/bco-dmo.737393.4",
    ),
    "elements": (
        "Lines",
        "NIST Handbook of Basic Atomic Spectroscopic Data / Strong Lines tables.",
        "Air wavelengths in nm. Neutral I and singly ionized II kept separate. Relative intensities are specific to the table. Color and glow are illustrative.",
        NIST + "neontable2.htm",
        "https://www.nist.gov/pml/handbook-basic-atomic-spectroscopic-data",
    ),
    "chirps": (
        "Chirp",
        "LIGO Scientific Collaboration and Virgo Collaboration / GWOSC GWTC-1 confident events.",
        "H1 and L1 measured strain. Whitened and bandpassed 35-350 Hz. Time in ms relative to catalog GPS. Shared scale in off-event RMS. No detector alignment.",
        "https://gwosc.org/GWTC-1/",
        CATALOG,
        "The selected detector's spectrum spans 32-352 Hz. Height uses a square-root scale up to 16 times the median off-event amplitude per bin.",
    ),
}
