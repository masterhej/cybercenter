//! Shared phosphor palette and cell-width-aware terminal chrome.
use crate::palette::{Palette, ThemeId};
use ratatui::{
    Frame,
    buffer::Buffer,
    layout::Rect,
    style::{Color, Modifier, Style},
    text::{Line, Span},
    widgets::{Block, Clear},
};
use std::cell::Cell;

thread_local! {
    static ACTIVE_PALETTE: Cell<Palette> = const { Cell::new(ThemeId::PhosphorMint.palette()) };
}

pub fn pal() -> Palette {
    ACTIVE_PALETTE.with(Cell::get)
}

pub fn with_palette<R>(palette: Palette, f: impl FnOnce() -> R) -> R {
    let previous = ACTIVE_PALETTE.with(|cell| cell.replace(palette));
    struct Guard(Palette);
    impl Drop for Guard {
        fn drop(&mut self) {
            ACTIVE_PALETTE.with(|cell| cell.set(self.0));
        }
    }
    let _guard = Guard(previous);
    f()
}

pub const BASE: Color = Color::Rgb(7, 15, 17);
pub const PANEL: Color = Color::Rgb(11, 23, 25);
pub const BAR: Color = Color::Rgb(18, 37, 37);
pub const GRID: Color = Color::Rgb(33, 60, 56);
pub const EDGE: Color = Color::Rgb(54, 86, 77);
pub const MUTED: Color = Color::Rgb(132, 165, 153);
pub const TEXT: Color = Color::Rgb(221, 236, 222);
pub const MINT: Color = Color::Rgb(164, 248, 177);
pub const TEAL: Color = Color::Rgb(87, 210, 181);
pub const AMBER: Color = Color::Rgb(253, 193, 113);
pub const CORAL: Color = Color::Rgb(247, 146, 130);

pub fn ink(color: Color) -> Color {
    pal().ink(color)
}

pub fn fg(color: Color) -> Style {
    Style::default().fg(color)
}

pub fn bold(color: Color) -> Style {
    fg(color).add_modifier(Modifier::BOLD)
}

pub fn selected() -> Style {
    bold(BASE).bg(MINT)
}

pub fn fill(buf: &mut Buffer, area: Rect, bg: Color) {
    let clipped = area.intersection(buf.area);
    if clipped.is_empty() {
        return;
    }
    let buf_w = usize::from(buf.area.width);
    let x0 = usize::from(clipped.x - buf.area.x);
    let x1 = x0 + usize::from(clipped.width);
    let y0 = usize::from(clipped.y - buf.area.y);
    let y1 = y0 + usize::from(clipped.height);
    for y in y0..y1 {
        let row = y * buf_w;
        for cell in &mut buf.content[row + x0..row + x1] {
            cell.fg = TEXT;
            cell.bg = bg;
        }
    }
}

pub fn write(buf: &mut Buffer, area: Rect, text: &str, style: Style) {
    if area.is_empty() || text.is_empty() {
        return;
    }
    let bounds = buf.area;
    if area.x >= bounds.x
        && area.x < bounds.right()
        && area.y >= bounds.y
        && area.y < bounds.bottom()
        && text.bytes().all(|b| (b' '..=b'~').contains(&b))
    {
        // Printable ASCII has one byte, one grapheme and one cell per
        // character. Grapheme-aware rendering is still used for all other
        // text, including controls and ASCII bases with combining marks.
        let count = text
            .len()
            .min(usize::from(area.width.min(bounds.right() - area.x)));
        let start = usize::from(area.y - bounds.y) * usize::from(bounds.width)
            + usize::from(area.x - bounds.x);
        for (cell, &byte) in buf.content[start..start + count]
            .iter_mut()
            .zip(text.as_bytes())
        {
            cell.set_char(char::from(byte)).set_style(style);
        }
    } else {
        buf.set_stringn(area.x, area.y, text, usize::from(area.width), style);
    }
}

pub fn ellipsize(buf: &mut Buffer, area: Rect, text: &str, style: Style) {
    if area.is_empty() || Span::raw(text).width() <= usize::from(area.width) {
        write(buf, area, text, style);
        return;
    }
    write(
        buf,
        Rect {
            width: area.width - 1,
            ..area
        },
        text,
        style,
    );
    buf[(area.right() - 1, area.y)]
        .set_char('…')
        .set_style(style);
}

