//! Historical, inbound-only BTS counts. No inferred routes or live wait estimates.
use crate::{
    holo::{
        self,
        cache::{self, BackdropKey},
        color_rgb,
        fb::PixelFb,
        stage25d::{Box3D, lerp_rgb},
    },
    input::OrbitCamera,
    keymap::WidgetOp,
    scenes::SceneState,
    theme::{self, MINT, MUTED, TEAL, bold, fg},
};
use ratatui::{buffer::Buffer, layout::Rect};
use std::sync::OnceLock;

use super::display::{self, MONTHS, Stage, inks, label as at, line, px as xy, quad, rect, rgb};
pub(super) const BANDS: (u16, u16) = (3, 1);
pub(super) const KEYS: crate::keymap::WidgetKeys =
    super::keys("Month", "Port", "Measure", "April", None);
pub(super) const SOURCES: &[&str] = &[
    "US BTS / CBP / INBOUND BORDER CROSSING ARCHIVE",
    URL,
    "Historical inbound crossings, not unique people or vehicles, freight value, or wait times.",
];

impl Ctrl {
    pub(super) fn is_3d(self) -> bool {
        true
    }
}

const URL: &str =
    "https://data.bts.gov/Research-and-Statistics/Border-Crossing-Entry-Data/keg4-3bc2";
const TAG: u16 = Ctrl::TAG;
const YEARS: [u16; 3] = [2019, 2020, 2025];
const PORTS: [(&str, &str, &str); 9] = [
    ("3004", "BLAINE", "Blaine"),
    ("3801", "DETROIT", "Detroit"),
    ("3802", "PORT HURON", "Port Huron"),
    ("0901", "BUFFALO NIAGARA FALLS", "Buffalo"),
    ("2504", "SAN YSIDRO", "San Ysidro"),
    ("2506", "OTAY MESA", "Otay Mesa"),
    ("2604", "NOGALES", "Nogales"),
    ("2402", "EL PASO", "El Paso"),
    ("2304", "LAREDO", "Laredo"),
];
const MODES: [&str; 3] = [
    "TRUCK CROSSINGS",
    "PERSONAL VEHICLE PASSENGERS",
    "PEDESTRIAN CROSSINGS",
];
const SOURCE: [&str; 3] = ["Trucks", "Personal Vehicle Passengers", "Pedestrians"];
const LEFT: f32 = 0.089;
const RIGHT: f32 = 0.638;
const LEVELS: [f32; 3] = [0.365, 0.598, 0.831];
const PEER_LEFT: f32 = 0.818;
const PEER_RIGHT: f32 = 0.962;
const PEER_TOP: f32 = 0.238;
const PEER_STEP: f32 = 0.068;
type Point = (f32, f32);
type Ink = [u8; 3];
fn period() -> [Ink; 3] {
    let k = inks();
    [k.cool, k.warm, k.violet]
}

