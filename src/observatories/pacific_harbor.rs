//! July 30, 2025 coastal tide gauges. Each series has its own fixed reference.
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
    theme::{self, MUTED, TEAL, bold, fg},
};
use ratatui::{buffer::Buffer, layout::Rect};

use super::display::{self, inks, label as at, line, px, quad, rect, rgb};
pub(super) const BANDS: (u16, u16) = (3, 1);
pub(super) const KEYS: crate::keymap::WidgetKeys =
    super::keys("Gauge", "Minute", "Trace", "Extremes", Some("30 min"));
pub(super) const SOURCES: &[&str] = &[
    "NOAA CO-OPS / FOUR HAWAIIAN GAUGES / JULY 2025 EVENT",
    URL,
    "Station-centered residuals are not run-up or a real-time warning. ETOPO is exaggerated relief.",
];

impl Ctrl {
    pub(super) fn is_3d(self) -> bool {
        true
    }
}

const URL: &str = "https://www.ncei.noaa.gov/products/natural-hazards/tsunamis-earthquakes-volcanoes/tsunamis/recent-significant-events/kamchatka-jul-2025-tsunami-dart-summary";
const TAG: u16 = Ctrl::TAG;
const MINS: usize = 1440;
const NX: usize = 134;
const NY: usize = 83;
static RES: std::sync::LazyLock<Vec<u8>> =
    archive_bytes!("pacific_harbor/hawaii-residual.i16le", 4 * MINS * 2);
static BASE: std::sync::LazyLock<Vec<u8>> = archive_bytes!("pacific_harbor/baseline.i32le", 16);
static DEM: std::sync::LazyLock<Vec<u8>> =
    archive_bytes!("pacific_harbor/hawaii-etopo.i16le", NX * NY * 2);
const W: f32 = -160.24792;
const E: f32 = -154.70625;
const N: f32 = 22.297916;
const S: f32 = 18.88125;
const XL: f32 = 0.552;
const XR: f32 = 0.951;
const YTOP: f32 = 0.2;
const H: f32 = 0.117;
const STEP: f32 = 0.174;
const LIMIT: f32 = 2.0;
fn series_inks() -> [Ink; 4] {
    let k = inks();
    [k.blue, k.primary, k.warm, k.violet]
}
type Ink = [u8; 3];
type P = (f32, f32);

struct Site {
    id: &'static str,
    short: &'static str,
    name: &'static str,
    lon: f32,
    lat: f32,
}
const SITES: [Site; 4] = [
    Site {
        id: "1611400",
        short: "NAW",
        name: "NAWILIWILI",
        lon: -159.3561,
        lat: 21.9544,
    },
    Site {
        id: "1612340",
        short: "HNL",
        name: "HONOLULU",
        lon: -157.86453,
        lat: 21.303333,
    },
    Site {
        id: "1615680",
        short: "KAH",
        name: "KAHULUI",
        lon: -156.469,
        lat: 20.894945,
    },
    Site {
        id: "1617760",
        short: "HIL",
        name: "HILO",
        lon: -155.05556,
        lat: 19.730278,
    },
];
const TROUGH: [usize; 4] = [353, 553, 369, 384];
const CREST: [usize; 4] = [359, 423, 386, 429];
fn get16(bytes: &[u8], n: usize) -> i16 {
    i16::from_le_bytes([bytes[n * 2], bytes[n * 2 + 1]])
}
fn obs(g: usize, t: usize) -> Option<f32> {
    let raw = get16(&RES, g * MINS + t);
    (raw != i16::MIN).then(|| f32::from(raw) * 0.0001)
}
fn reference(g: usize) -> f32 {
    i32::from_le_bytes(BASE.as_chunks::<4>().0[g]) as f32 / 20_000.
}
fn delta(g: usize, t: usize) -> Option<f32> {
    obs(g, t).map(|r| r - reference(g))
}
fn clock(t: usize) -> String {
    format!("{:02}:{:02}", t / 60, t % 60)
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) enum Pick {
    Site(usize),
    Time(usize, usize),
}
#[derive(Clone, Copy, Debug, Eq, PartialEq, Hash)]
enum View {
    Day,
    Range,
    Detail,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Hash)]
