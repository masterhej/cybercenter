//! WASP-39b transmission spectroscopy. The two JWST reductions share one transit.
use crate::{
    holo::{
        self,
        cache::{self, BackdropKey},
        color_rgb,
        fb::PixelFb,
        stage25d::{self, Box3D, StageBox25, lerp_rgb as mix},
    },
    input::OrbitCamera,
    keymap::WidgetOp,
    palette::Palette,
    scenes::SceneState,
    theme::{self, bold, fg, row, write},
};
use ratatui::{
    buffer::Buffer,
    layout::Rect,
    style::{Color, Style},
};
use std::sync::OnceLock;

#[allow(dead_code)] // Entry point for the scene host.
pub(crate) const URL: &str = "https://doi.org/10.5281/zenodo.7709712";
const TAG: u16 = 1012;
const CSV: &[u8] = include_bytes!(concat!(
    env!("WORLDDATA_COMPRESSED_DIR"),
    "/wasp39-native-bins.csv.zlib"
));
const WATER: f64 = 1.4006;
const DOMAIN: Window = Window(1.125, 1.660);
const DEPTH: Window = Window(20_500., 22_250.);
const SHARED: &str = "JWST nirHiss + supreme-SPOON / SAME TRANSIT";
type Pt = (f32, f32);
type World = (f32, f32, f32);
type Ink = [u8; 3];

// Retain the CSV precision through selection, passband arithmetic and receipts.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Bin {
    wave: f64,
    half: f64,
    depth: f64,
    error: f64,
}

type Bins = [Vec<Bin>; 3];
type Archive = &'static Bins;

struct Series {
    name: &'static str,
    z: f32,
}
const SERIES: [Series; 3] = [
    Series {
        name: "nirHiss",
        z: 0.44,
    },
    Series {
        name: "supreme-SPOON",
        z: 0.,
    },
    Series {
        name: "WFC3 G141",
        z: -0.44,
    },
];

fn data() -> Archive {
    static DATA: OnceLock<Bins> = OnceLock::new();
    DATA.get_or_init(|| {
        let mut out: Bins = std::array::from_fn(|_| Vec::new());
        let csv = crate::asset_codec::inflate_zlib_str(CSV);
        for line in csv.lines().skip(1) {
            let mut fields = line.split(',');
            let key = fields.next().unwrap();
            let i = ["nirhiss", "spoon", "hubble"]
                .iter()
                .position(|s| *s == key)
                .unwrap();
            let [wave, half, depth, error] =
                std::array::from_fn(|_| fields.next().unwrap().parse::<f64>().unwrap());
            assert!(fields.next().is_none());
            assert!(
                [wave, half, depth, error]
                    .iter()
                    .all(|n| n.is_finite() && *n > 0.)
            );
            assert!(out[i].last().is_none_or(|prev| prev.wave < wave));
            out[i].push(Bin {
                wave,
                half,
                depth,
                error,
            });
        }
        assert_eq!(out.each_ref().map(Vec::len), [84, 86, 28]);
        out
    })
}

