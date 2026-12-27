//! Western U.S. station snow pillows and depth sensors; static 3DEP terrain context.
use crate::{
    asset_codec::{inflate_zlib, inflate_zlib_str},
    holo::{
        self,
        cache::{self, BackdropKey},
        color_rgb,
        fb::PixelFb,
        stage25d,
    },
    input::OrbitCamera,
    keymap::WidgetOp,
    palette::Palette,
    scenes::SceneState,
    theme::{self, bold, fg, row, write},
};
use ratatui::{buffer::Buffer, layout::Rect, style::Style};
use sgp4::chrono::{Datelike, NaiveDate};
use stage25d::{Box3D, StageBox25, lerp_rgb as mix, scale_rgb};
use std::sync::OnceLock;

#[allow(dead_code)] // Station link for the scene host.
pub(crate) const URL: &str =
    "https://www.nrcs.usda.gov/resources/data-and-reports/report-generator";
const TAG: u16 = 1015;
const DAYS: usize = 365;
const ANCHOR: usize = 182;
const MONTHS: [usize; 12] = [0, 31, 61, 92, 123, 151, 182, 212, 243, 273, 304, 335];
const N: usize = 96;
const DEM: &[u8] = include_bytes!(concat!(
    env!("WORLDDATA_COMPRESSED_DIR"),
    "/sierra-3dep-96.i16le.zlib"
));
const ARCHIVE: &[u8] = include_bytes!(concat!(
    env!("WORLDDATA_COMPRESSED_DIR"),
    "/sierra-snotel-daily.csv.zlib"
));
const COUNT: usize = 4;
type Pt = (f32, f32);
type World = (f32, f32, f32);
type Ink = [u8; 3];

struct Site {
    id: &'static str,
    name: &'static str,
    short: &'static str,
    alt_ft: u16,
    lon: f64,
    lat: f64,
}
struct Area {
    west: f64,
    north: f64,
    span: f64,
    limits: [f32; 2],
    sites: [Site; COUNT],
}

include!(concat!(
    env!("WORLDDATA_FIXTURES_DIR"),
    "/sierra_snow/stations.rs"
));

type Measure = [Option<f32>; 2];
type Archive = [[[Measure; DAYS]; 2]; COUNT];
fn reading(field: &str) -> Option<f32> {
    (!field.is_empty()).then(|| {
        let v: f32 = field.parse().expect("SNOTEL inches");
        assert!(v.is_finite() && v >= 0.);
        v
    })
}

fn archive(region: usize) -> &'static Archive {
    static DATA: OnceLock<Vec<Archive>> = OnceLock::new();
    &DATA.get_or_init(|| {
        let text = inflate_zlib_str(ARCHIVE);
        let mut rows = text.lines().skip(1);
        let first = NaiveDate::from_ymd_opt(2021, 10, 1).unwrap();
        let dates = first
            .iter_days()
            .take(2 * DAYS)
            .map(|day| day.to_string())
            .collect::<Vec<_>>();
        let mut data = vec![[[[[None; 2]; DAYS]; 2]; COUNT]; AREAS.len()];
        for (area, region) in AREAS.iter().zip(&mut data) {
            for (site, years) in area.sites.iter().zip(region) {
                for (pair, date) in years.iter_mut().flatten().zip(&dates) {
                    let mut row = rows.next().unwrap().split(',');
                    assert_eq!(row.next(), Some(site.id));
                    assert_eq!(row.next(), Some(date.as_str()));
                    *pair = std::array::from_fn(|_| reading(row.next().unwrap()));
                    assert!(row.next().is_none());
                }
            }
        }
        assert!(rows.next().is_none());
        data
    })[region]
}
fn day_text(i: usize) -> String {
    let d = NaiveDate::from_yo_opt(2022, 1).unwrap()
        + sgp4::chrono::Days::new(((i + 273) % DAYS) as u64);
    format!("{:02}-{:02}", d.month(), d.day())
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum Pick {
    Station(usize),
    Day(usize),
}
#[derive(Clone, Copy, Debug)]
pub(crate) struct Ctrl {
    region: u8,
    site: usize,
    day: usize,
    depth: bool,
    tour: Option<u64>,
}
impl Default for Ctrl {
    fn default() -> Self {
        Self {
            region: 0,
            site: 2,
            day: ANCHOR,
            depth: false,
            tour: None,
        }
    }
}
impl Ctrl {
    pub(crate) fn locate(&mut self, index: usize) {
        self.region = if index < AREAS.len() { index as u8 } else { 0 };
    }
    fn area(self) -> &'static Area {
        &AREAS[usize::from(self.region)]
    }
    fn archive(self) -> &'static Archive {
        archive(usize::from(self.region))
    }
    fn limit(self) -> f32 {
        self.area().limits[self.metric()]
    }
    fn title(self) -> String {
        if self.region == 0 {
            "SIERRA SNOWPACK".into()
        } else {
            PLACES[usize::from(self.region)].name.to_ascii_uppercase()
        }
    }

    fn resolved(self, tick: u64) -> Self {
        self.tour.map_or(self, |start| Self {
            day: (self.day + ((tick.saturating_sub(start) / 7) % DAYS as u64) as usize) % DAYS,
            ..self
        })
    }
    pub(crate) fn set(&mut self, p: Pick, tick: u64) {
        *self = self.resolved(tick);
        self.tour = None;
        match p {
            Pick::Station(i) => self.site = i.min(COUNT - 1),
            Pick::Day(i) => self.day = i.min(DAYS - 1),
        }
    }
    #[allow(dead_code)] // Entry point for the host input dispatcher.
    pub(crate) fn action(&mut self, op: WidgetOp, tick: u64) {
        let c = self.resolved(tick);
        match op {
            WidgetOp::Item(d) => self.set(
                Pick::Station((c.site as i16 + i16::from(d)).rem_euclid(COUNT as i16) as usize),
                tick,
            ),
            WidgetOp::Tab(d) => self.set(Pick::Day(c.day.saturating_add_signed(d.into())), tick),
            WidgetOp::Zoom(d) => self.set(
                Pick::Day(c.day.saturating_add_signed(isize::from(d) * 7)),
                tick,
            ),
            WidgetOp::Verb => self.set(Pick::Day(c.peak()), tick),
            WidgetOp::View => self.depth = !self.depth,
            WidgetOp::Tour => {
                *self = c;
                self.tour = self.tour.is_none().then_some(tick);
            }
            _ => {}
        }
    }
    fn values(self, station: usize, metric: usize) -> [Option<f32>; 2] {
        std::array::from_fn(|y| self.archive()[station][y][self.day][metric])
    }
    fn metric(self) -> usize {
        usize::from(self.depth)
    }
    fn unit(self) -> &'static str {
        if self.depth { "SNOW DEPTH" } else { "SWE" }
    }
    // Keep the first occurrence of a tied maximum.
    fn peak(self) -> usize {
        self.archive()[self.site][1]
            .iter()
            .enumerate()
            .rev()
            .filter_map(|(day, m)| m[self.metric()].map(|v| (day, v)))
            .max_by(|a, b| a.1.total_cmp(&b.1))
            .map_or(self.day, |p| p.0)
    }
    fn from_state(st: &SceneState) -> Self {
        let mut ctrl = st.tracking.map(|t| t.sierra_snow).unwrap_or_default();
        ctrl.locate(crate::places::index(st));
        ctrl.resolved(st.tick)
    }
}

