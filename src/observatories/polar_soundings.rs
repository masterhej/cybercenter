//! Paired NOAA GML balloon ascents with station-specific ozone columns.
use super::display::{self, inks, label as text_at, line, px, quad, rect};
use crate::{
    holo::{
        self,
        cache::{self, BackdropKey},
        color_rgb,
        fb::PixelFb,
        stage25d::{OrthoCam25, scale_rgb},
    },
    input::OrbitCamera,
    keymap::WidgetOp,
    places::Place,
    scenes::SceneState,
    theme::{self, AMBER, BAR, MINT, MUTED, TEAL, bold, fg, row, write},
};
use ratatui::{buffer::Buffer, layout::Rect, style::Color};
use std::{f32::consts::TAU, sync::OnceLock};
const SEASONS: &str = "Ozone + temperature / 2019 and 2020";
pub(crate) const PLACES: &[Place] = &[
    Place::new("south-pole", "South Pole", "Antarctica", SEASONS, URL)
        .coords(-89.98, -24.8)
        .aliases("SPO Amundsen Scott ozone hole NASA"),
    Place::new(
        "summit",
        "Summit",
        "Greenland",
        "Ozone + temperature / 2016 and 2017",
        "https://gml.noaa.gov/data/dataset.php?item=sum-ozsondes",
    )
    .coords(72.58, -38.46)
    .aliases("SUM GEOSummit Arctic"),
    Place::new(
        "hilo",
        "Hilo",
        "Hawaii, US",
        SEASONS,
        "https://gml.noaa.gov/data/dataset.php?item=hih-ozsondes",
    )
    .coords(19.72, -155.05)
    .aliases("HIH Hawaiʻi Pacific"),
    Place::new(
        "boulder",
        "Boulder",
        "Colorado, US",
        SEASONS,
        "https://gml.noaa.gov/data/dataset.php?item=bld-ozsondes",
    )
    .coords(39.95, -105.20)
    .aliases("BLD Marshall Field Site Rockies"),
    Place::new(
        "pago-pago",
        "Pago Pago",
        "American Samoa",
        SEASONS,
        "https://gml.noaa.gov/data/dataset.php?item=smo-ozsondes",
    )
    .coords(-14.33, -170.71)
    .aliases("SMO Tutuila South Pacific"),
    Place::new(
        "trinidad-head",
        "Trinidad Head",
        "California, US",
        SEASONS,
        "https://gml.noaa.gov/data/dataset.php?item=thd-ozsondes",
    )
    .coords(41.06, -124.15)
    .aliases("THD North Pacific Humboldt"),
    Place::new(
        "suva",
        "Suva",
        "Fiji",
        "Ozone + temperature / 2017 and 2018",
        "https://gml.noaa.gov/data/dataset.php?item=suv-ozsondes",
    )
    .coords(-18.15, 178.45)
    .aliases("SUV South Pacific"),
    Place::new(
        "huntsville",
        "Huntsville",
        "Alabama, US",
        "Ozone + temperature / 2016 and 2017",
        "https://gml.noaa.gov/data/dataset.php?item=hva-ozsondes",
    )
    .coords(34.73, -86.65)
    .aliases("HVA"),
];
pub(super) const BANDS: (u16, u16) = (4, 1);
pub(super) const KEYS: crate::keymap::WidgetKeys =
    super::keys("Pair", "1 km", "Measure", "Layer", Some("100 m"));
pub(super) const SOURCES: &[&str] = &[
    "NOAA GML / PAIRED BALLOON ASCENTS / 100 m BINS",
    "https://gml.noaa.gov/ozwv/ozsondes/",
    "Ozone partial pressure and temperature. Partial columns in Dobson units (DU) cover a specified layer only.",
    "At South Pole, 12-20 km DU comes from the GML layer table. Elsewhere each layer uses the difference in cumulative ozone at its bounding heights.",
    "SOUTH POLE ONLY / NASA OZONE WATCH / ANTARCTIC AREA BELOW 220 DU",
    "https://ozonewatch.gsfc.nasa.gov/meteorology/ozone_2019_MERRA2_SH.html",
    "https://ozonewatch.gsfc.nasa.gov/meteorology/ozone_2020_MERRA2_SH.html",
];

impl Ctrl {
    pub(super) fn locate(&mut self, index: usize) {
        let site = if index < PLACES.len() { index } else { 0 };
        if self.site != site {
            *self = Self {
                site,
                ..Self::default()
            };
        }
    }

    pub(super) fn is_3d(self) -> bool {
        true
    }
}

