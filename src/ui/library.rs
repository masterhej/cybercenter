//! Full-terminal browser. Results hold typed references only. The preview
//! reads existing snapshots or a labeled sample, with no feed registration.
use super::*;
use crate::{
    catalog::{self, Collection, Match, PANELS},
    layout::{HitMap, HitTarget, Navigation},
    theme::{AMBER, BAR, BASE, MINT, MUTED, TEAL, TEXT, bold, fg, inset, right, row, write},
    workspace::LibraryScope,
};
use ratatui::{buffer::Buffer, text::Span};

pub(super) fn draw(
    frame: &mut Frame,
    state: &ViewState,
    raw: &Sources,
    query: &str,
    cursor: usize,
    hits: &mut HitMap,
) {
    let area = frame.area();
    let scope = state.ops.workspace.library;
    let results = scope.items(&state.config, query);
    header(frame.buffer_mut(), area, query, hits);
    if area.height >= 14 {
        tabs(frame.buffer_mut(), row(area, 3), scope, query, hits);
    }
    let (list, detail) = regions(area);
    if results.is_empty()
        && let Some(places) = scope.place_fallback(query)
    {
        let cursor = cursor.min(places.len() - 1);
        super::place_browser::panel(
            frame,
            state,
            hits,
            (list, detail),
            &places,
            cursor,
            (None, query),
        );
        let label = if state.config.is_channel_disabled(places[cursor].kind) {
            " Enter Channel settings "
        } else {
            " Enter Use place "
        };
        let line = row(area, area.height.saturating_sub(1));
        theme::fill(frame.buffer_mut(), line, BAR);
        buttons_row(
            frame.buffer_mut(),
            line,
            &[
                (label, Navigation::Open),
                (" Tab Places ", Navigation::Places),
                (" Esc Close ", Navigation::Close),
            ],
            hits,
        );
        return;
    }
    let cursor = cursor.min(results.len().saturating_sub(1));
    let item = results.get(cursor).copied();
    draw_results(frame, list, state, &results, cursor, hits);
    if let Some(item) = item {
        details(frame, detail, state, raw, item, query);
    }
    place_matches(frame.buffer_mut(), area, query, hits);
    footer(frame.buffer_mut(), area, state, item, hits);
}

fn place_matches(buf: &mut Buffer, area: Rect, query: &str, hits: &mut HitMap) {
    if area.height < 10 || query.trim().is_empty() {
        return;
    }
    let choices = crate::places::results(None, query);
    if let Some(first) = choices.first() {
        let noun = if choices.len() == 1 {
            "place"
        } else {
            "places"
        };
        let text = format!(
            " Tab   {} {noun}    /    {}   {} ",
            choices.len(),
            first.place().name,
            first.kind.short()
        );
        let line = row(area, area.height - 2);
        write(buf, line, &text, bold(MINT));
        hits.push(line, HitTarget::Navigate(Navigation::Places));
    }
}

fn scope_label(scope: LibraryScope, query: &str, compact: bool) -> &'static str {
    match scope {
        LibraryScope::Explore if query.trim().is_empty() => {
            if compact {
                " Exp "
            } else {
                " Explore "
            }
        }
        LibraryScope::Explore => " All ",
        LibraryScope::Channels => {
            if compact {
                " Log "
            } else {
                " Logical "
            }
        }
        LibraryScope::Favorites => {
            if compact {
                " Fav "
            } else {
                " Favorites "
            }
        }
        LibraryScope::Live => " Live ",
        LibraryScope::Archive => {
            if compact {
                " Arch "
            } else {
                " Archives "
            }
        }
        LibraryScope::Alphabetical => " A-Z ",
    }
}

fn tabs(buf: &mut Buffer, line: Rect, current: LibraryScope, query: &str, hits: &mut HitMap) {
    let mut x = line.x + 1;
    let compact = line.width < 62;
    for scope in LibraryScope::ALL {
        let avail = line.right().saturating_sub(x);
        if avail == 0 {
            break;
        }
        let label = scope_label(scope, query, compact);
        let width = (label.len() as u16).min(avail);
        let rect = Rect { x, width, ..line };
        let style = if scope == current {
            bold(MINT).bg(BAR)
        } else {
            fg(MUTED)
        };
        write(buf, rect, label, style);
        hits.push(rect, HitTarget::Navigate(Navigation::Scope(scope)));
        x = x.saturating_add(width + 1);
    }
    if line.right().saturating_sub(x) > 22 {
        write(
            buf,
            Rect {
                x,
                width: 21,
                ..line
            },
            "Left / Right   Filter",
            fg(TEAL),
        );
    }
}

