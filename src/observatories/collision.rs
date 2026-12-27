//! CERN CMS selected Run2010B dimuon archive. Vectors are lab-frame momentum,
//! not tracks or a detector reconstruction. Histogram uses the supplied mass.
use crate::{
    holo::{
        self,
        cache::{self, BackdropKey},
        color_rgb,
        fb::PixelFb,
        stage25d::{OrthoCam25, lerp_rgb},
    },
    input::OrbitCamera,
    keymap::WidgetOp,
    scenes::SceneState,
    theme::{self, MUTED, TEAL, bold, fg, row, write},
};
use ratatui::{buffer::Buffer, layout::Rect};
use std::sync::OnceLock;

use super::display::{self, inks, label as at, px as xy, rgb};
pub(super) const BANDS: (u16, u16) = (3, 2);
pub(super) const KEYS: crate::keymap::WidgetKeys =
    super::keys("Window", "Bin", "Pairs", "Example", Some("Peak"));
pub(super) const SOURCES: &[&str] = &[
    "CERN CMS OPEN DATA / RUN2010B / CC0 EDUCATION SAMPLE",
    URL,
    "Supplied pair masses. Schematic momentum vectors, not detector tracks or production rates.",
];

impl Ctrl {
    pub(super) fn is_3d(self) -> bool {
        true
    }
}

const URL: &str = "https://opendata.cern.ch/record/700";
const TAG: u16 = Ctrl::TAG;
const N: usize = 48;
const WINDOWS: [(&str, f32, f32); 4] = [
    ("OVERVIEW", 2., 110.),
    ("J/PSI REGION", 2., 4.4),
    ("UPSILON REGION", 8., 12.8),
    ("Z REGION", 60., 108.),
];
const FILTERS: [&str; 3] = ["ALL PAIRS", "OPPOSITE SIGNS", "OPP. SIGNS / BOTH GLOBAL"];
const EXAMPLES: [&str; 3] = ["BIN EXAMPLE", "NARROW EXAMPLE", "WIDE EXAMPLE"];
type Point = (f32, f32);
type Vec3 = (f32, f32, f32);
type Ink = [u8; 3];
const X0: f32 = 0.068;
const X1: f32 = 0.548;
const Y0: f32 = 0.27;
const Y1: f32 = 0.792;
const TAB_START: f32 = 0.068;
const TAB_W: f32 = 0.217;

