//! Searchable locations, with a preview drawn using local recordings only.
//! No new live bindings, disk writes or changes to the actual widget on hover.
mod locator;
use super::*;
use crate::{
    layout::{HitMap, HitTarget, Navigation},
    places::{self, Choice, Nearby},
    theme::{AMBER, BAR, BASE, MINT, MUTED, TEAL, TEXT, bold, fg, inset, right, row, write},
};
pub(crate) use locator::pick as map_pick;
use ratatui::{buffer::Buffer, text::Span};

pub(super) fn draw(frame: &mut Frame, state: &ViewState, hits: &mut HitMap) {
    let Screen::Places {
        channel,
        query,
        cursor,
        near,
        draft,
        ..
    } = &state.screen
    else {
        return;
    };
    let area = frame.area();
    if let Some(name) = &draft.name {
        review(frame, state, hits, draft, name);
        return;
    }
    let results = places::ordered(*channel, query, near.as_deref());
    let cursor = (*cursor).min(results.len().saturating_sub(1));
    let selected = results.get(cursor).copied();
    header(
        frame.buffer_mut(),
        area,
        *channel,
        query,
        selected,
        (near.as_deref(), !draft.marks.is_empty()),
        hits,
    );
    if area.height >= 14 && !draft.marks.is_empty() {
        draft_summary(frame.buffer_mut(), row(area, 3), draft, hits);
    }
    panel(
        frame,
        state,
        hits,
        regions(area),
        &results,
        cursor,
        (*channel, query),
    );
    footer(frame.buffer_mut(), area, state, selected, hits);
}

pub(super) fn panel(
    frame: &mut Frame,
    state: &ViewState,
    hits: &mut HitMap,
    (list, details): (Rect, Rect),
    results: &[Choice],
    cursor: usize,
    (channel, query): (Option<Kind>, &str),
) {
    let selected = results.get(cursor).copied();
    let (list, map) = locator::split(
        list,
        results,
        matches!(state.screen, Screen::Library { .. }),
    );
    let (near, marks) = match &state.screen {
        Screen::Places { near, draft, .. } => (near.as_deref(), draft.marks.as_slice()),
        _ => (None, &[][..]),
    };
    locator::draw(frame, map, hits, results, cursor, near);
    let tag = format!("{} / {}", (cursor + 1).min(results.len()), results.len());
    let inner = if list.height >= 5 {
        theme::plate(
            frame,
            list,
            if near.is_some() {
                "NEAREST"
            } else if channel.is_some() {
                "LOCATIONS"
            } else {
                "ALL PLACES"
            },
            &tag,
            TEAL,
        )
    } else {
        list
    };
    let count = usize::from(inner.height);
    let offset = result_page_start(cursor, count);
    for (i, &choice) in results.iter().enumerate().skip(offset).take(count) {
        let line = row(inner, (i - offset) as u16);
        hits.push(line, HitTarget::Navigate(Navigation::Result(i)));
        draw_row(
            frame.buffer_mut(),
            line,
            choice,
            channel.is_none(),
            cursor == i,
            marks.contains(&choice),
            near,
        );
    }
    if let Some(choice) = selected {
        detail(frame, details, state, choice, query, near);
    } else {
        empty(
            frame.buffer_mut(),
            inner,
            details,
            channel.is_some(),
            query,
            hits,
        );
    }
}

fn regions(area: Rect) -> (Rect, Rect) {
    let top = if area.height >= 14 { 4 } else { 2 };
    let body = Rect {
        y: area.y + top,
        height: area.height.saturating_sub(top + 1),
        ..area
    };
    if area.width >= 70 {
        let width = (body.width / 5 * 2).clamp(30, 56);
        let results = Rect { width, ..body };
        let details = Rect {
            x: results.right() + 1,
            width: body.width - width - 1,
            ..body
        };
        (results, details)
    } else {
        let height = body.height.saturating_sub(5).max(2).min(body.height);
        let results = Rect { height, ..body };
        (
            results,
            Rect {
                y: results.bottom(),
                height: body.height - height,
                ..body
            },
        )
    }
}

pub(crate) fn page_size(
    area: Rect,
    channel: Option<Kind>,
    query: &str,
    near: Option<&Nearby>,
) -> usize {
    let choices = places::ordered(channel, query, near);
    let height = locator::split(regions(area).0, &choices, false).0.height;
    usize::from(if height >= 5 { height - 2 } else { height }).max(1)
}

