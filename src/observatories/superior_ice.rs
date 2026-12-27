//! Aligned NOAA Great Lakes ice charts and separate published lakewide percentages.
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
    theme::{self, AMBER, MINT, MUTED, TEAL, bold, fg},
};
use ratatui::{buffer::Buffer, layout::Rect};
use std::sync::OnceLock;

use super::display::{self, inks, label as at, line, px as xy, quad, rect, rgb};
pub(super) const BANDS: (u16, u16) = (3, 1);
pub(super) const KEYS: crate::keymap::WidgetKeys =
    super::keys("Site", "Date", "Ice/Difference", "Feb '24 Peak", None);
pub(super) const SOURCES: &[&str] = &[
    "NOAA GLERL / US NATIONAL ICE CENTER / FEBRUARY 2014 AND 2024",
    "https://www.glerl.noaa.gov/data/ice/",
    "Charts show concentration. Lakewide values are separately published. Not for navigation.",
    "CoastWatch provides the St. Clair series. The Feb 27, 2014 map is interpolated.",
    COASTWATCH,
];
const COASTWATCH: &str =
    "https://coastwatch.glerl.noaa.gov/statistics/great-lakes-ice-concentration/";
const PERIOD: &str = "Ice concentration / Feb 1-28, 2014 and 2024";

// Follow NOAA's 1-based lake IDs. Coordinates identify the opening chart cell.
pub(crate) const PLACES: &[Place] = &[
    Place::new(
        "superior",
        "Lake Superior",
        "USA / Canada",
        PERIOD,
        "https://www.glerl.noaa.gov/data/ice/glicd/daily/sup.txt",
    )
    .coords(47.49916, -88.20648)
    .aliases("Duluth Thunder Bay Marquette Minnesota Wisconsin Michigan Ontario"),
    Place::new(
        "michigan",
        "Lake Michigan",
        "USA",
        PERIOD,
        "https://www.glerl.noaa.gov/data/ice/glicd/daily/mic.txt",
    )
    .coords(45.72738, -86.39547)
    .aliases("Chicago Milwaukee Green Bay Illinois Indiana Wisconsin"),
    Place::new(
        "huron",
        "Lake Huron",
        "USA / Canada",
        PERIOD,
        "https://www.glerl.noaa.gov/data/ice/glicd/daily/hur.txt",
    )
    .coords(44.67570, -83.12919)
    .aliases("Georgian Bay Saginaw Bay Michigan Ontario"),
    Place::new(
        "erie",
        "Lake Erie",
        "USA / Canada",
        PERIOD,
        "https://www.glerl.noaa.gov/data/ice/glicd/daily/eri.txt",
    )
    .coords(42.21435, -81.91647)
    .aliases("Toledo Cleveland Buffalo Ohio Michigan Pennsylvania New York Ontario"),
    Place::new(
        "ontario",
        "Lake Ontario",
        "USA / Canada",
        PERIOD,
        "https://www.glerl.noaa.gov/data/ice/glicd/daily/ont.txt",
    )
    .coords(44.14257, -77.17875)
    .aliases("Toronto Hamilton Rochester Kingston New York"),
    Place::new(
        "st-clair",
        "Lake St. Clair",
        "USA / Canada",
        PERIOD,
        COASTWATCH,
    )
    .coords(42.44224, -82.69261)
    .aliases("St Clair Saint Clair Detroit Windsor Michigan Ontario"),
];
const MAPS: [&[u8]; PLACES.len()] = [
    include_bytes!(concat!(
        env!("WORLDDATA_FIXTURES_DIR"),
        "/superior_ice/superior.z"
    )),
    include_bytes!(concat!(
        env!("WORLDDATA_FIXTURES_DIR"),
        "/superior_ice/michigan.z"
    )),
    include_bytes!(concat!(
        env!("WORLDDATA_FIXTURES_DIR"),
        "/superior_ice/huron.z"
    )),
    include_bytes!(concat!(
        env!("WORLDDATA_FIXTURES_DIR"),
        "/superior_ice/erie.z"
    )),
    include_bytes!(concat!(
        env!("WORLDDATA_FIXTURES_DIR"),
        "/superior_ice/ontario.z"
    )),
    include_bytes!(concat!(
        env!("WORLDDATA_FIXTURES_DIR"),
        "/superior_ice/st-clair.z"
    )),
];
const TAG: u16 = Ctrl::TAG;
const DAYS: usize = 28;
const LAND: u16 = u16::MAX;
const OTHER: u16 = LAND - 1;
const X: [f32; 2] = [0.252, 0.748];
const CY: f32 = 0.361;
const SX: f32 = 0.182;
const SY: f32 = 0.236;
const X0: f32 = 0.095;
const X1: f32 = 0.941;
const Y0: f32 = 0.698;
const Y1: f32 = 0.891;
type Point = (f32, f32);
type Ink = [u8; 3];

