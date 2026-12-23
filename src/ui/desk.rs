use super::*;
use crate::{
    holo::hud::PaneFocus,
    keymap::FocusMode,
    layout::{DeskZone, HitMap, HitTarget, Navigation},
    theme::{AMBER, BAR, BASE, EDGE, MINT, MUTED, TEAL, TEXT, bold, fg, right, row, write},
};
use ratatui::text::Span;

fn display_indices(state: &ViewState) -> Vec<usize> {
    if matches!(state.screen, Screen::Fullscreen)
        && !state.config.is_channel_disabled(state.widget().kind)
    {
        vec![state.selected]
    } else {
        state.wall_indices()
    }
}

pub(super) fn draw_into(frame: &mut Frame, state: &ViewState, raw: &Sources, hits: &mut HitMap) {
    let area = frame.area();
    let enabled = display_indices(state);
    let selected = if enabled.contains(&state.selected) {
        state.selected
    } else {
        enabled.first().copied().unwrap_or(0)
    };
    if !crate::layout::has_chrome(area) {
        if enabled.is_empty() {
            return;
        }
        pane(
            frame,
            area,
            state,
            (1, selected),
            PaneFocus::Active,
            &instance_snapshots(state, selected, raw),
            hits,
        );
        return;
    }
    let header_height = top_bar::render(frame, area, state, hits);
    let body = crate::layout::body_rect(area, header_height);
    let count = capacity(area.width, area.height);
    if (count == 1 || matches!(state.screen, Screen::Fullscreen))
        && !enabled.is_empty()
        && !state.drawer_open()
    {
        let pfocus = if state.is_widget_active() {
            PaneFocus::Active
        } else {
            PaneFocus::Highlighted
        };
        pane(
            frame,
            body,
            state,
            (state.channel_number(selected).max(1), selected),
            pfocus,
            &instance_snapshots(state, selected, raw),
            hits,
        );
    } else {
        wall(frame, body, state, raw, &enabled, hits);
    }
    footer(frame, area, state, hits);
}

fn wall(
    frame: &mut Frame,
    area: Rect,
    state: &ViewState,
    raw: &Sources,
    enabled: &[usize],
    hits: &mut HitMap,
) {
    let count = capacity(frame.area().width, frame.area().height);
    let plan = state.layout_plan(area, count, enabled);
    if state.drawer_open() {
        directory::drawer(frame, area, state, &plan, hits);
        return;
    }
    if let Some(rail) = plan.rail {
        directory::draw(frame, rail, state, &plan, hits);
    }
    if plan.pane_count == 0 {
        let mut inner = area;
        if let Some(rail) = plan.rail {
            inner.x = rail.right() + 1;
            inner.width = area.right().saturating_sub(inner.x);
        }
        empty_wall(frame, inner, state, hits);
    }
    let rail_focused = plan.rail.is_some()
        && state.nav.focus == FocusMode::Mainframe
        && state.nav.zone == DeskZone::Rail;
    for (position, slot) in plan.panes_slice().iter().flatten().enumerate() {
        let data = instance_snapshots(state, slot.index, raw);
        let pfocus = pane_focus(state, slot.index, rail_focused);
        pane(
            frame,
            slot.rect,
            state,
            (position + 1, slot.index),
            pfocus,
            &data,
            hits,
        );
    }
}

fn empty_wall(frame: &mut Frame, area: Rect, state: &ViewState, hits: &mut HitMap) {
    let empty_favorites = state.ops.workspace.wall == crate::workspace::Wall::Favorites
        && state.config.favorites.is_empty();
    let (title, help) = if empty_favorites {
        (
            "NO FAVORITES YET",
            "Press * on an instrument to add it here.",
        )
    } else {
        (
            "NO ENABLED CHANNELS",
            "Use G to enable channels or H to return Home.",
        )
    };
    let content = theme::inset(area, 2, 0);
    let y = content.height.saturating_sub(4) / 2;
    write(frame.buffer_mut(), row(content, y), title, bold(MINT));
    write(frame.buffer_mut(), row(content, y + 1), help, fg(TEXT));
    write(
        frame.buffer_mut(),
        row(content, y + 3),
        " / Open library ",
        bold(BASE).bg(TEAL),
    );
    hits.push(
        row(content, y + 3),
        HitTarget::Navigate(Navigation::Library),
    );
}

fn pane_focus(state: &ViewState, index: usize, rail_focused: bool) -> PaneFocus {
    if rail_focused || index != state.selected {
        return PaneFocus::Idle;
    }
    if state.is_widget_active() {
        PaneFocus::Active
    } else {
        PaneFocus::Highlighted
    }
}

pub(super) fn origin(kind: Kind, data: &dyn SnapshotLookup, mode: Mode) -> &'static str {
    if let Some(label) = fixed_origin(kind, mode) {
        return label;
    }
    let Some(key) = kind.source_key() else {
        return "SYNTH";
    };
    source_origin(kind, key, data)
}

fn source_origin(kind: Kind, key: &str, data: &dyn SnapshotLookup) -> &'static str {
    data.get(key)
        .map(|s| snapshot_origin(kind, s))
        .unwrap_or("WAIT")
}

