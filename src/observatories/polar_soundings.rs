//! NOAA GML South Pole ozonesondes, paired 2019 and 2020 archive flights.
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
    scenes::SceneState,
    theme::{self, AMBER, BAR, MINT, MUTED, TEAL, bold, fg, row, write},
};
use ratatui::{buffer::Buffer, layout::Rect, style::Color};
use std::{f32::consts::TAU, sync::OnceLock};
pub(super) const BANDS: (u16, u16) = (4, 1);
pub(super) const KEYS: crate::keymap::WidgetKeys =
    super::keys("Pair", "1 km", "Measure", "Layer", Some("100 m"));
pub(super) const SOURCES: &[&str] = &[
    "NOAA GML / SOUTH POLE / 2019 AND 2020 BALLOON ASCENTS",
    URL,
    "Ozone pressure and temperature in 100 m bins. The 12-20 km column covers only part of the atmosphere.",
    "NASA OZONE WATCH / ANTARCTIC AREA BELOW 220 DU ON EACH LAUNCH DATE",
    "https://ozonewatch.gsfc.nasa.gov/meteorology/ozone_2019_MERRA2_SH.html",
    "https://ozonewatch.gsfc.nasa.gov/meteorology/ozone_2020_MERRA2_SH.html",
];

impl Ctrl {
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
fn data() -> &'static [u8] {
    static MAP: OnceLock<Vec<u8>> = OnceLock::new();
    MAP.get_or_init(|| {
        let b = crate::asset_codec::inflate_zlib(include_bytes!(
            "../providers/fixtures/polar_soundings/profiles.z"
        ));
        assert_eq!(b.len(), PAIRS * 2 * N * 6);
        b
    })
}
fn value(p: usize, k: usize, z: usize, m: usize) -> Option<f32> {
    let b = data();
    let i = ((p * 2 + k) * N + z) * 6 + m * 2;
    let n = i16::from_le_bytes([b[i], b[i + 1]]);
    (n != i16::MIN).then(|| f32::from(n) / if m == 0 { 100. } else { 10. })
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
    Area,
}
impl View {
    fn next(self) -> Self {
        match self {
            Self::Ozone => Self::Temperature,
            Self::Temperature => Self::Area,
            Self::Area => Self::Ozone,
        }
    }
    fn limit(self) -> f32 {
        if self == Self::Area { 30. } else { 120. }
    }
    fn measure(self, i: usize, k: usize) -> f32 {
        if self == Self::Area {
            area(i, k)
        } else {
            du(i, k)
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Hash)]
pub(crate) struct Ctrl {
    p: usize,
    z: usize,
    view: View,
    tour: Option<u64>,
}
impl Default for Ctrl {
    fn default() -> Self {
        Self {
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
            WidgetOp::Verb => self.set(
                Pick::Alt(LAND.into_iter().find(|&z| z > c.z).unwrap_or(LAND[0])),
                t,
            ),
            WidgetOp::View => self.view = self.view.next(),
            WidgetOp::Tour => {
                *self = c;
                self.tour = self.tour.is_none().then_some(t);
            }
            _ => {}
        }
    }
}
fn scale(v: f32, temp: bool) -> f32 {
    if temp {
        ((v + 95.) / 100.).clamp(0., 1.)
    } else {
        (v / 20.).clamp(0., 1.)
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
fn prof_x(v: f32, temp: bool) -> f32 {
    LX + (RX - LX) * scale(v, temp)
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
    let rad = |v| 0.036 + 0.665 * scale(v, c.temp());
    for z in (4..N).step_by(4) {
        let a = z - 4;
        if !(a..=z).all(|q| value(c.p, k, q, metric).is_some()) {
            continue;
        }
        let lo = rad(value(c.p, k, a, metric).unwrap());
        let hi = rad(value(c.p, k, z, metric).unwrap());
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
    rect(
        f,
        (LX, z_y(160)),
        (RX, z_y(80)),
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
                value(c.p, k, z - 1, usize::from(c.temp())),
                value(c.p, k, z, usize::from(c.temp())),
            ) {
                let p = (prof_x(a, c.temp()), z_y(z - 1));
                let q = (prof_x(b, c.temp()), z_y(z));
                quad(f, [p, q, (LX, q.1), (LX, p.1)], ink, 0.14);
                line(f, p, q, ink, 0.94);
            }
        }
    }
}
fn season(f: &mut PixelFb, view: View) {
    let col_y = |v| CB - (CB - CT) * v / view.limit();
    rect(f, (rowx(0), CT), (rowx(PAIRS), CB), inks().wall, 0.62);
    for z in [0., 0.5 * view.limit(), view.limit()] {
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
            let y = col_y(view.measure(i, k));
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
    season(f, c.view);
}
fn dynamic(f: &mut PixelFb, p: Stage, c: Ctrl) {
    let y = z_y(c.z);
    line(f, (LX, y), (RX, y), inks().text, 0.57);
    for (k, ink) in series_inks().into_iter().enumerate() {
        if let Some(v) = value(c.p, k, c.z, usize::from(c.temp())) {
            let q = (prof_x(v, c.temp()), y);
            let (x, y) = px(f, q);
            f.ring_aa(x, y, 5.7, ink, 0.83, 3.0, 0.87, true);
            f.pixel_blip(x, y, inks().text, ink, 1);
            let r = 0.036 + 0.665 * scale(v, c.temp());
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
        "SOUTH POLE / PAIRED BALLOON ASCENTS",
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
    text_at(
        b,
        r,
        (0.035, 0.632),
        "WIDTH = READING / NOT AIR VOLUME",
        MUTED,
    );
    for (k, ink) in series_inks().into_iter().enumerate() {
        let (id, _, _) = launch(c.p, k);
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
        let s = if c.temp() {
            format!("{}", -95 + i * 25)
        } else {
            format!("{}", i * 5)
        };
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
        if c.view == View::Area {
            "NASA OZONE HOLE / MILLION km2 / 2019 AXIS DATES"
        } else {
            "12-20 km PARTIAL COLUMN / DU / 2019 AXIS DATES"
        },
        TEAL,
    );
    text_at(b, r, (0.010, CT), &c.view.limit().to_string(), MUTED);
    text_at(b, r, (0.022, CB - 0.010), "0", MUTED);
    for i in 0..PAIRS {
        let (_, d, _) = launch(i, 0);
        text_at(b, r, (rowx(i) + 0.017, 0.922), &d[5..], MUTED);
    }
}
fn amount(c: Ctrl, k: usize) -> String {
    value(c.p, k, c.z, usize::from(c.temp())).map_or("NO SAMPLE".into(), |v| {
        if c.temp() {
            format!("{v:.1} C")
        } else {
            format!("{v:.2} mPa")
        }
    })
}
fn unc(c: Ctrl, k: usize) -> String {
    value(c.p, k, c.z, 2).map_or("--".into(), |v| format!("{v:.1}%"))
}
fn compact(b: &mut Buffer, r: Rect, c: Ctrl) {
    let rows = display::readout(
        b,
        r,
        &[
            &format!("SOUTH POLE / {:.1} km", 4. + 0.1 * c.z as f32),
            &format!("{} {}", launch(c.p, 0).1, amount(c, 0)),
            &format!("{} {}", launch(c.p, 1).1, amount(c, 1)),
            &format!("12-20 km {:.1}/{:.1} DU", du(c.p, 0), du(c.p, 1)),
            &format!("HOLE {:.2}/{:.2} M km2", area(c.p, 0), area(c.p, 1)),
            &format!("O3 ERROR {} / {}", unc(c, 0), unc(c, 1)),
            "NOAA GML / NASA OZONE WATCH",
        ],
    );
    let label = if c.view == View::Area {
        "2020 / HOLE M km2"
    } else {
        "2020 / 12-20 km DU"
    };
    let dates: [_; PAIRS] = std::array::from_fn(|i| &launch(i, 1).1[5..]);
    display::categories(b, rows, label, &dates, c.p, |i| Some(c.view.measure(i, 1)));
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
        " POLAR OZONE   /   NOAA SOUTH POLE BALLOONS   +   NASA OZONE WATCH",
        bold(TEAL),
    );
    write(
        b,
        row(r, 1),
        &format!(
            " {}  {}     /     {}  {}     /     {:.1} km   {state}",
            launch(c.p, 0).1,
            amount(c, 0),
            launch(c.p, 1).1,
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
            du(c.p, 0),
            du(c.p, 1),
            unc(c, 0),
            unc(c, 1)
        ),
        fg(MUTED),
    );
    write(
        b,
        row(r, 3),
        &format!(
            " ANTARCTIC OZONE HOLE ON LAUNCH DATE   {:.2} / {:.2} MILLION km2   /   BELOW 220 DU",
            area(c.p, 0),
            area(c.p, 1)
        ),
        fg(AMBER),
    );
    labels(b, a, c);
    write(
        b,
        row(r, r.height - 1),
        " NOAA SOUTH POLE BALLOONS   /   NASA OZONE WATCH AREA ON EACH FLIGHT DATE",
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
    fn altitude_bins_and_column_are_independent() {
        assert_eq!(value(5, 0, 120, 0), Some(5.75));
        assert_eq!(value(5, 1, 120, 0), Some(0.11));
        assert_eq!(area(5, 0), 9.09);
        assert_eq!(area(5, 1), 23.61);
        assert_eq!(area(8, 0), 0.0);
        assert_eq!(View::Temperature.next().measure(5, 1), 23.61);
        assert_eq!(du(5, 0), 51.2);
        assert_eq!(du(5, 1), 7.6);
        assert_eq!(launch(5, 1), ("SP1028", "2020-10-09", "21:32:27"));
        assert_eq!(value(5, 1, 260, 0), None);
        assert_eq!(
            (0..PAIRS)
                .flat_map(|p| (0..2).flat_map(move |k| (0..N).map(move |z| value(p, k, z, 0))))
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
