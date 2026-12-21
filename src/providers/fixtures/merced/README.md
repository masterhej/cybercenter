# River replay

Compare **daily mean discharge** from two USGS streamgages over the same
122 calendar days, April 1 through July 31, in 2022 and 2023. Dates follow
the local USGS record. All 16,104 values across the 33 corridors have
approved publication status. The USGS [daily values schema](https://api.waterdata.usgs.gov/ogcapi/v1/collections/daily/schema?f=html)
defines the statistic, units and separate quality flags. We use discharge
parameter `00060`, mean statistic `00003` and cubic feet per second (cfs).
Each pair shares one chart scale. A `k` on the axis means thousands.

The two gauges are A and B. The location picker points to the coordinates
and USGS page for B, which is selected by default. The map, both curves and
the peak shortcuts use the selected pair. Peaks are the largest **daily
means** in each four-month window. The shortcut selects the last day
in a tie, as on April 26–27, 2023 at Grand Canyon. These records cannot resolve an
instantaneous crest, gauge stage, flood extent, travel time or a forecast.

| Display | USGS qualifier | Station-days |
|---|---|---:|
| No flag | None | 15,445 |
| EST | ESTIMATED | 258 |
| EST/ICE | ESTIMATED + ICE | 1 |
| EST/REV | ESTIMATED + REVISED | 3 |
| EST/EQUIP | ESTIMATED + EQUIP | 29 |
| REV | REVISED | 363 |
| INTERP | FORCEINTERPOLATION | 5 |

Open points mark USGS estimates. The USGS supplied all qualified values,
including those marked INTERP. The exporter leaves absent observations
blank. The viewer shows NO DATA and breaks the line at a gap. A reported
zero remains a zero.

The static terrain comes from the [USGS National Map 3D Elevation Program](https://elevation.nationalmap.gov/arcgis/rest/services/3DEPElevation/ImageServer).
Each view uses a 240 × 120 WGS84 F32 GeoTIFF, averaged over 2 × 2 blocks
and rounded to whole meters. Relief and shading scale to the local range
of elevations. Heights are exaggerated. The pins locate the gauges on
this terrain. They do not represent water height.

Source credit goes to the U.S. Geological Survey for the water records,
monitoring-location metadata and 3DEP elevation data. USGS-produced data
are in the [U.S. public domain](https://www.usgs.gov/faqs/are-usgs-reportspublications-copyrighted).
Cybercenter performs the geographic cropping, resampling, packing and display.

## Locations and station pages

| Place ID | Location | Gauge A | Gauge B |
|---|---|---|---|
| `yosemite` | Merced / Yosemite, California | [Happy Isles 11264500](https://waterdata.usgs.gov/monitoring-location/USGS-11264500/) | [Pohono Bridge 11266500](https://waterdata.usgs.gov/monitoring-location/USGS-11266500/) |
| `chattahoochee` | Chattahoochee River, Georgia | [Norcross 02335000](https://waterdata.usgs.gov/monitoring-location/USGS-02335000/) | [Atlanta 02336000](https://waterdata.usgs.gov/monitoring-location/USGS-02336000/) |
| `glenwood` | Colorado / Glenwood, Colorado | [Dotsero 09070500](https://waterdata.usgs.gov/monitoring-location/USGS-09070500/) | [Glenwood Springs 09085100](https://waterdata.usgs.gov/monitoring-location/USGS-09085100/) |
| `grand-canyon` | Colorado / Grand Canyon, Arizona | [Lees Ferry 09380000](https://waterdata.usgs.gov/monitoring-location/USGS-09380000/) | [Grand Canyon 09402500](https://waterdata.usgs.gov/monitoring-location/USGS-09402500/) |
| `columbia` | Columbia River, Washington | [Grand Coulee 12436500](https://waterdata.usgs.gov/monitoring-location/USGS-12436500/) | [Bridgeport 12438000](https://waterdata.usgs.gov/monitoring-location/USGS-12438000/) |
| `connecticut` | Connecticut River, Massachusetts / Connecticut | [Holyoke 01172010](https://waterdata.usgs.gov/monitoring-location/USGS-01172010/) | [Thompsonville 01184000](https://waterdata.usgs.gov/monitoring-location/USGS-01184000/) |
| `cumberland` | Cumberland River, Tennessee | [Nashville 03431500](https://waterdata.usgs.gov/monitoring-location/USGS-03431500/) | [Ashland City 03431790](https://waterdata.usgs.gov/monitoring-location/USGS-03431790/) |
| `cuyahoga` | Cuyahoga River, Ohio | [Jaite 04206425](https://waterdata.usgs.gov/monitoring-location/USGS-04206425/) | [Independence 04208000](https://waterdata.usgs.gov/monitoring-location/USGS-04208000/) |
| `delaware` | Delaware River, New York / New Jersey | [Port Jervis 01434000](https://waterdata.usgs.gov/monitoring-location/USGS-01434000/) | [Montague 01438500](https://waterdata.usgs.gov/monitoring-location/USGS-01438500/) |
| `french-broad` | French Broad River, North Carolina | [Asheville 03451500](https://waterdata.usgs.gov/monitoring-location/USGS-03451500/) | [Marshall 03453500](https://waterdata.usgs.gov/monitoring-location/USGS-03453500/) |
| `guadalupe` | Guadalupe River, Texas | [Hunt 08165500](https://waterdata.usgs.gov/monitoring-location/USGS-08165500/) | [Kerrville 08166200](https://waterdata.usgs.gov/monitoring-location/USGS-08166200/) |
| `hudson` | Hudson River, New York | [Hadley 01318500](https://waterdata.usgs.gov/monitoring-location/USGS-01318500/) | [Fort Edward 01327750](https://waterdata.usgs.gov/monitoring-location/USGS-01327750/) |
| `kanawha` | Kanawha River, West Virginia | [Kanawha Falls 03193000](https://waterdata.usgs.gov/monitoring-location/USGS-03193000/) | [Charleston 03198000](https://waterdata.usgs.gov/monitoring-location/USGS-03198000/) |
| `kenai` | Kenai River, Alaska | [Cooper Landing 15258000](https://waterdata.usgs.gov/monitoring-location/USGS-15258000/) | [Skilak Outlet 15266110](https://waterdata.usgs.gov/monitoring-location/USGS-15266110/) |
| `kennebec` | Kennebec River, Maine | [The Forks 01042500](https://waterdata.usgs.gov/monitoring-location/USGS-01042500/) | [Bingham 01046500](https://waterdata.usgs.gov/monitoring-location/USGS-01046500/) |
| `maumee` | Maumee River, Indiana | [Fort Wayne 04182900](https://waterdata.usgs.gov/monitoring-location/USGS-04182900/) | [New Haven 04183000](https://waterdata.usgs.gov/monitoring-location/USGS-04183000/) |
| `st-louis` | Mississippi / St. Louis, Illinois / Missouri | [Grafton 05587450](https://waterdata.usgs.gov/monitoring-location/USGS-05587450/) | [St. Louis 07010000](https://waterdata.usgs.gov/monitoring-location/USGS-07010000/) |
| `st-paul` | Mississippi / St. Paul, Minnesota | [St. Paul 05331000](https://waterdata.usgs.gov/monitoring-location/USGS-05331000/) | [Hastings 05331580](https://waterdata.usgs.gov/monitoring-location/USGS-05331580/) |
| `missouri` | Missouri River, Missouri | [Kansas City 06893000](https://waterdata.usgs.gov/monitoring-location/USGS-06893000/) | [Napoleon 06894650](https://waterdata.usgs.gov/monitoring-location/USGS-06894650/) |
| `halawa` | North Halawa Stream, Oahu / Hawaii | [Honolulu 16226200](https://waterdata.usgs.gov/monitoring-location/USGS-16226200/) | [Halawa 16226400](https://waterdata.usgs.gov/monitoring-location/USGS-16226400/) |
| `ohio` | Ohio River / Louisville, Kentucky | [Water Tower 03292494](https://waterdata.usgs.gov/monitoring-location/USGS-03292494/) | [Louisville 03294500](https://waterdata.usgs.gov/monitoring-location/USGS-03294500/) |
| `platte` | Platte River, Nebraska | [Overton 06768000](https://waterdata.usgs.gov/monitoring-location/USGS-06768000/) | [Kearney 06770200](https://waterdata.usgs.gov/monitoring-location/USGS-06770200/) |
| `potomac` | Potomac River, Maryland / Washington DC | [Point Of Rocks 01638500](https://waterdata.usgs.gov/monitoring-location/USGS-01638500/) | [Little Falls 01646500](https://waterdata.usgs.gov/monitoring-location/USGS-01646500/) |
| `rio-grande` | Rio Grande / Big Bend, Texas | [Castolon 08374550](https://waterdata.usgs.gov/monitoring-location/USGS-08374550/) | [Rio Grande Vlg 08375300](https://waterdata.usgs.gov/monitoring-location/USGS-08375300/) |
| `manati` | Rio Grande de Manati, Puerto Rico | [Morovis 50031000](https://waterdata.usgs.gov/monitoring-location/USGS-50031000/) | [Ciales 50035000](https://waterdata.usgs.gov/monitoring-location/USGS-50035000/) |
| `snake` | Snake River, Wyoming | [Moran 13011000](https://waterdata.usgs.gov/monitoring-location/USGS-13011000/) | [Moose 13013650](https://waterdata.usgs.gov/monitoring-location/USGS-13013650/) |
| `susquehanna` | Susquehanna River, Pennsylvania | [Bloomsburg 01538700](https://waterdata.usgs.gov/monitoring-location/USGS-01538700/) | [Danville 01540500](https://waterdata.usgs.gov/monitoring-location/USGS-01540500/) |
| `suwannee` | Suwannee River, Florida | [Ellaville 02319500](https://waterdata.usgs.gov/monitoring-location/USGS-02319500/) | [Branford 02320500](https://waterdata.usgs.gov/monitoring-location/USGS-02320500/) |
| `virgin` | Virgin River, Utah | [Virgin 09406000](https://waterdata.usgs.gov/monitoring-location/USGS-09406000/) | [Hurricane 09408150](https://waterdata.usgs.gov/monitoring-location/USGS-09408150/) |
| `willamette` | Willamette River, Oregon | [Corvallis 14171600](https://waterdata.usgs.gov/monitoring-location/USGS-14171600/) | [Albany 14174000](https://waterdata.usgs.gov/monitoring-location/USGS-14174000/) |
| `winooski` | Winooski River, Vermont | [Montpelier 04286000](https://waterdata.usgs.gov/monitoring-location/USGS-04286000/) | [Essex Junction 04290500](https://waterdata.usgs.gov/monitoring-location/USGS-04290500/) |
| `wisconsin` | Wisconsin River, Wisconsin | [Wisconsin Dells 05404000](https://waterdata.usgs.gov/monitoring-location/USGS-05404000/) | [Muscoda 05407000](https://waterdata.usgs.gov/monitoring-location/USGS-05407000/) |
| `yellowstone` | Yellowstone River, Montana | [Corwin Springs 06191500](https://waterdata.usgs.gov/monitoring-location/USGS-06191500/) | [Livingston 06192500](https://waterdata.usgs.gov/monitoring-location/USGS-06192500/) |

## Reproduce the 32 additional corridors

The [generator](../../../../tools/make_river_corridors.py) requires Python
and Pillow only at export time. Run from the repository root. Use a clean
directory for the original data. Omit `--download` to rebuild entirely from
cached originals.

```sh
python3 tools/make_river_corridors.py --download RAW_DIR src/providers/fixtures/merced
```

[corridors.csv](corridors.csv) records each gauge pair, WGS84 bounds,
report count and SHA-256 hashes of the two raw files for that location
as retrieved on 2026-12-21. The shared monitoring-location response,
`stations.json`, had SHA-256
`24fdc0a8ee41d23c822f0fb1f51008f9aad25063137e61568ea678368652c196`.
OGC responses include a request timestamp and can change even if values
stay the same. USGS can revise its records or terrain at the source.

Use A and B from the manifest, including the `USGS-` prefix. The station
request uses the comma-separated pairs in manifest order. The generator
checks both coordinates against the [monitoring-location collection](https://api.waterdata.usgs.gov/ogcapi/v1/collections/monitoring-locations)
and the daily records. It centers the 2:1 tile on the pair, rounding the
center to six decimals and the width up to 0.001 degrees. The longer
separation occupies approximately two thirds of that dimension. The
generator checks the returned raster projection, resolution and bounds
before reducing it.

```
https://api.waterdata.usgs.gov/ogcapi/v1/collections/monitoring-locations/items?id=A,B,...&limit=100&f=json
https://api.waterdata.usgs.gov/ogcapi/v1/collections/daily/items?monitoring_location_id=A,B&parameter_code=00060&statistic_id=00003&limit=1000&f=json&time=2022-04-01%2F2023-07-31
https://elevation.nationalmap.gov/arcgis/rest/services/3DEPElevation/ImageServer/exportImage?bbox=WEST%2CSOUTH%2CEAST%2CNORTH&bboxSR=4326&imageSR=4326&size=240%2C120&format=tiff&pixelType=F32&interpolation=RSP_BilinearInterpolation&f=image
```

Each `ID.z` is a zlib stream. The first 7,200 uncompressed bytes are the
low bytes of the signed 16-bit DEM followed by 7,200 high bytes in the
same row-major order, starting at the northwest corner. The remaining
ASCII data start with one comma-separated line of west, north, width,
longitude A, latitude A, longitude B and latitude B in degrees. The CSV
after that line follows Yosemite's schema and date order.

## Reproduce the Yosemite default

The original tile covers west −119.716, east −119.545, north 37.7825 and
south 37.697. Its file stores signed 16-bit meters in little-endian order.
Its original CSV and terrain ship unchanged.

Download the sources below (frozen 2026-12-20), using the ID substitution
for each site's JSON name, plus the relief GeoTIFF:

```
https://api.waterdata.usgs.gov/ogcapi/v1/collections/daily/items?monitoring_location_id=USGS-SITE&parameter_code=00060&statistic_id=00003&limit=500&f=json&time=2022-04-01%2F2023-07-31
https://api.waterdata.usgs.gov/ogcapi/v1/collections/monitoring-locations/items/USGS-SITE?f=json
https://elevation.nationalmap.gov/arcgis/rest/services/3DEPElevation/ImageServer/exportImage?bbox=-119.716%2C37.697%2C-119.545%2C37.7825&bboxSR=4326&imageSR=4326&size=240%2C120&format=tiff&pixelType=F32&interpolation=RSP_BilinearInterpolation&f=image
```

```sh
# Python with Pillow installed; no Python runtime dependency in Cybercenter.
python tools/make_merced_fixture.py RAW_DIR src/providers/fixtures/merced
```

Original SHA-256 (daily exports may change order or revisions):
```
73525ecf944f38eb313f1aabaa1137bb0c7f7c6c1a2f9fca8f01ead9be8d9ba4  11264500.json
07cf3641df90114512ebfeb51c43870910442a074f9614b215a8ac21f6848f02  11266500.json
03088fe797c6f54d2d026b341f5c15055058dab8e7e775b0870a8fee737c9ded  meta-11264500.json
011419a8baea010a6a7ec5a8b3355aacae7df575d11b6efa27e651ec1dd63832  meta-11266500.json
947d24692237d60b8dcec7d1d8230cb42f8252866cee6855d09f85a7dfb51eff  relief.tif
```
