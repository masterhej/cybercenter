//! Aligned NOAA Lake Superior concentration charts plus separate published lakewide statistics.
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
    theme::{self, AMBER, MINT, MUTED, TEAL, bold, fg},
};
use ratatui::{buffer::Buffer, layout::Rect};
use std::sync::OnceLock;

use super::display::{self, inks, label as at, line, px as xy, quad, rect, rgb};
pub(super) const BANDS: (u16, u16) = (3, 1);
pub(super) const KEYS: crate::keymap::WidgetKeys =
    super::keys("Site", "Date", "Ice/Difference", "2024 Peak", None);
pub(super) const SOURCES: &[&str] = &[
    "NOAA GLERL / US NATIONAL ICE CENTER / FEBRUARY ARCHIVE",
    URL,
    "Charts show concentration. Lakewide values are a separate published series. Not for navigation.",
];

impl Ctrl {
    pub(super) fn is_3d(self) -> bool {
        true
    }
}

const URL: &str = "https://www.glerl.noaa.gov/data/ice/glicd.php";
const TAG: u16 = Ctrl::TAG;
const W: usize = 498;
const H: usize = 256;
const DAYS: usize = 28;
const WATER: usize = 54277;
const PEAK: usize = 18;
const MASK: &[u8] = include_bytes!("../providers/fixtures/superior_ice/mask.z");
const COORDS: &[u8] = include_bytes!("../providers/fixtures/superior_ice/coords.z");
const DATA: [&[u8]; 2] = [
    include_bytes!("../providers/fixtures/superior_ice/2014.z"),
    include_bytes!("../providers/fixtures/superior_ice/2024.z"),
];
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

