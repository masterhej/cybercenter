# Grid graphics

Press `V` to cycle to **Command Grid**. If you have engaged a channel, press `Esc` first. The grid keeps a plot next to the essential reading in each instrument. More room adds annotations and controls. The same compact views appear in the smaller panes of Control Desk and Dual Scope, and in Library previews.

The smallest window in the audit is **16 columns × 5 rows**. It shows one title and four rows of content. At 80×24 the grid fits four instruments. At 132×34 it fits six. A tall window can put those six in three rows of two. Fullscreen and Cinema switch to the compact plot when the detailed view would overflow. Enlarge the pane to bring back the extra readouts.

Try the [Archive Sampler](../examples/grid-graphics.toml) from the repository root. Its six instruments work offline. Loading this example leaves your normal Home configuration alone.

```sh
cybercenter --demo --config examples/grid-graphics.toml
```

| v1.13.0 at 132×34 | Updated grid at 132×34 |
| --- | --- |
| [![The original six channels with text and dot plots](shot-grid-v1.13.0.png)](shot-grid-v1.13.0.png) | [![The same six channels with radar, detector tracks, port flows, battery demand, canyon relief and an ice core](shot-grid.png)](shot-grid.png) |

## Catalog display audit

The Atlas Explorer check covered **200 channels**. The 188 graphical instruments must transmit a visible plot. The other 12 use terminal characters, including the Manual, file list and process tree. Some also show a history graph when the rows leave enough room. The check uses recorded observations, demo data and simulated feed failures. It does not measure provider uptime.

In the initial fullscreen sweep, 97 instruments at 64×20 and 37 at 80×24 sent no native image. Both sizes now show all 188. The renderer and pointer selection use the same inner rectangle after borders, titles and status lines take their space.

| Check | Coverage | What to look for |
| --- | --- | --- |
| Grid and fullscreen | All five themes in a 132×34 Command Grid and at 112×32 fullscreen | Each native image decodes, has visible contrast and stays inside a single pane. |
| Resizing | Compact splits, portrait, Control Desk, Dual Scope and Cinema | A short pane retains its plot. Map clicks and row selections follow the visible split. |
| Controls | 6,057 frames after changing tabs, views, selection, actions, tour or zoom | A visible plot remains in the chosen pane at 40×13 in the grid and at 80×24 and 112×32 fullscreen. |
| Places | 15,719 choices at 42×11 and 22×5 | Each choice draws its compact plot and a readable ASCII fallback. |
| Text | Unicode, ASCII and monochrome terminals | Values keep their units. Wide text views can show the complete vessel roster or archive readings. Help shows the selected channel’s keys even at 40×12. |

For a missing or failed feed, check the source label first. The idle display shows the receiver state. A cached status message alone cannot supply measurements for a plot. If Solar Activity receives just one of the X-ray or Kp histories, that chart fills the history area. Press `X` to inspect the source.

The compiled Linux app also ran in a pseudo-terminal with an isolated demo configuration. Paging through 43 four-pane desks at 80×24 and 29 six-pane desks at 132×34 exercised the entire catalog. The check decoded fresh images for each dashboard, including when the terminal reused an image slot. A separate six-pane check covered fullscreen, Help, font changes and portrait resizing with shared memory, raw transfers and compressed transfers.

## Comparing locations

Use `p` to choose a site or `F3` inside Places to mark several, then press `Enter` to review them. The [Water Atlas preset](../examples/water-atlas.toml) includes six gauges on one desk and six ports on another. Repeated instruments use location names in their tile headings. Each plot keeps its own observation times and scale.

[![A six-panel Lake Erie comparison desk](shot-erie-desk.png)](shot-erie-desk.png)

Run `cargo test --locked --lib render_every_registered_place -- --ignored --nocapture` to render the complete [directory](places.md). This check opens each site offline, verifies its compact image placement and exercises its 22×5 ASCII fallback. The regular suite also switches from the last site back to the first in each instrument.

## Global atlas