type Archive = [[[[Option<u32>; 12]; 3]; 3]; 9];
fn archive() -> &'static Archive {
    static A: OnceLock<Archive> = OnceLock::new();
    A.get_or_init(|| {
        let mut a = [[[[None; 12]; 3]; 3]; 9];
        let raw = archive_text!("border_replay/monthly.csv");
        let mut records = 0;
        for (i, l) in raw.lines().skip(1).enumerate() {
            let mut c = l.split(',');
            let (p, v, y) = (i / 9, i / 3 % 3, i % 3);
            assert_eq!(c.next(), Some(PORTS[p].0));
            assert_eq!(c.next().unwrap().to_ascii_uppercase(), PORTS[p].1);
            let _state = c.next();
            assert_eq!(
                c.next(),
                Some(if p < 4 {
                    "US-Canada Border"
                } else {
                    "US-Mexico Border"
                })
            );
            assert_eq!(c.next(), Some(SOURCE[v]));
            assert_eq!(c.next().unwrap().parse::<u16>().unwrap(), YEARS[y]);
            a[p][v][y] = std::array::from_fn(|_| {
                let s = c.next().expect("twelve source months");
                (!s.is_empty()).then(|| s.parse().unwrap())
            });
            assert!(c.next().is_none());
            records += 1;
        }
        assert_eq!(records, 81);
        a
    })
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) enum Pick {
    Month(usize),
    Port(usize),
}
#[derive(Clone, Copy, Debug, Eq, PartialEq, Hash)]
pub(crate) struct Ctrl {
    port: usize,
    month: usize,
    mode: usize,
    tour: Option<u64>,
}
impl Default for Ctrl {
    fn default() -> Self {
        Self {
            port: 0,
            month: 3,
            mode: 1,
            tour: None,
        }
    }
}
impl Ctrl {
    fn resolved(mut self, tick: u64) -> Self {
        if let Some(t) = self.tour {
            self.month = (self.month + ((tick.saturating_sub(t) / 44) % 12) as usize) % 12;
        }
        self
    }
    pub(super) fn set(&mut self, p: Pick, tick: u64) {
        *self = self.resolved(tick);
        self.tour = None;
        match p {
            Pick::Month(m) => self.month = m,
            Pick::Port(p) => self.port = p,
        }
    }
    pub(super) fn action(&mut self, op: WidgetOp, tick: u64) {
        let c = self.resolved(tick);
        match op {
            WidgetOp::Tab(d) => self.set(
                Pick::Month(c.month.saturating_add_signed(d.into()).min(11)),
                tick,
            ),
            WidgetOp::Item(d) => self.set(
                Pick::Port(c.port.saturating_add_signed(d.into()).min(8)),
                tick,
            ),
            WidgetOp::View => {
                *self = c;
                self.tour = None;
                self.mode = (self.mode + 1) % 3;
            }
            WidgetOp::Verb => self.set(Pick::Month(3), tick),
            WidgetOp::Tour => {
                *self = c;
                self.tour = self.tour.is_none().then_some(tick);
            }
            _ => {}
        }
    }
    fn vals(self, p: usize) -> [Option<u32>; 3] {
        archive()[p][self.mode].map(|m| m[self.month])
    }
    fn annual(self) -> [Option<u32>; 3] {
        // Never present a partial year or a missing measure as a zero.
        archive()[self.port][self.mode].map(|series| series.into_iter().sum())
    }