fn widget_origin(state: &ViewState, widget: &Widget, scene: &SceneState) -> &'static str {
    let data = scene.snapshots;
    if state.mode == Mode::Demo
        && let Some(label) = recording_origin(widget, scene)
    {
        return label;
    }
    if state.mode != Mode::Demo {
        match widget.kind {
            Kind::HarborClockwork => return crate::harbor_view::origin(scene),
            Kind::GridHum
                if !scene
                    .audio
                    .is_some_and(crate::grid_hum_view::has_live_audio) =>
            {
                return "SIM";
            }
            Kind::OceanCargo => return cargo_origin(state, widget, data),
            _ => {}
        }
    }
    origin(widget.kind, data, state.mode)
}

fn recording_origin(widget: &Widget, sc: &SceneState) -> Option<&'static str> {
    if widget.kind == Kind::GridPulse && crate::places::configured(widget) == Some(0) {
        return None;
    }
    if widget.kind == Kind::OceanCargo {
        return sc
            .tracking
            .is_some_and(|t| t.ocean_cargo.archive())
            .then_some("ARCHIVE");
    }
    if !matches!(widget.kind, Kind::DartTsunami | Kind::GammaLab) {
        crate::places::saved_id(widget)?;
    }
    let key = widget.kind.source_key()?;
    let snapshot = sc.snapshots.get(key)?;
    if snapshot.error.is_some() && !snapshot.has_observations() {
        return Some("NO SAMPLE");
    }
    Some("ARCHIVE")
}

// A single cargo instrument can switch both provider and playback mode
// without changing its widget ID.
fn cargo_origin(state: &ViewState, widget: &Widget, data: &dyn SnapshotLookup) -> &'static str {
    let ctrl = state
        .tracking
        .get(&widget.id)
        .map(|t| t.ocean_cargo)
        .unwrap_or_default();
    if ctrl.archive() {
        return "ARCHIVE";
    }
    source_origin(widget.kind, ctrl.provider(), data)
}

fn fixed_origin(kind: Kind, mode: Mode) -> Option<&'static str> {
    use crate::catalog::Source;
    match kind.info().source {
        Source::Archive => return Some("ARCHIVE"),
        Source::Visual => return Some("VISUAL"),
        Source::Reference => return Some("GUIDE"),
        _ if mode == Mode::Demo => return Some("DEMO"),
        _ => {}
    }
    match kind {
        Kind::PulseLog => Some("BUS"),
        Kind::Scope | Kind::GridHum => Some("AUDIO"),
        Kind::Logs | Kind::Trees | Kind::Files | Kind::Transfers => Some("LOCAL"),
        Kind::Globe => Some("COMPOSITE"),
        _ => None,
    }
}

fn snapshot_origin(kind: Kind, s: &Snapshot) -> &'static str {
    if s.source.starts_with("LOCAL DISPLAY DATA")
        || s.ext
            .as_deref()
            .and_then(|e| crate::ext_registry::live_reading(kind, e))
            == Some(false)
    {
        return "SIM";
    }
    if s.error.is_some() {
        return if s.has_observations() {
            "CACHED"
        } else {
            "ERROR"
        };
    }
    if !s.has_observations() {
        return "WAIT";
    }
    match kind {
        Kind::System => "HOST",
        Kind::Moon => "CALC",
        Kind::Probe => "PROBE",
        _ => "LIVE",
    }
}

// A desk can show the same channel at several sites. Keep the location
// identifiable even when the tile has room for just one label.
fn pane_label<'a>(
    state: &ViewState,
    widget: &'a Widget,
    scene: &SceneState,
    width: u16,
) -> &'a str {
    if !widget.title.is_empty() {
        return widget.label();
    }
    if !state.config.dashboards[state.dashboard].is_catalog()
        && state
            .widgets()
            .iter()
            .any(|other| other.kind == widget.kind && other.id != widget.id)
        && let Some(site) = crate::places::active(widget, scene.tracking)
    {
        return site.place().name;
    }
    if widget.label().len() + 21 > usize::from(width) {
        widget.kind.short()
    } else {
        widget.label()
    }
}

fn pane_title(
    state: &ViewState,
    widget: &Widget,
    scene: &SceneState,
    n: usize,
    label: &str,
    width: u16,
) -> String {
    let favorite = if state.config.favorites.contains(&widget.kind) {
        "* "
    } else {
        ""
    };
    let mut title = format!("[{n}] {favorite}{label}");
    if widget.title.is_empty()
        && let Some(choice) = crate::places::active(widget, scene.tracking)
        && (choice.index != 0 || crate::places::saved_id(widget).is_some())
    {
        let place = if label == choice.place().name {
            widget.kind.short()
        } else {
            choice.place().name
        };
        if Span::raw(&title).width() + Span::raw(place).width() + 23 <= usize::from(width) {
            title.push_str(" / ");
            title.push_str(place);
        }
    }
    title
}

