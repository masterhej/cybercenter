# Soil Pulse Replay

[NOAA NCEI U.S. Climate Reference Network](https://www.ncei.noaa.gov/access/crn/products.html),
USCRN Hourly02 / CRNH0203. The archived UTC stamps are **hour ending**:
00:00 is the last hour of the preceding UTC day. The fixture uses
`P_CALC` (mm), `SOIL_MOISTURE_5/10/20/50/100` (m³ water per m³ soil),
and `SOIL_TEMP_5/10/20/50/100` (degrees Celsius), from the
[official column and missing-value definitions](https://www.ncei.noaa.gov/pub/data/uscrn/products/hourly02/README.txt).
The UI converts the moisture fraction to volume percent, not percent
saturation or water depth. The five sensors sample discrete depths.
The orbitable stack is a schematic, not a soil texture classification,
continuous moisture profile or estimate of infiltration speed.

| Record | Source | 96 UTC hours ending | Precipitation |
| --- | --- | --- | ---: |
| Durham 11 W, NC (03758) | [2018 station archive](https://www.ncei.noaa.gov/pub/data/uscrn/products/hourly02/2018/CRNH0203-2018-NC_Durham_11_W.txt) | 2018-09-14 01:00 to 2018-09-18 00:00 | 206.6 mm |
| Tucson 11 W, AZ (53131) | [2021 station archive](https://www.ncei.noaa.gov/pub/data/uscrn/products/hourly02/2021/CRNH0203-2021-AZ_Tucson_11_W.txt) | 2021-07-01 01:00 to 2021-07-05 00:00 | 55.4 mm |

The windows show specific events, not site climatologies. Durham shows
43.1 mm in the hour ending 2018-09-17 11:00 UTC; at that time, source
volumetric water is 40.5% at 5 cm and 47.7% at 100 cm. Tucson recorded
39.3 mm in the hour ending 2021-07-02 23:00 UTC, then 13.4 mm in the
hour ending 00:00. At those two readings, 5 cm moisture reads 9.4% and
23.7%; 10 cm reads 6.6% and 16.3%. Tucson has no supplied readings for
20–100 cm in either field in this window. Durham has 477/480 valid water
and 478/480 valid temperature cells. No gap is interpolated, including
in the selected-depth trace.

## Regional comparisons

The [station list](pairs.csv) identifies all 60 station-year files by NOAA
filename stem, WBAN and first UTC date. Each pair occupies two adjacent
records. Selecting either station starts at its own highest hourly rain
total within the 96-hour window. The station key switches to the comparison
site. The dashed curve aligns observations by signed hours from each
station's peak. Some windows share dates, others are months or years apart.
Each window opens at 01:00 UTC on the listed date and closes at 00:00 UTC
four days later.

The 58 added examples are 2023 events chosen for visible changes in shallow
moisture, coverage around the rain peak, and readings within the plot
ranges. The resulting set covers 43 states and includes both dry and wet
sites. This sampling cannot establish typical conditions or annual extremes.
Of 5,760 hourly rows, all supply precipitation. Across 28,800 potential
depth readings per field, 6,129 moisture and 5,293 temperature cells have
no reading. The station coordinates in the picker are the NOAA Hourly02
positions for the first hour shown.

## Reproduce

[NOAA's products page](https://www.ncei.noaa.gov/access/crn/products.html)
requests citation of [Diamond et al. (2013)](https://doi.org/10.1175/BAMS-D-12-00170.1)
for USCRN and [Bell et al. (2013)](https://doi.org/10.1175/JHM-D-12-0146.1)
for soil observations. These extracts use public NOAA measurements.
Retrieved December 21, 2026 UTC. [SHA-256 hashes](sources.sha256) identify
the downloaded station files. Their source URL template is
`https://www.ncei.noaa.gov/pub/data/uscrn/products/hourly02/YEAR/CRNH0203-YEAR-STATION.txt`.

Run from the repository root with Python 3.10+. The script downloads missing
inputs into RAW_DIR. Omit `--download` to use previously downloaded files.

```sh
python src/providers/fixtures/soil_pulse/export.py RAW_DIR src/providers/fixtures/soil_pulse --download
```

The export creates the station registry, source hashes and observations.bin.
Each hour stores eleven signed little-endian i16 values. The first measures
precipitation in tenths of a millimetre. Five moisture readings in thousandths
of a volume fraction follow, then five temperatures in tenths of a degree.
The depth order is 5, 10, 20, 50, 100 cm. The missing sentinel is −32768.
