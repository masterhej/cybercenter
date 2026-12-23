//! Presentation shared by the instrument modules. Geometry is expressed
//! relative to one canvas so cell picks agree with both pixel backends.
use crate::{
    holo::{
        self, color_rgb,
        fb::PixelFb,
        stage25d::{Box3D, OrthoCam25, lerp_rgb, scale_rgb},
    },
    theme,
};
use ratatui::{buffer::Buffer, layout::Rect};
use std::hash::{DefaultHasher, Hash, Hasher};

pub(super) const MONTHS: [&str; 12] = [
    "JAN", "FEB", "MAR", "APR", "MAY", "JUN", "JUL", "AUG", "SEP", "OCT", "NOV", "DEC",
];

type Ink = [u8; 3];

/// The hue and brightness channels stay distinct even on amber displays.
#[derive(Clone, Copy)]
pub(super) struct Inks {
    pub night: Ink,
    pub panel: Ink,
    pub bed: Ink,
    pub wall: Ink,
    pub grid: Ink,
    pub edge: Ink,
    pub dim: Ink,
    pub text: Ink,
    pub primary: Ink,
    pub cool: Ink,
    pub warm: Ink,
    pub alert: Ink,
    pub violet: Ink,
    pub blue: Ink,
    pub frost: Ink,
    pub soil: Ink,
    pub shelf: Ink,
    pub ocean: Ink,
}

#[inline(always)]
pub(super) fn inks() -> Inks {
    let p = theme::pal();
    let night = color_rgb(p.night_bg);
    let primary = color_rgb(p.primary);
    let cool = color_rgb(p.secondary);
    let warm = color_rgb(p.warn);
    let text = color_rgb(p.text);
    let blue = color_rgb(p.kernel);
    Inks {
        night,
        panel: color_rgb(p.panel),
        bed: lerp_rgb(night, blue, 0.13),
        wall: lerp_rgb(night, blue, 0.23),
        grid: color_rgb(p.grid),
        edge: lerp_rgb(color_rgb(p.edge), blue, 0.38),
        dim: color_rgb(p.muted),
        text,
        primary,
        cool,
        warm,
        alert: color_rgb(p.alert),
        violet: color_rgb(p.reticle),
        blue,
        frost: lerp_rgb(primary, text, 0.66),
        soil: lerp_rgb(warm, text, 0.35),
        shelf: scale_rgb(cool, 0.63),
        ocean: lerp_rgb(night, blue, 0.17),
    }
}

pub(super) fn palette_hash() -> u32 {
    let p = theme::pal();
    let word = |c| {
        let [r, g, b] = color_rgb(c);
        u64::from(u32::from_be_bytes([0, r, g, b]))
    };
    holo::sig_hash(&[
        holo::palette_hash(p).into(),
        word(p.reticle),
        word(p.kernel),
        word(p.muted),
    ]) as u32
}

/// Cell centers in the same normalized coordinates used by the renderer.
pub(super) struct Hit {
    pub area: Rect,
    pub point: Point,
}
impl Hit {
    pub fn new(area: Rect, x: u16, y: u16) -> Option<Self> {
        if !area.contains((x, y).into()) {
            return None;
        }
        let point = (
            (f32::from(x - area.x) + 0.5) / f32::from(area.width),
            (f32::from(y - area.y) + 0.5) / f32::from(area.height),
        );
        Some(Self { area, point })
    }
}
/// One quantized camera for projection, cached relief, signatures and picking.
pub(super) fn camera(
    yaw: f32,
    pitch: f32,
    x: f32,
    y: f32,
    scale: f32,
    distance: f32,
) -> OrthoCam25 {
    let (yaw, pitch) = angles(yaw, pitch);
    OrthoCam25::new(yaw, pitch, x, y, scale, distance)
}

/// Fit equal lengths along the screen axes to the same number of pixels.
/// Keep the instrument inside both limits, including on narrow terminal fonts.
pub(super) fn fitted_scale(area: Rect, limits: Point) -> Point {
    let (w, h) = pixels(area);
    let (w, h) = (w.max(1) as f32, h.max(1) as f32);
    let px = (w * limits.0).min(h * limits.1);
    (px / w, px / h)
}

