mod streams;

use ratatui::{
    buffer::Buffer,
    layout::Rect,
    style::{Color, Style},
};

use crate::model::Snapshot;

pub use crate::catalog::{Kind, PANELS};

impl Kind {
    pub fn source_key(self) -> Option<&'static str> {
        match self {
            Self::OceanCargo => Some("ocean_ais"),
            Self::Whodis => Some("whodis"),
            Self::Satellites => Some("satellites"),
            Self::Flights => Some("flights"),
            Self::Threats | Self::GlobalThreats => Some("threats"),
            Self::Seismology => Some("seismology"),
            Self::Stocks => Some("stocks"),
            Self::Weather => Some("weather"),
            Self::WeatherRadar => Some("radar"),
            Self::Solar => Some("solar"),
            Self::AuroralOval => Some("aurora"),
            Self::EarthContactSheet => Some("earth-epic"),
            Self::RadioAbsorption => Some("drap"),
            Self::FireballArchive => Some("fireballs"),
            Self::ExoplanetAtlas => Some("exoplanets"),
            Self::FlybyDesk => Some("flyby"),
            Self::Magnetometer => Some("magnetometer"),
            Self::EarthRotation => Some("earth_rotation"),
            Self::DartTsunami => Some("dart"),
            Self::SoundingDesk => Some("sounding"),
            Self::OceanDrifters => Some("drifters"),
            Self::Coastal => Some("coastal"),
            Self::GridPulse => Some("grid"),
            Self::RiverGauge => Some("river"),
            Self::AirQuality => Some("air"),
            Self::StatusDeck => Some("service-status"),
            Self::WaveWatch => Some("wave"),
            Self::YieldCurve => Some("treasury"),
            Self::ReleaseRadar => Some("releases"),
            Self::Moon => Some("moon"),
            Self::System => Some("system"),
            Self::Probe => Some("probe"),
            other => crate::ext_registry::source_key(other),
        }
    }

    pub fn is_interactive(self) -> bool {
        crate::keymap::is_interactive(self)
    }
}

pub struct SceneState<'a> {
    /// Allow compact plots on a wall, in a preview, or when the terminal
    /// cannot show the full native layout.
    pub tiled: bool,
    pub tick: u64,
    pub clock: u64,
    pub seed: u64,
    pub rotation: u64,
    pub mesh: crate::mesh::Mesh,
    pub camera: crate::input::OrbitCamera,
    pub scope_mode: crate::scope::ScopeMode,
    pub plasma_mode: crate::plasma::PlasmaMode,
    pub plasma_salt: u64,
    pub starfield_mode: crate::starfield::StarfieldMode,
    pub starfield_salt: u64,
    pub matrix_mode: crate::matrix::MatrixMode,
    pub matrix_salt: u64,
    pub air_projection: crate::map_proj::AirProjection,
    pub opsec_ctrl: crate::opsec::OpsecCtrl,
    pub global_threat_ctrl: crate::global_threats::GlobalThreatCtrl,
    pub seismic_ctrl: crate::seismology::SeismicCtrl,
    pub radar_ctrl: crate::radar_view::RadarCtrl,
    pub aurora_ctrl: crate::aurora_view::AuroraCtrl,
    pub accent: Color,
    pub ascii: bool,
    pub reduced_color: bool,
    pub reactive: bool,
    pub telemetry_page: crate::telemetry::Page,
    pub telemetry_ctrl: crate::telemetry::TelemetryCtrl,
    pub tracking: Option<&'a crate::tracking::Tracking>,
    pub audio: Option<&'a crate::audio::AudioFrame>,
    pub signals: Option<&'a crate::signals::SignalBus>,
    pub probe: Option<&'a crate::probe::ProbeSpec>,
    pub observer: (&'a str, f64, f64),
    pub demo: bool,
    pub snapshots: &'a dyn crate::model::SnapshotLookup,
}

impl<'a> SceneState<'a> {
    #[cfg(test)]
    pub(crate) fn demo_for_test(
        snapshots: &'a dyn crate::model::SnapshotLookup,
        tracking: &'a crate::tracking::Tracking,
    ) -> Self {
        Self {
            tiled: false,
            tick: 120,
            clock: 1_791_072_300,
            seed: 42,
            rotation: 0,
            mesh: crate::mesh::Mesh::Torus,
            camera: crate::input::OrbitCamera::default(),
            scope_mode: crate::scope::ScopeMode::default(),
            plasma_mode: crate::plasma::PlasmaMode::default(),
            plasma_salt: 0,
            starfield_mode: crate::starfield::StarfieldMode::default(),
            starfield_salt: 0,
            matrix_mode: crate::matrix::MatrixMode::default(),
            matrix_salt: 0,
            air_projection: crate::map_proj::AirProjection::default(),
            opsec_ctrl: crate::opsec::OpsecCtrl::default(),
            global_threat_ctrl: crate::global_threats::GlobalThreatCtrl::default(),
            seismic_ctrl: crate::seismology::SeismicCtrl::default(),
            radar_ctrl: crate::radar_view::RadarCtrl::default(),
            aurora_ctrl: crate::aurora_view::AuroraCtrl::default(),
            accent: Color::Green,
            ascii: false,
            reduced_color: false,
            reactive: false,
            telemetry_page: crate::telemetry::Page::Overview,
            telemetry_ctrl: crate::telemetry::TelemetryCtrl::default(),
            tracking: Some(tracking),
            audio: None,
            signals: None,
            probe: None,
            observer: ("San Francisco", 37.7749, -122.4194),
            demo: true,
            snapshots,
        }
    }
}

