//! Archived Perseverance MEDA pressure and local air temperature in ten-minute LMST bins.
use crate::{
    holo::{
        cache::{self, BackdropKey},
        color_rgb,
        fb::PixelFb,
        stage25d,
    },
    input::OrbitCamera,
    keymap::WidgetOp,
    scenes::SceneState,
    theme::{self, AMBER, MINT, MUTED, TEAL, bold, fg},
};
use ratatui::{buffer::Buffer, layout::Rect};
use std::{f32::consts::TAU, sync::OnceLock};

use super::display::{self, Dial, Pane, fill, inks, label as at, line, px};
pub(super) const BANDS: (u16, u16) = (3, 1);
pub(super) const KEYS: crate::keymap::WidgetKeys =
    super::keys("Sol", "Time", "Overlay", "Noon/04h", Some("ATS probe"));
pub(super) const SOURCES: &[&str] = &[
    "NASA PDS / PERSEVERANCE MEDA ARCHIVE",
    URL,
    "Derived pressure and calibrated local air temperature. Ten-minute local mean solar time bins.",
];

impl Ctrl {
    pub(super) fn is_3d(self) -> bool {
        true
    }
}

const URL: &str = "https://doi.org/10.17189/1522849";
const SOLS: [u16; 4] = [300, 310, 350, 390];
const BINS: usize = 144;
const TAG: u16 = Ctrl::TAG;

#[derive(Clone, Copy, Debug)]
struct Sample {
    median: f32,
    n: u16,
}
type Archive = [[[Option<Sample>; BINS]; 6]; SOLS.len()];

