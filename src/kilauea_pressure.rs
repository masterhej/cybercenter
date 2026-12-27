//! Synchronized pressure spectra from pairs of EarthScope infrasound stations.
use crate::{
    asset_codec::{inflate_zlib, inflate_zlib_str},
    holo::{
        self,
        cache::{self, BackdropKey},
        color_rgb,
        fb::PixelFb,
        stage25d::{self, Box3D, StageBox25, lerp_rgb, scale_rgb},
    },
    input::OrbitCamera,
    keymap::WidgetOp,
    palette::Palette,
    places::Place,
    scenes::SceneState,
    theme::{self, bold, fg, row, write},
};
use ratatui::{buffer::Buffer, layout::Rect, style::Style};
use std::sync::OnceLock;

pub(crate) const URL: &str = "https://doi.org/10.7914/SN/5L_2018";
const TAG: u16 = 1011;
const WINDOWS: usize = 96;
const BANDS: usize = 116;
const PULSE: usize = 34;
// Each 16-minute excerpt starts 335 seconds before its reference marker.
const EVENT: f32 = 335.0 / 960.0;
const CATALOG: &str = "USGS CATALOG / INDEPENDENT";
const EVENT_STAMP: &str = "hv70432927 21:42:35 UTC";
pub(crate) const PLACES: &[Place] = &[
    Place::new(
        "kilauea",
        "Kilauea",
        "Hawaii, USA",
        "5L FIS8 + HLE7 / Infrasound / 2018-07-16",
        URL,
    )
    .coords(19.44206, -155.10179)
    .aliases("Kīlauea Fissure 8 summit"),
    Place::new(
        "shishaldin",
        "Shishaldin",
        "Alaska, USA",
        "AV SSLS + SSLN / Infrasound / 2023-09-25",
        "https://avo.alaska.edu/eruption/shishaldin-2023-07",
    )
    .coords(54.76037, -163.99789)
    .aliases("Unimak Aleutian Islands"),
    Place::new(
        "great-sitkin",
        "Great Sitkin",
        "Alaska, USA",
        "AV ADKI + GSMY / Infrasound / 2021-05-26",
        "https://avo.alaska.edu/eruption/great-sitkin-2021-05",
    )
    .coords(51.95248, -176.35034)
    .aliases("Adak Middle Yoke Creek Aleutian Islands"),
    Place::new(
        "pavlof",
        "Pavlof",
        "Alaska, USA",
        "AV HAG + PV6A / Infrasound / 2022-02-24",
        "https://doi.org/10.1016/j.jvolgeores.2025.108465",
    )
    .coords(55.41194, -161.93796)
    .aliases("Hague Alaska Peninsula"),
];

struct Record {
    sites: [&'static str; 2],
    pair: &'static str,
    network: &'static str,
    date: &'static str,
    start: usize,
    catalog: &'static str,
    stamp: &'static str,
}
impl Record {
    fn clock(&self, offset: usize) -> String {
        let t = self.start + offset;
        format!("{:02}:{:02}:{:02}", t / 3600, t / 60 % 60, t % 60)
    }
}
const RECORDS: [Record; PLACES.len()] = [
    Record {
        sites: ["FIS8", "HLE7"],
        pair: "FIS8 FISSURE 8  /  HLE7 SUMMIT",
        network: "5L",
        date: "2018-07-16",
        start: 21 * 3600 + 37 * 60,
        catalog: CATALOG,
        stamp: EVENT_STAMP,
    },
    Record {
        sites: ["SSLS", "SSLN"],
        pair: "SSLS SOUTH  /  SSLN NORTH",
        network: "AV",
        date: "2023-09-25",
        start: 13 * 3600 + 34 * 60 + 25,
        catalog: "AVO REPORT / APPROXIMATE",
        stamp: "MAIN SIGNAL 13:40 UTC",
    },
    Record {
        sites: ["ADKI", "GSMY"],
        pair: "ADKI ADAK  /  GSMY MIDDLE YOKE",
        network: "AV",
        date: "2021-05-26",
        start: 4 * 3600 + 58 * 60 + 25,
        catalog: "AVO REPORT / APPROXIMATE",
        stamp: "EXPLOSION 05:04 UTC",
    },
    Record {
        sites: ["HAG", "PV6A"],
        pair: "HAG HAGUE  /  PV6A NORTH 6A",
        network: "AV",
        date: "2022-02-24",
        start: 17 * 3600 + 44 * 60 + 25,
        catalog: "TAN ET AL. / APPROXIMATE",
        stamp: "VENT SWITCHING 17:50 UTC",
    },
];

type Readings = [[Option<f64>; WINDOWS]; 2];

struct Archive {
    db10: Box<[i16]>,
    rms: Readings,
}

impl Archive {
    fn power(&self, station: usize, window: usize, band: usize) -> Option<f32> {
        let p = self.db10[(station * WINDOWS + window) * BANDS + band];
        (p != i16::MIN).then_some(f32::from(p) / 10.)
    }
}

fn archive(place: usize) -> &'static Archive {
    static DATA: OnceLock<Vec<Archive>> = OnceLock::new();
    &DATA.get_or_init(|| {
        let raw = inflate_zlib(include_bytes!(concat!(
            env!("WORLDDATA_COMPRESSED_DIR"),
            "/pressure-db10.i16le.zlib"
        )));
        let bytes = 2 * WINDOWS * BANDS * 2;
        assert_eq!(raw.len(), RECORDS.len() * bytes);
        let csv = inflate_zlib_str(include_bytes!(concat!(
            env!("WORLDDATA_COMPRESSED_DIR"),
            "/rms.csv.zlib"
        )));
        let mut rows = csv.lines().skip(1);
        let data = raw
            .chunks_exact(bytes)
            .zip(&RECORDS)
            .map(|(chunk, record)| Archive {
                db10: chunk
                    .as_chunks::<2>()
                    .0
                    .iter()
                    .copied()
                    .map(i16::from_le_bytes)
                    .collect(),
                rms: parse_rms(&mut rows, record),
            })
            .collect();
        assert_eq!(rows.next(), None);
        data
    })[place]
}