    fn limit(self) -> f32 {
        let max = archive()[self.port][self.mode]
            .iter()
            .flatten()
            .flatten()
            .copied()
            .max()
            .unwrap_or(1) as f32;
        let power = 10_f32.powf(max.max(1.).log10().floor());
        ((max / power).ceil() * power).max(1.)
    }
}
fn ratio(n: Option<u32>, base: Option<u32>) -> Option<f32> {
    n.zip(base.filter(|&b| b != 0))
        .map(|(n, b)| n as f32 / b as f32)
}
fn ratio_cap(c: Ctrl) -> f32 {
    let mut max = 2_f32;
    for p in 0..PORTS.len() {
        let [a, b, d] = c.vals(p);
        for n in [b, d] {
            if let Some(x) = ratio(n, a) {
                max = max.max(x);
            }
        }
    }
    max.ceil()
}
fn frame(f: &mut PixelFb, (x, y): Point, (u, v): Point, ink: Ink) {
    rect(f, (x, y), (u, v), ink, 0.10);
    for (a, b) in [
        ((x, y), (u, y)),
        ((x, v), (u, v)),
        ((x, y), (x, v)),
        ((u, y), (u, v)),
    ] {
        line(f, a, b, ink, 0.26);
    }
    for (a, b) in [(x, y), (u, y), (x, v), (u, v)] {
        line(
            f,
            (a, b),
            (a + if a == x { 0.018 } else { -0.018 }, b),
            ink,
            0.68,
        );
        line(
            f,
            (a, b),
            (a, b + if b == y { 0.038 } else { -0.038 }),
            ink,
            0.68,
        );
    }
}
fn edge(m: usize) -> f32 {
    LEFT + (RIGHT - LEFT) * m as f32 / 12.
}
fn midpoint(m: usize) -> f32 {
    (edge(m) + edge(m + 1)) / 2.
}
// Each month owns one cell regardless of camera pose. Preserve a common
// vertical axis while turning the three calendars' columns in unison.
#[derive(Clone, Copy)]
struct Calendar(f32, f32);
impl Calendar {
    fn new(c: OrbitCamera) -> Self {
        let (y, p) = display::angles(0.37 + c.yaw_off * 0.6, 0.43 + c.pitch_off * 0.45);
        Self(y, p)
    }
    fn prism(self, f: &mut PixelFb, x: f32, y: f32, fraction: f32, ink: Ink, active: bool) {
        let bounds = Box3D::new(-0.5, 0.5, 0., 6., -0.34, 0.34);
        let s = Stage::fit(self.0, self.1, bounds, [x - 0.017, y - 0.186, x + 0.017, y]);
        s.prism(
            f,
            Box3D {
                y1: 6. * fraction,
                ..bounds
            },
            ink,
            active,
        );
        if active {
            let (x, y) = xy(f, s.at(0., 6. * fraction, 0.));
            f.pixel_blip(x, y, ink, inks().text, 1);
        }
    }
}
fn bar(f: &mut PixelFb, cal: Calendar, p: Point, value: Option<u32>, peak: f32, color: Ink) {
    let (x, y) = p;
    match value {
        Some(0) => {
            let (x, y) = xy(f, p);
            f.ring_aa(x, y, 2.7, color, 0.82, 2., 0.8, true);
        }
        Some(n) => cal.prism(f, x, y, n as f32 / peak, color, false),
        None => line(
            f,
            (x - 0.008, y - 0.021),
            (x + 0.008, y - 0.021),
            inks().text,
            0.55,
        ),
    }
}
fn backdrop(f: &mut PixelFb, c: Ctrl, cal: Calendar) {
    let p = theme::pal();
    let ink = lerp_rgb(color_rgb(p.edge), inks().cool, 0.22);
    f.fill_bg(color_rgb(p.night_bg));
    frame(f, (0.017, 0.078), (0.66, 0.943), ink);
    frame(f, (0.677, 0.078), (0.982, 0.943), ink);
    let peak = c.limit();
    for (year, ((base, series), color)) in LEVELS
        .into_iter()
        .zip(archive()[c.port][c.mode].iter())
        .zip(period())
        .enumerate()
    {
        let dx = 0.011;
        quad(
            f,
            [
                (LEFT, base),
                (RIGHT, base),
                (RIGHT + dx, base - 0.039),
                (LEFT + dx, base - 0.039),
            ],
            ink,
            0.34,
        );
        quad(
            f,
            [
                (LEFT, base),
                (RIGHT, base),
                (RIGHT, base + 0.014),
                (LEFT, base + 0.014),
            ],
            color,
            0.18,
        );
        line(f, (LEFT, base), (RIGHT, base), color, 0.47);
        line(f, (LEFT, base - 0.176), (RIGHT, base - 0.176), ink, 0.23);
        for (m, v) in series.iter().copied().enumerate() {
            let x = midpoint(m);
            line(f, (edge(m), base), (edge(m) + dx, base - 0.039), ink, 0.37);
            bar(f, cal, (x, base), v, peak, color);
        }
        if year > 0 {
            line(f, (0.035, base - 0.213), (0.64, base - 0.213), ink, 0.21);
        }
    }
}
fn overlay(f: &mut PixelFb, c: Ctrl, cal: Calendar) {
    let limit = c.limit();
    for (i, (base, n)) in LEVELS.into_iter().zip(c.vals(c.port)).enumerate() {
        rect(
            f,
            (edge(c.month) + 0.002, base - 0.18),
            (edge(c.month + 1) - 0.002, base + 0.014),
            inks().text,
            0.11,
        );
        if let Some(n) = n.filter(|&n| n > 0) {
            cal.prism(
                f,
                midpoint(c.month),
                base,
                n as f32 / limit,
                period()[i],
                true,
            );
        }
    }
    let cap = ratio_cap(c);
    let at = |n| PEER_LEFT + (PEER_RIGHT - PEER_LEFT) * n / cap;
    let divider = at(1.);
    line(
        f,
        (divider, PEER_TOP - 0.028),
        (divider, PEER_TOP + 8. * PEER_STEP + 0.029),
        inks().text,
        0.66,
    );
    let border_y = PEER_TOP + 3.47 * PEER_STEP;
    line(f, (0.689, border_y), (0.973, border_y), inks().cool, 0.30);
    for i in 0..PORTS.len() {
        let y = PEER_TOP + i as f32 * PEER_STEP;
        let [base, r, t] = c.vals(i);
        if i == c.port {
            rect(f, (0.69, y - 0.035), (0.974, y + 0.025), inks().cool, 0.13);
        }
        line(f, (PEER_LEFT, y), (PEER_RIGHT, y), inks().cool, 0.20);
        for (j, n) in [r, t].into_iter().enumerate() {
            let y = y + [-0.012, 0.013][j];
            if let Some(q) = ratio(n, base) {
                let x = at(q);
                line(f, (divider, y), (x, y), period()[j + 1], 0.76);
                let (x, y) = xy(f, (x, y));
                f.pixel_blip(x, y, period()[j + 1], inks().text, 1);
            } else {
                line(f, (PEER_LEFT, y), (PEER_LEFT + 0.012, y), inks().text, 0.29);
            }
        }
    }
}
fn native(f: &mut PixelFb, c: Ctrl, cal: Calendar, moving: bool) {
    cache::get_or_render(
        f,
        BackdropKey {
            tag: TAG,
            w: f.w as u16,
            h: f.h as u16,
            pal_hash: display::palette_hash(),
            params: holo::sig_hash(&[
                c.port as u64,
                c.mode as u64,
                cal.0.to_bits().into(),
                cal.1.to_bits().into(),
            ]),
        },
        moving,
        |f| backdrop(f, c, cal),
    );
    overlay(f, c, cal);
}

