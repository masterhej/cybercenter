//! Archived USGS finite-fault models and independent first-week earthquake catalogs.
use std::sync::OnceLock;

use crate::{
    holo::{
        self,
        cache::{self, BackdropKey},
        color_rgb,
        fb::PixelFb,
        stage25d,
    },
    keymap::WidgetOp,
    scenes::SceneState,
    theme::{self, AMBER, BAR, MINT, MUTED, TEAL, bold, fg, row, write},
};
use ratatui::{buffer::Buffer, layout::Rect, style::Style};

mod archive;
use archive::Archive;
pub(crate) use archive::PLACES;
pub(crate) const URL: &str = PLACES[0].url;
const GRID_ZLIB: &[u8] =
    include_bytes!(concat!(env!("WORLDDATA_COMPRESSED_DIR"), "/grid.csv.zlib"));
const RATE_ZLIB: &[u8] = include_bytes!(concat!(
    env!("WORLDDATA_COMPRESSED_DIR"),
    "/moment.csv.zlib"
));
const CATALOG_ZLIB: &[u8] = include_bytes!(concat!(
    env!("WORLDDATA_COMPRESSED_DIR"),
    "/catalog.csv.zlib"
));

const COLS: usize = 28;
const ROWS: usize = 12;
const MAX: usize = 41;
const TAG: u16 = 1003;
const NSTEPS: usize = 250;
const DAY: i64 = 86_400_000;
#[derive(Clone, Copy)]
struct Inks {
    bg_pane: Ink,
    slab_bot: Ink,
    slab_side: Ink,
    slab_face: Ink,
    pending: Ink,
    deep: Ink,
    mid: Ink,
    cyan: Ink,
    amber: Ink,
    violet: Ink,
    rose: Ink,
    mint: Ink,
}

impl Inks {
    fn from_pal(pal: crate::palette::Palette) -> Self {
        let base = color_rgb(pal.night_bg);
        let edge = color_rgb(pal.edge);
        let primary = color_rgb(pal.primary);
        let sec = color_rgb(pal.secondary);
        let warn = color_rgb(pal.warn);
        let alert = color_rgb(pal.alert);
        let ret = color_rgb(pal.reticle);
        Self {
            bg_pane: blend(base, edge, 0.14),
            slab_bot: blend(base, edge, 0.30),
            slab_side: blend(base, sec, 0.36),
            slab_face: blend(base, edge, 0.18),
            pending: blend(base, edge, 0.38),
            deep: blend(base, sec, 0.42),
            mid: blend(sec, ret, 0.52),
            cyan: primary,
            amber: warn,
            violet: ret,
            rose: alert,
            mint: blend(primary, color_rgb(pal.text), 0.35),
        }
    }
}
type Ink = [u8; 3];
type Pt = (f32, f32);

