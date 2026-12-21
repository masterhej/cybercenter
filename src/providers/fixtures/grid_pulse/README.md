# Grid Pulse forecast archives

The 19 additional locations use public forecast records covering the
app's demo window from 2026-10-04 00:00 UTC through 2026-10-06 00:00 UTC
(exclusive). The original national Great Britain demo remains generated.
These archives were retrieved after the dates shown. The services may
revise forecasts throughout the day, so the records do not establish
what a reader would have seen 48 hours in advance.

## Great Britain

[National Energy System Operator (NESO)](https://carbonintensity.org.uk/)
publishes its Carbon Intensity API data under
[CC BY 4.0](https://creativecommons.org/licenses/by/4.0/).
See [API terms](https://github.com/carbon-intensity/terms) and
[endpoint documentation](https://api.carbonintensity.org.uk/).

The [October export](https://api.carbonintensity.org.uk/regional/intensity/2026-10-04T00:00Z/fw48h)
contains a preceding half-hour and 96 in-window periods. Cybercenter
preserves the 96 forecast intensity values in g CO2/kWh and all nine
fuel shares in each period for all 14 distribution regions plus England,
Scotland and Wales. The generator reshapes rows by region, strips
metadata and omits the GB aggregate. The original national widget uses
the separate intensity and generation endpoints. The region names and
distribution network search aliases follow the API's own fields.

For the regional product the API's `generationmix` is a modeled breakdown
of electricity **consumed** in the region. NESO models flows across
regional boundaries and includes network losses. Live polling uses the
single-region endpoint, for example
[London](https://api.carbonintensity.org.uk/regional/intensity/2026-10-04T00:00Z/fw48h/regionid/13).
Only the mix for the current half-hour is shown. Invalid or incomplete
sets are left blank. Small rounding discrepancies are preserved.
The four display groups are wind/solar/hydro, nuclear, gas/coal and
imports/other including biomass. REN+NUC is the sum of the first two.
The intensity forecast comes directly from NESO, independently of
these display groups. Zero is a valid forecast.

## Denmark

[Energinet, Energi Data Service](https://www.energidataservice.dk/)
publishes the [CO2EmisProg forecast](https://www.energidataservice.dk/tso-electricity/CO2EmisProg)
under [CC BY 4.0](https://creativecommons.org/licenses/by/4.0/).
See [terms of use](https://energidataservice.dk/terms-and-conditions),
[dataset metadata](https://api.energidataservice.dk/meta/dataset/CO2EmisProg)
and the [API guide](https://www.energidataservice.dk/guides/api-guides).

The [October export](https://api.energidataservice.dk/dataset/CO2EmisProg?start=2026-10-04&end=2026-10-06&timezone=utc&limit=1152)
has 576 five-minute periods per bidding zone, DK1 west and DK2 east
of the Great Belt. Cybercenter retains the UTC timestamp, area and
forecast in g CO2/kWh. Each displayed half-hour is the arithmetic
time mean of six consecutive values, rounded to the nearest integer.
No load weighting is applied. An incomplete half-hour remains blank.
The dashboard computes its two-hour windows from these displayed
half-hours.

Energinet uses production schedules, assigns emissions for cogenerated
heat using its 125% method, and excludes transmission and distribution
losses. The product has no fuel shares. Its methods differ from NESO's.
The available forecast duration varies by time of day. A chart can
therefore extend beyond the final available forecast. A single bounded
request retrieves both zones. The in-process cache shares requests
for five minutes or a longer server-specified retry delay.

## Rebuild

From the repository root, using Python 3 and the standard library, run

```sh
python tools/make_grid_pulse_fixture.py
python tools/make_grid_pulse_denmark.py
```

Each script also accepts `--raw <download.json>` and `--output <file>`.
Both check the original SHA-256 digest before writing. Investigate
source revisions before changing the pinned digests.

| Archive | Raw response SHA-256 |
|---|---|
| region.json.z | `7953937965892dc45d6b01bf4f19ced47d7d5133ab190e4a658da38585291b09` |
| denmark.json.z | `a19a2214ecb70f25f5a31724ba8fa479fb1b09bc00e6cf420ac170fd8ca63e27` |
