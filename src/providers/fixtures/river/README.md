# River Gauge observations

The place picker includes 501 gauges with one recorded day each, captured on
21 December 2026. The window runs from 20 December at 00:00 UTC to 21 December
at 00:00 UTC. English, Irish, Czech and FOEN recordings end before midnight.
Coverage and sampling times vary. The archive has readings for both channels
at 300 sites, level alone at 151 and discharge alone at 50. Several rivers
have no reported winter discharge. A missing measurement stays missing.

The default demo uses a simulated Potomac hydrograph. Selecting a named
gauge in the offline preview or demo instead loads its dated recording.
Live queries use a rolling 24-hour window. The application never substitutes
a recording for failed live data. These provisional readings can change.
Consult the local agency for flood warnings or navigation.

## How to read the chart

* A water level can be negative and usually refers to a local gauge datum.
  Lake Powell, Lake Champlain, Onondaga Lake and the Cayuga Inlet station
  explicitly show elevation above NAVD 88. FOEN reports elevation above
  sea level. Dutch measurements refer to Normaal Amsterdams Peil (NAP).
  Compare levels only within the same series. Local gauge heights do not
  give lake depth.
* The channel drawing shows the latest level relative to the range of this
  station's observations. Dots follow the sign of discharge with a logarithmic
  speed scale. The diagram conveys neither actual geometry nor water velocity.
  The rating panel matches flow and level reports at most five minutes apart.
  One available channel gets its own distribution and full-height hydrograph.
* The displayed average weights each reported sample equally. A break in
  transmission can change the average. All times use UTC. The archive retains
  observed timestamps and signed values without interpolation. USGS approval
  flags are preserved. Other agencies' near-real-time samples are marked
  provisional throughout.

## Source credits and transformations

