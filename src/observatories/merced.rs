//! USGS Merced River daily means displayed against static Yosemite relief.
use crate::{
    holo::{
        cache::{self, BackdropKey},
        color_rgb,
        fb::PixelFb,
        stage25d,
    },
    input::OrbitCamera,
    keymap::WidgetOp,
    scenes::SceneState,
    theme::{self, AMBER, MINT, MUTED, TEAL, bold, fg},
};
use ratatui::{buffer::Buffer, layout::Rect};
use sgp4::chrono::{Days, NaiveDate};
use std::sync::OnceLock;

use super::display::{self, Pane, Stage, fill, inks, label, line, px};
pub(super) const BANDS: (u16, u16) = (3, 1);
pub(super) const KEYS: crate::keymap::WidgetKeys =
    super::keys("Gauge", "Day", "Plan/relief", "July 1", Some("Peaks"));
pub(super) const SOURCES: &[&str] = &[
    "USGS MERCED RIVER / HAPPY ISLES AND POHONO / 2022-2023",
    URL,
    "Daily mean discharge in cubic feet per second. Static 3DEP terrain, not flood extent.",
];

impl Ctrl {
    pub(super) fn is_3d(self) -> bool {
        !self.plan
    }
}

const URL: &str = "https://waterdata.usgs.gov/monitoring-location/USGS-11266500/";
const TAG: u16 = Ctrl::TAG;
const DAYS: usize = 122;
const JULY: usize = 91;
const W: usize = 120;
const H: usize = 60;
static DEM: std::sync::LazyLock<Vec<u8>> =
    archive_bytes!("merced/merced-3dep-120x60.i16le", W * H * 2);
const NORTH: f32 = 37.7825;
const WEST: f32 = -119.716;
const SPAN_X: f32 = 0.171;
const SPAN_Y: f32 = 0.0855;
const GAUGES: [(&str, &str, f32, f32); 2] = [
    ("11264500", "HAPPY ISLES", -119.559_02, 37.731_304),
    ("11266500", "POHONO BRIDGE", -119.665_665, 37.716_278),
];
type P = (f32, f32);
type Ink = [u8; 3];
const MAX_Q: f32 = 9000.;

#[derive(Clone, Copy, Debug)]
enum Quality {
    Reported,
    Estimated,
    Ice,
}
#[derive(Clone, Copy, Debug)]
struct Reading {
    q: f32,
    quality: Quality,
}
type Archive = [[[Option<Reading>; DAYS]; 2]; 2];
fn data() -> &'static Archive {
    static C: OnceLock<Archive> = OnceLock::new();
    C.get_or_init(|| {
        let mut out = [[[None; DAYS]; 2]; 2];
        let mut counters = [0; 2];
        for line in archive_text!("merced/merced-daily-2022-2023.csv")
            .lines()
            .skip(1)
        {
            let c: Vec<_> = line.split(',').collect();
            assert_eq!(c.len(), 4);
            let i = GAUGES.iter().position(|s| s.0 == c[0]).unwrap();
            let n = counters[i];
            let year = 2022 + n / DAYS;
            let d =
                NaiveDate::from_ymd_opt(year as i32, 4, 1).unwrap() + Days::new((n % DAYS) as u64);
            assert_eq!(d.format("%Y-%m-%d").to_string(), c[1]);
            counters[i] += 1;
            if c[2].is_empty() {
                assert!(c[3].is_empty());
                continue;
            }
            let q: f32 = c[2].parse().unwrap();
            assert!(q.is_finite() && (0. ..MAX_Q).contains(&q));
            let quality = match c[3] {
                "" => Quality::Reported,
                "EST" => Quality::Estimated,
                "EST_ICE" => Quality::Ice,
                _ => unreachable!(),
            };
            out[i][n / DAYS][n % DAYS] = Some(Reading { q, quality });
        }
        assert_eq!(counters, [DAYS * 2; 2]);
        out
    })
}
fn day(d: usize) -> String {
    (NaiveDate::from_ymd_opt(2023, 4, 1).unwrap() + Days::new(d as u64))
        .format("%m-%d")
        .to_string()
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) enum Pick {
    Site(usize),
    Datum(usize, usize),
}
#[derive(Clone, Copy, Debug, Eq, PartialEq, Hash)]
pub(crate) struct Ctrl {
    site: usize,
    day: usize,
    plan: bool,
    tour: Option<u64>,
}
impl Default for Ctrl {
    fn default() -> Self {
        Self {
            site: 1,
            day: JULY,
            plan: false,
            tour: None,
        }
    }
}
impl Ctrl {
    fn peak(self, year: usize) -> Option<usize> {
        data()[self.site][year]
            .iter()
            .enumerate()
            .filter_map(|(day, r)| r.map(|v| (day, v.q)))
            .max_by(|a, b| a.1.total_cmp(&b.1))
            .map(|v| v.0)
    }
    fn resolved(self, t: u64) -> Self {
        self.tour.map_or(self, |start| Self {
            day: (self.day + ((t.saturating_sub(start) / 9) % DAYS as u64) as usize) % DAYS,
            ..self
        })
    }
    pub(super) fn set(&mut self, p: Pick, t: u64) {
        *self = self.resolved(t);
        self.tour = None;
        match p {
            Pick::Site(s) => self.site = s.min(1),
            Pick::Datum(s, d) => {
                self.site = s.min(1);
                self.day = d.min(DAYS - 1);
            }
        }
    }
    pub(super) fn action(&mut self, op: WidgetOp, t: u64) {
        let c = self.resolved(t);
        match op {
            WidgetOp::Tab(_) => self.set(Pick::Site(1 - c.site), t),
            WidgetOp::Item(d) => self.set(
                Pick::Datum(c.site, c.day.saturating_add_signed(d.into())),
                t,
            ),
            WidgetOp::Zoom(d) => {
                if let Some(day) = c.peak(usize::from(d > 0)) {
                    self.set(Pick::Datum(c.site, day), t);
                }
            }
            WidgetOp::Verb => self.set(Pick::Datum(c.site, JULY), t),
            WidgetOp::View => self.plan = !self.plan,
            WidgetOp::Tour => {
                *self = c;
                self.tour = self.tour.is_none().then_some(t);
            }
            _ => {}
        }
    }
}

