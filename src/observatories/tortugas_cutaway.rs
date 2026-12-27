//! NOAA NGS classified topobathymetric returns from six coastal sites.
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
use std::sync::OnceLock;

use super::display::{self, inks, label as at, line, px, quad, rect, rgb};
pub(super) const BANDS: (u16, u16) = (3, 1);
pub(super) const KEYS: crate::keymap::WidgetKeys =
    super::keys("East", "North", "Water", "Sites", Some("Axis"));
pub(super) const SOURCES: &[&str] = &[
    "NOAA NGS / CLASSIFIED COASTAL TOPOBATHY / 2014-2017",
    "https://noaa-nos-coastal-lidar-pds.s3.amazonaws.com/laz/index.html",
    "The NAVD88 elevation section separates ground, bottom, and water returns. Not for navigation.",
];

impl Ctrl {
    pub(super) fn is_3d(self) -> bool {
        true
    }
}

const URL: &str = "https://www.fisheries.noaa.gov/inport/item/48173";
const TAG: u16 = Ctrl::TAG;
const G: usize = 60;
const N: usize = G * G;
const SIDE: f32 = 600.;

pub(crate) const PLACES: &[Place] = &[
    Place::new(
        "garden-key",
        "Garden Key",
        "Dry Tortugas, Florida, USA",
        "Topobathy lidar / March 2015",
        URL,
    )
    .coords(24.62935, -82.87360)
    .aliases("Fort Jefferson FL"),
    Place::new(
        "loggerhead-key",
        "Loggerhead Key",
        "Dry Tortugas, Florida, USA",
        "Topobathy lidar / March 2015",
        URL,
    )
    .coords(24.63282, -82.92057)
    .aliases("FL"),
    Place::new(
        "dog-island",
        "Dog Island",
        "Florida, USA",
        "Topobathy lidar / April 2017",
        "https://www.fisheries.noaa.gov/inport/item/56791",
    )
    .coords(29.80980, -84.58810)
    .aliases("FL Carrabelle Gulf"),
    Place::new(
        "jeromes-creek",
        "St. Jeromes Creek",
        "Maryland, USA",
        "Topobathy lidar / April 2017",
        "https://www.fisheries.noaa.gov/inport/item/56763",
    )
    .coords(38.12613, -76.33373)
    .aliases("MD Chesapeake Bay"),
    Place::new(
        "napatree-point",
        "Napatree Point",
        "Rhode Island, USA",
        "Topobathy lidar / July 2014",
        "https://www.fisheries.noaa.gov/inport/item/48214",
    )
    .coords(41.30513, -71.88651)
    .aliases("RI Watch Hill"),
    Place::new(
        "great-point",
        "Great Point",
        "Nantucket, Massachusetts, USA",
        "Topobathy lidar / October 2016",
        "https://www.fisheries.noaa.gov/inport/item/51272",
    )
    .coords(41.39019, -70.04480)
    .aliases("MA"),
];