#[derive(Clone, Copy)]
struct Pane(f32, f32, f32, f32);
impl Pane {
    fn pt(self, u: f32, v: f32) -> Pt {
        (
            self.0 + u * (self.2 - self.0),
            self.1 + v * (self.3 - self.1),
        )
    }
    fn hit(self, p: Pt) -> bool {
        (self.0..self.2).contains(&p.0) && (self.1..self.3).contains(&p.1)
    }
    fn pixels(self, f: &PixelFb) -> [usize; 4] {
        let (w, h) = (f.w as f32, f.h as f32);
        [
            (self.0 * w).round() as usize,
            (self.1 * h).round() as usize,
            (self.2 * w).round() as usize,
            (self.3 * h).round() as usize,
        ]
    }
}

const PLOT: Pane = Pane(0.068, 0.716, 0.648, 0.899);
const STAGE: Pane = Pane(0.098, 0.02, 0.585, 0.616);
const CARDS: Pane = Pane(0.68, 0.016, 0.984, 0.836);

fn card(i: usize) -> Pane {
    let (x, y) = CARDS.pt(0., i as f32 / 4.);
    Pane(x, y, CARDS.2, y + 0.197)
}

#[derive(Clone, Copy)]
struct Inks {
    night: Ink,
    glass: Ink,
    edge: Ink,
    grid: Ink,
    cursor: Ink,
    bright: Ink,
    year: [Ink; 2],
    ramp: [Ink; 4],
}

impl Inks {
    fn from_pal(p: Palette) -> Self {
        let night = color_rgb(p.night_bg);
        let edge = color_rgb(p.edge);
        let primary = color_rgb(p.primary);
        let secondary = color_rgb(p.secondary);
        let bright = color_rgb(p.text);
        Self {
            night,
            edge,
            bright,
            glass: mix(night, edge, 0.16),
            grid: mix(edge, secondary, 0.44),
            cursor: color_rgb(p.reticle),
            year: [mix(color_rgb(p.warn), night, 0.14), primary],
            ramp: [
                mix(night, edge, 0.47),
                mix(night, secondary, 0.48),
                mix(secondary, bright, 0.14),
                bright,
            ],
        }
    }

    fn rock(self, sample: Sample) -> Ink {
        let h = sample.metres / 1250.;
        let i = (h as usize).min(2);
        scale_rgb(
            mix(self.ramp[i], self.ramp[i + 1], h - i as f32),
            sample.light,
        )
    }
}

#[derive(Clone, Copy)]
struct Sample {
    metres: f32,
    light: f32,
}

// Ground height and northwest illumination only. The station archive never
// participates in this calculation, even when switching instruments.
fn relief(region: usize) -> &'static [Sample] {
    static RAW: OnceLock<Vec<u8>> = OnceLock::new();
    static RELIEF: [OnceLock<Vec<Sample>>; AREAS.len()] = [const { OnceLock::new() }; AREAS.len()];
    RELIEF[region].get_or_init(|| {
        let all = RAW.get_or_init(|| inflate_zlib(DEM));
        let tile = 2 * N * N;
        assert_eq!(all.len(), tile * AREAS.len());
        let bytes = &all[tile * region..tile * (region + 1)];
        let at = |x: usize, z: usize| {
            let i = (z * N + x) * 2;
            f32::from(i16::from_le_bytes([bytes[i], bytes[i + 1]]))
        };
        (0..N * N)
            .map(|i| {
                let (x, z) = (i % N, i / N);
                let east = (at((x + 1).min(N - 1), z) - at(x.saturating_sub(1), z)) / 800.;
                let south = (at(x, (z + 1).min(N - 1)) - at(x, z.saturating_sub(1))) / 1024.;
                let diffuse =
                    (0.71 + 0.5 * (east + south)) / (1. + east * east + south * south).sqrt();
                Sample {
                    metres: at(x, z),
                    light: 0.36 + 0.68 * diffuse.max(0.),
                }
            })
            .collect()
    })
}

const R: f32 = 1.30;
const METRE: f32 = 0.00018;
const GAUGE: f32 = 0.54;
const BOUNDS: Box3D = Box3D::new(-R, R, 0., 1.12, -R, R);

// Clamp in quantized units so rounding cannot overshoot the orbit limits.
fn angles(cam: OrbitCamera) -> (i16, i16) {
    let q = |r: f32| (r * 96.).round() as i16;
    (
        q(cam.yaw_off - 0.47).clamp(-103, 103),
        q(cam.pitch_off + 0.49).clamp(16, 99),
    )
}

fn cam_key(cam: OrbitCamera) -> u64 {
    let (yaw, pitch) = angles(cam);
    (u64::from(yaw as u16) << 17) | (u64::from(pitch as u16) << 1) | u64::from(cam.moving())
}

fn stage(cam: OrbitCamera, w: usize, h: usize) -> StageBox25 {
    let (yaw, pitch) = angles(cam);
    let (w, h) = (w as f32, h as f32);
    StageBox25::fit(
        f32::from(yaw) / 96.,
        f32::from(pitch) / 96.,
        8.,
        BOUNDS,
        [
            STAGE.0 * w,
            STAGE.1 * h,
            (1. - STAGE.2) * w,
            (1. - STAGE.3) * h,
        ],
        w,
        h,
    )
}

fn xy(f: &PixelFb, p: Pt) -> Pt {
    (p.0 * f.w as f32, p.1 * f.h as f32)
}
fn line(f: &mut PixelFb, a: Pt, b: Pt, ink: Ink, alpha: f32) {
    f.line_aa(xy(f, a), xy(f, b), ink, 0.5, 0.6, alpha, false);
}
fn fill(f: &mut PixelFb, pane: Pane, ink: Ink, alpha: f32) {
    let [x, y, r, b] = pane.pixels(f);
    f.fill_rect_over(x, y, r - x, b - y, ink, alpha);
}

fn edge(i: usize) -> f32 {
    R * (2. * i as f32 / N as f32 - 1.)
}

// The DEM is pixel-centred. Average adjacent cells at shared corners so
// both resolutions reach the same outer boundaries without cracks.
fn vertex(x: usize, z: usize, dem: &[Sample]) -> World {
    let [l, r] = [x.saturating_sub(1), x.min(N - 1)];
    let [t, b] = [z.saturating_sub(1) * N, z.min(N - 1) * N];
    let h = dem[t + l].metres + dem[t + r].metres + dem[b + l].metres + dem[b + r].metres;
    (edge(x), h * (METRE * 0.25), edge(z))
}

