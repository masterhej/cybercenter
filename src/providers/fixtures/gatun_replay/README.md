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