The [four atlas desks](../examples/global-atlas.toml) exercise the shared country, monthly and forecast plots. Ocean Sections keeps the cross section visible in small tiles and adds the globe and pressure profile when space permits. Stellar Spectra reserves a separate strip for the full wavelength range. The globe shares its projection with country picking. In the calendar, each column is a month and each row is a year. The lower timeline stays visible when the plot changes size.

The first atlas render check covered twelve instruments in five themes at 80×24, 132×36 and 160×50 in Command Grid and 110×32 in Cinema. Each ran at its opening view, after the view switch and after changing the selection. All 720 pane checks found a nonblank image contained within the pane. The all-places check also exercised 5,421 selections with compact graphics and small text.

The final pass covered all twenty atlas channels and Weather across the same five themes, four sizes and three control states. All 1,260 checks found a decoded image with visible contrast inside the pane. The checks included the Sky forecast, the upper-ocean view, the climate departure calendar, the expanded spectrum and ranked maps. The map and its click targets use the same projection fitted to the actual pixel dimensions. The directory test covered all 7,161 selections, including small ASCII tiles.

The optimized Linux build cycled through all four example desks in a pseudo-terminal using shared memory, raw image chunks and compressed chunks. Help closed cleanly on the six-tile grid and the three-panel observation desk. A separate resize test put the new science viewers in a six-tile grid. Each mode restored all six tiles after Help closed, showed four tiles at 80×24 and 64×20 and returned to six at 132×34. A font change at fixed terminal dimensions and a switch to 104×70 portrait both produced fresh images at the new cell size. No shared memory images remained after exit.

## Field records

The [six field desks](../examples/field-records.toml) use a shared detail graph and overview strip in the instrument views. The upper panel varies by measurement. On Wave Compass the rays track direction, while Fault Geometry projects the subfault centers and breaks the trace between planes. The locator only appears for records with coordinates. The annual charts use the same globe and ranked map as the other economy channels.

The 23 December check decoded all 36 channels across five palettes at 80×24, 98×32, 130×44 and 160×50 in Command Grid, and at 120×36 in Cinema. All 900 native images had visible contrast and stayed within their pane. The 360 additional ASCII and Braille panels at 100×32 contained readings or chart symbols. The complete directory check rendered all 9,304 selections at 42×11 with native images and 22×5 in ASCII.

The six desks also ran in an isolated pseudo-terminal with shared memory, raw image chunks and compressed chunks. Checks covered forward and backward desk changes, opening and closing help, shrinking to four panels, changing cell dimensions and restoring six panels. All three sessions closed without leftover shared-memory images.

## Earlier Places and archive checks

In the 1.15.0 release, at 80×24 and 132×34 the 116-channel catalog has 104 instruments with graphics and 12 character effects. The default, waiting and error states also produced images for all 104 instruments at 132×34. The charts retain the underlying units in text mode.

The Linux terminal check paged through all 116 channels in Kitty and Ghostty. Each showed all 108 expected image placements at 80×24 and all 115 at 132×34. Some instruments use more than one image. Both also showed content in all 116 panes at 132×34 with native graphics disabled. The separate Places check rendered all 3,699 selections in compact graphics and small text layouts. The historical comparison below uses earlier release catalogs.

| Channel | Plot area at 80×24 | Plot area at 132×34 | Reading the tile |
| --- | ---: | ---: | --- |
| `swot_water` | 62% | 77% | Select the same satellite pass on the map and the height trace. Locations span lakes and river reaches. |
| `ocean_drifters` | 75% | 85% | Each speed curve has its own label space. The map uses the locator's detailed coastlines and wraps the date line. |
| `coral_thermal_memory` | 62% | 77% | The left calendar shows 2023, the right shows 2024. The cursor connects the two calendars to the annual curves. |
| `ethanol_flow_stock` | 62% | 77% | Two separate axes distinguish daily production and ending stocks. The two gauges show fractions of the peaks for the selected place. |
| `real_gdp_expenditure` | 62% | 77% | Signed bars extend from zero in percentage points. Quarter columns below show the annualized growth rate in percent. |

[![Six regional comparisons of the two years of reef observations](shot-reef-atlas.png)](../examples/reef-atlas.toml)

## Grid audit for v1.14.0

