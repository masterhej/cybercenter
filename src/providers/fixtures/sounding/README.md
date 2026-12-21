# Regional radiosonde comparisons

The [Iowa Environmental Mesonet (IEM) at Iowa State University](https://mesonet.agron.iastate.edu/archive/raob/) provides the measured balloon profiles. Its [usage policy](https://mesonet.agron.iastate.edu/disclaimer.php) places these materials in the public domain. Credit Iowa Environmental Mesonet, Iowa State University. IEM combines recent Storm Prediction Center soundings with later NCEI archive updates. Profiles can change as the archive fills in.

Each of 51 stations has two 00 UTC flights. The December 21, 2026 profile is active, with the December 20 temperature profile as the dashed comparison in the Skew-T view. The original US transect retains its separate [NOAA IGRA 2.2](https://www.ncei.noaa.gov/products/weather-balloon/integrated-global-radiosonde-archive) Quillayute heat-dome demo from June 2021. Live requests cover only the selected group's two to four stations. Each station uses its most recent available 00/12 UTC cycle from the latest three slots. Stations can have different timestamps or be missing. The regional demo never fills a missing live station.

Station metadata comes from the [IEM RAOB network](https://mesonet.agron.iastate.edu/geojson/network/RAOB.geojson) and [National Weather Service upper-air table](https://www.weather.gov/upperair/sounding). Picker coordinates refer to each group's first launch station. The network table may include inactive stations or IDs available only after a delayed archive update.

The 850 hPa readout requires a temperature at that pressure. In Albuquerque the December 21 surface reading was 14.6 °C at 838 hPa, and 850 hPa was below the launch site. The [six-kilometre bulk shear](https://training.weather.gov/wdtd/courses/rac/documentation/rac25-conv-storms.pdf#page=59) estimate uses the lowest wind with a reported height and the wind 6 km above that level. It interpolates the east and north wind components between the two surrounding heights. Profiles that end too low have no shear estimate.

## Reproduction

Download the two IEM responses below to a single directory using the indicated filenames. The dates identify nominal observation cycles. Both downloads were made on 2026-12-21.

| IEM API response | SHA-256 at capture |
| --- | --- |
| [202612200000.json](https://mesonet.agron.iastate.edu/json/raob.py?ts=202612200000) | `582329dee7b494cca003b5801e6e41b852917d9cab511fc909e2b47c20180551` |
| [202612210000.json](https://mesonet.agron.iastate.edu/json/raob.py?ts=202612210000) | `423e24c31f23e57eaf9d3eef85e1454ccacfb70d63ffb5b03b50701fa5b6504b` |

Run the standard-library exporter from the repository root.

```sh
python tools/make_sounding_fixture.py DOWNLOAD_DIR src/providers/fixtures/sounding
```

The [JSON service](https://mesonet.agron.iastate.edu/json/raob.py?help) includes a response generation time which changes on repeat requests. The exporter discards that field and unselected stations. It checks station and cycle membership in both responses, preserves level order and retains nulls. The uncompressed JSON in `december-2026.z` has SHA-256 `eebda9bfb66651463d81c99686e7c52f217c2d91d17844b210a418d22fbe1163`. Different source revisions may produce a different digest.

The zlib stream contains a JSON object keyed by station ID. Each value holds the active and comparison profiles in order. Across the 102 profiles the archive preserves 16,748 rows with pressure in hPa, height in metres above sea level, temperature and dew point in degrees Celsius, wind direction in degrees from north and speed in knots. The live and demo decoders apply the same pressure and plausibility bounds, sort by descending pressure and convert wind speed to metres per second. Missing measurements remain unavailable.
