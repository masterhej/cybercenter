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
    places::Place,
    scenes::SceneState,
    theme::{self, MUTED, TEAL, bold, fg},
};
use ratatui::{buffer::Buffer, layout::Rect};
use std::sync::LazyLock;

use super::display::{self, inks, label as at, line, px, quad, rect, rgb};
pub(super) const BANDS: (u16, u16) = (3, 1);
pub(super) const KEYS: crate::keymap::WidgetKeys =
    super::keys("Gauge", "Minute", "Trace", "Extremes", Some("30 min"));
pub(super) const SOURCES: &[&str] = &[
    "NOAA CO-OPS / PACIFIC COASTAL GAUGES / JULY 2025 EVENT",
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
const XL: f32 = 0.552;
const XR: f32 = 0.951;
const YTOP: f32 = 0.2;

pub(crate) const PLACES: &[Place] = &[
    Place::new(
        "hawaii",
        "Hawaiian Islands",
        "Hawaii, USA",
        "1-min residuals / 30 Jul 2025 UTC / Nawiliwili, Honolulu, Kahului, Hilo",
        URL,
    )
    .coords(20.894945, -156.469)
    .aliases("1611400 1612340 1615680 1617760"),
    Place::new(
        "oahu",
        "Oahu",
        "Hawaii, USA",
        "1-min residuals / 30 Jul 2025 UTC / Pearl Harbor, Honolulu, Mokuoloe",
        URL,
    )
    .coords(21.303333, -157.86453)
    .aliases("1612401 1612340 1612480"),
    Place::new(
        "hawaii-island",
        "Hawaii Island",
        "Hawaii, USA",
        "1-min residuals / 30 Jul 2025 UTC / Kawaihae, Hilo",
        URL,
    )
    .coords(19.730278, -155.05556)
    .aliases("1617433 1617760"),
    Place::new(
        "midway",
        "Midway Atoll",
        "US outlying islands",
        "1-min residuals / 30 Jul 2025 UTC / Sand Island",
        URL,
    )
    .coords(28.211666, -177.36)
    .aliases("1619910"),
    Place::new(
        "guam",
        "Guam",
        "US territory",
        "1-min residuals / 30 Jul 2025 UTC / Apra Harbor, Pago Bay",
        URL,
    )
    .coords(13.428333, 144.79889)
    .aliases("1630000 1631428"),
    Place::new(
        "pago-pago",
        "Pago Pago",
        "American Samoa",
        "1-min residuals / 30 Jul 2025 UTC / Pago Pago Harbor",
        URL,
    )
    .coords(-14.28, -170.69)
    .aliases("1770000"),
    Place::new(
        "kwajalein",
        "Kwajalein Atoll",
        "Marshall Islands",
        "1-min residuals / 30 Jul 2025 UTC / Kwajalein",
        URL,
    )
    .coords(8.731667, 167.73611)
    .aliases("1820000"),
    Place::new(
        "wake",
        "Wake Island",
        "US outlying islands",
        "1-min residuals / 30 Jul 2025 UTC / Wake Island",
        URL,
    )
    .coords(19.290556, 166.6175)
    .aliases("1890000"),
    Place::new(
        "socal",
        "Southern California",
        "California, USA",
        "1-min residuals / 30 Jul 2025 UTC / San Diego, La Jolla, Los Angeles, Santa Monica",
        URL,
    )
    .coords(34.0083, -118.5)
    .aliases("9410170 9410230 9410660 9410840"),
    Place::new(
        "central-california",
        "Central Coast",
        "California, USA",
        "1-min residuals / 30 Jul 2025 UTC / Santa Barbara, Port San Luis, Monterey, San Francisco",
        URL,
    )
    .coords(35.168888, -120.754166)
    .aliases("9411340 9412110 9413450 9414290"),
    Place::new(
        "sf-bay",
        "San Francisco Bay",
        "California, USA",
        "1-min residuals / 30 Jul 2025 UTC / San Francisco, Redwood City, Alameda, Richmond",
        URL,
    )
    .coords(37.806305, -122.46589)
    .aliases("9414290 9414523 9414750 9414863"),
    Place::new(
        "san-pablo",
        "San Pablo to Suisun",
        "California, USA",
        "1-min residuals / 30 Jul 2025 UTC / Richmond, Martinez, Port Chicago",
        URL,
    )
    .coords(37.9283, -122.4)
    .aliases("9414863 9415102 9415144"),
    Place::new(
        "north-california",
        "North Coast",
        "California, USA",
        "1-min residuals / 30 Jul 2025 UTC / Point Reyes, Arena Cove, North Spit, Crescent City",
        URL,
    )
    .coords(41.74561, -124.18439)
    .aliases("9415020 9416841 9418767 9419750"),
    Place::new(
        "oregon",
        "Oregon Coast",
        "Oregon, USA",
        "1-min residuals / 30 Jul 2025 UTC / Port Orford, Charleston, South Beach, Garibaldi",
        URL,
    )
    .coords(42.739, -124.4983)
    .aliases("9431647 9432780 9435380 9437540"),
    Place::new(
        "columbia",
        "Columbia to Grays Harbor",
        "Oregon & Washington, USA",
        "1-min residuals / 30 Jul 2025 UTC / Astoria, Cape Disappointment, Toke Point, Westport",
        URL,
    )
    .coords(46.28103, -124.04628)
    .aliases("9439040 9440581 9440910 9441102"),
    Place::new(
        "juan-de-fuca",
        "Strait of Juan de Fuca",
        "Washington, USA",
        "1-min residuals / 30 Jul 2025 UTC / La Push, Neah Bay, Port Angeles, Port Townsend",
        URL,
    )
    .coords(48.125, -123.44)
    .aliases("9442396 9443090 9444090 9444900"),
    Place::new(
        "salish",
        "Salish Sea",
        "Washington, USA",
        "1-min residuals / 30 Jul 2025 UTC / Tacoma, Port Townsend, Friday Harbor",
        URL,
    )
    .coords(48.11122, -122.759674)
    .aliases("9446484 9444900 9449880"),
    Place::new(
        "alexander",
        "Alexander Archipelago",
        "Alaska, USA",
        "1-min residuals / 30 Jul 2025 UTC / Ketchikan, Port Alexander, Sitka, Elfin Cove",
        URL,
    )
    .coords(57.051056, -135.34412)
    .aliases("9450460 9451054 9451600 9452634"),
    Place::new(
        "yakutat",
        "Skagway to Yakutat",
        "Alaska, USA",
        "1-min residuals / 30 Jul 2025 UTC / Elfin Cove, Skagway, Yakutat",
        URL,
    )
    .coords(59.5485, -139.7334)
    .aliases("9452634 9452400 9453220"),
    Place::new(
        "kenai",
        "Kenai to Prince William",
        "Alaska, USA",
        "1-min residuals / 30 Jul 2025 UTC / Cordova, Valdez, Seward, Seldovia",
        URL,
    )
    .coords(60.1193, -149.42812)
    .aliases("9454050 9454240 9455090 9455500"),
    Place::new(
        "kodiak",
        "Kodiak Island",
        "Alaska, USA",
        "1-min residuals / 30 Jul 2025 UTC / Seldovia, Kodiak Island, Alitak",
        URL,
    )
    .coords(57.7317, -152.512)
    .aliases("9455500 9457292 9457804"),
    Place::new(
        "alaska-peninsula",
        "Alaska Peninsula",
        "Alaska, USA",
        "1-min residuals / 30 Jul 2025 UTC / Sand Point, King Cove",
        URL,
    )
    .coords(55.05989, -162.32611)
    .aliases("9459450 9459881"),
    Place::new(
        "andreanof",
        "Andreanof Islands",
        "Aleutian Islands, Alaska",
        "1-min residuals / 30 Jul 2025 UTC / Adak Island, Atka",
        URL,
    )
    .coords(51.860638, -176.63759)
    .aliases("9461380 9461710"),
];

#[derive(serde::Deserialize)]
struct Archive {
    gauges: Vec<Site>,
    coasts: Vec<Coast>,
}

static DATA: LazyLock<Archive> = LazyLock::new(|| {
    let bytes = crate::asset_codec::inflate_zlib(include_bytes!(concat!(
        env!("WORLDDATA_FIXTURES_DIR"),
        "/pacific_harbor/pacific.json.z"
    )));
    let archive: Archive = serde_json::from_slice(&bytes).expect("Pacific Harbor archive");
    assert!(
        archive
            .coasts
            .iter()
            .map(|c| c.id.as_str())
            .eq(PLACES.iter().map(|p| p.id))
    );
    archive
});

fn series_inks() -> [Ink; 4] {
    let k = inks();
    [k.blue, k.primary, k.warm, k.violet]
}
type Ink = [u8; 3];
type P = (f32, f32);

#[derive(serde::Deserialize)]
struct Site {
    id: u32,
    short: String,
    name: String,
    lon: f32,
    lat: f32,
    readings: Vec<Option<i32>>,
    reference: i32,
    low: usize,
    high: usize,
}

impl Site {
    // Archive residuals are in 0.1 mm. Keep the median in half units and
    // subtract on integers: several station offsets exceed ten metres.
    fn obs(&self, t: usize) -> Option<f32> {
        self.readings[t].map(|n| n as f32 / 10_000.)
    }
    fn reference(&self) -> f32 {
        self.reference as f32 / 20_000.
    }
    fn delta(&self, t: usize) -> Option<f32> {
        self.readings[t].map(|n| (n * 2 - self.reference) as f32 / 20_000.)
    }
    fn spread(&self) -> f32 {
        self.delta(self.high).unwrap() - self.delta(self.low).unwrap()
    }
}

#[derive(serde::Deserialize)]
struct Coast {
    id: String,
    indices: Vec<usize>,
    limit: f32,
    bounds: [f32; 4],
    nx: usize,
    ny: usize,
    relief: Vec<i16>,
}

impl Coast {
    fn site(&self, g: usize) -> &'static Site {
        &DATA.gauges[self.indices[g]]
    }
    fn len(&self) -> usize {
        self.indices.len()
    }
    fn inks(&self) -> impl Iterator<Item = (usize, Ink)> {
        series_inks().into_iter().take(self.len()).enumerate()
    }
    fn step(&self) -> f32 {
        0.696 / self.len() as f32
    }
    fn height(&self) -> f32 {
        self.step() - 0.057
    }
    fn top(&self, g: usize) -> f32 {
        YTOP + g as f32 * self.step()
    }
    fn ty(&self, g: usize, v: f32) -> f32 {
        self.top(g) + 0.5 * self.height() * (1. - v / self.limit)
    }
    fn rx(&self, v: f32) -> f32 {
        XL + (XR - XL) * (0.5 + 0.5 * v / self.limit)
    }
    fn elevation(&self, x: usize, y: usize) -> f32 {
        f32::from(self.relief[y * self.nx + x])
    }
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
    place: u8,
    gauge: usize,
    minute: usize,
    view: View,
    tour: Option<u64>,
}
impl Default for Ctrl {
    fn default() -> Self {
        Self {
            place: 0,
            gauge: 2,
            minute: 369,
            view: View::Day,
            tour: None,
        }
    }
}
impl Ctrl {
    fn coast(self) -> &'static Coast {
        &DATA.coasts[usize::from(self.place)]
    }
    fn place_name(self) -> &'static str {
        PLACES[usize::from(self.place)].name
    }
    pub(super) fn locate(&mut self, index: usize) {
        let place = if index < PLACES.len() { index as u8 } else { 0 };
        if self.place != place {
            // Open on the low of the widest daily range in this view.
            let coast = &DATA.coasts[usize::from(place)];
            let gauge = (0..coast.len())
                .max_by(|&a, &b| coast.site(a).spread().total_cmp(&coast.site(b).spread()))
                .unwrap();
            *self = Self {
                place,
                gauge,
                minute: coast.site(gauge).low,
                ..Self::default()
            };
        }
    }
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
            Pick::Site(g) => self.gauge = g.min(self.coast().len() - 1),
            Pick::Time(t, g) => {
                self.gauge = g.min(self.coast().len() - 1);
                self.minute = t.min(MINS - 1);
            }
        }
    }
    pub(super) fn action(&mut self, op: WidgetOp, tick: u64) {
        let c = self.current(tick);
        match op {
            WidgetOp::Tab(d) => self.set(
                Pick::Site((c.gauge as i8 + d).rem_euclid(c.coast().len() as i8) as usize),
                tick,
            ),
            WidgetOp::Item(d) => self.set(
                Pick::Time(c.minute.saturating_add_signed(d.into()), c.gauge),
                tick,
            ),
            WidgetOp::Zoom(d) => self.set(
                Pick::Time(c.minute.saturating_add_signed(isize::from(d) * 30), c.gauge),
                tick,
            ),
            WidgetOp::Verb => {
                let site = c.coast().site(c.gauge);
                let t = if c.minute == site.low {
                    site.high
                } else {
                    site.low
                };
                self.set(Pick::Time(t, c.gauge), tick);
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
struct Table(OrthoCam25, &'static Coast);
impl Table {
    fn new(c: OrbitCamera, coast: &'static Coast) -> Self {
        let yaw = -0.15 + (c.yaw_off * 0.40).clamp(-0.28, 0.33);
        let pitch = (0.83 + c.pitch_off * 0.32).clamp(0.63, 1.04);
        Self(display::camera(yaw, pitch, 0.262, 0.442, 1., 10.), coast)
    }
    fn at(self, x: f32, y: f32, h: f32) -> (P, f32) {
        let c = self.0;
        let ((a, b), d, _) = c.project((x, h, y));
        ((c.cx + 0.206 * (a - c.cx), c.cy + 0.321 * (b - c.cy)), d)
    }
    fn site(self, g: usize, h: f32) -> P {
        let s = self.1.site(g);
        let [w, e, south, n] = self.1.bounds;
        self.at(
            2. * (s.lon - w) / (e - w) - 1.,
            1. - 2. * (s.lat - south) / (n - south),
            h,
        )
        .0
    }
    fn mesh_point(self, x: usize, y: usize) -> (P, f32) {
        let coast = self.1;
        self.at(
            2. * x as f32 / (coast.nx - 1) as f32 - 1.,
            2. * y as f32 / (coast.ny - 1) as f32 - 1.,
            coast.elevation(x, y) / 15_500.,
        )
    }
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
    let (nx, ny) = (c.1.nx, c.1.ny);
    let step = nx / 67; // Original Hawaiian crop has twice the sampling density.
    let coords = |n: usize, end: usize| (n + step).min(end);
    let mut faces = Vec::new();
    for y in (0..ny - 1).step_by(step) {
        for x in (0..nx - 1).step_by(step) {
            let (a, b) = (coords(x, nx - 1), coords(y, ny - 1));
            let indices = [(x, y), (a, y), (a, b), (x, b)];
            let q = indices.map(|(x, y)| c.mesh_point(x, y));
            let ink = relief_ink(indices.map(|(x, y)| c.1.elevation(x, y)));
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

fn range(f: &mut PixelFb, coast: &Coast, g: usize, ink: Ink) {
    let y = coast.top(g);
    let mid = coast.ty(g, 0.);
    for i in -2..=2 {
        let x = coast.rx(i as f32 * coast.limit / 2.);
        line(
            f,
            (x, y),
            (x, y + coast.height()),
            inks().dim,
            if i == 0 { 0.72 } else { 0.28 },
        );
    }
    let s = coast.site(g);
    let lo = coast.rx(s.delta(s.low).unwrap());
    let hi = coast.rx(s.delta(s.high).unwrap());
    let dy = coast.height() * 0.18;
    rect(f, (lo, mid - dy), (hi, mid + dy), ink, 0.22);
    line(f, (lo, mid), (hi, mid), ink, 0.97);
    for x in [lo, hi] {
        line(f, (x, mid - 1.6 * dy), (x, mid + 1.6 * dy), ink, 0.96);
    }
}

fn chart(f: &mut PixelFb, coast: &Coast, view: View, win: Window) {
    for (g, ink) in coast.inks() {
        let y = coast.top(g);
        rect(f, (XL, y), (XR, y + coast.height()), inks().wall, 0.87);
        if view == View::Range {
            range(f, coast, g, ink);
            continue;
        }
        for h in 0..=8 {
            let x = win.tx(win.first + (h * win.span + 4) / 8);
            line(f, (x, y), (x, y + coast.height()), inks().dim, 0.22);
        }
        let mid = coast.ty(g, 0.);
        line(f, (XL, mid), (XR, mid), inks().dim, 0.53);
        let mut previous = None;
        let site = coast.site(g);
        for t in win.first..=win.last() {
            let s = site.delta(t).map(|v| (win.tx(t), coast.ty(g, v)));
            if let (Some(a), Some(b)) = (previous, s) {
                quad(f, [a, b, (b.0, mid), (a.0, mid)], ink, 0.20);
                line(f, a, b, ink, 0.80);
            }
            previous = s;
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
    chart(f, p.1, view, win);
}
const HEIGHT: f32 = 0.159;
fn overlays(f: &mut PixelFb, c: Ctrl, p: Table) {
    let coast = p.1;
    for (g, ink) in coast.inks() {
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
        if let Some(v) = coast.site(g).delta(c.minute) {
            let tip = p.site(g, HEIGHT + v / coast.limit * 0.132);
            line(f, base, tip, ink, k);
            let (x, y) = px(f, tip);
            f.pixel_blip(x, y, ink, inks().text, 2);
        }
        if c.view != View::Range {
            let x = c.window().tx(c.minute);
            line(
                f,
                (x, coast.top(g)),
                (x, coast.top(g) + coast.height()),
                inks().text,
                0.62 * k,
            );
            if let Some(v) = coast.site(g).delta(c.minute) {
                let (x, y) = px(f, (x, coast.ty(g, v)));
                f.pixel_blip(x, y, ink, inks().text, 1);
            }
        } else if let Some(v) = coast.site(g).delta(c.minute) {
            let (x, y) = px(f, (coast.rx(v), coast.ty(g, 0.)));
            f.pixel_blip(x, y, ink, inks().text, 2);
        }
        if g == c.gauge {
            line(
                f,
                (XL - 0.012, coast.top(g)),
                (XL - 0.012, coast.top(g) + coast.height()),
                ink,
                0.99,
            );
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
                u64::from(c.place),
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
    let coast = p.1;
    at(
        b,
        r,
        (0.035, 0.02),
        &format!("{} / NOAA ETOPO", c.place_name().to_ascii_uppercase()),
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
    let scale = format!("+/-{} M SHARED SCALE", coast.limit);
    at(
        b,
        r,
        (XL, 0.093),
        if c.view == View::Range {
            "DOT = CURRENT SAMPLE"
        } else {
            &scale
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
    for (g, ink) in coast.inks() {
        let s = coast.site(g);
        let (x, y) = p.site(g, HEIGHT);
        at(b, r, (x + 0.015, y - 0.050), &s.short, rgb(ink));
        let text = if c.view == View::Range {
            let min = s.delta(s.low).unwrap();
            let max = s.delta(s.high).unwrap();
            format!("{} {min:+.2}..{max:+.2} m", s.name)
        } else {
            let val = s
                .delta(c.minute)
                .map_or("NO SAMPLE".into(), |v| format!("{v:+.3} m"));
            format!("{} {val}", s.name)
        };
        at(b, r, (XL, coast.top(g) - 0.042), &text, rgb(ink));
    }
    let w = c.window();
    let ticks = if c.view == View::Range {
        [
            format!("-{} m", coast.limit),
            "0".to_owned(),
            format!("+{} m", coast.limit),
        ]
    } else {
        [
            clock(w.first),
            clock(w.first + w.span.div_ceil(2)),
            clock(w.last()),
        ]
    };
    for (x, s) in [XL, coast.rx(0.) - 0.017, XR - 0.04].into_iter().zip(ticks) {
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

fn spreads<const N: usize>(b: &mut Buffer, a: Rect, c: Ctrl) {
    let coast = c.coast();
    let labels: [&str; N] = std::array::from_fn(|i| coast.site(i).short.as_str());
    display::categories(b, a, "Day range (m)", &labels, c.gauge, |i| {
        Some(coast.site(i).spread())
    });
}

fn compact(b: &mut Buffer, r: Rect, c: Ctrl) {
    let g = c.gauge;
    let w = c.window();
    let coast = c.coast();
    let s = coast.site(g);
    let a = display::readout(
        b,
        r,
        &[
            &format!("{}  {} UTC / {}", s.name, clock(c.minute), c.place_name()),
            &format!("Centered {}", measurement(s.delta(c.minute))),
            &format!("NOAA {}", measurement(s.obs(c.minute))),
            &format!(
                "Low {}  High {}  Range {:.4} m",
                clock(s.low),
                clock(s.high),
                s.spread()
            ),
            &format!(
                "30 JUL 2025 / CO-OPS {} / Median {:+.5} m (00-04 UTC)",
                s.id,
                s.reference()
            ),
            "Tide residuals only / No run-up data",
        ],
    );
    if c.view == View::Range {
        match coast.len() {
            1 => display::categories(
                b,
                a,
                "Centered residual (m)",
                &["Low", "Now", "High"],
                1,
                |i| s.delta([s.low, c.minute, s.high][i]),
            ),
            2 => spreads::<2>(b, a, c),
            3 => spreads::<3>(b, a, c),
            _ => spreads::<4>(b, a, c),
        }
    } else {
        display::plot(
            b,
            a,
            &format!("Meters / {}-{} UTC", clock(w.first), clock(w.last())),
            w.span + 1,
            c.minute - w.first,
            |i| s.delta(w.first + i),
        );
    }
}
pub(super) fn render(b: &mut Buffer, r: Rect, st: &SceneState) {
    let c = current(st);
    let Some(plot) = Ctrl::canvas(r, st) else {
        return compact(b, r, c);
    };
    let a = plot.area;
    let p = Table::new(st.camera, c.coast());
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
    let s = c.coast().site(c.gauge);
    let spread = s.spread();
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
            s.name,
            measurement(s.delta(c.minute)),
            measurement(s.obs(c.minute))
        ),
        &format!(
            "DAY RANGE {spread:.4} M   /   LOW {}   /   HIGH {}",
            clock(s.low),
            clock(s.high)
        ),
    );
    labels(b, a, c, p);
    display::footer(
        b,
        r,
        &format!(
            "CO-OPS {}   /   REFERENCE {:+.5} M (00-04 UTC MEDIAN)   /   ARCHIVE",
            s.id,
            s.reference()
        ),
    );
}
fn pick_norm((x, y): P, c: Ctrl, p: Table) -> Option<Pick> {
    let coast = p.1;
    if (XL..=XR).contains(&x) && (YTOP - 0.04..=0.902).contains(&y) {
        let g = ((y - (YTOP - 0.04)) / coast.step()).floor() as usize;
        let g = g.min(coast.len() - 1);
        let s = coast.site(g);
        let t = if c.view == View::Range {
            if x < coast.rx(0.) { s.low } else { s.high }
        } else {
            c.window().minute(x)
        };
        return Some(Pick::Time(t, g));
    }
    if x > 0.504 {
        return None;
    }
    let mut best = (0.055_f32.powi(2), None);
    for g in 0..coast.len() {
        let (a, b) = p.site(g, HEIGHT);
        let gap = (x - a).powi(2) + 0.5 * (y - b).powi(2);
        if gap < best.0 {
            best = (gap, Some(Pick::Site(g)));
        }
    }
    best.1
}
pub(super) fn pick(hit: display::Hit, st: &SceneState) -> Option<Pick> {
    let c = current(st);
    pick_norm(hit.point, c, Table::new(st.camera, c.coast()))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn extrema_are_observed_and_missing_minutes_not_zero() {
        let coast = Ctrl::default().coast();
        let kahului = coast.site(2);
        assert_eq!(kahului.obs(147), None);
        assert_eq!(kahului.obs(1041), None);
        assert_eq!(kahului.delta(369), Some(-1.9364));
        assert_eq!(kahului.delta(386), Some(1.5490));
        assert_eq!(coast.site(3).reference(), -1.47685);
    }
    #[test]
    fn two_hour_window_keeps_cursor_and_missing_minutes_in_register() {
        let p = Table::new(OrbitCamera::default(), Ctrl::default().coast());
        let mut c = Ctrl::default();
        c.action(WidgetOp::View, 0);
        c.action(WidgetOp::View, 0);
        for t in 0..MINS {
            c.set(Pick::Time(t, 2), 0);
            let w = c.window();
            assert!(w.first <= t && t <= w.last() && w.last() < MINS && w.span == 120);
            assert_eq!(
                pick_norm((w.tx(t), p.1.top(2) + 0.04), c, p),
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
        let p = Table::new(OrbitCamera::default(), Ctrl::default().coast());
        assert_eq!(pick_norm(p.site(3, HEIGHT), c, p), Some(Pick::Site(3)));
        assert_eq!(
            pick_norm((c.window().tx(95), p.1.top(1) + 0.04), c, p),
            Some(Pick::Time(95, 1))
        );
        c.action(WidgetOp::View, 0);
        assert_eq!(
            pick_norm((p.1.rx(-1.3), p.1.top(2) + 0.04), c, p),
            Some(Pick::Time(369, 2))
        );
    }

    #[test]
    fn coastal_traces_keep_source_offsets_medians_and_real_extrema() {
        assert_eq!(DATA.gauges.len(), 60);
        let mut count = 0;
        for s in &DATA.gauges {
            assert_eq!(s.readings.len(), MINS);
            let mut baseline: Vec<i32> = s.readings[..240].iter().flatten().copied().collect();
            baseline.sort_unstable();
            assert_eq!(
                s.reference,
                baseline[(baseline.len() - 1) / 2] + baseline[baseline.len() / 2]
            );
            let valid = s.readings.iter().flatten();
            count += valid.clone().count();
            assert_eq!(valid.clone().min().copied(), s.readings[s.low]);
            assert_eq!(valid.max().copied(), s.readings[s.high]);
        }
        assert_eq!(count, 86_134);
        let martinez = DATA.gauges.iter().find(|s| s.id == 9415102).unwrap();
        assert_eq!(martinez.obs(martinez.low), Some(-11.7477));
        assert_eq!(martinez.obs(martinez.high), Some(-11.5962));
    }

    #[test]
    fn each_coast_retains_local_controls_and_an_honest_shared_scale() {
        let mut c = Ctrl::default();
        let mut seen = std::collections::HashSet::new();
        for (i, place) in PLACES.iter().enumerate() {
            c.locate(i);
            let a = c.coast();
            assert_eq!(a.nx * a.ny, a.relief.len());
            assert!((1..=4).contains(&a.len()));
            let s = a.site(c.gauge);
            let (lat, lon) = place.coordinates.unwrap();
            assert_eq!((lat as f32, lon as f32), (s.lat, s.lon));
            assert_eq!(c.minute, s.low);
            c.action(WidgetOp::Verb, 0);
            assert_eq!(c.minute, s.high);
            c.action(WidgetOp::View, 0);
            for _ in 0..a.len() {
                let site = a.site(c.gauge);
                seen.insert(site.id);
                assert!(site.spread() <= s.spread());
                assert!(site.delta(site.low).unwrap() >= -a.limit);
                assert!(site.delta(site.high).unwrap() <= a.limit);
                c.action(WidgetOp::Tab(1), 0);
            }
            assert_eq!(s.id, a.site(c.gauge).id);
            c.action(WidgetOp::Tour, 5);
            let previous = c;
            c.locate(i);
            assert_eq!(c, previous);
            assert_eq!(c.current(10).minute, (s.high + 1) % MINS);
        }
        assert_eq!(seen.len(), DATA.gauges.len());
        c.locate(usize::MAX);
        assert_eq!(c, Ctrl::default());
    }

    #[test]
    fn projected_stations_and_chart_clicks_match_each_coast() {
        let mut c = Ctrl::default();
        for i in 0..PLACES.len() {
            c.locate(i);
            c.action(WidgetOp::View, 0);
            let coast = c.coast();
            let [w, e, s, n] = coast.bounds;
            let mut camera = OrbitCamera::default();
            for (dx, dy) in [(0, 0), (19, 20), (-58, -55)] {
                camera.drag(dx, dy);
                let p = Table::new(camera, coast);
                for g in 0..coast.len() {
                    let site = coast.site(g);
                    assert!((w..e).contains(&site.lon) && (s..n).contains(&site.lat));
                    assert_eq!(pick_norm(p.site(g, HEIGHT), c, p), Some(Pick::Site(g)));
                    for t in [site.low, site.high] {
                        let point = (coast.rx(site.delta(t).unwrap()), coast.ty(g, 0.));
                        assert_eq!(pick_norm(point, c, p), Some(Pick::Time(t, g)));
                    }
                }
            }
        }
    }

    #[test]
    fn tracking_drives_text_tile_and_full_readouts() {
        let snapshots = std::collections::BTreeMap::new();
        for i in 0..PLACES.len() {
            let mut tracking = crate::tracking::Tracking::default();
            tracking.place = i;
            let mut state = SceneState::demo_for_test(&snapshots, &tracking);
            let c = current(&state);
            assert_eq!(usize::from(c.place), i);
            let s = c.coast().site(c.gauge);
            for (width, height, tiled, ascii) in [
                (76, 19, false, true),
                (48, 13, true, false),
                (86, 24, false, false),
            ] {
                let area = Rect::new(3, 5, width, height);
                let mut buf = Buffer::empty(area);
                state.tiled = tiled;
                state.ascii = ascii;
                holo::begin_frame(Default::default(), ascii, false, false);
                render(&mut buf, area, &state);
                let text: String = buf.content.iter().map(|cell| cell.symbol()).collect();
                assert!(text.contains(&s.name), "{} {area:?}", c.place_name());
                assert!(text.contains(&clock(s.low)));
                if !tiled {
                    assert!(text.contains(&s.id.to_string()));
                }
            }
        }
        holo::begin_frame(Default::default(), false, false, false);
    }
}
