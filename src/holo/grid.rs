//! Responsive instrument plots. A small wall pane keeps the original
//! projection and a short reading. Larger instruments also have space
//! for annotations, legends and the source band.
mod cells;
mod labels;
pub(crate) use labels::{band, format_utc, label, time_axis};
pub(crate) mod standby;
use super::{
    fb::{MAX_FB_H, MAX_FB_W, PixelFb},
    kitty, register_rect,
};
use crate::{catalog::Kind, scenes::SceneState};
use ratatui::{buffer::Buffer, layout::Rect};
use std::cell::RefCell;

#[derive(Clone, Copy)]
pub(crate) struct Plot {
    pub area: Rect,
    pub summary: Option<Rect>,
}

impl Plot {
    /// Use the very same bounds for drawing and pointer projection.
    pub fn layout(
        kind: Kind,
        r: Rect,
        st: &SceneState,
        (above, below): (u16, u16),
    ) -> Option<Self> {
        if !graphical(st) {
            return None;
        }
        let (wide, tall) = kind.info().size.graphics?;
        if r.width >= wide && r.height >= tall {
            let height = r.height.checked_sub(above + below)?;
            return Some(Self {
                area: Rect::new(r.x, r.y + above, r.width, height),
                summary: None,
            });
        }
        Self::tile(r, st)
    }

    pub fn instrument(r: Rect, st: &SceneState, full: Option<Rect>) -> Option<Self> {
        if !graphical(st) {
            return None;
        }
        if let Some(area) = full {
            return Some(Self {
                area,
                summary: None,
            });
        }
        Self::tile(r, st)
    }

    pub fn tile(r: Rect, st: &SceneState) -> Option<Self> {
        if !st.tiled || r.width < 16 || r.height < 4 {
            return None;
        }
        let lines = match r.height {
            4 => 1,
            5..=6 => 2,
            _ => 3,
        };
        Some(Self {
            area: Rect::new(r.x, r.y + lines, r.width, r.height - lines),
            summary: Some(Rect { height: lines, ..r }),
        })
    }
}

/// Legacy instruments still own their large annotated layouts. Use a
/// smaller plot only where those layouts would otherwise give up the image.
pub(crate) fn compact(r: Rect, st: &SceneState, full: Option<Rect>) -> Option<(Rect, Rect)> {
    if full.is_some() {
        return None;
    }
    let plot = Plot::tile(r, st)?;
    Some((plot.summary?, plot.area))
}

pub(crate) fn bounds(r: Rect, st: &SceneState, full: Option<Rect>) -> Option<Rect> {
    Plot::instrument(r, st, full).map(|p| p.area)
}

pub(crate) fn readings(buf: &mut Buffer, area: Rect, lines: [&str; 3]) {
    use crate::theme::{self, bold, fg, fields, row};
    let pal = theme::pal();
    let styles = [bold(pal.secondary), bold(pal.primary), fg(pal.warn)];
    use ratatui::widgets::{Clear, Widget};
    Clear.render(area, buf);
    theme::fill(buf, area, pal.panel);
    theme::fill(buf, row(area, 0), pal.bar);
    for (y, (line, style)) in lines
        .into_iter()
        .zip(styles)
        .take(area.height as usize)
        .enumerate()
    {
        fields(buf, row(area, y as u16), line.trim(), style);
    }
}

/// A label belongs to a specific band in the artwork. Omit it if the
/// complete text won't fit there, including at extreme aspect ratios.
pub(crate) fn tag(
    buf: &mut Buffer,
    area: Rect,
    [left, y, right]: [f32; 3],
    text: &str,
    color: ratatui::style::Color,
) {
    use crate::theme;
    if area.height < 4 {
        return;
    }
    let col = |t: f32| (t * f32::from(area.width)).round() as u16;
    let x0 = col(left);
    let x1 = col(right).min(area.width);
    let width = ratatui::text::Span::raw(text).width();
    if width == 0 || width > usize::from(x1.saturating_sub(x0)) {
        return;
    }
    let x = area.x + x0 + (x1 - x0 - width as u16) / 2;
    let y = area.y + ((f32::from(area.height) * y) as u16).min(area.height - 1);
    let slot = Rect::new(x, y, width as u16, 1);
    if !labels::available(buf, area, slot) {
        return;
    }
    theme::write(
        buf,
        slot,
        text,
        theme::bold(color).bg(theme::pal().night_bg),
    );
}