pub(crate) fn page_size(area: Rect) -> usize {
    let (list, _) = regions(area);
    let rows = if list.height >= 5 {
        list.height - 2
    } else {
        list.height
    };
    usize::from(rows).max(1)
}

fn regions(area: Rect) -> (Rect, Rect) {
    let top = if area.height >= 14 { 5 } else { 2 };
    split(Rect::new(
        area.x,
        area.y + top,
        area.width,
        area.height.saturating_sub(top + 2),
    ))
}

fn split(area: Rect) -> (Rect, Rect) {
    if area.width >= 70 {
        let width = ((u32::from(area.width) * 3 / 10) as u16).clamp(30, 48);
        let list = Rect { width, ..area };
        let detail = Rect {
            x: list.right() + 1,
            width: area.width - width - 1,
            ..area
        };
        (list, detail)
    } else {
        let height = if area.height > 18 {
            area.height / 2
        } else {
            area.height.saturating_sub(4).max(1).min(area.height)
        };
        let list = Rect { height, ..area };
        (
            list,
            Rect {
                y: list.bottom(),
                height: area.height - height,
                ..area
            },
        )
    }
}

fn header(buf: &mut Buffer, area: Rect, query: &str, hits: &mut HitMap) {
    let heading = row(area, 0);
    theme::fill(buf, heading, BAR);
    write(buf, heading, " CHANNEL LIBRARY ", bold(BASE).bg(MINT));
    if area.width >= 64 {
        let counts = format!(
            " {} instruments  /  {} collections ",
            PANELS.len(),
            Collection::ALL.len()
        );
        write(
            buf,
            Rect {
                x: area.x + 18,
                width: area.width - 18,
                ..heading
            },
            &counts,
            fg(TEXT),
        );
    }
    if area.width >= 30 {
        right(buf, heading, " Esc Close ", bold(MINT));
        hits.push(
            Rect {
                x: area.right() - 11,
                width: 11,
                ..heading
            },
            HitTarget::Navigate(Navigation::Close),
        );
    }
    let field = inset(row(area, 1), 1, 0);
    theme::fill(buf, field, BAR);
    write(buf, field, " / ", bold(MINT));
    if field.width <= 3 {
        return;
    }
    let field = Rect {
        x: field.x + 3,
        width: field.width - 3,
        ..field
    };
    if query.is_empty() {
        write(
            buf,
            field,
            "Search channels, topics, collections or keywords",
            fg(MUTED),
        );
    } else {
        let max = field.width.saturating_sub(1) as usize;
        let mut end = query;
        while Span::raw(end).width() > max {
            end = &end[end.chars().next().unwrap().len_utf8()..];
        }
        write(buf, field, &format!("{end}_"), bold(TEXT));
    }
}

fn draw_results(
    frame: &mut Frame,
    area: Rect,
    state: &ViewState,
    items: &[Match],
    cursor: usize,
    hits: &mut HitMap,
) {
    if area.is_empty() {
        return;
    }
    let position = format!("{} / {}", (cursor + 1).min(items.len()), items.len());
    let inner = if area.height >= 5 {
        theme::plate(frame, area, "RESULTS", &position, TEAL)
    } else {
        area
    };
    let buf = frame.buffer_mut();
    if items.is_empty() {
        if state.ops.workspace.library == LibraryScope::Favorites
            && state.config.favorites.is_empty()
        {
            write(buf, row(inner, 0), " No favorites yet", bold(MINT));
            write(buf, row(inner, 1), " Use * on a channel.", fg(MUTED));
        } else {
            write(buf, row(inner, 0), " No results", bold(AMBER));
            write(buf, row(inner, 1), " Try a shorter search.", fg(MUTED));
        }
        return;
    }
    let count = usize::from(inner.height);
    let offset = super::result_page_start(cursor, count);
    for (i, &item) in items.iter().enumerate().skip(offset).take(count) {
        let line = row(inner, (i - offset) as u16);
        hits.push(line, HitTarget::Navigate(Navigation::Result(i)));
        result_row(buf, line, state, item, i == cursor);
    }
}

fn result_badge(state: &ViewState, item: Match, width: u16) -> (&'static str, String) {
    let enabled = || {
        item.kinds()
            .iter()
            .filter(|&&k| !state.config.is_channel_disabled(k))
            .count()
    };
    match item {
        Match::Topic(_) if width < 34 => ("+", enabled().to_string()),
        Match::Topic(_) => ("+", format!("TOPIC {}", enabled())),
        Match::Path(..) => ("  ", enabled().to_string()),
        Match::Collection(_) => ("+", format!("SET {}", enabled())),
        Match::Channel(k) => {
            let label = k.info().source.label();
            let status = if state.config.is_channel_disabled(k) {
                "OFF"
            } else if width < 36 && label.len() > 9 {
                "MIXED"
            } else {
                label
            };
            let star = if state.config.favorites.contains(&k) {
                "*"
            } else {
                " "
            };
            (star, status.to_owned())
        }
    }
}