fn pane(
    frame: &mut Frame,
    r: Rect,
    state: &ViewState,
    (n, index): (usize, usize),
    pfocus: PaneFocus,
    data: &dyn SnapshotLookup,
    hits: &mut HitMap,
) {
    hits.push(r, HitTarget::Pane(index));
    let widget = &state.widgets()[index];
    let mut scene = scene(state, widget, data);
    let label = pane_label(state, widget, &scene, r.width);
    let title = pane_title(state, widget, &scene, n, label, r.width);
    let accent = if pfocus != PaneFocus::Idle {
        scene.accent
    } else {
        TEXT
    };
    let origin = widget_origin(state, widget, &scene);
    let inner = if tight_tile(r) {
        // A detached terminal or a split can be only a few lines high.
        // Trade the rails for the plot, retaining its name and feed status.
        let buf = frame.buffer_mut();
        theme::fill(buf, r, theme::PANEL);
        let header = row(r, 0);
        theme::fill(buf, header, BAR);
        let left = theme::trailing(buf, header, origin, fg(MUTED));
        theme::fields(buf, left, label, bold(accent));
        Rect::new(r.x, r.y + 1, r.width, r.height - 1)
    } else {
        crate::holo::hud::plate(frame, r, &title, origin, accent, pfocus, state.ascii)
    };
    fit_pane(&mut scene, widget.kind, inner);
    crate::holo::kitty::begin_instrument(widget.kind, &widget.id);
    scenes::render(frame.buffer_mut(), inner, widget.kind, &scene);
    crate::holo::grid::standby::feed(frame.buffer_mut(), inner, &scene, widget.kind, origin);
    if pfocus == PaneFocus::Highlighted && !tight_tile(r) {
        draw_highlight_prompt(frame, r, widget.kind, state.ascii);
        return;
    }
    if pfocus == PaneFocus::Active {
        draw_active_chrome(frame, inner, state, widget.kind, &scene, data, hits);
    }
}

fn tight_tile(r: Rect) -> bool {
    r.width >= 16 && r.height >= 5 && (r.width < 18 || r.height < 6)
}

fn draw_highlight_prompt(frame: &mut Frame, r: Rect, kind: Kind, ascii: bool) {
    if r.width < 26 || r.height < 4 {
        return;
    }
    let prompt = match (kind.is_interactive(), ascii) {
        (true, true) => " [E Engage] ",
        (true, false) => " ▸ E Engage ",
        (false, true) => " [E Full] ",
        (false, false) => " ▸ E Full ",
    };
    let border_bottom = Rect::new(r.x + 3, r.bottom() - 1, r.width.saturating_sub(6), 1);
    right(frame.buffer_mut(), border_bottom, prompt, fg(TEAL));
}

fn draw_active_chrome(
    frame: &mut Frame,
    inner: Rect,
    state: &ViewState,
    kind: Kind,
    scene: &SceneState,
    data: &dyn SnapshotLookup,
    hits: &mut HitMap,
) {
    hits.focused_inner = Some(inner);
    if kind == Kind::Flights {
        if state.flight_search.active {
            dialogs::flights(frame, inner, &state.flight_search, data);
            return;
        }
        flight_controls(frame, inner, scene, hits);
    }
    if kind == Kind::Whodis && state.ops.whodis_search.active {
        dialogs::whodis(
            frame,
            inner,
            &state.ops.whodis_search,
            &state.ops.whodis_session,
        );
        return;
    }
    register_pane_tabs(kind, inner, scene, hits);
    register_track_hits(kind, inner, scene, hits);
    if kind == Kind::Wireframe && inner.width >= 27 && inner.height >= 9 {
        let line = row(theme::inset(inner, 1, 0), inner.height - 1);
        write(
            frame.buffer_mut(),
            line,
            "WASD Orbit  V Model  T Reset",
            fg(MUTED),
        );
    }
}

fn flight_controls(frame: &mut Frame, inner: Rect, scene: &SceneState, hits: &mut HitMap) {
    if inner.width < 23 || inner.is_empty() {
        return;
    }
    let flights = scene.snapshots.get("flights");
    // The scene reserves the first row for feed errors above the map.
    let offset = u16::from(flights.is_some_and(|s| s.error.is_some()) && inner.height > 1);
    let map = Rect::new(
        inner.x,
        inner.y + offset,
        inner.width,
        inner.height - offset,
    );
    if flights.is_some_and(|s| !s.points.is_empty()) && !scene.tracking.is_some_and(|t| t.table) {
        push_tabs(
            hits,
            &crate::map_proj::tab_rects(map, scene.air_projection),
            HitTarget::AirProjTab,
        );
    }
    let line = row(map, 0);
    if line.width >= 48 {
        let pill = Rect::new(line.right() - 23, line.y, 10, line.height);
        write(frame.buffer_mut(), pill, "[F] SEARCH", bold(BASE).bg(TEAL));
        hits.push(pill, HitTarget::FlightSearch);
    }
}