/// Fit complete name/value pairs within an instrument's reserved side
/// column, in priority order. All coordinates share its own projection.
pub(crate) fn legend(buf: &mut Buffer, area: Rect, [l, t, r, b]: [f32; 4], pairs: &[(&str, &str)]) {
    let pal = crate::theme::pal();
    let h = f32::from(area.height);
    let y0 = (t * h).round() as u16;
    let mut y1 = (b * h).round() as u16;
    // The bottom of a framed instrument can cut through the value
    // when the rail ends in a fractional cell. Use a spare row as padding.
    if y1 == area.height && y1.saturating_sub(y0) > 2 {
        y1 -= 1;
    }
    let col = |t: f32| (t * f32::from(area.width)).round() as usize;
    let width = col(r).saturating_sub(col(l));
    let fits = |s: &str| ratatui::text::Span::raw(s).width() <= width;
    let visible = pairs
        .iter()
        .filter(|(k, v)| fits(k) && fits(v))
        .take(usize::from(y1.saturating_sub(y0) / 2));
    let slots = visible.clone().count();
    for (i, &(label, value)) in visible.enumerate() {
        let ctr = y0 as f32 + (y1 - y0) as f32 * (i as f32 + 0.5) / slots as f32;
        let row = ctr.round();
        tag(buf, area, [l, (row - 0.5) / h, r], label, pal.muted);
        tag(buf, area, [l, (row + 0.5) / h, r], value, pal.primary);
    }
}

/// Normalized measurements aligned one-for-one with the corresponding
/// text rows. None leaves an empty track, distinct from a measured zero.
pub(crate) fn meters(
    buf: &mut Buffer,
    area: Rect,
    sample: impl Fn(usize) -> (Option<f32>, ratatui::style::Color),
) {
    use super::{Signature, color_rgb};
    let pal = crate::theme::pal();
    let mut sig = Signature::new();
    sig.push(0x4d45_5445_5253);
    sig.push(super::palette_hash(pal).into());
    for i in 0..usize::from(area.height) {
        let (value, tone) = sample(i);
        let [r, g, b] = color_rgb(tone);
        sig.push(u64::from(u32::from_be_bytes([1, r, g, b])));
        sig.push(u64::from(value.map_or(u32::MAX, f32::to_bits)));
    }
    present(buf, area, sig.finish(), |f| {
        f.fill_bg(color_rgb(pal.panel));
        let edge = color_rgb(pal.edge);
        for x in 1..4 {
            f.vline_1px(f.w * x / 4, edge, 0.44, 3);
        }
        let n = usize::from(area.height);
        let step = (f.w / 17).max(4);
        for i in 0..n {
            let top = f.h * i / n;
            let end = f.h * (i + 1) / n;
            let pad = (end - top) / 4;
            let h = (end - top - pad * 2).max(1);
            let y = top + pad;
            f.fill_rect_over(0, y, f.w, h, edge, 0.17);
            let (value, tone) = sample(i);
            let Some(level) = value else { continue };
            let lit = ((f.w - 1) as f32 * level.clamp(0., 1.)).round() as usize;
            let color = color_rgb(tone);
            for x in (0..lit).step_by(step) {
                let opacity = 0.52 + 0.38 * x as f32 / f.w as f32;
                f.fill_rect_over(x, y, (step - 1).min(lit - x), h, color, opacity);
            }
            f.fill_rect_over(lit, y, 1, h, color, 1.);
            f.dot_glow(lit as f32, (y + h / 2) as f32, color, 0.8, 3.2, 0.88, true);
        }
    });
}

/// The shared presenter can also resolve a full-size surface to Unicode.
/// Only dedicated text views in ASCII or monochrome opt out.
pub(crate) fn graphical(st: &SceneState) -> bool {
    st.tiled || (!st.ascii && !st.reduced_color)
}

/// Instruments with a dedicated character renderer only need the pixel
/// surface in a compact pane or when native graphics are enabled.
pub(crate) fn native_or_tile(st: &SceneState) -> bool {
    st.tiled || (kitty::is_active() && graphical(st))
}

pub(crate) fn fits(r: Rect, st: &SceneState) -> bool {
    if st.tiled {
        r.width >= 16 && r.height >= 4
    } else {
        r.width >= 24 && r.height >= 8
    }
}

/// Two rows of telemetry remain visible. Full-width plots may also keep
/// a shortcut legend. A row just below the pane is empty (theme::row).
pub(crate) fn chart_height(r: Rect, st: &SceneState) -> u16 {
    let legend = !st.tiled || (r.height >= 16 && r.width >= 78);
    r.height.saturating_sub(2 + u16::from(legend))
}

pub(crate) fn cell_size(area: Rect) -> (f32, f32) {
    let (pw, ph) = pixels(area);
    (
        pw as f32 / f32::from(area.width.max(1)),
        ph as f32 / f32::from(area.height.max(1)),
    )
}