// A cell can be far smaller than one halfblock pixel. Sample pixel centres
// with half-open spans so even subpixel triangles share a watertight edge.
fn rock_face(f: &mut PixelFb, [a, b, c, d]: [Pt; 4], ink: Ink) {
    let first = |v: f32| (v - 0.5).ceil() as usize;
    for [mut top, mut mid, mut bottom] in [[a, b, c], [a, c, d]] {
        if top.1 > mid.1 {
            std::mem::swap(&mut top, &mut mid);
        }
        if mid.1 > bottom.1 {
            std::mem::swap(&mut mid, &mut bottom);
        }
        if top.1 > mid.1 {
            std::mem::swap(&mut top, &mut mid);
        }
        for y in first(top.1)..first(bottom.1).min(f.h) {
            let py = y as f32 + 0.5;
            let x = |p: Pt, q: Pt| p.0 + (q.0 - p.0) * ((py - p.1) / (q.1 - p.1));
            let l = x(top, bottom);
            let r = if py < mid.1 {
                x(top, mid)
            } else {
                x(mid, bottom)
            };
            f.blend_span_u8(y, first(l.min(r)), first(l.max(r)), ink, 256);
        }
    }
}

fn skirt(f: &mut PixelFb, s: &StageBox25, k: Inks, a: World, b: World) {
    let level = |p: World, i: usize| s.pt((p.0, p.1.min(i as f32 * 1000. * METRE), p.2)).0;
    for layer in 0..4 {
        if a.1.max(b.1) <= layer as f32 * 1000. * METRE {
            break;
        }
        let color = mix(k.glass, k.grid, 0.12 + 0.105 * layer as f32);
        rock_face(
            f,
            [
                level(a, layer),
                level(b, layer),
                level(b, layer + 1),
                level(a, layer + 1),
            ],
            color,
        );
        f.line_aa(
            level(a, layer),
            level(b, layer),
            k.grid,
            0.38,
            0.,
            0.57,
            false,
        );
    }
    f.line_aa(s.pt(a).0, s.pt(b).0, k.bright, 0.36, 0., 0.52, false);
}

fn cutaway(f: &mut PixelFb, s: &StageBox25, k: Inks, stride: usize, dem: &[Sample]) {
    let side = if s.cam.sin_y < 0. { 0 } else { N };
    for i in (0..N).step_by(stride) {
        skirt(f, s, k, vertex(i, N, dem), vertex(i + stride, N, dem));
        skirt(f, s, k, vertex(side, i, dem), vertex(side, i + stride, dem));
    }
    let x = edge(side);
    let at = |m: f32| s.pt((x, m * METRE, R)).0;
    f.line_aa(at(0.), at(3000.), k.bright, 0.48, 0., 0.74, false);
    for m in [1000., 2000., 3000.] {
        let p = at(m);
        f.line_aa(
            (p.0 - 0.035 * s.cam.scale, p.1),
            (p.0 + 0.035 * s.cam.scale, p.1),
            k.bright,
            0.68,
            0.8,
            0.95,
            false,
        );
    }
}

// Positive cos(yaw) always brings the south edge forward. Reverse each
// west/east sweep for negative yaw. Only two projected rows are needed.
fn terrain(f: &mut PixelFb, s: &StageBox25, k: Inks, stride: usize, dem: &[Sample]) {
    let mut top = [(0., 0.); N + 1];
    let mut bottom = top;
    for z in (0..=N).step_by(stride) {
        for x in (0..=N).step_by(stride) {
            bottom[x] = s.pt(vertex(x, z, dem)).0;
        }
        if z > 0 {
            for i in (0..N).step_by(stride) {
                let x = if s.cam.sin_y < 0. { N - i - stride } else { i };
                let color = k.rock(dem[(z - stride) * N + x]);
                rock_face(
                    f,
                    [top[x], top[x + stride], bottom[x + stride], bottom[x]],
                    color,
                );
            }
        }
        std::mem::swap(&mut top, &mut bottom);
    }
    cutaway(f, s, k, stride, dem);
}

#[derive(Clone, Copy)]
struct Tower {
    index: usize,
    base: World,
    heights: [Option<f32>; 2],
}

impl Tower {
    fn new(c: Ctrl, index: usize) -> Self {
        let site = &c.area().sites[index];
        let area = c.area();
        let u = ((site.lon - area.west) / area.span) as f32;
        let v = ((area.north - site.lat) / area.span) as f32;
        let level = f32::from(site.alt_ft) * 0.3048 * METRE;
        let heights = c
            .values(index, c.metric())
            .map(|v| v.map(|n| GAUGE * n / c.limit()));
        Self {
            index,
            base: ((2. * u - 1.) * R, level + 0.045, (2. * v - 1.) * R),
            heights,
        }
    }

    // Mount across the view axis. Both years remain side by side at high yaw.
    fn socket(self, s: &StageBox25, year: usize) -> World {
        let (x, y, z) = self.base;
        let d = if year == 0 { -0.078 } else { 0.078 };
        (x + d * s.cam.cos_y, y, z - d * s.cam.sin_y)
    }

    fn ends(self, s: &StageBox25, year: usize) -> [Pt; 2] {
        let (x, y, z) = self.socket(s, year);
        [
            s.pt((x, y, z)).0,
            s.pt((x, y + self.heights[year].unwrap_or_default(), z)).0,
        ]
    }

    fn draw(self, f: &mut PixelFb, s: &StageBox25, k: Inks, selected: bool) {
        let (x, y, z) = self.base;
        let rim = if selected { k.cursor } else { k.grid };
        stage25d::draw_plane_ring(f, s, self.base, 0.186, 0.186, rim, 0.75, 0.96, 0);
        if selected {
            stage25d::draw_plane_ring(f, s, self.base, 0.237, 0.237, rim, 0.68, 0.95, 3);
        }
        let pad = Box3D::new(x - 0.132, x + 0.132, y - 0.075, y, z - 0.132, z + 0.132);
        stage25d::draw_glass_prism(f, s, pad, k.glass, rim, 245, false);
        for year in 0..2 {
            self.pillar(f, s, k, year);
        }
    }

    fn pillar(self, f: &mut PixelFb, s: &StageBox25, k: Inks, year: usize) {
        let color = k.year[year];
        let (x, y, z) = self.socket(s, year);
        let [foot, head] = self.ends(s, year);
        let r = (s.cam.scale * 0.045).max(0.64);
        let Some(h) = self.heights[year] else {
            cross(f, foot, r.max(1.), color);
            return;
        };
        if h > 0. {
            let glass = Box3D::new(x - 0.043, x + 0.043, y, y + h, z - 0.043, z + 0.043);
            stage25d::draw_glass_prism(f, s, glass, color, k.bright, 180, false);
            f.line_aa(foot, head, color, 0.48, r * 1.4, 0.93, false);
        }
        f.line_aa(
            (head.0 - r, head.1),
            (head.0 + r, head.1),
            color,
            0.84,
            r,
            1.,
            false,
        );
        if h > 0. && year == 1 {
            f.dot_glow(head.0, head.1, k.bright, r * 0.32, r * 1.8, 0.82, false);
        }
    }

