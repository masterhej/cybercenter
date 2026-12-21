# Gatun Water & Traffic Replay

The Panama Canal Authority provides the [Gatun Water Level
Indicators](https://evtms-rpts.pancanal.com/eng/h2o/index.html), which label
the [CSV history](https://evtms-rpts.pancanal.com/eng/h2o/Download_Gatun_Lake_Water_Level_History.csv)
separately from projections. This fixture retains all 244 reported date
labels and hundredth-foot values from 2024-01-01 to 2024-08-31. It uses the
source lake level in feet without changing the datum or assigning a
time of day. It is not lake depth, available draft, or a navigation aid.
The archive's January–August minimum is 80.17 ft (April 23) and its maximum
is 85.87 ft (August 31). Missing dates would encode as zero and are not
interpolated; none were missing in this subset.

The Authority's monthly operations summaries give actual **oceangoing
transits**, not vessel arrivals, booking slots, or unique hulls. The three
beam classes are strictly under 91 ft, 91 to strictly under 107 ft, and
107 ft and over. Counts were transcribed from section 2 and checked
against the total for each month. Derived transits/day are exact
integer totals divided by the number of calendar days in the month,
including February 29; this can differ by 0.1 from a sum of rounded report
class averages. Monthly class bars are discrete; they are not a daily
traffic series. No operational constraints or causal effect are inferred
from the chart alignment.

| Month | Authority advisory | Total |
| --- | --- | ---: |
| January | [A-04-2024](https://pancanal.com/wp-content/uploads/2024/01/ADV04-2024-Monthly-Canal-Operations-Summary-%E2%80%93-January-2024.pdf#page=1) | 702 |
| February | [A-05-2024](https://pancanal.com/wp-content/uploads/2024/01/3654-FEB-MONTHLY-Febrero.-1.pdf#page=1) | 662 |
| March | [A-11-2024](https://pancanal.com/wp-content/uploads/2024/01/ADV11-2024-Monthly-Canal-Operations-Summary-March-2024-1.pdf#page=1) | 747 |
| April | [A-14-2024](https://pancanal.com/wp-content/uploads/2024/01/ADV14-2024-Monthly-Canal-Operations-Summary-%E2%80%93-April-2024.pdf#page=1) | 789 |
| May | [A-18-2024](https://pancanal.com/wp-content/uploads/2024/01/ADV-18-2024-Monthly-Canal-Operations-Summary-May-2024.pdf#page=1) | 805 |
| June | [A-21-2024](https://pancanal.com/wp-content/uploads/2024/01/ADV21-2024-Monthly-Canal-Operations-Summary-June-2024.pdf#page=1) | 871 |
| July | [A-27-2024](https://pancanal.com/wp-content/uploads/2024/08/ADV27-2024-Monthly-Canal-Operations-Summary-July-2024.pdf#page=1) | 918 |
| August | [A-33-2024](https://pancanal.com/wp-content/uploads/2024/09/ADV33-2024-Monthly-Canal-Operations-Summary-August-2024.pdf#page=1) | 957 |

The map is a contextual [NOAA NCEI ETOPO 2022](https://www.ncei.noaa.gov/products/etopo-global-relief-model)
regional shaded relief plate. Elevation exaggeration is visual only. The
Gatun glyph is a stylized gauge at an approximate lake location, not a
surveyed sensor position, bathymetric model, waterline or lock profile.

Reproducibility: save the daily history as gatun.csv. Fetch the public
[ETOPO subset](https://coastwatch.pfeg.noaa.gov/erddap/griddap/ETOPO_2022_v1_15s.csv?z%5B(8.80):2:(9.51)%5D%5B(-80.18):2:(-79.35)%5D).
Run `python export.py gatun.csv relief.csv OUTPUT_DIR`. Levels are u16
hundredths of a foot and ETOPO is compressed i16 rounded metres, both
little-endian. `transits.csv` is included as a separately reproducible
transcription of the eight official page-one tables. Source SHA-256:

```text
8f29d9bde8b628dfed2f19a3461623b7d1a7bdcf05c497cc31a76cbf54d6d398  raw/apr.pdf
217ab63a90f4dc97f9bb2e597be7e99cf0aa446bb2bc271605215330c0cb9fe2  raw/aug.pdf
5be0d2e39f9d26a6d7e2f6b77efbe059ccd64ce005b4e82ec81709863e60eb93  raw/feb.pdf
ba7761990da086e3ef26870f0e72f57de3dc55f8c62c4200d561ae058fe3f727  raw/jan.pdf
2798954d6e5deb41d3f265e176282855eae56de17ae23510d267a39ca9869844  raw/jul.pdf
48fc9183c35d4e9e882aff944d1e23202b2b2d80c090e06aaf4b5ee77adddcc8  raw/jun.pdf
93dccd2128063c83a94d3a85769c7c5d19d5f9f98f1be67caf72c9e85994ab5a  raw/mar.pdf
fb047346bbb1d5aa5202b5010aa2328be4bc575f0a73c0a48fc47b26d008415b  raw/may.pdf
bd83b945a2dc6cf73bc4767903b225c284591f126881586e750ade39f6bccf7d  raw/gatun.csv
162a47c8613d94cc6da6a54859262eb60b61b823184b6174191932adb0b065ad  raw/relief.csv
```

## More places in the canal and lock replay

Gatun remains the default. The 13 US and Seaway locations cover March 1 through
October 31, 2024. This eight-month window fits a single St. Lawrence
navigation season and includes a complete set of monthly grain observations
at every selected US lock. Water readings are in feet at these sites and
in centimetres at the locks in Brittany described below. Each location
has its own vertical reference and chart scale. Compare changes within a
site. Absolute readings from different gauges can have different origins.

The three selectable dates mark the first minimum, last maximum, and the
largest absolute seven-day change ending on a different date (last in a tie).
The water scale uses the retained daily samples. A missing endpoint suppresses
the weekly change. The lower chart always uses discrete monthly totals or
their average per calendar day, including days without a water reading and
days when navigation may have been closed. These historical observations
cannot establish causes of traffic changes, ship draft limits or safe passage.

### St. Lawrence Seaway

[2024 Traffic Report](https://greatlakes-seaway.com/wp-content/uploads/2025/04/traffic_report_2024_en.pdf),
Great Lakes St. Lawrence Seaway Development Corporation (GLS) and The
St. Lawrence Seaway Management Corporation (SLSMC). The small manual
transcription in [seaway.csv](seaway.csv) records numeric facts from tables
W4 and M4. Report SHA-256 was
`2292df5dab32bde4cd3f59ca975869afcbb99887e397074a11425d65945f9273`.
The report stays with its publishers. Recheck the transcription in a browser.
The generator never downloads the report or uses a Seaway Business Application.

* Welland Canal (`welland`) had 2,402 toll transits in the window. Water
  comes from [Buffalo, NY](https://tidesandcurrents.noaa.gov/stationhome.html?id=9063020)
  on Lake Erie, near the canal's upper end.
* Montréal–Lake Ontario (`seaway`) had 2,069 toll transits. The
  [Ogdensburg, NY](https://tidesandcurrents.noaa.gov/stationhome.html?id=8311030)
  gauge measures the St. Lawrence River.

A section transit requires passage through at least one of its locks.
A tug and barge count separately. A vessel can appear in both sections,
so adding the two totals would double count some trips. Bars group upbound
loaded, downbound loaded and both directions in ballast. The four inputs
must sum to the published monthly total. The point on each map locates
the water gauge. The traffic covers the named section.

NOAA NOS [CO-OPS daily means](https://api.tidesandcurrents.noaa.gov/api/prod/)
use local standard time and feet relative to IGLD 1985. The filter requires
both [flags](https://api.tidesandcurrents.noaa.gov/api/dev/responseHelp.html)
to equal zero. Inferred values were omitted at Buffalo on April 14 and
Ogdensburg on August 20, 21, 26 and 27.

### US inland locks

[USDA Agricultural Marketing Service, Monthly Grain and Fertilizer Barge Movements](https://agtransport.usda.gov/Barge/Monthly-Grain-and-Fertilizer-Barge-Movements/sthp-khuk)
provides short tons by river, lock, direction and commodity. Each bar sums
the four reported downbound grain categories. Corn and soybeans have their
own colors. The remaining category combines wheat with USDA's other grains
(sorghum, barley, rye and oats). Fertilizer and upbound movements are
excluded. The bars describe cargo weight, so a single long vessel trip
can contribute tonnage at several successive locks. Tonnage cannot be
used to infer vessel counts. The lower chart axis uses thousands of short
tons. The header and mix give the unscaled values.

| ID | River and traffic location | Water record | Missing days | Short tons |
| --- | --- | --- | --- | ---: |
| mi06 | Mississippi, Trempealeau 6 | LockDam_06 pool, NAVD 88 series | 0 | 1,809,500 |
| mi15 | Mississippi, Rock Island 15 | MI15 pool stage | 0 | 3,245,736 |
| mi27 | Mississippi, Chain of Rocks 27 | LD 27 pool elevation | 0 | 10,805,274 |
| il07 | Illinois, Peoria | IL07 pool elevation | 0 | 2,287,522 |
| il08 | Illinois, La Grange | IL08 pool elevation | 0 | 3,212,270 |
| oh42 | Ohio, McAlpine | McAlpineUPR stage at Louisville Water Tower | 3 | 1,878,864 |
| oh52 | Ohio, Olmsted | OlmstedUpr stage | 4 | 6,783,145 |
| mk01 | McClellan–Kerr, Norrell 1 | Lock_01 headwater elevation | 0 | 880,900 |
| mk13 | Arkansas, James W. Trimble 13 | LD13 headwater elevation | 3 | 624,400 |
| co01 | Columbia, Bonneville | Average forebay elevation | 0 | 2,578,110 |
| co24 | Columbia, McNary | Average forebay elevation | 0 | 2,383,600 |

`oh52` retains the legacy USDA code. [USDA's barge series](https://agtransport.usda.gov/Barge/Upbound-and-Downbound-Loaded-and-Empty-Barge-Movem/w6ip-grsn)
documents the change from Locks 52 to Olmsted in November 2018.

The first nine locations use [US Army Corps of Engineers CWMS](https://water.usace.army.mil/data)
instantaneous readings at exactly 12:00 UTC on each date. Stage is relative
to the local gauge zero. Pool and headwater series retain their source
elevation datum. Only numeric values with quality code 0 or 3 enter this
snapshot, including unscreened readings. Treat the data as preliminary,
subject to revision, and for general information only. The two Ohio series
lack samples April 27–29. Olmsted also lacks August 28. Three Trimble values
on March 15–17 had other quality codes and were left out. Coordinates come
from each office's CWMS locations metadata.

The [USACE Northwestern Division project reports](https://www.nwd.usace.army.mil/CRWM/Water-Control-Data/Project-Data/)
provide average forebay elevation in feet by day for Bonneville and McNary.
We retain the report dates and use approximate project locations from
USGS [14128870](https://waterdata.usgs.gov/monitoring-location/USGS-14128870/)
and [14019200](https://waterdata.usgs.gov/monitoring-location/USGS-14019200/).
USGS supplies only map context for those two sites.

### Brittany, France

[Région Bretagne, Trafic aux écluses 2009–2026](https://data.bretagne.bzh/explore/assets/trafic-cumul/)
updated November 27, 2026. Each value counts [boat passages through a lock](https://canaux.bretagne.bzh/br/actualites/navigation-sur-les-canaux-en-2021-le-point/).
The dataset gives one count per month. A boat can pass through more than
one lock or through the same lock more than once. These counts cannot
identify unique boats, lock operations, directions or vessel classes.
The bar under the map gives the selected month's share of the eight months
at that lock. Malestroit has records for March through October. The other
selected locks have records for April through November. All eight entries
are required. The calculation leaves unreported months outside the window.

Water measurements and coordinates come from [Système d'Information sur l'Eau,
Données aux stations hydrométriques](https://www.data.gouv.fr/datasets/donnees-aux-stations-hydrometriques),
PHyC snapshot of May 12, 2026. Both French datasets use
[Licence Ouverte 2.0](https://www.data.gouv.fr/pages/legal/licences/etalab-2-0).
The map locates each gauge using the station catalog. Lock and gauge
coordinates are within 50 metres of each other.

| ID | Traffic key | Gauge | Water sample | Missing days | Boat passages |
| --- | --- | --- | --- | ---: | ---: |
| fr25 | ECL_NB025 | [Malestroit](https://www.hydro.eaufrance.fr/stationhydro/J840231001/fiche) | Downstream, 12 UTC | 0 | 1,565 |
| fr21 | ECL_NB021 | [Le Guéslin](https://www.hydro.eaufrance.fr/stationhydro/J850231003/fiche) | Upstream, 12 UTC | 0 | 2,237 |
| fr12 | ECL_V12 | [Guipry](https://www.hydro.eaufrance.fr/stationhydro/J770061001/fiche) | At lock, 12 UTC | 0 | 1,533 |
| fr13 | ECL_V13 | [Mâlon](https://www.hydro.eaufrance.fr/stationhydro/J770061002/fiche) | Upstream, 12 UTC | 1 | 1,494 |
| fr237 | ECL_NB237 | [Guily Glas](https://www.hydro.eaufrance.fr/stationhydro/J382183001/fiche) | Tidal, highest five-minute reading per UTC day | 2 | 273 |

[PHyC records](https://hydro.eaufrance.fr/uploads/Publications/HydroPortail_p_en_main_utilisateurs_HPpubllc_20220414.pdf#page=13)
use UTC and millimetres. The replay displays centimetres relative to
each gauge's own reference, with no shift to a common vertical datum.
At Le Guéslin (Le Guelin in PHyC), nine readings are below the local
gauge zero. The upstream station has all 244 noon readings. The downstream
station reports irregular times.
The [quality filters](https://data.ofb.fr/catalogue/data-eaufrance/api/records/2b5ab7c3-f0d3-4653-9fd5-cfb133a914fb/attachments/codes%20observations%20hydro.pdf)
retain measured heights (method 0), continuity code 0 and qualifications
16 or 20 (unqualified or good). These records include raw measurements.
Treat them as preliminary. The October 9 reading at Mâlon was adjusted
by an expert (method 10) and is omitted.

At the maritime lock, Guily Glas, a fixed
time of day would sample different parts of the tidal cycle. Instead
the replay shows the highest recorded height among the 288 five-minute
readings for each complete day. October 17 and November 15 lack some
readings. The observed high can differ from the actual high between
observations. None of these heights indicate channel depth.

### Relief, credit and reproduction

Each map uses a separate 101 × 86 crop of [NOAA NCEI ETOPO 2022 v1](https://doi.org/10.25921/fd45-gt74),
with 15 arc-second spacing at US and Breton locks and 30 arc-second spacing
at the Seaway sections. A static water tint shows the fraction of each
rendered terrain face classified as permanent water (class 80) in 2021.
Contrast is enhanced for narrow channels. This reference layer is independent
of the daily gauge values and does not portray a 2024 shoreline or flood.

© ESA WorldCover project 2021 / Contains modified Copernicus Sentinel data (2021) processed by ESA WorldCover consortium.
Adapted from [Zanaga et al., ESA WorldCover 10 m 2021 v200](https://doi.org/10.5281/zenodo.7254221)
under [CC BY 4.0](https://creativecommons.org/licenses/by/4.0/).
See [ESA data access and attribution](https://esa-worldcover.org/en/data-access).
Only the fractional coverages remain. No agency endorsement is implied.

The original URLs and response SHA-256 hashes are in
[lock_sources.csv](lock_sources.csv). The generator adjusts the USACE
project reports' relative month argument and checks the returned month.
It prints a warning if a source has changed. For the French gauges it
requests byte ranges of [stations_FJ.tar](https://bnum.din.gouv.fr/mdrive/index.php/s/Y2oAEKmf7BPExyR)
and checks the tar headers before reading each station-year. The hashes
for each `fr*.gz` apply to the gzip member bytes. If the publisher replaces
the archive, obtain the May 2026 snapshot and use the matching file in
`stations_FJ/<station>/2024_H.csv.gz` or `2024_HQ.csv.gz` under the cache
name shown in the CSV. WorldCover is read separately
by window from its versioned public GeoTIFFs using Rasterio. Use an empty
scratch directory for a fresh download. Restart with the same directory
to reuse downloaded files and derived masks. Tested with Python
3.14, NumPy 2.5.5 and Rasterio 1.5.0.

```sh
python export_locks.py path/to/scratch path/to/output/locks.z
```

The zlib stream holds 18 records in picker order. Each has a zero-padded
eight-byte ID and four f32 bounds (west, south, east, north). Next come
245 u16 values for March–October or 244 for April–November. US and Seaway
water values use hundredths of a foot rounded half up. French water values
use integer millimetres plus 32,768 to allow signed readings. In both
encodings zero means missing. Next are 8 × 3 u32 traffic values (for France,
one total and two unused zeros), 8,686 i16 rounded elevations in metres,
and 50 × 43 u8 water fractions scaled by 255. All numbers are little-endian.
Terrain and coverage rows run south to north. Uncompressed SHA-256 is
`3f3b09916f0833f0e886088141247f5021c33f2f7227ce2788aa8b4f0dd5cdc2`.