const URL: &str = "https://gml.noaa.gov/data/dataset.php?item=spo-ozsondes";
const TAG: u16 = Ctrl::TAG;
const N: usize = 301;
const PAIRS: usize = 9;
const LAND: [usize; 3] = [120, 160, 240];
static DU: std::sync::LazyLock<Vec<u8>> = archive_bytes!("polar_soundings/du.bin", PAIRS * 4);
fn series_inks() -> [Ink; 2] {
    let k = inks();
    [k.cool, k.warm]
}
const LX: f32 = 0.564;
const RX: f32 = 0.953;
const TOP: f32 = 0.150;
const BOT: f32 = 0.626;
const CT: f32 = 0.764;
const CB: f32 = 0.898;
type P = (f32, f32);
type Ink = [u8; 3];
const STATIONS: [&str; PLACES.len()] = ["spo", "sum", "hih", "bld", "smo", "thd", "suv", "hva"];
const PACKED: [&[u8]; PLACES.len()] = [
    include_bytes!(concat!(
        env!("WORLDDATA_FIXTURES_DIR"),
        "/polar_soundings/profiles.z"
    )),
    include_bytes!(concat!(
        env!("WORLDDATA_FIXTURES_DIR"),
        "/polar_soundings/sum.z"
    )),
    include_bytes!(concat!(
        env!("WORLDDATA_FIXTURES_DIR"),
        "/polar_soundings/hih.z"
    )),
    include_bytes!(concat!(
        env!("WORLDDATA_FIXTURES_DIR"),
        "/polar_soundings/bld.z"
    )),
    include_bytes!(concat!(
        env!("WORLDDATA_FIXTURES_DIR"),
        "/polar_soundings/smo.z"
    )),
    include_bytes!(concat!(
        env!("WORLDDATA_FIXTURES_DIR"),
        "/polar_soundings/thd.z"
    )),
    include_bytes!(concat!(
        env!("WORLDDATA_FIXTURES_DIR"),
        "/polar_soundings/suv.z"
    )),
    include_bytes!(concat!(
        env!("WORLDDATA_FIXTURES_DIR"),
        "/polar_soundings/hva.z"
    )),
];

fn data(site: usize) -> &'static [u8] {
    static MAPS: [OnceLock<Vec<u8>>; PLACES.len()] = [const { OnceLock::new() }; PLACES.len()];
    MAPS[site].get_or_init(|| {
        let b = crate::asset_codec::inflate_zlib(PACKED[site]);
        assert_eq!(b.len(), PAIRS * 2 * N * 6);
        b
    })
}

#[derive(Clone, Copy)]
struct Flight {
    id: &'static str,
    date: &'static str,
    time: &'static str,
    upper: f32,
    // Antarctic ozone-hole area for South Pole or 4-12 km ozone at other sites.
    context: f32,
}

fn flights(site: usize) -> &'static [Flight] {
    static FLIGHTS: [OnceLock<Vec<Flight>>; PLACES.len()] =
        [const { OnceLock::new() }; PLACES.len()];
    FLIGHTS[site].get_or_init(|| {
        if site == 0 {
            return (0..PAIRS * 2)
                .map(|i| {
                    let (p, k) = (i / 2, i % 2);
                    let (id, date, time) = launch(p, k);
                    Flight {
                        id,
                        date,
                        time,
                        upper: du(p, k),
                        context: area(p, k),
                    }
                })
                .collect();
        }
        let mut selected = Vec::new();
        for line in include_str!(concat!(
            env!("WORLDDATA_FIXTURES_DIR"),
            "/polar_soundings/regional.csv"
        ))
        .lines()
        .skip(1)
        {
            let mut row = line.split(',');
            if row.next() != Some(STATIONS[site]) {
                continue;
            }
            selected.push(Flight {
                id: row.next().unwrap(),
                date: row.next().unwrap(),
                time: row.next().unwrap(),
                upper: row.next().unwrap().parse().unwrap(),
                context: row.next().unwrap().parse().unwrap(),
            });
        }
        assert_eq!(selected.len(), PAIRS * 2);
        selected
    })
}

fn du(p: usize, k: usize) -> f32 {
    let i = (p * 2 + k) * 2;
    f32::from(i16::from_le_bytes([DU[i], DU[i + 1]])) / 10.
}
/// Antarctic area (million square km) for the UTC date of each flight.
/// Retain the area together with its date so a shifted row fails loudly.
fn area(p: usize, k: usize) -> f32 {
    static AREAS: OnceLock<[f32; PAIRS * 2]> = OnceLock::new();
    AREAS.get_or_init(|| {
        let csv = archive_text!("polar_soundings/areas.csv");
        let mut rows = csv.lines().skip(1);
        let readings = std::array::from_fn(|i| {
            let (day, raw) = rows.next().unwrap().split_once(',').unwrap();
            assert_eq!(day, launch(i / 2, i % 2).1);
            raw.parse().unwrap()
        });
        assert!(rows.next().is_none());
        readings
    })[p * 2 + k]
}