    fn distance(self, s: &StageBox25, p: Pt) -> f32 {
        let (x, y) = s.pt(self.base).0;
        let mut dist = (p.0 - x).hypot(p.1 - y);
        for year in 0..2 {
            let [a, b] = self.ends(s, year);
            let d = (b.0 - a.0, b.1 - a.1);
            let t = (((p.0 - a.0) * d.0 + (p.1 - a.1) * d.1) / (d.0 * d.0 + d.1 * d.1).max(1e-6))
                .clamp(0., 1.);
            dist = dist.min((p.0 - a.0 - t * d.0).hypot(p.1 - a.1 - t * d.1));
        }
        dist
    }
}

fn cross(f: &mut PixelFb, (x, y): Pt, r: f32, color: Ink) {
    for d in [-r, r] {
        f.line_aa((x - r, y - d), (x + r, y + d), color, 0.62, 0.5, 1., false);
    }
}

fn towers(c: Ctrl, s: &StageBox25) -> [Tower; 4] {
    let mut items = std::array::from_fn(|i| Tower::new(c, i));
    items.sort_unstable_by(|a, b| s.pt(a.base).1.total_cmp(&s.pt(b.base).1));
    items
}

fn callout(i: usize) -> Pt {
    [(0.036, 0.392), (0.036, 0.148), (0.60, 0.157), (0.60, 0.46)][i]
}

fn stations(f: &mut PixelFb, c: Ctrl, s: &StageBox25, k: Inks) {
    let items = towers(c, s);
    for tower in items {
        let i = tower.index;
        let (x, y) = callout(i);
        let color = if i == c.site { k.cursor } else { k.grid };
        let end = xy(f, (x + 0.022, y + 0.047));
        let knee = (end.0 + if i < 2 { 0.05 } else { -0.05 } * f.w as f32, end.1);
        f.line_aa(end, knee, color, 0.52, 0., 0.8, false);
        f.line_aa(knee, s.pt(tower.base).0, color, 0.48, 0., 0.64, false);
    }
    for tower in items {
        tower.draw(f, s, k, tower.index == c.site);
    }
}

fn day_x(i: usize) -> f32 {
    i as f32 / (DAYS - 1) as f32
}
fn grid(f: &mut PixelFb, k: Inks) {
    fill(f, PLOT, k.glass, 0.86);
    for m in MONTHS {
        let u = day_x(m);
        line(f, PLOT.pt(u, 0.), PLOT.pt(u, 1.), k.grid, 0.32);
    }
    for v in [0., 0.25, 0.5, 0.75, 1.] {
        line(f, PLOT.pt(0., v), PLOT.pt(1., v), k.grid, 0.42);
    }
    for i in 0..COUNT {
        let card = card(i);
        fill(f, card, k.glass, 0.89);
        line(f, card.pt(0., 0.), card.pt(1., 0.), k.edge, 0.76);
    }
}

fn rail(f: &mut PixelFb, c: Ctrl, k: Inks) {
    for i in 0..COUNT {
        let panel = card(i);
        if i == c.site {
            fill(f, panel, k.year[1], 0.10);
            line(f, panel.pt(0., 0.), panel.pt(0., 1.), k.cursor, 1.);
        }
        for (year, n) in c.values(i, c.metric()).into_iter().enumerate() {
            if let Some(v) = n {
                let y = 0.35 + year as f32 * 0.25;
                let (x0, y0) = panel.pt(0.04, y - 0.09);
                let (x1, y1) = panel.pt(0.04 + 0.92 * v / c.limit(), y + 0.10);
                fill(f, Pane(x0, y0, x1, y1), k.year[year], 0.18);
                line(f, (x1, y0), (x1, y1), k.year[year], 0.8);
            }
        }
    }
}

fn chart_point(day: usize, n: f32, limit: f32) -> Pt {
    PLOT.pt(day_x(day), 1. - n / limit)
}

fn trace(f: &mut PixelFb, c: Ctrl, k: Inks, year: usize, days: &[Measure]) {
    let color = k.year[year];
    let mut prev = None;
    for (day, report) in days.iter().enumerate() {
        let point = report[c.metric()].map(|v| xy(f, chart_point(day, v, c.limit())));
        let Some(b) = point else {
            // An absent reading breaks both the outline and its area fill.
            prev = None;
            continue;
        };
        if let Some(a) = prev {
            if year == 1 {
                let y = PLOT.3 * f.h as f32;
                f.fill_quad_over([a, b, (b.0, y), (a.0, y)], color, 0.13);
            }
            let gain = if year == 0 && (day / 5) % 2 == 1 {
                0.24
            } else {
                0.95
            };
            f.line_aa(a, b, color, 0.58, 0.46, gain, false);
        } else if days.get(day + 1).and_then(|m| m[c.metric()]).is_none() {
            // Preserve an isolated observation without bridging either gap.
            f.dot_glow(b.0, b.1, color, 0.8, 0., 1., false);
        }
        prev = point;
    }
}

fn hydrograph(f: &mut PixelFb, c: Ctrl, k: Inks) {
    for year in [1, 0] {
        trace(f, c, k, year, &c.archive()[c.site][year]);
    }
    let peak = c.peak();
    let u = day_x(peak);
    line(f, PLOT.pt(u, 0.), PLOT.pt(u, 1.), k.year[1], 0.48);
    let r = (f.h as f32 * 0.011).max(1.);
    if let Some(v) = c.archive()[c.site][1][peak][c.metric()] {
        let (x, y) = xy(f, chart_point(peak, v, c.limit()));
        let d = r * 1.6;
        f.fill_quad_over(
            [(x, y - d), (x + d, y), (x, y + d), (x - d, y)],
            k.year[1],
            1.,
        );
    }
    let u = day_x(c.day);
    line(f, PLOT.pt(u, 0.), PLOT.pt(u, 1.), k.cursor, 1.);
    for (year, n) in c.values(c.site, c.metric()).into_iter().enumerate() {
        let (x, y) = xy(f, chart_point(c.day, n.unwrap_or_default(), c.limit()));
        match n {
            None => cross(f, (x, y), r, k.year[year]),
            Some(_) if year == 0 => f.ring_aa(x, y, r * 1.4, k.year[0], 0.8, 1., 1., false),
            Some(_) => f.dot_glow(x, y, k.bright, r * 0.75, r * 2., 1., false),
        }
    }
}

fn draw(f: &mut PixelFb, c: Ctrl, cam: OrbitCamera) {
    let k = Inks::from_pal(theme::pal());
    let s = stage(cam, f.w, f.h);
    let key = BackdropKey {
        tag: TAG,
        w: f.w as u16,
        h: f.h as u16,
        pal_hash: holo::palette_hash(theme::pal()),
        params: holo::sig_hash(&[cam_key(cam), u64::from(c.region)]),
    };
    cache::get_or_render(f, key, cam.moving(), |f| {
        f.fill_bg(k.night);
        stage25d::draw_floor_grid(
            f,
            &s,
            (-1.48, 1.48),
            (-1.48, 1.48),
            0.,
            12,
            12,
            k.grid,
            0.24,
        );
        terrain(
            f,
            &s,
            k,
            if cam.moving() { 2 } else { 1 },
            relief(usize::from(c.region)),
        );
        grid(f, k);
        stage25d::draw_chamber_frame(f, k.edge, k.year[1]);
    });
    stations(f, c, &s, k);
    hydrograph(f, c, k);
    rail(f, c, k);
}

