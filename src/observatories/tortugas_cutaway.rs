//! NOAA NGS March 2015 classified topobathymetric returns, Garden Key.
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
use std::sync::OnceLock;

use super::display::{self, inks, label as at, line, px, quad, rect, rgb};
pub(super) const BANDS: (u16, u16) = (3, 1);
pub(super) const KEYS: crate::keymap::WidgetKeys =
    super::keys("East", "North", "Water", "Sites", Some("Axis"));
pub(super) const SOURCES: &[&str] = &[
    "NOAA NGS / GARDEN KEY / MARCH 2015 CLASSIFIED TOPOBATHY",
    URL,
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
const X0: usize = 310050;
const Y0: usize = 2724900;
const FIX: [&[u8]; 3] = [
    include_bytes!("../providers/fixtures/tortugas_cutaway/cloud-2.z"),
    include_bytes!("../providers/fixtures/tortugas_cutaway/cloud-26.z"),
    include_bytes!("../providers/fixtures/tortugas_cutaway/cloud-27.z"),
];
const STATS: &[u8] = include_bytes!("../providers/fixtures/tortugas_cutaway/surface-stats.z");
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
const MAX: f32 = 4.;
const PICKS: [Cell; 3] = [Cell(24, 34), Cell(32, 34), Cell(48, 34)];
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
fn asset() -> &'static Asset {
    static ASSET: OnceLock<Asset> = OnceLock::new();
    ASSET.get_or_init(|| {
        let b = crate::asset_codec::inflate_zlib(STATS);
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
        let clouds = FIX.map(|s| {
            let b = crate::asset_codec::inflate_zlib(s);
            assert_eq!(b.len() % 6, 0);
            b.as_chunks::<6>()
                .0
                .iter()
                .map(|r| {
                    (
                        f32::from(i16_at(r, 0)) * 0.1,
                        f32::from(i16_at(r, 2)) * 0.1,
                        f32::from(i16_at(r, 4)) * 0.01,
                    )
                })
                .collect()
        });
        Asset { stats, clouds }
    })
}
fn supported(c: Cell, k: usize) -> Option<Reading> {
    reading(c, k).filter(|r| r.n >= 5)
}
fn height(c: Ctrl, cell: Cell) -> f32 {
    (0..if c.water { 3 } else { 2 })
        .filter_map(|k| supported(cell, k))
        .map(|r| r.center)
        .fold(-8.8, f32::max)
}
fn reading(c: Cell, k: usize) -> Option<Reading> {
    let d = asset().stats[k * N + c.index()];
    (d.n > 0).then_some(d)
}
#[derive(Clone, Copy, Debug, Eq, PartialEq, Hash)]
pub(crate) struct Ctrl {
    cell: Cell,
    water: bool,
    north: bool,
    tour: Option<u64>,
}
impl Default for Ctrl {
    fn default() -> Self {
        Self {
            cell: PICKS[0],
            water: true,
            north: false,
            tour: None,
        }
    }
}
impl Ctrl {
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
            brief(self.cell, 2)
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
                let next = PICKS
                    .iter()
                    .position(|&p| p == c.cell)
                    .map_or(0, |j| (j + 1) % PICKS.len());
                self.set(PICKS[next], tick);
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
fn ty(z: f32) -> f32 {
    YT + (YB - YT) * (1. - (z.clamp(MIN, MAX) - MIN) / (MAX - MIN))
}
fn world_square(c: Cell) -> [P; 4] {
    let (x, y) = (c.0 as f32 * 10., c.1 as f32 * 10.);
    [(x, y), (x + 10., y), (x + 10., y + 10.), (x, y + 10.)]
}
fn relief(f: &mut PixelFb, p: Stage) {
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
            let support = supported(cell, 0)
                .map(|v| (0, v))
                .or_else(|| supported(cell, 1).map(|v| (1, v)));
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
fn point_cloud(f: &mut PixelFb, p: Stage, water: bool) {
    let mut dots = Vec::new();
    for (k, cloud) in asset()
        .clouds
        .iter()
        .take(if water { 3 } else { 2 })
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
fn backdrop(f: &mut PixelFb, p: Stage, water: bool) {
    f.fill_bg(color_rgb(theme::pal().night_bg));
    let edge = color_rgb(theme::pal().edge);
    line(f, (0.029, 0.086), (0.975, 0.086), edge, 0.83);
    line(f, (0.506, 0.124), (0.506, 0.946), edge, 0.71);
    line(f, (0.029, 0.946), (0.975, 0.946), edge, 0.62);
    relief(f, p);
    point_cloud(f, p, water);
    rect(f, (XL, YT), (XR, ty(0.)), inks().wall, 0.56);
    rect(f, (XL, ty(0.)), (XR, YB), inks().wall, 0.69);
    for z in [-8., -6., -4., -2., 0., 2., 4.] {
        line(
            f,
            (XL, ty(z)),
            (XR, ty(z)),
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
        let now = supported(c.along(x), k);
        if let (Some(a), Some(b)) = (prev, now) {
            let a: Reading = a;
            quad(
                f,
                [
                    (tx(x - 1), ty(a.lo)),
                    (tx(x), ty(b.lo)),
                    (tx(x), ty(b.hi)),
                    (tx(x - 1), ty(a.hi)),
                ],
                ink,
                0.22,
            );
            line(
                f,
                (tx(x - 1), ty(a.center)),
                (tx(x), ty(b.center)),
                ink,
                0.89,
            );
        }
        if let Some(r) = now {
            let (u, v) = px(f, (tx(x), ty(r.center)));
            f.fill_rect_over(u as usize, v as usize, 2, 2, ink, 0.83);
        }
        prev = now;
    }
    if let Some(r) = supported(c.cell, k) {
        let (u, v) = px(f, (tx(c.offset()), ty(r.center)));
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
            ]),
        },
        moving,
        |f| backdrop(f, p, c.water),
    );
    section(f, c);
    map_cursor(f, p, c);
}
fn labels(b: &mut Buffer, r: Rect, c: Ctrl) {
    at(
        b,
        r,
        (0.034, 0.026),
        "GARDEN KEY / NOAA CLASSIFIED RETURNS",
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
    for z in [-8, -4, 0, 4] {
        at(b, r, (0.518, ty(z as f32)), &z.to_string(), rgb(inks().dim));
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
fn brief(c: Cell, k: usize) -> String {
    reading(c, k).map_or("NO DATA".into(), |r| {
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
fn coordinates(c: Cell) -> String {
    format!("E{} N{}", X0 + 10 * c.0 + 5, Y0 + 10 * c.1 + 5)
}
fn compact(b: &mut Buffer, r: Rect, c: Ctrl) {
    let a = display::readout(
        b,
        r,
        &[
            &format!("GARDEN KEY / {} CUT", c.axis()),
            &format!("Bottom {}", brief(c.cell, 1)),
            &format!("Ground {}", brief(c.cell, 0)),
            &format!("Water  {}", c.water_label()),
            &format!("UTM 17N / {} / 2015", coordinates(c.cell)),
            "NAVD88 elevation / Not a nautical chart",
        ],
    );
    let k = usize::from(supported(c.cell, 0).is_none());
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
        |i| supported(c.along(i), k).map(|r| r.center),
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
            "TORTUGAS LIDAR   /   NOAA NGS 2015   /   UTM 17N {}   /   {}",
            coordinates(c.cell),
            display::mode(c.tour)
        ),
        &format!(
            "BOTTOM {}   /   GROUND {}",
            brief(c.cell, 1),
            brief(c.cell, 0)
        ),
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
    #[test]
    fn exact_counts_and_distinct_classes() {
        let n = [2342254, 9025018, 22845];
        for (k, want) in n.into_iter().enumerate() {
            let got = asset().stats[k * N..(k + 1) * N]
                .iter()
                .map(|r| u32::from(r.n))
                .sum::<u32>();
            assert_eq!(got, want);
            assert!(
                asset().clouds[k]
                    .iter()
                    .all(|&(x, y, z)| (0.0..600.).contains(&x)
                        && (0.0..600.).contains(&y)
                        && z.is_finite())
            );
        }
        assert!(reading(PICKS[0], 1).is_some());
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
                    supported(cell, k).is_some(),
                    asset().stats[k * N + i].n >= 5
                );
            }
        }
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