#[derive(Clone, Copy)]
struct Daily {
    report: [f32; 2],
    interpolated: [bool; 2],
}

fn published(index: usize) -> Vec<Daily> {
    let mut daily = Vec::with_capacity(DAYS);
    for row in archive_labels!("superior_ice/published.csv")
        .lines()
        .skip(1)
    {
        let mut c = row.split(',');
        if c.next() != Some(PLACES[index].id) {
            continue;
        }
        assert_eq!(c.next().unwrap().parse::<usize>().unwrap(), daily.len() + 1);
        daily.push(Daily {
            report: std::array::from_fn(|_| c.next().unwrap().parse().unwrap()),
            interpolated: std::array::from_fn(|_| c.next().unwrap() == "1"),
        });
    }
    assert_eq!(daily.len(), DAYS);
    daily
}

struct Archive {
    w: usize,
    h: usize,
    water: usize,
    sites: [usize; 5],
    indices: Vec<u16>,
    axes: Vec<i32>,
    frames: Vec<u8>,
    daily: Vec<Daily>,
    mean: [f32; 2],
    peak: usize,
}

impl Archive {
    fn load(index: usize) -> Self {
        // The generator verifies each latitude row and longitude column is constant.
        // These two axes preserve all five decimals of every NOAA cell coordinate.
        let mut frames = crate::asset_codec::inflate_zlib(MAPS[index]);
        let w = usize::from(u16::from_le_bytes([frames[0], frames[1]]));
        let h = usize::from(u16::from_le_bytes([frames[2], frames[3]]));
        let pins = frames[4..24].as_chunks::<4>().0;
        let sites = std::array::from_fn(|i| u32::from_le_bytes(pins[i]) as usize);
        let mut water = 0u16;
        let indices = frames[24..24 + w * h]
            .iter()
            .map(|&id| match id {
                0 => LAND,
                n if usize::from(n) == index + 1 => {
                    water += 1;
                    water - 1
                }
                _ => OTHER,
            })
            .collect();
        let end = 24 + w * h + 4 * (w + h);
        let axes = frames[24 + w * h..end]
            .as_chunks::<4>()
            .0
            .iter()
            .copied()
            .map(i32::from_le_bytes)
            .collect();
        frames.drain(..end);
        let water = usize::from(water);
        assert_eq!(frames.len(), 2 * DAYS * water);
        let daily = published(index);
        let mean =
            std::array::from_fn(|i| daily.iter().map(|d| d.report[i]).sum::<f32>() / DAYS as f32);
        let peak = (0..DAYS)
            .max_by(|&a, &b| daily[a].report[1].total_cmp(&daily[b].report[1]))
            .unwrap();
        Self {
            w,
            h,
            water,
            sites,
            indices,
            axes,
            frames,
            daily,
            mean,
            peak,
        }
    }

    fn change(&self, day: usize, p: usize) -> Option<i16> {
        Some(i16::from(self.val(1, day, p)?) - i16::from(self.val(0, day, p)?))
    }

    fn val(&self, k: usize, d: usize, p: usize) -> Option<u8> {
        let index = self.indices[p];
        if index >= OTHER {
            return None;
        }
        let n = self.frames[(k * DAYS + d) * self.water + usize::from(index)];
        (n <= 100).then_some(n)
    }

    fn pos(&self, p: usize) -> Option<(f64, f64)> {
        (self.indices[p] < OTHER).then(|| {
            let at = |i: usize| f64::from(self.axes[i]) / 100000.;
            (at(p / self.w), -at(self.h + p % self.w))
        })
    }

    // Turn the north-south Michigan chart clockwise to fit both plates.
    // Both the map and pointer use this transform, with north marked in the title.
    fn turned(&self) -> bool {
        self.h > self.w
    }

    fn cell(&self, (u, v): Point) -> Option<usize> {
        let axis = |t: f32, n: usize| ((t * n as f32) as usize).min(n - 1);
        ((0.0..1.).contains(&u) && (0.0..1.).contains(&v)).then(|| {
            if self.turned() {
                (self.h - 1 - axis(u, self.h)) * self.w + axis(v, self.w)
            } else {
                axis(v, self.h) * self.w + axis(u, self.w)
            }
        })
    }

    fn pixel_uv(&self, p: usize) -> Point {
        let x = ((p % self.w) as f32 + 0.5) / self.w as f32;
        let y = ((p / self.w) as f32 + 0.5) / self.h as f32;
        if self.turned() { (1. - y, x) } else { (x, y) }
    }
}

