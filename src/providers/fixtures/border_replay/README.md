# BTS Border Crossing/Entry archive

[US Bureau of Transportation Statistics dataset keg4-3bc2](https://data.bts.gov/Research-and-Statistics/Border-Crossing-Entry-Data/keg4-3bc2), measured by US Customs and Border Protection. The [dataset metadata](https://data.bts.gov/api/views/keg4-3bc2) identifies the license as Public Domain.

The extract covers all 115 port codes returned for trucks, personal vehicle passengers and pedestrians in 2019, 2020 and 2025. These are historical inbound crossing counts. One person or truck may cross repeatedly. A port may represent several facilities. The [BTS FAQ](https://www.bts.gov/browse-statistical-products-and-data/statistical-products/border-crossingentry-data-faq) explains aggregation and reporting limits. No outbound counts, values of freight, waiting times or causal effects are inferred.

The default nine-port view retains the same counts as the previous extract. Each port also appears once in 17 regional groups of four to nine. These groups help navigation and have no official significance. For code 3315 the state field is empty in the source and remains empty in the CSV. The grouping uses the [Chief Mountain crossing between Alberta and Montana](https://www.canada.ca/en/border-services-agency/news/2026/09/chief-mountain-port-of-entry-in-alberta-closes-for-the-season.html).

The world locator marks each regional group at the BTS latitude and longitude of its initially selected port, the first code in its group. For each of the 17 ports, all rows in the [BTS source export](https://data.bts.gov/Research-and-Statistics/Border-Crossing-Entry-Data/keg4-3bc2) agreed on one coordinate pair. These are port-level reference points. BTS may combine several crossing facilities under a single code. The original nine-gateway comparison spans both borders and has no pin.

## Reproduction

Downloaded 2026-12-21 UTC. The export contained 9,340 distinct port/measure/month rows. The generator checks its SHA-256 before reshaping it into one row per port, measure and year. BTS can revise past releases. Check any difference before updating the digest.

```sh
curl -fsSL --get 'https://data.bts.gov/resource/keg4-3bc2.csv' \
  --data-urlencode '$limit=50000' \
  --data-urlencode "\$where=date_extract_y(date) in (2019,2020,2025) and measure in ('Trucks','Personal Vehicle Passengers','Pedestrians')" \
  --data-urlencode '$order=port_code,date,measure' -o bts.csv
python3 tools/make_border_fixture.py bts.csv src/providers/fixtures/border_replay
```

The three measures remain separate. Missing records stay blank and result in unavailable annual sums. The comparison ratios require a positive 2019 baseline.

Three calendar-year sums were cross-checked against the [BTS 2025 annual release](https://www.bts.gov/newsroom/border-crossing-data-annual-release-2025). Laredo reported 2,945,388 inbound trucks, Otay Mesa 990,111 inbound trucks and Buffalo Niagara Falls 205,882 pedestrian crossings. The personal-vehicle totals in the release represent vehicles, while the view tracks their passengers.