pub fn render(buf: &mut Buffer, rect: Rect, kind: Kind, state: &SceneState) {
    if rect.width == 0 || rect.height == 0 {
        return;
    }
    match kind {
        Kind::Globe => globe(buf, rect, state),
        Kind::Satellites | Kind::Flights => tracking_board(buf, rect, kind, state),
        Kind::Threats => threat_board(buf, rect, state),
        Kind::GlobalThreats => global_threat_board(buf, rect, state),
        Kind::System => host_board(buf, rect, state),
        Kind::Coastal => crate::coastal_view::render(buf, rect, state),
        Kind::GridPulse => crate::grid_view::render(buf, rect, state),
        Kind::RiverGauge => crate::river_view::render(buf, rect, state),
        Kind::AirQuality => crate::air_view::render(buf, rect, state),
        Kind::StatusDeck => crate::status_view::render(buf, rect, state),
        Kind::WaveWatch => crate::wave_view::render(buf, rect, state),
        Kind::YieldCurve => crate::treasury_view::render(buf, rect, state),
        Kind::ReleaseRadar => crate::release_view::render(buf, rect, state),
        Kind::Stocks | Kind::Weather | Kind::Solar | Kind::Moon => feed(buf, rect, kind, state),
        Kind::Matrix => {
            crate::matrix::render(buf, rect, state, state.matrix_mode, state.matrix_salt)
        }
        Kind::Code => streams::code(buf, rect, state),
        Kind::Hex => streams::hex(buf, rect, state),
        Kind::Logs => logs(buf, rect, state),
        Kind::Passwords => streams::cipher(buf, rect, state),
        Kind::Randomart => streams::randomart(buf, rect, state),
        Kind::Banners => streams::banners(buf, rect, state),
        Kind::Trees | Kind::Transfers => host_table(buf, rect, state, kind),
        Kind::Manuals => streams::manual(buf, rect, state.ascii),
        Kind::Files => files(buf, rect, state),
        Kind::Ascii => streams::ship(buf, rect, state),
        Kind::Starfield => {
            crate::starfield::render(buf, rect, state, state.starfield_mode, state.starfield_salt)
        }
        Kind::Wireframe => crate::ascii_scenes::wireframe(buf, rect, state),
        Kind::Plasma => crate::plasma::render(buf, rect, state),
        Kind::Scope => crate::scope::render(buf, rect, state),
        Kind::PulseLog => pulse_board(buf, rect, state),
        Kind::Probe => probe_board(buf, rect, state),
        Kind::Opsec => crate::opsec::render(buf, rect, state),
        Kind::Seismology => seismology_board(buf, rect, state),
        Kind::WeatherRadar => radar_board(buf, rect, state),
        Kind::AuroralOval => crate::aurora_view::render_ctrl(buf, rect, state, state.aurora_ctrl),
        Kind::EarthContactSheet => crate::earth_contact_view::render(buf, rect, state),
        Kind::RadioAbsorption => crate::radio_view::render(buf, rect, state),
        Kind::FireballArchive => crate::fireball_view::render(buf, rect, state),
        Kind::ExoplanetAtlas => crate::exoplanet_view::render(buf, rect, state),
        Kind::FlybyDesk => crate::flyby_view::render(buf, rect, state),
        Kind::Magnetometer => crate::magnetometer_view::render(buf, rect, state),
        Kind::EarthRotation => crate::earth_rotation_view::render(buf, rect, state),
        Kind::DartTsunami => crate::dart_view::render(buf, rect, state),
        Kind::SoundingDesk => crate::sounding_view::render(buf, rect, state),
        Kind::MarsRelief => crate::mars_view::render(buf, rect, state),
        Kind::EclipseShadow => crate::eclipse_view::render(buf, rect, state),
        Kind::OceanDrifters => crate::drifters_view::render(buf, rect, state),
        Kind::SolarButterfly => crate::butterfly_view::render(buf, rect, state),
        Kind::SaturnOccultation => crate::saturn_uvis_view::render(buf, rect, state),
        Kind::SubsurfaceLab => crate::subsurface_view::render(buf, rect, state),
        Kind::PolarIce => crate::polar_ice_view::render(buf, rect, state),
        Kind::OceanCargo => crate::ocean_cargo_view::render(buf, rect, state),
        Kind::CanyonRelief => crate::canyon_relief::render(buf, rect, state),
        Kind::TransitLab => crate::transit_lab::render(buf, rect, state),
        Kind::Ridgecrest => crate::ridgecrest::render(buf, rect, state),
        Kind::Whodis => crate::whodis_view::render(buf, rect, state),
        Kind::SolarRadio => crate::solar_radio::render(buf, rect, state),
        Kind::AerosolPrism => crate::aerosol_prism::render(buf, rect, state),
        Kind::GridEclipse => crate::grid_eclipse::render(buf, rect, state),
        Kind::WaveSpectrum => crate::wave_spectrum::render(buf, rect, state),
        Kind::KilaueaPressure => crate::kilauea_pressure::render(buf, rect, state),
        Kind::CascadiaGps => crate::cascadia_gps::render(buf, rect, state),
        Kind::SierraSnow => crate::sierra_snow::render(buf, rect, state),
        Kind::Wasp39 => crate::wasp39::render(buf, rect, state),
        Kind::Supernova => crate::supernova::render(buf, rect, state),
        Kind::SocketMatrix
        | Kind::PathPrism
        | Kind::PodForge
        | Kind::LanReef
        | Kind::TraceLab
        | Kind::LogRadar
        | Kind::BgpStorm
        | Kind::PatchGravity
        | Kind::TorMesh
        | Kind::CtFrontier
        | Kind::MempoolQuarry
        | Kind::OoniPressure
        | Kind::ClockOrrery
        | Kind::EhtArray
        | Kind::CosmicImpact
        | Kind::HarborClockwork
        | Kind::GridHum
        | Kind::GammaLab
        | Kind::RfFoundry
        | Kind::DsnNow
        | Kind::FleetRack => crate::ext_registry::render(buf, rect, kind, state),
        other => {
            let instrument = crate::observatories::get(other).expect("registered channel renderer");
            (instrument.render)(buf, rect, state);
        }
    }
}

fn seismology_board(buf: &mut Buffer, rect: Rect, state: &SceneState) {
    let report = state
        .snapshots
        .get("seismology")
        .and_then(|s| s.seismic.as_deref());
    crate::seismology::render(buf, rect, report, state);
}

fn radar_board(buf: &mut Buffer, rect: Rect, state: &SceneState) {
    let report = state
        .snapshots
        .get("radar")
        .and_then(|s| s.radar.as_deref());
    crate::radar_view::render(buf, rect, report, state);
}

fn pulse_board(buf: &mut Buffer, rect: Rect, state: &SceneState) {
    let fallback = crate::signals::SignalBus::default();
    let bus = state.signals.unwrap_or(&fallback);
    crate::pulse_view::render(
        buf,
        rect,
        bus,
        state.clock,
        state.ascii,
        crate::holo::grid::graphical(state),
    );
}

fn probe_board(buf: &mut Buffer, rect: Rect, state: &SceneState) {
    let Some((snapshot, top)) = observed_feed(buf, rect, state, "probe") else {
        return;
    };
    let area = below(rect, top);
    if snapshot.values.is_empty() && snapshot.histories.get("probe").is_none_or(Vec::is_empty) {
        return empty_feed(buf, area, state, "AWAITING PROBE");
    }
    crate::probe_view::render(buf, area, state.probe, snapshot, state.ascii);
}

fn ink(state: &SceneState, color: Color) -> Color {
    if state.reduced_color {
        Color::White
    } else {
        crate::theme::ink(color)
    }
}

fn put(buf: &mut Buffer, rect: Rect, x: usize, y: usize, text: &str, color: Color) {
    if x >= rect.width as usize || y >= rect.height as usize {
        return;
    }
    buf.set_stringn(
        rect.x + x as u16,
        rect.y + y as u16,
        text,
        rect.width as usize - x,
        Style::default().fg(color),
    );
}

fn hash(mut x: u64) -> u64 {
    x ^= x >> 30;
    x = x.wrapping_mul(0xbf58476d1ce4e5b9);
    x ^= x >> 27;
    x = x.wrapping_mul(0x94d049bb133111eb);
    x ^ (x >> 31)
}