fn archive(index: usize) -> &'static Archive {
    static LAKES: [OnceLock<Archive>; PLACES.len()] = [const { OnceLock::new() }; PLACES.len()];
    LAKES[index].get_or_init(|| Archive::load(index))
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) enum Pick {
    Date(usize),
    Cell(usize),
}
#[derive(Clone, Copy, Debug, Eq, PartialEq, Hash)]
pub(crate) struct Ctrl {
    day: usize,
    pixel: usize,
    lake: u8,
    diff: bool,
    tour: Option<u64>,
}
impl Default for Ctrl {
    fn default() -> Self {
        Self::opening(0)
    }
}
impl Ctrl {
    fn opening(index: usize) -> Self {
        let a = archive(index);
        Self {
            lake: index as u8,
            day: a.peak,
            pixel: a.sites[2],
            diff: false,
            tour: None,
        }
    }
    pub(super) fn locate(&mut self, index: usize) {
        let index = if index < PLACES.len() { index } else { 0 };
        if usize::from(self.lake) != index {
            *self = Self::opening(index);
        }
    }
    fn data(self) -> &'static Archive {
        archive(usize::from(self.lake))
    }
    fn title(self) -> String {
        PLACES[usize::from(self.lake)].name.to_ascii_uppercase()
    }
    fn series(self) -> (&'static str, usize) {
        if PLACES[usize::from(self.lake)].id == "st-clair" {
            ("NOAA COASTWATCH", 2)
        } else {
            ("NOAA GLERL", 1)
        }
    }
    pub(super) fn is_3d(self) -> bool {
        true
    }
    fn resolved(mut self, tick: u64) -> Self {
        if let Some(o) = self.tour {
            self.day = (self.day + ((tick.saturating_sub(o) / 30) % DAYS as u64) as usize) % DAYS;
        }
        self
    }
    pub(super) fn set(&mut self, p: Pick, tick: u64) {
        *self = self.resolved(tick);
        self.tour = None;
        match p {
            Pick::Date(d) => self.day = d,
            Pick::Cell(i) => self.pixel = i,
        }
    }
    pub(super) fn action(&mut self, op: WidgetOp, tick: u64) {
        let c = self.resolved(tick);
        match op {
            WidgetOp::Tab(d) => {
                let sites = c.data().sites;
                let i = sites.iter().position(|&p| p == c.pixel).unwrap_or(2);
                let next = (i as isize + isize::from(d)).rem_euclid(sites.len() as isize) as usize;
                self.set(Pick::Cell(sites[next]), tick);
            }
            WidgetOp::Item(d) => self.set(
                Pick::Date(c.day.saturating_add_signed(d.into()).min(DAYS - 1)),
                tick,
            ),
            WidgetOp::Verb => self.set(Pick::Date(c.data().peak), tick),
            WidgetOp::View => self.diff = !self.diff,
            WidgetOp::Tour => {
                *self = c;
                self.tour = self.tour.is_none().then_some(tick);
            }
            _ => {}
        }
    }
}
struct Plate {
    cam: OrthoCam25,
    half: Point,
}
impl Plate {
    fn new(i: usize, c: OrbitCamera, a: &Archive, pixels: (usize, usize)) -> Self {
        let yaw = -0.075 + (c.yaw_off * 0.34).clamp(-0.22, 0.28);
        let pitch = (0.79 + c.pitch_off * 0.35).clamp(0.56, 0.94);
        let cam = display::camera(yaw, pitch, X[i], CY, 1., 9.);
        // Match the native grid aspect at the opening tilt. Keep the same
        // scale on both dates and let subsequent orbit foreshorten the maps.
        let aspect = a.w.max(a.h) as f32 / a.w.min(a.h) as f32;
        let ratio = aspect * 0.79_f32.sin() * SY / SX * pixels.1 as f32 / pixels.0.max(1) as f32;
        let half = ((0.77 * ratio).min(1.), (1. / ratio).min(0.77));
        Self { cam, half }
    }
    fn point(&self, (u, v): Point, h: f32) -> Point {
        let c = self.cam;
        let ((x, y), _, _) =
            c.project(((2. * u - 1.) * self.half.0, h, (2. * v - 1.) * self.half.1));
        (c.cx + SX * (x - c.cx), c.cy + SY * (y - c.cy))
    }
    fn inv(&self, (x, y): Point) -> Point {
        let c = self.cam;
        let (nx, ny) = ((x - c.cx) / SX, (y - c.cy) / SY);
        let rz = ny * c.persp_d / (c.persp_d * c.sin_p + ny * c.cos_p);
        let rx = nx * (1. - rz * c.cos_p / c.persp_d);
        (
            ((rx * c.cos_y + rz * c.sin_y) / self.half.0 + 1.) / 2.,
            ((-rx * c.sin_y + rz * c.cos_y) / self.half.1 + 1.) / 2.,
        )
    }
    fn outline(&self, h: f32) -> [Point; 4] {
        [(0., 0.), (1., 0.), (1., 1.), (0., 1.)].map(|p| self.point(p, h))
    }
}
fn ice(n: u8) -> Ink {
    let t = f32::from(n) / 100.;
    if n < 65 {
        lerp_rgb(inks().ocean, inks().shelf, t / 0.65)
    } else {
        lerp_rgb(inks().shelf, inks().frost, (t - 0.65) / 0.35)
    }
}
fn delta(n: i16) -> Ink {
    let base = inks().wall;
    if n < 0 {
        lerp_rgb(base, inks().violet, f32::from(-n) / 100.)
    } else {
        lerp_rgb(base, inks().warm, f32::from(n) / 100.)
    }
}
// Both plates use exactly the same discrete ice classes and land
// texture. Build one small palette per redraw, outside the pixel loop.
struct MapColors {
    cover: [Ink; 101],
    change: [Ink; 201],
    land: [Ink; 17],
    rim: Ink,
    missing: Ink,
    other: Ink,
}
impl MapColors {
    fn new() -> Self {
        let k = inks();
        Self {
            cover: std::array::from_fn(|n| ice(n as u8)),
            change: std::array::from_fn(|n| delta(n as i16 - 100)),
            land: std::array::from_fn(|n| lerp_rgb(k.grid, k.edge, 0.25 + n as f32 / 16. * 0.49)),
            rim: k.edge,
            missing: scale_rgb(k.violet, 0.34),
            other: k.panel,
        }
    }