fn register_pane_tabs(kind: Kind, inner: Rect, scene: &scenes::SceneState<'_>, hits: &mut HitMap) {
    match kind {
        Kind::Scope => push_tabs(
            hits,
            &crate::scope::tab_rects(inner, scene.scope_mode),
            HitTarget::ScopeTab,
        ),
        Kind::System => push_tabs(
            hits,
            &crate::telemetry::tab_rects(inner),
            HitTarget::TelemetryTab,
        ),
        Kind::Plasma => push_tabs(
            hits,
            &crate::plasma::tab_rects(inner, scene.plasma_mode),
            HitTarget::PlasmaTab,
        ),
        Kind::Starfield => push_tabs(
            hits,
            &crate::starfield::tab_rects(inner, scene.starfield_mode),
            HitTarget::StarfieldTab,
        ),
        Kind::Matrix => push_tabs(
            hits,
            &crate::matrix::tab_rects(inner, scene.matrix_mode),
            HitTarget::MatrixTab,
        ),
        Kind::GlobalThreats => push_tabs(
            hits,
            &crate::global_threats::tab_rects(inner, scene.global_threat_ctrl.view),
            HitTarget::GlobalThreatTab,
        ),
        Kind::Seismology => push_tabs(
            hits,
            &crate::seismology::tab_rects(inner, scene.seismic_ctrl.view),
            HitTarget::SeismicTab,
        ),
        Kind::WeatherRadar => {
            push_tabs(
                hits,
                &crate::radar_view::tab_rects(inner, scene.radar_ctrl.view),
                HitTarget::RadarTab,
            );
            if scene.radar_ctrl.view == crate::radar_view::RadarView::Cyclone {
                push_tabs(
                    hits,
                    &crate::radar_view::proj_tab_rects(inner, scene.radar_ctrl.projection),
                    HitTarget::RadarProjTab,
                );
            }
        }
        Kind::Opsec => {
            push_tabs(
                hits,
                &crate::opsec::tab_rects(inner, scene.opsec_ctrl.mode),
                HitTarget::OpsecTab,
            );
            let strike = crate::opsec::strike_rect(inner);
            if !strike.is_empty() {
                hits.push(strike, HitTarget::OpsecStrike);
            }
        }
        _ => {}
    }
}

fn register_track_hits(kind: Kind, inner: Rect, scene: &scenes::SceneState<'_>, hits: &mut HitMap) {
    let (tour, items) = match kind {
        Kind::WeatherRadar => crate::radar_view::interactive_rects(
            inner,
            scene
                .snapshots
                .get("radar")
                .and_then(|s| s.radar.as_deref()),
            scene.radar_ctrl,
            scene.tick,
            scene.observer,
            scene.ascii,
        ),
        Kind::Flights | Kind::Satellites => crate::scenes::tracked_list_hits(inner, kind, scene),
        Kind::Seismology => {
            let pill = crate::seismology::tour_pill_rect(
                inner,
                scene
                    .snapshots
                    .get("seismology")
                    .and_then(|s| s.seismic.as_deref()),
                scene.seismic_ctrl,
                scene.tick,
                scene.ascii,
            );
            ((!pill.is_empty()).then_some(pill), Vec::new())
        }
        Kind::GlobalThreats => {
            let pill = crate::global_threats::tour_pill_rect(inner);
            ((!pill.is_empty()).then_some(pill), Vec::new())
        }
        Kind::Weather => return register_weather_hits(inner, scene, hits),
        Kind::Stocks => scene
            .snapshots
            .get("stocks")
            .map_or((None, Vec::new()), |s| {
                crate::stocks_view::interactive_rects(inner, s)
            }),
        _ => (None, Vec::new()),
    };
    if let Some(rect) = tour
        && !rect.is_empty()
    {
        hits.push(rect, HitTarget::ToggleTour);
    }
    for (rect, idx) in items {
        if !rect.is_empty() {
            hits.push(rect, HitTarget::SelectTrackItem(idx));
        }
    }
}

fn register_weather_hits(inner: Rect, scene: &SceneState, hits: &mut HitMap) {
    let Some(s) = scene.snapshots.get("weather") else {
        return;
    };
    let pill = crate::weather_view::tour_pill_rect(inner, s.weather.len());
    if !pill.is_empty() {
        hits.push(pill, HitTarget::ToggleTour);
    }
    if let Some(track) = scene.tracking
        && let Some(city) = s.weather.get(track.index(s, scene.tick))
        && let Some(forecast) = crate::observatories::forecast::Hours::new(city, track)
    {
        for (rect, hour) in forecast.hits(inner, scene) {
            hits.push(rect, HitTarget::ForecastHour(hour));
        }
    } else {
        for (rect, city) in crate::weather_view::city_rects(inner, s.weather.len()) {
            hits.push(rect, HitTarget::SelectTrackItem(city));
        }
    }
}

fn push_tabs(hits: &mut HitMap, tabs: &[(Rect, u8)], target: fn(u8) -> HitTarget) {
    for &(rect, tab) in tabs {
        if !rect.is_empty() {
            hits.push(rect, target(tab));
        }
    }
}

fn write_rule(buf: &mut ratatui::buffer::Buffer, r: Rect, style: ratatui::style::Style) {
    const RULE_CHUNK: &str = "────────────────────────────────────────────────────────────────";
    if r.is_empty() {
        return;
    }
    let chunk_width = RULE_CHUNK.chars().count() as u16;
    let mut x = r.x;
    let mut remaining = r.width;
    while remaining > 0 {
        let width = remaining.min(chunk_width);
        let bytes = usize::from(width) * '─'.len_utf8();
        write(
            buf,
            Rect::new(x, r.y, width, r.height),
            &RULE_CHUNK[..bytes],
            style,
        );
        x = x.saturating_add(width);
        remaining -= width;
    }
}