fn log_clock(clock: u64) -> String {
    if clock == 0 {
        "--:--:--".into()
    } else {
        format!(
            "{:02}:{:02}:{:02}",
            clock / 3600 % 24,
            clock / 60 % 60,
            clock % 60
        )
    }
}

fn globe(buf: &mut Buffer, rect: Rect, state: &SceneState) {
    crate::holo::geo::render_globe(buf, rect, state);
}

fn below(rect: Rect, rows: usize) -> Rect {
    let n = (rows as u16).min(rect.height);
    Rect::new(rect.x, rect.y + n, rect.width, rect.height - n)
}

fn observed_feed<'a>(
    buf: &mut Buffer,
    rect: Rect,
    state: &'a SceneState,
    key: &str,
) -> Option<(&'a Snapshot, usize)> {
    let Some(snapshot) = state.snapshots.get(key) else {
        empty_feed(buf, rect, state, "AWAITING SOURCE");
        return None;
    };
    if let Some(error) = &snapshot.error {
        put(buf, rect, 1, 0, error, ink(state, Color::Yellow));
    }
    if !snapshot.has_observations() {
        empty_feed(buf, rect, state, "SOURCE UNAVAILABLE");
        return None;
    }
    Some((snapshot, usize::from(snapshot.error.is_some())))
}

// Compact panes and their mouse hit tests must choose the same presentation.
fn show_track_map(rect: Rect, kind: Kind, snapshot: &Snapshot, table: bool, tiled: bool) -> bool {
    !table
        && (tiled
            || rect.height >= 11
            || snapshot.points.first().is_some_and(|p| match kind {
                Kind::Satellites => p.orbit.is_some(),
                Kind::Flights => p.aircraft.is_some(),
                _ => false,
            }))
}

fn tracking_board(buf: &mut Buffer, rect: Rect, kind: Kind, state: &SceneState) {
    let key = kind.source_key().expect("tracking feed");
    let Some((snapshot, top)) = observed_feed(buf, rect, state, key) else {
        return;
    };
    let area = below(rect, top);
    if area.is_empty() {
        return;
    }
    let track = state.tracking.cloned().unwrap_or_default();
    if track.radar {
        let idx = track.index(snapshot, state.tick);
        let obs = crate::pass_radar::Observer {
            name: state.observer.0,
            lat: state.observer.1,
            lon: state.observer.2,
        };
        crate::pass_radar::render(buf, area, &snapshot.points, idx, obs, state.ascii);
    } else if show_track_map(rect, kind, snapshot, track.table, state.tiled) {
        crate::maps::render(buf, area, kind, state, snapshot);
    } else {
        track_list(buf, area, kind, state, snapshot, &track);
    }
}

/// The title, column headers and optional bottom legend are never selectable.
fn track_list_layout(
    area: Rect,
    kind: Kind,
    state: &SceneState,
    table: bool,
) -> (Rect, Option<Rect>) {
    if table && let Some((list, map)) = crate::maps::list_layout(area, state) {
        return (list, Some(map));
    }
    let mut list = below(area, 1);
    let legend = kind == Kind::Satellites || (table && area.width >= 28);
    if legend && area.height >= 5 {
        list.height -= 1;
    }
    (list, None)
}

fn track_list(
    buf: &mut Buffer,
    area: Rect,
    kind: Kind,
    state: &SceneState,
    snapshot: &Snapshot,
    track: &crate::tracking::Tracking,
) {
    use crate::theme::{self, bold, fg, row, write};
    let (list, map) = track_list_layout(area, kind, state, track.table);
    let orbital = kind == Kind::Satellites;
    let count = snapshot.points.len();
    let pal = theme::pal();
    let heading = match (area.width >= 50, orbital) {
        (true, true) => format!(" ORBITAL OBJECTS / {count} TRACKED"),
        (true, false) => format!(" AIRCRAFT / {count} IN RESPONSE"),
        (false, true) => format!(" {count} OBJECTS"),
        (false, false) => format!(" {count} AIRCRAFT"),
    };
    write(buf, row(area, 0), &heading, bold(pal.secondary));
    if count == 0 {
        let notice = if orbital {
            "NO OBJECTS MATCH SELECTION"
        } else {
            "NO AIRCRAFT IN RESPONSE"
        };
        theme::ellipsize(buf, row(list, 0), notice, fg(pal.muted));
        return;
    }
    let (first, locked) = track.selection(snapshot, state.tick);
    draw_list_tour_pill(buf, area, 0, locked, state);
    track_columns(buf, row(list, 0), orbital);
    let body = below(list, 1);
    for i in 0..count.min(usize::from(body.height)) {
        let p = &snapshot.points[(first + i) % count];
        let style = if i == 0 {
            bold(pal.primary)
        } else {
            fg(pal.text)
        };
        draw_track_row(buf, row(body, i as u16), p, orbital, style);
    }
    if let Some(map) = map {
        crate::maps::list_map(buf, map, kind, state, snapshot);
    } else if track.table && area.width >= 28 {
        list_hint(buf, area, state);
    } else if orbital {
        satellite_track(buf, area, state, snapshot);
    }
}

fn track_columns(buf: &mut Buffer, line: Rect, orbital: bool) {
    use crate::theme::{self, MUTED, fg};
    let label = if orbital { "OBJECT" } else { "CALLSIGN" };
    let unit = if orbital { "ALT KM" } else { "SPEED M/S" };
    let unit = if line.width >= 24 {
        unit
    } else if orbital {
        "KM"
    } else {
        "M/S"
    };
    let head = theme::trailing(buf, line, unit, fg(MUTED));
    let name = if line.width >= 50 {
        track_coordinates(buf, head, "LAT", "LON", fg(MUTED))
    } else {
        head
    };
    theme::ellipsize(buf, name, label, fg(MUTED));
}

fn track_coordinates(buf: &mut Buffer, head: Rect, lat: &str, lon: &str, style: Style) -> Rect {
    if head.width < 39 {
        return head;
    }
    let coords = Rect::new(head.x + 20, head.y, 18, head.height);
    crate::theme::write(buf, coords, &format!("{lat:>7}  {lon:>7}"), style);
    Rect { width: 19, ..head }
}

fn draw_track_row(
    buf: &mut Buffer,
    line: Rect,
    p: &crate::model::Point,
    orbital: bool,
    style: Style,
) {
    let value = if orbital {
        format!("{:.1}", p.value)
    } else {
        crate::maps::speed(p)
    };
    let head = crate::theme::trailing(buf, line, &value, style);
    let name = if line.width >= 50 {
        track_coordinates(
            buf,
            head,
            &format!("{:.2}", p.lat),
            &format!("{:.2}", p.lon),
            style,
        )
    } else {
        head
    };
    crate::theme::ellipsize(buf, name, &p.label, style);
}

