# NOAA DART pressure replay

## Regional NDBC samples

NOAA National Data Buoy Center (NDBC), accessed December 21, 2026.
[NOAA's reuse guidance](https://www.noaa.gov/office-education/outreach-communication/faq)
covers public domain U.S. federal material. This sample includes only stations
that NDBC identifies as its own. The regional groupings and shortened names
are local display choices.

The locator marks the first mooring in the listed trio.
Each region uses three stations. The eleven groups share 28 distinct sites.
The live view reads only the three selected
[real-time files](https://www.ndbc.noaa.gov/data/realtime2/46404.dart) and
aligns them to the 24 hours ending at the latest report in that group. Missing
reports stay blank. Dense transmissions are thinned to at most 600 observations
per station, retaining the newest. The pressure residual is the observed
equivalent water column minus a local M2/K1 harmonic fit with linear trend.
If a station supplies fewer than 12 valid observations, its raw column remains
available and its tide fit and residual stay blank.
This calculation is for comparison only. It cannot determine a tsunami alert,
coastal run-up or inundation depth.

The [NDBC format guide](https://www.ndbc.noaa.gov/dart_data_access.shtml)
describes UTC time, measurement types and pressure conversion. Type 1 is
15 minutes, type 2 is one minute and type 3 is 15 seconds. FAST identifies
types 2 and 3. The reported HEIGHT is in meters of equivalent water column
using 670 mm per psia. The depth on a station card comes separately from
the NDBC station page. Coordinates use signed decimal degrees and match
the [active inventory](https://www.ndbc.noaa.gov/activestations.xml) at
capture. A redeployment may change station metadata.

The regional demonstration uses December 9, 2026 UTC. The generator reads the
station details and the text data field on the
[date-filtered station page](https://www.ndbc.noaa.gov/station_page.php?station=46404&type=1&startdate=2026-12-09&enddate=2026-12-09).
Replace 46404 with any ID in `ndbc-stations.csv`. A second
[plain text archive](https://www.ndbc.noaa.gov/dart_data.php?station=46404&start=2026-12-09&end=2026-12-09)
also provides the measurements. The extract preserves 2,443 type 1 reports.
The other 245 quarter hours have no sample. No dates or measurements are
interpolated. The app uses the same parser for regional demonstrations and
live measurements.

Rebuild the two regional files from the repository root using Python 3 and
the standard library. Omit `--download` to reuse cached station pages.

```sh
python3 tools/make_dart_regions.py --download target/dart-sources src/providers/fixtures/dart
```

`ndbc-2026-12-09.z` is zlib-compressed ASCII. Each station block starts with
the ID on its own line and has a blank line before the next block.
`ndbc-stations.csv` includes the count and SHA-256 digest of the chronological
data rows alone, joined with LF and one space between fields. Verify these
if the source changes.

## Historical reference

The [NOAA NCEI March 11, 2011 Japan Earthquake DART archive](https://www.ncei.noaa.gov/products/natural-hazards/tsunamis-earthquakes-volcanoes/tsunamis/recent-significant-events/japan-march-2011-earthquake-dart-summary)
supplies the original data for stations 21418, 21401, and 21413.
National Oceanic and Atmospheric Administration (2005), Deep-Ocean
Assessment and Reporting of Tsunamis (DART), NOAA NCEI,
[doi:10.7289/V5F18WNS](https://doi.org/10.7289/V5F18WNS), accessed December 18, 2026.
Each station entry includes its original download URL, file digest,
location, and installation depth from the event table. Station depth is not
the same as the pressure-derived equivalent water column.

The March 11, 2011 05:00–12:00 UTC window is historical. Row fields are
seconds since 05:00 UTC, observation, fitted tide, and residual. Each of the
last three is a signed integer in units of 0.00001 m equivalent water column.
The extract retains NOAA's supplied residual. A source value of 9999.00000
indicates missing data. The observation and residual become null and the
fitted tide remains. Compare on exact UTC because sample cadence varies.

Use Python 3 from the repository root. The script downloads the three texts
or reuses 21418.txt, 21401.txt and 21413.txt already in the input directory.

```sh
python3 tools/make_dart_replay.py --download target/dart-sources src/providers/fixtures/dart/window.json
```

The script refuses changed file hashes. It ignores the rounded leading day
and uninterpreted trailing field. No imagery or NOAA algorithms are embedded.