fn canvas(r: Rect) -> Option<Rect> {
    (r.width >= 88 && r.height >= 25).then(|| Rect::new(r.x, r.y + 3, r.width, r.height - 4))
}
fn label(buf: &mut Buffer, a: Rect, (u, v): Pt, text: &str, style: Style) {
    let x = (u * f32::from(a.width)) as u16;
    let y = (v * f32::from(a.height)) as u16;
    write(
        buf,
        Rect::new(a.x + x, a.y + y, a.width - x, 1),
        text,
        style,
    );
}
fn value(n: Option<f32>, metric: usize) -> String {
    match n {
        None => "NO REPORT".into(),
        Some(v) if metric == 0 => format!("{v:.1} in"),
        Some(v) => format!("{v:.0} in"),
    }
}
fn delta([a, b]: Measure, metric: usize) -> String {
    match a.zip(b) {
        None => "n/a".into(),
        Some((a, b)) if metric == 0 => format!("{:+.1} in", b - a),
        Some((a, b)) => format!("{:+.0} in", b - a),
    }
}
fn card_labels(buf: &mut Buffer, a: Rect, c: Ctrl, i: usize) {
    let p = theme::pal();
    let site = &c.area().sites[i];
    let panel = card(i);
    let unit = c.metric();
    let pair = c.values(i, unit);
    let name = format!("{} {}  {} ft", site.id, site.short, site.alt_ft);
    let style = if i == c.site {
        bold(p.reticle)
    } else {
        bold(p.text)
    };
    label(buf, a, panel.pt(0.055, 0.03), &name, style);
    for (year, color) in [p.warn, p.primary].into_iter().enumerate() {
        let text = format!("WY{}  {}", 2022 + year, value(pair[year], unit));
        label(
            buf,
            a,
            panel.pt(0.055, 0.28 + year as f32 * 0.25),
            &text,
            bold(color),
        );
    }
    label(
        buf,
        a,
        panel.pt(0.055, 0.78),
        &format!("23-22   {}", delta(pair, unit)),
        fg(p.secondary),
    );
}

fn labels(buf: &mut Buffer, a: Rect, c: Ctrl) {
    let p = theme::pal();
    for (i, site) in c.area().sites.iter().enumerate() {
        card_labels(buf, a, c, i);
        label(
            buf,
            a,
            callout(i),
            site.id,
            bold(if i == c.site { p.reticle } else { p.secondary }),
        );
    }
    label(
        buf,
        a,
        (0.693, 0.852),
        "4 POINT SNOTEL /",
        bold(p.secondary),
    );
    label(
        buf,
        a,
        (0.693, 0.913),
        "NO INTERP / NO FORECAST",
        fg(p.muted),
    );
    label(buf, a, (0.03, 0.63), "WY22 DASH", bold(p.warn));
    label(buf, a, (0.166, 0.63), "WY23 SOLID", bold(p.primary));
    label(
        buf,
        a,
        (0.312, 0.63),
        &format!("F PEAK {}", day_text(c.peak())),
        bold(p.secondary),
    );
    label(
        buf,
        a,
        (0.488, 0.63),
        &format!("{} in", c.unit()),
        bold(p.text),
    );
    label(
        buf,
        a,
        (0.019, PLOT.1),
        &format!("{:.0}", c.limit()),
        fg(p.muted),
    );
    label(buf, a, (0.019, PLOT.3), "0", fg(p.muted));
    for (m, text) in [
        (0, "OCT 1"),
        (92, "JAN"),
        (182, "APR"),
        (273, "JUL"),
        (364, "SEP 30"),
    ] {
        let x = PLOT.pt(day_x(m), 1.).0;
        label(
            buf,
            a,
            (if m == 364 { x - 0.058 } else { x }, 0.924),
            text,
            fg(p.muted),
        );
    }
}

fn panel(buf: &mut Buffer, a: Rect, c: Ctrl, cam: OrbitCamera) {
    let p = theme::pal();
    let rgb = |color| {
        let [r, g, b] = color_rgb(color);
        u64::from(u32::from_be_bytes([0, r, g, b]))
    };
    let sig = holo::sig_hash(&[
        u64::from(TAG),
        cam_key(cam),
        u64::from(c.region),
        c.site as u64,
        c.day as u64,
        u64::from(c.depth),
        u64::from(c.tour.is_some()),
        c.tour.unwrap_or_default(),
        u64::from(holo::palette_hash(p)),
        rgb(p.reticle),
        rgb(p.muted),
    ]);
    holo::grid::present(buf, a, sig, |f| draw(f, c, cam));
}

fn header(buf: &mut Buffer, r: Rect, c: Ctrl) {
    let p = theme::pal();
    let site = &c.area().sites[c.site];
    theme::fill(buf, row(r, 0), p.bar);
    write(
        buf,
        row(r, 0),
        &format!(
            " {} REPLAY  /  USDA SNOTEL  +  USGS 3DEP  /  RELIEF TICKS 1000 m",
            c.title()
        ),
        bold(p.secondary),
    );
    let mode = if c.tour.is_some() { "TOUR" } else { "LOCK" };
    write(
        buf,
        row(r, 1),
        &format!(
            " {} / {} {} / {} ft / {} / {} / START OF DAY",
            day_text(c.day),
            site.id,
            site.name,
            site.alt_ft,
            c.unit(),
            mode
        ),
        fg(p.text),
    );
    let [a, b] = c.values(c.site, c.metric());
    write(
        buf,
        row(r, 2),
        &format!(
            " WY2022 {}   /   WY2023 {}   /   DELTA {}",
            value(a, c.metric()),
            value(b, c.metric()),
            delta([a, b], c.metric())
        ),
        bold(p.primary),
    );
}

fn tiny(buf: &mut Buffer, r: Rect, c: Ctrl) {
    let p = theme::pal();
    let metric = c.metric();
    let pair = c.values(c.site, metric);
    let name = if c.depth { "DEPTH" } else { "SWE" };
    write(
        buf,
        row(r, 0),
        &format!("{} {}", c.area().sites[c.site].id, day_text(c.day)),
        bold(p.text),
    );
    write(buf, row(r, 1), &format!("{name} in"), fg(p.secondary));
    for (year, color) in [p.warn, p.primary].into_iter().enumerate() {
        let reading = value(pair[year], metric);
        let s = format!("WY{} {}", 22 + year, reading.trim_end_matches(" in"));
        write(buf, row(r, 2 + year as u16), &s, bold(color));
    }
    write(buf, row(r, 4), &delta(pair, metric), fg(p.text));
}