fn satellite_track(buf: &mut Buffer, rect: Rect, state: &SceneState, snapshot: &Snapshot) {
    if rect.width < 20 || rect.height < 5 {
        return;
    }
    let y = rect.height as usize - 1;
    let width = rect.width.saturating_sub(3) as usize;
    put(
        buf,
        rect,
        1,
        y,
        &"-".repeat(width),
        ink(state, Color::DarkGray),
    );
    for point in snapshot.points.iter().take(100) {
        let x = ((point.lon + 180.0).rem_euclid(360.0) / 360.0 * width as f64) as usize;
        put(
            buf,
            rect,
            1 + x.min(width.saturating_sub(1)),
            y,
            "*",
            ink(state, Color::Yellow),
        );
    }
}

fn list_tour_pill(rect: Rect, top: usize) -> Option<Rect> {
    (rect.width >= 26 && rect.height as usize > top)
        .then(|| Rect::new(rect.right().saturating_sub(7), rect.y + top as u16, 6, 1))
}

fn draw_list_tour_pill(buf: &mut Buffer, rect: Rect, top: usize, locked: bool, state: &SceneState) {
    use crate::theme::{AMBER, BAR, BASE, TEAL, bold, write};
    use ratatui::style::Modifier;
    let Some(pill) = list_tour_pill(rect, top) else {
        return;
    };
    let tag = if locked { "[LOCK]" } else { "[TOUR]" };
    let style = if state.reduced_color {
        if locked {
            Style::default()
                .fg(Color::White)
                .add_modifier(Modifier::BOLD | Modifier::REVERSED)
        } else {
            Style::default().fg(Color::White)
        }
    } else if locked {
        bold(BASE).bg(AMBER)
    } else {
        bold(TEAL).bg(BAR)
    };
    buf.set_style(pill, style);
    write(buf, pill, tag, style);
}

pub(crate) fn tracked_list_hits(
    rect: Rect,
    kind: Kind,
    state: &SceneState,
) -> (Option<Rect>, Vec<(Rect, u16)>) {
    let key = match kind {
        Kind::Satellites => "satellites",
        Kind::Flights => "flights",
        _ => return (None, Vec::new()),
    };
    let Some(snapshot) = state.snapshots.get(key) else {
        return (None, Vec::new());
    };
    if !snapshot.has_observations() || snapshot.points.is_empty() {
        return (None, Vec::new());
    }
    let top = usize::from(snapshot.error.is_some());
    let track = state.tracking.cloned().unwrap_or_default();
    if track.radar {
        return (None, Vec::new());
    }
    if show_track_map(rect, kind, snapshot, track.table, state.tiled) {
        let map = Rect::new(
            rect.x,
            rect.y + top as u16,
            rect.width,
            rect.height.saturating_sub(top as u16),
        );
        let pill = crate::maps::tour_pill_rect(map);
        return ((!pill.is_empty()).then_some(pill), Vec::new());
    }
    let tour = list_tour_pill(rect, top);
    let (list, _) = track_list_layout(below(rect, top), kind, state, track.table);
    let body = below(list, 1);
    let offset = track.index(snapshot, state.tick);
    let count = snapshot.points.len();
    let hits = (0..usize::from(body.height).min(count))
        .map(|i| {
            let idx = (offset + i) % count;
            (crate::theme::row(body, i as u16), idx as u16)
        })
        .collect();
    (tour, hits)
}

fn list_hint(buf: &mut Buffer, r: Rect, state: &SceneState) {
    if r.height >= 5 {
        let line = crate::theme::row(r, r.height - 1);
        for x in line.left()..line.right() {
            buf[(x, line.y)].set_char(' ');
        }
        put(
            buf,
            line,
            0,
            0,
            "W/S/Click Pick   V Map   T Lock/Tour",
            ink(state, Color::DarkGray),
        );
    }
}

fn clipped_label(label: &str, width: usize) -> String {
    label.chars().take(width).collect()
}

fn global_threat_board(buf: &mut Buffer, rect: Rect, state: &SceneState) {
    let Some((snapshot, top)) = observed_feed(buf, rect, state, "threats") else {
        return;
    };
    if let Some(report) = snapshot.threats.as_deref() {
        crate::global_threats::render(buf, below(rect, top), report, state);
        return;
    }
    put(
        buf,
        rect,
        1,
        top,
        "AWAITING NETAPI GLOBAL THREAT FEED",
        ink(state, Color::DarkGray),
    );
}

fn threat_board(buf: &mut Buffer, rect: Rect, state: &SceneState) {
    let Some((snapshot, top)) = observed_feed(buf, rect, state, "threats") else {
        return;
    };
    if let Some(report) = snapshot.threats.as_deref() {
        crate::threat_view::render(buf, below(rect, top), report, state);
        return;
    }
    put(
        buf,
        rect,
        1,
        top,
        if rect.width < 50 {
            "REPORTED HITS"
        } else {
            "SOURCE REPORTS / INDICATORS"
        },
        ink(state, Color::Magenta),
    );
    let max_hits = snapshot
        .lines
        .iter()
        .filter_map(|line| reported_hits(line))
        .max()
        .unwrap_or(0);
    let rows = (rect.height as usize).saturating_sub(top + 1);
    for (index, line) in snapshot.lines.iter().take(rows).enumerate() {
        let y = top + 1 + index;
        if let Some(hits) = reported_hits(line) {
            threat_hit_row(buf, rect, state, y, line, hits, max_hits);
        } else {
            put(buf, rect, 1, y, line, ink(state, Color::White));
        }
    }
}

fn reported_hits(line: &str) -> Option<u64> {
    let value = line.strip_suffix(" HITS")?.split_whitespace().last()?;
    value.parse().ok()
}

fn threat_hit_row(
    buf: &mut Buffer,
    rect: Rect,
    state: &SceneState,
    y: usize,
    line: &str,
    hits: u64,
    max_hits: u64,
) {
    let width = if rect.width < 50 {
        rect.width.saturating_sub(20).min(6)
    } else {
        rect.width.saturating_sub(36)
    } as usize;
    let filled = if max_hits == 0 {
        0
    } else {
        ((hits as f64 / max_hits as f64) * width as f64).round() as usize
    };
    let bar = if state.ascii { '#' } else { '█' };
    let bars: String = std::iter::repeat_n(bar, filled.min(width)).collect();
    let count = format!("{hits} HITS");
    let label_width = (rect.width as usize).saturating_sub(count.len() + width + 3);
    let label = clipped_label(
        line.split_whitespace().next().unwrap_or_default(),
        label_width,
    );
    put(
        buf,
        rect,
        1,
        y,
        &format!("{label:<label_width$} {count} {bars}"),
        ink(state, Color::Magenta),
    );
}

#[cfg(test)]
fn is_land(lat: f64, lon: f64) -> bool {
    let lat_idx = ((90.0 - lat).clamp(0.0, 179.0)) as usize;
    let lon_idx = ((lon + 180.0).rem_euclid(360.0)) as usize;
    crate::holo::geo::mask_is_land(crate::holo::geo::land_mask(), lat_idx, lon_idx)
}

