# Cybercenter validation

## v1.18.1 · Atlas Horizons Scientific Precision · December 26, 2026

The Linux check passed 1,407 Rust tests (1,349 lib + 22 dashboard + 30 screen + 17 VFX/grid parity + 2 catalog sync + 1 benchmark), 38 offline observation importer tests, and 6 atlas-triage tests, with zero Clippy or cyclomatic-complexity warnings. The patch release corrects Stern & Lisiecki contributing data-point labels (`Points`), Eurostat cultural-employment person units (`k persons`), NOAA ocean heat/temperature/salinity anomaly labels, Eurostat HICP `Food & non-alc.` and `EGSS FTE` labels, and per-metric/year WDI `World`-versus-`Median` fallback documentation and tests. All seven Horizon outputs matched an idempotent offline rebuild across the 27 pinned inputs while keeping `horizon-inputs.sha256`, `prices.z`, `prices-flags.z`, and all earlier archives byte-identical.

See the [v1.18.1 release](https://github.com/masterhej/cybercenter/releases/tag/v1.18.1) for downloads and platform checks.

## v1.18.0 · Atlas Horizons · December 24, 2026

The Linux check passed 1,403 Rust tests (1,331 lib + 22 dashboard + 30 screen + 17 VFX/grid parity + 2 catalog sync + 1 benchmark), 38 offline observation importer tests, and 6 atlas-triage tests, with zero Clippy or cyclomatic-complexity warnings. All **16,118** registered place selections across 131 channels rendered cleanly in the full catalog audit across **210 channels**, **14 topics**, and **67 collections**. The [Atlas Horizons preset](../examples/atlas-horizons.toml) covers all 10 new instruments alongside Temperature Record and Glacier Balance across two desks. All seven Horizon archive outputs (`horizon.*`, `prices.*`, `prices-flags.z`, `horizon-series.md`, `horizon-inputs.sha256`) matched an idempotent rebuild across 27 pinned inputs while leaving existing `records.*`, `atlas.*`, `economic.*`, `flags.z`, and `indicators.*` archives byte-identical.

See the [v1.18.0 release](https://github.com/masterhej/cybercenter/releases/tag/v1.18.0) for downloads and platform checks.

## v1.17.0 · Atlas Explorer · December 23, 2026

The Linux check passed 1,400 Rust tests and 11 offline importer tests. The [catalog audit](grid-graphics.md#catalog-display-audit) covers 200 channels in five themes, 6,057 control frames and 15,719 place selections. The [preset](../examples/atlas-explorer.toml) uses 30 distinct instruments across five desks. All eight new archive files matched a rebuild with the 180 recorded input hashes. The fixture tests exercise the city clock, changes of civil time, polar night, detector timing, measured wavelengths, missing observations and source qualifiers.

See the [v1.17.0 release](https://github.com/masterhej/cybercenter/releases/tag/v1.17.0) for downloads and platform checks.

## v1.16.0 · December 23, 2026

The Linux display audit covered 172 channels in grid and fullscreen, five themes, 5,049 control frames and all 9,304 geographic choices. Each of the 160 graphical instruments sent a visible plot at 64×20 and 80×24 in fullscreen. The remaining 12 channels use terminal characters. The [display audit](grid-graphics.md#catalog-display-audit) describes the image and fallback checks.

The standard Linux suite passed 1,391 Rust tests and seven offline archive tests. It checks formatting, Clippy, complexity, rendered screens and the generated directories. The longer [catalog checks](grid-graphics.md#maintaining-a-channel) run separately. They use offline records and simulated provider states. These checks do not establish live service availability.

For platform builds and downloads, see the [v1.16.0 release](https://github.com/masterhej/cybercenter/releases/tag/v1.16.0).

---

## Historical validation · v1.9.0

Validated across **Linux (`x86_64` / `aarch64`)**, **macOS (`aarch64`, Apple M4)**, and **Windows 11 (`x86_64`, MSVC)** on 2026-12-18 with Rust 1.99.0 (`edition = "2024"`), licensed under **GNU AGPL-3.0-or-later**.

## Automated Quality Gates

### Linux (`./scripts/check.sh`)

Exited `0` across all gates (plus AVX2 SIMD `-D warnings` gate):

- **`cargo fmt --all -- --check`**: 0 formatting diffs
- **`cargo clippy --all-targets -- -D warnings`**: 0 warnings
- **`RUSTFLAGS="-C target-feature=+avx2 -D warnings" cargo check --locked --all-targets`**: 0 warnings
- **`cargo test --all-targets`**: **759 passed, 0 failed, 12 ignored**
  - `713` library unit tests (`src/lib.rs`, `12` ignored live-network/external tests), covering all **7 new HOLOCORE v3 keyless live observatories** (**Earth EPIC** DSCOVR L1 full-disc imagery, **D-RAP HF Radio** global ionospheric blackout maps & `05 SOLAR ACTIVITY` `V`-view, **CNEOS Bolides** authentic 40-row NASA/JPL archive, **Exoplanet Atlas** TAP habitable-zone & galactic 3D map, **Asteroid Flyby** SBDB CAD + Apophis 2029 corridor + iso-energy contours, **USGS Magnetometers** `CMO`/`BOU`/`TUC` May 2024 G5 array + 3D hodogram + GIC `|dB/dt|`, and **USNO/IERS Earth Rotation** Bulletin A polar-wobble gimbal + 3D Chandler helix + `UT1-UTC`/`LOD`), **NOAA OVATION Auroral Oval**, **Volumetric HDR Cosmic Starfields**, shared `holo::stage25d` 2.5D/3D primitives, all 8 HOLOCORE Tier 2 live channels, NOAA Geospace solar-wind scope, 24-channel Control Wall rail, unified `keymap` & two-stage focus, HOLOCORE SIMD/SWAR/parallel kernels, Slim Top Bar & opt-in Usage HUD, Seismology, Weather Radar, Air Traffic search, Global Threats, 6-view OPSEC Mainframe, and Linux host telemetry
  - `14` dashboard & configuration integration tests (`tests/dashboards.rs`)
  - `27` full-screen, Tier 2 live channel, Slim Top Bar, Seismology, Weather Radar, Global Threats, OPSEC 6-view, Kitty SHM Control Wall, and deterministic fixture tests (`tests/screens.rs`)
  - `4` end-to-end VFX determinism, parity, additive solar-wind slot, unified Auroral Oval slot, and 7-observatory HOLOCORE/theme/ASCII/config parity tests (`tests/vfx_parity.rs`)
  - `1` benchmark percentile unit test (`examples/bench.rs`)
- **`lizard -l rust -C 10 -i 0 -w src tests`** (`Lizard 1.17.31`): 0 cyclomatic complexity violations above CCN 10

### macOS (`aarch64-apple-darwin`, Apple M4)

Verified natively on Apple M4 hardware via `cargo fmt --all -- --check`, `cargo clippy --all-targets -- -D warnings`, `otool -L`, and `./scripts/release-macos.sh`:

- **`cargo fmt --all -- --check`**: 0 formatting diffs
- **`cargo clippy --all-targets -- -D warnings`**: 0 warnings
- **`cargo test --all-targets`**: **753 passed, 0 failed, 12 ignored**
  - `707` library unit tests (`src/lib.rs`), including native Mach/`sysctl`/`NET_RT_IFLIST2`/`libproc`/`IOAccelerator` live hardware verification, live Darwin POSIX `shm_open` + `mmap` Kitty Graphics Protocol tests, ARM64 NEON SIMD kernels, all 7 new HOLOCORE v3 observatories, Auroral Oval Observatory, volumetric HDR Starfield modes, all 8 Tier 2 HOLOCORE views, and NOAA Geospace solar-wind scope tests
  - `14` dashboard & configuration integration tests (`tests/dashboards.rs`)
  - `27` full-screen, Tier 2, and live Darwin POSIX `shm_open` Control Wall integration tests (`tests/screens.rs`)
  - `4` VFX determinism, solar-wind slot, Auroral Oval slot, and 7-observatory parity tests (`tests/vfx_parity.rs`)
  - `1` benchmark unit test (`examples/bench.rs`)

### Windows 11 (`x86_64-pc-windows-msvc`)

Verified natively on Windows 11 (`x86_64`, Intel Core i5-12500H + dual GPU) via `cargo fmt --all -- --check`, `cargo clippy --all-targets --target x86_64-pc-windows-msvc -- -D warnings`, and `scripts/release-windows.ps1`:

- **`cargo fmt --all -- --check`**: 0 formatting diffs
- **`cargo clippy --all-targets --target x86_64-pc-windows-msvc -- -D warnings`**: 0 warnings
- **`cargo test --all-targets --target x86_64-pc-windows-msvc`**: **746 passed, 0 failed, 13 ignored** (12 live-network/external tests + 1 Unix-only POSIX Kitty SHM test skipped on Windows)
  - `701` library unit tests (`src/lib.rs`), including native Win32/NT live hardware verification, all 7 new HOLOCORE v3 observatories, Auroral Oval Observatory, volumetric HDR Starfield modes, all 8 Tier 2 HOLOCORE views, and NOAA Geospace solar-wind scope tests
  - `14` dashboard & configuration integration tests (`tests/dashboards.rs`)
  - `26` full-screen, Tier 2, and deterministic fixture tests (`tests/screens.rs`; 1 Unix-only Kitty SHM test ignored)
  - `4` VFX determinism, solar-wind slot, Auroral Oval slot, and 7-observatory parity tests (`tests/vfx_parity.rs`)
  - `1` benchmark unit test (`examples/bench.rs`)
- **PowerShell & Packaging Checks**: `install.ps1` parsed with zero Windows PowerShell 5.1 syntax errors; `cybercenter-x86_64-pc-windows-msvc.exe --help` exited cleanly; ZIP archive extraction SHA-256 matched standalone executable bit-for-bit (`d3b76536e963b2c81d627e462d7d66a5fde5de5e57eb14b582a17f9cce8f1fa7`).

## HOLOCORE Performance Benchmark (`160×50`, Release, Kitty SHM)

Measured via `examples/bench.rs` in release mode on Linux Kitty SHM (`0/60` frames over 33.3 ms budget):

- **Earth Rotation Console (`earth_rotation`)**: `1.37 ms/frame` (**729 FPS**), p99 `3.07 ms`, cached 96-segment gimbal & curves (`BackdropKey` tag `427`), `25.3 MiB` peak RSS
- **Asteroid Flyby Observatory (`flyby_desk`)**: `1.51 ms/frame` (**662 FPS**), p99 `3.01 ms`, cached 3D shells & hazard backdrops (`BackdropKey` tag `425`), `24.6 MiB` peak RSS
- **USGS Magnetometer Array (`magnetometer`)**: `3.04 ms/frame` (**329 FPS**), p99 `4.83 ms`, cached coil housings, strip waveforms & GIC spikes (`BackdropKey` tag `426`), `25.0 MiB` peak RSS
- **CNEOS Bolides (`fireball_archive`, 40-row real NASA/JPL archive)**: `3.71 ms/frame` (**270 FPS**), p99 `6.26 ms`, `26.2 MiB` peak RSS
- **Auroral Oval Observatory (`aurora-oval`)**: `208.5 us/frame` (**4,796 FPS**), `0 B/frame` steady-state
- **Starfield — Meteors / Pulsars / Warp**: `2.82 ms` (`354 FPS`) / `5.18 ms` (`193 FPS`) / `5.30 ms` (`189 FPS`)

## Release Binaries & Runtime Verification

Built via `./scripts/release.sh` & `./scripts/package-linux.sh` (Linux static `musl` via `cargo-zigbuild`, Arch `.pkg.tar.zst`, Debian `.deb`, Alpine `.apk` with `AGPL-3.0-or-later` metadata), `./scripts/release-macos.sh` (macOS native stripped Mach-O linking exclusively against stock Apple system frameworks), and `scripts/release-windows.ps1` (Windows native stripped MSVC PE executable & ZIP):

| Target | Artifact Size | Link / Format Check | Runtime Verification |
| --- | ---: | --- | --- |
| `x86_64-unknown-linux-musl` | 8.7 MiB | Static ELF (`musl`, stripped) | `pty_check.py` passed (`qq`, disconnect, `SIGTERM`, `SIGINT`, `SIGHUP`, live resize; 18.6 ms first frame, 10,984 KiB peak RSS, 7.1% CPU at 160×50 @ 30 FPS) |
| `aarch64-unknown-linux-musl` | 7.0 MiB | Static ELF (`musl`, stripped) | Static ELF verified via `readelf` |
| Linux Packages (`.pkg.tar.zst`, `.deb`, `.apk`) | 3.3–4.3 MiB | Arch `pacman`, Debian `dpkg`, Alpine `apk` (2.14 & 3.0 PAX), `AGPL-3.0-or-later` | Built for `x86_64` and `aarch64` |
| `aarch64-apple-darwin` | 6.6 MiB | Mach-O 64-bit `arm64` (stock Apple system libs only) | `pty_check.py` passed natively on Apple M4 (`qq`, disconnect, `SIGTERM`, `SIGINT`, `SIGHUP`, live resize; 348.6 ms first frame at 160×50 @ 30 FPS) |
| `x86_64-pc-windows-msvc` (`.exe` / `.zip`) | 8.1 MiB / 4.0 MiB | Native PE32+ x86-64 (MSVC, stripped) | Native Windows 11 746/746 tests (+13 ignored), `install.ps1` parse check, `--help`, and ZIP extraction SHA-256 verification passed |