/// Show only complete fields in a compact HUD. Preserve a standalone
/// identifier or measurement as one unit. Indicate truncation when even
/// that first field will not fit.
pub(crate) fn fields(buf: &mut Buffer, area: Rect, text: &str, style: Style) {
    ellipsize(buf, area, complete_fields(text, area.width), style);
}

pub(crate) fn complete_fields(text: &str, columns: u16) -> &str {
    let mut visible = text.trim_end();
    let width = usize::from(columns);
    while Span::raw(visible).width() > width {
        if let Some(cut) = [" | ", " / ", " · "]
            .into_iter()
            .filter_map(|sep| visible.rfind(sep))
            .max()
        {
            visible = visible[..cut].trim_end();
        } else {
            break;
        }
    }
    visible
}

/// Both pointer hits and painting use this window of complete tabs. The
/// selected mode stays on screen as the window advances.
pub(crate) fn tab_positions<const N: usize>(
    line: Rect,
    labels: [&str; N],
    active: usize,
) -> [(Rect, u8); N] {
    let mut tabs = [(Rect::default(), 0); N];
    if line.is_empty() || active >= N {
        return tabs;
    }
    let widths = labels.map(|s| Span::raw(s).width() as u16 + 2);
    let mut start = active;
    let mut used = widths[active] + 1;
    while start > 0 && used + widths[start - 1] < line.width {
        start -= 1;
        used += widths[start] + 1;
    }
    let mut x = line.x + 1;
    for i in start..N {
        if widths[i] > line.right().saturating_sub(x) {
            break;
        }
        tabs[i] = (Rect::new(x, line.y, widths[i], 1), i as u8);
        x = x.saturating_add(widths[i] + 1);
    }
    tabs
}

pub(crate) fn paint_tabs<const N: usize>(
    buf: &mut Buffer,
    line: Rect,
    labels: [&str; N],
    active: usize,
) -> u16 {
    fill(buf, line, BAR);
    let mut end = line.x;
    for (area, id) in tab_positions(line, labels, active) {
        if area.is_empty() {
            continue;
        }
        let i = usize::from(id);
        let style = if i == active {
            selected()
        } else {
            fg(MUTED).bg(BAR)
        };
        write(buf, area, &format!(" {} ", labels[i]), style);
        end = area.right().saturating_add(1);
    }
    end
}

/// Put the mode indicator on the right and return the space that remains
/// for the reading. The two writers must never draw into each other.
pub(crate) fn trailing(buf: &mut Buffer, area: Rect, text: &str, style: Style) -> Rect {
    let w = Span::raw(text).width();
    if w >= usize::from(area.width) {
        return area;
    }
    right(buf, area, text, style);
    Rect {
        width: area.width.saturating_sub(w as u16 + 1),
        ..area
    }
}

pub fn right(buf: &mut Buffer, area: Rect, text: &str, style: Style) {
    let width = Span::raw(text).width();
    if width <= usize::from(area.width) {
        let width = width as u16;
        write(
            buf,
            Rect::new(area.right() - width, area.y, width, area.height),
            text,
            style,
        );
    }
}

/// Keep related records in reading order and give the remainder columns
/// to the first lanes. The separator lives outside both content rectangles.
pub(crate) fn columns(
    buf: &mut Buffer,
    r: Rect,
    count: u16,
    ascii: bool,
    mut paint: impl FnMut(&mut Buffer, Rect, u16),
) {
    let count = count.clamp(1, (r.width.saturating_add(3) / 4).max(1));
    let total = r.width.saturating_sub((count - 1) * 3);
    let mut x = r.x;
    for i in 0..count {
        let width = total / count + u16::from(i < total % count);
        let column = Rect::new(x, r.y, width, r.height);
        if i > 0 {
            let ch = if ascii { '|' } else { '│' };
            for y in r.y..r.bottom() {
                buf[(x - 2, y)].set_char(ch).set_fg(EDGE);
            }
        }
        paint(buf, column, i);
        x = column.right().saturating_add(3);
    }
}

