use super::*;
use crate::layout::{HitMap, HitTarget, Navigation};
use crate::theme::{AMBER, BAR, MINT, MUTED, TEAL, TEXT, bold, fg, inset, right, row, write};
use ratatui::text::Line;

pub(super) fn commands(
    frame: &mut Frame,
    state: &ViewState,
    query: &str,
    cursor: usize,
    hits: &mut HitMap,
) -> Rect {
    let items = crate::commands::items(state, query);
    let outer = theme::dialog_rect(frame.area(), crate::commands::MENU_SIZE);
    let inner = crate::commands::menu(frame, false, &format!("{} matches", items.len()));
    let inner = inset(inner, 1, 0);
    search_input(frame, inner, "~", query, "Find an action or channel");
    let list = list_area(inner);
    let entries = items
        .iter()
        .map(|c| (c.label.as_str(), c.hint))
        .collect::<Vec<_>>();
    results(frame, list, &entries, cursor);
    register_results(hits, list, entries.len(), cursor);
    hint(
        frame,
        inner,
        "↑↓ Select   Enter Run   Tab Configurations   Esc Close",
    );
    outer
}

pub(super) fn picker(
    frame: &mut Frame,
    state: &ViewState,
    raw: &Sources,
    query: &str,
    cursor: usize,
    hits: &mut HitMap,
) {
    let area = frame.area();
    let plan = state.current_plan();
    let slot = format!(
        "CHANNEL {:02}",
        plan.slot_for_widget(state.selected).unwrap_or(0) + 1
    );
    let title = if state.config.dashboards[state.dashboard].is_catalog() {
        "REPLACE ON HOME"
    } else {
        "REPLACE ON DESK"
    };
    let inner = theme::dialog(frame, area, (112, 34), title, &slot);
    let inner = inset(inner, 1, 0);
    search_input(
        frame,
        inner,
        "/",
        query,
        "Find a channel by name, topic or keyword",
    );
    let items = state.config.matching_channels(query);
    let list = list_area(inner);
    let split = if list.width >= 62 {
        (list.width / 3).clamp(21, 31)
    } else {
        list.width
    };
    let labels: Vec<(&str, String)> = items
        .iter()
        .map(|k| (*k, picker_badge(state, &plan, *k)))
        .map(|(k, b)| (state.config.channel_label(k), b))
        .collect();
    let entries: Vec<(&str, &str)> = labels
        .iter()
        .map(|(title, badge)| (*title, badge.as_str()))
        .collect();
    results(
        frame,
        Rect {
            width: split,
            ..list
        },
        &entries,
        cursor,
    );
    register_results(
        hits,
        Rect {
            width: split,
            ..list
        },
        entries.len(),
        cursor,
    );
    if split < list.width
        && let Some(&kind) = items.get(cursor)
    {
        let preview = Rect::new(
            list.x + split + 1,
            list.y,
            list.width - split - 1,
            list.height,
        );
        preview_widget(frame, preview, state, raw, kind, false);
    }
    if state.notice.is_empty() {
        let verb = picker_action(state, items.get(cursor).copied());
        hint(frame, inner, &format!("↑↓ Select   {verb}   Esc Back"));
    } else {
        write(
            frame.buffer_mut(),
            row(inner, inner.height.saturating_sub(1)),
            &state.notice,
            fg(AMBER),
        );
    }
}

fn picker_action(state: &ViewState, selected: Option<Kind>) -> &'static str {
    let Some(kind) = selected else {
        return "No results";
    };
    if state.config.is_channel_disabled(kind) {
        "Enter Enable and place"
    } else if kind == state.widget().kind {
        "Enter Keep channel"
    } else if state.config.dashboards[state.dashboard]
        .home
        .contains(&kind)
    {
        "Enter Swap Home slots"
    } else {
        "Enter Replace"
    }
}