#[derive(Debug, serde::Deserialize)]
struct Cell {
    lat: f32,
    lon: f32,
    depth: f32,
    slip: f32,
    rake: f32,
    onset: f32,
    rise: f32,
}
#[derive(Debug, serde::Deserialize)]
struct Quake {
    id: String,
    time: i64,
    lon: f32,
    lat: f32,
    depth: f32,
    mag: f32,
}
fn ridgecrest() -> &'static Archive {
    static CACHE: OnceLock<Archive> = OnceLock::new();
    CACHE.get_or_init(|| {
        let grid_csv = crate::asset_codec::inflate_zlib_str(GRID_ZLIB);
        let cells: Vec<_> = grid_csv
            .lines()
            .skip(1)
            .map(|line| {
                let p: Vec<f32> = line.split(',').map(|v| v.parse().unwrap()).collect();
                Cell {
                    lat: p[0],
                    lon: p[1],
                    depth: p[2],
                    slip: p[3],
                    rake: p[4],
                    onset: p[5],
                    rise: p[6],
                }
            })
            .collect();
        drop(grid_csv);
        let rate_csv = crate::asset_codec::inflate_zlib_str(RATE_ZLIB);
        let rate: Vec<f32> = rate_csv
            .lines()
            .skip(1)
            .map(|line| line.split_once(',').unwrap().1.parse().unwrap())
            .collect();
        drop(rate_csv);
        let quakes: Vec<_> = crate::asset_codec::inflate_zlib_str(CATALOG_ZLIB)
            .lines()
            .skip(1)
            .map(|line| {
                let v: Vec<_> = line.split(',').collect();
                Quake {
                    id: v[0].to_owned(),
                    time: v[1].parse().unwrap(),
                    lon: v[2].parse().unwrap(),
                    lat: v[3].parse().unwrap(),
                    depth: v[4].parse().unwrap(),
                    mag: v[5].parse().unwrap(),
                }
            })
            .collect();
        assert_eq!(cells.len(), COLS * ROWS);
        assert_eq!(rate.len(), NSTEPS + 1);
        Archive::ridgecrest(cells, rate, quakes)
    })
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Pick {
    Cell(usize),
    Time(usize),
    Event(usize),
    Day(usize),
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Ctrl {
    place: u8,
    catalog: bool,
    alternate: bool,
    frame: usize,
    cell: usize,
    day: usize,
    event: usize,
    tour: Option<u64>,
}
impl Default for Ctrl {
    fn default() -> Self {
        Self {
            place: 0,
            catalog: false,
            alternate: false,
            frame: 53,
            cell: MAX,
            day: 7,
            event: 117,
            tour: None,
        }
    }
}
impl Ctrl {
    fn archive(self) -> &'static Archive {
        archive::get(usize::from(self.place))
    }
    fn name(self) -> String {
        PLACES[usize::from(self.place)].name.to_ascii_uppercase()
    }
    pub(crate) fn locate(&mut self, index: usize) {
        let index = if index < PLACES.len() { index } else { 0 };
        if usize::from(self.place) == index {
            return;
        }
        *self = Self::default();
        if index > 0 {
            self.place = index as u8;
            let a = self.archive();
            self.frame = a.rate.iter().position(|&v| v == 1.).unwrap();
            self.cell = a.max_cell;
            self.event = a.max_quake;
        }
    }
    fn time(self) -> f32 {
        self.archive().seconds(self.frame)
    }
    fn time_label(self) -> String {
        if self.archive().spec.interval == 10 {
            format!("{:.2}", self.time())
        } else {
            format!("{:.1}", self.time())
        }
    }
    pub(crate) fn is_3d(self) -> bool {
        !self.catalog
    }
    fn resolved(mut self, tick: u64) -> Self {
        if let Some(start) = self.tour {
            let elapsed = tick.saturating_sub(start);
            if self.catalog {
                self.day = 1 + (self.day - 1 + (elapsed / 70 % 7) as usize) % 7;
                self.event = self.event.min(self.archive().n_until(self.day) - 1);
            } else {
                let a = self.archive();
                let frames = a.rate.len();
                let jump = (200 / a.spec.interval).max(1);
                self.frame = (self.frame + (elapsed / 3 % frames as u64) as usize * jump) % frames;
            }
        }
        self
    }
    pub fn set(&mut self, pick: Pick, tick: u64) {
        *self = self.resolved(tick);
        self.tour = None;
        match pick {
            Pick::Cell(i) => self.cell = i.min(self.archive().cells.len() - 1),
            Pick::Time(i) => self.frame = i.min(self.archive().steps()),
            Pick::Event(i) => self.event = i.min(self.archive().n_until(self.day) - 1),
            Pick::Day(i) => {
                self.day = i.clamp(1, 7);
                self.event = self.event.min(self.archive().n_until(self.day) - 1);
            }
        }
    }
    pub fn action(&mut self, op: WidgetOp, tick: u64) {
        *self = self.resolved(tick);
        let was_touring = self.tour.take().is_some();
        match op {
            WidgetOp::Tab(_) => {
                self.catalog = !self.catalog;
                self.alternate = false;
            }
            WidgetOp::Item(d) if self.catalog => self.set(
                Pick::Day(self.day.saturating_add_signed(d.into()).clamp(1, 7)),
                tick,
            ),
            WidgetOp::Item(d) => {
                let a = self.archive();
                self.frame = self
                    .frame
                    .saturating_add_signed(isize::from(d) * (1000 / a.spec.interval) as isize)
                    .min(a.steps());
            }
            WidgetOp::Zoom(d) if self.catalog => {
                self.event = self
                    .event
                    .saturating_add_signed(d.into())
                    .min(self.archive().n_until(self.day) - 1);
            }
            WidgetOp::Zoom(d) => {
                self.cell = self
                    .cell
                    .saturating_add_signed(d.into())
                    .min(self.archive().cells.len() - 1)
            }
            WidgetOp::View => self.alternate = !self.alternate,
            WidgetOp::Tour if !was_touring => self.tour = Some(tick),
            WidgetOp::Verb if self.catalog => {
                let a = self.archive();
                self.event = a.max_quake;
                self.day = self.day.max(a.quake_day(&a.quakes[self.event]));
            }
            WidgetOp::Verb => {
                let a = self.archive();
                self.cell = a.max_cell;
                // First published moment sample at or beyond onset.
                let onset = (a.cells[self.cell].onset * 10_000.).round() as usize;
                self.frame = onset.div_ceil(a.spec.interval * 10).min(a.steps());
            }
            _ => {}
        }
    }
}