struct Window {
    first: usize,
    span: usize,
}

impl Window {
    fn tx(self, minute: usize) -> f32 {
        XL + (XR - XL) * (minute - self.first) as f32 / self.span as f32
    }
    fn minute(self, x: f32) -> usize {
        self.first + (((x - XL) / (XR - XL)).clamp(0., 1.) * self.span as f32).round() as usize
    }
    fn last(self) -> usize {
        self.first + self.span
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Hash)]
pub(crate) struct Ctrl {
    gauge: usize,
    minute: usize,
    view: View,
    tour: Option<u64>,
}
impl Default for Ctrl {
    fn default() -> Self {
        Self {
            gauge: 2,
            minute: TROUGH[2],
            view: View::Day,
            tour: None,
        }
    }
}
impl Ctrl {
    // Keep the zoomed trace stationary between hour boundaries. Both day
    // endpoints retain 121 samples, even at the first and last minute.
    fn window(self) -> Window {
        if self.view == View::Detail {
            let span = 120;
            let first = (self.minute / 60 * 60)
                .saturating_sub(30)
                .min(MINS - 1 - span);
            Window { first, span }
        } else {
            Window {
                first: 0,
                span: MINS - 1,
            }
        }
    }
    fn current(mut self, tick: u64) -> Self {
        if let Some(start) = self.tour {
            self.minute =
                (self.minute + ((tick.saturating_sub(start) / 5) % MINS as u64) as usize) % MINS;
        }
        self
    }
    pub(super) fn set(&mut self, p: Pick, tick: u64) {
        *self = self.current(tick);
        self.tour = None;
        match p {
            Pick::Site(g) => self.gauge = g.min(3),
            Pick::Time(t, g) => {
                self.gauge = g.min(3);
                self.minute = t.min(MINS - 1);
            }
        }
    }
    pub(super) fn action(&mut self, op: WidgetOp, tick: u64) {
        let c = self.current(tick);
        match op {
            WidgetOp::Tab(d) => {
                self.set(Pick::Site((c.gauge as i8 + d).rem_euclid(4) as usize), tick)
            }
            WidgetOp::Item(d) => self.set(
                Pick::Time(c.minute.saturating_add_signed(d.into()), c.gauge),
                tick,
            ),
            WidgetOp::Zoom(d) => self.set(
                Pick::Time(c.minute.saturating_add_signed(isize::from(d) * 30), c.gauge),
                tick,
            ),
            WidgetOp::Verb => {
                let g = c.gauge;
                self.set(
                    Pick::Time(
                        if c.minute == TROUGH[g] {
                            CREST[g]
                        } else {
                            TROUGH[g]
                        },
                        g,
                    ),
                    tick,
                );
            }
            WidgetOp::View => {
                self.view = match self.view {
                    View::Day => View::Range,
                    View::Range => View::Detail,
                    View::Detail => View::Day,
                }
            }
            WidgetOp::Tour => {
                *self = c;
                self.tour = self.tour.is_none().then_some(tick);
            }
            _ => (),
        }
    }
}
#[derive(Clone, Copy)]
struct Table(OrthoCam25);
impl Table {
    fn new(c: OrbitCamera) -> Self {
        let yaw = -0.15 + (c.yaw_off * 0.40).clamp(-0.28, 0.33);
        let pitch = (0.83 + c.pitch_off * 0.32).clamp(0.63, 1.04);
        Self(display::camera(yaw, pitch, 0.262, 0.442, 1., 10.))
    }
    fn at(self, x: f32, y: f32, h: f32) -> (P, f32) {
        let c = self.0;
        let ((a, b), d, _) = c.project((x, h, y));
        ((c.cx + 0.206 * (a - c.cx), c.cy + 0.321 * (b - c.cy)), d)
    }
    fn site(self, g: usize, h: f32) -> P {
        let s = &SITES[g];
        self.at(
            2. * (s.lon - W) / (E - W) - 1.,
            1. - 2. * (s.lat - S) / (N - S),
            h,
        )
        .0
    }
}
fn zb(x: usize, y: usize) -> f32 {
    f32::from(get16(&DEM, y * NX + x))
}
fn mesh_point(c: Table, x: usize, y: usize) -> (P, f32) {
    c.at(
        2. * x as f32 / (NX - 1) as f32 - 1.,
        2. * y as f32 / (NY - 1) as f32 - 1.,
        zb(x, y) / 15_500.,
    )
}
fn relief_ink(h: [f32; 4]) -> Ink {
    let mean = h.iter().sum::<f32>() * 0.25;
    let k = (0.88 + (h[0] + h[1] - h[2] - h[3]) * 0.00022 + (h[1] + h[2] - h[3] - h[0]) * 0.00009)
        .clamp(0.50, 1.35);
    let base = if mean >= 0. {
        lerp_rgb(
            crate::holo::stage25d::scale_rgb(inks().primary, 0.72),
            inks().soil,
            (mean / 3900.).sqrt(),
        )
    } else {
        lerp_rgb(
            inks().ocean,
            inks().shelf,
            (1. + mean / 6000.).clamp(0., 1.).powf(1.60),
        )
    };
    scale_rgb(base, k)
}
fn relief(f: &mut PixelFb, c: Table) {
    let corners = [(-1., -1.), (1., -1.), (1., 1.), (-1., 1.)];
    let base = corners.map(|(x, y)| c.at(x, y, -0.407).0);
    let skirt = corners.map(|(x, y)| c.at(x, y, -0.469).0);
    quad(f, skirt, inks().night, 0.84);
    quad(f, base, inks().wall, 0.92);
    for i in 0..4 {
        let j = (i + 1) % 4;
        quad(f, [base[i], base[j], skirt[j], skirt[i]], inks().wall, 0.95);
        line(f, base[i], base[j], inks().cool, 0.52);
    }
    let coords = |n: usize, end: usize| (n + 2).min(end);
    let mut faces = Vec::new();
    for y in (0..NY - 1).step_by(2) {
        for x in (0..NX - 1).step_by(2) {
            let (a, b) = (coords(x, NX - 1), coords(y, NY - 1));
            let indices = [(x, y), (a, y), (a, b), (x, b)];
            let q = indices.map(|(x, y)| mesh_point(c, x, y));
            let ink = relief_ink(indices.map(|(x, y)| zb(x, y)));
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

fn top(g: usize) -> f32 {
    YTOP + g as f32 * STEP
}
fn ty(g: usize, v: f32) -> f32 {
    top(g) + 0.5 * H * (1. - v / LIMIT)
}
fn rx(v: f32) -> f32 {
    XL + (XR - XL) * (0.5 + 0.5 * v / LIMIT)
}
fn chart(f: &mut PixelFb, view: View, win: Window) {
    for (g, ink) in series_inks().into_iter().enumerate() {
        let y = top(g);
        rect(f, (XL, y), (XR, y + H), inks().wall, 0.87);
        if view == View::Range {
            let mid = y + 0.5 * H;
            for v in [-2., -1., 0., 1., 2.] {
                line(
                    f,
                    (rx(v), y),
                    (rx(v), y + H),
                    inks().dim,
                    if v == 0. { 0.72 } else { 0.28 },
                );
            }
            let lo = rx(delta(g, TROUGH[g]).unwrap());
            let hi = rx(delta(g, CREST[g]).unwrap());
            rect(f, (lo, mid - 0.021), (hi, mid + 0.021), ink, 0.22);
            line(f, (lo, mid), (hi, mid), ink, 0.97);
            for x in [lo, hi] {
                line(f, (x, mid - 0.035), (x, mid + 0.035), ink, 0.96);
            }
        } else {
            for h in 0..=8 {
                let x = win.tx(win.first + (h * win.span + 4) / 8);
                line(f, (x, y), (x, y + H), inks().dim, 0.22);
            }
            line(f, (XL, ty(g, 0.)), (XR, ty(g, 0.)), inks().dim, 0.53);
            let mut previous = None;
            for t in win.first..=win.last() {
                let s = delta(g, t).map(|v| (win.tx(t), ty(g, v)));
                if let (Some(a), Some(b)) = (previous, s) {
                    quad(f, [a, b, (b.0, ty(g, 0.)), (a.0, ty(g, 0.))], ink, 0.20);
                    line(f, a, b, ink, 0.80);
                }
                previous = s;
            }
        }
    }
}
fn backdrop(f: &mut PixelFb, p: Table, view: View, win: Window) {
    f.fill_bg(color_rgb(theme::pal().night_bg));
    let edge = color_rgb(theme::pal().edge);
    line(f, (0.029, 0.093), (0.972, 0.093), edge, 0.90);
    line(f, (0.510, 0.135), (0.510, 0.920), edge, 0.68);
    line(f, (0.029, 0.944), (0.972, 0.944), edge, 0.64);
    relief(f, p);
    chart(f, view, win);
}
const HEIGHT: f32 = 0.159;
fn overlays(f: &mut PixelFb, c: Ctrl, p: Table) {
    for (g, ink) in series_inks().into_iter().enumerate() {
        let base = p.site(g, HEIGHT);
        let (x, y) = px(f, base);
        let k = if g == c.gauge { 1.0 } else { 0.71 };
        line(f, p.site(g, 0.019), base, ink, 0.52);
        f.ring_aa(
            x,
            y,
            if g == c.gauge { 8. } else { 4.8 },
            ink,
            0.75,
            2.8,
            k,
            true,
        );
        if let Some(v) = delta(g, c.minute) {
            let tip = p.site(g, HEIGHT + v * 0.066);
            line(f, base, tip, ink, k);
            let (x, y) = px(f, tip);
            f.pixel_blip(x, y, ink, inks().text, 2);
        }
        if c.view != View::Range {
            let x = c.window().tx(c.minute);
            line(f, (x, top(g)), (x, top(g) + H), inks().text, 0.62 * k);
            if let Some(v) = delta(g, c.minute) {
                let (x, y) = px(f, (x, ty(g, v)));
                f.pixel_blip(x, y, ink, inks().text, 1);
            }
        } else if let Some(v) = delta(g, c.minute) {
            let (x, y) = px(f, (rx(v), ty(g, 0.)));
            f.pixel_blip(x, y, ink, inks().text, 2);
        }
        if g == c.gauge {
            line(f, (XL - 0.012, top(g)), (XL - 0.012, top(g) + H), ink, 0.99);
        }
    }
}
fn native(f: &mut PixelFb, c: Ctrl, p: Table, moving: bool) {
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
                c.view as u64,
                c.window().first as u64,
            ]),
        },
        moving,
        |f| backdrop(f, p, c.view, c.window()),
    );
    overlays(f, c, p);
}
fn labels(b: &mut Buffer, r: Rect, c: Ctrl, p: Table) {
    at(
        b,
        r,
        (0.035, 0.02),
        "HAWAI'I / NOAA ETOPO RELIEF",
        bold(TEAL),
    );
    at(
        b,
        r,
        (XL, 0.02),
        match c.view {
            View::Range => "DAILY RANGE / CENTERED RESIDUAL",
            View::Day => "CO-OPS / 1-MIN CENTERED RESIDUAL",
            View::Detail => "2 HOURS / 1-MIN CENTERED RESIDUAL",
        },
        bold(TEAL),
    );
    at(
        b,
        r,
        (XL, 0.093),
        if c.view == View::Range {
            "DOT = CURRENT SAMPLE"
        } else {
            "+/-2 M SHARED SCALE"
        },
        fg(MUTED),
    );
    at(
        b,
        r,
        (0.035, 0.91),
        "RELIEF EXAGGERATED / ARROW NORTH",
        fg(MUTED),
    );
    for (g, s) in SITES.iter().enumerate() {
        let (x, y) = p.site(g, HEIGHT);
        at(b, r, (x + 0.015, y - 0.050), s.short, rgb(series_inks()[g]));
        let text = if c.view == View::Range {
            let min = delta(g, TROUGH[g]).unwrap();
            let max = delta(g, CREST[g]).unwrap();
            format!("{} {min:+.2}..{max:+.2} m", s.name)
        } else {
            let val = delta(g, c.minute).map_or("NO SAMPLE".into(), |v| format!("{v:+.3} m"));
            format!("{} {val}", s.name)
        };
        at(b, r, (XL, top(g) - 0.042), &text, rgb(series_inks()[g]));
    }
    let w = c.window();
    let ticks = if c.view == View::Range {
        ["-2 m".to_owned(), "0".to_owned(), "+2 m".to_owned()]
    } else {
        [
            clock(w.first),
            clock(w.first + w.span.div_ceil(2)),
            clock(w.last()),
        ]
    };
    for (x, s) in [XL, rx(0.) - 0.017, XR - 0.04].into_iter().zip(ticks) {
        at(b, r, (x, 0.906), &s, fg(MUTED));
    }
    at(
        b,
        r,
        (XL, 0.977),
        "NO INTERPOLATION / NOT RUN-UP",
        fg(MUTED),
    );
}
fn current(st: &SceneState) -> Ctrl {
    Ctrl::read(st).current(st.tick)
}
fn measurement(v: Option<f32>) -> String {
    v.map_or("NO SAMPLE".into(), |v| format!("{v:+.4} M"))
}