fn compact_count(n: Option<u32>) -> String {
    n.map_or("N/A".into(), |n| n.to_string())
}
fn percent(r: Option<f32>) -> String {
    r.map_or("N/A".into(), |r| format!("{:+.1}%", 100. * (r - 1.)))
}
fn short_axis(n: f32) -> String {
    if n >= 1e6 {
        format!("{:.1}M", n / 1e6)
    } else if n >= 1e3 {
        format!("{:.0}k", n / 1e3)
    } else {
        format!("{n:.0}")
    }
}
fn labels(b: &mut Buffer, r: Rect, c: Ctrl) {
    at(b, r, (0.031, 0.091), "MONTHLY INBOUND COUNTS", bold(TEAL));
    at(b, r, (0.685, 0.091), "PORTS / VS 2019", bold(TEAL));
    let cap = ratio_cap(c);
    for (i, base) in LEVELS.into_iter().enumerate() {
        at(
            b,
            r,
            (0.029, base - 0.102),
            &YEARS[i].to_string(),
            rgb(period()[i]),
        );
        at(
            b,
            r,
            (0.028, base - 0.173),
            &short_axis(c.limit()),
            fg(MUTED),
        );
        at(b, r, (0.029, base - 0.006), "0", fg(MUTED));
    }
    for (m, label) in MONTHS.into_iter().enumerate() {
        at(
            b,
            r,
            (midpoint(m) - 0.014, 0.882),
            label,
            if m == c.month { bold(MINT) } else { fg(MUTED) },
        );
    }
    for (i, (_, _, name)) in PORTS.into_iter().enumerate() {
        at(
            b,
            r,
            (0.687, PEER_TOP + i as f32 * PEER_STEP - 0.012),
            name,
            if i == c.port { bold(MINT) } else { fg(MUTED) },
        );
    }
    if cap <= 3. {
        at(b, r, (PEER_LEFT - 0.011, 0.838), "0", fg(MUTED));
    }
    let x = PEER_LEFT + (PEER_RIGHT - PEER_LEFT) / cap;
    at(b, r, (x - 0.013, 0.838), "100%", fg(MUTED));
    at(b, r, (0.939, 0.838), &format!("{cap:.0}x"), fg(MUTED));
    at(b, r, (0.687, 0.904), "2020", rgb(inks().warm));
    at(b, r, (0.746, 0.904), "2025", rgb(inks().violet));
    at(b, r, (0.810, 0.904), "DASH=N/A", fg(MUTED));
}
fn counts(vals: [Option<u32>; 3]) -> String {
    let [a, b, c] = vals.map(compact_count);
    format!("2019 {a}   /   2020 {b}   /   2025 {c}")
}

fn compact(b: &mut Buffer, r: Rect, c: Ctrl) {
    let [a, d, e] = c.vals(c.port);
    let chart = display::readout(
        b,
        r,
        &[
            &format!("{} / {}", PORTS[c.port].2, MONTHS[c.month]),
            MODES[c.mode],
            &format!("2019  {}", compact_count(a)),
            &format!("2020  {}  {}", compact_count(d), percent(ratio(d, a))),
            &format!("2025  {}  {}", compact_count(e), percent(ratio(e, a))),
            "INBOUND / VS 2019",
            &format!("YEAR  {}", counts(c.annual())),
        ],
    );
    let series = &archive()[c.port][c.mode];
    if chart.height < 12 {
        display::categories(b, chart, "2025 / JAN-DEC", &MONTHS, c.month, |m| {
            series[2][m].map(|v| v as f32)
        });
        return;
    }
    for (i, year) in YEARS.into_iter().enumerate() {
        let h = chart.height / 3;
        let a = Rect {
            y: chart.y + h * i as u16,
            height: h,
            ..chart
        };
        display::categories(b, a, &format!("{year} / JAN-DEC"), &MONTHS, c.month, |m| {
            series[i][m].map(|v| v as f32)
        });
    }
}