#[derive(Clone, Copy)]
struct Muon {
    p: Vec3,
    energy: f32,
    pt: f32,
    charge: i8,
    global: bool,
}
#[derive(Clone, Copy)]
struct Event {
    run: u32,
    event: u64,
    mass: f32,
    pair: [Muon; 2],
}
impl Event {
    fn sum(self) -> Vec3 {
        let [a, b] = self.pair.map(|m| m.p);
        (a.0 + b.0, a.1 + b.1, a.2 + b.2)
    }
    fn angle(self) -> f32 {
        let [a, b] = self.pair.map(|m| m.p);
        ((a.0 * b.0 + a.1 * b.1 + a.2 * b.2) / norm(a) / norm(b))
            .clamp(-1., 1.)
            .acos()
            .to_degrees()
    }
}
fn norm((x, y, z): Vec3) -> f32 {
    x.hypot(y).hypot(z)
}
type Histogram = [[[u32; N]; 3]; 4];
struct Archive {
    bins: Histogram,
    examples: Vec<Option<Event>>,
}
fn index(v: usize, f: usize, b: usize, e: usize) -> usize {
    (((v * 3 + f) * N + b) * 3) + e
}
fn archive() -> &'static Archive {
    static A: OnceLock<Archive> = OnceLock::new();
    A.get_or_init(|| {
        let mut bins = [[[0; N]; 3]; 4];
        for (i, l) in archive_text!("collision/bins.csv").lines().enumerate() {
            let mut c = l.split(',');
            assert_eq!(c.next().unwrap().parse::<usize>().unwrap(), i / 3);
            assert_eq!(c.next().unwrap().parse::<usize>().unwrap(), i % 3);
            bins[i / 3][i % 3] = std::array::from_fn(|_| c.next().unwrap().parse().unwrap());
            assert!(c.next().is_none());
        }
        let decoded = crate::asset_codec::inflate_zlib_str(include_bytes!(concat!(
            env!("WORLDDATA_FIXTURES_DIR"),
            "/collision/examples.z"
        )));
        let mut examples = vec![None; 4 * 3 * N * 3];
        for line in decoded.lines() {
            let c: Vec<_> = line.split(',').collect();
            assert_eq!(c.len(), 25);
            let at = |i: usize| c[i].parse::<f32>().unwrap();
            let key = |i: usize| c[i].parse::<usize>().unwrap();
            let m = |i: usize| Muon {
                p: (at(i + 2), at(i + 3), at(i + 4)),
                energy: at(i + 1),
                pt: at(i + 5),
                charge: c[i + 8].parse().unwrap(),
                global: c[i] == "G",
            };
            let slot = index(key(0), key(1), key(2), key(3));
            assert!(
                examples[slot]
                    .replace(Event {
                        run: c[4].parse().unwrap(),
                        event: c[5].parse().unwrap(),
                        mass: at(24),
                        pair: [m(6), m(15)],
                    })
                    .is_none()
            );
        }
        Archive { bins, examples }
    })
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) enum Pick {
    Window(usize),
    Bin(usize),
}
#[derive(Clone, Copy, Debug, Eq, PartialEq, Hash)]
pub(crate) struct Ctrl {
    window: usize,
    filter: usize,
    bin: usize,
    example: usize,
    tour: Option<u64>,
}
impl Default for Ctrl {
    fn default() -> Self {
        Self {
            window: 1,
            filter: 0,
            bin: 22,
            example: 0,
            tour: None,
        }
    }
}
impl Ctrl {
    fn bins(self) -> &'static [u32; N] {
        &archive().bins[self.window][self.filter]
    }
    fn interval(self) -> (f32, f32) {
        let (_, lo, hi) = WINDOWS[self.window];
        let width = (hi - lo) / N as f32;
        (
            lo + self.bin as f32 * width,
            lo + (self.bin + 1) as f32 * width,
        )
    }
    fn charges(self) -> (u32, u32) {
        // All pairs and opposite-sign pairs have identical selections apart
        // from charge. The third filter adds quality cuts and is not subtracted.
        let [all, opposite, _] = archive().bins[self.window].map(|rows| rows[self.bin]);
        (opposite, all - opposite)
    }
    fn next_peak(self, dir: i8) -> usize {
        let values = self.bins();
        for delta in 1..=N {
            let i = if dir < 0 {
                (self.bin + N - delta) % N
            } else {
                (self.bin + delta) % N
            };
            let l = i.checked_sub(1).map_or(0, |j| values[j]);
            let r = values.get(i + 1).copied().unwrap_or(0);
            if values[i] > l && values[i] >= r {
                return i;
            }
        }
        self.bin
    }

    fn event(self) -> Option<Event> {
        archive().examples[index(self.window, self.filter, self.bin, self.example)]
    }
    fn select_window(&mut self, w: usize) {
        self.window = w;
        self.bin = [0, 22, 14, 29][w];
        self.example = 0;
    }
    fn resolved(mut self, tick: u64) -> Self {
        if let Some(start) = self.tour {
            let steps = tick.saturating_sub(start) / 80;
            if steps != 0 {
                let w = (self.window + (steps % 4) as usize) % 4;
                self.select_window(w);
            }
        }
        self
    }
    pub(super) fn set(&mut self, p: Pick, tick: u64) {
        *self = self.resolved(tick);
        self.tour = None;
        match p {
            Pick::Window(w) => self.select_window(w),
            Pick::Bin(b) => {
                self.bin = b;
                self.example = 0;
            }
        }
    }
    pub(super) fn action(&mut self, op: WidgetOp, tick: u64) {
        let c = self.resolved(tick);
        match op {
            WidgetOp::Tab(d) => self.set(
                Pick::Window(c.window.saturating_add_signed(d.into()).min(3)),
                tick,
            ),
            WidgetOp::Item(d) => self.set(
                Pick::Bin(c.bin.saturating_add_signed(d.into()).min(N - 1)),
                tick,
            ),
            WidgetOp::Zoom(d) => self.set(Pick::Bin(c.next_peak(d)), tick),
            WidgetOp::View => {
                *self = c;
                self.filter = (c.filter + 1) % 3;
                self.tour = None;
                self.example = 0;
            }
            WidgetOp::Verb => {
                *self = c;
                self.example = (c.example + 1) % 3;
                self.tour = None;
            }
            WidgetOp::Tour => {
                *self = c;
                self.tour = self.tour.is_none().then_some(tick);
            }
            _ => {}
        }
    }
}