fn footer_status(
    buf: &mut ratatui::buffer::Buffer,
    top: Rect,
    state: &ViewState,
    hits: &mut HitMap,
) {
    write_rule(buf, top, fg(EDGE));
    if !matches!(state.ops.dvr_mode, crate::dvr::DvrMode::Live) {
        draw_dvr_bar(buf, top, state);
    } else if !state.notice.is_empty() {
        write(buf, top, &format!(" {} ", state.notice), fg(AMBER).bg(BASE));
    } else if let Some(ctx) = &state.ops.focus {
        write(
            buf,
            top,
            &format!(" {}  [Shift+Y] Copy  [Esc] Clear ", ctx.badge()),
            fg(MINT).bg(BASE),
        );
    } else {
        wall_status(buf, top, state, hits);
    }
}

fn footer(frame: &mut Frame, area: Rect, state: &ViewState, hits: &mut HitMap) {
    let top = row(area, area.height - 2);
    let line = row(area, area.height - 1);
    let buf = frame.buffer_mut();
    footer_status(buf, top, state, hits);
    theme::fill(buf, line, BAR);
    if state.nav.quit_armed {
        write(
            buf,
            line,
            " Press Q again to quit  (any other key cancels) ",
            bold(BASE).bg(AMBER),
        );
        return;
    }
    let active =
        state.is_widget_active() && !state.directory_focused() && !state.wall_indices().is_empty();
    let fullscreen = matches!(state.screen, Screen::Fullscreen);
    let entries = footer_entries(state, active, fullscreen);
    let prefix = if active {
        widget_prefix(state, area.width, &entries)
    } else {
        String::new()
    };
    let keys_width = Span::raw(&prefix).width() as u16 + entries_width(&entries);
    let status = motion_status(state, area.width, keys_width);
    let left_width = if area.width >= 45 {
        area.width.saturating_sub(Span::raw(&status).width() as u16)
    } else {
        area.width
    };
    footer_keys(buf, line, left_width, &prefix, &entries, hits);
    if area.width >= 45 {
        right(
            buf,
            line,
            &status,
            fg(if state.paused { AMBER } else { TEAL }),
        );
    }
}

fn draw_dvr_bar(buf: &mut ratatui::buffer::Buffer, top: Rect, state: &ViewState) {
    let (tag, cursor) = match state.ops.dvr_mode {
        crate::dvr::DvrMode::Scrub { cursor } => ("BLACK BOX SCRUB", cursor),
        crate::dvr::DvrMode::Play { cursor, speed } => {
            let label = match speed {
                1 => "BLACK BOX 1x",
                2 => "BLACK BOX 2x",
                4 => "BLACK BOX 4x",
                _ => "BLACK BOX 8x",
            };
            (label, cursor)
        }
        crate::dvr::DvrMode::Live => return,
    };
    let (lo, hi) = state.ops.dvr_range.unwrap_or((cursor, cursor));
    let behind = hi.saturating_sub(cursor);
    let prefix = format!(" {tag} -{}:{:02} ", behind / 60, behind % 60);
    let suffix = " ,/. Scrub  Space Play  Esc Live ";
    write(buf, top, &prefix, bold(BASE).bg(AMBER));
    let bar_x = top.x + prefix.len() as u16;
    let bar_w = top
        .width
        .saturating_sub(prefix.len() as u16 + suffix.len() as u16);
    if bar_w >= 8 {
        let span = hi.saturating_sub(lo).max(1);
        let pos =
            ((cursor.saturating_sub(lo) as u128 * u128::from(bar_w - 1)) / u128::from(span)) as u16;
        let fill_ch = if state.ascii { '=' } else { '━' };
        let knob_ch = if state.ascii { '|' } else { '◆' };
        for i in 0..bar_w {
            let ch = if i == pos { knob_ch } else { fill_ch };
            let st = if i <= pos { fg(AMBER) } else { fg(MUTED) };
            write(buf, Rect::new(bar_x + i, top.y, 1, 1), &ch.to_string(), st);
        }
    }
    right(buf, top, suffix, fg(TEXT).bg(BASE));
}

fn footer_entries(
    state: &ViewState,
    active: bool,
    fullscreen: bool,
) -> Vec<(&'static str, &'static str)> {
    let edit = if state.ops.workspace.wall == crate::workspace::Wall::Desk {
        "Replace"
    } else {
        "Save desk"
    };
    if active {
        let mut entries =
            crate::keymap::footer_from_keys(crate::keymap::active_widget_keys(state), fullscreen);
        if let Some(entry) = entries.iter_mut().find(|(k, _)| *k == "R") {
            entry.1 = edit;
        }
        if !crate::places::list(state.widget().kind).is_empty() {
            entries.insert(0, ("p", "Places"));
        }
        return entries;
    }
    if state.directory_focused() {
        return vec![
            ("W/S", "Browse"),
            ("E", "Open"),
            ("A", "Up"),
            ("Esc", "Wall"),
            ("/", "Library"),
            ("H", "Home"),
            ("\\", "Directory"),
            ("Z", "Help"),
        ];
    }
    if state.wall_indices().is_empty() {
        return vec![
            ("/", "Library"),
            ("G", "Channels"),
            ("H", "Home"),
            ("\\", "Directory"),
            ("Z", "Help"),
        ];
    }
    let engage = if state.widget().kind.is_interactive() {
        "Engage"
    } else {
        "Full"
    };
    vec![
        ("WASD", "Move"),
        ("E", engage),
        ("/", "Library"),
        ("p", "Places"),
        ("\\", "Directory"),
        ("*", "Favorite"),
        ("H", "Home"),
        ("R", edit),
        ("G", "Config"),
        ("V", "Layout"),
        ("C", "Theme"),
        ("~", "Cmds"),
        ("Z", "Help"),
        ("QQ", "Quit"),
    ]
}