/// A parallel projection for comparing multiple maps, clocks and columns.
/// Fit one known world box into its panel. Data coordinates stay comparable
/// across layers, with exact inverse picking on a plane at a known height.
#[derive(Clone, Copy, Debug)]
pub(super) struct Stage {
    cam: OrthoCam25,
    origin: Point,
    scale: Point,
}

impl Stage {
    pub fn fit(yaw: f32, pitch: f32, b: Box3D, [l, t, r, bottom]: [f32; 4]) -> Self {
        let mut s = Self {
            cam: camera(yaw, pitch, 0., 0., 1., 10.),
            origin: (0., 0.),
            scale: (1., 1.),
        };
        let points = b.corners().map(|(x, h, z)| s.at(x, h, z));
        let (mut x0, mut y0) = points[0];
        let (mut x1, mut y1) = points[0];
        for (x, y) in points {
            x0 = x0.min(x);
            x1 = x1.max(x);
            y0 = y0.min(y);
            y1 = y1.max(y);
        }
        s.scale = (
            (r - l) / (x1 - x0).max(1e-6),
            (bottom - t) / (y1 - y0).max(1e-6),
        );
        s.origin = (l - x0 * s.scale.0, t - y0 * s.scale.1);
        s
    }

    /// Apply equal pixel scale on both axes without moving the world box centre.
    pub fn fitted(mut self, area: Rect, (x, h, z): (f32, f32, f32)) -> Self {
        let centre = self.at(x, h, z);
        self.scale = fitted_scale(area, self.scale);
        let moved = self.at(x, h, z);
        self.origin.0 += centre.0 - moved.0;
        self.origin.1 += centre.1 - moved.1;
        self
    }

    pub fn key(self) -> u64 {
        u64::from(self.cam.sin_y.to_bits()) << 32 | u64::from(self.cam.sin_p.to_bits())
    }

    #[inline]
    pub fn at(self, x: f32, h: f32, z: f32) -> Point {
        let c = self.cam;
        let right = x * c.cos_y - z * c.sin_y;
        let down = (x * c.sin_y + z * c.cos_y) * c.sin_p - h * c.cos_p;
        (
            self.origin.0 + right * self.scale.0,
            self.origin.1 + down * self.scale.1,
        )
    }

    #[inline]
    pub fn depth(self, x: f32, h: f32, z: f32) -> f32 {
        let c = self.cam;
        (x * c.sin_y + z * c.cos_y) * c.cos_p + h * c.sin_p
    }

    pub fn plane(self, (x, y): Point, height: f32) -> Point {
        let c = self.cam;
        let x = (x - self.origin.0) / self.scale.0;
        let z = ((y - self.origin.1) / self.scale.1 + height * c.cos_p) / c.sin_p;
        (x * c.cos_y + z * c.sin_y, z * c.cos_y - x * c.sin_y)
    }

    pub fn prism(self, f: &mut PixelFb, b: Box3D, ink: Ink, active: bool) {
        let p = b.corners().map(|(x, y, z)| self.at(x, y, z));
        let side = if self.cam.sin_y > 0. {
            [1, 2, 6, 5]
        } else {
            [0, 3, 7, 4]
        };
        let opacity = if active { 1. } else { 0.74 };
        for (face, alpha) in [([3, 2, 6, 7], 0.65), (side, 0.32), ([4, 5, 6, 7], 0.86)] {
            quad(f, face.map(|i| p[i]), ink, alpha * opacity);
        }
        let rim = if active { inks().text } else { ink };
        for (a, b) in [(7, 6), (6, 5), (5, 4), (4, 7)] {
            line(f, p[a], p[b], rim, opacity * 0.85);
        }
        for (a, b) in [(3, 7), (2, 6)] {
            line(f, p[a], p[b], ink, opacity * 0.60);
        }
    }
}