fn compact(buf: &mut Buffer, r: Rect, c: Ctrl) {
    if r.width < 28 && r.height < 9 {
        return tiny(buf, r, c);
    }
    let p = theme::pal();
    let site = &c.area().sites[c.site];
    let [swe22, swe23] = c.values(c.site, 0);
    let [snow22, snow23] = c.values(c.site, 1);
    let mut y = 0;
    let mut print = |text: &str, style: Style| {
        let mut rest = text;
        while !rest.is_empty() && y < r.height {
            let width = usize::from(r.width);
            let n = if rest.len() <= width {
                rest.len()
            } else {
                rest[..=width].rfind(' ').unwrap_or(width)
            };
            write(buf, row(r, y), &rest[..n], style);
            rest = rest[n..].trim_start();
            y += 1;
        }
    };
    print(
        &format!(
            "{} {} {} {} ft",
            site.id,
            day_text(c.day),
            site.short,
            site.alt_ft
        ),
        bold(p.text),
    );
    print(
        &format!(
            "WY2022 SWE {} / DEPTH {}",
            value(swe22, 0),
            value(snow22, 1)
        ),
        bold(p.warn),
    );
    print(
        &format!(
            "WY2023 SWE {} / DEPTH {}",
            value(swe23, 0),
            value(snow23, 1)
        ),
        bold(p.primary),
    );
    print(
        &format!(
            "{} DELTA {} / WY23 PEAK {}",
            c.unit(),
            delta(c.values(c.site, c.metric()), c.metric()),
            day_text(c.peak())
        ),
        fg(p.text),
    );
    print(&format!("{} / {}", c.title(), site.name), bold(p.secondary));
    print("USDA SNOTEL / START OF DAY / USGS 3DEP RELIEF", fg(p.muted));
    print("4 POINT SNOTEL / NO INTERP / NO FORECAST", fg(p.muted));
    print(
        "A/D Day W/S Station V SWE/Depth F Peak +/- Week T Tour",
        fg(p.secondary),
    );
}

#[allow(dead_code)] // Scene host entry point.
pub(crate) fn render(buf: &mut Buffer, r: Rect, st: &SceneState) {
    if r.is_empty() {
        return;
    }
    let c = Ctrl::from_state(st);
    if let Some((info, area)) = holo::grid::compact(r, st, canvas(r)) {
        let metric = c.metric();
        let site = &c.area().sites[c.site];
        let title = format!("{} {} {}", site.id, day_text(c.day), site.short);
        let [earlier, later] = c.values(c.site, metric).map(|v| value(v, metric));
        let summary = format!("{title} / {} ft", site.alt_ft);
        let first = if info.height == 2 {
            format!(
                "{} 22/23 {earlier} / {later}",
                if c.depth { "DEPTH" } else { "SWE" }
            )
        } else {
            format!("WY22 {} {earlier}", c.unit())
        };
        let second = format!("WY23 {} {later}", c.unit());
        holo::grid::readings(buf, info, [&summary, &first, &second]);
        panel(buf, area, c, st.camera);
        let pal = theme::pal();
        for (i, site) in c.area().sites.iter().enumerate() {
            let p = card(i);
            let label = if area.width >= 34 {
                site.short
            } else {
                site.id
            };
            holo::grid::tag(
                buf,
                area,
                [p.0, p.pt(0., 0.25).1, p.2],
                label,
                if i == c.site { pal.primary } else { pal.muted },
            );
        }
        return;
    }
    if let Some(a) = canvas(r).filter(|_| holo::grid::graphical(st)) {
        header(buf, r, c);
        panel(buf, a, c, st.camera);
        labels(buf, a, c);
        write(
            buf,
            row(r, r.height - 1),
            " A/D Day  W/S Station  V SWE/Depth  F WY23 Peak  +/- Week  T Tour/Lock  Drag 3D",
            fg(theme::pal().muted),
        );
    } else {
        compact(buf, r, c);
    }
}

fn pick_tower(a: Rect, p: Pt, c: Ctrl, cam: OrbitCamera) -> Option<Pick> {
    let (w, h) = holo::grid::pixels(a);
    let s = stage(cam, w, h);
    let pixel = (p.0 * w as f32, p.1 * h as f32);
    let tolerance = 0.105 * s.cam.scale + h as f32 / f32::from(a.height) * 0.55;
    towers(c, &s)
        .into_iter()
        .rev()
        .map(|t| (t.index, t.distance(&s, pixel)))
        .min_by(|a, b| a.1.total_cmp(&b.1))
        .filter(|(_, d)| *d <= tolerance)
        .map(|(i, _)| Pick::Station(i))
}

fn plot_day(a: Rect, p: Pt) -> Option<Pick> {
    // The two boundary cells can straddle the plot. Make both endpoints reachable.
    let dx = 0.5 / f32::from(a.width);
    let dy = 0.5 / f32::from(a.height);
    let hit = Pane(PLOT.0 - dx, PLOT.1 - dy, PLOT.2 + dx, PLOT.3 + dy);
    if !hit.hit(p) {
        return None;
    }
    let u = if p.0 <= PLOT.0 + dx {
        0.
    } else if p.0 >= PLOT.2 - dx {
        1.
    } else {
        (p.0 - PLOT.0) / (PLOT.2 - PLOT.0)
    };
    Some(Pick::Day((u * (DAYS - 1) as f32).round() as usize))
}

fn pick_card(a: Rect, x: f32, row: u16) -> Option<Pick> {
    if !(CARDS.0..CARDS.2).contains(&x) {
        return None;
    }
    // Match the cell rounding in label(). A heading can start above the
    // panel's first pixel, even in the preceding card's last halfblock.
    let cell = |v: f32| (v * f32::from(a.height)) as u16;
    (0..COUNT)
        .find(|&i| {
            let panel = card(i);
            (cell(panel.1)..cell(panel.3)).contains(&row)
        })
        .map(Pick::Station)
}