fn place_status(
    buf: &mut ratatui::buffer::Buffer,
    content: Rect,
    state: &ViewState,
    hits: &mut HitMap,
    start: u16,
) {
    let widget = state.widget();
    let region = Rect {
        x: content.x + start,
        width: content.width.saturating_sub(start),
        ..content
    };
    if region.width >= 18
        && let Some(choice) = crate::places::active(widget, state.tracking.get(&widget.id))
    {
        let label = format!(
            "p  {}   {}/{}",
            choice.place().name,
            choice.index + 1,
            crate::places::list(widget.kind).len()
        );
        write(buf, region, &label, fg(TEAL).bg(BASE));
        hits.push(
            Rect {
                width: region.width.min(Span::raw(&label).width() as u16),
                ..region
            },
            HitTarget::Navigate(Navigation::Places),
        );
    }
}

fn wall_summary(state: &ViewState, total: usize) -> String {
    let lead = if state.directory_focused() {
        " BROWSE ".to_string()
    } else if total == 1 {
        " 1 channel ".into()
    } else {
        format!(" {total} channels ")
    };
    if state.config.top_bar.style == crate::config::TopBarStyle::Off {
        format!(" {} /{lead}", state.wall_label())
    } else {
        lead
    }
}

fn wall_status(buf: &mut ratatui::buffer::Buffer, top: Rect, state: &ViewState, hits: &mut HitMap) {
    let plan = state.current_plan();
    let total = state.wall_indices().len();
    let pages = total.div_ceil(plan.page_size);
    let page = plan.page_start / plan.page_size + 1;
    let prefix = if state.ops.workspace.history.is_empty() {
        ""
    } else {
        " Backspace Back "
    };
    let width = prefix.len() as u16;
    if !prefix.is_empty() {
        let back = Rect {
            width: width.min(top.width),
            ..top
        };
        write(buf, back, prefix, bold(TEAL).bg(BASE));
        hits.push(back, HitTarget::Navigate(Navigation::Previous));
    }
    let pager = if pages > 1 {
        format!(" < PgUp  {page}/{pages}  PgDn > ")
    } else {
        String::new()
    };
    let summary = wall_summary(state, total);
    let content = Rect {
        x: top.x + width,
        width: top.width.saturating_sub(width + pager.len() as u16),
        ..top
    };
    write(buf, content, &summary, fg(MUTED).bg(BASE));
    if !state.directory_focused() && total > 0 {
        place_status(
            buf,
            content,
            state,
            hits,
            Span::raw(&summary).width() as u16 + 1,
        );
    }
    if !pager.is_empty() && top.width > width + pager.len() as u16 {
        right(buf, top, &pager, fg(TEAL).bg(BASE));
        let x = top.right() - pager.len() as u16;
        hits.push(
            Rect { x, width: 8, ..top },
            HitTarget::Navigate(Navigation::Page(-1)),
        );
        hits.push(
            Rect {
                x: top.right() - 8,
                width: 8,
                ..top
            },
            HitTarget::Navigate(Navigation::Page(1)),
        );
    }
}

// The pane already shows its complete title. On a narrow terminal retain
// the controls first, then use the compact title if there is room for it.
fn widget_prefix(state: &ViewState, width: u16, entries: &[(&str, &str)]) -> String {
    let end = entries
        .iter()
        .position(|&(k, _)| k == "E")
        .unwrap_or(entries.len());
    let motion = if width < 45 {
        0
    } else if state.paused {
        10
    } else {
        7
    };
    let remaining = width.saturating_sub(entries_width(&entries[..end]) + motion);
    let badge = if state.ascii { "*" } else { "◆" };
    let widget = state.widget();
    for title in [widget.label(), widget.kind.short()] {
        if Span::raw(title).width() + 4 <= usize::from(remaining) {
            return format!(" {badge} {title} ");
        }
    }
    String::new()
}

fn entries_width(entries: &[(&str, &str)]) -> u16 {
    entries
        .iter()
        .map(|(key, label)| key.len() + label.len() + 3)
        .sum::<usize>() as u16
}