| Network | Places | Measurements and source |
|---|---:|---|
| [USGS Water Data](https://api.waterdata.usgs.gov/docs/ogcapi/) | 134 | All 50 states, Guam and Puerto Rico. The [continuous endpoint](https://api.waterdata.usgs.gov/ogcapi/v1/collections/continuous?f=html) supplies 00060 in cubic feet per second and 00065 in feet. Four lake stations use [62615 in feet above NAVD 88](https://api.waterdata.usgs.gov/ogcapi/v1/collections/parameter-codes/items/62615?f=html). A channel uses the freshest individual time series, with a tie resolved by sample count. [US government public domain data](https://api.waterdata.usgs.gov/ogcapi/v1/?f=html). |
| [Environment and Climate Change Canada](https://open.canada.ca/data/dataset/65d3a88b-eb09-4fd9-ac44-cf42dc1f7444) | 36 | All ten provinces and three territories. [MSC GeoMet](https://eccc-msc.github.io/open-data/en/msc-data/obs_hydrometric/readme_hydrometric/) provides water level in metres and discharge in m³/s. ECCC and its National Hydrometric Program partners supply these data. |
| [WSV PEGELONLINE](https://pegelonline.wsv.de/webservice/ueberblick) | 22 | Germany, including Lake Constance. Unverified raw data under [DL-DE-Zero-2.0](https://www.govdata.de/dl-de/zero-2-0). The [station inventory](https://www.pegelonline.wsv.de/webservices/rest-api/v2/stations.json?includeTimeseries=true) specifies W in centimetres, divided by 100 for metres, and Q in m³/s where available. |
| [Hub'Eau](https://hubeau.eaufrance.fr/page/api-hydrometrie) | 43 | France, including Corsica, Guadeloupe, Martinique, Mayotte and 16 sites in French Guiana. [Service Central Vigicrues, PHyC and contributing producers](https://www.data.gouv.fr/dataservices/hubeau-hydrometrie), extracted 21 December 2026 under [Licence Ouverte Etalab](https://hubeau.eaufrance.fr/page/conditions-generales). Heights in mm and flow in L/s are divided by 1,000. Doubtful readings with qualification 12 are excluded. |
| [Environment Agency](https://environment.data.gov.uk/flood-monitoring/doc/reference) | 11 | England, under the [Open Government Licence v3.0](https://www.nationalarchives.gov.uk/doc/open-government-licence/version/3/). Stage in metres and flow in m³/s. Flow measured in ML/day is divided by 86.4. Oxford and Reading use 15-minute mean discharge. Other selected flow measures are instantaneous. |
| [Water Monitoring Information Portal](https://water-monitoring.information.qld.gov.au/) | 23 | Queensland, Australia. The [WMIP API](https://water-monitoring.information.qld.gov.au/wini/documents/WMIP_API_2025.pdf) supplies stage in metres and rates stage to discharge in m³/s. These are point samples. Queensland local times (UTC+10) are converted to UTC. The chart marks the agency's estimate as rated flow. |
| [Swedish Meteorological and Hydrological Institute](https://opendata.smhi.se/hydroobs/api) | 48 | Sweden. SMHI-owned stations publish [15-minute discharge](https://opendata.smhi.se/hydroobs/resources/parameter) in m³/s. We selected data from parameter 2 and converted epoch milliseconds to UTC seconds under [SMHI open data terms](https://www.smhi.se/data/om-smhis-data/villkor-for-anvandning), CC BY 4.0. Basin names refer to the drainage area. |
| [Office of Public Works](https://waterlevel.ie/page/api/) | 44 | Ireland. The primary staff gauge (sensor 0001) reports metres in UTC at quarter-hour intervals. Only references in the permitted range 00001–41000 are included. The backup column never substitutes for a missing primary reading. |
| [Czech Hydrometeorological Institute](https://opendata.chmi.cz/hydrology/) | 38 | Czechia. ČHMÚ-operated gauges under [CC BY 4.0](https://www.chmi.cz/o-chmu/produkty-a-sluzby/data-a-vyhodnoceni). We selected observations marked unaffected, combining dated and current-day files using the recorded timestamps. H in cm is divided by 100. Q is in m³/s. Forecasts H_F and Q_F are omitted. |
| [Hawke's Bay Regional Council](https://www.hbrc.govt.nz/our-council/open-data/time-series-data/) | 21 | New Zealand. [Hilltop](https://www.hbrc.govt.nz/assets/Document-Library/Council-Data/20170426-HilltopServerTrimmed.pdf) stores readings under the official site name. The chart converts the WaterML 2.0 timestamps with explicit offsets to UTC. It divides stage in mm and rated flow in L/s by 1,000. |
| Federal Office for the Environment (FOEN) | 59 | Switzerland and Liechtenstein. [Hydrological observations](https://api.data-platform.cloud.bafu.admin.ch/en/dataproduct-water-observations) under [FOEN open use terms](https://api.data-platform.cloud.bafu.admin.ch/en/lizenz-und-quelle). Ten-minute means are timestamped at the start of each interval. W gives elevation in metres above sea level and Q gives discharge in m³/s. The most recent published interval can be over 90 minutes old. |
| [Rijkswaterstaat](https://waterinfo.rws.nl/publiek/waterhoogte) | 22 | Netherlands. [WaterWebservices](https://rijkswaterstaatdata.nl/onze-data/waterdata/) under CC0. Only surface water measurements with quality 00 and sampling height 0 qualify. WATHTE in cm relative to NAP is divided by 100. Levels and F103 flow use ten-minute intervals centred on the timestamp. F006 and F230 flow use agency ratings. Discharge is in m³/s. Forecasts and alternative datums are excluded. |

Contains information licenced under the [Data Server End-use Licence of Environment and Climate Change Canada](https://eccc-msc.github.io/open-data/en/licence/).

This uses Environment Agency flood and river level data from the real-time data API (Beta).

Queensland observations adapted from the Water Monitoring Information Portal,
© The State of Queensland (Department of Local Government, Water and Volunteers)
2025, under [CC BY 4.0](https://creativecommons.org/licenses/by/4.0/).

Contains Irish Public Sector Information licensed under a Creative Commons
Attribution 4.0 International (CC BY 4.0) licence (source [waterlevel.ie](https://waterlevel.ie/)
provided by the Office of Public Works). See the [OPW disclaimer](https://waterlevel.ie/#disclaimer_license).

Contains data sourced from Hawke's Bay Regional Council, licensed under
[CC BY 4.0](https://creativecommons.org/licenses/by/4.0/).
See the [council's disclaimer](https://www.hbrc.govt.nz/our-council/about-this-site/disclaimer/).

## Reproduction

`selection.txt` holds each stable station code, region and display name.
Dutch codes replace dots with underscores for settings. NLQ identifies
Dutch stations with a second request for discharge. The generated table
records the corresponding measurement method.
`stations.rs` adds source links, aliases and coordinates from the agencies,
plus the byte ranges of the compressed records. `observations.z` contains
one independent zlib stream per gauge. Most contain the agency's JSON with
unrelated fields removed. WSV channels share a single object keyed by
their official codes. WMIP traces are grouped by station. Irish gauges use
the selected CSV rows. The NZ records group original WaterML 2.0 responses
by channel in a JSON object. FOEN responses are split by station. Dutch
records combine the requested measurement series for the same location.
The Rust live decoders also read these recordings.

Use Python 3.10 or later. The exporter uses only the standard library.
From the repository root, the following commands verify and rebuild the
recordings from an existing capture directory.

```sh
(cd RAW_DIR && sha256sum -c /path/to/repo/src/providers/fixtures/river/sources.sha256)
python3 tools/make_river_fixture.py RAW_DIR src/providers/fixtures/river
cargo test --lib river
```

The `--download` option retrieves missing files into the capture directory.
The script contains all source URLs. Agency corrections, changing metadata
and short retention windows can prevent a later download from reproducing
the capture. To prepare a new edition, set `DAY` to a recent complete UTC
day in the exporter, use an empty capture directory, check station coverage
and update the dated sample assertions and credits.
SMHI's latest-day files roll forward. Run early enough on the following
UTC day to retain the first readings of the selected day.
