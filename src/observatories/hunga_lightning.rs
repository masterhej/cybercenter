//! Van Eaton et al. Hunga 2022 detections. Five-minute position bins keep
//! optical and ground-based radio catalogues separate; outlines are timed stereo retrievals.
use crate::{
    holo::{
        self,
        cache::{self, BackdropKey},
        color_rgb,
        fb::PixelFb,
        stage25d::{OrthoCam25, lerp_rgb},
    },
    input::OrbitCamera,
    keymap::WidgetOp,
    scenes::SceneState,
    theme::{self, MUTED, fg},
};
use ratatui::{buffer::Buffer, layout::Rect};
use std::sync::OnceLock;

use super::display::{self, inks, label as at, line, px as pixels, quad, rgb};
pub(super) const BANDS: (u16, u16) = (3, 1);
pub(super) const KEYS: crate::keymap::WidgetKeys =
    super::keys("Hour", "5 min", "Outline", "Highlights", Some("Cell"));
pub(super) const SOURCES: &[&str] = &[
    "VAN EATON ET AL. / HUNGA 15 JAN 2022 / TWO LIGHTNING CATALOGS",
    URL,
    "Counted positions are sensor detections, not total lightning. Violet is a timed stereo outline.",
];

impl Ctrl {
    pub(super) fn is_3d(self) -> bool {
        true
    }
}

const URL: &str = "https://doi.org/10.5281/zenodo.7379584";
const TAG: u16 = Ctrl::TAG;
const N: usize = 132;
const G: usize = 50;
const HALF: f32 = 500.;
const HIGHLIGHTS: [usize; 3] = [1, 9, 117];
const CENTER: [f32; 2] = [0.245, 0.755];
const CY: f32 = 0.349;
const SX: f32 = 0.174;
const SY: f32 = 0.247;
const TX0: f32 = 0.078;
const TX1: f32 = 0.949;
const TY0: f32 = 0.697;
const TY1: f32 = 0.891;
type Point = (f32, f32);
type Ink = [u8; 3];