// The CSV integrates unrounded powers. Keep all nine decimal places independently.
fn parse_rms<'a>(rows: &mut impl Iterator<Item = &'a str>, record: &Record) -> Readings {
    let mut values = [[None; WINDOWS]; 2];
    for (site, series) in record.sites.into_iter().zip(&mut values) {
        for (i, value) in series.iter_mut().enumerate() {
            let (name, rest) = rows.next().unwrap().split_once(',').unwrap();
            let (stamp, pa) = rest.split_once(',').unwrap();
            assert_eq!(name, site);
            assert_eq!(stamp, record.clock(i * 10));
            *value = (!pa.is_empty()).then(|| pa.parse().unwrap());
        }
    }
    values
}
fn hz(i: usize) -> f32 {
    (i + 5) as f32 * 0.1
}
fn freq_axis(f: f32) -> f32 {
    (f / 0.45).ln() / (12.05_f32 / 0.45).ln()
}
fn freq_pick(u: f32) -> usize {
    let f = 0.45 * (12.05_f32 / 0.45).powf(u.clamp(0., 1.));
    ((f * 10.).round() as usize)
        .saturating_sub(5)
        .min(BANDS - 1)
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum Pick {
    Site(usize),
    Time(usize),
    Band(usize),
    Cell(usize, usize, usize),
}
#[derive(Clone, Copy, Debug)]
pub(crate) struct Ctrl {
    place: usize,
    site: usize,
    sample: usize,
    band: usize,
    detail: bool,
    tour: Option<u64>,
}
impl Default for Ctrl {
    fn default() -> Self {
        Self {
            place: 0,
            site: 1,
            sample: PULSE,
            band: 1,
            detail: false,
            tour: None,
        }
    }
}
impl Ctrl {
    fn record(self) -> &'static Record {
        &RECORDS[self.place]
    }
    fn archive(self) -> &'static Archive {
        archive(self.place)
    }
    fn title(self) -> String {
        format!(
            "{} PRESSURE REPLAY / EARTHSCOPE {}",
            PLACES[self.place].name.to_ascii_uppercase(),
            self.record().network
        )
    }
    fn resolved(self, tick: u64) -> Self {
        self.tour.map_or(self, |t| Self {
            sample: (self.sample + ((tick.saturating_sub(t) / 10) % WINDOWS as u64) as usize)
                % WINDOWS,
            ..self
        })
    }
    pub(crate) fn set(&mut self, pick: Pick, tick: u64) {
        *self = self.resolved(tick);
        self.tour = None;
        match pick {
            Pick::Site(i) => self.site = i.min(1),
            Pick::Time(j) => self.sample = j.min(WINDOWS - 1),
            Pick::Band(k) => self.band = k.min(BANDS - 1),
            Pick::Cell(i, j, k) => {
                self.site = i.min(1);
                self.sample = j.min(WINDOWS - 1);
                self.band = k.min(BANDS - 1);
            }
        }
    }
    pub(crate) fn action(&mut self, op: WidgetOp, tick: u64) {
        let c = self.resolved(tick);
        match op {
            WidgetOp::Tab(d) => {
                self.set(Pick::Time(c.sample.saturating_add_signed(d.into())), tick)
            }
            WidgetOp::Item(d) | WidgetOp::Zoom(d) => {
                self.set(Pick::Band(c.band.saturating_add_signed(d.into())), tick)
            }
            WidgetOp::Verb => self.set(Pick::Site(1 - c.site), tick),
            WidgetOp::View => self.detail = !self.detail,
            WidgetOp::Tour => {
                *self = c;
                self.tour = self.tour.is_none().then_some(tick);
            }
            _ => {}
        }
    }
    fn scale(self) -> (f32, f32) {
        if self.detail { (-75., 0.) } else { (-55., 30.) }
    }
    fn normalized(self, db: f32) -> f32 {
        let (lo, hi) = self.scale();
        ((db - lo) / (hi - lo)).clamp(0., 1.)
    }
}
type Ink = [u8; 3];
type Pt = (f32, f32);

#[derive(Clone, Copy)]
struct Inks {
    night: Ink,
    slab: Ink,
    grid: Ink,
    catalog: Ink,
    cursor: Ink,
    site: [Ink; 2],
    ramp: [Ink; 5],
}

