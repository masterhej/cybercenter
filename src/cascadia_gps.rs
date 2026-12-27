//! Regional NGL daily GPS solutions from July through October 1999.
//! Vectors describe station positions without inferring a cause.
use crate::{
    holo::{
        self,
        cache::{self, BackdropKey},
        color_rgb,
        fb::PixelFb,
        stage25d::{self, Box3D, StageBox25, lerp_rgb as mix},
    },
    input::OrbitCamera,
    keymap::WidgetOp,
    scenes::SceneState,
    theme::{self, bold, fg, row, write},
};
use ratatui::{buffer::Buffer, layout::Rect, style::Style};
use std::sync::OnceLock;

pub(crate) const URL: &str = "https://geodesy.unr.edu/";
const TAG: u16 = 1013;
const DAILY: &[u8] = include_bytes!(concat!(env!("WORLDDATA_COMPRESSED_DIR"), "/daily.csv.zlib"));
const COASTS: &[u8] = include_bytes!(concat!(
    env!("WORLDDATA_COMPRESSED_DIR"),
    "/cascadia-coasts.txt.zlib"
));
const DAYS: usize = 107;
const EXAMPLE: usize = 82;
const WEST: f32 = -125.25;
const EAST: f32 = -121.85;
const SOUTH: f32 = 47.95;
const NORTH: f32 = 49.60;
type Ink = [u8; 3];
type Pt = (f32, f32);
const LIMIT: [f32; 3] = [12., 12., 26.];
const AXIS: [&str; 3] = ["E", "N", "U"];

struct Site {
    id: &'static str,
    place: &'static str,
    lon: f64,
    lat: f64,
}
const SITES: [Site; 4] = [
    Site {
        id: "NANO",
        place: "NANOOSE / BC",
        lon: -124.08648,
        lat: 49.29481,
    },
    Site {
        id: "ALBH",
        place: "ALBERT HEAD / BC",
        lon: -123.48747,
        lat: 48.38978,
    },
    Site {
        id: "SEDR",
        place: "SEDRO-WOOLLEY / WA",
        lon: -122.22385,
        lat: 48.52156,
    },
    Site {
        id: "NEAH",
        place: "NEAH BAY AREA / WA",
        lon: -124.62491,
        lat: 48.29786,
    },
];
struct Region {
    sites: [Site; 4],
    bounds: [f32; 5], // west, south, east, north and graticule interval
    daily: &'static [u8],
    coast: &'static [u8],
}

macro_rules! regions {
    ($(($key:literal, $name:literal, $region:literal, $bounds:expr,
        ($a:literal,$aa:literal,$ay:literal,$ax:literal),
        ($b:literal,$bb:literal,$by:literal,$bx:literal),
        ($c:literal,$cc:literal,$cy:literal,$cx:literal),
        ($d:literal,$dd:literal,$dy:literal,$dx:literal),
    ),)+) => {
        pub(crate) const PLACES: &[crate::places::Place] = &[
            crate::places::Place::new("cascadia", "Cascadia", "British Columbia / Washington",
                "GPS mm / Jul-Oct 1999 / NANO ALBH SEDR NEAH", "https://geodesy.unr.edu/NGLStationPages/stations/ALBH.sta")
                .coords(48.38978, -123.48747)
                .aliases("Nanoose Albert Head Sedro-Woolley Neah Bay Canada"),
            $(crate::places::Place::new($key, $name, $region,
                concat!("GPS mm / Jul-Oct 1999 / ",$a," ",$b," ",$c," ",$d),
                concat!("https://geodesy.unr.edu/NGLStationPages/stations/", $b, ".sta"))
                .coords($by,$bx)
                .aliases(concat!($aa," ",$bb," ",$cc," ",$dd)),)+
        ];
        const REGIONS: &[Region] = &[
            Region {sites:SITES,bounds:[WEST,SOUTH,EAST,NORTH,0.5],daily:DAILY,coast:COASTS},
            $(Region {
                sites: [
                    Site {id:$a,place:$aa,lon:$ax,lat:$ay},
                    Site {id:$b,place:$bb,lon:$bx,lat:$by},
                    Site {id:$c,place:$cc,lon:$cx,lat:$cy},
                    Site {id:$d,place:$dd,lon:$dx,lat:$dy},
                ],
                bounds:$bounds,
                daily:include_bytes!(concat!(env!("WORLDDATA_FIXTURES_DIR"), "/cascadia_gps/", $key, ".daily.z")),
                coast:include_bytes!(concat!(env!("WORLDDATA_FIXTURES_DIR"), "/cascadia_gps/", $key, ".coast.z")),
            },)+
        ];
    }
}
include!(concat!(
    env!("WORLDDATA_FIXTURES_DIR"),
    "/cascadia_gps/regions.in"
));

#[derive(Clone, Copy)]
struct Fix {
    rel: [f64; 3],
    formal: [f64; 3],
}
struct Archive {
    fixes: [[Option<Fix>; DAYS]; 4],
    groups: [u8; DAYS],
    means: [[f64; 3]; 4],
    counts: [usize; 2],
    coasts: Vec<Vec<World>>,
    limits: [f32; 3],
}
fn date(i: usize) -> String {
    let (m, d) = match i {
        0..31 => (7, i + 1),
        31..62 => (8, i - 30),
        62..92 => (9, i - 61),
        _ => (10, i - 91),
    };
    format!("1999-{m:02}-{d:02}")
}
fn day(s: &str) -> usize {
    let m = &s[5..7];
    let d = s[8..10].parse::<usize>().unwrap();
    let offset = match m {
        "07" => 0,
        "08" => 31,
        "09" => 62,
        "10" => 92,
        _ => unreachable!(),
    };
    offset + d - 1
}

fn difference(fixes: &[Option<Fix>; DAYS], groups: &[u8; DAYS]) -> [f64; 3] {
    let mean = |group| {
        let mut sum = [0.; 3];
        let mut n = 0;
        for (fix, &g) in fixes.iter().zip(groups) {
            if g == group {
                let sample = fix.expect("reference dates shared by all stations");
                for (total, v) in sum.iter_mut().zip(sample.rel) {
                    *total += v;
                }
                n += 1;
            }
        }
        assert!(n > 0);
        sum.map(|x| x / f64::from(n))
    };
    let aug = mean(1);
    let sep = mean(2);
    std::array::from_fn(|j| sep[j] - aug[j])
}

impl Archive {
    fn read(region: &Region) -> Self {
        let mut out = Archive {
            fixes: [[None; DAYS]; 4],
            groups: [0; DAYS],
            means: [[0.; 3]; 4],
            counts: [0; 2],
            coasts: crate::asset_codec::land_rings(region.coast, |x, y| region.datum(x, y)),
            limits: LIMIT,
        };
        for line in crate::asset_codec::inflate_zlib_str(region.daily)
            .lines()
            .skip(1)
        {
            let c: [&str; 9] = line.split(',').collect::<Vec<_>>().try_into().unwrap();
            let i = region.sites.iter().position(|s| s.id == c[0]).unwrap();
            let d = day(c[1]);
            let group = match c[2] {
                "" => 0,
                "A" => 1,
                "B" => 2,
                _ => unreachable!(),
            };
            assert!(out.fixes[i][d].is_none());
            if group != 0 {
                assert!(out.groups[d] == 0 || out.groups[d] == group);
                out.groups[d] = group;
            }
            out.fixes[i][d] = Some(Fix {
                rel: std::array::from_fn(|j| c[3 + j].parse().unwrap()),
                formal: std::array::from_fn(|j| c[6 + j].parse().unwrap()),
            });
        }
        for (i, m) in out.means.iter_mut().enumerate() {
            *m = difference(&out.fixes[i], &out.groups);
        }
        out.counts = [1, 2].map(|g| out.groups.iter().filter(|&&x| x == g).count());
        out.expand_limits();
        out
    }

