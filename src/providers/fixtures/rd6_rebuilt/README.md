# Regional coral, fuel ethanol and real GDP records

These three offline instruments came from the reconstructed branch 6 handoff. Cybercenter retains the Puerto Rico and national ethanol CSVs byte for byte. The reef directory and five regional fuel series extend those examples. The GDP table corrects a source row and retains the extra detail separately.

## Daily coral heat and temperature

NOAA Coral Reef Watch, 2019, updated daily. [5 km regional virtual stations, version 3.1](https://coralreefwatch.noaa.gov/product/vs/index.php). Daily time series for all 214 regions, 1 January 2023 through 31 December 2024, College Park, Maryland. Retrieved 21 December 2026. The [NOAA directory](https://coralreefwatch.noaa.gov/product/vs/data.php) lists 219 links. Five regions appear under two headings. Each file is included once with the other heading searchable as an alias.

- `reefs.in` supplies stable source IDs, NOAA names and the middle coordinates of the source polygons. Each [place](../../../../docs/places.md#coral-thermal-memory) links to its own text file.
- The source fields are `SST_MIN`, `SST_MAX`, `SST@90th_HS` in degrees Celsius and `DHW_from_90th_HS>1` in degree Celsius weeks. The temperature comes from the pixel associated with the regional HotSpot statistic. That pixel can move. The app uses NOAA's reported accumulation and does not calculate alerts.
- `reefs.z` contains one independent zlib stream per region. `reef-offsets.in` delimits the streams. Within each stream the four columns each contain 731 consecutive daily differences, starting from zero. The three temperature columns use signed 16-bit hundredths and heat uses signed 32-bit ten-thousandths, all little-endian. The app decodes a site on first use. The test for [Puerto Rico](https://coralreefwatch.noaa.gov/product/vs/data/puerto_rico.txt) compares all 731 observations against `coral_thermal_memory.csv`.
- The calendars align dates, including an empty 29 February in 2023. Blank slots at the beginning of a year represent days outside that year. A zero has a colored tile. Both years share a scale which is specific to the selected region and metric.

## Weekly US fuel ethanol

The US Energy Information Administration publishes [production](https://www.eia.gov/dnav/pet/PET_PNP_WPRODE_S1_W.htm) in thousands of barrels per day and [ending stocks](https://www.eia.gov/dnav/pet/pet_stoc_wstk_a_EPOOXE_sae_mbbl_w.htm) in thousands of barrels at the end of each week. The two measures are independent. The gauges display each as a percentage of its own highest recorded value in these two years.

`ethanol_flow_stock.csv` contains the reported national values. `ethanol_regions.csv` holds five [Petroleum Administration for Defense Districts](https://www.eia.gov/Todayinenergy/detail.php?id=4890). State searches resolve to the district. All six cover the same 104 Fridays, 5 January 2024 to 26 December 2025. EIA rounds each series separately. The national number can differ slightly from a sum of district figures. Overlay compares the first Friday with the first Friday, and so on.

Substitute `NUS` or `R10` through `R50` in the [output](https://www.eia.gov/dnav/pet/hist/LeafHandler.ashx?f=W&n=PET&s=W_EPOOXE_YOP_NUS_MBBLD) and [stocks](https://www.eia.gov/dnav/pet/hist/LeafHandler.ashx?f=W&n=PET&s=W_EPOOXE_SAE_NUS_MBBL) series identifiers.

## US real GDP by expenditure

The Bureau of Economic Analysis [26 June 2025 third estimate, Table 2 on page 8](https://www.bea.gov/sites/default/files/2025-06/gdp1q25-3rd.pdf#page=8) fixes one historical release across 2021 Q2 through 2025 Q1. These figures have since been revised. Real GDP growth is the annualized, seasonally adjusted percent change from the previous quarter. Contributions are percentage points. The imports column already reflects its subtraction in the expenditure identity.

`real_gdp_expenditure.csv` excludes the three annual columns. In order after the quarter, it uses table lines 1, 2, 3, 14, 26, 27, **40**, 43, 44, 47, 50, 51, 58, 41 and 42. The handoff used the nonfarm value from line 42 for the total change in private inventories in every quarter. The corrected total comes directly from line 40. Farm and nonfarm contributions appear separately when investment or inventories is selected. For 2025 Q1 the published values are +2.59, −0.07 and +2.67 points respectively. Keep the published total because of independent rounding. The viewer compares either the parents or their components at one time.

## Rebuild and verify

Run from the repository root with Python 3.10+ and Poppler's `pdftotext`. The first command fetches only files absent from the raw directory. To work from a saved capture, omit `--download`. Source pages are updated over time, so compare the data for the fixed date ranges before accepting a new capture.

```sh
python3 tools/make_rd6_fixtures.py target/rd6/raw target/rd6/check --download
(cd target/rd6/raw && sha256sum -c ../../../src/providers/fixtures/rd6_rebuilt/sources.sha256)
diff -r --exclude=README.md src/providers/fixtures/rd6_rebuilt target/rd6/check
cargo test --lib --locked -- observatories::coral_thermal_memory observatories::ethanol_flow_stock observatories::real_gdp_expenditure
```

`sources.sha256` covers the raw directory, release PDF and input series. An updated NOAA time series can change its file checksum without changing the two archived years. Compression may also differ by zlib version. These are Cybercenter extractions. The providers have not reviewed or endorsed the application.