/// A 24-hour dial on the fitted plane, with an independent vertical axis
/// for bars. Midnight and every click rotate with the dial.
#[derive(Clone, Copy)]
pub(super) struct Dial {
    stage: Stage,
    yaw: f32,
}
impl Dial {
    pub fn new(cam: crate::input::OrbitCamera, rect: [f32; 4]) -> Self {
        let (yaw, pitch) = angles(cam.yaw_off * 0.8, (0.90 + cam.pitch_off * 0.42).max(0.52));
        let stage = Stage::fit(
            0.,
            pitch,
            Box3D::new(-1.4, 1.4, 0., 0.32, -1.38, 1.38),
            rect,
        );
        Self { stage, yaw }
    }
    pub fn fitted(mut self, area: Rect) -> Self {
        // Preserve the centre of the world box, including the bars above
        // the clock face. The tilt of the camera determines foreshortening.
        self.stage = self.stage.fitted(area, (0., 0.16, 0.));
        self
    }
    pub fn key(self) -> u64 {
        self.stage.key() ^ (u64::from(self.yaw.to_bits()) << 32)
    }
    pub fn point(self, angle: f32, r: f32, h: f32) -> Point {
        let (x, y) = (angle + self.yaw).sin_cos();
        self.stage.at(x * r, h, -r * y)
    }
    pub fn polar(self, p: Point) -> Option<(f32, f32)> {
        let (x, z) = self.stage.plane(p, 0.);
        let r = x.hypot(z);
        (0.2..1.35).contains(&r).then_some((
            (x.atan2(-z) - self.yaw).rem_euclid(std::f32::consts::TAU),
            r,
        ))
    }
    pub fn ring(self, f: &mut PixelFb, r: f32, ink: Ink, alpha: f32) {
        let mut last = self.point(0., r, 0.);
        for k in 1..=120 {
            let p = self.point(std::f32::consts::TAU * k as f32 / 120., r, 0.);
            line(f, last, p, ink, alpha);
            last = p;
        }
    }
}
pub(super) fn present(
    buf: &mut Buffer,
    area: Rect,
    tag: u16,
    selection: impl Hash,
    draw: impl FnMut(&mut PixelFb),
) {
    let mut signature = DefaultHasher::new();
    (tag, palette_hash(), selection).hash(&mut signature);
    let key = signature.finish();
    holo::grid::present(buf, area, key, draw);
}

pub(super) use crate::holo::grid::{legend, pixels, tag};

/// Views combining a plot with a rotating globe must include both raw
/// angles, even when the main plot clamps its pitch before projection.
pub(super) fn orbit_key(cam: crate::input::OrbitCamera, flat: bool) -> (u32, u32) {
    if flat {
        (0, 0)
    } else {
        (cam.yaw_off.to_bits(), cam.pitch_off.to_bits())
    }
}

pub(super) fn angles(yaw: f32, pitch: f32) -> (f32, f32) {
    let quant = |a: f32| (a * 96.0).round() / 96.0;
    (
        quant(yaw).clamp(-1.08, 1.08),
        quant(pitch).clamp(0.16, 1.04),
    )
}

/// Small fixed-height bands leave room for labels inside the canvas. The
/// footer shows how to read the data. The desk already lists the active keys.
pub(super) fn header(buf: &mut Buffer, r: Rect, title: &str, reading: &str, comparison: &str) {
    let p = theme::pal();
    theme::fill(buf, theme::row(r, 0), p.bar);
    for (i, (s, style)) in [
        (title, theme::bold(p.secondary)),
        (reading, theme::bold(p.primary)),
        (comparison, theme::fg(p.text)),
    ]
    .into_iter()
    .enumerate()
    {
        theme::ellipsize(buf, theme::inset(theme::row(r, i as u16), 1, 0), s, style);
    }
}

pub(super) fn footer(buf: &mut Buffer, r: Rect, note: &str) {
    theme::ellipsize(
        buf,
        theme::inset(theme::row(r, r.height.saturating_sub(1)), 1, 0),
        note,
        theme::fg(theme::pal().muted),
    );
}

