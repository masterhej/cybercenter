# Historical rupture replays

The original [Ridgecrest event](https://earthquake.usgs.gov/earthquakes/eventpage/ci38457511/finite-fault)
uses the unchanged `grid.csv`, `moment.csv` and `catalog.csv` files. See
[`sources.csv`](sources.csv) for the USGS model version (`us70004bn0`) and query.
The ComCat event identifier and the product identifier can differ.

## Data and interpretation

For each additional event, [`ruptures.csv`](ruptures.csv) records the input URLs
and SHA-256 hashes of the USGS detail feed, preferred USGS finite-fault product's
`complete_inversion.fsp` and `moment_rate.mr` files, and an independent ComCat
query. Credit USGS National Earthquake Information Center (NEIC) and the USGS
Hawaiian Volcano Observatory (HVO) for these records. Only USGS product data and
`us` or `hv` earthquake records are used for the additions. See
[USGS credits and reuse](https://www.usgs.gov/information-policies-and-instructions/copyrights-and-credits).
The original California catalog includes Southern California Seismic Network data.

* The [finite-fault model](https://earthquake.usgs.gov/data/finitefault/)
  is a seismic inversion. Its single plane is schematic and stretched to fit.
  Columns follow strike, rounded to compass directions at the ends. Rows run
  down dip. Each patch stores latitude, longitude, depth in km, final slip in m,
  rake in degrees, rupture onset and rise time in seconds. A patch lights up at
  modeled onset with its final slip or onset color. This display does not measure
  instantaneous displacement or surface offset.
* Time on the plane is relative to the inversion. The preferred ComCat origin,
  epicenter and magnitude describe the catalog event and can differ from model
  parameters. Dates are UTC. The orange moment curve is normalized to each
  model's own maximum. Samples retain the published interval, use integer
  differences of parts per million of peak rate, and omit surplus trailing
  zero padding after a ten-second boundary. Crowded 10 ms traces plot the local
  peak per group of samples. The cursor reads the underlying series.
* Each additional [ComCat](https://earthquake.usgs.gov/data/comcat/) window
  contains earthquakes of reported magnitude 2.5 or larger from one second
  after the origin through seven elapsed days. The north-up rectangle covers
  at least 0.7 degrees each side of the epicenter and 0.25 degrees beyond every
  patch center, rounded outward to tenths of a degree. Each row stores event ID,
  elapsed milliseconds, longitude, latitude, depth in km and magnitude. The map
  stretches this box to fit. The bars count events in six-hour bins. These
  earthquakes may include unrelated events. Magnitude types, network coverage,
  location uncertainties, fixed depths and search areas vary. Avoid comparing
  activity using these counts. [USGS notes on catalog coverage](https://earthquake.usgs.gov/earthquakes/map/?about=true&help=missing)
  explain why smaller events may be missing outside the US.

## Regeneration

From the repository root, run Python 3 with assertions enabled.

```sh
python3 tools/make_ruptures.py target/rupture-cache target/rupture-export
diff -u src/providers/fixtures/ridgecrest/ruptures.csv target/rupture-export/ruptures.csv
cmp src/providers/fixtures/ridgecrest/ruptures.json.z target/rupture-export/ruptures.json.z
```

The generator reuses downloads in the given cache. Use an empty directory for
fresh [USGS queries](https://earthquake.usgs.gov/fdsnws/event/1/).
Detail and query responses can change even when only generation timestamps
differ. Review the manifest and decoded differences before updating either
file. The zlib payload contains a JSON array in place picker order following
Ridgecrest. The app reads the archive offline.

## Additional events

| USGS finite-fault solution | Region | UTC date | M | Grid | Sample ms | First week |
| --- | --- | --- | ---: | ---: | ---: | ---: |
| [Kilauea](https://earthquake.usgs.gov/earthquakes/eventpage/hv70116556/finite-fault) | Hawaii, USA | 2018-05-04 | 6.9 | 27 × 10 | 200 | 454 |
| [Tehuantepec](https://earthquake.usgs.gov/earthquakes/eventpage/us2000ahv0/finite-fault) | Mexico | 2017-09-08 | 8.2 | 24 × 8 | 400 | 272 |
| [Michoacan](https://earthquake.usgs.gov/earthquakes/eventpage/us7000i9bw/finite-fault) | Mexico | 2022-09-19 | 7.6 | 27 × 20 | 10 | 11 |
| [Nippes](https://earthquake.usgs.gov/earthquakes/eventpage/us6000f65h/finite-fault) | Haiti | 2021-08-14 | 7.2 | 27 × 16 | 10 | 33 |
| [Muisne](https://earthquake.usgs.gov/earthquakes/eventpage/us20005j32/finite-fault) | Ecuador | 2016-04-16 | 7.8 | 15 × 16 | 200 | 63 |
| [Atiquipa](https://earthquake.usgs.gov/earthquakes/eventpage/us6000n8tq/finite-fault) | Peru | 2024-06-28 | 7.2 | 15 × 15 | 10 | 8 |
| [Illapel](https://earthquake.usgs.gov/earthquakes/eventpage/us20003k7a/finite-fault) | Chile | 2015-09-16 | 8.3 | 25 × 18 | 400 | 501 |
| [Drake Passage](https://earthquake.usgs.gov/earthquakes/eventpage/us7000pwkn/finite-fault) | Southern Ocean | 2025-05-02 | 7.4 | 35 × 11 | 10 | 95 |
| [Al Haouz](https://earthquake.usgs.gov/earthquakes/eventpage/us7000kufc/finite-fault) | Morocco | 2023-09-08 | 6.8 | 15 × 10 | 10 | 5 |
| [Samos](https://earthquake.usgs.gov/earthquakes/eventpage/us7000c7y0/finite-fault) | Greece, Aegean Sea | 2020-10-30 | 7.0 | 16 × 10 | 200 | 23 |
| [Zagros Mountains](https://earthquake.usgs.gov/earthquakes/eventpage/us2000bmcg/finite-fault) | Iran / Iraq border | 2017-11-12 | 7.3 | 30 × 30 | 200 | 32 |
| [Tibetan Plateau](https://earthquake.usgs.gov/earthquakes/eventpage/us6000pi9w/finite-fault) | Tibet, China | 2025-01-07 | 7.1 | 21 × 7 | 10 | 64 |
| [Eastern Kamchatka](https://earthquake.usgs.gov/earthquakes/eventpage/us7000qdyl/finite-fault) | Russia | 2025-07-20 | 7.4 | 15 × 15 | 10 | 380 |
| [Kumamoto](https://earthquake.usgs.gov/earthquakes/eventpage/us20005iis/finite-fault) | Japan | 2016-04-15 | 7.0 | 18 × 9 | 200 | 56 |
| [Noto Peninsula](https://earthquake.usgs.gov/earthquakes/eventpage/us6000m0xl/finite-fault) | Japan | 2024-01-01 | 7.5 | 35 × 9 | 10 | 100 |
| [Hyuganada Sea](https://earthquake.usgs.gov/earthquakes/eventpage/us6000nith/finite-fault) | Japan | 2024-08-08 | 7.1 | 15 × 15 | 10 | 12 |
| [Hualien](https://earthquake.usgs.gov/earthquakes/eventpage/us7000m9g4/finite-fault) | Taiwan | 2024-04-02 | 7.4 | 15 × 15 | 10 | 169 |
| [Northern Luzon](https://earthquake.usgs.gov/earthquakes/eventpage/us6000i5rd/finite-fault) | Philippines | 2022-07-27 | 7.0 | 15 × 15 | 10 | 28 |
| [Mindanao](https://earthquake.usgs.gov/earthquakes/eventpage/us7000lff4/finite-fault) | Philippines | 2023-12-02 | 7.6 | 18 × 15 | 10 | 596 |
| [Palu](https://earthquake.usgs.gov/earthquakes/eventpage/us1000h3p4/finite-fault) | Indonesia | 2018-09-28 | 7.5 | 33 × 21 | 200 | 88 |
| [Flores Sea](https://earthquake.usgs.gov/earthquakes/eventpage/us6000gc2a/finite-fault) | Indonesia | 2021-12-14 | 7.3 | 21 × 11 | 10 | 27 |
| [Tari](https://earthquake.usgs.gov/earthquakes/eventpage/us2000d7q6/finite-fault) | Papua New Guinea | 2018-02-25 | 7.5 | 35 × 20 | 200 | 183 |
| [Offshore Gisborne](https://earthquake.usgs.gov/earthquakes/eventpage/us10006jbi/finite-fault) | New Zealand | 2016-09-01 | 7.0 | 24 × 16 | 200 | 143 |
| [Pangai](https://earthquake.usgs.gov/earthquakes/eventpage/us7000pntq/finite-fault) | Tonga | 2025-03-30 | 7.0 | 17 × 19 | 10 | 21 |
| [Port Vila](https://earthquake.usgs.gov/earthquakes/eventpage/us7000nzf3/finite-fault) | Vanuatu | 2024-12-17 | 7.3 | 13 × 13 | 10 | 45 |
| [Malango](https://earthquake.usgs.gov/earthquakes/eventpage/us7000irfb/finite-fault) | Solomon Islands | 2022-11-22 | 7.0 | 15 × 11 | 10 | 79 |
