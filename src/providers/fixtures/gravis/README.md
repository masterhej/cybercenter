# GFZ GravIS terrestrial water storage

[GFZ GravIS](https://gravis.gfz.de/tws) publishes monthly estimates of
water storage from GRACE and GRACE-FO. The archive includes all 100
[river basin outlines](https://gravis.gfz.de/basins/rivbas/river_basins.geojson)
and their chart records as retrieved on 2026-12-21. Select a basin by
name or region. The three maps compare the same observation date.
The opening group shows the Amazonas, Mississippi and Murray basins.

## Reading the plots

The quantity is an anomaly in **cm of equivalent water height** relative
to April 2002 through March 2020. It includes water stored as groundwater,
soil moisture, snow and surface water throughout a drainage basin.
Even for basins named after lakes, the result describes integrated basin
storage. It cannot be used to infer the lake's elevation, depth or flood
extent. We use GFZ's published field without the optional spatial leakage
correction. Each outline has its own horizontal scale. The vertical offset
represents the selected anomaly or inter-product difference.

Each basin has 262 GFZ RL06 and 261 COST-G RL02 observations between
2002-04-18 and 2026-10-16. Of 279 distinct dates, 244 have observations
from both products. The difference is calculated only for those exact
matches. The two estimates are correlated, so the display reports the
published uncertainties separately and omits uncertainty for the
difference. Missing values stay blank, including the 2017–18 mission
gap highlighted in the full timeline. For example, on 2024-10-16
the [Nile series](https://gravis.gfz.de/chartdata/TWS/tws/rivbas/Nile)
records +20.117560 cm for GFZ and +24.254656 cm for COST-G.

## Reproduction

Run from the repository root with Python 3. The first command downloads
missing responses to a local cache. Omit `--download` to rebuild offline
from the cached files.

```sh
python3 tools/make_gravis_fixture.py --download target/gravis-input target/gravis-rebuilt
(cd target/gravis-input && sha256sum -c ../../src/providers/fixtures/gravis/SHA256SUMS)
```

The [source digests](SHA256SUMS) use the provider's basin spelling.
For each `gfz/NAME.json`, the source is
`https://gravis.gfz.de/chartdata/TWS/tws/rivbas/NAME` with NAME
URL-encoded as a single path component. The service may revise or add
observations. The exporter checks record counts and shared calendar
dates to prevent accidentally combining vintages.

- `calendar.csv` lists each ISO date and the day offset from 2002-01-01.
  Year and ordinal day are converted to Gregorian dates.
- `basins.z` is a sequence of independent zlib streams. Each contains
  three CSV sections separated by blank lines. The first lists GFZ value,
  GFZ uncertainty, COST-G value and COST-G uncertainty in calendar order,
  all in cm to six decimals. Then come normalized x,y vertices with a
  local latitude correction, followed by zero-based triangle indices.
- `basins.in` supplies each display label, source URL component and
  byte range into the archive. The location marker is the midpoint
  of the longest interior segment at the basin's middle latitude.
  It is a search aid. The series covers the whole basin. Regional and
  alternate names aid discovery and do not enumerate all riparian states.

## Attribution

Eva Boergens, Henryk Dobslaw and Robert Dill, GFZ Data Services,
[GFZ GravIS RL06 Continental Water Storage Anomalies](https://doi.org/10.5880/GFZ.GRAVIS_06_L3_TWS)
(2019) and [COST-G GravIS RL02 Terrestrial Water Storage Anomalies](https://doi.org/10.5880/COST-G.GRAVIS_02_L3_TWS)
(2025), [CC BY 4.0](https://creativecommons.org/licenses/by/4.0/).
Adaptations include calendar conversion, numeric rounding, outline
triangulation, display labels and approximate map markers.