pub(super) fn render(b: &mut Buffer, r: Rect, st: &SceneState) {
    let c = Ctrl::read(st).resolved(st.tick);
    let Some(plot) = Ctrl::canvas(r, st) else {
        return compact(b, r, c);
    };
    let a = plot.area;
    let cal = Calendar::new(st.camera);
    display::present(b, a, TAG, (c, cal.0.to_bits(), cal.1.to_bits()), |f| {
        native(f, c, cal, st.camera.moving())
    });
    if let Some(r) = plot.summary {
        return compact(b, r, c);
    }
    let [base, d, e] = c.vals(c.port);
    let border = if c.port < 4 { "CANADA" } else { "MEXICO" };
    display::header(
        b,
        r,
        &format!(
            "BTS   /   INBOUND FROM {border}   /   {}   /   {}",
            MODES[c.mode],
            display::mode(c.tour)
        ),
        &format!(
            "{} {}   /   {}   /   VS 2019   2020 {}   2025 {}",
            PORTS[c.port].1,
            PORTS[c.port].0,
            MONTHS[c.month],
            percent(ratio(d, base)),
            percent(ratio(e, base))
        ),
        &format!("{}   /   {}", MONTHS[c.month], counts(c.vals(c.port))),
    );
    labels(b, a, c);
    display::footer(
        b,
        r,
        &format!(
            "FULL YEARS   /   {}   /   N/A = MISSING",
            counts(c.annual())
        ),
    );
}
fn pick_norm(x: f32, y: f32) -> Option<Pick> {
    if (LEFT..RIGHT).contains(&x) && (0.159..=0.93).contains(&y) {
        return Some(Pick::Month(
            (((x - LEFT) / (RIGHT - LEFT) * 12.) as usize).min(11),
        ));
    }
    if (0.683..=0.978).contains(&x)
        && (PEER_TOP - 0.032..PEER_TOP + 8. * PEER_STEP + 0.030).contains(&y)
    {
        let i = ((y - PEER_TOP) / PEER_STEP).round().max(0.) as usize;
        return Some(Pick::Port(i.min(8)));
    }
    None
}
pub(super) fn pick(hit: display::Hit, _: &SceneState) -> Option<Pick> {
    let (x, y) = hit.point;
    pick_norm(x, y)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn archive_exact_and_missing_is_not_zero() {
        let mut c = Ctrl::default();
        assert_eq!(c.vals(0), [Some(648450), Some(9785), Some(329745)]);
        assert_eq!(percent(ratio(c.vals(0)[1], c.vals(0)[0])), "-98.5%");
        c.mode = 0;
        assert_eq!(c.vals(0), [Some(31781), Some(23609), Some(26595)]);
        assert_eq!(percent(ratio(c.vals(0)[1], c.vals(0)[0])), "-25.7%");
        assert_eq!(c.vals(4), [None; 3]);
        c.port = 4;
        assert_eq!(c.annual(), [None; 3]);
        c.port = 8;
        assert_eq!(c.annual()[2], Some(2_945_388));
        c.port = 5;
        assert_eq!(c.annual()[2], Some(990_111));
        assert_eq!(ratio(Some(0), Some(7)), Some(0.));
        assert_eq!(ratio(Some(44), Some(0)), None);
        assert_eq!(ratio(None, Some(7)), None);
    }
    #[test]
    fn hit_layers_and_tour_tracks_same_month() {
        for m in 0..12 {
            assert_eq!(pick_norm(midpoint(m), 0.90), Some(Pick::Month(m)));
        }
        for p in 0..PORTS.len() {
            assert_eq!(
                pick_norm(0.90, PEER_TOP + p as f32 * PEER_STEP),
                Some(Pick::Port(p))
            );
        }
        let mut c = Ctrl::default();
        c.action(WidgetOp::Tour, 7);
        assert_eq!(c.resolved(95).month, 5);
        c.set(Pick::Port(8), 95);
        assert_eq!((c.resolved(600).month, c.port), (5, 8));
    }
}
