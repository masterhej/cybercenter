# Gamma Lab · BfS ODL and Hong Kong Observatory

## Hong Kong

Select `hk` for [Hong Kong Observatory measurements](https://data.gov.hk/en-data/dataset/hk-hko-rss-hourly-ambient-gamma-radiation-level-in-hong-kong). The [hourly CSV](https://data.weather.gov.hk/weatherAPI/hko_data/regional-weather/latest_hourly_rmn.csv) reports provisional total ambient gamma dose rate in μSv/h. The viewer subtracts eight hours from Hong Kong time to display UTC. Use W/S for the station. The network has its own cache key.

The offline `hko.csv` is the full 23 December 2026 15:00 HKT report with line endings normalized. Its twelve station names provide the checked roster. The reader rejects duplicate stations, mixed hours, unknown units and missing or nonfinite readings. The German component breakdown is unavailable for HKO.

Source and copyright owner for the Hong Kong observations is the Government of the Hong Kong Special Administrative Region. Data provided by the Hong Kong Observatory under [DATA.GOV.HK terms](https://data.gov.hk/en/terms-and-conditions). Changes include ordering, time conversion, rendering and network summary statistics.

## Germany

Select **Germany**, any of its 16 federal states, or one of 1,561 individual
stations. Search by name, international ID or nine-digit BfS code. For
example, `Zugspitze`, `DEZ2978` and `091801172` all identify the same
station. A saved site stays linked to its international ID. If it has no
tested hourly reading, the viewer shows that gap.

In the country and state views, W/S steps through reporting stations
alphabetically within each state. A/D switches between the crystal
simulation, film simulation and dose-rate comparison. The simulations
illustrate relative intensity.
[BfS uses Geiger-Müller counting tubes](https://odlinfo.bfs.de/ODL/EN/topics/how-measurements-work/calculation/calculation.html).

## Reading the display

The main number is the station's latest tested **one-hour ambient gamma
dose rate in microsieverts per hour** (µSv/h). Times mark the end of
the measurement period in UTC. The mean and maximum use each reporting
station's latest reading. Stations can report different hours. Coverage,
local conditions and site density vary, so the mean is a description of
the reporting instruments only. The display provides no alarm thresholds
or individual exposure estimates.

The [BfS interface specification](https://odlinfo.bfs.de/ODL/EN/service/data-interface/data-interface_node.html)
defines the values. Stations must be operating (`site_status=1`) with
tested (`validated=1`) one-hour `Gamma-ODL-Brutto` readings. The reader
checks units and interval length, skips malformed rows and deduplicates
international station IDs. It retains the source total, cosmic portion
and terrestrial portion independently. Missing fields show as dashes.
Components can differ from the total by rounding. For instance, the
recorded Zugspitze station DEZ2978 reports 0.136 µSv/h, with components
of 0.093 and 0.042. Its reported station elevation is 2,656 m.

## Recorded selection and rebuild

The [source record](source.txt) gives the exact WFS request, response
timestamp and checksums. On December 21, 2026 it returned 1,676 stations.
The archive retains 1,561 tested readings ending between December 20 at
22:00 UTC and December 21 at 09:00 UTC. The generator selects operating
stations and checks WGS84 coordinate bounds. The first two digits of
the BfS station code (`kenn`) group stations by state. Each station
retains its published coordinates. For a whole group the picker gives
the median latitude and longitude of its reporting sites.

Run from the repository root with Python 3.9+ and the standard library.

```sh
python3 tools/make_gamma_lab_fixture.py --download target/gamma/raw.json src/providers/fixtures/gamma_lab
```

A fresh download retrieves current values, so use the same raw response
for an exact replay. Omit `--download` to rebuild offline. `places.in`
holds state and station search terms. `stations.z` contains a compressed
JSON subset of the original station properties. Live and recorded data
share the same parser. The archive loads once on demand.

## Attribution

Bundesamt für Strahlenschutz (BfS), [ODL brutto 1 h (OpenData)](https://www.imis.bfs.de/catalog-public/srv/eng/csw?service=CSW&request=GetRecordById&version=2.0.2&id=0790a4e9-7d76-4c37-9843-6be28f80b916&elementSetName=full),
[ODL-Info WFS](https://www.imis.bfs.de/ogc/opendata/ows?service=WFS&version=1.1.0&request=GetFeature&typeName=opendata:odlinfo_odl_1h_latest&outputFormat=application/json),
[Datenlizenz Deutschland – Namensnennung – Version 2.0 (dl-de/by-2-0)](https://www.govdata.de/dl-de/by-2-0).
The station list is filtered, compressed and grouped by state. The search
directory, regional summaries and illustrations are additions by Cybercenter.
