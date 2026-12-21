# Battery Clock · EIA-930

Source data from the U.S. Energy Information Administration,
[Hourly Electric Grid Monitor](https://www.eia.gov/electricity/930-content/about.html),
[July–December 2025 balance archive](https://www.eia.gov/electricity/gridmonitor/sixMonthFiles/EIA930_BALANCE_2025_Jul_Dec.csv).
EIA permits [public-domain reuse](https://www.eia.gov/about/copyrights_reuse.php).
The downloaded CSV has SHA-256 `1146158b972439db7c7f4cc7d0491e07644ddbf244d03b8ecb44cb2c833d10f1`.

The archive covers two Monday–Sunday weeks, July 14–20 and December 15–21,
2025. The twelve balancing authorities below each reported all three series
for all 336 hours and at least one nonzero battery value. The weeks illustrate
specific dates and may differ from seasonal averages. The default is ERCOT.

| EIA code | Balancing authority | July / December clock | Reported battery range, MW |
| --- | --- | --- | ---: |
| ERCO | Electric Reliability Council of Texas | CDT / CST | −3,956 to +4,727 |
| IID | Imperial Irrigation District | PDT / PST | −173 to +165 |
| LDWP | Los Angeles Department of Water and Power | PDT / PST | 0 to +7 |
| IPCO | Idaho Power | PDT / PST | −338 to +403 |
| AZPS | Arizona Public Service | MST / MST | 0 to +1,810 |
| SRP | Salt River Project | MST / MST | −454 to +441 |
| TEPC | Tucson Electric Power | MST / MST | −222 to +222 |
| PNM | Public Service Company of New Mexico | MST / MST | −673 to +526 |
| MISO | Midcontinent Independent System Operator | EST / EST | −344 to +392 |
| SOCO | Southern Company | CDT / CST | −65 to +66 |
| CPLE | Duke Energy Progress East | EDT / EST | −101 to +98 |
| ISNE | ISO New England | EDT / EST | 0 to +185 |

Each reading is average MW over the hour ending (HE) in the authority's
reporting time. HE 24 ends at the following midnight. The generator checks
both date fields against EIA's chosen reporting clock. In particular, Idaho
Power reports in Pacific time, PNM in Arizona time, and MISO in fixed EST.
Neither selected week crosses a daylight saving transition.

Battery means EIA's separate battery storage category. Negative battery
output means net draw. A positive-only series does not establish an absence
of charging. Solar is the category without integrated battery storage. Demand
is the reported system load. The extract excludes forecasts, imputed values,
adjusted fields and hybrid generation. The rim gives context for the hour.
The display does not infer what charged the batteries or how much energy
remained. EIA's CAISO battery cells are blank throughout both weeks, so
the California options are IID and LDWP.

Scales are specific to each authority and measure and stay fixed across
the two weeks. Signed measures use the middle ring for zero. The readout
preserves signed integers, including an unusual −6,059 MW solar entry at
SOCO on December 15, HE 12 CST. Treat it as a source anomaly. A zero means
a reported zero. NR means no report. At HE 15 CST December 15, ERCOT
reports −3,956 MW battery, 19,770 MW solar and 52,195 MW demand.

Regenerate from the downloaded EIA archive with Python 3.9+ and IANA time zones.

```sh
python tools/make_battery_clock_fixture.py EIA930_BALANCE_2025_Jul_Dec.csv src/providers/fixtures/battery_clock/reported.csv
```