pub(super) fn mode(tour: Option<u64>) -> &'static str {
    if tour.is_some() { "TOUR" } else { "LOCK" }
}

/// Preserve the original place and measurement names in a graphical tile.
/// Only transliterate for an explicit ASCII terminal.
pub(super) fn observation_rows(buf: &mut Buffer, r: Rect, rows: [String; 3], ascii: bool) -> Rect {
    use unicode_normalization::{UnicodeNormalization, char::is_combining_mark};
    let [a, b, c] = rows.map(|row| {
        if !ascii || row.is_ascii() {
            return row;
        }
        row.nfkd()
            .filter(|&c| !is_combining_mark(c))
            .map(|c| match c {
                'ø' => 'o',
                'Ø' => 'O',
                'ł' => 'l',
                'Ł' => 'L',
                _ if c.is_ascii() => c,
                _ => '?',
            })
            .collect::<String>()
    });
    readout(buf, r, &[&a, &b, &c])
}

/// A small cell readout always starts with context, the chosen observation
/// and its comparison. Longer notes wrap into the space below them.
pub(super) fn readout(buf: &mut Buffer, r: Rect, lines: &[&str]) -> Rect {
    let p = theme::pal();
    let mut offset = 0;
    if r.is_empty() {
        return Rect::default();
    }
    if r.width >= 16 && r.height <= 3 && lines.len() >= 3 {
        holo::grid::readings(buf, r, [lines[0], lines[1], lines[2]]);
        return Rect::default();
    }
    let limit = usize::from(r.width);
    theme::fill(buf, theme::row(r, 0), theme::BAR);
    for (i, &text) in lines.iter().enumerate() {
        let style = match i {
            0 => theme::bold(p.secondary),
            1 => theme::bold(p.primary),
            2 => theme::fg(p.warn),
            3..=4 => theme::fg(p.text),
            _ => theme::fg(p.muted),
        };
        let mut rest = text;
        while offset < r.height && !rest.is_empty() {
            let (head, tail) = split_row(rest, limit);
            theme::write(buf, theme::row(r, offset), head, style);
            rest = tail.trim_start();
            offset += 1;
        }
    }
    Rect::new(r.x, r.y.saturating_add(offset), r.width, r.height - offset)
}

fn split_row(text: &str, limit: usize) -> (&str, &str) {
    let Some((end, _)) = text.char_indices().nth(limit) else {
        return (text, "");
    };
    let cut = if text.as_bytes()[end] == b' ' {
        end
    } else {
        text[..end].rfind(' ').filter(|&n| n > 0).unwrap_or(end)
    };
    text.split_at(cut)
}

fn axis(v: f32) -> String {
    if v.abs() >= 1e6 {
        format!("{:.2}M", v / 1e6)
    } else if v.abs() >= 10000. {
        format!("{:.1}k", v / 1000.)
    } else if v != 0. && v.abs() < 0.01 {
        format!("{v:.1e}")
    } else {
        let s = format!("{v:.2}");
        s.trim_end_matches('0').trim_end_matches('.').to_string()
    }
}

fn scale_labels(buf: &mut Buffer, r: Rect, (min, max): (f32, f32)) -> Rect {
    if r.width < 31 {
        return r;
    }
    let (min, max) = (axis(min), axis(max));
    let gap = (min.len().max(max.len()) + 1) as u16;
    let left = Rect {
        width: gap - 1,
        ..r
    };
    let text = theme::fg(theme::pal().muted);
    theme::right(buf, theme::row(left, 1), &max, text);
    theme::right(buf, theme::row(left, r.height - 1), &min, text);
    Rect {
        x: r.x + gap,
        width: r.width - gap,
        ..r
    }
}

fn sample_row(r: Rect, (min, max): (f32, f32), v: f32) -> u16 {
    let fraction = (max - v) / (max - min).max(f32::EPSILON);
    r.y + (fraction.clamp(0., 1.) * f32::from(r.height - 1)).round() as u16
}