fn feed(buf: &mut Buffer, rect: Rect, kind: Kind, state: &SceneState) {
    if kind == Kind::Solar {
        if state.aurora_ctrl.solar_page == crate::aurora_view::SolarPage::HfRadio {
            crate::radio_view::render(buf, rect, state);
            return;
        }
        if let Some(view) = state.aurora_ctrl.solar_page.aurora_view() {
            let mut ctrl = state.aurora_ctrl;
            ctrl.view = view;
            crate::aurora_view::render_ctrl(buf, rect, state, ctrl);
            return;
        }
    }
    let key = kind.source_key().unwrap_or_default();
    let Some(snap) = state.snapshots.get(key) else {
        empty_feed(buf, rect, state, "AWAITING SOURCE");
        return;
    };
    if let Some(error) = &snap.error {
        put(buf, rect, 1, 0, error, ink(state, Color::Yellow));
    }
    let start = usize::from(snap.error.is_some());
    if snap.lines.is_empty() && !snap.has_observations() {
        let msg = if snap.error.is_some() {
            "SOURCE UNAVAILABLE"
        } else {
            "AWAITING RECORDS"
        };
        empty_feed(buf, rect, state, msg);
        return;
    }
    render_feed_view(buf, rect, kind, state, snap, start);
}

fn render_feed_view(
    buf: &mut Buffer,
    rect: Rect,
    kind: Kind,
    state: &SceneState,
    snap: &Snapshot,
    start: usize,
) {
    let area = below(rect, start);
    match kind {
        Kind::Solar if snap.error.is_none() || crate::solar_view::has_reading(snap) => {
            crate::solar_view::render(buf, area, state, snap);
        }
        Kind::Weather if !snap.weather.is_empty() => {
            crate::weather_view::render(buf, area, state, snap);
        }
        Kind::Stocks => crate::stocks_view::render(buf, area, snap, state),
        Kind::Moon => crate::moon_view::render(buf, area, snap, state),
        _ => feed_lines(buf, rect, kind, state, snap, start),
    }
}

fn feed_lines(
    buf: &mut Buffer,
    rect: Rect,
    kind: Kind,
    state: &SceneState,
    snap: &Snapshot,
    start: usize,
) {
    let color = match kind {
        Kind::Weather => Color::Cyan,
        Kind::Solar => Color::Yellow,
        Kind::Moon => Color::White,
        _ => Color::Green,
    };
    for (i, line) in snap
        .lines
        .iter()
        .take(rect.height.saturating_sub(start as u16) as usize)
        .enumerate()
    {
        put(buf, rect, 1, start + i, line, ink(state, color));
    }
}

fn host_board(buf: &mut Buffer, rect: Rect, state: &SceneState) {
    let Some((snap, top)) = observed_feed(buf, rect, state, "system") else {
        return;
    };
    let area = below(rect, top);
    if let Some(host) = snap.host.as_deref() {
        crate::telemetry::render(buf, area, state, host);
    } else {
        crate::telemetry::legacy(buf, area, snap, state);
    }
}

fn empty_feed(buf: &mut Buffer, rect: Rect, state: &SceneState, label: &str) {
    let offset = usize::from(label == "SOURCE UNAVAILABLE");
    put(buf, rect, 1, offset, label, ink(state, Color::Cyan));
}

fn logs(buf: &mut Buffer, rect: Rect, state: &SceneState) {
    if !state.demo {
        live_logs(buf, rect, state);
        return;
    }
    const EVENTS: &[&str] = &[
        "ROUTE VERIFIED",
        "BEACON RECEIVED",
        "CACHE ROTATED",
        "PEER DISCOVERED",
        "LINK NOMINAL",
        "FRAME DECODED",
        "HANDSHAKE COMPLETE",
        "EACCES access denied",
        "ETIMEDOUT no reply",
        "EPIPE broken pipe",
        "ENOENT missing path",
    ];
    let count = (rect.width.saturating_add(3) / 31).clamp(1, 4);
    crate::theme::columns(buf, rect, count, state.ascii, |buf, col, lane| {
        for y in 0..col.height {
            let index = u64::from(lane) * u64::from(col.height) + u64::from(y);
            let n = hash(state.seed ^ (state.tick / 12).wrapping_sub(index));
            let clock = log_clock(state.clock.saturating_sub(index));
            let event = EVENTS[n as usize % EVENTS.len()];
            let accent = if event.starts_with('E') {
                Color::Yellow
            } else {
                Color::Green
            };
            streams::log_row(
                buf,
                crate::theme::row(col, y),
                &clock,
                event,
                ink(state, accent),
                state.ascii,
            );
        }
    });
}

struct LiveLog {
    clock: u64,
    tag: &'static str,
    text: String,
    color: Color,
}

fn live_logs(buf: &mut Buffer, rect: Rect, state: &SceneState) {
    let rows = live_log_rows(state);
    if rows.is_empty() {
        crate::holo::grid::standby::local(
            buf,
            rect,
            state,
            Kind::Logs,
            "Awaiting live event telemetry",
        );
        return;
    }
    let count = rows
        .len()
        .div_ceil(usize::from(rect.height))
        .min(usize::from((rect.width / 64).max(1))) as u16;
    crate::theme::columns(buf, rect, count, state.ascii, |buf, col, lane| {
        let start = usize::from(lane) * usize::from(col.height);
        for (y, event) in rows
            .iter()
            .skip(start)
            .take(usize::from(col.height))
            .enumerate()
        {
            let line = format!("{:<4} {}", event.tag, event.text);
            streams::log_row(
                buf,
                crate::theme::row(col, y as u16),
                &log_clock(event.clock),
                &line,
                ink(state, event.color),
                state.ascii,
            );
        }
    });
    let spare = below(rect, rows.len());
    if spare.height >= 5
        && let Some(bus) = state.signals
    {
        crate::pulse_view::timeline(
            buf,
            crate::theme::row(spare, 1),
            below(spare, 2),
            bus,
            state.clock,
        );
    }
}

fn live_log_rows(state: &SceneState) -> Vec<LiveLog> {
    let mut rows = Vec::new();
    state
        .snapshots
        .visit(&mut |key, snap| rows.push(snapshot_log(key, snap)));
    if let Some(bus) = state.signals {
        rows.extend(bus.pulses.iter_recent(64).map(pulse_log));
    }
    rows.sort_by_key(|row| std::cmp::Reverse(row.clock));
    rows
}

fn snapshot_log(key: &str, snap: &Snapshot) -> LiveLog {
    let clock = snap.observed.max(snap.fetched);
    if let Some(error) = &snap.error {
        return LiveLog {
            clock,
            tag: "ERR",
            text: format!("{key} FEED ERROR: {}", crate::model::sanitize(error)),
            color: Color::Yellow,
        };
    }
    let source = if snap.source.is_empty() {
        "local snapshot".into()
    } else {
        crate::model::sanitize(&snap.source)
    };
    LiveLog {
        clock,
        tag: "FEED",
        text: format!(
            "{key} {source} · {} records · {} points",
            snap.lines.len(),
            snap.points.len()
        ),
        color: Color::Cyan,
    }
}

