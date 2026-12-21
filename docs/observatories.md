# Exploring the archive viewers

Press `/` in `cybercenter`, type a search term and press **Enter** to open the result. Press **Enter** again to use the selected channel’s controls. In a multi-channel wall, one more **Enter** opens the large view. **Esc** steps back.

Try `ports` for the shared **Ports & canals** collection. Open it from **Ocean** or **Logistics**. Select the Port of LA, change the year pair, and switch paths. The selection belongs to one channel, so it follows you. A saved copy of the desk gets its own controls.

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

Drag a 3D plot to rotate it. Click a plotted observation to select it. A window around 110 columns by 34 rows gives these instruments room for the full graphics in single-channel view.

In [Command Grid](grid-graphics.md), each archive keeps its plot beneath a short reading. The plot uses the available terminal cells when native images are disabled. Click the smaller plot to select a sample, or use the keyboard to step through it.

In a small standalone view, ASCII mode or reduced color, a compact series uses `*` for the selected sample and `|` for its location. A missing reading has no star. Short series show labels and rounded values under each point when space allows. A double dash in that row means no measurement was available.

These archives are built into the executable. Opening them requires no key or network. They cover the periods described below and cannot provide current travel, weather, safety or navigation guidance.

Each channel name opens its example configuration. To run a preset from the checkout, use a command like

```sh
cybercenter --demo --config examples/collision.toml
cybercenter --demo --config examples/migration-radar.toml
```

## Transport and electricity

| Viewer | Try this | Data notes |
| --- | --- | --- |
| [Panama Canal Replay](../examples/gatun-replay.toml) | Compare daily Gatun Lake levels with monthly transits by ship width. `+` and `-` move a week. `V` changes totals to transits per day. | [Canal Authority, Jan–Aug 2024](../src/providers/fixtures/gatun_replay/README.md) |
| [Port of LA Container Flow](../examples/port-flow.toml) | Choose loaded or empty imports or exports. `+` and `-` move the year pair. `V` shows same-month changes. Five months have source discrepancies. | [Port of Los Angeles, 2019–25](../src/providers/fixtures/port_flow/README.md) |
| [Passenger Rail Replay](../examples/rail-replay.toml) | Follow three Helsinki–Turku runs. `V` compares delays, `+` and `-` step through station events. GPS gaps stay open. | [Fintraffic, December 2026](../src/providers/fixtures/rail_replay/README.md) |
| [Border Crossings](../examples/border-replay.toml) | Compare inbound counts in 2019, 2020 and 2025. `F` selects April. `V` separates trucks, passengers and pedestrians. | [BTS / CBP](../src/providers/fixtures/border_replay/README.md) |
| [Texas Battery Clock](../examples/battery-clock.toml) | Switch between a July week and a December week. Compare battery output, solar generation and demand. `+` and `-` step by day. | [EIA-930, 2025](../src/providers/fixtures/battery_clock/README.md) |

## Water, terrain and ice

| Viewer | Try this | Data notes |
| --- | --- | --- |
| [Pacific Harbor Replay](../examples/pacific-harbor.toml) | Press `V` twice for a two-hour view of one-minute Hawaiian gauge observations. `F` alternates the selected gauge’s low and high. Each gauge has a separate reference level. | [NOAA CO-OPS, July 2025](../src/providers/fixtures/pacific_harbor/README.md) |
| [Lake Erie Storm Replay](../examples/erie-replay.toml) | Jump to the largest end-to-end level difference with `F`. Compare the four gauges with the wind observations, six minutes at a time. | [NOAA CO-OPS, December 2022](../src/providers/fixtures/erie/README.md) |
| [Lake Superior Ice](../examples/superior-ice.toml) | Pick the same cell on both February maps. `V` shows the difference in percentage points. The February 27, 2014 map is interpolated. Lakewide values come from a separate series. | [NOAA GLERL, 2014 and 2024](../src/providers/fixtures/superior_ice/README.md) |
| [Tortugas Lidar Cutaway](../examples/tortugas-cutaway.toml) | Use `+` or `-` to switch between perpendicular cuts through Garden Key. `V` hides water returns. Traces show elevation and require at least five returns per class and cell. | [NOAA NGS, March 2015](../src/providers/fixtures/tortugas_cutaway/README.md) |
| [Yosemite River Replay](../examples/merced.toml) | Compare daily Merced River flow in 2022 and 2023. `+` and `-` jump to each season’s peak. Press `V` for a north-up terrain map. In text mode brackets mark the selected gauge, Happy Isles (A) or Pohono (B). | [USGS flow and 3DEP](../src/providers/fixtures/merced/README.md) |
| [Gravity Water Atlas](../examples/gravis.toml) | Compare satellite estimates of water storage in three basins. Step between paired observations with `+` and `-`. The timeline preserves the gap between missions. | [GFZ and COST-G](../src/providers/fixtures/gravis/README.md) |
| [Soil Pulse](../examples/soil-pulse.toml) | Compare two storms by hours from peak rainfall. Select any of five depths to see soil moisture or temperature at Durham and Tucson. | [NOAA USCRN, 2018 and 2021](../src/providers/fixtures/soil_pulse/README.md) |

