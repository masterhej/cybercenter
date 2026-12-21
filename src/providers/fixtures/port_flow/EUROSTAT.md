# Quarterly port container flows

Source: Eurostat, *Volume of containers transported to/from main ports – quarterly
data*, © European Union, accessed 21 December 2026.
[2019–20](https://ec.europa.eu/eurostat/databrowser/view/mar_go_qm_c2020/default/table?lang=en),
[2021–22](https://ec.europa.eu/eurostat/databrowser/view/mar_go_qm_c2022/default/table?lang=en),
[2023–24](https://ec.europa.eu/eurostat/databrowser/view/mar_go_qm_c2024/default/table?lang=en)
and [2025–26](https://ec.europa.eu/eurostat/databrowser/view/mar_go_qm_c2026/default/table?lang=en).

CYBERCENTER selects ports and quarters, derives loaded volumes, combines
predecessor ports, compares published totals and adapts names for display.
Eurostat bears no responsibility for these changes or the resulting analysis.
The [Eurostat reuse policy](https://ec.europa.eu/eurostat/help/copyright-notice)
permits reuse of these statistical data with acknowledgment. The reporting
countries are EU members, Norway (EFTA) and Türkiye (EU candidate).

## Reading the chart

The 158 named ports and port groups in 23 reporting countries have 28 complete
calendar quarters each, 2019 Q1 through 2025 Q4. Each quarter has positive
movement. The chart compares a quarter with the same quarter a year earlier.
No annual values were divided into quarters. The final source also contains
partial 2026 data, which are excluded.

Each value is an integer number of twenty-foot equivalent units (TEU).
A TEU measures container capacity. A single 40-foot container represents
two TEU. Eurostat's reporting port is a statistical area, sometimes a group
of facilities. Directions describe ship traffic, which can include domestic
movements and transit. Avoid interpreting the figures as customs trade,
unique cargo or a specific terminal's throughput. The monthly Koper selection
has a separate national source and calculation.

The [source API](https://ec.europa.eu/eurostat/api/dissemination/statistics/1.0/data/mar_go_qm_c2026?lang=en&par_mar=TOTAL&cargo=TOTAL)
supplies all maritime partners and all container categories together. For
each reporting port, use the published inward and outward values, separately
for all containers and empty containers. Subtract empty from all to obtain
loaded TEU in each direction. Displayed throughput sums those four lanes.
A missing required observation, negative residual, positive unassigned
direction or new source status code stops the rebuild. The selected source
tables contained no observation status codes. Individual zero lanes are valid.

The final CSV column is a local reconciliation flag. It is 1 for 1,175 of
4,424 quarters. For either all containers or empty containers, at least one
source port's published combined figure differs from inward plus outward.
In 991 flagged quarters each discrepancy is one TEU. The other 184 include
a larger difference. These can occur because
[Eurostat applies double-counting adjustments to transport totals](https://ec.europa.eu/eurostat/cache/metadata/en/mar_esms.htm)
while publishing movements by direction separately. The archive preserves
the directional values. For instance, Antwerp-Bruges in 2025 Q1 reported
1,523,005 inward and 1,641,998 outward TEU, giving 3,165,003 movements.
The separate published total was 3,146,023 TEU.

## Changes in coverage

[Eurostat's country notes](https://ec.europa.eu/eurostat/cache/metadata/en/mar_esms.htm)
document two changes to statistical ports from 2022 Q1. For 2019–2021,
sum the two complete predecessor records lane by lane. Check each original
record separately for discrepancies so that opposing differences survive.

| Selection | 2019–2021 | 2022–2025 | Map reference |
| --- | --- | --- | --- |
| Antwerp-Bruges | Antwerp (BEANR) + Zeebrugge (BEZEE) | BE003 | Antwerp |
| HAROPA | Le Havre (FRLEH) + Rouen (FRURO) | FR001 | Le Havre |

Amsterdam includes IJmuiden and Velsen. Zeeland combines Vlissingen and
Terneuzen. Dutch empty outbound totals include estimates. Malta excludes
domestic freight. Sweden's freight data included inland waterway transport
until 2023. Piraeus changed its reporting of units over 40 feet in 2021.
Those definitions and the inclusion of domestic or transit traffic can
produce differences from operator reports. See also Eurostat's
[reference manual](https://ec.europa.eu/eurostat/documents/d/transport/reference-manual-maritime-july-2026).

## Map credits

The generator records a source identifier next to each rounded latitude and
longitude. These pins are approximate points for a world map.

* 142 references use the US National Geospatial-Intelligence Agency
  [World Port Index, Pub. 150](https://msi.nga.mil/Publications/WPI),
  [28 October 2026 archive](https://data.spatialworkflow.io/nga-world-port-index-2026-10-28.zip),
  matching the edition in [the monthly notes](README.md). The number after
  WPI identifies the row. Representative points include Kotka for
  HaminaKotka, Vlissingen for Zeeland, Nantes for Nantes Saint-Nazaire,
  Porsgrunn for its group and [Port Est for Réunion](https://reunion.port.fr/wp-content/uploads/2024/10/1-GPMDLR_PS2428_vMRAE.pdf#page=9).
* 16 references use [GeoNames](https://www.geonames.org/export/) under
  [CC BY 4.0](https://creativecommons.org/licenses/by/4.0/). Source rows were
  selected by name and location from the [country downloads](https://download.geonames.org/export/dump/)
  for Germany, the Netherlands, Norway, Portugal and Spain, accessed
  21 December 2026. The number after GeoNames identifies the feature.
  Moerdijk, Svelgen, Norddeich, Langeoog and Juist use their localities.
  [Esens uses Bensersiel](https://www.esens.de/seite/690678/unsere-stadt),
  Wittmund uses Harlesiel and Wangerooge uses Westanleger. Other GeoNames
  points mark ports or harbors.

## Rebuild and audit

Run from the repository root with Python 3.10 or later and curl.

```sh
python3 tools/make_eurostat_ports.py target/eurostat-ports src/providers/fixtures/port_flow
```

The tool caches four JSON-stat downloads named by the final year of each
table. A populated cache also works offline. The order of the Rust array in
`eu-places.in` matches the zlib-compressed CSV in `eu-quarters.z`.
Rows are keyed by stable port ID and quarter. Revisions by the publisher
may change the hashes below. The first four hashes refer to the original
downloads. Compare the final hash to distinguish revisions to selected
observations from changes to unrelated rows or metadata.

```text
0e321bb806b6813d555b1a6698ca1398164e851281ff9e29b08ccb280d7a27bb  2020.json
5776ce30e914f7a22fa8e413eda1a0f4f04dd023a233016a8b08cc6c63d611a3  2022.json
495d71080c2ea9774a955b42a21219f514d99a9cf5add08301aadb5bbdb53bae  2024.json
34cd2b0a9f656c89794f87e988814348056e84389cb730e46c58a22ce2cee2cd  2026.json
5046c2ac6feb1fbf12dcc3b43ce763c8bbd9d4afd6606e4681d425f92cf433d2  uncompressed CSV
```