fn inflate(data: &[u8], size: usize) -> Vec<u8> {
    let bytes = crate::asset_codec::inflate_zlib(data);
    assert_eq!(bytes.len(), size);
    bytes
}
#[derive(Clone, Copy)]
struct Daily {
    report: [f32; 2],
    interpolated: [bool; 2],
}
struct Archive {
    ids: Vec<u8>,
    indices: Vec<usize>,
    coords: Vec<u8>,
    frames: [Vec<u8>; 2],
    daily: Vec<Daily>,
    mean: [f32; 2],
    pick: usize,
}
impl Archive {
    // Interior cells ordered west to east. Keep the same location through
    // the entire month, including the day of the 2024 lakewide peak.
    fn sites(&self) -> [usize; 5] {
        [
            202 * W + 28,
            130 * W + 151,
            self.pick,
            171 * W + 405,
            219 * W + 454,
        ]
    }
    fn change(&self, day: usize, p: usize) -> Option<i16> {
        Some(i16::from(self.val(1, day, p)?) - i16::from(self.val(0, day, p)?))
    }
    fn val(&self, k: usize, d: usize, p: usize) -> Option<u8> {
        let index = self.indices[p];
        if index == usize::MAX {
            return None;
        }
        let n = self.frames[k][d * WATER + index];
        (n <= 100).then_some(n)
    }
    fn pos(&self, p: usize) -> Option<(f32, f32)> {
        let i = self.indices[p];
        if i == usize::MAX {
            return None;
        }
        let i = i * 4;
        let at = |i| f32::from(i16::from_le_bytes([self.coords[i], self.coords[i + 1]])) / 100.;
        Some((at(i), -at(i + 2)))
    }
}
fn archive() -> &'static Archive {
    static A: OnceLock<Archive> = OnceLock::new();
    A.get_or_init(|| {
        let ids = inflate(MASK, W * H);
        let mut n = 0;
        let indices = ids
            .iter()
            .map(|&k| {
                if k == 1 {
                    let i = n;
                    n += 1;
                    i
                } else {
                    usize::MAX
                }
            })
            .collect::<Vec<_>>();
        assert_eq!(n, WATER);
        let frames = DATA.map(|data| inflate(data, DAYS * WATER));
        let daily: Vec<_> = archive_text!("superior_ice/published.csv")
            .lines()
            .skip(1)
            .enumerate()
            .map(|(i, s)| {
                let mut c = s.split(',');
                assert_eq!(c.next().unwrap().parse::<usize>().unwrap(), i + 1);
                Daily {
                    report: std::array::from_fn(|_| c.next().unwrap().parse().unwrap()),
                    interpolated: std::array::from_fn(|_| c.next().unwrap() == "1"),
                }
            })
            .collect();
        assert_eq!(daily.len(), DAYS);
        let mean =
            std::array::from_fn(|i| daily.iter().map(|d| d.report[i]).sum::<f32>() / DAYS as f32);
        // Pick a real interior cell where the 2024 Feb 19 chart differed from Feb 18.
        let pick = (0..ids.len())
            .filter(|&p| {
                let i = indices[p];
                if i == usize::MAX {
                    return false;
                }
                let xy = (p % W, p / W);
                (110..390).contains(&xy.0)
                    && (65..175).contains(&xy.1)
                    && frames[1][(PEAK - 1) * WATER + i] == 0
                    && frames[1][PEAK * WATER + i] == 90
            })
            .min_by_key(|&p| (p % W).abs_diff(W / 2) + (p / W).abs_diff(H / 2))
            .expect("verified Feb 19 interior ice");
        Archive {
            ids,
            indices,
            coords: inflate(COORDS, 4 * WATER),
            frames,
            daily,
            mean,
            pick,
        }
    })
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
    diff: bool,
    tour: Option<u64>,
}
impl Default for Ctrl {
    fn default() -> Self {
        Self {
            day: PEAK,
            pixel: archive().pick,
            diff: false,
            tour: None,
        }
    }
}
impl Ctrl {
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
                let sites = archive().sites();
                let i = sites.iter().position(|&p| p == c.pixel).unwrap_or(2);
                let next = (i as isize + isize::from(d)).rem_euclid(sites.len() as isize) as usize;
                self.set(Pick::Cell(sites[next]), tick);
            }
            WidgetOp::Item(d) => self.set(
                Pick::Date(c.day.saturating_add_signed(d.into()).min(DAYS - 1)),
                tick,
            ),
            WidgetOp::Verb => self.set(Pick::Date(PEAK), tick),
            WidgetOp::View => self.diff = !self.diff,
            WidgetOp::Tour => {
                *self = c;
                self.tour = self.tour.is_none().then_some(tick);
            }
            _ => {}
        }
    }
}
struct Plate(OrthoCam25);
impl Plate {
    fn new(i: usize, c: OrbitCamera) -> Self {
        let yaw = -0.075 + (c.yaw_off * 0.34).clamp(-0.22, 0.28);
        let pitch = (0.79 + c.pitch_off * 0.35).clamp(0.56, 0.94);
        Self(display::camera(yaw, pitch, X[i], CY, 1., 9.))
    }
    fn point(&self, (u, v): Point, h: f32) -> Point {
        let c = self.0;
        let ((x, y), _, _) = c.project((2. * u - 1., h, 1.54 * v - 0.77));
        (c.cx + SX * (x - c.cx), c.cy + SY * (y - c.cy))
    }
    fn inv(&self, (x, y): Point) -> Point {
        let c = self.0;
        let (nx, ny) = ((x - c.cx) / SX, (y - c.cy) / SY);
        let rz = ny * c.persp_d / (c.persp_d * c.sin_p + ny * c.cos_p);
        let rx = nx * (1. - rz * c.cos_p / c.persp_d);
        (
            (rx * c.cos_y + rz * c.sin_y + 1.) / 2.,
            (-rx * c.sin_y + rz * c.cos_y + 0.77) / 1.54,
        )
    }
    fn outline(&self, h: f32) -> [Point; 4] {
        [(0., 0.), (1., 0.), (1., 1.), (0., 1.)].map(|p| self.point(p, h))
    }
}
fn cell((u, v): Point) -> Option<usize> {
    ((0.0..1.).contains(&u) && (0.0..1.).contains(&v))
        .then(|| ((v * H as f32) as usize).min(H - 1) * W + ((u * W as f32) as usize).min(W - 1))
}
fn pixel_uv(p: usize) -> Point {
    (
        ((p % W) as f32 + 0.5) / W as f32,
        ((p / W) as f32 + 0.5) / H as f32,
    )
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
        match a.ids[i] {
            1 if c.diff && k == 1 => a
                .change(c.day, i)
                .map_or(self.missing, |v| self.change[(v + 100) as usize]),
            1 => a
                .val(k, c.day, i)
                .map_or(self.missing, |v| self.cover[usize::from(v)]),
            0 if shore(a, i) => self.rim,
            0 => {
                let (x, y) = (i % W, i / W);
                self.land[(x / 5 * 53 + y / 7 * 79 + (x / 17) * (y / 19) * 31) % 17]
            }
            _ => self.other,
        }
    }
}
fn shore(a: &Archive, p: usize) -> bool {
    let (x, y) = (p % W, p / W);
    (x > 0 && a.ids[p - 1] == 1)
        || (x + 1 < W && a.ids[p + 1] == 1)
        || (y > 0 && a.ids[p - W] == 1)
        || (y + 1 < H && a.ids[p + W] == 1)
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
    let a = archive();
    let fw = f.w as f32;
    let fh = f.h as f32;
    for y in (by.0 * fh) as usize..((by.1 * fh).ceil() as usize).min(f.h) {
        for x in (bx.0 * fw) as usize..((bx.1 * fw).ceil() as usize).min(f.w) {
            let uv = p.inv(((x as f32 + 0.5) / fw, (y as f32 + 0.5) / fh));
            if let Some(i) = cell(uv) {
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
fn graph(f: &mut PixelFb) {
    rect(f, (X0, Y0), (X1, Y1), inks().panel, 0.96);
    for j in 0..=4 {
        let y = py(25. * j as f32);
        line(f, (X0, y), (X1, y), inks().edge, 0.28);
    }
    for d in [0, 6, 13, 18, 20, 27] {
        line(f, (px(d), Y0), (px(d), Y1), inks().edge, 0.30);
    }
    let a = archive();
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
    graph(f);
    // This flag describes the gridded chart only. Place its indicator
    // beneath the time axis, separate from both published curves.
    for (d, day) in archive().daily.iter().enumerate() {
        if day.interpolated.contains(&true) {
            let x = px(d);
            let ink = inks().warm;
            line(f, (x - 0.008, Y1 + 0.015), (x, Y1 + 0.036), ink, 1.);
            line(f, (x + 0.008, Y1 + 0.015), (x, Y1 + 0.036), ink, 1.);
        }
    }
}
fn native(f: &mut PixelFb, c: Ctrl, cam: OrbitCamera) {
    let ps = [Plate::new(0, cam), Plate::new(1, cam)];
    cache::get_or_render(
        f,
        BackdropKey {
            tag: TAG,
            w: f.w as u16,
            h: f.h as u16,
            pal_hash: display::palette_hash(),
            params: holo::sig_hash(&[
                c.day as u64,
                u64::from(c.diff),
                u64::from(ps[0].0.sin_y.to_bits()),
                u64::from(ps[0].0.sin_p.to_bits()),
            ]),
        },
        cam.moving(),
        |f| backdrop(f, c, &ps),
    );
    for p in ps {
        let uv = pixel_uv(c.pixel);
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
        let (x, y) = xy(f, (x, py(archive().daily[c.day].report[i])));
        f.ring_aa(x, y, 4.1, k, 0.90, 2.5, 0.94, true);
        f.pixel_blip(x, y, k, inks().text, 1);
    }
}
fn current(st: &SceneState) -> Ctrl {
    Ctrl::read(st).resolved(st.tick)
}
fn labels(b: &mut Buffer, r: Rect, c: Ctrl) {
    let a = archive();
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
                "{year} / {}",
                if i == 1 && c.diff {
                    "CHART DIFF (PP)"
                } else if d.interpolated[i] {
                    "INTERPOLATED CHART"
                } else {
                    "NIC CHART"
                }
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
    let a = archive();
    if let Some((lat, lon)) = a.pos(c.pixel) {
        let (u, v) = (a.val(0, c.day, c.pixel), a.val(1, c.day, c.pixel));
        let change = a
            .change(c.day, c.pixel)
            .map_or_else(String::new, |v| format!(" / {v:+} PP"));
        format!("CELL {lat:.2}N {lon:.2}W / {} > {}{change}", pct(u), pct(v))
    } else {
        format!(
            "CELL {} / NO SUPERIOR CONCENTRATION",
            if a.ids[c.pixel] == 0 {
                "ON LAND"
            } else {
                "OTHER LAKE"
            }
        )
    }
}
fn compact(b: &mut Buffer, r: Rect, c: Ctrl) {
    let a = archive();
    let day = a.daily[c.day];
    let area = display::readout(
        b,
        r,
        &[
            &format!("SUPERIOR ICE / FEB {:02}", c.day + 1),
            &format!("2014 {:.1}%  2024 {:.1}%", day.report[0], day.report[1]),
            &format!("Lakewide {:+.1} pp", day.report[1] - day.report[0]),
            if day.interpolated[0] {
                "2014 MAP INTERPOLATED"
            } else {
                ""
            },
            &receipt(c),
            &format!("Feb 1-28 means {:.2}% / {:.2}%", a.mean[0], a.mean[1]),
            "NOAA GLERL / Published series independent of maps",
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
    let pose = Plate::new(0, cam).0;
    display::present(
        b,
        area,
        TAG,
        (c, pose.sin_y.to_bits(), pose.sin_p.to_bits()),
        |f| native(f, c, cam),
    );
    if let Some(r) = plot.summary {
        let day = archive().daily[c.day];
        let l = if day.interpolated[0] {
            "2014 / INTERP"
        } else {
            "2014"
        };
        let r_label = if c.diff { "CHANGE / pp" } else { "2024" };
        display::tag(b, area, [0.06, 0.096, 0.446], l, TEAL);
        display::tag(b, area, [0.56, 0.096, 0.946], r_label, AMBER);
        return compact(b, r, c);
    }
    let a = archive();
    let d = a.daily[c.day];
    display::header(
        b,
        r,
        &format!(
            "LAKE SUPERIOR ICE   /   FEB {:02}   /   {}   /   {}",
            c.day + 1,
            if c.diff {
                "2024 MINUS 2014"
            } else {
                "CONCENTRATION"
            },
            display::mode(c.tour)
        ),
        &format!(
            "LAKEWIDE   /   2014 {:.1}%   /   2024 {:.1}%   /   {:+.1} PP",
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
            "NOAA GLERL   /   FEB 1-28 LAKEWIDE MEANS   /   2014 {:.2}%   /   2024 {:.2}%",
            a.mean[0], a.mean[1]
        ),
    );
}
fn pick_norm((x, y): Point, cam: OrbitCamera) -> Option<Pick> {
    if (X0 - 0.014..=X1 + 0.014).contains(&x) && (Y0 - 0.020..=Y1 + 0.06).contains(&y) {
        let i = ((x - X0) / (X1 - X0) * (DAYS - 1) as f32)
            .round()
            .clamp(0., (DAYS - 1) as f32) as usize;
        return Some(Pick::Date(i));
    }
    cell(Plate::new(usize::from(x >= 0.5), cam).inv((x, y))).map(Pick::Cell)
}
pub(super) fn pick(hit: display::Hit, st: &SceneState) -> Option<Pick> {
    pick_norm(hit.point, st.camera)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn aligned_maps_and_separate_lakewide_series_are_retained() {
        let a = archive();
        assert_eq!(a.daily[17].report, [91.8, 2.6]);
        assert_eq!(a.daily[18].report, [90.9, 12.]);
        assert_eq!(a.daily[19].report, [82.8, 4.2]);
        assert_eq!(a.daily[26].interpolated, [true, false]);
        assert_eq!(a.daily.iter().filter(|d| d.interpolated[0]).count(), 1);
        assert!((a.mean[0] - 89.82).abs() < 0.01 && (a.mean[1] - 3.08).abs() < 0.01);
        assert_eq!(a.val(1, PEAK - 1, a.pick), Some(0));
        assert_eq!(a.val(1, PEAK, a.pick), Some(90));
        assert!(a.pos(a.pick).is_some());
        assert!(a.val(0, PEAK, 0).is_none());
    }

    #[test]
    fn keyboard_sites_cycle_through_matching_cells_and_only_compare_pairs() {
        let a = archive();
        let mut c = Ctrl::default();
        let sites = a.sites();
        assert!(sites.windows(2).all(|p| p[0] % W < p[1] % W));
        for i in 0..sites.len() {
            assert_eq!(c.pixel, sites[(2 + i) % sites.len()]);
            for d in 0..DAYS {
                assert!(a.change(d, c.pixel).is_some());
            }
            c.action(WidgetOp::Tab(1), 0);
        }
        assert_eq!(c.pixel, a.pick);
        assert_eq!(a.change(PEAK, 0), None);
    }
    #[test]
    fn map_and_timeline_pick_invert_after_actual_orbit() {
        let mut cam = OrbitCamera::default();
        for (dx, dy) in [(0, 0), (9, 5), (-37, -19)] {
            cam.drag(dx, dy);
            for k in 0..2 {
                let p = archive().pick;
                assert_eq!(
                    pick_norm(Plate::new(k, cam).point(pixel_uv(p), 0.), cam),
                    Some(Pick::Cell(p))
                );
            }
            for d in 0..DAYS {
                assert_eq!(
                    pick_norm((px(d), (Y1 + Y0) * 0.5), cam),
                    Some(Pick::Date(d))
                );
            }
        }
        let mut c = Ctrl::default();
        c.action(WidgetOp::Item(1), 0);
        assert_eq!(c.day, 19);
        c.action(WidgetOp::Tour, 5);
        assert_eq!(c.resolved(95).day, 22);
        c.action(WidgetOp::Verb, 95);
        assert_eq!(c.resolved(300).day, PEAK);
    }
}
