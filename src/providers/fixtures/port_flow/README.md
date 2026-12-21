# Port of Los Angeles container throughput

The [Port of Los Angeles](https://portoflosangeles.org/business/statistics/container-statistics)
publishes monthly loaded and empty container volumes in twenty-foot equivalent
units (TEU). This extract covers 84 consecutive calendar months. It excludes
fiscal-year and year-to-date rows.

[2019](https://portoflosangeles.org/business/statistics/container-statistics/historical-teu-statistics-2019) ·
[2020](https://portoflosangeles.org/business/statistics/container-statistics/historical-teu-statistics-2020) ·
[2021](https://portoflosangeles.org/business/statistics/container-statistics/historical-teu-statistics-2021) ·
[2022](https://portoflosangeles.org/business/statistics/container-statistics/historical-teu-statistics-2022) ·
[2023](https://portoflosangeles.org/business/statistics/container-statistics/historical-teu-statistics-2023) ·
[2024](https://portoflosangeles.org/business/statistics/container-statistics/historical-teu-statistics-2024) ·
[2025](https://portoflosangeles.org/business/statistics/container-statistics/historical-teu-statistics-2025)

`portla-transcribed.csv` records the four monthly lanes, import and export
subtotals and grand totals. `portla-totals.csv` keeps the separate annual rows.
The exporter validates all seven years and produces `portla-flow.csv`. The
viewer adds loaded imports, empty imports, loaded exports and empty exports
using integer hundredths of a TEU. Choose adjacent years with `+` or `-`. Both
views compare the same calendar month. `V` switches between volume and change.

## Discrepancies in the published tables

The five marked months remain in the archive. The columns below give each
published subtotal less its two lanes, and the published grand total less
both published subtotals, in TEU. November 2020 retains the printed string
`889.,748.15`. The exporter leaves that comparison undefined.

| Month | Imports | Exports | Grand total |
| --- | ---: | ---: | ---: |
| 2020-07 | 0 | +0.05 | 0 |
| 2020-11 | 0 | 0 | unavailable |
| 2022-11 | 0 | +100 | −100 |
| 2025-03 | 0 | +2 | −2 |
| 2025-10 | +3 | +4 | −7 |

The 2020 sum of monthly empty exports is 0.05 TEU below the printed annual
figure. The other annual lane sums agree. The viewer uses the four lanes
consistently, even when the grand total differs. These statistics describe
throughput. They cannot identify ships, cargo value or individual boxes.

From the repository root, regenerate the runtime data with

```sh
python3 tools/make_port_flow_fixture.py src/providers/fixtures/port_flow
```

SHA-256 of `portla-flow.csv` is
`57e968799a6e3257d41fe91753f8db7c5e1281257679c01c98c33b532b4b479d`.