fn result_row(buf: &mut Buffer, line: Rect, state: &ViewState, item: Match, selected: bool) {
    let (marker, badge) = result_badge(state, item, line.width);
    let style = if selected {
        theme::selected()
    } else if matches!(item, Match::Topic(_)) {
        bold(MINT).bg(BAR)
    } else if matches!(item, Match::Collection(_)) {
        bold(TEAL)
    } else {
        fg(TEXT)
    };
    buf.set_style(line, style);
    let width = line.width.saturating_sub(badge.len() as u16 + 2);
    let title = if let Match::Channel(k) = item {
        let label = state.config.channel_label(k);
        if label == k.title() && label.len() + 3 > width as usize {
            k.short()
        } else {
            label
        }
    } else {
        item.title()
    };
    theme::ellipsize(
        buf,
        Rect { width, ..line },
        &format!(" {marker} {title}"),
        style,
    );
    right(
        buf,
        line,
        &format!("{badge} "),
        if selected { style } else { fg(MUTED) },
    );
}

fn describe(state: &ViewState, item: Match, topic: catalog::Topic) -> (String, String) {
    match item {
        Match::Topic(t) => {
            let enabled = |k| !state.config.is_channel_disabled(k);
            let count = t.members().iter().filter(|&&k| enabled(k)).count();
            let leads = t.overview(enabled);
            let names = leads
                .iter()
                .map(|k| k.title())
                .collect::<Vec<_>>()
                .join(" / ");
            (
                format!("{count} channels   /   {} on overview", leads.len()),
                names,
            )
        }
        Match::Collection(g) | Match::Path(_, g) => {
            let parents = g
                .parents()
                .iter()
                .map(|t| t.label())
                .collect::<Vec<_>>()
                .join("  +  ");
            let names = g
                .members()
                .iter()
                .map(|k| {
                    if state.config.is_channel_disabled(*k) {
                        format!("{} [OFF]", k.title())
                    } else {
                        k.title().to_owned()
                    }
                })
                .collect::<Vec<_>>()
                .join(" / ");
            let path = if g.parents().len() > 1 {
                format!("{parents}    >    Open in {}", topic.label())
            } else {
                parents
            };
            (path, names)
        }
        Match::Channel(k) => {
            let paths = k
                .paths()
                .map(|(t, g)| format!("{} / {}", t.label(), g.label()))
                .collect::<Vec<_>>()
                .join("    +    ");
            (paths, k.description().into())
        }
    }
}

fn detail_heading(buf: &mut Buffer, line: Rect, state: &ViewState, item: Match) {
    let name = match item {
        Match::Channel(k) if state.config.channel_label(k) != k.title() => {
            format!("{} / {}", state.config.channel_label(k), k.title())
        }
        _ => item.title().to_uppercase(),
    };
    theme::ellipsize(buf, line, &name, bold(MINT));
    if let Match::Channel(k) = item
        && k.config_key().len() + name.len() + 3 < line.width as usize
    {
        right(buf, line, k.config_key(), fg(MUTED));
    }
}

fn source_tag(item: Match, lead: Kind) -> String {
    let Match::Channel(k) = item else {
        return format!("Lead channel   /   {}", lead.title());
    };
    match k.info().size.graphics {
        Some((w, h)) => format!("{}   /   Full plot {w} x {h}", k.info().source.label()),
        _ => k.info().source.label().into(),
    }
}

fn attribution_block(frame: &mut Frame, body: Rect, y: u16, item: Match, commercial: bool) -> u16 {
    let Match::Channel(k) = item else {
        return 0;
    };
    let Some(meta) = k.metadata().filter(|_| body.height > y + 2) else {
        return 0;
    };
    let prov = meta.provider_for(commercial);
    let line = format!(
        "{}  ·  {} ({})",
        meta.domain_meta().label,
        prov.name,
        prov.license
    );
    text_block(
        frame,
        body,
        y + 1,
        &line,
        MUTED,
        if body.height >= 24 { 2 } else { 1 },
    )
}

