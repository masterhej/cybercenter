# Finding the right observation

[Places](places.md) is the complete, searchable list of locations, source links and configuration IDs. This guide covers what each instrument actually measures. The [source review](source-decisions.md) explains which observations were included and why some combinations would be misleading.

The [source index](feed-survey.csv) brings 6,042 distinct links together. It includes the 903 research references, every source URL in Places, the atlas indicator definitions, this guide’s external links and the source review. Filter by channel, topic or host. The three count columns show how many selections use each exact URL. Zeros in all three columns can mean documentation, an example request or a lead. An agency may publish many URLs. Use the `Listed in` column to find the research links (`Survey`), available selections (`Places`), supporting notes (`Source notes`) or reviewed proposals (`Source review`).

## Try a place

Press `p` on a wall or in a channel. Type a place, waterway, region, instrument or station ID. `Tab` switches between one instrument and the whole directory. From the Library, `Tab` carries your search into Places. Typing `live` or `archive` filters by source type. Use `Ctrl+U` to clear the search. On wide screens, click a filter above the results to add or remove the same search word. Collection and topic names work too. Try `shipping Bergen`, `logistics Bergen` or `ports Rotterdam`.

| Try this | What to look for |
| --- | --- |
| `local Norway` | Try a northern city in Daylight and switch to the annual calendar with `V`. |
| `groundwater Georgia` | Find US wells by county, state or USGS ID. |
| `archive neon` | Compare visible lines for neutral and singly ionized neon. |
| `Lake Erie` | Choose the ice comparison, December storm gauges, satellite heights or cargo traffic. Use `F2` to find nearby rivers and the Welland Canal. |
| `NO-BGO` | The Bergen sea-level gauge. Press `F2` and search `harbor` to see the nearby port. |
| `Rhine` | Explore live gauges, satellite reaches and basin-wide water storage. Check the units and period on each. |
| `Yokohama` | Compare a monthly foreign-trade series with the directional figures from Tokyo. |
| `Koper` | Choose the monthly Slovenian series or the quarterly Eurostat series for the same port. The scope and methods differ. |
| `Lake Geneva` | Select the FOEN elevation at Genève or Chillon. Put each gauge in its own panel and compare changes across the lake. |
| `Singapore` | Look at published monthly container totals. Direction and load status are unavailable. |
| `Lake Victoria` | Step between satellite observations and inspect the coverage and uncertainty of each measurement. |
| `Puerto Rico coral` | Compare 2023 and 2024 heat stress on the same date. `V` selects sea surface temperature. |
| `Iowa ethanol` | See the Midwest supply district including Iowa. The EIA figures cover multiple states. |
| `Fiji and Tonga` | Follow four drifters across a map that straddles the date line. Press `F` to cycle through tracks. |
| `Cuyahoga` | Compare two gauge records across the same April–July seasons a year apart. |

The preview is offline. Arrows and the wheel move the selection. On a large enough screen, click a map pin to highlight it. Repeated clicks cycle through coincident results. `F2` sorts other instruments by approximate great-circle distance from that pin. The regional map widens to keep the selected point in view. The small ring marks the original position. A second `F2` restores the previous list, search and cursor.

**Enter** applies one location to the focused channel. Opening another channel uses its Library instance and leaves the current desk layout intact. Selecting a channel that is off opens its settings. Locations on a saved desk are independent, including repeated copies of the same instrument.

**To compare several places**, mark each result with `F3`. Marks survive a new search or a switch to Nearby. Press `Enter` to review the desk in selection order. The arrow keys choose a preview, `Delete` removes an item, and `Esc` returns to the picker. Set a name and press `Enter` to save the new Command Grid. In the picker, `Esc` clears pending marks first and then closes Places. No file is written during selection or review.

Try [Water Atlas](../examples/water-atlas.toml) from a checkout. Its six desks cover Lake Erie, six rivers, six ports with monthly records, the Rhine from Basel to Nijmegen, six European ports with quarterly figures and drifting buoys in six ocean regions. The Rhine desk ends on the Waal branch. Individual levels use different reference points. `[` and `]` switch desks. Use a copy of the file if you want to save edits.

```sh
cybercenter --demo --config examples/water-atlas.toml
```

