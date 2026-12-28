<div align="center">

<h1>C Y B E R C E N T E R</h1>

<p><strong>A native HiDPI terminal control wall for Linux, macOS and Windows.</strong><br>
Keep CPU and GPU usage, your forecast and storm radar on one screen. Open any panel full screen, or switch to flight paths, satellite orbits and the rings of Saturn.<br>
Choose from <strong>224 channels</strong> across 15 topics and 70 collections. Explore <strong>16,950 selections</strong> in 145 channels. One Rust binary includes the HOLOCORE v3 engine with Kitty graphics and a Braille fallback.<br>
By <strong>ALEKSANDR ORESKIN</strong> &amp; <a href="https://cyberfracture.com"><strong>CYBERFRACTURE.COM</strong></a>.</p>

<p>
  <a href="https://github.com/masterhej/cybercenter/releases/download/v1.15.0/cybercenter-showcase.mp4"><img src="https://img.shields.io/badge/Showcase-Download_1080p_MP4-00e5a0?style=for-the-badge&amp;logo=vlcmediaplayer&amp;logoColor=0b1114" alt="Download the Cybercenter v1.15.0 showcase in 1080p"></a>
  <a href="https://github.com/masterhej/cybercenter/releases/latest"><img src="https://img.shields.io/github/v/release/masterhej/cybercenter?style=for-the-badge&amp;color=38bdf8&amp;label=Release" alt="Latest Release"></a>
  <a href="LICENSE"><img src="https://img.shields.io/badge/License-AGPL--3.0-8b5cf6?style=for-the-badge" alt="License AGPL-3.0-or-later"></a>
</p>

<p>
  <a href="https://github.com/masterhej/cybercenter/releases"><img src="https://img.shields.io/github/downloads/masterhej/cybercenter/total?label=Downloads&amp;color=2dd4bf" alt="Total Downloads"></a>
  <img src="https://img.shields.io/badge/Channels-224_Built--In-10b981" alt="224 Built-In Channels">
  <img src="https://img.shields.io/badge/Rust-1.99%2B-f97316?logo=rust&amp;logoColor=white" alt="Rust 1.99+">
  <img src="https://img.shields.io/badge/Linux-x86__64%20%7C%20aarch64-22c55e?logo=linux&amp;logoColor=white" alt="Linux x86_64 and aarch64">
  <img src="https://img.shields.io/badge/macOS-Apple_Silicon-64748b?logo=apple&amp;logoColor=white" alt="macOS Apple Silicon">
  <img src="https://img.shields.io/badge/Windows-x86__64-0ea5e9?logo=windows&amp;logoColor=white" alt="Windows x86_64">
  <a href="https://cyberfracture.com"><img src="https://img.shields.io/badge/CYBERFRACTURE.COM-111827?style=flat" alt="CYBERFRACTURE.COM"></a>
</p>

<a href="https://github.com/masterhej/cybercenter/releases/download/v1.15.0/cybercenter-showcase.mp4">
  <img src="docs/cybercenter-showcase.gif" width="100%" alt="Cybercenter v1.15.0 demo with a six-panel dashboard, CPU and GPU telemetry, a seven-day forecast, storm radar, Mars terrain, satellite tracking, Saturn’s rings and the audio analyzer">
</a>

<p>
  <strong><a href="https://github.com/masterhej/cybercenter/releases/download/v1.15.0/cybercenter-showcase.mp4">Download the full v1.15.0 showcase with sound</a></strong>
  &nbsp;·&nbsp; 62 seconds &nbsp;·&nbsp; 1080p at 30 fps &nbsp;·&nbsp; MP4, 35 MB<br>
  <sub>Recorded in demo mode at normal speed &nbsp;·&nbsp; <em>Kuiperwave (Kuiper Conflict)</em> by CYBER FRACTURE &nbsp;·&nbsp; <a href="docs/cybercenter-showcase.mp4">Repository copy</a></sub>
</p>

<p><a href="#quick-start"><strong>Quick start</strong></a> &nbsp;·&nbsp; <a href="#atlas-wave-5--currents">Currents</a> &nbsp;·&nbsp; <a href="docs/shot-control-wall.png">Home screenshot</a> &nbsp;·&nbsp; <a href="#find-a-channel">Find a channel</a> &nbsp;·&nbsp; <a href="docs/channel-index.md">All 224 channels</a> &nbsp;·&nbsp; <a href="docs/places.md">Browse places</a> &nbsp;·&nbsp; <a href="docs/channel-library.md">Customize the wall</a></p>

</div>

---

## Atlas Wave 5 — Currents

