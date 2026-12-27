//! The scrollable hierarchy is independent of the wall and its page size.
use super::*;
use crate::{
    catalog::{PANELS, Topic},
    holo::hud::{self, PaneFocus},
    layout::{HitMap, HitTarget, LayoutPlan, Navigation},
    theme::{AMBER, BAR, EDGE, MINT, MUTED, TEAL, TEXT, bold, fg, inset, right, row, write},
    workspace::{DirectoryPage, Row, Wall},
};
use ratatui::{
    buffer::Buffer,
    text::Span,
    widgets::{Paragraph, Wrap},
};

/// On narrow walls the directory owns the body. It must not paint a torn
/// slice of an instrument or let clicks select a hidden pane.
pub(super) fn drawer(
    frame: &mut Frame,
    area: Rect,
    state: &ViewState,
    plan: &LayoutPlan,
    hits: &mut HitMap,
) {
    hits.clear();
    hits.push(frame.area(), HitTarget::Navigate(Navigation::Close));
    let width = if area.width >= 56 {
        (area.width / 2).min(32)
    } else {
        area.width
    };
    draw(frame, Rect { width, ..area }, state, plan, hits);
    if width == area.width {
        return;
    }
    let panel = Rect {
        x: area.x + width + 1,
        width: area.width - width - 1,
        ..area
    };
    let inner = hud::plate(
        frame,
        panel,
        "IN FOCUS",
        "Esc",
        TEAL,
        PaneFocus::Idle,
        state.ascii,
    );
    let on_wall = plan.pane_count as u16 + 2;
    let inner = inset(inner, 1, 0);
    let height = if inner.height >= on_wall + 8 && plan.pane_count > 0 {
        let h = inner.height - on_wall;
        draw_on_wall(frame, below(inner, h), state, plan, hits);
        h.saturating_sub(1)
    } else {
        inner.height
    };
    draw_details(frame, Rect { height, ..inner }, state, plan);
}

pub(super) fn draw(
    frame: &mut Frame,
    area: Rect,
    state: &ViewState,
    plan: &LayoutPlan,
    hits: &mut HitMap,
) {
    let focused = state.directory_focused();
    let title = match state.ops.workspace.directory.page {
        DirectoryPage::Root => "DIRECTORY".into(),
        DirectoryPage::Desks => "SAVED DESKS".into(),
        DirectoryPage::Topic(t) => t.label().to_uppercase(),
        DirectoryPage::Members => state
            .wall_label()
            .rsplit(" / ")
            .next()
            .unwrap_or("Channels")
            .to_uppercase(),
    };
    let focus = if focused {
        PaneFocus::Highlighted
    } else {
        PaneFocus::Idle
    };
    let inner = hud::plate(frame, area, &title, "\\", TEAL, focus, state.ascii);
    if inner.is_empty() {
        return;
    }
    hits.push(row(area, 0), HitTarget::Navigate(Navigation::Directory));
    let rows = state.directory_rows();
    let height = draw_list(frame.buffer_mut(), inner, state, plan, &rows, hits);
    let rest = below(inner, height);
    if rest.height >= 6 && (plan.rail.is_some() || area.width == state.effective_body().width) {
        draw_context(frame, rest, state, plan, hits);
    }
}

fn below(area: Rect, height: u16) -> Rect {
    Rect {
        y: area.y.saturating_add(height),
        height: area.height.saturating_sub(height),
        ..area
    }
}

struct DividerPlan {
    domain_groups: bool,
    sections: bool,
    spacer: bool,
    top_pad: u16,
}

fn count_dividers(rows: &[Row], domain_groups: bool) -> usize {
    rows.iter()
        .enumerate()
        .filter(|&(i, &item)| {
            section_title(item, i.checked_sub(1).map(|n| rows[n]), domain_groups).is_some()
        })
        .count()
}

fn divider_plan(rows: &[Row], inner_height: u16, scroll: bool) -> DividerPlan {
    let count = rows.len();
    let h = usize::from(inner_height);
    let domain_dividers = count_dividers(rows, true);
    let domain_groups = !scroll && domain_dividers > 0 && h > count + domain_dividers;
    let active = if domain_groups {
        domain_dividers
    } else {
        count_dividers(rows, false)
    };
    let sections = !scroll && active > 0 && h > count + active;
    DividerPlan {
        domain_groups,
        sections,
        spacer: sections && h >= count + active * 2 + 2,
        top_pad: u16::from(sections && h >= count + active + 3),
    }
}