struct Crop {
    origin: (usize, usize),
    zone: u8,
    year: u16,
    top: i16,
    picks: [Cell; 3],
    clouds: [&'static [u8]; 3],
    stats: &'static [u8],
}

macro_rules! crop {
    ($path:literal, $x:literal, $y:literal, $zone:literal, $year:literal, $top:literal, $row:literal, [$a:literal, $b:literal, $c:literal]) => {
        Crop {
            origin: ($x, $y),
            zone: $zone,
            year: $year,
            top: $top,
            picks: [Cell($a, $row), Cell($b, $row), Cell($c, $row)],
            clouds: [
                include_bytes!(concat!(
                    env!("WORLDDATA_FIXTURES_DIR"),
                    "/tortugas_cutaway/",
                    $path,
                    "cloud-2.z"
                )),
                include_bytes!(concat!(
                    env!("WORLDDATA_FIXTURES_DIR"),
                    "/tortugas_cutaway/",
                    $path,
                    "cloud-26.z"
                )),
                include_bytes!(concat!(
                    env!("WORLDDATA_FIXTURES_DIR"),
                    "/tortugas_cutaway/",
                    $path,
                    "cloud-27.z"
                )),
            ],
            stats: include_bytes!(concat!(
                env!("WORLDDATA_FIXTURES_DIR"),
                "/tortugas_cutaway/",
                $path,
                "surface-stats.z"
            )),
        }
    };
}

const CROPS: [Crop; PLACES.len()] = [
    crop!("", 310050, 2724900, 17, 2015, 4, 34, [24, 32, 48]),
    crop!("loggerhead/", 305300, 2725350, 17, 2015, 4, 36, [4, 30, 56]),
    crop!("dog/", 732800, 3299850, 16, 2017, 4, 45, [44, 16, 28]),
    crop!("jeromes/", 382800, 4220350, 18, 2017, 4, 40, [52, 32, 4]),
    crop!("napatree/", 258050, 4576350, 19, 2014, 12, 43, [24, 44, 32]),
    crop!("nantucket/", 412350, 4582300, 19, 2016, 8, 17, [48, 16, 28]),
];
type P = (f32, f32);
type Ink = [u8; 3];
fn series_inks() -> [Ink; 3] {
    let k = inks();
    [k.warm, k.cool, k.primary]
}
const XL: f32 = 0.554;
const XR: f32 = 0.954;
const YT: f32 = 0.232;
const YB: f32 = 0.795;
const MIN: f32 = -8.;

#[derive(Clone, Copy, Debug, Eq, PartialEq, Hash)]
pub(super) struct Cell(usize, usize);
impl Cell {
    fn position(self) -> P {
        (self.0 as f32 * 10. + 5., self.1 as f32 * 10. + 5.)
    }
    fn index(self) -> usize {
        self.1 * G + self.0
    }
}
#[derive(Clone, Copy)]
struct Reading {
    n: u16,
    lo: f32,
    center: f32,
    hi: f32,
}
struct Asset {
    stats: Vec<Reading>,
    clouds: [Vec<(f32, f32, f32)>; 3],
}

fn i16_at(b: &[u8], j: usize) -> i16 {
    i16::from_le_bytes([b[j], b[j + 1]])
}
// New crops use six byte planes of component deltas, with a running i16
// sum for each component. Garden Key retains its original direct triples.
fn decode_cloud(blob: &[u8], delta: bool) -> Vec<(f32, f32, f32)> {
    let b = crate::asset_codec::inflate_zlib(blob);
    assert_eq!(b.len() % 6, 0);
    let n = b.len() / 6;
    let mut prev = [0i16; 3];
    (0..n)
        .map(|i| {
            for (j, v) in prev.iter_mut().enumerate() {
                *v = if delta {
                    let at = 2 * j * n + i;
                    v.wrapping_add(i16::from_le_bytes([b[at], b[at + n]]))
                } else {
                    i16_at(&b, 6 * i + 2 * j)
                };
            }
            (
                f32::from(prev[0]) * 0.1,
                f32::from(prev[1]) * 0.1,
                f32::from(prev[2]) * 0.01,
            )
        })
        .collect()
}

fn asset(place: u8) -> &'static Asset {
    static ASSETS: [OnceLock<Asset>; PLACES.len()] = [const { OnceLock::new() }; PLACES.len()];
    let crop = &CROPS[usize::from(place)];
    ASSETS[usize::from(place)].get_or_init(|| {
        let b = crate::asset_codec::inflate_zlib(crop.stats);
        assert_eq!(b.len(), 3 * N * 8);
        let stats = b
            .as_chunks::<8>()
            .0
            .iter()
            .map(|v| Reading {
                n: u16::from_le_bytes([v[0], v[1]]),
                lo: f32::from(i16_at(v, 2)) * 0.01,
                center: f32::from(i16_at(v, 4)) * 0.01,
                hi: f32::from(i16_at(v, 6)) * 0.01,
            })
            .collect();
        let clouds = crop.clouds.map(|s| decode_cloud(s, place != 0));
        Asset { stats, clouds }
    })
}
fn supported(place: u8, c: Cell, k: usize) -> Option<Reading> {
    reading(place, c, k).filter(|r| r.n >= 5)
}
fn height(c: Ctrl, cell: Cell) -> f32 {
    (0..if c.water { 3 } else { 2 })
        .filter_map(|k| supported(c.place, cell, k))
        .map(|r| r.center)
        .fold(-8.8, f32::max)
}
fn reading(place: u8, c: Cell, k: usize) -> Option<Reading> {
    let d = asset(place).stats[k * N + c.index()];
    (d.n > 0).then_some(d)
}
#[derive(Clone, Copy, Debug, Eq, PartialEq, Hash)]
pub(crate) struct Ctrl {
    place: u8,
    cell: Cell,
    water: bool,
    north: bool,
    tour: Option<u64>,
}
impl Default for Ctrl {
    fn default() -> Self {
        Self {
            place: 0,
            cell: CROPS[0].picks[0],
            water: true,
            north: false,
            tour: None,
        }
    }
}
impl Ctrl {
    pub(super) fn locate(&mut self, index: usize) {
        let place = if index < CROPS.len() { index as u8 } else { 0 };
        if self.place != place {
            self.place = place;
            self.cell = self.crop().picks[0];
            self.tour = None;
        }
    }
    fn crop(self) -> &'static Crop {
        &CROPS[usize::from(self.place)]
    }
    fn name(self) -> String {
        PLACES[usize::from(self.place)].name.to_ascii_uppercase()
    }
    fn ty(self, z: f32) -> f32 {
        let max = f32::from(self.crop().top);
        YT + (YB - YT) * (1. - (z.clamp(MIN, max) - MIN) / (max - MIN))
    }
    fn offset(self) -> usize {
        if self.north { self.cell.1 } else { self.cell.0 }
    }
    fn along(self, i: usize) -> Cell {
        if self.north {
            Cell(self.cell.0, i)
        } else {
            Cell(i, self.cell.1)
        }
    }
    fn axis(self) -> &'static str {
        if self.north { "S-N" } else { "W-E" }
    }
    fn water_label(self) -> String {
        if self.water {
            brief(self, 2)
        } else {
            "OFF".into()
        }
    }
    fn current(mut self, tick: u64) -> Self {
        if let Some(t) = self.tour {
            self.cell =
                self.along((self.offset() + (tick.saturating_sub(t) / 10 % G as u64) as usize) % G);
        }
        self
    }
    pub(super) fn set(&mut self, cell: Cell, tick: u64) {
        *self = self.current(tick);
        self.cell = Cell(cell.0.min(G - 1), cell.1.min(G - 1));
        self.tour = None;
    }
    pub(super) fn action(&mut self, op: WidgetOp, tick: u64) {
        let c = self.current(tick);
        let Cell(x, y) = c.cell;
        match op {
            WidgetOp::Tab(d) => self.set(Cell(x.saturating_add_signed(d.into()), y), tick),
            WidgetOp::Item(d) => self.set(Cell(x, y.saturating_add_signed(d.into())), tick),
            WidgetOp::Zoom(_) => {
                *self = c;
                self.north = !self.north;
                self.tour = c.tour.map(|_| tick);
            }
            WidgetOp::View => self.water = !self.water,
            WidgetOp::Verb => {
                let picks = c.crop().picks;
                let next = picks
                    .iter()
                    .position(|&p| p == c.cell)
                    .map_or(0, |j| (j + 1) % picks.len());
                self.set(picks[next], tick);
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
struct Stage(OrthoCam25);
impl Stage {
    fn new(c: OrbitCamera) -> Self {
        let yaw = -0.16 + (c.yaw_off * 0.40).clamp(-0.32, 0.44);
        let pitch = (0.86 + c.pitch_off * 0.31).clamp(0.65, 1.08);
        Self(display::camera(yaw, pitch, 0.258, 0.480, 1., 9.5))
    }
    fn project(self, (x, y): P, z: f32) -> (P, f32) {
        let c = self.0;
        let ((a, b), d, _) = c.project((2. * x / SIDE - 1., 0.066 * z, 1. - 2. * y / SIDE));
        ((c.cx + 0.182 * (a - c.cx), c.cy + 0.272 * (b - c.cy)), d)
    }
    fn at(self, p: P, z: f32) -> P {
        self.project(p, z).0
    }
}
fn tx(x: usize) -> f32 {
    XL + (XR - XL) * (x as f32 + 0.5) / G as f32
}
fn world_square(c: Cell) -> [P; 4] {
    let (x, y) = (c.0 as f32 * 10., c.1 as f32 * 10.);
    [(x, y), (x + 10., y), (x + 10., y + 10.), (x, y + 10.)]
}
fn relief(f: &mut PixelFb, p: Stage, c: Ctrl) {
    let corners = [(0., 0.), (SIDE, 0.), (SIDE, SIDE), (0., SIDE)];
    let base = corners.map(|q| p.at(q, -9.2));
    let lower = corners.map(|q| p.at(q, -10.7));
    quad(f, lower, inks().panel, 0.88);
    quad(f, base, inks().wall, 0.84);
    for i in 0..4 {
        let j = (i + 1) % 4;
        quad(f, [base[i], base[j], lower[j], lower[i]], inks().grid, 0.83);
        line(f, base[i], base[j], inks().dim, 0.54);
    }
    for q in 1..12 {
        let i = SIDE * q as f32 / 12.;
        line(
            f,
            p.at((i, 0.), -9.1),
            p.at((i, SIDE), -9.1),
            inks().dim,
            0.16,
        );
        line(
            f,
            p.at((0., i), -9.1),
            p.at((SIDE, i), -9.1),
            inks().dim,
            0.16,
        );
    }
    let mut faces = Vec::new();
    for y in 0..G {
        for x in 0..G {
            let cell = Cell(x, y);
            let support = supported(c.place, cell, 0)
                .map(|v| (0, v))
                .or_else(|| supported(c.place, cell, 1).map(|v| (1, v)));
            if let Some((k, r)) = support {
                let q = world_square(cell).map(|q| p.at(q, r.center - 0.17));
                let d = p.project(cell.position(), r.center).1;
                faces.push((d, q, bed_tone(r.center, k)));
            }
        }
    }
    faces.sort_by(|a, b| a.0.total_cmp(&b.0));
    for (_, q, ink) in faces {
        let q = q.map(|v| px(f, v));
        let lo = q.iter().map(|q| q.1).fold(f32::INFINITY, f32::min);
        let hi = q.iter().map(|q| q.1).fold(f32::NEG_INFINITY, f32::max);
        f.fill_poly_even_odd(
            &[&q],
            lo.floor().max(0.) as usize,
            hi.ceil() as usize,
            |f, y, x0, x1| f.blend_span_u8(y, x0, x1, ink, 220),
        );
    }
}
fn bed_tone(z: f32, k: usize) -> Ink {
    if k == 0 {
        lerp_rgb(
            crate::holo::stage25d::scale_rgb(inks().warm, 0.43),
            series_inks()[0],
            (z / 12.).clamp(0., 1.) * 0.68,
        )
    } else {
        lerp_rgb(inks().ocean, inks().shelf, ((z + 8.) / 8.).clamp(0., 1.))
    }
}
fn cloud_color(k: usize, z: f32) -> Ink {
    match k {
        0 => lerp_rgb(
            series_inks()[0],
            inks().text,
            (z / 13.).clamp(0., 1.) * 0.45,
        ),
        1 => lerp_rgb(
            inks().ocean,
            series_inks()[1],
            ((z + 8.) / 7.).clamp(0., 1.),
        ),
        _ => series_inks()[2],
    }
}
fn point_cloud(f: &mut PixelFb, p: Stage, c: Ctrl) {
    let mut dots = Vec::new();
    for (k, cloud) in asset(c.place)
        .clouds
        .iter()
        .take(if c.water { 3 } else { 2 })
        .enumerate()
    {
        for &(x, y, z) in cloud {
            let (q, d) = p.project((x, y), z);
            let ink = cloud_color(k, z);
            dots.push((d, q, scale_rgb(ink, 0.89 + 0.11 * d.clamp(0., 1.)), k));
        }
    }
    dots.sort_by(|a, b| a.0.total_cmp(&b.0));
    for (_, q, ink, k) in dots {
        let (x, y) = px(f, q);
        if x >= 0. && y >= 0. {
            let (u, v) = (x as usize, y as usize);
            f.fill_rect_over(
                u.saturating_sub(1),
                v.saturating_sub(1),
                3,
                3,
                ink,
                if k == 2 { 0.28 } else { 0.21 },
            );
            f.fill_rect_over(u, v, 1, 1, ink, if k == 2 { 0.95 } else { 0.89 });
        }
    }
    let a = p.at((63., 538.), 1.8);
    let b = p.at((63., 584.), 1.8);
    line(f, a, b, inks().text, 0.84);
    for x in [53., 73.] {
        line(f, b, p.at((x, 567.), 1.8), inks().text, 0.84);
    }
}
fn backdrop(f: &mut PixelFb, p: Stage, c: Ctrl) {
    f.fill_bg(color_rgb(theme::pal().night_bg));
    let edge = color_rgb(theme::pal().edge);
    line(f, (0.029, 0.086), (0.975, 0.086), edge, 0.83);
    line(f, (0.506, 0.124), (0.506, 0.946), edge, 0.71);
    line(f, (0.029, 0.946), (0.975, 0.946), edge, 0.62);
    relief(f, p, c);
    point_cloud(f, p, c);
    rect(f, (XL, YT), (XR, c.ty(0.)), inks().wall, 0.56);
    rect(f, (XL, c.ty(0.)), (XR, YB), inks().wall, 0.69);
    for z in (-8..=c.crop().top).step_by(2) {
        let z = f32::from(z);
        line(
            f,
            (XL, c.ty(z)),
            (XR, c.ty(z)),
            inks().dim,
            if z == 0. { 0.71 } else { 0.34 },
        );
    }
    for i in 0..=6 {
        let x = XL + (XR - XL) * i as f32 / 6.;
        line(f, (x, YT), (x, YB), inks().dim, 0.28);
    }
}
fn section(f: &mut PixelFb, c: Ctrl) {
    for (k, ink) in series_inks()
        .into_iter()
        .take(if c.water { 3 } else { 2 })
        .enumerate()
    {
        section_line(f, c, k, ink);
    }
    let x = tx(c.offset());
    line(f, (x, YT), (x, YB), inks().text, 0.65);
}
fn section_line(f: &mut PixelFb, c: Ctrl, k: usize, ink: Ink) {
    let mut prev = None;
    for x in 0..G {
        let now = supported(c.place, c.along(x), k);
        if let (Some(a), Some(b)) = (prev, now) {
            let a: Reading = a;
            quad(
                f,
                [
                    (tx(x - 1), c.ty(a.lo)),
                    (tx(x), c.ty(b.lo)),
                    (tx(x), c.ty(b.hi)),
                    (tx(x - 1), c.ty(a.hi)),
                ],
                ink,
                0.22,
            );
            line(
                f,
                (tx(x - 1), c.ty(a.center)),
                (tx(x), c.ty(b.center)),
                ink,
                0.89,
            );
        }
        if let Some(r) = now {
            let (u, v) = px(f, (tx(x), c.ty(r.center)));
            f.fill_rect_over(u as usize, v as usize, 2, 2, ink, 0.83);
        }
        prev = now;
    }
    if let Some(r) = supported(c.place, c.cell, k) {
        let (u, v) = px(f, (tx(c.offset()), c.ty(r.center)));
        f.pixel_blip(u, v, ink, inks().text, 2);
    }
}
fn map_cursor(f: &mut PixelFb, p: Stage, c: Ctrl) {
    let (x, y) = c.cell.position();
    let (start, end) = if c.north {
        ((x, 0.), (x, SIDE))
    } else {
        ((0., y), (SIDE, y))
    };
    line(f, p.at(start, -8.8), p.at(end, -8.8), inks().text, 0.80);
    let sel = height(c, c.cell);
    let a = p.at((x, y), -8.8);
    let b = p.at((x, y), sel);
    line(f, a, b, inks().text, 0.78);
    let (u, v) = px(f, b);
    f.ring_aa(u, v, 6.8, inks().text, 0.86, 3.0, 0.94, true);
    f.pixel_blip(u, v, inks().text, series_inks()[1], 1);
}
fn native(f: &mut PixelFb, c: Ctrl, p: Stage, moving: bool) {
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
                u64::from(c.water),
                u64::from(c.place),
            ]),
        },
        moving,
        |f| backdrop(f, p, c),
    );
    section(f, c);
    map_cursor(f, p, c);
}
fn labels(b: &mut Buffer, r: Rect, c: Ctrl) {
    at(
        b,
        r,
        (0.034, 0.026),
        &format!("{} / CLASSIFIED RETURNS", c.name()),
        bold(TEAL),
    );
    at(
        b,
        r,
        (XL, 0.026),
        &format!("{} SECTION / 10 M CELLS / NAVD88", c.axis()),
        bold(TEAL),
    );
    at(b, r, (XL, 0.104), "LINE MEDIAN / BAND P10-P90", fg(MUTED));
    for (j, s) in ["GROUND", "BOTTOM", "WATER"].into_iter().enumerate() {
        let x = XL + (XR - XL) * j as f32 / 3.;
        at(
            b,
            r,
            (x, 0.167),
            if j == 2 && !c.water { "WATER OFF" } else { s },
            rgb(series_inks()[j]),
        );
    }
    for z in (-8..=c.crop().top).step_by(4) {
        at(
            b,
            r,
            (0.518, c.ty(z as f32)),
            &z.to_string(),
            rgb(inks().dim),
        );
    }
    for (x, s) in [
        (XL, if c.north { "S 0" } else { "W 0" }),
        (0.734, "300 M"),
        (0.908, if c.north { "600 N" } else { "600 E" }),
    ] {
        at(b, r, (x, 0.849), s, fg(MUTED));
    }
    at(
        b,
        r,
        (0.034, 0.886),
        "5 M STRATIFIED DISPLAY / NORTH ARROW",
        fg(MUTED),
    );
    at(
        b,
        r,
        (XL, 0.971),
        "HISTORICAL / NOT FOR NAVIGATION",
        fg(MUTED),
    );
}
fn brief(c: Ctrl, k: usize) -> String {
    reading(c.place, c.cell, k).map_or("NO DATA".into(), |r| {
        if r.n >= 5 {
            format!("{:+.2} M (N={})", r.center, r.n)
        } else {
            format!("LOW SUPPORT (N={})", r.n)
        }
    })
}
fn current(st: &SceneState) -> Ctrl {
    Ctrl::read(st).current(st.tick)
}
fn coordinates(c: Ctrl) -> String {
    let origin = c.crop().origin;
    format!(
        "UTM {}N / E{} N{}",
        c.crop().zone,
        origin.0 + 10 * c.cell.0 + 5,
        origin.1 + 10 * c.cell.1 + 5
    )
}
fn compact(b: &mut Buffer, r: Rect, c: Ctrl) {
    let a = display::readout(
        b,
        r,
        &[
            &format!("{} / {} CUT", c.name(), c.axis()),
            &format!("Bottom {}", brief(c, 1)),
            &format!("Ground {}", brief(c, 0)),
            &format!("Water  {}", c.water_label()),
            &format!("{} / {}", coordinates(c), c.crop().year),
            "NAVD88 elevation / Not a nautical chart",
        ],
    );
    let k = usize::from(supported(c.place, c.cell, 0).is_none());
    display::plot(
        b,
        a,
        &format!(
            "{} {} (m) / 10 m cells",
            c.axis(),
            if k == 0 { "Ground" } else { "Bottom" }
        ),
        G,
        c.offset(),
        |i| supported(c.place, c.along(i), k).map(|r| r.center),
    );
}
pub(super) fn render(b: &mut Buffer, r: Rect, st: &SceneState) {
    let c = current(st);
    let Some(plot) = Ctrl::canvas(r, st) else {
        return compact(b, r, c);
    };
    let a = plot.area;
    let p = Stage::new(st.camera);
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
    display::header(
        b,
        r,
        &format!(
            "{}  /  NOAA NGS {}  /  {}  /  {}",
            c.name(),
            c.crop().year,
            coordinates(c),
            display::mode(c.tour)
        ),
        &format!("BOTTOM {}   /   GROUND {}", brief(c, 1), brief(c, 0)),
        &format!("WATER {}   /   NAVD88 ELEVATION", c.water_label()),
    );
    labels(b, a, c);
    display::footer(
        b,
        r,
        "EXAGGERATED RELIEF   /   ELEVATION IN METERS   /   AT LEAST 5 RETURNS PER MEDIAN",
    );
}