#[derive(Clone, Copy)]
struct Pane(f32, f32, f32, f32);
impl Pane {
    fn pt(self, u: f32, v: f32) -> Pt {
        (
            self.0 + u * (self.2 - self.0),
            self.1 + v * (self.3 - self.1),
        )
    }
    fn hit(self, (x, y): Pt) -> Option<Pt> {
        ((self.0..self.2).contains(&x) && (self.1..self.3).contains(&y)).then_some((
            (x - self.0) / (self.2 - self.0),
            (y - self.1) / (self.3 - self.1),
        ))
    }
}
const PLOT: Pane = Pane(0.086, 0.773, 0.678, 0.923);
const MAP: Pane = Pane(0.125, 0.144, 0.652, 0.675);
const RAIL: Pane = Pane(0.700, 0.076, 0.969, 0.956);
const PLANE_O: Pt = (0.078, 0.174);
const PLANE_U: Pt = (0.519, 0.123);
const PLANE_V: Pt = (0.081, 0.382);
fn cam_key(cam: crate::input::OrbitCamera) -> u64 {
    let yaw = cam.yaw_off.clamp(-0.75, 0.75);
    let pitch = cam.pitch_off.clamp(-0.35, 0.42);
    let yq = ((yaw + 1.5) * 60.0).round() as u64;
    let pq = ((pitch + 1.0) * 60.0).round() as u64;
    (yq << 16) ^ pq
}
fn plane_basis(cam: crate::input::OrbitCamera) -> (Pt, Pt, Pt) {
    let yaw = cam.yaw_off.clamp(-0.75, 0.75);
    let pitch = cam.pitch_off.clamp(-0.35, 0.42);
    let (sy, cy) = yaw.sin_cos();
    let tilt = (1.0 + pitch * 0.55).clamp(0.68, 1.32);
    let rot = |(vx, vy): Pt| (vx * cy - vy * sy * 0.48, (vx * sy * 0.32 + vy * cy) * tilt);
    let u = rot(PLANE_U);
    let v = rot(PLANE_V);
    let cx = PLANE_O.0 + 0.5 * (PLANE_U.0 + PLANE_V.0);
    let cy0 = PLANE_O.1 + 0.5 * (PLANE_U.1 + PLANE_V.1);
    let o = (cx - 0.5 * (u.0 + v.0), cy0 - 0.5 * (u.1 + v.1));
    (o, u, v)
}
fn plane_cam(u: f32, v: f32, cam: crate::input::OrbitCamera) -> Pt {
    let (o, bu, bv) = plane_basis(cam);
    (o.0 + bu.0 * u + bv.0 * v, o.1 + bu.1 * u + bv.1 * v)
}
fn cell_quad(a: &Archive, i: usize, inset: f32, cam: crate::input::OrbitCamera) -> [Pt; 4] {
    let c = (i % a.spec.cols) as f32;
    let r = (i / a.spec.cols) as f32;
    let l = (c + inset) / a.spec.cols as f32;
    let t = (r + inset) / a.spec.rows as f32;
    let rr = (c + 1. - inset) / a.spec.cols as f32;
    let b = (r + 1. - inset) / a.spec.rows as f32;
    [
        plane_cam(l, t, cam),
        plane_cam(rr, t, cam),
        plane_cam(rr, b, cam),
        plane_cam(l, b, cam),
    ]
}
fn plane_pick_cam(a: &Archive, (x, y): Pt, cam: crate::input::OrbitCamera) -> Option<usize> {
    let (o, bu, bv) = plane_basis(cam);
    let (x, y) = (x - o.0, y - o.1);
    let det = bu.0 * bv.1 - bu.1 * bv.0;
    if det.abs() < 1e-6 {
        return None;
    }
    let u = (x * bv.1 - y * bv.0) / det;
    let v = (bu.0 * y - bu.1 * x) / det;
    ((0. ..1.).contains(&u) && (0. ..1.).contains(&v)).then_some(
        (v * a.spec.rows as f32) as usize * a.spec.cols + (u * a.spec.cols as f32) as usize,
    )
}
fn pixels(f: &PixelFb, p: Pt) -> Pt {
    (p.0 * f.w as f32, p.1 * f.h as f32)
}
fn line(f: &mut PixelFb, a: Pt, b: Pt, tint: Ink, alpha: f32) {
    f.line_aa(pixels(f, a), pixels(f, b), tint, 0.72, 2.8, alpha, false);
}
fn quad(f: &mut PixelFb, points: [Pt; 4], tint: Ink, alpha: f32) {
    let [a, b, c, d] = points.map(|p| pixels(f, p));
    f.fill_tri_over(a, b, c, tint, alpha);
    f.fill_tri_over(a, c, d, tint, alpha);
}
fn frame(f: &mut PixelFb, points: [Pt; 4], tint: Ink, alpha: f32) {
    for i in 0..4 {
        line(f, points[i], points[(i + 1) % 4], tint, alpha);
    }
}
fn box_points(p: Pane) -> [Pt; 4] {
    [p.pt(0., 0.), p.pt(1., 0.), p.pt(1., 1.), p.pt(0., 1.)]
}
fn blend(a: Ink, b: Ink, v: f32) -> Ink {
    std::array::from_fn(|i| {
        (f32::from(a[i]) + (f32::from(b[i]) - f32::from(a[i])) * v.clamp(0., 1.)) as u8
    })
}
fn heat(k: Inks, high: f32) -> Ink {
    if high < 0.48 {
        blend(k.deep, k.mid, high / 0.48)
    } else {
        blend(k.mid, k.amber, (high - 0.48) / 0.52)
    }
}
fn band(f: &mut PixelFb, p: Pane, steps: usize, k: Inks) {
    quad(f, box_points(p), k.bg_pane, 0.88);
    for i in 0..=steps {
        let u = i as f32 / steps as f32;
        line(
            f,
            p.pt(u, 0.),
            p.pt(u, 1.),
            k.cyan,
            if i % 2 == 0 { 0.33 } else { 0.16 },
        );
    }
    for v in [0., 0.5, 1.] {
        line(f, p.pt(0., v), p.pt(1., v), k.cyan, 0.24);
    }
}
fn model_static(f: &mut PixelFb, model: &Archive, k: Inks, cam: crate::input::OrbitCamera) {
    let [a, b, c, d] = [
        plane_cam(0., 0., cam),
        plane_cam(1., 0., cam),
        plane_cam(1., 1., cam),
        plane_cam(0., 1., cam),
    ];
    let shift = |(x, y): Pt| (x, y + 0.035);
    quad(f, [d, c, shift(c), shift(d)], k.slab_bot, 0.88);
    quad(f, [b, c, shift(c), shift(b)], k.slab_side, 0.83);
    quad(f, [a, b, c, d], k.slab_face, 0.96);
    frame(f, [a, b, c, d], k.cyan, 0.54);
    line(f, shift(d), shift(c), k.violet, 0.50);
    line(f, shift(b), shift(c), k.violet, 0.44);
    for depth in [0., 0.25, 0.5, 0.75, 1.] {
        let (x, y) = plane_cam(0., depth, cam);
        line(f, (x - 0.018, y), (x, y), k.cyan, 0.44);
    }
    band(f, PLOT, 10, k);
    // Keep each screen column's peak when 10 ms samples crowd together.
    // The time cursor always reads the full series.
    let pixels = ((PLOT.2 - PLOT.0) * f.w as f32).ceil() as usize;
    let stride = if model.spec.interval == 10 {
        model.rate.len().div_ceil(pixels.max(1))
    } else {
        1
    };
    let mut last = None;
    for (bucket, samples) in model.rate.chunks(stride).enumerate() {
        let (offset, value) = samples
            .iter()
            .enumerate()
            .max_by(|(_, a), (_, b)| a.total_cmp(b))
            .unwrap();
        let i = bucket * stride + offset;
        let u = i as f32 / model.steps() as f32;
        let t = PLOT.pt(u, 1. - value * 0.91);
        line(f, t, PLOT.pt(u, 1.), k.amber, 0.15 + value * 0.33);
        if let Some(p) = last {
            line(f, p, t, k.amber, 0.78);
        }
        last = Some(t);
    }
}
fn model_now(f: &mut PixelFb, c: Ctrl, k: Inks, cam: crate::input::OrbitCamera) {
    let a = c.archive();
    let time = c.time();
    for (i, s) in a.cells.iter().enumerate() {
        let ready = s.onset <= time + 0.0001;
        let ink = if !ready {
            k.pending
        } else if c.alternate {
            blend(k.amber, k.violet, (s.onset / a.max_onset).sqrt())
        } else {
            heat(k, (s.slip / a.max_slip).sqrt())
        };
        let q = cell_quad(a, i, 0.045, cam);
        quad(f, q, ink, if ready { 0.91 } else { 0.45 });
        if ready {
            line(f, q[0], q[1], ink, 0.75);
        }
    }
    frame(f, cell_quad(a, c.cell, 0.04, cam), k.cyan, 1.);
    let when = a.cells[c.cell].onset / a.duration();
    line(f, PLOT.pt(when, 0.), PLOT.pt(when, 1.), k.violet, 0.67);
    let u = c.frame as f32 / a.steps() as f32;
    line(f, PLOT.pt(u, 0.), PLOT.pt(u, 1.), k.cyan, 0.91);
    let (x, y) = pixels(f, PLOT.pt(u, 1. - a.rate[c.frame] * 0.91));
    f.ring_aa(x, y, 4., k.cyan, 1.1, 3., 1., false);
}
fn map_xy(a: &Archive, lon: f32, lat: f32) -> Pt {
    let [w, e, s, n] = a.spec.bounds;
    MAP.pt((lon - w) / (e - w), (n - lat) / (n - s))
}
fn fraction([low, high]: [f32; 2], v: f32) -> f32 {
    ((v - low) / (high - low)).clamp(0., 1.)
}
fn quake_color(a: &Archive, q: &Quake, alt: bool, k: Inks) -> Ink {
    if alt {
        blend(k.cyan, k.amber, fraction(a.magnitudes, q.mag))
    } else {
        blend(k.cyan, k.rose, fraction(a.depths, q.depth))
    }
}
fn catalog_static(f: &mut PixelFb, c: Ctrl, k: Inks) {
    let a = c.archive();
    band(f, MAP, 7, k);
    band(f, PLOT, 7, k);
    // 6 h bins (four per day) for the whole pinned window, dimmed beyond the selected day.
    let counts = a.counts;
    let peak = f32::from(*counts.iter().max().unwrap());
    for (i, n) in counts.into_iter().enumerate() {
        let u = (i as f32 + 0.13) / 28.;
        let v = (i as f32 + 0.87) / 28.;
        let t = 1. - f32::from(n) / peak * 0.89;
        quad(
            f,
            [PLOT.pt(u, t), PLOT.pt(v, t), PLOT.pt(v, 1.), PLOT.pt(u, 1.)],
            k.cyan,
            if i < c.day * 4 { 0.64 } else { 0.18 },
        );
    }
    for q in &a.quakes[..a.n_until(c.day)] {
        let (x, y) = pixels(f, map_xy(a, q.lon, q.lat));
        let strength = fraction(a.magnitudes, q.mag);
        f.ring_aa(
            x,
            y,
            1.15 + strength * 2.2,
            quake_color(a, q, c.alternate, k),
            0.9,
            2.,
            0.43 + strength * 0.52,
            false,
        );
    }
    let (x, y) = pixels(f, map_xy(a, a.spec.main[0], a.spec.main[1]));
    f.ring_aa(x, y, 7., k.amber, 1.1, 3., 0.95, false);
}
fn catalog_now(f: &mut PixelFb, c: Ctrl, k: Inks) {
    let a = c.archive();
    let q = &a.quakes[c.event];
    let p = map_xy(a, q.lon, q.lat);
    for (a, b) in [
        ((p.0 - 0.024, p.1), (p.0 + 0.024, p.1)),
        ((p.0, p.1 - 0.029), (p.0, p.1 + 0.029)),
    ] {
        line(f, a, b, k.mint, 0.7);
    }
    let (x, y) = pixels(f, p);
    f.ring_aa(x, y, 8., k.mint, 1., 3.8, 1., false);
    let u = c.day as f32 / 7.;
    line(f, PLOT.pt(u, 0.), PLOT.pt(u, 1.), k.cyan, 0.94);
    let when = q.time as f32 / (DAY as f32 * 7.);
    line(f, PLOT.pt(when, 0.), PLOT.pt(when, 1.), k.amber, 0.85);
}
fn draw(f: &mut PixelFb, c: Ctrl, cam: crate::input::OrbitCamera) {
    let pal = theme::pal();
    let k = Inks::from_pal(pal);
    let key = BackdropKey {
        tag: TAG,
        w: f.w as u16,
        h: f.h as u16,
        pal_hash: holo::palette_hash(pal),
        params: holo::sig_hash(&[
            u64::from(c.place),
            if c.catalog {
                1 + c.day as u64 * 2 + c.alternate as u64
            } else {
                cam_key(cam) << 8
            },
        ]),
    };
    cache::get_or_render(f, key, false, |f| {
        f.fill_bg(color_rgb(pal.night_bg));
        quad(f, box_points(RAIL), k.bg_pane, 0.84);
        for i in 0..7 {
            let v = 0.185 + i as f32 * 0.10;
            line(f, RAIL.pt(0.042, v), RAIL.pt(0.94, v), k.cyan, 0.14);
        }
        if c.catalog {
            catalog_static(f, c, k);
        } else {
            model_static(f, c.archive(), k, cam);
        }
        stage25d::draw_chamber_frame(f, color_rgb(pal.edge), color_rgb(pal.primary));
    });
    spectrum(f, c, k);
    if c.catalog {
        catalog_now(f, c, k);
    } else {
        model_now(f, c, k, cam);
    }
}