// Fit the comparison row without taking space away from adjacent samples.
fn short_number(v: f32, room: usize) -> String {
    let label = axis(v);
    if label.len() <= room {
        label
    } else if v.abs() >= 1e6 {
        format!("{:.1}M", v / 1e6)
    } else if v.abs() >= 1e3 {
        format!("{:.0}k", v / 1e3)
    } else if v.abs() >= 1. {
        let tenth = format!("{v:.1}");
        if tenth.len() <= room {
            tenth
        } else {
            format!("{v:.0}")
        }
    } else {
        label
    }
}

/// Keep short series legible even in an 80-column terminal. Each dot
/// sits above its own label and reading, without interpolating between
/// stations, months or flights. Use the scatter plot if labels would touch.
pub(super) fn categories<const N: usize>(
    buf: &mut Buffer,
    r: Rect,
    name: &str,
    labels: &[impl AsRef<str>; N],
    selected: usize,
    value: impl Fn(usize) -> Option<f32>,
) {
    let width = usize::from(r.width);
    if N < 2 || r.height < 6 || width < 4 * N {
        return plot(buf, r, name, N, selected, value);
    }
    let room = width / N - 1;
    let data: [_; N] = std::array::from_fn(|i| value(i).filter(|v| v.is_finite()));
    let numbers = data.map(|x| x.map_or_else(|| "--".into(), |v| short_number(v, room)));
    if labels
        .iter()
        .zip(&numbers)
        .any(|(s, t)| s.as_ref().len().max(t.len()) > room)
    {
        return plot(buf, r, name, N, selected, |i| data[i]);
    }
    let bounds = data
        .iter()
        .flatten()
        .fold((f32::INFINITY, f32::NEG_INFINITY), |(a, b), &v| {
            (a.min(v), b.max(v))
        });
    let chart = Rect::new(r.x, r.y + 1, r.width, r.height - 3);
    let p = theme::pal();
    theme::write(buf, theme::row(r, 0), name, theme::bold(p.secondary));
    for (i, label) in labels.iter().enumerate() {
        let x = r.x + ((2 * i + 1) * width / (2 * N)) as u16;
        let active = i == selected;
        let y = data[i].map(|v| sample_row(chart, bounds, v));
        stem(buf, chart, x, y, active);
        let style = if active {
            theme::bold(p.warn)
        } else {
            theme::fg(p.text)
        };
        for (row, text) in [label.as_ref(), &numbers[i]].into_iter().enumerate() {
            let w = text.len() as u16;
            let rect = Rect::new(x - w / 2, chart.bottom() + row as u16, w, 1);
            theme::write(buf, rect, text, style);
        }
    }
}

fn stem(buf: &mut Buffer, chart: Rect, x: u16, y: Option<u16>, active: bool) {
    let p = theme::pal();
    let (start, guide) = if active {
        (chart.y, "|")
    } else {
        (y.unwrap_or(chart.bottom()), ":")
    };
    for row in start..chart.bottom() {
        theme::write(buf, Rect::new(x, row, 1, 1), guide, theme::fg(p.edge));
    }
    if let Some(row) = y {
        let (mark, ink) = if active {
            ("*", p.warn)
        } else {
            ("o", p.primary)
        };
        theme::write(buf, Rect::new(x, row, 1, 1), mark, theme::bold(ink));
    }
}

/// An ASCII scatter plot for compact and reduced-color terminals. Plot
/// observed samples only, leaving missing readings blank. The asterisk
/// marks the selected record. Fixed grid spacing represents record index.
pub(super) fn plot(
    buf: &mut Buffer,
    r: Rect,
    name: &str,
    n: usize,
    selected: usize,
    value: impl Fn(usize) -> Option<f32>,
) {
    scatter(
        buf,
        r,
        name,
        n,
        selected,
        |i| i as f32 / n.saturating_sub(1).max(1) as f32,
        value,
    );
}

