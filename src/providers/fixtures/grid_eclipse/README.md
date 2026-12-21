# Eclipse Grid Replay · EIA-930

Source data from the U.S. Energy Information Administration,
[Hourly Electric Grid Monitor](https://www.eia.gov/electricity/930-content/about.html),
[January–June 2024 balance archive](https://www.eia.gov/electricity/gridmonitor/sixMonthFiles/EIA930_BALANCE_2024_Jan_Jun.csv).
EIA permits [public-domain reuse](https://www.eia.gov/about/copyrights_reuse.php).
The downloaded CSV has SHA-256 `26768c495c3ba987e29d79df2e40d4e741f9dbcff086f53c12ff774465756a10`.

## Reading the replay

The six tabs compare average MW for April 8 and April 1, 2024 by balancing
authority and local hour ending (HE). HE 24 ends at the following local
midnight. April 1 is the previous Monday. Weather and operating conditions
may differ. The difference view subtracts April 1 from April 8 and cannot
isolate an eclipse effect.

The amber band marks every hour that overlaps the indicated time window.
The ERCOT and CAISO tabs retain their original regional windows and event
hours, based on [EIA's Texas analysis](https://www.eia.gov/TODAYinENERGY/detail.php?id=61824)
and the [California ISO post-analysis](https://www.caiso.com/documents/april-2024-eclipse-post-analysis-report.pdf).
The other four tabs use [NASA Science's April 8 local eclipse times](https://science.nasa.gov/eclipses/future-eclipses/eclipse-2024/where-when/)
for the named reference city. The event key selects the hour containing
that city's maximum eclipse. The band does not model obscuration across the
grid or predict the hour of minimum solar generation.

| Tab / EIA code | Reporting time | Band reference | Window | Event HE |
| --- | --- | --- | --- | ---: |
| ERCOT / ERCO | CDT, UTC−5 | Texas | 12:20–15:07 | 14 |
| CAISO / CISO | PDT, UTC−7 | California solar areas | 10:05–12:30 | 13 |
| Southwest Power Pool / SWPP | CDT, UTC−5 | Little Rock, Arkansas | 12:33–15:11 | 14 |
| Midcontinent ISO / MISO | EST, UTC−5 | Carbondale, Illinois | 12:42–15:18 | 15 |
| PJM Interconnection / PJM | EDT, UTC−4 | Cleveland, Ohio | 13:59–16:29 | 16 |
| ISO New England / ISNE | EDT, UTC−4 | Burlington, Vermont | 14:14–16:37 | 16 |

MISO reports in fixed EST throughout the year. Its April offset equals
Carbondale's CDT. The clock and values always refer to the balancing
authority. The reference city supplies timing alone. For example, PJM
reports 986 MW solar at HE 15 EDT and 5,074 MW at HE 16 EDT on April 8.
The Cleveland maximum at 15:15 EDT lies in the latter slot.

## Source fields

All 288 hourly timestamps and eight displayed fuel columns retain their
reported values, including signs, blanks and zeros. The extract excludes
adjusted, imputed and forecast columns. ERCOT petroleum is blank and CAISO
coal is zero. EIA's unknown fuel field is blank in every selected row
and appears separately. Other is a broad category and cannot serve as a
battery measurement. Negative net interchange means net imports, positive
means net exports. Totals describe aggregate operations.

ERCOT solar falls from 12,289 MW at HE 13 CDT to 3,397 MW at HE 14 CDT on
April 8. Reported gas rises from 20,191 to 26,446 MW across those hours.
CAISO at HE 13 PDT reports 9,276 MW solar versus 11,816 MW on April 1.

Regenerate from the downloaded EIA archive with Python 3.9+ and IANA time zones.

```sh
python tools/make_grid_eclipse_fixture.py EIA930_BALANCE_2024_Jan_Jun.csv src/providers/fixtures/grid_eclipse/reported.csv
```