fn archive() -> &'static Archive {
    static DATA: OnceLock<Box<Archive>> = OnceLock::new();
    DATA.get_or_init(|| {
        let mut archive = Box::new([[[None; BINS]; 6]; SOLS.len()]);
        for row in archive_text!("meda/meda-lmst.csv").lines().skip(1) {
            let mut f = row.split(',');
            let sol = f.next().unwrap().parse::<u16>().unwrap();
            let i = SOLS.iter().position(|&s| s == sol).unwrap();
            let bin = f.next().unwrap().parse::<usize>().unwrap();
            let channel = match f.next().unwrap() {
                "PRESSURE" => 0,
                s => s
                    .strip_prefix("ATS_LOCAL_TEMP")
                    .unwrap()
                    .parse::<usize>()
                    .unwrap(),
            };
            let n = f.next().unwrap().parse::<u16>().unwrap();
            let median = f.next().unwrap().parse::<f32>().unwrap();
            assert!(n >= 30 && median.is_finite());
            assert!(
                archive[i][channel][bin]
                    .replace(Sample { median, n })
                    .is_none()
            );
        }
        archive
    })
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Hash)]
enum Overlay {
    Solo,
    Pair,
    All,
}
impl Overlay {
    fn next(self) -> Self {
        match self {
            Self::Solo => Self::Pair,
            Self::Pair => Self::All,
            Self::All => Self::Solo,
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Hash)]
pub(crate) struct Ctrl {
    sol: usize,
    sensor: usize,
    bin: usize,
    compare: Overlay,
    start: Option<u64>,
}
impl Default for Ctrl {
    fn default() -> Self {
        Self {
            sol: 2,
            sensor: 3,
            bin: 72,
            compare: Overlay::Pair,
            start: None,
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) enum Pick {
    Time(usize),
    Sol(usize),
    Probe(usize, usize),
}
impl Ctrl {
    fn selected(self, tick: u64) -> usize {
        let elapsed = self.start.map_or(0, |t| tick.saturating_sub(t) / 16);
        (self.bin + (elapsed % BINS as u64) as usize) % BINS
    }
    pub(super) fn set(&mut self, pick: Pick, tick: u64) {
        self.bin = self.selected(tick);
        self.start = None;
        match pick {
            Pick::Time(i) => self.bin = i,
            Pick::Probe(bin, sensor) => {
                self.bin = bin;
                self.sensor = sensor;
            }
            Pick::Sol(i) => self.sol = i,
        }
    }
    pub(super) fn action(&mut self, op: WidgetOp, tick: u64) {
        match op {
            WidgetOp::Tab(d) => self.set(
                Pick::Sol((self.sol as i32 + i32::from(d)).rem_euclid(SOLS.len() as i32) as usize),
                tick,
            ),
            WidgetOp::Item(d) => self.set(
                Pick::Time(
                    self.selected(tick)
                        .saturating_add_signed(d.into())
                        .min(BINS - 1),
                ),
                tick,
            ),
            WidgetOp::Zoom(d) => {
                self.sensor = 1 + (self.sensor as i32 - 1 + i32::from(d)).rem_euclid(5) as usize
            }
            WidgetOp::Verb => self.set(
                Pick::Time(if self.selected(tick) == 72 { 24 } else { 72 }),
                tick,
            ),
            WidgetOp::View => self.compare = self.compare.next(),
            WidgetOp::Tour => {
                self.bin = self.selected(tick);
                self.start = self.start.is_none().then_some(tick);
            }
            _ => {}
        }
    }
    fn reference(self) -> usize {
        usize::from(self.sol == 0) * 2
    }
    fn overlays(self, i: usize) -> bool {
        match self.compare {
            Overlay::Pair => i == self.reference(),
            Overlay::All => i != self.sol,
            Overlay::Solo => false,
        }
    }
}

type Point = (f32, f32);
const PRESSURE: Pane = Pane(0.075, 0.15, 0.666, 0.433);
const AIR: Pane = Pane(0.075, 0.56, 0.666, 0.834);
const STRIP: Pane = Pane(0.075, 0.903, 0.666, 0.958);
const SELECTOR: Pane = Pane(0.704, 0.898, 0.953, 0.964);

fn fractions(i: usize) -> f32 {
    (i as f32 + 0.5) / BINS as f32
}
fn sample_y(channel: usize, s: Sample) -> f32 {
    let (lo, hi) = if channel == 0 {
        (600., 720.)
    } else {
        (180., 300.)
    };
    ((hi - s.median) / (hi - lo)).clamp(0., 1.)
}
fn draw_grid(f: &mut PixelFb, p: Pane, color: [u8; 3]) {
    fill(f, p, inks().night, 0.88);
    for x in 0..=24 {
        let u = x as f32 / 24.;
        line(
            f,
            p.pt(u, 0.),
            p.pt(u, 1.),
            color,
            if x % 6 == 0 { 0.44 } else { 0.10 },
        );
    }
    for v in [0., 0.25, 0.5, 0.75, 1.] {
        line(
            f,
            p.pt(0., v),
            p.pt(1., v),
            color,
            if v == 0.5 { 0.46 } else { 0.19 },
        );
    }
}
fn draw_series(
    f: &mut PixelFb,
    p: Pane,
    channel: usize,
    sol: usize,
    color: [u8; 3],
    reference: bool,
) {
    let mut prior = None;
    for (i, sample) in archive()[sol][channel].iter().enumerate() {
        if let Some(s) = sample {
            let curr = p.pt(fractions(i), sample_y(channel, *s));
            if let Some(prev) = prior.filter(|_| !reference || i % 4 < 2) {
                line(f, prev, curr, color, if reference { 0.56 } else { 0.96 });
            }
            if !reference {
                line(f, curr, p.pt(fractions(i), 1.), color, 0.11);
                let (x, y) = px(f, curr);
                f.ring_aa(x, y, 1.25, color, 0.8, 1.9, 0.72, false);
            }
            prior = Some(curr);
        } else {
            prior = None;
        }
    }
}
fn dial(cam: OrbitCamera) -> Dial {
    Dial::new(cam, [0.694, 0.113, 0.962, 0.573])
}
fn probe_radius(i: usize) -> f32 {
    0.28 + 0.139 * (i - 1) as f32
}
fn probes(f: &mut PixelFb, c: Ctrl, d: Dial) {
    let k = inks();
    for sensor in 1..=5 {
        let r = probe_radius(sensor);
        d.ring(f, r, k.edge, 0.33);
        for (bin, s) in archive()[c.sol][sensor].iter().enumerate() {
            let Some(s) = s else { continue };
            let a = TAU * bin as f32 / BINS as f32;
            let b = TAU * (bin + 1) as f32 / BINS as f32;
            let ink = stage25d::lerp_rgb(k.blue, k.warm, 1. - sample_y(sensor, *s));
            let w = if sensor == c.sensor { 0.064 } else { 0.048 };
            display::quad(
                f,
                [
                    d.point(a, r - w, 0.),
                    d.point(a, r + w, 0.),
                    d.point(b, r + w, 0.),
                    d.point(b, r - w, 0.),
                ],
                ink,
                if sensor == c.sensor { 0.97 } else { 0.64 },
            );
        }
    }
    d.ring(f, 1.025, k.cool, 0.34);
    for (bin, s) in archive()[c.sol][0].iter().enumerate() {
        let Some(s) = s else { continue };
        let angle = fractions(bin) * TAU;
        let tip = d.point(angle, 1.025, 0.32 * (1. - sample_y(0, *s)));
        line(f, d.point(angle, 1.025, 0.), tip, k.cool, 0.79);
    }
    for h in 0..24 {
        let a = h as f32 / 24. * TAU;
        let r = if h % 6 == 0 { 1.25 } else { 1.17 };
        line(f, d.point(a, 1.1, 0.), d.point(a, r, 0.), k.dim, 0.75);
    }
}
fn sol_ink(i: usize) -> [u8; 3] {
    let k = inks();
    [k.violet, k.blue, k.frost, k.soil][i]
}
fn history(f: &mut PixelFb, c: Ctrl) {
    for (p, channel, color) in [(PRESSURE, 0, inks().cool), (AIR, c.sensor, inks().warm)] {
        draw_grid(f, p, color);
        for i in 0..SOLS.len() {
            if c.overlays(i) {
                draw_series(f, p, channel, i, sol_ink(i), true);
            }
        }
        draw_series(f, p, channel, c.sol, color, false);
    }
}
fn draw(f: &mut PixelFb, c: Ctrl, bin: usize, d: Dial, moving: bool) {
    let pal = theme::pal();
    let key = BackdropKey {
        tag: TAG,
        w: f.w as u16,
        h: f.h as u16,
        pal_hash: display::palette_hash(),
        params: crate::holo::sig_hash(&[d.key(), c.sol as u64, c.sensor as u64, c.compare as u64]),
    };
    cache::get_or_render(f, key, moving, |f| {
        f.fill_bg(color_rgb(pal.night_bg));
        fill(f, Pane(0.694, 0.069, 0.962, 0.968), inks().panel, 0.75);
        history(f, c);
        coverage(f, c);
        probes(f, c, d);
        stage25d::draw_chamber_frame(f, color_rgb(pal.edge), color_rgb(pal.primary));
    });
    cursor(f, c, bin, d);
}
fn coverage(f: &mut PixelFb, c: Ctrl) {
    fill(f, STRIP, inks().panel, 0.82);
    for (i, (pr, air)) in archive()[c.sol][0]
        .iter()
        .zip(&archive()[c.sol][c.sensor])
        .enumerate()
    {
        let (x, y) = STRIP.pt(i as f32 / BINS as f32, 0.);
        let (r, b) = STRIP.pt((i + 1) as f32 / BINS as f32, 1.);
        if pr.is_some() {
            fill(f, Pane(x, y, r, (y + b) / 2.), inks().cool, 0.55);
        }
        if air.is_some() {
            fill(f, Pane(x, (y + b) / 2., r, b), inks().warm, 0.55);
        }
    }
    for i in 0..SOLS.len() {
        let (x, y) = SELECTOR.pt(i as f32 / 4., 0.);
        let (r, b) = SELECTOR.pt((i + 1) as f32 / 4., 1.);
        fill(
            f,
            Pane(x, y, r - 0.002, b),
            sol_ink(i),
            if i == c.sol { 0.38 } else { 0.16 },
        );
    }
}
fn cursor(f: &mut PixelFb, c: Ctrl, bin: usize, d: Dial) {
    let u = fractions(bin);
    line(f, PRESSURE.pt(u, 0.), STRIP.pt(u, 1.), inks().cool, 0.82);
    for (p, channel, color) in [(PRESSURE, 0, inks().cool), (AIR, c.sensor, inks().warm)] {
        if let Some(s) = archive()[c.sol][channel][bin] {
            let (x, y) = px(f, p.pt(u, sample_y(channel, s)));
            f.ring_aa(x, y, 5., color, 1.25, 3.4, 1., false);
        }
    }
    let a = TAU * u;
    let tip = d.point(a, probe_radius(c.sensor), 0.);
    line(
        f,
        d.point(a, 0., 0.),
        d.point(a, 1.11, 0.),
        inks().text,
        0.9,
    );
    let (x, y) = px(f, tip);
    f.ring_aa(x, y, 4.4, inks().warm, 1.2, 2.8, 1., true);
}
fn reading(c: Ctrl, bin: usize, channel: usize) -> String {
    let label = if channel == 0 { "PRESSURE" } else { "AIR" };
    let unit = if channel == 0 { "Pa" } else { "K" };
    archive()[c.sol][channel][bin].map_or_else(
        || format!("{label}  --  NO BIN"),
        |s| format!("{label}  {:.2} {unit}  n={}", s.median, s.n),
    )
}
fn labels(buf: &mut Buffer, a: Rect, c: Ctrl, bin: usize) {
    let t = format!("{:02}:{:02} LMST", bin / 6, bin % 6 * 10);
    at(
        buf,
        a,
        (0.075, 0.072),
        "01  /  ATMOSPHERIC PRESSURE  [Pa]",
        bold(TEAL),
    );
    at(
        buf,
        a,
        (0.075, 0.48),
        &format!("02  /  LOCAL AIR TEMPERATURE [K]  /  ATS-{}", c.sensor),
        bold(AMBER),
    );
    for (p, values) in [(PRESSURE, [720, 660, 600]), (AIR, [300, 240, 180])] {
        for (i, value) in values.into_iter().enumerate() {
            at(
                buf,
                a,
                (0.032, p.pt(0., i as f32 * 0.5).1),
                &value.to_string(),
                fg(MUTED),
            );
        }
    }
    for (x, h) in [
        (0.075, "00"),
        (0.218, "06"),
        (0.366, "12"),
        (0.516, "18"),
        (0.65, "24"),
    ] {
        at(buf, a, (x, 0.849), h, fg(MUTED));
    }
    at(buf, a, (0.716, 0.066), "ATS 1-5 / PRESSURE RIM", bold(TEAL));
    at(
        buf,
        a,
        (0.716, 0.585),
        &format!("{t} / BIN START"),
        bold(MINT),
    );
    at(buf, a, (0.716, 0.662), &reading(c, bin, 0), bold(TEAL));
    at(
        buf,
        a,
        (0.716, 0.728),
        &reading(c, bin, c.sensor),
        bold(AMBER),
    );
    at(buf, a, (0.716, 0.813), &legend(c), fg(MUTED));
    for (i, sol) in SOLS.iter().enumerate() {
        at(
            buf,
            a,
            SELECTOR.pt((i as f32 + 0.12) / 4., 0.25),
            &sol.to_string(),
            if i == c.sol {
                bold(MINT)
            } else {
                display::rgb(sol_ink(i))
            },
        );
    }
}
fn legend(c: Ctrl) -> String {
    match c.compare {
        Overlay::Solo => "SELECTED SOL ONLY".into(),
        Overlay::Pair => format!("DASH / SOL {}", SOLS[c.reference()]),
        Overlay::All => "DASH / OTHER 3 SOLS".into(),
    }
}
fn probe_values(c: Ctrl, bin: usize) -> String {
    let values: [String; 5] = std::array::from_fn(|i| {
        archive()[c.sol][1 + i][bin]
            .map_or_else(|| "--".to_string(), |s| format!("{:.2}", s.median))
    });
    format!("ATS 1-5   /   {} K", values.join("   "))
}
pub(super) fn render(buf: &mut Buffer, r: Rect, st: &SceneState) {
    let c = Ctrl::read(st);
    let bin = c.selected(st.tick);
    let Some(plot) = Ctrl::canvas(r, st) else {
        return compact(buf, r, c, bin);
    };
    let a = plot.area;
    let d = dial(st.camera).fitted(a);
    display::present(buf, a, TAG, (c, bin, d.key()), |f| {
        draw(f, c, bin, d, st.camera.moving())
    });
    if let Some(r) = plot.summary {
        display::tag(
            buf,
            a,
            [0.703, 0.629, 0.96],
            &format!("ATS {}", c.sensor),
            AMBER,
        );
        if a.height >= 9 {
            display::tag(
                buf,
                a,
                [0.7, 0.785, 0.964],
                &format!("SOL {}", SOLS[c.sol]),
                TEAL,
            );
        }
        return compact(buf, r, c, bin);
    }
    display::header(
        buf,
        r,
        "NASA PDS   /   JEZERO   /   PERSEVERANCE MEDA   /   10-MINUTE MEDIANS",
        &format!(
            "SOL {}   /   {:02}:{:02} LMST   /   ATS-{}   /   {}",
            SOLS[c.sol],
            bin / 6,
            bin % 6 * 10,
            c.sensor,
            display::mode(c.start)
        ),
        &probe_values(c, bin),
    );
    labels(buf, a, c, bin);
    display::footer(
        buf,
        r,
        "INNER TO OUTER = ATS 1-5   /   GAPS = NO VALID BIN   /   NO WIND IN THIS ARCHIVE",
    );
}
// Compare the same ten-minute bin and probe as the selected sol. Never
// substitute a nearby reading when another sol has no sample at this time.
fn comparison(c: Ctrl, bin: usize, i: usize) -> String {
    if !c.overlays(i) {
        return String::new();
    }
    let value = |channel: usize| {
        archive()[i][channel][bin].map_or_else(|| "--".into(), |s| format!("{:.2}", s.median))
    };
    format!(
        "SOL {}   /   {} Pa   /   ATS-{} {} K",
        SOLS[i],
        value(0),
        c.sensor,
        value(c.sensor)
    )
}

fn compact(buf: &mut Buffer, r: Rect, c: Ctrl, bin: usize) {
    let mode = match c.compare {
        Overlay::Solo => "SOLO",
        Overlay::Pair => "PAIR",
        Overlay::All => "ALL",
    };
    let other: [_; SOLS.len()] = std::array::from_fn(|i| comparison(c, bin, i));
    let rows = display::readout(
        buf,
        r,
        &[
            &format!(
                "SOL {} {:02}:{:02} LMST {mode}",
                SOLS[c.sol],
                bin / 6,
                bin % 6 * 10
            ),
            &reading(c, bin, 0),
            &format!("ATS-{} {}", c.sensor, reading(c, bin, c.sensor)),
            &other[0],
            &other[1],
            &other[2],
            &other[3],
            &probe_values(c, bin),
            "10-MINUTE MEDIANS",
            "NO WIND IN ARCHIVE",
        ],
    );
    let title = format!("ATS-{} K / 00-24 LMST", c.sensor);
    let h = if rows.height >= 9 {
        rows.height / 2
    } else {
        rows.height
    };
    display::plot(buf, Rect { height: h, ..rows }, &title, BINS, bin, |i| {
        archive()[c.sol][c.sensor][i].map(|s| s.median)
    });
    display::plot(
        buf,
        Rect {
            y: rows.y + h,
            height: rows.height - h,
            ..rows
        },
        "PRESSURE Pa / 00-24",
        BINS,
        bin,
        |i| archive()[c.sol][0][i].map(|s| s.median),
    );
}
fn pick_normalized(d: Dial, p: Point) -> Option<Pick> {
    if let Some((u, _)) = SELECTOR.hit(p) {
        return Some(Pick::Sol((u * SOLS.len() as f32) as usize));
    }
    if let Some((angle, r)) = d.polar(p) {
        let bin = ((angle / TAU * BINS as f32) as usize).min(BINS - 1);
        if r > 0.93 {
            return Some(Pick::Time(bin));
        }
        let sensor = 1 + ((r - 0.28) / 0.139).round().clamp(0., 4.) as usize;
        return Some(Pick::Probe(bin, sensor));
    }
    [PRESSURE, AIR, STRIP]
        .iter()
        .find_map(|s| s.hit(p).map(|(u, _)| u))
        .map(|u| Pick::Time((u * BINS as f32) as usize))
}
pub(super) fn pick(hit: display::Hit, st: &SceneState) -> Option<Pick> {
    pick_normalized(dial(st.camera).fitted(hit.area), hit.point)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn archive_retains_identified_readings_and_coverage_gaps() {
        let d = archive();
        assert_eq!(d[2][0][72].unwrap().median, 639.58);
        assert_eq!(d[3][3][72].unwrap().median, 254.68);
        assert!(
            d.iter()
                .flatten()
                .all(|bins| bins.iter().any(Option::is_none))
        );
        assert_eq!(d.iter().flatten().flatten().flatten().count(), 1810);
    }

    #[test]
    fn compact_comparison_tracks_overlay_probe_and_gaps() {
        let mut c = Ctrl::default();
        assert!(comparison(c, c.bin, 0).starts_with("SOL 300"));
        assert!(comparison(c, c.bin, 3).is_empty());
        c.action(WidgetOp::View, 0);
        assert!(comparison(c, c.bin, 3).contains("ATS-3 254.68 K"));
        assert!(comparison(c, c.bin, c.sol).is_empty());
        let missing = archive()[3][3].iter().position(Option::is_none).unwrap();
        assert!(comparison(c, missing, 3).ends_with("ATS-3 -- K"));
        c.action(WidgetOp::View, 0);
        assert!((0..SOLS.len()).all(|i| comparison(c, c.bin, i).is_empty()));
    }

    #[test]
    fn keyboard_and_plots_resolve_the_same_time() {
        let mut c = Ctrl::default();
        c.action(WidgetOp::Verb, 0);
        assert_eq!(c.selected(0), 24);
        c.action(WidgetOp::Tour, 10);
        assert_eq!(c.selected(26), 25);
        let p = pick_normalized(dial(Default::default()), AIR.pt(fractions(72), 0.7)).unwrap();
        c.set(p, 30);
        assert_eq!(c.selected(4000), 72);
        assert_eq!(
            pick_normalized(dial(Default::default()), SELECTOR.pt(0.9, 0.5)),
            Some(Pick::Sol(3))
        );
        assert_eq!(pick_normalized(dial(Default::default()), (0.8, 0.63)), None);
        for yaw_off in [-1., 0., 1.] {
            let d = dial(OrbitCamera {
                yaw_off,
                ..Default::default()
            });
            for i in 1..=5 {
                for bin in 0..BINS {
                    let p = d.point(fractions(bin) * TAU, probe_radius(i), 0.);
                    assert_eq!(pick_normalized(d, p), Some(Pick::Probe(bin, i)));
                }
            }
        }
    }
}