fn query_bar(buf: &mut Buffer, area: Rect, query: &str, hits: &mut HitMap) {
    let search = row(area, 1);
    write(buf, search, " > ", bold(MINT));
    let search = if !query.is_empty() && search.width >= 56 {
        clear_link(buf, search, hits)
    } else {
        search
    };
    let input = Rect {
        x: search.x + 3,
        width: search.width.saturating_sub(3),
        ..search
    };
    if query.is_empty() {
        write(
            buf,
            input,
            "Search names, regions, channels or IDs   /   Try live or archive",
            fg(MUTED),
        );
    } else {
        let mut tail = query;
        while !tail.is_empty() && Span::raw(tail).width() >= input.width as usize {
            tail = &tail[tail.chars().next().unwrap().len_utf8()..];
        }
        write(buf, input, &format!("{tail}_"), bold(TEXT));
    }
}

fn header(
    buf: &mut Buffer,
    area: Rect,
    channel: Option<Kind>,
    query: &str,
    choice: Option<Choice>,
    (near, marked): (Option<&Nearby>, bool),
    hits: &mut HitMap,
) {
    let title = row(area, 0);
    theme::fill(buf, title, BAR);
    write(buf, title, " PLACES ", bold(BASE).bg(MINT));
    let heading = if let Some(origin) = near {
        format!("Near {}   /   by distance", origin.anchor.place().name)
    } else {
        channel.map_or_else(
            || "Across all channels".to_owned(),
            |k| format!("{}  /  {} places", k.title(), places::list(k).len()),
        )
    };
    if title.width > 20 {
        let heading_rect = Rect {
            x: title.x + 10,
            width: title.width.saturating_sub(22),
            ..title
        };
        theme::ellipsize(buf, heading_rect, &heading, bold(TEXT));
        let close = Rect {
            x: title.right() - 11,
            width: 11,
            ..title
        };
        let label = if marked { " Esc Clear " } else { " Esc Back " };
        write(buf, close, label, bold(TEAL));
        hits.push(close, HitTarget::Navigate(Navigation::Close));
    }
    query_bar(buf, area, query, hits);
    if area.height >= 14 {
        let current = channel.or_else(|| choice.map(|c| c.kind));
        scopes(buf, row(area, 2), current, channel.is_none(), query, hits);
    }
}

fn scopes(
    buf: &mut Buffer,
    line: Rect,
    current: Option<Kind>,
    all: bool,
    query: &str,
    hits: &mut HitMap,
) {
    let channel = current.map_or("This channel", Kind::short);
    let mut x = line.x + 1;
    for (label, wide) in [
        (format!(" {channel} "), false),
        (" All places ".to_owned(), true),
    ] {
        let width = (Span::raw(&label).width() as u16).min(line.right().saturating_sub(x));
        let area = Rect { x, width, ..line };
        let color = if all == wide {
            bold(MINT).bg(BAR)
        } else {
            fg(TEAL)
        };
        write(buf, area, &label, color);
        hits.push(area, HitTarget::Navigate(Navigation::PlaceScope(wide)));
        x += width + 1;
    }
    if x + 22 <= line.right() {
        write(
            buf,
            Rect {
                x,
                width: 22,
                ..line
            },
            " Tab   Switch scope",
            fg(MUTED),
        );
        x += 22;
    }
    if all {
        filter_terms(buf, line, x, query, hits);
    }
}

fn filter_terms(buf: &mut Buffer, line: Rect, mut x: u16, query: &str, hits: &mut HitMap) {
    if line.right().saturating_sub(x) < 24 {
        return;
    }
    write(
        buf,
        Rect {
            x,
            width: 7,
            ..line
        },
        "Filter",
        fg(MUTED),
    );
    x += 7;
    for &term in places::FILTERS {
        let width = term.len() as u16 + 2;
        if x + width > line.right() {
            break;
        }
        let active = query
            .split_whitespace()
            .any(|w| w.eq_ignore_ascii_case(term));
        let style = if active {
            bold(BASE).bg(TEAL)
        } else {
            fg(TEAL).bg(BAR)
        };
        let area = Rect { x, width, ..line };
        write(buf, area, &format!(" {term} "), style);
        hits.push(area, HitTarget::Navigate(Navigation::PlaceFilter(term)));
        x += width + 1;
    }
}