    // Both modes of each region use a common scale for all four stations.
    // Preserve the original ranges as minima and include the full whiskers.
    fn expand_limits(&mut self) {
        for sample in self.fixes.iter().flatten().flatten() {
            for (axis, limit) in self.limits.iter_mut().enumerate() {
                let end = sample.rel[axis].abs() + sample.formal[axis];
                *limit = limit.max((end / 2.).ceil() as f32 * 2.);
            }
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum Pick {
    Station(usize),
    Day(usize),
}
#[derive(Clone, Copy, Debug)]
pub(crate) struct Ctrl {
    place: usize,
    site: usize,
    day: usize,
    component: usize,
    compare: bool,
    tour: Option<u64>,
}
impl Default for Ctrl {
    fn default() -> Self {
        Self {
            site: 1,
            place: 0,
            day: EXAMPLE,
            component: 0,
            compare: false,
            tour: None,
        }
    }
}
impl Ctrl {
    pub(crate) fn is_3d(self) -> bool {
        true
    }

    fn resolved(self, t: u64) -> Self {
        self.tour.map_or(self, |start| Self {
            day: (self.day + ((t.saturating_sub(start) / 11) % DAYS as u64) as usize) % DAYS,
            ..self
        })
    }
    pub(crate) fn set(&mut self, pick: Pick, tick: u64) {
        *self = self.resolved(tick);
        self.tour = None;
        match pick {
            Pick::Station(i) => self.site = i.min(SITES.len() - 1),
            Pick::Day(d) => self.day = d.min(DAYS - 1),
        }
    }
    pub(crate) fn action(&mut self, op: WidgetOp, tick: u64) {
        let c = self.resolved(tick);
        match op {
            WidgetOp::Tab(d) => self.set(Pick::Day(c.day.saturating_add_signed(d.into())), tick),
            WidgetOp::Item(d) => self.set(
                Pick::Station(
                    (c.site as isize + isize::from(d)).rem_euclid(SITES.len() as isize) as usize,
                ),
                tick,
            ),
            WidgetOp::View => self.component = (self.component + 1) % AXIS.len(),
            WidgetOp::Verb => self.compare = !self.compare,
            WidgetOp::Tour => {
                *self = c;
                self.tour = self.tour.is_none().then_some(tick);
            }
            _ => {}
        }
    }
    fn fix(self, i: usize) -> Option<Fix> {
        self.archive().fixes[i][self.day]
    }
    fn mode(self) -> &'static str {
        if self.compare {
            "SEP - AUG"
        } else {
            "DAY - AUG"
        }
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
    fn hit(self, (x, y): Pt) -> Option<Pt> {
        ((self.0..self.2).contains(&x) && (self.1..self.3).contains(&y)).then_some((
            (x - self.0) / (self.2 - self.0),
            (y - self.1) / (self.3 - self.1),
        ))
    }
    fn inside(self, f: &PixelFb) -> [usize; 4] {
        let to = |c: f32, n: usize| (c * n as f32).round() as usize;
        [
            to(self.0, f.w),
            to(self.1, f.h),
            to(self.2, f.w),
            to(self.3, f.h),
        ]
    }
}

fn xy(f: &PixelFb, p: Pt) -> Pt {
    (p.0 * f.w as f32, p.1 * f.h as f32)
}
fn line(f: &mut PixelFb, a: Pt, b: Pt, ink: Ink, alpha: f32) {
    f.line_aa(xy(f, a), xy(f, b), ink, 0.73, 2.45, alpha, false);
}
fn fill(f: &mut PixelFb, pane: Pane, ink: Ink, alpha: f32) {
    let [x, y, r, b] = pane.inside(f);
    f.fill_rect_over(x, y, r - x, b - y, ink, alpha);
}
fn ring(f: &mut PixelFb, p: Pt, radius: f32, ink: Ink, alpha: f32) {
    let (x, y) = xy(f, p);
    f.ring_aa(x, y, radius, ink, 0.95, 2.8, alpha, false);
}
fn axis(i: usize, n: usize) -> f32 {
    (i as f32 + 0.5) / n as f32
}
fn index(p: f32, n: usize) -> usize {
    ((p * n as f32) as usize).min(n - 1)
}
fn canvas(r: Rect) -> Option<Rect> {
    (r.width >= 88 && r.height >= 25).then(|| Rect::new(r.x, r.y + 3, r.width, r.height - 4))
}
fn label(buf: &mut Buffer, r: Rect, (x, y): Pt, text: &str, style: Style) {
    let dx = (x * f32::from(r.width)) as u16;
    write(
        buf,
        Rect::new(
            r.x + dx,
            r.y + (y * f32::from(r.height)) as u16,
            r.width - dx,
            1,
        ),
        text,
        style,
    );
}
#[derive(Clone, Copy)]
struct Inks {
    night: Ink,
    pane: Ink,
    grid: Ink,
    coast: Ink,
    station: [Ink; 4],
    axis: [Ink; 3],
    target: Ink,
    warn: Ink,
    white: Ink,
}
impl Inks {
    fn from_pal(p: crate::palette::Palette) -> Self {
        let night = color_rgb(p.night_bg);
        let edge = color_rgb(p.edge);
        let primary = color_rgb(p.primary);
        let secondary = color_rgb(p.secondary);
        let white = color_rgb(p.text);
        let target = color_rgb(p.reticle);
        let warn = color_rgb(p.warn);
        let bright = mix(primary, white, 0.64);
        let mid = mix(mix(secondary, white, 0.32), night, 0.15);
        let low = mix(mix(target, white, 0.26), night, 0.30);
        Self {
            night,
            pane: mix(night, edge, 0.24),
            grid: mix(edge, secondary, 0.38),
            coast: mix(secondary, white, 0.28),
            station: [bright, mid, low, mix(warn, night, 0.55)],
            axis: [bright, mid, low],
            target,
            warn,
            white,
        }
    }
}

const ROOM: Pane = Pane(0.104, 0.01, 0.516, 0.56);
const RAIL: Pane = Pane(0.628, 0., 0.995, 20. / 21.);
const STRIPS: [Pane; 3] = [
    Pane(0.085, 0.60, 0.606, 0.702),
    Pane(0.085, 0.718, 0.606, 0.820),
    Pane(0.085, 0.836, 0.606, 0.938),
];
const BOUNDS: Box3D = Box3D::new(-1.30, 1.30, -0.40, 0.78, -1.05, 1.05);
const VEC: f32 = 0.057;
const LIFT: f32 = 0.020;
type World = (f32, f32, f32);

fn angles(cam: OrbitCamera) -> (i16, i16) {
    // Clamp in integer steps so rounding cannot carry us past the safe limits.
    let yaw = ((-0.26 + cam.yaw_off) * 96.).round().clamp(-103., 103.);
    let pitch = ((0.69 + cam.pitch_off) * 96.).round().clamp(16., 99.);
    (yaw as i16, pitch as i16)
}
fn cam_key(cam: OrbitCamera) -> u64 {
    let (yaw, pitch) = angles(cam);
    (u64::from(yaw as u16) << 16) | u64::from(pitch as u16)
}
fn stage(cam: OrbitCamera, w: f32, h: f32) -> StageBox25 {
    let (yaw, pitch) = angles(cam);
    StageBox25::fit(
        f32::from(yaw) / 96.,
        f32::from(pitch) / 96.,
        24.,
        BOUNDS,
        [ROOM.0 * w, ROOM.1 * h, (1. - ROOM.2) * w, (1. - ROOM.3) * h],
        w,
        h,
    )
}

impl Region {
    // Local tangent-plane approximation. North recedes into the table.
    fn datum(&self, lon: f32, lat: f32) -> World {
        let [west, south, east, north, _] = self.bounds;
        let lat0 = (north + south) * 0.5;
        let cos_lat = lat0.to_radians().cos();
        let scale = (BOUNDS.x1 - BOUNDS.x0) / ((east - west) * cos_lat);
        (
            (lon - (west + east) * 0.5) * cos_lat * scale,
            0.,
            (lat0 - lat) * scale,
        )
    }
}

impl Ctrl {
    fn read(st: &SceneState) -> Self {
        let mut c = st.tracking.map(|t| t.cascadia_gps).unwrap_or_default();
        let i = crate::places::index(st);
        c.place = if i < REGIONS.len() { i } else { 0 };
        c.resolved(st.tick)
    }

    fn region(self) -> &'static Region {
        &REGIONS[self.place]
    }

    fn archive(self) -> &'static Archive {
        static DATA: [OnceLock<Archive>; REGIONS.len()] =
            [const { OnceLock::new() }; REGIONS.len()];
        DATA[self.place].get_or_init(|| Archive::read(self.region()))
    }

    fn base(self, i: usize) -> World {
        let site = &self.region().sites[i];
        self.region().datum(site.lon as f32, site.lat as f32)
    }

    fn key(self, cam: OrbitCamera) -> u64 {
        ((self.place as u64) << 32) | cam_key(cam)
    }

    fn vector_scale(self) -> f32 {
        let [e, n, _] = self.archive().limits;
        VEC * (LIMIT[0] / e.max(n))
    }

    fn comparison(self, arrow: &str) -> String {
        let [a, b] = self.archive().counts;
        format!("AUG 1-7 n={a} {arrow} SEP 17-23 n={b}")
    }

    fn name(self) -> String {
        PLACES[self.place].name.to_ascii_uppercase()
    }
}

fn graticule(low: f32, high: f32, step: f32) -> impl Iterator<Item = f32> {
    let start = (low / step).floor() as i32 + 1;
    let end = (high / step).ceil() as i32;
    (start..end).map(move |x| x as f32 * step)
}

fn rim(f: &mut PixelFb, q: [Pt; 4], ink: Ink, a: f32) {
    for i in 0..4 {
        f.line_aa(q[i], q[(i + 1) % 4], ink, 0.58, 1.7, a, false);
    }
}

fn land(f: &mut PixelFb, s: StageBox25, k: Inks, c: Ctrl) {
    let edges: Vec<_> = c
        .archive()
        .coasts
        .iter()
        .flat_map(|ring| ring.windows(2))
        .map(|pair| (s.pt(pair[0]).0, s.pt(pair[1]).0))
        .collect();
    // Even-odd spans after projection retain the inlets and island interiors.
    let mut cuts = Vec::new();
    for y in 0..(ROOM.3 * f.h as f32).ceil() as usize {
        let v = y as f32 + 0.5;
        cuts.clear();
        for &((x0, y0), (x1, y1)) in &edges {
            if (y0 > v) != (y1 > v) {
                cuts.push(x0 + (x1 - x0) * (v - y0) / (y1 - y0));
            }
        }
        cuts.sort_unstable_by(f32::total_cmp);
        for &[a, b] in cuts.as_chunks::<2>().0 {
            f.blend_span_u8(y, a.round() as usize, b.round() as usize, k.coast, 44);
        }
    }
    for (a, b) in edges {
        f.line_aa(a, b, k.coast, 0.42, 0., 0.68, false);
    }
}
fn table(f: &mut PixelFb, s: StageBox25, k: Inks, c: Ctrl) {
    let slab = Box3D::new(BOUNDS.x0, BOUNDS.x1, -0.064, 0., BOUNDS.z0, BOUNDS.z1);
    stage25d::draw_glass_prism(f, &s, slab, k.grid, k.coast, 124, false);
    land(f, s, k, c);
    let [west, south, east, north, step] = c.region().bounds;
    let project = |x, y| s.pt(c.region().datum(x, y)).0;
    for lon in graticule(west, east, step) {
        f.line_aa(
            project(lon, south),
            project(lon, north),
            k.coast,
            0.43,
            0.,
            0.24,
            false,
        );
    }
    for lat in graticule(south, north, step) {
        f.line_aa(
            project(west, lat),
            project(east, lat),
            k.coast,
            0.43,
            0.,
            0.24,
            false,
        );
    }
    let corners = [(west, north), (east, north), (east, south), (west, south)];
    rim(f, corners.map(|(x, y)| project(x, y)), k.grid, 0.9);
    // Project the same east and north displacements as the station arrows.
    let origin = xy(f, (0.069, 0.096));
    let (cx, cy) = s.pt((0., 0., 0.)).0;
    let v = 5. * c.vector_scale();
    for (i, p) in [(v, 0., 0.), (0., 0., -v)].into_iter().enumerate() {
        let (x, y) = s.pt(p).0;
        arrow(
            f,
            origin,
            (origin.0 + x - cx, origin.1 + y - cy),
            k.axis[i],
            1.,
        );
    }
}

fn arrow(f: &mut PixelFb, (x, y): Pt, end: Pt, col: Ink, gain: f32) {
    let (dx, dy) = (end.0 - x, end.1 - y);
    let mag = dx.hypot(dy);
    if mag < 0.01 {
        return;
    }
    let (u, v) = (dx / mag, dy / mag);
    let head = (mag * 0.42).min(8.);
    let wing = |sign: f32| (end.0 - head * (u - sign * v), end.1 - head * (v + sign * u));
    f.line_aa((x, y), end, col, 0.95, 3.1, gain, false);
    f.fill_tri_over(end, wing(0.56), wing(-0.56), col, gain);
}

fn prism(f: &mut PixelFb, s: StageBox25, origin: World, height: f32, col: Ink, k: Inks) {
    let (x, _, z) = origin;
    let body = Box3D::new(x - 0.068, x + 0.068, 0., height, z - 0.068, z + 0.068);
    let shine = mix(col, k.white, 0.54);
    if height >= 0. {
        stage25d::draw_glass_prism(f, &s, body, col, shine, 190, false);
        return;
    }
    // The submerged end must be visible *through* the two glass walls.
    let [a, b, c, d, e, g, h, j] = body.corners().map(|p| s.pt(p).0);
    let floor = [e, g, h, j];
    let side = if s.cam.sin_y > 0. {
        [b, c, h, g]
    } else {
        [a, d, j, e]
    };
    stage25d::fill_scan_quad(f, floor, shine, 204);
    rim(f, floor, shine, 0.8);
    for (q, ink) in [(side, mix(col, k.night, 0.42)), ([d, c, h, j], col)] {
        stage25d::fill_scan_quad(f, q, ink, 145);
        rim(f, q, col, 0.72);
    }
    rim(f, [a, b, c, d], shine, 0.91);
}
fn vertical(f: &mut PixelFb, s: StageBox25, p: World, fix: Fix, col: Ink, k: Inks, lift: f32) {
    let up = fix.rel[2] as f32 * lift;
    let err = fix.formal[2] as f32 * lift;
    prism(f, s, p, up, col, k);
    let at = |y| s.pt((p.0, y, p.2)).0;
    let ends = [at(up - err), at(up + err)];
    f.line_aa(ends[0], ends[1], k.white, 0.58, 1.4, 0.94, false);
    let cap = (s.cam.scale * 0.043).max(0.7);
    for (x, y) in ends {
        f.line_aa((x - cap, y), (x + cap, y), k.white, 0.63, 1., 0.95, false);
    }
}
fn horizontal(f: &mut PixelFb, s: StageBox25, i: usize, c: Ctrl, k: Inks) {
    let (x, _, z) = c.base(i);
    let scale = c.vector_scale();
    let at = |e: f64, n: f64| (x + e as f32 * scale, 0., z - n as f32 * scale);
    let start = s.pt(c.base(i)).0;
    if c.compare {
        let [e, n, _] = c.archive().means[i];
        let col = if e < 0. { k.warn } else { k.coast };
        arrow(f, start, s.pt(at(e, n)).0, col, 1.);
        return;
    }
    let Some(Fix {
        rel: [e, n, _],
        formal: [se, sn, _],
    }) = c.fix(i)
    else {
        return;
    };
    let tip = at(e, n);
    let ink = mix(k.station[i], k.white, 0.38);
    arrow(f, start, s.pt(tip).0, ink, 0.97);
    // Marginal standard deviations only. No inferred E-N covariance.
    stage25d::draw_plane_ring(
        f,
        &s,
        tip,
        se as f32 * scale,
        sn as f32 * scale,
        ink,
        0.5,
        0.75,
        0,
    );
    for (j, (a, b)) in [
        (at(e - se, n), at(e + se, n)),
        (at(e, n - sn), at(e, n + sn)),
    ]
    .into_iter()
    .enumerate()
    {
        let col = if c.component == j { k.white } else { k.axis[j] };
        f.line_aa(s.pt(a).0, s.pt(b).0, col, 0.62, 1.4, 0.97, false);
    }
}

// Assign two callouts on each side in projected order, even at extreme yaw.
fn callouts(s: StageBox25, c: Ctrl) -> [Pt; 4] {
    let mut order = [0, 1, 2, 3];
    let pos = |i| s.pt(c.base(i)).0;
    order.sort_by(|&a, &b| pos(a).0.total_cmp(&pos(b).0));
    let mut out = [(0., 0.); 4];
    for (side, pair) in order.as_chunks_mut::<2>().0.iter_mut().enumerate() {
        pair.sort_by(|&a, &b| pos(a).1.total_cmp(&pos(b).1));
        let x = [0.022, 0.538][side];
        out[pair[0]] = (x, 0.185);
        out[pair[1]] = (x, 0.396);
    }
    out
}

fn glyph(f: &mut PixelFb, (x, y): Pt, radius: f32, i: usize, color: Ink) {
    if i == 0 {
        f.ring_aa(x, y, radius, color, 0.7, 1.5, 0.94, false);
        return;
    }
    let n = if i == 3 { 3 } else { 4 };
    let rotation = if i == 2 { 0.125 } else { -0.25 };
    let vertex = |j| {
        let angle = std::f32::consts::TAU * (rotation + j as f32 / n as f32);
        (x + radius * angle.cos(), y + radius * angle.sin())
    };
    for j in 0..n {
        f.line_aa(vertex(j), vertex(j + 1), color, 0.74, 1.5, 0.96, false);
    }
}
fn marker_radius(s: StageBox25) -> f32 {
    (s.cam.scale * 0.122).max(1.65)
}

fn station(f: &mut PixelFb, s: StageBox25, c: Ctrl, i: usize, k: Inks) {
    let p = c.base(i);
    let color = k.station[i];
    let r = marker_radius(s);
    let (x, y) = s.pt(p).0;
    if c.site == i {
        f.ring_aa(x, y, r * 1.6, k.target, 0.78, 3., 0.88, false);
    }
    if let Some(fix) = c.fix(i) {
        let ink = if c.component == 2 {
            mix(color, k.white, 0.4)
        } else {
            color
        };
        stage25d::draw_plane_ring(f, &s, p, 0.16, 0.16, color, 0.9, 1., 0);
        vertical(
            f,
            s,
            p,
            fix,
            ink,
            k,
            LIFT * (LIMIT[2] / c.archive().limits[2]),
        );
        glyph(f, (x, y), r, i, mix(color, k.white, 0.27));
    } else {
        // Keep the opening hollow. The marks are separated even at low DPI.
        for j in 0..6 {
            let at = |u: f32| {
                let a = std::f32::consts::TAU * (j as f32 + u) / 6.;
                (x + r * a.cos(), y + r * a.sin())
            };
            f.line_aa(at(0.), at(0.55), k.warn, 0.7, 0., 1., false);
        }
    }
    horizontal(f, s, i, c, k);
}
fn stations(f: &mut PixelFb, s: StageBox25, c: Ctrl, k: Inks) {
    for (i, (x, y)) in callouts(s, c).into_iter().enumerate() {
        let left = x < ROOM.0;
        let anchor = xy(f, (if left { ROOM.0 } else { ROOM.2 }, y + 0.016));
        let (cx, cy) = s.pt(c.base(i)).0;
        let join = (anchor.0 * 0.72 + cx * 0.28, anchor.1);
        // Stop at the marker rim, leaving missing observations hollow.
        let (dx, dy) = (join.0 - cx, join.1 - cy);
        let t = (marker_radius(s) / dx.hypot(dy).max(0.01)).min(1.);
        let end = (cx + t * dx, cy + t * dy);
        let a = if c.site == i { 0.9 } else { 0.47 };
        for (p, q) in [(anchor, join), (join, end)] {
            f.line_aa(p, q, k.station[i], 0.53, 1., a, false);
        }
        f.dot_glow(anchor.0, anchor.1, k.station[i], 0.9, 2.8, a, true);
    }
    let mut order = [0, 1, 2, 3];
    order.sort_by(|&a, &b| s.pt(c.base(a)).1.total_cmp(&s.pt(c.base(b)).1));
    for i in order {
        station(f, s, c, i, k);
    }
}

fn strip_grid(f: &mut PixelFb, p: Pane, i: usize, k: Inks, c: Ctrl) {
    fill(f, p, k.pane, 0.93);
    // Shade the whole seven-day windows, notch only the common dates.
    for (first, ink) in [(31, k.coast), (78, k.warn)] {
        let l = first as f32 / DAYS as f32;
        let r = (first + 7) as f32 / DAYS as f32;
        fill(f, Pane(p.pt(l, 0.).0, p.1, p.pt(r, 0.).0, p.3), ink, 0.16);
        for x in [l, r] {
            line(f, p.pt(x, 0.), p.pt(x, 1.), ink, 0.4);
        }
        for d in first..first + 7 {
            if c.archive().groups[d] != 0 {
                let u = axis(d, DAYS);
                line(f, p.pt(u, 0.), p.pt(u, 0.12), ink, 0.85);
            }
        }
    }
    for d in [0, 31, 62, 92, 107] {
        let u = d as f32 / DAYS as f32;
        line(f, p.pt(u, 0.), p.pt(u, 1.), k.grid, 0.64);
    }
    line(f, p.pt(0., 0.5), p.pt(1., 0.5), k.axis[i], 0.36);
}
fn trace(f: &mut PixelFb, p: Pane, c: Ctrl, i: usize, k: Inks) {
    let active = c.component == i;
    let ink = k.axis[i];
    if active {
        fill(f, p, ink, 0.08);
        line(f, p.pt(0., 1.), p.pt(1., 1.), ink, 0.54);
    }
    let cursor = axis(c.day, DAYS);
    line(f, p.pt(cursor, 0.), p.pt(cursor, 1.), k.target, 0.81);
    let mut last = None;
    for (d, fix) in c.archive().fixes[c.site].iter().enumerate() {
        let u = axis(d, DAYS);
        let Some(fix) = fix else {
            last = None;
            continue;
        };
        let pos = |v: f64| p.pt(u, 0.5 - v as f32 / (2. * c.archive().limits[i]));
        let (v, e) = (fix.rel[i], fix.formal[i]);
        let dot = pos(v);
        let a = if active { 0.98 } else { 0.73 };
        if let Some(prev) = last {
            line(f, prev, dot, ink, a);
        }
        last = Some(dot);
        let ends = [pos(v - e), pos(v + e)];
        f.line_aa(
            xy(f, ends[0]),
            xy(f, ends[1]),
            ink,
            0.47,
            0.,
            a * 0.76,
            false,
        );
        let (x, y) = xy(f, dot);
        f.dot_glow(x, y, ink, 0.74, 1.6, a, false);
        if d == c.day {
            line(f, ends[0], ends[1], k.white, 0.98);
            for (x, y) in ends {
                line(f, (x - 0.003, y), (x + 0.003, y), k.white, 0.98);
            }
            ring(f, dot, (f.h as f32 * 0.012).clamp(1., 5.), k.white, 0.95);
        }
    }
    // Neighbouring samples share pixels in halfblock mode. Keep the gap ticks on top.
    for (d, fix) in c.archive().fixes[c.site].iter().enumerate() {
        if fix.is_none() {
            let u = axis(d, DAYS);
            line(f, p.pt(u, 0.71), p.pt(u, 1.), k.warn, 0.98);
        }
    }
}
fn card(i: usize) -> Pane {
    let y = |j: usize| RAIL.pt(0., j as f32 / 4.).1;
    Pane(RAIL.0, y(i), RAIL.2, y(i + 1))
}
fn cards(f: &mut PixelFb, c: Ctrl, k: Inks) {
    for i in 0..4 {
        let p = card(i);
        let ink = k.station[i];
        let selected = i == c.site;
        fill(f, p, ink, if selected { 0.18 } else { 0.055 });
        let accent = if selected { k.target } else { ink };
        line(f, p.pt(0., 0.), p.pt(0., 1.), accent, 0.96);
        line(f, p.pt(0., 0.), p.pt(1., 0.), accent, 0.45);
        glyph(
            f,
            xy(f, p.pt(0.942, 0.112)),
            (f.h as f32 * 0.014).clamp(1., 7.),
            i,
            ink,
        );
    }
}
fn draw(f: &mut PixelFb, c: Ctrl, cam: OrbitCamera) {
    let pal = theme::pal();
    let k = Inks::from_pal(pal);
    let s = stage(cam, f.w as f32, f.h as f32);
    let key = BackdropKey {
        tag: TAG,
        w: f.w as u16,
        h: f.h as u16,
        pal_hash: holo::palette_hash(pal),
        params: c.key(cam),
    };
    cache::get_or_render(f, key, cam.moving(), |f| {
        f.fill_bg(k.night);
        stage25d::draw_chamber_frame(f, k.grid, k.coast);
        table(f, s, k, c);
        for (i, p) in STRIPS.into_iter().enumerate() {
            strip_grid(f, p, i, k, c);
        }
    });
    stations(f, s, c, k);
    cards(f, c, k);
    for (i, p) in STRIPS.into_iter().enumerate() {
        trace(f, p, c, i, k);
    }
}

fn daily(fix: Fix, j: usize, plus_minus: &str) -> String {
    format!(
        "{} {:+.6} {plus_minus} {:.3} mm",
        AXIS[j], fix.rel[j], fix.formal[j]
    )
}
fn delta(c: Ctrl, i: usize) -> String {
    let [e, n, u] = c.archive().means[i];
    format!("E{e:+.3} N{n:+.3} U{u:+.3}")
}
fn card_labels(buf: &mut Buffer, r: Rect, c: Ctrl, i: usize) {
    let p = theme::pal();
    let slot = |j| card(i).pt(0.055, axis(j, 5));
    let style = if c.site == i {
        bold(p.primary)
    } else {
        bold(p.secondary)
    };
    let site = &c.region().sites[i];
    let [a, b] = c.archive().counts;
    let heading = format!("{} {a}/{b} {}", site.id, site.place);
    label(buf, r, slot(0), &heading, style);
    if let Some(fix) = c.fix(i) {
        for j in 0..3 {
            let style = if j == c.component {
                bold(p.text)
            } else {
                fg(p.muted)
            };
            label(buf, r, slot(j + 1), &daily(fix, j, "±"), style);
        }
    } else {
        label(buf, r, slot(2), "NO OBS / DAILY GAP", bold(p.warn));
    }
    let style = if c.compare && c.archive().means[i][0] < 0. {
        bold(p.warn)
    } else {
        fg(p.secondary)
    };
    label(buf, r, slot(4), &format!("Δ {} mm", delta(c, i)), style);
}
fn station_label(buf: &mut Buffer, a: Rect, c: Ctrl, i: usize, (x, y): Pt) {
    let p = theme::pal();
    let style = if i == c.site {
        bold(p.primary)
    } else {
        fg(p.text)
    };
    label(buf, a, (x, y), c.region().sites[i].id, style);
    let detail = (x, y + 0.052);
    if c.fix(i).is_none() {
        label(buf, a, detail, "NO OBS", bold(p.warn));
    } else if c.compare {
        let (direction, ink) = if c.archive().means[i][0] < 0. {
            ("WEST", p.warn)
        } else {
            ("EAST", p.secondary)
        };
        label(buf, a, detail, direction, bold(ink));
    }
}
fn labels(buf: &mut Buffer, a: Rect, c: Ctrl, s: StageBox25) {
    let p = theme::pal();
    label(buf, a, (0.02, 0.018), "VEC 5 mm", bold(p.secondary));
    for (i, pos) in callouts(s, c).into_iter().enumerate() {
        station_label(buf, a, c, i, pos);
        card_labels(buf, a, c, i);
    }
    label(
        buf,
        a,
        (0.639, 0.975),
        "IGS20 NA / NO SLIP INVERSION",
        fg(p.muted),
    );
    for (i, b) in STRIPS.into_iter().enumerate() {
        let style = if i == c.component {
            bold(p.primary)
        } else {
            fg(p.muted)
        };
        label(
            buf,
            a,
            (0.01, b.pt(0., 0.5).1),
            &format!("{} ±{}", AXIS[i], c.archive().limits[i]),
            style,
        );
    }
    for (day, name) in [(0, "JUL"), (31, "AUG"), (62, "SEP"), (92, "OCT")] {
        let (x, _) = STRIPS[2].pt(day as f32 / DAYS as f32, 1.);
        label(buf, a, (x, 0.967), name, fg(p.muted));
    }
}

fn frame_size(a: Rect) -> (usize, usize) {
    holo::grid::pixels(a)
}
fn panel(buf: &mut Buffer, a: Rect, c: Ctrl, cam: OrbitCamera) {
    let p = theme::pal();
    let rgb = |col| {
        let [r, g, b] = color_rgb(col);
        u64::from(u32::from_be_bytes([0, r, g, b]))
    };
    let sig = holo::sig_hash(&[
        u64::from(TAG),
        c.day as u64,
        c.site as u64,
        c.component as u64,
        u64::from(c.compare),
        u64::from(c.tour.is_some()),
        c.tour.unwrap_or_default(),
        c.key(cam),
        u64::from(holo::palette_hash(p)),
        rgb(p.reticle),
        rgb(p.muted),
    ]);
    holo::grid::present(buf, a, sig, |f| draw(f, c, cam));
}
fn wrap_ascii(buf: &mut Buffer, r: Rect, y: &mut u16, text: &str) {
    let mut rest = text;
    let width = usize::from(r.width);
    while *y < r.height && !rest.is_empty() {
        let end = if rest.len() > width {
            rest[..=width].rfind(' ').unwrap_or(width)
        } else {
            rest.len()
        };
        write(buf, row(r, *y), &rest[..end], fg(theme::pal().muted));
        *y += 1;
        rest = rest[end..].trim_start();
    }
}
fn compact_daily(buf: &mut Buffer, r: Rect, c: Ctrl) -> u16 {
    let p = theme::pal();
    let Some(fix) = c.fix(c.site) else {
        write(buf, row(r, 1), "NO OBS", bold(p.warn));
        return 2;
    };
    let mut y = 1;
    for (j, axis) in AXIS.iter().enumerate() {
        let style = if j == c.component {
            bold(p.text)
        } else {
            fg(p.secondary)
        };
        let value = fix.rel[j];
        let reading = match r.width {
            25.. => daily(fix, j, "+/-"),
            19.. => format!("{axis}{value:+.6}+/-{:.3}", fix.formal[j]),
            _ => format!("{axis}{value:+.6}"),
        };
        if reading.len() > usize::from(r.width) {
            wrap_ascii(buf, r, &mut y, &format!("{axis} {value:+.6}"));
        } else {
            write(buf, row(r, y), &reading, style);
            y += 1;
        }
    }
    if r.width < 19 {
        wrap_ascii(buf, r, &mut y, "mm / SIGMA");
        for (j, axis) in AXIS.iter().enumerate() {
            wrap_ascii(buf, r, &mut y, &format!("{axis} {:.3}", fix.formal[j]));
        }
    } else if r.width < 25 {
        wrap_ascii(buf, r, &mut y, "mm +/-1 SIGMA");
    }
    y
}
fn compact(buf: &mut Buffer, r: Rect, c: Ctrl) {
    let p = theme::pal();
    let site = c.region().sites[c.site].id;
    let day = date(c.day);
    let title = if r.width < 15 {
        format!("{site} {}", &day[5..])
    } else {
        format!("{site} {day}")
    };
    write(buf, row(r, 0), &title, bold(p.primary));
    let mut y = compact_daily(buf, r, c);
    let details = [
        format!("DELTA {} mm", delta(c, c.site)),
        c.comparison("->"),
        "IGS20 NA / NO SLIP INVERSION".into(),
        "DAILY +/-1 SIGMA / NO E-N COV".into(),
        format!("VEC {} / {} focus", c.mode(), AXIS[c.component]),
        format!("NGL {} GPS / 1999", c.name()),
        "A/D Day  W/S Station  V Axis".into(),
        "F Compare  T Tour".into(),
        URL.into(),
    ];
    for text in details {
        wrap_ascii(buf, r, &mut y, &text);
    }
}
pub(crate) fn render(buf: &mut Buffer, r: Rect, st: &SceneState) {
    if r.is_empty() {
        return;
    }
    let c = Ctrl::read(st);
    if let Some((info, area)) = holo::grid::compact(r, st, canvas(r)) {
        let reading = c
            .fix(c.site)
            .map_or_else(|| "NO OBS".into(), |f| daily(f, c.component, "+/-"));
        holo::grid::readings(
            buf,
            info,
            [
                &format!("{} / {}", c.region().sites[c.site].id, date(c.day)),
                &reading,
                &format!("DELTA {} mm", delta(c, c.site)),
            ],
        );
        panel(buf, area, c, st.camera);
        let pal = theme::pal();
        for (i, site) in c.region().sites.iter().enumerate() {
            let p = card(i);
            let value = c
                .fix(i)
                .map_or_else(|| "GAP".into(), |f| format!("{:+.2}", f.rel[c.component]));
            let name = format!("{} {value}", site.id);
            holo::grid::tag(
                buf,
                area,
                [p.0, p.pt(0., 0.5).1, p.2],
                &name,
                if i == c.site { pal.primary } else { pal.muted },
            );
        }
        return;
    }
    let Some(a) = canvas(r).filter(|_| holo::grid::graphical(st)) else {
        compact(buf, r, c);
        return;
    };
    let p = theme::pal();
    theme::fill(buf, row(r, 0), p.bar);
    let lock = if c.tour.is_some() { "TOUR" } else { "LOCK" };
    write(
        buf,
        row(r, 0),
        &format!(
            " {} GPS  /  NGL    {}   {}   {lock}   |   EN {}   U DAILY",
            c.name(),
            c.region().sites[c.site].id,
            date(c.day),
            c.mode()
        ),
        bold(p.primary),
    );
    write(
        buf,
        row(r, 1),
        " DAILY mm from AUG mean   ±1σ FORMAL   NO E-N COV   |   TICKS = GAPS",
        fg(p.muted),
    );
    write(
        buf,
        row(r, 2),
        &format!(
            " Δ {} COMMON DATES   |   {} FOCUS   |   {}",
            c.comparison("→"),
            AXIS[c.component],
            if c.compare {
                "AMBER = WEST"
            } else {
                "DAILY VECTORS"
            }
        ),
        bold(p.secondary),
    );
    panel(buf, a, c, st.camera);
    let (w, h) = frame_size(a);
    labels(buf, a, c, stage(st.camera, w as f32, h as f32));
    write(
        buf,
        row(r, r.height - 1),
        " A/D Day   W/S Station   V E/N/U   F Compare   T Tour   Drag Orbit   Click Select",
        fg(p.muted),
    );
}

pub(crate) fn pick(r: Rect, x: u16, y: u16, st: &SceneState) -> Option<Pick> {
    let a = holo::grid::bounds(r, st, canvas(r))?;
    if !a.contains((x, y).into()) {
        return None;
    }
    let p = (
        axis((x - a.x).into(), a.width.into()),
        axis((y - a.y).into(), a.height.into()),
    );
    if let Some((_, v)) = RAIL.hit(p) {
        return Some(Pick::Station(index(v, 4)));
    }
    for strip in STRIPS {
        if let Some((u, _)) = strip.hit(p) {
            return Some(Pick::Day(index(u, DAYS)));
        }
    }
    let (w, h) = frame_size(a);
    let s = stage(st.camera, w as f32, h as f32);
    let c = Ctrl::read(st);
    let cell = |(x, y): Pt| (x * f32::from(a.width), y * f32::from(a.height) * 2.);
    let (px, py) = cell(p);
    (0..4)
        .map(|i| {
            let (x, y) = s.pt(c.base(i)).0;
            let (x, y) = cell((x / w as f32, y / h as f32));
            (i, (x - px).hypot(y - py))
        })
        .min_by(|a, b| a.1.total_cmp(&b.1))
        .filter(|&(_, d)| d <= 2.6)
        .map(|(i, _)| Pick::Station(i))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::holo::kitty;
    use crate::{palette::ThemeId, tracking::Tracking};
    use std::collections::BTreeMap;

    fn text(buf: &Buffer) -> String {
        buf.content.iter().map(|cell| cell.symbol()).collect()
    }
    fn reset() {
        kitty::set_runtime_caps(kitty::GpuCaps::default());
        holo::begin_frame(kitty::GpuCaps::default(), false, false, false);
    }

    #[test]
    fn reference_dates_and_solutions_are_exact() {
        let c = Ctrl::default();
        let d = c.archive();
        assert_eq!(date(0), "1999-07-01");
        assert_eq!(date(DAYS - 1), "1999-10-15");
        assert_eq!(
            d.fixes.map(|row| row.into_iter().flatten().count()),
            [104, 100, 105, 102]
        );
        let common = |group| {
            (0..DAYS)
                .filter(|&day| d.groups[day] == group)
                .collect::<Vec<_>>()
        };
        assert_eq!(common(1), [31, 36, 37]);
        assert_eq!(common(2), [78, 79, 80, 81, 82, 83, 84]);
        assert_eq!(date(78), "1999-09-17");
        assert_eq!(date(84), "1999-09-23");
        assert_eq!(delta(c, 0), "E+1.711 N-2.579 U+1.734");
        assert_eq!(delta(c, 1), "E-2.407 N-3.726 U+5.251");
        assert_eq!(delta(c, 2), "E-0.433 N-2.921 U-1.140");
        assert_eq!(delta(c, 3), "E+0.526 N-1.155 U+4.219");
        let fix = d.fixes[1][EXAMPLE].unwrap();
        assert_eq!(fix.rel, [-0.934667, -2.597, 1.948667]);
        assert_eq!(fix.formal, [0.927, 1.288, 4.176]);
        assert!(d.fixes[1][32].is_none());
        assert!(d.fixes[3][32].is_some());
        assert_eq!(d.coasts.len(), 47);
        assert_eq!(d.limits, LIMIT);
    }

    fn at(id: &str) -> Ctrl {
        Ctrl {
            place: PLACES.iter().position(|p| p.id == id).unwrap(),
            ..Ctrl::default()
        }
    }

    #[test]
    fn each_region_has_its_own_extent_stations_and_common_dates() {
        let mut sites = std::collections::HashSet::new();
        let mut keys = std::collections::HashSet::new();
        let mut records = 0;
        for place in PLACES {
            let c = at(place.id);
            let data = c.archive();
            assert!(keys.insert(c.key(OrbitCamera::default())));
            assert!(!data.coasts.is_empty());
            assert!(data.counts.into_iter().all(|n| (3..=7).contains(&n)));
            for (i, site) in c.region().sites.iter().enumerate() {
                assert!(sites.insert(site.id));
                let (x, _, z) = c.base(i);
                assert!(x.abs() < BOUNDS.x1 && z.abs() < BOUNDS.z1);
                let n = data.fixes[i].iter().flatten().count();
                assert!((90..=DAYS).contains(&n));
                records += n;
            }
            for (j, group) in data.groups.iter().enumerate() {
                let joint = data.fixes.iter().all(|fixes| fixes[j].is_some());
                let window = matches!(j, 31..=37 | 78..=84);
                assert_eq!(*group > 0, joint && window);
            }
        }
        assert_eq!(sites.len(), 52);
        assert_eq!(records, 5335);
    }

    #[test]
    fn local_baselines_and_formal_sigmas_use_unfilled_observations() {
        let c = at("new-england");
        assert_eq!(c.archive().counts, [6, 5]);
        assert_eq!(c.region().sites[c.site].id, "BRU5");
        let fix = c.fix(c.site).unwrap();
        assert_eq!(fix.rel, [-1.196833, -3.840167, -22.085]);
        assert_eq!(fix.formal, [1.026, 1.337, 4.689]);
        assert!(c.archive().fixes[c.site][31].is_none());
        assert_eq!(at("michigan-huron").archive().counts, [3, 7]);
        for place in PLACES {
            let data = at(place.id).archive();
            for fix in data.fixes.iter().flatten().flatten() {
                for (j, &sigma) in fix.formal.iter().enumerate() {
                    assert!(sigma > 0.);
                    assert!(fix.rel[j].abs() + sigma <= f64::from(data.limits[j]));
                }
            }
        }
    }

    #[test]
    fn orbit_picks_local_stations_and_compact_readout_uses_local_counts() {
        let snapshots = BTreeMap::new();
        reset();
        let r = Rect::new(3, 4, 224, 56);
        let a = canvas(r).unwrap();
        let (w, h) = frame_size(a);
        for place in PLACES {
            let mut tracking = Tracking::default();
            tracking.place = at(place.id).place;
            let mut st = SceneState::demo_for_test(&snapshots, &tracking);
            let c = Ctrl::read(&st);
            assert_eq!(c.place, tracking.place);
            let view = stage(st.camera, w as f32, h as f32);
            for i in 0..4 {
                let (x, y) = view.pt(c.base(i)).0;
                let col = a.x + (x * f32::from(a.width) / w as f32) as u16;
                let row = a.y + (y * f32::from(a.height) / h as f32) as u16;
                assert_eq!(
                    pick(r, col, row, &st),
                    Some(Pick::Station(i)),
                    "{}",
                    place.id
                );
            }
            st.ascii = true;
            let mut buf = Buffer::empty(r);
            render(&mut buf, r, &st);
            let out = text(&buf);
            assert!(out.contains(c.region().sites[1].id));
            assert!(out.contains(&c.comparison("->")));
        }
    }
    #[test]
    fn controls_keep_the_gap_and_the_comparison_independent() {
        let mut c = Ctrl::default();
        assert!(c.is_3d());
        c.action(WidgetOp::Tour, 0);
        assert_eq!(c.resolved(33).day, EXAMPLE + 3);
        c.set(Pick::Day(31), 33);
        c.action(WidgetOp::Tab(1), 33);
        assert_eq!(c.resolved(999).day, 32);
        assert!(c.fix(c.site).is_none());
        c.action(WidgetOp::Verb, 33);
        assert!(c.compare);
        assert!(c.fix(c.site).is_none());
        c.action(WidgetOp::Item(2), 33);
        assert_eq!(c.site, 3);
        assert!(c.fix(c.site).is_some());
        for j in [1, 2, 0] {
            c.action(WidgetOp::View, 33);
            assert_eq!(c.component, j);
        }
        c.action(WidgetOp::Verb, 33);
        assert!(!c.compare);
        assert_eq!(c.day, 32);
    }

    #[test]
    fn missing_day_breaks_trace_and_keeps_the_comparison_receipt() {
        reset();
        let mut f = PixelFb::default();
        let k = Inks::from_pal(theme::pal());
        f.resize_no_clear(DAYS * 12, 100);
        f.fill_bg(k.night);
        // ALBH has observations on both sides of Aug 2. A connecting line
        // would pass through the upper half of this column on the N strip.
        trace(&mut f, Pane(0., 0., 1., 1.), Ctrl::default(), 1, k);
        let changed = |y| {
            let offset = 4 * (y * f.w + 32 * 12 + 6);
            f.rgba[offset..offset + 3] != k.night
        };
        assert!(!(0..65).any(changed));
        assert!((75..95).any(changed));

        let mut tracking = Tracking::default();
        tracking.cascadia_gps.set(Pick::Day(32), 0);
        tracking.cascadia_gps.action(WidgetOp::Verb, 0);
        let snapshots = BTreeMap::new();
        let mut st = SceneState::demo_for_test(&snapshots, &tracking);
        let r = Rect::new(0, 0, 88, 25);
        let mut buf = Buffer::empty(r);
        render(&mut buf, r, &st);
        let out = text(&buf);
        assert!(out.contains("NO OBS / DAILY GAP"));
        assert!(out.contains("Δ E-2.407 N-3.726 U+5.251 mm"));
        assert_eq!(out.matches("EAST").count(), 2);
        reset();
        st.ascii = true;
        let mut buf = Buffer::empty(r);
        render(&mut buf, r, &st);
        let out = text(&buf);
        assert!(out.contains("ALBH 1999-08-02"));
        assert!(out.contains("NO OBS"));
        assert!(out.contains("DELTA E-2.407 N-3.726 U+5.251 mm"));
    }

    #[test]
    fn orbit_and_flat_picks_round_trip() {
        let snapshots = BTreeMap::new();
        let tracking = Tracking::default();
        let mut st = SceneState::demo_for_test(&snapshots, &tracking);
        reset();
        let r = Rect::new(3, 4, 224, 56);
        let a = canvas(r).unwrap();
        let (w, h) = frame_size(a);
        let at = |(x, y): Pt| {
            pick(
                r,
                a.x + (x * f32::from(a.width)) as u16,
                a.y + (y * f32::from(a.height)) as u16,
                &st,
            )
        };
        for (j, strip) in STRIPS.into_iter().enumerate() {
            let d = [0, 32, 106][j];
            assert_eq!(at(strip.pt(axis(d, DAYS), 0.5)), Some(Pick::Day(d)));
        }
        let original = stage(st.camera, w as f32, h as f32);
        st.camera.drag(48, 7);
        let moved = stage(st.camera, w as f32, h as f32);
        assert_ne!(
            original.pt(Ctrl::default().base(0)),
            moved.pt(Ctrl::default().base(0))
        );
        let at = |(x, y): Pt| {
            pick(
                r,
                a.x + (x * f32::from(a.width)) as u16,
                a.y + (y * f32::from(a.height)) as u16,
                &st,
            )
        };
        for i in 0..4 {
            let (x, y) = moved.pt(Ctrl::default().base(i)).0;
            assert_eq!(at((x / w as f32, y / h as f32)), Some(Pick::Station(i)));
            assert_eq!(at(card(i).pt(0.5, 0.5)), Some(Pick::Station(i)));
        }
        assert_eq!(at(STRIPS[1].pt(axis(82, DAYS), 0.5)), Some(Pick::Day(82)));
    }
    #[test]
    fn orbit_cache_and_signed_daily_overlays() {
        let mut f = PixelFb::default();
        f.resize_no_clear(480, 320);
        let mut c = Ctrl::default();
        let mut cam = OrbitCamera::default();
        draw(&mut f, c, cam);
        let locked = f.rgba.clone();
        cam.yaw_off += 0.0001;
        draw(&mut f, c, cam);
        assert_eq!(locked, f.rgba);
        cam.drag(-37, -5);
        draw(&mut f, c, cam);
        let split = 4 * f.w * f.h * 60 / 100;
        assert_ne!(&locked[..split], &f.rgba[..split]);
        assert_eq!(&locked[split..], &f.rgba[split..]);
        let moved = f.rgba.clone();
        c.action(WidgetOp::Verb, 0);
        draw(&mut f, c, cam);
        assert_ne!(moved, f.rgba);
        assert!(c.fix(0).unwrap().rel[2] < 0.);
        assert!(c.fix(1).unwrap().rel[2] > 0.);
        cam.drag(2000, 2000);
        assert_eq!(angles(cam), (103, 99));
        cam.drag(-4000, -4000);
        assert_eq!(angles(cam), (-103, 16));
    }
    #[test]
    fn all_themes_distinguish_both_presenters_and_register_the_panel() {
        let snapshots = BTreeMap::new();
        let tracking = Tracking::default();
        let st = SceneState::demo_for_test(&snapshots, &tracking);
        let r = Rect::new(1, 2, 88, 25);
        let a = canvas(r).unwrap();
        let caps = kitty::GpuCaps {
            mode: kitty::GpuMode::KittyDirect,
            cell_w: 6,
            cell_h: 12,
        };
        let mut gpu = Vec::new();
        let mut fallback = Vec::new();
        for id in ThemeId::ALL {
            theme::with_palette(id.palette(), || {
                let mut buf = Buffer::empty(r);
                kitty::set_runtime_caps(caps);
                holo::begin_frame(caps, false, false, false);
                render(&mut buf, r, &st);
                holo::skip_rects(|areas| assert_eq!(areas, &[a]));
                let mut payload = Vec::new();
                kitty::flush_pending(&mut payload).unwrap();
                assert!(payload.len() > 1000);
                assert!(!gpu.contains(&payload));
                gpu.push(payload);
                reset();
                let mut buf = Buffer::empty(r);
                render(&mut buf, r, &st);
                holo::skip_rects(|areas| assert_eq!(areas, &[a]));
                let colors: Vec<_> = buf
                    .content
                    .iter()
                    .filter(|cell| crate::holo::grid::is_graphic_cell(cell))
                    .map(|c| (c.fg, c.bg))
                    .collect();
                assert!(colors.iter().any(|(fg, bg)| fg != bg));
                assert!(!fallback.contains(&colors));
                fallback.push(colors);
                let out = text(&buf);
                for word in [
                    "NO E-N COV",
                    "E -0.934667 ± 0.927 mm",
                    "Δ E-2.407 N-3.726 U+5.251 mm",
                    "VEC 5 mm",
                    "IGS20 NA / NO SLIP INVERSION",
                ] {
                    assert!(out.contains(word), "{word}");
                }
            });
        }
        reset();
    }
    #[test]
    fn compact_ascii_is_exact_and_never_pickable() {
        let snapshots = BTreeMap::new();
        let tracking = Tracking::default();
        let mut st = SceneState::demo_for_test(&snapshots, &tracking);
        for (w, h, ascii, reduced) in [
            (0, 0, false, false),
            (10, 5, false, false),
            (19, 10, false, false),
            (38, 8, false, false),
            (87, 40, false, false),
            (100, 32, true, false),
            (100, 32, false, true),
        ] {
            reset();
            st.ascii = ascii;
            st.reduced_color = reduced;
            let r = Rect::new(2, 3, w, h);
            let mut buf = Buffer::empty(r);
            render(&mut buf, r, &st);
            holo::skip_rects(|areas| assert!(areas.is_empty()));
            assert_eq!(pick(r, r.x + 70, r.y + 6, &st), None);
            let out = text(&buf);
            assert!(out.is_ascii());
            if w >= 10 {
                for value in ["-0.934667", "-2.597000", "+1.948667"] {
                    assert!(out.contains(value), "{w}: {value}");
                }
            }
            if w >= 38 {
                for word in [
                    "ALBH 1999-09-21",
                    "E -0.934667 +/- 0.927 mm",
                    "N -2.597000 +/- 1.288 mm",
                    "U +1.948667 +/- 4.176 mm",
                    "DELTA E-2.407 N-3.726 U+5.251 mm",
                    "AUG 1-7 n=3 -> SEP 17-23 n=7",
                ] {
                    assert!(out.contains(word), "{word}");
                }
            }
        }
    }
}