fn nearest(p: Stage, q: P, c: Ctrl) -> Option<Cell> {
    let mut best = (0.023_f32.powi(2), None);
    for y in 0..G {
        for x in 0..G {
            let cell = Cell(x, y);
            let h = height(c, cell);
            let (u, v) = p.at(cell.position(), h);
            let d = (u - q.0).powi(2) + 0.5 * (v - q.1).powi(2);
            if d < best.0 {
                best = (d, Some(cell));
            }
        }
    }
    best.1
}
fn pick_norm((x, y): P, st: Stage, c: Ctrl) -> Option<Cell> {
    if (XL..XR).contains(&x) && (YT..=0.861).contains(&y) {
        return Some(c.along((((x - XL) / (XR - XL) * G as f32) as usize).min(G - 1)));
    }
    if (0.03..0.497).contains(&x) && (0.10..0.86).contains(&y) {
        nearest(st, (x, y), c)
    } else {
        None
    }
}
pub(super) fn pick(hit: display::Hit, st: &SceneState) -> Option<Cell> {
    pick_norm(hit.point, Stage::new(st.camera), current(st))
}
#[cfg(test)]
mod tests {
    use super::*;
    const PICKS: [Cell; 3] = CROPS[0].picks;
    #[test]
    fn exact_counts_and_distinct_classes() {
        let n = [2342254, 9025018, 22845];
        for (k, want) in n.into_iter().enumerate() {
            let got = asset(0).stats[k * N..(k + 1) * N]
                .iter()
                .map(|r| u32::from(r.n))
                .sum::<u32>();
            assert_eq!(got, want);
            assert!(
                asset(0).clouds[k]
                    .iter()
                    .all(|&(x, y, z)| (0.0..600.).contains(&x)
                        && (0.0..600.).contains(&y)
                        && z.is_finite())
            );
        }
        assert!(reading(0, PICKS[0], 1).is_some());
    }
    #[test]
    fn both_section_axes_and_tours_keep_the_crossing_and_support_threshold() {
        let mut c = Ctrl::default();
        let p = Stage::new(OrbitCamera::default());
        c.action(WidgetOp::Tour, 0);
        c.action(WidgetOp::Zoom(1), 20);
        assert_eq!(c.cell, Cell(PICKS[0].0 + 2, PICKS[0].1));
        assert_eq!(c.current(40).cell, Cell(c.cell.0, c.cell.1 + 2));
        for i in 0..G {
            assert_eq!(pick_norm((tx(i), 0.5), p, c), Some(Cell(c.cell.0, i)));
        }
        c.action(WidgetOp::Zoom(-1), 40);
        assert!(!c.north);
        for k in 0..3 {
            for i in 0..N {
                let cell = Cell(i % G, i / G);
                assert_eq!(
                    supported(c.place, cell, k).is_some(),
                    asset(0).stats[k * N + i].n >= 5
                );
            }
        }
    }
    #[test]
    fn crop_files_keep_class_counts_and_cloud_coordinates() {
        for (i, (counts, last)) in [
            ([4379831, 7474363, 30371], (5201, 5999, 36)),
            ([1465719, 967903, 472005], (5667, 5982, -87)),
            ([1755611, 2140061, 417939], (958, 5997, -34)),
            ([121270, 278566, 1458014], (4754, 5991, -35)),
            ([843222, 435432, 572832], (5956, 5952, -607)),
        ]
        .into_iter()
        .enumerate()
        {
            let a = asset((i + 1) as u8);
            for (k, rows) in a.stats.as_chunks::<N>().0.iter().enumerate() {
                assert_eq!(rows.iter().map(|r| u32::from(r.n)).sum::<u32>(), counts[k]);
                let max = f32::from(CROPS[i + 1].top);
                assert!(
                    rows.iter().filter(|r| r.n >= 5).all(|r| r.lo >= MIN
                        && r.lo <= r.center
                        && r.center <= r.hi
                        && r.hi <= max)
                );
            }
            let &(x, y, z) = a.clouds[1].last().unwrap();
            assert_eq!(
                (
                    (x * 10.).round() as i32,
                    (y * 10.).round() as i32,
                    (z * 100.).round() as i32
                ),
                last
            );
        }
    }

