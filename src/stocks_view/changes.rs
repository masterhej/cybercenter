use super::*;

/// A first quote can arrive before price history. Plot the reported
/// changes around zero until there are enough observations for a line.
pub(super) fn render(buf: &mut Buffer, r: Rect, quotes: &[Quote<'_>], active: usize) {
    let selected = &quotes[active];
    let head = row(r, 0);
    theme::fill(buf, head, BAR);
    let free = theme::trailing(buf, head, selected.change, fg(AMBER));
    theme::ellipsize(
        buf,
        free,
        &format!("{}  {}", selected.symbol, selected.price),
        bold(TEAL),
    );
    let count = quotes.len().min(usize::from(r.height - 1));
    let start = (active + 1).saturating_sub(count);
    let visible = &quotes[start..start + count];
    let max = visible.iter().map(|q| q.pct.abs()).fold(1.0_f64, f64::max);
    let mut bars = Vec::with_capacity(count);
    let margin = (r.width / 4).min(9);
    let area = Rect::new(r.x + margin, r.y + 1, r.width - 2 * margin, r.height - 1);
    for (i, q) in visible.iter().enumerate() {
        let location = ((2 * i + 1) * usize::from(area.height)) / (2 * count);
        let line = row(r, 1 + location as u16);
        let color = if i + start == active {
            AMBER
        } else {
            change_color(q.pct)
        };
        theme::ellipsize(
            buf,
            Rect {
                width: margin,
                ..line
            },
            q.symbol,
            bold(color),
        );
        right(
            buf,
            Rect {
                x: area.right(),
                width: margin,
                ..line
            },
            q.change,
            fg(color),
        );
        bars.push((q.pct / max) as f32);
    }
    let key = performance_key(&bars, active - start);
    holo::grid::present(buf, area, key, |f| {
        fb::draw_signed_bars_gpu(f, &bars, active - start)
    });
}