struct Frame {
    mapped: [u32; 2],
    outside: [u32; 2],
    published: [Option<u32>; 2],
    height: Option<(&'static str, f32, Option<f32>, bool)>,
    outline: Option<&'static str>,
}
struct Archive {
    frames: Vec<Frame>,
    peaks: [usize; 2],
    grids: Vec<u16>,
    outlines: Vec<Vec<Point>>,
    land: Vec<Vec<Point>>,
}
impl Archive {
    fn count(&self, t: usize, k: usize, cell: Option<usize>) -> u32 {
        match cell {
            Some(i) => u32::from(self.grid(t, k)[i]),
            None => self.frames[t].mapped[k] + self.frames[t].outside[k],
        }
    }
    fn grid(&self, t: usize, k: usize) -> &[u16] {
        let a = (t * 2 + k) * G * G;
        &self.grids[a..a + G * G]
    }
}
fn parse_ring(s: &str) -> Vec<Point> {
    s.split_ascii_whitespace()
        .map(|p| {
            let (x, y) = p.split_once(':').unwrap();
            (x.parse().unwrap(), y.parse().unwrap())
        })
        .collect()
}
fn archive() -> &'static Archive {
    static A: OnceLock<Archive> = OnceLock::new();
    A.get_or_init(|| {
        let bytes = crate::asset_codec::inflate_zlib(include_bytes!(concat!(
            env!("WORLDDATA_FIXTURES_DIR"),
            "/hunga_lightning/grid.z"
        )));
        assert_eq!(bytes.len(), N * G * G * 4);
        let grids: Vec<u16> = bytes
            .as_chunks::<2>()
            .0
            .iter()
            .copied()
            .map(u16::from_le_bytes)
            .collect();
        let frames: Vec<_> = archive_labels!("hunga_lightning/counts.csv")
            .lines()
            .enumerate()
            .map(|(i, l)| {
                let x: Vec<_> = l.split(',').collect();
                assert_eq!(x.len(), 12);
                assert_eq!(x[0].parse::<usize>().unwrap(), i);
                Frame {
                    mapped: [x[1].parse().unwrap(), x[2].parse().unwrap()],
                    published: [x[3].parse().ok(), x[4].parse().ok()],
                    outside: [x[5].parse().unwrap(), x[6].parse().unwrap()],
                    height: (!x[7].is_empty()).then(|| {
                        (
                            x[7],
                            x[8].parse().unwrap(),
                            x[9].parse().ok(),
                            x[10] == "interp",
                        )
                    }),
                    outline: (!x[11].is_empty()).then_some(x[11]),
                }
            })
            .collect();
        assert_eq!(frames.len(), N);
        let mut outlines = vec![Vec::new(); N];
        for l in archive_text!("hunga_lightning/outlines.csv").lines() {
            let (i, data) = l.split_once(',').unwrap();
            outlines[i.parse::<usize>().unwrap()] = parse_ring(data);
        }
        let land = archive_text!("hunga_lightning/land.csv")
            .lines()
            .map(|l| parse_ring(l.split_once(',').unwrap().1))
            .collect();
        // Keep each catalogue's busiest 20 km square fixed in space
        // across time. A per-frame maximum would mix different locations.
        let mut totals = [[0u32; G * G]; 2];
        for (i, grid) in grids.as_chunks::<{ G * G }>().0.iter().enumerate() {
            for (v, &n) in totals[i % 2].iter_mut().zip(grid) {
                *v += u32::from(n);
            }
        }
        let peaks = totals.map(|row| row.iter().enumerate().max_by_key(|(_, n)| **n).unwrap().0);
        Archive {
            frames,
            peaks,
            grids,
            outlines,
            land,
        }
    })
}
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) enum Pick {
    Time(usize),
    Cell(usize),
}
#[derive(Clone, Copy, Debug, Eq, PartialEq, Hash)]
pub(crate) struct Ctrl {
    time: usize,
    cell: Option<usize>,
    outline: bool,
    tour: Option<u64>,
}
impl Default for Ctrl {
    fn default() -> Self {
        Self {
            time: HIGHLIGHTS[1],
            cell: None,
            outline: true,
            tour: None,
        }
    }
}
impl Ctrl {
    fn resolved(mut self, tick: u64) -> Self {
        if let Some(t) = self.tour {
            self.time = (self.time + ((tick.saturating_sub(t) / 30) % N as u64) as usize) % N;
        }
        self
    }
    pub(super) fn set(&mut self, p: Pick, tick: u64) {
        *self = self.resolved(tick);
        self.tour = None;
        match p {
            Pick::Time(t) => self.time = t,
            Pick::Cell(c) => self.cell = (self.cell != Some(c)).then_some(c),
        }
    }
    pub(super) fn action(&mut self, op: WidgetOp, tick: u64) {
        let c = self.resolved(tick);
        match op {
            WidgetOp::Tab(d) => self.set(
                Pick::Time(c.time.saturating_add_signed(isize::from(d) * 12).min(N - 1)),
                tick,
            ),
            WidgetOp::Item(d) => self.set(
                Pick::Time(c.time.saturating_add_signed(d.into()).min(N - 1)),
                tick,
            ),
            WidgetOp::Zoom(d) => {
                let [radio, optical] = archive().peaks;
                let cells = [None, Some(radio), Some(optical)];
                *self = c;
                self.tour = None;
                let i = cells.iter().position(|&v| v == c.cell).unwrap_or(0);
                self.cell = cells[(i as isize + isize::from(d)).rem_euclid(3) as usize];
            }
            WidgetOp::View => {
                *self = c;
                self.outline = !self.outline;
                self.tour = None;
            }
            WidgetOp::Verb => {
                let i = HIGHLIGHTS
                    .iter()
                    .position(|&x| x == c.time)
                    .map_or(0, |i| (i + 1) % 3);
                self.set(Pick::Time(HIGHLIGHTS[i]), tick);
            }
            WidgetOp::Tour => {
                *self = c;
                self.tour = self.tour.is_none().then_some(tick);
            }
            _ => {}
        }
    }
}
#[derive(Clone, Copy)]
struct Table(OrthoCam25);
impl Table {
    fn new(k: usize, c: OrbitCamera) -> Self {
        let yaw = -0.13 + (c.yaw_off * 0.42).clamp(-0.30, 0.38);
        let pitch = (0.90 + c.pitch_off * 0.36).clamp(0.72, 1.01);
        Self(display::camera(yaw, pitch, CENTER[k], CY, 1., 8.))
    }
    fn point(self, (x, y): Point, h: f32) -> Point {
        let c = self.0;
        let ((a, b), _, _) = c.project((x / HALF, h, -y / HALF));
        (c.cx + SX * (a - c.cx), c.cy + SY * (b - c.cy))
    }
    fn inv(self, (x, y): Point) -> Point {
        let c = self.0;
        let (a, b) = ((x - c.cx) / SX, (y - c.cy) / SY);
        let z = b * c.persp_d / (c.persp_d * c.sin_p + b * c.cos_p);
        let u = a * (1. - z * c.cos_p / c.persp_d);
        (
            HALF * (u * c.cos_y + z * c.sin_y),
            HALF * (u * c.sin_y - z * c.cos_y),
        )
    }
}
fn screen_rect(f: &mut PixelFb, (a, b): Point, (x, y): Point, ink: Ink, alpha: f32) {
    quad(f, [(a, b), (x, b), (x, y), (a, y)], ink, alpha);
}
fn corner(i: usize) -> (f32, f32) {
    let step = 2. * HALF / G as f32;
    ((i % G) as f32 * step - HALF, HALF - (i / G) as f32 * step)
}
fn square(i: usize) -> [Point; 4] {
    let (x, y) = corner(i);
    [(x, y), (x + 20., y), (x + 20., y - 20.), (x, y - 20.)]
}
fn region(f: &mut PixelFb, t: Table, r: &[Point], ink: Ink, alpha: f32) {
    let p: Vec<_> = r.iter().map(|&p| pixels(f, t.point(p, 0.004))).collect();
    f.fill_poly_even_odd(&[p.as_slice()], 0, f.h, |f, y, x0, x1| {
        f.blend_span_u8(y, x0, x1, ink, (alpha * 255.) as u32);
    });
}
fn poly_edge(f: &mut PixelFb, t: Table, r: &[Point], ink: Ink, alpha: f32) {
    for p in r.windows(2) {
        line(f, t.point(p[0], 0.008), t.point(p[1], 0.008), ink, alpha);
    }
}
fn table_back(f: &mut PixelFb, t: Table, ink: Ink) {
    let q = [(-HALF, HALF), (HALF, HALF), (HALF, -HALF), (-HALF, -HALF)];
    quad(f, q.map(|p| t.point(p, 0.)), ink, 0.147);
    for j in [1, 2, 3] {
        let a = q[j - 1];
        let b = q[j];
        quad(
            f,
            [
                t.point(a, 0.),
                t.point(b, 0.),
                t.point(b, -0.076),
                t.point(a, -0.076),
            ],
            ink,
            0.29,
        );
        line(f, t.point(a, 0.), t.point(b, 0.), ink, 0.63);
    }
    for i in [-400, -300, -200, -100, 0, 100, 200, 300, 400] {
        let n = i as f32;
        line(
            f,
            t.point((n, -HALF), 0.),
            t.point((n, HALF), 0.),
            ink,
            0.42,
        );
        line(
            f,
            t.point((-HALF, n), 0.),
            t.point((HALF, n), 0.),
            ink,
            0.42,
        );
    }
    for (r, c) in [
        (100., ink),
        (250., lerp_rgb(ink, inks().cool, 0.35)),
        (300., ink),
    ] {
        for j in 0..90 {
            if j % 5 == 4 {
                continue;
            }
            let p = |i| {
                let (s, c) = (i as f32 * std::f32::consts::TAU / 90.).sin_cos();
                t.point((r * c, r * s), 0.)
            };
            line(f, p(j), p(j + 1), c, if r == 100. { 0.32 } else { 0.45 });
        }
    }
    for l in &archive().land {
        region(f, t, l, ink, 0.77);
        poly_edge(f, t, l, ink, 0.87);
    }
}
fn tx(i: usize) -> f32 {
    TX0 + (TX1 - TX0) * i as f32 / N as f32
}
fn ty(n: u32) -> f32 {
    TY1 - (TY1 - TY0) * (n as f32).ln_1p() / 13000_f32.ln_1p()
}
fn backdrop(f: &mut PixelFb, t: &[Table; 2], cell: Option<usize>) {
    let p = theme::pal();
    let ink = lerp_rgb(color_rgb(p.edge), inks().cool, 0.25);
    f.fill_bg(color_rgb(p.night_bg));
    for plate in t {
        table_back(f, *plate, ink);
    }
    screen_rect(f, (0.034, 0.65), (0.974, 0.955), ink, 0.11);
    for k in [0, 1, 10, 100, 1000, 10000] {
        let y = ty(k);
        line(f, (TX0, y), (TX1, y), ink, 0.29);
    }
    for i in [0, 22, 46, 70, 94, 118, 132] {
        line(f, (tx(i), TY0), (tx(i), TY1), ink, 0.31);
    }
    for (k, c) in [inks().warm, inks().cool].into_iter().enumerate() {
        for i in 0..N {
            let n = archive().count(i, k, cell);
            if n != 0 {
                let y = ty(n);
                screen_rect(
                    f,
                    (tx(i), y),
                    (tx(i + 1) - 0.001, TY1),
                    c,
                    if k == 0 { 0.22 } else { 0.60 },
                );
                line(f, (tx(i), y), (tx(i + 1) - 0.001, y), c, 0.72);
            }
        }
    }
}