/// Keep the reading above the plot, with at least two rows for the
/// instrument even when the terminal is only four lines high.
pub(crate) fn below(r: Rect, st: &SceneState, lines: u16) -> Option<Rect> {
    if !st.tiled || !fits(r, st) {
        return None;
    }
    let skip = lines.min(r.height - 2);
    Some(Rect::new(r.x, r.y + skip, r.width, r.height - skip))
}

pub(crate) fn panel(
    buf: &mut Buffer,
    area: Rect,
    st: &SceneState,
    key: u64,
    draw: impl FnOnce(&mut PixelFb),
) -> bool {
    if !native_or_tile(st) || area.width < 4 || area.height < if st.tiled { 2 } else { 3 } {
        return false;
    }
    present(buf, area, key, draw);
    true
}

/// Clear on a cache miss, even when the slot geometry is unchanged. Several
/// scenes draw only the foreground. A reused surface must never show the
/// previous instrument through the gaps between traces or rings.
pub(crate) fn present(buf: &mut Buffer, area: Rect, key: u64, draw: impl FnOnce(&mut PixelFb)) {
    let mut draw = Some(draw);
    present_inner(buf, area, key, &mut |fb| {
        draw.take().expect("one plot per surface")(fb)
    });
}

fn present_inner(buf: &mut Buffer, area: Rect, key: u64, mut draw: &mut dyn FnMut(&mut PixelFb)) {
    if area.is_empty() {
        return;
    }
    if kitty::render_panel(area, key, &mut draw) {
        // Kitty places images below glyphs. Match Frame::show, which
        // replaces the cells in the plot, before adding annotations.
        for pos in area.intersection(buf.area).positions() {
            if buf[pos].symbol() != " " {
                buf[pos].reset();
                buf[pos].bg = crate::theme::PANEL;
            }
        }
    } else {
        thread_local! {
            static FRAMES: RefCell<cells::Frames> = RefCell::default();
        }
        FRAMES.with_borrow_mut(|frames| frames.present(buf, area, kitty::cell_key(key), draw));
    }
    register_rect(area);
}

/// Anti-alias fine geometry and pixel-sized lights together. The scratch
/// pass has exactly the same aspect as the destination. Only used for
/// small instruments designed with pixel-space line weights.
pub(crate) fn fine_lines(target: &mut PixelFb, draw: impl FnOnce(&mut PixelFb)) {
    thread_local! {
        static WORK: RefCell<PixelFb> = RefCell::default();
    }
    let scale = 144usize
        .div_ceil(target.h.max(1))
        .max(228usize.div_ceil(target.w.max(1)))
        .min(4)
        .min(MAX_FB_H as usize / target.h.max(1))
        .min(MAX_FB_W as usize / target.w.max(1));
    if scale <= 1 {
        return draw(target);
    }
    WORK.with_borrow_mut(|fb| {
        fb.resize_no_clear(target.w * scale, target.h * scale);
        draw(fb);
        reduce(fb, target, scale, 4);
    });
}

// Preserve a fraction of the brightest sample for thin, isolated traces.
// Give peaks more weight on the much coarser terminal cell lattice.
// Use an actual sample for the highlight so crossing strokes retain hue.
fn reduce(source: &PixelFb, target: &mut PixelFb, scale: usize, weight: u32) {
    let src = source.rgba.as_chunks::<4>().0;
    let n = (scale * scale) as u32;
    for (i, out) in target.rgba.as_chunks_mut::<4>().0.iter_mut().enumerate() {
        let base = (i / target.w * source.w + i % target.w) * scale;
        let mut sum = [0u32; 3];
        let mut peak = [0u32; 3];
        let mut luminance = 0;
        for y in 0..scale {
            let start = base + y * source.w;
            for &[r, g, b, _] in &src[start..start + scale] {
                let [r, g, b] = [r, g, b].map(u32::from);
                sum[0] += r;
                sum[1] += g;
                sum[2] += b;
                let brightness = r + 2 * g + b;
                if brightness > luminance {
                    peak = [r, g, b];
                    luminance = brightness;
                }
            }
        }
        for j in 0..3 {
            out[j] = ((sum[j] * (weight - 1) + (peak[j] + weight / 2) * n) / (weight * n)) as u8;
        }
        out[3] = 255;
    }
}

/// The cell renderer mixes block elements and Braille strokes in a single plot.
pub(crate) fn is_graphic_cell(cell: &ratatui::buffer::Cell) -> bool {
    cell.symbol()
        .starts_with(|c: char| matches!(c, '\u{2801}'..='\u{28ff}' | '\u{2580}'..='\u{259f}'))
}