fn footer_keys(
    buf: &mut ratatui::buffer::Buffer,
    line: Rect,
    left_width: u16,
    prefix: &str,
    keys: &[(&str, &str)],
    hits: &mut HitMap,
) {
    let mut x = line.x;
    if !prefix.is_empty() {
        let pw = (Span::raw(prefix).width() as u16).min(left_width);
        write(
            buf,
            Rect::new(x, line.y, pw, 1),
            prefix,
            bold(BASE).bg(MINT),
        );
        x = x.saturating_add(pw);
    }
    // Preserve all primary controls on an 80-column terminal even when the
    // Places shortcut and paused indicator share this row.
    let primary = keys.iter().position(|&(key, _)| key == "E").unwrap_or(0);
    let trailing = if entries_width(&keys[..primary]) > left_width {
        ""
    } else {
        " "
    };
    for &(key, label) in keys {
        let text = format!(" {key} {label}{trailing}");
        if x.saturating_sub(line.x) + text.len() as u16 > left_width {
            break;
        }
        let r = Rect::new(x, line.y, text.len() as u16, 1);
        write(buf, r, &text, fg(TEXT));
        write(buf, r, &format!(" {key}"), bold(MINT));
        if let Some(target) = footer_hit(key, label) {
            hits.push(r, target);
        } else if matches!(key, "A/D" | "W/S" | "+/-") {
            register_key_pair(hits, r, key);
        }
        x += r.width;
    }
}

// Click either character of a directional key pair. Leave the slash
// and the label inert, so a label click never guesses a direction.
fn register_key_pair(hits: &mut HitMap, area: Rect, key: &str) {
    for (i, c) in key.chars().enumerate().step_by(2) {
        let target = Navigation::Shortcut(crossterm::event::KeyCode::Char(c.to_ascii_lowercase()));
        hits.push(
            Rect::new(area.x + 1 + i as u16, area.y, 1, 1),
            HitTarget::Navigate(target),
        );
    }
}

fn footer_hit(key: &str, label: &str) -> Option<HitTarget> {
    use crossterm::event::KeyCode;
    match key {
        "C" => Some(HitTarget::ThemePill),
        "V" if label == "Layout" => Some(HitTarget::LayoutPill),
        "V" | "T" | "F" | "Z" | "~" | "A" => Some(HitTarget::Navigate(Navigation::Shortcut(
            KeyCode::Char(key.chars().next()?.to_ascii_lowercase()),
        ))),
        "Esc" => Some(HitTarget::Navigate(Navigation::Shortcut(KeyCode::Esc))),
        "/" => Some(HitTarget::Navigate(Navigation::Library)),
        "p" => Some(HitTarget::Navigate(Navigation::Places)),
        "\\" => Some(HitTarget::Navigate(Navigation::Directory)),
        "H" => Some(HitTarget::Navigate(Navigation::Home)),
        "*" => Some(HitTarget::Navigate(Navigation::Star)),
        "E" => Some(HitTarget::Navigate(Navigation::Engage)),
        "R" => Some(HitTarget::Navigate(Navigation::Replace)),
        "G" => Some(HitTarget::Navigate(Navigation::Settings)),
        _ => None,
    }
}

fn motion_status(state: &ViewState, width: u16, keys_width: u16) -> String {
    let motion = if state.paused {
        "Ⅱ PAUSED"
    } else {
        "▸ RUN"
    };
    let mode_tag = if matches!(state.screen, Screen::Fullscreen) {
        "FULL"
    } else if state.is_widget_active() {
        "WIDGET"
    } else {
        state.layout().short()
    };
    let theme = state.config.theme.short();
    let verbose = format!(
        " {motion}  /  {theme} · {mode_tag}  /  {} FPS  /  {}  ",
        state.config.fps,
        if state.config.rotation.enabled {
            "ROTATE"
        } else {
            "FIXED"
        }
    );
    if width >= keys_width + Span::raw(&verbose).width() as u16 {
        return verbose;
    }
    let compact = format!(" {motion}  /  {theme} · {mode_tag} ");
    if width >= keys_width + Span::raw(&compact).width() as u16 {
        return compact;
    }
    format!(" {motion} ")
}

#[cfg(test)]
mod tests {
    use super::*;
    use ratatui::{Terminal, backend::TestBackend};

    fn control_desk_state(widget_count: usize, selected: usize) -> ViewState {
        let mut config = crate::config::Config::default();
        config
            .dashboards
            .push(crate::config::Dashboard::new(&config));
        let template = config.clone();
        let widgets = &mut config.dashboards[0].widgets;
        widgets.truncate(widget_count);
        while widgets.len() < widget_count {
            widgets.push(crate::config::Widget::new(
                crate::scenes::Kind::PulseLog,
                &template,
            ));
        }
        ViewState {
            flight_search: Default::default(),
            tick: 30,
            seed: 1,
            selected,
            secondary: selected,
            nav: Default::default(),
            paused: false,
            ascii: false,
            reduced_color: false,
            mode: Mode::Live,
            config,
            dashboard: 0,
            capacity: 16,
            screen: Screen::Dashboard,
            notice: String::new(),
            telemetry_pages: Default::default(),
            telemetry_ctrls: Default::default(),
            scope_modes: Default::default(),
            plasma_modes: Default::default(),
            plasma_salts: Default::default(),
            starfield_modes: Default::default(),
            starfield_salts: Default::default(),
            matrix_modes: Default::default(),
            matrix_salts: Default::default(),
            air_projections: Default::default(),
            opsec_ctrls: Default::default(),
            global_threat_ctrls: Default::default(),
            seismic_ctrls: Default::default(),
            radar_ctrls: Default::default(),
            aurora_ctrls: Default::default(),
            orbit_cameras: Default::default(),
            tracking: Default::default(),
            audio: Default::default(),
            signals: Default::default(),
            ai_usage: Default::default(),
            ops: Default::default(),
        }
    }