fn launch(p: usize, k: usize) -> (&'static str, &'static str, &'static str) {
    static L: OnceLock<Vec<(&str, &str, &str)>> = OnceLock::new();
    L.get_or_init(|| {
        archive_labels!("polar_soundings/launches.csv")
            .lines()
            .map(|s| {
                let mut a = s.split(',');
                (a.next().unwrap(), a.next().unwrap(), a.next().unwrap())
            })
            .collect()
    })[p * 2 + k]
}
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) enum Pick {
    Pair(usize),
    Alt(usize),
}
#[derive(Clone, Copy, Debug, Eq, PartialEq, Hash)]
enum View {
    Ozone,
    Temperature,
    Context,
}
impl View {
    fn next(self) -> Self {
        match self {
            Self::Ozone => Self::Temperature,
            Self::Temperature => Self::Context,
            Self::Context => Self::Ozone,
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Hash)]
pub(crate) struct Ctrl {
    site: usize,
    p: usize,
    z: usize,
    view: View,
    tour: Option<u64>,
}
impl Default for Ctrl {
    fn default() -> Self {
        Self {
            site: 0,
            p: 5,
            z: LAND[0],
            view: View::Ozone,
            tour: None,
        }
    }
}
impl Ctrl {
    fn temp(self) -> bool {
        self.view == View::Temperature
    }
    fn current(mut self, t: u64) -> Self {
        if let Some(a) = self.tour {
            self.p = (self.p + (t.saturating_sub(a) / 48 % PAIRS as u64) as usize) % PAIRS;
        }
        self
    }
    pub(super) fn set(&mut self, p: Pick, t: u64) {
        *self = self.current(t);
        match p {
            Pick::Pair(i) => self.p = i.min(PAIRS - 1),
            Pick::Alt(z) => self.z = z.min(N - 1),
        }
        self.tour = None;
    }
    pub(super) fn action(&mut self, op: WidgetOp, t: u64) {
        let c = self.current(t);
        match op {
            WidgetOp::Tab(d) => self.set(Pick::Pair(c.p.saturating_add_signed(d.into())), t),
            WidgetOp::Item(d) => {
                self.set(Pick::Alt(c.z.saturating_add_signed(isize::from(d) * 10)), t)
            }
            WidgetOp::Zoom(d) => self.set(Pick::Alt(c.z.saturating_add_signed(d.into())), t),
            WidgetOp::Verb => {
                let marks = if c.lower_layer() { [0, 40, 80] } else { LAND };
                self.set(
                    Pick::Alt(marks.into_iter().find(|&z| z > c.z).unwrap_or(marks[0])),
                    t,
                );
            }
            WidgetOp::View => self.view = self.view.next(),
            WidgetOp::Tour => {
                *self = c;
                self.tour = self.tour.is_none().then_some(t);
            }
            _ => {}
        }
    }
}
impl Ctrl {
    fn name(self) -> String {
        PLACES[self.site].name.to_ascii_uppercase()
    }
    fn lower_layer(self) -> bool {
        self.view == View::Context && self.site != 0
    }
    fn flight(self, k: usize) -> Flight {
        flights(self.site)[self.p * 2 + k]
    }
    fn value(self, k: usize, z: usize, metric: usize) -> Option<f32> {
        let b = data(self.site);
        let i = ((self.p * 2 + k) * N + z) * 6 + metric * 2;
        let n = i16::from_le_bytes([b[i], b[i + 1]]);
        (n != i16::MIN).then(|| f32::from(n) / if metric == 0 { 100. } else { 10. })
    }
    fn limit(self) -> f32 {
        // Explicit legend limits suit each station's observed range.
        const LIMITS: [[f32; 2]; PLACES.len()] = [
            [120., 30.],
            [200., 80.],
            [30., 25.],
            [80., 40.],
            [30., 20.],
            [90., 30.],
            [25., 20.],
            [90., 40.],
        ];
        LIMITS[self.site][usize::from(self.view == View::Context)]
    }
    fn measure(self, pair: usize, k: usize) -> f32 {
        let flight = flights(self.site)[pair * 2 + k];
        if self.view == View::Context {
            flight.context
        } else {
            flight.upper
        }
    }
    fn legend(self) -> &'static str {
        match (self.view, self.site) {
            (View::Context, 0) => "HOLE M km2",
            (View::Context, _) => "4-12 km DU",
            _ => "12-20 km DU",
        }
    }
    fn axis(self) -> (f32, f32) {
        match (self.temp(), self.site) {
            (true, 0) => (-95., 5.),
            (true, _) => (-90., 10.),
            (false, 1) => (0., 30.),
            (false, _) => (0., 20.),
        }
    }
    fn scale(self, v: f32) -> f32 {
        let (lo, hi) = self.axis();
        ((v - lo) / (hi - lo)).clamp(0., 1.)
    }
    fn prof_x(self, v: f32) -> f32 {
        LX + (RX - LX) * self.scale(v)
    }
}
#[derive(Clone, Copy)]
struct Stage(OrthoCam25);
impl Stage {
    fn new(c: OrbitCamera) -> Self {
        Self(display::camera(
            -0.3 + (c.yaw_off * 0.40).clamp(-0.45, 0.67),
            (0.24 + c.pitch_off * 0.29).clamp(0.06, 0.47),
            0.247,
            0.345,
            1.,
            10.,
        ))
    }
    fn at(self, x: f32, h: f32, z: f32) -> (P, f32) {
        let c = self.0;
        let ((a, b), d, _) = c.project((x, h, z));
        ((c.cx + (a - c.cx) * 0.124, c.cy + (b - c.cy) * 0.182), d)
    }
    fn h(z: usize) -> f32 {
        z as f32 / 150. - 1.
    }
    fn center(k: usize) -> f32 {
        if k == 0 { -0.77 } else { 0.77 }
    }
    fn rim(self, k: usize, z: usize, r: f32, i: usize) -> (P, f32) {
        let t = TAU * i as f32 / 12.;
        self.at(Self::center(k) + r * t.cos(), Self::h(z), r * t.sin())
    }
    fn pos(self, k: usize, z: usize) -> P {
        self.at(Self::center(k), Self::h(z), 0.).0
    }
}
fn z_y(z: usize) -> f32 {
    BOT - (BOT - TOP) * z as f32 / (N - 1) as f32
}
fn rowx(i: usize) -> f32 {
    0.056 + 0.9 * i as f32 / PAIRS as f32
}