    fn surface(&self, a: &Archive, c: Ctrl, k: usize, i: usize) -> Ink {
        match a.indices[i] {
            n if n < OTHER && c.diff && k == 1 => a
                .change(c.day, i)
                .map_or(self.missing, |v| self.change[(v + 100) as usize]),
            n if n < OTHER => a
                .val(k, c.day, i)
                .map_or(self.missing, |v| self.cover[usize::from(v)]),
            LAND if shore(a, i) => self.rim,
            LAND => {
                let (x, y) = (i % a.w, i / a.w);
                self.land[(x / 5 * 53 + y / 7 * 79 + (x / 17) * (y / 19) * 31) % 17]
            }
            _ => self.other,
        }
    }
}
fn shore(a: &Archive, p: usize) -> bool {
    let (x, y) = (p % a.w, p / a.w);
    (x > 0 && a.indices[p - 1] < OTHER)
        || (x + 1 < a.w && a.indices[p + 1] < OTHER)
        || (y > 0 && a.indices[p - a.w] < OTHER)
        || (y + 1 < a.h && a.indices[p + a.w] < OTHER)
}
fn plate(f: &mut PixelFb, p: &Plate, c: Ctrl, k: usize, colors: &MapColors) {
    let (top, base, shadow) = (p.outline(0.), p.outline(-0.16), p.outline(-0.235));
    quad(f, shadow, inks().night, 0.91);
    for j in [0, 1, 3, 2] {
        let n = (j + 1) % 4;
        quad(f, [top[j], top[n], base[n], base[j]], inks().grid, 0.93);
        line(f, base[j], base[n], inks().edge, 0.56);
    }
    let [bx, by] = [0, 1].map(|i| {
        let q = top.map(|p| if i == 0 { p.0 } else { p.1 });
        (
            q.into_iter().fold(f32::INFINITY, f32::min),
            q.into_iter().fold(f32::NEG_INFINITY, f32::max),
        )
    });
    let a = c.data();
    let fw = f.w as f32;
    let fh = f.h as f32;
    for y in (by.0 * fh) as usize..((by.1 * fh).ceil() as usize).min(f.h) {
        for x in (bx.0 * fw) as usize..((bx.1 * fw).ceil() as usize).min(f.w) {
            let uv = p.inv(((x as f32 + 0.5) / fw, (y as f32 + 0.5) / fh));
            if let Some(i) = a.cell(uv) {
                let ink = colors.surface(a, c, k, i);
                let [r, g, b] = scale_rgb(ink, 0.86 + 0.14 * (1. - uv.1));
                f.set_px(x, y, r, g, b, 255);
            }
        }
    }
    for j in 0..4 {
        line(f, top[j], top[(j + 1) % 4], inks().edge, 0.77);
    }
    for j in 1..12 {
        let t = j as f32 / 12.;
        line(
            f,
            p.point((t, 0.0), 0.),
            p.point((t, 0.025), 0.),
            inks().cool,
            0.44,
        );
    }
}
fn px(d: usize) -> f32 {
    X0 + (X1 - X0) * d as f32 / (DAYS - 1) as f32
}
fn py(p: f32) -> f32 {
    Y1 - (Y1 - Y0) * p / 100.
}
fn graph(f: &mut PixelFb, a: &Archive) {
    rect(f, (X0, Y0), (X1, Y1), inks().panel, 0.96);
    for j in 0..=4 {
        let y = py(25. * j as f32);
        line(f, (X0, y), (X1, y), inks().edge, 0.28);
    }
    for d in [0, 6, 13, 18, 20, 27] {
        line(f, (px(d), Y0), (px(d), Y1), inks().edge, 0.30);
    }
    for (k, ink) in [inks().cool, inks().warm].into_iter().enumerate() {
        line(f, (X0, py(a.mean[k])), (X1, py(a.mean[k])), ink, 0.24);
        for d in 1..DAYS {
            let l = (px(d - 1), py(a.daily[d - 1].report[k]));
            let r = (px(d), py(a.daily[d].report[k]));
            quad(
                f,
                [l, r, (r.0, Y1), (l.0, Y1)],
                ink,
                if k == 0 { 0.09 } else { 0.24 },
            );
            line(f, l, r, ink, 0.93);
        }
    }
}
fn backdrop(f: &mut PixelFb, c: Ctrl, ps: &[Plate; 2]) {
    f.fill_bg(color_rgb(theme::pal().night_bg));
    let q = [
        (0.022, 0.034),
        (0.981, 0.034),
        (0.988, 0.956),
        (0.013, 0.956),
    ];
    quad(f, q, inks().panel, 0.97);
    for j in 0..4 {
        line(f, q[j], q[(j + 1) % 4], inks().edge, 0.48);
    }
    line(f, (0.50, 0.148), (0.50, 0.568), inks().edge, 0.31);
    let colors = MapColors::new();
    for (k, p) in ps.iter().enumerate() {
        rect(
            f,
            (X[k] - 0.213, 0.059),
            (X[k] + 0.213, 0.137),
            inks().wall,
            0.95,
        );
        plate(f, p, c, k, &colors);
    }
    for i in 0..51 {
        let concentration = ice((2 * i) as u8);
        let right = if c.diff {
            delta(4 * i - 100)
        } else {
            concentration
        };
        let dx = i as f32 * 0.0064;
        for (x, ink) in [(0.122 + dx, concentration), (0.598 + dx, right)] {
            rect(f, (x, 0.595), (x + 0.0064, 0.617), ink, 0.96);
        }
    }
    graph(f, c.data());
    // This flag describes the gridded chart only. Place its indicator
    // beneath the time axis, separate from both published curves.
    for (d, day) in c.data().daily.iter().enumerate() {
        if day.interpolated.contains(&true) {
            let x = px(d);
            let ink = inks().warm;
            line(f, (x - 0.008, Y1 + 0.015), (x, Y1 + 0.036), ink, 1.);
            line(f, (x + 0.008, Y1 + 0.015), (x, Y1 + 0.036), ink, 1.);
        }
    }
}
fn native(f: &mut PixelFb, c: Ctrl, cam: OrbitCamera) {
    let ps = [0, 1].map(|k| Plate::new(k, cam, c.data(), (f.w, f.h)));
    cache::get_or_render(
        f,
        BackdropKey {
            tag: TAG,
            w: f.w as u16,
            h: f.h as u16,
            pal_hash: display::palette_hash(),
            params: holo::sig_hash(&[
                u64::from(c.lake),
                c.day as u64,
                u64::from(c.diff),
                u64::from(ps[0].cam.sin_y.to_bits()),
                u64::from(ps[0].cam.sin_p.to_bits()),
            ]),
        },
        cam.moving(),
        |f| backdrop(f, c, &ps),
    );
    for p in ps {
        let uv = c.data().pixel_uv(c.pixel);
        let foot = p.point(uv, 0.);
        let pin = p.point(uv, 0.12);
        let (x, y) = xy(f, foot);
        f.ring_aa(x, y, 4.8, inks().text, 0.95, 3.3, 0.95, true);
        line(f, foot, pin, inks().text, 0.73);
        let (x, y) = xy(f, pin);
        f.pixel_blip(x, y, inks().cool, inks().text, 2);
    }
    let x = px(c.day);
    line(f, (x, Y0), (x, Y1), inks().text, 0.64);
    for (i, k) in [inks().cool, inks().warm].into_iter().enumerate() {
        let (x, y) = xy(f, (x, py(c.data().daily[c.day].report[i])));
        f.ring_aa(x, y, 4.1, k, 0.90, 2.5, 0.94, true);
        f.pixel_blip(x, y, k, inks().text, 1);
    }
}
fn current(st: &SceneState) -> Ctrl {
    Ctrl::read(st).resolved(st.tick)
}
fn labels(b: &mut Buffer, r: Rect, c: Ctrl) {
    let a = c.data();
    let d = a.daily[c.day];
    for (i, (year, ink)) in [(2014, inks().cool), (2024, inks().warm)]
        .into_iter()
        .enumerate()
    {
        at(
            b,
            r,
            (X[i] - 0.196, 0.093),
            &format!(
                "{year} / {}{}",
                if i == 1 && c.diff {
                    "CHART DIFF (PP)"
                } else if d.interpolated[i] {
                    "INTERPOLATED CHART"
                } else {
                    "NIC CHART"
                },
                if a.turned() { " / N >" } else { "" }
            ),
            rgb(ink),
        );
    }
    at(b, r, (0.083, 0.595), "0%", fg(MUTED));
    at(b, r, (0.456, 0.595), "100%", fg(MUTED));
    at(
        b,
        r,
        (0.560, 0.595),
        if c.diff { "-100" } else { "0%" },
        fg(MUTED),
    );
    at(
        b,
        r,
        (0.940, 0.595),
        if c.diff { "+100" } else { "100%" },
        fg(MUTED),
    );
    at(
        b,
        r,
        (0.101, 0.649),
        "LAKEWIDE %   /   LINES = MEANS   /   V = INTERPOLATED MAP",
        fg(MUTED),
    );
    at(b, r, (0.054, 0.703), "100", fg(MUTED));
    at(b, r, (0.067, 0.870), "0", fg(MUTED));
    for d in [0, 6, 13, 18, 27] {
        at(
            b,
            r,
            (px(d) - 0.008, 0.916),
            &format!("{:02}", d + 1),
            if d == c.day { bold(MINT) } else { fg(MUTED) },
        );
    }
}
fn pct(n: Option<u8>) -> String {
    n.map_or_else(|| "NO DATA".into(), |n| format!("{n}%"))
}
fn receipt(c: Ctrl) -> String {
    let a = c.data();
    if let Some((lat, lon)) = a.pos(c.pixel) {
        let (u, v) = (a.val(0, c.day, c.pixel), a.val(1, c.day, c.pixel));
        let change = a
            .change(c.day, c.pixel)
            .map_or_else(String::new, |v| format!(" / {v:+} PP"));
        format!("CELL {lat:.2}N {lon:.2}W / {} > {}{change}", pct(u), pct(v))
    } else {
        format!(
            "CELL {} / NO CONCENTRATION",
            if a.indices[c.pixel] == LAND {
                "ON LAND"
            } else {
                "OTHER LAKE"
            }
        )
    }
}
fn compact(b: &mut Buffer, r: Rect, c: Ctrl) {
    let a = c.data();
    let day = a.daily[c.day];
    let title = c.title();
    let short = title.strip_prefix("LAKE ").unwrap_or(&title);
    let (source, digits) = c.series();
    let [old, new] = day.report;
    let (heading, readings, delta) = if r.width < 26 {
        (
            format!("{short} FEB {:02}", c.day + 1),
            format!("14 {old:.1} 24 {new:.1}%"),
            format!("Lake {:+.1} pp", new - old),
        )
    } else {
        (
            format!("{short} ICE / FEB {:02}", c.day + 1),
            format!("2014 {old:.digits$}%  2024 {new:.digits$}%"),
            format!("Lakewide {:+.digits$} pp", new - old),
        )
    };
    let area = display::readout(
        b,
        r,
        &[
            &heading,
            &readings,
            &delta,
            if day.interpolated[0] {
                "2014 MAP INTERPOLATED"
            } else {
                ""
            },
            &receipt(c),
            &format!("Feb 1-28 means {:.2}% / {:.2}%", a.mean[0], a.mean[1]),
            &format!("{source} / Published lakewide series"),
        ],
    );
    if c.diff {
        display::plot(
            b,
            area,
            "Cell change / 2024 - 2014 (pp)",
            DAYS,
            c.day,
            |d| a.change(d, c.pixel).map(f32::from),
        );
    } else {
        display::plot(b, area, "2024 lakewide % / February", DAYS, c.day, |d| {
            Some(a.daily[d].report[1])
        });
    }
}