fn picker_badge(state: &ViewState, plan: &crate::layout::LayoutPlan, kind: Kind) -> String {
    if state.config.is_channel_disabled(kind) {
        return "[OFF]".into();
    }
    plan.panes_slice()
        .iter()
        .flatten()
        .position(|pane| state.widgets()[pane.index].kind == kind)
        .map_or_else(String::new, |i| format!("[{}]", i + 1))
}

pub(super) fn flights(
    frame: &mut Frame,
    area: Rect,
    search: &FlightSearch,
    data: &dyn SnapshotLookup,
) {
    let points = data.get("flights").map_or(&[][..], |s| &s.points[..]);
    let matches = search.matches(points);
    let total = points.len() + search.remote_results.len();
    let count = format!("{} / {} TRACKS", matches.len(), total);
    let inner = theme::dialog(frame, area, (86, 17), "AIR TRAFFIC / FLIGHT SEARCH", &count);
    if inner.is_empty() {
        return;
    }
    let inner = inset(inner, 1, 0);
    search_input(
        frame,
        inner,
        "/",
        &search.query,
        "Callsign, ICAO24, registration, type, operator, country or squawk",
    );
    let list = list_area(inner);
    let cursor = search.cursor.min(matches.len().saturating_sub(1));
    let offset = (cursor + 1).saturating_sub(list.height as usize);
    let end = (offset + usize::from(list.height)).min(matches.len());
    let labels: Vec<_> = (offset..end)
        .filter_map(|index| matches.get(index))
        .map(|point| {
            let Some(a) = &point.aircraft else {
                return (point.label.clone(), "");
            };
            (
                format!(
                    "{:<10} {:<7} {:<10} {:<6} {} {}",
                    point.label,
                    a.icao.to_uppercase(),
                    a.registration,
                    a.aircraft_type,
                    a.operator,
                    a.country
                ),
                a.squawk.as_str(),
            )
        })
        .collect();
    let entries: Vec<_> = labels
        .iter()
        .map(|(name, code)| (name.as_str(), *code))
        .collect();
    results(frame, list, &entries, cursor.saturating_sub(offset));
    hint(
        frame,
        inner,
        &format!("↑↓ Select   Enter Lock   Esc Close   {}", search.status),
    );
}

pub(super) fn whodis(
    frame: &mut Frame,
    area: Rect,
    search: &crate::whodis_ctrl::WhodisSearch,
    session: &crate::whodis_ctrl::WhodisSession,
) {
    let suggestions = search.suggestions(&session.history);
    let count = format!("{} TARGETS", suggestions.len());
    let inner = theme::dialog(
        frame,
        area,
        (84, 16),
        "WHODIS // DOMAIN · IP · CIDR · ASN INVESTIGATOR",
        &count,
    );
    if inner.is_empty() {
        return;
    }
    let inner = inset(inner, 1, 0);
    search_input(
        frame,
        inner,
        "?",
        &search.query,
        "Type domain, URL, IPv4/IPv6, CIDR, or AS13335 then press Enter",
    );
    let list = list_area(inner);
    let cursor = search.cursor.min(suggestions.len().saturating_sub(1));
    let offset = (cursor + 1).saturating_sub(list.height as usize);
    let end = (offset + usize::from(list.height)).min(suggestions.len());
    let entries: Vec<(&str, &str)> = suggestions[offset..end]
        .iter()
        .map(|(t, d)| (t.as_str(), d.as_str()))
        .collect();
    results(frame, list, &entries, cursor.saturating_sub(offset));
    hint(
        frame,
        inner,
        &format!("Enter Run  ↑↓ Pick  Esc Close  {}", search.status),
    );
}

fn register_results(hits: &mut HitMap, list: Rect, count: usize, cursor: usize) {
    let offset = result_page_start(cursor, list.height as usize);
    for (i, index) in (offset..count).take(list.height as usize).enumerate() {
        hits.push(
            row(list, i as u16),
            HitTarget::Navigate(Navigation::Result(index)),
        );
    }
}

