# R&D review for branches 1–5

The five branches build on each other. Counting each new preset at its first appearance gives 44 candidates. The Library already covered 15. This review added [21 archive viewers](observatories.md), used one more archive in Polar Ozone Soundings and left seven prototypes out. The default six Home slots stayed the same.

## What each branch contributed

| Branch and reviewed revision | Already in the Library | New viewers | Other outcomes |
| --- | --- | --- | --- |
| 1 · `8456794` | Canyon Relief, Ocean Cargo Radar, Polar Ice, Ridgecrest, Kepler Transit Lab | Jezero Weather | Used Ozone Archive in branch 5’s soundings. Passed on Basin Replay and Surface Heat. |
| 2 · `78e9d6f` | Aerosol Prism, Eclipse Grid Replay, Harbor Basin, Solar Radio, Wave Spectrum | Lake Erie Storm Replay, Dome C Ice Core, Passenger Rail Replay | All eight covered |
| 3 · `f19d989` | Cascadia GPS, Kilauea Pressure, Sierra Snowpack, Supernova Color, WASP-39b | Yosemite River Replay, Port of LA Container Flow | Passed on Mineral Atlas and Seaway. |
| 4 · `bba24b3` | — | Texas Battery Clock, Border Crossings, Carbon Helix, Collision Spectrum, El Niño Thermal Replay, Gravity Water Atlas, Hunga Lightning Replay, Mars Impact Replay, Night Migration Radar, Pacific Harbor Replay, Lake Superior Ice, Tortugas Lidar Cutaway | Passed on Galileo Probe, Land Cover and Solar Irradiance. |
| 5 · `6279491` | — | Panama Canal Replay, Polar Ozone Soundings, Soil Pulse | All three included |

## How to decide where new data belongs

- **One channel, multiple paths.** Ports & canals belongs to Ocean and Logistics. Changing the year in the Port of LA viewer on one path changes it on the other. Saving a desk makes an independent copy.
- **One observation, multiple measurements.** Polar Ozone Soundings pairs each balloon launch with [satellite area for that exact date](../src/providers/fixtures/polar_soundings/README.md). The prototype’s 2023 comparison had no matching balloon flights. The viewer uses the 2019 and 2020 series instead.
- **Separate locations, separate controls.** Yosemite river gauges and Sierra snow stations span similar seasons at different sites. Keeping the two viewers independent lets each use its own dates, terrain and units.
- **Preserve discrepancies.** The [Port of LA archive](../src/providers/fixtures/port_flow/README.md) covers 84 months. Five months carry a source warning. The viewer computes totals from the lanes and keeps the published values available for inspection in the source files.

## What would make the seven other prototypes worth revisiting

| Prototype | Limitation of this version | Useful next step |
| --- | --- | --- |
| Basin Replay | The Lake Powell chart and two browse images have no common spatial selection. | Link dated, georeferenced shoreline measurements to lake levels. |
| Surface Heat | Two Las Vegas scenes show a single contrast. | Compare a longer series with matched acquisition times and valid-pixel masks. |
| Mineral Atlas | The table covers four commodities in one year. | Add time series with units and revision history for each commodity. |
| Seaway | The transcribed lock data covers one navigation season. | Compare multiple seasons and distinguish closures from missing counts. |
| Galileo Probe | The Jupiter illustration adds little to the descent profiles. | Link observations by descent time or altitude across distinct instruments. |
| Land Cover | Three years for one town require users to infer changes from separate maps. | Show which classes changed at a point and quantify transitions across a selected area. |
| Solar Irradiance | The event overlaps the existing solar instruments. | Consider a dated event view inside Solar Activity, preserving the two sampling intervals. |

See [Adding a channel](channel-library.md#adding-a-channel) for the registry, controls and verification steps.
