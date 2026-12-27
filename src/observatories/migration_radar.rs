//! Aloft archive VPTS (not trajectories or a live wildlife feed).
use crate::{
    holo::{
        self,
        cache::{self, BackdropKey},
        color_rgb,
        fb::PixelFb,
        stage25d::{OrthoCam25, lerp_rgb, scale_rgb},
    },
    input::OrbitCamera,
    keymap::WidgetOp,
    scenes::SceneState,
    theme::{self, MUTED, TEAL},
};
use ratatui::{buffer::Buffer, layout::Rect, style::Color};
use std::sync::OnceLock;

use super::display::{self, inks, label as name, line, px, quad, rect};
pub(super) const BANDS: (u16, u16) = (3, 1);
pub(super) const KEYS: crate::keymap::WidgetKeys =
    super::keys("Radar", "15 min", "Measure", "Night", Some("Layer"));
pub(super) const SOURCES: &[&str] = &[
    "ALOFT / ECOG-04003 / OCT 02-03 AND 04-05 2016",
    URL,
    "Biological radar estimates, without species IDs or tracks. Altitude above mean sea level.",
];

impl Ctrl {
    pub(super) fn is_3d(self) -> bool {
        true
    }
}

const URL: &str = "https://aloftdata.eu/browse/?prefix=ecog-04003/";
const TAG: u16 = Ctrl::TAG;
const T: usize = 48;
const A: usize = 10;
const GROUP: usize = 4;
struct Area {
    base: usize,
    nx: usize,
    ny: usize,
    bounds: [f64; 4],
}
impl Area {
    const fn new(base: usize, nx: usize, ny: usize, bounds: [f64; 4]) -> Self {
        Self {
            base,
            nx,
            ny,
            bounds,
        }
    }
    fn elevation(&self, x: usize, y: usize) -> f32 {
        let i = 2 * (self.base + y * self.nx + x);
        let b = &asset().dem;
        f32::from(i16::from_le_bytes([b[i], b[i + 1]]))
    }
}

const fn radar(
    id: &'static str,
    name: &'static str,
    country: &'static str,
    ascii: &'static str,
    lat: f64,
    lon: f64,
) -> crate::places::Place {
    crate::places::Place::new(
        id,
        name,
        country,
        "Density and movement / 2-3 and 4-5 Oct 2016",
        URL,
    )
    .aliases(ascii)
    .coords(lat, lon)
}
include!(concat!(
    env!("WORLDDATA_FIXTURES_DIR"),
    "/migration_radar/sites.rs"
));

const XL: f32 = 0.568;
const XR: f32 = 0.963;
const H: f32 = 0.221;
const NIGHT: [usize; 2] = [2, 4];
fn series_inks() -> [Ink; 4] {
    let k = inks();
    [k.cool, k.warm, k.violet, k.primary]
}
type P = (f32, f32);
type Ink = [u8; 3];
const NA: u16 = u16::MAX;
struct Asset {
    data: Vec<u8>,
    dem: Vec<u8>,
}