pub(super) fn preview_widget(
    frame: &mut Frame,
    r: Rect,
    state: &ViewState,
    raw: &Sources,
    kind: Kind,
    library: bool,
) {
    if state.config.is_channel_disabled(kind) {
        let inner = theme::plate(frame, r, "PREVIEW", "[OFF]", AMBER);
        write(
            frame.buffer_mut(),
            inner,
            if library {
                "Enter to open channel settings"
            } else {
                "Enter to enable and place this widget"
            },
            fg(TEAL),
        );
        return;
    }
    let desk = state
        .config
        .catalog_index()
        .filter(|_| library)
        .unwrap_or(state.dashboard);
    let widget = state.config.dashboards[desk]
        .widgets
        .iter()
        .find(|w| w.kind == kind)
        .cloned()
        .unwrap_or_else(|| Widget::new(kind, &state.config));
    let mut data = widget_snapshots(state, &widget, raw);
    let (origin, demo) = preview_origin(state, &widget, &mut data);
    let area = theme::plate(frame, r, "PREVIEW", origin, TEAL);
    if area.height < 2 {
        return;
    }
    let body = if library {
        area
    } else {
        write(
            frame.buffer_mut(),
            inset(area, 1, 0),
            kind.description(),
            fg(MUTED),
        );
        Rect::new(
            area.x,
            area.y + 2,
            area.width,
            area.height.saturating_sub(2),
        )
    };
    let mut scene = scene(state, &widget, &data);
    scene.tiled = true;
    if demo {
        scene.clock = demo_clock(state.tick);
        scene.demo = true;
    }
    crate::holo::kitty::begin_instrument(widget.kind, &widget.id);
    scenes::render(frame.buffer_mut(), body, kind, &scene);
    crate::holo::grid::standby::feed(frame.buffer_mut(), body, &scene, kind, origin);
}

fn preview_data(state: &ViewState, widget: &Widget, data: &mut Sources) -> bool {
    let mut demo = false;
    for key in widget_source_keys(widget.kind, state.mode)
        .into_iter()
        .flatten()
    {
        if let Some(s) = data.get(key).filter(|s| s.has_observations()) {
            demo |= s.source.starts_with("LOCAL DISPLAY DATA")
                || state.mode == Mode::Demo
                || s.ext
                    .as_deref()
                    .and_then(|e| crate::ext_registry::live_reading(widget.kind, e))
                    == Some(false);
        } else {
            let sample = instance_demo(key, widget, state.seed, widget_tick(state, widget));
            if sample.has_observations() {
                data.insert(key.into(), sample);
                demo = true;
            }
        }
    }
    demo
}

fn preview_origin(state: &ViewState, widget: &Widget, data: &mut Sources) -> (&'static str, bool) {
    if widget.kind == Kind::OceanCargo {
        // Cargo renders its own archive sample. An unrelated sector's
        // snapshot cannot make the current one a cached preview.
        let c = state
            .tracking
            .get(&widget.id)
            .map(|t| t.ocean_cargo)
            .unwrap_or_default();
        if c.archive() {
            return ("ARCHIVE", false);
        }
        if state.mode == Mode::Demo
            || !data
                .get(c.provider())
                .is_some_and(Snapshot::has_observations)
        {
            return ("DEMO PREVIEW", true);
        }
        return ("CACHED", false);
    }
    if preview_data(state, widget, data) {
        return ("DEMO PREVIEW", true);
    }
    if data.values().any(Snapshot::has_observations) {
        return ("CACHED", false);
    }
    (desk::origin(widget.kind, data, state.mode), false)
}