fn pulse_log(event: &crate::signals::PulseEvent) -> LiveLog {
    let color = match event.severity {
        crate::signals::Severity::Info => Color::Green,
        crate::signals::Severity::Warn => Color::Yellow,
        crate::signals::Severity::Crit => Color::Magenta,
    };
    LiveLog {
        clock: event.clock,
        tag: event.severity.tag(),
        text: format!("{} {}", event.source.tag(), event.summary()),
        color,
    }
}

fn host_table(buf: &mut Buffer, rect: Rect, state: &SceneState, kind: Kind) {
    let host = state
        .snapshots
        .get("system")
        .and_then(|s| s.host.as_deref());
    if let Some(host) = host {
        match kind {
            Kind::Trees if !host.tasks.is_empty() => {
                return crate::telemetry::tables::tree(buf, rect, state, host);
            }
            Kind::Transfers if crate::telemetry::tables::transfers(buf, rect, state, host) => {
                return;
            }
            _ => {}
        }
    }
    let label = if kind == Kind::Trees {
        "Awaiting live process telemetry"
    } else {
        "Awaiting live transfer telemetry"
    };
    crate::holo::grid::standby::local(buf, rect, state, kind, label);
}

fn files(buf: &mut Buffer, rect: Rect, state: &SceneState) {
    if !state.demo && crate::dvr::in_replay() {
        put(
            buf,
            rect,
            1,
            0,
            "LIVE-ONLY  [BLACK BOX REPLAY ACTIVE — CWD NOT RECORDED]",
            ink(state, Color::Yellow),
        );
        return;
    }
    let count = (rect.width / 48).clamp(1, 4);
    let entries = if state.demo {
        demo_files(state, usize::from(rect.height) * usize::from(count))
    } else {
        cached_cwd_entries()
    };
    if entries.is_empty() {
        put(
            buf,
            rect,
            1,
            0,
            "No visible entries in current working directory",
            ink(state, Color::DarkGray),
        );
        return;
    }
    let peak = entries
        .iter()
        .map(|entry| entry.size)
        .max()
        .unwrap_or(1)
        .max(1);
    let n = entries
        .len()
        .div_ceil(usize::from(rect.height.saturating_sub(1).max(1)))
        .min(count.into());
    crate::theme::columns(buf, rect, n as u16, state.ascii, |buf, col, lane| {
        let start = usize::from(lane) * usize::from(col.height - 1);
        file_table(buf, col, &entries[start..], peak, state.ascii);
    });
}

fn demo_files(state: &SceneState, count: usize) -> Vec<FileEntry> {
    let tick = (state.tick / 60) as usize;
    PANELS
        .iter()
        .cycle()
        .skip(tick % PANELS.len())
        .take(count.min(PANELS.len()))
        .map(|&kind| {
            let key = kind.config_key();
            FileEntry {
                kind: "FILE",
                size: 1024 + hash(state.seed ^ kind as u64) % 0xffffff,
                name: format!("{key}.dat"),
            }
        })
        .collect()
}

fn file_table(buf: &mut Buffer, r: Rect, entries: &[FileEntry], peak: u64, ascii: bool) {
    use crate::theme::{self, AMBER, TEAL, TEXT, bold, fg};
    let wide = r.width >= 32;
    let title = if wide { "TYPE   NAME" } else { "NAME" };
    streams::header(buf, r, title, "SIZE");
    let entries = &entries[..entries.len().min(usize::from(r.height.saturating_sub(1)))];
    let longest = entries
        .iter()
        .map(|e| ratatui::text::Span::raw(&e.name).width())
        .max()
        .unwrap_or(0)
        .clamp(14, usize::from(u16::MAX - 1)) as u16;
    for (i, entry) in entries.iter().enumerate() {
        let line = theme::row(r, i as u16 + 1);
        let ink = if entry.kind == "DIR" { AMBER } else { TEAL };
        let label = crate::telemetry::bytes(Some(entry.size));
        let mut name = theme::trailing(buf, line, &label, fg(TEXT));
        if wide {
            theme::write(buf, name, entry.kind, bold(ink));
            name.x += 7;
            name.width = (name.width - 7).min(line.width - 17);
        }
        if name.width >= 25 {
            let width = (name.width / 3).max(name.width.saturating_sub(longest + 1));
            name.width -= width + 1;
            let bar = Rect::new(name.right() + 1, line.y, width, 1);
            crate::telemetry::gauge(buf, bar, Some(entry.size as f64 / peak as f64), ink, ascii);
        }
        theme::ellipsize(
            buf,
            name,
            &crate::model::sanitize(&entry.name),
            fg(if wide { TEXT } else { ink }),
        );
    }
}

#[derive(Clone)]
struct FileEntry {
    kind: &'static str,
    size: u64,
    name: String,
}

struct DirCache {
    at: std::time::Instant,
    entries: Vec<FileEntry>,
}

thread_local! {
    static CWD_FILES: std::cell::RefCell<Option<DirCache>> = const { std::cell::RefCell::new(None) };
}

fn cached_cwd_entries() -> Vec<FileEntry> {
    CWD_FILES.with(|cell| {
        let mut cache = cell.borrow_mut();
        if let Some(cached) = cache
            .as_ref()
            .filter(|entry| entry.at.elapsed() < std::time::Duration::from_secs(5))
        {
            return cached.entries.clone();
        }
        let entries = read_cwd_entries();
        *cache = Some(DirCache {
            at: std::time::Instant::now(),
            entries: entries.clone(),
        });
        entries
    })
}

fn read_cwd_entries() -> Vec<FileEntry> {
    let Ok(dir) = std::fs::read_dir(".") else {
        return Vec::new();
    };
    let mut entries: Vec<_> = dir
        .take(512)
        .filter_map(Result::ok)
        .filter_map(file_entry)
        .collect();
    entries.sort_by(file_sort);
    entries.truncate(128);
    entries
}

fn file_entry(entry: std::fs::DirEntry) -> Option<FileEntry> {
    let name = entry.file_name().into_string().ok()?;
    if hidden_or_secret(&name) {
        return None;
    }
    let metadata = entry.metadata().ok()?;
    Some(FileEntry {
        kind: file_kind(&metadata),
        size: metadata.len(),
        name,
    })
}

fn hidden_or_secret(name: &str) -> bool {
    if name.starts_with('.') {
        return true;
    }
    let lower = name.to_ascii_lowercase();
    lower.contains("secret") || secret_key_name(&lower)
}

fn secret_key_name(lower: &str) -> bool {
    [".key", ".pem"]
        .iter()
        .any(|suffix| lower.ends_with(*suffix))
        || ["id_rsa", "id_dsa", "id_ed25519"]
            .iter()
            .any(|prefix| lower.starts_with(*prefix))
}

fn file_kind(metadata: &std::fs::Metadata) -> &'static str {
    if metadata.file_type().is_symlink() {
        "LINK"
    } else if metadata.is_dir() {
        "DIR"
    } else if metadata.is_file() {
        "FILE"
    } else {
        "OTHER"
    }
}