fn distance_label(near: &Nearby, choice: Choice) -> String {
    let km = near.distance(choice).unwrap_or_default();
    if near.anchor == choice {
        return "Origin".into();
    }
    if km < 1.0 {
        return "<1 km".into();
    }
    format!("{km:.0} km")
}

fn draw_row(
    buf: &mut Buffer,
    line: Rect,
    choice: Choice,
    all: bool,
    selected: bool,
    marked: bool,
    near: Option<&Nearby>,
) {
    let place = choice.place();
    let (name, meta) = if selected {
        theme::fill(buf, line, BAR);
        (bold(MINT), fg(TEXT))
    } else {
        (fg(TEXT), fg(MUTED))
    };
    let distance = near.map(|n| distance_label(n, choice));
    let line = match distance.as_deref() {
        Some(text) if all && line.width >= 38 => {
            let r = Rect {
                x: line.right() - 9,
                width: 8,
                ..line
            };
            right(buf, r, text, fg(TEAL));
            Rect {
                width: line.width - 9,
                ..line
            }
        }
        _ => line,
    };
    let label = if all {
        choice.kind.short()
    } else {
        distance.as_deref().unwrap_or(place.region)
    };
    let left = if line.width > 24
        && (all
            || Span::raw(place.name).width() + Span::raw(label).width() + 4 <= line.width as usize)
    {
        let max = (line.width * 2 / 5).min(22);
        let width = (Span::raw(label).width() as u16).min(max);
        let right = Rect {
            x: line.right() - width - 1,
            width,
            ..line
        };
        theme::ellipsize(buf, right, label, meta);
        Rect {
            width: line.width - width - 2,
            ..line
        }
    } else {
        line
    };
    let marker = match (selected, marked) {
        (true, true) => ">+",
        (true, false) => "> ",
        (false, true) => "+ ",
        (false, false) => "  ",
    };
    theme::ellipsize(buf, left, &format!("{marker}{}", place.name), name);
}

fn detail_header(frame: &mut Frame, body: Rect, state: &ViewState, choice: Choice) {
    let header = row(body, 0);
    let (mode, color) = if state.config.is_channel_disabled(choice.kind) {
        ("OFF", AMBER)
    } else {
        (choice.source().label(), MINT)
    };
    let left = theme::trailing(frame.buffer_mut(), header, mode, bold(color));
    let channel = if choice.kind.title().len() <= usize::from(left.width) {
        choice.kind.title()
    } else {
        choice.kind.short()
    };
    theme::ellipsize(frame.buffer_mut(), left, channel, bold(TEAL));
}

fn detail(
    frame: &mut Frame,
    area: Rect,
    state: &ViewState,
    choice: Choice,
    query: &str,
    near: Option<&Nearby>,
) {
    if area.is_empty() {
        return;
    }
    let p = choice.place();
    let body = inset(area, 1, 0);
    detail_header(frame, body, state, choice);
    let rows = library::text_block(frame, body, 1, p.name, MINT, 2);
    let y = rows + 1;
    let line = row(body, y);
    let place_id = format!("#{}", p.id);
    let remaining = if Span::raw(p.region).width() + place_id.len() + 2 <= usize::from(line.width) {
        theme::trailing(frame.buffer_mut(), line, &place_id, fg(MUTED))
    } else {
        line
    };
    theme::ellipsize(frame.buffer_mut(), remaining, p.region, fg(TEXT));
    let rows = library::text_block(frame, body, y + 1, p.detail, TEXT, 2);
    let mut next = y + 1 + rows;
    if next + 1 < body.height
        && let Some(names) = places::related(choice, query)
    {
        theme::ellipsize(
            frame.buffer_mut(),
            row(body, next),
            &format!("Matched   {names}"),
            fg(MINT),
        );
        next += 1;
    }
    if next < body.height {
        if let Some(origin) = near {
            let distance = distance_label(origin, choice);
            let label = format!("{}   /   {}", distance, origin.anchor.place().name);
            theme::ellipsize(frame.buffer_mut(), row(body, next), &label, fg(TEAL));
        } else {
            provenance(frame.buffer_mut(), row(body, next), p);
        }
    }
    if body.height.saturating_sub(next + 2) >= 7 && area.width >= 26 {
        let preview = Rect {
            y: area.y + next + 2,
            height: area.height - next - 2,
            ..area
        };
        snapshot(frame, preview, state, choice);
    }
}