fn search_input(frame: &mut Frame, inner: Rect, prefix: &str, query: &str, placeholder: &str) {
    let field = row(inner, u16::from(inner.height >= 7));
    let buf = frame.buffer_mut();
    theme::fill(buf, field, BAR);
    write(buf, field, &format!(" {prefix} "), bold(MINT));
    if field.width < 5 {
        return;
    }
    let text = Rect::new(field.x + 3, field.y, field.width - 3, field.height);
    if query.is_empty() {
        write(buf, text, placeholder, fg(MUTED));
        return;
    }
    let mut start = 0;
    for (offset, ch) in query.char_indices() {
        if Line::raw(&query[start..]).width() < text.width as usize {
            break;
        }
        start = offset + ch.len_utf8();
    }
    write(buf, text, &format!("{}▏", &query[start..]), fg(TEXT));
}

fn list_area(inner: Rect) -> Rect {
    let margin = if inner.height >= 7 { 3 } else { 1 };
    Rect::new(
        inner.x,
        inner.y + margin,
        inner.width,
        inner.height.saturating_sub(margin + 2),
    )
}

fn results(frame: &mut Frame, r: Rect, items: &[(&str, &str)], cursor: usize) {
    if items.is_empty() {
        write(frame.buffer_mut(), r, "No matches", fg(AMBER));
        return;
    }
    let n = r.height as usize;
    let start = result_page_start(cursor, n);
    let buf = frame.buffer_mut();
    for (index, (title, key)) in items.iter().enumerate().skip(start).take(n) {
        let line = row(r, (index - start) as u16);
        let active = index == cursor;
        let style = if active { theme::selected() } else { fg(TEXT) };
        buf.set_style(line, style);
        let mark = if active { "▸" } else { " " };
        let width = line.width.saturating_sub(key.len() as u16 + 2);
        write(
            buf,
            Rect { width, ..line },
            &format!("{mark} {title}"),
            style,
        );
        right(
            buf,
            line,
            &format!("{key} "),
            if active { style } else { fg(MUTED) },
        );
    }
}

fn hint(frame: &mut Frame, inner: Rect, s: &str) {
    write(
        frame.buffer_mut(),
        row(inner, inner.height.saturating_sub(1)),
        s,
        fg(TEAL),
    );
}

const INSPECTOR_SIZE: (u16, u16) = (78, 19);

pub(super) fn inspector_body(area: Rect) -> Rect {
    let outer = theme::dialog_rect(area, INSPECTOR_SIZE);
    let inner = inset(inset(outer, 1, 1), 1, 0);
    Rect::new(
        inner.x,
        inner.y.saturating_add(3),
        inner.width,
        inner.height.saturating_sub(4),
    )
}

fn wrap_inspector_lines(lines: Vec<String>, width: u16) -> Vec<String> {
    if width == 0 {
        return Vec::new();
    }
    let width = usize::from(width);
    lines
        .into_iter()
        .flat_map(|line| wrap_inspector_line(line, width))
        .collect()
}

pub(super) fn wrap_inspector_line(line: String, width: usize) -> Vec<String> {
    use ratatui::{style::Style, text::Span};
    if Span::raw(line.as_str()).width() <= width {
        return vec![line];
    }
    let mut wrap = InspectorWrap::default();
    for grapheme in Line::raw(line.as_str()).styled_graphemes(Style::default()) {
        wrap.push_grapheme(grapheme.symbol, width);
    }
    wrap.finish()
}

#[derive(Default)]
struct InspectorWrap {
    rows: Vec<String>,
    row: String,
    cells: usize,
    break_at: Option<usize>,
    continuation: bool,
}

impl InspectorWrap {
    fn push_grapheme(&mut self, symbol: &str, width: usize) {
        use ratatui::text::Span;
        let blank = symbol.chars().all(char::is_whitespace);
        let n = Span::raw(symbol).width();
        if n > width {
            return;
        }
        if self.cells + n > width {
            self.wrap_overflow(blank, n, width);
        }
        if blank && self.continuation && self.row.is_empty() {
            return;
        }
        if blank && !self.row.trim().is_empty() {
            self.break_at = Some(self.row.len());
        }
        self.row.push_str(symbol);
        self.cells += n;
    }