/// Use a normalized time or depth coordinate for irregular samples.
pub(super) fn scatter(
    buf: &mut Buffer,
    r: Rect,
    name: &str,
    n: usize,
    selected: usize,
    position: impl Fn(usize) -> f32,
    value: impl Fn(usize) -> Option<f32>,
) {
    if r.height < 4 || r.width < 18 || n < 2 {
        return;
    }
    let mut bounds = (f32::INFINITY, f32::NEG_INFINITY);
    for y in (0..n).filter_map(&value).filter(|v| v.is_finite()) {
        bounds = (bounds.0.min(y), bounds.1.max(y));
    }
    if !bounds.0.is_finite() {
        return;
    }
    let p = theme::pal();
    theme::write(buf, theme::row(r, 0), name, theme::bold(p.secondary));
    let r = scale_labels(buf, r, bounds);
    let (w, h) = (usize::from(r.width), r.height - 2);
    let col = |i: usize| r.x + (position(i).clamp(0., 1.) * (w - 1) as f32).round() as u16;
    let cursor = col(selected.min(n - 1));
    for dy in 1..=h + 1 {
        theme::write(
            buf,
            Rect::new(cursor, r.y + dy, 1, 1),
            "|",
            theme::fg(p.edge),
        );
    }
    let chart = Rect::new(r.x, r.y + 1, r.width, h + 1);
    let y = |v| sample_row(chart, bounds, v);
    for i in 0..n {
        if let Some(v) = value(i).filter(|v| v.is_finite()) {
            theme::write(
                buf,
                Rect::new(col(i), y(v), 1, 1),
                ".",
                theme::fg(p.primary),
            );
        }
    }
    if let Some(v) = value(selected.min(n - 1)).filter(|v| v.is_finite()) {
        theme::write(buf, Rect::new(cursor, y(v), 1, 1), "*", theme::bold(p.warn));
    }
}

pub(super) type Point = (f32, f32);
/// A normalized chart rectangle, inclusive at its top and left edges.
#[derive(Clone, Copy)]
pub(super) struct Pane(pub f32, pub f32, pub f32, pub f32);
impl Pane {
    pub fn pt(self, u: f32, v: f32) -> Point {
        (
            self.0 + u * (self.2 - self.0),
            self.1 + v * (self.3 - self.1),
        )
    }
    pub fn hit(self, (x, y): Point) -> Option<Point> {
        ((self.0..self.2).contains(&x) && (self.1..self.3).contains(&y)).then_some((
            (x - self.0) / (self.2 - self.0),
            (y - self.1) / (self.3 - self.1),
        ))
    }
    pub fn bounds(self, f: &PixelFb) -> [usize; 4] {
        let (w, h) = (f.w as f32, f.h as f32);
        [
            (self.0 * w).round() as usize,
            (self.1 * h).round() as usize,
            (self.2 * w).round() as usize,
            (self.3 * h).round() as usize,
        ]
    }
    pub fn fill(self, f: &mut PixelFb, ink: Ink, a: f32) {
        let [x, y, r, b] = self.bounds(f);
        f.fill_rect_over(x, y, r - x, b - y, ink, a);
    }
}

pub(super) fn fill(f: &mut PixelFb, pane: Pane, color: Ink, opacity: f32) {
    pane.fill(f, color, opacity)
}

#[inline]
pub(super) fn px(f: &PixelFb, p: Point) -> Point {
    (p.0 * f.w as f32, p.1 * f.h as f32)
}

pub(super) fn line(f: &mut PixelFb, a: Point, b: Point, color: Ink, opacity: f32) {
    let (stroke, glow) = if f.h < 144 { (0.44, 0.6) } else { (0.75, 2.45) };
    f.line_aa(px(f, a), px(f, b), color, stroke, glow, opacity, false);
}

pub(super) fn quad(f: &mut PixelFb, pts: [Point; 4], color: Ink, opacity: f32) {
    f.fill_quad_over(pts.map(|p| px(f, p)), color, opacity);
}

pub(super) fn rect(f: &mut PixelFb, (x, y): Point, (x1, y1): Point, color: Ink, opacity: f32) {
    quad(f, [(x, y), (x1, y), (x1, y1), (x, y1)], color, opacity);
}