fn provenance(buf: &mut Buffer, line: Rect, p: &places::Place) {
    let host = p
        .url
        .split('/')
        .nth(2)
        .unwrap_or(p.url)
        .trim_start_matches("www.");
    let left = if let Some((lat, lon)) = p.coordinates {
        let text = format!(
            "{:.2}{} {:.2}{}",
            lat.abs(),
            if lat < 0. { "S" } else { "N" },
            lon.abs(),
            if lon < 0. { "W" } else { "E" }
        );
        if text.len() + host.len() < usize::from(line.width) {
            theme::trailing(buf, line, &text, fg(TEAL))
        } else {
            line
        }
    } else {
        line
    };
    write(buf, left, host, fg(MUTED));
}

fn snapshot(frame: &mut Frame, area: Rect, state: &ViewState, choice: Choice) {
    let kind = choice.kind;
    let mut widget = Widget::new(kind, &state.config);
    widget.id = format!("places-{}", kind.config_key());
    choice.apply(&mut widget);
    let tracking = choice.tracking();
    let empty = Sources::new();
    let samples = ready_demo_sources(state, &widget, &empty);
    let body = theme::plate(frame, area, "PREVIEW", "OFFLINE", TEAL);
    let mut preview = scene(state, &widget, &samples);
    preview.tracking = Some(&tracking);
    preview.demo = true;
    preview.tiled = true;
    preview.clock = demo_clock(state.tick);
    crate::holo::kitty::begin_instrument(kind, &widget.id);
    scenes::render(frame.buffer_mut(), body, kind, &preview);
    crate::holo::grid::standby::feed(frame.buffer_mut(), body, &preview, kind, "DEMO");
}

fn empty(buf: &mut Buffer, list: Rect, details: Rect, local: bool, query: &str, hits: &mut HitMap) {
    write(buf, row(list, 0), " No places found", bold(AMBER));
    if local {
        let matches = places::results(None, query).len();
        if matches > 0 {
            let link = row(list, 1);
            write(
                buf,
                link,
                &format!(" Tab   {matches} in all places"),
                bold(MINT),
            );
            hits.push(link, HitTarget::Navigate(Navigation::PlaceScope(true)));
            return;
        }
    }
    write(buf, row(list, 1), " Try a shorter name.", fg(MUTED));
    write(
        buf,
        row(details, 0),
        " Try a station ID or another region.",
        fg(TEAL),
    );
}

fn footer(
    buf: &mut Buffer,
    area: Rect,
    state: &ViewState,
    choice: Option<Choice>,
    hits: &mut HitMap,
) {
    let bottom = row(area, area.height.saturating_sub(1));
    theme::fill(buf, bottom, BAR);
    if !state.notice.is_empty() {
        write(buf, bottom, &state.notice, bold(AMBER));
        return;
    }
    let Screen::Places { draft, .. } = &state.screen else {
        return;
    };
    let mut items = draft_buttons(state, choice, draft);
    let all = matches!(
        state.screen,
        Screen::Places {
            channel: Some(_),
            ..
        }
    );
    let scope = if all {
        " Tab All places "
    } else {
        " Tab Channel "
    };
    items.push((scope, Navigation::PlaceScope(all)));
    if matches!(state.screen, Screen::Places { near: Some(_), .. }) {
        items.push((" F2 Original ", Navigation::Nearby));
    } else if choice.is_some_and(|c| c.place().coordinates.is_some()) {
        items.push((" F2 Nearby ", Navigation::Nearby));
    }
    let cancel = if draft.marks.is_empty() {
        " Esc Back "
    } else {
        " Esc Clear "
    };
    items.push((cancel, Navigation::Close));
    library::buttons_row(buf, bottom, &items, hits);
    let occupied: usize = items.iter().map(|(label, _)| label.len() + 1).sum();
    if usize::from(area.width) >= occupied + 34 {
        right(buf, bottom, " Up/Down Select   PgUp/Dn Scroll ", fg(MUTED));
    }
}

fn clear_link(buf: &mut Buffer, area: Rect, hits: &mut HitMap) -> Rect {
    let label = " Ctrl+U Clear ";
    let w = (label.len() as u16).min(area.width);
    let link = Rect {
        x: area.right() - w,
        width: w,
        ..area
    };
    write(buf, link, label, fg(TEAL));
    hits.push(link, HitTarget::Navigate(Navigation::ClearQuery));
    Rect {
        width: area.width - w,
        ..area
    }
}