    fn wrap_overflow(&mut self, blank: bool, n: usize, width: usize) {
        if !blank && self.break_at.is_some() {
            self.split_at_break();
        }
        if self.cells + n > width {
            self.flush_row();
        }
        self.break_at = None;
        self.continuation = true;
    }

    fn split_at_break(&mut self) {
        use ratatui::text::Span;
        let at = self.break_at.expect("wrap break position");
        let tail = self.row.split_off(at);
        self.rows.push(self.row.trim_end().to_owned());
        self.row = tail.trim_start().to_owned();
        self.cells = Span::raw(self.row.as_str()).width();
    }

    fn flush_row(&mut self) {
        self.rows.push(self.row.trim_end().to_owned());
        self.row.clear();
        self.cells = 0;
    }

    fn finish(mut self) -> Vec<String> {
        if !self.row.is_empty() {
            self.flush_row();
        }
        self.rows
    }
}

pub(super) fn inspector_rows(
    state: &ViewState,
    data: &dyn SnapshotLookup,
    width: u16,
) -> Vec<String> {
    wrap_inspector_lines(
        source_lines(state.widget().kind, data, state.clock()),
        width,
    )
}

pub(super) fn inspector(
    frame: &mut Frame,
    state: &ViewState,
    data: &dyn SnapshotLookup,
    scroll: usize,
) -> Rect {
    let widget = state.widget();
    let outer = theme::dialog_rect(frame.area(), INSPECTOR_SIZE);
    let inner = inset(
        theme::dialog(
            frame,
            frame.area(),
            INSPECTOR_SIZE,
            "SOURCE INSPECTOR",
            &format!("CH {:02}", state.channel_number(state.selected)),
        ),
        1,
        0,
    );
    write(
        frame.buffer_mut(),
        row(inner, 1),
        widget.label(),
        bold(MINT),
    );
    let body = inspector_body(frame.area());
    let rows = inspector_rows(state, data, body.width);
    let page = usize::from(body.height);
    let max = rows.len().saturating_sub(page);
    let offset = scroll.min(max);
    for (y, line) in rows.iter().skip(offset).take(page).enumerate() {
        write(frame.buffer_mut(), row(body, y as u16), line, fg(TEXT));
    }
    let footer = if max == 0 || page == 0 {
        "Esc Back".to_owned()
    } else if inner.width >= 45 {
        format!("Up/Dn / PgUp/Dn   {}/{}   Esc Back", offset + 1, max + 1)
    } else {
        format!("Up/Dn  {}/{}  Esc Back", offset + 1, max + 1)
    };
    hint(frame, inner, &footer);
    outer
}

