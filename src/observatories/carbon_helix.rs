//! NOAA GML monthly surface air flask observations. No infilling.
use crate::{
    holo::{
        self,
        cache::{self, BackdropKey},
        color_rgb,
        fb::PixelFb,
        stage25d::OrthoCam25,
    },
    input::OrbitCamera,
    keymap::WidgetOp,
    scenes::SceneState,
    theme::{self, MUTED, TEAL},
};
use ratatui::{buffer::Buffer, layout::Rect, style::Color};
use std::f32::consts::TAU;

use super::display::{self, MONTHS, inks, label as text_at, line, px as pix, quad};
pub(super) const BANDS: (u16, u16) = (3, 1);
pub(super) const KEYS: crate::keymap::WidgetKeys =
    super::keys("Year", "Month", "Baseline", "Station", Some("Decade"));
pub(super) const SOURCES: &[&str] = &[
    "NOAA GML / CO2 MONTHLY SURFACE AIR FLASKS / 1976-2025",
    URL,
    "Station records only. Four reference sites and up to one selected site. Gaps remain blank. The annual mean needs a full year.",
];

impl Ctrl {
    pub(super) fn is_3d(self) -> bool {
        true
    }
}

const URL: &str = "https://gml.noaa.gov/data/dataset.php?item=brw-co2-flask-month";
const TAG: u16 = Ctrl::TAG;
const FIRST: usize = 1976;
const NY: usize = 50;
const N: usize = NY * 12;
const ANCHOR: usize = (2024 - FIRST) * 12 + 7;
const REFERENCES: usize = 4;

macro_rules! stations {
    ($(($id:literal, $code:literal, $name:literal, $region:literal, $detail:literal,
        $aliases:literal, $lat:expr, $lon:expr),)+) => {
        pub(crate) const PLACES: &[crate::places::Place] = &[
            $(crate::places::Place::new(
                $id, $name, $region, $detail,
                concat!("https://gml.noaa.gov/data/dataset.php?item=", $id, "-co2-flask-month"),
            ).coords($lat, $lon).aliases($aliases),)+
        ];
        const CODE: [&str; PLACES.len()] = [$($code,)+];
    };
}
include!(concat!(
    env!("WORLDDATA_FIXTURES_DIR"),
    "/carbon_helix/stations.in"
));

static RAW: std::sync::LazyLock<Vec<u8>> =
    archive_bytes!("carbon_helix/months.bin", PLACES.len() * N * 2);

fn colors() -> [Ink; 5] {
    let k = inks();
    [k.cool, k.warm, k.violet, k.primary, k.text]
}
type Ink = [u8; 3];
type P = (f32, f32);