fn spectrum(f: &mut PixelFb, c: Ctrl, k: Inks) {
    let strip = Pane(0.715, 0.755, 0.951, 0.781);
    for i in 0..24 {
        let u = i as f32 / 24.;
        let v = (i + 1) as f32 / 24.;
        let tint = match (c.catalog, c.alternate) {
            (true, true) => blend(k.cyan, k.amber, u),
            (true, false) => blend(k.cyan, k.rose, u),
            (false, true) => blend(k.amber, k.violet, u.sqrt()),
            (false, false) => heat(k, u.sqrt()),
        };
        quad(
            f,
            [
                strip.pt(u, 0.),
                strip.pt(v, 0.),
                strip.pt(v, 1.),
                strip.pt(u, 1.),
            ],
            tint,
            0.86,
        );
    }
}

fn datetime(a: &Archive, q: &Quake) -> String {
    sgp4::chrono::DateTime::from_timestamp_millis(a.spec.origin + q.time)
        .unwrap()
        .format("%m-%d %H:%M:%S UTC")
        .to_string()
}
fn latitude(v: f32) -> String {
    format!("{:.3}{}", v.abs(), if v < 0. { "S" } else { "N" })
}
fn longitude(v: f32) -> String {
    format!("{:.3}{}", v.abs(), if v < 0. { "W" } else { "E" })
}
fn reading(c: Ctrl) -> [String; 5] {
    let data = c.archive();
    if c.catalog {
        let q = &data.quakes[c.event];
        [
            format!("{} / M{:.2}", q.id, q.mag),
            datetime(data, q),
            format!("DEPTH  {:+.2} km", q.depth),
            format!("{} {}", latitude(q.lat), longitude(q.lon)),
            format!("{} EVENTS / DAY {}", data.n_until(c.day), c.day),
        ]
    } else {
        let a = &data.cells[c.cell];
        [
            format!(
                "PATCH {:02}/{:02}",
                c.cell % data.spec.cols + 1,
                c.cell / data.spec.cols + 1
            ),
            format!("FINAL SLIP  {:.3} m", a.slip),
            format!("DEPTH       {:.3} km", a.depth),
            if data.spec.interval == 10 {
                format!("ONSET {:.2}s / RISE {:.1}s", a.onset, a.rise)
            } else {
                format!("ONSET {:>4.1}s / RISE {:.1}s", a.onset, a.rise)
            },
            format!(
                "RAKE {:.1}deg / {}",
                a.rake,
                if a.onset <= c.time() + 0.0001 {
                    "STARTED"
                } else {
                    "PENDING"
                }
            ),
        ]
    }
}
fn canvas(r: Rect) -> Option<Rect> {
    (r.width >= 90 && r.height >= 25).then(|| Rect::new(r.x, r.y + 2, r.width, r.height - 3))
}
fn label(buf: &mut Buffer, r: Rect, (x, y): Pt, s: &str, style: Style) {
    let dx = (x * f32::from(r.width)) as u16;
    write(
        buf,
        Rect::new(
            r.x + dx,
            r.y + (y * f32::from(r.height)) as u16,
            r.width - dx,
            1,
        ),
        s,
        style,
    );
}
fn catalog_labels(buf: &mut Buffer, a: Rect, c: Ctrl, start: f32) {
    label(
        buf,
        a,
        (0.125, 0.064),
        "01 / LAT-LON GRID  [N UP; STRETCHED]",
        bold(TEAL),
    );
    let data = c.archive();
    let [w, e, s, n] = data.spec.bounds;
    label(buf, a, (0.052, 0.143), &format!("{n}"), fg(MUTED));
    label(buf, a, (0.052, 0.654), &format!("{s}"), fg(MUTED));
    label(buf, a, (0.125, 0.678), &longitude(w), fg(MUTED));
    label(buf, a, (0.579, 0.678), &longitude(e), fg(MUTED));
    label(
        buf,
        a,
        (0.086, 0.722),
        &format!(
            "02 / EARTHQUAKES PER 6 HOURS  /  PEAK BIN: {}",
            data.counts.iter().max().unwrap()
        ),
        bold(TEAL),
    );
    label(buf, a, (start, 0.082), "COMCAT / WINDOW", bold(TEAL));
    let (scale_lbl, range_lbl) = if c.alternate {
        let [a, b] = data.magnitudes;
        ("COLOR: MAGNITUDE", format!("M{a:.1}  -  M{b:.1}"))
    } else {
        let [a, b] = data.depths;
        ("COLOR: DEPTH", format!("{a:.1}  -  {b:.1} km"))
    };
    label(buf, a, (start, 0.719), scale_lbl, fg(MUTED));
    label(buf, a, (start, 0.804), &range_lbl, fg(MUTED));
    label(
        buf,
        a,
        (start, 0.882),
        &format!("GOLD RING: M{:.1}", data.spec.magnitude),
        fg(MUTED),
    );
    for i in 0..=7 {
        label(
            buf,
            a,
            (PLOT.pt(i as f32 / 7., 0.).0, 0.934),
            &i.to_string(),
            fg(MUTED),
        );
    }
}

