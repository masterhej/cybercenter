//! Gatun daily water levels and monthly actual oceangoing traffic, Jan–Aug 2024.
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
use ratatui::{buffer::Buffer, layout::Rect, style::Color};
use std::sync::OnceLock;

use super::display::{self, inks, label as text_at, line, px, quad, rect};
pub(super) const BANDS: (u16, u16) = (3, 1);
pub(super) const KEYS: crate::keymap::WidgetKeys =
    super::keys("Month", "Day", "Counts/Rate", "Key Dates", Some("Week"));
pub(super) const SOURCES: &[&str] = &[
    "PANAMA CANAL AUTHORITY / JAN-AUG 2024 HISTORY",
    URL,
    "Daily lake elevation and actual monthly oceangoing transits, not bookings or vessel drafts.",
];

impl Ctrl {
    pub(super) fn is_3d(self) -> bool {
        true
    }
}

const URL: &str = "https://evtms-rpts.pancanal.com/eng/h2o/index.html";
const TAG: u16 = Ctrl::TAG;
const D: usize = 244;
const MONTH: [&str; 8] = ["JAN", "FEB", "MAR", "APR", "MAY", "JUN", "JUL", "AUG"];
const START: [usize; 9] = [0, 31, 60, 91, 121, 152, 182, 213, 244];
const ANCHORS: [usize; 3] = [45, 113, 227];
static LEVELS: std::sync::LazyLock<Vec<u8>> = archive_bytes!("gatun_replay/levels.bin", D * 2);
const NX: usize = 101;
const NY: usize = 86;
const W: f32 = -80.181_25;
const E: f32 = -79.347_916;
const S: f32 = 8.802_083;
const N: f32 = 9.510_416;
const XL: f32 = 0.554;
const XR: f32 = 0.961;
const WT: f32 = 0.160;
const WB: f32 = 0.486;
const TT: f32 = 0.625;
const TB: f32 = 0.875;

type P = (f32, f32);
type Ink = [u8; 3];
fn beam_inks() -> [Ink; 3] {
    let k = inks();
    [k.primary, k.blue, k.warm]
}
#[derive(Clone, Copy, Debug)]
struct Month {
    class: [u16; 3],
    total: u16,
}
fn traffic() -> &'static [Month; 8] {
    static CACHE: OnceLock<[Month; 8]> = OnceLock::new();
    CACHE.get_or_init(|| {
        let values: Vec<_> = archive_text!("gatun_replay/transits.csv")
            .lines()
            .skip(1)
            .enumerate()
            .map(|(i, line)| {
                let v: Vec<_> = line.split(',').collect();
                assert_eq!(v.len(), 5);
                assert_eq!(v[0], format!("2024-{:02}", i + 1));
                let read = |j: usize| v[j].parse::<u16>().unwrap();
                let item = Month {
                    class: [read(1), read(2), read(3)],
                    total: read(4),
                };
                assert_eq!(item.class.iter().sum::<u16>(), item.total);
                item
            })
            .collect();
        values.try_into().unwrap()
    })
}
fn month(d: usize) -> usize {
    START.partition_point(|&s| s <= d) - 1
}
fn days(m: usize) -> usize {
    START[m + 1] - START[m]
}
fn daily(d: usize) -> Option<f32> {
    let v = u16::from_le_bytes([LEVELS[d * 2], LEVELS[d * 2 + 1]]);
    (v != 0).then_some(f32::from(v) / 100.)
}
fn level(d: usize) -> String {
    daily(d).map_or("NO DAILY READING".into(), |v| format!("{v:.2} FT"))
}
fn week_change(d: usize) -> Option<f32> {
    Some(daily(d)? - daily(d.checked_sub(7)?)?)
}
fn weekly(d: usize) -> String {
    week_change(d).map_or_else(
        || "7D CHANGE N/A".to_string(),
        |v| format!("7D CHANGE {v:+.2} FT"),
    )
}