fn ppm(k: usize, i: usize) -> Option<f32> {
    let j = 2 * (k * N + i);
    let n = u16::from_le_bytes([RAW[j], RAW[j + 1]]);
    (n != 0).then_some(f32::from(n) * 0.01)
}
fn mean(k: usize, y: usize) -> Option<f32> {
    let mut sum = 0.;
    for m in 0..12 {
        sum += ppm(k, y * 12 + m)?;
    }
    Some(sum / 12.)
}
#[derive(Clone, Copy, Debug, Eq, PartialEq, Hash)]
enum Basis {
    Raw,
    Annual,
    Growth,
}
impl Basis {
    fn next(self) -> Self {
        match self {
            Self::Raw => Self::Annual,
            Self::Annual => Self::Growth,
            Self::Growth => Self::Raw,
        }
    }
    fn caption(self) -> &'static str {
        match self {
            Self::Raw => "MONTHLY FLASK CO2",
            Self::Annual => "MINUS ANNUAL MEAN",
            Self::Growth => "CHANGE FROM 12 MONTHS AGO",
        }
    }
}
fn value(k: usize, i: usize, basis: Basis) -> Option<f32> {
    let p = ppm(k, i)?;
    match basis {
        Basis::Raw => Some(p),
        Basis::Annual => Some(p - mean(k, i / 12)?),
        Basis::Growth => Some(p - ppm(k, i.checked_sub(12)?)?),
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Pick {
    Date(usize),
    Site(usize),
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Hash)]
pub(crate) struct Ctrl {
    // The configured place is independent of the active trace.
    base: u8,
    i: usize,
    k: usize,
    basis: Basis,
    tour: Option<u64>,
}
impl Default for Ctrl {
    fn default() -> Self {
        Self {
            base: 0,
            i: ANCHOR,
            k: 0,
            basis: Basis::Raw,
            tour: None,
        }
    }
}
impl Ctrl {
    pub(super) fn locate(&mut self, index: usize) {
        let base = if index < PLACES.len() { index as u8 } else { 0 };
        if self.base == base {
            return;
        }
        self.base = base;
        self.k = usize::from(base).min(REFERENCES);
        // Open on an observed month. The date cursor can still select every gap.
        if self.i == ANCHOR {
            self.i = (ANCHOR..N)
                .find(|&i| ppm(self.place(), i).is_some())
                .unwrap_or(ANCHOR);
        }
    }
    pub(crate) fn place(self) -> usize {
        self.site(self.k)
    }
    fn site(self, slot: usize) -> usize {
        if slot < REFERENCES {
            slot
        } else {
            usize::from(self.base)
        }
    }
    fn count(self) -> usize {
        REFERENCES + usize::from(usize::from(self.base) >= REFERENCES)
    }
    fn spacing(self) -> f32 {
        0.42 / self.count() as f32
    }
    // The fifth trace may include measurements above the reference scale.
    fn ceiling(self) -> f32 {
        if self.count() == REFERENCES {
            440.
        } else {
            460.
        }
    }
    fn hy(self, z: f32) -> f32 {
        BB - (BB - BT) * (z - 320.) / (self.ceiling() - 320.)
    }
    fn current(mut self, t: u64) -> Self {
        if let Some(s) = self.tour {
            // Tour through the current decade without changing station or baseline.
            let start = (self.i / 120) * 120;
            self.i = start + (self.i - start + (t.saturating_sub(s) / 20 % 120) as usize) % 120;
        }
        self
    }
    pub(super) fn set(&mut self, p: Pick, t: u64) {
        *self = self.current(t);
        match p {
            Pick::Date(i) => self.i = i.min(N - 1),
            Pick::Site(k) => self.k = k.min(self.count() - 1),
        }
        self.tour = None;
    }
    pub(super) fn action(&mut self, op: WidgetOp, t: u64) {
        let c = self.current(t);
        match op {
            WidgetOp::Tab(d) => self.set(
                Pick::Date(
                    12 * (c.i / 12).saturating_add_signed(isize::from(d)).min(NY - 1) + c.i % 12,
                ),
                t,
            ),
            WidgetOp::Item(d) => self.set(Pick::Date(c.i.saturating_add_signed(isize::from(d))), t),
            WidgetOp::Zoom(d) => self.set(
                Pick::Date(
                    12 * (c.i / 12)
                        .saturating_add_signed(isize::from(d) * 10)
                        .min(NY - 1)
                        + c.i % 12,
                ),
                t,
            ),
            WidgetOp::Verb => self.set(Pick::Site((self.k + 1) % self.count()), t),
            WidgetOp::View => self.basis = self.basis.next(),
            WidgetOp::Tour => {
                *self = c;
                self.tour = self.tour.is_none().then_some(t);
            }
            _ => {}
        }
    }
}
fn camera(c: OrbitCamera) -> OrthoCam25 {
    display::camera(
        -0.25 + (0.6 * c.yaw_off).clamp(-1.25, 1.25),
        (0.41 + 0.32 * c.pitch_off).clamp(0.19, 0.80),
        0.252,
        0.337,
        1.,
        8.,
    )
}
fn project(cam: OrthoCam25, theta: f32, r: f32, z: f32) -> P {
    let (s, c) = theta.sin_cos();
    let ((x, y), _, _) = cam.project((r * s, z, -r * c));
    (cam.cx + (x - cam.cx) * 0.191, cam.cy + (y - cam.cy) * 0.215)
}
fn theta(m: usize) -> f32 {
    TAU * m as f32 / 12.
}
fn rect(f: &mut PixelFb, x: f32, y: f32, r: f32, b: f32, ink: Ink, a: f32) {
    quad(f, [(x, y), (r, y), (r, b), (x, b)], ink, a);
}
fn dot(f: &mut PixelFb, p: P, ink: Ink, active: bool) {
    let (x, y) = pix(f, p);
    if active {
        f.ring_aa(x, y, 6.5, ink, 0.87, 3.3, 0.95, true);
        f.pixel_blip(x, y, inks().text, ink, 2);
    } else {
        f.ring_aa(x, y, 2.5, ink, 0.76, 2., 0.87, false);
    }
}
const XL: f32 = 0.562;
const XR: f32 = 0.956;
const YT: f32 = 0.189;
const YB: f32 = 0.574;
const BL: f32 = 0.051;
const BR: f32 = 0.956;
const BT: f32 = 0.765;
const BB: f32 = 0.896;
fn hx(i: usize) -> f32 {
    BL + (BR - BL) * i as f32 / (N - 1) as f32
}
fn mx(m: usize) -> f32 {
    XL + (XR - XL) * m as f32 / 11.
}
fn sy(z: f32, bounds: (f32, f32)) -> f32 {
    YB - (YB - YT) * (z - bounds.0) / (bounds.1 - bounds.0)
}
fn limits(c: Ctrl, r: std::ops::Range<usize>, basis: Basis) -> (f32, f32) {
    let mut l = 1000_f32;
    let mut h = -1000_f32;
    for k in 0..c.count() {
        for i in r.clone() {
            if let Some(z) = value(c.site(k), i, basis) {
                l = l.min(z);
                h = h.max(z);
            }
        }
    }
    if l >= h {
        return (-4., 4.);
    }
    if basis != Basis::Raw {
        let a = (l.abs().max(h.abs()) / 4.).ceil() * 4.;
        (-a, a)
    } else {
        ((l / 5.).floor() * 5., (h / 5.).ceil() * 5.)
    }
}
fn stage_span(c: Ctrl) -> std::ops::Range<usize> {
    let y = (c.i / 12).saturating_sub(2).min(NY - 5);
    12 * y..12 * (y + 5)
}
fn stage_at(cam: OrthoCam25, k: usize, i: usize, z: f32, b: (f32, f32)) -> P {
    project(
        cam,
        theta(i % 12),
        0.67 + 0.070 * k as f32,
        1.44 * (z - b.0) / (b.1 - b.0) - 0.68,
    )
}
fn backdrop(f: &mut PixelFb, cam: OrthoCam25, c: Ctrl) {
    f.fill_bg(color_rgb(theme::pal().night_bg));
    let edge = color_rgb(theme::pal().edge);
    for (y, a) in [(0.080, 0.83), (0.665, 0.74), (0.960, 0.69)] {
        line(f, (0.024, y), (0.976, y), edge, a);
    }
    line(f, (0.491, 0.111), (0.491, 0.641), edge, 0.72);
    scaffold(f, cam);
    time_axes(f, c);
}
fn scaffold(f: &mut PixelFb, cam: OrthoCam25) {
    for i in 0..48 {
        let a = TAU * i as f32 / 48.;
        let b = TAU * (i + 1) as f32 / 48.;
        let floor = |t| project(cam, t, 1.065, -0.85);
        let rim = |t| project(cam, t, 1.065, -0.77);
        quad(f, [rim(a), rim(b), floor(b), floor(a)], inks().edge, 0.82);
        quad(
            f,
            [
                (cam.cx, project(cam, 0., 0., -0.77).1),
                rim(a),
                rim(b),
                rim(b),
            ],
            inks().grid,
            0.76,
        );
        line(f, rim(a), rim(b), inks().dim, 0.84);
        for (j, z) in [-0.77, -0.31, 0.17, 0.65].into_iter().enumerate() {
            line(
                f,
                project(cam, a, 0.96, z),
                project(cam, b, 0.96, z),
                inks().dim,
                if j == 0 { 0.52 } else { 0.29 },
            );
        }
    }
    for m in 0..12 {
        let t = theta(m);
        let card = m % 3 == 0;
        line(
            f,
            project(cam, t, 0., -0.763),
            project(cam, t, 1.05, -0.763),
            inks().dim,
            if card { 0.69 } else { 0.36 },
        );
        if card {
            line(
                f,
                project(cam, t, 0.96, -0.77),
                project(cam, t, 0.96, 0.68),
                inks().dim,
                0.42,
            );
        }
    }
}
fn time_axes(f: &mut PixelFb, c: Ctrl) {
    rect(f, XL, YT, XR, YB, inks().wall, 0.67);
    for m in 0..12 {
        line(f, (mx(m), YT), (mx(m), YB), inks().dim, 0.29);
    }
    for i in 0..=4 {
        let y = YT + (YB - YT) * i as f32 / 4.;
        line(f, (XL, y), (XR, y), inks().dim, 0.41);
    }
    rect(f, BL, BT, BR, BB, inks().wall, 0.60);
    for y in [320., (320. + c.ceiling()) * 0.5, c.ceiling()] {
        line(f, (BL, c.hy(y)), (BR, c.hy(y)), inks().dim, 0.32);
    }
    for y in (0..NY).step_by(10) {
        let x = hx(y * 12);
        line(f, (x, BT), (x, BB), inks().dim, 0.47);
    }
    for (slot, ink) in colors().into_iter().take(c.count()).enumerate() {
        let k = c.site(slot);
        for i in 1..N {
            if let (Some(a), Some(b)) = (ppm(k, i - 1), ppm(k, i)) {
                line(f, (hx(i - 1), c.hy(a)), (hx(i), c.hy(b)), ink, 0.65);
            }
        }
    }
}
fn coil(f: &mut PixelFb, cam: OrthoCam25, c: Ctrl, k: usize, b: (f32, f32)) {
    let ink = colors()[k];
    let span = stage_span(c);
    let site = c.site(k);
    for i in span.start + 1..span.end {
        let (Some(v), Some(w)) = (ppm(site, i - 1), ppm(site, i)) else {
            continue;
        };
        let p = stage_at(cam, k, i - 1, v, b);
        let q = stage_at(cam, k, i, w, b);
        let lit = k == c.k && (i - 1) / 12 == c.i / 12 && i / 12 == c.i / 12;
        if lit {
            let base = |i| project(cam, theta(i % 12), 0.67 + 0.07 * k as f32, -0.765);
            quad(f, [p, q, base(i), base(i - 1)], ink, 0.13);
        }
        let alpha = match (lit, k == c.k) {
            (true, _) => 1.,
            (_, true) => 0.54,
            _ => 0.27,
        };
        line(f, p, q, ink, alpha);
    }
}
fn season(f: &mut PixelFb, c: Ctrl, k: usize, b: (f32, f32)) {
    let ink = colors()[k];
    let focus = k == c.k;
    let mut prev = None;
    let base = if c.basis == Basis::Raw { YB } else { sy(0., b) };
    for m in 0..12 {
        let i = c.i / 12 * 12 + m;
        let Some(v) = value(c.site(k), i, c.basis) else {
            prev = None;
            continue;
        };
        let p = (mx(m), sy(v, b));
        if let Some(q) = prev {
            if focus {
                quad(f, [q, p, (p.0, base), (mx(m - 1), base)], ink, 0.24);
            }
            line(f, q, p, ink, if focus { 1. } else { 0.69 });
        }
        dot(f, p, ink, i == c.i && focus);
        prev = Some(p);
    }
}

fn traces(f: &mut PixelFb, cam: OrthoCam25, c: Ctrl) {
    let y = c.i / 12;
    let yr = y * 12..(y + 1) * 12;
    let span = stage_span(c);
    let b = limits(c, span, Basis::Raw);
    let sb = limits(c, yr, c.basis);
    if c.basis != Basis::Raw {
        line(f, (XL, sy(0., sb)), (XR, sy(0., sb)), inks().text, 0.54);
    }
    for k in (1..=c.count()).map(|a| (c.k + a) % c.count()) {
        coil(f, cam, c, k, b);
        season(f, c, k, sb);
    }
    for (x, top, bot) in [(mx(c.i % 12), YT, YB), (hx(c.i), BT, BB)] {
        line(f, (x, top), (x, bot), inks().text, 0.55);
    }
    if let Some(z) = ppm(c.place(), c.i) {
        dot(f, stage_at(cam, c.k, c.i, z, b), colors()[c.k], true);
        dot(f, (hx(c.i), c.hy(z)), colors()[c.k], true);
    }
}
fn native(f: &mut PixelFb, cam: OrthoCam25, c: Ctrl, moving: bool) {
    cache::get_or_render(
        f,
        BackdropKey {
            tag: TAG,
            w: f.w as u16,
            h: f.h as u16,
            pal_hash: display::palette_hash(),
            params: holo::sig_hash(&[
                u64::from(cam.sin_y.to_bits()),
                u64::from(cam.sin_p.to_bits()),
                u64::from(c.base),
            ]),
        },
        moving,
        |f| backdrop(f, cam, c),
    );
    traces(f, cam, c);
}
fn current(st: &SceneState) -> Ctrl {
    Ctrl::read(st).current(st.tick)
}
fn receipt(k: usize, c: Ctrl) -> String {
    value(c.site(k), c.i, c.basis).map_or_else(
        || "--".into(),
        |v| {
            if c.basis == Basis::Raw {
                format!("{v:.2}")
            } else {
                format!("{v:+.2}")
            }
        },
    )
}
fn color(k: usize) -> Color {
    let [r, g, b] = colors()[k];
    Color::Rgb(r, g, b)
}
fn labels(b: &mut Buffer, r: Rect, c: Ctrl) {
    let y = c.i / 12;
    let s = stage_span(c);
    let (u, v) = limits(c, s.clone(), Basis::Raw);
    let (l, h) = limits(c, y * 12..(y + 1) * 12, c.basis);
    text_at(
        b,
        r,
        (0.033, 0.018),
        &format!(
            "{}-{} / {u:.0}..{v:.0} PPM / ANGLE = MONTH",
            FIRST + s.start / 12,
            FIRST + s.end / 12 - 1
        ),
        TEAL,
    );
    text_at(
        b,
        r,
        (0.509, 0.018),
        &format!("{} / PPM", c.basis.caption()),
        TEAL,
    );
    for (z, pos) in [
        (h, YT - 0.027),
        ((l + h) * 0.5, (YT + YB) * 0.5 - 0.013),
        (l, YB - 0.013),
    ] {
        text_at(
            b,
            r,
            (0.508, pos),
            &if z.fract() == 0. {
                format!("{z:.0}")
            } else {
                format!("{z:.1}")
            },
            MUTED,
        );
    }
    for j in [0, 3, 6, 9, 11] {
        text_at(b, r, (mx(j) - 0.014, 0.604), MONTHS[j], MUTED);
    }
    for k in 0..c.count() {
        let name = CODE[c.site(k)];
        text_at(
            b,
            r,
            (0.046 + c.spacing() * k as f32, 0.605),
            &format!("{}{name}", if k == c.k { ">" } else { " " }),
            color(k),
        );
    }
    text_at(b, r, (0.032, 0.697), "1976-2025 ARCHIVE / PPM", TEAL);
    text_at(b, r, (0.009, BT), &format!("{:.0}", c.ceiling()), MUTED);
    text_at(b, r, (0.009, BB), "320", MUTED);
    for y in [0, 10, 20, 30, 40, 49] {
        text_at(b, r, (hx(y * 12), 0.934), &(FIRST + y).to_string(), MUTED);
    }
}
fn compact(b: &mut Buffer, r: Rect, c: Ctrl) {
    let name = PLACES[c.place()].name.to_ascii_uppercase();
    let selected = if c.count() > REFERENCES {
        format!(
            "{} {}  /  NOAA GML",
            CODE[c.site(REFERENCES)],
            receipt(REFERENCES, c)
        )
    } else {
        "NOAA GML / DRY AIR".into()
    };
    let rows = display::readout(
        b,
        r,
        &[
            &format!(
                "{} {} {} / {name}",
                CODE[c.place()],
                MONTHS[c.i % 12],
                FIRST + c.i / 12
            ),
            &format!("{} PPM", receipt(c.k, c)),
            c.basis.caption(),
            &format!("BRW {}  MLO {}", receipt(0, c), receipt(1, c)),
            &format!("SMO {}  SPO {}", receipt(2, c), receipt(3, c)),
            &selected,
        ],
    );
    let h = if rows.height >= 9 {
        rows.height / 2
    } else {
        rows.height
    };
    display::categories(
        b,
        Rect { height: h, ..rows },
        "JAN-DEC / PPM",
        &MONTHS,
        c.i % 12,
        |m| value(c.place(), c.i / 12 * 12 + m, c.basis),
    );
    display::plot(
        b,
        Rect {
            y: rows.y + h,
            height: rows.height - h,
            ..rows
        },
        "RAW PPM / 1976-2025",
        N,
        c.i,
        |i| ppm(c.place(), i),
    );
}
pub(super) fn render(b: &mut Buffer, r: Rect, st: &SceneState) {
    let c = current(st);
    let Some(plot) = Ctrl::canvas(r, st) else {
        return compact(b, r, c);
    };
    let a = plot.area;
    let cam = camera(st.camera);
    display::present(
        b,
        a,
        TAG,
        (c, cam.sin_y.to_bits(), cam.sin_p.to_bits()),
        |f| native(f, cam, c, st.camera.moving()),
    );
    if let Some(r) = plot.summary {
        return compact(b, r, c);
    }
    display::header(
        b,
        r,
        &format!(
            "NOAA GML   /   SURFACE CO2   /   {}   /   {}",
            c.basis.caption(),
            display::mode(c.tour)
        ),
        &format!(
            "{} {}   /   {}   /   {} PPM",
            MONTHS[c.i % 12],
            FIRST + c.i / 12,
            PLACES[c.place()].name.to_ascii_uppercase(),
            receipt(c.k, c)
        ),
        &format!(
            "{} PPM",
            (0..c.count())
                .map(|k| format!("{} {}", CODE[c.site(k)], receipt(k, c)))
                .collect::<Vec<_>>()
                .join("   /   ")
        ),
    );
    labels(b, a, c);
    display::footer(
        b,
        r,
        match c.basis {
            Basis::Raw => {
                "DRY AIR MOLE FRACTION   /   FLASK OBSERVATIONS ONLY   /   MISSING MONTHS LEFT BLANK"
            }
            Basis::Annual => {
                "ANNUAL MEAN REQUIRES 12 MONTHS   /   HELIX AND 50-YEAR HISTORY SHOW RAW VALUES"
            }
            Basis::Growth => {
                "EXACT MONTH PAIRS ONLY   /   HELIX AND 50-YEAR HISTORY SHOW RAW VALUES"
            }
        },
    );
}
fn pick_norm(p: P, c: Ctrl, cam: OrthoCam25) -> Option<Pick> {
    let (x, y) = p;
    if (XL - 0.012..=XR + 0.012).contains(&x) && (YT..=0.65).contains(&y) {
        let m = ((x - XL) / (XR - XL) * 11.).round().clamp(0., 11.) as usize;
        return Some(Pick::Date(c.i / 12 * 12 + m));
    }
    if (BL..=BR).contains(&x) && (BT..=0.955).contains(&y) {
        let i = ((x - BL) / (BR - BL) * (N - 1) as f32).round() as usize;
        return Some(Pick::Date(i));
    }
    if (0.044..0.466).contains(&x) && (0.591..0.658).contains(&y) {
        return Some(Pick::Site(
            (((x - 0.044) / c.spacing()) as usize).min(c.count() - 1),
        ));
    }
    if x > 0.49 || !(0.089..=0.591).contains(&y) {
        return None;
    }
    pick_coil(p, c, cam)
}
fn pick_coil((x, y): P, c: Ctrl, cam: OrthoCam25) -> Option<Pick> {
    let span = stage_span(c);
    let b = limits(c, span.clone(), Basis::Raw);
    let mut best = (0.018f32.powi(2), None);
    for i in span {
        if let Some(z) = ppm(c.place(), i) {
            let (a, d) = stage_at(cam, c.k, i, z, b);
            let dist = (a - x).powi(2) + 0.65 * (d - y).powi(2);
            if dist < best.0 {
                best = (dist, Some(Pick::Date(i)));
            }
        }
    }
    best.1
}
pub(super) fn pick(hit: display::Hit, st: &SceneState) -> Option<Pick> {
    pick_norm(hit.point, current(st), camera(st.camera))
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn verified_counts_and_gap_rules() {
        for (k, want) in [600, 594, 598, 577].into_iter().enumerate() {
            assert_eq!((0..N).filter(|&i| ppm(k, i).is_some()).count(), want);
        }
        let c = Ctrl::default();
        assert!((ppm(0, c.i).unwrap() - 412.90).abs() < 0.001);
        assert!((ppm(3, c.i).unwrap() - 421.16).abs() < 0.001);
        let i = (1980 - FIRST) * 12;
        assert_eq!(ppm(3, i), None);
        assert_eq!(
            value(3, i - 1, Basis::Annual),
            Some(ppm(3, i - 1).unwrap() - mean(3, 3).unwrap())
        );
        let i = (2001 - FIRST) * 12;
        assert!(ppm(3, i).is_some());
        assert_eq!(value(3, i, Basis::Annual), None);
    }
    #[test]
    fn growth_requires_both_months_and_an_empty_first_year_is_valid() {
        for k in 0..PLACES.len() {
            for i in 0..N {
                let paired = i.checked_sub(12).and_then(|old| ppm(k, old)).zip(ppm(k, i));
                assert_eq!(value(k, i, Basis::Growth), paired.map(|(a, b)| b - a));
            }
        }
        assert_eq!(limits(Ctrl::default(), 0..12, Basis::Growth), (-4., 4.));
    }

    #[test]
    fn click_tour_lock_and_relative() {
        let cam = camera(OrbitCamera::default());
        let mut c = Ctrl::default();
        let i = c.i;
        let pick = pick_norm((mx(6), 0.34), c, cam).unwrap();
        c.set(pick, 0);
        assert_eq!(c.i, i - 1);
        c.action(WidgetOp::Tour, 20);
        assert_eq!(c.current(61).i, i + 1);
        c.action(WidgetOp::Tour, 61);
        assert_eq!(c.current(309).i, i + 1);
        let p = pick_norm((hx(80), 0.83), c, cam).unwrap();
        assert_eq!(p, Pick::Date(80));
        c.action(WidgetOp::Verb, 70);
        c.action(WidgetOp::View, 80);
        assert_eq!(c.k, 1);
        assert_eq!(c.basis, Basis::Annual);
        c.action(WidgetOp::View, 82);
        assert_eq!(c.basis, Basis::Growth);
    }

    fn site_index(id: &str) -> usize {
        PLACES.iter().position(|site| site.id == id).unwrap()
    }

    #[test]
    fn every_selected_record_keeps_the_four_reference_traces_and_all_gaps() {
        let mut reports = 0;
        for (index, site) in PLACES.iter().enumerate() {
            let mut c = Ctrl::default();
            c.locate(index);
            assert_eq!(c.place(), index);
            assert_eq!(CODE[index].to_ascii_lowercase(), site.id);
            assert_eq!(c.count(), if index < REFERENCES { 4 } else { 5 });
            for k in 0..REFERENCES {
                assert_eq!(c.site(k), k);
            }
            assert!(ppm(index, c.i).is_some());
            let mut observed = 0;
            for i in 0..N {
                if let Some(z) = ppm(index, i) {
                    assert!((320.0..=c.ceiling()).contains(&z));
                    observed += 1;
                }
            }
            assert!(site.detail.ends_with(&format!("{observed} reports")));
            reports += observed;
        }
        assert_eq!(reports, 17441);
    }

    #[test]
    fn station_choice_and_keyboard_focus_are_independent() {
        let mut c = Ctrl::default();
        let site = site_index("alt");
        c.locate(site);
        assert_eq!(receipt(c.k, c), "413.89");
        c.action(WidgetOp::Verb, 0);
        c.locate(site);
        assert_eq!(c.place(), 0);
        assert_eq!(receipt(c.k, c), "412.90");
        let p = (0.046 + c.spacing() * 4.0, 0.607);
        c.set(pick_norm(p, c, camera(Default::default())).unwrap(), 0);
        assert_eq!(c.place(), site);
        c.locate(site_index("hun"));
        c.set(Pick::Date(N - 1), 0);
        assert_eq!(receipt(c.k, c), "453.22");
        c.locate(usize::MAX);
        assert_eq!(c.place(), 0);
        assert_eq!(c.count(), REFERENCES);
    }

    #[test]
    fn a_station_can_open_on_an_observation_but_still_show_missing_months() {
        let mut c = Ctrl::default();
        let site = site_index("amy");
        c.locate(site);
        assert_eq!(c.i, ANCHOR + 4);
        assert_eq!(receipt(c.k, c), "432.68");
        assert_eq!(value(site, c.i, Basis::Annual), None);
        c.set(Pick::Date(ANCHOR), 0);
        c.locate(site);
        assert_eq!(receipt(c.k, c), "--");
        assert_eq!(c.i, ANCHOR);
    }

    #[test]
    fn picked_fifth_station_is_visible_in_full_tiled_and_ascii_modes() {
        let snapshots = std::collections::BTreeMap::new();
        let mut track = crate::tracking::Tracking::default();
        track.place = site_index("cgo");
        let mut sc = SceneState::demo_for_test(&snapshots, &track);
        for (w, h, ascii, tiled) in [
            (92, 26, false, false),
            (42, 12, false, true),
            (74, 20, true, false),
        ] {
            sc.tiled = tiled;
            sc.ascii = ascii;
            holo::begin_frame(Default::default(), ascii, false, false);
            let r = Rect::new(0, 1, w, h);
            let mut buf = Buffer::empty(r);
            render(&mut buf, r, &sc);
            let text: String = buf.content.iter().map(|cell| cell.symbol()).collect();
            for label in ["CGO", "CAPE GRIM", "421.09"] {
                assert!(text.contains(label), "{r:?}: {label}");
            }
        }
        holo::begin_frame(Default::default(), false, false, false);
    }
}