fn nearest(series: usize, wave: f64) -> usize {
    let bins = &data()[series];
    let i = bins.partition_point(|b| b.wave < wave);
    match i {
        0 => 0,
        i if i == bins.len() => i - 1,
        i if wave - bins[i - 1].wave <= bins[i].wave - wave => i - 1,
        i => i,
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct Window(f64, f64);
impl Window {
    fn unit(self, n: f64) -> f32 {
        ((n - self.0) / (self.1 - self.0)) as f32
    }
    fn physical(self, u: f32) -> f64 {
        self.0 + f64::from(u) * (self.1 - self.0)
    }
    fn contains(self, wave: f64) -> bool {
        (self.0..=self.1).contains(&wave)
    }
    fn centered(wave: f64) -> Self {
        let left = (wave - 0.057).clamp(DOMAIN.0, DOMAIN.1 - 0.114);
        Self(left, left + 0.114)
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum Pick {
    Bin(usize, usize),
    Series(usize),
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct Ctrl {
    series: usize,
    index: usize,
    window: Window,
    focus: bool,
    tour: Option<u64>,
}

impl Default for Ctrl {
    fn default() -> Self {
        Self {
            series: 0,
            index: nearest(0, WATER),
            window: DOMAIN,
            focus: false,
            tour: None,
        }
    }
}

impl Ctrl {
    fn chosen(self) -> Bin {
        data()[self.series][self.index]
    }
    fn nearby(self, series: usize) -> usize {
        nearest(series, self.chosen().wave)
    }
    fn visible(self, series: usize) -> bool {
        !self.focus || self.series == series
    }
    fn lock_bin(&mut self, series: usize, index: usize) {
        self.series = series.min(SERIES.len() - 1);
        self.index = index.min(data()[self.series].len() - 1);
        // Hold a zoom window fixed while scrubbing inside it.
        let b = self.chosen();
        if b.wave - b.half < self.window.0 || b.wave + b.half > self.window.1 {
            self.window = Window::centered(b.wave);
        }
    }
    fn resolved(mut self, tick: u64) -> Self {
        if let Some(start) = self.tour {
            let len = data()[self.series].len();
            let step = (tick.saturating_sub(start) / 12 % len as u64) as usize;
            self.lock_bin(self.series, (self.index + step) % len);
        }
        self
    }
    pub(crate) fn set(&mut self, pick: Pick, tick: u64) {
        *self = self.resolved(tick);
        self.tour = None;
        match pick {
            Pick::Bin(s, i) => self.lock_bin(s, i),
            Pick::Series(s) => {
                let s = s.min(SERIES.len() - 1);
                self.lock_bin(s, self.nearby(s));
            }
        }
    }
    #[allow(dead_code)] // Entry point for the scene host.
    pub(crate) fn action(&mut self, op: WidgetOp, tick: u64) {
        let c = self.resolved(tick);
        match op {
            WidgetOp::Tab(d) => self.set(
                Pick::Bin(c.series, c.index.saturating_add_signed(d.into())),
                tick,
            ),
            WidgetOp::Item(d) => self.set(
                Pick::Series((c.series as isize + isize::from(d)).rem_euclid(3) as usize),
                tick,
            ),
            WidgetOp::View => {
                self.window = if self.window == DOMAIN {
                    Window::centered(c.chosen().wave)
                } else {
                    DOMAIN
                }
            }
            WidgetOp::Verb => self.focus = !self.focus,
            WidgetOp::Tour => {
                *self = c;
                self.tour = self.tour.is_none().then_some(tick);
            }
            _ => {}
        }
    }
}

#[derive(Clone, Copy)]
struct Inks {
    night: Ink,
    grid: Ink,
    glass: Ink,
    marker: Ink,
    cursor: Ink,
    series: [Ink; 3],
}
impl Inks {
    fn from_pal(p: Palette) -> Self {
        let night = color_rgb(p.night_bg);
        let text = color_rgb(p.text);
        let secondary = color_rgb(p.secondary);
        Self {
            night,
            grid: mix(color_rgb(p.edge), secondary, 0.54),
            glass: mix(night, secondary, 0.18),
            marker: mix(secondary, text, 0.42),
            cursor: color_rgb(p.reticle),
            series: [
                mix(color_rgb(p.primary), text, 0.64),
                mix(secondary, night, 0.32),
                mix(color_rgb(p.warn), night, 0.20),
            ],
        }
    }
    fn style(self, s: usize) -> Style {
        let [r, g, b] = self.series[s];
        bold(Color::Rgb(r, g, b))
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
    fn hit(self, (x, y): Pt) -> bool {
        (self.0..=self.2).contains(&x) && (self.1..=self.3).contains(&y)
    }
    fn fill(self, f: &mut PixelFb, ink: Ink, alpha: f32) {
        let (x, y) = pixels(f, (self.0, self.1));
        let (r, b) = pixels(f, (self.2, self.3));
        f.fill_rect_over(
            x as usize,
            y as usize,
            (r - x).round() as usize,
            (b - y).round() as usize,
            ink,
            alpha,
        );
    }
}

const BENCH: Pane = Pane(0.026, 0.075, 0.596, 0.54);
const PLOT: Pane = Pane(0.083, 0.675, 0.594, 0.91);
const LENS: Pane = Pane(0.645, 0.09, 0.967, 0.322);
fn chip(s: usize) -> Pane {
    let top = 0.40 + s as f32 * 0.19;
    Pane(0.625, top, 0.986, top + 0.18)
}
fn pixels(f: &PixelFb, p: Pt) -> Pt {
    (p.0 * f.w as f32, p.1 * f.h as f32)
}
fn line(f: &mut PixelFb, a: Pt, b: Pt, ink: Ink, alpha: f32) {
    f.line_aa(pixels(f, a), pixels(f, b), ink, 0.52, 1.5, alpha, false);
}
fn quad(f: &mut PixelFb, q: [Pt; 4], ink: Ink, alpha: u32) {
    stage25d::fill_scan_quad(f, q.map(|p| pixels(f, p)), ink, alpha);
}
fn glyph(f: &mut PixelFb, p: Pt, s: usize, ink: Ink, alpha: f32, r: f32) {
    let (x, y) = pixels(f, p);
    let corners = match s {
        0 => [
            (x - r, y - r),
            (x + r, y - r),
            (x + r, y + r),
            (x - r, y + r),
        ],
        1 => [
            (x, y - r * 1.4),
            (x + r * 1.4, y),
            (x, y + r * 1.4),
            (x - r * 1.4, y),
        ],
        _ => {
            f.ring_aa(x, y, r * 1.24, ink, 0.60, 1.1, alpha, false);
            return;
        }
    };
    let [a, b, c, d] = corners;
    f.fill_tri_over(a, b, c, ink, alpha);
    f.fill_tri_over(a, c, d, ink, alpha);
}

// The same projected endpoints drive all three views and their hit tests.
#[derive(Clone, Copy)]
struct Cross {
    center: Pt,
    pass: [Pt; 2],
    full_pass: bool,
    sigma: [Pt; 2],
}
impl Cross {
    fn project(b: Bin, window: Window, pt: impl Fn(f32, f32) -> Pt) -> Self {
        let u = window.unit(b.wave);
        let v = DEPTH.unit(b.depth);
        Self {
            center: pt(u, v),
            pass: [-b.half, b.half].map(|d| pt(window.unit(b.wave + d).clamp(0., 1.), v)),
            full_pass: window.contains(b.wave - b.half) && window.contains(b.wave + b.half),
            sigma: [-b.error, b.error].map(|d| pt(u, DEPTH.unit(b.depth + d))),
        }
    }
    fn draw(self, f: &mut PixelFb, s: usize, ink: Ink, alpha: f32) {
        for (arm, full) in [(self.pass, self.full_pass), (self.sigma, true)] {
            let [a, b] = arm.map(|p| pixels(f, p));
            f.line_aa(a, b, ink, 0.52, 1.5, alpha, false);
            // Resolve the endpoints in the magnifier and wider zoom views.
            // Skip caps on crowded crosses to keep adjacent bins separate.
            let span = distance(a, b);
            if full && span >= 9. {
                let scale = (span * 0.12).min(2.5) / span;
                let dx = (a.1 - b.1) * scale;
                let dy = (b.0 - a.0) * scale;
                for (x, y) in [a, b] {
                    f.line_aa(
                        (x - dx, y - dy),
                        (x + dx, y + dy),
                        ink,
                        0.5,
                        0.8,
                        alpha,
                        false,
                    );
                }
            }
        }
        let r = (f.w as f32 * 0.0017).clamp(0.53, 2.15);
        glyph(f, self.center, s, ink, alpha, r);
    }
    fn select(self, f: &mut PixelFb, s: usize, k: Inks) {
        let (x, y) = pixels(f, self.center);
        let r = (f.w as f32 * 0.006).clamp(1.6, 7.);
        f.dot_glow(x, y, k.cursor, r * 0.35, r * 1.9, 0.5, false);
        f.ring_aa(x, y, r, k.cursor, 0.78, 2.6, 0.96, false);
        self.draw(f, s, k.series[s], 1.);
    }
}

fn angles(cam: OrbitCamera) -> (i32, i32) {
    let yaw = ((cam.yaw_off - 0.31) * 96.).round() as i32;
    let pitch = ((cam.pitch_off + 0.46) * 96.).round() as i32;
    (yaw.clamp(-103, 103), pitch.clamp(16, 99))
}

const BOX: Box3D = Box3D::new(-1.36, 1.36, -0.04, 0.94, -0.52, 0.52);
#[derive(Clone, Copy)]
struct Bench {
    stage: StageBox25,
    bounds: Pane,
}
impl Bench {
    fn new(cam: OrbitCamera) -> Self {
        let (yaw, pitch) = angles(cam);
        // Normalize the fitted box to the pane so Kitty and cell picks agree
        // even when the terminal changes pixel aspect or hits the GPU cap.
        let stage = StageBox25::fit(
            yaw as f32 / 96.,
            pitch as f32 / 96.,
            8.,
            BOX,
            [0.; 4],
            1000.,
            600.,
        );
        let mut bounds = Pane(f32::MAX, f32::MAX, f32::MIN, f32::MIN);
        for corner in BOX.corners() {
            let ((x, y), _) = stage.pt(corner);
            bounds.0 = bounds.0.min(x);
            bounds.1 = bounds.1.min(y);
            bounds.2 = bounds.2.max(x);
            bounds.3 = bounds.3.max(y);
        }
        Self { stage, bounds }
    }
    fn pt(self, p: World) -> Pt {
        let ((x, y), _) = self.stage.pt(p);
        let Pane(l, t, r, b) = self.bounds;
        BENCH.pt((x - l) / (r - l), (y - t) / (b - t))
    }
    fn point(self, u: f32, v: f32, z: f32) -> Pt {
        self.pt(((u - 0.5) * 2.60, 0.065 + 0.84 * v, z))
    }
    fn cross(self, b: Bin, w: Window, s: usize) -> Cross {
        Cross::project(b, w, |u, v| self.point(u, v, SERIES[s].z))
    }
    fn floor(self, f: &mut PixelFb, k: Inks) {
        let slab = Box3D { y1: 0., ..BOX }.corners().map(|p| self.pt(p));
        for face in [
            [0, 1, 5, 4],
            [1, 2, 6, 5],
            [2, 3, 7, 6],
            [3, 0, 4, 7],
            [4, 5, 6, 7],
        ] {
            quad(f, face.map(|i| slab[i]), k.glass, 158);
        }
        for i in 0..=12 {
            let x = (i as f32 / 12. - 0.5) * 2.60;
            line(
                f,
                self.pt((x, 0., -0.52)),
                self.pt((x, 0., 0.52)),
                k.grid,
                0.29,
            );
        }
        for z in [-0.52, -0.22, 0.22, 0.52] {
            line(
                f,
                self.pt((-1.36, 0., z)),
                self.pt((1.36, 0., z)),
                k.grid,
                0.39,
            );
        }
        // The paired end bridges join only the two reductions of the JWST transit.
        for x in [-1.30, 1.30] {
            let a = self.pt((x, 0., 0.));
            let b = self.pt((x, 0., 0.44));
            line(f, a, b, k.marker, 0.9);
            for z in [0., 0.44] {
                line(
                    f,
                    self.pt((x, 0., z)),
                    self.pt((x, 0.065, z)),
                    k.marker,
                    0.9,
                );
            }
        }
    }
    fn curtain(self, f: &mut PixelFb, w: Window, k: Inks) {
        if !w.contains(WATER) {
            return;
        }
        let x = (w.unit(WATER) - 0.5) * 2.60;
        let edge = |y| [-0.51, 0.51].map(|z| self.pt((x, y, z)));
        let [a, b] = edge(0.);
        let [d, c] = edge(0.94);
        quad(f, [a, b, c, d], k.marker, 33);
        for (p, q) in [(a, b), (b, c), (c, d), (d, a)] {
            line(f, p, q, k.marker, 0.62);
        }
        for i in 1..8 {
            let [p, q] = edge(i as f32 * 0.1175);
            line(f, p, q, k.marker, 0.13);
        }
    }
    fn rail(self, f: &mut PixelFb, c: Ctrl, s: usize, k: Inks) {
        let z = SERIES[s].z;
        let ink = k.series[s];
        let gain = if c.visible(s) { 1. } else { 0.13 };
        let left = self.point(0., 0., z);
        let right = self.point(1., 0., z);
        line(f, left, right, ink, 0.79 * gain);
        for p in [left, right] {
            let (x, y) = pixels(f, p);
            f.dot_glow(x, y, ink, 1.2, 5., gain, false);
        }
        for &b in &data()[s] {
            if !c.window.contains(b.wave) {
                continue;
            }
            let cross = self.cross(b, c.window, s);
            let [l, r] = cross.pass;
            let base = |wave| self.point(c.window.unit(wave).clamp(0., 1.), 0., z);
            quad(
                f,
                [l, r, base(b.wave + b.half), base(b.wave - b.half)],
                ink,
                (gain * 20.) as u32,
            );
            cross.draw(f, s, ink, gain * 0.94);
        }
    }
    fn draw(self, f: &mut PixelFb, c: Ctrl, k: Inks) {
        self.floor(f, k);
        self.curtain(f, c.window, k);
        // With yaw and pitch inside a quadrant, increasing z is always nearer.
        for s in (0..3).rev() {
            self.rail(f, c, s, k);
        }
    }
}

#[derive(Clone, Copy)]
struct Chart {
    pane: Pane,
    window: Window,
}
impl Chart {
    fn spectrum(c: Ctrl) -> Self {
        Self {
            pane: PLOT,
            window: c.window,
        }
    }
    fn lens(c: Ctrl) -> Self {
        let bins = &data()[c.series];
        let first = bins[c.index.saturating_sub(6)];
        let last = bins[(c.index + 6).min(bins.len() - 1)];
        Self {
            pane: LENS,
            window: Window(first.wave - first.half, last.wave + last.half),
        }
    }
    fn cross(self, b: Bin) -> Cross {
        Cross::project(b, self.window, |u, v| self.pane.pt(u, 1. - v))
    }
    fn vertical(self, f: &mut PixelFb, wave: f64, ink: Ink, gain: f32) {
        let u = self.window.unit(wave);
        line(f, self.pane.pt(u, 0.), self.pane.pt(u, 1.), ink, gain);
    }
    fn axes(self, f: &mut PixelFb, k: Inks) {
        let p = self.pane;
        p.fill(f, k.glass, 0.42);
        for i in 0..=4 {
            let u = i as f32 / 4.;
            line(f, p.pt(u, 0.), p.pt(u, 1.), k.grid, 0.24);
        }
        for depth in [20500., 21000., 21500., 22000., 22250.] {
            let v = 1. - DEPTH.unit(depth);
            line(f, p.pt(0., v), p.pt(1., v), k.grid, 0.34);
        }
        if self.window.contains(WATER) {
            let u = self.window.unit(WATER);
            for i in 0..7 {
                let v = i as f32 / 7.;
                line(f, p.pt(u, v), p.pt(u, v + 0.08), k.marker, 0.75);
            }
        }
    }
    fn series(self, f: &mut PixelFb, s: usize, k: Inks, gain: f32) {
        for &b in &data()[s] {
            if self.window.contains(b.wave) {
                self.cross(b).draw(f, s, k.series[s], gain);
            }
        }
    }
    fn cursor(self, f: &mut PixelFb, c: Ctrl, k: Inks) {
        self.vertical(f, c.chosen().wave, k.cursor, 0.58);
        self.cross(c.chosen()).select(f, c.series, k);
    }
}

fn backdrop(f: &mut PixelFb, bench: Bench, c: Ctrl, k: Inks) {
    f.fill_bg(k.night);
    stage25d::draw_chamber_frame(f, k.grid, k.marker);
    line(f, (0.611, 0.03), (0.611, 0.97), k.grid, 0.48);
    line(f, (0.023, 0.56), (0.598, 0.56), k.grid, 0.45);
    bench.draw(f, c, k);
    let plot = Chart::spectrum(c);
    plot.axes(f, k);
    for s in (0..3).rev() {
        if c.visible(s) {
            plot.series(f, s, k, if c.focus { 1. } else { 0.74 });
        }
    }
}

fn overlay(f: &mut PixelFb, bench: Bench, c: Ctrl, k: Inks) {
    let b = c.chosen();
    let foot = bench.point(c.window.unit(b.wave), 0., SERIES[c.series].z);
    let cross = bench.cross(b, c.window, c.series);
    line(f, foot, cross.center, k.cursor, 0.77);
    cross.select(f, c.series, k);
    Chart::spectrum(c).cursor(f, c, k);
    let lens = Chart::lens(c);
    lens.axes(f, k);
    lens.series(f, c.series, k, 1.);
    lens.cursor(f, c, k);
    for (s, ink) in k.series.into_iter().enumerate() {
        let p = chip(s);
        let active = c.series == s;
        p.fill(f, ink, if active { 0.17 } else { 0.052 });
        line(
            f,
            p.pt(0., 0.),
            p.pt(0., 1.),
            ink,
            if active { 1. } else { 0.45 },
        );
        glyph(
            f,
            p.pt(0.055, 0.155),
            s,
            ink,
            1.,
            (f.w as f32 * 0.005).clamp(0.8, 4.),
        );
    }
}

fn params(c: Ctrl, cam: OrbitCamera) -> u64 {
    let (yaw, pitch) = angles(cam);
    let lane = if c.focus { c.series + 1 } else { 0 };
    holo::sig_hash(&[
        (yaw + 128) as u64,
        pitch as u64,
        c.window.0.to_bits(),
        c.window.1.to_bits(),
        lane as u64,
    ])
}
fn draw(f: &mut PixelFb, c: Ctrl, cam: OrbitCamera) {
    let k = Inks::from_pal(theme::pal());
    let bench = Bench::new(cam);
    let key = BackdropKey {
        tag: TAG,
        w: f.w as u16,
        h: f.h as u16,
        pal_hash: holo::palette_hash(theme::pal()),
        params: params(c, cam),
    };
    cache::get_or_render(f, key, cam.moving(), |f| backdrop(f, bench, c, k));
    overlay(f, bench, c, k);
}

fn canvas(r: Rect) -> Option<Rect> {
    (r.width >= 88 && r.height >= 25).then(|| Rect::new(r.x, r.y + 3, r.width, r.height - 4))
}
fn state(st: &SceneState) -> Ctrl {
    st.tracking
        .map(|t| t.wasp39)
        .unwrap_or_default()
        .resolved(st.tick)
}
fn label(buf: &mut Buffer, a: Rect, (x, y): Pt, text: &str, style: Style) {
    let dx = (x * f32::from(a.width)) as u16;
    let dy = (y * f32::from(a.height)) as u16;
    write(
        buf,
        Rect::new(a.x + dx, a.y + dy, a.width - dx, 1),
        text,
        style,
    );
}
fn wavelength(b: Bin) -> String {
    format!("{:.8} +/- {:.8} um", b.wave, b.half)
}
fn depth(b: Bin) -> String {
    format!("{:.6} +/- {:.6} ppm", b.depth, b.error)
}
fn name(s: usize, i: usize) -> String {
    format!("{}  {:02}/{}", SERIES[s].name, i + 1, data()[s].len())
}
fn receipts(buf: &mut Buffer, a: Rect, c: Ctrl) {
    let k = Inks::from_pal(theme::pal());
    for s in 0..3 {
        let i = c.nearby(s);
        let b = data()[s][i];
        let p = chip(s);
        let style = if s == c.series {
            bold(theme::pal().text)
        } else {
            fg(theme::pal().text)
        };
        // Leave at least half a cell above the title so its cell center
        // stays inside the chip even on the shortest graphical canvas.
        label(buf, a, p.pt(0.112, 0.155), &name(s, i), k.style(s));
        label(buf, a, p.pt(0.025, 0.45), &wavelength(b), style);
        label(buf, a, p.pt(0.025, 0.745), &depth(b), style);
    }
}
fn labels(buf: &mut Buffer, a: Rect, c: Ctrl) {
    let p = theme::pal();
    let accent = bold(p.secondary);
    let muted = fg(p.muted);
    label(buf, a, (0.026, 0.016), "01 / OPTICAL BENCH", accent);
    if c.window.contains(WATER) {
        label(buf, a, (0.276, 0.016), "1.4006 um H2O BAND REF", fg(p.text));
    }
    label(
        buf,
        a,
        (0.026, 0.58),
        "02 / TRANSIT DEPTH (ppm)   WAVELENGTH (um)",
        accent,
    );
    for d in [21000., 21500., 22000.] {
        let y = PLOT.pt(0., 1. - DEPTH.unit(d)).1;
        label(buf, a, (0.014, y), &format!("{d:.0}"), muted);
    }
    for i in 0..=4 {
        let u = i as f32 / 4.;
        let x = PLOT.pt(u, 1.).0 - 0.035;
        label(
            buf,
            a,
            (x, 0.938),
            &format!("{:.3}", c.window.physical(u)),
            muted,
        );
    }
    label(buf, a, (0.638, 0.016), "03 / NATIVE BINS  +/-6", accent);
    let lens = Chart::lens(c);
    label(
        buf,
        a,
        (0.635, 0.345),
        &format!("{:.5} - {:.5} um", lens.window.0, lens.window.1),
        muted,
    );
    receipts(buf, a, c);
}

fn panel(buf: &mut Buffer, a: Rect, c: Ctrl, cam: OrbitCamera) {
    let p = theme::pal();
    let rgb = |color| {
        let [r, g, b] = color_rgb(color);
        u64::from(u32::from_be_bytes([0, r, g, b]))
    };
    let sig = holo::sig_hash(&[
        u64::from(TAG),
        params(c, cam),
        c.series as u64,
        c.index as u64,
        u64::from(c.focus),
        u64::from(c.tour.is_some()),
        c.tour.unwrap_or_default(),
        u64::from(holo::palette_hash(p)),
        rgb(p.reticle),
        rgb(p.muted),
    ]);
    holo::grid::present(buf, a, sig, |f| draw(f, c, cam));
}

fn status(c: Ctrl) -> String {
    let zoom = if c.window == DOMAIN { "FULL" } else { "ZOOM" };
    let mode = if c.focus { "LANE FOCUS" } else { "OVERLAY" };
    let lock = if c.tour.is_some() { "TOUR" } else { "LOCK" };
    format!("{mode} / {zoom} / {lock}")
}
const HELP: &str = " A/D Bin   W/S Series   V Zoom   F Overlay/Focus   T Tour/Lock   Drag Orbit";

// All receipt strings are ASCII. Wrap at spaces first so a narrow terminal
// never silently drops the last digits of a measurement at the right edge.
fn receipt_line(buf: &mut Buffer, r: Rect, y: &mut u16, mut s: &str, style: Style) {
    let width = usize::from(r.width);
    while !s.is_empty() && *y < r.height {
        let end = if s.len() <= width {
            s.len()
        } else {
            s[..=width].rfind(' ').unwrap_or(width)
        };
        write(buf, row(r, *y), &s[..end], style);
        *y += 1;
        s = s[end..].trim_start();
    }
}

fn compact(buf: &mut Buffer, r: Rect, c: Ctrl) {
    let p = theme::pal();
    let b = c.chosen();
    let mut y = 0;
    let mut put = |s: &str, style| receipt_line(buf, r, &mut y, s, style);
    let title = match r.width {
        0..=13 => "WASP-39b".to_owned(),
        14..=30 => name(c.series, c.index),
        _ => format!("WASP-39b / {}", name(c.series, c.index)),
    };
    put(&title, bold(p.primary));
    put(&wavelength(b), fg(p.text));
    put(&depth(b), fg(p.text));
    if r.width < 58 {
        put("JWST nirHiss + supreme-SPOON", bold(p.secondary));
        put("SAME TRANSIT", bold(p.secondary));
    } else {
        put(SHARED, bold(p.secondary));
    }
    put(&status(c), fg(p.muted));
    put("A/D Bin  W/S Series  V Zoom", fg(p.muted));
    put("F Overlay/Focus  T Tour/Lock", fg(p.muted));
    put("1.4006 um H2O BAND REF", fg(p.muted));
}
#[allow(dead_code)] // Entry point for the scene host.
pub(crate) fn render(buf: &mut Buffer, r: Rect, st: &SceneState) {
    if r.is_empty() {
        return;
    }
    let c = state(st);
    if let Some((info, area)) = holo::grid::compact(r, st, canvas(r)) {
        compact(buf, info, c);
        panel(buf, area, c, st.camera);
        let pal = theme::pal();
        for s in 0..SERIES.len() {
            let p = chip(s);
            let i = c.nearby(s);
            let text = format!("{:.0} ppm", data()[s][i].depth);
            holo::grid::tag(
                buf,
                area,
                [p.0 + 0.02, p.pt(0., 0.5).1, p.2],
                &text,
                if s == c.series {
                    pal.primary
                } else {
                    pal.muted
                },
            );
        }
        return;
    }
    let Some(a) = canvas(r).filter(|_| holo::grid::graphical(st)) else {
        compact(buf, r, c);
        return;
    };
    let p = theme::pal();
    theme::fill(buf, row(r, 0), p.bar);
    write(
        buf,
        row(r, 0),
        &format!(
            " WASP-39b TRANSMISSION DESK   /   HUBBLE + WEBB     {}",
            status(c)
        ),
        bold(p.primary),
    );
    write(
        buf,
        row(r, 1),
        &format!(" {SHARED}    /    HST WFC3 G141    /    NEAREST NATIVE BINS"),
        fg(p.secondary),
    );
    let b = c.chosen();
    write(
        buf,
        row(r, 2),
        &format!(
            " {}  {}  {}",
            name(c.series, c.index),
            wavelength(b),
            depth(b)
        ),
        bold(p.text),
    );
    panel(buf, a, c, st.camera);
    labels(buf, a, c);
    write(buf, row(r, r.height - 1), HELP, fg(p.muted));
}

fn distance(a: Pt, b: Pt) -> f32 {
    (a.0 - b.0).hypot(a.1 - b.1)
}
fn arm_distance(p: Pt, [a, b]: [Pt; 2]) -> f32 {
    let (dx, dy) = (b.0 - a.0, b.1 - a.1);
    let u = (((p.0 - a.0) * dx + (p.1 - a.1) * dy) / (dx * dx + dy * dy).max(f32::EPSILON))
        .clamp(0., 1.);
    distance(p, (a.0 + dx * u, a.1 + dy * u))
}
// Distances in terminal cells. Prefer the nearer glyph when whiskers overlap.
fn score(a: Rect, p: Pt, cross: Cross) -> f32 {
    let cell = |(x, y): Pt| (x * f32::from(a.width), y * f32::from(a.height));
    let p = cell(p);
    let arms = arm_distance(p, cross.pass.map(cell)).min(arm_distance(p, cross.sigma.map(cell)));
    arms + 0.18 * distance(p, cell(cross.center)).min(2.)
}
fn closest(
    a: Rect,
    p: Pt,
    c: Ctrl,
    w: Window,
    project: impl Fn(usize, Bin) -> Cross,
) -> Option<Pick> {
    let mut best = None;
    let mut limit = 1.05;
    for s in 0..3 {
        if !c.visible(s) {
            continue;
        }
        for (i, &b) in data()[s].iter().enumerate() {
            if !w.contains(b.wave) {
                continue;
            }
            let d = score(a, p, project(s, b));
            if d < limit {
                limit = d;
                best = Some(Pick::Bin(s, i));
            }
        }
    }
    best
}
fn chart_pick(a: Rect, p: Pt, c: Ctrl, chart: Chart) -> Option<Pick> {
    closest(a, p, c, chart.window, |_, b| chart.cross(b)).or_else(|| {
        let Pane(l, _, r, _) = chart.pane;
        let wave = chart.window.physical((p.0 - l) / (r - l));
        let i = nearest(c.series, wave);
        chart
            .window
            .contains(data()[c.series][i].wave)
            .then_some(Pick::Bin(c.series, i))
    })
}
fn pick_at(a: Rect, p: Pt, c: Ctrl, cam: OrbitCamera) -> Option<Pick> {
    if let Some(s) = (0..3).find(|&s| chip(s).hit(p)) {
        return Some(Pick::Series(s));
    }
    if LENS.hit(p) {
        return chart_pick(a, p, Ctrl { focus: true, ..c }, Chart::lens(c));
    }
    if PLOT.hit(p) {
        return chart_pick(a, p, c, Chart::spectrum(c));
    }
    if BENCH.hit(p) {
        let bench = Bench::new(cam);
        return closest(a, p, c, c.window, |s, b| bench.cross(b, c.window, s));
    }
    None
}
#[allow(dead_code)] // Entry point for the scene host.
pub(crate) fn pick(r: Rect, x: u16, y: u16, st: &SceneState) -> Option<Pick> {
    let a = holo::grid::bounds(r, st, canvas(r))?;
    if !a.contains((x, y).into()) {
        return None;
    }
    let p = (
        (f32::from(x - a.x) + 0.5) / f32::from(a.width),
        (f32::from(y - a.y) + 0.5) / f32::from(a.height),
    );
    pick_at(a, p, state(st), st.camera)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::holo::kitty;
    use crate::{palette::ThemeId, tracking::Tracking};
    use std::collections::{BTreeMap, HashSet};

    #[test]
    fn all_native_bins_round_trip_at_archive_precision() {
        assert!(URL.ends_with("7709712"));
        assert_eq!(data().each_ref().map(Vec::len), [84, 86, 28]);
        let mut rows = String::new();
        for (key, bins) in ["nirhiss", "spoon", "hubble"].into_iter().zip(data()) {
            for b in bins {
                assert!(DEPTH.contains(b.depth - b.error) && DEPTH.contains(b.depth + b.error));
                assert!(DOMAIN.contains(b.wave - b.half) && DOMAIN.contains(b.wave + b.half));
                rows.push_str(&format!(
                    "{key},{:.8},{:.8},{:.6},{:.6}\n",
                    b.wave, b.half, b.depth, b.error
                ));
            }
        }
        let csv = crate::asset_codec::inflate_zlib_str(CSV);
        assert_eq!(rows.trim(), csv.split_once('\n').unwrap().1.trim());
        let c = Ctrl::default();
        assert_eq!(
            [0, 1, 2].map(|s| data()[s][c.nearby(s)].wave),
            [1.40062097, 1.40004784, 1.40067020]
        );
        assert_eq!(wavelength(c.chosen()), "1.40062097 +/- 0.00290619 um");
        assert_eq!(depth(c.chosen()), "21729.174821 +/- 55.508722 ppm");
    }

    #[test]
    fn native_cross_endpoints_preserve_both_uncertainties() {
        let chart = Chart::spectrum(Ctrl::default());
        for &b in data().iter().flatten() {
            let cross = chart.cross(b);
            assert!(cross.full_pass);
            for (i, sign) in [-1., 1.].into_iter().enumerate() {
                let (x, y) = cross.pass[i];
                assert_eq!(y, cross.center.1);
                let wave = DOMAIN.physical((x - PLOT.0) / (PLOT.2 - PLOT.0));
                assert!((wave - b.wave - sign * b.half).abs() < 1e-6);
                let (x, y) = cross.sigma[i];
                assert_eq!(x, cross.center.0);
                let depth = DEPTH.physical((PLOT.3 - y) / (PLOT.3 - PLOT.1));
                assert!((depth - b.depth - sign * b.error).abs() < 0.001);
            }
        }
    }

    #[test]
    fn navigation_changes_native_selection_without_invalidating_fixed_bench() {
        let mut c = Ctrl::default();
        let cam = OrbitCamera::default();
        let key = params(c, cam);
        c.action(WidgetOp::Tab(1), 0);
        assert_eq!(c.chosen().wave, 1.40643457);
        c.action(WidgetOp::Item(1), 0);
        assert_eq!(c.chosen().wave, 1.40586120);
        assert_eq!(params(c, cam), key);
        c.action(WidgetOp::View, 0);
        let zoom = params(c, cam);
        assert_ne!(zoom, key);
        c.action(WidgetOp::Tab(-1), 0);
        assert_eq!(params(c, cam), zoom);
        c.action(WidgetOp::Verb, 0);
        assert_ne!(params(c, cam), zoom);
        assert!(c.visible(1) && !c.visible(0));
        c.action(WidgetOp::Tour, 90);
        assert_eq!(c.resolved(125).index, c.index + 2);
        c.set(Pick::Series(2), 125);
        assert!(c.tour.is_none());
        assert_eq!(c.chosen().wave, 1.41935020);
        c.set(Pick::Bin(2, usize::MAX), 125);
        assert!(c.window.contains(c.chosen().wave));
        assert_eq!(c.index, 27);
        c.action(WidgetOp::View, 125);
        assert_eq!(c.window, DOMAIN);
    }

    #[test]
    fn orbit_moves_rails_and_keeps_all_native_centers_pickable() {
        let r = Rect::new(3, 2, 152, 44);
        let a = canvas(r).unwrap();
        let c = Ctrl::default();
        let initial = OrbitCamera::default();
        let mut cam = initial;
        cam.drag(17, 8);
        let bench = Bench::new(cam);
        assert_ne!(params(c, cam), params(c, initial));
        assert_ne!(
            bench.cross(c.chosen(), DOMAIN, 0).center,
            Bench::new(initial).cross(c.chosen(), DOMAIN, 0).center
        );
        for (s, bins) in data().iter().enumerate() {
            for (i, &b) in bins.iter().enumerate() {
                let p = bench.cross(b, DOMAIN, s).center;
                assert_eq!(pick_at(a, p, c, cam), Some(Pick::Bin(s, i)));
            }
        }
    }

    #[test]
    fn clicks_follow_camera_in_cells_and_link_the_charts() {
        holo::begin_frame(kitty::GpuCaps::default(), false, false, false);
        let snapshots = BTreeMap::new();
        let tracking = Tracking::default();
        let mut st = SceneState::demo_for_test(&snapshots, &tracking);
        let c = tracking.wasp39;
        let r = Rect::new(2, 1, 196, 56);
        let a = canvas(r).unwrap();
        st.camera.drag(27, 12);
        let click = |(x, y): Pt| {
            pick(
                r,
                a.x + (x * f32::from(a.width)) as u16,
                a.y + (y * f32::from(a.height)) as u16,
                &st,
            )
        };
        let bench = Bench::new(st.camera);
        for s in 0..3 {
            assert_eq!(click(chip(s).pt(0.5, 0.5)), Some(Pick::Series(s)));
        }
        let b = data()[2][3];
        assert_eq!(
            click(bench.cross(b, DOMAIN, 2).center),
            Some(Pick::Bin(2, 3))
        );
        let lens = Chart::lens(c);
        let bins = &data()[c.series];
        assert_eq!(
            bins.iter().filter(|b| lens.window.contains(b.wave)).count(),
            13
        );
        for i in [c.index - 6, c.index, c.index + 6] {
            assert_eq!(click(lens.cross(bins[i]).center), Some(Pick::Bin(0, i)));
        }
        let plot = Chart::spectrum(c);
        assert_eq!(
            click(plot.cross(data()[2][16]).center),
            Some(Pick::Bin(2, 16))
        );
        assert_eq!(pick(r, r.x, r.y, &st), None);
    }

    fn text(buf: &Buffer) -> String {
        buf.content.iter().map(|c| c.symbol()).collect()
    }
    #[test]
    fn chip_titles_are_clickable_across_canvas_heights() {
        let snapshots = BTreeMap::new();
        let tracking = Tracking::default();
        let st = SceneState::demo_for_test(&snapshots, &tracking);
        for height in 25..=60 {
            let r = Rect::new(2, 1, 88, height);
            let a = canvas(r).unwrap();
            let mut buf = Buffer::empty(a);
            receipts(&mut buf, a, tracking.wasp39);
            let out = text(&buf);
            for (s, series) in SERIES.iter().enumerate() {
                let pos = out.find(series.name).unwrap() as u16;
                let x = a.x + pos % a.width;
                let y = a.y + pos / a.width;
                assert_eq!(pick(r, x, y, &st), Some(Pick::Series(s)));
            }
        }
    }

    fn frame(r: Rect, st: &SceneState, caps: kitty::GpuCaps) -> Buffer {
        holo::begin_frame(caps, false, false, false);
        let mut buf = Buffer::empty(r);
        render(&mut buf, r, st);
        holo::skip_rects(|rects| assert_eq!(rects, &[canvas(r).unwrap()]));
        let out = text(&buf);
        assert!(out.contains(SHARED));
        for s in 0..3 {
            let b = data()[s][state(st).nearby(s)];
            assert!(out.contains(&wavelength(b)));
            assert!(out.contains(&depth(b)));
        }
        buf
    }
    #[test]
    fn five_distinct_kitty_and_halfblock_frames_register_the_canvas() {
        let snapshots = BTreeMap::new();
        let tracking = Tracking::default();
        let st = SceneState::demo_for_test(&snapshots, &tracking);
        let r = Rect::new(3, 2, 88, 25);
        let mut gpu = HashSet::new();
        let mut fallback = HashSet::new();
        for id in ThemeId::ALL {
            theme::with_palette(id.palette(), || {
                let k = Inks::from_pal(theme::pal());
                assert_separated(k);
                let buf = frame(r, &st, kitty::GpuCaps::default());
                let pixels: Vec<_> = buf
                    .content
                    .iter()
                    .filter(|cell| crate::holo::grid::is_graphic_cell(cell))
                    .map(|c| (c.fg, c.bg))
                    .collect();
                assert!(pixels.len() > 500);
                assert!(pixels.iter().any(|(a, b)| a != b));
                assert!(fallback.insert(pixels));
                let caps = kitty::GpuCaps {
                    mode: kitty::GpuMode::KittyDirect,
                    cell_w: 6,
                    cell_h: 12,
                };
                let buf = frame(r, &st, caps);
                assert!(!text(&buf).contains('▀'));
                let mut bytes = Vec::new();
                kitty::flush_pending(&mut bytes).unwrap();
                assert!(bytes.len() > 1000);
                assert!(gpu.insert(bytes));
            });
        }
        holo::begin_frame(kitty::GpuCaps::default(), false, false, false);
    }

    fn assert_separated(k: Inks) {
        let [bright, dim, middle] = k
            .series
            .map(|[r, g, b]| 0.2126 * f32::from(r) + 0.7152 * f32::from(g) + 0.0722 * f32::from(b));
        assert!(bright - middle > 20. && middle - dim > 20.);
    }

    #[test]
    fn monochrome_keeps_distinct_inks() {
        let mut p = theme::pal();
        p.primary = p.text;
        p.secondary = p.text;
        p.warn = p.text;
        assert_separated(Inks::from_pal(p));
    }

    #[test]
    fn narrow_receipts_wrap_without_losing_significant_digits() {
        let mut c = Ctrl::default();
        c.set(Pick::Bin(2, 26), 0);
        let b = c.chosen();
        for width in 10..=31 {
            let r = Rect::new(0, 0, width, 24);
            let mut buf = Buffer::empty(r);
            compact(&mut buf, r, c);
            let out = text(&buf).replace(' ', "");
            assert!(out.contains(&wavelength(b).replace(' ', "")));
            assert!(out.contains(&depth(b).replace(' ', "")));
            assert!(out.contains("SAMETRANSIT"));
        }
    }

    #[test]
    fn compact_ascii_receipt_is_exact_and_safe_on_tiny_rects() {
        let snapshots = BTreeMap::new();
        let tracking = Tracking::default();
        let mut st = SceneState::demo_for_test(&snapshots, &tracking);
        for (w, h, ascii, reduced) in [
            (0, 0, false, false),
            (10, 5, false, false),
            (40, 8, false, false),
            (87, 30, false, false),
            (108, 24, false, false),
            (120, 32, true, false),
            (120, 32, false, true),
        ] {
            holo::begin_frame(kitty::GpuCaps::default(), ascii, reduced, false);
            st.ascii = ascii;
            st.reduced_color = reduced;
            let r = Rect::new(2, 1, w, h);
            let mut buf = Buffer::empty(r);
            render(&mut buf, r, &st);
            holo::skip_rects(|rects| assert!(rects.is_empty()));
            let out = text(&buf);
            assert!(out.is_ascii());
            assert_eq!(pick(r, 32, 11, &st), None);
            if w >= 40 {
                assert!(out.contains("SAME TRANSIT"));
                assert!(out.contains(&wavelength(state(&st).chosen())));
                assert!(out.contains(&depth(state(&st).chosen())));
            }
        }
        holo::begin_frame(kitty::GpuCaps::default(), false, false, false);
    }
}