/// Keep the Manual and the contextual Help overlay aligned. Leave room
/// for the widest key name, with shorter labels in a compact column.
pub(crate) fn key_table(
    buf: &mut Buffer,
    r: Rect,
    title: &str,
    keys: &[(&str, impl AsRef<str>)],
    active: bool,
) {
    let heading = row(r, 0);
    fill(buf, heading, BAR);
    ellipsize(buf, heading, title, bold(if active { MINT } else { TEAL }));
    let rows = usize::from(r.height.saturating_sub(1));
    let keys = &keys[..keys.len().min(rows)];
    let longest = keys
        .iter()
        .map(|(key, _)| Span::raw(*key).width())
        .max()
        .unwrap_or(0);
    let split = (longest as u16 + 1).max((r.width / 3).clamp(8, 14));
    for (i, (key, action)) in keys.iter().enumerate() {
        let y = 1 + i * (rows - 1) / (keys.len() - 1).max(1);
        let line = row(r, y as u16);
        ellipsize(buf, line, key, bold(MINT));
        if line.width > split {
            let desc = Rect::new(line.x + split, line.y, line.width - split, 1);
            ellipsize(buf, desc, action.as_ref(), fg(TEXT));
        }
    }
}

pub(crate) fn source_legend(buf: &mut Buffer, area: Rect) {
    const STATUS: [(&str, &str, &str); 7] = [
        (
            "LIVE",
            "Current feed",
            "Latest measurement from the configured source",
        ),
        (
            "ARCHIVE",
            "Recorded observations",
            "Recorded observations available for playback",
        ),
        (
            "DEMO",
            "Offline example",
            "Offline example for exploring the channel",
        ),
        (
            "SIM",
            "Simulated reading",
            "Simulated measurement from the instrument",
        ),
        (
            "WAIT",
            "No reading yet",
            "Waiting for the first reading from this source",
        ),
        (
            "CACHED",
            "Last available reading",
            "Showing the last reading while updates are unavailable",
        ),
        (
            "ERROR",
            "Source unavailable",
            "Source unavailable. Press X for details",
        ),
    ];
    let rows =
        STATUS.map(|(label, short, long)| (label, if area.width >= 70 { long } else { short }));
    key_table(buf, area, "SOURCE STATUS", &rows, false);
    right(buf, row(area, 0), "X  INSPECT ", bold(MINT));
}

pub fn row(area: Rect, y: u16) -> Rect {
    Rect::new(
        area.x,
        area.y.saturating_add(y),
        area.width,
        u16::from(y < area.height),
    )
}

pub fn inset(area: Rect, x: u16, y: u16) -> Rect {
    area.inner(ratatui::layout::Margin::new(x, y))
}

pub fn plate(frame: &mut Frame, area: Rect, title: &str, tag: &str, accent: Color) -> Rect {
    let title_width = Span::raw(title).width();
    let block = Block::bordered()
        .style(fg(TEXT).bg(PANEL))
        .border_style(fg(EDGE))
        .title_top(Line::styled(format!(" {title} "), bold(accent)));
    let block = if title_width + tag.len() + 8 < area.width as usize && !tag.is_empty() {
        block.title_top(Line::styled(format!(" {tag} "), fg(MUTED)).right_aligned())
    } else {
        block
    };
    let inner = block.inner(area);
    frame.render_widget(block, area);
    inner
}

pub fn dialog_rect(area: Rect, size: (u16, u16)) -> Rect {
    let width = size.0.min(area.width);
    let height = size.1.min(area.height);
    Rect::new(
        area.x + (area.width - width) / 2,
        area.y + (area.height - height) / 2,
        width,
        height,
    )
}

