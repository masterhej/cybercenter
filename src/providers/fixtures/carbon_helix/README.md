# NOAA GML Carbon Helix

NOAA Global Monitoring Laboratory, Lan et al. (2026), [Atmospheric Carbon
Dioxide Dry Air Mole Fractions](https://doi.org/10.15138/wkgj-f215),
version 2026-07-17. The [NOAA documentation and CC0
dedication](https://gml.noaa.gov/aftp/data/trace_gases/co2/flask/surface/README_co2_surface-flask_ccgg.html)
cover the surface flask archive.

The viewer uses NOAA's monthly CO2 dry-air mole fractions in parts per million.
Section 7.7 of the documentation describes the provider's method. NOAA fits
a smooth curve to retained flask sample results, samples it weekly and
averages the weekly values by month. Cybercenter reads the resulting monthly
product directly and leaves missing months blank. These are local station
records. They cannot be used as emissions measurements or as a global mean.

## Coverage

The 1976–2025 window includes 45 fixed stations with at least 120 supplied
months and at least one value in 2025. Across 27,000 possible station-months,
17,441 have values. The other 9,559 include periods before sampling began.
[The station index](stations.in) lists each site code, display name, region,
first and last months, number of reports, source aliases and coordinates.
The coordinates are the nominal site positions in the NOAA event headers.
Some sites have moved. Individual sample locations can differ.

The four reference traces always appear in the same order.

| Code | Station | NOAA monthly flask product | Kept / absent |
| --- | --- | --- | --- |
| BRW | Utqiagvik, Alaska (NOAA Barrow observatory) | [Dataset](https://gml.noaa.gov/data/dataset.php?item=brw-co2-flask-month) | 600 / 0 |
| MLO | Mauna Loa, Hawaii | [Dataset](https://gml.noaa.gov/data/dataset.php?item=mlo-co2-flask-month) | 594 / 6 |
| SMO | American Samoa | [Dataset](https://gml.noaa.gov/data/dataset.php?item=smo-co2-flask-month) | 598 / 2 |
| SPO | South Pole | [Dataset](https://gml.noaa.gov/data/dataset.php?item=spo-co2-flask-month) | 577 / 23 |

Choose another station to add a fifth trace. For example,
[Alert](https://gml.noaa.gov/data/dataset.php?item=alt-co2-flask-month) and
[Cape Grim](https://gml.noaa.gov/data/dataset.php?item=cgo-co2-flask-month)
show seasonal cycles on opposite sides of the equator.
`F` and the station labels change focus within the visible group. August
2024 is the opening month. Where that month is missing, Anmyeon-do and
Tae-ahn Peninsula open in December 2024 and Ketura opens in November 2024.
Users can still select August to see the missing value.

The annual comparison subtracts the arithmetic mean of the station's
12 supplied monthly averages. An incomplete calendar year has no annual
comparison. Year-over-year change uses the exact pair of monthly values
12 months apart. The helix and history strip always use unadjusted monthly
values. Angle encodes month and height encodes concentration within the
five-year window. Radii separate the traces. Line segments join adjacent
reports only. The history axis spans 320–440 ppm for the four references
and 320–460 ppm with a fifth trace, covering the full range up to 453.22 ppm.

## Rebuild

The [NOAA GML surface flask archive](https://gml.noaa.gov/aftp/data/trace_gases/co2/flask/surface/)
is updated in place. From this directory, use the 17 July 2026 edition with
Python 3 and its standard library.

```sh
curl -fsSL https://gml.noaa.gov/aftp/data/trace_gases/co2/flask/surface/co2_surface-flask_ccgg_text.zip -o co2_surface-flask_ccgg_text.zip
python3 export.py co2_surface-flask_ccgg_text.zip months.bin
```

The exporter verifies the ZIP against NOAA's published SHA-256, checks
the station metadata and CC0 notice, then writes both `stations.in` and
`months.bin`. Only the monthly text files supply concentrations. The
binary stores stations in index order, followed by months in calendar
order within each station. Each value is a little-endian unsigned
16-bit integer in hundredths of one ppm. Zero means absent.
The first 4,800 bytes match the original four-station fixture exactly.

```text
6d26f395cbc8d94be1c55b9f0cef195544e6ef420f653e6b098807000317ac9d  co2_surface-flask_ccgg_text.zip
21237d0af3e3bad175898763b9eff60a155605dc7c8e37a4d1a0da725f2a1ed1  months.bin
```