impl Inks {
    fn from_pal(p: Palette) -> Self {
        let night = color_rgb(p.night_bg);
        let primary = color_rgb(p.primary);
        let secondary = color_rgb(p.secondary);
        let text = color_rgb(p.text);
        let catalog = color_rgb(p.warn);
        Self {
            night,
            slab: lerp_rgb(night, color_rgb(p.edge), 0.16),
            grid: lerp_rgb(color_rgb(p.edge), secondary, 0.42),
            catalog,
            cursor: color_rgb(p.reticle),
            site: [
                lerp_rgb(primary, text, 0.48),
                lerp_rgb(secondary, night, 0.24),
            ],
            ramp: [
                lerp_rgb(night, secondary, 0.18),
                lerp_rgb(night, secondary, 0.62),
                primary,
                lerp_rgb(catalog, color_rgb(p.alert), 0.25),
                lerp_rgb(catalog, text, 0.80),
            ],
        }
    }
    fn heat(self, q: f32) -> Ink {
        let t = q * 4.;
        let i = (t as usize).min(3);
        lerp_rgb(self.ramp[i], self.ramp[i + 1], t - i as f32)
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
    // Terminal clicks address a whole cell. At a plot boundary its center can
    // lie beyond the last visible point, especially on the log frequency axis.
    fn column(self, a: Rect, x: u16, y: u16, endpoints: (f32, f32)) -> Option<f32> {
        let (w, h) = (f32::from(a.width), f32::from(a.height));
        if !((self.0 * w) as u16..=(self.2 * w) as u16).contains(&x)
            || !((self.1 * h) as u16..=(self.3 * h) as u16).contains(&y)
        {
            return None;
        }
        let col = |u| (self.pt(u, 0.).0 * w) as u16;
        Some(if x <= col(endpoints.0) {
            0.
        } else if x >= col(endpoints.1) {
            1.
        } else {
            ((f32::from(x) + 0.5) / w - self.0) / (self.2 - self.0)
        })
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

const STAGE: Pane = Pane(0.022, 0.075, 0.665, 0.64);
const TRACE: Pane = Pane(0.065, 0.747, 0.655, 0.926);
const SPECTRUM: Pane = Pane(0.746, 0.165, 0.968, 0.463);
const RAIL: Pane = Pane(0.692, 0.568, 0.986, 0.972);
const TABS: Pane = Pane(0.705, 0.018, 0.976, 0.093);
const BAR_SCALE: Pane = Pane(0.710, 0.583, 0.966, 0.612);
const TIME_MARKS: [usize; 5] = [0, 240, 480, 720, 960];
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
fn frame(f: &mut PixelFb, p: Pane, k: Inks) {
    let (a, b, c, d) = (p.pt(0., 0.), p.pt(1., 0.), p.pt(1., 1.), p.pt(0., 1.));
    for (x, y) in [(a, b), (b, c), (c, d), (d, a)] {
        line(f, x, y, k.grid, 0.61);
    }
    for (x, u, v) in [(a, 1., 1.), (b, -1., 1.), (c, -1., -1.), (d, 1., -1.)] {
        line(f, x, (x.0 + 0.011 * u, x.1), k.ramp[2], 0.66);
        line(f, x, (x.0, x.1 + 0.017 * v), k.ramp[2], 0.66);
    }
}
fn rms_y(p: f64) -> f32 {
    let p = p as f32;
    1. - ((p.max(0.03) / 0.03).ln() / (25_f32 / 0.03).ln()).clamp(0., 1.)
}

// Clamp in integer steps so rounding cannot carry a pose outside the safe arc.
fn angles(cam: OrbitCamera) -> (i16, i16) {
    let step = |v: f32| (v * 96.).round() as i16;
    (
        step(cam.yaw_off - 0.34).clamp(-103, 103),
        step(cam.pitch_off + 0.48).clamp(16, 99),
    )
}

fn params(c: Ctrl, cam: OrbitCamera) -> u64 {
    let (yaw, pitch) = angles(cam);
    ((c.place as u64) << 32)
        | (u64::from(yaw as u16) << 16)
        | (u64::from(pitch as u16) << 8)
        | ((c.site as u64) << 1)
        | u64::from(c.detail)
}

const WORLD: Box3D = Box3D::new(-1.35, 1.35, 0., 0.92, -0.78, 0.78);
// A common logical viewport makes the projection independent of Kitty downsampling.
const VIEW: Pt = (160., 100.);

#[derive(Clone, Copy)]
struct Stage(StageBox25);

impl Stage {
    fn new(cam: OrbitCamera) -> Self {
        let (yaw, pitch) = angles(cam);
        Self(StageBox25::fit(
            f32::from(yaw) / 96.,
            f32::from(pitch) / 96.,
            6.,
            WORLD,
            [0.; 4],
            VIEW.0,
            VIEW.1,
        ))
    }

    fn point(self, u: f32, v: f32, q: f32) -> Pt {
        let x = WORLD.x0 + u * (WORLD.x1 - WORLD.x0);
        let z = WORLD.z1 - v * (WORLD.z1 - WORLD.z0);
        let ((x, y), _) = self.0.pt((x, q * WORLD.y1, z));
        STAGE.pt(x / VIEW.0, y / VIEW.1)
    }

    fn crest(self, data: &Archive, c: Ctrl, j: usize, b: usize) -> Option<Crest> {
        let q = c.normalized(data.power(c.site, j, b)?);
        let (u, v) = (axis(j, WINDOWS), axis(b, BANDS));
        Some(Crest {
            foot: self.point(u, v, 0.),
            top: self.point(u, v, q),
            q,
        })
    }

    // Invert the perspective divide on y = 0, then undo yaw.
    fn floor_pick(self, site: usize, p: Pt) -> Option<Pick> {
        let (u, v) = STAGE.hit(p)?;
        let cam = self.0.cam;
        let y = (v * VIEW.1 - cam.cy) / cam.scale;
        let rz = y / (cam.sin_p + y * cam.cos_p / cam.persp_d);
        let rx = (u * VIEW.0 - cam.cx) / cam.scale * (1. - rz * cam.cos_p / cam.persp_d);
        let x = rx * cam.cos_y + rz * cam.sin_y;
        let z = rz * cam.cos_y - rx * cam.sin_y;
        let t = (x - WORLD.x0) / (WORLD.x1 - WORLD.x0);
        let b = (WORLD.z1 - z) / (WORLD.z1 - WORLD.z0);
        ((0. ..=1.).contains(&t) && (0. ..=1.).contains(&b))
            .then(|| Pick::Cell(site, index(t, WINDOWS), index(b, BANDS)))
    }

    fn pick_cell(self, c: Ctrl, p: Pt, a: Rect, cell: (u16, u16)) -> Option<Pick> {
        let project = |(x, y): Pt| {
            (
                (x * f32::from(a.width)) as u16,
                (y * f32::from(a.height)) as u16,
            )
        };
        // The highlighted crest is drawn last. A rear ridge can be closer to
        // the center of the same character, especially at grazing angles.
        if let Some(crest) = self.crest(c.archive(), c, c.sample, c.band)
            && project(crest.top) == cell
        {
            return Some(Pick::Cell(c.site, c.sample, c.band));
        }
        if project(self.point(EVENT, 1., 1.)) == cell {
            return Some(Pick::Time(index(EVENT, WINDOWS)));
        }
        self.pick(c, p, a)
    }

    // Only run the native-bin search on clicks. Front ridges win ties.
    fn pick(self, c: Ctrl, p: Pt, a: Rect) -> Option<Pick> {
        let data = c.archive();
        let mut best = None;
        let mut dist = 0.5;
        for b in 0..BANDS {
            for j in 0..WINDOWS {
                let Some(point) = self.crest(data, c, j, b) else {
                    continue;
                };
                let dx = (point.top.0 - p.0) * f32::from(a.width);
                let dy = (point.top.1 - p.1) * f32::from(a.height);
                let d = dx * dx + dy * dy;
                if d < dist {
                    dist = d;
                    best = Some(Pick::Cell(c.site, j, b));
                }
            }
        }
        best.or_else(|| self.floor_pick(c.site, p))
    }
}

#[derive(Clone, Copy)]
struct Crest {
    foot: Pt,
    top: Pt,
    q: f32,
}

// Keep None in the stream until after pairing. This also breaks the skirt at gaps.
fn segments<T: Copy>(points: impl Iterator<Item = Option<T>>) -> impl Iterator<Item = (T, T)> {
    let mut previous = None;
    points.filter_map(move |point| {
        let pair = previous.zip(point);
        previous = point;
        pair
    })
}

fn floor(f: &mut PixelFb, stage: Stage, k: Inks) {
    let base = |u, v| stage.point(u, v, 0.);
    let corners = [base(0., 0.), base(1., 0.), base(1., 1.), base(0., 1.)];
    f.fill_quad_over(corners.map(|p| xy(f, p)), scale_rgb(k.night, 0.45), 1.);
    for n in 0..=8 {
        let t = n as f32 / 8.;
        line(f, base(t, 0.), base(t, 1.), k.grid, 0.32);
        line(f, base(0., t), base(1., t), k.grid, 0.24);
    }
    for i in 0..4 {
        line(f, corners[i], corners[(i + 1) % 4], k.grid, 0.85);
    }
    for u in [0., 1.] {
        line(f, base(u, 1.), stage.point(u, 1., 1.), k.grid, 0.45);
    }
    for q in [0.25, 0.5, 0.75, 1.] {
        line(
            f,
            stage.point(0., 1., q),
            stage.point(1., 1., q),
            k.grid,
            0.23,
        );
    }
}

fn ridge(f: &mut PixelFb, a: Crest, b: Crest, rib: bool, fade: f32, k: Inks) {
    let q = (a.q + b.q) * 0.5;
    let ink = k.heat(q);
    if rib {
        let shade = (0.66 + (b.q - a.q) * 0.65).clamp(0.36, 0.92);
        let face = [a.foot, b.foot, b.top, a.top].map(|p| xy(f, p));
        stage25d::fill_scan_quad(f, face, scale_rgb(ink, shade), (48. + 64. * q) as u32);
    }
    let opacity = if rib { 0.86 } else { 0.12 + 0.33 * q };
    let glow = if rib && q > 0.62 { 1.8 } else { 0. };
    f.line_aa(
        xy(f, a.top),
        xy(f, b.top),
        ink,
        0.46,
        glow,
        opacity * fade,
        false,
    );
}

fn curtain(f: &mut PixelFb, stage: Stage, k: Inks) {
    let at = |v, q| stage.point(EVENT, v, q);
    let face = [at(0., 0.), at(1., 0.), at(1., 1.), at(0., 1.)];
    stage25d::fill_scan_quad(f, face.map(|p| xy(f, p)), k.catalog, 49);
    line(f, face[2], face[3], k.catalog, 0.94);
    line(f, face[0], face[1], k.catalog, 0.55);
    for v in [0., 1.] {
        for i in 0..9 {
            let q = i as f32 / 9.;
            line(f, at(v, q), at(v, q + 0.065), k.catalog, 0.88);
        }
    }
    let (x, y) = xy(f, face[2]);
    f.dot_glow(x, y, k.catalog, 1.3, 4., 0.94, false);
}

fn terrain(f: &mut PixelFb, stage: Stage, c: Ctrl, k: Inks, data: &Archive) {
    floor(f, stage, k);
    // Eye stays in front of the parallel frequency planes throughout the orbit.
    for b in (0..BANDS).rev() {
        let fade = 1. - 0.42 * axis(b, BANDS);
        let points = (0..WINDOWS).map(|j| stage.crest(data, c, j, b));
        for (a, z) in segments(points) {
            ridge(f, a, z, b % 4 == 0, fade, k);
        }
    }
    curtain(f, stage, k);
}

fn marker(f: &mut PixelFb, point: Pt, site: usize, ink: Ink, gain: f32) {
    let (x, y) = xy(f, point);
    let r = (f.h as f32 * 0.014).clamp(1., 5.);
    if site == 0 {
        f.ring_aa(x, y, r, ink, 0.88, 1.7, gain, false);
    } else {
        let corners = [(x, y - r), (x + r, y), (x, y + r), (x - r, y)];
        for i in 0..4 {
            f.line_aa(
                corners[i],
                corners[(i + 1) % 4],
                ink,
                0.74,
                1.4,
                gain,
                false,
            );
        }
    }
}

fn reticle(f: &mut PixelFb, stage: Stage, c: Ctrl, k: Inks) {
    let (u, v) = (axis(c.sample, WINDOWS), axis(c.band, BANDS));
    let data = c.archive();
    let base = stage.point(u, v, 0.);
    line(
        f,
        stage.point(u, 0., 0.),
        stage.point(u, 1., 0.),
        k.cursor,
        0.68,
    );
    line(
        f,
        stage.point(0., v, 0.),
        stage.point(1., v, 0.),
        k.cursor,
        0.56,
    );
    let points = (0..WINDOWS).map(|j| stage.crest(data, c, j, c.band));
    for (a, b) in segments(points) {
        line(f, a.top, b.top, k.site[c.site], 0.86);
    }
    let Some(crest) = stage.crest(data, c, c.sample, c.band) else {
        for d in [-0.006, 0.006] {
            line(
                f,
                (base.0 - d, base.1 - 0.012),
                (base.0 + d, base.1 + 0.012),
                k.catalog,
                1.,
            );
        }
        return;
    };
    line(f, base, crest.top, k.cursor, 0.90);
    let (x, y) = xy(f, crest.top);
    f.dot_glow(x, y, k.cursor, 1.35, 5., 0.88, true);
    marker(f, crest.top, c.site, k.cursor, 1.);
}

fn panes(f: &mut PixelFb, c: Ctrl, k: Inks) {
    for pane in [SPECTRUM, TRACE, RAIL] {
        fill(f, pane, k.slab, 1.);
        frame(f, pane, k);
    }
    for d in TIME_MARKS {
        let t = d as f32 / 960.;
        line(f, TRACE.pt(t, 0.), TRACE.pt(t, 1.), k.grid, 0.32);
    }
    for pa in [0.1, 1., 10.] {
        let y = rms_y(pa);
        line(f, TRACE.pt(0., y), TRACE.pt(1., y), k.grid, 0.36);
    }
    for freq in [0.5, 1., 2., 4., 8., 12.] {
        let x = freq_axis(freq);
        line(f, SPECTRUM.pt(x, 0.), SPECTRUM.pt(x, 1.), k.grid, 0.26);
    }
    for y in [0.25, 0.5, 0.75] {
        line(f, SPECTRUM.pt(0., y), SPECTRUM.pt(1., y), k.grid, 0.32);
    }
    let [x, y, right, bottom] = BAR_SCALE.inside(f);
    for i in x..right {
        let q = (i - x) as f32 / (right - x - 1) as f32;
        f.fill_rect_over(i, y, 1, (bottom - y).max(1), k.heat(q), 1.);
    }
    for (site, ink) in k.site.into_iter().enumerate() {
        let (x, y) = TABS.pt(site as f32 * 0.5, 0.);
        let (r, b) = TABS.pt(site as f32 * 0.5 + 0.48, 1.);
        let gain = if c.site == site { 1. } else { 0.39 };
        fill(f, Pane(x, y, r, b), ink, gain * 0.29);
        line(f, (x, b), (r, b), ink, gain);
        marker(f, (x + 0.018, (y + b) * 0.5), site, ink, gain);
    }
}

fn traces(f: &mut PixelFb, c: Ctrl, k: Inks) {
    let data = c.archive();
    let u = axis(c.sample, WINDOWS);
    let tune = freq_axis(hz(c.band));
    line(
        f,
        SPECTRUM.pt(tune, 0.),
        SPECTRUM.pt(tune, 1.),
        k.cursor,
        0.65,
    );
    if c.sample != index(EVENT, WINDOWS) {
        line(f, TRACE.pt(u, 0.), TRACE.pt(u, 1.), k.cursor, 0.68);
    }
    for site in [1 - c.site, c.site] {
        // Keep the peer dim even when many high-frequency bins overdraw a pixel.
        let ink = if site == c.site {
            k.site[site]
        } else {
            lerp_rgb(k.slab, k.site[site], 0.48)
        };
        let spectrum = |b| {
            data.power(site, c.sample, b)
                .map(|db| SPECTRUM.pt(freq_axis(hz(b)), 1. - c.normalized(db)))
        };
        let rms = |j: usize| data.rms[site][j].map(|pa| TRACE.pt(axis(j, WINDOWS), rms_y(pa)));
        for (a, b) in segments((0..BANDS).map(spectrum)).chain(segments((0..WINDOWS).map(rms))) {
            line(f, a, b, ink, 1.);
        }
        for point in [spectrum(c.band), rms(c.sample)].into_iter().flatten() {
            marker(f, point, site, ink, 1.);
        }
    }
    for i in 0..6 {
        let y = i as f32 / 6.;
        line(
            f,
            TRACE.pt(EVENT, y),
            TRACE.pt(EVENT, y + 0.103),
            k.catalog,
            0.96,
        );
    }
    if let Some(db) = data.power(c.site, c.sample, c.band) {
        let q = c.normalized(db);
        line(f, BAR_SCALE.pt(q, -0.2), BAR_SCALE.pt(q, 1.2), k.cursor, 1.);
    }
}

fn draw(f: &mut PixelFb, c: Ctrl, cam: OrbitCamera) {
    let k = Inks::from_pal(theme::pal());
    let stage = Stage::new(cam);
    let key = BackdropKey {
        tag: TAG,
        w: f.w as u16,
        h: f.h as u16,
        pal_hash: holo::palette_hash(theme::pal()),
        params: params(c, cam),
    };
    cache::get_or_render(f, key, cam.moving(), |f| {
        f.fill_bg(k.night);
        terrain(f, stage, c, k, c.archive());
        panes(f, c, k);
        stage25d::draw_chamber_frame(f, k.grid, k.ramp[2]);
    });
    reticle(f, stage, c, k);
    traces(f, c, k);
}

fn pa(c: Ctrl, site: usize) -> String {
    c.archive().rms[site][c.sample].map_or_else(|| "NO DATA".into(), |a| format!("{a:.9} Pa"))
}
fn db(c: Ctrl, site: usize) -> String {
    c.archive()
        .power(site, c.sample, c.band)
        .map_or_else(|| "NO DATA".into(), |x| format!("{x:+.1} dB"))
}
fn scale_label(c: Ctrl) -> String {
    let (lo, hi) = c.scale();
    format!("PLOT {lo:+.0}..{hi:+.0} dB")
}
fn lock(c: Ctrl) -> &'static str {
    if c.tour.is_some() { "TOUR" } else { "LOCK" }
}

const CATALOG_POS: Pt = (0.338, 0.021);
const STAMP_POS: Pt = (0.357, 0.668);

fn labels(buf: &mut Buffer, r: Rect, c: Ctrl) {
    let p = theme::pal();
    let rec = c.record();
    let title = bold(p.secondary);
    let dim = fg(p.muted);
    let (lo, hi) = c.scale();
    label(buf, r, (0.024, 0.021), "01 / ACOUSTIC RELIEF", title);
    label(buf, r, CATALOG_POS, rec.catalog, bold(p.warn));
    label(buf, r, (0.710, 0.103), "02 / 10s PSD SLICE", title);
    for (i, site) in rec.sites.into_iter().enumerate() {
        let style = if i == c.site { bold(p.text) } else { dim };
        label(buf, r, TABS.pt(0.14 + i as f32 * 0.5, 0.37), site, style);
    }
    for (y, value) in [(0.16, hi), (0.414, lo)] {
        label(buf, r, (0.694, y), &format!("{value:+.0}"), dim);
    }
    for freq in [0.5, 2., 12.] {
        let x = SPECTRUM.pt(freq_axis(freq), 1.).0;
        label(buf, r, (x - 0.017, 0.488), &format!("{freq}"), dim);
    }
    label(buf, r, (0.70, 0.488), "Hz", dim);
    label(buf, r, (0.026, 0.668), "03 / 10s LOG RMS Pa", title);
    label(buf, r, STAMP_POS, rec.stamp, bold(p.warn));
    for a in [0.1, 1., 10.] {
        let y = TRACE.pt(0., rms_y(a)).1;
        label(buf, r, (0.012, y - 0.012), &format!("{a}"), dim);
    }
    for d in TIME_MARKS {
        let x = TRACE.pt(d as f32 / 960., 1.).0;
        label(
            buf,
            r,
            (x - 4. / f32::from(r.width), 0.957),
            &rec.clock(d),
            dim,
        );
    }
    let site = rec.sites[c.site];
    for (y, s, style) in [
        (0.627, scale_label(c), dim),
        (0.685, format!("{site} / {:.1} Hz", hz(c.band)), title),
        (0.743, db(c, c.site), bold(p.primary)),
        (0.801, "dB re 1 Pa^2/Hz".into(), dim),
        (0.859, "0.5-12.0 Hz / RMS Pa".into(), dim),
        (0.917, pa(c, c.site), bold(p.primary)),
    ] {
        label(buf, r, (0.711, y), &s, style);
    }
}

fn signature(c: Ctrl, cam: OrbitCamera) -> u64 {
    let p = theme::pal();
    let rgb = |color| {
        let [r, g, b] = color_rgb(color);
        u64::from(u32::from_be_bytes([0, r, g, b]))
    };
    holo::sig_hash(&[
        u64::from(TAG),
        params(c, cam),
        c.sample as u64,
        c.band as u64,
        u64::from(c.tour.is_some()),
        c.tour.unwrap_or_default(),
        u64::from(holo::palette_hash(p)),
        rgb(p.reticle),
        rgb(p.muted),
    ])
}

fn panel(buf: &mut Buffer, a: Rect, c: Ctrl, cam: OrbitCamera) {
    holo::grid::present(buf, a, signature(c, cam), |f| draw(f, c, cam));
}

fn state(st: &SceneState) -> Ctrl {
    let mut c = st.tracking.map(|t| t.kilauea_pressure).unwrap_or_default();
    let place = crate::places::index(st);
    if place < RECORDS.len() {
        c.place = place;
    }
    c.resolved(st.tick)
}

const KEYS: &str = "A/D Time  W/S Hz  F Station  V dB Scale  T Tour";
fn compact(buf: &mut Buffer, r: Rect, c: Ctrl) {
    let p = theme::pal();
    let rec = c.record();
    let site = rec.sites[c.site];
    let stamp = rec.clock(c.sample * 10);
    let date = rec.date;
    let freq = format!("{:.1} Hz", hz(c.band));
    let power = db(c, c.site);
    let pressure = pa(c, c.site);
    let peer = 1 - c.site;
    let rows = if r.width < 30 {
        vec![
            format!("{site} {:.1}Hz", hz(c.band)),
            stamp,
            power,
            format!("RMS {pressure}"),
            "dB re 1 Pa^2/Hz".into(),
            format!("{date} UTC / 10s"),
            scale_label(c),
            rec.catalog.into(),
            rec.stamp.into(),
        ]
    } else if r.width < 58 {
        vec![
            format!(
                "{} / {site} / {}",
                PLACES[c.place].name.to_ascii_uppercase(),
                lock(c)
            ),
            format!("{date} {stamp} UTC / 10s"),
            format!("{freq} / {power}"),
            "dB re 1 Pa^2/Hz".into(),
            format!("RMS {pressure}"),
            scale_label(c),
            rec.catalog.into(),
            rec.stamp.into(),
            format!("{} RMS {}", rec.sites[peer], pa(c, peer)),
            "A/D Time  W/S Hz  F Station".into(),
            "V dB Scale  T Tour".into(),
        ]
    } else {
        vec![
            format!("{} / {}", c.title(), lock(c)),
            format!("{date} {stamp} UTC / 10s / {site}"),
            format!("{freq} / {power} re 1 Pa^2/Hz"),
            format!(
                "{site} RMS {pressure} / {} RMS {}",
                rec.sites[peer],
                pa(c, peer)
            ),
            format!("{} / {}", rec.catalog, rec.stamp),
            format!("0.5-12.0 Hz / {}", scale_label(c)),
            KEYS.into(),
        ]
    };
    let mut y = 0;
    for s in rows {
        let style = if s == rec.catalog || s.contains(rec.stamp) {
            bold(p.warn)
        } else {
            fg(p.text)
        };
        for bytes in s.as_bytes().chunks(usize::from(r.width)) {
            if y >= r.height {
                return;
            }
            write(buf, row(r, y), std::str::from_utf8(bytes).unwrap(), style);
            y += 1;
        }
    }
}

pub(crate) fn render(buf: &mut Buffer, r: Rect, st: &SceneState) {
    if r.is_empty() {
        return;
    }
    let c = state(st);
    let rec = c.record();
    if let Some((info, area)) = holo::grid::compact(r, st, canvas(r)) {
        compact(buf, info, c);
        panel(buf, area, c, st.camera);
        let pal = theme::pal();
        for i in [c.site, 1 - c.site] {
            let site = rec.sites[i];
            let l = TABS.pt(i as f32 / 2., 0.).0;
            let r = TABS.pt((i + 1) as f32 / 2., 0.).0;
            holo::grid::tag(
                buf,
                area,
                [l, 0.05, r],
                site,
                if i == c.site { pal.primary } else { pal.muted },
            );
        }
        let rms = c.archive().rms[c.site][c.sample]
            .map_or_else(|| "NO DATA".to_owned(), |n| format!("{n:.3} Pa"));
        holo::grid::legend(buf, area, [RAIL.0, 0.65, RAIL.2, RAIL.3], &[("RMS", &rms)]);
        return;
    }
    let Some(a) = canvas(r).filter(|_| holo::grid::graphical(st)) else {
        compact(buf, r, c);
        return;
    };
    let p = theme::pal();
    theme::fill(buf, row(r, 0), p.bar);
    write(
        buf,
        row(r, 0),
        &format!(" {}    {}", c.title(), rec.pair),
        bold(p.secondary),
    );
    write(
        buf,
        row(r, 1),
        &format!(
            " {} {} UTC / 10s / {} / {}    0.5 Hz FRONT  >  12.0 Hz REAR",
            rec.date,
            rec.clock(c.sample * 10),
            rec.sites[c.site],
            lock(c)
        ),
        fg(p.muted),
    );
    write(
        buf,
        row(r, 2),
        &format!(
            " {:.1} Hz {} {} re 1 Pa^2/Hz   RMS  {} {}  {} {}",
            hz(c.band),
            rec.sites[c.site],
            db(c, c.site),
            rec.sites[0],
            pa(c, 0),
            rec.sites[1],
            pa(c, 1)
        ),
        bold(p.primary),
    );
    panel(buf, a, c, st.camera);
    labels(buf, a, c);
    write(
        buf,
        row(r, r.height - 1),
        &format!(" {KEYS}  Drag Orbit  Click Inspect"),
        fg(p.muted),
    );
}

fn on_label(a: Rect, x: u16, y: u16, pos: Pt, s: &str) -> bool {
    let left = (pos.0 * f32::from(a.width)) as u16;
    y == (pos.1 * f32::from(a.height)) as u16 && (left..left + s.len() as u16).contains(&x)
}

fn pick_at(a: Rect, x: u16, y: u16, c: Ctrl, cam: OrbitCamera) -> Option<Pick> {
    let p = (
        axis(x.into(), a.width.into()),
        axis(y.into(), a.height.into()),
    );
    let rec = c.record();
    let event = Pick::Time(index(EVENT, WINDOWS));
    if on_label(a, x, y, CATALOG_POS, rec.catalog) || on_label(a, x, y, STAMP_POS, rec.stamp) {
        return Some(event);
    }
    if let Some((u, _)) = TABS.hit(p) {
        return Some(Pick::Site(index(u, 2)));
    }
    let bands = (freq_axis(hz(0)), freq_axis(hz(BANDS - 1)));
    if let Some(u) = SPECTRUM.column(a, x, y, bands) {
        return Some(Pick::Band(freq_pick(u)));
    }
    let times = (axis(0, WINDOWS), axis(WINDOWS - 1, WINDOWS));
    if let Some(u) = TRACE.column(a, x, y, times) {
        // A single terminal cell can span more than one ten-second window.
        let marker = (TRACE.pt(EVENT, 0.).0 * f32::from(a.width)) as u16;
        return Some(if x == marker {
            event
        } else {
            Pick::Time(index(u, WINDOWS))
        });
    }
    Stage::new(cam).pick_cell(c, p, a, (x, y))
}

pub(crate) fn pick(r: Rect, x: u16, y: u16, st: &SceneState) -> Option<Pick> {
    let a = holo::grid::bounds(r, st, canvas(r))?;
    if !a.contains((x, y).into()) {
        return None;
    }
    pick_at(a, x - a.x, y - a.y, state(st), st.camera)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::holo::kitty;

    #[test]
    fn native_archive_and_window_starts_are_exact() {
        let data = archive(0);
        assert_eq!(URL, "https://doi.org/10.7914/SN/5L_2018");
        assert_eq!(data.db10.len(), 2 * 96 * 116);
        assert!(!data.db10.contains(&i16::MIN));
        assert!(data.rms.iter().flatten().all(Option::is_some));
        assert_eq!((hz(0), hz(BANDS - 1)), (0.5, 12.));
        assert_eq!(data.power(0, 0, 0), Some(-2.7));
        assert_eq!(data.power(1, 95, 115), Some(-48.4));
        assert_eq!(RECORDS[0].clock(PULSE * 10), "21:42:40");
        assert_eq!(data.power(1, PULSE, 1), Some(29.2));
        assert_eq!(data.rms[0][PULSE], Some(0.938832597));
        assert_eq!(data.rms[1][PULSE], Some(17.426875603));
        assert_eq!(data.rms[1][PULSE - 1], Some(0.359983450));
        for b in 0..BANDS {
            assert_eq!(freq_pick(freq_axis(hz(b))), b);
        }
    }

    #[test]
    fn alaska_records_follow_place_in_both_renderers_and_reference_picks() {
        let snapshots = std::collections::BTreeMap::new();
        let mut keys = std::collections::HashSet::new();
        keys.insert(params(Ctrl::default(), OrbitCamera::default()));
        for (place, name, rms, db, time) in [
            (1, "SHISHALDIN", 1.825633488, 5.3, "13:40:15"),
            (2, "GREAT SITKIN", 5.739200165, 20.6, "05:04:15"),
            (3, "PAVLOF", 0.054844135, -39.3, "17:50:15"),
        ] {
            let mut tracking = crate::tracking::Tracking::default();
            tracking.place = place;
            tracking.kilauea_pressure.action(WidgetOp::Tab(1), 0);
            let mut st = SceneState::demo_for_test(&snapshots, &tracking);
            let c = state(&st);
            assert!(keys.insert(params(c, st.camera)));
            assert_eq!(c.archive().rms[1][35], Some(rms));
            assert_eq!(c.archive().power(1, 35, 1), Some(db));
            assert!(!c.archive().db10.contains(&i16::MIN));
            assert!(c.archive().rms.iter().flatten().all(Option::is_some));
            let r = Rect::new(0, 0, 88, 25);
            for ascii in [true, false] {
                st.ascii = ascii;
                holo::begin_frame(Default::default(), ascii, false, false);
                let mut buf = Buffer::empty(r);
                render(&mut buf, r, &st);
                let output = text(&buf);
                for value in [name, time, c.record().date, c.record().stamp, &pa(c, 1)] {
                    assert!(output.contains(value), "{value}");
                }
            }
            let (x, y) = cell(canvas(r).unwrap(), STAMP_POS);
            assert_eq!(pick(r, x, y, &st), Some(Pick::Time(33)));
        }
        assert_eq!(RECORDS[2].clock(0), "04:58:25");
        assert_eq!(RECORDS[2].clock(335), "05:04:00");
        assert_eq!(keys.len(), PLACES.len());
    }

    #[test]
    fn sentinel_breaks_both_adjacent_segments_without_erasing_zero() {
        let mut data = Archive {
            db10: archive(0).db10.clone(),
            rms: archive(0).rms,
        };
        data.db10[2 * BANDS] = i16::MIN;
        data.db10[3 * BANDS] = 0;
        let sample = |j| data.power(0, j, 0);
        assert_eq!(sample(2), None);
        assert_eq!(sample(3), Some(0.));
        let pairs: Vec<_> = segments((0..5).map(|j| sample(j).map(|_| j))).collect();
        assert_eq!(pairs, [(0, 1), (3, 4)]);
        let stage = Stage::new(OrbitCamera::default());
        let c = Ctrl {
            site: 0,
            ..Default::default()
        };
        assert!(stage.crest(&data, c, 2, 0).is_none());
        assert!(stage.crest(&data, c, 3, 0).is_some());
    }

    #[test]
    fn selection_is_live_and_station_and_scale_change_the_backdrop() {
        let mut c = Ctrl::default();
        let cam = OrbitCamera::default();
        let key = params(c, cam);
        let sig = signature(c, cam);
        c.action(WidgetOp::Tour, 12);
        c.action(WidgetOp::Tab(1), 32);
        c.action(WidgetOp::Item(1), 33);
        assert_eq!((c.sample, c.band, c.tour), (PULSE + 3, 2, None));
        assert_eq!(params(c, cam), key);
        assert_ne!(signature(c, cam), sig);
        c.action(WidgetOp::Verb, 34);
        assert_eq!(c.site, 0);
        assert_ne!(params(c, cam), key);
        let reading = db(c, 0);
        let site_key = params(c, cam);
        c.action(WidgetOp::View, 35);
        assert_ne!(params(c, cam), site_key);
        assert_eq!(reading, db(c, 0));
        c.set(Pick::Cell(7, 999, 999), 36);
        assert_eq!((c.site, c.sample, c.band), (1, 95, 115));
    }

    fn cell(a: Rect, p: Pt) -> (u16, u16) {
        (
            a.x + (p.0 * f32::from(a.width)) as u16,
            a.y + (p.1 * f32::from(a.height)) as u16,
        )
    }

    #[test]
    fn catalog_click_uses_containing_window_even_on_a_coarse_grid() {
        let snapshots = std::collections::BTreeMap::new();
        let tracking = crate::tracking::Tracking::default();
        let st = SceneState::demo_for_test(&snapshots, &tracking);
        assert_eq!(EVENT, axis(33, WINDOWS));
        assert_eq!(RECORDS[0].clock(335), "21:42:35");
        assert_eq!(RECORDS[0].clock(index(EVENT, WINDOWS) * 10), "21:42:30");
        for w in [88, 99, 120, 256] {
            let r = Rect::new(4, 5, w, 30);
            let a = canvas(r).unwrap();
            let beacon = Stage::new(st.camera).point(EVENT, 1., 1.);
            for p in [TRACE.pt(EVENT, 0.5), STAMP_POS, CATALOG_POS, beacon] {
                let (x, y) = cell(a, p);
                assert_eq!(pick(r, x, y, &st), Some(Pick::Time(33)));
            }
        }
    }

    #[test]
    fn drag_moves_relief_but_leaves_the_catalog_line_at_335_seconds() {
        let mut f = PixelFb::default();
        f.resize_no_clear(640, 360);
        let mut cam = OrbitCamera::default();
        draw(&mut f, Ctrl::default(), cam);
        let before = f.rgba.clone();
        cam.drag(24, -10);
        draw(&mut f, Ctrl::default(), cam);
        let split = 4 * f.w * (0.7 * f.h as f32) as usize;
        assert!(before[..split] != f.rgba[..split]);
        assert!(before[split..] == f.rgba[split..]);

        // Sample a dash near the top of the chart, away from the RMS curves.
        let (x, y) = xy(&f, TRACE.pt(335. / 960., 0.05));
        let start = y as usize * f.w * 4;
        let target = color_rgb(theme::pal().warn);
        let closest = f.rgba[start..start + f.w * 4]
            .as_chunks::<4>()
            .0
            .iter()
            .enumerate()
            .min_by_key(|(_, px)| {
                px.iter()
                    .zip(target)
                    .map(|(a, b)| u16::from(a.abs_diff(b)))
                    .sum::<u16>()
            })
            .unwrap();
        assert_eq!(closest.0, x as usize);
    }

    #[test]
    fn edge_cells_select_the_first_and_last_native_samples() {
        let snapshots = std::collections::BTreeMap::new();
        let tracking = crate::tracking::Tracking::default();
        let st = SceneState::demo_for_test(&snapshots, &tracking);
        for w in [88, 99, 120, 156, 256] {
            let r = Rect::new(2, 3, w, 25);
            let a = canvas(r).unwrap();
            for (p, expected) in [
                (SPECTRUM.pt(freq_axis(0.5), 0.), Pick::Band(0)),
                (SPECTRUM.pt(freq_axis(12.), 1.), Pick::Band(115)),
                (TRACE.pt(axis(0, WINDOWS), 1.), Pick::Time(0)),
                (TRACE.pt(axis(95, WINDOWS), 0.), Pick::Time(95)),
            ] {
                let (x, y) = cell(a, p);
                assert_eq!(pick(r, x, y, &st), Some(expected), "width {w}");
            }
        }
    }

    #[test]
    fn halfblock_picks_link_the_native_axes_and_chips() {
        let snapshots = std::collections::BTreeMap::new();
        let tracking = crate::tracking::Tracking::default();
        let st = SceneState::demo_for_test(&snapshots, &tracking);
        let r = Rect::new(4, 5, 240, 52);
        let a = canvas(r).unwrap();
        holo::begin_frame(Default::default(), false, false, false);
        let hit = |p| {
            let (x, y) = cell(a, p);
            pick(r, x, y, &st)
        };
        assert_eq!(hit(TRACE.pt(axis(70, WINDOWS), 0.5)), Some(Pick::Time(70)));
        assert_eq!(hit(SPECTRUM.pt(freq_axis(hz(3)), 0.5)), Some(Pick::Band(3)));
        assert_eq!(hit(TABS.pt(0.25, 0.5)), Some(Pick::Site(0)));
        assert_eq!(hit(TABS.pt(0.75, 0.5)), Some(Pick::Site(1)));
        assert_eq!(hit(RAIL.pt(0.5, 0.5)), None);
    }

    #[test]
    fn orbit_moves_projected_crests_and_preserves_floor_and_crest_picks() {
        let snapshots = std::collections::BTreeMap::new();
        let tracking = crate::tracking::Tracking::default();
        let mut st = SceneState::demo_for_test(&snapshots, &tracking);
        let c = state(&st);
        let r = Rect::new(3, 4, 260, 85);
        let a = canvas(r).unwrap();
        let crest = |stage: Stage| stage.crest(archive(0), c, c.sample, c.band).unwrap();
        let home = crest(Stage::new(st.camera)).top;
        for (yaw_off, pitch_off) in [(0.83, 0.), (0., 0.36), (-2., -1.), (2., 2.)] {
            st.camera = OrbitCamera {
                yaw_off,
                pitch_off,
                ..Default::default()
            };
            let stage = Stage::new(st.camera);
            let point = crest(stage);
            let expected = Some(Pick::Cell(1, PULSE, 1));
            assert_ne!(point.top, home);
            assert_eq!(stage.floor_pick(1, point.foot), expected);
            assert_eq!(stage.pick(c, point.top, a), expected);
            let (x, y) = cell(a, point.top);
            assert_eq!(pick(r, x, y, &st), expected);
        }
    }

    fn text(buf: &Buffer) -> String {
        buf.content.iter().map(|cell| cell.symbol()).collect()
    }

    #[test]
    fn compact_modes_are_ascii_and_exact_without_pixel_layers() {
        let snapshots = std::collections::BTreeMap::new();
        let tracking = crate::tracking::Tracking::default();
        let mut st = SceneState::demo_for_test(&snapshots, &tracking);
        for (ascii, reduced, w, h) in [
            (true, false, 110, 30),
            (false, true, 110, 30),
            (false, false, 58, 8),
            (false, false, 34, 12),
            (false, false, 10, 5),
            (false, false, 0, 0),
        ] {
            st.ascii = ascii;
            st.reduced_color = reduced;
            holo::begin_frame(Default::default(), ascii, reduced, false);
            let r = Rect::new(2, 3, w, h);
            let mut buf = Buffer::empty(r);
            render(&mut buf, r, &st);
            let output = text(&buf);
            assert!(output.is_ascii());
            holo::skip_rects(|rects| assert!(rects.is_empty()));
            assert_eq!(pick(r, 32, 9, &st), None);
            if w == 10 {
                assert!(output.contains("RMS 17.426875603 Pa"));
            }
            if w >= 34 {
                for s in [
                    "21:42:40 UTC",
                    "0.6 Hz",
                    "+29.2 dB",
                    "re 1 Pa^2/Hz",
                    "17.426875603 Pa",
                    CATALOG,
                    EVENT_STAMP,
                ] {
                    assert!(output.contains(s), "{s}");
                }
            }
        }
        holo::begin_frame(Default::default(), false, false, false);
    }

    #[test]
    fn five_palettes_produce_distinct_kitty_and_halfblock_frames() {
        let snapshots = std::collections::BTreeMap::new();
        let tracking = crate::tracking::Tracking::default();
        let st = SceneState::demo_for_test(&snapshots, &tracking);
        let r = Rect::new(1, 2, 88, 25);
        let a = canvas(r).unwrap();
        let mut gpu = std::collections::HashSet::new();
        let mut half = std::collections::HashSet::new();
        for id in crate::palette::ThemeId::ALL {
            theme::with_palette(id.palette(), || {
                let caps = kitty::GpuCaps {
                    mode: kitty::GpuMode::KittyDirect,
                    cell_w: 4,
                    cell_h: 8,
                };
                holo::begin_frame(caps, false, false, false);
                let mut buf = Buffer::empty(r);
                render(&mut buf, r, &st);
                holo::skip_rects(|rects| assert_eq!(rects, &[a]));
                let mut bytes = Vec::new();
                kitty::flush_pending(&mut bytes).unwrap();
                assert!(bytes.len() > 1000);
                assert!(gpu.insert(bytes));
                holo::begin_frame(Default::default(), false, false, false);
                let mut buf = Buffer::empty(r);
                render(&mut buf, r, &st);
                holo::skip_rects(|rects| assert_eq!(rects, &[a]));
                let pixels: Vec<_> = buf
                    .content
                    .iter()
                    .filter(|cell| crate::holo::grid::is_graphic_cell(cell))
                    .map(|v| (v.fg, v.bg))
                    .collect();
                assert!(pixels.iter().any(|(fg, bg)| fg != bg));
                assert!(half.insert(pixels));
                for s in [
                    CATALOG,
                    EVENT_STAMP,
                    "02 / 10s PSD SLICE",
                    "17.426875603 Pa",
                    "dB re 1 Pa^2/Hz",
                ] {
                    assert!(text(&buf).contains(s), "{s}");
                }
            });
        }
        assert_eq!((gpu.len(), half.len()), (5, 5));
        holo::begin_frame(Default::default(), false, false, false);
    }
}