fn model_labels(buf: &mut Buffer, a: Rect, c: Ctrl, cam: crate::input::OrbitCamera, start: f32) {
    label(
        buf,
        a,
        (0.078, 0.064),
        "01 / INCLINED MODEL PLANE  [SCHEMATIC]",
        bold(TEAL),
    );
    let data = c.archive();
    let (left, right) = data.compass();
    label(
        buf,
        a,
        (0.079, 0.113),
        &format!("{left} / SHALLOW EDGE"),
        fg(MUTED),
    );
    label(buf, a, (0.588, 0.243), right, fg(MUTED));
    for i in 0..=4 {
        let t = format!("{:.0}", data.spec.width * i as f32 / 4.);
        let (x, y) = plane_cam(0., i as f32 / 4., cam);
        label(
            buf,
            a,
            ((x - 0.045).max(0.01), y.clamp(0.05, 0.68)),
            &t,
            fg(MUTED),
        );
    }
    label(buf, a, (0.071, 0.62), "DOWN DIP [km]", fg(MUTED));
    label(
        buf,
        a,
        (0.086, 0.722),
        "02 / RELATIVE MOMENT RATE",
        bold(TEAL),
    );
    label(
        buf,
        a,
        (start, 0.082),
        &format!("MODEL T+{} s", c.time_label()),
        bold(TEAL),
    );
    let (scale_lbl, range_lbl) = if c.alternate {
        ("COLOR: MODEL ONSET", format!("0  -  {} s", data.max_onset))
    } else {
        ("COLOR: FINAL SLIP", format!("0  -  {:.2} m", data.max_slip))
    };
    label(buf, a, (start, 0.715), scale_lbl, fg(MUTED));
    label(buf, a, (start, 0.804), &range_lbl, fg(MUTED));
    label(buf, a, (start, 0.881), "DIM: NOT YET STARTED", fg(MUTED));
    for i in 0..=5 {
        label(
            buf,
            a,
            (PLOT.pt(i as f32 / 5., 0.).0, 0.934),
            &format!("{}s", data.duration() * i as f32 / 5.),
            fg(MUTED),
        );
    }
    let patch = &data.cells[c.cell];
    label(
        buf,
        a,
        (start, 0.666),
        &format!("{} {}", latitude(patch.lat), longitude(patch.lon)),
        fg(MUTED),
    );
}

