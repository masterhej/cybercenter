# Exploring the archive viewers

Press `/` in `cybercenter`, type a search term and press **Enter** to open the result. Press **Enter** again to use the selected channel’s controls. In a multi-channel wall, one more **Enter** opens the large view. **Esc** steps back.

Try `ports` for the shared **Ports & canals** collection. Open it from **Ocean** or **Logistics**. Select Port Container Flow and press `p` to choose a port. Return through the other topic to find the same port. To compare ports side by side, mark several in [Places](location-sources.md#try-a-place) with `F3` and press Enter to review your new desk.

| Search `bird migration` | Search `cern` |
| --- | --- |
| [![Night Migration Radar comparing two nights at the Eisberg radar by time and height](shot-migration-radar.png)](shot-migration-radar.png) | [![Collision Spectrum showing a selected muon pair alongside its mass bin in the J/psi region](shot-collision.png)](shot-collision.png) |

| Key | What it does while a viewer is active |
| --- | --- |
| `A` / `D` and `W` / `S` | Move along the dimensions in the bottom bar. The arrow keys work too. |
| `V` | Change the view or measurement. |
| `F` | Jump to a reference point or change the comparison. Each viewer has its own shortcut below. |
| `+` / `-` | Make the extra adjustment named in the bottom bar, when available. |
| `T` | Start a tour. Press again to hold the current selection. |
| `X` | Inspect the source and limitations. |
| `p` | Pick a place inside this instrument. Use `Tab` to see other instruments, including live feeds. |

Drag a 3D plot to rotate it. Click a plotted observation to select it. A window around 110 columns by 34 rows gives these instruments room for the full graphics in single-channel view.

In [Command Grid](grid-graphics.md), each archive keeps its plot beneath a short reading. The plot uses the available terminal cells when native images are disabled. Click the smaller plot to select a sample, or use the keyboard to step through it.

In a small standalone view, ASCII mode or reduced color, a compact series uses `*` for the selected sample and `|` for its location. A missing reading has no star. Short series show labels and rounded values under each point when space allows. A double dash in that row means no measurement was available.

These archives are built into the executable. Opening them requires no key or network. They cover the periods described below and cannot provide current travel, weather, safety or navigation guidance.

Each channel name opens its example configuration. To run a preset from the checkout, use a command like

```sh
cybercenter --demo --config examples/collision.toml
cybercenter --demo --config examples/migration-radar.toml
cybercenter --demo --config examples/water-atlas.toml
```

## Global atlas

[Atlas Explorer](global-atlas.md#explore-the-five-new-desks) pairs local daylight with recordings of mergers, atomic lines, water, glaciers, trade and daily life. Open the [five-desk preset](../examples/atlas-explorer.toml) for all 28 additions.

[Explore the global atlas](global-atlas.md) across four desks. Compare economies on a globe, switch from a monthly relief plot to a calendar, trace water masses across an ocean or measure a peak in a stellar spectrum. The [source notes](../src/providers/fixtures/atlas/README.md) explain geographic coverage, units, dated releases and data gaps.

## Field records

Open [Field Records](../examples/field-records.toml) for six desks of observations and statistics. [The field guide](global-atlas.md#field-records) walks through the controls. [The coverage table](location-sources.md#field-records) links every selection to its data and time window.

[![Compass and spectra, earthquake geometry, radar, a mooring, power and coastal measurements](shot-field-records.png)](shot-field-records.png)

## Coral, fuel and GDP

Open the [three-viewer preset](../examples/rd6-rebuilt-archives.toml) and move between desks with `[` and `]`. The [source notes](../src/providers/fixtures/rd6_rebuilt/README.md) explain the dates and the correction to the GDP table.

```sh
cybercenter --demo --config examples/rd6-rebuilt-archives.toml
```

| Coral Thermal Memory | Ethanol Flow and Stock |
| --- | --- |
| [![Two 12-week calendars above an annual heat comparison for Puerto Rico](shot-coral.png)](shot-coral.png) | [![Weekly US fuel ethanol production and ending stocks with independent scales](shot-ethanol.png)](shot-ethanol.png) |

**Coral Thermal Memory** opens on August 15 in Puerto Rico. Use `p` to choose from 214 reef regions. The calendar on the left is 2023 and the right is 2024. Follow each column down one week, then move right. The last cell is the selected day. The annual traces share a scale with the calendars. Click the chart to move through the year. `A` and `D` step one day, `W` and `S` step a week and `F` returns to August 15. `V` switches between published Degree Heating Weeks and the temperature of the selected pixel. A blank February 29 in 2023 stays distinct from a measured zero. Try the [Reef Atlas](../examples/reef-atlas.toml) for two six-panel comparisons. Each region uses its own two-year scale, so compare the printed readings across panels.

**Ethanol Flow and Stock** displays production in thousands of barrels per day and ending inventory in thousands of barrels. Each gauge shows the fraction of its own two-year peak. `A` and `D` step four weeks, `W` and `S` step one and `F` returns to January 26, 2024. Click a year to hold the week number and change the year. `V` overlays the two years and compares corresponding Fridays. Select a region with `p`, open the [district comparison](../examples/ethanol-districts.toml) or use [the two-viewer preset](../examples/thermal-memory-and-fuel.toml).

[![Contributions to US GDP growth and the sixteen-quarter history](shot-gdp.png)](shot-gdp.png)

**[Real GDP Expenditure](../examples/real-gdp-expenditure.toml)** uses the BEA release of June 26, 2025. The columns show annualized real growth in percent. The horizontal bars show contributions in percentage points, with a thinner bar for the previous quarter. Click a column or use `W` and `S` to change the quarter. Select a contribution with `A` and `D`. `V` opens its components. Imports already have their contribution sign. Select investment or inventories to see the farm and nonfarm breakdown. `F` returns to the last quarter in this archive, 2025 Q1. The first quarter has no comparison.

## Transport and electricity

| Viewer | Try this | Data notes |
| --- | --- | --- |
| [Canals & Locks Replay](../examples/gatun-replay.toml) | Inspect a daily water level against a monthly series. Try Gatún, Welland, a US grain lock or a Brittany waterway. `V` changes totals to rates. The units and the months with navigation vary. | [Levels and traffic](../src/providers/fixtures/gatun_replay/README.md) |
| [Port Container Flow](../examples/port-flow.toml) | Compare the same month or quarter across two years. Select total throughput, direction or load status where reported. `+` and `-` change years and `V` shows the difference. Check coverage before comparing ports. | [Monthly](../src/providers/fixtures/port_flow/README.md) · [Quarterly](../src/providers/fixtures/port_flow/EUROSTAT.md) |
| [Passenger Rail Replay](../examples/rail-replay.toml) | Follow ten Finnish passenger services, including a run into Sweden. `V` compares delays, `+` and `-` step through station events. GPS gaps stay open. | [Fintraffic, December 2026](../src/providers/fixtures/rail_replay/README.md) |
| [Border Crossings](../examples/border-replay.toml) | Compare inbound counts across the Canadian and Mexican borders or in one of 17 regional groups in 2019, 2020 and 2025. `F` selects April. `V` separates trucks, passengers and pedestrians. | [BTS / CBP](../src/providers/fixtures/border_replay/README.md) |
| [Regional Battery Clock](../examples/battery-clock.toml) | Switch between a July week and a December week. Select one of 12 grid operators to compare battery output, solar generation and demand. `+` and `-` step by day. | [EIA-930, 2025](../src/providers/fixtures/battery_clock/README.md) |

## Water, terrain and ice

| Viewer | Try this | Data notes |
| --- | --- | --- |
| [SWOT Water Levels](../examples/swot-water.toml) | Search `Titicaca` or `Nile`. Step between observed satellite passes. `F` jumps to a pass near the median height. Check for partial lake coverage and the Q1 SUSPECT flag on most river passes. | [NASA/CNES LakeSP](../src/providers/fixtures/lake_heights/README.md) · [RiverSP](../src/providers/fixtures/lake_heights/RIVERS.md) |
| [Pacific Harbor Replay](../examples/pacific-harbor.toml) | Press `V` twice for a two-hour view of one-minute gauge residuals along the Pacific coast or in Hawaiʻi. `F` alternates the selected gauge’s low and high. Each gauge has a separate reference level. | [NOAA CO-OPS, July 2025](../src/providers/fixtures/pacific_harbor/README.md) |
| [Great Lakes Storm Replay](../examples/erie-replay.toml) | Jump to the largest end-to-end level difference with `F`. Choose a lake, then compare its four gauges with the wind observations, six minutes at a time. | [NOAA CO-OPS, December 2022](../src/providers/fixtures/erie/README.md) |
| [Great Lakes Ice](../examples/superior-ice.toml) | Choose a Great Lake or Lake St. Clair. Pick the same cell on both February maps. `V` shows the difference in percentage points. The February 27, 2014 map is interpolated. Lakewide values come from a separate series. | [NOAA GLERL, 2014 and 2024](../src/providers/fixtures/superior_ice/README.md) |
| [Coastal Lidar Cutaway](../examples/tortugas-cutaway.toml) | Explore six shoreline sites. Use `+` and `-` to switch between perpendicular cuts. `V` hides water returns. Traces require at least five returns per class and cell. | [NOAA coastal lidar](../src/providers/fixtures/tortugas_cutaway/README.md) |
| [River Valley Replay](../examples/merced.toml) | Compare daily mean flow at two gauges in one of 33 river corridors during spring and summer 2022 and 2023. `+` and `-` jump to each season’s peak. Press `V` for a north-up terrain map. | [USGS streamflow and 3DEP](../src/providers/fixtures/merced/README.md) |
| [Gravity Water Atlas](../examples/gravis.toml) | Compare satellite estimates of water storage in groups of three basins. `p` can put any of 100 basins in the comparison. Step between paired observations with `+` and `-`. The timeline preserves the gap between missions. | [GFZ and COST-G](../src/providers/fixtures/gravis/README.md) |
| [Soil Pulse](../examples/soil-pulse.toml) | Explore 30 pairs of stations. The clock counts hours from peak rainfall for each storm. Select one of five depths for soil moisture or temperature. | [NOAA USCRN](../src/providers/fixtures/soil_pulse/README.md) |

## Climate, storms and migration

| Viewer | Try this | Data notes |
| --- | --- | --- |
| [El Niño Thermal Replay](../examples/enso-replay.toml) | Compare three Pacific seasons. `V` switches between reconstructed temperature and departure from the 1991–2020 reference. `F` selects the largest regional departure in that season. | [NOAA ERSSTv6](../src/providers/fixtures/enso_replay/README.md) |
| [Carbon Helix](../examples/carbon-helix.toml) | Choose among 45 stations or cycle with `F`. Compare monthly CO₂, departure from a complete annual mean and change from the same month one year earlier. | [NOAA GML, 1976–2025](../src/providers/fixtures/carbon_helix/README.md) |
| [Polar Ice Cores](../examples/ice-core.toml) | At Dome C, compare the age of trapped air with the age of the surrounding ice at the same depth. Inspect Vostok, Talos Dome, Dronning Maud Land and NorthGRIP for other ice records. Each site exposes its own measurements. | [Core archives](../src/providers/fixtures/ice_core/README.md) |
| [Ozone Soundings](../examples/polar-soundings.toml) | Explore pairs of 2019 and 2020 balloon profiles at eight sites from Antarctica to Greenland. Compare ozone and temperature at the same height. Only the South Pole includes satellite ozone-hole area. | [NOAA GML and NASA](../src/providers/fixtures/polar_soundings/README.md) |
| [Hunga Lightning Replay](../examples/hunga-lightning.toml) | Select a cell on either map to compare ground radio and optical detections over 132 five-minute bins. Select it again to clear. `V` toggles the timed plume outline. | [Van Eaton et al., January 2022](../src/providers/fixtures/hunga_lightning/README.md) |
| [Night Migration Radar](../examples/migration-radar.toml) | Search `bird migration`. Choose one of 48 European radars, a 15-minute slot and a 200 m layer. `F` changes nights and `V` switches density and speed. The observations describe movement through the air without identifying species or individuals. | [Aloft, October 2016](../src/providers/fixtures/migration_radar/README.md) |

## Mars and particle physics

| Viewer | Try this | Data notes |
| --- | --- | --- |
| [Mars Impact Replay](../examples/mars-impact.toml) | `F` jumps between the catalog origin and published P, S and R1 arrivals. `+` and `-` select an InSight component. In distance view, use the arrows to move the crater section. | [HiRISE and InSight, December 2021](../src/providers/fixtures/mars_impact/README.md) |
| [Jezero Weather](../examples/mars-weather.toml) | Compare Perseverance readings at the same local solar time. `V` switches among one Mars day (sol), a pair and all four. `+` and `-` select one of five air probes. `F` jumps between noon and 04:00. | [NASA PDS / MEDA](../src/providers/fixtures/meda/README.md) |
| [Collision Spectrum](../examples/collision.toml) | Search `cern`. Choose a mass range and scan the histogram of muon pairs. `+` and `-` jump between local peaks. `V` changes the filter and `F` cycles recorded examples in a bin. The chamber is schematic. | [CMS public education sample](../src/providers/fixtures/collision/README.md) |

See [the full index](channel-index.md) for alternate paths and stable keys. Use the [Library guide](channel-library.md) to save a desk or add a new viewer.