fn line(f: &mut PixelFb, a: Point, b: Point, ink: Ink, alpha: f32) {
    let a = xy(f, a);
    let b = xy(f, b);
    f.line_aa(a, b, ink, 0.65, 2., alpha, true);
}
fn box_fill(f: &mut PixelFb, a: Point, b: Point, ink: Ink, alpha: f32) {
    let (x0, y0) = xy(f, a);
    let (x1, y1) = xy(f, b);
    f.fill_rect_over(
        x0 as usize,
        y0 as usize,
        (x1 as usize).saturating_sub(x0 as usize),
        (y1 as usize).saturating_sub(y0 as usize),
        ink,
        alpha,
    );
}
fn rim(f: &mut PixelFb, a: Point, b: Point, ink: Ink) {
    box_fill(f, a, b, ink, 0.115);
    for (x, y) in [a, b, (b.0, a.1), (a.0, b.1)] {
        line(
            f,
            (x, y),
            (x + (if x == a.0 { 0.018 } else { -0.018 }), y),
            ink,
            0.76,
        );
        line(
            f,
            (x, y),
            (x, y + (if y == a.1 { 0.04 } else { -0.04 })),
            ink,
            0.76,
        );
    }
}
fn bar_x(i: usize) -> f32 {
    X0 + (X1 - X0) * i as f32 / N as f32
}
fn bar_y(n: u32, ceiling: f32) -> f32 {
    Y1 - (Y1 - Y0) * (n as f32).ln_1p() / ceiling.ln_1p()
}
fn ceiling(c: Ctrl) -> f32 {
    // Identical axes for all filters in a window.
    let max = *archive().bins[c.window][0].iter().max().unwrap() as f32;
    10_f32.powf(max.log10().ceil())
}
struct Chamber(OrthoCam25, Point);
impl Chamber {
    fn new(c: OrbitCamera, area: Rect) -> Self {
        Self(
            display::camera(
                0.81 + c.yaw_off,
                (0.31 + c.pitch_off).clamp(-0.8, 0.85),
                0.779,
                0.533,
                1.,
                8.,
            ),
            display::fitted_scale(area, (0.112, 0.206)),
        )
    }
    fn p(&self, v: Vec3) -> Point {
        let ((x, y), _, _) = self.0.project(v);
        let (sx, sy) = self.1;
        (0.779 + (x - 0.779) * sx, 0.533 + (y - 0.533) * sy)
    }
}
fn ring_v(r: f32, z: f32, k: usize) -> Vec3 {
    let (s, c) = (k as f32 * std::f32::consts::TAU / 48.).sin_cos();
    (r * c, r * s, z)
}
fn shell(f: &mut PixelFb, p: &Chamber, frame: Ink) {
    // Shaded cage is schematic. There are no synthetic detector hits.
    let mut quads = Vec::new();
    for k in 0..48 {
        let a = ring_v(0.92, -1.04, k);
        let b = ring_v(0.92, -1.04, k + 1);
        let c = (b.0, b.1, 1.04);
        let d = (a.0, a.1, 1.04);
        let (_, depth, _) = p.0.project((a.0, a.1, 0.));
        quads.push((depth, k, [a, b, c, d]));
    }
    quads.sort_by(|a, b| a.0.total_cmp(&b.0));
    for (_, k, q) in quads {
        let l = 0.06 + 0.13 * ((k as f32 + 7.) * std::f32::consts::TAU / 48.).cos().abs();
        let q = q.map(|v| xy(f, p.p(v)));
        f.fill_quad_over(q, frame, l);
    }
    for z in [-1.04, -0.83, -0.42, 0., 0.42, 0.83, 1.04] {
        for j in 0..48 {
            line(
                f,
                p.p(ring_v(0.92, z, j)),
                p.p(ring_v(0.92, z, j + 1)),
                frame,
                if z.abs() > 0.8 { 0.62 } else { 0.25 },
            );
        }
    }
    for j in (0..48).step_by(6) {
        line(
            f,
            p.p(ring_v(0.92, -1.04, j)),
            p.p(ring_v(0.92, 1.04, j)),
            frame,
            0.42,
        );
    }
    endcaps(f, p);
}
fn endcaps(f: &mut PixelFb, p: &Chamber) {
    for z in [-1.07, 1.07] {
        for j in 0..48 {
            line(
                f,
                p.p(ring_v(0.76, z, j)),
                p.p(ring_v(0.76, z, j + 1)),
                inks().violet,
                0.40,
            );
            if j % 4 == 0 {
                line(
                    f,
                    p.p(ring_v(0.76, z, j)),
                    p.p(ring_v(0.92, z, j)),
                    inks().cool,
                    0.52,
                );
            }
        }
    }
    for j in 0..18 {
        let z = j as f32 / 9. - 1.;
        line(
            f,
            p.p((0., 0., z)),
            p.p((0., 0., z + 0.066)),
            inks().warm,
            0.54,
        );
    }
}
fn backdrop(f: &mut PixelFb, c: Ctrl, p: &Chamber) {
    let pal = theme::pal();
    let bg = color_rgb(pal.night_bg);
    let frame = lerp_rgb(color_rgb(pal.edge), inks().cool, 0.32);
    f.fill_bg(bg);
    rim(f, (0.022, 0.171), (0.577, 0.93), frame);
    rim(f, (0.592, 0.171), (0.978, 0.93), frame);
    for n in [0, 1, 10, 100, 1000, 10000, 100000] {
        if n as f32 > ceiling(c) {
            break;
        }
        let y = bar_y(n, ceiling(c));
        line(f, (X0, y), (X1, y), frame, if n == 0 { 0.52 } else { 0.22 });
    }
    for k in (0..=N).step_by(12) {
        line(f, (bar_x(k), Y0), (bar_x(k), Y1), frame, 0.31);
    }
    draw_spectrum(f, c);
    shell(f, p, frame);
}
fn draw_spectrum(f: &mut PixelFb, c: Ctrl) {
    let bars = c.bins();
    let overall = &archive().bins[c.window][0];
    for (i, (&n, &total)) in bars.iter().zip(overall).enumerate() {
        let left = bar_x(i) + 0.0012;
        let right = bar_x(i + 1) - 0.0012;
        if total > 0 && c.filter != 0 {
            box_fill(
                f,
                (left, bar_y(total, ceiling(c))),
                (right, Y1),
                inks().violet,
                0.22,
            );
        }
        if n == 0 {
            continue;
        }
        let y = bar_y(n, ceiling(c));
        for (j, alpha) in [0.52, 0.42, 0.32, 0.25, 0.17, 0.11].into_iter().enumerate() {
            let top = y + (Y1 - y) * j as f32 / 6.;
            let floor = y + (Y1 - y) * (j + 1) as f32 / 6.;
            box_fill(f, (left, top), (right, floor), inks().cool, alpha);
        }
        line(f, (left, y), (right, y), inks().cool, 0.76);
        if c.filter == 0 {
            let same = total - archive().bins[c.window][1][i];
            let yy = bar_y(same, ceiling(c));
            line(f, (left, yy), (right, yy), inks().violet, 0.90);
        }
    }
}
fn arrow(f: &mut PixelFb, p: &Chamber, v: Vec3, ink: Ink) {
    let a = xy(f, p.p((0., 0., 0.)));
    let b = xy(f, p.p(v));
    let delta = (b.0 - a.0, b.1 - a.1);
    let len = delta.0.hypot(delta.1);
    if len < 1. {
        return;
    }
    f.line_aa(a, b, ink, 1.12, 5.4, 0.89, true);
    let u = (delta.0 / len, delta.1 / len);
    for side in [-1., 1.] {
        let tip = (
            b.0 - 8. * u.0 + side * 3.8 * u.1,
            b.1 - 8. * u.1 - side * 3.8 * u.0,
        );
        f.line_aa(b, tip, ink, 0.86, 2.4, 0.9, true);
    }
    f.pixel_blip(b.0, b.1, ink, inks().text, 2);
}
fn opening_arc(f: &mut PixelFb, p: &Chamber, [a, b]: [Vec3; 2], scale: f32) {
    let (na, nb) = (norm(a), norm(b));
    let u = (a.0 / na, a.1 / na, a.2 / na);
    let v = (b.0 / nb, b.1 / nb, b.2 / nb);
    let dot = (u.0 * v.0 + u.1 * v.1 + u.2 * v.2).clamp(-1., 1.);
    let tangent = (v.0 - dot * u.0, v.1 - dot * u.1, v.2 - dot * u.2);
    let perpendicular = norm(tangent);
    // Exactly parallel or antiparallel vectors do not define an arc plane.
    if perpendicular < 0.00001 {
        return;
    }
    let theta = perpendicular.atan2(dot);
    let radius = 0.68 * (na.min(nb) * scale).min(0.76);
    let mut prev = None;
    for i in 0..=32 {
        let (sin, cos) = (theta * i as f32 / 32.).sin_cos();
        let along = radius * cos;
        let aside = radius * sin / perpendicular;
        let q = p.p((
            u.0 * along + tangent.0 * aside,
            u.1 * along + tangent.1 * aside,
            u.2 * along + tangent.2 * aside,
        ));
        if let Some(r) = prev {
            line(f, r, q, inks().text, 0.72);
        }
        prev = Some(q);
    }
}