const ROOM: Pane = Pane(0.047, 0.133, 0.552, 0.771);
const PLAN: Pane = Pane(0.055, 0.210, 0.536, 0.689);
const CHART: [Pane; 2] = [
    Pane(0.656, 0.218, 0.953, 0.409),
    Pane(0.656, 0.570, 0.953, 0.761),
];
const CARD: Pane = Pane(0.047, 0.818, 0.953, 0.937);

fn edge(f: &mut PixelFb, p: Pane, ink: Ink) {
    let q = [p.pt(0., 0.), p.pt(1., 0.), p.pt(1., 1.), p.pt(0., 1.)];
    for i in 0..4 {
        line(f, q[i], q[(i + 1) % 4], ink, 0.59);
    }
}
fn elevation(x: usize, y: usize) -> f32 {
    let i = 2 * (y * W + x);
    i16::from_le_bytes([DEM[i], DEM[i + 1]]) as f32
}
fn elev(x: f32, y: f32) -> f32 {
    let x = x.clamp(0., (W - 1) as f32);
    let y = y.clamp(0., (H - 1) as f32);
    let (i, j) = (x as usize, y as usize);
    let (a, b) = (x.fract(), y.fract());
    let (s, t) = ((i + 1).min(W - 1), (j + 1).min(H - 1));
    (elevation(i, j) * (1. - a) + elevation(s, j) * a) * (1. - b)
        + (elevation(i, t) * (1. - a) + elevation(s, t) * a) * b
}
fn uv(i: usize, j: usize) -> P {
    ((i as f32 + 0.5) / W as f32, (j as f32 + 0.5) / H as f32)
}
fn gauge_uv(site: usize) -> P {
    let (_, _, lon, lat) = GAUGES[site];
    ((lon - WEST) / SPAN_X, (NORTH - lat) / SPAN_Y)
}
fn shade(x: f32, y: f32, k: display::Inks) -> Ink {
    let h = elev(x, y);
    let gx = (elev(x + 1., y) - elev(x - 1., y)) / 2.;
    let gy = (elev(x, y + 1.) - elev(x, y - 1.)) / 2.;
    let l = (0.67 + (gy * 0.003 - gx * 0.0022)).clamp(0.18, 1.00);
    let z = ((h - 1030.) / 1700.).clamp(0., 1.);
    stage25d::scale_rgb(stage25d::lerp_rgb(k.shelf, k.frost, z), l)
}