fn deck(f: &mut PixelFb, p: Stage) {
    let corner = [(-1.53, -0.61), (1.53, -0.61), (1.53, 0.61), (-1.53, 0.61)];
    let top = corner.map(|(x, z)| p.at(x, -1.08, z).0);
    let foot = corner.map(|(x, z)| p.at(x, -1.16, z).0);
    quad(f, foot, inks().bed, 0.91);
    quad(f, top, inks().grid, 0.87);
    for (i, a) in top.into_iter().enumerate() {
        let j = (i + 1) % 4;
        quad(f, [a, top[j], foot[j], foot[i]], inks().edge, 0.90);
        line(f, a, top[j], inks().dim, 0.62);
    }
    for z in [0, 80, 160, 260, 300] {
        line(
            f,
            p.at(-1.55, Stage::h(z), -0.42).0,
            p.at(1.55, Stage::h(z), -0.42).0,
            inks().dim,
            0.26,
        );
    }
    for k in 0..2 {
        line(f, p.pos(k, 0), p.pos(k, N - 1), inks().dim, 0.20);
    }
}
fn tower(f: &mut PixelFb, p: Stage, c: Ctrl, k: usize, ink: Ink) {
    let metric = usize::from(c.temp());
    let rad = |v| 0.036 + 0.665 * c.scale(v);
    for z in (4..N).step_by(4) {
        let a = z - 4;
        if !(a..=z).all(|q| c.value(k, q, metric).is_some()) {
            continue;
        }
        let lo = rad(c.value(k, a, metric).unwrap());
        let hi = rad(c.value(k, z, metric).unwrap());
        let mut faces = [0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11];
        faces.sort_by(|&i, &j| p.rim(k, z, hi, i).1.total_cmp(&p.rim(k, z, hi, j).1));
        for i in faces {
            let j = i + 1;
            let dir = (TAU * i as f32 / 12. + 0.5).sin();
            let shade = 0.51 + 0.31 * dir;
            let q = [
                p.rim(k, a, lo, i).0,
                p.rim(k, a, lo, j).0,
                p.rim(k, z, hi, j).0,
                p.rim(k, z, hi, i).0,
            ];
            quad(f, q, scale_rgb(ink, shade), 0.71);
            if z % 20 == 0 {
                line(f, q[0], q[1], ink, 0.46);
            }
        }
        if z % 8 == 0 {
            let a = p.rim(k, a, lo, 3).0;
            let b = p.rim(k, z, hi, 3).0;
            line(f, a, b, ink, 0.78);
        }
    }
}
fn chart(f: &mut PixelFb, c: Ctrl) {
    rect(f, (LX, TOP), (RX, BOT), inks().bed, 0.86);
    let base = if c.lower_layer() { 0 } else { 80 };
    rect(
        f,
        (LX, z_y(base + 80)),
        (RX, z_y(base)),
        crate::holo::stage25d::scale_rgb(inks().violet, 0.32),
        0.57,
    );
    for z in [0, 60, 80, 160, 260, 300] {
        line(f, (LX, z_y(z)), (RX, z_y(z)), inks().dim, 0.42);
    }
    for j in 0..=4 {
        let x = LX + (RX - LX) * j as f32 / 4.;
        line(f, (x, TOP), (x, BOT), inks().dim, 0.31);
    }
    for (k, ink) in series_inks().into_iter().enumerate() {
        for z in 1..N {
            if let (Some(a), Some(b)) = (
                c.value(k, z - 1, usize::from(c.temp())),
                c.value(k, z, usize::from(c.temp())),
            ) {
                let p = (c.prof_x(a), z_y(z - 1));
                let q = (c.prof_x(b), z_y(z));
                quad(f, [p, q, (LX, q.1), (LX, p.1)], ink, 0.14);
                line(f, p, q, ink, 0.94);
            }
        }
    }
}
fn season(f: &mut PixelFb, c: Ctrl) {
    let col_y = |v| CB - (CB - CT) * v / c.limit();
    rect(f, (rowx(0), CT), (rowx(PAIRS), CB), inks().wall, 0.62);
    for z in [0., 0.5 * c.limit(), c.limit()] {
        line(
            f,
            (rowx(0), col_y(z)),
            (rowx(PAIRS), col_y(z)),
            inks().dim,
            0.34,
        );
    }
    for i in 0..PAIRS {
        let l = rowx(i) + 0.012;
        for (k, ink) in series_inks().into_iter().enumerate() {
            let x = l + 0.041 * k as f32;
            let y = col_y(c.measure(i, k));
            rect(f, (x, y), (x + 0.028, CB), ink, 0.62);
            line(f, (x, y), (x + 0.028, y), ink, 0.83);
        }
    }
}
fn backdrop(f: &mut PixelFb, p: Stage, c: Ctrl) {
    f.fill_bg(color_rgb(theme::pal().night_bg));
    let edge = color_rgb(theme::pal().edge);
    for y in [0.073, 0.674, 0.953] {
        line(f, (0.027, y), (0.968, y), edge, 0.76);
    }
    line(f, (0.499, 0.101), (0.499, 0.651), edge, 0.75);
    deck(f, p);
    for (k, ink) in series_inks().into_iter().enumerate() {
        tower(f, p, c, k, ink);
    }
    chart(f, c);
    season(f, c);
}
fn dynamic(f: &mut PixelFb, p: Stage, c: Ctrl) {
    let y = z_y(c.z);
    line(f, (LX, y), (RX, y), inks().text, 0.57);
    for (k, ink) in series_inks().into_iter().enumerate() {
        if let Some(v) = c.value(k, c.z, usize::from(c.temp())) {
            let q = (c.prof_x(v), y);
            let (x, y) = px(f, q);
            f.ring_aa(x, y, 5.7, ink, 0.83, 3.0, 0.87, true);
            f.pixel_blip(x, y, inks().text, ink, 1);
            let r = 0.036 + 0.665 * c.scale(v);
            for i in 0..12 {
                line(
                    f,
                    p.rim(k, c.z, r, i).0,
                    p.rim(k, c.z, r, i + 1).0,
                    inks().text,
                    0.89,
                );
            }
        }
    }
    let l = rowx(c.p);
    let r = rowx(c.p + 1);
    line(f, (l, CT), (l, CB + 0.012), inks().text, 0.63);
    line(f, (r, CT), (r, CB + 0.012), inks().text, 0.63);
    line(f, (l, CB + 0.012), (r, CB + 0.012), inks().text, 0.82);
}
fn native(f: &mut PixelFb, p: Stage, c: Ctrl, moving: bool) {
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
                c.site as u64,
                c.p as u64,
                c.view as u64,
            ]),
        },
        moving,
        |f| backdrop(f, p, c),
    );
    dynamic(f, p, c);
}
fn current(s: &SceneState) -> Ctrl {
    Ctrl::read(s).current(s.tick)
}
fn labels(b: &mut Buffer, r: Rect, c: Ctrl) {
    text_at(
        b,
        r,
        (0.031, 0.009),
        &format!("{} / PAIRED ASCENTS", c.name()),
        TEAL,
    );
    text_at(
        b,
        r,
        (0.522, 0.009),
        if c.temp() {
            "PROFILE / TEMPERATURE C"
        } else {
            "PROFILE / OZONE PARTIAL PRESSURE mPa"
        },
        TEAL,
    );
    text_at(b, r, (0.035, 0.632), "WIDTH SCALES WITH THE READING", MUTED);
    for (k, ink) in series_inks().into_iter().enumerate() {
        let id = c.flight(k).id;
        text_at(
            b,
            r,
            (0.081 + 0.232 * k as f32, 0.115),
            id,
            Color::Rgb(ink[0], ink[1], ink[2]),
        );
    }
    for z in [0, 60, 80, 160, 260, 300] {
        text_at(
            b,
            r,
            (0.519, z_y(z) - 0.010),
            &(4 + z / 10).to_string(),
            MUTED,
        );
    }
    for i in 0..=4 {
        let (lo, hi) = c.axis();
        let s = (lo + (hi - lo) * i as f32 / 4.).to_string();
        text_at(
            b,
            r,
            (LX + (RX - LX) * i as f32 / 4. - 0.006, 0.642),
            &s,
            MUTED,
        );
    }
    text_at(
        b,
        r,
        (0.030, 0.700),
        &format!("{} / AXIS DATES IN {}", c.legend(), &c.flight(0).date[..4]),
        TEAL,
    );
    text_at(b, r, (0.010, CT), &c.limit().to_string(), MUTED);
    text_at(b, r, (0.022, CB - 0.010), "0", MUTED);
    for i in 0..PAIRS {
        let d = flights(c.site)[i * 2].date;
        text_at(b, r, (rowx(i) + 0.017, 0.922), &d[5..], MUTED);
    }
}
fn amount(c: Ctrl, k: usize) -> String {
    c.value(k, c.z, usize::from(c.temp()))
        .map_or("NO SAMPLE".into(), |v| {
            if c.temp() {
                format!("{v:.1} C")
            } else {
                format!("{v:.2} mPa")
            }
        })
}
fn unc(c: Ctrl, k: usize) -> String {
    c.value(k, c.z, 2)
        .map_or("--".into(), |v| format!("{v:.1}%"))
}
fn context(c: Ctrl) -> String {
    let (a, b) = (c.flight(0).context, c.flight(1).context);
    if c.site == 0 {
        format!("HOLE {a:.2}/{b:.2} M km2")
    } else {
        format!("4-12 km {a:.1}/{b:.1} DU")
    }
}