fn file_sort(a: &FileEntry, b: &FileEntry) -> std::cmp::Ordering {
    (b.kind == "DIR")
        .cmp(&(a.kind == "DIR"))
        .then_with(|| a.name.cmp(&b.name))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::Point;
    use std::collections::BTreeMap;

    fn scene_state<'a>(
        demo: bool,
        ascii: bool,
        snapshots: &'a BTreeMap<String, Snapshot>,
        signals: Option<&'a crate::signals::SignalBus>,
    ) -> SceneState<'a> {
        SceneState {
            tiled: false,
            tick: 0,
            clock: 1_791_072_000,
            seed: 1,
            rotation: 0,
            tracking: None,
            telemetry_page: Default::default(),
            telemetry_ctrl: Default::default(),
            audio: None,
            signals,
            probe: None,
            observer: ("San Francisco", 37.77, -122.42),
            demo,
            mesh: Default::default(),
            camera: Default::default(),
            scope_mode: Default::default(),
            plasma_mode: Default::default(),
            plasma_salt: 0,
            starfield_mode: Default::default(),
            starfield_salt: 0,
            matrix_mode: Default::default(),
            matrix_salt: 0,
            air_projection: Default::default(),
            opsec_ctrl: Default::default(),
            global_threat_ctrl: Default::default(),
            seismic_ctrl: Default::default(),
            radar_ctrl: Default::default(),
            aurora_ctrl: Default::default(),
            accent: crate::theme::MINT,
            ascii,
            reduced_color: true,
            reactive: false,
            snapshots,
        }
    }

    fn render_text(
        kind: Kind,
        width: u16,
        height: u16,
        ascii: bool,
        demo: bool,
        snapshots: &BTreeMap<String, Snapshot>,
        signals: Option<&crate::signals::SignalBus>,
    ) -> String {
        let state = scene_state(demo, ascii, snapshots, signals);
        let rect = Rect::new(0, 0, width, height);
        let mut buffer = Buffer::empty(rect);
        render(&mut buffer, rect, kind, &state);
        buffer
            .content
            .chunks(width.max(1) as usize)
            .map(|row| row.iter().map(|cell| cell.symbol()).collect::<String>())
            .collect::<Vec<_>>()
            .join("\n")
    }

    fn live_panel_text(
        kind: Kind,
        snapshots: &BTreeMap<String, Snapshot>,
        signals: Option<&crate::signals::SignalBus>,
        width: u16,
        height: u16,
    ) -> String {
        render_text(kind, width, height, true, false, snapshots, signals)
    }

    fn panel_text(
        kind: Kind,
        snapshot: Option<Snapshot>,
        width: u16,
        height: u16,
        ascii: bool,
    ) -> String {
        let mut snapshots = BTreeMap::new();
        if let Some(snapshot) = snapshot {
            snapshots.insert(kind.source_key().unwrap().into(), snapshot);
        }
        render_text(kind, width, height, ascii, true, &snapshots, None)
    }

    #[test]
    fn geography_and_hash_are_stable() {
        assert!(is_land(40.0, -100.0));
        assert!(!is_land(0.0, -140.0));
        assert_eq!(hash(42), hash(42));
    }

    #[test]
    fn distinct_boards_use_observed_fields() {
        let satellite = Snapshot {
            points: vec![Point {
                lat: 12.25,
                lon: -42.5,
                label: "ISS".into(),
                value: 408.0,
                ..Point::default()
            }],
            ..Snapshot::default()
        };
        let flight = Snapshot {
            points: vec![Point {
                lat: 37.8,
                lon: -122.3,
                label: "FL123".into(),
                value: 220.0,
                ..Point::default()
            }],
            ..Snapshot::default()
        };
        let threat = Snapshot {
            lines: vec![
                "SANS TOP SOURCES    1".into(),
                "192.0.2.1     42 HITS".into(),
            ],
            ..Snapshot::default()
        };
        let sat = panel_text(Kind::Satellites, Some(satellite), 80, 10, true);
        let air = panel_text(Kind::Flights, Some(flight), 80, 10, true);
        let net = panel_text(Kind::Threats, Some(threat), 80, 10, true);
        assert!(sat.contains("ISS") && sat.contains("408.0") && sat.contains("ORBITAL"));
        assert!(air.contains("FL123") && air.contains("220.0") && air.contains("SPEED M/S"));
        assert!(net.contains("192.0.2.1") && net.contains("42 HITS") && net.contains('#'));
        assert!(!sat.contains("RADAR") && !air.contains("RADAR") && !net.contains("RADAR"));
    }

    #[test]
    fn missing_feeds_and_small_rectangles_stay_bounded() {
        for kind in [Kind::Satellites, Kind::Flights, Kind::Threats] {
            assert!(panel_text(kind, None, 40, 8, true).contains("AWAITING SOURCE"));
            for (width, height) in [(1, 1), (8, 3), (19, 7)] {
                let _ = panel_text(kind, Some(Snapshot::default()), width, height, true);
            }
        }
    }

    #[test]
    fn compact_boards_keep_values_visible() {
        let satellite = Snapshot {
            points: vec![Point {
                lat: 12.25,
                lon: -42.5,
                label: "LONG-SATELLITE-LABEL-123".into(),
                value: 408.0,
                ..Point::default()
            }],
            ..Snapshot::default()
        };
        let flight = Snapshot {
            points: vec![Point {
                lat: 37.8,
                lon: -122.3,
                label: "LONG-FLIGHT-CALLSIGN-123".into(),
                value: 220.0,
                ..Point::default()
            }],
            ..Snapshot::default()
        };
        let threat = Snapshot {
            lines: vec![
                "SANS TOP SOURCES    1".into(),
                "192.0.2.1     42 HITS".into(),
            ],
            ..Snapshot::default()
        };
        let sat = panel_text(Kind::Satellites, Some(satellite), 27, 8, true);
        let air = panel_text(Kind::Flights, Some(flight), 27, 8, true);
        let net = panel_text(Kind::Threats, Some(threat), 27, 8, true);
        assert!(sat.contains("408.0") && sat.contains("ALT KM"));
        assert!(air.contains("220.0") && air.contains("M/S"));
        assert!(net.contains("42 HITS") && net.contains('#'));
        assert!(!sat.contains("12.25") && !air.contains("37.80"));
    }

    fn host_snapshot(host: crate::metrics::Host) -> Snapshot {
        Snapshot {
            id: "system".into(),
            source: "test host metrics".into(),
            observed: 100,
            fetched: 100,
            host: Some(std::sync::Arc::new(host)),
            ..Snapshot::default()
        }
    }

    fn sources_with_host(host: crate::metrics::Host) -> BTreeMap<String, Snapshot> {
        BTreeMap::from([("system".into(), host_snapshot(host))])
    }

    #[test]
    fn live_trees_render_real_process_rows_and_honest_fallback() {
        let host = crate::metrics::Host {
            tasks: vec![
                crate::metrics::Task {
                    pid: 4243,
                    ppid: 4242,
                    state: 'S',
                    name: "child".into(),
                    cpu: Some(99.0),
                    rss: Some(1024),
                    ..crate::metrics::Task::default()
                },
                crate::metrics::Task {
                    pid: 4242,
                    ppid: 1,
                    state: 'R',
                    name: "worker".into(),
                    cmdline: "worker --live".into(),
                    cpu: Some(12.5),
                    rss: Some(2 * 1024 * 1024),
                    ..crate::metrics::Task::default()
                },
            ],
            ..crate::metrics::Host::default()
        };
        let shown = live_panel_text(Kind::Trees, &sources_with_host(host), None, 90, 8);
        assert!(shown.contains("4242"));
        assert!(shown.contains("12.5"));
        assert!(shown.contains("2.0 MiB"));
        assert!(shown.contains("worker --live"));
        assert!(shown.find("worker --live") < shown.find("child"));

        let empty = sources_with_host(crate::metrics::Host::default());
        let waiting = live_panel_text(Kind::Trees, &empty, None, 80, 6);
        assert!(waiting.contains("Awaiting live process telemetry"));
    }

    #[test]
    fn live_transfers_render_real_interface_and_disk_rates() {
        let host = crate::metrics::Host {
            interfaces: Some(vec![crate::metrics::Device {
                name: "eth0".into(),
                rate: crate::metrics::Traffic {
                    incoming: Some(1024.0),
                    outgoing: Some(2048.0),
                },
                ..crate::metrics::Device::default()
            }]),
            disks: Some(vec![crate::metrics::Device {
                name: "sda".into(),
                rate: crate::metrics::Traffic {
                    incoming: Some(4096.0),
                    outgoing: Some(8192.0),
                },
                ..crate::metrics::Device::default()
            }]),
            ..crate::metrics::Host::default()
        };
        let shown = live_panel_text(Kind::Transfers, &sources_with_host(host), None, 90, 10);
        assert!(shown.contains("NET eth0 RX"));
        assert!(shown.contains("NET eth0 TX"));
        assert!(shown.contains("DSK sda R"));
        assert!(shown.contains("DSK sda W"));
        assert!(shown.contains("1.0 KiB/s"));
        assert!(shown.contains("8.0 KiB/s"));
        assert!(shown.contains('#'));
    }

    #[test]
    fn live_logs_render_signal_events_and_snapshot_status() {
        let mut signals = crate::signals::SignalBus::default();
        signals.pulses.push(crate::signals::PulseEvent::new(
            101,
            crate::signals::Severity::Warn,
            crate::signals::PulseSource::Host,
            Some(Kind::System),
            "worker pressure high",
        ));
        let mut snapshots = sources_with_host(crate::metrics::Host::default());
        snapshots.insert(
            "flights".into(),
            Snapshot {
                id: "flights".into(),
                observed: 99,
                error: Some("upstream timeout".into()),
                ..Snapshot::default()
            },
        );
        let shown = live_panel_text(Kind::Logs, &snapshots, Some(&signals), 100, 10);
        assert!(shown.contains("WARN HOST worker pressure high"));
        assert!(shown.contains("system test host metrics"));
        assert!(shown.contains("flights FEED ERROR: upstream timeout"));
        assert!(!shown.contains("ROUTE VERIFIED"));
    }

    #[test]
    fn live_files_render_real_cwd_entries_without_dotfiles() {
        let empty = BTreeMap::new();
        let shown = live_panel_text(Kind::Files, &empty, None, 100, 40);
        assert!(shown.contains("TYPE"));
        assert!(shown.contains("Cargo.toml"));
        assert!(shown.contains("src"));
        assert!(shown.contains("FILE"));
        assert!(shown.contains("DIR"));
        assert!(!shown.contains(".git"));
        assert!(!shown.contains(".env"));
    }

    #[test]
    fn kind_registry_arrays_match_panels_and_serde_keys() {
        let mut seen = std::collections::BTreeSet::new();
        for &kind in PANELS {
            assert!(
                seen.insert(kind as usize),
                "duplicate Kind in PANELS: {kind:?}"
            );
            assert!(!kind.title().is_empty());
            assert!(!kind.description().is_empty());
            let serde_key = serde_json::to_string(&kind).unwrap();
            assert_eq!(
                serde_key,
                format!("\"{}\"", kind.config_key()),
                "Kind::{kind:?} config_key drift"
            );
        }
        assert_eq!(seen.len(), PANELS.len());
    }

    #[test]
    fn live_globe_reports_empty_or_failed_feeds() {
        let empty = BTreeMap::new();
        let waiting = live_panel_text(Kind::Globe, &empty, None, 90, 14);
        assert!(waiting.contains("AWAITING LIVE FEEDS"));
        assert!(!waiting.contains("000 CONTACTS"));

        let mut failed = BTreeMap::new();
        failed.insert(
            "satellites".into(),
            Snapshot {
                error: Some("upstream timeout".into()),
                ..Snapshot::default()
            },
        );
        let shown = live_panel_text(Kind::Globe, &failed, None, 100, 14);
        assert!(shown.contains("FEED ERROR: upstream timeout"));
    }

    #[test]
    fn partial_solar_feed_gives_only_available_histories_room() {
        let mut solar = Snapshot {
            lines: vec!["Last contact 06:00 UTC".into()],
            error: Some("Feed offline".into()),
            ..Snapshot::default()
        };
        let panel = |s| panel_text(Kind::Solar, Some(s), 80, 20, true);
        let status = panel(solar.clone());
        assert!(status.contains("Last contact") && !status.contains("SOLAR DISC"));
        for (key, label, value) in [("xray", "GOES X-RAY", 0.0001), ("kp", "PLANETARY Kp", 3.)] {
            solar.histories.clear();
            solar.histories.insert(key.into(), vec![value; 10]);
            let text = panel(solar.clone());
            assert!(text.contains(label) && text.contains("Feed offline"));
            assert!(!text.contains("History unavailable"));
        }
    }

    #[test]
    fn solar_aurora_view_renders_even_when_solar_snapshot_is_missing_or_failed() {
        let mut aurora = Snapshot::default();
        crate::aurora_view::demo(&mut aurora, 7);
        let mut failed_solar = Snapshot {
            error: Some("SWPC solar outage".into()),
            ..Snapshot::default()
        };
        failed_solar.lines.clear();
        for snapshots in [
            BTreeMap::from([("aurora".into(), aurora.clone())]),
            BTreeMap::from([("aurora".into(), aurora), ("solar".into(), failed_solar)]),
        ] {
            let mut state = scene_state(false, true, &snapshots, None);
            state.aurora_ctrl.solar_page = crate::aurora_view::SolarPage::TwinPoles;
            let rect = Rect::new(0, 0, 80, 22);
            let mut buf = Buffer::empty(rect);
            render(&mut buf, rect, Kind::Solar, &state);
            let text: String = buf.content.iter().map(|cell| cell.symbol()).collect();
            assert!(text.contains("AURORAL OVAL"), "{text}");
            assert!(!text.contains("AWAITING SOURCE"), "{text}");
            assert!(!text.contains("SOURCE UNAVAILABLE"), "{text}");
        }
    }
}
