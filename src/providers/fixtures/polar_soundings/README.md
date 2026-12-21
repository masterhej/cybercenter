# Ozone soundings

## South Pole

South Pole Observatory balloon profiles from the [NOAA GML South Pole
ozonesonde archive](https://gml.noaa.gov/data/dataset.php?item=spo-ozsondes),
published under CC0 by NOAA. Scientific context and attribution:
[B. J. Johnson et al., 2023](https://doi.org/10.5194/acp-23-3133-2023).
The original directory label misspells Antarctica.

Nine selected 2019/2020 pairs span late August through mid-November.
Pairs align similar dates of the seasonal cycle in different years.
The bottom panel labels each pair with its **2019** date. The receipt
gives both dates. `launches.csv` preserves
both exact UTC launch times and IDs. Each point represents an individual launch.

Profiles use the provider's 0.10 km altitude averages from 4.0 to 34.0 km.
Ozone and temperature are ascent-only. Ozone is partial pressure in
millipascals. Relative uncertainty is the provider's reported percent. 2020-10-09 at 16.0 km reports 0.11 mPa
with 94.716% relative uncertainty; 2019-10-10 reports 5.75 mPa at
that height with 3.851%. The paired 12–20 km partial columns
(51.2/7.6 DU) are independent values from the provider's layer table. Measurements above balloon burst or flagged as missing remain
blank. Column widths encode the measured values. The 3D surface groups adjacent
valid bins. Traces and receipts retain native 100 m bins.

### Satellite context

The third view compares the [NASA Ozone Watch 2019](https://ozonewatch.gsfc.nasa.gov/meteorology/ozone_2019_MERRA2_SH.html)
and [2020](https://ozonewatch.gsfc.nasa.gov/meteorology/ozone_2020_MERRA2_SH.html)
daily Antarctic ozone-hole areas in millions of square kilometers.
Each value uses the UTC date of its own launch. The two launches within a
pair can fall on different days. A balloon profile measures one atmospheric
column. The area describes the whole region and comes from a separate
satellite product. No season-wide change is inferred from the nine pairs.

Download the [2019 area table](https://ozonewatch.gsfc.nasa.gov/meteorology/figures/ozone/to3areas_2019_toms+omi+omps.txt)
and [2020 area table](https://ozonewatch.gsfc.nasa.gov/meteorology/figures/ozone/to3areas_2020_toms+omi+omps.txt)
into `INPUT_DIR` under their original filenames. After generating `launches.csv`
with the steps below, run `python3 export_areas.py INPUT_DIR OUTPUT_DIR`.
This uses the Data column, checks for missing measurements, and matches
ISO dates because the 2020 file skips February 29. SHA-256 of `areas.csv`
is `245ec367b5f03e88dae3c0f9d0cd64a1d113113bf7bdf483fe048c7a545ed871`.

### Reproduction

- Download the exact flight filenames in `flights.txt` from the
  [official 100 m directory](https://gml.noaa.gov/aftp/data/ozwv/Ozonesonde/South%20Pole%2C%20Antartica/100%20Meter%20Average%20Files/).
- Save [NOAA's layer summary](https://gml.noaa.gov/aftp/data/ozwv/Ozonesonde/South%20Pole%2C%20Antartica/spo5_2026_12_08.csv)
  as `history.csv`.
- Run `python export.py INPUT_DIR OUTPUT_DIR`. Profiles are zlib,
  little-endian signed i16 triplets (hundredths of mPa, tenths of °C,
  tenths of a percentage point, with -32768 missing). Columns are i16
  in tenths of DU. Source SHA-256:

```text
59e3ea64a9605c783fd77f2d9adfad9a90aaf285a8974723936832e372160690  raw/sp1013_2020_08_28_08.l100
b6c5d16124c6b9defff4e5601033503bc3b4ef56c3d2e72ab7fbb12ea44a3a99  raw/sp1015_2020_09_04_21.l100
4f153ccadb8c98cfcaaf902f5c40a8a96ce2f0246f527ce566fc2f81d9be35af  raw/sp1018_2020_09_15_21.l100
2d51cb00b7063f08a9d71c3b24862598153e7881387482fcd0073b616f672252  raw/sp1021_2020_09_24_21.l100
a3f3220a087b637207041010528a426b94a5f60d4f669ee1f38558904e4314b8  raw/sp1024_2020_10_01_21.l100
2955ce218266a2542cc0bc7298b9cc8954767672c6694eaaf941b8c1c19be662  raw/sp1028_2020_10_09_21.l100
e6fbd92fa730a9cc271a27f2d8782dd3cf3cb911b2936b274140dfd2ae430cbd  raw/sp1031_2020_10_18_21.l100
27cd2b3983b0b1d5187a742647f18e3ceca373d6ae6d092611e93a1efa1ad466  raw/sp1035_2020_10_30_22.l100
059e893a0fde1f76d7106f2f4fa8962352cfc83776793f79a69beb2c4f092858  raw/sp1037_2020_11_12_21.l100
abe9557a1bfeb946b90000b65373646058425bd4314f8d6d9a6dff58871e06b1  raw/sp965_2019_08_27_21.l100
8e4b4bee4f45df5528dec74ccfd2a8cae33475ab4eb61354524ef25d02693f41  raw/sp967_2019_09_05_21.l100
64c242da985e72f2758308a5690be64cd69ff7feaeb7a4865a8c9b1094d39892  raw/sp970_2019_09_15_21.l100
3923eb7cd3d9f792339a985c5b43940b9f7724be001fb46f866e917041751ba9  raw/sp973_2019_09_24_21.l100
8e60380de78761a849d6585d78417ad8e55982ad50155af776fb94501a8584a8  raw/sp975_2019_09_30_21.l100
595fb295077a6c22879241ad8daaca86f3c843c0952682ae367d9cbb9f3138b3  raw/sp978_2019_10_10_21.l100
e92c922267a4ed8041c08f811a3f2b3f043d8ef3a8aaceff2700924d20bf12d2  raw/sp980_2019_10_19_21.l100
4059c7029763967ac6cf028c12f6d208ffc125e67388029d36013f9b685d60bd  raw/sp982_2019_10_29_21.l100
d1b3dc81d7d72e0248b581de4e5919ade020fda0f28da8714950f3d901fb24b0  raw/sp984_2019_11_11_21.l100
09be383f2cbe18509a5c0e63cd9e000adfe85edf7dfea943d123c999d0d6e1ca  raw/history.csv
```

## Seven other stations

Credit NOAA Global Monitoring Laboratory (GML), Ozone and Water Vapor program, Bryan J. Johnson and the station teams. Each linked station page identifies the exact 100 m archive and grants [CC0 1.0](https://creativecommons.org/publicdomain/zero/1.0/). NOAA asks for scientific credit and encourages consultation with the data providers. The older flight headers also ask authors planning a scientific publication or presentation to seek the principal investigator’s permission early and request manuscript review. See the original files for the PI contact. This software displays selected observations independently. No agency review or endorsement is implied.

The seven additions use 126 flights in nine pairs per station, accessed 2026-12-21 UTC. The coordinates in the picker are from the launch headers. Data Finder can list a nearby observatory for the same station. Each pair compares launches on similar calendar dates in successive years. Pairs occupy equal slots regardless of elapsed time. The main graphic labels the earlier year’s dates. The compact summary chart uses the later year.

| GML station and archive license | Matched seasons | Valid 100 m ozone bins |
| --- | --- | ---: |
| [Summit, Greenland](https://gml.noaa.gov/data/dataset.php?item=sum-ozsondes) | March–June 2016 and 2017 | 5,397 |
| [Hilo, Hawaii](https://gml.noaa.gov/data/dataset.php?item=hih-ozsondes) | August–November 2019 and 2020 | 4,856 |
| [Boulder, Colorado](https://gml.noaa.gov/data/dataset.php?item=bld-ozsondes) | August–November 2019 and 2020 | 4,889 |
| [Pago Pago, Tutuila, American Samoa](https://gml.noaa.gov/data/dataset.php?item=smo-ozsondes) | August–November 2019 and 2020 | 4,997 |
| [Trinidad Head, California](https://gml.noaa.gov/data/dataset.php?item=thd-ozsondes) | July–September 2019 and 2020 | 4,747 |
| [Suva, Fiji](https://gml.noaa.gov/data/dataset.php?item=suv-ozsondes) | February–July 2017 and 2018 | 4,832 |
| [Huntsville, Alabama](https://gml.noaa.gov/data/dataset.php?item=hva-ozsondes) | March–June 2016 and 2017 | 5,013 |

Each of the seven sites uses the cumulative ozone column in field 10 of the GML file. Subtract the lower reading from the upper reading and multiply the difference in atmosphere-centimetres by 1,000 to obtain [Dobson units](https://www.gml.noaa.gov/grad/neubrew/Glossary.jsp). All 161 bins at 4–20 km have ozone readings in the selected files. The main layer spans 12–20 km. The third view instead compares the 4–12 km layer. No total-column residual or satellite area enters either calculation. For example, [Summit GR584](https://gml.noaa.gov/aftp/data/ozwv/Ozonesonde/Summit%2C%20Greenland/100%20Meter%20Average%20Files/gr584_2016_03_12_14.l100) yielded 197.7 DU and 63.8 DU in the upper and lower layers, respectively. The South Pole retains its GML layer summary and NASA regional area.

The profiles use the South Pole binary format and 4–34 km altitude range. The exporter leaves absent bins, 99.90 mPa ozone and 999.9 °C temperature blank. Uncertainties of 99999 or the repeated 99.999 placeholder are omitted, as are uncertainties without a valid ozone reading. High measured uncertainty above 100% remains visible when present. The ozone scale extends to 30 mPa at Summit and 20 mPa at other sites. The layer charts have labeled site-specific scales.

### Reproducing the regional archives

[regional_flights.csv](regional_flights.csv) lists all input filenames and SHA-256 checksums in pair order. [regional.csv](regional.csv) retains station code, flight ID, launch date, UTC time and both layer values. With Python 3.10 or newer, run the exporter from this directory.

```sh
python export_regional.py INPUT_DIR OUTPUT_DIR --download
```

Omit `--download` for a fully offline rebuild from existing files. The script verifies the input digest and flight identity before using the measurements.