fn native(f: &mut PixelFb, c: Ctrl, cam: OrbitCamera) {
    let t = [Table::new(0, cam), Table::new(1, cam)];
    cache::get_or_render(
        f,
        BackdropKey {
            tag: TAG,
            w: f.w as u16,
            h: f.h as u16,
            pal_hash: display::palette_hash(),
            params: holo::sig_hash(&[
                u64::from(t[0].0.sin_y.to_bits()),
                u64::from(t[0].0.sin_p.to_bits()),
                c.cell.unwrap_or(G * G) as u64,
            ]),
        },
        cam.moving(),
        |f| backdrop(f, &t, c.cell),
    );
    draw_maps(f, c, t);
    let a = archive();
    let x = tx(c.time);
    let x2 = tx(c.time + 1);
    screen_rect(f, (x, TY0), (x2, TY1), inks().text, 0.27);
    line(
        f,
        ((x + x2) / 2., TY0),
        ((x + x2) / 2., TY1),
        inks().text,
        0.76,
    );
    for (k, col) in [inks().warm, inks().cool].into_iter().enumerate() {
        let n = a.count(c.time, k, c.cell);
        let (x, y) = pixels(f, ((x + x2) / 2., ty(n)));
        f.pixel_blip(x, y, col, inks().text, 1);
    }
}
fn draw_maps(f: &mut PixelFb, c: Ctrl, t: [Table; 2]) {
    let a = archive();
    for (k, color) in [inks().warm, inks().cool].into_iter().enumerate() {
        let p = t[k];
        let outline = &a.outlines[c.time];
        if c.outline && !outline.is_empty() {
            region(f, p, outline, inks().violet, 0.15);
        }
        detections(f, p, color, a.grid(c.time, k));
        if c.outline && !outline.is_empty() {
            poly_edge(f, p, outline, inks().violet, 0.78);
        }
        let (x, y) = pixels(f, p.point((0., 0.), 0.021));
        f.ring_aa(x, y, 4.7, inks().text, 0.83, 2.88, 0.93, true);
        f.pixel_blip(x, y, color, inks().text, 1);
        if let Some(i) = c.cell {
            let q = square(i).map(|q| p.point(q, 0.028));
            for j in 0..4 {
                line(f, q[j], q[(j + 1) % 4], inks().text, 0.93);
            }
        }
    }
}
fn detections(f: &mut PixelFb, p: Table, color: Ink, counts: &[u16]) {
    // Shared log intensity across the two sensors; no smoothing across empty cells.
    for (i, &n) in counts.iter().enumerate() {
        if n == 0 {
            continue;
        }
        let weight = (f32::from(n).ln_1p() / 800_f32.ln_1p()).clamp(0., 1.);
        let ink = lerp_rgb(color, inks().text, 0.57 * weight);
        let q = square(i);
        quad(f, q.map(|q| p.point(q, 0.012)), ink, 0.34 + 0.62 * weight);
        if n >= 16 {
            line(
                f,
                p.point(q[0], 0.017),
                p.point(q[1], 0.017),
                ink,
                0.38 + 0.5 * weight,
            );
        }
    }
}
fn times(t: usize) -> (usize, usize) {
    let minute = 250 + t * 5;
    (minute / 60, minute % 60)
}
fn hm(t: usize) -> String {
    let (h, m) = times(t);
    format!("{h:02}:{m:02}")
}
fn labels(b: &mut Buffer, r: Rect, c: Ctrl) {
    at(
        b,
        r,
        (0.078, 0.055),
        "GROUND RADIO CATALOG",
        rgb(inks().warm),
    );
    at(
        b,
        r,
        (0.577, 0.055),
        "GOES-17 OPTICAL GLM",
        rgb(inks().cool),
    );
    at(
        b,
        r,
        (0.078, 0.602),
        "20 KM CELLS / COMMON LOG SCALE",
        fg(MUTED),
    );
    at(b, r, (0.577, 0.602), &outline(c), rgb(inks().violet));
    at(
        b,
        r,
        (0.084, 0.651),
        if c.cell.is_some() {
            "SELECTED CELL / 5-MIN LOG(1+COUNT)"
        } else {
            "ALL POSITIONS / 5-MIN LOG(1+COUNT)"
        },
        fg(MUTED),
    );
    at(b, r, (0.041, ty(10000)), "10k", fg(MUTED));
    at(b, r, (0.043, ty(100)), "100", fg(MUTED));
    at(b, r, (0.035, TY1 - 0.013), "0", fg(MUTED));
    for i in [0, 22, 46, 70, 94, 118, 132] {
        at(b, r, (tx(i) - 0.018, 0.946), &hm(i), fg(MUTED));
    }
    if a_frame(c).mapped[1] == 0 {
        at(b, r, (0.573, 0.102), "NO GLM DETECTIONS IN BIN", fg(MUTED));
    }
}
fn a_frame(c: Ctrl) -> &'static Frame {
    &archive().frames[c.time]
}
fn outline(c: Ctrl) -> String {
    if !c.outline {
        return "STEREO OVERLAY HIDDEN".into();
    }
    a_frame(c).outline.map_or("NO OUTLINE IN BIN".into(), |h| {
        format!("STEREO OUTLINE {}:{}", &h[..2], &h[2..])
    })
}
fn height(c: Ctrl) -> String {
    a_frame(c)
        .height
        .map_or("NO HEIGHT IN BIN".into(), |(hm, n, sig, interp)| {
            let sigma = sig.map_or("".into(), |s| format!(" +/-{s:.1}"));
            format!(
                "{hm} TOP {n:.1}{sigma} KM ASL{}",
                if interp { " INTERP" } else { "" }
            )
        })
}
fn location(c: Ctrl) -> String {
    let Some(i) = c.cell else {
        return "ALL CELLS".into();
    };
    let (x, y) = corner(i);
    let name = match archive().peaks {
        [r, _] if i == r => "RADIO PEAK",
        [_, g] if i == g => "GLM PEAK",
        _ => "CELL",
    };
    format!("{name} {:+.0}E {:+.0}N KM", x + 10., y - 10.)
}
fn notice(c: Ctrl) -> String {
    let a = archive();
    let n = a.count(c.time, 1, None);
    if let Some(table) = a_frame(c).published[1].filter(|&t| t != n) {
        format!("ALL GLM   /   {n} POSITIONS   /   RATES TABLE {table}   /   PLOTS USE TIMESTAMPS")
    } else if c.cell.is_some() {
        format!(
            "ALL POSITIONS   /   RADIO {}   /   GLM {n}   /   SELECT CELL AGAIN TO CLEAR",
            a.count(c.time, 0, None)
        )
    } else {
        "COUNTS ARE SENSOR DETECTIONS   /   EACH BIN COVERS FIVE MINUTES".into()
    }
}
fn compact(b: &mut Buffer, r: Rect, c: Ctrl) {
    let a = archive();
    let area = display::readout(
        b,
        r,
        &[
            &format!("HUNGA {}-{} UTC", hm(c.time), hm(c.time + 1)),
            &format!(
                "Radio {} / GLM {}",
                a.count(c.time, 0, c.cell),
                a.count(c.time, 1, c.cell)
            ),
            &location(c),
            &height(c),
            &outline(c),
            "15 JAN 2022 / Van Eaton et al.",
            &notice(c),
        ],
    );
    let h = if area.height >= 8 {
        area.height / 2
    } else {
        area.height
    };
    for (k, name) in ["Radio", "GLM optical"].into_iter().enumerate() {
        let y = k as u16 * h;
        let rect = Rect::new(area.x, area.y + y, area.width, h.min(area.height - y));
        display::plot(b, rect, &format!("{name} / 5 min"), N, c.time, |i| {
            Some(a.count(i, k, c.cell) as f32)
        });
    }
}
pub(super) fn render(b: &mut Buffer, r: Rect, st: &SceneState) {
    let c = Ctrl::read(st).resolved(st.tick);
    let Some(plot) = Ctrl::canvas(r, st) else {
        return compact(b, r, c);
    };
    let area = plot.area;
    let t = Table::new(0, st.camera).0;
    display::present(
        b,
        area,
        TAG,
        (c, t.sin_y.to_bits(), t.sin_p.to_bits()),
        |f| native(f, c, st.camera),
    );
    if let Some(r) = plot.summary {
        return compact(b, r, c);
    }
    let a = archive();
    display::header(
        b,
        r,
        &format!(
            "HUNGA LIGHTNING   /   15 JAN 2022   /   {}-{} UTC   /   {}",
            hm(c.time),
            hm(c.time + 1),
            display::mode(c.tour)
        ),
        &format!(
            "{}   /   RADIO {}   /   GLM {} POSITIONS",
            location(c),
            a.count(c.time, 0, c.cell),
            a.count(c.time, 1, c.cell)
        ),
        &format!("{}   /   VAN EATON ET AL.", height(c)),
    );
    labels(b, area, c);
    display::footer(b, r, &notice(c));
}
fn pick_norm(x: f32, y: f32, cam: OrbitCamera) -> Option<Pick> {
    if (TX0..TX1).contains(&x) && (TY0..=0.949).contains(&y) {
        return Some(Pick::Time((((x - TX0) / (TX1 - TX0)) * N as f32) as usize));
    }
    let (e, n) = Table::new(usize::from(x >= 0.5), cam).inv((x, y));
    if !(-HALF..HALF).contains(&e) || !(-HALF..HALF).contains(&n) {
        return None;
    }
    let i = ((e + HALF) / 20.) as usize;
    let j = ((HALF - n) / 20.) as usize;
    (i < G && j < G).then_some(Pick::Cell(j * G + i))
}
pub(super) fn pick(hit: display::Hit, st: &SceneState) -> Option<Pick> {
    let (x, y) = hit.point;
    pick_norm(x, y, st.camera)
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn independent_counts_outlines_and_heights() {
        let a = archive();
        let c = Ctrl::default();
        assert_eq!(c.time, 9);
        let r = a_frame(c);
        assert_eq!(r.mapped, [12190, 0]);
        assert_eq!(r.outline, Some("0457"));
        assert_eq!(r.height, Some(("04:57", 53.6, Some(0.5), false)));
        let earliest = &a.frames[1];
        assert_eq!(earliest.mapped, [1563, 16]);
        assert_eq!(earliest.published, [Some(1563), Some(18)]);
        assert_eq!(a.frames[117].mapped[1], 21);
        for (i, r) in a.frames.iter().enumerate() {
            assert_eq!(r.published[0], Some(r.mapped[0] + r.outside[0]));
            for k in 0..2 {
                assert_eq!(
                    a.grid(i, k).iter().map(|&n| u32::from(n)).sum::<u32>(),
                    r.mapped[k]
                );
            }
            assert_eq!(r.outline.is_some(), !a.outlines[i].is_empty());
        }
    }
    #[test]
    fn peak_cells_hold_fixed_over_time_and_discrepancies_survive_filtering() {
        let a = archive();
        let mut c = Ctrl::default();
        c.set(Pick::Time(1), 0);
        for (k, sum) in [11483, 172].into_iter().enumerate() {
            c.action(WidgetOp::Zoom(1), 0);
            assert_eq!(c.cell, Some(a.peaks[k]));
            assert_eq!((0..N).map(|t| a.count(t, k, c.cell)).sum::<u32>(), sum);
            assert!(notice(c).contains("RATES TABLE 18"));
        }
        c.action(WidgetOp::Zoom(1), 0);
        assert!(c.cell.is_none());
        c.set(Pick::Cell(7), 0);
        c.set(Pick::Cell(7), 0);
        assert!(c.cell.is_none());
    }
    #[test]
    fn panes_pick_same_cell_after_orbit_tour_stops_on_selection() {
        let mut cam = OrbitCamera::default();
        let i = G * 23 + 32;
        let (x, y) = corner(i);
        for _ in 0..4 {
            cam.drag(12, 3);
            for k in 0..2 {
                let p = Table::new(k, cam).point((x + 10., y - 10.), 0.);
                assert_eq!(pick_norm(p.0, p.1, cam), Some(Pick::Cell(i)));
            }
        }
        let mut c = Ctrl::default();
        c.action(WidgetOp::Tour, 6);
        assert_eq!(c.resolved(66).time, 11);
        c.set(Pick::Cell(i), 66);
        assert_eq!(c.resolved(300).time, 11);
    }
}
