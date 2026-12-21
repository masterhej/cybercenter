# Tortugas Lidar Cutaway

## Regional crops

The default Garden Key crop and five other sites contain 34,203,256
non-withheld NOAA National Geodetic Survey returns in three classes.
The date labels below come from the tile filenames. Each site uses its own
NAD83(2011) UTM grid and NAVD88 heights in metres. The [Digital Coast
bulk files](https://noaa-nos-coastal-lidar-pds.s3.amazonaws.com/laz/index.html)
use GEOID18. Picker positions give approximate geographic coordinates of
crop centers. All six windows span 600 × 600 m.

| Place and NOAA NGS survey | Tile dates | Zone | SW easting, northing | Ground (2) | Bottom (26) | Water (27) |
| --- | --- | --- | --- | ---: | ---: | ---: |
| [Garden Key, FL](https://www.fisheries.noaa.gov/inport/item/48173) | 2015-03-17 | 17N | 310050, 2724900 | 2,342,254 | 9,025,018 | 22,845 |
| [Loggerhead Key, FL](https://www.fisheries.noaa.gov/inport/item/48173) | 2015-03-15 | 17N | 305300, 2725350 | 4,379,831 | 7,474,363 | 30,371 |
| [Dog Island, FL](https://www.fisheries.noaa.gov/inport/item/56791) | 2017-04-14 | 16N | 732800, 3299850 | 1,465,719 | 967,903 | 472,005 |
| [St. Jeromes Creek, MD](https://www.fisheries.noaa.gov/inport/item/56763) | 2017-04-09 | 18N | 382800, 4220350 | 1,755,611 | 2,140,061 | 417,939 |
| [Napatree Point, RI](https://www.fisheries.noaa.gov/inport/item/48214) | 2014-07-17 and 2014-07-21 | 19N | 258050, 4576350 | 121,270 | 278,566 | 1,458,014 |
| [Great Point, Nantucket, MA](https://www.fisheries.noaa.gov/inport/item/51272) | 2016-10-06 | 19N | 412350, 4582300 | 843,222 | 435,432 | 572,832 |

NOAA's public records warn that terrain and shorelines can change.
These data cannot establish current conditions or support navigation.
The class filters, 5 m display sampling, 10 m statistics and support
threshold described below apply to all sites. The chart runs from −8 m
to +4 m at the first four sites, +12 m at Napatree Point, and +8 m at
Great Point to include the higher ground. A blank never supplies a
synthetic bottom. Each site opens on a section with supported bottom
and water readings at the cursor. The three site stops retain the
same row to make it easier to compare terrain across the section.

## Original Garden Key crop

Data credit: NOAA National Geodetic Survey, [2015 NOAA NGS Topobathy Lidar:
Dry Tortugas (FL)](https://www.fisheries.noaa.gov/inport/item/48173),
distributed by [NOAA Digital Coast](https://noaa-nos-coastal-lidar-pds.s3.amazonaws.com/laz/geoid18/6210/index.html).
Garden Key is documented by the [National Park
Service](https://www.nps.gov/drto/planyourvisit/garden-key.htm).
The NOAA survey was acquired March 14–23, 2015; the four provided
tile names used here are dated March 17. These are archive labels rather
than a measured common instant for all returns.

The COPC embedded coordinate system uses NAD83(2011) / UTM 17N and NAVD88
height; the NOAA bulk index identifies GEOID18. The 600 × 600 m crop
begins at easting 310050 m, northing 2724900 m, with upper edges excluded.
It contains 2,342,254 non-withheld class 2 returns (ground), 9,025,018
class 26 returns (bottom), and 22,845 class 27 returns (water surface).
The tool does not reclassify points by height; a ground-classified return
can have negative NAVD88 elevation. Unclassified, object, and noise
classes are not shown. These are return counts, not numbers of independent
passes. NOAA cautions that some returns may be misclassified.

The section uses 10 m grid cells, fixed in UTM, for each class independently.
For each nonempty population, P10, P50 (display median), and P90 are
nearest indexed sorted observations, then rounded to centimeters for storage.
The chart gaps cells with fewer than five returns, as well as missing cells.
The shaded blocks on the map are 10 m median summaries of supported ground
or bottom points, not measurements within every patch. The separately
lit point symbols sample one lower-middle actual observation by height per
occupied 5 m cell and class; horizontal coordinates are quantized to 0.1 m,
heights to 0.01 m. There are 3,207 ground, 9,910 bottom, and 5,213 water
symbols. Display dots aren't the sample used to compute the section.
Elevation relief is exaggerated for display.

A selected cell centered at E310295 N2725245 has a −3.02 m NAVD88
bottom median (4,093 returns) and −0.17 m NAVD88 water-surface median
(25 returns). These are separate elevation populations, not a surveyed
depth at a known tide stage. NAVD88 zero is not a nautical datum. The
archive does not describe current conditions or certify safe navigation.

## Reproduction

[tiles.csv](tiles.csv) lists the 24 source tiles with the dataset ID,
grid origin, UTM zone and SHA-256. The exact NOAA URL template is
`https://noaa-nos-coastal-lidar-pds.s3.amazonaws.com/laz/geoid18/DATASET/TILE`.
Accessed December 21, 2026 for the five additional sites. Use Python 3.11+
with NumPy, laspy, lazrs and pyproj from this directory. Regenerating
all sites requires over a gigabyte of source files.

```sh
python export_tortugas.py SOURCE_DIR . --site all --download
```

Pass one ID from the first column of tiles.csv to rebuild a single crop.
The default is garden. Raw Garden Key tiles live directly in SOURCE_DIR,
while the other five use one subdirectory per ID. Omit `--download` to
use local files. The four Garden Key downloads and outputs below retain
their original hashes.

From the official [NOAA bulk index](https://noaa-nos-coastal-lidar-pds.s3.amazonaws.com/laz/geoid18/6210/index.html),
download only the following files. Install Python NumPy, laspy and lazrs;
run `python export_tortugas.py SOURCE_DIR OUTPUT_DIR`. SHA-256 as checked
December 20, 2026:

| File | SHA-256 |
| --- | --- |
| 20150317_310000e_2725000n.copc.laz | `81533373cc41b9e620db508362aa1db9bbaad9b164f960068fec8871926f391f` |
| 20150317_310000e_2725500n.copc.laz | `fb505a96743d8cb162beb6329d36fce1a9f24281569ccf97e9f7f9c8f7a4b73d` |
| 20150317_310500e_2725000n.copc.laz | `c9dde3c28f951290b457092e133146e475d3e0771617a79aef297d84897ba107` |
| 20150317_310500e_2725500n.copc.laz | `f8f45ff3f00637e26de89105ba06f0e44998c8cf9b2288816dce4595b3c755b4` |
| cloud-2.z | `9dc5219e2be2cdd2f4bdbe5d8d78fe4e88ccdba39552879ae0682b91ca8328ae` |
| cloud-26.z | `bc4f3a30967f823281c59b7f8936e58af46c23190f615ba8aaf23af52ebb1608` |
| cloud-27.z | `f575182337f2e4b4ec4eb6472be41fb31bafb053d68d0cc03919fe2c159cc405` |
| surface-stats.z | `85a2c7853f1fb53f52c7e2ff64175cb418fe990c71ac2c8db9f100834e2f0d80` |

Each Garden Key cloud payload is zlib-compressed triples of signed little-endian
int16: east offset ×10, north offset ×10, NAVD88 elevation ×100.
The stats file is zlib-compressed class-major (2, 26, 27), south-to-north
row major (east increasing within row), little-endian records of count
(u16) and three elevations (i16 centimeters) in P10/P50/P90 order.


The new subdirectories retain the same statistics format. Cloud coordinates
use identical precision with lossless delta coding. After zlib inflation,
the six byte planes store low then high bytes of the signed east delta,
then north delta, then elevation delta. Within each plane points retain
5 m cell order. Accumulate each component separately starting at zero.
