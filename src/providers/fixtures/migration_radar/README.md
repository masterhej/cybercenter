# Night Migration Radar

Aloft [`ecog-04003` archive (CC0)](https://aloftdata.eu/faq/), processed
vertical profiles of biological scattering used in Nilsson, Dokter, et al.
(2019), [Revealing patterns of nocturnal migration using the European weather
radar network](https://doi.org/10.1111/ecog.04003), and the [original data
deposit](https://doi.org/10.5281/zenodo.1172801). We acknowledge EUMETNET/OPERA
for European weather radar data provided through its research collaboration
with ENRAM. The station coordinates here are from the historical CSV rows.

| Station | Archive code | Latitude | Longitude | Antenna MSL |
| --- | --- | ---: | ---: | ---: |
| Eisberg | deeis | 49.54066 | 12.40278 | 798 m |
| Bordeaux | frbor | 44.83139 | -0.69167 | 50 m |
| Den Helder | nldhl | 52.95334 | 4.78997 | 51 m |
| Wideumont | bewid | 49.91430 | 5.50560 | 590 m |

Two archived windows start at 18:00 UTC on October 2 and 4 and end just before
06:00 UTC on October 3 and 5. These are fixed UTC windows, not a local
sunset filter. Each site is aligned to 48 fifteen-minute slots by choosing
the nearest actual scan within 450 seconds of the slot; ties choose the
earlier scan. The scan time is retained and shown, even when the four
sites observed at different times. No across-station or across-time
interpolation is applied to the sample values. Ten native 200 m layers span
800–2,800 m above mean sea level (CSV v1.0 per [Aloft VPTS field
definitions](https://aloftdata.eu/vpts-csv/)). The selected layer is shown as
its lower and upper bound. Angle is ground movement direction **toward**,
clockwise from north. Vectors are only shown for a positive density and an
available speed/direction with sufficient angular coverage (source
`gap=FALSE`); that flag applies to the velocity fit, not the density field.
Arrow lengths and ring sizes are visual scales, not distances or animal counts.
The density curtain uses a square-root color scale to keep weak detections
visible; the speed curtain uses a linear color scale.

The CSV `dens` field is the provider's estimate of animals/km³ given its
11 cm² radar cross-section assumption; it does not identify individual birds
or species. Weather, insects and other scatterers can contaminate the
estimates. A source zero is not proof of no animals. Missing slots stay blank
and are distinct from zero. In the selected Eisberg layer at 20:30:36 UTC,
the archive reports 0 on October 2 and 432.167755126953 estimated
animals/km³ on October 4. This is a layer comparison, **not** the paper's
nightly migration traffic rate.

The map uses [NOAA NCEI ETOPO 2022](https://www.ncei.noaa.gov/products/etopo-global-relief-model),
sampled at every 32nd 15-arcsecond grid point, with exaggerated relief. The
elevation grid is for context; it isn't used to derive the VPTS bin heights.
Files for reproduction:

- Download each station on UTC dates 20161002 to 20161005 from
  `https://aloftdata.s3-eu-west-1.amazonaws.com/ecog-04003/daily/SITE/2016/SITE_vpts_YYYYMMDD.csv`.
  Save as `SITE-DD.csv`.
- Request `https://coastwatch.pfeg.noaa.gov/erddap/griddap/ETOPO_2022_v1_15s.csv?z[(42):32:(55)][(-4):32:(16)]`.
- Run `python export.py INPUT_CSV_DIR etopo.csv OUTPUT_DIR`.
  The compressed profile fixture is indexed by night, station, slot; each
  little-endian u16 scan second is followed by 10 triplets (tenths of density,
  hundredths of m/s, tenths of degrees). 65535 is missing. Relief is signed
  integer metres, south to north then west to east.

Source SHA-256:

```text
e04f5e0ae85611926e2f204ac2646ed4aa0e299d6c005feed498d6585024b0ea  raw/bewid-02.csv
26ae932355d5ee1720214bab27048c8452f911457980ddeb5b3bed429fb4f609  raw/bewid-03.csv
8d5d680f1a6c47fd4b0ca4147eb844a4adeb7dc9307355dbd0a7b081cde26ceb  raw/bewid-04.csv
a35c45c4f69efe68104ba1f70173f9ab9de955cfb8a4175c42ce0887fae5e858  raw/bewid-05.csv
528857b9768cb30ef651257feda42f8695c07a3c389ba1f4380611cf9aab1030  raw/deeis-02.csv
6e708b659d1fadb3bf8e9447f9a14b9f3c616656ff0b8cd8c42d2b18227a2766  raw/deeis-03.csv
7704abc47429a2e8fc4a55b88974c13ed3d429c75f8a80ecbc889e95eb1f1935  raw/deeis-04.csv
721325c546a7a18285fa82a8284fb7da461547fc5901a8a105ed533fb80d5d89  raw/deeis-05.csv
bb724f82ecff5396e4171eb3623e94ad693a08c7ef5bd2565a22d8ad24c24c6a  raw/frbor-02.csv
d3fe9de2f87d753863e039d582415473fc200aee83241eaa113bb1391d9c207e  raw/frbor-03.csv
7e840b28a6896ebeccdba5c8e710c91484187358c2bbce941dcfba06e694ac3f  raw/frbor-04.csv
7194f157769da2372170443ebe15fed24b4bdb81e1dbfcf37aa0ebc575e86db7  raw/frbor-05.csv
9663a7ed2fb6b4207ad2d6ca42126faf4d3b5fb64f668448f38d71eecfe4e463  raw/nldhl-02.csv
19fe7c080220f0cd8b7c521c95d439562b9223a35feeb0fd7bbee11c1e889541  raw/nldhl-03.csv
143ff1ed42118a15f8bca1f17b6911b0cb89a395d0d62fa62ab8927b5367822b  raw/nldhl-04.csv
1fb1cc76adfe7fbb7eb870ef45ded885425b1f20b6b1009a0f3eb33c3b2d2d0d  raw/nldhl-05.csv
6e483dcc6ee6af76ef038c6263728990d695fb8d3620204a84d7a18359fc88d2  etopo.csv
```