    #[test]
    fn rail_distinguishes_waiting_failure_cached_and_simulated() {
        let mut data = Sources::new();
        assert_eq!(origin(Kind::Weather, &data, Mode::Live), "WAIT");
        let mut snapshot = Snapshot {
            error: Some("timed out".into()),
            ..Snapshot::default()
        };
        data.insert("weather".into(), snapshot.clone());
        assert_eq!(origin(Kind::Weather, &data, Mode::Live), "ERROR");
        snapshot.lines.push("San Francisco 12°C".into());
        data.insert("weather".into(), snapshot.clone());
        assert_eq!(origin(Kind::Weather, &data, Mode::Live), "CACHED");
        snapshot.source = "LOCAL DISPLAY DATA".into();
        data.insert("weather".into(), snapshot);
        assert_eq!(origin(Kind::Weather, &data, Mode::Default), "SIM");
    }

    #[test]
    fn shipping_status_tracks_the_selected_sector() {
        let mut state = control_desk_state(2, 0);
        state.mode = Mode::Live;
        let widget = Widget::new(Kind::OceanCargo, &state.config);
        let data = Sources::from([(
            "baltic_ais".into(),
            Snapshot {
                error: Some("offline".into()),
                ..Default::default()
            },
        )]);
        assert_eq!(
            widget_origin(&state, &widget, &scene(&state, &widget, &data)),
            "WAIT"
        );
        state
            .tracking
            .entry(widget.id.clone())
            .or_default()
            .ocean_cargo
            .zone = 5;
        assert_eq!(
            widget_origin(&state, &widget, &scene(&state, &widget, &data)),
            "ERROR"
        );
        state.tracking.get_mut(&widget.id).unwrap().ocean_cargo.zone = 3;
        assert_eq!(
            widget_origin(&state, &widget, &scene(&state, &widget, &data)),
            "ARCHIVE"
        );
    }

    #[test]
    fn placed_archives_fit_every_primary_control_when_paused() {
        let mut state = control_desk_state(2, 0);
        state.paused = true;
        state.screen = Screen::Fullscreen;
        let area = Rect::new(0, 0, 80, 1);
        for &kind in crate::catalog::PANELS {
            if crate::observatories::get(kind).is_none() || crate::places::list(kind).is_empty() {
                continue;
            }
            state.config.dashboards[0].widgets[0].kind = kind;
            let entries = footer_entries(&state, true, true);
            let mut buf = ratatui::buffer::Buffer::empty(area);
            let prefix = widget_prefix(&state, 80, &entries);
            footer_keys(
                &mut buf,
                area,
                70,
                &prefix,
                &entries,
                &mut HitMap::default(),
            );
            let line: String = buf.content.iter().map(|cell| cell.symbol()).collect();
            for (key, name) in entries.iter().take_while(|(key, _)| *key != "E") {
                assert!(
                    line.contains(&format!(" {key} {name}")),
                    "{kind:?} missing {name} in {line}"
                );
            }
        }
    }

    #[test]
    fn directory_groups_channels_without_exposing_all_widget_slots() {
        let text = render_desk_text(160, 50, 16);
        assert!(text.contains("DIRECTORY"));
        assert!(text.contains("Ocean"));
        assert!(text.contains("Logistics"));
        assert!(text.contains("COASTAL SIGNAL"));
        assert!(!text.contains("24 RELEASE RADAR"));
        assert!(text.contains("24 channels"));
    }

    #[test]
    fn control_desk_page_two_with_28_widgets_renders_cleanly() {
        let state = control_desk_state(28, 25);
        assert_eq!(state.enabled_widget_indices().len(), 28);
        let mut terminal = Terminal::new(TestBackend::new(160, 50)).unwrap();
        terminal
            .draw(|frame| draw(frame, &state, &Sources::new()))
            .unwrap();
    }

    fn render_desk_text_n(count: usize, width: u16, height: u16, selected: usize) -> String {
        let mut state = control_desk_state(count, selected);
        state.nav.screen_area = Rect::new(0, 0, width, height);
        let mut terminal = Terminal::new(TestBackend::new(width, height)).unwrap();
        terminal
            .draw(|frame| draw(frame, &state, &Sources::new()))
            .unwrap();
        terminal
            .backend()
            .buffer()
            .content
            .iter()
            .map(|c| c.symbol())
            .collect()
    }

    fn render_desk_text(width: u16, height: u16, selected: usize) -> String {
        render_desk_text_n(24, width, height, selected)
    }

    #[test]
    fn page_counter_reports_real_pane_pages_even_when_drawer_is_closed() {
        for (w, h, selected, page, docked) in [
            (120, 40, 0, "1/4", true),
            (160, 26, 20, "6/6", true),
            (80, 24, 0, "1/12", false),
            (160, 28, 22, "6/6", true),
        ] {
            let text = render_desk_text(w, h, selected);
            assert!(text.contains(page), "{w}x{h}: expected {page}");
            assert_eq!(text.contains("DIRECTORY"), docked);
            assert!(text.contains("PgDn"));
        }
    }
}
