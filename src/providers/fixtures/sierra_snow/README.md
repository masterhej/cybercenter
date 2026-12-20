# Sierra Snowpack Replay
- Observations: USDA NRCS National Water and Climate Center
  [Report Generator](https://www.nrcs.usda.gov/resources/data-and-reports/report-generator), daily start-of-day WTEQ and SNWD
  from 2021-10-01 through 2023-09-30 inclusive, 730 dates per station. This is
  station date, not UTC or an all-day mean. Water years are named by their
  ending September. Both series are the original report values in inches
  (no rounding beyond the reported precision in the fixture). Blank means
  unreported; zero means a reported zero. No spatial or temporal interpolation.
  The selected extracts had all 2,920 station-days in both series. Nothing
  here is a runoff, flood, or snow cover forecast.
- Station pages report geographic position to the minute; the map uses those
  reported coordinates and official station elevations, not heights inferred
  from the downsampled DEM.
- Terrain: USGS 3DEP F32 GeoTIFF export, WGS84. The server expanded the requested
  region to square pixels, actual bounds -121.1 to -118.9, 37.625 to 39.825,
  verified using GeoTIFF scale and tie point. The export was bilinear resampled
  by the service; each 2×2 group was averaged and rounded to a meter for the
  96×96 archive, row-major signed little-endian. The map is north-up shaded
  terrain, not a snow mask. Paired gold and cyan pillars at each position are
  separately scaled by the chosen measured unit (up to 80 in SWE or 200 in
  snow depth); the default paired chart scales are the same for both years.

## Reproduce
Results frozen 2026-12-20 UTC. Station details:
[428](https://wcc.sc.egov.usda.gov/nwcc/site?sitenum=428),
[652](https://wcc.sc.egov.usda.gov/nwcc/site?sitenum=652),
[462](https://wcc.sc.egov.usda.gov/nwcc/site?sitenum=462),
[846](https://wcc.sc.egov.usda.gov/nwcc/site?sitenum=846).

URLs (substitute one of `428:CA`, `652:NV`, `462:CA`, `846:CA` for SITE):
```
https://wcc.sc.egov.usda.gov/reportGenerator/view_csv/customSingleStationReport/daily/SITE:SNTL%7Cid=%22%22%7Cname/2021-10-01,2023-09-30/WTEQ::value,SNWD::value
https://elevation.nationalmap.gov/arcgis/rest/services/3DEPElevation/ImageServer/exportImage?bbox=-121.1%2C37.8%2C-118.9%2C39.65&bboxSR=4326&imageSR=4326&size=192%2C192&format=tiff&pixelType=F32&interpolation=RSP_BilinearInterpolation&f=image
```

Frozen downloads, SHA-256 (NRCS regenerates headers, and sources may revise records):
```
2e37359170c82e53cddaae9298243cef1ea63de0024dcadbee577b86f62a3274  css-lab.csv
123c4e5c2ebb65919a4de15a3d00aac1037791e40d3d2dedccdf599874e2db53  652.csv
4539041b93e07cbc0b32408b3033e8b7afdb210303b261bba488465989a0457e  462.csv
c7a38b491a4ee4de520d33db225089c36d83baec9abb164e768f2aeeec0968d6  846.csv
47654ad4a06536e5535f21655a106be751ccb370e77ee640a8fd64db84406450  relief.tif
```

```sh
# Python with Pillow available (no Python dependency at runtime).
python tools/make_sierra_snow_fixture.py RAW_DIR src/providers/fixtures/sierra_snow
```
