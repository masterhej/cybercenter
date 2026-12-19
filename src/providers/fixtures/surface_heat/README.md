# USGS Landsat 9: Las Vegas land surface temperatures

Landsat Collection 2 Level-2 Surface Temperature observations, at almost the
same local time, on two July 2024 days (WRS-2 path/row 039/035):

| Capture UTC | Scene |
| --- | --- |
| 2024-07-08 18:14:55.560923 | LC09_L2SP_039035_20240708_02_T1 |
| 2024-07-24 18:14:59.680312 | LC09_L2SP_039035_20240724_02_T1 |

Source: [USGS Landsat Collection 2 Surface Temperature](https://www.usgs.gov/landsat-missions/landsat-collection-2-surface-temperature)
and [Collection 2 quality bands](https://www.usgs.gov/landsat-missions/landsat-collection-2-quality-assessment-bands).
Original USGS assets retrieved through the public
[Microsoft Planetary Computer Earth observation catalog](https://planetarycomputer.microsoft.com/dataset/landsat-c2-l2).
No runtime network access or account required. Public-domain Landsat data
courtesy of the U.S. Geological Survey.

`/usr/bin/python3 tools/make_surface_heat_fixture.py src/providers/fixtures/surface_heat/las-vegas.bin`
requires GDAL and NumPy. Decode ST_B10 with the USGS 0.00341802 scale, 149 K
offset, and Kelvin-to-Celsius conversion. Nearest-neighbour align source
values and QA onto a common 25 m UTM grid (EPSG:32611). Each 250 m display
cell takes the mean of the aligned estimates for that cell, if at least
half are valid. The view excludes QA_PIXEL flags 0–5, ST_QA uncertainty
greater than 3 K, and ST_CDIST below 1 km; this processing does not create
new observations. TIRS observations have a coarser native footprint than the
distributed Landsat 30 m grid. Marks are approximate 250 m sampling cells, not
parcel boundaries. The date difference compares the same bin in both
overpasses and is masked where either sample is missing. It is not a trend
or an urban-vs-rural heat-island estimate. Land surface temperatures are not
air temperatures.

Binary layout: four bytes `ST01`, little-endian u16 width/height (200×140),
then signed little-endian i16 tenths of a degree Celsius, scene/row/column
order (north-up). -32768 denotes a masked cell. West = 645000 m easting,
north = 4021250 m northing; 250 m display cells cover 50 × 35 km.
