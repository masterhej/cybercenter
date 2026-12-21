# Pacific Harbor Replay

## Harbor records

[NOAA NCEI July 29, 2025 Kamchatka tsunami archive](https://www.ncei.noaa.gov/products/natural-hazards/tsunamis-earthquakes-volcanoes/tsunamis/recent-significant-events/kamchatka-jul-2025-tsunami-dart-summary),
Pacific Islands NOS CO-OPS tide gauges. Underlying records are historical,
one-minute observed water levels, NOAA fitted tide, and NOAA residual
(observation minus fitted tide), all in meters. July 30 UTC corresponds
to the local evening of July 29 and subsequent July 30. The replay
includes 00:00–23:59 UTC July 30. The [USGS reviewed origin](https://earthquake.usgs.gov/earthquakes/eventpage/at00t06p1k/origin)
of the M8.8 Kamchatka event is July 29 at 23:24:52 UTC.

| Station | Location | 00:00–03:59 UTC median of NOAA's residual |
| --- | --- | ---: |
| 1611400 | [Nawiliwili](https://tidesandcurrents.noaa.gov/stationhome.html?id=1611400) | −0.04180 m |
| 1612340 | [Honolulu](https://tidesandcurrents.noaa.gov/stationhome.html?id=1612340) | −1.35510 m |
| 1615680 | [Kahului](https://tidesandcurrents.noaa.gov/stationhome.html?id=1615680) | −0.96700 m |
| 1617760 | [Hilo](https://tidesandcurrents.noaa.gov/stationhome.html?id=1617760) | −1.47685 m |

The gauges' raw archive residuals have unequal station offsets. The cause
of those offsets is not assumed. On the common plot, subtract each
station's median from the first four UTC hours of its own source residuals
(exclusive end 04:00). This is a fixed display reference, not a retide,
trend removal, correction of an official vertical datum, or an estimate of
a harbor's response without the earthquake. The receipt keeps the
unaltered archive residual and the reference visible. Coordinates are
from each station's [CO-OPS metadata](https://api.tidesandcurrents.noaa.gov/mdapi/prod/webapi/stations/1615680.json);
the event index's Kahului latitude differs from the actual gauge latitude.
Kahului's 02:27 and 17:21 are NOAA fill value 9999, retained as unavailable.
No minute is interpolated. There are 5,758 valid station-minutes.

Extrema and range are for the selected 24 hours, not total duration or
official tsunami wave heights. A range is the day's highest minus its
lowest observation after subtracting the fitted tide. The constant reference
does not change it. Kahului's 06:09 −1.9364 m and 06:26 +1.5490 m are a
3.4854 m range; Honolulu's day range is 0.7414 m. Neither is maximum
inundation, water velocity, run-up, nor a forecast. These separated
gauges cannot by themselves establish why one harbor differed from another.

## Relief

NOAA National Centers for Environmental Information,
[ETOPO 2022 v1 15 arc-second global relief](https://doi.org/10.25921/fd45-gt74),
distributed through NOAA CoastWatch [ERDDAP](https://coastwatch.pfeg.noaa.gov/erddap/griddap/ETOPO_2022_v1_15s.html).
The 134 × 83 crop uses every tenth grid node in both dimensions,
about 2.5 arcminutes; relief mesh uses every second retained sample for
the static backdrop. Heights are visually exaggerated. Shaded underwater
terrain is bathymetry, not observed tsunami height. The marker stems convey
signed centered readings only; their height is not to the terrain scale.

## Reproduction

Download each `hawaii-ID.txt` from
`https://www.ngdc.noaa.gov/hazard/data/DART/20250729_kamchatka/cID_20250727to20250804_resid.txt`,
substituting the station's numeric ID. Save the NOAA [ETOPO crop](https://coastwatch.pfeg.noaa.gov/erddap/griddap/ETOPO_2022_v1_15s.csv?z%5B(18.88):10:(22.32)%5D%5B(-160.25):10:(-154.7)%5D)
as `etopo.csv`. Source freeze checked December 20, 2026. Run
`python export_pacific_harbor.py INPUT_DIR OUTPUT_DIR`.

`hawaii-residual.i16le`: gauge-major signed 0.0001 m residuals,
−32768 for missing. `baseline.i32le`: four medians in 0.00005 m.
`hawaii-etopo.i16le`: west to east, north to south, signed meters.

| File | SHA-256 |
| --- | --- |
| hawaii-1611400.txt | `558ae64f187d566ffcc4e7563d4e6651c3f78bd2ae5ce4d95b90dfb558c13424` |
| hawaii-1612340.txt | `9837378cad84108a1d689307fd11a9bdce03067522b7dfd8b192b897c623c6ca` |
| hawaii-1615680.txt | `3ca6409610fa0fba69693da6e4b5d00bf14d306eb4e743df8ee94bcc9a348c56` |
| hawaii-1617760.txt | `555242304ac7ed4bcd42d1ee45073050b0b0c05f206eca4bc597a187f93089ce` |
| etopo.csv | `400dfa81180cdaa544461d42934f48d969cc8f77e8ac2efbb791d73920205d64` |
| hawaii-residual.i16le | `cb912f1162456af711923c1c3cae9d8089897d25124c10ef261ccf6f2bcc27ff` |
| baseline.i32le | `186661782a336eebb652c38848dbace0765b8098065ce81b6453c2d47068097d` |
| hawaii-etopo.i16le | `7b71080931465421a4701ef8d945765835e4c42304d10ca588d846a201cef67b` |