fn native(f: &mut PixelFb, c: Ctrl, p: &Chamber, moving: bool) {
    cache::get_or_render(
        f,
        BackdropKey {
            tag: TAG,
            w: f.w as u16,
            h: f.h as u16,
            pal_hash: display::palette_hash(),
            params: holo::sig_hash(&[
                c.window as u64,
                c.filter as u64,
                u64::from(p.0.sin_y.to_bits()),
                u64::from(p.0.cos_y.to_bits()),
                u64::from(p.0.sin_p.to_bits()),
            ]),
        },
        moving,
        |f| backdrop(f, c, p),
    );
    for i in 0..4 {
        let x = TAB_START + TAB_W * i as f32;
        let ink = if i == c.window {
            inks().cool
        } else {
            inks().violet
        };
        box_fill(
            f,
            (x, 0.029),
            (x + TAB_W - 0.009, 0.126),
            ink,
            if i == c.window { 0.2 } else { 0.065 },
        );
        line(
            f,
            (x, 0.127),
            (x + TAB_W - 0.009, 0.127),
            ink,
            if i == c.window { 0.83 } else { 0.30 },
        );
    }
    let l = bar_x(c.bin);
    let r = bar_x(c.bin + 1);
    let n = c.bins()[c.bin];
    let y = bar_y(n, ceiling(c));
    box_fill(f, (l, Y0), (r, Y1), inks().warm, 0.11);
    box_fill(f, (l, y), (r, Y1), inks().warm, 0.43);
    line(f, (l, y), (r, y), inks().text, 0.91);
    let (x, y) = xy(f, ((l + r) / 2., y));
    f.pixel_blip(x, y, inks().warm, inks().text, 1);
    if let Some(e) = c.event() {
        let v = [e.pair[0].p, e.pair[1].p, e.sum()];
        let scale = 1.02 / v.into_iter().map(norm).fold(0., f32::max);
        opening_arc(f, p, [v[0], v[1]], scale);
        for i in [2, 0, 1] {
            let (x, y, z) = v[i];
            arrow(
                f,
                p,
                (x * scale, y * scale, z * scale),
                [inks().cool, inks().warm, inks().violet][i],
            );
        }
        let (x, y) = xy(f, p.p((0., 0., 0.)));
        f.ring_aa(x, y, 5., inks().text, 0.85, 3., 0.82, true);
        f.pixel_blip(x, y, inks().cool, inks().text, 2);
    }
}