pub(super) fn render(b: &mut Buffer, r: Rect, st: &SceneState) {
    let c = current(st);
    let Some(plot) = Ctrl::canvas(r, st) else {
        return compact(b, r, c);
    };
    let area = plot.area;
    let cam = st.camera;
    let pose = Plate::new(0, cam, c.data(), display::pixels(area)).cam;
    display::present(
        b,
        area,
        TAG,
        (c, pose.sin_y.to_bits(), pose.sin_p.to_bits()),
        |f| native(f, c, cam),
    );
    if let Some(r) = plot.summary {
        let day = c.data().daily[c.day];
        let l = if day.interpolated[0] {
            "2014 / INTERP"
        } else if c.data().turned() {
            "2014 / N >"
        } else {
            "2014"
        };
        let r_label = if c.diff {
            "CHANGE / pp"
        } else if c.data().turned() {
            "2024 / N >"
        } else {
            "2024"
        };
        display::tag(b, area, [0.06, 0.096, 0.446], l, TEAL);
        display::tag(b, area, [0.56, 0.096, 0.946], r_label, AMBER);
        return compact(b, r, c);
    }
    let a = c.data();
    let d = a.daily[c.day];
    let (source, digits) = c.series();
    display::header(
        b,
        r,
        &format!(
            "{} ICE   /   FEB {:02}   /   {}   /   {}",
            c.title(),
            c.day + 1,
            if c.diff {
                "2024 MINUS 2014"
            } else {
                "CONCENTRATION"
            },
            display::mode(c.tour)
        ),
        &format!(
            "LAKEWIDE   /   2014 {:.digits$}%   /   2024 {:.digits$}%   /   {:+.digits$} PP",
            d.report[0],
            d.report[1],
            d.report[1] - d.report[0]
        ),
        &receipt(c),
    );
    labels(b, area, c);
    display::footer(
        b,
        r,
        &format!(
            "{source}   /   FEB 1-28 LAKEWIDE MEANS   /   2014 {:.2}%   /   2024 {:.2}%",
            a.mean[0], a.mean[1]
        ),
    );
}
fn pick_norm((x, y): Point, cam: OrbitCamera, a: &Archive, pixels: (usize, usize)) -> Option<Pick> {
    if (X0 - 0.014..=X1 + 0.014).contains(&x) && (Y0 - 0.020..=Y1 + 0.06).contains(&y) {
        let i = ((x - X0) / (X1 - X0) * (DAYS - 1) as f32)
            .round()
            .clamp(0., (DAYS - 1) as f32) as usize;
        return Some(Pick::Date(i));
    }
    a.cell(Plate::new(usize::from(x >= 0.5), cam, a, pixels).inv((x, y)))
        .map(Pick::Cell)
}
pub(super) fn pick(hit: display::Hit, st: &SceneState) -> Option<Pick> {
    pick_norm(
        hit.point,
        st.camera,
        current(st).data(),
        display::pixels(hit.area),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tracking::Tracking;
    use std::collections::BTreeMap;

    #[test]
    fn aligned_maps_and_separate_lakewide_series_are_retained() {
        let a = archive(0);
        assert_eq!(a.daily[17].report, [91.8, 2.6]);
        assert_eq!(a.daily[18].report, [90.9, 12.]);
        assert_eq!(a.daily[19].report, [82.8, 4.2]);
        assert!((a.mean[0] - 89.82).abs() < 0.01 && (a.mean[1] - 3.08).abs() < 0.01);
        assert_eq!(a.val(1, a.peak - 1, a.sites[2]), Some(0));
        assert_eq!(a.val(1, a.peak, a.sites[2]), Some(90));
        assert_eq!(
            receipt(Ctrl::default()),
            "CELL 47.50N 88.21W / 95% > 90% / -5 PP"
        );
    }

    #[test]
    fn each_lake_retains_its_native_extent_and_own_february_maximum() {
        let expected = [
            (498, 256, 54277, 19, [90.9, 12.], [95, 90]),
            (223, 402, 33502, 19, [60.2, 10.9], [100, 90]),
            (332, 304, 35387, 19, [94.4, 20.], [95, 70]),
            (304, 144, 13930, 1, [90.8, 10.1], [90, 20]),
            (246, 109, 10779, 19, [19.4, 2.3], [100, 90]),
            (43, 37, 573, 1, [99.17, 48.05], [100, 20]),
        ];
        assert_eq!(PLACES.len(), expected.len());
        for (index, (w, h, count, day, report, cell)) in expected.into_iter().enumerate() {
            let a = archive(index);
            let p = a.sites[2];
            assert_eq!((a.w, a.h, a.water), (w, h, count));
            assert_eq!(a.peak + 1, day);
            assert_eq!(a.daily[a.peak].report, report);
            assert_eq!(a.daily[26].interpolated, [true, false]);
            assert_eq!(
                a.daily
                    .iter()
                    .filter(|d| d.interpolated.contains(&true))
                    .count(),
                1
            );
            assert_eq!([0, 1].map(|k| a.val(k, a.peak, p).unwrap()), cell);
            assert_eq!(
                a.pos(p).map(|(lat, lon)| (lat, -lon)),
                PLACES[index].coordinates
            );
            assert!(a.frames.iter().all(|&n| n <= 100));
        }
    }

    #[test]
    fn keyboard_sites_cycle_through_matching_cells_and_only_compare_pairs() {
        let mut c = Ctrl::default();
        for index in 0..PLACES.len() {
            c.locate(index);
            let a = c.data();
            assert!(a.sites.windows(2).all(|p| p[0] % a.w < p[1] % a.w));
            for i in 0..a.sites.len() {
                assert_eq!(c.pixel, a.sites[(2 + i) % a.sites.len()]);
                for d in 0..DAYS {
                    assert!(a.change(d, c.pixel).is_some());
                }
                c.action(WidgetOp::Tab(1), 0);
            }
            assert_eq!(c.pixel, a.sites[2]);
            assert_eq!(a.change(a.peak, 0), None);
        }
        let erie = archive(3);
        let st_clair = erie.indices.iter().position(|&i| i == OTHER).unwrap();
        assert_eq!(erie.change(0, st_clair), None);
        assert_eq!(erie.pos(st_clair), None);
    }

    #[test]
    fn map_and_timeline_pick_invert_after_actual_orbit() {
        let mut cam = OrbitCamera::default();
        for (dx, dy) in [(0, 0), (9, 5), (-37, -19)] {
            cam.drag(dx, dy);
            for index in 0..PLACES.len() {
                let a = archive(index);
                for size in [(960, 480), (246, 120), (640, 920)] {
                    for k in 0..2 {
                        let plate = Plate::new(k, cam, a, size);
                        for p in a.sites {
                            let point = plate.point(a.pixel_uv(p), 0.);
                            assert_eq!(pick_norm(point, cam, a, size), Some(Pick::Cell(p)));
                        }
                    }
                    for d in 0..DAYS {
                        assert_eq!(
                            pick_norm((px(d), (Y1 + Y0) * 0.5), cam, a, size),
                            Some(Pick::Date(d))
                        );
                    }
                }
            }
        }
    }

    #[test]
    fn repeated_reads_preserve_selection_and_tours_until_the_lake_changes() {
        let mut c = Ctrl::default();
        for index in 0..PLACES.len() {
            c.locate(index);
            let opening = Ctrl::opening(index);
            assert_eq!(c, opening);
            c.action(WidgetOp::Item(1), 0);
            c.locate(index);
            assert_eq!(c.day, opening.day + 1);
            c.action(WidgetOp::Tour, 5);
            assert_eq!(c.resolved(95).day, opening.day + 4);
            c.action(WidgetOp::Verb, 95);
            assert_eq!(c.resolved(300), opening);
            c.action(WidgetOp::View, 100);
            c.action(WidgetOp::Tab(-1), 100);
            let changed = c;
            c.locate(index);
            assert_eq!(c, changed);
        }
        c.locate(usize::MAX);
        assert_eq!(c, Ctrl::default());
    }

    #[test]
    fn tracking_selects_the_right_lake_in_text_and_tiles() {
        let snapshots = BTreeMap::new();
        let mut tracking = Tracking::default();
        for (index, place) in PLACES.iter().enumerate() {
            tracking.place = index;
            let mut state = SceneState::demo_for_test(&snapshots, &tracking);
            assert_eq!(current(&state), Ctrl::opening(index));
            for (w, h, tiled, ascii) in [
                (76, 19, false, true),
                (16, 7, true, true),
                (41, 13, true, false),
                (120, 40, false, false),
            ] {
                let area = Rect::new(5, 4, w, h);
                let mut buf = Buffer::empty(area);
                state.tiled = tiled;
                state.ascii = ascii;
                holo::begin_frame(Default::default(), ascii, false, false);
                render(&mut buf, area, &state);
                let text: String = buf.content.iter().map(|cell| cell.symbol()).collect();
                assert!(
                    text.contains(&place.name.trim_start_matches("Lake ").to_ascii_uppercase())
                );
                assert!(text.contains(&format!("FEB {:02}", archive(index).peak + 1)));
            }
        }
        holo::begin_frame(Default::default(), false, false, false);
    }
}