The comparison uses the 112 channels in the v1.13.0 catalog. Each run selected successive channels in catalog order with the default controls, Phosphor Mint, seed 42 and 10×20 pixel cells. The tests capture the dashboard at tick 72. The numbers below count distinct channels that sent a native image. Twelve character effects draw directly in the cell buffer.

| View | Source state | v1.13.0 | Updated |
| --- | --- | ---: | ---: |
| Command Grid 80×24 | Demo | 54 | 100 |
| Command Grid 132×34 | Demo | 62 | 100 |
| Command Grid 160×50 | Demo | 63 | 100 |
| Control Desk 160×50 | Demo | 65 | 100 |
| Command Grid 132×34 | Waiting for live data | 34 | 100 |

The live check starts without provider snapshots. A waiting instrument can show coastlines, an empty scale or a scanning ring. The scan carries no measurement. `WAIT` means the instrument has no usable report yet. `SIM` identifies sample data, including Grid Hum when no live audio is available. `CACHED` indicates a saved report, which can contain only a status message. An unavailable feed still has a visible instrument.

The terminal checks covered all 112 channels in isolated Linux sessions using Kitty with 9×18 pixel cells and Ghostty with 9×17 pixel cells. Each terminal showed all 104 expected image placements at 80×24 and 111 at 132×34. A few channels use more than one image. The 132×34 check also covered all 112 channels with native graphics disabled.