#[derive(Clone, Copy)]
struct Valley(Option<Stage>);
impl Valley {
    fn new(c: Ctrl, cam: OrbitCamera) -> Self {
        Self((!c.plan).then(|| {
            Stage::fit(
                -0.24 + cam.yaw_off * 0.67,
                (0.68 + cam.pitch_off * 0.51).clamp(0.33, 1.04),
                stage25d::Box3D::new(-1., 1., 0., 0.64, -0.63, 0.63),
                [0.056, 0.161, 0.539, 0.697],
            )
        }))
    }
    fn key(self) -> u64 {
        self.0.map_or(0, Stage::key)
    }
    fn project(self, u: f32, v: f32, h: f32) -> Vertex {
        let Some(s) = self.0 else {
            return Vertex {
                p: PLAN.pt(u, v),
                near: 0.,
            };
        };
        let (x, y, z) = (2. * u - 1., (h - 980.) * 0.00036, 1.26 * (v - 0.5));
        Vertex {
            p: s.at(x, y, z),
            near: s.depth(x, y, z),
        }
    }
    fn site(self, site: usize) -> P {
        let (u, v) = gauge_uv(site);
        self.project(u, v, elev(u * W as f32 - 0.5, v * H as f32 - 0.5))
            .p
    }
    fn vertex_row(self, j: usize) -> [Vertex; W] {
        std::array::from_fn(|i| {
            let (u, v) = uv(i, j);
            self.project(u, v, elevation(i, j))
        })
    }
}