fn labels(b: &mut Buffer, r: Rect, c: Ctrl) {
    for (i, (label, _, _)) in WINDOWS.into_iter().enumerate() {
        at(
            b,
            r,
            (TAB_START + TAB_W * i as f32 + 0.012, 0.054),
            label,
            if i == c.window {
                rgb(inks().cool)
            } else {
                fg(MUTED)
            },
        );
    }
    at(b, r, (0.070, 0.196), "PAIR MASS / LOG(1+COUNT)", bold(TEAL));
    at(b, r, (0.615, 0.196), "LAB MOMENTA / SCHEMATIC", bold(TEAL));
    let (_, lo, hi) = WINDOWS[c.window];
    for i in 0..=4 {
        at(
            b,
            r,
            (bar_x(i * 12) - 0.01, 0.822),
            &format!("{:.1}", lo + (hi - lo) * i as f32 / 4.),
            fg(MUTED),
        );
    }
    let ceil = ceiling(c);
    for (y, n) in [
        (Y0, ceil as u32),
        (bar_y(ceil as u32 / 10, ceil), ceil as u32 / 10),
        (Y1, 0),
    ] {
        at(
            b,
            r,
            (0.026, y),
            &if n >= 1000 {
                format!("{}k", n / 1000)
            } else {
                n.to_string()
            },
            fg(MUTED),
        );
    }
    at(
        b,
        r,
        (0.070, 0.885),
        if c.filter == 0 {
            "GeV/c^2 / TICKS = SAME SIGN"
        } else {
            "GeV/c^2 / GHOST = ALL PAIRS"
        },
        fg(MUTED),
    );
    if let Some(e) = c.event() {
        let [a, d] = e.pair;
        at(
            b,
            r,
            (0.619, 0.820),
            &format!("MU1 {:+} / pT {:.2}", a.charge, a.pt),
            rgb(inks().cool),
        );
        at(
            b,
            r,
            (0.797, 0.820),
            &format!("MU2 {:+} / pT {:.2}", d.charge, d.pt),
            rgb(inks().warm),
        );
        at(
            b,
            r,
            (0.619, 0.884),
            "VECTOR SUM   /   pT IN GeV/c",
            rgb(inks().violet),
        );
    } else {
        at(b, r, (0.619, 0.870), "NO VECTOR EXAMPLE", fg(MUTED));
    }
}
fn header(c: Ctrl) -> String {
    let (start, end) = c.interval();
    format!(
        "{}   /   {start:.2}-{end:.2} GeV/c^2   /   {} EVENTS   /   {}",
        WINDOWS[c.window].0,
        c.bins()[c.bin],
        display::mode(c.tour)
    )
}
fn receipt(c: Ctrl) -> String {
    c.event().map_or_else(
        || " NO VETTED VECTOR EXAMPLE IN THIS BIN".into(),
        |e| {
            format!(
                " M {:.5} GeV/c^2 / OPEN {:.2} DEG / RUN {} EVT {}",
                e.mass,
                e.angle(),
                e.run,
                e.event
            )
        },
    )
}
fn energies(c: Ctrl) -> String {
    c.event().map_or_else(
        || "NO VETTED VECTOR EXAMPLE IN THIS BIN".into(),
        |e| {
            let [a, d] = e.pair;
            let mark = |m: Muon| if m.global { "G" } else { "T" };
            format!(
                "LAB ENERGY   /   MU1 {}{:+} {:.2} GeV   /   MU2 {}{:+} {:.2} GeV",
                mark(a),
                a.charge,
                a.energy,
                mark(d),
                d.charge,
                d.energy
            )
        },
    )
}
fn compact(b: &mut Buffer, r: Rect, c: Ctrl) {
    let (lo, hi) = c.interval();
    let (opp, same) = c.charges();
    let area = display::readout(
        b,
        r,
        &[
            WINDOWS[c.window].0,
            &format!("{lo:.2}-{hi:.2} GeV/c^2"),
            &format!("{} EVENTS", c.bins()[c.bin]),
            FILTERS[c.filter],
            &format!("RAW OPP {opp} SAME {same}"),
            receipt(c).trim(),
            &energies(c),
            "CMS RUN2010B / SELECTED EDUCATION SAMPLE",
        ],
    );
    display::plot(b, area, "MASS BINS / EVENT COUNT", N, c.bin, |i| {
        Some(c.bins()[i] as f32)
    });
}