fn draw_list(
    buf: &mut Buffer,
    inner: Rect,
    state: &ViewState,
    plan: &LayoutPlan,
    rows: &[Row],
    hits: &mut HitMap,
) -> u16 {
    let count = rows.len();
    let cursor = state
        .ops
        .workspace
        .directory
        .cursor
        .min(count.saturating_sub(1));
    let scroll = count > usize::from(inner.height);
    let height = inner
        .height
        .saturating_sub(u16::from(scroll && inner.height > 1));
    let start = cursor
        .saturating_sub(usize::from(height / 2))
        .min(count.saturating_sub(usize::from(height)));
    let layout = divider_plan(rows, inner.height, scroll);
    let mut y = layout.top_pad;
    for (i, &item) in rows
        .iter()
        .enumerate()
        .skip(start)
        .take(usize::from(height))
    {
        let prev = i.checked_sub(1).map(|n| rows[n]);
        if layout.sections
            && let Some(title) = section_title(item, prev, layout.domain_groups)
        {
            y += u16::from(layout.spacer && y > 0);
            if y >= height {
                break;
            }
            divider(buf, row(inner, y), title, state.ascii);
            y += 1;
        }
        if y >= height {
            break;
        }
        let line = row(inner, y);
        hits.push(line, HitTarget::RailSlot(i));
        draw_entry(buf, line, state, plan, item, i == cursor);
        y += 1;
    }
    if scroll && inner.height > 1 {
        let text = format!(" {} / {}    scroll ", cursor + 1, count);
        write(buf, row(inner, height), &text, fg(MUTED).bg(BAR));
    }
    y
}

fn section_title(item: Row, prev: Option<Row>, domain_groups: bool) -> Option<&'static str> {
    match (item, prev) {
        (Row::Topic(t), Some(Row::Desks)) => Some(if domain_groups {
            t.domain_meta().short
        } else {
            "TOPICS"
        }),
        (Row::Topic(t), Some(Row::Topic(p)))
            if domain_groups && t.domain_meta().id != p.domain_meta().id =>
        {
            Some(t.domain_meta().short)
        }
        (Row::Group(..), Some(Row::TopicAll(_))) => Some("COLLECTIONS"),
        (Row::Group(..), Some(Row::Member(_) | Row::AlsoIn(..))) => Some("MORE IN TOPIC"),
        (Row::Member(_), Some(Row::Up)) => Some("INSTRUMENTS"),
        (Row::AlsoIn(..), Some(Row::AlsoIn(..))) => None,
        (Row::AlsoIn(..), _) => Some("ALSO IN"),
        _ => None,
    }
}

fn divider(buf: &mut Buffer, line: Rect, label: &str, ascii: bool) {
    let rule = if ascii { "-" } else { "─" };
    write(buf, line, &rule.repeat(line.width as usize), fg(EDGE));
    write(buf, line, &format!(" {label} "), bold(TEAL));
}

fn draw_entry(
    buf: &mut Buffer,
    line: Rect,
    state: &ViewState,
    plan: &LayoutPlan,
    item: Row,
    cursor: bool,
) {
    let focused = cursor && state.directory_focused();
    let active = current(state, item);
    let (text, badge) = row_content(state, plan, item);
    let marker = if cursor && (focused || active) {
        if state.ascii { ">" } else { "▸" }
    } else {
        " "
    };
    let style = if focused {
        theme::selected()
    } else if active {
        bold(MINT).bg(BAR)
    } else {
        fg(TEXT)
    };
    buf.set_style(line, style);
    let width = line.width.saturating_sub(badge.len() as u16 + 1);
    theme::ellipsize(
        buf,
        Rect { width, ..line },
        &format!("{marker}{text}"),
        style,
    );
    let count_style = if focused {
        style
    } else if badge == "OFF" {
        fg(AMBER)
    } else {
        fg(TEAL)
    };
    right(buf, line, &format!("{badge} "), count_style);
}