fn asset() -> &'static Asset {
    static A0: OnceLock<Asset> = OnceLock::new();
    A0.get_or_init(|| {
        let data = crate::asset_codec::inflate_zlib(include_bytes!(concat!(
            env!("WORLDDATA_FIXTURES_DIR"),
            "/migration_radar/observations.z"
        )));
        let dem = crate::asset_codec::inflate_zlib(include_bytes!(concat!(
            env!("WORLDDATA_FIXTURES_DIR"),
            "/migration_radar/relief.z"
        )));
        assert_eq!(data.len(), 2 * PLACES.len() * T * (2 + 6 * A));
        assert_eq!(
            dem.len(),
            2 * AREAS.iter().map(|m| m.nx * m.ny).sum::<usize>()
        );
        Asset { data, dem }
    })
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Reading {
    second: u16,
    density: u16,
    speed: u16,
    bearing: u16,
}
fn reading(n: usize, k: usize, t: usize, a: usize) -> Reading {
    let b = &asset().data;
    let i = ((n * PLACES.len() + k) * T + t) * (2 + 6 * A);
    let read = |j: usize| u16::from_le_bytes([b[j], b[j + 1]]);
    let j = i + 2 + a * 6;
    Reading {
        second: read(i),
        density: read(j),
        speed: read(j + 2),
        bearing: read(j + 4),
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Pick {
    Site(usize),
    Layer(usize, usize),
    Cell(usize, usize, usize),
}
#[derive(Clone, Copy, Debug, Eq, PartialEq, Hash)]
pub(crate) struct Ctrl {
    initial: u8,
    n: usize,
    k: usize,
    t: usize,
    a: usize,
    speed: bool,
    tour: Option<u64>,
}
impl Default for Ctrl {
    fn default() -> Self {
        Self {
            initial: 0,
            n: 1,
            k: 0,
            t: 10,
            a: 1,
            speed: false,
            tour: None,
        }
    }
}
impl Ctrl {
    // The picker opens a station. Radar and map controls keep the same
    // comparison group while moving among its four time-aligned profiles.
    pub(super) fn locate(&mut self, index: usize) {
        if index < PLACES.len() && index != usize::from(self.initial) {
            *self = Self {
                initial: index as u8,
                k: index % GROUP,
                ..Self::default()
            };
            // Start on an observed layer. Changing peers or slots afterward
            // always keeps the requested altitude, even across a gap.
            if reading(self.n, index, self.t, self.a).density == NA {
                self.a = (0..A)
                    .find(|&a| reading(self.n, index, self.t, a).density != NA)
                    .unwrap_or(self.a);
            }
        }
    }
    fn group(self) -> usize {
        usize::from(self.initial) / GROUP
    }
    fn index(self, k: usize) -> usize {
        self.group() * GROUP + k
    }
    pub(crate) fn place(self) -> usize {
        self.index(self.k)
    }
    fn code(self, k: usize) -> String {
        PLACES[self.index(k)].id[2..].to_ascii_uppercase()
    }
    fn current(mut self, tick: u64) -> Self {
        if let Some(start) = self.tour {
            self.t = (self.t + (tick.saturating_sub(start) / 11 % T as u64) as usize) % T;
        }
        self
    }
    pub(super) fn set(&mut self, p: Pick, tick: u64) {
        *self = self.current(tick);
        match p {
            Pick::Site(k) => self.k = k.min(3),
            Pick::Layer(k, a) => {
                self.k = k.min(3);
                self.a = a.min(A - 1);
            }
            Pick::Cell(n, t, a) => {
                self.n = n.min(1);
                self.t = t.min(T - 1);
                self.a = a.min(A - 1);
            }
        }
        self.tour = None;
    }
    pub(super) fn action(&mut self, op: WidgetOp, tick: u64) {
        let c = self.current(tick);
        match op {
            WidgetOp::Tab(d) => self.set(Pick::Site((c.k as i8 + d).rem_euclid(4) as usize), tick),
            WidgetOp::Item(d) => self.set(
                Pick::Cell(c.n, c.t.saturating_add_signed(d.into()), c.a),
                tick,
            ),
            WidgetOp::Zoom(d) => self.set(
                Pick::Cell(c.n, c.t, c.a.saturating_add_signed(d.into())),
                tick,
            ),
            WidgetOp::Verb => self.set(Pick::Cell(1 - c.n, c.t, c.a), tick),
            WidgetOp::View => self.speed = !self.speed,
            WidgetOp::Tour => {
                *self = c;
                self.tour = self.tour.is_none().then_some(tick);
            }
            _ => {}
        }
    }
}
fn scan_stamp(n: usize, sec: u16) -> String {
    if sec == NA {
        return "NO SCAN".into();
    }
    let s = usize::from(sec) + 18 * 3600;
    format!(
        "OCT {:02} {:02}:{:02}:{:02} UTC",
        NIGHT[n] + s / 86400,
        s / 3600 % 24,
        s / 60 % 60,
        s % 60
    )
}
fn pp10(v: u16) -> f32 {
    f32::from(v) * 0.1
}
fn receipt(r: Reading) -> String {
    if r.second == NA {
        "NO SCAN".into()
    } else if r.density == NA {
        "NO DENSITY REPORTED".into()
    } else {
        format!("{:.1} EST ANIMALS/KM3", pp10(r.density))
    }
}
fn motion(r: Reading) -> String {
    if r.speed == NA || r.bearing == NA {
        "NO RELIABLE VECTOR".into()
    } else {
        format!(
            "{:.2} M/S TOWARD {:.1} DEG",
            f32::from(r.speed) * 0.01,
            pp10(r.bearing)
        )
    }
}
#[derive(Clone, Copy)]
struct Table(OrthoCam25, usize);
impl Table {
    fn new(c: OrbitCamera, group: usize) -> Self {
        Self(
            display::camera(
                -0.13 + (c.yaw_off * 0.42).clamp(-0.28, 0.34),
                (0.91 + c.pitch_off * 0.32).clamp(0.69, 1.10),
                0.253,
                0.413,
                1.,
                10.,
            ),
            group,
        )
    }
    fn at(self, x: f32, y: f32, h: f32) -> (P, f32) {
        let c = self.0;
        let ((a, b), d, _) = c.project((x, h, y));
        ((c.cx + 0.181 * (a - c.cx), c.cy + 0.285 * (b - c.cy)), d)
    }
    fn area(self) -> &'static Area {
        &AREAS[self.1]
    }
    fn world(self, k: usize) -> P {
        let (lat, lon) = PLACES[self.1 * GROUP + k].coordinates.unwrap();
        let [w, s, e, n] = self.area().bounds.map(|v| v as f32);
        (
            2. * (lon as f32 - w) / (e - w) - 1.,
            1. - 2. * (lat as f32 - s) / (n - s),
        )
    }
    fn ground(self, k: usize) -> f32 {
        let (x, y) = self.world(k);
        let area = self.area();
        let i = ((1. + x) * 0.5 * (area.nx - 1) as f32).round() as usize;
        let j = ((1. - y) * 0.5 * (area.ny - 1) as f32).round() as usize;
        area.elevation(i, j) / 12500.
    }
    fn site(self, k: usize, h: f32) -> P {
        let (x, y) = self.world(k);
        self.at(x, y, h).0
    }
}
fn mesh(c: Table, x: usize, y: usize) -> (P, f32) {
    c.at(
        2. * x as f32 / (c.area().nx - 1) as f32 - 1.,
        1. - 2. * y as f32 / (c.area().ny - 1) as f32,
        c.area().elevation(x, y) / 12500.,
    )
}
fn relief_ink(h: [f32; 4]) -> Ink {
    let m = h.iter().sum::<f32>() * 0.25;
    let k = (0.91 + (h[2] + h[3] - h[0] - h[1]) * 0.00031 + (h[1] + h[2] - h[0] - h[3]) * 0.00013)
        .clamp(0.47, 1.39);
    let ink = if m >= 0. {
        lerp_rgb(
            crate::holo::stage25d::scale_rgb(inks().primary, 0.53),
            inks().soil,
            (m / 3400.).sqrt(),
        )
    } else {
        lerp_rgb(
            inks().ocean,
            inks().shelf,
            (1. + m / 5200.).clamp(0., 1.).powf(1.5),
        )
    };
    scale_rgb(ink, k)
}
fn relief(f: &mut PixelFb, c: Table) {
    let corners = [(-1., -1.), (1., -1.), (1., 1.), (-1., 1.)];
    let base = corners.map(|(x, y)| c.at(x, y, -0.420).0);
    let skirt = corners.map(|(x, y)| c.at(x, y, -0.48).0);
    quad(f, skirt, inks().night, 0.84);
    quad(f, base, inks().wall, 0.92);
    for i in 0..4 {
        let j = (i + 1) % 4;
        quad(f, [base[i], base[j], skirt[j], skirt[i]], inks().wall, 0.95);
        line(f, base[i], base[j], inks().cool, 0.52);
    }
    let coords = |n: usize, end: usize| (n + 2).min(end);
    let mut faces = Vec::new();
    for y in (0..c.area().ny - 1).step_by(2) {
        for x in (0..c.area().nx - 1).step_by(2) {
            let (a, b) = (coords(x, c.area().nx - 1), coords(y, c.area().ny - 1));
            let indices = [(x, y), (a, y), (a, b), (x, b)];
            let q = indices.map(|(x, y)| mesh(c, x, y));
            let ink = relief_ink(indices.map(|(x, y)| c.area().elevation(x, y)));
            faces.push(((q[0].1 + q[2].1) * 0.5, q.map(|(p, _)| p), ink));
        }
    }
    faces.sort_by(|a, b| a.0.total_cmp(&b.0));
    for (_, q, ink) in faces {
        let q = q.map(|p| px(f, p));
        let lo = q.iter().map(|p| p.1).fold(f32::INFINITY, f32::min);
        let hi = q.iter().map(|p| p.1).fold(f32::NEG_INFINITY, f32::max);
        f.fill_poly_even_odd(
            &[&q],
            lo.floor().max(0.) as usize,
            hi.ceil() as usize,
            |f, y, x0, x1| f.blend_span_u8(y, x0, x1, ink, 256),
        );
    }
    let a = c.at(-0.82, -0.80, 0.022).0;
    let b = c.at(-0.82, -1.0, 0.022).0;
    line(f, a, b, inks().text, 0.83);
    for x in [-0.86, -0.78] {
        line(f, b, c.at(x, -0.95, 0.022).0, inks().text, 0.83);
    }
}
fn top(n: usize) -> f32 {
    0.135 + 0.346 * n as f32
}
fn tx(t: usize) -> f32 {
    XL + (XR - XL) * t as f32 / T as f32
}
fn ay(n: usize, a: usize) -> f32 {
    top(n) + H * (1. - a as f32 / A as f32)
}
fn measure(r: Reading, speed: bool) -> Option<f32> {
    if speed {
        (r.speed != NA).then(|| f32::from(r.speed) * 0.01)
    } else {
        (r.density != NA).then(|| pp10(r.density))
    }
}

fn scale(v: f32, speed: bool) -> f32 {
    if speed {
        (v / 30.).min(1.)
    } else {
        (v / 450.).sqrt().min(1.)
    }
}
fn intensity(r: Reading, speed: bool) -> Option<f32> {
    measure(r, speed).map(|v| scale(v, speed))
}

// Equal-weight mean of available slots within one night, radar and layer.
// Zero is an observation. A rejected vector never contributes to speed.
#[derive(Clone, Copy, Default)]
struct Mean {
    sum: f32,
    count: usize,
}
impl Mean {
    fn value(self) -> Option<f32> {
        (self.count > 0).then(|| self.sum / self.count as f32)
    }
}

fn mean(n: usize, k: usize, a: usize, speed: bool) -> Mean {
    type Profiles = [[[[Mean; A]; PLACES.len()]; 2]; 2];
    static PROFILES: OnceLock<Profiles> = OnceLock::new();
    PROFILES.get_or_init(|| {
        std::array::from_fn(|v| {
            std::array::from_fn(|n| {
                std::array::from_fn(|k| {
                    std::array::from_fn(|a| {
                        let mut mean = Mean::default();
                        for value in (0..T).filter_map(|t| measure(reading(n, k, t, a), v == 1)) {
                            mean.sum += value;
                            mean.count += 1;
                        }
                        mean
                    })
                })
            })
        })
    })[usize::from(speed)][n][k][a]
}

fn average(c: Ctrl) -> String {
    let avg = mean(c.n, c.place(), c.a, c.speed);
    let unit = if c.speed { "M/S" } else { "/KM3" };
    avg.value().map_or_else(
        || "NIGHT MEAN N/A".into(),
        |v| format!("MEAN {v:.1} {unit} ({}/{T})", avg.count),
    )
}
fn heat(v: f32) -> Ink {
    if v < 0.56 {
        lerp_rgb(inks().wall, inks().shelf, v / 0.56)
    } else {
        lerp_rgb(inks().shelf, inks().warm, (v - 0.56) / 0.44)
    }
}
fn curtain(f: &mut PixelFb, c: Ctrl) {
    for n in 0..2 {
        rect(f, (XL, top(n)), (XR, ay(n, 0)), inks().night, 0.91);
        for t in 0..T {
            for a in 0..A {
                let v = intensity(reading(n, c.place(), t, a), c.speed);
                if let Some(v) = v {
                    rect(
                        f,
                        (tx(t), ay(n, a + 1)),
                        (tx(t + 1), ay(n, a)),
                        heat(v),
                        0.95,
                    );
                }
            }
        }
        for t in (0..=T).step_by(8) {
            line(f, (tx(t), top(n)), (tx(t), ay(n, 0)), inks().dim, 0.43);
        }
        for a in [0, 5, A] {
            line(f, (XL, ay(n, a)), (XR, ay(n, a)), inks().dim, 0.46);
        }
    }
}
fn backdrop(f: &mut PixelFb, p: Table, c: Ctrl) {
    f.fill_bg(color_rgb(theme::pal().night_bg));
    let edge = color_rgb(theme::pal().edge);
    line(f, (0.027, 0.073), (0.972, 0.073), edge, 0.90);
    line(f, (0.514, 0.106), (0.514, 0.781), edge, 0.74);
    line(f, (0.027, 0.795), (0.972, 0.795), edge, 0.72);
    line(f, (0.027, 0.960), (0.972, 0.960), edge, 0.63);
    relief(f, p);
    curtain(f, c);
    for j in 0..48 {
        let x = XL + (XR - XL) * j as f32 / 48.;
        let y = XL + (XR - XL) * (j + 1) as f32 / 48.;
        rect(f, (x, 0.757), (y, 0.771), heat(j as f32 / 47.), 1.);
    }
}
fn level(p: Table, k: usize) -> f32 {
    p.ground(k) + 0.093
}
fn arrow(f: &mut PixelFb, p: Table, k: usize, r: Reading) {
    if r.speed == NA || r.bearing == NA {
        return;
    }
    let h = level(p, k);
    let (x, y) = p.world(k);
    let (sn, cs) = pp10(r.bearing).to_radians().sin_cos();
    let d = 0.095 + 0.22 * (f32::from(r.speed) / 3000.).min(1.);
    let u = (x + d * sn, y - d * cs);
    let q = p.at(u.0, u.1, h).0;
    line(f, p.site(k, h), q, series_inks()[k], 0.95);
    for side in [-0.045, 0.045] {
        let a = p
            .at(
                u.0 - 0.074 * sn + side * cs,
                u.1 + 0.074 * cs + side * sn,
                h,
            )
            .0;
        line(f, q, a, inks().text, 0.88);
    }
}
fn overlays(f: &mut PixelFb, p: Table, c: Ctrl) {
    let curx = (tx(c.t) + tx(c.t + 1)) * 0.5;
    for n in 0..2 {
        let color = if n == c.n { inks().text } else { inks().dim };
        line(f, (curx, top(n)), (curx, ay(n, 0)), color, 0.80);
        let y0 = ay(n, c.a + 1);
        let y1 = ay(n, c.a);
        let l = tx(c.t);
        let r = tx(c.t + 1);
        for (a, b) in [
            ((l, y0), (r, y0)),
            ((r, y0), (r, y1)),
            ((r, y1), (l, y1)),
            ((l, y1), (l, y0)),
        ] {
            line(f, a, b, color, 1.);
        }
    }
    for (k, ink) in series_inks().into_iter().enumerate() {
        let r = reading(c.n, c.index(k), c.t, c.a);
        let h = level(p, k);
        let point = p.site(k, h);
        let (x, y) = px(f, point);
        let opacity = if k == c.k { 1. } else { 0.76 };
        line(f, p.site(k, p.ground(k)), point, ink, 0.75);
        f.ring_aa(
            x,
            y,
            if k == c.k { 7.3 } else { 4.9 },
            ink,
            0.90,
            3.5,
            opacity,
            true,
        );
        if let Some(v) = intensity(r, false) {
            f.ring_aa(x, y, 9. + 10. * v, ink, 0.68, 3.0, 0.24 + 0.36 * v, false);
            if r.density > 0 {
                f.pixel_blip(x, y, inks().text, ink, 1);
            }
        }
        arrow(f, p, k, r);
    }
}
fn layer_x(k: usize, a: usize) -> f32 {
    0.044 + k as f32 * 0.235 + a as f32 * 0.0207
}
fn profiles(f: &mut PixelFb, c: Ctrl) {
    for k in 0..4 {
        for a in 0..A {
            let left = layer_x(k, a);
            let right = layer_x(k, a + 1) - 0.001;
            if let Some(v) = mean(c.n, c.index(k), a, c.speed).value() {
                rect(
                    f,
                    (left, 0.868),
                    (right, 0.906),
                    heat(scale(v, c.speed)),
                    1.,
                );
            }
            if a == c.a {
                let ink = if k == c.k { inks().text } else { inks().dim };
                line(f, (left, 0.911), (right, 0.911), ink, 1.);
                line(f, (left, 0.862), (right, 0.862), ink, 0.8);
            }
        }
    }
}
fn native(f: &mut PixelFb, p: Table, c: Ctrl, moving: bool) {
    cache::get_or_render(
        f,
        BackdropKey {
            tag: TAG,
            w: f.w as u16,
            h: f.h as u16,
            pal_hash: display::palette_hash(),
            params: holo::sig_hash(&[
                u64::from(p.0.sin_y.to_bits()),
                u64::from(p.0.sin_p.to_bits()),
                c.place() as u64,
                u64::from(c.speed),
            ]),
        },
        moving,
        |f| backdrop(f, p, c),
    );
    overlays(f, p, c);
    profiles(f, c);
}
fn current(s: &SceneState) -> Ctrl {
    Ctrl::read(s).current(s.tick)
}
fn value(r: Reading, speed: bool) -> String {
    measure(r, speed).map_or_else(|| "--".to_string(), |v| format!("{v:.1}"))
}
fn labels(b: &mut Buffer, r: Rect, p: Table, c: Ctrl) {
    name(b, r, (0.030, 0.012), "EUROPE / ETOPO 2022 RELIEF", TEAL);
    name(
        b,
        r,
        (0.539, 0.012),
        if c.speed {
            "SPEED CURTAIN / M/S"
        } else {
            "DENSITY CURTAIN / EST ANIMALS/KM3"
        },
        TEAL,
    );
    for (n, day) in NIGHT.into_iter().enumerate() {
        let edge = if c.n == n { ">" } else { " " };
        name(
            b,
            r,
            (0.564, top(n) - 0.035),
            &format!("{edge} OCT {:02}-{:02} / 18-06 UTC", day, day + 1),
            TEAL,
        );
        name(b, r, (0.522, top(n)), "2.8", MUTED);
        name(b, r, (0.522, ay(n, 5) - 0.008), "1.8", MUTED);
        name(b, r, (0.522, ay(n, 0) - 0.012), "0.8", MUTED);
    }
    for (h, t) in [(18, 0), (21, 12), (0, 24), (3, 36), (6, 48)] {
        name(b, r, (tx(t) - 0.010, 0.724), &format!("{h:02}"), MUTED);
    }
    name(b, r, (0.522, 0.759), "0", MUTED);
    name(
        b,
        r,
        (0.953, 0.759),
        if c.speed { "30+" } else { "450+" },
        MUTED,
    );
    name(b, r, (0.032, 0.704), "ARROWS / MOVEMENT TOWARD", TEAL);
    name(b, r, (0.032, 0.751), "HEIGHT IN KM ABOVE SEA LEVEL", MUTED);
    for (k, ink) in series_inks().into_iter().enumerate() {
        let (x, y) = p.site(k, level(p, k));
        let col = Color::Rgb(ink[0], ink[1], ink[2]);
        name(b, r, (x + 0.014, y - 0.039), &c.code(k), col);
        let mark = if c.k == k { ">" } else { " " };
        let vals = [0, 1].map(|n| value(reading(n, c.index(k), c.t, c.a), c.speed));
        name(
            b,
            r,
            (0.044 + 0.235 * k as f32, 0.815),
            &format!("{mark}{} {} | {}", c.code(k), vals[0], vals[1]),
            col,
        );
    }
    name(
        b,
        r,
        (0.032, 0.930),
        "SLOTS OCT 02 | 04    /    STRIPS = SELECTED NIGHT MEANS BY HEIGHT    0.8-2.8 KM",
        MUTED,
    );
}
fn stamp(c: Ctrl, z: Reading) -> String {
    if z.second == NA {
        format!("SLOT {} / NO SCAN", scan_stamp(c.n, (900 * c.t) as u16))
    } else {
        scan_stamp(c.n, z.second)
    }
}
fn compact(b: &mut Buffer, r: Rect, c: Ctrl, z: Reading) {
    let h = 800 + 200 * c.a;
    let area = display::readout(
        b,
        r,
        &[
            &format!("{} / 2016", PLACES[c.place()].aliases.to_ascii_uppercase()),
            &format!("{h}-{} M MSL", h + 200),
            &receipt(z),
            &motion(z),
            &stamp(c, z),
            &average(c),
            "BIOLOGICAL ESTIMATES",
            "NO SPECIES OR TRACKS",
        ],
    );
    let label = if c.speed { "SPEED M/S" } else { "EST/KM3" };
    display::plot(b, area, &format!("{label} / 18-06 UTC"), T, c.t, |i| {
        measure(reading(c.n, c.place(), i, c.a), c.speed)
    });
}

pub(super) fn render(b: &mut Buffer, r: Rect, s: &SceneState) {
    let c = current(s);
    let z = reading(c.n, c.place(), c.t, c.a);
    let Some(plot) = Ctrl::canvas(r, s) else {
        return compact(b, r, c, z);
    };
    let q = plot.area;
    let p = Table::new(s.camera, c.group());
    display::present(
        b,
        q,
        TAG,
        (c, p.0.sin_y.to_bits(), p.0.sin_p.to_bits()),
        |f| native(f, p, c, s.camera.moving()),
    );
    if let Some(r) = plot.summary {
        return compact(b, r, c, z);
    }
    let h = 800 + 200 * c.a;
    display::header(
        b,
        r,
        &format!(
            "ALOFT   /   OCT 2016   /   {}   /   {}   /   {}",
            PLACES[c.place()].name.to_uppercase(),
            stamp(c, z),
            display::mode(c.tour)
        ),
        &format!(
            "{h}-{} M MSL   /   {}   /   {}",
            h + 200,
            receipt(z),
            motion(z)
        ),
        &format!(
            "{}   /   PAIRED SLOT {}   /   {}",
            average(c),
            scan_stamp(1 - c.n, reading(1 - c.n, c.place(), c.t, c.a).second),
            value(reading(1 - c.n, c.place(), c.t, c.a), c.speed)
        ),
    );
    labels(b, q, p, c);
    display::footer(
        b,
        r,
        "BIOLOGICAL RADAR ESTIMATES   /   NO SPECIES IDS OR TRACKS   /   BLANKS = UNAVAILABLE",
    );
}
fn pick_norm((x, y): P, p: Table) -> Option<Pick> {
    if (XL..XR).contains(&x) {
        for n in 0..2 {
            if (top(n)..=ay(n, 0)).contains(&y) {
                let t = ((x - XL) / (XR - XL) * T as f32) as usize;
                let a = ((ay(n, 0) - y) / H * A as f32) as usize;
                return Some(Pick::Cell(n, t.min(T - 1), a.min(A - 1)));
            }
        }
    }
    if (0.862..=0.916).contains(&y) {
        for k in 0..4 {
            if (layer_x(k, 0)..layer_x(k, A)).contains(&x) {
                return Some(Pick::Layer(
                    k,
                    (((x - layer_x(k, 0)) / 0.0207) as usize).min(A - 1),
                ));
            }
        }
    }
    if (0.039..0.970).contains(&x) && (0.803..0.925).contains(&y) {
        return Some(Pick::Site((((x - 0.039) / 0.235) as usize).min(3)));
    }
    let dist = |k| {
        let (a, b) = p.site(k, level(p, k));
        (a - x).powi(2) + 0.55 * (b - y).powi(2)
    };
    let k = (0..4).min_by(|&a, &b| dist(a).total_cmp(&dist(b)))?;
    (dist(k) < 0.040_f32.powi(2)).then_some(Pick::Site(k))
}
pub(super) fn pick(hit: display::Hit, s: &SceneState) -> Option<Pick> {
    pick_norm(hit.point, Table::new(s.camera, current(s).group()))
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn genuine_scans_and_missing_values() {
        let r = reading(1, 0, 10, 1);
        assert_eq!(
            r,
            Reading {
                second: 9036,
                density: 4322,
                speed: 2548,
                bearing: 2390
            }
        );
        assert_eq!(scan_stamp(1, r.second), "OCT 04 20:30:36 UTC");
        let mut total = 0;
        for n in 0..2 {
            for k in 0..4 {
                for t in 0..T {
                    for a in 0..A {
                        total += usize::from(reading(n, k, t, a).density != NA);
                    }
                }
            }
        }
        assert_eq!(total, 3819);
        assert_eq!(reading(0, 2, 0, 0).second, NA);
        assert_eq!(reading(0, 0, 10, 1).density, 0);
    }
    #[test]
    fn available_slot_means_keep_zeros_and_skip_missing_vectors() {
        let p = Table::new(OrbitCamera::default(), 0);
        let d = mean(0, 2, 0, false);
        assert!(d.count > 0 && d.count < T);
        assert!(mean(0, 0, 1, true).count < mean(0, 0, 1, false).count);
        assert_eq!(measure(reading(0, 0, 10, 1), false), Some(0.));
        for k in 0..4 {
            for a in 0..A {
                assert_eq!(
                    pick_norm((layer_x(k, a) + 0.01, 0.89), p),
                    Some(Pick::Layer(k, a))
                );
            }
        }
    }

    #[test]
    fn every_site_is_selectable_on_its_own_relief() {
        assert_eq!(PLACES.len(), AREAS.len() * GROUP);
        for i in 0..PLACES.len() {
            let mut c = Ctrl::default();
            c.locate(i);
            assert_eq!(c.place(), i);
            assert_ne!(reading(c.n, c.place(), c.t, c.a).density, NA);
            let p = Table::new(OrbitCamera::default(), c.group());
            let (x, y) = p.world(c.k);
            assert!(x.abs() < 1. && y.abs() < 1.);
            assert_eq!(
                pick_norm(p.site(c.k, level(p, c.k)), p),
                Some(Pick::Site(c.k))
            );
            c.action(WidgetOp::Tab(1), 0);
            c.locate(i);
            assert_eq!(c.place(), i / GROUP * GROUP + (i + 1) % GROUP);
        }
    }

    #[test]
    fn tracking_opens_bordeaux_and_peer_controls_preserve_the_view() {
        let snapshots = std::collections::BTreeMap::new();
        let mut track = crate::tracking::Tracking::default();
        track.place = 1;
        let mut c = current(&SceneState::demo_for_test(&snapshots, &track));
        assert_eq!(PLACES[c.place()].id, "frbor");
        assert_eq!(reading(c.n, c.place(), c.t, c.a).density, 560);
        c.action(WidgetOp::Tab(1), 0);
        track.observatory = super::super::Control::MigrationRadar(c);
        assert_eq!(
            current(&SceneState::demo_for_test(&snapshots, &track)).place(),
            2
        );
    }

    #[test]
    fn both_nights_have_real_observations_and_vectors_at_each_site() {
        let mut total = [0; 3];
        for n in 0..2 {
            for k in 0..PLACES.len() {
                let mut covered = 0;
                for t in 0..T {
                    covered += usize::from(reading(n, k, t, 0).second != NA);
                }
                assert!(covered >= 40);
                total[0] += covered;
                for (v, speed) in [false, true].into_iter().enumerate() {
                    let cells: usize = (0..A).map(|a| mean(n, k, a, speed).count).sum();
                    assert!(cells > 0);
                    total[v + 1] += cells;
                }
            }
        }
        assert_eq!(total, [4599, 44694, 26785]);
    }
    #[test]
    fn paired_curtain_picks_same_time_and_altitude() {
        let p = Table::new(OrbitCamera::default(), 0);
        let mut c = Ctrl::default();
        let x = (tx(10) + tx(11)) * 0.5;
        let y = (ay(0, 1) + ay(0, 2)) * 0.5;
        c.set(pick_norm((x, y), p).unwrap(), 0);
        assert_eq!((c.n, c.t, c.a), (0, 10, 1));
        c.action(WidgetOp::Tour, 5);
        assert_eq!(c.current(27).t, 12);
        c.action(WidgetOp::Tour, 27);
        assert_eq!(c.current(800).t, 12);
        c.action(WidgetOp::View, 800);
        assert!(c.speed);
    }
}