fn compact(b: &mut Buffer, r: Rect, c: Ctrl) {
    let g = c.gauge;
    let w = c.window();
    let spread = |j: usize| delta(j, CREST[j]).unwrap() - delta(j, TROUGH[j]).unwrap();
    let a = display::readout(
        b,
        r,
        &[
            &format!("{}  {} UTC", SITES[g].name, clock(c.minute)),
            &format!("Centered {}", measurement(delta(g, c.minute))),
            &format!("NOAA {}", measurement(obs(g, c.minute))),
            &format!(
                "Low {}  High {}  Range {:.4} m",
                clock(TROUGH[g]),
                clock(CREST[g]),
                spread(g)
            ),
            &format!(
                "30 JUL 2025 / CO-OPS {} / Median {:+.5} m (00-04 UTC)",
                SITES[g].id,
                reference(g)
            ),
            "Tide residuals only / No run-up data",
        ],
    );
    if c.view == View::Range {
        display::categories(
            b,
            a,
            "Day range (m) / NAW HNL KAH HIL",
            &SITES.map(|s| s.short),
            g,
            |j| Some(spread(j)),
        );
    } else {
        display::plot(
            b,
            a,
            &format!("Meters / {}-{} UTC", clock(w.first), clock(w.last())),
            w.span + 1,
            c.minute - w.first,
            |i| delta(g, w.first + i),
        );
    }
}
pub(super) fn render(b: &mut Buffer, r: Rect, st: &SceneState) {
    let c = current(st);
    let Some(plot) = Ctrl::canvas(r, st) else {
        return compact(b, r, c);
    };
    let a = plot.area;
    let p = Table::new(st.camera);
    display::present(
        b,
        a,
        TAG,
        (c, p.0.sin_y.to_bits(), p.0.sin_p.to_bits()),
        |f| native(f, c, p, st.camera.moving()),
    );
    if let Some(r) = plot.summary {
        return compact(b, r, c);
    }
    let g = c.gauge;
    let spread = delta(g, CREST[g]).unwrap() - delta(g, TROUGH[g]).unwrap();
    display::header(
        b,
        r,
        &format!(
            "PACIFIC HARBOR   /   30 JUL 2025   /   {} UTC   /   {}",
            clock(c.minute),
            display::mode(c.tour)
        ),
        &format!(
            "{}   /   CENTERED {}   /   NOAA RESIDUAL {}",
            SITES[g].name,
            measurement(delta(g, c.minute)),
            measurement(obs(g, c.minute))
        ),
        &format!(
            "DAY RANGE {spread:.4} M   /   LOW {}   /   HIGH {}",
            clock(TROUGH[g]),
            clock(CREST[g])
        ),
    );
    labels(b, a, c, p);
    display::footer(
        b,
        r,
        &format!(
            "CO-OPS {}   /   REFERENCE {:+.5} M (00-04 UTC MEDIAN)   /   ARCHIVE",
            SITES[g].id,
            reference(g)
        ),
    );
}
fn pick_norm((x, y): P, c: Ctrl, p: Table) -> Option<Pick> {
    if (XL..=XR).contains(&x) && (YTOP - 0.04..=0.902).contains(&y) {
        let g = ((y - (YTOP - 0.04)) / STEP).floor() as usize;
        let g = g.min(3);
        let t = if c.view == View::Range {
            if x < rx(0.) { TROUGH[g] } else { CREST[g] }
        } else {
            c.window().minute(x)
        };
        return Some(Pick::Time(t, g));
    }
    if x > 0.504 {
        return None;
    }
    let mut best = (0.055_f32.powi(2), None);
    for g in 0..4 {
        let (a, b) = p.site(g, HEIGHT);
        let gap = (x - a).powi(2) + 0.5 * (y - b).powi(2);
        if gap < best.0 {
            best = (gap, Some(Pick::Site(g)));
        }
    }
    best.1
}
pub(super) fn pick(hit: display::Hit, st: &SceneState) -> Option<Pick> {
    pick_norm(hit.point, current(st), Table::new(st.camera))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn extrema_are_observed_and_missing_minutes_not_zero() {
        for g in 0..4 {
            let b = (0..MINS).filter_map(|t| delta(g, t).map(|v| (t, v)));
            let lo = b.clone().min_by(|a, b| a.1.total_cmp(&b.1)).unwrap();
            let hi = b.max_by(|a, b| a.1.total_cmp(&b.1)).unwrap();
            assert_eq!((lo.0, hi.0), (TROUGH[g], CREST[g]));
        }
        assert_eq!(obs(2, 147), None);
        assert_eq!(obs(2, 1041), None);
        assert!((delta(2, 369).unwrap() + 1.9364).abs() < 0.00001);
        assert!((delta(2, 386).unwrap() - 1.5490).abs() < 0.00001);
    }
    #[test]
    fn two_hour_window_keeps_cursor_and_missing_minutes_in_register() {
        let p = Table::new(OrbitCamera::default());
        let mut c = Ctrl::default();
        c.action(WidgetOp::View, 0);
        c.action(WidgetOp::View, 0);
        for t in 0..MINS {
            c.set(Pick::Time(t, 2), 0);
            let w = c.window();
            assert!(w.first <= t && t <= w.last() && w.last() < MINS && w.span == 120);
            assert_eq!(
                pick_norm((w.tx(t), top(2) + 0.04), c, p),
                Some(Pick::Time(t, 2))
            );
        }
        c.action(WidgetOp::View, 0);
        assert_eq!(c.view, View::Day);
    }
    #[test]
    fn selected_gauge_and_time_are_shared_by_chart_and_map() {
        let mut c = Ctrl::default();
        c.action(WidgetOp::Verb, 0);
        assert_eq!(c.minute, 386);
        c.action(WidgetOp::Tab(-1), 0);
        assert_eq!(c.gauge, 1);
        let p = Table::new(OrbitCamera::default());
        assert_eq!(pick_norm(p.site(3, HEIGHT), c, p), Some(Pick::Site(3)));
        assert_eq!(
            pick_norm((c.window().tx(95), top(1) + 0.04), c, p),
            Some(Pick::Time(95, 1))
        );
        c.action(WidgetOp::View, 0);
        assert_eq!(
            pick_norm((rx(-1.3), top(2) + 0.04), c, p),
            Some(Pick::Time(369, 2))
        );
    }
}