fn current(state: &ViewState, item: Row) -> bool {
    let wall = state.ops.workspace.wall;
    match item {
        Row::Home => wall == Wall::Desk && state.config.dashboards[state.dashboard].is_catalog(),
        Row::All => wall == Wall::All,
        Row::Favorites => wall == Wall::Favorites,
        Row::Desk(i) => i == state.dashboard,
        Row::Member(i) => state.selected == i,
        Row::Topic(t) => wall.topic() == Some(t),
        Row::Overview(t) => wall == Wall::Overview(t),
        Row::TopicAll(t) => wall == Wall::Topic(t),
        Row::Group(t, g) => wall == Wall::Collection(t, g),
        _ => false,
    }
}

fn counted(state: &ViewState, title: &str, kinds: &[Kind]) -> (String, String) {
    let n = kinds
        .iter()
        .filter(|&&k| !state.config.is_channel_disabled(k))
        .count();
    (
        title.into(),
        if n == 0 && !kinds.is_empty() {
            "OFF".into()
        } else {
            n.to_string()
        },
    )
}

fn row_content(state: &ViewState, plan: &LayoutPlan, item: Row) -> (String, String) {
    match item {
        Row::Up => (up_label(state), String::new()),
        Row::Library => ("Search library".into(), "/".into()),
        Row::Home => ("Home".into(), "H".into()),
        Row::Favorites => counted(state, "Favorites", &state.config.favorites),
        Row::All => counted(state, "All channels", PANELS),
        Row::Desks => (
            "Saved desks".into(),
            state.config.saved_desk_count().to_string(),
        ),
        Row::Desk(i) => (
            state.config.dashboards[i].name.clone(),
            if i < 12 {
                format!("F{}", i + 1)
            } else {
                String::new()
            },
        ),
        Row::Topic(t) => counted(state, t.label(), t.members()),
        Row::Overview(t) => (
            "Overview".into(),
            t.overview(|k| !state.config.is_channel_disabled(k))
                .len()
                .to_string(),
        ),
        Row::TopicAll(t) => counted(state, "All in topic", t.members()),
        Row::Group(_, g) => counted(state, g.label(), g.members()),
        Row::Member(i) => {
            let w = &state.widgets()[i];
            let mark = if state.config.favorites.contains(&w.kind) {
                "*"
            } else {
                ""
            };
            let title = if Span::raw(w.label()).width() > 16 && w.title.is_empty() {
                w.kind.short()
            } else {
                w.label()
            };
            let number = plan
                .slot_for_widget(i)
                .map_or(String::new(), |slot| format!("[{}]", slot + 1));
            (format!("{mark}{title}"), number)
        }
        Row::AlsoIn(t, g) => {
            let title = if state.ops.workspace.wall.topic() == Some(t) {
                g.label()
            } else {
                t.label()
            };
            (title.into(), ">".into())
        }
    }
}

fn up_label(state: &ViewState) -> String {
    let topic = if state.ops.workspace.directory.page == DirectoryPage::Members {
        state.ops.workspace.wall.topic()
    } else {
        None
    };
    format!("< {}", topic.map_or("Directory", Topic::label))
}

fn draw_context(
    frame: &mut Frame,
    area: Rect,
    state: &ViewState,
    plan: &LayoutPlan,
    hits: &mut HitMap,
) {
    let mut area = below(area, 1);
    if state.ops.workspace.directory.page == DirectoryPage::Root
        && area.height >= plan.pane_count as u16 + 8
        && plan.pane_count > 0
    {
        draw_on_wall(frame, area, state, plan, hits);
        area = below(area, plan.pane_count as u16 + 2);
    }
    divider(frame.buffer_mut(), row(area, 0), "IN FOCUS", state.ascii);
    draw_details(frame, inset(below(area, 1), 1, 0), state, plan);
}

fn draw_on_wall(
    frame: &mut Frame,
    area: Rect,
    state: &ViewState,
    plan: &LayoutPlan,
    hits: &mut HitMap,
) {
    divider(frame.buffer_mut(), row(area, 0), "ON THE WALL", state.ascii);
    for (i, pane) in plan.panes_slice().iter().flatten().enumerate() {
        let w = &state.widgets()[pane.index];
        let line = row(area, i as u16 + 1);
        let selected = pane.index == state.selected;
        let style = if selected { bold(MINT) } else { fg(MUTED) };
        let label = if w.title.is_empty() && w.label().len() + 5 > line.width as usize {
            w.kind.short()
        } else {
            w.label()
        };
        theme::ellipsize(
            frame.buffer_mut(),
            line,
            &format!(" [{}] {label}", i + 1),
            style,
        );
        let key = crossterm::event::KeyCode::Char(char::from(b'1' + i as u8));
        hits.push(line, HitTarget::Navigate(Navigation::Shortcut(key)));
    }
}

