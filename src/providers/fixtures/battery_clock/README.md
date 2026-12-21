# Texas Battery Clock: EIA-930

U.S. Energy Information Administration, [Hourly Electric Grid Monitor](https://www.eia.gov/electricity/930-content/about.html),
[July–December 2025 balance archive](https://www.eia.gov/electricity/gridmonitor/sixMonthFiles/EIA930_BALANCE_2025_Jul_Dec.csv).
Original CSV SHA-256: `1146158b972439db7c7f4cc7d0491e07644ddbf244d03b8ecb44cb2c833d10f1`.
[EIA public-domain data reuse](https://www.eia.gov/about/copyrights_reuse.php).

Two illustrative Monday–Sunday weeks (July 14–20 and December 15–21), ERCOT/ERCO,
not claimed to be representative of the seasons. Each row is average MW over
the hour ending (HE) in ERCOT local time: CDT in July, CST in December.
HE 24 is the following midnight; the UTC label can therefore be on the next
day. The extract retains source integers and blank fields, not the imputed,
adjusted or forecast columns. All 336 selected source rows are present; zero
is an actual reported value, while NR means not reported.

Battery is EIA's reported standalone battery-storage category. Negative net
output means net draw, not energy remaining in the fleet. Solar is explicitly
the separate "without integrated battery storage" category, not rooftop or
total solar generation. The gold rim is timing context, not evidence that
specific solar generation charged particular batteries. The display does
not estimate stored energy, charge efficiency, or future dispatch.

At HE 15 CST December 15, EIA records -3,956 MW battery, 19,770 MW solar and
52,195 MW demand. At HE 21 CDT July 17 the battery category reports +4,727 MW.

```sh
python tools/make_battery_clock_fixture.py EIA930_BALANCE_2025_Jul_Dec.csv src/providers/fixtures/battery_clock/reported.csv
```
