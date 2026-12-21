# NOAA GML Carbon Helix

NOAA Global Monitoring Laboratory, Lan et al. (2026), [Atmospheric Carbon
Dioxide Dry Air Mole Fractions](https://doi.org/10.15138/wkgj-f215),
version 2026-07-17. [Source documentation and CC0
dedication](https://gml.noaa.gov/aftp/data/trace_gases/co2/flask/surface/README_co2_surface-flask_ccgg.html).
These are the provider's surface flask monthly dry-air mole fractions (ppm),
not site-wide emissions, global means, or the separate continuous in-situ
products. Values may be revised by NOAA in later releases.

| Code | Station | NOAA monthly flask product | Kept / absent |
| --- | --- | --- | --- |
| BRW | Utqiagvik, Alaska (NOAA Barrow observatory) | [Dataset](https://gml.noaa.gov/data/dataset.php?item=brw-co2-flask-month) | 600 / 0 |
| MLO | Mauna Loa, Hawaii | [Dataset](https://gml.noaa.gov/data/dataset.php?item=mlo-co2-flask-month) | 594 / 6 |
| SMO | American Samoa | [Dataset](https://gml.noaa.gov/data/dataset.php?item=smo-co2-flask-month) | 598 / 2 |
| SPO | South Pole | [Dataset](https://gml.noaa.gov/data/dataset.php?item=spo-co2-flask-month) | 577 / 23 |

The fixture stores 1976–2025, station-major in the order above, then calendar
month order. Values are little-endian unsigned hundredths of 1 ppm; zero is
absent. No interpolation or silent extrapolation. Relative mode subtracts
each station's arithmetic mean of its 12 supplied monthly averages; when
any month is absent, that station's relative curve is blank that year.
The helix and archive strip always use unadjusted mole fractions. Angular
position encodes calendar month; height encodes concentration within the
displayed five-year range; different stations have different display radii
for separation only. Between-month lines are guides, not daily observations.

To reproduce: download the Text link for each station, save as brw.txt,
mlo.txt, smo.txt, and spo.txt, and run
`python export.py INPUT_DIRECTORY months.bin`.
The exact unmodified downloads used here have SHA-256:
```text
047f6b3c88b10fda5931929c8c518fa554ddbf7ccad687b4f95dca973a1a66ae  brw.txt
2d14347eaf7e9c68b5cf00a654dc010b8a50bbe2c96bea9749ee2a1c5b963fe8  mlo.txt
671f3248c8e90d16017ba485fe2bc6ca78b5df2fab091d5fe5efae3159eaa2a8  smo.txt
9a22b351fc1c4d96e8e3428da1fa8550bcf485814e18d438642278bf6d8f2cf0  spo.txt
```