pub(super) fn label(
    buf: &mut Buffer,
    r: Rect,
    (x, y): Point,
    text: &str,
    style: impl Into<ratatui::style::Style>,
) {
    if !(0.0..1.0).contains(&x) || !(0.0..1.0).contains(&y) {
        return;
    }
    let dx = (x * f32::from(r.width)) as u16;
    let dy = (y * f32::from(r.height)) as u16;
    theme::write(
        buf,
        Rect::new(r.x + dx, r.y + dy, r.width - dx, 1),
        text,
        style.into().bg(theme::pal().night_bg),
    );
}

pub(super) fn rgb([r, g, b]: Ink) -> ratatui::style::Style {
    theme::fg(ratatui::style::Color::Rgb(r, g, b))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn compact_measurements_preserve_city_names_until_ascii_is_requested() {
        let r = Rect::new(1, 1, 31, 3);
        for (ascii, expected) in [(false, "Tromsø / São Paulo"), (true, "Tromso / Sao Paulo")] {
            let mut b = Buffer::empty(r);
            observation_rows(
                &mut b,
                r,
                ["Tromsø / São Paulo".into(), "2025".into(), "1 m".into()],
                ascii,
            );
            let line: String = b.content.iter().map(|c| c.symbol()).collect();
            assert!(line.starts_with(expected), "{line}");
        }
    }

    #[test]
    fn discrete_readings_stay_under_their_labels_even_with_gaps() {
        let area = Rect::new(4, 2, 76, 11);
        let values = |i| match i {
            1 => None,
            2 => Some(f32::NAN),
            3 => Some(-100.2),
            _ => Some(319057.5),
        };
        for selected in [0, 1, 2, 11] {
            let mut b = Buffer::empty(Rect::new(0, 0, 86, 17));
            categories(&mut b, area, "TEU", &MONTHS, selected, values);
            let line = |row| {
                (area.left()..area.right())
                    .map(|x| b[(x, row)].symbol())
                    .collect::<String>()
            };
            let labels = line(area.bottom() - 2);
            assert_eq!(labels.split_whitespace().collect::<Vec<_>>(), MONTHS);
            let numbers = line(area.bottom() - 1);
            let parts: Vec<_> = numbers.split_whitespace().collect();
            assert_eq!(parts.len(), 12);
            assert_eq!(&parts[..4], &["319k", "--", "--", "-100"]);
            let marks = b.content.iter().filter(|c| c.symbol() == "*").count();
            assert_eq!(marks, usize::from(matches!(selected, 0 | 11)));
            for (i, cell) in b.content.iter().enumerate() {
                if cell.symbol() != " " {
                    assert!(area.contains(b.pos_of(i).into()));
                }
            }
        }
    }

    #[test]
    fn narrow_discrete_readings_keep_the_selected_sample_without_cutting_labels() {
        let r = Rect::new(6, 3, 36, 8);
        let mut b = Buffer::empty(r);
        categories(&mut b, r, "JAN-DEC", &MONTHS, 11, |i| Some(i as f32));
        let mut regular = Buffer::empty(r);
        plot(&mut regular, r, "JAN-DEC", 12, 11, |i| Some(i as f32));
        assert_eq!(b, regular);
        assert_eq!(b[(r.right() - 1, r.y + 1)].symbol(), "*");
    }

    #[test]
    fn scatter_clips_to_panel_and_preserves_missing_selection() {
        let mut buf = Buffer::empty(Rect::new(0, 0, 72, 18));
        let area = Rect::new(5, 4, 42, 12);
        scatter(
            &mut buf,
            area,
            "Irregular",
            4,
            1,
            |i| [0., 0.25, 0.80, 1.][i],
            |i| [Some(5.), None, Some(7.), Some(f32::NAN)][i],
        );
        assert_eq!(buf.content.iter().filter(|c| c.symbol() == ".").count(), 2);
        assert!(buf.content.iter().all(|c| c.symbol() != "*"));
        for (i, c) in buf.content.iter().enumerate() {
            if c.symbol() != " " {
                assert!(area.contains(buf.pos_of(i).into()));
            }
        }
    }
}