fn rate(m: usize) -> f32 {
    f32::from(traffic()[m].total) / days(m) as f32
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Pick {
    Day(usize),
    Month(usize),
    Anchor,
}
#[derive(Clone, Copy, Debug, Eq, PartialEq, Hash)]
pub(crate) struct Ctrl {
    d: usize,
    totals: bool,
    tour: Option<u64>,
}
impl Default for Ctrl {
    fn default() -> Self {
        Self {
            d: ANCHORS[0],
            totals: false,
            tour: None,
        }
    }
}
impl Ctrl {
    fn current(mut self, t: u64) -> Self {
        if let Some(s) = self.tour {
            self.d = (self.d + (t.saturating_sub(s) / 8 % D as u64) as usize) % D;
        }
        self
    }
    pub(super) fn set(&mut self, p: Pick, t: u64) {
        *self = self.current(t);
        let m = month(self.d);
        self.d = match p {
            Pick::Day(d) => d.min(D - 1),
            Pick::Month(i) => {
                let i = i.min(7);
                START[i] + (self.d - START[m]).min(days(i) - 1)
            }
            Pick::Anchor => ANCHORS
                .iter()
                .copied()
                .find(|&d| d > self.d)
                .unwrap_or(ANCHORS[0]),
        };
        self.tour = None;
    }
    pub(super) fn action(&mut self, op: WidgetOp, t: u64) {
        let c = self.current(t);
        match op {
            WidgetOp::Tab(d) => {
                self.set(Pick::Month(month(c.d).saturating_add_signed(d.into())), t)
            }
            WidgetOp::Item(d) => self.set(Pick::Day(c.d.saturating_add_signed(d.into())), t),
            WidgetOp::Zoom(d) => {
                self.set(Pick::Day(c.d.saturating_add_signed(isize::from(d) * 7)), t)
            }
            WidgetOp::Verb => self.set(Pick::Anchor, t),
            WidgetOp::View => self.totals = !self.totals,
            WidgetOp::Tour => {
                *self = c;
                self.tour = self.tour.is_none().then_some(t);
            }
            _ => {}
        }
    }
}
fn relief() -> &'static [u8] {
    static MAP: OnceLock<Vec<u8>> = OnceLock::new();
    MAP.get_or_init(|| {
        let data = crate::asset_codec::inflate_zlib(include_bytes!(
            "../providers/fixtures/gatun_replay/relief.z"
        ));
        assert_eq!(data.len(), 2 * NX * NY);
        data
    })
}
fn zb(x: usize, y: usize) -> f32 {
    let i = 2 * (y * NX + x);
    let b = relief();
    f32::from(i16::from_le_bytes([b[i], b[i + 1]]))
}
#[derive(Clone, Copy)]
struct Table(OrthoCam25);
impl Table {
    fn new(c: OrbitCamera) -> Self {
        Self(display::camera(
            -0.36 + (c.yaw_off * 0.42).clamp(-0.30, 0.48),
            (0.90 + c.pitch_off * 0.32).clamp(0.69, 1.10),
            0.251,
            0.385,
            1.,
            10.,
        ))
    }
    fn at(self, x: f32, y: f32, h: f32) -> (P, f32) {
        let c = self.0;
        let ((a, b), d, _) = c.project((x, h, y));
        ((c.cx + 0.169 * (a - c.cx), c.cy + 0.199 * (b - c.cy)), d)
    }
    fn geo(self, lon: f32, lat: f32, h: f32) -> P {
        self.at(
            2. * (lon - W) / (E - W) - 1.,
            1. - 2. * (lat - S) / (N - S),
            h,
        )
        .0
    }
    fn lake(self, h: f32) -> P {
        self.geo(-79.88, 9.16, h)
    }
}
fn zshape(z: f32) -> f32 {
    if z >= 0. {
        (z / 11000.).sqrt() * 0.34
    } else {
        z / 3800.
    }
}
fn mesh(c: Table, x: usize, y: usize) -> (P, f32) {
    c.at(
        2. * x as f32 / (NX - 1) as f32 - 1.,
        1. - 2. * y as f32 / (NY - 1) as f32,
        zshape(zb(x, y)),
    )
}
fn relief_ink(h: [f32; 4]) -> Ink {
    let m = h.iter().sum::<f32>() * 0.25;
    let k = (0.90 + (h[2] + h[3] - h[0] - h[1]) * 0.00068 + (h[1] + h[2] - h[0] - h[3]) * 0.00032)
        .clamp(0.43, 1.45);
    let ink = if m >= 0. {
        lerp_rgb(
            crate::holo::stage25d::scale_rgb(inks().primary, 0.48),
            inks().soil,
            (m / 460.).clamp(0., 1.).sqrt(),
        )
    } else {
        lerp_rgb(
            inks().ocean,
            inks().shelf,
            (1. + m / 800.).clamp(0., 1.).powf(1.25),
        )
    };
    scale_rgb(ink, k)
}
fn mesh_map(f: &mut PixelFb, c: Table) {
    let corners = [(-1., -1.), (1., -1.), (1., 1.), (-1., 1.)];
    let base = corners.map(|(x, y)| c.at(x, y, -0.34).0);
    let skirt = corners.map(|(x, y)| c.at(x, y, -0.435).0);
    quad(f, skirt, inks().night, 0.84);
    quad(f, base, inks().wall, 0.92);
    for i in 0..4 {
        let j = (i + 1) % 4;
        quad(f, [base[i], base[j], skirt[j], skirt[i]], inks().wall, 0.95);
        line(f, base[i], base[j], inks().dim, 0.52);
    }
    let coords = |n: usize, end: usize| (n + 2).min(end);
    let mut faces = Vec::new();
    for y in (0..NY - 1).step_by(2) {
        for x in (0..NX - 1).step_by(2) {
            let (a, b) = (coords(x, NX - 1), coords(y, NY - 1));
            let indices = [(x, y), (a, y), (a, b), (x, b)];
            let q = indices.map(|(x, y)| mesh(c, x, y));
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
fn tx(d: usize) -> f32 {
    XL + (XR - XL) * d as f32 / D as f32
}
fn wy(v: f32) -> f32 {
    WB - (WB - WT) * (v - 80.) / 6.
}
fn traffic_limit(total: bool) -> f32 {
    if total { 1000. } else { 35. }
}
fn ty(v: f32, total: bool) -> f32 {
    TB - (TB - TT) * v / traffic_limit(total)
}
fn chart(f: &mut PixelFb, total: bool) {
    rect(f, (XL, WT), (XR, WB), inks().wall, 0.66);
    rect(f, (XL, TT), (XR, TB), inks().wall, 0.69);
    for i in [80., 82., 84., 86.] {
        line(f, (XL, wy(i)), (XR, wy(i)), inks().dim, 0.35);
    }
    for i in if total {
        [0., 500., 1000.]
    } else {
        [0., 17.5, 35.]
    } {
        line(f, (XL, ty(i, total)), (XR, ty(i, total)), inks().dim, 0.37);
    }
    for d in START {
        let x = tx(d);
        line(f, (x, WT), (x, WB), inks().dim, 0.35);
        line(f, (x, TT), (x, TB), inks().dim, 0.36);
    }
    for d in 1..D {
        if let (Some(a), Some(b)) = (daily(d - 1), daily(d)) {
            let x = tx(d - 1);
            let z = tx(d);
            quad(
                f,
                [(x, wy(a)), (z, wy(b)), (z, WB), (x, WB)],
                inks().cool,
                0.19,
            );
            line(f, (x, wy(a)), (z, wy(b)), inks().cool, 0.94);
        }
    }
    for d in ANCHORS {
        if let Some(v) = daily(d) {
            let (x, y) = px(f, (tx(d), wy(v)));
            f.pixel_blip(x, y, inks().warm, inks().text, 2);
        }
    }
    for (m, v) in traffic().iter().enumerate() {
        monthly_bar(f, m, v, total, false);
    }
}
fn monthly_bar(f: &mut PixelFb, m: usize, row: &Month, total: bool, active: bool) {
    let left = tx(START[m]) + 0.004;
    let right = tx(START[m + 1]) - 0.004;
    let divisor = if total { 1. } else { days(m) as f32 };
    let mut acc = 0.;
    for (k, v) in row.class.iter().enumerate() {
        let low = ty(acc, total);
        acc += f32::from(*v) / divisor;
        let high = ty(acc, total);
        rect(
            f,
            (left, high),
            (right, low),
            beam_inks()[k],
            if active { 0.82 } else { 0.48 },
        );
        line(
            f,
            (left, high),
            (right, high),
            beam_inks()[k],
            if active { 0.95 } else { 0.70 },
        );
    }
}
fn backdrop(f: &mut PixelFb, p: Table, total: bool) {
    f.fill_bg(color_rgb(theme::pal().night_bg));
    let edge = color_rgb(theme::pal().edge);
    line(f, (0.024, 0.079), (0.977, 0.079), edge, 0.91);
    line(f, (0.497, 0.117), (0.497, 0.934), edge, 0.69);
    line(f, (0.024, 0.657), (0.470, 0.657), edge, 0.67);
    line(f, (0.024, 0.955), (0.977, 0.955), edge, 0.70);
    mesh_map(f, p);
    chart(f, total);
    for i in 0..4 {
        let x = 0.057 + i as f32 * 0.101;
        line(f, (x, 0.825), (x, 0.881), inks().dim, 0.53);
    }
}
fn dial(f: &mut PixelFb, p: Table, c: Ctrl) {
    let p0 = p.lake(0.018);
    let (x, y) = px(f, p0);
    f.ring_aa(x, y, 6.5, inks().cool, 0.80, 3.0, 0.78, false);
    let lo = p.lake(0.089);
    let hi = p.lake(0.53);
    let half = 0.012;
    let shift = |a: P, s| (a.0 + s, a.1);
    let tank = [
        shift(hi, -half),
        shift(hi, half),
        shift(lo, half),
        shift(lo, -half),
    ];
    quad(f, tank, inks().wall, 0.88);
    for (a, b) in tank.into_iter().zip(tank.into_iter().cycle().skip(1)) {
        line(f, a, b, inks().cool, 0.65);
    }
    line(f, p0, lo, inks().text, 0.62);
    for z in 0..=6 {
        let t = z as f32 / 6.;
        let p = (lo.0 + (hi.0 - lo.0) * t, lo.1 + (hi.1 - lo.1) * t);
        line(
            f,
            shift(p, -half * 0.75),
            shift(p, half * 0.87),
            inks().dim,
            0.49,
        );
    }
    if let Some(v) = daily(c.d) {
        let t = ((v - 80.) / 6.).clamp(0., 1.);
        let m = (lo.0 + (hi.0 - lo.0) * t, lo.1 + (hi.1 - lo.1) * t);
        quad(
            f,
            [
                shift(m, -half),
                shift(m, half),
                shift(lo, half),
                shift(lo, -half),
            ],
            inks().cool,
            0.67,
        );
        line(
            f,
            shift(m, -half * 1.3),
            shift(m, half * 1.3),
            inks().text,
            0.98,
        );
        let (x, y) = px(f, m);
        f.pixel_blip(x, y, inks().text, inks().cool, 1);
    }
}
fn dynamic(f: &mut PixelFb, p: Table, c: Ctrl) {
    dial(f, p, c);
    let m = month(c.d);
    let cx = tx(c.d);
    let left = tx(START[m]);
    let right = tx(START[m + 1]);
    rect(f, (left, WT), (right, WB), inks().cool, 0.071);
    rect(f, (left, TT), (right, TB), inks().cool, 0.062);
    monthly_bar(f, m, &traffic()[m], c.totals, true);
    if let Some(d) = c.d.checked_sub(7).filter(|_| week_change(c.d).is_some()) {
        rect(f, (tx(d), WT), (cx, WB), inks().warm, 0.10);
        line(f, (tx(d), WT), (tx(d), WB), inks().warm, 0.42);
    }
    line(f, (cx, WT), (cx, WB), inks().text, 0.65);
    line(
        f,
        (left + 0.004, TB + 0.010),
        (right - 0.004, TB + 0.010),
        inks().text,
        0.78,
    );
    if let Some(v) = daily(c.d) {
        let (x, y) = px(f, (cx, wy(v)));
        f.ring_aa(x, y, 6.5, inks().cool, 0.87, 3.4, 1., true);
        f.pixel_blip(x, y, inks().text, inks().cool, 2);
    }
    let row = &traffic()[m];
    let mut x = 0.057;
    for (k, v) in row.class.iter().enumerate() {
        let end = x + 0.303 * f32::from(*v) / f32::from(row.total);
        rect(f, (x, 0.835), (end, 0.873), beam_inks()[k], 0.76);
        line(f, (x, 0.835), (end, 0.835), beam_inks()[k], 0.97);
        x = end;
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
                u64::from(c.totals),
            ]),
        },
        moving,
        |f| backdrop(f, p, c.totals),
    );
    dynamic(f, p, c);
}
fn current(s: &SceneState) -> Ctrl {
    Ctrl::read(s).current(s.tick)
}
fn labels(b: &mut Buffer, r: Rect, p: Table, c: Ctrl) {
    text_at(b, r, (0.032, 0.010), "PANAMA ISTHMUS / NOAA RELIEF", TEAL);
    text_at(b, r, (0.515, 0.010), "GATUN / DAILY LEVEL IN FEET", TEAL);
    text_at(
        b,
        r,
        (0.515, 0.536),
        if c.totals {
            "OCEANGOING / MONTHLY COUNT"
        } else {
            "OCEANGOING / MONTHLY AVG PER DAY"
        },
        TEAL,
    );
    text_at(
        b,
        r,
        (0.032, 0.687),
        &format!("{} BEAM MIX / ACTUAL TRANSITS", MONTH[month(c.d)]),
        TEAL,
    );
    text_at(b, r, (0.032, 0.916), "BY VESSEL BEAM / FT", MUTED);
    let (x, y) = p.lake(0.34);
    text_at(b, r, (x - 0.084, y), "GATUN", MINT);
    text_at(b, r, (0.038, 0.114), "LAKE ELEVATION / 80-86 FT", MUTED);
    for (l, (x, y)) in [
        ("CARIBBEAN", p.geo(-79.75, 9.45, 0.075)),
        ("PACIFIC", p.geo(-79.63, 8.87, 0.082)),
    ] {
        text_at(b, r, (x - 0.017, y + 0.035), l, TEAL);
    }
    for v in [80., 82., 84., 86.] {
        text_at(b, r, (0.514, wy(v) - 0.012), &format!("{v:.0}"), MUTED);
    }
    for v in if c.totals {
        [0., 500., 1000.]
    } else {
        [0., 17.5, 35.]
    } {
        let s = if v == 17.5 {
            "17.5".into()
        } else {
            format!("{v:.0}")
        };
        text_at(b, r, (0.510, ty(v, c.totals) - 0.012), &s, MUTED);
    }
    for (m, name) in MONTH.into_iter().enumerate() {
        text_at(b, r, (tx(START[m]) + 0.010, 0.912), name, MUTED);
    }
    let t = &traffic()[month(c.d)];
    for (i, key) in ["<91 FT", "91-<107", "107+ FT"].into_iter().enumerate() {
        let ink = beam_inks()[i];
        let color = Color::Rgb(ink[0], ink[1], ink[2]);
        text_at(
            b,
            r,
            (0.050 + 0.143 * i as f32, 0.759),
            &format!("{key} {}", t.class[i]),
            color,
        );
    }
}
fn compact(b: &mut Buffer, r: Rect, c: Ctrl) {
    let m = month(c.d);
    let t = traffic()[m];
    let report = if c.totals {
        format!("{} TRANSITS", t.total)
    } else {
        format!("{:.1} TRANSITS/DAY AVG", rate(m))
    };
    let area = display::readout(
        b,
        r,
        &[
            &format!("GATUN / {} {:02} 2024", MONTH[m], c.d - START[m] + 1),
            &format!("LEVEL {}", level(c.d)),
            &weekly(c.d),
            &format!("{} {}", MONTH[m], report),
            &format!("BEAM <91 FT  {}", t.class[0]),
            &format!("91 TO <107 FT  {}", t.class[1]),
            &format!("107+ FT  {}", t.class[2]),
            "ACP / ACTUAL OCEANGOING TRANSITS",
        ],
    );
    display::plot(b, area, "LEVEL FT / JAN-AUG 2024", D, c.d, daily);
}
pub(super) fn render(b: &mut Buffer, r: Rect, s: &SceneState) {
    let c = current(s);
    let Some(plot) = Ctrl::canvas(r, s) else {
        return compact(b, r, c);
    };
    let a = plot.area;
    let p = Table::new(s.camera);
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
    let m = month(c.d);
    display::header(
        b,
        r,
        "PANAMA CANAL AUTHORITY   /   GATUN LAKE & OCEANGOING TRAFFIC   /   JAN-AUG 2024",
        &format!(
            "{} {:02} 2024   /   {}   /   {}   /   {}",
            MONTH[m],
            c.d - START[m] + 1,
            level(c.d),
            weekly(c.d),
            display::mode(c.tour)
        ),
        &format!(
            "{}   /   {} COMPLETED TRANSITS   /   {:.1} PER DAY ON AVERAGE",
            MONTH[m],
            traffic()[m].total,
            rate(m)
        ),
    );
    labels(b, a, p, c);
    display::footer(
        b,
        r,
        "7-DAY WINDOW   /   LOW 80.17 FT ON APR 23   /   HIGH 85.87 FT ON AUG 31   /   ACP",
    );
}
fn pick_norm((x, y): P, p: Table) -> Option<Pick> {
    if (XL..XR).contains(&x) {
        let d = (((x - XL) / (XR - XL) * D as f32) as usize).min(D - 1);
        if (WT..=0.508).contains(&y) {
            return Some(Pick::Day(d));
        }
        if (TT..=0.943).contains(&y) {
            return Some(Pick::Month(month(d)));
        }
    }
    let (a, b) = p.lake(0.34);
    (x < 0.49 && (x - a).powi(2) + 0.45 * (y - b).powi(2) < 0.038_f32.powi(2))
        .then_some(Pick::Anchor)
}
pub(super) fn pick(hit: display::Hit, s: &SceneState) -> Option<Pick> {
    pick_norm(hit.point, Table::new(s.camera))
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn published_water_and_transit_checks() {
        assert_eq!((0..D).filter(|&d| daily(d).is_some()).count(), 244);
        assert_eq!(START[2] - START[1], 29);
        assert_eq!(daily(ANCHORS[0]), Some(81.0));
        assert!((daily(ANCHORS[1]).unwrap() - 80.17).abs() < 0.001);
        assert!((daily(ANCHORS[2]).unwrap() - 85.38).abs() < 0.001);
        assert_eq!(traffic()[1].class, [132, 329, 201]);
        assert_eq!(traffic()[7].class, [153, 524, 280]);
        assert_eq!(format!("{:.1}/{:.1}", rate(1), rate(7)), "22.8/30.9");
    }
    #[test]
    fn seven_calendar_days_never_wraps_behind_january() {
        assert_eq!(week_change(6), None);
        assert_eq!(week_change(7), Some(daily(7).unwrap() - daily(0).unwrap()));
        assert_eq!(
            week_change(START[2]),
            Some(daily(60).unwrap() - daily(53).unwrap())
        );
        assert_eq!((0..D).filter_map(daily).reduce(f32::min), Some(80.17));
        assert_eq!(daily(D - 1), Some(85.87));
    }
    #[test]
    fn day_and_month_clicks_are_distinct() {
        let p = Table::new(OrbitCamera::default());
        let mut c = Ctrl::default();
        let x = tx(START[7] + 3);
        assert_eq!(pick_norm((x, 0.72), p), Some(Pick::Month(7)));
        c.set(Pick::Month(7), 0);
        assert_eq!(c.d, ANCHORS[2]);
        c.action(WidgetOp::Tour, 8);
        assert_eq!(c.current(32).d, 230);
        c.action(WidgetOp::Tour, 32);
        assert_eq!(c.current(200).d, 230);
        c.action(WidgetOp::Verb, 201);
        assert_eq!(c.d, ANCHORS[0]);
    }
}
