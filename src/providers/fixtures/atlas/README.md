# Global atlas archives

The [viewer guide](../../../../docs/global-atlas.md) explains the controls and how the atlas was screened. The files here are offline snapshots, retrieved 22 December 2026 Pacific time. The online weather forecast has its own provider and cache.

## Annual indicators

[World Development Indicators](https://databank.worldbank.org/source/world-development-indicators) from the World Bank, revision of 16 December 2026. The [indicator inventory](../../../../docs/atlas-indicators.md) gives the publisher, series code, definition link and attribution for every measure. Each selected series reports [CC BY 4.0](https://creativecommons.org/licenses/by/4.0/) in its source metadata. Cybercenter selected the years, grouped the series, shortened labels and calculated annual ranks and medians. Source agencies do not endorse the application.

- The [World Bank API](https://datahelpdesk.worldbank.org/knowledgebase/articles/898581-api-basic-call-structures) provides the country list and source 2 series. Exclude aggregate regions. Keep the publisher’s world row separately. The extract contains 604,065 reported economy values and 3,081 world values for 1990–2025. Values include estimates where supplied by the publisher.
- Economy classifications and aggregate coverage reflect the WDI release used for each archive. Later vintages can revise historical values and group membership. World uses the published WLD value for each measure and year. Where absent, Median gives equal weight to each reporting economy.
- **Fisheries** capture, aquaculture and total production share FAO source data. WDI aquaculture covers harvest for consumption, including aquatic plants and excluding ornamentals. Total production already includes capture and aquaculture.
- Series have different end dates and coverage. GDP in USD uses current prices. GDP growth is real. Trade combines goods and services. Agriculture includes forestry and fishing. Food and crop production indices use 2014–16 = 100. Energy shares can overlap. For example, coal contributes to the fossil total.
- Air passengers and freight follow registered carriers. Port containers are in 20-foot equivalent units. Rail freight and passenger distances are in millions of tonne-km and passenger-km. Freshwater productivity uses constant 2015 USD. Water stress can exceed 100%.
- `world.inc` holds WDI economy IDs and the mapping between saved places and data rows. Map centering uses labels from [Natural Earth 1:50m Admin 0](https://www.naturalearthdata.com/downloads/50m-cultural-vectors/50m-admin-0-countries-2/), with a locator for Gibraltar. The [public domain](https://www.naturalearthdata.com/about/terms-of-use/) boundaries are generalized present-day outlines throughout the time series. Small economies may require the picker. The map carries no assertion about sovereignty.
- `annual.z` is a zlib stream of little-endian binary64 values in metric, economy, year order. A NaN reserves an empty time slot. Each metric has 217 economy rows followed by WLD. `borders.z` is a zlib-compressed 2,880 × 1,440 plate carrée raster. Zero denotes water, one denotes unmapped land and the other bytes encode the economy index plus two.

## Temperature

Source data, credits and license acknowledgements appear in [NOTICE](../../../../NOTICE). The 1850–2025 selection preserves global and hemispheric series. Anomalies use the 1961–90 reference period. A missing month remains a gap. The annual series come directly from the publishers. Temperature Record uses published uncertainty estimates that include components shared across ensemble members. Ensemble spread alone misses those components.

- [HadCRUT.5.2.0.0](https://www.metoffice.gov.uk/hadobs/hadcrut5/) uses the infilled analysis. [CRUTEM.5.2.0.0](https://www.metoffice.gov.uk/hadobs/crutem5/) covers land air. Both provide 2.5th and 97.5th percentile limits. See [Morice et al.](https://doi.org/10.1029/2019JD032361) and [Osborn et al.](https://doi.org/10.1029/2019JD032352).
- [HadSST.4.2.0.0](https://www.metoffice.gov.uk/hadobs/hadsst4/) covers the sea surface. The ribbon shows the anomaly plus and minus the published total uncertainty. The source also supplies a separate bias interval which this view excludes. See [Kennedy et al.](https://doi.org/10.1029/2018JD029867) and [Sandford and Rayner](https://doi.org/10.1002/joc.70388).

## Tide gauges and the Sun

- [NOAA CO-OPS](https://api.tidesandcurrents.noaa.gov/api/prod/) monthly means from 30 gauges, within 1900–2025. Keep only rows with `inferred=0`. Store MSL, MHW and MLW in metres relative to each station’s [local MSL datum](https://tidesandcurrents.noaa.gov/datum_options.html). These are local relative water heights, including effects of land motion. The same station IDs and positions also appear in Coastal Signal.
- [NOAA SWPC observed cycle indices](https://services.swpc.noaa.gov/json/solar-cycle/observed-solar-cycle-indices.json) supply only `observed_swpc_ssn` and `smoothed_swpc_ssn`. The first runs from January 1997 through November 2026, the second from July 1997 through May 2026. Sunspot Cycle’s centered 13-month smoother derives from monthly observations and requires six months on either side. It supplies neither independent observations nor model output. Exclude negative missing-value codes. See [Solar Cycle Progression](https://www.swpc.noaa.gov/products/solar-cycle-progression).
- `monthly.z` contains 120,406 records. Each is a 16-byte little-endian tuple of site and measure bytes, a 16-bit period (year × 13 + month), then three binary32 numbers for value, lower and upper. Month zero is a published annual reading. Equal limits indicate a record without a displayed uncertainty interval. `stations.inc` preserves station order.

## Country climate

[CRU-CY v4.10](../../../../docs/country-climate.md) has its own data license and [machine-readable extract](climate.z). Its separate index in `climate.inc` maps each area and measure to one compressed stream. The database contains 2,847,000 positions across six variables, 292 areas and 125 years. Each year keeps the annual value alongside the twelve monthly values. The viewer computes the calendar departures at display time.

## Repeat ocean sections

The [2025 Easy Ocean release](https://zenodo.org/records/16991635) by Katsumata and colleagues uses measurements from the international GO-SHIP program. See the [gridding method](https://doi.org/10.1038/s41597-022-01212-1) and the [dataset DOI](https://doi.org/10.5281/zenodo.16991635). The release includes corrections to earlier gridded products. Cybercenter uses only this edition under [CC BY 4.0](https://creativecommons.org/licenses/by/4.0/).

- The input is the gridded NetCDF archive. The builder checks its SHA-256, pressure axis and nominal 0.1° spacing before sampling. Visits to a line use the same stride, rounded up to an integer that leaves at most 256 columns. Pressure spacing is 10 dbar below 200 dbar, 20 from 200 to 980 and 50 from 1,000 to 6,500. No geographic averaging is applied in this step.
- `sections.inc` describes the 47 sections, their axes, field scales and 208 visits. A visit has a source index, time range, median month and field mask. `sections.z` holds one zlib stream per visit. Each field stores little-endian unsigned 16-bit differences along each pressure row, starting from zero and wrapping modulo 65,536.
- After reversing the differences, 65,535 is missing. Temperature in °C is (code − 5,000) / 1,000. Practical salinity is code / 1,000. Dissolved oxygen in µmol/kg is code / 100. Negative interpolated oxygen and source masks remain empty. The apparent seafloor follows data coverage.

## Stellar spectra

The [Spitzer Atlas of Stellar Spectra](https://irsa.ipac.caltech.edu/data/SPITZER/SASS/overview.html) contains observations with the Infrared Spectrograph. See the [IRSA dataset](https://doi.org/10.26131/IRSA184), [IRSA data terms](https://irsa.ipac.caltech.edu/data_use_terms.html) and [CC0 dedication](https://creativecommons.org/publicdomain/zero/1.0/). See [NOTICE](../../../../NOTICE) for mission and author credits.

The builder matches all 159 entries to the published spectral tables. `spectra.inc` indexes the targets, dates and bin ranges. `spectra.z` decompresses to 50,659 records of 25 bytes each. Each record begins with one byte for the spectral order, followed by wavelength in µm, flux density in Jy and the reported error in Jy as little-endian binary64 values. The four orders are SL2, SL1, LL2 and LL1. The charts use wavelength spacing and keep the original samples. The five comparison profiles are scaled separately.

## Rebuild

Run the builders from the project root with Python 3.10 or later.

| Command | Inputs | Additional dependencies |
| --- | --- | --- |
| `python3 tools/make_atlas.py` | World Bank, Natural Earth, Met Office, NOAA | Pillow |
| `python3 tools/make_climate.py` | CRU-CY country release | requests |
| `python3 tools/make_sections.py` | GO-SHIP Easy Ocean | NumPy and netCDF4 |
| `python3 tools/make_spectra.py` | Spitzer SASS | Standard library |

Downloads are cached in `target/atlas-dev`. A fresh download can include corrections. Review the source vintages, coverage, license metadata and sample values before accepting a refresh. To update the directory run `cargo run --quiet --example catalog -- --write`. Run `cargo test --lib observatories::` and `cargo test --example catalog` to check decoding, selection, projections and documentation.

The same map engine also reads [84 additional indicators](../observations/world-series.md) in the [Atlas Explorer edition](../observations/README.md#atlas-explorer). The original offsets and economy order stay fixed.