fn compact(b: &mut Buffer, r: Rect, c: Ctrl) {
    if c.view == View::Context && r.height <= 3 {
        let digits = if c.site == 0 { 2 } else { 1 };
        let read = |k| format!("{} {:.digits$}", c.flight(k).date, c.flight(k).context);
        display::readout(
            b,
            r,
            &[
                &format!("{} / {}", c.name(), c.legend()),
                &read(0),
                &read(1),
            ],
        );
        return;
    }
    let rows = display::readout(
        b,
        r,
        &[
            &format!("{} / {:.1} km", c.name(), 4. + 0.1 * c.z as f32),
            &format!("{} {}", c.flight(0).date, amount(c, 0)),
            &format!("{} {}", c.flight(1).date, amount(c, 1)),
            &format!(
                "12-20 km {:.1}/{:.1} DU",
                c.flight(0).upper,
                c.flight(1).upper
            ),
            &context(c),
            &format!("O3 ERROR {} / {}", unc(c, 0), unc(c, 1)),
            if c.site == 0 {
                "NOAA GML / NASA OZONE WATCH"
            } else {
                "NOAA GML / BALLOON ASCENTS"
            },
        ],
    );
    let label = format!("{} / {}", &c.flight(1).date[..4], c.legend());
    let dates: [_; PAIRS] = std::array::from_fn(|i| &flights(c.site)[i * 2 + 1].date[5..]);
    display::categories(b, rows, &label, &dates, c.p, |i| Some(c.measure(i, 1)));
}