[All 224 channels](docs/channel-index.md) · [Places directory](docs/places.md) · [Display checks](docs/grid-graphics.md#catalog-display-audit) · [Latest tagged release (v1.18.1)](https://github.com/masterhej/cybercenter/releases/tag/v1.18.1)

**4 new R1 open-licence observation channels** bring Eurostat retail electricity and gas price components, quarterly European air passenger volumes, NOAA GML global methane and nitrous oxide mole fractions, and World Bank gender parity indicators for labor-force participation, schooling and parliamentary representation to the Library — bringing the total to **224 channels** across 15 topics and 70 collections. The source inspector (`X`) surfaces structured WorldData guardrails (`PERIOD`, `EDITION`, `MEASUREMENT`, `ATLAS`). Your Home layout stays the same.

[![Atlas observation channels in the Library grid](docs/shot-atlas-explorer.png)](docs/global-atlas.md#explore-the-currents-desk)

All ready-made desk presets live in the repository [`examples/`](examples/) folder. Run the new Wave 5 **Atlas Currents** preset directly from a `main` checkout:

```sh
cargo run --locked --bin cybercenter -- --demo --config examples/atlas-currents.toml
```

Use `p` to select a country, region or global record, and `V` inside an instrument to change views. [Read the guide and source decisions](docs/global-atlas.md).

### Offline presets

Presets are stored in [`examples/`](examples/) (kept out of release downloads so GitHub Releases contain only binaries, packages and `SHA256SUMS`). Each preset has its own configuration. Demo mode uses a fixed starting date for Daylight.

| Preset | What to try | Launch offline |
| --- | --- | --- |
| [Atlas Currents](examples/atlas-currents.toml) · 1 desk | Open **Currents** for European retail electricity and gas price components, quarterly air passenger volumes, global methane/nitrous oxide mole fractions and gender parity across labor, schooling and parliaments. | `cybercenter --demo --config examples/atlas-currents.toml` |
| [Atlas Pulse](examples/atlas-pulse.toml) · 2 desks | Open **Planetary pulse** for HadCRUT5/NOAA/GISTEMP temperature benchmarks, NOAA AGGI radiative forcing, NSIDC sea ice extent and Station ALOHA seawater pH, or **Transition & people** for European renewable shares, municipal waste, R&D intensity, US firm dynamics, health spending and demographic transition. | `cybercenter --demo --config examples/atlas-pulse.toml` |
| [Atlas Horizons](examples/atlas-horizons.toml) · 2 desks | Open **Planet records** for ocean heat, glacier mass, snow cover, Common Era reconstructions and deep-time benthic records, or **Prices, living & glaciers** for HICP inflation, PPP price levels, overcrowding, green-sector FTE and cultural employment. | `cybercenter --demo --config examples/atlas-horizons.toml` |
| [Atlas Explorer](examples/atlas-explorer.toml) · 5 desks | Open **Across the atlas** to compare the two detectors in Merger Waves or view a year of daylight. | `cybercenter --demo --config examples/atlas-explorer.toml` |
| [Global Atlas](examples/global-atlas.toml) · 4 desks | Open **Ocean, stars and climate** to explore a Pacific survey and infrared spectra. | `cybercenter --demo --config examples/global-atlas.toml` |
| [Field Records](examples/field-records.toml) · 6 desks | Open **Field instruments** to follow a wave from a buoy to a coastal gauge. | `cybercenter --demo --config examples/field-records.toml` |

## Quick Start

Run `cybercenter --demo` for an offline tour or `cybercenter` for your usual dashboard. Press `H` for Home. Use `WASD` to highlight **System Telemetry** or **Weather Radar** and press `Enter` to engage it. Press `Enter` again for fullscreen and `Esc` to return. Press `Z` for the selected channel’s controls and `Q` twice to quit.

Use `/` to [search channels](#find-a-channel) or `p` to [choose a place](#find-a-place). Press `X` to check the source and observation time. If your terminal has trouble with graphics, try `cybercenter --ascii`.

> [!IMPORTANT]
> Upgrading from an unversioned, v1 or v2 installed config? The first normal launch saves a backup as `config.toml.bak` and **replaces all old dashboards, per-widget settings and channel enablement** with the new defaults. Global preferences carry over. Version 3 configs keep their desks. To try the Library separately, pass `--config config.example.toml`. Saved edits go to the selected file. See [how upgrades work](docs/channel-library.md#configuration-and-upgrades).

### One-Command Install (Linux, macOS & Windows)

Downloads the matching binary from [**GitHub Releases**](https://github.com/masterhej/cybercenter/releases/latest), verifies its SHA-256 checksum, and installs `cybercenter` onto your `PATH`:

```bash
# Linux (x86_64 / aarch64) & macOS (Apple Silicon)
curl -fsSL https://raw.githubusercontent.com/masterhej/cybercenter/main/install.sh | sh
```

```powershell
# Windows (x86_64 PowerShell)
irm https://raw.githubusercontent.com/masterhej/cybercenter/main/install.ps1 | iex
```

- **Windows portable ZIP (no install):** extract [cybercenter-x86_64-pc-windows-msvc.zip](https://github.com/masterhej/cybercenter/releases/download/v1.18.1/cybercenter-x86_64-pc-windows-msvc.zip) and run `.\cybercenter.exe --demo`.
- **Native Linux Distro Packages (`x86_64` & `aarch64` — swap `x86_64`/`amd64` for `aarch64`/`arm64` on ARM64):**

```bash
# Arch Linux (.pkg.tar.zst)
curl -fLO https://github.com/masterhej/cybercenter/releases/download/v1.18.1/cybercenter-1.18.1-1-x86_64.pkg.tar.zst && sudo pacman -U cybercenter-1.18.1-1-x86_64.pkg.tar.zst

# Debian / Ubuntu (.deb)
curl -fLO https://github.com/masterhej/cybercenter/releases/download/v1.18.1/cybercenter_1.18.1_amd64.deb && sudo apt install ./cybercenter_1.18.1_amd64.deb

# Alpine Linux (.apk — compatible with apk 2.x and 3.x)
curl -fLO https://github.com/masterhej/cybercenter/releases/download/v1.18.1/cybercenter-1.18.1-r0-x86_64.apk && sudo apk add --allow-untrusted ./cybercenter-1.18.1-r0-x86_64.apk
```

### Build from Source (Rust 1.99+, Linux, macOS & Windows)

CyberCenter pulls its shared catalog manifests, vector map assets, offline scientific/economic fixtures, normalized models, and all 54 live/local data providers directly from [`masterhej/worlddata`](https://github.com/masterhej/worlddata) (`MIT OR Apache-2.0`) via Cargo:

```bash
git clone https://github.com/masterhej/cybercenter.git
cd cybercenter
cargo build --locked --release
./target/release/cybercenter
```

For a smaller local test build on Linux or macOS, run `CARGO_INCREMENTAL=0 CARGO_PROFILE_TEST_DEBUG=0 cargo test --locked --all-targets`. This skips incremental caches and debug symbols for that run. `cargo clean --profile dev` clears development and test outputs in this checkout. A copy installed in `~/.local/bin` stays available.

### Launch Modes & Ready-Made Observatory Desks

```bash
cybercenter                                         # Live mode (keyless global feeds + host telemetry + audio)
cybercenter --demo                                  # 100% offline deterministic showcase (zero network)
cybercenter --theme amber_crt --layout command_grid # Choose phosphor theme & desk layout
cybercenter --fps 60                                # Target 1..60 FPS (default 30)
cybercenter --ascii                                 # Strict 7-bit ASCII / universal terminal fallback
cybercenter --emit-host-json                        # Emit one NDJSON telemetry line for SSH Fleet Rack piping
CYBERCENTER_KITTY_ZLIB=1 cybercenter                # Compressed Kitty Direct graphics over slow SSH
```

Launch any dedicated single-observatory or research desk directly (swap `--demo` for `--live` on live feeds):

| Desk Config | What It Opens |
| --- | --- |
| [`examples/field-records.toml`](examples/field-records.toml) | Six desks of measurements, from wave direction and fault geometry to power generation and trade |
| [`examples/global-atlas.toml`](examples/global-atlas.toml) | Four desks of country statistics, climate, ocean surveys, stellar spectra and weather |
| [`examples/water-atlas.toml`](examples/water-atlas.toml) | Six desks covering Lake Erie, world rivers, the Rhine, monthly and quarterly port traffic and ocean drifters. Switch with `[` and `]`. |
| [`examples/rd6-rebuilt-archives.toml`](examples/rd6-rebuilt-archives.toml) | Press `]` to move from Coral Thermal Memory to Ethanol Flow and Stock, then Real GDP Expenditure. [Controls and data notes](docs/observatories.md#coral-fuel-and-gdp) |
| [`examples/reef-atlas.toml`](examples/reef-atlas.toml) | Compare six coral regions on one date. Press `]` to zoom in on the Great Barrier Reef and the Coral Sea. |
| [`examples/ethanol-districts.toml`](examples/ethanol-districts.toml) | View the US total and all five fuel supply districts on the same Friday. |
| [`examples/swot-water.toml`](examples/swot-water.toml) | **SWOT Water Levels** starts on Lake Victoria. Press `p` for other lakes and rivers. |
| [`examples/mars-relief-desk.toml`](examples/mars-relief-desk.toml) | NASA MGS MOLA 16-ppd **Mars 3D Relief** (`Olympus Mons` & `Hebes Chasma`) |
| [`examples/eclipse-desk.toml`](examples/eclipse-desk.toml) | NASA GSFC **Solar Eclipse Shadow** (`2027-08-02 Total` & `2027-02-06 Annular`) |
| [`examples/dart-desk.toml`](examples/dart-desk.toml) | **DART Tsunami** with eleven regional buoy groups and the March 2011 Tōhoku event |
| [`examples/sounding-desk.toml`](examples/sounding-desk.toml) | **Radiosonde** Skew-T profiles, wind barbs and 3D wind spirals across 15 regional groups |
| [`examples/drifter-desk.toml`](examples/drifter-desk.toml) | NOAA AOML **Global Ocean Drifters** (53 live regions and the 2012 Atlantic eddy) |
| [`examples/flyby-desk.toml`](examples/flyby-desk.toml) | NASA/JPL **Asteroid Flyby** 3D NEO Corridor + Apophis 2029 reference |
| [`examples/magnetometer-desk.toml`](examples/magnetometer-desk.toml) | **Magnetometers** with five USGS station groups, 3D hodogram and rate of magnetic change |
| [`examples/earth-rotation-desk.toml`](examples/earth-rotation-desk.toml) | USNO/IERS Bulletin A **Earth Rotation** (polar wobble gimbal & 3D Chandler helix) |
| [`examples/aurora-desk.toml`](examples/aurora-desk.toml) | NOAA SWPC **OVATION Auroral Oval** dual-pole observatory |
| [`examples/earth-contact-desk.toml`](examples/earth-contact-desk.toml) | NASA DSCOVR **Earth L1 EPIC** sunlit full-disc photography & timelapse |
| [`examples/radio-desk.toml`](examples/radio-desk.toml) | NOAA SWPC **D-RAP HF Radio Absorption** 3D ionosphere & propagation rail |
| [`examples/fireball-desk.toml`](examples/fireball-desk.toml) | NASA/JPL **CNEOS Bolides** 3D airburst archive (Chelyabinsk & global meteors) |
| [`examples/exoplanet-desk.toml`](examples/exoplanet-desk.toml) | NASA **Exoplanet Atlas** habitable-zone & 3D galactic star map |
| [`examples/solar-butterfly-desk.toml`](examples/solar-butterfly-desk.toml) | NASA Marshall **Solar Butterfly** 140-year sunspot spectrogram & 3D Solar Magnetic Dynamo |
| [`examples/saturn-occultation-desk.toml`](examples/saturn-occultation-desk.toml) | Cassini UVIS **Saturn Rings** 3D optical-depth ring system & EUV occultation laser |
| [`examples/subsurface-lab.toml`](examples/subsurface-lab.toml) | Mars Perseverance **RIMFAX Jezero GPR** 3D trench & **Apollo 15/17** lunar thermal boreholes |
| [`examples/ocean-cargo.toml`](examples/ocean-cargo.toml) | **Ocean Cargo Radar** with eight live AIS sectors and 32 US replays |
| [`examples/canyon-relief.toml`](examples/canyon-relief.toml) | **Seafloor Canyon Atlas** with 18 NOAA ETOPO terrain windows |
| [`examples/polar-ice-desk.toml`](examples/polar-ice-desk.toml) | NOAA/NSIDC **Polar Ice Observatory** (paired Arctic & Antarctic 25 km concentration + seasonal extent bands) |
| [`examples/ridgecrest.toml`](examples/ridgecrest.toml) | **Earthquake Rupture Replay** with 27 USGS finite-fault models and first-week catalogs |
| [`examples/transit-lab.toml`](examples/transit-lab.toml) | NASA Kepler **Transit Lab** (Q2 DR25 phase-folded light curves, event waterfall & transit optic) |
| [`examples/whodis-desk.toml`](examples/whodis-desk.toml) | **Whodis v2.6.0** Domain, IP, CIDR & ASN Investigation Deck (`Schema v6`, 4×4 Hardening Matrix & Pivot Graph) |
| [`examples/harbor-basin.toml`](examples/harbor-basin.toml) | **Harbor Basin** with Finnish and Norwegian AIS and a Kelvin wake model |
| [`examples/solar-radio.toml`](examples/solar-radio.toml) | NASA Wind/WAVES RAD2 **Solar Radio Replay** (May 2024 G5 3D spectrogram & cross-sections) |
| [`examples/aerosol-prism.toml`](examples/aerosol-prism.toml) | NASA AERONET V3 **Aerosol Prism** (5-band 340–1020 nm 3D optical bench & dispersion prism) |
| [`examples/grid-eclipse.toml`](examples/grid-eclipse.toml) | **Eclipse Grid Replay** covers the April 2024 eclipse at six US grid operators |
| [`examples/wave-spectrum.toml`](examples/wave-spectrum.toml) | **Wave Spectrum Replay** with paired wind-wave and swell records from 24 NDBC buoys |
| [`examples/kilauea-pressure.toml`](examples/kilauea-pressure.toml) | **Volcano Infrasound** compares pressure recordings from Hawaiʻi and Alaska |
| [`examples/cascadia-gps.toml`](examples/cascadia-gps.toml) | **GPS Displacement Replay** with 13 groups of four stations each |
| [`examples/sierra-snow.toml`](examples/sierra-snow.toml) | **Snowpack Replay** with USGS 3DEP terrain and 56 USDA SNOTEL stations |
| [`examples/wasp39.toml`](examples/wasp39.toml) | JWST NIRISS + Hubble WFC3 **WASP-39b Transmission Desk** (3D native-bin rails, error crosses & magnifier) |
| [`examples/supernova.toml`](examples/supernova.toml) | Palomar ZTF Type Ia DR1 **Supernova Color Replay** (3D signed `g/r/i` photometry chamber & S/N mode) |
| [`examples/research-wall.toml`](examples/research-wall.toml) | Two-desk 12-widget **HOLOCORE GPU Research Wall** (`[` / `]` flips desks) |

> [!TIP]
> **HiDPI GPU Graphics** activate automatically in **Ghostty 1.4+, Kitty, WezTerm, and Konsole** (hardlink-`mmap` POSIX `/dev/shm` locally; direct streaming over SSH & Windows WezTerm) with automatic razor-sharp 2×4 Braille/half-block fallback in Windows Terminal, `tmux`, or any terminal (`CYBERCENTER_GPU=0` forces Unicode fallback).
> **Desktop Audio Loopback:** Linux captures desktop output automatically via PipeWire/PulseAudio monitors; on **macOS** install [BlackHole 2ch](https://existential.audio/blackhole/) (or Loopback/Soundflower); on **Windows** enable Stereo Mix or VB-Cable/Voicemeeter.

---

## Find a channel

Press `/`, type `ship` and press **Enter**. The wall switches to **Ocean Cargo Radar**, **Harbor Basin** and **Freight Modes**. You can also open **Shipping** under **Ocean** or **Logistics**. Both paths use the same channels, so a vessel filter you set in Ocean stays in place when you arrive through Logistics.

| Browse the library | Open the whole collection |
| :---: | :---: |
| [![Channel Library showing the Shipping collection and its three channels](docs/shot-channel-library.png)](docs/shot-channel-library.png) | [![Ocean / Shipping with Ocean Cargo Radar, Harbor Basin and Freight Modes](docs/shot-shipping.png)](docs/shot-shipping.png) |

- **Browse** with `\` or click the menu in the top bar. Use the arrows to explore a topic. Choose **Overview** for a selection across its collections, **All in topic** for every channel, or a collection for a dedicated wall.
- **Search** with `/`. Switch between **Explore**, **Channels A–Z** and **Favorites** with Left and Right. Try `ais`, `cpu`, `logistics shipping` or `ocean_cargo`. Press `*` on a channel to favorite it.
- **Make it yours** with `R`. Replace a Home slot or save an independent copy of a collection. Press `H` for Home and `Backspace` for the previous wall.
- **See the whole wall** with `V` to cycle to Command Grid. Each instrument keeps its plot or character effect as the panes shrink. See the [grid graphics guide](docs/grid-graphics.md) for the per-channel review, terminal modes and smallest supported sizes.

Try `ports` for **Canals & Locks Replay** and **Port Container Flow**, available under both Ocean and Logistics. Search `cern` for **Collision Spectrum** or `bird migration` for **Night Migration Radar**. The [archive viewer guide](docs/observatories.md) covers presets, data and controls.

See the [complete channel index](docs/channel-index.md) and the [Library guide](docs/channel-library.md) for navigation, upgrades and how to add channels.

### Explore the global atlas

Open `World & Society`, `Transition & People` or `Cities & Daily Life` to compare 238 annual indicators, including jobs, education, health spending, demographics and trade. Search `Country Climate` for 125 years of monthly records, `Ocean Sections` to follow a survey across the Pacific, or `Stellar Spectra` to explore Spitzer’s infrared observations. The [four example desks](examples/global-atlas.toml) cover twenty atlas channels and Weather. See the [atlas guide](docs/global-atlas.md) for controls and coverage.

[![Stellar spectra, Pacific oxygen, country climate, cloud layers, trade and education in one grid](docs/shot-atlas-observations.png)](docs/global-atlas.md)

### Follow a measurement

Open **Rivers, Lakes & Coasts** and try **Pacific Wavefront**. Select an offshore buoy with `p`, move along the record with `A/D`, then choose a coastal gauge. The cursor follows the same event time to the nearest sample. Press `V` to align the measured level, fitted tide and residual. Use `X` for the station and processing notes.

The [six field desks](examples/field-records.toml) bring together 36 channels. Try `cybercenter --demo --config examples/field-records.toml` from the checkout and switch desks with `[` and `]`. Selecting a place saves it in the active configuration. Use a copy for edits. See the [field guide](docs/global-atlas.md#field-records) for the controls and data coverage.

[![Wave Compass, Fault Geometry, Radar Displacement, Canyon Current, Grid Week and Pacific Wavefront](docs/shot-field-records.png)](docs/shot-field-records.png)

## Find a place

Press lowercase **`p`** on a wall or inside an instrument. **Tab** switches between one channel and all places. Search for a name, station ID or topic. Try `Rhine`, `ports Rotterdam` or `shipping Bergen`. Add `live` or `archive` to filter. The preview uses local data. **Enter** saves the location and **Esc** backs out.

| Look around Lake Erie | Save a six-channel desk |
| --- | --- |
| [![Nearby gauges, ice, satellite passes and shipping around Lake Erie](docs/shot-places.png)](docs/shot-places.png) | [![Lake Erie Command Grid with ice, storm, satellite, traffic, river and lock observations](docs/shot-erie-desk.png)](docs/shot-erie-desk.png) |

1. Search `Lake Erie`. Press **F2** for nearby places. Type `river` to find gauges and replays by distance. Press F2 again to return.
2. Mark each place you want with **F3**. Use `Ctrl+U` to clear the search and keep your marks.
3. Press **Enter** to review the desk, give it a name and press **Enter** to save. You can compare several sites on the same channel. Your Home layout stays intact.

The [Places directory](docs/places.md) has **16,950 selections in 145 channels**. A selection can be a station, an array or an entire region. Search `Puerto Rico coral` for the reef calendars, `Iowa ethanol` for the Midwest supply district or `Fiji drifters` for buoy tracks across the date line.

Browse [all locations and sources](docs/places.md) and [coverage and data quality](docs/location-sources.md). The [source index](docs/feed-survey.csv) connects 6,062 links to the channels that use them. The [source review](docs/source-decisions.md) explains the decisions for all 64 proposals and the atlas follow-ups.

## High-Resolution Gallery (HOLOCORE v3 GPU)

| Explore topics and preview channels in the Library | `SYSTEM TELEMETRY` — Beyond-`btop` Hardware Overview |
| :---: | :---: |
| [<img src="docs/shot-explore.png" alt="Browse topics and collections in the Channel Library with a Weather preview">](docs/shot-explore.png) | [<img src="docs/shot-system-telemetry.png" alt="Cybercenter System Telemetry Overview showing CPU utilization, 12-core blade matrix, segmented memory, PSI stall time, GPU load/VRAM/power, thermals, and mirrored Network and Disk I/O streams">](docs/shot-system-telemetry.png) |
| **`WEATHER` — Live Multi-City Conditions & 7-Day Forecast** | **`WEATHER RADAR` — 2D Mercator Doppler & Hurricane PIP** |
| [<img src="docs/shot-weather.png" alt="Cybercenter Weather showing multi-city live conditions, wind, humidity, pixel-art sky icons, and 7-day high/low temperature forecast graph">](docs/shot-weather.png) | [<img src="docs/shot-weather-radar.png" alt="Cybercenter Weather Radar 2D Mercator Doppler hurricane tracking with forecast cone, coastal landmarks, and Orbital Hurricane PIP">](docs/shot-weather-radar.png) |
| **`ORBITAL OBJECTS` — Live SGP4 3D Earth & SAT RECON** | **`PLASMA` — Volumetric HDR GPU Shader Field** |
| [<img src="docs/shot-orbital.png" alt="Cybercenter Orbital Objects tracking live SGP4 satellite ground tracks over a 3D Earth with wireframe SAT RECON spacecraft dossier">](docs/shot-orbital.png) | [<img src="docs/shot-plasma.png" alt="Cybercenter Plasma volumetric HDR Aurora GPU interference shader field">](docs/shot-plasma.png) |
| **`MARS MOLA 3D` — Hebes Chasma Cutaway & Transect** | **`SATURN RINGS 3D` — Cassini UVIS & EUV Laser** |
| [<img src="docs/shot-mars-mola.png" alt="Cybercenter NASA MOLA 3D Mars Relief cutaway geological block of Hebes Chasma with glowing laser transect and synchronized cross-section">](docs/shot-mars-mola.png) | [<img src="docs/shot-saturn-rings.png" alt="Cybercenter Cassini UVIS 3D banded Saturn with translucent optical-depth ring system and glowing EUV occultation laser">](docs/shot-saturn-rings.png) |

---

## Core Architecture

| Pillar | What Cybercenter Ships |
| --- | --- |
| **HOLOCORE v3 HiDPI GPU Engine** | Multi-threaded worker pool + **AVX2 / NEON / SWAR** RGBA32 renderer with unified 12 MiB LRU backdrop caching and persistent hardlink-`mmap` Linux/macOS SHM flush — delivering **236–1,052+ FPS** on flagship 3D planetary/geophysical scenes (`0.95 ms` Radiosonde, `1.11 ms` DART, `2.50 ms` Mars 3D, `4.24 ms` Solar Eclipse at 160×50) with pure `theme::pal()` shading across all 5 phosphor themes. |
| **Zero-Key Live Global Feeds** | Works immediately on first run with 30+ real public keyless APIs across NASA, NOAA, USGS, USNO/IERS, CelesTrak, OpenSky/`adsb.lol`, RainViewer, NetAPI, SANS ISC, Yahoo Finance, Open-Meteo, NESO, and U.S. Treasury — plus honest missing-data gap handling and deterministic offline `--demo` mode with verified zero network syscalls. |
| **Beyond-`btop` 6-Page Telemetry** | Dedicated `Overview`, `Cores`, `Memory`, `GPU` (Linux AMD/Intel `drm`/`hwmon` + NVIDIA `nvidia-smi`; macOS Apple Silicon/discrete `IOAccelerator`; Windows display registry + `nvidia-smi`), `Net & I/O`, and interactive sortable `Tasks` via native OS APIs (`procfs`, Mach/`sysctl`/`libproc`, Win32/NT). |
| **Real-Time Audio DSP Deck** | Native PipeWire/PulseAudio (Linux), Core Audio (macOS), and WASAPI (Windows) capture driving a 7-mode analyzer (`Waveform`, `512-pt FFT`, `L×R XY Phase Goniometer`, `64-Band HDR Waterfall`, `360° Polar Radar`, `Dual VU+RTA`, `3D Wave Terrain`) plus cross-channel audio reactivity. |
| **Two-Stage WASD Focus & Pluggable Top Bar** | Left-hand `WASD` + arrow navigation with clean `Mainframe → Widget → Fullscreen` engagement (`E`/`Enter`, `Esc`), click-to-lock target tracking across every touring channel, and a flush 1-row HOLOCORE Top Bar with an optional vendor-neutral local **Usage HUD** (off by default; bring your own JSON snapshot or local script). |
| **BLACK BOX DVR · SYNAPSE LENS · Optical Post-FX** | `Ctrl+R` opens an in-memory 32 MiB byte-accounted **Chrono-DVR** ring to scrub/replay snapshots and export compressed `CCR1` cassettes; **SYNAPSE LENS** links clicked/selected IPs, ASNs, prefixes, PIDs, domains, and MMSIs across panes (`Shift+Y` OSC-52 copies safe read-only commands); opt-in **P31 CRT Phosphor Afterglow** (`Shift+P`) & **2.5× Optical Focus Loupe** (`Shift+L`). |
| **One Native Binary, Zero Bloat** | Single stripped static Linux `musl`, native macOS ARM64 Mach-O, or native Windows x64 PE executable with all 224 channels and their embedded archives — zero runtime dependencies, zero telemetry, private `0600`/user-ACL credential storage, and custom desks with 1–256 slots. |

---

## All 224 Built-In Channels

All 224 channels are available on first launch. Home starts with six. The [directory index](docs/channel-index.md) lists every topic, collection and shared path. The tables below describe the instruments by area of interest.

### Atlas Wave 5 — Currents *(4)*

| Area | Channels |
| --- | --- |
| Energy, aviation & representation | [Retail Energy Prices, Air Passenger Volume, Gender Parity Atlas](docs/global-atlas.md#explore-the-currents-desk) |
| Planetary atmosphere | [Methane & Nitrous Oxide](docs/global-atlas.md#explore-the-currents-desk) |

### Atlas Wave 4 — Planetary Pulse *(10)*

| Area | Channels |
| --- | --- |
| Planetary benchmarks | [Temp Benchmarks, GHG Radiative Forcing, Sea Ice Extent Index, Ocean Chemistry & pH](docs/global-atlas.md#explore-the-two-pulse-desks) |
| Transition, firms & health | [Renewable Energy Shares, Municipal Waste, R&D Intensity, US Business Dynamics, Health Spending, Demographic Transition](docs/global-atlas.md#explore-the-two-pulse-desks) |

### Atlas Horizons *(10)*

| Area | Channels |
| --- | --- |
| Planet records & deep time | [Ocean Heat & Salt, Global Glacier Mass, Snow Cover, Common Era Climate, Deep Time Oceans](src/providers/fixtures/observations/README.md#planet-records-and-deep-time) |
| Prices, housing & work | [Consumer Prices, Price Levels & PPP, Housing Space, Green Economy, Cultural Work](src/providers/fixtures/observations/README.md#prices-housing-and-work) |

### Atlas Explorer *(28)*

| Area | Channels |
| --- | --- |
| Light and signals | [Daylight, Merger Waves, Atomic Lines](docs/global-atlas.md#explore-the-five-new-desks) |
| Water and ice | [Groundwater, Glacier Balance, Pacific Bands, Ocean Production, Sinking Particles](src/providers/fixtures/observations/README.md#water-ice-and-ocean-biology) |
| Travel and daily life | [Guest Nights, Rail Volumes, Travel Modes, Freight Modes, Home Heating, Material Cycles](src/providers/fixtures/observations/README.md#europe-and-the-world) |
| Cities and services | [Population Flows, City Growth, Safe Water, Nutrition, Digital Access](docs/global-atlas.md#compare-economies) |
| Income and trade | [Income Shares, Bank Access, Public Finance, Income & Reserves, Goods Trade](docs/global-atlas.md#compare-economies) |
| Energy and materials | [Energy Balance, Resource Rents, Farm Inputs, Commodity Prices](docs/global-atlas.md#explore-the-five-new-desks) |

### Interactive archive viewers *(81)*

| Area | Channels |
| --- | --- |
| People & services | [Population Atlas, Basic Services, Health Atlas](docs/global-atlas.md#compare-economies) |
| Work & education | [Employment, Education, Research & Innovation](docs/global-atlas.md#compare-economies) |
| Land & resources | [Land and Food, Freshwater Use, Energy Mix, Fisheries, Emissions Atlas](docs/global-atlas.md#compare-economies) |
| Economy & transport | [National Accounts, Trade & Investment, Transport Atlas](docs/global-atlas.md#compare-economies) |
| Ocean and space observations | [Ocean Sections, Stellar Spectra](docs/global-atlas.md#explore-ocean-sections-and-stellar-spectra) |
| Monthly records | [Temperature Record, Country Climate, Sea Level Record, Sunspot Cycle](docs/global-atlas.md#read-a-monthly-record) |
| Field instruments | [Wave Compass, Fault Geometry, Radar Displacement, Canyon Current, Grid Week, Pacific Wavefront](docs/global-atlas.md#field-records) |
| Lakes and rivers | [Potomac Gauges, Waterway Levels, River Seasons, Lake Seasons, Canadian Snow, Island Soil](docs/global-atlas.md#field-records) |
| Oceans and life | [Argo Profiles, Byron Spectra, Reef Heat, Coastal History, Migration Seasons, Atlantic Carbon](docs/global-atlas.md#field-records) |
| Weather and climate | [Weather Diary, Upper Winds, Smoke Spectra, Polar Chronology, Climate Assessment, Zenith Delay](docs/global-atlas.md#field-records) |
| Transport and travel | [Finnish Ports, Port Partners, Barge Passages, Rail Recovery, Border Calendar, International Tourism](docs/global-atlas.md#field-records) |
| Geophysics and production | [Pavlof Array, Station Motion, Pacific Magnetics, Stellar Standards, Crop Harvest, State Output](docs/global-atlas.md#field-records) |
| Coral, fuel and GDP | [Coral Thermal Memory, Ethanol Flow and Stock, Real GDP Expenditure](docs/observatories.md#coral-fuel-and-gdp) |
| Transport and electricity | [Canals & Locks Replay, Port Container Flow, Passenger Rail Replay, Border Crossings, Regional Battery Clock](docs/observatories.md#transport-and-electricity) |
| Water, terrain and ice | [SWOT Water Levels, Pacific Harbor Replay, Great Lakes Storm Replay, Great Lakes Ice, Coastal Lidar Cutaway, River Valley Replay, Gravity Water Atlas, Soil Pulse](docs/observatories.md#water-terrain-and-ice) |
| Climate, storms and migration | [El Niño Thermal Replay, Carbon Helix, Polar Ice Cores, Ozone Soundings, Hunga Lightning Replay, Night Migration Radar](docs/observatories.md#climate-storms-and-migration) |
| Mars and particle physics | [Mars Impact Replay, Jezero Weather, Collision Spectrum](docs/observatories.md#mars-and-particle-physics) |

### Earth, Ocean & Atmosphere Observatories *(27)*

| Channel | Key Features & Interactive Views (`A`/`D` · `W`/`S` · `F` · `T` · Drag 3D) |
| --- | --- |
| **Mars MOLA 3D** | Authentic NASA MGS MOLA 16-ppd laser altimetry (`Olympus Mons` +21.2 km, `Hebes Chasma` −5.1 km). Drag-orbit cutaway **3D Relief** diorama block with synchronized laser transect + profile, **Topo Contour** hillshaded map with HUD landmark badges, and **Transect Lab** E–W / N–S slices (`F` switches site / MOLA shot-density mode). |
| **Solar Eclipse** | Fred Espenak / NASA GSFC central-line ephemeris (`2027-08-02 Total 6m23s`, `2027-02-06 Annular 7m51s`, `2024-04-08 Total 4m28s`) with live `T-Nd` countdown. Drag-orbit **3D Umbra Globe** + volumetric dipole Solar Corona & Diamond-Ring / Annular Ring-of-Fire optical simulator, **Path Corridor** regional ground track, and **Eclipse Optics** duration/altitude/width bench. |
| **DART Tsunami** | Eleven trios of live NOAA NDBC pressure stations with tidal detrending where coverage allows. Press `F` to compare the Tōhoku reference. |
| **Radiosonde** | Iowa Environmental Mesonet balloon profiles at 00/12 UTC, 51 stations in 15 groups and a NOAA IGRA June 2021 Pacific Northwest reference. |
| **Ocean Drifters** | Choose among 53 regions, from Cape Hatteras to the Tasman Sea. One NOAA AOML Iridium SBD download supplies the nearest qualifying buoy tracks for every panel. Switch between **Current Tracks**, **3D Ocean Globe** and **Velocity Roses**. Cycle through the buoys with `F` to reach the **2012 North Atlantic** reference. There, `V` compares the drifters with NOAA satellite altimetry. |
| **Weather Radar** | Live tropical cyclones & Doppler precipitation (RainViewer tiles decoded in pure Rust + NOAA NHC + NASA EONET + GDACS + Open-Meteo). Edge-to-edge **2D Radar** across 6 projections (`Mercator`, `Equirect`, `Ortho 3D`, `Azimuthal`, `Mollweide`, `Sinusoidal`) and drag-orbit **3D Globe** with Coriolis spiral rainbands, forecast cones, landmarks, and Orbital Hurricane PIP. |
| **Seismology** | 5 categories (`ALL`, `QUAKES`, `VOLCANO`, `SUBSEA`, `PLATES`) combining USGS earthquakes, NASA EONET, USGS HANS, GDACS, and 1,582 embedded **PB2002** tectonic plate boundaries (`SUB`/`DIV`/`TRF`) on a drag-orbit 3D globe with P/S-wave shockwaves, 3D volcanic caldera cones, abyssal ROV sonar vents, and category-specific Orbital PIPs. |
| **Weather** | Current conditions and seven-day forecast cards. Press `V` for a [48-hour forecast](docs/global-atlas.md#follow-the-next-48-hours) with temperature, precipitation, wind, gusts and UV. Use `+/-` for cloud layers, humidity, visibility, dew point and pressure. |
| **Coastal Signal** | Observed and predicted water levels at 180 NOAA, Norwegian and Queensland gauges. The Australian prediction series stops at the last published time. |
| **Wave Watch** | Significant wave height, dominant period and incoming direction from 112 NOAA NDBC reporting buoys. |
| **River Gauges & Lakes** | A day of water level or discharge at 501 stations across [12 networks](docs/location-sources.md#river-gauges-and-lakes). Each gauge identifies its units, including lake elevations, rated flow and missing measurements. |
| **Air Quality** | Open-Meteo / CAMS ENSEMBLE current & 48h US AQI, PM2.5, and PM10 multi-city comparison. |
| **Grid Pulse** | Great Britain generation mix and carbon intensity, 17 regional consumption forecasts from NESO, and intensity forecasts for the two Danish electricity zones from Energinet. |
| **Subsurface Lab** | Dual-world (`F` toggle) subsurface observatory: Mars 2020 Perseverance **RIMFAX Sol 909 Jezero Crater** 3D cutaway GPR trench + rover radar cone & **Apollo 15/17 1973** lunar borehole thermal shafts. |
| **Harbor Basin** | Commercial AIS coverage in 16 areas across Finland and Norway. Inspect ship positions and headings or switch to the modeled Kelvin wakes. The default demo includes illustrative quay visits. |
| **Gamma Lab** | Hourly ambient gamma dose rates (μSv/h). Choose Germany, its 16 states or 1,561 BfS stations, or select Hong Kong for 12 provisional totals from the Hong Kong Observatory. |
| **Grid Hum ENF** | Zero-network pure-Rust Goertzel **50/60 Hz Electrical Network Frequency** resonator (live mic/audio or synthetic grid load; `F` switches 50/60 Hz) with phasor synchroscope spiral & inertia pendulum. |
| **Ocean Cargo Radar** | Eight live sectors using Norwegian Kystverket and Finnish Fintraffic AIS. 32 US sector replays use January and July 2025 NOAA records. Inspect tracks over the shipping lanes or open the roster. |
| **Seafloor Canyon Atlas** | Explore 18 submarine canyons on 3D terrain from NOAA ETOPO 2022 and read elevations along a transect. |
| **Polar Ice** | **NOAA/NSIDC Sea Ice Index v4** paired oblique Arctic & Antarctic 25 km concentration plates, 15% ice threshold & pole-hole hatching, seasonal daily extent vs 1981–2010 10th–90th percentile bands, and Sep-16 / anomaly comparison. |
| **Earthquake Rupture Replay** | Explore 27 USGS single-plane slip models in 3D, with source-time histories and first-week earthquake catalogs. Ridgecrest opens first. |
| **Aerosol Prism** | AERONET Version 3 Level 2.0 direct-sun optical depth across ten sites on six continents. Rotate the five-band optical bench and prism. |
| **Eclipse Grid Replay** | Compare hourly EIA-930 generation, demand and interchange at six US grid operators during the 8 April 2024 eclipse and a week earlier. |
| **Wave Spectrum Replay** | A 3D waterfall of 46 irregularly spaced spectral density bins. Compare wind waves with longer-period swell at 24 NDBC stations. |
| **Volcano Infrasound** | Paired pressure records from Kīlauea in Hawaiʻi and Shishaldin, Great Sitkin and Pavlof in Alaska. |
| **GPS Displacement Replay** | Daily Nevada Geodetic Laboratory position changes and reported uncertainties at 52 stations across 13 North American regions in 1999. |
| **Snowpack Replay** | Compare snow depth and water equivalent over USGS 3DEP relief for water years 2022 and 2023. Four SNOTEL sites per region. |

### Space, Solar, Orbital, RF & Deep-Space Observatories *(23)*

| Channel | Key Features & Interactive Views |
| --- | --- |
| **Global Tracking** | Multi-layer 3D orthographic aggregate Earth combining live orbital satellites, global air traffic, and threat trajectories. |
| **Orbital Objects** | Live CelesTrak GP elements propagated locally via **SGP4** over a rotating 3D Earth with pass radar, target dwell lock, and animated **Tactical SAT RECON** 3D spacecraft dossier. |
| **Air Traffic** | Live OpenSky + automatic keyless `adsb.lol` global aircraft vectors across 6 map projections, interactive **`[F] SEARCH`** (local + global callsign/ICAO24/reg/squawk lookup), and full Flight Telemetry Dossier. |
| **Solar Activity** | Boiling HDR Solar Disc, GOES X-ray flux, NOAA 3-hour Kp bins (observed/estimated/predicted), live **L1 Upstream Solar-Wind** oscilloscope (`IMF Bz` & `Pdyn`), plus `V`-switchable **Auroral Oval** & **HF Radio** pages. |
| **Auroral Oval** | Live 360×181 NOAA SWPC OVATION global auroral forecast with Natural Earth polar masks, solar twilight, 2.5D curtains, and observer sky-view arcs (`Geo-Fixed` / `Sun-Fixed`). |
| **Earth L1 EPIC** | Live NASA DSCOVR/EPIC full-disc sunlit Earth photography from L1 (~1.5M km) decoded in pure Rust (`jpeg-decoder`) with `FILMSTRIP` & `FULL-DISC` views and subsolar telemetry. |
| **HF Absorption** | Live NOAA SWPC D-RAP global Highest Affected Frequency (`HAF`, MHz) across `2D HAF MAP`, drag-orbit `3D IONOSPHERE`, and 1.8–30 MHz amateur/maritime/aviation `BAND STATUS`. |
| **CNEOS Bolides** | Live NASA/JPL CNEOS atmospheric fireball archive (40-row offline archive incl. Chelyabinsk `441 kt`) with `3D GLOBE` airburst shockwaves, `ALT / ENERGY` scatter, and `HISTORY` timeline. |
| **Exoplanet Atlas** | Live NASA Exoplanet Archive (`TAP`, `<=15 pc`) with conservative Kopparapu habitable-zone orbital deck, drag-orbit `3D GALACTIC` star map, and discovery telemetry. |
| **Asteroid Flyby** | Live NASA/JPL SBDB Close-Approach API (`<=0.05 AU`, 21 days) + **Apophis 2029** (`0.099 LD` sub-GEO) benchmark (`F`) with drag-orbit `3D CORRIDOR`, `RANGE/TDB` 3-sigma scatter, and `SIZE/VEL` kinetic hazard matrix. |
| **Magnetometers** | Five regional trios of USGS stations with minute magnetic field components, a 3D hodogram and a May 2024 storm replay. |
| **Earth Rotation** | Live USNO/IERS Bulletin A (`finals2000A.daily`) distinguishing IERS measured (`I`) vs forecast (`P`) across machined `GYRO CONSOLE` polar-wobble gimbal, drag-orbit `3D HELIX` Chandler cylinder, and `UT1-UTC`/`LOD` bench. |
| **Lunar Phase** | Offline SunCalc astronomical ephemeris showing live phase disc, illumination, age, rise/set, and observer Alt/Az. |
| **Solar Butterfly** | NASA Marshall 140-year sunspot area archive (1,907 Carrington rotations, 1874–2016) rendered as a latitude butterfly spectrogram, drag-orbit **3D Solar Magnetic Dynamo** with migrating toroidal belts, and Cycle Lab. |
| **Saturn Rings** | Cassini UVIS 2008 solar ring occultation ingress (`1,811` radial points): drag-orbit **3D Banded Saturn** + translucent horizontal UVIS optical-depth ring system & glowing EUV laser, Transparency/Tau trace, and Ring Optics. |
| **EHT VLBI Array** | Authentic Event Horizon Telescope 2017 **M87\*** 230 GHz 7-station baseline engine: `(u,v)` Earth-rotation aperture plane, **real-time 2D Dirty Beam PSF synthesis** (`F`/click toggles ALMA/APEX/LMT/SMT/SMA/JCMT/PV live!), and 3D Earth VLBI chords. |
| **Cosmic Impact** | Keyless Oulu/NMDB multi-rigidity neutron monitors + **Pierre Auger 25 ns** 19-tank hexagonal Cherenkov air-shower cascade in drag-orbit 3D, Geiger tube bank, and wavefront isochrones. |
| **NASA DSN Now** | Live keyless 5-second **NASA JPL Deep Space Network** XML (`roxmltree`): drag-orbit **3D Steerable Parabolic Cassegrain Dish Gantries** (`Goldstone`/`Madrid`/`Canberra`) firing S/X/Ka beams at Voyager 1/JWST/MRO, `-170 dBm` carrier rack, and Az/El skyplot. |
| **RF Foundry** | Pure-Rust optional `rtl_tcp` (`CYBERCENTER_RTL_TCP`) or wideband synthetic I/Q engine: drag-orbit **3D Resonant-Cavity RF Occupancy Mesa**, circular **I/Q Constellation Loupe**, and 2D waterfall. |
| **Kepler Transit Lab** | **NASA Kepler MAST Q2 DR25** long-cadence photometry (`TrES-2 b`, `Kepler-10 b`): phase-folded & single-transit light curves in ppm, per-passage event waterfall with gap honesty, and limb-darkened transiting star optic. |
| **Solar Radio Replay** | **NASA Wind/WAVES RAD2** May 2024 G5 superstorm dynamic radio spectrogram (`1.075–13.825 MHz`, May 11 & May 15 sweeps): drag-orbit **3D Burst-Relief Terrain** with glowing Type-II/III spires & flare-onset curtain plus linked vertical frequency and horizontal time cross-sections. |
| **WASP-39b Transmission** | **JWST NIRISS/SOSS** (`nirHiss` & `supreme-SPOON` reductions) + **Hubble WFC3 G141** exoplanet atmospheric transmission spectrum (`1.13–1.65 µm`): drag-orbit **3D Suspended Optical Spectroscopic Rails** with exact `±Δλ`/`±σ` error crosses, translucent **`1.4006 µm H2O`** reference curtain, linked 2D spectrum, and native-bin magnifier inset. |
| **Supernova Color Replay** | **Palomar ZTF Type Ia Supernova DR1** (`ZTF18aaxdrjn` Ia, `ZTF18aaumeys` 91T-like, `ZTF18aabstmw` 91bg-like) across unbinned `g/r/i` filters: drag-orbit **3D Photometry Chamber** crossing a translucent **`Y = 0` Zero-Flux Glass Datum** (preserving negative pre-explosion baselines & hollow flagged exposures), `S/N` mode, flux indicator orb, and linked 2D multi-band light curve. |

### Cybersecurity, Operator, Markets & Global Infrastructure *(22)*

| Channel | Key Features |
| --- | --- |
| **Whodis Domain Intel** | Integrated **[Whodis v2.6.0](https://github.com/masterhej/whodis)** (`schema_version: 6`) domain, IP, CIDR & ASN investigatory lab (bridges installed `whodis` CLI with `--cloud-ranges --enrich rpki,ct` and automatic legacy fallback plus a pure-Rust RDAP/DNS/HTTPS/`security.txt` fallback): drag-orbit **3D Attribution Citadel** with TLS cert-chain collars, DNSSEC/CDS/DANE crown gimbal & Cloud/CDN edge rings, **6-Axis Diagnostics Radar + 4-Pip Delegation Health + 16-Tile (4×4) Hardening Matrix**, **3D DNS TTL Cathedral + Honest Lifespan Chronometer + Tech Stack Strata**, interactive **Orbital Pivot Graph** with live-checked CT related-domain halos (`V` pivots + breadcrumb trail + semantic diff ledger), and inline **`[F] TARGET`** investigator modal. |
| **Network Threats** | Live packet-ingress radar plotting curved attack trajectories from NetAPI Compromised IPs (~33.8k IPs across 170+ countries) & SANS ISC with real per-country `PROTO`, flow stages, and live `PCAP ▸` readouts. |
| **Global Threats** | 3-section NetAPI Command Deck: rotating **3D World Threat Grid**, **2.5D Geo-Relief Cartography** (177 Natural Earth country polygons + 3D threat spike pylons), and **IP Analysis Stream + Random Deep Inspector**. |
| **Market Tape** | Keyless Yahoo Finance 5-day hourly OHLCV candlesticks, EMA/volume history & intraday quotes (optional Finnhub live price overlay). |
| **Yield Curve** | U.S. Treasury daily par yield curves (3M–30Y) comparing latest vs prior reference dates and 10Y−2Y spread in basis points. |
| **Status Deck** | 3D Infrastructure Citadel tracking official provider status pages (GitHub, Cloudflare, npm, Docker, OpenAI) with cache/expiry honesty. |
| **Release Radar** | 3D Chrono-Monolith vault tracking public GitHub stable releases (`masterhej/whodis`, `stratacat`, `cybercenter`, `aeris` by default), npm tags, and PyPI RSS uploads. |
| **Custom Probe** | User-configured HTTP/HTTPS JSON dot-path metric extractor, threshold alert evaluator & RTT latency monitor with automatic secret redaction. |
| **Socket Matrix** | Live unprivileged `/proc/net` + `/proc/<pid>/fd` **2.5D MDF Patch-Bay** with real-time **NetAPI threat IP cross-join** crimson overdrive, pull-out PID FD Spine cartridges (with secret redaction), and radial port matrix. |
| **Path Prism** | Pure-Rust RFC 1035 UDP/53 split-horizon **DNS Twin-Prism Comparator** (`System` vs `1.1.1.1` vs `9.9.9.9`), drag-orbit **3D Path-Jitter Optical Tunnel** with ECMP braids & loss fractures, and TLS/RDAP handshake chamber. |
| **Pod Forge** | Pure-Rust Docker/Podman Unix-socket & Linux cgroup v2 **Hex-Cell Isolation Honeycomb** with OOM shockwaves, 3-lane kernel **PSI Scope**, and ingress port topology. |
| **LAN Reef** | Passive `/proc/net/arp` L2 neighbor census + IEEE OUI vendor lookup: drag-orbit **3D Hexagonal Subnet Floor** with extruded pylons & crimson **New-MAC Sonar Rings**, polar radar, and OUI ledger. |
| **Trace Lab** | Overlap-safe OTLP critical-path **Span Engine** (`exclusive self_ms`), interactive **Hydraulic Latency Wind Tunnel** (`+/-` dials synthetic delay!), and **Lockbreaker** mechanical contention jaws (`/proc/locks`, tagging OFD `pid:-1`). |
| **Log Radar** | Multi-stream tailer (`CYBERCENTER_LOG_FILES`) with automatic auth-token redaction, drag-orbit **3D 4-Lane Burst Heat-Ridge Terrain**, and polar **EWMA+MAD `1σ–5σ` Z-Score Radar**. |
| **BGP Storm** | Live keyless RIPEstat prefix `bgp-updates` (preserving withdrawals!) + on-demand **RPKI Validation** + Georgia Tech **IODA v2** outages: **16×16 `/8` IPv4 Hilbert Churn Matrix**, Jacquard AS-Path Loom, and IODA scope. |
| **Patch Gravity** | Live keyless **CISA KEV** joined against **FIRST EPSS**: drag-orbit **3D Stepped Exploitation Gravity Well** plunging into a Zero-Day Singularity, Vulnerability Munitions Rack, and EPSS Pareto matrix. |
| **Tor Mesh** | Live keyless **Tor Project Onionoo** relay consensus: drag-orbit **3D Counter-Rotating Guard/Middle/Exit Torus** with pulsing 3-hop circuit chords, circular chord wheel, and Nakamoto ASN Sybil-threshold gauge. |
| **CT Frontier** | Live keyless RFC 6962 **Certificate Transparency** `get-sth` poller + pure-Rust DER SAN scanner & `xn--` homoglyph watch: drag-orbit **3D Binary Merkle Pyramid** with audit beams & Rotary Issuance Press. |
| **Mempool Quarry** | Live keyless `mempool.space/api/v1` fee queue: drag-orbit **3D Isometric Hydraulic Fee-Strata Block-Press** with descending forging ram, fee strata bands, and confirmation dials. |
| **OONI Pressure** | Live keyless **OONI Explorer** censorship aggregation: drag-orbit **3D Geological Censorship Fault-Plane Core Samples** (`OK` / `ANOMALY` / `CONFIRMED BLOCK`), protocol interference matrix, and signal arcs. |
| **Clock Orrery** | Hand-rolled 48-byte **RFC 5905 UDP/123 SNTP** wire probes computing offset, delay, stratum & **Allan Deviation**: Horological Escapement Dial, Allan Scope, and **13-Root DNS Anycast Honeycomb**. |
| **Fleet 42U Rack** | Agentless **3D Isometric 42U Datacenter Chassis Elevation** driven by `CYBERCENTER_FLEET_FILE` NDJSON (`ssh host "cybercenter --emit-host-json"`), 4×4 thermal matrix, and ToR 100GbE switching fabric. |

### System Telemetry, Audio DSP & Host Ops *(8)*

| Channel | Key Features |
| --- | --- |
| **System Telemetry** | 6 hardware pages (`A`/`D`): **Overview** (pixel-digit CPU, per-core sparklines, RAM/PSI, inline GPU, mirrored Net/Disk I/O), **Cores** (per-core curves, temps & frequencies), **Memory** (active/cache/reclaimable/ZRAM/swap/PSI), **GPU** (dual radial Compute & VRAM gauges, clocks, wattage/TDP, fan RPM, multi-GPU switching), **Net & I/O** (per-NIC throughput, NVMe/SATA temps, mounts), and sortable **Tasks**. |
| **Audio Analyzer** | Live 7-mode DSP deck (`Waveform`, `512-pt FFT`, `XY Phase Goniometer`, `64-Band HDR Waterfall`, `360° Polar Radar`, `Dual VU+RTA`, `18-Slice 3D Wave Terrain`) driving optional cross-channel audio reactivity. |
| **World Pulse** | Cross-channel signal bus aggregating audio peaks, host vitality, space weather, threats, markets, probes, and provider status with hysteresis alarm rules. |
| **Process Tree · Event Stream · File Index · Transfers · Manual** | Live OS process hierarchy, local event stream, filesystem index, active host transfer meters, and built-in interactive keyboard reference. |

### Holographic Visualizers & Classic Terminal Streams *(11)*

| Channel | Key Features |
| --- | --- |
| **Starfield** | 6 volumetric HDR cosmic engines: `Deep Space`, `Spiral Galaxy`, ISS-orbit **`Meteor Shower`** (Milky Way + curved glowing Earth limb + city lights + bolide airbursts), `Nebula Cluster`, Doppler-beamed **`Pulsar Array`** (accretion torus, Einstein ring, synchrotron jets & 3D dipole cage), and curving logarithmic-depth **`Warp Tunnel`**. |
| **Wireframe · Plasma · Matrix** | **12 3D/4D Wireframes** (`Trefoil`, `Torus`, `Möbius`, `Klein`, `Lorenz`, `Harmonic Sphere`, `4D Tesseract`, `Double Helix`, `Dyson Core`, `Kerr Black Hole`, `Hyperboloid`, `Hopf Fibration`, mouse-orbitable), **8 HD Plasma Shaders** (`Lava`, `TieDye`, `Vortex`, `Aurora`, `Chrome`, `Mandala`, `Caustics`, `Nebula`), and **6 Matrix Styles** (`Classic` Katakana, `Binary`, `Glitch`, `Reactor`, `BioCode`, `Ghost`). |
| **Opsec Mainframe** | Six visual modes including a 3D maze, 4D pipes and a glitch terminal. |
| **Code Rain · Hex Dump · Cipher Stream · Randomart · Banners · ASCII Art** | Procedural hacker-terminal classic streams, SSH randomart fingerprints, kinetic block banners, and animated ASCII spacecraft. |

---

## Themes, Layouts, Top Bar & Interactive Controls

### 5 Phosphor Themes (`C`) & 4 Desk Layouts (`V`)

| Phosphor Themes (`C` / `--theme`) | Desk Layouts (`V` / `--layout`) |
| --- | --- |
| `phosphor_mint` — Classic emerald-cyan oscilloscope | `control_desk` — Responsive stage with a docked directory or compact drawer |
| `amber_crt` — Warm vintage amber vector phosphor | `command_grid` — Balanced anchored 6-up operations matrix |
| `arctic_radar` — High-contrast ice-blue naval tactical | `dual_scope` — Anchored side-by-side dual instrument comparison |
| `crimson_ops` — Night-vision tactical red alert | `cinema` — Edge-to-edge focused presentation stage |
| `ultraviolet` — Synthwave neon violet & magenta | `E` / `Enter` — Engage widget in-place, press again for full-screen |

**Pluggable Slim Top Bar & Usage HUD (Opt-In):** Mounted flush at row 0 with zero top padding. Toggle between the clean standard bar (default) and the **Usage HUD** via **`~` → Toggle Usage HUD** or **`~` → Configurations → Top Bar** (customize bar style, row placement, module order, or point `ai_source` / `$CYBERCENTER_USAGE_SOURCE` or `ai_command` / `$CYBERCENTER_USAGE_CMD` at any local JSON emitter — zero hardcoded third-party tool paths and zero network calls).

### Unified `WASD` Controls & Two-Stage Focus

| Scope | Keys | Action |
| --- | --- | --- |
| **Two-Stage Focus** | `E` / `Enter` · `Esc` | Engage highlighted widget (`Mainframe → Widget → Fullscreen`; passive channels jump straight to Fullscreen) · `Esc` steps back one level |
| **Mainframe Navigation** | `WASD` / `↑↓←→` · `Shift+Arrows` | Move between visible panes and the directory · Reorder slots on Home or a saved desk |
| **Active Widget / Fullscreen** | `A`/`D` (`←`/`→`) · `W`/`S` (`↑`/`↓`) · `V` · `T` · `F` · `+`/`-` | Tabs/views/projections · Items/rows/time/targets (`WASD` orbits 3D Wireframe) · Alt view/mesh/sort · Lock/Tour toggle (`[TOUR]`/`[LOCK]`) · Search/ref-toggle/site · Zoom/window |
| **Find & return** | `/` · `\` · `*` · `H` · `Backspace` | Library · Toggle directory · Favorite the selected channel · Home · Previous wall |
| **Places** | `p` · `Tab` · `F2` · `F3` · `Enter` | Search · Switch scope · Nearby · Mark for a desk · Use a place or review marks |
| **Pane navigation** | `1`–`6` · `Tab`/`Shift+Tab` · `PgUp`/`PgDn` | Focus a numbered pane · Next/previous channel · Turn the page |
| **Desk & channels** | `R` · `G` · `V` · `T` | Replace a slot or save the wall as a desk · Channel settings · Cycle layout · Toggle rotation |
| **DVR · Lens · Post-FX** | `Ctrl+R` · `,`/`.` · `Shift+P` · `Shift+L` · `Shift+Y` | Toggle BLACK BOX Chrono-DVR replay bar · Scrub DVR cursor · Toggle P31 CRT Phosphor Afterglow · Toggle 2.5× Optical Focus Loupe · OSC-52 copy focused Synapse Lens command |
| **Commands & Config** | `~` / `` ` `` / `Ctrl+K` · `C` · `X` · `Z` / `?` · `Space` · `[`/`]` · `F1`–`F12` | Unified Commands & 2-Pane Configurations deck (`Tab` switches tabs, arrows or `WASD` navigate, `Add`/`Delete`/`Replace` slots, enable/disable channels, `Ctrl+S` save) · Cycle theme · Scrollable Source Inspector · Context Help · Pause · Switch dashboards |
| **Safe Quit & Mouse** | `Q` `Q` *(1.5s)* · `Ctrl+Q` · Click / Double-Click / Scroll / Drag | Double-tap `Q` or instant `Ctrl+Q` · Click engages pane & hits tabs/targets/pills · Double-click fullscreens · Scroll zooms/steps · Drag orbits 3D cameras |

---

## Live Data Feeds, Embedded Datasets & Configuration

Cybercenter runs live with **zero API keys** and degrades gracefully if any upstream service is unavailable. Optional tokens (`CYBERCENTER_FINNHUB_TOKEN`, `CYBERCENTER_OPENSKY_CLIENT_ID` / `CYBERCENTER_OPENSKY_CLIENT_SECRET`) can be entered in **`G` → Settings → Providers**. `--demo` performs **zero network calls**.

### Live Keyless Network Feeds

| Provider | Channels | Data Supplied | Min Refresh |
| --- | --- | --- | --- |
| **[NOAA NDBC DART](https://www.ndbc.noaa.gov/dart.shtml)** (`ndbc.noaa.gov/data/realtime2/*.dart`) | **DART Tsunami** | Real-time deep-ocean bottom-pressure water-column buoys in 11 arrays with M2/K1 harmonic tidal detrending | `15m` |
| **[Iowa Environmental Mesonet RAOB](https://mesonet.agron.iastate.edu/json/raob.py)** | **Radiosonde** | 00Z/12Z upper-air balloon soundings from North America and the Caribbean | `1h` |
| **[NOAA AOML ERDDAP](https://erddap.aoml.noaa.gov/gdp/erddap/)** (`SBD_RealTime`) | **Ocean Drifters** | Iridium SBD buoy GPS fixes, reported temperature and pressure when available, and derived drift velocity | `1h` |
| **[USGS Earthquake Hazards](https://earthquake.usgs.gov/)** · **[NASA EONET](https://eonet.gsfc.nasa.gov/)** · **[USGS HANS](https://volcanoes.usgs.gov/)** · **[GDACS](https://www.gdacs.org/)** | **Seismology**, **Weather Radar** | Live M2.5+/M4.5+ earthquakes, active & submarine volcanoes, aviation alert levels, and global tropical cyclones | `5m` / `10m` |
| **[RainViewer](https://www.rainviewer.com/)** · **[NOAA NHC](https://www.nhc.noaa.gov/)** · **[Open-Meteo](https://open-meteo.com/)** | **Weather Radar**, **Weather**, **Air Quality** | Live Doppler precipitation PNG tiles, official Atlantic/Pacific hurricane tracks, 7-day forecasts, and CAMS ENSEMBLE AQI/PM2.5/PM10 | `10m` / `15m` |
| **[NOAA SWPC](https://www.swpc.noaa.gov/)** (GOES, Kp, Geospace, OVATION, D-RAP) | **Solar Activity**, **Auroral Oval**, **HF Absorption** | GOES X-ray flux, 3-hour Kp bins, L1 upstream solar wind (`Bz`/`Pdyn`), 360×181 OVATION aurora grid, and D-RAP HF absorption | `5m` |
| **[NASA DSCOVR/EPIC](https://epic.gsfc.nasa.gov/)** · **[NASA/JPL CNEOS](https://cneos.jpl.nasa.gov/fireballs/)** · **[NASA/JPL SBDB CAD](https://ssd-api.jpl.nasa.gov/doc/cad.html)** · **[NASA Exoplanet Archive](https://exoplanetarchive.ipac.caltech.edu/)** | **Earth L1 EPIC**, **CNEOS Bolides**, **Asteroid Flyby**, **Exoplanet Atlas** | Sunlit L1 Earth disc photography, bolide airburst archive, 21-day NEO close approaches, and confirmed nearby exoplanet TAP catalog | `1h`–`24h` |
| **[USGS Geomagnetism](https://geomag.usgs.gov/)** · **[USNO/IERS Bulletin A](https://maia.usno.navy.mil/)** | **Magnetometers**, **Earth Rotation** | 1-minute XYZ geomagnetic observatories (`CMO`/`BOU`/`TUC`) and daily Earth Orientation Parameters (`X/Y`, `UT1-UTC`, `LOD`) | `15m` / `24h` |
| **[CelesTrak](https://celestrak.org/)** · **[OpenSky Network](https://opensky-network.org/)** · **[adsb.lol](https://www.adsb.lol/)** | **Orbital Objects**, **Air Traffic**, **Global Tracking** | NORAD GP orbital elements (propagated via SGP4) and global ADS-B aircraft vectors + on-demand flight search *(OpenSky OAuth2 optional)* | `6h` / `15m` |
| **[NetAPI Compromised IPs](https://netapi.com/compromised-ips/)** (`CC BY 4.0`) · **[SANS ISC](https://isc.sans.edu/)** *(+ `ip-api.com` / `abuse.ch` fallback)* | **Network Threats**, **Global Threats**, **Global Tracking** | Hourly ~33.8k active compromised IPs across 170+ countries (ASN, vector, sensor count) merged with SANS ISC top attackers | `15m` |
| **[Yahoo Finance](https://finance.yahoo.com/)** *(+ optional [Finnhub](https://finnhub.io/))* · **[U.S. Treasury](https://home.treasury.gov/)** | **Market Tape**, **Yield Curve** | 5-day hourly OHLCV candlesticks + intraday quotes and daily par yield curve reference observations (3M–30Y) | `30s` / `6h` |
| [Gauge, buoy and tide sources](docs/location-sources.md) · [NESO](https://api.carbonintensity.org.uk/) · [Energinet](https://www.energidataservice.dk/tso-electricity/CO2EmisProg) | **Coastal Signal**, **Wave Watch**, **River Gauges & Lakes**, **Grid Pulse** | Tides, offshore waves, water levels, discharge, British and Danish electricity reports | `6m`–`20m` |
| **Provider Status APIs** · **GitHub / npm / PyPI** · **Custom HTTP Probe** | **Status Deck**, **Release Radar**, **Custom Probe** | Official provider status JSON, public release tags/RSS metadata, and user-defined HTTP/JSON/RTT probes | `15s`–`1h` |
| **[RIPEstat](https://stat.ripe.net/)** · **[Georgia Tech IODA](https://ioda.inetintel.cc.gatech.edu/)** · **[CISA KEV](https://www.cisa.gov/known-exploited-vulnerabilities-catalog)** · **[FIRST EPSS](https://www.first.org/epss/)** | **BGP Storm**, **Patch Gravity** | Prefix BGP announcements/withdrawals, RPKI ROA validation, global outage signals, and live KEV + EPSS exploitation scores | `2m`–`30m` |
| **[Tor Onionoo](https://onionoo.torproject.org/)** · **RFC 6962 CT Logs** · **[mempool.space](https://mempool.space/)** · **[OONI Explorer](https://explorer.ooni.org/)** · **RFC 5905 SNTP** | **Tor Mesh**, **CT Frontier**, **Mempool Quarry**, **OONI Pressure**, **Clock Orrery** | Relay consensus & ASN shares, Signed Tree Heads, projected block fee strata, censorship aggregations, and UDP/123 atomic time offsets | `45s`–`5m` |
| **[NASA JPL DSN](https://eyes.nasa.gov/dsn/)** · **[Kystverket](https://kystdatahuset.kystverket.no/)** · **[Fintraffic Digitraffic](https://www.digitraffic.fi/en/marine/)** · **[BfS ODL](https://odlinfo.bfs.de/)** · **[Oulu NMDB](https://cosmicrays.oulu.fi/)** | **NASA DSN Now**, **Ocean Cargo Radar**, **Harbor Basin**, **Gamma Lab**, **Cosmic Impact** | 5-second deep-space dish XML, live Norwegian and Finnish commercial AIS, German ambient gamma `μSv/h`, and cosmic-ray neutron monitor flux | `10s`–`5m` |

### Embedded Offline Planetary & Reference Datasets (Zero Network)

- **NASA MGS MOLA 16-ppd Altimetry (PDS MEGDR):** Embedded topographic tiles for Olympus Mons & Hebes Chasma (heights relative to Mars areoid).
- **NASA GSFC Solar Eclipse Predictions (Fred Espenak):** Besselian central-path ephemeris for `2027-08-02 Total`, `2027-02-06 Annular`, and `2024-04-08 Total`.
- **NOAA NCEI Geophysical & Atmospheric Benchmarks:** 2011-03-11 Tohoku M9.1 DART (`doi:10.7289/V5F18WNS`), NOAA IGRA 2.2 June 2021 PNW Heat Dome (`USW00094240`), NOAA Global Drifter Program v2.01 North Atlantic 2012 (`doi:10.25921/x46c-3620`, CC BY 4.0) paired with NOAA STAR delayed-time satellite altimetry (SPURS), NOAA NCEI ETOPO 2022 seafloor relief, NOAA/NSIDC Sea Ice Index v4, NOAA NDBC 46-bin wave spectral density, USGS 2019 Ridgecrest finite-fault & ComCat catalog, 2018 Kilauea Network 5L EarthScope infrasound (`doi:10.7914/SN/5L_2018`), 1999 Nevada Geodetic Lab Cascadia IGS20 slow-slip GPS (`doi:10.1029/2018EO104623`), USGS 3DEP Sierra Nevada DEM & USDA NRCS SNOTEL WY2022–WY2023 snowpack, JWST NIRISS/SOSS & Hubble WFC3 WASP-39b transmission spectrum (`doi:10.5281/zenodo.7709712`), ZTF Type Ia Supernova DR1 (`doi:10.1093/mnras/stab3093`), NASA Wind/WAVES RAD2 May 2024 G5 dynamic radio bursts, NASA AERONET V3 Level 2.0 direct-sun aerosol optical depth, U.S. EIA-930 April 8, 2024 solar eclipse power grid generation, NASA Kepler MAST Q2 DR25 photometry, and May 2024 G5 Superstorm magnetograms.
- **Cartography, Tectonics & Astronomy:** Public-domain Natural Earth 110m/50m coastlines, 177 country borders & city labels; Peter Bird PB2002 tectonic plate boundaries (1,582 polylines); SunCalc (BSD-2-Clause) local solar/lunar ephemeris.

### Config, Credentials & Cache Paths

> [!IMPORTANT]
> **First launch after upgrading to config version 3** saves the original installed config as `config.toml.bak` (or a numbered sibling), then replaces the entire old dashboard collection and channel selection with Home and the full library. Theme, global feed defaults, rotation and top bar preferences carry over. Credentials stay in their separate file. Explicit `--config PATH` presets keep their layouts and are only written when you save a change.

- **Linux / macOS:** `$XDG_CONFIG_HOME/cybercenter/{config.toml,credentials.toml}` (`0600` credentials) · `$XDG_CACHE_HOME/cybercenter/` — see [config.example.toml](config.example.toml).
- **Windows:** `%APPDATA%\cybercenter\{config.toml,credentials.toml}` (user-private ACL + atomic replace) · `%LOCALAPPDATA%\cybercenter\`.

---

## Development & Verification

Follow [Adding a channel](docs/channel-library.md#adding-a-channel) or [Adding a location](docs/channel-library.md#adding-a-location). Regenerate both directories with `cargo run --quiet --example catalog -- --write`. The `--places-json` option exports the full inventory.

```bash
./scripts/check.sh                                                # Format, Clippy (-D warnings), Rust tests, Lizard CCN <= 10
python3 -B -m unittest discover -s tools/observations             # Offline archive checks with Python 3.10+
cargo test --locked --lib render_every_registered_place -- --ignored --nocapture  # All places in compact graphics and text
python3 scripts/pty_check.py target/release/cybercenter --strace  # PTY lifecycle, signals, RSS/CPU & zero-network demo check
./scripts/release.sh && ./scripts/package-linux.sh                # Static Linux musl (x86_64 + aarch64) + .pkg.tar.zst / .deb / .apk
./scripts/release-macos.sh                                        # Native macOS Mach-O release package
powershell -ExecutionPolicy Bypass -File scripts/release-windows.ps1 # Native Windows x64 .exe + .zip release package
```

See the [validation record](docs/validation.md) and [catalog display checks](docs/grid-graphics.md#maintaining-a-channel) for the longer theme, control and location sweeps. The [attribution checklist](docs/hollywood-checklist.md) covers visual references.

---

## License & Copyright

**Copyright © 2026 ALEKSANDR ORESKIN and [CYBERFRACTURE.COM](https://cyberfracture.com).**

Cybercenter is free and open-source software licensed under the **GNU Affero General Public License v3.0 or later (`AGPL-3.0-or-later`)**. See [LICENSE](LICENSE) for the full license text and [NOTICE](NOTICE) for complete third-party data and code attributions.
