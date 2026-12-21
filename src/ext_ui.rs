//! Shared zero-allocation UI, camera, click hit-testing, and HOLOCORE v3 spline
//! utilities powering Wave 2–4 operator, cyber-infrastructure, and physical observatories.

use crate::{
    holo::{color_rgb, fb::PixelFb, stage25d},
    keymap::WidgetOp,
    palette::Palette,
    theme::{self, BAR, MUTED, TEAL, bold, fg, right, row, write},
};
use ratatui::{buffer::Buffer, layout::Rect, style::Color};

pub(crate) const RAIL_W: u16 = 34;

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct ExtCtrl {
    pub view: u8,
    pub item: usize,
    pub pinned: bool,
    pub flag: u8,
    pub zoom: i8,
    pub mask: u16,
}

#[allow(dead_code)]
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum ExtClick {
    View(u8),
    Item(usize),
    ToggleTour,
    Verb,
    ToggleBit(u8),
}

impl ExtCtrl {
    pub fn zoom_factor(self) -> f32 {
        match self.zoom {
            ..=-2 => 0.72,
            -1 => 0.85,
            0 => 1.0,
            1 => 1.25,
            2 => 1.55,
            3 => 1.9,
            _ => 2.3,
        }
    }

    pub fn resolved_item(self, len: usize, tick: u64, dwell: u64) -> usize {
        if len == 0 {
            return 0;
        }
        if self.pinned {
            return self.item % len;
        }
        ((tick / dwell.max(1)) as usize) % len
    }

    pub fn active_mask(self, bits: u8) -> u16 {
        let all = (1u16 << bits.min(15)) - 1;
        if self.mask == 0 { all } else { self.mask & all }
    }

    pub fn action(&mut self, op: WidgetOp, len: usize, tick: u64) {
        match op {
            WidgetOp::Tab(d) => self.step_view(d),
            WidgetOp::View => self.view = (self.view + 1) % 3,
            WidgetOp::Item(d) => self.step_item(d, len, tick),
            WidgetOp::Tour => self.toggle_tour(len, tick),
            WidgetOp::Verb => self.flag = self.flag.wrapping_add(1),
            WidgetOp::Zoom(d) => self.zoom = (self.zoom + d).clamp(-2, 4),
            WidgetOp::Orbit(_, _) => {}
        }
    }

    pub(crate) fn apply_click(&mut self, click: ExtClick, len: usize, tick: u64) {
        match click {
            ExtClick::View(v) => self.view = v % 3,
            ExtClick::Item(idx) if len > 0 => {
                self.item = idx % len;
                self.pinned = true;
            }
            ExtClick::ToggleTour => self.toggle_tour(len, tick),
            ExtClick::Verb => self.flag = self.flag.wrapping_add(1),
            ExtClick::ToggleBit(b) => self.toggle_bit(b),
            ExtClick::Item(_) => {}
        }
    }

    fn step_view(&mut self, delta: i8) {
        self.view = if delta < 0 {
            (self.view + 2) % 3
        } else {
            (self.view + 1) % 3
        };
    }

    fn step_item(&mut self, delta: i8, len: usize, tick: u64) {
        if len == 0 {
            return;
        }
        let cur = self.resolved_item(len, tick, 90);
        let step = if delta >= 0 { 1 } else { len - 1 };
        self.item = (cur + step) % len;
        self.pinned = true;
    }

    fn toggle_tour(&mut self, len: usize, tick: u64) {
        if self.pinned {
            self.pinned = false;
        } else {
            self.item = self.resolved_item(len, tick, 90);
            self.pinned = true;
        }
    }

    fn toggle_bit(&mut self, bit: u8) {
        let m = self.active_mask(8);
        let next = m ^ (1u16 << bit.min(14));
        if next != 0 {
            self.mask = next;
        }
    }
}

pub(crate) fn pill_style(active: bool) -> ratatui::style::Style {
    if active {
        theme::selected()
    } else {
        fg(MUTED).bg(BAR)
    }
}