fn draw_details(frame: &mut Frame, inner: Rect, state: &ViewState, plan: &LayoutPlan) {
    let directory = state.ops.workspace.directory;
    let item = state.directory_rows().get(directory.cursor).copied();
    let details = if state.directory_focused()
        && let Some(item) = item
    {
        describe_row(state, item)
    } else if plan.pane_count == 0 {
        ("Library".into(), "Press / to find an instrument.".into())
    } else {
        describe(
            state.widget().kind,
            state.config.feed_profile.is_commercial(),
        )
    };
    theme::ellipsize(frame.buffer_mut(), row(inner, 0), &details.0, bold(TEXT));
    let text = Paragraph::new(details.1)
        .style(fg(MUTED))
        .wrap(Wrap { trim: true });
    frame.render_widget(text, below(inner, if inner.height >= 12 { 2 } else { 1 }));
}

fn describe_row(state: &ViewState, item: Row) -> (String, String) {
    match item {
        Row::Topic(t) => {
            let names = t
                .collections()
                .map(|g| g.label())
                .collect::<Vec<_>>()
                .join("\n");
            (t.label().into(), names)
        }
        Row::Overview(t) => {
            let kinds = t.overview(|k| !state.config.is_channel_disabled(k));
            (format!("{} / Overview", t.label()), list_titles(&kinds))
        }
        Row::TopicAll(t) => (format!("{} / All", t.label()), list_titles(t.members())),
        Row::Group(_, g) | Row::AlsoIn(_, g) => (g.label().into(), list_titles(g.members())),
        Row::Member(i) => describe(
            state.widgets()[i].kind,
            state.config.feed_profile.is_commercial(),
        ),
        Row::Home => {
            let home = state
                .config
                .catalog_index()
                .map_or(crate::config::HOME_KINDS, |i| {
                    &state.config.dashboards[i].home
                });
            ("Home".into(), list_titles(home))
        }
        Row::Favorites => {
            let stars = &state.config.favorites;
            let text = if stars.is_empty() {
                "Press * on a channel to add it here.".into()
            } else {
                list_titles(stars)
            };
            ("Favorites".into(), text)
        }
        _ => describe_link(state, item),
    }
}

fn list_titles(kinds: &[Kind]) -> String {
    kinds
        .iter()
        .map(|k| k.title())
        .collect::<Vec<_>>()
        .join("\n")
}

fn describe_link(state: &ViewState, item: Row) -> (String, String) {
    match item {
        Row::All => (
            "All channels".into(),
            "Browse every enabled channel in alphabetical order. Use PgUp and PgDn to turn pages."
                .into(),
        ),
        Row::Library => (
            "Channel library".into(),
            "Search by topic, collection, channel name or keyword. Try ship, AIS or flight.".into(),
        ),
        Row::Desk(i) => {
            let d = &state.config.dashboards[i];
            (
                d.name.clone(),
                d.widgets
                    .iter()
                    .map(|w| w.label())
                    .collect::<Vec<_>>()
                    .join("\n"),
            )
        }
        Row::Desks => saved_desks(),
        Row::Up if state.ops.workspace.directory.page == DirectoryPage::Desks => saved_desks(),
        _ => (
            up_label(state),
            "Go up one level. Esc returns to the current wall.".into(),
        ),
    }
}

fn saved_desks() -> (String, String) {
    ("Saved desks".into(), "Press R on a collection to save a personal copy. Change its layout and channels independently.".into())
}

fn describe(kind: Kind, commercial: bool) -> (String, String) {
    let info = kind.info();
    let route = kind
        .collections()
        .iter()
        .map(|g| g.label())
        .collect::<Vec<_>>()
        .join(" / ");
    let prov = kind.metadata().map_or_else(String::new, |m| {
        let p = m.provider_for(commercial);
        format!("\n{} ({})", p.name, p.license)
    });
    (
        kind.title().into(),
        format!(
            "{}\n\n{}\n{}{prov}",
            info.description,
            info.source.label(),
            route
        ),
    )
}