fn draft_summary(buf: &mut Buffer, line: Rect, draft: &places::Draft, hits: &mut HitMap) {
    let label = format!(" DESK  {} ", draft.marks.len());
    let width = (label.len() as u16).min(line.width);
    let chip = Rect { width, ..line };
    write(buf, chip, &label, bold(BASE).bg(MINT));
    hits.push(chip, HitTarget::Navigate(Navigation::Open));
    // Keep the same left-to-right order as the desk review. Emphasize
    // the latest choices without dropping the active mark off the right.
    let mut names = Vec::new();
    let mut used = 0;
    for choice in draft.marks.iter().rev() {
        let name = choice.place().name;
        let len = Span::raw(name).width() + 5;
        if !names.is_empty() && used + len > usize::from(line.width - width) {
            break;
        }
        used += len;
        names.push(name);
    }
    let more = if names.len() < draft.marks.len() {
        "…"
    } else {
        ""
    };
    names.reverse();
    let text = format!(" {more} {} ", names.join("   /   "));
    theme::ellipsize(
        buf,
        Rect {
            x: chip.right(),
            width: line.width - width,
            ..line
        },
        &text,
        fg(MUTED),
    );
}

fn draft_buttons(
    state: &ViewState,
    choice: Option<Choice>,
    draft: &places::Draft,
) -> Vec<(&'static str, Navigation)> {
    let mut items = Vec::new();
    let disabled = choice.is_some_and(|c| state.config.is_channel_disabled(c.kind));
    if !draft.marks.is_empty() {
        items.push((" Enter Review desk ", Navigation::Open));
    } else if disabled {
        items.push((" Enter Channel settings ", Navigation::Open));
    } else if choice.is_some() {
        items.push((" Enter Use place ", Navigation::Open));
    }
    if let Some(c) = choice.filter(|_| !disabled) {
        let link = if draft.marks.contains(&c) {
            " F3 Unmark "
        } else if draft.marks.is_empty() {
            " F3 Mark for desk "
        } else {
            " F3 Mark "
        };
        items.push((link, Navigation::MarkPlace));
    }
    items
}

fn review(
    frame: &mut Frame,
    state: &ViewState,
    hits: &mut HitMap,
    draft: &places::Draft,
    name: &str,
) {
    let area = frame.area();
    let (left, details) = regions(area);
    let cursor = draft.cursor;
    let n = draft.marks.len();
    let buf = frame.buffer_mut();
    let top = row(area, 0);
    theme::fill(buf, top, BAR);
    write(buf, top, " NEW DESK ", bold(BASE).bg(MINT));
    let info = theme::trailing(buf, top, " Esc Edit ", bold(TEAL));
    hits.push(
        Rect {
            x: info.right(),
            width: top.right() - info.right(),
            ..top
        },
        HitTarget::Navigate(Navigation::Close),
    );
    let input = row(area, 1);
    let input = if input.width >= 36 {
        clear_link(buf, input, hits)
    } else {
        input
    };
    theme::ellipsize(buf, input, &format!(" Name   {name}_"), bold(TEXT));
    if area.height >= 14 {
        write(
            buf,
            row(area, 2),
            " Saves independent copies in Command Grid. Home stays unchanged.",
            fg(MUTED),
        );
    }
    let list = if left.height >= 5 {
        theme::plate(
            frame,
            left,
            "DESK ORDER",
            &format!("{} / {n}", cursor + 1),
            TEAL,
        )
    } else {
        left
    };
    let count = usize::from(list.height);
    let offset = result_page_start(cursor, count);
    for (i, &choice) in draft.marks.iter().enumerate().skip(offset).take(count) {
        let line = row(list, (i - offset) as u16);
        hits.push(line, HitTarget::Navigate(Navigation::Result(i)));
        draw_row(
            frame.buffer_mut(),
            line,
            choice,
            true,
            cursor == i,
            false,
            None,
        );
    }
    if let Some(&choice) = draft.marks.get(cursor) {
        detail(frame, details, state, choice, "", None);
    }
    let bottom = row(area, area.height.saturating_sub(1));
    theme::fill(frame.buffer_mut(), bottom, BAR);
    if state.notice.is_empty() {
        library::buttons_row(
            frame.buffer_mut(),
            bottom,
            &[
                (" Enter Save desk ", Navigation::Open),
                (" Del Remove ", Navigation::RemovePlace),
                (" Esc Edit ", Navigation::Close),
            ],
            hits,
        );
    } else {
        write(frame.buffer_mut(), bottom, &state.notice, bold(AMBER));
    }
}