fn details(
    frame: &mut Frame,
    area: Rect,
    state: &ViewState,
    raw: &Sources,
    item: Match,
    query: &str,
) {
    if area.is_empty() {
        return;
    }
    let body = inset(area, 1, 0);
    let lead = item
        .kinds()
        .iter()
        .copied()
        .find(|&k| !state.config.is_channel_disabled(k))
        .unwrap_or(item.kinds()[0]);
    let (topic, _) = item.path(query, state.ops.workspace.wall.topic());
    let (route, summary) = describe(state, item, topic);
    detail_heading(frame.buffer_mut(), row(body, 0), state, item);
    let routes = text_block(frame, body, 1, &route, TEAL, 2);
    let max_info = if body.height >= 20 { 4 } else { 2 };
    let info = text_block(frame, body, 1 + routes, &summary, TEXT, max_info);
    let y = 1 + routes + info;
    theme::ellipsize(
        frame.buffer_mut(),
        row(body, y),
        &source_tag(item, lead),
        fg(MUTED),
    );
    let extra = attribution_block(
        frame,
        body,
        y,
        item,
        state.config.feed_profile.is_commercial(),
    );
    let used = y + extra + if area.height > 20 { 3 } else { 1 };
    let preview = Rect {
        y: area.y + used,
        height: area.height.saturating_sub(used),
        ..area
    };
    if preview.height >= 7 && preview.width >= 26 {
        dialogs::preview_widget(frame, preview, state, raw, lead, true);
    }
}

pub(super) fn text_block(
    frame: &mut Frame,
    area: Rect,
    y: u16,
    s: &str,
    color: Color,
    max: u16,
) -> u16 {
    let lines = dialogs::wrap_inspector_line(s.to_owned(), area.width as usize);
    let height = (lines.len() as u16)
        .min(max)
        .min(area.height.saturating_sub(y));
    for (i, text) in lines.iter().take(height as usize).enumerate() {
        write(frame.buffer_mut(), row(area, y + i as u16), text, fg(color));
    }
    height
}

fn footer(buf: &mut Buffer, area: Rect, state: &ViewState, item: Option<Match>, hits: &mut HitMap) {
    let line = row(area, area.height.saturating_sub(1));
    theme::fill(buf, line, BAR);
    if !state.notice.is_empty() {
        write(
            buf,
            row(area, area.height.saturating_sub(2)),
            &state.notice,
            fg(AMBER),
        );
    }
    let mut buttons = Vec::new();
    if let Some(item) = item {
        let label = match item {
            _ if item
                .kinds()
                .iter()
                .all(|&k| state.config.is_channel_disabled(k)) =>
            {
                " Enter Channel settings "
            }
            Match::Collection(_) | Match::Path(..) => " Enter Open collection ",
            Match::Topic(_) => " Enter Open overview ",
            Match::Channel(_) => " Enter Focus channel ",
        };
        buttons.push((label, Navigation::Open));
        if let Match::Channel(k) = item {
            let star = if state.config.favorites.contains(&k) {
                " * Unstar "
            } else {
                " * Favorite "
            };
            buttons.push((star, Navigation::Star));
        }
    }
    buttons.push((" Tab Places ", Navigation::Places));
    buttons.push((" Esc Close ", Navigation::Close));
    buttons_row(buf, line, &buttons, hits);
    if area.width >= 96 {
        right(buf, line, " Up/Down Select   PgUp/Dn Scroll ", fg(MUTED));
    }
}

pub(super) fn buttons_row(
    buf: &mut Buffer,
    line: Rect,
    buttons: &[(&str, Navigation)],
    hits: &mut HitMap,
) {
    let mut x = line.x;
    for &(label, target) in buttons {
        let width = (label.len() as u16).min(line.right().saturating_sub(x));
        let r = Rect { x, width, ..line };
        let style = if x == line.x {
            bold(BASE).bg(MINT)
        } else {
            bold(TEAL).bg(BAR)
        };
        hits.push(r, HitTarget::Navigate(target));
        write(buf, r, label, style);
        x += width + 1;
    }
}

pub(super) fn save_as(frame: &mut Frame, state: &ViewState, name: &str, hits: &mut HitMap) {
    let inner = theme::dialog(frame, frame.area(), (64, 12), "SAVE AS DESK", "");
    let area = inset(inner, 1, 0);
    let buf = frame.buffer_mut();
    let count = state.wall_indices().len();
    write(
        buf,
        row(area, 0),
        &format!("Copy all {count} instruments to an editable desk."),
        fg(TEXT),
    );
    write(
        buf,
        row(area, 1),
        "The original collection will stay available.",
        fg(MUTED),
    );
    write(buf, row(area, 3), "DESK NAME", bold(TEAL));
    theme::fill(buf, row(area, 4), BAR);
    write(buf, row(area, 4), &format!(" {name}_"), bold(MINT));
    write(buf, row(area, 5), "Ctrl+U Clear name", fg(MUTED));
    write(buf, row(area, 6), &state.notice, fg(AMBER));
    buttons_row(
        buf,
        row(area, area.height.saturating_sub(1)),
        &[
            (" Enter Save & replace ", Navigation::Open),
            (" Esc Cancel ", Navigation::Close),
        ],
        hits,
    );
}