#[derive(Clone, Copy)]
struct Vertex {
    p: P,
    near: f32,
}
fn cross((a, b): P, (c, d): P, (x, y): P) -> f32 {
    (c - a) * (y - b) - (d - b) * (x - a)
}
struct DepthTile<'a> {
    left: usize,
    top: usize,
    right: usize,
    bottom: usize,
    values: &'a mut [f32],
}
impl<'a> DepthTile<'a> {
    fn new(f: &PixelFb, values: &'a mut Vec<f32>) -> Self {
        let [left, top, right, bottom] = ROOM.bounds(f);
        values.resize((right - left) * (bottom - top), f32::NEG_INFINITY);
        values.fill(f32::NEG_INFINITY);
        Self {
            left,
            top,
            right,
            bottom,
            values,
        }
    }
    fn triangle(&mut self, f: &mut PixelFb, vs: [Vertex; 3], ink: Ink) {
        let points = vs.map(|v| px(f, v.p));
        let [a, b, c] = points;
        let area = cross(a, b, c);
        if area.abs() < 1e-5 {
            return;
        }
        let span = |values: [f32; 3], lo: usize, hi: usize| {
            let start =
                (values.into_iter().fold(f32::INFINITY, f32::min).floor() as usize).clamp(lo, hi);
            let end = (values.into_iter().fold(f32::NEG_INFINITY, f32::max).ceil() as usize)
                .clamp(lo, hi);
            start..end
        };
        let cols = span(points.map(|p| p.0), self.left, self.right);
        let rows = span(points.map(|p| p.1), self.top, self.bottom);
        for y in rows {
            for x in cols.clone() {
                let p = (x as f32 + 0.5, y as f32 + 0.5);
                let (u, v) = (cross(b, c, p) / area, cross(c, a, p) / area);
                let w = 1. - u - v;
                if u.min(v).min(w) < -0.0001 {
                    continue;
                }
                let depth = u * vs[0].near + v * vs[1].near + w * vs[2].near;
                let i = (y - self.top) * (self.right - self.left) + x - self.left;
                if depth >= self.values[i] {
                    self.values[i] = depth;
                    f.set_px(x, y, ink[0], ink[1], ink[2], 255);
                }
            }
        }
    }
}
fn draw_terrain(f: &mut PixelFb, v: Valley) {
    let k = inks();
    fill(f, ROOM, inks().bed, 0.88);
    if v.0.is_none() {
        let [l, t, r, b] = PLAN.bounds(f);
        for y in t..b {
            for x in l..r {
                let u = (x - l) as f32 / (r - l) as f32 * W as f32 - 0.5;
                let v = (y - t) as f32 / (b - t) as f32 * H as f32 - 0.5;
                let c = shade(u, v, k);
                f.set_px(x, y, c[0], c[1], c[2], 255);
            }
        }
        edge(f, PLAN, inks().dim);
    } else {
        for l in 0..=8 {
            let w = l as f32 / 8.;
            line(
                f,
                v.project(w, 0., 980.).p,
                v.project(w, 1., 980.).p,
                inks().dim,
                0.27,
            );
            line(
                f,
                v.project(0., w, 980.).p,
                v.project(1., w, 980.).p,
                inks().dim,
                0.27,
            );
        }
        thread_local! {static DEPTH:std::cell::RefCell<Vec<f32>>=const{std::cell::RefCell::new(Vec::new())};}
        DEPTH.with_borrow_mut(|values| {
            let mut z = DepthTile::new(f, values);
            let mut top = v.vertex_row(0);
            for y in 1..H {
                let bottom = v.vertex_row(y);
                for x in 1..W {
                    let ink = shade(x as f32 - 0.5, y as f32 - 0.5, k);
                    z.triangle(f, [top[x - 1], top[x], bottom[x]], ink);
                    z.triangle(f, [top[x - 1], bottom[x], bottom[x - 1]], ink);
                }
                top = bottom;
            }
        });
    }
    edge(f, ROOM, inks().dim);
}
fn backdrop(f: &mut PixelFb, v: Valley) {
    let p = theme::pal();
    f.fill_bg(color_rgb(p.night_bg));
    stage25d::draw_chamber_frame(f, color_rgb(p.edge), color_rgb(p.primary));
    draw_terrain(f, v);
    for r in CHART {
        fill(f, r, inks().bed, 0.88);
        for j in 1..=2 {
            let v = j as f32 / 3.;
            line(f, r.pt(0., v), r.pt(1., v), inks().dim, 0.27);
        }
        for d in [0, 30, 61, 91] {
            let u = day_x(d);
            line(f, r.pt(u, 0.), r.pt(u, 1.), inks().dim, 0.29);
        }
        edge(f, r, inks().dim);
    }
    fill(f, CARD, inks().bed, 0.85);
    edge(f, CARD, inks().dim);
}
fn day_x(d: usize) -> f32 {
    (d as f32 + 0.5) / DAYS as f32
}
fn symbol(f: &mut PixelFb, p: P, r: f32, ink: Ink, opacity: f32) {
    let (x, y) = px(f, p);
    f.ring_aa(x, y, r, ink, 0.9, 2.95, opacity, false);
}
fn marked(v: Reading) -> bool {
    !matches!(v.quality, Quality::Reported)
}
fn chart(f: &mut PixelFb, c: Ctrl, i: usize, p: Pane) {
    let u = day_x(c.day);
    let (a, b) = p.pt((u - 0.009).max(0.), 0.);
    let (x, y) = p.pt((u + 0.009).min(1.), 1.);
    fill(f, Pane(a, b, x, y), inks().cool, 0.16);
    for (yr, ink) in [inks().warm, inks().cool].into_iter().enumerate() {
        let mut last: Option<(P, bool)> = None;
        for (d, &v) in data()[i][yr].iter().enumerate() {
            let now = v.map(|v| (p.pt(day_x(d), 1. - v.q / MAX_Q), marked(v)));
            if let (Some((a, m)), Some((b, n))) = (last, now) {
                if m || n {
                    line(f, a, ((a.0 + b.0) * 0.5, (a.1 + b.1) * 0.5), ink, 0.53);
                } else {
                    line(f, a, b, ink, 0.88);
                }
            }
            if let Some((point, flag)) = now {
                let (x, y) = px(f, point);
                if flag {
                    symbol(f, point, 3.1, ink, 0.81);
                } else {
                    f.dot_glow(x, y, ink, 1.15, 3., 0.66, false);
                }
                if d == c.day {
                    symbol(f, point, 6.1, ink, 0.94);
                }
            }
            last = now;
        }
    }
    line(f, p.pt(u, 0.), p.pt(u, 1.), inks().text, 0.65);
}
fn gauges(f: &mut PixelFb, c: Ctrl, v: Valley) {
    for i in 0..2 {
        let p = v.site(i);
        let (x, y) = px(f, p);
        let active = c.site == i;
        if active {
            symbol(f, p, 11.3, inks().cool, 0.73);
        }
        symbol(f, p, 5.3, inks().cool, 0.90);
        f.pixel_blip(x, y, inks().cool, inks().text, 2);
        let p2 = (
            p.0 + if i == 0 { -0.028 } else { 0.028 },
            p.1 + if i == 0 { -0.060 } else { 0.050 },
        );
        line(f, p, p2, inks().text, if active { 0.85 } else { 0.63 });
    }
}
fn draw(f: &mut PixelFb, c: Ctrl, v: Valley, moving: bool) {
    cache::get_or_render(
        f,
        BackdropKey {
            tag: TAG,
            w: f.w as u16,
            h: f.h as u16,
            pal_hash: display::palette_hash(),
            params: v.key(),
        },
        moving,
        |f| backdrop(f, v),
    );
    gauges(f, c, v);
    for (i, p) in CHART.into_iter().enumerate() {
        chart(f, c, i, p);
    }
}
fn report(b: Option<Reading>) -> String {
    b.map_or("NO DATA".into(), |b| {
        let v = if b.q.fract() == 0. {
            format!("{:.0}", b.q)
        } else {
            format!("{:.1}", b.q)
        };
        let flag = match b.quality {
            Quality::Reported => "",
            Quality::Estimated => " EST",
            Quality::Ice => " EST/ICE",
        };
        format!("{v}{flag}")
    })
}
fn pair(c: Ctrl, i: usize) -> String {
    let r = data()[i].each_ref().map(|y| report(y[c.day]));
    format!("2022 {} | 2023 {} cfs", r[0], r[1])
}
fn labels(buf: &mut Buffer, r: Rect, c: Ctrl, v: Valley) {
    label(
        buf,
        r,
        (0.052, 0.056),
        "YOSEMITE VALLEY / USGS 3DEP",
        bold(TEAL),
    );
    label(buf, r, (0.657, 0.056), "2022", bold(AMBER));
    label(buf, r, (0.753, 0.056), "2023", bold(MINT));
    for (i, p) in CHART.into_iter().enumerate() {
        let style = if i == c.site { bold(MINT) } else { fg(TEAL) };
        label(buf, r, (p.0, p.1 - 0.070), GAUGES[i].1, style);
        label(buf, r, (p.0 - 0.054, p.1), "9000", fg(MUTED));
        label(buf, r, (p.0 - 0.054, p.3), "0", fg(MUTED));
    }
    map_labels(buf, r, c, v);
    chart_labels(buf, r, c);
}
fn map_labels(buf: &mut Buffer, r: Rect, c: Ctrl, v: Valley) {
    let names = ["HAPPY ISLES", "POHONO"];
    for (i, name) in names.into_iter().enumerate() {
        let (x, y) = v.site(i);
        let pos = if i == 0 {
            ((x - 0.127).clamp(0.055, 0.421), (y - 0.074).max(0.151))
        } else {
            ((x + 0.032).min(0.473), (y + 0.041).min(0.635))
        };
        label(
            buf,
            r,
            pos,
            name,
            if c.site == i { bold(MINT) } else { fg(TEAL) },
        );
    }
    label(
        buf,
        r,
        (0.064, 0.704),
        if c.plan {
            "NORTH UP / STATIC TERRAIN"
        } else {
            "RELIEF / EXAGGERATED HEIGHT"
        },
        fg(MUTED),
    );
}
fn chart_labels(buf: &mut Buffer, r: Rect, c: Ctrl) {
    for (d, s) in [(0, "APR"), (30, "MAY"), (61, "JUN"), (91, "JUL")] {
        label(buf, r, (CHART[1].pt(day_x(d), 1.).0, 0.793), s, fg(MUTED));
    }
    label(
        buf,
        r,
        (0.064, 0.862),
        "DAILY MEAN / cfs / OPEN POINT = ESTIMATED",
        fg(MUTED),
    );
    if r.width >= 112 {
        label(
            buf,
            r,
            (0.565, 0.862),
            "STATIC TERRAIN / NOT WATER LEVEL",
            fg(MUTED),
        );
    }
    for (i, (x, name)) in [(0.064, "HAPPY"), (0.553, "POHONO")]
        .into_iter()
        .enumerate()
    {
        label(
            buf,
            r,
            (x, 0.916),
            &format!("{name}  {}", pair(c, i)),
            if c.site == i { bold(MINT) } else { fg(TEAL) },
        );
    }
}
fn state(st: &SceneState) -> Ctrl {
    Ctrl::read(st).resolved(st.tick)
}
fn peak_note(c: Ctrl, year: usize) -> String {
    c.peak(year).map_or_else(
        || "NO DATA".into(),
        |d| {
            format!(
                "{} {} / {}",
                2022 + year,
                day(d),
                report(data()[c.site][year][d])
            )
        },
    )
}
// North-up plan using the same elevation grid and normalized station
// positions as the graphical map. Approximate a terminal cell as 1:2.
fn text_plan(buf: &mut Buffer, r: Rect, c: Ctrl) {
    let (id, name, lon, lat) = GAUGES[c.site];
    let tag = ["A", "B"];
    let other = 1 - c.site;
    let area = display::readout(
        buf,
        r,
        &[
            &format!("PLAN {} / [{}] {name}", day(c.day), tag[c.site]),
            &pair(c, c.site),
            &format!("USGS {id}   /   {lat:.4} N  {:.4} W", -lon),
            &format!("{}  {}  /  {}", tag[other], GAUGES[other].1, pair(c, other)),
            "USGS DAILY MEAN / EST = ESTIMATE",
            "USGS 3DEP / NORTH UP / . LOW TO # HIGH / TERRAIN ONLY",
        ],
    );
    if area.width < 16 || area.height < 4 {
        return;
    }
    let ratio = 2. * SPAN_X * (NORTH - SPAN_Y / 2.).to_radians().cos() / SPAN_Y;
    let w = area
        .width
        .min((ratio * f32::from(area.height)).round() as u16)
        .min(W as u16);
    let h = area.height.min((f32::from(w) / ratio).round() as u16);
    let map = Rect::new(area.x + (area.width - w) / 2, area.y, w, h);
    let p = theme::pal();
    for y in 0..h {
        let j = (2 * usize::from(y) + 1) * H / (2 * usize::from(h));
        for x in 0..w {
            let i = (2 * usize::from(x) + 1) * W / (2 * usize::from(w));
            let level = (((elevation(i, j) - 1030.) / 1700.).clamp(0., 1.) * 7.).round() as usize;
            let color = [
                p.edge,
                p.muted,
                p.muted,
                p.secondary,
                p.secondary,
                p.primary,
                p.primary,
                p.text,
            ][level];
            buf[(map.x + x, map.y + y)]
                .set_char(b".:-=+ox#"[level] as char)
                .set_style(fg(color));
        }
    }
    for (i, mark) in tag.into_iter().enumerate() {
        let (u, v) = gauge_uv(i);
        let x = map.x + ((u * f32::from(w)) as u16).clamp(1, w - 2);
        let y = map.y + ((v * f32::from(h)) as u16).min(h - 1);
        let (s, ink) = if i == c.site {
            (format!("[{mark}]"), p.warn)
        } else {
            (format!(" {mark} "), p.text)
        };
        theme::write(buf, Rect::new(x - 1, y, 3, 1), &s, bold(ink));
    }
}

