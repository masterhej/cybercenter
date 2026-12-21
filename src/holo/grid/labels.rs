//! Annotations sit above both native images and terminal-cell projections.
//! Treat the projected position as an anchor, never as a license to run
//! across a neighboring graph or over a label that was already placed.
use super::is_graphic_cell;
use crate::theme;
use ratatui::{buffer::Buffer, layout::Rect, style::Style, text::Span};

pub(super) fn available(buf: &Buffer, area: Rect, slot: Rect) -> bool {
    let left = slot.x.saturating_sub(1).max(area.x).max(buf.area.x);
    let right = slot
        .right()
        .saturating_add(1)
        .min(area.right())
        .min(buf.area.right());
    slot.intersection(buf.area) == slot
        && (left..right).all(|x| {
            let cell = &buf[(x, slot.y)];
            cell.symbol().trim().is_empty() || is_graphic_cell(cell)
        })
}

pub(crate) fn label(buf: &mut Buffer, area: Rect, x: f32, y: f32, text: &str, style: Style) {
    band(buf, area, [x, y, f32::from(area.width)], &[text], style);
}

/// Choose the first complete label that fits in a chart band. Positions
/// are relative to the image in terminal cells, including the right limit.
pub(crate) fn band(
    buf: &mut Buffer,
    area: Rect,
    [x, y, limit]: [f32; 3],
    alternatives: &[&str],
    style: Style,
) {
    let x = x.round() as u16;
    let y = y.round() as u16;
    let right = (limit.round() as u16).min(area.width);
    if x >= right || y >= area.height {
        return;
    }
    for &text in alternatives {
        let w = Span::raw(text).width();
        if w == 0 || w > usize::from(right - x) {
            continue;
        }
        let slot = Rect::new(area.x + x, area.y + y, w as u16, 1);
        if available(buf, area, slot) {
            theme::write(buf, slot, text, style);
            return;
        }
    }
}

pub(crate) fn format_utc(ts: u64, fmt: &str) -> String {
    i64::try_from(ts)
        .ok()
        .and_then(|t| sgp4::chrono::DateTime::from_timestamp(t, 0))
        .map_or_else(|| "--".into(), |t| t.format(fmt).to_string())
}

/// Keep the time range visible at both ends. Use the remaining room for
/// intermediate ticks with at least one clear column between timestamps.
pub(crate) fn time_axis(
    buf: &mut Buffer,
    area: Rect,
    times: &[u64],
    [left, right, row]: [f32; 3],
    max_ticks: usize,
    format: &str,
) {
    let (Some(&start), Some(&end)) = (times.first(), times.last()) else {
        return;
    };
    let col = |u: f32| (u * f32::from(area.width)).round() as usize;
    let x = col(left);
    let last = if row.round() as u16 == area.height.saturating_sub(1) && area.width >= 36 {
        // Reserve the final corner of the chamber frame.
        usize::from(area.width - 3)
    } else {
        usize::from(area.width)
    };
    let width = col(right).min(last).saturating_sub(x);
    let len = format_utc(start, format).len();
    let count = max_ticks.min((width + 1) / (len + 1));
    if count == 0 {
        return;
    }
    for i in 0..count {
        let f = i as f64 / count.saturating_sub(1).max(1) as f64;
        let ts = start + (end.saturating_sub(start) as f64 * f).round() as u64;
        let dx = ((width - len) as f64 * f).round() as usize;
        label(
            buf,
            area,
            (x + dx) as f32,
            row,
            &format_utc(ts, format),
            theme::fg(theme::MUTED),
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn label_avoids_adjacent_ink_and_respects_the_chart_boundary() {
        let r = Rect::new(4, 1, 24, 7);
        let mut buf = Buffer::empty(r);
        let style = theme::bold(theme::TEAL);
        label(&mut buf, r, 12., 2., "UTC", style);
        band(
            &mut buf,
            r,
            [1., 2., 12.],
            &["LONG HEADING", "OVERLAPPING", "TIME"],
            style,
        );
        label(&mut buf, r, 21., 2., "TOO LONG", style);
        let text: String = theme::row(r, 2)
            .positions()
            .map(|p| buf[p].symbol())
            .collect();
        assert_eq!(text.trim(), "TIME       UTC");
    }

    #[test]
    fn time_axis_fits_distinct_whole_timestamps_at_each_width() {
        for w in 13..97 {
            let r = Rect::new(4, 2, w, 5);
            let mut buf = Buffer::empty(r);
            time_axis(&mut buf, r, &[0, 14_400], [0., 1., 4.], 5, "%H:%MZ");
            let text: String = theme::row(r, 4)
                .positions()
                .map(|p| buf[p].symbol())
                .collect();
            let parts: Vec<_> = text.split_whitespace().collect();
            assert!(parts.iter().all(|s| s.len() == 6), "{w}: {text}");
            assert_eq!(parts.last(), Some(&"04:00Z"));
        }
    }
}
