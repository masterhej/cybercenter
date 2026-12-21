# Sierra Snowpack Replay

Four SNOTEL stations per region compare water years 2022 and 2023. Selecting a
region changes the terrain, the four station cards and the paired daily series.
The default remains Ebbetts Pass in the Sierra Nevada. The archive contains
40,880 station-days from October 1, 2021 through September 30, 2023.

## Observations and terrain

* [USDA NRCS National Water and Climate Center](https://www.nrcs.usda.gov/resources/data-and-reports/report-generator)
  daily WTEQ (snow water equivalent) and SNWD (snow depth) are start-of-day
  readings in inches on the station date. Water years end in September.
  Zero means reported zero. The 23 unreported WTEQ and 103 unreported SNWD
  cells stay blank and break their traces. The peak control uses the first
  occurrence of the highest reported WY2023 value for that station and field.
* [NRCS AWDB station metadata](https://wcc.sc.egov.usda.gov/awdbRestApi/services/v1/stations?stationTriplets=*:*:SNTL)
  provide positions and elevations in feet. The original four Sierra
  positions retain the station pages' whole-minute precision. The picker
  coordinates mark the center of each map. Pillars use station elevations.
  Both years and all four sites share the same scale within a region and field.
* [USGS 3DEP](https://www.usgs.gov/3d-elevation-program) F32 GeoTIFF exports
  use WGS84 and bilinear resampling. Each 192×192 raster is checked against
  its georeferencing tags, then each 2×2 block is averaged and rounded to
  the nearest metre. The archive stores 96×96 signed little-endian i16
  tiles in row-major order, north first, in the order below. The Sierra
  service response expands the requested height to square pixels, giving
  bounds −121.1 to −118.9 and 37.625 to 39.825.
* The terrain is static. Snow values apply only to the marked sites.
  No spatial or temporal interpolation of snow readings is used. This is
  a historical comparison without a runoff, flood or snow-cover forecast.

| Region | NRCS IDs in card order | Chart limits in inches, SWE / depth |
| --- | --- | --- |
| Sierra Nevada | 428, 652, 462, 846 | 80 / 200 |
| Washington Cascades | 777, 908, 791, 679 | 90 / 180 |
| Oregon Cascades | 529, 584, 651, 815 | 70 / 180 |
| Colorado Rockies | 737, 709, 322, 842 | 60 / 160 |
| San Juan Mountains | 905, 589, 874, 713 | 50 / 160 |
| Wasatch & Uintas | 766, 634, 521, 435 | 80 / 200 |
| Southcentral Alaska | 966, 1070, 1091, 954 | 50 / 140 |
| Greater Yellowstone | 577, 924, 326, 822 | 40 / 120 |
| Central Idaho | 830, 439, 627, 490 | 50 / 160 |
| Glacier to Missoula | 510, 613, 646, 783 | 50 / 120 |
| Rim & White Mountains | 519, 1271, 310, 511 | 30 / 60 |
| Northern New Mexico | 708, 532, 1168, 922 | 30 / 80 |
| Great Basin | 417, 1136, 527, 443 | 50 / 140 |
| Eastern Wyoming & Black Hills | 389, 982, 920, 872 | 20 / 80 |

## Reproduce

The public [NRCS SNOTEL measurements](https://www.nrcs.usda.gov/state-offices/nevada/what-is-a-snotel-station)
may be revised. The NRCS reports release the data on condition that neither
NRCS nor the U.S. government is liable for damages from use.
[USGS](https://www.usgs.gov/3d-elevation-program/about-3dep-products-services)
makes 3DEP products available without use restrictions.

Retrieved December 21, 2026 UTC. The script contains the station triplets'
source, map extents and request templates. The [source hashes](sources.sha256)
cover all 56 reports, the station metadata and the 14 terrain tiles. NRCS can
regenerate report headers. Compare the exported readings and tiles as well
as the source hashes. The first four stations and first tile match the
December 20 fixture byte for byte.

Run from the repository root with Python 3.10+ and Pillow. Omit
`--download` to rebuild from an existing raw directory.

```sh
python tools/make_sierra_snow_fixture.py RAW_DIR src/providers/fixtures/sierra_snow --download
```