#[allow(dead_code)]
pub(crate) fn heat_rgb(pal: Palette, norm: f32) -> [u8; 3] {
    let idx = ((norm.clamp(0.0, 1.0) * 6.0).round() as usize).min(6);
    color_rgb(pal.heat[idx])
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn draw_header(
    buf: &mut Buffer,
    r: Rect,
    title: &str,
    pills: [&str; 3],
    active: u8,
    badge: &str,
    badge_color: Color,
) {
    let head = row(r, 0);
    theme::fill(buf, head, BAR);
    if r.width < 76 {
        compact_header(buf, head, title, pills, usize::from(active));
        return;
    }
    let title_w = 28;
    theme::fields(
        buf,
        Rect {
            width: title_w,
            ..head
        },
        title,
        bold(TEAL),
    );
    let mut end = head.x + title_w;
    for (i, pill) in pill_rects(r, pills).into_iter().enumerate() {
        if !pill.is_empty() {
            write(buf, pill, pills[i], pill_style(active == i as u8));
            end = pill.right();
        }
    }
    if r.width >= 104 && badge.len() <= usize::from(head.right().saturating_sub(end)) {
        right(buf, head, badge, bold(badge_color));
    }
}

/// Below the tab threshold keep the current projection legible. A
/// primary view can name both plots in a side-by-side arrangement.
fn compact_header(buf: &mut Buffer, head: Rect, title: &str, pills: [&str; 3], active: usize) {
    let index = active % pills.len();
    let label = if index == 0 && head.width >= 28 {
        title
    } else {
        pills[index]
    };
    let indicator = ["1/3 ", "2/3 ", "3/3 "][index];
    let left = if label.trim_end().len() + indicator.len() < usize::from(head.width) {
        theme::trailing(buf, head, indicator, fg(MUTED))
    } else {
        head
    };
    theme::fields(buf, left, label.trim_end(), bold(TEAL));
}

pub(crate) fn split_body(r: Rect) -> (Rect, Option<Rect>) {
    let body = Rect::new(r.x, r.y + 2, r.width, r.height.saturating_sub(2));
    if body.width >= 78 {
        let main_w = body.width.saturating_sub(RAIL_W);
        (
            Rect::new(body.x, body.y, main_w, body.height),
            Some(Rect::new(body.x + main_w, body.y, RAIL_W, body.height)),
        )
    } else {
        (body, None)
    }
}

pub(crate) fn pick_standard(
    r: Rect,
    col: u16,
    row_y: u16,
    pills: [&str; 3],
    rail_item_y0: u16,
    rail_stride: u16,
    max_items: usize,
) -> Option<ExtClick> {
    if !r.contains((col, row_y).into()) {
        return None;
    }
    if row_y == r.y {
        return pick_header_pill(r, col, pills);
    }
    if row_y == r.y + 1 && r.width >= 96 && col >= r.right() - 18 {
        return Some(ExtClick::ToggleTour);
    }
    let (_, rail) = split_body(r);
    let rail = rail?;
    if rail.contains((col, row_y).into()) && row_y >= rail.y + rail_item_y0 {
        let idx = ((row_y - (rail.y + rail_item_y0)) / rail_stride.max(1)) as usize;
        if idx < max_items {
            return Some(ExtClick::Item(idx));
        }
    }
    None
}

/// Share the same tab bounds with the pointer handler. Keyboard controls
/// stay available even if their tab is hidden.
fn pill_rects(r: Rect, pills: [&str; 3]) -> [Rect; 3] {
    let mut rects = [Rect::default(); 3];
    if r.width < 76 || r.height == 0 {
        return rects;
    }
    let mut x = r.x + 28;
    for (slot, label) in rects.iter_mut().zip(pills) {
        let width = label.len() as u16;
        if width > r.right().saturating_sub(x) {
            break;
        }
        *slot = Rect::new(x, r.y, width, 1);
        x = slot.right().saturating_add(1);
    }
    rects
}

fn pick_header_pill(r: Rect, col: u16, pills: [&str; 3]) -> Option<ExtClick> {
    pill_rects(r, pills)
        .into_iter()
        .position(|tab| tab.contains((col, r.y).into()))
        .map(|index| ExtClick::View(index as u8))
}

/// Evaluates and strokes a cubic Bezier glowing optical conduit with moving packet beads.
#[allow(clippy::too_many_arguments)]
pub(crate) fn draw_bezier_conduit(
    fb: &mut PixelFb,
    p0: (f32, f32),
    p1: (f32, f32),
    p2: (f32, f32),
    p3: (f32, f32),
    rgb: [u8; 3],
    core: [u8; 3],
    phase: f32,
    beads: usize,
    hw: f32,
    alpha: f32,
) {
    const STEPS: usize = 20;
    let mut pts = [(0.0f32, 0.0f32); STEPS + 1];
    for (i, slot) in pts.iter_mut().enumerate() {
        let t = i as f32 / STEPS as f32;
        *slot = cubic_bezier(p0, p1, p2, p3, t);
    }
    for seg in pts.windows(2) {
        fb.line_aa(seg[0], seg[1], rgb, hw, hw * 2.1, alpha, true);
    }
    if beads == 0 {
        return;
    }
    for k in 0..beads {
        let t = (phase + k as f32 / beads as f32).rem_euclid(1.0);
        let (bx, by) = cubic_bezier(p0, p1, p2, p3, t);
        fb.dot_glow(bx, by, rgb, 1.5, 4.5, 0.92, true);
        fb.pixel_blip(bx, by, rgb, core, 1);
    }
}

#[inline]
pub(crate) fn cubic_bezier(
    p0: (f32, f32),
    p1: (f32, f32),
    p2: (f32, f32),
    p3: (f32, f32),
    t: f32,
) -> (f32, f32) {
    let u = 1.0 - t;
    let uu = u * u;
    let tt = t * t;
    let b0 = uu * u;
    let b1 = 3.0 * uu * t;
    let b2 = 3.0 * u * tt;
    let b3 = tt * t;
    (
        b0 * p0.0 + b1 * p1.0 + b2 * p2.0 + b3 * p3.0,
        b0 * p0.1 + b1 * p1.1 + b2 * p2.1 + b3 * p3.1,
    )
}

/// Draws a standard dark holographic chamber backdrop with subtle horizon vignette & calibration rails.
pub(crate) fn draw_chamber_backdrop(fb: &mut PixelFb, pal: Palette) {
    let base = color_rgb(pal.base);
    let grid = color_rgb(pal.grid);
    let edge = color_rgb(pal.edge);
    let primary = color_rgb(pal.primary);
    fb.fill_bg(base);
    // A quiet phosphor graticule shares the same optical center as the
    // projection. Keep the strongest contrast for the data.
    let step = (fb.h / 6).clamp(12, 52);
    for y in (fb.h / 2 % step..fb.h).step_by(step) {
        fb.hline_1px(y, grid, 0.25, 4);
        for x in (fb.w / 2 % step..fb.w).step_by(step) {
            fb.blend_span_u8(y, x.saturating_sub(1), (x + 2).min(fb.w), edge, 155);
            fb.blend_over_u8(x, y.saturating_sub(1), edge, 96);
            fb.blend_over_u8(x, (y + 1).min(fb.h - 1), edge, 96);
        }
    }
    for x in (fb.w / 2 % step..fb.w).step_by(step) {
        fb.vline_1px(x, grid, 0.21, 4);
    }
    stage25d::fill_bayer_band(fb, 0, fb.h / 4, grid, 0.28, 28);
    stage25d::fill_bayer_band(fb, fb.h * 2 / 3, fb.h, grid, 0.36, 44);
    stage25d::draw_chamber_frame(fb, edge, primary);
}

/// Safe `f32` wrapper around `PixelFb::fill_rect_over`.
#[allow(clippy::too_many_arguments)]
pub(crate) fn fill_rect_f(
    fb: &mut PixelFb,
    x: f32,
    y: f32,
    w: f32,
    h: f32,
    rgb: [u8; 3],
    alpha: f32,
) {
    let x0 = x.max(0.0) as usize;
    let y0 = y.max(0.0) as usize;
    let wi = w.max(0.0) as usize;
    let hi = h.max(0.0) as usize;
    if wi > 0 && hi > 0 {
        fb.fill_rect_over(x0, y0, wi, hi, rgb, alpha);
    }
}

/// Reserve one row for the live reading, outside the drawing. Always
/// leave a usable projection in a shallow desk rail.
pub(crate) fn chamber(mut body: Rect) -> Rect {
    if body.height >= 6 {
        body.height -= 1;
    }
    body
}

pub(crate) fn caption(body: Rect) -> Rect {
    let scene = chamber(body);
    Rect::new(
        body.x,
        scene.bottom(),
        body.width,
        body.height - scene.height,
    )
}

/// Distribute every row across the drawing, including the last one in
/// a short tile. Limit bar thickness separately from the row spacing.
pub(crate) struct BarRows {
    pub left: f32,
    pub width: f32,
    pub height: f32,
    top: f32,
    pitch: f32,
}

impl BarRows {
    pub fn new(fb: &PixelFb, count: usize) -> Self {
        let w = fb.w as f32;
        let h = fb.h as f32;
        let left = (w * 0.075).min(38.);
        let top = (h * 0.065).min(32.);
        let pitch = (h - 2. * top) / count.max(1) as f32;
        Self {
            left,
            width: w - 2. * left,
            height: pitch.min(84.) * 0.56,
            top,
            pitch,
        }
    }

    pub fn center(&self, i: usize) -> f32 {
        self.top + (i as f32 + 0.5) * self.pitch
    }

    pub fn y(&self, i: usize) -> f32 {
        self.center(i) - self.height * 0.5
    }
}

/// The cached backdrop and the instrument always use the actual surface
/// dimensions, including when the presenter resolves to color cells.
pub(crate) fn render_holo_pane(
    buf: &mut Buffer,
    area: Rect,
    tag: u16,
    sig: u64,
    backdrop_params: u64,
    bg_extra: impl FnOnce(&mut PixelFb, Palette),
    draw: impl FnOnce(&mut PixelFb, Palette),
) {
    let pal = theme::pal();
    crate::holo::grid::present(buf, area, sig, |fb| {
        crate::holo::grid::fine_lines(fb, |fb| {
            let key = crate::holo::cache::BackdropKey {
                tag,
                w: fb.w as u16,
                h: fb.h as u16,
                pal_hash: crate::holo::palette_hash(pal),
                params: backdrop_params,
            };
            crate::holo::cache::get_or_render(fb, key, false, |dst| {
                draw_chamber_backdrop(dst, pal);
                bg_extra(dst, pal);
            });
            draw(fb, pal);
        })
    });
}

/// In wide tiles keep the original instrument undistorted, using the
/// spare width for a second projection of the same selection.
pub(crate) fn companion(body: Rect, st: &crate::scenes::SceneState, view: u8) -> bool {
    if !st.tiled || view != 0 || body.width < 24 || body.height < 3 {
        return false;
    }
    let (w, h) = crate::holo::grid::pixels(chamber(body));
    w * 10 >= h * 17
}

pub(crate) fn pair(
    fb: &mut PixelFb,
    pal: Palette,
    primary: impl FnOnce(&mut PixelFb),
    detail: impl FnOnce(&mut PixelFb),
) {
    let split = fb.w * 55 / 100;
    subpanel(fb, 0, split, primary);
    subpanel(fb, split, fb.w - split, detail);
    let edge = color_rgb(pal.edge);
    let marker = color_rgb(pal.secondary);
    fb.vline_1px(split, edge, 0.80, 2);
    for y in [fb.h / 12, fb.h * 11 / 12] {
        fb.blend_span_u8(y, split.saturating_sub(4), split + 5, marker, 184);
    }
}

pub(crate) fn subpanel(fb: &mut PixelFb, x: usize, width: usize, draw: impl FnOnce(&mut PixelFb)) {
    thread_local! {
        static TILE: std::cell::RefCell<PixelFb> = std::cell::RefCell::default();
    }
    TILE.with_borrow_mut(|sub| {
        sub.resize_no_clear(width, fb.h);
        for (dst, src) in sub
            .rgba
            .chunks_exact_mut(width * 4)
            .zip(fb.rgba.chunks_exact(fb.w * 4))
        {
            dst.copy_from_slice(&src[x * 4..(x + width) * 4]);
        }
        draw(sub);
        fb.blit_fb(x, 0, sub);
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn first_and_last_bars_fit_even_with_ten_rows_in_a_shallow_plot() {
        for (w, h) in [(96, 24), (224, 76), (360, 153), (800, 720)] {
            let fb = PixelFb {
                w,
                h,
                ..Default::default()
            };
            for count in 1..=10 {
                let rows = BarRows::new(&fb, count);
                assert!(rows.left > 0. && rows.left + rows.width < w as f32);
                assert!(rows.height >= 1. && rows.y(0) > 0.);
                let bottom = rows.y(count - 1) + rows.height;
                assert!(bottom < h as f32);
                assert!((h as f32 - bottom - rows.y(0)).abs() < 0.001);
                for i in 1..count {
                    assert!(rows.y(i - 1) + rows.height < rows.y(i));
                }
            }
        }
    }

    #[test]
    fn compact_headers_only_accept_clicks_on_complete_visible_tabs() {
        let labels = [" FIRST VIEW ", " SECOND VIEW ", " THIRD VIEW "];
        for w in [16, 24, 41, 58, 76, 84, 105] {
            let r = Rect::new(3, 2, w, 14);
            let mut buf = Buffer::empty(r);
            draw_header(&mut buf, r, "SOURCE / INSTRUMENT", labels, 1, "DEMO", TEAL);
            let click = |x, y| pick_standard(r, x, y, labels, 2, 1, 4);
            for (i, tab) in pill_rects(r, labels).into_iter().enumerate() {
                let Some(first) = tab.positions().next() else {
                    continue;
                };
                let text: String = tab.positions().map(|p| buf[p].symbol()).collect();
                assert_eq!(text, labels[i]);
                assert_eq!(click(first.x, first.y), Some(ExtClick::View(i as u8)));
                assert_eq!(click(tab.right(), r.y), None);
            }
            if w < 76 {
                let text: String = row(r, 0).positions().map(|p| buf[p].symbol()).collect();
                assert!(text.contains("SECOND VIEW"), "{w} {text}");
                if w >= 24 {
                    assert!(text.contains("2/3"));
                }
                assert!(row(r, 0).positions().all(|p| click(p.x, p.y).is_none()));
            }
            if w < 96 {
                assert_eq!(click(r.right() - 1, r.y + 1), None);
            }
        }
    }
}