pub fn dialog(frame: &mut Frame, area: Rect, size: (u16, u16), title: &str, tag: &str) -> Rect {
    let rect = dialog_rect(area, size);
    frame.render_widget(Clear, rect);
    plate(frame, rect, title, tag, MINT)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_tab_can_be_clicked_if_and_only_if_its_whole_label_is_visible() {
        let names = [
            "Mercator",
            "Equirect",
            "Ortho 3D",
            "Azimuthal",
            "Mollweide",
            "Sinusoidal",
        ];
        for w in 24..85 {
            let r = Rect::new(7, 4, w, 1);
            for selected in 0..names.len() {
                let mut buf = Buffer::empty(r);
                paint_tabs(&mut buf, r, names, selected);
                let tabs = tab_positions(r, names, selected);
                assert!(!tabs[selected].0.is_empty());
                for ((hit, _), name) in tabs.into_iter().zip(names) {
                    if !hit.is_empty() {
                        let label = hit.positions().map(|p| buf[p].symbol()).collect::<String>();
                        assert_eq!(label.trim(), name);
                    }
                }
            }
        }
    }

    #[test]
    fn compact_readouts_fit_whole_fields_beside_the_mode() {
        let area = Rect::new(4, 3, 24, 1);
        for sep in [" / ", " | ", " · "] {
            let mut buf = Buffer::empty(area);
            let reading = trailing(&mut buf, area, "ORBIT", bold(TEXT));
            fields(
                &mut buf,
                reading,
                &["RX 8", "TX 21", "SNR 12 dB"].join(sep),
                fg(TEXT),
            );
            let text = buf.content.iter().map(|c| c.symbol()).collect::<String>();
            assert_eq!(text, format!("RX 8{sep}TX 21       ORBIT"));
        }
    }

    #[test]
    fn ascii_label_path_matches_ratatui_cells_and_unicode_fallback() {
        let bounds = Rect::new(11, 17, 47, 4);
        let seed = {
            let mut buf = Buffer::empty(bounds);
            buf.set_style(bounds, fg(AMBER).bg(BAR).add_modifier(Modifier::DIM));
            buf.set_stringn(11, 18, "漢字 X", 47, bold(MINT));
            buf
        };
        let style = bold(TEXT).remove_modifier(Modifier::DIM);
        let inputs = [
            "",
            " STATUS | READY 122.52 % ",
            " ~!@#$%^&*()_+ ",
            "a\r\nb\t c",
            "A\u{0301} B",
            "世界... net",
            "A👩🏽‍💻 / C",
        ];
        for text in inputs {
            for x in [11, 12, 26, 57, 58] {
                for width in [0, 1, 5, 17, 47, 80] {
                    let area = Rect::new(x, 18, width, 1);
                    let mut old = seed.clone();
                    if !area.is_empty() {
                        old.set_stringn(area.x, area.y, text, usize::from(area.width), style);
                    }
                    let mut new = seed.clone();
                    write(&mut new, area, text, style);
                    assert_eq!(old, new, "text {text:?}, x={x}, width={width}");
                }
            }
        }
    }

    #[test]
    fn right_aligned_overflowing_labels_do_not_wrap_the_measured_width() {
        let area = Rect::new(2, 3, 60, 1);
        let mut buf = Buffer::empty(area);
        let before = buf.clone();
        let text = "X".repeat(usize::from(u16::MAX) + 2);
        right(&mut buf, area, &text, bold(TEXT));
        assert_eq!(buf, before);
    }

    #[test]
    #[ignore = "timing probe: run explicitly on a quiet machine"]
    fn compare_ascii_label_writers() {
        use std::{hint::black_box, time::Instant};
        const ITER: usize = 30_000;
        let bounds = Rect::new(3, 7, 100, 24);
        let area = Rect::new(7, 8, 72, 1);
        let labels = [
            " QUAKE FEEDS UNAVAILABLE ",
            " WEB STATUS IN MINT / CACHE AGE 12 MIN ",
            "09-18 DATACENTER QUEUE OPERATIONAL - Awaiting next check",
        ];
        let style = bold(MINT);
        let measure = |candidate| {
            let mut buf = Buffer::empty(bounds);
            let start = Instant::now();
            for i in 0..ITER {
                let text = black_box(labels[i % labels.len()]);
                if candidate {
                    write(black_box(&mut buf), area, text, style);
                } else {
                    black_box(&mut buf).set_stringn(
                        area.x,
                        area.y,
                        text,
                        usize::from(area.width),
                        style,
                    );
                }
            }
            black_box(buf);
            start.elapsed().as_secs_f64() * 1e9 / ITER as f64
        };
        for i in 0..4 {
            let (base, fast) = if i % 2 == 0 {
                let base = measure(false);
                (base, measure(true))
            } else {
                let fast = measure(true);
                (measure(false), fast)
            };
            eprintln!("Ratatui {base:.1} ns/label; printable ASCII {fast:.1} ns/label");
        }
    }
}