    #[test]
    fn places_follow_utm_zone_and_preserve_transect_and_tour() {
        let mut c = Ctrl::default();
        for (i, median) in [-3.02, -3.29, -0.84, -0.99, -4.07, -4.04]
            .into_iter()
            .enumerate()
        {
            c.locate(i);
            let r = supported(c.place, c.cell, 1).unwrap();
            assert!((r.center - median).abs() < 0.001);
            assert!(supported(c.place, c.cell, 2).is_some());
            c.action(WidgetOp::Verb, 1);
            c.locate(i);
            assert_eq!(c.cell, CROPS[i].picks[1]);
            assert!(supported(c.place, c.cell, 0).is_some());
            c.action(WidgetOp::Tour, 2);
            c.locate(i);
            assert_eq!(c.current(12).cell.0, c.cell.0 + 1);
        }
        c.locate(3);
        assert_eq!(coordinates(c), "UTM 18N / E383325 N4220755");
        let r = Rect::new(0, 0, 55, 20);
        let mut b = Buffer::empty(r);
        compact(&mut b, r, c);
        let text: String = b.content.iter().map(|cell| cell.symbol()).collect();
        assert!(
            text.contains("ST. JEROMES CREEK")
                && text.contains("UTM 18N")
                && text.contains("-0.99 M")
        );
    }

    #[test]
    fn section_selection_keeps_same_map_row() {
        let mut c = Ctrl::default();
        let p = Stage::new(OrbitCamera::default());
        assert_eq!(pick_norm((tx(32), 0.5), p, c), Some(Cell(32, c.cell.1)));
        c.action(WidgetOp::Verb, 0);
        assert_eq!(c.cell, PICKS[1]);
        c.action(WidgetOp::Tour, 10);
        assert_eq!(c.current(30).cell.0, PICKS[1].0 + 2);
        c.action(WidgetOp::View, 30);
        assert!(!c.water);
    }
}