## Climate, storms and migration

| Viewer | Try this | Data notes |
| --- | --- | --- |
| [El Niño Thermal Replay](../examples/enso-replay.toml) | Compare three Pacific seasons. `V` switches between reconstructed temperature and departure from the 1991–2020 reference. `F` selects the largest regional departure in that season. | [NOAA ERSSTv6](../src/providers/fixtures/enso_replay/README.md) |
| [Carbon Helix](../examples/carbon-helix.toml) | Cycle through four sampling stations with `F`. Compare monthly CO₂, departure from a complete annual mean and change from the same month one year earlier. | [NOAA GML, 1976–2025](../src/providers/fixtures/carbon_helix/README.md) |
| [Dome C Ice Core](../examples/ice-core.toml) | Step through the 5,800 samples. `V` toggles measured deuterium and reconstructed temperature. The two clocks estimate the age of ice and trapped air at the same depth. | [EPICA / NOAA WDS](../src/providers/fixtures/ice_core/README.md) |
| [Polar Ozone Soundings](../examples/polar-soundings.toml) | Compare nine pairs of South Pole balloon profiles. `V` cycles through ozone, temperature and satellite ozone-hole area for each actual launch date. | [NOAA GML and NASA, 2019–20](../src/providers/fixtures/polar_soundings/README.md) |
| [Hunga Lightning Replay](../examples/hunga-lightning.toml) | Select a cell on either map to compare ground radio and optical detections over 132 five-minute bins. Select it again to clear. `V` toggles the timed plume outline. | [Van Eaton et al., January 2022](../src/providers/fixtures/hunga_lightning/README.md) |
| [Night Migration Radar](../examples/migration-radar.toml) | Search `bird migration`. Choose a radar, a 15-minute slot and a 200 m layer. `F` changes nights and `V` switches density and speed. The observations describe movement through the air without identifying species or individuals. | [Aloft, October 2016](../src/providers/fixtures/migration_radar/README.md) |

## Mars and particle physics

| Viewer | Try this | Data notes |
| --- | --- | --- |
| [Mars Impact Replay](../examples/mars-impact.toml) | `F` jumps between the catalog origin and published P, S and R1 arrivals. `+` and `-` select an InSight component. In distance view, use the arrows to move the crater section. | [HiRISE and InSight, December 2021](../src/providers/fixtures/mars_impact/README.md) |
| [Jezero Weather](../examples/mars-weather.toml) | Compare Perseverance readings at the same local solar time. `V` switches among one Mars day (sol), a pair and all four. `+` and `-` select one of five air probes. `F` jumps between noon and 04:00. | [NASA PDS / MEDA](../src/providers/fixtures/meda/README.md) |
| [Collision Spectrum](../examples/collision.toml) | Search `cern`. Choose a mass range and scan the histogram of muon pairs. `+` and `-` jump between local peaks. `V` changes the filter and `F` cycles recorded examples in a bin. The chamber is schematic. | [CMS public education sample](../src/providers/fixtures/collision/README.md) |

See [the full index](channel-index.md) for alternate paths and stable keys. Use the [Library guide](channel-library.md) to save a desk or add a new viewer.
