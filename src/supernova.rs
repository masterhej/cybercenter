//! ZTF DR1 difference photometry. Every mark represents one native exposure.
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
use ratatui::{
    buffer::Buffer,
    layout::Rect,
    style::{Color, Style},
};
use std::sync::OnceLock;

pub(crate) const URL: &str = "https://github.com/ZwickyTransientFacility/ztfcosmodr/tree/f2412d817703b87e9503e94ce125212826305b75/dr1";
const TAG: u16 = 1014;
const IDS: [&str; 3] = ["ZTF18aaxdrjn", "ZTF18aaumeys", "ZTF18aabstmw"];
const CLASSES: [&str; 3] = ["Ia", "Ia 91T-like", "Ia 91bg-like"];
const BANDS: [&str; 3] = ["g", "r", "i"];
const RAILS: [f32; 3] = [0.46, 0., -0.46];
type Ink = [u8; 3];
type Pt = (f32, f32);
type World = (f32, f32, f32);

#[derive(Clone, Copy, Debug)]
struct Point {
    mjd: f64,
    band: usize,
    uj: f64,
    err: f64,
    flags: u32,
}
impl Point {
    fn parse(line: &str) -> (usize, Self) {
        let fields: Vec<_> = line.split(',').collect();
        let [object, time, band, flux, err, zp, flags, "ab"] = fields[..] else {
            panic!("invalid ZTF DR1 row")
        };
        let num = |s: &str| s.parse::<f64>().unwrap();
        let factor = 10_f64.powf(0.4 * (23.9 - num(zp)));
        let point = Self {
            mjd: num(time) - 2_400_000.5,
            band: match band {
                "p48g" => 0,
                "p48r" => 1,
                "p48i" => 2,
                _ => unreachable!(),
            },
            uj: num(flux) * factor,
            err: num(err) * factor,
            flags: flags.trim_end_matches(".0").parse().unwrap(),
        };
        assert!(point.mjd.is_finite() && point.uj.is_finite());
        assert!(point.err.is_finite() && point.err > 0.);
        (object.parse().unwrap(), point)
    }
    fn value(self, snr: bool) -> f64 {
        if snr { self.uj / self.err } else { self.uj }
    }
    fn sigma(self, snr: bool) -> f64 {
        if snr { 1. } else { self.err }
    }
}

struct Object {
    points: Vec<Point>,
    filters: [Vec<usize>; 3],
    peak: usize,
    domain: (f64, f64),
    scales: [(f64, f64); 2],
}
impl Object {
    fn new(points: Vec<Point>) -> Self {
        let mut filters = std::array::from_fn(|_| Vec::new());
        for (i, p) in points.iter().enumerate() {
            filters[p.band].push(i);
        }
        let peak = (0..points.len())
            .max_by(|&a, &b| points[a].uj.total_cmp(&points[b].uj))
            .unwrap();
        let domain = (points[0].mjd.floor(), points.last().unwrap().mjd.ceil());
        let scales = [false, true].map(|snr| {
            points.iter().fold((0_f64, 0_f64), |(lo, hi), p| {
                let (v, e) = (p.value(snr), p.sigma(snr));
                (lo.min(v - e), hi.max(v + e))
            })
        });
        Self {
            points,
            filters,
            peak,
            domain,
            scales,
        }
    }
    fn time(&self, p: Point) -> f32 {
        ((p.mjd - self.domain.0) / (self.domain.1 - self.domain.0)) as f32
    }
}
fn archive() -> &'static [Object; 3] {
    static DATA: OnceLock<[Object; 3]> = OnceLock::new();
    DATA.get_or_init(|| {
        let csv = crate::asset_codec::inflate_zlib_str(include_bytes!(concat!(
            env!("WORLDDATA_COMPRESSED_DIR"),
            "/ztf-dr1.csv.zlib"
        )));
        let mut rows: [Vec<Point>; 3] = std::array::from_fn(|_| Vec::new());
        for line in csv.lines().skip(1) {
            let (index, p) = Point::parse(line);
            assert!(rows[index].last().is_none_or(|prev| prev.mjd <= p.mjd));
            rows[index].push(p);
        }
        rows.map(Object::new)
    })
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum Pick {
    Object(usize),
    Exposure(usize),
    Band(usize),
}
#[derive(Clone, Copy, Debug)]
pub(crate) struct Ctrl {
    object: usize,
    filter: usize,
    exposure: usize,
    snr: bool,
    tour: Option<u64>,
}
impl Default for Ctrl {
    fn default() -> Self {
        let o = &archive()[0];
        Self {
            object: 0,
            filter: o.points[o.peak].band,
            exposure: o.peak,
            snr: false,
            tour: None,
        }
    }
}
impl Ctrl {
    pub(crate) fn is_3d(self) -> bool {
        true
    }
    fn object(self) -> &'static Object {
        &archive()[self.object]
    }
    fn visible(self) -> &'static [usize] {
        &self.object().filters[self.filter]
    }
    fn point(self) -> Option<Point> {
        let p = self.object().points[self.exposure];
        (p.band == self.filter).then_some(p)
    }
    fn resolved(mut self, tick: u64) -> Self {
        if let Some(start) = self.tour {
            let indices = self.visible();
            if let Ok(i) = indices.binary_search(&self.exposure) {
                let step = (tick.saturating_sub(start) / 17 % indices.len() as u64) as usize;
                self.exposure = indices[(i + step) % indices.len()];
            }
        }
        self
    }
    fn focus(&mut self, i: usize) {
        let points = &self.object().points;
        self.exposure = i.min(points.len() - 1);
        self.filter = points[self.exposure].band;
    }
    pub(crate) fn set(&mut self, p: Pick, tick: u64) {
        *self = self.resolved(tick);
        self.tour = None;
        match p {
            Pick::Object(i) => {
                self.object = i.min(IDS.len() - 1);
                self.focus(self.object().peak);
            }
            Pick::Exposure(i) => self.focus(i),
            Pick::Band(i) => {
                self.filter = i.min(BANDS.len() - 1);
                let points = &self.object().points;
                let distance = |j: usize| (points[j].mjd - points[self.exposure].mjd).abs();
                if let Some(&j) = self
                    .visible()
                    .iter()
                    .min_by(|&&a, &&b| distance(a).total_cmp(&distance(b)))
                {
                    self.exposure = j;
                }
            }
        }
    }
    pub(crate) fn action(&mut self, op: WidgetOp, tick: u64) {
        let c = self.resolved(tick);
        match op {
            WidgetOp::Tab(d) => {
                let a = c.visible();
                if let Ok(i) = a.binary_search(&c.exposure) {
                    self.set(
                        Pick::Exposure(a[i.saturating_add_signed(d.into()).min(a.len() - 1)]),
                        tick,
                    );
                }
            }
            WidgetOp::Item(d) => self.set(
                Pick::Band((c.filter as isize + isize::from(d)).rem_euclid(3) as usize),
                tick,
            ),
            WidgetOp::Verb => self.set(Pick::Object((c.object + 1) % IDS.len()), tick),
            WidgetOp::View => self.snr = !self.snr,
            WidgetOp::Tour if !c.visible().is_empty() => {
                *self = c;
                self.tour = self.tour.is_none().then_some(tick);
            }
            _ => {}
        }
    }
}

