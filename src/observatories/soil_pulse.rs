//! NOAA USCRN hourly rain, volumetric water and temperature at five sampled depths.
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
    theme::{self, MINT, MUTED, TEAL},
};
use ratatui::{buffer::Buffer, layout::Rect};

use super::display::{self, inks, label as text_at, line, px, quad, rect};
pub(super) const BANDS: (u16, u16) = (3, 1);
pub(super) const KEYS: crate::keymap::WidgetKeys =
    super::keys("Station", "Hour", "Water/Temp", "Peak", Some("Depth"));
pub(super) const SOURCES: &[&str] = &[
    "NOAA USCRN / 30 STORM PAIRS / 2018, 2021 & 2023 / HOURLY02",
    URL,
    "Point sensors at measured depths. Source gaps stay blank. Time is the end of each UTC hour.",
];

impl Ctrl {
    pub(super) fn is_3d(self) -> bool {
        true
    }
}

const URL: &str = "https://www.ncei.noaa.gov/access/crn/products.html";
const TAG: u16 = Ctrl::TAG;
const T: usize = 96;
const D: usize = 5;
static RAW: std::sync::LazyLock<Vec<u8>> =
    archive_bytes!("soil_pulse/observations.bin", PLACES.len() * T * 22);
const DEPTH: [usize; D] = [5, 10, 20, 50, 100];
include!(concat!(
    env!("WORLDDATA_FIXTURES_DIR"),
    "/soil_pulse/stations.rs"
));
const XL: f32 = 0.558;
const XR: f32 = 0.957;
const RT: f32 = 0.139;
const RB: f32 = 0.312;
const CT: f32 = 0.382;
const CB: f32 = 0.656;
const LT: f32 = 0.748;
const LB: f32 = 0.899;
type P = (f32, f32);
type Ink = [u8; 3];
fn data(k: usize, t: usize, i: usize) -> Option<f32> {
    let j = 22 * (k * T + t) + 2 * i;
    let v = i16::from_le_bytes([RAW[j], RAW[j + 1]]);
    (v != i16::MIN).then(|| f32::from(v) * 0.1)
}
fn rain(k: usize, t: usize) -> Option<f32> {
    data(k, t, 0)
}
// A source VWC thousandth is a tenth of one volume percent.
fn value(k: usize, t: usize, z: usize, temp: bool) -> Option<f32> {
    data(k, t, 1 + z + if temp { D } else { 0 })
}
fn stamp(k: usize, t: usize) -> String {
    let (m, d, y) = DATES[k];
    let hr = t + 1;
    format!("{m} {:02} {y} {:02}:00 UTC", d + hr / 24, hr % 24)
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Pick {
    Site(usize),
    Slot(usize, usize),
    Time(usize),
    Depth(usize),
}
#[derive(Clone, Copy, Debug, Eq, PartialEq, Hash)]
pub(crate) struct Ctrl {
    anchor: u8,
    k: usize,
    t: usize,
    z: usize,
    temp: bool,
    tour: Option<u64>,
}
impl Default for Ctrl {
    fn default() -> Self {
        Self {
            anchor: 0,
            k: 0,
            t: PEAK[0],
            z: 0,
            temp: false,
            tour: None,
        }
    }
}
impl Ctrl {
    // Each place opens at its own peak. Switching to its paired station or
    // scrubbing between hours leaves this anchor unchanged on subsequent reads.
    pub(super) fn locate(&mut self, index: usize) {
        let index = if index < PLACES.len() { index } else { 0 };
        if usize::from(self.anchor) != index {
            self.anchor = index as u8;
            self.k = index;
            self.t = PEAK[index];
            self.tour = None;
        }
    }

    pub(crate) fn place(self) -> usize {
        self.k
    }

    fn partner(self) -> usize {
        // Each adjacent pair occupies two consecutive rows in the archive.
        self.k ^ 1
    }

    // The storms can have different dates. Compare only actual observations
    // at the same signed number of hours from each station's rainfall peak.
    fn peer(self) -> Option<Self> {
        let k = self.partner();
        let t = (self.t + PEAK[k]).checked_sub(PEAK[self.k])?;
        (t < T).then_some(Self { k, t, ..self })
    }
    fn offset(self) -> i32 {
        self.t as i32 - PEAK[self.k] as i32
    }

    fn current(mut self, t: u64) -> Self {
        if let Some(a) = self.tour {
            self.t = (self.t + (t.saturating_sub(a) / 10 % T as u64) as usize) % T;
        }
        self
    }
    pub(super) fn set(&mut self, p: Pick, t: u64) {
        *self = self.current(t);
        match p {
            Pick::Site(k) => {
                self.k = k.min(PLACES.len() - 1);
                self.t = PEAK[self.k];
            }
            Pick::Slot(i, z) => {
                self.t = i.min(T - 1);
                self.z = z.min(D - 1);
            }
            Pick::Time(i) => self.t = i.min(T - 1),
            Pick::Depth(z) => self.z = z.min(D - 1),
        }
        self.tour = None;
    }
    pub(super) fn action(&mut self, op: WidgetOp, t: u64) {
        let c = self.current(t);
        match op {
            WidgetOp::Tab(_) => self.set(Pick::Site(c.partner()), t),
            WidgetOp::Item(d) => self.set(Pick::Time(c.t.saturating_add_signed(d.into())), t),
            WidgetOp::Zoom(d) => self.set(Pick::Depth(c.z.saturating_add_signed(d.into())), t),
            WidgetOp::Verb => self.set(Pick::Time(if c.t == PEAK[c.k] { 0 } else { PEAK[c.k] }), t),
            WidgetOp::View => self.temp = !self.temp,
            WidgetOp::Tour => {
                *self = c;
                self.tour = self.tour.is_none().then_some(t);
            }
            _ => {}
        }
    }
}
fn color(v: f32, temp: bool) -> Ink {
    let u = (v / 55.).clamp(0., 1.);
    if temp {
        if u < 0.55 {
            lerp_rgb(
                crate::holo::stage25d::scale_rgb(inks().blue, 0.38),
                inks().warm,
                u / 0.55,
            )
        } else {
            lerp_rgb(inks().warm, inks().alert, (u - 0.55) / 0.45)
        }
    } else if u < 0.48 {
        lerp_rgb(
            crate::holo::stage25d::scale_rgb(inks().violet, 0.35),
            inks().shelf,
            u / 0.48,
        )
    } else {
        lerp_rgb(inks().shelf, inks().frost, (u - 0.48) / 0.52)
    }
}
#[derive(Clone, Copy)]
struct Core(OrthoCam25);
impl Core {
    fn new(c: OrbitCamera) -> Self {
        Self(display::camera(
            -0.46 + (c.yaw_off * 0.42).clamp(-0.38, 0.67),
            (0.59 + c.pitch_off * 0.32).clamp(0.34, 0.84),
            0.245,
            0.480,
            1.,
            9.,
        ))
    }
    fn p(self, x: f32, h: f32, z: f32) -> (P, f32) {
        let c = self.0;
        let ((a, b), d, _) = c.project((x, h, z));
        ((c.cx + (a - c.cx) * 0.163, c.cy + (b - c.cy) * 0.239), d)
    }
    fn h(z: usize) -> f32 {
        0.99 - z as f32 * 0.45
    }
    fn led(self, z: usize) -> P {
        self.p(-0.40, Self::h(z) + 0.008, 0.68).0
    }
    fn face(self, z: usize) -> P {
        self.p(0., Self::h(z) - 0.07, 0.70).0
    }
}
fn plate(f: &mut PixelFb, p: Core, h: f32, ink: Ink, available: bool, selected: bool) {
    let cs = [(-0.69, -0.63), (0.69, -0.63), (0.69, 0.63), (-0.69, 0.63)];
    let top = cs.map(|(x, z)| p.p(x, h, z));
    let base = cs.map(|(x, z)| p.p(x, h - 0.135, z));
    let mut sides = [0, 1, 2, 3];
    sides.sort_by(|&i, &j| {
        ((top[i].1 + top[(i + 1) % 4].1) * 0.5).total_cmp(&((top[j].1 + top[(j + 1) % 4].1) * 0.5))
    });
    for i in sides {
        let j = (i + 1) % 4;
        let shade = [0.42, 0.53, 0.68, 0.52][i];
        quad(
            f,
            [top[i].0, top[j].0, base[j].0, base[i].0],
            scale_rgb(ink, shade),
            0.94,
        );
        line(f, base[i].0, base[j].0, scale_rgb(ink, 0.85), 0.75);
    }
    quad(
        f,
        top.map(|a| a.0),
        ink,
        if available { 0.90 } else { 0.53 },
    );
    for i in 0..4 {
        line(
            f,
            top[i].0,
            top[(i + 1) % 4].0,
            if selected { inks().text } else { ink },
            0.86,
        );
    }
    if available {
        for x in [-0.44, -0.22, 0., 0.22, 0.44] {
            line(
                f,
                p.p(x, h + 0.002, -0.60).0,
                p.p(x, h + 0.002, 0.60).0,
                inks().text,
                0.14,
            );
        }
    }
}
fn tx(i: usize) -> f32 {
    XL + (XR - XL) * i as f32 / T as f32
}
fn mid(i: usize) -> f32 {
    (tx(i) + tx(i + 1)) * 0.5
}
fn dy(z: usize) -> f32 {
    CT + (CB - CT) * z as f32 / D as f32
}
fn ry(v: f32) -> f32 {
    RB - (RB - RT) * (v / 50.).clamp(0., 1.)
}
fn sy(v: f32) -> f32 {
    LB - (LB - LT) * (v / 55.).clamp(0., 1.)
}
fn backdrop(f: &mut PixelFb, p: Core, c: Ctrl) {
    f.fill_bg(color_rgb(theme::pal().night_bg));
    let edge = color_rgb(theme::pal().edge);
    line(f, (0.026, 0.071), (0.973, 0.071), edge, 0.88);
    line(f, (0.488, 0.10), (0.488, 0.941), edge, 0.73);
    line(f, (0.026, 0.957), (0.973, 0.957), edge, 0.64);
    for y in [0.12, 0.20, 0.28, 0.36, 0.44, 0.52, 0.60, 0.68, 0.76, 0.84] {
        line(f, (0.048, y), (0.461, y), inks().dim, 0.13);
    }
    for x in [-0.71, 0.71] {
        line(
            f,
            p.p(x, -1.08, -0.64).0,
            p.p(x, 1.13, -0.64).0,
            inks().dim,
            0.55,
        );
    }
    plate(f, p, -1.02, inks().edge, true, false);
    for (a, b) in [(RT, RB), (CT, CB), (LT, LB)] {
        rect(f, (XL, a), (XR, b), inks().bed, 0.91);
    }
    heat_grid(f, c);
    axes(f, c);
}
fn heat_grid(f: &mut PixelFb, c: Ctrl) {
    for i in 0..T {
        if let Some(r) = rain(c.k, i).filter(|v| *v > 0.) {
            rect(f, (tx(i), ry(r)), (tx(i + 1), RB), inks().cool, 0.82);
        }
        for z in 0..D {
            if let Some(v) = value(c.k, i, z, c.temp) {
                rect(
                    f,
                    (tx(i), dy(z)),
                    (tx(i + 1), dy(z + 1)),
                    color(v, c.temp),
                    0.87,
                );
            }
        }
    }
    let x = mid(PEAK[c.k]);
    line(f, (x, RT), (x, RB), inks().warm, 0.78);
}
fn axes(f: &mut PixelFb, c: Ctrl) {
    for i in (0..=T).step_by(24) {
        let x = tx(i);
        for (a, b) in [(RT, RB), (CT, CB), (LT, LB)] {
            line(f, (x, a), (x, b), inks().dim, 0.47);
        }
    }
    for z in 0..=D {
        line(f, (XL, dy(z)), (XR, dy(z)), inks().dim, 0.37);
    }
    for (a, b) in [(RT, RB), (LT, LB)] {
        for y in [a, (a + b) * 0.5, b] {
            line(f, (XL, y), (XR, y), inks().dim, 0.37);
        }
    }
    for i in 0..40 {
        let x = 0.058 + 0.303 * i as f32 / 40.;
        let r = 0.058 + 0.303 * (i + 1) as f32 / 40.;
        rect(
            f,
            (x, 0.893),
            (r, 0.913),
            color(55. * i as f32 / 39., c.temp),
            0.95,
        );
    }
}
fn receipt(c: Ctrl, z: usize) -> String {
    value(c.k, c.t, z, c.temp).map_or("NO READING".into(), |v| {
        format!("{v:.1} {}", if c.temp { "C" } else { "% VOL" })
    })
}
fn overlays(f: &mut PixelFb, p: Core, c: Ctrl) {
    for z in (0..D).rev() {
        let v = value(c.k, c.t, z, c.temp);
        let ink = v.map_or(inks().grid, |a| color(a, c.temp));
        plate(f, p, Core::h(z), ink, v.is_some(), z == c.z);
        let pp = p.led(z);
        let (x, y) = px(f, pp);
        if z == c.z {
            f.ring_aa(x, y, 6.9, inks().text, 0.82, 3.0, 0.90, true);
        }
        if v.is_some() {
            f.pixel_blip(x, y, inks().text, ink, 1);
        }
        let q = (0.375, pp.1 - 0.018);
        line(f, (pp.0 + 0.032, pp.1), q, ink, 0.66);
        line(f, q, (0.416, q.1), ink, 0.62);
    }
    let ccolor = if c.temp { inks().warm } else { inks().primary };
    for i in 1..T {
        if let (Some(a), Some(b)) = (value(c.k, i - 1, c.z, c.temp), value(c.k, i, c.z, c.temp)) {
            let l = mid(i - 1);
            let r = mid(i);
            quad(f, [(l, sy(a)), (r, sy(b)), (r, LB), (l, LB)], ccolor, 0.23);
            line(f, (l, sy(a)), (r, sy(b)), ccolor, 0.96);
        }
    }
    peer_trace(f, c);
    let x = mid(c.t);
    for (a, b) in [(RT, RB), (CT, CB), (LT, LB)] {
        line(f, (x, a), (x, b), inks().text, 0.60);
    }
    let l = tx(c.t);
    let r = tx(c.t + 1);
    let a = dy(c.z);
    let b = dy(c.z + 1);
    line(f, (l, a), (r, a), inks().text, 1.);
    line(f, (l, b), (r, b), inks().text, 1.);
    line(f, (l, a), (l, b), inks().text, 1.);
    line(f, (r, a), (r, b), inks().text, 1.);
    if let Some(v) = value(c.k, c.t, c.z, c.temp) {
        let (x, y) = px(f, (x, sy(v)));
        f.ring_aa(x, y, 6.4, ccolor, 0.82, 3., 0.88, true);
        f.pixel_blip(x, y, inks().text, ccolor, 1);
    }
}
fn peer_trace(f: &mut PixelFb, c: Ctrl) {
    let ink = inks().violet;
    for i in 0..T {
        let Some(peer) = (Ctrl { t: i, ..c }).peer() else {
            continue;
        };
        let Some(v) = value(peer.k, peer.t, peer.z, peer.temp) else {
            continue;
        };
        if i % 3 != 2 {
            line(f, (tx(i), sy(v)), (tx(i + 1), sy(v)), ink, 0.86);
        }
        if i == c.t {
            let (x, y) = px(f, (mid(i), sy(v)));
            f.pixel_blip(x, y, ink, inks().text, 2);
        }
    }
}
fn native(f: &mut PixelFb, p: Core, c: Ctrl, moving: bool) {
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
                c.k as u64,
                u64::from(c.temp),
            ]),
        },
        moving,
        |f| backdrop(f, p, c),
    );
    overlays(f, p, c);
}
fn current(s: &SceneState) -> Ctrl {
    Ctrl::read(s).current(s.tick)
}
fn labels(b: &mut Buffer, r: Rect, p: Core, c: Ctrl) {
    text_at(
        b,
        r,
        (0.027, 0.011),
        "SENSOR STACK / SCHEMATIC SPACING",
        TEAL,
    );
    text_at(b, r, (0.513, 0.011), "HOURLY PRECIP / MM", TEAL);
    text_at(
        b,
        r,
        (0.516, 0.354),
        if c.temp {
            "SOIL TEMPERATURE / C"
        } else {
            "VOLUMETRIC WATER / % VOL"
        },
        TEAL,
    );
    text_at(
        b,
        r,
        (0.510, 0.700),
        &format!(
            "{} CM TRACE / {}",
            DEPTH[c.z],
            if c.temp { "C" } else { "% VOL" }
        ),
        TEAL,
    );
    for (z, d) in DEPTH.into_iter().enumerate() {
        let yy = (dy(z) + dy(z + 1)) * 0.5;
        let active = z == c.z;
        text_at(
            b,
            r,
            (0.517, yy - 0.017),
            &d.to_string(),
            if active { MINT } else { MUTED },
        );
        let (_, y) = p.led(z);
        text_at(
            b,
            r,
            (0.334, y - 0.040),
            &format!(
                "{}{:>3} CM  {}",
                if active { ">" } else { " " },
                d,
                value(c.k, c.t, z, c.temp).map_or_else(|| "--".into(), |v| format!("{v:.1}"))
            ),
            if active { MINT } else { TEAL },
        );
    }
    text_at(b, r, (0.521, RT - 0.011), "50", MUTED);
    text_at(b, r, (0.521, RB - 0.016), "0", MUTED);
    text_at(b, r, (0.521, LT - 0.008), "55", MUTED);
    text_at(b, r, (0.521, LB - 0.010), "0", MUTED);
    let (m, d, _) = DATES[c.k];
    for j in 0..4 {
        text_at(
            b,
            r,
            (tx(j * 24) + 0.005, 0.928),
            &format!("{m} {:02}", d + j),
            MUTED,
        );
    }
    text_at(b, r, (0.025, 0.891), "0", MUTED);
    text_at(
        b,
        r,
        (0.368, 0.891),
        if c.temp { "55 C" } else { "55% VOL" },
        MUTED,
    );
}
fn precipitation(c: Ctrl) -> String {
    rain(c.k, c.t).map_or_else(|| "RAIN N/A".into(), |mm| format!("RAIN {mm:.1} mm"))
}
fn comparison(c: Ctrl) -> String {
    let v = c
        .peer()
        .map_or_else(|| "OUTSIDE WINDOW".into(), |q| receipt(q, q.z));
    format!(
        "DASHES   /   {}   /   {:+} H FROM LOCAL RAIN PEAK   /   {v}",
        SITE[c.partner()],
        c.offset()
    )
}
fn compact(b: &mut Buffer, r: Rect, c: Ctrl) {
    let area = display::readout(
        b,
        r,
        &[
            SITE[c.k],
            &format!("{} CM  {}", DEPTH[c.z], receipt(c, c.z)),
            &precipitation(c),
            &stamp(c.k, c.t),
            &format!("{:+} H FROM RAIN PEAK", c.offset()),
            SITE[c.partner()],
            &c.peer()
                .map_or_else(|| "OUTSIDE WINDOW".into(), |q| receipt(q, q.z)),
            "PAIRED BY PEAK HOUR",
        ],
    );
    let label = if c.temp {
        "SOIL C / 96 HOURS"
    } else {
        "WATER % VOL / 96 HOURS"
    };
    let h = if area.height >= 10 {
        area.height / 2
    } else {
        area.height
    };
    display::plot(b, Rect { height: h, ..area }, label, T, c.t, |i| {
        value(c.k, i, c.z, c.temp)
    });
    display::plot(
        b,
        Rect {
            y: area.y + h,
            height: area.height - h,
            ..area
        },
        "RAIN mm / 96 HOURS",
        T,
        c.t,
        |i| rain(c.k, i),
    );
}
pub(super) fn render(b: &mut Buffer, r: Rect, s: &SceneState) {
    let c = current(s);
    let Some(plot) = Ctrl::canvas(r, s) else {
        return compact(b, r, c);
    };
    let a = plot.area;
    let p = Core::new(s.camera);
    display::present(
        b,
        a,
        TAG,
        (c, p.0.sin_y.to_bits(), p.0.sin_p.to_bits()),
        |f| native(f, p, c, s.camera.moving()),
    );
    if let Some(r) = plot.summary {
        return compact(b, r, c);
    }
    let sum = (0..T)
        .map(|i| rain(c.k, i))
        .sum::<Option<f32>>()
        .map_or_else(|| "INCOMPLETE".into(), |v| format!("{v:.1} mm"));
    display::header(
        b,
        r,
        &format!(
            "NOAA USCRN   /   {}   /   HOUR ENDING   /   {}",
            SITE[c.k],
            display::mode(c.tour)
        ),
        &format!(
            "{}   /   {} CM   /   {}",
            stamp(c.k, c.t),
            DEPTH[c.z],
            receipt(c, c.z)
        ),
        &format!(
            "{}   /   96H TOTAL {sum}   /   PEAK {}",
            precipitation(c),
            stamp(c.k, PEAK[c.k])
        ),
    );
    labels(b, a, p, c);
    display::footer(b, r, &comparison(c));
}
fn pick_norm((x, y): P, p: Core) -> Option<Pick> {
    if (XL..XR).contains(&x) {
        let i = (((x - XL) / (XR - XL) * T as f32) as usize).min(T - 1);
        if (CT..CB).contains(&y) {
            let z = (((y - CT) / (CB - CT) * D as f32) as usize).min(D - 1);
            return Some(Pick::Slot(i, z));
        }
        if (RT..=RB).contains(&y) || (LT..=0.936).contains(&y) {
            return Some(Pick::Time(i));
        }
    }
    if !(0.071..=0.473).contains(&x) || !(0.111..=0.860).contains(&y) {
        return None;
    }
    let dist = |z| {
        let q = p.face(z);
        (q.1 - y).abs()
    };
    let z = (0..D).min_by(|&a, &b| dist(a).total_cmp(&dist(b)))?;
    (dist(z) < 0.054).then_some(Pick::Depth(z))
}
pub(super) fn pick(hit: display::Hit, s: &SceneState) -> Option<Pick> {
    pick_norm(hit.point, Core::new(s.camera))
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn exact_sources_and_gaps() {
        assert_eq!(stamp(1, 47), "JUL 03 2021 00:00 UTC");
        assert!((rain(0, 82).unwrap() - 43.1).abs() < 0.001);
        assert!((value(1, 47, 0, false).unwrap() - 23.7).abs() < 0.001);
        assert!((value(1, 47, 1, false).unwrap() - 16.3).abs() < 0.001);
        assert_eq!(value(0, 95, 4, false), None);
        assert!((0..T).all(|t| value(1, t, 4, false).is_none() && value(1, t, 4, true).is_none()));
        let r = (0..T).map(|t| rain(0, t).unwrap()).sum::<f32>();
        assert!((r - 206.6).abs() < 0.001);
    }
    #[test]
    fn comparisons_require_overlapping_offsets_and_keep_probe_gaps() {
        let c = Ctrl::default();
        let peer = c.peer().unwrap();
        assert_eq!(peer.t, PEAK[1]);
        assert_eq!(peer.peer(), Some(c));
        assert!(Ctrl { t: 0, ..c }.peer().is_none());
        assert!(Ctrl { t: 95, ..peer }.peer().is_none());
        for (i, &peak) in PEAK.iter().enumerate() {
            let max = (0..T).filter_map(|t| rain(i, t)).reduce(f32::max);
            assert_eq!(rain(i, peak), max);
        }
    }
    #[test]
    fn each_place_anchors_a_peak_and_keeps_its_partner_after_reads() {
        assert_eq!(PLACES.len(), 60);
        assert_eq!(SITE.len(), PLACES.len());
        assert_eq!(DATES.len(), PLACES.len());
        assert_eq!(PEAK.len(), PLACES.len());
        for (i, &peak) in PEAK.iter().enumerate() {
            let mut c = Ctrl::default();
            c.locate(i);
            assert_eq!((c.k, c.t), (i, peak));
            assert_eq!(c.peer().unwrap().peer(), Some(c));
            assert!(value(i, peak, 0, false).is_some());
            c.action(WidgetOp::Tab(1), 0);
            c.action(WidgetOp::Item(1), 1);
            c.locate(i);
            assert_eq!((c.place(), c.t), (i ^ 1, PEAK[i ^ 1] + 1));
            c.action(WidgetOp::Verb, 2);
            assert_eq!(c.offset(), 0);
        }
    }
    #[test]
    fn nondefault_place_reads_real_storm_and_blanks_in_compact_mode() {
        let snapshots = std::collections::BTreeMap::new();
        let mut track = crate::tracking::Tracking::default();
        track.place = 3;
        let st = SceneState::demo_for_test(&snapshots, &track);
        let c = current(&st);
        assert_eq!(stamp(c.k, c.t), "NOV 02 2023 14:00 UTC");
        assert_eq!(receipt(c, 0), "33.4 % VOL");
        assert_eq!(receipt(c, 4), "NO READING");
        assert_eq!(precipitation(c), "RAIN 25.1 mm");
        let r = Rect::new(0, 0, 52, 18);
        let mut b = Buffer::empty(r);
        compact(&mut b, r, c);
        let text: String = b.content.iter().map(|cell| cell.symbol()).collect();
        assert!(text.contains("QUINAULT 4 NE") && text.contains("KENAI 29 ENE"));
    }

    #[test]
    fn linked_depth_time_click_and_tour_lock() {
        let p = Core::new(OrbitCamera::default());
        let mut c = Ctrl::default();
        let pick = pick_norm((mid(42), (dy(2) + dy(3)) * 0.5), p).unwrap();
        c.set(pick, 0);
        assert_eq!((c.t, c.z), (42, 2));
        c.action(WidgetOp::Tour, 4);
        assert_eq!(c.current(25).t, 44);
        c.action(WidgetOp::Tour, 25);
        assert_eq!(c.current(999).t, 44);
        c.action(WidgetOp::Tab(1), 999);
        assert_eq!((c.k, c.t, c.z), (1, 46, 2));
    }
}