fn labels(buf: &mut Buffer, a: Rect, c: Ctrl, cam: crate::input::OrbitCamera) {
    let start = 0.715;
    if c.catalog {
        catalog_labels(buf, a, c, start);
    } else {
        model_labels(buf, a, c, cam, start);
    }
    for (i, t) in reading(c).iter().enumerate() {
        label(
            buf,
            a,
            (start, 0.223 + i as f32 * 0.089),
            t,
            bold(match i {
                1 => AMBER,
                2 => TEAL,
                _ => MINT,
            }),
        );
    }
}
fn compact(buf: &mut Buffer, r: Rect, c: Ctrl) {
    let head = if c.catalog {
        format!(
            " DAY {} / {} EARTHQUAKES",
            c.day,
            c.archive().n_until(c.day)
        )
    } else {
        format!(
            " MODEL T+{}s / FINAL SLIP, NOT FIELD OFFSET",
            c.time_label()
        )
    };
    if r.height > 3 {
        write(buf, row(r, 2), &head, fg(MUTED));
    }
    for (i, t) in reading(c).iter().enumerate() {
        if r.height > i as u16 + 4 {
            write(
                buf,
                row(r, i as u16 + 3),
                &format!(" {t}"),
                bold(if i == 1 { AMBER } else { MINT }),
            );
        }
    }
}
fn tile_labels(buf: &mut Buffer, area: Rect, c: Ctrl) {
    let rail = [0.714, 0.065, 0.968, 0.74];
    if c.catalog {
        let q = &c.archive().quakes[c.event];
        holo::grid::legend(
            buf,
            area,
            rail,
            &[
                ("DEPTH km", &format!("{:+.2}", q.depth)),
                ("LAT", &latitude(q.lat)),
                ("LON", &longitude(q.lon)),
            ],
        );
    } else {
        let cell = &c.archive().cells[c.cell];
        holo::grid::legend(
            buf,
            area,
            rail,
            &[
                ("DEPTH km", &format!("{:.3}", cell.depth)),
                ("ONSET", &format!("{:.1} s", cell.onset)),
                ("RISE", &format!("{:.1} s", cell.rise)),
            ],
        );
    }
}