## What the map represents

The 23 December 2026 inventory contains **15,719 choices in 121 channels**. Of these, **2,500** can fetch reports, **11,697** play historical records and **1,522** compute local daylight. A choice is a single selectable view. A group of four gauges counts once, and a lake measured three ways appears in three instruments. The total includes the national and state views and 1,561 station views of the same German measurement network.

The map covers 7,679 choices. Pins mark a gauge, a reference station or an approximate region center. Distances are between those points. Place search also covers 8,040 entries without a pin, including grouped observations, country statistics and spectra. The executable includes generalized [Natural Earth geography](https://www.naturalearthdata.com/downloads/50m-physical-vectors/). Use the responsible authorities for navigation, hazard warnings and operational decisions.

**LOCAL** uses the clock and a selected or configured position. **FEED** means the instrument can request data from the provider. Availability, age, provisional status and missing values depend on each agency. Live requests start only for active instruments. Most named sites have a dated recording so you can preview them offline. Demos can use a labeled simulation or a different historical benchmark. **ARCHIVE** uses recorded material on its own time axis. Opening several panels together does not synchronize different periods.

## World and regional statistics

The [global atlas](global-atlas.md) groups country statistics by subject. Search `India population`, `Kenya basic services` or `Brazil land and food`. The country marker on a globe is a label for a region. It does not identify a station. In Temperature Record, choose Global, Northern Hemisphere or Southern Hemisphere. Sea Level Record shares its 30 station IDs with Coastal Signal.

Search `P16` for a Pacific cross section or `WR 2` for a stellar spectrum. Use `F3` on two entries to compare surveys or targets side by side. Country Climate uses its own 291 named areas plus All land. Its boundaries and coverage can differ from World Bank economies.

## Field records

Use the [field desks](global-atlas.md#field-records) to try these 36 instruments in the order below. The [measurement notes](../src/providers/fixtures/observations/README.md) describe units, gaps, licences and processing. Each channel name links to its selections.

| Instrument | Choices | Reading |
| --- | ---: | --- |
| [Wave Compass](places.md#wave-compass) | 27 | 27 Bering Sea spectra. Read the two directions and the concentration of each directional moment at the cursor. |
| [Fault Geometry](places.md#fault-geometry) | 4 | Separate fault planes for Pazarcık, Kaikōura, Mandalay and Kamchatka. Depth is positive down. |
| [Radar Displacement](places.md#radar-displacement) | 2 | Two Noto Peninsula radar tracks. Compare the measured line-of-sight displacement with a projected model and its residual. |
| [Canyon Current](places.md#canyon-current) | 2 | Two Monterey Canyon deployments with hourly turbidity, temperature and current speed. |
| [Grid Week](places.md#grid-week) | 15 | Great Britain, twelve French regions and Germany, 14–20 July 2025. Inspect MW, interval MWh or share by source. |
| [Pacific Wavefront](places.md#pacific-wavefront) | 86 | 25 offshore sensors, 60 tide gauges and a recovered recorder during the July 2025 Kamchatka tsunami. |
| [Potomac Gauges](places.md#potomac-gauges) | 9 | Nine NWPS stations from Williamsport to Lewisetta. Search Little Falls by BRKM2 or USGS 01646500. |
| [Waterway Levels](places.md#waterway-levels) | 7 | Five Great Lakes channel gauges, Anchorage and Hatteras. Six-minute verified levels and departures in December 2022. |
| [River Seasons](places.md#river-seasons) | 4 | Fraser and Thames daily readings for April–July 2022 and 2023. Hutt five-minute readings for June 2024 and 2025. |
| [Lake Seasons](places.md#lake-seasons) | 4 | Six-lake ice cover in two winters, 2013 surface temperatures and 48 winters of Canadian peak weeks. |
| [Canadian Snow](places.md#canadian-snow) | 33 | Paired snow water equivalent in mm and physical depth in m, October 2021 through September 2023. |
| [Island Soil](places.md#island-soil) | 11 | Hawaii and Puerto Rico SCAN daily soil moisture in 2025. Sensor depths vary. |
| [Argo Profiles](places.md#argo-profiles) | 15 | One adjusted float cycle per selection. Read temperature and salinity against pressure. |
| [Byron Spectra](places.md#byron-spectra) | 33 | Byron Bay scans on the native frequency grid, with energy relative to the peak and two coefficient magnitudes. |
| [Reef Heat](places.md#reef-heat) | 6 | Six Coral Reef Watch regions from 2020–25, with heat stress and seven-day alert codes. |
| [Coastal History](places.md#coastal-history) | 364 | PSMSL local monthly records. Anomalies use 1991–2020. Vertical land motion is reported separately where available. |
| [Migration Seasons](places.md#migration-seasons) | 5 | Five radars with comparable ten-layer coverage on 15 May and 20 August 2020. |
| [Atlantic Carbon](places.md#atlantic-carbon) | 2 | Terceira and Ascension monthly CO₂ records. Change is measured against the same month one year earlier. |
| [Weather Diary](places.md#weather-diary) | 18 | Daily station temperatures, precipitation and snow depth where available, 2021–25. |
| [Upper Winds](places.md#upper-winds) | 3 | Resolute, Sapporo and Hilo. Eastward and northward components on three pressure levels in 2026. |
| [Smoke Spectra](places.md#smoke-spectra) | 13 | Direct sunlight samples during September 2015 smoke at Palangkaraya. Each scan keeps its reported time. |
| [Polar Chronology](places.md#polar-chronology) | 3 | SP19 ice ages, gas ages and accumulation by measured depth. Each chronology has its own grid. |
| [Climate Assessment](places.md#climate-assessment) | 3 | Annual IPCC AR6 comparisons and HadCRUT5 bounds through 2020, relative to 1850–1900. |
| [Zenith Delay](places.md#zenith-delay) | 19 | JPLM troposphere samples at five-minute intervals, including delay and formal uncertainty. |
| [Finnish Ports](places.md#finnish-ports) | 9 | Nine ports with all 84 months of foreign container traffic, imports and exports from 2019–25. |
| [Port Partners](places.md#port-partners) | 815 | Ten reporting ports and overlapping partner areas. Each has at least eight reported total quarters in 2023–25. |
| [Barge Passages](places.md#barge-passages) | 3 | Loaded and empty barges by direction each week at Locks 27, Olmsted and Lock 1 from 2019–25. |
| [Rail Recovery](places.md#rail-recovery) | 7 | Finnish train 106, 11–17 December 2026. Minutes recovered at stops with both actual timestamps. |
| [Border Calendar](places.md#border-calendar) | 112 | US land ports with monthly entry counts, 2019–25. Missing reports remain gaps. |
| [International Tourism](places.md#international-tourism) | 208 | Arrivals, departures, receipts, spending and shares. Last available year is 2020. |
| [Pavlof Array](places.md#pavlof-array) | 2 | Six Alaska pressure sensors on 24 February 2022. Select the 16 minutes beginning at 17:28:25 or 17:44:25 UTC. |
| [Station Motion](places.md#station-motion) | 29 | Five-minute JPLM positions and formal errors for 29 GPS days. Display timestamps are UTC. |
| [Pacific Magnetics](places.md#pacific-magnetics) | 2 | Honolulu and Guam during storm and quiet intervals, 12 and 14 November 2025. |
| [Stellar Standards](places.md#stellar-standards) | 13 | CALSPEC optical and infrared reference spectra in Jy. Some regions include model values. |
| [Crop Harvest](places.md#crop-harvest) | 190 | Eight crops by FAO year, 1990–2024. Keep yield, harvested area and production distinct. |
| [State Output](places.md#state-output) | 51 | Real output for US states and DC, 1997–2025. Industry series use chained 2017 dollars. |

## River gauges and lakes

[River Gauges & Lakes](places.md#river-gauges--lakes) shows a rolling day of observations. The recorded day starts at 00 UTC on 20 December 2026. It contains both level and discharge at 300 sites, level alone at 151 and discharge alone at 50. The channel cross section is schematic. Stage normally has a local zero. Four US lake or inlet records explicitly use NAVD 88 elevation. Gauges can withhold discharge in winter. [Station methods, source terms and extraction](../src/providers/fixtures/river/README.md) describe each adapter.

| Network | Sites | Coverage and conventions |
| --- | ---: | --- |
| [USGS](https://api.waterdata.usgs.gov/) | 134 | All 50 states, Puerto Rico and Guam. Feet and ft³/s. |
| [Environment and Climate Change Canada](https://api.weather.gc.ca/collections/hydrometric-realtime) | 36 | All 13 provinces and territories. Metres and m³/s. |
| [WSV PEGELONLINE](https://pegelonline.wsv.de/webservice/ueberblick) | 22 | Germany including Lake Constance. Raw gauge centimetres converted to metres. |
| [Hub’Eau](https://hubeau.eaufrance.fr/page/api-hydrometrie) | 43 | France, including Corsica, Guadeloupe, Martinique, Mayotte and 16 gauges in French Guiana. Dubious measurements excluded. |
| [FOEN](https://api.data-platform.cloud.bafu.admin.ch/en/dataproduct-water-observations) | 59 | Switzerland and Liechtenstein. Ten-minute means, elevations in metres above sea level, some with discharge. |
| [Rijkswaterstaat](https://rijkswaterstaatdata.nl/onze-data/waterdata/) | 22 | Netherlands. Ten-minute levels relative to NAP, the Dutch height reference. Seven sites include flow. |
| [Environment Agency](https://environment.data.gov.uk/flood-monitoring/doc/reference) | 11 | England. Instantaneous and some 15-minute mean discharge measures. |
| [Queensland WMIP](https://water-monitoring.information.qld.gov.au/) | 23 | Australia. Stage and rated discharge, converted from local time. |
| [SMHI](https://opendata.smhi.se/hydroobs/api) | 48 | Sweden. Fifteen-minute discharge. |
| [Office of Public Works](https://waterlevel.ie/) | 44 | Ireland. Primary staff gauge values at 15-minute intervals. |
| [ČHMÚ](https://opendata.chmi.cz/hydrology/) | 38 | Czechia. Unaffected observations. Forecast fields excluded. |
| [Hawke’s Bay Regional Council](https://www.hbrc.govt.nz/our-council/open-data/time-series-data/) | 21 | New Zealand. Stage and rated flow. Source time offsets retained when converting to UTC. |

### Four ways to look at inland water

| Instrument | Places | Reading |
| --- | ---: | --- |
| [River Valley Replay](places.md#river-valley-replay) | 33 | Two USGS gauges per corridor, daily mean discharge in April–July 2022 and 2023 over 3DEP terrain. Includes Alaska, Oʻahu and Puerto Rico. |
| [SWOT Water Levels](places.md#swot-water-levels) | 207 | Height above EGM2008 at each retained NASA/CNES satellite pass. A local median supplies the comparison line. See the quality rules below. |
| [Gravity Water Atlas](places.md#gravity-water-atlas) | 100 | Monthly GFZ and COST-G estimates of total basin water storage from GRACE and GRACE-FO. Centimetres of equivalent water relative to April 2002–March 2020 include soil, snow and groundwater. |
| [Great Lakes Storm Replay](places.md#great-lakes-storm-replay) | 5 | Four NOAA gauges per Great Lake during the same 22–25 December 2022 storm. Watch the difference between opposite ends and the local wind. |

**SWOT quality matters.** The [LakeSP](../src/providers/fixtures/lake_heights/README.md) and [RiverSP](../src/providers/fixtures/lake_heights/RIVERS.md) selections use [Hydrocron](https://podaac.github.io/hydrocron/overview/) Version D. The archive contains 17,011 passes over 79 lakes and 128 river reaches from 2023 to 2026. Plots keep the time gaps. The reference shoreline or SWORD centerline stays fixed. No depth, inundation boundary or discharge can be read from the drawn shape.

- All 6,809 lake observations passed the Q0 screen. Of these, 5,797 are partial passes. Detected area can cover just the sampled part of the lake. An uncertainty rounded to zero still has finite precision.
- Of 10,202 river observations, 10 are Q0 and 10,192 are **Q1 SUSPECT**. These pass only the restricted bit-mask screen. The [Version D release notes, item 390](https://ctoh-docs.sedoo.fr/Altimetry_handbooks/product_handbooks/SWOT_VersionD_KaRIn_Products_Release_Note_20251219.pdf#page=23) explain the quality flag propagation. Individual heights and widths can have large errors. Q2 and Q3 are excluded.

## Ships, ports and freight

| Instrument | Places | Reading |
| --- | ---: | --- |
| [Ocean Cargo Radar](places.md#ocean-cargo-radar) | 40 | Three Norwegian and five Finnish live sectors from Kystverket and Fintraffic. Includes inland Lake Saimaa. The other 32 show NOAA / US Coast Guard AIS on 15 January or 15 July 2025, including the Mississippi, Gulf ports, Great Lakes, Oʻahu and Puerto Rico. |
| [Harbor Basin](places.md#harbor-basin) | 16 | Nine Finnish and seven Norwegian live areas. Each has a recorded AIS sample for preview. Ship positions and reports can be sparse. A vessel destination gives no confirmed arrival time. |
| [Pacific Harbor Replay](places.md#pacific-harbor-replay) | 23 | Sixty NOAA coastal gauges after the July 2025 Kamchatka earthquake. July 30 UTC, one-minute residuals after removing the fitted tide. The local maximum is specific to the selected site and time window. |
| [Port Container Flow](places.md#port-container-flow) | 240 | 82 monthly series and 158 quarterly series spanning 2019–2025, with 11,312 reported periods. Compare the same month or quarter in adjacent years. |
| [Canals & Locks Replay](places.md#canals--locks-replay) | 19 | Gatún, two St. Lawrence Seaway sections, eleven US inland locks and five locks in Brittany. Water levels and monthly traffic have separate clocks and units. |
| [Passenger Rail Replay](places.md#passenger-rail-replay) | 10 | Fintraffic train positions and stops over 17–19 December 2026, including the cross-border service to Haparanda in Sweden. The 21,938 GPS fixes and 354 stop records retain gaps and delays. |
| [Border Crossings](places.md#border-crossings) | 18 | One comparison plus 17 regional groups covering all 115 reporting ports in the selected BTS series for 2019, 2020 and 2025. Inbound US trucks, personal vehicle passengers and pedestrians are separate counts. |

**Reading port traffic.** Volumes are in twenty-foot equivalent units (TEU). Coverage can be international traffic only, selected terminals or an entire port. Check the scope before comparing results.

- The [monthly records](../src/providers/fixtures/port_flow/README.md) cover six US selections, seven in New Zealand, four in Taiwan, seven Chilean terminal groups, 51 in Japan, four Finnish ports, Koper in Slovenia, Singapore and Hong Kong. Of these, 22 split both directions into loaded and empty containers, 58 report direction only and two report total throughput alone.
- The [Eurostat series](../src/providers/fixtures/port_flow/EUROSTAT.md) cover 158 ports and port groups in 23 countries. The chart uses directional traffic. A discrepancy flag marks 1,175 of 4,424 quarters where combined and directional counts differ for all or empty containers. The Antwerp-Bruges and HAROPA port records combine the corresponding predecessors before the 2022 mergers. Koper has two selectable series, each with its own source and reporting period.
- The [credits](../NOTICE) include modifications and links to provider terms. Review the conditions on [Singapore](https://data.gov.sg/open-data-licence) and [Hong Kong](https://data.gov.hk/en/terms-and-conditions) data, including attribution, ownership and indemnity provisions, before redistributing.

**Reading lock traffic.** The [Panama series](../src/providers/fixtures/gatun_replay/README.md) spans January–August 2024 and groups transits by ship width. Welland and Montréal–Lake Ontario show toll transits in March–October 2024. The US lock charts show downbound grain in short tons during those months. Brittany compares monthly boat passages with nearby water readings in centimetres. Malestroit covers March–October 2024. The other four cover April–November. Guily Glas uses the daily high from five-minute readings because the gauge is tidal. Three dates across the five locks are blank. Water level alone cannot establish the cause of a traffic change.

## Coasts and seafloor

| Instrument | Places | Reading |
| --- | ---: | --- |
| [Coastal Signal](places.md#coastal-signal) | 180 | 96 NOAA CO-OPS gauges in metres above local mean lower low water, 33 Norwegian Kartverket gauges above local chart datum and 51 Queensland gauges above local lowest astronomical tide. NOAA and Norway include 12 hours of future predictions. Queensland only publishes matching historical predictions in this feed. |
| [Ocean Drifters](places.md#ocean-drifters) | 53 | Up to four nearby Iridium SBD buoy tracks within 1,200 km of each search center. All panels share one [NOAA AOML](https://erddap.aoml.noaa.gov/gdp/erddap/info/SBD_RealTime/index.html) report. Speed and direction describe buoy motion derived from GPS positions. The regional sample covers 20–21 December 2026. The [2012 North Atlantic reference](../src/providers/fixtures/drifters/README.md) has a separate comparison with satellite altimetry. |
| [Coral Thermal Memory](places.md#coral-thermal-memory) | 214 | [NOAA Coral Reef Watch](https://coralreefwatch.noaa.gov/product/vs/data.php) regional time series. Daily heat stress and surface temperature from 2023 and 2024. The map pin is the polygon reference point. The selected pixel can change each day. |
| [Wave Watch](places.md#wave-watch) | 112 | NOAA NDBC reporting buoys, 24 hourly bins of significant wave height, dominant period and direction when measured. Missing direction stays blank. |
| [Wave Spectrum Replay](places.md#wave-spectrum-replay) | 24 | Two windows per NDBC station, one wind-wave reference and one swell reference. Each spectrum has 46 irregularly spaced frequency bins. The vertical axis shows density per Hz. |
| [DART Tsunami](places.md#dart-tsunami) | 11 | Regional trios drawn from 28 deep-ocean pressure stations. Live NOAA NDBC reports, a measured day on 9 December 2026 and the original separate Tōhoku event reference. Live gaps can prevent detrending. |
| [Seafloor Canyon Atlas](places.md#seafloor-canyon-atlas) | 18 | NOAA ETOPO 2022 terrain windows at submarine canyons worldwide. Elevation relative to EGM2008, with vertical exaggeration in the view. |
| [Coastal Lidar Cutaway](places.md#coastal-lidar-cutaway) | 6 | Classified NOAA topographic and bathymetric lidar at 600 m sites in Florida, Maryland, Massachusetts and Rhode Island, surveyed from 2014 to 2017. |

## Land, ice and geophysics

| Instrument | Places | Reading |
| --- | ---: | --- |
| [Great Lakes Ice](places.md#great-lakes-ice) | 6 | [NOAA GLERL](https://www.glerl.noaa.gov/data/ice/) concentration for all five Great Lakes and Lake St. Clair, 1–28 February 2014 and 2024. Ice cover is a percentage of area. |
| [Snowpack Replay](places.md#snowpack-replay) | 14 | Four USDA SNOTEL sites per region over 3DEP terrain. The 56 stations span two water years, 2022 and 2023. Snow water equivalent and snow depth are separate measurements. |
| [Soil Pulse](places.md#soil-pulse) | 60 | NOAA USCRN stations in 43 states, arranged in 30 storm pairs. Compare 96 hours of rainfall, soil temperature and moisture at different depths. |
| [Polar Ice Cores](places.md#polar-ice-cores) | 5 | Dome C and Vostok expose isotope and temperature records. Talos Dome, Dronning Maud Land and NorthGRIP expose accumulation, thinning, ice age and gas age. Each core keeps its own chronology. |
| [Earthquake Rupture Replay](places.md#earthquake-rupture-replay) | 27 | Single-plane USGS slip models, source-time series and first-week catalogs. A modeled patch and a measured catalog event have different meanings. |
| [GPS Displacement Replay](places.md#gps-displacement-replay) | 13 | Four Nevada Geodetic Laboratory stations per view. Daily positions and uncertainties from July to October 1999. The 52 sites have 5,335 observed station-days. |
| [Magnetometers](places.md#magnetometers) | 5 | Trios from 14 USGS observatories. The recorded May 2024 magnetic storm retains the missing Honolulu observations. |
| [Volcano Infrasound](places.md#volcano-infrasound) | 4 | Paired pressure sensors at Kīlauea, Shishaldin, Great Sitkin and Pavlof. Event dates and amplitude ranges vary. |
| [Gamma Lab](places.md#gamma-lab) | 1,579 | Germany, 16 federal states and 1,561 individual [BfS stations](../src/providers/fixtures/gamma_lab/README.md). Latest tested one-hour ambient gamma dose rates. State means summarize reporting stations. Individual measurement times can differ. The Hong Kong network has 12 provisional hourly totals from HKO. |

## Atmosphere, wildlife and energy

| Instrument | Places | Reading |
| --- | ---: | --- |
| [Radiosonde](places.md#radiosonde) | 15 | North American and Caribbean upper-air groups. Live 00/12 UTC cycles via IEM. The regional samples use 51 stations with two flights each on 20–21 December 2026. The original transect retains its June 2021 benchmark. |
| [Ozone Soundings](places.md#ozone-soundings) | 8 | NOAA GML profiles from the South Pole to Summit, Greenland, with paired 2019 and 2020 flights. Antarctic ozone-hole context is specific to the South Pole. |
| [Carbon Helix](places.md#carbon-helix) | 45 | NOAA GML flask records, 17,441 monthly CO₂ values from fixed stations over 1976–2025. Coverage varies by station. |
| [Aerosol Prism](places.md#aerosol-prism) | 10 | AERONET direct-sun measurements at sites on six continents, 756 Level 2.0 optical depth reports. |
| [Night Migration Radar](places.md#night-migration-radar) | 48 | Aloft profiles in 11 European countries, 2–3 and 4–5 October 2016. Radar estimates of density and direction by altitude describe populations. |
| [Grid Pulse](places.md#grid-pulse) | 20 | Great Britain, 14 distribution regions, England, Scotland, Wales and two Danish bidding zones. The [19 regional previews](../src/providers/fixtures/grid_pulse/README.md) use forecasts for 4–5 October 2026 UTC. The national demo is generated. |
| [Ethanol Flow and Stock](places.md#ethanol-flow-and-stock) | 6 | US total and five [EIA fuel supply districts](https://www.eia.gov/Todayinenergy/detail.php?id=4890), each with 104 weekly production and stock readings in 2024 and 2025. A state query finds its district. |
| [Regional Battery Clock](places.md#regional-battery-clock) | 12 | EIA hourly solar generation, battery power and demand by balancing authority, 14–20 July and 15–21 December 2025. |
| [Eclipse Grid Replay](places.md#eclipse-grid-replay) | 6 | EIA reports for ERCOT, CAISO, SPP, MISO, PJM and ISO-NE. Compare 8 April 2024 with 1 April. The two days also differ in weather and demand. |

**Reading electricity forecasts.** [NESO](https://carbonintensity.org.uk/) reports British regional consumption mix and carbon intensity forecasts. Its national view also has reported data when available. During the 21 December 2026 check, the [national](https://www.neso.energy/data-portal/national-carbon-intensity-forecast), [country](https://www.neso.energy/data-portal/country-carbon-intensity-forecast) and [regional](https://www.neso.energy/data-portal/regional-carbon-intensity-forecast) forecast tables had timestamps extending into the future. Values stopped at the 19 December 17:30 UTC interval. The viewer leaves gaps when a reading is absent. [Energinet](https://www.energidataservice.dk/tso-electricity/CO2EmisProg) reports Danish intensity forecasts only. The viewer averages six complete five-minute values for each half-hour. [Energinet’s terms](https://energidataservice.dk/terms-and-conditions) describe three months of IP address retention for usage statistics. Offline previews make no requests.

## Updating the directory

Each section of [Places](places.md) links the extract notes and source URLs. The same records drive search, the map, configuration validation and the exported index. [Adding a location](channel-library.md#adding-a-location) describes how to extend one instrument. See [NOTICE](../NOTICE) for credits, modifications and licences.

```sh
cargo run --quiet --example catalog -- --write
cargo run --quiet --example catalog -- --places-json | python3 tools/update_feed_survey.py
```

To add a research link by hand, fill in `Topic`, `Reference` and `Source URL` and put `Survey` in `Listed in`. The [index builder](../tools/update_feed_survey.py) preserves those entries, regenerates the other rows and recalculates usage counts. Pass `--check` to check for changes without writing.

The JSON export includes each stable ID, channel title, topic and collection paths, configuration field, default flag, aliases, source, access type, coordinates where available, and a short description. The channel key and place ID identify a selection together.
