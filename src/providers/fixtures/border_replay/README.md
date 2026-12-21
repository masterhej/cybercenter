# BTS Border Crossing/Entry archive

[Official BTS dataset keg4-3bc2](https://data.bts.gov/Research-and-Statistics/Border-Crossing-Entry-Data/keg4-3bc2), measured by CBP, downloaded 2026-12-20 UTC. Historical inbound counts, not unique vehicles/people, freight value, live waits, or outbound counts. Ports can cover multiple physical crossing points; exact port codes are retained. The nine displayed ports are a selection, not border-wide totals. April 2020 is shown against the same month in 2019 and 2025, not as a causal estimate.

The original snapshot has 5,126 unique rows with SHA-256 `5d3ce6f9920adde2532aab21b7b2e0082e101d384d42a285eb550421eccd10a0`. BTS periodically revises its public dataset, so a later download could legitimately differ. The recorded request was:

```sh
curl -fsSL --get 'https://data.bts.gov/resource/keg4-3bc2.csv' \
  --data-urlencode '$limit=50000' \
  --data-urlencode "\$where=date between '2019-01-01T00:00:00' and '2025-12-31T23:59:59' and port_code in ('3801','3802','0901','3004','2304','2402','2506','2604','2504')" \
  --data-urlencode '$order=port_code,date,measure' -o bts.csv
python tools/make_border_fixture.py bts.csv src/providers/fixtures/border_replay
```

The three measures are separate and are not summed. A missing record stays blank, unlike a reported zero. Each year is a fixed 12-month calendar view.

Three calendar-year sums were separately cross-checked against the [BTS 2025 annual release](https://www.bts.gov/newsroom/border-crossing-data-annual-release-2025): Laredo 2,945,388 inbound trucks; Otay Mesa 990,111 inbound trucks; and Buffalo Niagara Falls 205,882 pedestrian crossings. The release's personal-vehicle totals are vehicle crossings, not the personal-vehicle passenger measure shown here.