#[derive(Clone, Copy)]
struct Inks {
    night: Ink,
    edge: Ink,
    glass: Ink,
    reticle: Ink,
    muted: Ink,
    alert: Ink,
    bands: [Ink; 3],
}
impl Inks {
    fn from_pal(p: crate::palette::Palette) -> Self {
        let night = color_rgb(p.night_bg);
        let text = color_rgb(p.text);
        Self {
            night,
            edge: color_rgb(p.edge),
            glass: mix(color_rgb(p.secondary), text, 0.36),
            reticle: color_rgb(p.reticle),
            muted: color_rgb(p.muted),
            alert: color_rgb(p.alert),
            bands: [
                mix(color_rgb(p.primary), text, 0.58),
                mix(color_rgb(p.warn), night, 0.20),
                mix(color_rgb(p.secondary), night, 0.36),
            ],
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
    fn contains(self, (x, y): Pt) -> bool {
        (self.0..=self.2).contains(&x) && (self.1..=self.3).contains(&y)
    }
    fn fill(self, f: &mut PixelFb, ink: Ink, gain: f32) {
        quad(
            f,
            [
                self.pt(0., 0.),
                self.pt(1., 0.),
                self.pt(1., 1.),
                self.pt(0., 1.),
            ],
            ink,
            gain,
        );
    }
}
const BANK: Pane = Pane(0.024, 0.045, 0.700, 0.606);
const CURVE: Pane = Pane(0.075, 0.722, 0.687, 0.907);
fn object_chip(i: usize) -> Pane {
    let y = 0.063 + i as f32 * 0.092;
    Pane(0.733, y, 0.983, y + 0.080)
}
fn band_chip(i: usize) -> Pane {
    let x = 0.733 + i as f32 * 0.085;
    Pane(x, 0.365, x + 0.080, 0.453)
}
fn pixels(f: &PixelFb, p: Pt) -> Pt {
    (p.0 * f.w as f32, p.1 * f.h as f32)
}
fn line(f: &mut PixelFb, a: Pt, b: Pt, ink: Ink, gain: f32) {
    let width = (f.h as f32 / 480.).clamp(0.32, 0.72);
    f.line_aa(
        pixels(f, a),
        pixels(f, b),
        ink,
        width,
        width * 3.,
        gain,
        false,
    );
}
fn dashed(f: &mut PixelFb, a: Pt, b: Pt, ink: Ink, gain: f32) {
    let (x, y) = pixels(f, a);
    let (u, v) = pixels(f, b);
    let n = ((x - u).hypot(y - v) / 7.).ceil().max(1.);
    let at = |i: f32| (x + (u - x) * i / n, y + (v - y) * i / n);
    for i in 0..n as usize {
        f.line_aa(
            at(i as f32),
            at(i as f32 + 0.54),
            ink,
            0.52,
            1.2,
            gain,
            false,
        );
    }
}
fn quad(f: &mut PixelFb, pts: [Pt; 4], ink: Ink, gain: f32) {
    f.fill_quad_over(pts.map(|p| pixels(f, p)), ink, gain);
}
fn radius(f: &PixelFb) -> f32 {
    // The chart uses 75% of this radius. PixelFb skips rings at or below 0.5 px.
    (f.w as f32 * 0.0037).clamp(0.75, 3.2)
}
fn stem(f: &mut PixelFb, base: Pt, tip: Pt, p: Point, ink: Ink, gain: f32) {
    if p.flags == 0 {
        line(f, base, tip, ink, gain);
    } else {
        dashed(f, base, tip, ink, 0.8 * gain);
    }
}
fn glyph(f: &mut PixelFb, pt: Pt, p: Point, k: Inks, r: f32, gain: f32) {
    let (x, y) = pixels(f, pt);
    let ink = k.bands[p.band];
    let flagged = p.flags != 0;
    let fill = if flagged { k.night } else { ink };
    if p.band == 1 {
        f.dot_glow(x, y, fill, r, r + 0.5, gain, false);
        f.ring_aa(x, y, r, ink, 0.56, 1.3, gain, false);
    } else {
        let q = if p.band == 0 {
            [
                (x, y - r * 1.3),
                (x + r * 1.3, y),
                (x, y + r * 1.3),
                (x - r * 1.3, y),
            ]
        } else {
            [
                (x - r, y - r),
                (x + r, y - r),
                (x + r, y + r),
                (x - r, y + r),
            ]
        };
        f.fill_quad_over(q, fill, gain);
        for i in 0..4 {
            f.line_aa(q[i], q[(i + 1) % 4], ink, 0.54, 1.1, gain, false);
        }
    }
    if flagged {
        // At halfblock resolution many rims share a pixel. Keep the filter
        // visible through them, including in the crowded pre-explosion rows.
        let opacity = (r * 0.32).min(0.64);
        f.ring_aa(
            x,
            y,
            r * 1.45 + 0.8,
            k.alert,
            0.38,
            0.9,
            gain * opacity,
            false,
        );
    }
}
fn whisker(f: &mut PixelFb, ends: [Pt; 2], ink: Ink, gain: f32) {
    line(f, ends[0], ends[1], ink, gain);
    let cap = radius(f) * 1.3;
    for (x, y) in ends.map(|p| pixels(f, p)) {
        f.line_aa((x - cap, y), (x + cap, y), ink, 0.46, 1., gain, false);
    }
}

const VOLUME: Box3D = Box3D::new(-1.38, 1.38, -0.30, 0.94, -0.66, 0.66);
const SPAN: f32 = 1.31;
fn angles(cam: OrbitCamera) -> (i16, i16) {
    // Clamp in whole 1/96 radian steps inside the safe glass viewing angles.
    let yaw = ((cam.yaw_off - 0.32) * 96.).round().clamp(-103., 103.);
    let pitch = ((cam.pitch_off + 0.40) * 96.).round().clamp(16., 99.);
    (yaw as i16, pitch as i16)
}
fn cam_key(cam: OrbitCamera) -> u64 {
    let (yaw, pitch) = angles(cam);
    u64::from(yaw as u16) << 16 | u64::from(pitch as u16)
}
#[derive(Clone, Copy)]
struct Chamber {
    stage: StageBox25,
    object: &'static Object,
    snr: bool,
}
impl Chamber {
    fn new(c: Ctrl, cam: OrbitCamera) -> Self {
        let (yaw, pitch) = angles(cam);
        // Use a fixed virtual viewport for Kitty pixels, half blocks and clicks.
        let stage = StageBox25::fit(
            f32::from(yaw) / 96.,
            f32::from(pitch) / 96.,
            9.,
            VOLUME,
            [0.; 4],
            640.,
            390.,
        );
        Self {
            stage,
            object: c.object(),
            snr: c.snr,
        }
    }
    fn pt(self, world: World) -> Pt {
        let ((x, y), _) = self.stage.pt(world);
        BANK.pt(x / 640., y / 390.)
    }
    fn x(self, p: Point) -> f32 {
        (2. * self.object.time(p) - 1.) * SPAN
    }
    fn height(self, value: f64) -> f32 {
        // Resolve the faint signed baseline below the glass. The gain is
        // identified on the chamber, while the lower plot stays linear.
        let gain = if value < 0. {
            negative_gain(self.snr)
        } else {
            1
        };
        (value / self.object.scales[usize::from(self.snr)].1) as f32 * 0.90 * gain as f32
    }
    fn sample(self, p: Point, sigma: f64) -> World {
        (
            self.x(p),
            self.height(p.value(self.snr) + sigma * p.sigma(self.snr)),
            RAILS[p.band],
        )
    }
    fn plane(self, y: f32) -> [Pt; 4] {
        let b = VOLUME;
        [
            (b.x0, y, b.z0),
            (b.x1, y, b.z0),
            (b.x1, y, b.z1),
            (b.x0, y, b.z1),
        ]
        .map(|p| self.pt(p))
    }
    fn grid(self, f: &mut PixelFb, k: Inks) {
        let b = VOLUME;
        let floor = self.plane(b.y0);
        quad(f, floor, k.edge, 0.21);
        for i in 0..4 {
            line(f, floor[i], floor[(i + 1) % 4], k.glass, 0.30);
        }
        for i in 0..=12 {
            let x = SPAN * (i as f32 / 6. - 1.);
            let rear = self.pt((x, b.y0, b.z0));
            line(f, rear, self.pt((x, b.y0, b.z1)), k.edge, 0.56);
            line(f, rear, self.pt((x, 0.90, b.z0)), k.edge, 0.34);
        }
        for i in 0..=4 {
            let y = i as f32 * 0.225;
            line(
                f,
                self.pt((-SPAN, y, b.z0)),
                self.pt((SPAN, y, b.z0)),
                k.muted,
                0.16,
            );
        }
    }
    fn datum(self, f: &mut PixelFb, k: Inks) {
        let top = self.plane(0.);
        let base = self.plane(-0.031);
        quad(f, top, k.glass, 0.115);
        for i in 0..4 {
            let j = (i + 1) % 4;
            quad(f, [top[i], top[j], base[j], base[i]], k.glass, 0.14);
            line(f, top[i], top[j], k.glass, 0.70);
        }
        for i in 0..=8 {
            let x = SPAN * (i as f32 / 4. - 1.);
            line(
                f,
                self.pt((x, 0., -0.62)),
                self.pt((x, 0., 0.62)),
                k.glass,
                0.18,
            );
        }
        let mut order = [0, 1, 2];
        let depth = |i: usize| self.stage.pt((0., 0., RAILS[i])).1;
        order.sort_by(|&a, &b| depth(a).total_cmp(&depth(b)));
        for i in order {
            let z = RAILS[i];
            let ink = k.bands[i];
            let rail = |x, z| self.pt((x, 0., z));
            quad(
                f,
                [
                    rail(-SPAN, z - 0.032),
                    rail(SPAN, z - 0.032),
                    rail(SPAN, z + 0.032),
                    rail(-SPAN, z + 0.032),
                ],
                ink,
                0.32,
            );
            line(f, rail(-SPAN, z), rail(SPAN, z), ink, 0.93);
            for x in [-SPAN, SPAN] {
                let (u, v) = pixels(f, rail(x, z));
                f.dot_glow(u, v, ink, radius(f), radius(f) * 3.5, 0.86, true);
            }
        }
        if self.snr {
            let guide = self.plane(self.height(5.));
            quad(f, guide, k.reticle, 0.065);
            for i in 0..4 {
                dashed(f, guide[i], guide[(i + 1) % 4], k.reticle, 0.87);
            }
        }
    }
    fn exposure(self, f: &mut PixelFb, k: Inks, p: Point, depth: f32) {
        let ink = k.bands[p.band];
        let gain = 0.56 + 0.44 * self.stage.fade(depth);
        let (x, y, z) = self.sample(p, 0.);
        let base = self.pt((x, 0., z));
        let tip = self.pt((x, y, z));
        stem(f, base, tip, p, ink, 0.49 * gain);
        whisker(
            f,
            [-1., 1.].map(|s| self.pt(self.sample(p, s))),
            ink,
            gain * 0.81,
        );
        glyph(f, tip, p, k, radius(f), gain);
    }
    fn draw(self, f: &mut PixelFb, k: Inks) {
        self.grid(f, k);
        let mut marks: Vec<_> = self
            .object
            .points
            .iter()
            .map(|&p| (p, self.stage.pt(self.sample(p, 0.)).1))
            .collect();
        marks.sort_by(|a, b| a.1.total_cmp(&b.1));
        for &(p, depth) in &marks {
            if p.uj < 0. {
                self.exposure(f, k, p, depth);
            }
        }
        self.datum(f, k);
        for &(p, depth) in &marks {
            if p.uj >= 0. {
                self.exposure(f, k, p, depth);
            }
        }
    }
}
fn negative_gain(snr: bool) -> u8 {
    if snr { 12 } else { 4 }
}

// Keep the orthographic comparison in difference flux, even in S/N view.
fn flux_y(o: &Object, value: f64) -> f32 {
    let (lo, hi) = o.scales[0];
    CURVE.pt(0., ((hi - value) / (hi - lo)) as f32).1
}
fn curve_pt(o: &Object, p: Point) -> Pt {
    (CURVE.pt(o.time(p), 0.).0, flux_y(o, p.uj))
}
fn curve(f: &mut PixelFb, c: Ctrl, k: Inks) {
    let o = c.object();
    Pane(0.016, 0.679, 0.708, 0.974).fill(f, k.edge, 0.19);
    for i in 0..=8 {
        let u = i as f32 / 8.;
        line(f, CURVE.pt(u, 0.), CURVE.pt(u, 1.), k.muted, 0.24);
    }
    for i in 0..4 {
        let v = i as f32 / 4.;
        line(f, CURVE.pt(0., v), CURVE.pt(1., v), k.edge, 0.56);
    }
    let y = flux_y(o, 0.);
    line(f, (CURVE.0, y), (CURVE.2, y), k.glass, 0.84);
    for i in 1..=3 {
        let band = (c.filter + i) % 3;
        let gain = if band == c.filter { 1. } else { 0.36 };
        for &j in &o.filters[band] {
            let p = o.points[j];
            let pt = curve_pt(o, p);
            let ends = [p.uj - p.err, p.uj + p.err].map(|v| (pt.0, flux_y(o, v)));
            whisker(f, ends, k.bands[band], gain);
            glyph(f, pt, p, k, radius(f) * 0.75, gain);
        }
    }
}
fn chips(f: &mut PixelFb, c: Ctrl, k: Inks) {
    Pane(0.72, 0.018, 0.992, 0.98).fill(f, k.edge, 0.20);
    line(f, (0.72, 0.02), (0.72, 0.98), k.glass, 0.44);
    for i in 0..3 {
        for (chip, ink, active) in [
            (object_chip(i), k.glass, i == c.object),
            (band_chip(i), k.bands[i], i == c.filter),
        ] {
            let intensity = if active { 1. } else { 0.30 };
            chip.fill(f, ink, intensity * 0.26);
            line(f, chip.pt(0., 1.), chip.pt(1., 1.), ink, intensity);
            line(f, chip.pt(0., 0.), chip.pt(0., 1.), ink, intensity);
        }
    }
}
fn backdrop(f: &mut PixelFb, c: Ctrl, chamber: Chamber, k: Inks) {
    f.fill_bg(k.night);
    stage25d::draw_chamber_frame(f, k.edge, k.glass);
    chamber.draw(f, k);
    curve(f, c, k);
    chips(f, c, k);
}
fn indicator(f: &mut PixelFb, p: Point, o: &Object, k: Inks) {
    // The three rings share one observed magnitude. No other filter is
    // sampled at the cursor time and no light curve is reconstructed.
    let amplitude = (p.uj.abs() / o.points[o.peak].uj) as f32;
    let (x, y) = pixels(f, (0.072, 0.158));
    let r = (f.w as f32 * 0.041).min(f.h as f32 * 0.085) * amplitude.sqrt();
    let ink = k.bands[p.band];
    f.dot_glow(x, y, ink, 0.19 * r, r * 1.51, 0.64 * amplitude, false);
    for (i, band) in k.bands.into_iter().enumerate() {
        f.ring_aa(
            x,
            y,
            r * (0.52 + i as f32 * 0.24),
            band,
            0.71,
            2.6,
            0.84,
            false,
        );
    }
}
fn reticle(f: &mut PixelFb, pt: Pt, p: Point, k: Inks) {
    let (x, y) = pixels(f, pt);
    let r = radius(f) * 2.65 + 1.7;
    f.ring_aa(x, y, r, k.reticle, 0.78, 3., 0.94, true);
    glyph(f, pt, p, k, radius(f) * 1.28, 1.);
}
fn cursor(f: &mut PixelFb, chamber: Chamber, p: Point, k: Inks) {
    let (x, y, z) = chamber.sample(p, 0.);
    let tip = chamber.pt((x, y, z));
    let ink = k.bands[p.band];
    let slice = |h, z| chamber.pt((x, h, z));
    quad(
        f,
        [
            slice(0., -0.63),
            slice(0., 0.63),
            slice(y, 0.63),
            slice(y, -0.63),
        ],
        ink,
        0.09,
    );
    line(f, slice(0., -0.63), slice(0., 0.63), k.reticle, 0.80);
    stem(f, slice(0., z), tip, p, k.reticle, 0.60);
    reticle(f, tip, p, k);
    let pt = curve_pt(chamber.object, p);
    line(f, (pt.0, CURVE.1), (pt.0, CURVE.3), k.reticle, 0.74);
    line(f, (CURVE.0, pt.1), pt, ink, 0.36);
    reticle(f, pt, p, k);
    indicator(f, p, chamber.object, k);
}
fn color_key(ink: Ink) -> u64 {
    u64::from(u32::from_be_bytes([0, ink[0], ink[1], ink[2]]))
}
fn params(c: Ctrl, cam: OrbitCamera) -> u64 {
    (cam_key(cam) << 8) | ((c.object as u64) << 4) | ((c.filter as u64) << 1) | u64::from(c.snr)
}
fn draw(f: &mut PixelFb, c: Ctrl, cam: OrbitCamera) {
    let k = Inks::from_pal(theme::pal());
    let chamber = Chamber::new(c, cam);
    let key = BackdropKey {
        tag: TAG,
        w: f.w as u16,
        h: f.h as u16,
        pal_hash: holo::palette_hash(theme::pal()),
        params: holo::sig_hash(&[params(c, cam), color_key(k.muted), color_key(k.reticle)]),
    };
    cache::get_or_render(f, key, cam.moving(), |f| backdrop(f, c, chamber, k));
    if let Some(p) = c.point() {
        cursor(f, chamber, p, k);
    }
}

fn state(st: &SceneState) -> Ctrl {
    st.tracking
        .map(|t| t.supernova)
        .unwrap_or_default()
        .resolved(st.tick)
}
fn canvas(r: Rect, st: &SceneState) -> Option<Rect> {
    (r.width >= 88 && r.height >= 25 && holo::grid::graphical(st))
        .then(|| Rect::new(r.x, r.y + 3, r.width, r.height - 4))
}
fn label(buf: &mut Buffer, a: Rect, (u, v): Pt, s: &str, style: Style) {
    let dx = (u * f32::from(a.width)) as u16;
    let dy = (v * f32::from(a.height)) as u16;
    write(
        buf,
        Rect::new(a.x + dx, a.y + dy, a.width - dx, 1),
        s,
        style,
    );
}
fn missing(c: Ctrl) -> String {
    format!("NO {}-BAND EXPOSURES", BANDS[c.filter])
}
fn rail(buf: &mut Buffer, a: Rect, c: Ctrl) {
    let pal = theme::pal();
    let k = Inks::from_pal(pal);
    label(buf, a, (0.74, 0.016), "P48 / OBJECT", fg(pal.muted));
    for i in 0..3 {
        let name = format!("{}  {}", IDS[i], ["Ia", "91T", "91bg"][i]);
        let style = if c.object == i {
            bold(pal.primary)
        } else {
            fg(pal.text)
        };
        label(buf, a, object_chip(i).pt(0.05, 0.5), &name, style);
        let name = format!("{} {}", BANDS[i], c.object().filters[i].len());
        let [r, g, b] = k.bands[i];
        let style = if c.filter == i {
            bold(pal.text)
        } else {
            fg(Color::Rgb(r, g, b))
        };
        label(buf, a, band_chip(i).pt(0.14, 0.5), &name, style);
    }
    let Some(p) = c.point() else {
        label(buf, a, (0.74, 0.55), &missing(c), bold(pal.warn));
        return;
    };
    let flag_style = if p.flags == 0 {
        fg(pal.text)
    } else {
        bold(pal.alert)
    };
    let rows = [
        (format!("{} / OBSERVER MJD", BANDS[p.band]), fg(pal.muted)),
        (format!("{:.7}", p.mjd), bold(pal.reticle)),
        ("DIFF FLUX ~uJy".into(), fg(pal.muted)),
        (format!("{:+.5}", p.uj), bold(pal.text)),
        (format!("+/- {:.5}", p.err), fg(pal.text)),
        ("1 SIGMA / AB 23.9".into(), fg(pal.muted)),
        (format!("S/N  {:+.4}", p.value(true)), bold(pal.primary)),
        (format!("FLAG {}", p.flags), flag_style),
        ("RIM = FLAG != 0".into(), fg(pal.muted)),
    ];
    for (i, (text, style)) in rows.iter().enumerate() {
        label(buf, a, (0.745, 0.49 + i as f32 * 0.057), text, *style);
    }
}
fn labels(buf: &mut Buffer, a: Rect, c: Ctrl) {
    let pal = theme::pal();
    rail(buf, a, c);
    label(buf, a, (0.022, 0.014), "FLUX INDICATOR", fg(pal.muted));
    let mode = if c.snr {
        "S/N = 5  /  DASHED GUIDE"
    } else {
        "Y = 0  /  ZERO-FLUX GLASS"
    };
    label(buf, a, (0.398, 0.014), mode, bold(pal.secondary));
    label(
        buf,
        a,
        (0.021, 0.617),
        &format!("NEG = PRE-EXPLOSION BASELINE  x{}", negative_gain(c.snr)),
        fg(pal.muted),
    );
    label(
        buf,
        a,
        (0.441, 0.617),
        "MJD / ~uJy +/- 1 SIGMA",
        fg(pal.text),
    );
    let o = c.object();
    label(
        buf,
        a,
        (0.018, CURVE.1),
        &format!("{:.0}", o.scales[0].1),
        fg(pal.muted),
    );
    label(buf, a, (0.018, flux_y(o, 0.)), "0.0", bold(pal.secondary));
    for i in 0..=4 {
        let u = i as f32 / 4.;
        let mjd = o.domain.0 + (o.domain.1 - o.domain.0) * f64::from(u);
        let x = CURVE.pt(u, 0.).0 - 2.5 / f32::from(a.width);
        label(buf, a, (x, 0.96), &format!("{mjd:.0}"), fg(pal.muted));
    }
}
fn mode(c: Ctrl) -> &'static str {
    if c.snr { "S/N" } else { "FLUX" }
}
fn summary(c: Ctrl) -> String {
    format!(
        "{} / {} / {} / {} / {} exposures",
        IDS[c.object],
        CLASSES[c.object],
        if c.tour.is_some() { "TOUR" } else { "LOCK" },
        mode(c),
        c.object().points.len()
    )
}
fn receipt(c: Ctrl, width: u16) -> Vec<String> {
    let title = format!("{} / {}", IDS[c.object], CLASSES[c.object]);
    let Some(p) = c.point() else {
        return vec![title, missing(c)];
    };
    let time = format!("{} MJD {:.7}  AB 23.9", BANDS[p.band], p.mjd);
    let flux = format!("FLUX {:+.5} +/- {:.5} ~uJy", p.uj, p.err);
    let quality = format!("S/N {:+.4}  FLAG {}", p.value(true), p.flags);
    if width >= 58 {
        vec![format!("{title}  {time}"), format!("{flux}  {quality}")]
    } else {
        vec![title, time, flux, quality]
    }
}
fn compact(buf: &mut Buffer, r: Rect, c: Ctrl) {
    let pal = theme::pal();
    let [g, red, i] = c.object().filters.each_ref().map(Vec::len);
    let mut lines = receipt(c, r.width);
    lines.extend([
        format!("1 SIGMA / g {g} r {red} i {i}"),
        format!(
            "ZTF DR1 / {} / {}",
            mode(c),
            if c.tour.is_some() { "TOUR" } else { "LOCK" }
        ),
        "NEG = PRE-EXPLOSION BASELINE".into(),
        "A/D Exposure W/S Filter F Object V Flux/SN T Tour".into(),
    ]);
    let mut y = 0;
    for (n, line) in lines.iter().enumerate() {
        let style = if n == 0 {
            bold(pal.primary)
        } else {
            fg(pal.text)
        };
        let mut rest = line.as_str();
        let width = usize::from(r.width);
        while !rest.is_empty() && y < r.height {
            let split = if rest.len() <= width {
                rest.len()
            } else {
                rest[..=width].rfind(' ').unwrap_or(width)
            };
            write(buf, row(r, y), &rest[..split], style);
            rest = rest[split..].trim_start();
            y += 1;
        }
    }
}
fn panel(buf: &mut Buffer, a: Rect, c: Ctrl, cam: OrbitCamera) {
    let pal = theme::pal();
    let sig = holo::sig_hash(&[
        u64::from(TAG),
        params(c, cam),
        c.exposure as u64,
        u64::from(c.tour.is_some()),
        c.tour.unwrap_or_default(),
        u64::from(holo::palette_hash(pal)),
        color_key(color_rgb(pal.reticle)),
        color_key(color_rgb(pal.muted)),
    ]);
    holo::grid::present(buf, a, sig, |f| draw(f, c, cam));
}
pub(crate) fn render(buf: &mut Buffer, r: Rect, st: &SceneState) {
    if r.is_empty() {
        return;
    }
    let c = state(st);
    if let Some((info, area)) = holo::grid::compact(r, st, canvas(r, st)) {
        compact(buf, info, c);
        panel(buf, area, c, st.camera);
        let pal = theme::pal();
        for offset in 0..BANDS.len() {
            let i = (c.filter + offset) % BANDS.len();
            let label = BANDS[i];
            let p = band_chip(i);
            holo::grid::tag(
                buf,
                area,
                [p.0, p.pt(0., 0.5).1, p.2],
                label,
                if i == c.filter {
                    pal.primary
                } else {
                    pal.muted
                },
            );
        }
        if let Some(p) = c.point() {
            // Keep both rows of a reading clear of the filter buttons
            // even if both positions round to the same terminal row.
            let h = f32::from(area.height.max(1));
            let after_chips = ((band_chip(0).pt(0., 0.5).1 * h).floor() + 1.) / h;
            holo::grid::legend(
                buf,
                area,
                [0.736, after_chips.max(0.48), 0.981, 0.956],
                &[
                    ("S/N", &format!("{:+.2}", p.value(true))),
                    ("FLAG", &p.flags.to_string()),
                ],
            );
        }
        return;
    }
    let Some(a) = canvas(r, st) else {
        compact(buf, r, c);
        return;
    };
    let pal = theme::pal();
    theme::fill(buf, row(r, 0), pal.bar);
    write(
        buf,
        row(r, 0),
        " SUPERNOVA COLOR REPLAY  /  ZTF DR1     P48  /  DIFFERENCE PHOTOMETRY",
        bold(pal.primary),
    );
    write(buf, row(r, 1), &format!(" {}", summary(c)), fg(pal.text));
    write(
        buf,
        row(r, 2),
        " g DIAMOND   r CIRCLE   i SQUARE    /    UNBINNED   NO FIT   AB 23.9",
        fg(pal.muted),
    );
    panel(buf, a, c, st.camera);
    labels(buf, a, c);
    write(
        buf,
        row(r, r.height - 1),
        " A/D Exposure   W/S Filter   F Object   V Flux/S/N   T Tour/Lock   Drag 3D",
        fg(pal.muted),
    );
}

fn pick_norm(pt: Pt, a: Rect, c: Ctrl, cam: OrbitCamera) -> Option<Pick> {
    for i in 0..3 {
        if object_chip(i).contains(pt) {
            return Some(Pick::Object(i));
        }
        if band_chip(i).contains(pt) {
            return Some(Pick::Band(i));
        }
    }
    if pt.0 > 0.715 {
        return None;
    }
    let chamber = Chamber::new(c, cam);
    let distance = |p| {
        let (x, y) = if pt.1 >= 0.675 {
            curve_pt(c.object(), p)
        } else {
            chamber.pt(chamber.sample(p, 0.))
        };
        ((x - pt.0) * f32::from(a.width)).hypot((y - pt.1) * 2. * f32::from(a.height))
    };
    c.object()
        .points
        .iter()
        .enumerate()
        .map(|(i, &p)| (i, distance(p)))
        .filter(|&(_, d)| d <= 1.65)
        .min_by(|a, b| a.1.total_cmp(&b.1))
        .map(|(i, _)| Pick::Exposure(i))
}
pub(crate) fn pick(r: Rect, x: u16, y: u16, st: &SceneState) -> Option<Pick> {
    let a = holo::grid::bounds(r, st, canvas(r, st))?;
    if !a.contains((x, y).into()) {
        return None;
    }
    let pt = (
        (f32::from(x - a.x) + 0.5) / f32::from(a.width),
        (f32::from(y - a.y) + 0.5) / f32::from(a.height),
    );
    pick_norm(pt, a, state(st), st.camera)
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
    fn native_rows_preserve_negative_flux_uncertainty_and_flag_words() {
        assert!(URL.ends_with("/dr1"));
        let data = archive();
        assert_eq!(data.each_ref().map(|o| o.points.len()), [146, 222, 85]);
        assert_eq!(
            data.each_ref().map(|o| o.filters.each_ref().map(Vec::len)),
            [[48, 80, 18], [106, 98, 18], [29, 56, 0]]
        );
        let all: Vec<_> = data.iter().flat_map(|o| &o.points).collect();
        assert_eq!(all.len(), 453);
        assert_eq!(all.iter().filter(|p| p.uj < 0.).count(), 35);
        assert_eq!(
            [0, 2, 2048, 2050].map(|v| all.iter().filter(|p| p.flags == v).count()),
            [12, 56, 4, 381]
        );
        let p = all[0];
        assert_eq!(p.flags, 2);
        assert!((p.uj + 8.53477822265).abs() < 1e-9);
        assert!((p.err - 6.47582230523).abs() < 1e-9);
        assert!((p.value(true) + 40.05949225401113 / 30.39541821794232).abs() < 1e-10);
        let peak = data[1].points[data[1].peak];
        assert_eq!(peak.band, 0);
        assert!((peak.mjd - 58267.1753356).abs() < 1e-8);
        assert!((peak.uj - 768.90477251).abs() < 1e-7);
    }

    #[test]
    fn signed_samples_and_both_whisker_ends_fit_the_chamber() {
        for object in 0..3 {
            for snr in [false, true] {
                let c = Ctrl {
                    object,
                    snr,
                    ..Ctrl::default()
                };
                let chamber = Chamber::new(c, OrbitCamera::default());
                assert_eq!(chamber.height(0.), 0.);
                for &p in &c.object().points {
                    let (_, y, z) = chamber.sample(p, 0.);
                    assert_eq!(z, RAILS[p.band]);
                    assert_eq!(y < 0., p.uj < 0.);
                    assert_eq!(
                        curve_pt(c.object(), p).1 > flux_y(c.object(), 0.),
                        p.uj < 0.
                    );
                    assert!(chamber.sample(p, -1.).1 >= VOLUME.y0);
                    assert!(chamber.sample(p, 1.).1 <= VOLUME.y1);
                }
            }
        }
    }

    #[test]
    fn native_steps_tour_and_missing_filter_do_not_synthesize_points() {
        let mut c = Ctrl::default();
        assert!(c.is_3d());
        let start = c.exposure;
        let key = params(c, OrbitCamera::default());
        c.action(WidgetOp::Tab(1), 0);
        assert!(c.exposure > start);
        assert_eq!(params(c, OrbitCamera::default()), key);
        c.action(WidgetOp::Tab(-1), 0);
        assert_eq!(c.exposure, start);
        c.action(WidgetOp::Tour, 100);
        let advanced = c.resolved(117).exposure;
        assert_ne!(advanced, start);
        c.action(WidgetOp::Tour, 117);
        assert_eq!(c.resolved(600).exposure, advanced);
        c.action(WidgetOp::Item(1), 0);
        assert_eq!(c.point().unwrap().band, 1);
        c.action(WidgetOp::View, 0);
        assert!(c.snr);
        c.action(WidgetOp::Verb, 0);
        assert_eq!(c.object, 1);
        c.action(WidgetOp::Verb, 0);
        c.set(Pick::Band(2), 0);
        assert!(c.point().is_none());
        assert!(missing(c).contains("NO i-BAND"));
        c.action(WidgetOp::Tab(1), 0);
        assert!(c.point().is_none());
        c.set(Pick::Exposure(0), 0);
        assert_eq!(c.point().unwrap().mjd, archive()[2].points[0].mjd);
    }

    #[test]
    fn orbit_and_linked_plot_pick_the_same_native_exposure() {
        let map = BTreeMap::new();
        let tracking = Tracking::default();
        let mut st = SceneState::demo_for_test(&map, &tracking);
        let r = Rect::new(4, 5, 152, 46);
        let a = canvas(r, &st).unwrap();
        let cell = |(x, y): Pt| {
            (
                a.x + (x * f32::from(a.width)) as u16,
                a.y + (y * f32::from(a.height)) as u16,
            )
        };
        let c = state(&st);
        let p = *c.object().points.last().unwrap();
        let before = Chamber::new(c, st.camera);
        st.camera.drag(36, 9);
        let after = Chamber::new(c, st.camera);
        let tip = after.pt(after.sample(p, 0.));
        assert_ne!(tip, before.pt(before.sample(p, 0.)));
        for pt in [tip, curve_pt(c.object(), p)] {
            let (x, y) = cell(pt);
            assert_eq!(pick(r, x, y, &st), Some(Pick::Exposure(145)));
        }
        for i in 0..3 {
            let (x, y) = cell(object_chip(i).pt(0.5, 0.5));
            assert_eq!(pick(r, x, y, &st), Some(Pick::Object(i)));
            let (x, y) = cell(band_chip(i).pt(0.5, 0.5));
            assert_eq!(pick(r, x, y, &st), Some(Pick::Band(i)));
        }
    }

    #[test]
    fn quantization_and_view_switch_preserve_the_linear_plot() {
        let mut cam = OrbitCamera::default();
        let c = Ctrl::default();
        let mut fb = PixelFb::default();
        fb.resize_no_clear(500, 280);
        draw(&mut fb, c, cam);
        let original = fb.rgba.clone();
        cam.yaw_off = 0.0001;
        draw(&mut fb, c, cam);
        assert_eq!(original, fb.rgba);
        cam.drag(-39, 15);
        draw(&mut fb, Ctrl { snr: true, ..c }, cam);
        let start = fb.w * 4 * 196;
        assert_ne!(original[..start], fb.rgba[..start]);
        assert_eq!(original[start..], fb.rgba[start..]);
    }

    #[test]
    fn every_theme_has_distinct_kitty_and_halfblock_frames_and_registers_the_canvas() {
        let map = BTreeMap::new();
        let tracking = Tracking::default();
        let st = SceneState::demo_for_test(&map, &tracking);
        let r = Rect::new(2, 4, 88, 25);
        let a = canvas(r, &st).unwrap();
        let caps = kitty::GpuCaps {
            mode: kitty::GpuMode::KittyDirect,
            cell_w: 6,
            cell_h: 12,
        };
        let mut gpu = HashSet::new();
        let mut fallback = HashSet::new();
        for id in ThemeId::ALL {
            theme::with_palette(id.palette(), || {
                assert_eq!(HashSet::from(Inks::from_pal(theme::pal()).bands).len(), 3);
                holo::begin_frame(caps, false, false, false);
                let mut buf = Buffer::empty(r);
                render(&mut buf, r, &st);
                holo::skip_rects(|areas| assert_eq!(areas, &[a]));
                let mut bytes = Vec::new();
                kitty::flush_pending(&mut bytes).unwrap();
                assert!(bytes.len() > 1000);
                assert!(gpu.insert(bytes));
                assert!(text(&buf).contains("58279.1963542"));
                holo::begin_frame(kitty::GpuCaps::default(), false, false, false);
                let mut buf = Buffer::empty(r);
                render(&mut buf, r, &st);
                holo::skip_rects(|areas| assert_eq!(areas, &[a]));
                let colors: Vec<_> = buf
                    .content
                    .iter()
                    .filter(|cell| crate::holo::grid::is_graphic_cell(cell))
                    .map(|c| (c.fg, c.bg))
                    .collect();
                assert!(colors.len() > 500);
                assert!(colors.iter().any(|(a, b)| a != b));
                assert!(fallback.insert(colors));
                assert!(text(&buf).contains("FLAG 2050"));
            });
        }
        holo::begin_frame(kitty::GpuCaps::default(), false, false, false);
    }

    #[test]
    fn bands_stay_separated_in_luminance_even_in_monochrome() {
        let mut pal = theme::pal();
        pal.primary = pal.text;
        pal.secondary = pal.text;
        pal.warn = pal.text;
        for palette in ThemeId::ALL.into_iter().map(ThemeId::palette).chain([pal]) {
            let [g, r, i] = Inks::from_pal(palette).bands.map(|[red, green, blue]| {
                0.2126 * f32::from(red) + 0.7152 * f32::from(green) + 0.0722 * f32::from(blue)
            });
            assert!(g > r + 20. && r > i + 20., "{g} {r} {i}");
        }
    }

    #[test]
    fn two_rows_fit_every_native_receipt_at_58_columns() {
        let mut c = Ctrl::default();
        for (object, data) in archive().iter().enumerate() {
            c.set(Pick::Object(object), 0);
            for (exposure, p) in data.points.iter().enumerate() {
                c.set(Pick::Exposure(exposure), 0);
                let rows = receipt(c, 58);
                assert_eq!(rows.len(), 2);
                assert!(rows.iter().all(|s| s.is_ascii() && s.len() <= 58));
                assert!(rows[0].contains(&format!("MJD {:.7}", p.mjd)));
                assert!(rows[1].ends_with(&format!("FLAG {}", p.flags)));
            }
        }
    }

    #[test]
    fn compact_receipts_are_ascii_and_never_pick() {
        let map = BTreeMap::new();
        let tracking = Tracking::default();
        let mut st = SceneState::demo_for_test(&map, &tracking);
        for (w, h, ascii, reduced) in [
            (0, 0, false, false),
            (10, 5, false, false),
            (56, 8, false, false),
            (58, 2, false, false),
            (87, 30, false, false),
            (120, 30, true, false),
            (120, 30, false, true),
        ] {
            st.ascii = ascii;
            st.reduced_color = reduced;
            holo::begin_frame(kitty::GpuCaps::default(), ascii, reduced, false);
            let r = Rect::new(2, 1, w, h);
            let mut buf = Buffer::empty(r);
            render(&mut buf, r, &st);
            holo::skip_rects(|areas| assert!(areas.is_empty()));
            let s = text(&buf);
            assert!(s.is_ascii());
            assert_eq!(pick(r, 95, 8, &st), None);
            if w >= 56 {
                for field in [
                    "ZTF18aaxdrjn",
                    "MJD 58279.1963542",
                    "+593.03934 +/- 3.11548",
                    "S/N +190.3526",
                    "FLAG 2050",
                    "AB 23.9",
                ] {
                    assert!(s.contains(field), "{field}");
                }
            }
        }
        holo::begin_frame(kitty::GpuCaps::default(), false, false, false);
    }
}