pub(crate) fn render(buf: &mut Buffer, r: Rect, st: &SceneState) {
    let c = st
        .tracking
        .map(|x| x.ridgecrest)
        .unwrap_or_default()
        .resolved(st.tick);
    theme::fill(buf, row(r, 0), BAR);
    write(
        buf,
        row(r, 0),
        &format!(" {} RUPTURE REPLAY / USGS", c.name()),
        bold(TEAL),
    );
    let date = sgp4::chrono::DateTime::from_timestamp_millis(c.archive().spec.origin)
        .unwrap()
        .date_naive();
    let mode = if c.catalog {
        "FIRST WEEK / COMCAT M2.5+ / COVERAGE VARIES"
    } else {
        "FINITE FAULT / MODELED SUBSURFACE SLIP"
    };
    let lock = if c.tour.is_some() { "TOUR" } else { "LOCK" };
    write(
        buf,
        row(r, 1),
        &format!(" {date} UTC / {mode} / [{lock}]"),
        fg(MUTED),
    );
    let cam = st.camera;
    if let Some(plot) = holo::grid::Plot::instrument(r, st, canvas(r)) {
        let sig = holo::sig_hash(&[
            u64::from(TAG),
            u64::from(c.place),
            c.catalog as u64,
            c.alternate as u64,
            c.frame as u64,
            c.cell as u64,
            c.day as u64,
            c.event as u64,
            if c.catalog { 0 } else { cam_key(cam) },
            u64::from(holo::palette_hash(theme::pal())),
        ]);
        holo::grid::present(buf, plot.area, sig, |f| draw(f, c, cam));
        if let Some(info) = plot.summary {
            tile_labels(buf, plot.area, c);
            let lines = reading(c);
            let title = if c.catalog {
                lines[4].clone()
            } else {
                format!("MODEL T+{}s", c.time_label())
            };
            return holo::grid::readings(
                buf,
                info,
                [&format!("{title} / {}", c.name()), &lines[0], &lines[1]],
            );
        }
        labels(buf, plot.area, c, cam);
    } else {
        compact(buf, r, c);
    }
    if r.height >= 8 {
        write(
            buf,
            row(r, r.height - 1),
            if c.catalog {
                " A/D Model  W/S Day  +/- Event  V Depth/Mag  F Strongest  T Tour/Lock"
            } else {
                " A/D Catalog  W/S Time  +/- Patch  V Slip/Onset  F Peak  T Tour/Lock  Drag 3D"
            },
            fg(MUTED),
        );
    }
}
fn pick_normal(c: Ctrl, p: Pt, aspect: f32, cam: crate::input::OrbitCamera) -> Option<Pick> {
    if let Some((u, _)) = PLOT.hit(p) {
        return Some(if c.catalog {
            Pick::Day((u * 7.).floor() as usize + 1)
        } else {
            Pick::Time((u * c.archive().steps() as f32).round() as usize)
        });
    }
    if !c.catalog {
        return plane_pick_cam(c.archive(), p, cam).map(Pick::Cell);
    }
    MAP.hit(p)?;
    c.archive().quakes[..c.archive().n_until(c.day)]
        .iter()
        .enumerate()
        .map(|(i, q)| {
            let (x, y) = map_xy(c.archive(), q.lon, q.lat);
            (i, ((x - p.0) * aspect).hypot(y - p.1))
        })
        .min_by(|a, b| a.1.total_cmp(&b.1))
        .filter(|(_, d)| *d <= 0.038)
        .map(|(i, _)| Pick::Event(i))
}
pub(crate) fn pick(r: Rect, x: u16, y: u16, st: &SceneState) -> Option<Pick> {
    let a = holo::grid::bounds(r, st, canvas(r))?;
    if !a.contains((x, y).into()) {
        return None;
    }
    let w = f32::from(a.width);
    let h = f32::from(a.height);
    let p = (
        (f32::from(x - a.x) + 0.5) / w,
        (f32::from(y - a.y) + 0.5) / h,
    );
    let (pw, ph) = holo::grid::pixels(a);
    pick_normal(
        st.tracking
            .map(|x| x.ridgecrest)
            .unwrap_or_default()
            .resolved(st.tick),
        p,
        pw as f32 / ph as f32,
        st.camera,
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn archive_keeps_model_and_catalog_distinct() {
        let a = ridgecrest();
        assert_eq!(
            (a.cells.len(), a.rate.len(), a.quakes.len()),
            (336, 251, 1800)
        );
        assert_eq!(a.cells[MAX].slip, 2.5251);
        assert_eq!(a.cells[MAX].depth, 3.3355);
        assert!(
            a.cells
                .iter()
                .enumerate()
                .all(|(i, x)| i == MAX || x.slip < a.cells[MAX].slip)
        );
        assert_eq!(a.rate[53], 1.);
        assert!(a.quakes.iter().any(|q| q.depth < 0.));
        assert_eq!(a.quakes[a.max_quake].id, "ci38457687");
    }
    #[test]
    fn each_patch_and_time_strip_hit_test_use_shared_geometry() {
        let mut c = Ctrl::default();
        let cam = crate::input::OrbitCamera::default();
        let orbited = crate::input::OrbitCamera {
            yaw_off: 0.35,
            pitch_off: -0.18,
            ..Default::default()
        };
        for test_cam in [cam, orbited] {
            for i in 0..COLS * ROWS {
                assert_eq!(
                    plane_pick_cam(
                        ridgecrest(),
                        plane_cam(
                            ((i % COLS) as f32 + 0.5) / COLS as f32,
                            ((i / COLS) as f32 + 0.5) / ROWS as f32,
                            test_cam
                        ),
                        test_cam
                    ),
                    Some(i)
                );
            }
        }
        assert_eq!(
            pick_normal(c, PLOT.pt(0.4, 0.25), 1.5, cam),
            Some(Pick::Time(100))
        );
        c.action(WidgetOp::Verb, 5);
        assert_eq!((c.cell, c.frame), (MAX, 36));
        c.action(WidgetOp::Tour, 5);
        assert_eq!(c.resolved(35).frame, 46);
        c.set(Pick::Cell(1), 35);
        assert_eq!(c.resolved(10000).frame, 46);
        c.action(WidgetOp::Tab(1), 35);
        assert_eq!(
            pick_normal(c, PLOT.pt(0.58, 0.25), 1.5, cam),
            Some(Pick::Day(5))
        );
        let q = &ridgecrest().quakes[c.event];
        assert_eq!(
            pick_normal(c, map_xy(c.archive(), q.lon, q.lat), 1.5, cam),
            Some(Pick::Event(c.event))
        );
    }

    #[test]
    fn local_model_dimensions_and_catalog_windows_agree() {
        let mut counts = [0; 3];
        for (i, p) in PLACES.iter().enumerate() {
            let a = archive::get(i);
            let m = &a.spec;
            let [w, e, s, n] = m.bounds;
            let (lat, lon) = p.coordinates.unwrap();
            assert_eq!(m.main, [lon as f32, lat as f32]);
            assert_eq!(a.cells.len(), m.rows * m.cols);
            assert_eq!(a.n_until(7), a.quakes.len());
            assert!(a.n_until(1) > 0);
            assert!(a.quakes.windows(2).all(|q| q[0].time <= q[1].time));
            assert!(a.rate.iter().all(|v| (0.0..=1.).contains(v)));
            assert!(a.rate.contains(&1.));
            for q in &a.quakes {
                assert!((w..=e).contains(&q.lon) && (s..=n).contains(&q.lat));
                assert!(q.time > 0 && q.mag >= 2.5);
            }
            counts[0] += a.cells.len();
            counts[1] += a.rate.len();
            counts[2] += a.quakes.len();
        }
        assert_eq!(counts, [8739, 76402, 5288]);
    }

    #[test]
    fn model_and_catalog_controls_never_reuse_another_locations_indices() {
        let mut c = Ctrl::default();
        for i in 0..PLACES.len() {
            c.locate(i);
            let a = c.archive();
            assert_eq!(c.frame, a.rate.iter().position(|&v| v == 1.).unwrap());
            assert_eq!(c.cell, a.max_cell);
            c.action(WidgetOp::Verb, 0);
            assert!(a.cells[c.cell].onset <= c.time() + 0.0001);
            assert!(c.time() - a.cells[c.cell].onset < a.seconds(1));
            c.action(WidgetOp::Tab(1), 0);
            c.set(Pick::Day(1), 0);
            c.action(WidgetOp::Verb, 0);
            assert_eq!(c.event, a.max_quake);
            assert!(c.event < a.n_until(c.day));
            c.action(WidgetOp::Tour, 5);
            let live = c;
            c.locate(i);
            assert_eq!(c, live);
            for t in 0..7 {
                let current = c.resolved(5 + t * 70);
                assert!(current.event < a.n_until(current.day));
            }
        }
        c.locate(usize::MAX);
        assert_eq!(c, Ctrl::default());
    }

    #[test]
    fn all_rupture_grids_invert_and_clock_picks_respect_native_intervals() {
        let mut cam = crate::input::OrbitCamera::default();
        cam.drag(19, -6);
        let mut c = Ctrl::default();
        for i in 0..PLACES.len() {
            c.locate(i);
            let a = c.archive();
            for (j, cell) in a.cells.iter().enumerate() {
                assert!(cell.onset <= a.duration());
                let u = ((j % a.spec.cols) as f32 + 0.5) / a.spec.cols as f32;
                let v = ((j / a.spec.cols) as f32 + 0.5) / a.spec.rows as f32;
                assert_eq!(
                    pick_normal(c, plane_cam(u, v, cam), 1.5, cam),
                    Some(Pick::Cell(j))
                );
            }
            let u = c.frame as f32 / a.steps() as f32;
            assert_eq!(
                pick_normal(c, PLOT.pt(u, 0.4), 1.5, cam),
                Some(Pick::Time(c.frame))
            );
        }
    }

    #[test]
    fn representative_archives_render_both_views_at_all_sizes() {
        let snapshots = std::collections::BTreeMap::new();
        let mut tracking = crate::tracking::Tracking::default();
        for i in [0, 7, 12, 17, 23] {
            tracking.ridgecrest.locate(i);
            for _ in 0..2 {
                let c = tracking.ridgecrest;
                let mut sc = SceneState::demo_for_test(&snapshots, &tracking);
                for (width, height, ascii, tiled) in [
                    (80, 20, true, false),
                    (54, 13, false, true),
                    (98, 32, false, false),
                ] {
                    sc.ascii = ascii;
                    sc.tiled = tiled;
                    let r = Rect::new(3, 3, width, height);
                    holo::begin_frame(Default::default(), ascii, false, false);
                    let mut buf = Buffer::empty(r);
                    render(&mut buf, r, &sc);
                    let text: String = buf.content.iter().map(|cell| cell.symbol()).collect();
                    assert!(text.contains(&c.name()), "{} {r:?}", c.name());
                    assert!(text.contains(&reading(c)[0]));
                }
                tracking.ridgecrest.action(WidgetOp::Tab(1), 0);
            }
        }
        holo::begin_frame(Default::default(), false, false, false);
    }
}