pub(super) fn help(frame: &mut Frame, state: &ViewState) -> Rect {
    let size = (122, 22);
    let outer = theme::dialog_rect(frame.area(), size);
    let tag = if state.is_widget_active() {
        "WIDGET MODE"
    } else {
        "MAINFRAME MODE"
    };
    let inner = theme::dialog(frame, frame.area(), size, "KEYBOARD SHORTCUTS", tag);
    let inner = inset(inner, 1, 0);
    if inner.width < 24 || inner.height < 6 {
        return outer;
    }
    let widget_rows = crate::keymap::help_from_keys(crate::keymap::active_widget_keys(state));
    let widget_title = format!("THIS WIDGET: {}", state.widget().kind.title());
    let move_rows: &[(&str, &str)] = &[
        ("WASD / ↑↓←→", "Move highlight / widget"),
        ("E / Enter", "Engage / Fullscreen"),
        ("Esc", "Exit mode or overlay"),
        ("Backspace", "Previous wall"),
        ("H", "Home"),
        ("\\", "Toggle directory"),
        ("/", "Search library"),
        ("*", "Toggle favorite"),
        ("Shift+Arrows", "Reorder widget slot"),
        ("Tab / S-Tab", "Next / prev channel"),
        ("PgUp / PgDn", "Prev / next page"),
        ("1–6", "Focus numbered pane"),
        ("Mouse", "Click · 2x Full · Drag"),
    ];
    let desk_rows: &[(&str, &str)] = &[
        ("R", "Replace or save as desk"),
        ("G", "Config (this widget)"),
        ("V", "Cycle layout (Mainframe)"),
        ("T", "Auto-rotate (Mainframe)"),
        ("C", "Cycle phosphor theme"),
        ("X", "Inspect data source"),
        ("~ / Ctrl+K", "Commands & Config"),
        ("Space", "Pause / resume motion"),
        ("[ / ] / F1–12", "Switch dashboard"),
        ("Z / ?", "Keyboard shortcuts"),
        ("QQ / Ctrl+Q", "Quit safely"),
    ];
    if inner.width >= 84 {
        let col_w = (inner.width.saturating_sub(4)) / 3;
        let c0 = Rect::new(inner.x, inner.y + 1, col_w, inner.height.saturating_sub(2));
        let c1 = Rect::new(
            inner.x + col_w + 2,
            inner.y + 1,
            col_w,
            inner.height.saturating_sub(2),
        );
        let c2 = Rect::new(
            inner.x + (col_w + 2) * 2,
            inner.y + 1,
            inner.width.saturating_sub((col_w + 2) * 2),
            inner.height.saturating_sub(2),
        );
        let active = state.is_widget_active();
        draw_help_col(frame, c0, "MOVE & FOCUS", !active, move_rows);
        draw_help_col(frame, c1, "DASHBOARD", !active, desk_rows);
        draw_help_owned_col(frame, c2, &widget_title, active, &widget_rows);
    } else {
        draw_help_col(frame, inner, "MOVE & DASHBOARD", true, move_rows);
    }
    hint(
        frame,
        inner,
        "~ Commands for CRT / Usage HUD / ASCII / Reduced color   Esc Back",
    );
    outer
}

fn draw_help_col(
    frame: &mut Frame,
    area: Rect,
    title: &str,
    highlight: bool,
    rows: &[(&str, &str)],
) {
    let owned: Vec<_> = rows.iter().map(|&(k, d)| (k, d.to_string())).collect();
    draw_help_owned_col(frame, area, title, highlight, &owned);
}

fn draw_help_owned_col(
    frame: &mut Frame,
    area: Rect,
    title: &str,
    highlight: bool,
    rows: &[(&str, String)],
) {
    let buf = frame.buffer_mut();
    theme::ellipsize(
        buf,
        row(area, 0),
        title,
        if highlight { bold(MINT) } else { bold(TEAL) },
    );
    for (i, (key, action)) in rows.iter().enumerate() {
        let y = i as u16 + 2;
        if y >= area.height {
            break;
        }
        let line = row(area, y);
        let kwidth = 13u16.min(line.width);
        theme::ellipsize(
            buf,
            Rect {
                width: kwidth,
                ..line
            },
            key,
            bold(TEAL),
        );
        if line.width > kwidth + 1 {
            let desc = Rect::new(line.x + kwidth + 1, line.y, line.width - kwidth - 1, 1);
            theme::ellipsize(buf, desc, action, fg(TEXT));
        }
    }
}

#[cfg(test)]
mod inspector_tests {
    use super::wrap_inspector_lines;

    #[test]
    fn source_urls_wrap_without_losing_the_tail_or_splitting_graphemes() {
        let rows = wrap_inspector_lines(
            vec!["https://x.example/whole".into(), "a界e\u{301}b".into()],
            4,
        );
        assert_eq!(&rows[..6], &["http", "s://", "x.ex", "ampl", "e/wh", "ole"]);
        assert_eq!(&rows[6..], &["a界e\u{301}", "b"]);
        assert_eq!(
            wrap_inspector_lines(vec!["one two three".into()], 7),
            ["one two", "three"]
        );
        assert_eq!(
            wrap_inspector_lines(vec!["one two three".into()], 6),
            ["one", "two", "three"]
        );
        assert!(wrap_inspector_lines(vec!["hidden".into()], 0).is_empty());
    }
}