pub(super) fn render(b: &mut Buffer, r: Rect, st: &SceneState) {
    let c = Ctrl::read(st).resolved(st.tick);
    let Some(plot) = Ctrl::canvas(r, st) else {
        return compact(b, r, c);
    };
    let rect = plot.area;
    let p = Chamber::new(st.camera, rect);
    display::present(
        b,
        rect,
        TAG,
        (c, p.0.sin_y.to_bits(), p.0.sin_p.to_bits()),
        |f| native(f, c, &p, st.camera.moving()),
    );
    if let Some(r) = plot.summary {
        let upsilon = if rect.width < 35 { "UPS" } else { "UPSILON" };
        for (i, mode) in ["ALL", "J/PSI", upsilon, "Z"].into_iter().enumerate() {
            let l = TAB_START + i as f32 * TAB_W;
            display::tag(
                b,
                rect,
                [l, 0.082, l + TAB_W - 0.009],
                mode,
                if i == c.window { TEAL } else { MUTED },
            );
        }
        return compact(b, r, c);
    }
    let (opp, same) = c.charges();
    let total = c.bins().iter().sum::<u32>();
    display::header(
        b,
        r,
        &format!(
            "CERN CMS   /   RUN2010B   /   {}   /   {} IN WINDOW",
            FILTERS[c.filter], total
        ),
        &header(c),
        receipt(c).trim(),
    );
    labels(b, rect, c);
    write(
        b,
        row(r, r.height - 2),
        &format!(
            " UNFILTERED BIN   /   OPPOSITE {opp}   SAME {same}   /   {}",
            EXAMPLES[c.example]
        ),
        fg(TEAL),
    );
    display::footer(b, r, &energies(c));
}
fn pick_norm(x: f32, y: f32) -> Option<Pick> {
    if (0.025..=0.143).contains(&y) && (TAB_START..TAB_START + TAB_W * 4.).contains(&x) {
        return Some(Pick::Window(((x - TAB_START) / TAB_W) as usize));
    }
    if (X0..X1).contains(&x) && (Y0..=Y1 + 0.061).contains(&y) {
        return Some(Pick::Bin(
            (((x - X0) / (X1 - X0) * N as f32) as usize).min(N - 1),
        ));
    }
    None
}
pub(super) fn pick(hit: display::Hit, _: &SceneState) -> Option<Pick> {
    let (x, y) = hit.point;
    pick_norm(x, y)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn validated_rows_counts_nested_and_real_default() {
        let a = archive();
        assert_eq!(
            a.bins[0].map(|b| b.iter().sum::<u32>()),
            [100_000, 63_946, 41_798]
        );
        assert_eq!(a.bins[1].map(|b| b[21]), [4359, 4121, 3562]);
        for (w, v) in a.bins.iter().enumerate() {
            for (i, ((&all, &opp), &both)) in v[0].iter().zip(&v[1]).zip(&v[2]).enumerate() {
                assert!(all >= opp && opp >= both);
                for (f, bins) in v.iter().enumerate() {
                    if bins[i] == 0 {
                        assert!(a.examples[index(w, f, i, 0)].is_none());
                    }
                    if let Some(e) = a.examples[index(w, f, i, 0)] {
                        assert!(f == 0 || e.pair[0].charge != e.pair[1].charge);
                        assert!(f != 2 || e.pair.iter().all(|m| m.global));
                        let (_, lo, hi) = WINDOWS[w];
                        let step = (hi - lo) / N as f32;
                        assert!(e.mass >= lo + i as f32 * step - 0.00001);
                        assert!(e.mass <= lo + (i + 1) as f32 * step + 0.00001);
                    }
                }
            }
        }
        let e = Ctrl::default().event().unwrap();
        assert_eq!((e.run, e.event), (146436, 90862225));
        assert!((e.mass - 3.10256).abs() < 0.00001);
        assert!((e.angle() - 14.35).abs() < 0.01);
    }
    #[test]
    fn charge_comparison_uses_the_same_raw_sample_in_all_views() {
        let mut c = Ctrl {
            bin: 21,
            ..Ctrl::default()
        };
        for _ in 0..3 {
            assert_eq!(c.charges(), (4121, 238));
            c.action(WidgetOp::View, 0);
        }
        for dir in [-1, 1] {
            c.action(WidgetOp::Zoom(dir), 0);
            let hist = c.bins();
            assert!(c.bin == 0 || hist[c.bin] > hist[c.bin - 1]);
            assert!(c.bin == N - 1 || hist[c.bin] >= hist[c.bin + 1]);
        }
    }

    #[test]
    fn picks_exact_bins_and_windows_and_action_locks() {
        for i in 0..N {
            assert_eq!(
                pick_norm((bar_x(i) + bar_x(i + 1)) / 2., 0.5),
                Some(Pick::Bin(i))
            );
        }
        for i in 0..4 {
            assert_eq!(
                pick_norm(TAB_START + TAB_W * (i as f32 + 0.5), 0.04),
                Some(Pick::Window(i))
            );
        }
        let mut c = Ctrl::default();
        c.action(WidgetOp::Tour, 10);
        assert_eq!(c.resolved(91).window, 2);
        c.action(WidgetOp::Tour, 91);
        assert_eq!(c.resolved(400).window, 2);
        c.action(WidgetOp::View, 400);
        assert_eq!(c.filter, 1);
        c.set(Pick::Window(1), 400);
        c.action(WidgetOp::Verb, 400);
        assert!(c.event().unwrap().angle() < 14.35);
    }
}