pub(super) fn render(b: &mut Buffer, r: Rect, s: &SceneState) {
    let c = current(s);
    let Some(plot) = Ctrl::canvas(r, s) else {
        return compact(b, r, c);
    };
    let a = plot.area;
    let p = Stage::new(s.camera);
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
    let state = if c.tour.is_some() { "TOUR" } else { "LOCK" };
    theme::fill(b, row(r, 0), BAR);
    write(
        b,
        row(r, 0),
        &format!(
            " OZONE   /   NOAA GML   /   {}   /   {} + {} UTC",
            c.name(),
            c.flight(0).time,
            c.flight(1).time
        ),
        bold(TEAL),
    );
    write(
        b,
        row(r, 1),
        &format!(
            " {}  {}     /     {}  {}     /     {:.1} km   {state}",
            c.flight(0).date,
            amount(c, 0),
            c.flight(1).date,
            amount(c, 1),
            4. + c.z as f32 * 0.1
        ),
        bold(MINT),
    );
    write(
        b,
        row(r, 2),
        &format!(
            " 12-20 km COLUMN  {:.1} / {:.1} DU     /     O3 RELATIVE UNCERTAINTY  {} / {}",
            c.flight(0).upper,
            c.flight(1).upper,
            unc(c, 0),
            unc(c, 1)
        ),
        fg(MUTED),
    );
    write(
        b,
        row(r, 3),
        &if c.site == 0 {
            format!(
                " ANTARCTIC OZONE HOLE ON LAUNCH DATE   {:.2} / {:.2} MILLION km2   /   BELOW 220 DU",
                c.flight(0).context,
                c.flight(1).context
            )
        } else {
            format!(
                " 4-12 km COLUMN  {:.1} / {:.1} DU     /     LAYERS FROM CUMULATIVE SONDE OZONE",
                c.flight(0).context,
                c.flight(1).context
            )
        },
        fg(AMBER),
    );
    labels(b, a, c);
    write(
        b,
        row(r, r.height - 1),
        if c.site == 0 {
            " NOAA SOUTH POLE BALLOONS   /   NASA OZONE WATCH AREA ON EACH FLIGHT DATE"
        } else {
            " NOAA GML   /   100 m BINS   /   OZONE COLUMNS IN DOBSON UNITS   /   PAIRED DATES"
        },
        fg(MUTED),
    );
}
fn pick_norm((x, y): P, p: Stage) -> Option<Pick> {
    if (rowx(0)..rowx(PAIRS)).contains(&x) && (CT..=0.947).contains(&y) {
        return Some(Pick::Pair(
            (((x - rowx(0)) / 0.9 * PAIRS as f32) as usize).min(PAIRS - 1),
        ));
    }
    if (LX..RX).contains(&x) && (TOP..=BOT).contains(&y) {
        return Some(Pick::Alt(
            (((BOT - y) / (BOT - TOP) * (N - 1) as f32).round() as usize).min(N - 1),
        ));
    }
    if !(0.040..0.480).contains(&x) || !(0.141..0.645).contains(&y) {
        return None;
    }
    let k = usize::from(x >= p.0.cx);
    let d = |z| (p.pos(k, z).1 - y).abs();
    let z = (0..N).min_by(|&a, &b| d(a).total_cmp(&d(b)))?;
    (d(z) < 0.02).then_some(Pick::Alt(z))
}
pub(super) fn pick(hit: display::Hit, s: &SceneState) -> Option<Pick> {
    pick_norm(hit.point, Stage::new(s.camera))
}
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_site_uses_its_own_bins_dates_and_columns() {
        let mut c = Ctrl::default();
        let expected = [
            ("SP978", "2019-10-10", 5.75, 51.2, 9.09),
            ("GR592", "2016-05-11", 12.58, 129.1, 44.9),
            ("HH421", "2019-10-07", 1.57, 24.6, 9.8),
            ("BU798", "2019-10-16", 3.18, 44.5, 18.1),
            ("SA929", "2019-10-16", 0.48, 16.9, 10.1),
            ("TH1201", "2019-08-05", 3.44, 50.4, 20.1),
            ("FJ450", "2017-05-30", 0.43, 12.7, 10.1),
            ("HU970", "2016-05-21", 3.25, 69.5, 25.1),
        ];
        assert_eq!(expected.len(), PLACES.len());
        for (site, (id, date, pressure, upper, context)) in expected.into_iter().enumerate() {
            c.locate(site);
            assert_eq!((c.flight(0).id, c.flight(0).date), (id, date));
            assert_eq!(c.value(0, c.z, 0), Some(pressure));
            assert_eq!(c.measure(c.p, 0), upper);
            c.action(WidgetOp::View, 0);
            c.action(WidgetOp::View, 0);
            c.locate(site);
            assert_eq!(c.measure(c.p, 0), context);
            assert_eq!(c.lower_layer(), site != 0);
            c.action(WidgetOp::Verb, 0);
            assert_eq!(c.z, if site == 0 { 160 } else { 0 });
        }
        c.locate(usize::MAX);
        assert_eq!(c, Ctrl::default());
    }

    fn check_profile(c: Ctrl, k: usize) {
        assert!(c.measure(c.p, k) <= c.limit());
        let (min, max) = c.axis();
        for z in 0..N {
            let value = c.value(k, z, usize::from(c.temp()));
            if c.site != 0 && z <= 160 && !c.temp() {
                assert!(value.is_some());
            }
            if let Some(v) = value {
                assert!((min..=max).contains(&v));
            }
        }
    }

    #[test]
    fn station_ranges_cover_all_launches_and_missing_uncertainty_stays_blank() {
        for site in 0..PLACES.len() {
            let station = flights(site);
            assert!(station.windows(3).all(|p| p[0].date < p[2].date));
            for p in 0..PAIRS {
                for view in [View::Ozone, View::Temperature, View::Context] {
                    let c = Ctrl {
                        site,
                        p,
                        view,
                        ..Ctrl::default()
                    };
                    check_profile(c, 0);
                    check_profile(c, 1);
                }
            }
        }
        let summit = Ctrl {
            site: 1,
            ..Ctrl::default()
        };
        assert_eq!(unc(summit, 0), "3.6%");
        assert_eq!(unc(summit, 1), "--");
    }

    #[test]
    fn station_and_context_reach_the_compact_and_full_layouts() {
        let snapshots = std::collections::BTreeMap::new();
        let mut tracking = crate::tracking::Tracking::default();
        for (index, place) in PLACES.iter().enumerate() {
            tracking.place = index;
            let mut ctrl = Ctrl::default();
            ctrl.locate(index);
            ctrl.action(WidgetOp::View, 0);
            ctrl.action(WidgetOp::View, 0);
            tracking.observatory = super::super::Control::PolarSoundings(ctrl);
            let mut state = SceneState::demo_for_test(&snapshots, &tracking);
            for (width, height, tiled) in [(44, 13, true), (120, 36, false)] {
                state.tiled = tiled;
                holo::begin_frame(Default::default(), false, false, false);
                let area = Rect::new(5, 4, width, height);
                let mut buf = Buffer::empty(area);
                render(&mut buf, area, &state);
                let text: String = buf.content.iter().map(|c| c.symbol()).collect();
                assert!(text.contains(&place.name.to_ascii_uppercase()));
                assert!(text.contains(current(&state).flight(1).date));
                assert_eq!(text.contains("HOLE"), index == 0);
            }
        }
        holo::begin_frame(Default::default(), false, false, false);
    }
    #[test]
    fn altitude_bins_and_column_are_independent() {
        let c = Ctrl::default();
        assert_eq!(c.value(0, 120, 0), Some(5.75));
        assert_eq!(c.value(1, 120, 0), Some(0.11));
        assert_eq!(area(5, 0), 9.09);
        assert_eq!(area(5, 1), 23.61);
        assert_eq!(area(8, 0), 0.0);
        assert_eq!(
            Ctrl {
                view: View::Temperature.next(),
                ..c
            }
            .measure(5, 1),
            23.61
        );
        assert_eq!(du(5, 0), 51.2);
        assert_eq!(du(5, 1), 7.6);
        assert_eq!(launch(5, 1), ("SP1028", "2020-10-09", "21:32:27"));
        assert_eq!(c.value(1, 260, 0), None);
        assert_eq!(
            (0..PAIRS)
                .flat_map(|p| (0..2)
                    .flat_map(move |k| (0..N).map(move |z| Ctrl { p, ..c }.value(k, z, 0))))
                .flatten()
                .count(),
            4926
        );
    }
    #[test]
    fn pick_preserves_source_height_and_tour_lock() {
        let p = Stage::new(OrbitCamera::default());
        let mut c = Ctrl::default();
        c.set(pick_norm((0.72, z_y(160)), p).unwrap(), 0);
        assert_eq!(c.z, 160);
        c.action(WidgetOp::Zoom(1), 5);
        assert_eq!(c.z, 161);
        c.action(WidgetOp::Tour, 10);
        assert_eq!(c.current(109).p, 7);
        c.action(WidgetOp::Tour, 109);
        assert_eq!(c.current(5000).p, 7);
    }
}