fn compact(buf: &mut Buffer, r: Rect, c: Ctrl) {
    if c.plan {
        return text_plan(buf, r, c);
    }
    let values = &data()[c.site];
    let area = display::readout(
        buf,
        r,
        &[
            &format!("{} / {}", GAUGES[c.site].1, day(c.day)),
            &format!("2022 {} cfs", report(values[0][c.day])),
            &format!("2023 {} cfs", report(values[1][c.day])),
            "USGS DAILY MEAN",
            "EST = ESTIMATE",
            GAUGES[1 - c.site].1,
            &pair(c, 1 - c.site),
            "APR-JUL PEAKS / cfs",
            &peak_note(c, 0),
            &peak_note(c, 1),
        ],
    );
    display::plot(buf, area, "2023 / APR-JUL / cfs", DAYS, c.day, |i| {
        values[1][i].map(|v| v.q)
    });
}
pub(super) fn render(buf: &mut Buffer, r: Rect, st: &SceneState) {
    let c = state(st);
    let Some(plot) = Ctrl::canvas(r, st) else {
        return compact(buf, r, c);
    };
    let a = plot.area;
    let v = Valley::new(c, st.camera);
    display::present(buf, a, TAG, (c, v.key()), |f| {
        draw(f, c, v, st.camera.moving())
    });
    if let Some(r) = plot.summary {
        let other = 1 - c.site;
        let rates = data()[other].each_ref().map(|y| report(y[c.day]));
        let label = if other == 0 { "HAPPY ISLES" } else { "POHONO" };
        display::tag(
            buf,
            a,
            [0.052, 0.881, 0.95],
            &format!("{label} / {} | {} cfs", rates[0], rates[1]),
            TEAL,
        );
        return compact(buf, r, c);
    }
    display::header(
        buf,
        r,
        &format!(
            "YOSEMITE   /   MERCED RIVER   /   USGS {}   /   APR-JUL",
            GAUGES[c.site].0
        ),
        &format!(
            "{}   /   {}   /   {}   /   {}",
            GAUGES[c.site].1,
            day(c.day),
            pair(c, c.site),
            display::mode(c.tour)
        ),
        &format!(
            "SEASON PEAKS   /   {}   /   {} cfs",
            peak_note(c, 0),
            peak_note(c, 1)
        ),
    );
    labels(buf, a, c, v);
    display::footer(
        buf,
        r,
        "USGS SITE DATES   /   cfs = CUBIC FEET PER SECOND   /   3DEP SHOWS TERRAIN ONLY",
    );
}
fn pick_norm(v: Valley, p: P, w: u16, h: u16) -> Option<Pick> {
    for (i, b) in CHART.into_iter().enumerate() {
        if let Some((u, _)) = b.hit(p) {
            return Some(Pick::Datum(i, ((u * DAYS as f32) as usize).min(DAYS - 1)));
        }
    }
    if ROOM.hit(p).is_some() {
        return (0..2)
            .map(|i| {
                let (x, y) = v.site(i);
                (
                    i,
                    ((x - p.0) * f32::from(w)).hypot(2. * (y - p.1) * f32::from(h)),
                )
            })
            .min_by(|a, b| a.1.total_cmp(&b.1))
            .filter(|(_, d)| *d <= 4.5)
            .map(|(i, _)| Pick::Site(i));
    }
    None
}
pub(super) fn pick(hit: display::Hit, st: &SceneState) -> Option<Pick> {
    pick_norm(
        Valley::new(state(st), st.camera),
        hit.point,
        hit.area.width,
        hit.area.height,
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn same_calendar_day_values_and_usgs_flags_are_preserved() {
        let c = Ctrl::default();
        assert_eq!(day(c.day), "07-01");
        assert_eq!(pair(c, 1), "2022 175 | 2023 4580 cfs");
        assert_eq!(pair(c, 0), "2022 125 | 2023 3010 cfs");
        assert_eq!(report(data()[0][1][3]), "202 EST/ICE");
        assert_eq!(report(data()[1][0][21]), "969 EST");
        assert_eq!(report(None), "NO DATA");
    }
    #[test]
    fn text_plan_places_both_gauges_on_the_same_north_up_grid() {
        let mut c = Ctrl {
            plan: true,
            ..Ctrl::default()
        };
        let mut point = |site| {
            c.site = site;
            let r = Rect::new(3, 4, 76, 19);
            let mut b = Buffer::empty(r);
            compact(&mut b, r, c);
            let pin = if site == 0 { "A" } else { "B" };
            let pos = b
                .content
                .iter()
                .rposition(|cell| cell.symbol() == pin)
                .unwrap();
            let (x, y) = b.pos_of(pos);
            assert!(y >= r.y + 6);
            assert_eq!(b[(x - 1, y)].symbol(), "[");
            assert_eq!(b[(x + 1, y)].symbol(), "]");
            (x, y)
        };
        let (ax, ay) = point(0);
        let (bx, by) = point(1);
        assert!(ax > bx && ay < by);
    }

    #[test]
    fn map_projection_and_station_and_date_pointers_share_one_controller() {
        let mut c = Ctrl::default();
        for yaw_off in [-1., 0., 1.] {
            let v = Valley::new(
                c,
                OrbitCamera {
                    yaw_off,
                    ..Default::default()
                },
            );
            for i in 0..2 {
                assert_eq!(pick_norm(v, v.site(i), 120, 40), Some(Pick::Site(i)));
            }
        }
        c.action(WidgetOp::View, 0);
        let v = Valley::new(c, Default::default());
        assert_eq!(pick_norm(v, v.site(1), 120, 40), Some(Pick::Site(1)));
        assert_eq!(
            pick_norm(v, CHART[0].pt(day_x(3), 0.6), 120, 40),
            Some(Pick::Datum(0, 3))
        );
        c.action(WidgetOp::Tour, 100);
        assert_eq!(c.resolved(127).day, JULY + 3);
        c.action(WidgetOp::Tour, 127);
        assert_eq!(c.resolved(900).day, JULY + 3);
        c.action(WidgetOp::Verb, 900);
        assert_eq!(c.day, JULY);
    }
}