#[allow(dead_code)] // Scene host pointer dispatcher.
pub(crate) fn pick(r: Rect, x: u16, y: u16, st: &SceneState) -> Option<Pick> {
    let a = holo::grid::bounds(r, st, canvas(r))?;
    if !a.contains((x, y).into()) {
        return None;
    }
    let p = (
        (f32::from(x - a.x) + 0.5) / f32::from(a.width),
        (f32::from(y - a.y) + 0.5) / f32::from(a.height),
    );
    if let Some(day) = plot_day(a, p) {
        return Some(day);
    }
    if let Some(station) = pick_card(a, p.0, y - a.y) {
        return Some(station);
    }
    for i in 0..COUNT {
        let (u, v) = callout(i);
        if Pane(u - 0.01, v - 0.024, u + 0.05, v + 0.045).hit(p) {
            return Some(Pick::Station(i));
        }
    }
    pick_tower(a, p, Ctrl::from_state(st), st.camera)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::holo::kitty;
    use crate::{palette::ThemeId, tracking::Tracking};
    use std::collections::{BTreeMap, HashSet};

    fn text(buf: &Buffer) -> String {
        buf.content.iter().map(|cell| cell.symbol()).collect()
    }

    #[test]
    fn frozen_terrain_and_daily_reports_are_complete() {
        let dem = relief(0);
        assert_eq!(dem.len(), 96 * 96);
        assert_eq!((dem[0].metres, dem[N * N - 1].metres), (1410., 2235.));
        assert!(
            dem.iter()
                .all(|v| v.light.is_finite() && (19.0..=3644.).contains(&v.metres))
        );
        let a = archive(0);
        assert_eq!(a.iter().flatten().flatten().count(), 2920);
        for metric in [0, 1] {
            assert!(
                a.iter().flatten().flatten().all(
                    |m| m[metric].is_some_and(|n| (0.0..=AREAS[0].limits[metric]).contains(&n))
                )
            );
        }
        assert_eq!(
            AREAS[0].sites.each_ref().map(|s| (s.id, s.alt_ft)),
            [("428", 6890), ("652", 8810), ("462", 8660), ("846", 9400)]
        );
        assert_eq!(a[2][0][ANCHOR], [Some(16.3), Some(33.)]);
        assert_eq!(a[2][1][ANCHOR], [Some(75.6), Some(189.)]);
        assert_eq!(a[2][1][0], [Some(0.), Some(0.)]);
        assert_eq!([0, ANCHOR, 364].map(day_text), ["10-01", "04-01", "09-30"]);
    }

    #[test]
    fn regions_use_their_own_terrain_report_gaps_and_calibration() {
        assert_eq!(PLACES.len(), AREAS.len());
        assert_eq!(AREAS.len(), 14);
        let mut sites = HashSet::new();
        let mut gaps = [0; 2];
        for (i, area) in AREAS.iter().enumerate() {
            let mut c = Ctrl::default();
            c.locate(i);
            assert_eq!(relief(i).len(), N * N);
            for (station, site) in area.sites.iter().enumerate() {
                assert!(sites.insert(site.id));
                let (x, _, z) = Tower::new(c, station).base;
                assert!(x.abs() < R && z.abs() < R);
                for pair in c.archive()[station].iter().flatten() {
                    for (m, &v) in pair.iter().enumerate() {
                        assert!(v.is_none_or(|v| (0.0..=area.limits[m]).contains(&v)));
                        gaps[m] += usize::from(v.is_none());
                    }
                }
            }
        }
        assert_eq!(gaps, [23, 103]);
        assert_eq!(archive(1)[1][0][93], [Some(17.7), None]);
    }

    #[test]
    fn place_changes_labels_backdrop_and_peak() {
        let snapshots = BTreeMap::new();
        let mut f = PixelFb::default();
        f.resize_no_clear(420, 224);
        let mut frames = HashSet::new();
        for (place, title, value, peak) in [
            (0, "EBBETTS PASS", "75.6 in", 77.6_f32),
            (1, "STEVENS PASS", "37.0 in", 40.0),
            (6, "INDEPENDENCE MINE", "22.2 in", 25.9),
            (10, "BALDY", "8.5 in", 10.0),
        ] {
            let mut track = Tracking::default();
            track.place = place;
            let st = SceneState::demo_for_test(&snapshots, &track);
            let mut c = Ctrl::from_state(&st);
            let r = Rect::new(0, 0, 80, 16);
            let mut b = Buffer::empty(r);
            compact(&mut b, r, c);
            assert!(text(&b).contains(title) && text(&b).contains(value));
            draw(&mut f, c, st.camera);
            assert!(frames.insert(f.rgba.clone()));
            c.action(WidgetOp::Verb, 1);
            assert_eq!(c.values(c.site, 0)[1], Some(peak));
        }
    }

    #[test]
    fn fine_mesh_covers_every_halfblock_pixel() {
        let k = Inks::from_pal(theme::pal());
        let mut f = PixelFb::default();
        f.resize_fill_bg(16, 8, k.night);
        for z in 0..N {
            for x in 0..N {
                let pt = |i: usize, j: usize| (i as f32 / 6., j as f32 / 12.);
                rock_face(
                    &mut f,
                    [pt(x, z), pt(x + 1, z), pt(x + 1, z + 1), pt(x, z + 1)],
                    k.bright,
                );
            }
        }
        assert!(
            f.rgba
                .as_chunks::<4>()
                .0
                .iter()
                .all(|px| px[..3] == k.bright)
        );
    }

    #[test]
    fn missing_reports_break_lines_and_have_a_different_cap_from_zero() {
        assert_eq!(reading(""), None);
        assert_eq!(reading("0.0"), Some(0.));
        assert_eq!(value(None, 0), "NO REPORT");
        assert_eq!(value(Some(0.), 0), "0.0 in");
        assert_eq!(delta([None, Some(1.)], 0), "n/a");
        let c = Ctrl::default();
        let k = Inks::from_pal(theme::pal());
        let mut f = PixelFb::default();
        f.resize_fill_bg(2048, 320, k.night);
        let blank = f.rgba.clone();
        let x = xy(&f, chart_point(81, 0., c.limit())).0 as usize;
        let gap_is_clear = |f: &PixelFb| {
            f.rgba
                .chunks_exact(4 * f.w)
                .all(|row| row[x * 4..x * 4 + 3] == k.night)
        };
        let mut readings = [[None; 2]; DAYS];
        readings[80][0] = Some(24.);
        readings[82][0] = Some(25.);
        trace(&mut f, c, k, 1, &readings);
        assert!(blank != f.rgba && gap_is_clear(&f));
        f.fill_bg(k.night);
        readings[81][0] = Some(0.);
        trace(&mut f, c, k, 1, &readings);
        assert!(!gap_is_clear(&f));
        let s = stage(OrbitCamera::default(), f.w, f.h);
        let mut t = Tower::new(Ctrl { day: 0, ..c }, 2);
        assert_eq!(t.heights[1], Some(0.));
        f.fill_bg(k.night);
        t.pillar(&mut f, &s, k, 1);
        let zero = f.rgba.clone();
        f.fill_bg(k.night);
        t.heights[1] = None;
        t.pillar(&mut f, &s, k, 1);
        assert!(zero != blank && f.rgba != blank && zero != f.rgba);
    }

    #[test]
    fn controls_anchor_the_active_station_and_metric_and_lock_tour() {
        let mut c = Ctrl::default();
        c.action(WidgetOp::Tour, 100);
        assert_eq!(c.resolved(121).day, ANCHOR + 3);
        c.action(WidgetOp::Tab(1), 121);
        assert_eq!(c.day, ANCHOR + 4);
        assert!(c.tour.is_none());
        c.action(WidgetOp::Zoom(-1), 122);
        assert_eq!(c.day, ANCHOR - 3);
        c.action(WidgetOp::Verb, 125);
        assert_eq!(day_text(c.day), "05-07");
        c.action(WidgetOp::View, 125);
        c.action(WidgetOp::Verb, 125);
        assert_eq!(day_text(c.day), "03-13");
        c.action(WidgetOp::Item(-1), 126);
        assert_eq!(c.site, 1);
        c.action(WidgetOp::Verb, 127);
        assert_eq!(day_text(c.day), "03-29");
        c.set(Pick::Station(0), 128);
        c.set(Pick::Day(ANCHOR), 129);
        assert_eq!(c.values(0, 1), [Some(30.), Some(169.)]);
    }

    #[test]
    fn orbit_and_drag_lod_leave_the_hydrograph_fixed() {
        let c = Ctrl::default();
        let mut f = PixelFb::default();
        f.resize_no_clear(480, 240);
        let mut cam = OrbitCamera::default();
        draw(&mut f, c, cam);
        let base = f.rgba.clone();
        cam.drag(22, 5);
        draw(&mut f, c, cam);
        let split = 480 * 4 * 160;
        assert!(f.rgba[..split] != base[..split]);
        assert!(f.rgba[split..] == base[split..]);
        let moving = cam_key(cam);
        let angle = angles(cam);
        let drag = f.rgba.clone();
        cam.pitch_vel = 0.;
        cam.yaw_vel = 0.;
        assert_eq!(angles(cam), angle);
        assert_ne!(cam_key(cam), moving);
        draw(&mut f, c, cam);
        assert!(drag != f.rgba);
        let stable = f.rgba.clone();
        draw(&mut f, Ctrl { day: 0, ..c }, cam);
        assert!(stable != f.rgba);
        draw(&mut f, c, cam);
        assert!(stable == f.rgba);
    }

    fn check_picks(st: &SceneState) {
        let r = Rect::new(2, 1, 188, 57);
        let a = canvas(r).unwrap();
        let (w, h) = (a.width as usize, 2 * a.height as usize);
        let s = stage(st.camera, w, h);
        let click = |(x, y): Pt| {
            pick(
                r,
                a.x + (x * w as f32) as u16,
                a.y + (y * f32::from(a.height)) as u16,
                st,
            )
        };
        for tower in towers(Ctrl::default(), &s) {
            let expected = Some(Pick::Station(tower.index));
            assert_eq!(click(card(tower.index).pt(0.5, 0.5)), expected);
            let (x, y) = s.pt(tower.base).0;
            assert_eq!(click((x / w as f32, y / h as f32)), expected);
            for year in 0..2 {
                let [a, b] = tower.ends(&s, year);
                let pt = ((a.0 + b.0) / (2. * w as f32), (a.1 + b.1) / (2. * h as f32));
                assert_eq!(click(pt), expected);
            }
        }
        let Some(Pick::Day(day)) = click(PLOT.pt(day_x(273), 0.5)) else {
            panic!("hydrograph")
        };
        assert!(day.abs_diff(273) <= 2);
        assert_eq!(click(PLOT.pt(0., 0.5)), Some(Pick::Day(0)));
        assert_eq!(click(PLOT.pt(1., 0.5)), Some(Pick::Day(364)));
    }

    #[test]
    fn card_headings_select_their_own_station_on_short_panels() {
        let snapshots = BTreeMap::new();
        let track = Tracking::default();
        let st = SceneState::demo_for_test(&snapshots, &track);
        for height in 25..=48 {
            let r = Rect::new(2, 1, 88, height);
            let a = canvas(r).unwrap();
            for i in 0..COUNT {
                let (u, v) = card(i).pt(0.055, 0.03);
                let x = a.x + (u * f32::from(a.width)) as u16;
                let y = a.y + (v * f32::from(a.height)) as u16;
                assert_eq!(pick(r, x, y, &st), Some(Pick::Station(i)));
            }
        }
    }

    #[test]
    fn projected_towers_and_cards_round_trip_through_cell_picks() {
        holo::begin_frame(Default::default(), false, false, false);
        let snapshots = BTreeMap::new();
        let track = Tracking::default();
        let mut st = SceneState::demo_for_test(&snapshots, &track);
        check_picks(&st);
        st.camera.yaw_off = 1.39;
        st.camera.pitch_off = 0.21;
        st.camera.yaw_vel = 0.04;
        check_picks(&st);
        holo::begin_frame(Default::default(), false, false, false);
    }

    #[test]
    fn all_themes_have_distinct_kitty_and_halfblock_images_and_skip_rects() {
        let snapshots = BTreeMap::new();
        let track = Tracking::default();
        let st = SceneState::demo_for_test(&snapshots, &track);
        let r = Rect::new(3, 2, 88, 25);
        let mut kitty_images = HashSet::new();
        let mut blocks = HashSet::new();
        for id in ThemeId::ALL {
            theme::with_palette(id.palette(), || {
                let k = Inks::from_pal(theme::pal());
                assert_ne!(k.year[0], k.year[1]);
                holo::begin_frame(Default::default(), false, false, false);
                let mut buf = Buffer::empty(r);
                render(&mut buf, r, &st);
                holo::skip_rects(|v| assert_eq!(v, &[canvas(r).unwrap()]));
                let colors: Vec<_> = buf
                    .content
                    .iter()
                    .filter(|cell| crate::holo::grid::is_graphic_cell(cell))
                    .map(|c| (c.fg, c.bg))
                    .collect();
                assert!(colors.len() > 500 && blocks.insert(colors));
                let caps = kitty::GpuCaps {
                    mode: kitty::GpuMode::KittyDirect,
                    cell_w: 6,
                    cell_h: 12,
                };
                holo::begin_frame(caps, false, false, false);
                let mut buf = Buffer::empty(r);
                render(&mut buf, r, &st);
                holo::skip_rects(|v| assert_eq!(v, &[canvas(r).unwrap()]));
                let receipt = text(&buf);
                assert!(!receipt.contains('▀'));
                for token in [
                    "8660 ft",
                    "75.6 in",
                    "+59.3 in",
                    "NO INTERP / NO FORECAST",
                    "F PEAK 05-07",
                ] {
                    assert!(receipt.contains(token), "{token}");
                }
                let mut bytes = Vec::new();
                kitty::flush_pending(&mut bytes).unwrap();
                assert!(bytes.len() > 1000 && kitty_images.insert(bytes));
            });
        }
        assert_eq!((blocks.len(), kitty_images.len()), (5, 5));
        holo::begin_frame(Default::default(), false, false, false);
    }

    #[test]
    fn compact_receipts_are_ascii_and_unpickable() {
        let snapshots = BTreeMap::new();
        let track = Tracking::default();
        let mut st = SceneState::demo_for_test(&snapshots, &track);
        for (w, h, ascii, reduced) in [
            (0, 0, false, false),
            (10, 5, false, false),
            (46, 14, false, false),
            (88, 24, false, false),
            (120, 34, true, false),
            (120, 34, false, true),
        ] {
            holo::begin_frame(Default::default(), ascii, reduced, false);
            let r = Rect::new(2, 1, w, h);
            st.ascii = ascii;
            st.reduced_color = reduced;
            let mut buf = Buffer::empty(r);
            render(&mut buf, r, &st);
            let receipt = text(&buf);
            assert!(receipt.is_ascii());
            if w == 10 {
                assert!(receipt.contains("WY22 16.3") && receipt.contains("WY23 75.6"));
            }
            assert_eq!(pick(r, 88, 10, &st), None);
            holo::skip_rects(|v| assert!(v.is_empty()));
            if w >= 46 {
                for token in [
                    "462 04-01",
                    "WY2022 SWE 16.3 in / DEPTH 33 in",
                    "WY2023 SWE 75.6 in / DEPTH 189 in",
                    "NO INTERP / NO FORECAST",
                ] {
                    assert!(receipt.contains(token), "{token}");
                }
            }
        }
        holo::begin_frame(Default::default(), false, false, false);
    }
}