/// Native and cell backends have different pixel aspect ratios. Use
/// the same dimensions as the active presenter for fitted camera hit tests.
pub(crate) fn pixels(area: Rect) -> (usize, usize) {
    let caps = kitty::runtime_caps();
    if caps.enabled() && kitty::is_active() {
        super::fb::fit_fb_size(area.width, area.height, caps.cell_w, caps.cell_h)
    } else {
        cells::pixels(area)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn narrow_legend_centers_whole_pairs_clear_of_the_lower_frame() {
        let a = Rect::new(3, 5, 40, 10);
        let mut buf = Buffer::empty(a);
        legend(
            &mut buf,
            a,
            [0.7, 0.65, 0.98, 0.97],
            &[("LONG SERIES NAME", "1"), ("RMS", "17.427 Pa")],
        );
        let line = |y| {
            crate::theme::row(a, y)
                .positions()
                .map(|p| buf[p].symbol())
                .collect::<String>()
        };
        assert_eq!(line(7).trim(), "RMS");
        assert_eq!(line(8).trim(), "17.427 Pa");
        assert!(line(9).trim().is_empty());
    }

    #[test]
    fn cell_cache_distinguishes_widgets_with_the_same_local_signature() {
        let area = Rect::new(2, 3, 16, 4);
        let mut buf = Buffer::empty(area);
        for (id, key, redrawn) in [
            ("a", 11, true),
            ("a", 11, false),
            ("b", 11, true),
            ("a", 11, false),
            ("a", 0, true),
            ("a", 0, true),
        ] {
            crate::holo::begin_frame(Default::default(), false, false, false);
            kitty::begin_instrument(Kind::Collision, id);
            let mut drew = false;
            present(&mut buf, area, key, |_| drew = true);
            assert_eq!(drew, redrawn);
        }
    }

    #[test]
    fn a_new_channel_cannot_inherit_the_old_channels_pixels() {
        use crate::holo::{
            self,
            kitty::{GpuCaps, GpuMode},
        };
        let area = Rect::new(7, 5, 32, 8);
        let mut buf = Buffer::empty(area);
        let bg = holo::color_rgb(crate::theme::pal().panel);
        for mode in [GpuMode::Disabled, GpuMode::KittyDirect] {
            let caps = GpuCaps {
                mode,
                cell_w: 6,
                cell_h: 12,
            };
            holo::begin_frame(caps, false, false, false);
            present(&mut buf, area, 1, |fb| fb.fill_bg([255, 0, 0]));
            kitty::flush_pending(&mut std::io::sink()).unwrap();
            holo::begin_frame(caps, false, false, false);
            let mut redrawn = false;
            present(&mut buf, area, 2, |fb| {
                assert!(fb.rgba.as_chunks::<4>().0.iter().all(|px| px[..3] == bg));
                redrawn = true;
            });
            assert!(redrawn);
            kitty::cleanup_on_exit(&mut std::io::sink());
        }
    }

    #[test]
    fn half_block_cache_reuses_pixels_at_another_origin_and_evicts_old_frames() {
        let mut cache = cells::Frames::default();
        let (a, b) = (Rect::new(0, 0, 32, 8), Rect::new(11, 9, 32, 8));
        let mut buf = Buffer::empty(Rect::new(0, 0, 47, 18));
        let key = u64::MAX;
        cache.present(&mut buf, a, key, |fb| fb.fill_bg([10, 70, 80]));
        cache.present(&mut buf, b, key, |_| panic!("unnecessary redraw"));
        assert_eq!(buf[(0, 0)], buf[(11, 9)]);
        assert_eq!(buf[(42, 16)].symbol(), "▀");
        assert_eq!(buf[(43, 16)].symbol(), " ");
        for i in 1..cells::CACHE_SIZE as u64 {
            cache.present(&mut buf, a, i, |fb| fb.fill_bg([20, 40, 80]));
        }
        cache.present(&mut buf, b, key, |_| panic!("unnecessary redraw"));
        cache.present(&mut buf, a, cells::CACHE_SIZE as u64, |fb| {
            fb.fill_bg([250, 240, 210])
        });
        assert_eq!(cache.recent.len(), cells::CACHE_SIZE);
        assert!(!cache.recent.iter().any(|(key, _)| *key == 1));
        assert_ne!(buf[(0, 0)], buf[(11, 9)]);
        let changed = Rect::new(0, 0, 24, 7);
        cache.present(&mut buf, changed, key, |fb| fb.fill_bg([22, 33, 44]));
        assert_ne!(buf[(0, 0)], buf[(11, 9)]);
    }
}
