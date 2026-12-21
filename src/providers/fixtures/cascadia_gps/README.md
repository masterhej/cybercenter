# Regional GPS replay

The archive compares 52 GPS stations in 13 regions, July 1 through October 15,
1999. Each region has four stations and a separate map. There are 5,335
daily position solutions and 229 missing station-days. See the original
Cascadia reference below for historical context specific to that group.
These are station positions. The display does not diagnose the cause of any
change or estimate fault slip.

## Source and use

© 2025 The University of Nevada, Reno. Credit the Nevada Bureau of Mines and
Geology, University of Nevada, Reno, and its Nevada Geodetic Laboratory (NGL).
The [NGL disclaimer](https://geodesy.unr.edu/Disclaimer.php) links the
[NBMG data policy](https://nbmg.unr.edu/Copyright.html) and its
[CC BY 4.0 license](https://creativecommons.org/licenses/by/4.0/).
Data come without warranties. The archive adapts the position data by selecting
dates, subtracting per-station means, converting units and compressing rows.
Cite Blewitt, Hammond and Kreemer (2018),
[Harnessing the GPS data explosion for interdisciplinary science](https://doi.org/10.1029/2018EO104623).
[NGL asks for original station credits](https://geodesy.unr.edu/Acknowledgements.php)
alongside the processing citation. Links in the table point to the operator
entries from the station RINEX headers. These can list multiple organizations
over a station's lifetime. NGS is the NOAA National Geodetic Survey and USCG
is the U.S. Coast Guard.

Two of the additional stations also have specific data citations on the NGL pages.
Both are SCIGN USGS GPS Network observations published by UNAVCO, Hudnut,
King, Aspiotes, Borsa, Determan, Galetzka and Stark (2006).
See [CSN1, CSU Northridge](https://doi.org/10.7283/T5FX77Q4)
and [CLAR, Claremont](https://doi.org/10.7283/T53N21N0).

## Regional data

NGL sources were retrieved on December 21, 2026. The
[processing guide](https://geodesy.unr.edu/PlugNPlayPortal.php) describes
the North America plate frame (NA) relative to IGS20. The processing
removes the predicted horizontal plate rotation at each site. Vertical
solutions are unchanged. Each station page links the original daily
final NA [tenv3 format](https://geodesy.unr.edu/gps_timeseries/readmes/README_tenv3.txt).
For example, [BRU5](https://geodesy.unr.edu/NGLStationPages/stations/BRU5.sta)
links its [native positions](https://geodesy.unr.edu/gps_timeseries/IGS20/tenv3/NA/BRU5.NA.tenv3).
Substitute any station code in those URLs.

The A and B counts are dates observed at **all four stations in the region**
within August 1–7 and September 17–23, respectively. Each component uses
the same dates. The display keeps gaps outside those means as well. Compare
regions with care because their shared dates may differ. Each region's
three axis limits include all four stations and their formal daily sigmas.
The horizontal map key represents 5 mm, with a separate scale for verticals.

| Additional group | Station-days | A / B | Stations and operator credits in display order |
|---|---:|---:|---|
| `southcentral-alaska` | 385 | 7 / 7 | [KEN5](https://geodesy.unr.edu/NGLStationPages/attributions/KEN5.atr) USCG · [TSEA](https://geodesy.unr.edu/NGLStationPages/attributions/TSEA.atr) The Surveyors Exchange, Alaska · [CHI5](https://geodesy.unr.edu/NGLStationPages/attributions/CHI5.atr) USCG · [POT5](https://geodesy.unr.edu/NGLStationPages/attributions/POT5.atr) USCG |
| `oregon` | 418 | 6 / 7 | [NEWP](https://geodesy.unr.edu/NGLStationPages/attributions/NEWP.atr) RPI / Oregon State University · [CORV](https://geodesy.unr.edu/NGLStationPages/attributions/CORV.atr) Oregon State University / RPI · [GWN5](https://geodesy.unr.edu/NGLStationPages/attributions/GWN5.atr) USCG · [REDM](https://geodesy.unr.edu/NGLStationPages/attributions/REDM.atr) Central Washington University |
| `sf-bay` | 424 | 7 / 7 | [FARB](https://geodesy.unr.edu/NGLStationPages/attributions/FARB.atr) UC Berkeley / SOPAC · [BRIB](https://geodesy.unr.edu/NGLStationPages/attributions/BRIB.atr) UC Berkeley / SOPAC · [PPT5](https://geodesy.unr.edu/NGLStationPages/attributions/PPT5.atr) USCG · [LUTZ](https://geodesy.unr.edu/NGLStationPages/attributions/LUTZ.atr) UC Berkeley |
| `los-angeles` | 418 | 7 / 7 | [CSN1](https://geodesy.unr.edu/NGLStationPages/attributions/CSN1.atr) USGS / SCIGN / SOPAC / JPL · [JPLM](https://geodesy.unr.edu/NGLStationPages/attributions/JPLM.atr) JPL / SIO IGPP · [CLAR](https://geodesy.unr.edu/NGLStationPages/attributions/CLAR.atr) USGS / SCIGN / Geodata Diffusion · [PVEP](https://geodesy.unr.edu/NGLStationPages/attributions/PVEP.atr) USGS / SCIGN |
| `texas-gulf` | 403 | 7 / 7 | [TXAU](https://geodesy.unr.edu/NGLStationPages/attributions/TXAU.atr) Texas DOT · [TXHU](https://geodesy.unr.edu/NGLStationPages/attributions/TXHU.atr) Texas DOT · [ARP7](https://geodesy.unr.edu/NGLStationPages/attributions/ARP7.atr) USCG · [GAL7](https://geodesy.unr.edu/NGLStationPages/attributions/GAL7.atr) USCG / NGS |
| `northern-gulf` | 422 | 7 / 7 | [PATT](https://geodesy.unr.edu/NGLStationPages/attributions/PATT.atr) NOAA FSL / ESRL · [ENG5](https://geodesy.unr.edu/NGLStationPages/attributions/ENG5.atr) USCG · [VIC5](https://geodesy.unr.edu/NGLStationPages/attributions/VIC5.atr) USCG · [NDBC](https://geodesy.unr.edu/NGLStationPages/attributions/NDBC.atr) NOAA NDBC / FSL / ESRL |
| `superior` | 409 | 5 / 7 | [STP5](https://geodesy.unr.edu/NGLStationPages/attributions/STP5.atr) USCG · [WIS5](https://geodesy.unr.edu/NGLStationPages/attributions/WIS5.atr) USCG · [KEW5](https://geodesy.unr.edu/NGLStationPages/attributions/KEW5.atr) USCG · [STB5](https://geodesy.unr.edu/NGLStationPages/attributions/STB5.atr) USCG |
| `michigan-huron` | 405 | 3 / 7 | [MIL1](https://geodesy.unr.edu/NGLStationPages/attributions/MIL1.atr) NGS / USCG · [CHB5](https://geodesy.unr.edu/NGLStationPages/attributions/CHB5.atr) USCG · [SAG5](https://geodesy.unr.edu/NGLStationPages/attributions/SAG5.atr) USCG · [DET5](https://geodesy.unr.edu/NGLStationPages/attributions/DET5.atr) USCG |
| `carolinas` | 410 | 5 / 7 | [SAV5](https://geodesy.unr.edu/NGLStationPages/attributions/SAV5.atr) USCG · [CHA1](https://geodesy.unr.edu/NGLStationPages/attributions/CHA1.atr) NGS / USCG · [COLA](https://geodesy.unr.edu/NGLStationPages/attributions/COLA.atr) South Carolina Geodetic Survey · [FMC1](https://geodesy.unr.edu/NGLStationPages/attributions/FMC1.atr) NGS / USCG |
| `chesapeake` | 418 | 6 / 7 | [GAIT](https://geodesy.unr.edu/NGLStationPages/attributions/GAIT.atr) NOAA NGS · [USNA](https://geodesy.unr.edu/NGLStationPages/attributions/USNA.atr) NOAA NGS / GL / JPL · [HNPT](https://geodesy.unr.edu/NGLStationPages/attributions/HNPT.atr) NOAA NGS / GL · [DNRC](https://geodesy.unr.edu/NGLStationPages/attributions/DNRC.atr) Delaware DNREC |
| `new-york-bight` | 412 | 7 / 7 | [RED5](https://geodesy.unr.edu/NGLStationPages/attributions/RED5.atr) USCG · [SHK5](https://geodesy.unr.edu/NGLStationPages/attributions/SHK5.atr) USCG · [NJI2](https://geodesy.unr.edu/NGLStationPages/attributions/NJI2.atr) New Jersey Institute of Technology / SmartNet North America · [MOR5](https://geodesy.unr.edu/NGLStationPages/attributions/MOR5.atr) USCG |
| `new-england` | 400 | 6 / 5 | [WES2](https://geodesy.unr.edu/NGLStationPages/attributions/WES2.atr) NOAA NGS / MIT Haystack / GL · [BRU5](https://geodesy.unr.edu/NGLStationPages/attributions/BRU5.atr) USCG · [BARH](https://geodesy.unr.edu/NGLStationPages/attributions/BARH.atr) NOAA NGS · [ORO1](https://geodesy.unr.edu/NGLStationPages/attributions/ORO1.atr) University of Maine |

Station positions come from the first observed daily solution within the
window, rounded to five decimal degrees. The local tangent plane, grid
and map bounds follow that region. Labels abbreviate nearby places or
the [NGS station directory](https://geodesy.noaa.gov/CORS/sort_sites.shtml)
names. St Paul 5 (STP5) is a Wisconsin site. The installation's latitude
and longitude determine its plotted position. The [NGL steps file](https://geodesy.unr.edu/NGLStationPages/steps.txt)
had no entry within this 107-day window for the selected sites. A station
may still have unlisted changes or other influences.

## Rebuild the additional regions

Use Python 3 with PyShp and Shapely. The checked build used PyShp 3.2.0
and Shapely 2.2.0. The original exporter below and the regional generator
use the same arithmetic and CSV layout.

```sh
python3 tools/make_cascadia_gps_regions.py --download target/gps-native target/gps-regions
```

Omit `--download` to use cached files. Compare `target/gps-regions` with
the matching files in this directory. The generator writes `regions.in`
with map bounds and station coordinates. The `regions.csv` manifest gives
the station ID, label, map location, counts, station DOI when provided
and SHA-256 of the original tenv3 rows inside the date window, excluding
the header, with LF line endings and a final newline. Reprocessing may
change the downloads. Each `.daily.z` is zlib-compressed CSV and each
`.coast.z` is a zlib-compressed sequence of closed rings, one per line,
in longitude and latitude ten-thousandths of a degree.

Map data from Natural Earth are [public domain](https://www.naturalearthdata.com/about/terms-of-use/).
The generator clips and simplifies [1:10m land v5.1.1](https://naturalearth.s3.amazonaws.com/10m_physical/ne_10m_land.zip)
and subtracts [1:10m lakes v5.0.0](https://naturalearth.s3.amazonaws.com/10m_physical/ne_10m_lakes.zip).
The land archive digest is below. The lakes archive SHA-256 is
`0803a06f9c3cb4671d89b68c48b142aad9366ba40f665245e12a913fbc61722a`.
These outlines provide geographic context and have no historical water-level
or navigation significance.

## Cascadia reference

Four [Nevada Geodetic Laboratory](https://geodesy.unr.edu/) daily final
`tenv3` position solutions in the IGS20-derived North America frame,
July 1 through October 15, 1999. Cite Blewitt, Hammond, and Kreemer (2018),
[Harnessing the GPS data explosion for interdisciplinary science](https://doi.org/10.1029/2018EO104623).
Original station observations are credited in the RINEX metadata:
Geological Survey of Canada PGC-WCDA
([NANO](https://geodesy.unr.edu/NGLStationPages/attributions/NANO.atr) and
[ALBH](https://geodesy.unr.edu/NGLStationPages/attributions/ALBH.atr)),
[University of Washington (SEDR)](https://geodesy.unr.edu/NGLStationPages/attributions/SEDR.atr),
and [University of Washington/UNAVCO (NEAH)](https://geodesy.unr.edu/NGLStationPages/attributions/NEAH.atr).
The historical context is [Dragert et al. (2001)](https://doi.org/10.1126/science.1060152).
This display neither refits the paper's model nor attributes particular station
shifts entirely to slip. The [NGL steps list](https://geodesy.unr.edu/NGLStationPages/steps.txt)
had no 1999 entries for these four stations in the checked capture, which is
not evidence that all discontinuities or other influences are absent.

Add each source integral position base to its fractional east, north or
up component, then subtract that station's reference mean and convert to
millimeters. The early reference uses the three dates present at all four
sites in August 1–7 (August 1, 6, and 7); September 17–23 contributes all
seven dates to the comparison. `A` and `B` mark the actual included dates.
The map's mean arrows show September minus August. They use an equal
display scale for east and north independent of the basemap's projection.
They do not show geographic travel or a slip field. The amber tick on a
trace denotes a missing daily solution. The vertical whisker is ± the
source formal daily standard deviation and does not include uncertainty in
the reference mean; it is not an uncertainty for the mean difference.
No detrending, smoothing, resampling, or seasonal correction was added.

### Rebuild the Cascadia reference

Download each source from
`https://geodesy.unr.edu/gps_timeseries/IGS20/tenv3/NA/<site>.NA.tenv3`
to a single directory. Reprocessing can change a later provider download.

| Site | Rows | SHA-256 of native download |
|---|---:|---|
| NANO | 104 | `7d8c63841bcec27d54d2f41509070ceb288b901fefee7213032453d44dd6c65d` |
| ALBH | 100 | `a08a4660a498ee8574c97bfc7217f8119b253415c77c5fededf2eaf9301feaac` |
| SEDR | 105 | `78080a4e89d5d4fe48c8f3bc3f535c4841cbdb5cb7ceb7ec67949d845edc41c1` |
| NEAH | 102 | `12bc9930a1e14912954483d7738a141f20b538e96f2686792f879fad1232ce49` |

```sh
python tools/make_cascadia_gps_fixture.py RAW_DIR src/providers/fixtures/cascadia_gps/daily.csv
python tools/make_cascadia_gps_coast.py ne_10m_land.zip src/providers/fixtures/cascadia_gps/cascadia-coasts.txt
```

Coastline: [Natural Earth 1:10m land, v5.1.1](https://www.naturalearthdata.com/downloads/10m-physical-vectors/10m-land/),
public domain. Coast exporter uses PyShp and Shapely and a pinned zip,
SHA-256 `e547d749445eaa0964aba76738090ec88f5e63c4585122170f98c67a7ea922dc`.
Clipped/simplified coast is illustrative, not for navigation.