The Harbor Basin background uses a local crop of [Natural Earth land polygons](https://www.naturalearthdata.com/downloads/10m-physical-vectors/10m-land/). The [map notes](../src/providers/fixtures/ocean_ais/README.md) describe how to rebuild it. The wake shapes illustrate direction and speed. They do not represent a measured wake or a vessel’s past track.

### When the display changes

Changing the font size, moving to another page or closing an overlay restores the affected plots. Unchanged plots reuse their images. On local terminals that support shared memory, the sender keeps unread images available while the terminal catches up. A stalled or full queue switches to direct transfers.

When native graphics are unavailable, the same plots can be drawn with Unicode dots and blocks. Try `CYBERCENTER_GPU=off cybercenter --demo` to preview this mode. Compact panes also retain the plot shapes in ASCII and monochrome.

## Maintaining a channel

1. Use the shared [plot geometry](../src/holo/grid.rs) for the image and for pointer selection. The catalog graphics size controls when the full annotations fit. Give a tile the same projection with one to three short rows above it. Keep values with their units. Use the [annotation helpers](../src/holo/grid/labels.rs) for complete labels and time ticks. Draw captions after the image and reserve their space before painting the plot.
2. Include the data, selection, camera, palette and any changing animation step in the render signature. Provide an actual plot when data exists. For missing inputs, preserve the source message and show only reference geometry or a waiting indicator.
3. Use the native image path and a cell fallback. The shared presenter supports Unicode dots and blocks, monochrome and ASCII. For a dedicated character animation, test both its legibility and its motion in the smallest tile.
4. Check the [grid sweep](../tests/vfx_parity/grid.rs) and [interaction tests](../src/ui/grid_tests.rs). A new channel is expected to send a native plot unless it is explicitly classified as a character effect. The sweep decodes image data, checks contrast, verifies placement within a single pane and checks terminal cells in the fallback modes.
5. Fit the scene to the drawable area with `fit_pane` before painting or picking. Reuse [column and shortcut layouts](../src/theme.rs) for lists, [host charts and meters](../src/telemetry/tables.rs) for sampled activity and the [event timeline](../src/pulse_view.rs) for signal history. Reserve space for real rows before adding a graph.

```sh
cargo test --locked --test vfx_parity grid::
cargo test --locked --lib ui::grid_tests
cargo test --locked --lib holo::grid
cargo test --locked --lib holo::kitty::tests
```

For a full catalog review, run the longer checks separately. They discover channels from the catalog and selections from the place registry.

```sh
cargo test --locked --test vfx_parity every_theme_keeps_the_catalog_visible -- --ignored --nocapture
cargo test --locked --lib render_every_instrument_control -- --ignored --nocapture
cargo test --locked --lib render_every_registered_place -- --ignored --nocapture
```

For a manual check, use `cybercenter --demo` and `CYBERCENTER_GPU=off cybercenter --demo`. Switch pages, resize, open Help and close it again. A static image should reappear after an overlay or a resize. A healthy terminal should receive no further image traffic while that image is unchanged.

## Per-channel review for v1.14.0

The two size columns give the **share of interior cells covered by native image placements** before and after the change. A 0% entry can still have text or a character chart. A lower percentage can leave room for readings, labels or controls. The visual check in the last column matters more than maximizing that percentage. **Text** marks a deliberate character effect.

### Core instruments

| Channel key | 80×24 | 132×34 | What to look for |
| --- | ---: | ---: | --- |
| `stocks` | 22% → 71% | 47% → 47% | Quoted prices and sparklines line up above the selected chart. Without price history the plot shows reported changes. |
| `weather` | 7% → 39% | 10% → 41% | A single city's sky icon and daily outlook share the tile. The day strip fits whole days. |
| `weather_radar` | 75% → 75% | 69% → 69% | The radar keeps its map below complete view and projection tabs. The storm readout stays outside the cone. |
| `solar` | 49% → 49% | 51% → 51% | The Sun, X-ray flux and Kp bars fit in the same tile. The smallest pane prioritizes the solar disc. |
| `scope` | 35% → 35% | 59% → 59% | Each trace has its own level strip. The spectrum keeps narrow peaks and shows its scale during silence. |
| `wireframe` | 100% → 100% | 85% → 85% | The mesh keeps its center and rotation cue. The model name has room ahead of the camera readout. |
| `satellites` | 62% → 62% | 57% → 57% | The spacecraft inset clears the track and lock marker on the orbital globe. List views retain a locator. |
| `flights` | 62% → 62% | 62% → 69% | A projected route and the selected aircraft share the available map. The list and pointer use the same bounds. |
| `threats` | 0% → 52% | 0% → 77% | The source and target arcs now appear below the counts in a grid tile. |
| `global_threats` | 0% → 62% | 0% → 77% | A globe or flat map accompanies the selected layer. The event log uses a narrow sensor plot. |
| `seismology` | 75% → 75% | 85% → 85% | The quake markers stay on the globe. A short location and depth line fits below the image. |
| `system` | 24% → 24% | 33% → 33% | The overview keeps its utilization traces. Narrow panes group CPU cores under range labels and keep the GPU and I/O meters. |
| `matrix` | Text | Text | The rain remains a character animation. Its mode strip shows complete labels, starting with the active choice when needed. |
| `starfield` | 88% → 88% | 92% → 92% | The star field fills the space under a single row of whole mode tabs. |
| `plasma` | 88% → 88% | 92% → 92% | The shader fills the tile down to the bottom row. The mode selector stays clear of the image. |
| `opsec` | 88% → 88% | 85% → 85% | The 3D scene fits beneath the mode strip. The terminal view keeps a four-ring indicator. |

### Measurements and status

| Channel key | 80×24 | 132×34 | What to look for |
| --- | ---: | ---: | --- |
| `coastal` | 30% → 50% | 38% → 38% | Observed and predicted tides share the chart. The high and low readouts stay clear of the curve. |
| `grid_pulse` | 0% → 61% | 34% → 34% | The generation mix and carbon forecast share a tile. Short panes keep the forecast trace. |
| `wave_watch` | 0% → 62% | 51% → 51% | The direction cue, wave surface and buoy history scale with the station readout. |
| `river_gauge` | 0% → 75% | 59% → 59% | The river cross section and the flow and height traces use the space left by the current values. |
| `yield_curve` | 0% → 62% | 38% → 38% | The two curves share a maturity axis. In a four-row pane the ten-year yield and spread sit above the curve. |
| `air_quality` | 0% → 50% | 45% → 45% | City readings line up with the air quality indicators. Forecast lines stay below the list. |
| `status_deck` | 0% → 75% | 35% → 35% | The service towers retain the provider status colors and fit beside the service list. |
| `release_radar` | 0% → 75% | 46% → 46% | The repository plot and the list of latest releases split the available height. |

### Earth, sky and space

| Channel key | 80×24 | 132×34 | What to look for |
| --- | ---: | ---: | --- |
| `whodis` | 75% → 62% | 85% → 77% | The domain diagram fits between the selection and the current server name. |
| `auroral_oval` | 62% → 62% | 69% → 69% | The northern and southern ovals stay round. Small fonts retain the outline and color layer. |
| `earth_contact_sheet` | 62% → 75% | 77% → 85% | The Earth photograph fits the capture frame. A timestamp sits above the globe. |
| `radio_absorption` | 62% → 75% | 77% → 85% | The absorption field wraps around a centered globe with an unobstructed geographic outline. |
| `fireball_archive` | 62% → 75% | 77% → 85% | The active bolide is ringed on the globe. Event count and date sit together. |
| `exoplanet_atlas` | 62% → 75% | 77% → 85% | The orbital system fits the frame with a distinct selection marker and a star readout. |
| `flyby_desk` | 62% → 75% | 77% → 85% | The approach path and encounter marker stay aligned with the date and distance. |
| `magnetometer` | 62% → 75% | 77% → 85% | Three traces and their magnetic direction indicators share a cursor. Time labels thin out as the tile narrows. |
| `earth_rotation` | 62% → 75% | 77% → 85% | The polar wobble, phase offset and day length each have their own label and scale. |
| `dart_tsunami` | 62% → 75% | 77% → 85% | The map and synchronized buoy traces share a frame. The time axis keeps both ends of the reporting window. |
| `sounding_desk` | 62% → 75% | 77% → 85% | The pressure profile, wind barbs and circular wind plot occupy separate regions. The two profile titles fit side by side. |
| `mars_relief` | 62% → 75% | 77% → 85% | The terrain model and elevation profile share a selected position. Short cross-section labels retain the coordinates. |
| `eclipse_shadow` | 62% → 75% | 77% → 85% | The shadow path stays on the globe beside the eclipse disc. Ratio and duration use separate rows when space permits. |
| `ocean_drifters` | 0% → 75% | 77% → 85% | Tracks and speed traces share a cursor. The velocity rose and the comparison charts keep independent labels. |
| `solar_butterfly` | 75% → 75% | 85% → 85% | The latitude bands use the full timeline with a visible selection line. |
| `saturn_occultation` | 75% → 75% | 85% → 85% | The rings and occultation ray fit the frame and clear cleanly on a channel switch. |
| `subsurface_lab` | 75% → 75% | 85% → 85% | The cutaway keeps the traverse marker and clears the previous tile before drawing. |

### Technical displays

| Channel key | 80×24 | 132×34 | What to look for |
| --- | ---: | ---: | --- |
| `socket_matrix` | 75% → 62% | 85% → 77% | Flow lines terminate in visible endpoints. The highlighted row aligns with the selected flow. |
| `path_prism` | 75% → 62% | 85% → 77% | The path and circular indicator share the stage when the tile is wide enough. |
| `pod_forge` | 75% → 62% | 85% → 77% | The cluster sits above the selected pod name. On the port diagram each endpoint has a separate row. |
| `lan_reef` | 75% → 62% | 85% → 77% | The 3D view and circular locator share wide tiles. Small tiles keep one legible view. |
| `trace_lab` | 75% → 62% | 85% → 77% | The whole span tree, including the final span, fits above the operation name. The bars retain their relative timing. |
| `log_radar` | 75% → 62% | 85% → 77% | Colored traces stay separated with the selected event below. |
| `bgp_storm` | 75% → 62% | 85% → 77% | The matrix and adjacent bars share the available width and leave the selection legible. |
| `patch_gravity` | 75% → 62% | 85% → 77% | The funnel fills the stage from rim to tip with the selected ring emphasized. |
| `tor_mesh` | 75% → 62% | 85% → 77% | The mesh shares wide tiles with a chord wheel. Both plots use the same selection. |
| `ct_frontier` | 75% → 62% | 85% → 77% | The pyramid fits its base and top in the frame. The selected path crosses visible layers. |
| `mempool_quarry` | 75% → 62% | 85% → 77% | The block stacks fit the available depth and keep the next-block reading in a separate band. |
| `ooni_pressure` | 75% → 62% | 85% → 77% | The columns keep a visible reference line and separate region readings. |
| `clock_orrery` | 75% → 62% | 85% → 77% | The dial stays round with the offset above it. The alternate diagram fits all thirteen cells between the borders. |
| `fleet_rack` | 75% → 62% | 85% → 77% | A fitted rack shares wide panes with a second view of the same units. |
| `eht_array` | 75% → 62% | 85% → 77% | The baseline tracks are centered under the station count with a separate scale reading. |
| `cosmic_impact` | 75% → 62% | 85% → 77% | Both the 3D shower and the 2D detector display fit above the selected station. Marker size follows the drawing scale. |
| `harbor_clockwork` | 75% → 62% | 85% → 77% | Shorelines, vessel fixes and modeled wakes use one projection. Wide tiles add a speed and course dial. AIS status stays outside the chart. |
| `grid_hum` | 75% → 62% | 85% → 77% | The frequency dial keeps its reading outside the needle sweep. A simulated signal retains its badge on short rows. |
| `gamma_lab` | 75% → 62% | 85% → 77% | The detector and exposure plate share wide tiles. The alternative dose chart keeps the full set of stations on a common scale. |
| `rf_foundry` | 75% → 62% | 85% → 77% | The waterfall uses the available stage while the tuning readout stays below it. |
| `dsn_now` | 75% → 62% | 85% → 77% | The dish array fits below the station count. Switching to the power bars keeps all eight demo dishes visible. |

### Maps and historical instruments

| Channel key | 80×24 | 132×34 | What to look for |
| --- | ---: | ---: | --- |
| `polar_ice` | 0% → 62% | 0% → 77% | The two polar maps retain their date and concentration. The history strip fits beneath them. |
| `ocean_cargo` | 0% → 62% | 0% → 77% | A ship marker, coastlines and range rings occupy the map. Course and speed use the spare column. |
| `canyon_relief` | 0% → 62% | 0% → 77% | The canyon relief and the depth transect share the same sample marker. |
| `transit_lab` | 0% → 62% | 0% → 77% | The light curve, transit disc and stacked observations share one selection. |
| `ridgecrest` | 0% → 62% | 0% → 77% | The rupture plane sits above the slip trace. Timing and depth fit into a narrow legend. |
| `solar_radio` | 0% → 62% | 0% → 77% | The spectrum has a movable frequency marker and a time trace below it. |
| `aerosol_prism` | 0% → 62% | 0% → 77% | The wavelength prism and its readings fit beside a compact comparison scale. |
| `grid_eclipse` | 0% → 62% | 0% → 77% | The grid model and hourly curves retain the selected region, hour and units. |
| `wave_spectrum` | 0% → 62% | 0% → 77% | The spectral surface has a companion frequency profile and a wave-height legend. |
| `kilauea_pressure` | 0% → 62% | 0% → 77% | The pressure surface and waveform line up with the event selection. |
| `cascadia_gps` | 0% → 62% | 0% → 77% | The station map and displacement traces share a highlighted interval. Labels fit the legend. |
| `sierra_snow` | 0% → 62% | 0% → 77% | The relief model retains site markers and a seasonal snow trace beneath it. |
| `wasp39` | 0% → 62% | 0% → 77% | The transmission spectrum retains its error bars and the measured wavelength. |
| `supernova` | 0% → 62% | 0% → 77% | The light curves retain their uncertainties and selection. Filter labels stay clear of the signal-to-noise reading. |

### Time, tracking and character effects

| Channel key | 80×24 | 132×34 | What to look for |
| --- | ---: | ---: | --- |
| `pulse_log` | 0% → 35% | 0% → 37% | A time ruler carries the event markers. An empty timeline shows no invented events. |
| `moon` | 47% → 49% | 66% → 72% | The disc stays round. Its phase and illumination sit beside it. A narrow cycle chart keeps the new and full moon labels separate. |
| `globe` | 100% → 88% | 100% → 92% | The rotating globe keeps its contact layer and fits above the contact count. |
| `code` | Text | Text | Line numbers, indents and syntax colors follow the moving focus line. |
| `hex` | Text | Text | Whole bytes sit beside their address and a color-coded strip of byte values. |
| `logs` | Text | Text | Time, severity and the message use separate columns. Longer messages shorten at the edge. |
| `passwords` | Text | Text | The stream fits full character groups and animates their brightness. |
| `randomart` | Text | Text | A centered field of symbols keeps the bright marks visible in the smallest panes. |
| `banners` | Text | Text | Block lettering scales with the available width. The subtitle appears when it fits. |
| `trees` | Text | Text | The process hierarchy preserves branch lines, indentation and a highlighted row. |
| `manuals` | Text | Text | The shortcut card keeps the key column aligned and places the most useful actions first. |
| `files` | Text | Text | The file index reserves a narrow identifier column before each path. |
| `transfers` | Text | Text | Transfer bars grow into the available width with right-aligned percentages. |
| `ascii` | Text | Text | A centered spacecraft keeps its outline, stars and exhaust in the pane. |
| `probe` | 59% → 59% | 73% → 73% | A shaded trace fits between the latest result and range. A single reading gets its own marker. |

### Archive viewers

| Channel key | 80×24 | 132×34 | What to look for |
| --- | ---: | ---: | --- |
| `gatun_replay` | 0% → 62% | 0% → 77% | A marked reservoir map shares the pane with water level and the recent change. |
| `port_flow` | 0% → 62% | 0% → 77% | Container stacks sit beside the comparison bars. Monthly history spans the bottom. |
| `rail_replay` | 0% → 62% | 0% → 77% | The route, station stops and timing trace align with the selected train. |
| `border_replay` | 0% → 62% | 0% → 77% | Three crossing series fit above one another beside a signed comparison chart. |
| `pacific_harbor` | 0% → 62% | 0% → 77% | Harbor markers stay on the relief map. Station records line up on a shared time axis. |
| `erie_replay` | 0% → 62% | 0% → 77% | Lake level traces and wind readings fit around the map and selected station. |
| `tortugas_cutaway` | 0% → 62% | 0% → 77% | The survey cutaway and cross section use the same cursor. Missing ground data stays labeled. |
| `superior_ice` | 0% → 62% | 0% → 77% | Paired lake maps retain their date labels. Two aligned histories sit beneath them. |
| `enso_replay` | 0% → 62% | 0% → 77% | The ocean section and temperature traces retain a common selection across the three seasons. |
| `carbon_helix` | 0% → 62% | 0% → 77% | The carbon spiral and seasonal chart fit above the long record. |
| `ice_core` | 0% → 62% | 0% → 77% | The color bands of the core align with the temperature and gas traces. |
| `polar_soundings` | 0% → 62% | 0% → 77% | Paired profiles share a height selector and leave space for the difference bars. |
| `gravis` | 0% → 62% | 0% → 77% | Three basin maps sit above the monthly water estimates with the selected month marked. |
| `soil_pulse` | 0% → 62% | 0% → 77% | The depth layers, moisture strip and time series share a selected sample. |
| `merced` | 0% → 62% | 0% → 77% | The river valley and gauge curves retain matching site markers and discharge units. |
| `hunga_lightning` | 0% → 62% | 0% → 77% | The two lightning maps share a time selection with the event profile below. |
| `migration_radar` | 0% → 62% | 0% → 77% | Radar stations remain visible on the map beside the two height and time plots. |
| `mars_impact` | 0% → 62% | 0% → 77% | The crater surface and transect share the selection with the seismic components. |
| `mars_weather` | 0% → 62% | 0% → 77% | The paired weather plots leave a fitted time dial with a legible local time. |
| `battery_clock` | 0% → 62% | 0% → 77% | The circular battery display preserves its tilt beside the calendar and selected interval. |
| `collision` | 0% → 62% | 0% → 77% | The mass spectrum and detector tracks share the pane. The chamber scales to the shape of the terminal cells. |
