# Cascadia GPS Replay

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

## Reproduce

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
