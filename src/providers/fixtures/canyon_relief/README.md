# Seafloor Canyon Atlas

The atlas includes 18 windows of [NOAA NCEI ETOPO 2022 v1, 15 arc-second
surface elevation](https://doi.org/10.25921/fd45-gt74). Monterey and Hudson
remain first. Their complete grids and opening cells are unchanged.

Select a region with the place picker or cycle with `A` and `D`. Use `W` and
`S` to change the section, `+` and `-` to move along it, and `F` to change
axis without losing the selected cell. `V` switches between oblique relief
and a north-up plan. In text mode, `*` identifies the cell in the profile.
A plan click selects the cell beneath the pointer. The oblique view picks
the visible surface triangle and rounds to a grid cell.

## Coordinates and interpretation

Names and reference positions were checked against the [IHO-IOC GEBCO
Gazetteer of Undersea Feature Names, www.gebco.net](https://www.gebco.net/data-products/undersea-feature-names).
Each window includes a gazetteer reference point or vertex of a canyon
line. The table links each gazetteer feature. The opening point is a
selected section of the ETOPO grid. It need not coincide with the nominal
gazetteer position, the deepest cell or the canyon axis. The table ranges
cover the whole window including surrounding shelves, land and deeper water.

Coordinates are WGS84 longitude and latitude in degrees. West and south
are negative. Bounds are outer edges, and the cursor reports cell centers.
Elevations are signed meters relative to the EGM2008 geoid. The
[NOAA spatial reference](https://www.ncei.noaa.gov/metadata/geoportal/rest/metadata/item/gov.noaa.ngdc.mgg.dem%3Aetopo_2022/html)
specifies EPSG:4326 and EPSG:3855. Horizontal scales vary.
All elevation profiles share −5,400 to +2,100 m. The terrain mesh is
vertically exaggerated and subsampled for display, while profiles use all
cells along the row or column. Illumination is a visual treatment.
This gridded model combines surveys of different dates and resolutions.
It has no local tidal correction. Do not use it for navigation.

| Section | GEBCO ID | West / east | South / north | Elevation range (m) | Opening elevation (m) |
| --- | --- | --- | --- | --- | ---: |
| Monterey | [2057](https://services2.arcgis.com/C8EMgrsFcRFL6LrL/arcgis/rest/services/Undersea_Features/FeatureServer/0/query?where=FEATURE_ID%3D2057&outFields=NAME,TYPE,FEATURE_ID&outSR=4326&f=json) | -122.80 / -121.68 | 36.28 / 37.08 | -3378 to 1301 | -1878 |
| Hudson | [1370](https://services2.arcgis.com/C8EMgrsFcRFL6LrL/arcgis/rest/services/Undersea_Features/FeatureServer/0/query?where=FEATURE_ID%3D1370&outFields=NAME,TYPE,FEATURE_ID&outSR=4326&f=json) | -74.15 / -71.65 | 38.65 / 40.60 | -2769 to 78 | -1572 |
| Astoria | [221](https://services2.arcgis.com/C8EMgrsFcRFL6LrL/arcgis/rest/services/Undersea_Features/FeatureServer/0/query?where=FEATURE_ID%3D221&outFields=NAME,TYPE,FEATURE_ID&outSR=4326&f=json) | -125.45 / -123.90 | 45.79 / 46.64 | -2300 to 779 | -607 |
| Zhemchug | [3438](https://services2.arcgis.com/C8EMgrsFcRFL6LrL/arcgis/rest/services/Undersea_Features/FeatureServer/1/query?where=FEATURE_ID%3D3438&outFields=NAME,TYPE,FEATURE_ID&outSR=4326&f=json) | -175.50 / -172.66 | 57.51 / 58.67 | -3493 to -94 | -2388 |
| The Gully | [3107](https://services2.arcgis.com/C8EMgrsFcRFL6LrL/arcgis/rest/services/Undersea_Features/FeatureServer/0/query?where=FEATURE_ID%3D3107&outFields=NAME,TYPE,FEATURE_ID&outSR=4326&f=json) | -60.10 / -58.40 | 43.78 / 44.72 | -2472 to 5 | -231 |
| Guayanilla | [1211](https://services2.arcgis.com/C8EMgrsFcRFL6LrL/arcgis/rest/services/Undersea_Features/FeatureServer/1/query?where=FEATURE_ID%3D1211&outFields=NAME,TYPE,FEATURE_ID&outSR=4326&f=json) | -67.20 / -66.30 | 17.34 / 18.10 | -5137 to 716 | -591 |
| Banderas | [268](https://services2.arcgis.com/C8EMgrsFcRFL6LrL/arcgis/rest/services/Undersea_Features/FeatureServer/0/query?where=FEATURE_ID%3D268&outFields=NAME,TYPE,FEATURE_ID&outSR=4326&f=json) | -106.20 / -105.15 | 20.15 / 20.90 | -3814 to 1921 | -1944 |
| Nazaré | [2145](https://services2.arcgis.com/C8EMgrsFcRFL6LrL/arcgis/rest/services/Undersea_Features/FeatureServer/1/query?where=FEATURE_ID%3D2145&outFields=NAME,TYPE,FEATURE_ID&outSR=4326&f=json) | -10.58 / -9.00 | 39.14 / 40.08 | -4785 to 563 | -2243 |
| Var | [3239](https://services2.arcgis.com/C8EMgrsFcRFL6LrL/arcgis/rest/services/Undersea_Features/FeatureServer/0/query?where=FEATURE_ID%3D3239&outFields=NAME,TYPE,FEATURE_ID&outSR=4326&f=json) | 6.86 / 7.78 | 43.18 / 43.79 | -2597 to 1396 | -1387 |
| Congo | [651](https://services2.arcgis.com/C8EMgrsFcRFL6LrL/arcgis/rest/services/Undersea_Features/FeatureServer/1/query?where=FEATURE_ID%3D651&outFields=NAME,TYPE,FEATURE_ID&outSR=4326&f=json) | 10.73 / 12.45 | -6.63 / -5.32 | -2434 to 191 | -1220 |
| Kayar | [1546](https://services2.arcgis.com/C8EMgrsFcRFL6LrL/arcgis/rest/services/Undersea_Features/FeatureServer/0/query?where=FEATURE_ID%3D1546&outFields=NAME,TYPE,FEATURE_ID&outSR=4326&f=json) | -18.41 / -17.03 | 14.95 / 15.98 | -3170 to 28 | -2499 |
| Indus | [1407](https://services2.arcgis.com/C8EMgrsFcRFL6LrL/arcgis/rest/services/Undersea_Features/FeatureServer/1/query?where=FEATURE_ID%3D1407&outFields=NAME,TYPE,FEATURE_ID&outSR=4326&f=json) | 66.40 / 67.98 | 22.68 / 23.76 | -1668 to -1 | -863 |
| Tenryu | [3095](https://services2.arcgis.com/C8EMgrsFcRFL6LrL/arcgis/rest/services/Undersea_Features/FeatureServer/1/query?where=FEATURE_ID%3D3095&outFields=NAME,TYPE,FEATURE_ID&outSR=4326&f=json) | 136.88 / 138.60 | 33.57 / 34.81 | -4032 to 271 | -1577 |
| Perth | [2409](https://services2.arcgis.com/C8EMgrsFcRFL6LrL/arcgis/rest/services/Undersea_Features/FeatureServer/0/query?where=FEATURE_ID%3D2409&outFields=NAME,TYPE,FEATURE_ID&outSR=4326&f=json) | 114.31 / 115.86 | -32.51 / -31.48 | -4331 to 88 | -1643 |
| Hokitika | [6176](https://services2.arcgis.com/C8EMgrsFcRFL6LrL/arcgis/rest/services/Undersea_Features/FeatureServer/1/query?where=FEATURE_ID%3D6176&outFields=NAME,TYPE,FEATURE_ID&outSR=4326&f=json) | 169.11 / 171.00 | -42.99 / -41.93 | -1505 to 945 | -863 |
| Biobio | [338](https://services2.arcgis.com/C8EMgrsFcRFL6LrL/arcgis/rest/services/Undersea_Features/FeatureServer/1/query?where=FEATURE_ID%3D338&outFields=NAME,TYPE,FEATURE_ID&outSR=4326&f=json) | -74.33 / -73.04 | -37.18 / -36.41 | -4918 to 631 | -621 |
| São Francisco | [6567](https://services2.arcgis.com/C8EMgrsFcRFL6LrL/arcgis/rest/services/Undersea_Features/FeatureServer/1/query?where=FEATURE_ID%3D6567&outFields=NAME,TYPE,FEATURE_ID&outSR=4326&f=json) | -36.61 / -35.93 | -11.00 / -10.48 | -2729 to 16 | -1631 |
| Drygalski | [828](https://services2.arcgis.com/C8EMgrsFcRFL6LrL/arcgis/rest/services/Undersea_Features/FeatureServer/1/query?where=FEATURE_ID%3D828&outFields=NAME,TYPE,FEATURE_ID&outSR=4326&f=json) | -13.60 / -9.21 | -70.23 / -69.04 | -4824 to -1201 | -4462 |

## Source and reproduction

The generator reads [NOAA CoastWatch ERDDAP](https://coastwatch.pfeg.noaa.gov/erddap/griddap/ETOPO_2022_v1_15s.html)
at native grid spacing and weights overlapping cells by longitude and
latitude coverage. It rounds each 144 × 112 Float32 average to the nearest
meter. The ET01 file contains the four signature bytes, little-endian
unsigned 16-bit width and height, then signed little-endian 16-bit elevations
in table order, north to south and west to east within each row.

From the repository root with Python 3 and NumPy installed, run

```sh
python3 tools/make_canyon_fixture.py target/canyon-check/etopo.bin --cache target/canyon-input
diff src/providers/fixtures/canyon_relief/sources.sha256 target/canyon-check/sources.sha256
cmp src/providers/fixtures/canyon_relief/etopo.bin target/canyon-check/etopo.bin
```

The [source hashes](sources.sha256) record the December 21, 2026 downloads.
The output SHA-256 is
`edad240dfae5611f8c9bbb828a095ae0bdee3762cdf1ef2c6ebcc0050f1e1c6d`.
The generator reuses the local CSV cache. The application works offline.

[NOAA NCEI ETOPO 2022 metadata](https://www.ncei.noaa.gov/access/metadata/landing-page/bin/iso?id=gov.noaa.ngdc.mgg.dem%3Aetopo_2022)
records a CC0 dedication. The [gazetteer attribution notice](https://noaa.maps.arcgis.com/home/item.html?id=f09d579c68b84c5184fef1ac69ea7b24)
applies to reference names and positions. Terrain processing and the
choice of viewing windows are specific to this application.
