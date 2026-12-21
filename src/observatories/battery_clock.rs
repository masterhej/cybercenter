//! EIA-930 reported hourly net battery output, not state of charge.
use super::display::{self, Dial, inks, label as at, line, px as xy, quad, rect, rgb};
use crate::{
    holo::{
        cache::{self, BackdropKey},
        color_rgb,
        fb::PixelFb,
        stage25d::lerp_rgb as lerp,
    },
    input::OrbitCamera,
    keymap::WidgetOp,
    scenes::SceneState,
    theme::{self, MINT, MUTED, TEAL, bold, fg},
};
use ratatui::{buffer::Buffer, layout::Rect};
use std::{f32::consts::TAU, sync::OnceLock};
pub(super) const BANDS: (u16, u16) = (3, 1);
pub(super) const KEYS: crate::keymap::WidgetKeys =
    super::keys("Week", "Hour", "Measure", "Peak", Some("Day"));
pub(super) const SOURCES: &[&str] = &[
    "EIA-930 / ERCOT / REPORTED HOURLY NET GENERATION",
    URL,
    "Battery net draw/output is not stored energy or a dispatch forecast.",
];

impl Ctrl {
    pub(super) fn is_3d(self) -> bool {
        true
    }
}

const URL: &str = "https://www.eia.gov/electricity/930-content/about.html";
const TAG: u16 = Ctrl::TAG;
const H: usize = 24;
const D: usize = 7;
const HOURS: usize = H * D;
type P = (f32, f32);
type Ink = [u8; 3];
const STEP: f32 = TAU / H as f32;
const X: f32 = 0.468;
const Y: f32 = 0.237;
const CW: f32 = 0.0205;
const CH: f32 = 0.071;

#[derive(Clone, Copy, Debug)]
struct Sample {
    date: &'static str,
    utc: &'static str,
    he: usize,
    battery: Option<i32>,
    solar: Option<i32>,
    demand: Option<i32>,
}
fn samples() -> &'static [Sample] {
    static SAMPLES: OnceLock<Vec<Sample>> = OnceLock::new();
    SAMPLES.get_or_init(|| {
        archive_labels!("battery_clock/reported.csv")
            .lines()
            .skip(1)
            .map(|r| {
                let mut c = r.split(',');
                let date = c.next().unwrap();
                let he = c.next().unwrap().parse().unwrap();
                let utc = c.next().unwrap();
                let mut read = || {
                    let v = c.next().unwrap();
                    (!v.is_empty()).then(|| v.parse().expect("checked EIA decimal MW"))
                };
                Sample {
                    date,
                    he,
                    utc,
                    battery: read(),
                    solar: read(),
                    demand: read(),
                }
            })
            .collect()
    })
}
#[derive(Clone, Copy, Debug, Eq, PartialEq, Hash)]
enum Measure {
    Battery,
    Solar,
    Demand,
}
impl Measure {
    fn next(self) -> Self {
        match self {
            Self::Battery => Self::Solar,
            Self::Solar => Self::Demand,
            Self::Demand => Self::Battery,
        }
    }
    fn name(self) -> &'static str {
        match self {
            Self::Battery => "BATTERY NET",
            Self::Solar => "SOLAR",
            Self::Demand => "DEMAND",
        }
    }
    fn read(self, s: Sample) -> Option<i32> {
        match self {
            Self::Battery => s.battery,
            Self::Solar => s.solar,
            Self::Demand => s.demand,
        }
    }
    fn ink(self, n: i32) -> (Ink, f32) {
        let (ink, max) = match self {
            Self::Battery if n < 0 => (inks().violet, 5000.),
            Self::Battery => (inks().cool, 5000.),
            Self::Solar => (inks().warm, 28000.),
            Self::Demand => (inks().frost, 80000.),
        };
        (ink, (n.unsigned_abs() as f32 / max).min(1.))
    }
    fn limits(self, n: i32) -> (f32, f32) {
        let (_, v) = self.ink(n);
        if self != Self::Battery {
            (0.22, 0.22 + 0.78 * v)
        } else if n < 0 {
            (0.62 - 0.38 * v, 0.62)
        } else {
            (0.62, 0.62 + 0.38 * v)
        }
    }
    fn rim(self) -> Self {
        if self == Self::Demand {
            Self::Solar
        } else {
            Self::Demand
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) enum Pick {
    Week(usize),
    Cell(usize),
    Hour(usize),
}
#[derive(Clone, Copy, Debug, Eq, PartialEq, Hash)]
pub(crate) struct Ctrl {
    week: usize,
    cell: usize,
    measure: Measure,
    tour: Option<u64>,
}
impl Default for Ctrl {
    fn default() -> Self {
        Self {
            week: 1,
            cell: 14,
            measure: Measure::Battery,
            tour: None,
        }
    }
}
impl Ctrl {
    fn week(self) -> &'static [Sample] {
        &samples()[self.week * HOURS..(self.week + 1) * HOURS]
    }
    fn day(self) -> &'static [Sample] {
        let d = self.cell / H * H;
        &self.week()[d..d + H]
    }
    fn value(self, s: Sample) -> Option<i32> {
        self.measure.read(s)
    }
    fn resolved(mut self, tick: u64) -> Self {
        if let Some(origin) = self.tour {
            self.cell =
                (self.cell + ((tick.saturating_sub(origin) / 10) % HOURS as u64) as usize) % HOURS;
        }
        self
    }
    pub(super) fn set(&mut self, pick: Pick, tick: u64) {
        *self = self.resolved(tick);
        self.tour = None;
        match pick {
            Pick::Week(i) => self.week = i,
            Pick::Cell(i) => self.cell = i,
            Pick::Hour(h) => self.cell = self.cell / H * H + h,
        }
    }
    pub(super) fn action(&mut self, op: WidgetOp, tick: u64) {
        let c = self.resolved(tick);
        match op {
            WidgetOp::Tab(_) => self.set(Pick::Week(1 - c.week), tick),
            WidgetOp::Item(d) => self.set(
                Pick::Cell(c.cell.saturating_add_signed(d.into()).min(HOURS - 1)),
                tick,
            ),
            WidgetOp::View => self.measure = self.measure.next(),
            WidgetOp::Zoom(d) => {
                let day = (c.cell / H).saturating_add_signed(d.into()).min(D - 1);
                self.set(Pick::Cell(day * H + c.cell % H), tick);
            }
            WidgetOp::Verb => {
                if let Some((h, _)) = c
                    .day()
                    .iter()
                    .enumerate()
                    .filter_map(|(h, &s)| c.value(s).map(|n| (h, n.abs())))
                    .max_by_key(|&(_, n)| n)
                {
                    self.set(Pick::Hour(h), tick);
                }
            }
            WidgetOp::Tour => {
                *self = c;
                self.tour = self.tour.is_none().then_some(tick);
            }
            _ => {}
        }
    }
}
fn current(st: &SceneState) -> Ctrl {
    Ctrl::read(st).resolved(st.tick)
}
fn dial(cam: OrbitCamera) -> Dial {
    Dial::new(cam, [0.028, 0.174, 0.406, 0.920])
}
fn band(f: &mut PixelFb, d: Dial, h: usize, range: (f32, f32), ink: Ink, alpha: f32) {
    let a = (h + 1) as f32 * STEP;
    let (lo, hi) = range;
    for j in 0..4 {
        let l = a + STEP * (-0.43 + 0.215 * j as f32);
        let r = l + STEP * 0.215;
        quad(
            f,
            [
                d.point(l, lo, 0.),
                d.point(l, hi, 0.),
                d.point(r, hi, 0.),
                d.point(r, lo, 0.),
            ],
            ink,
            alpha,
        );
    }
}
fn rim(f: &mut PixelFb, d: Dial, m: Measure, s: Sample, angle: f32) {
    let Some(n) = m.read(s) else { return };
    let (color, fraction) = m.ink(n);
    let height = fraction * 0.32;
    let a = angle - 0.424 * STEP;
    let b = angle + 0.424 * STEP;
    let p = d.point(a, 1.11, height);
    let q = d.point(b, 1.11, height);
    quad(
        f,
        [d.point(a, 1.11, 0.), d.point(b, 1.11, 0.), q, p],
        color,
        0.28,
    );
    line(f, p, q, color, 0.72);
}
fn clock(f: &mut PixelFb, c: Ctrl, d: Dial) {
    let zero = if c.measure == Measure::Battery {
        0.62
    } else {
        0.22
    };
    for r in [0.22, 0.43, 0.62, 0.81, 1.0, 1.11] {
        d.ring(f, r, inks().edge, if r == zero { 0.87 } else { 0.31 });
    }
    for (h, &sample) in c.day().iter().enumerate() {
        let a = (h + 1) as f32 * STEP;
        line(
            f,
            d.point(a, 1.02, 0.),
            d.point(a, 1.09, 0.),
            inks().edge,
            if (h + 1) % 6 == 0 { 0.86 } else { 0.46 },
        );
        if let Some(n) = c.value(sample) {
            let (ink, v) = c.measure.ink(n);
            let range = c.measure.limits(n);
            if n != 0 {
                band(f, d, h, range, lerp(inks().bed, ink, 0.36 + 0.41 * v), 0.92);
                let cap = if n < 0 { range.0 } else { range.1 };
                let dt = STEP * 0.36;
                line(
                    f,
                    d.point(a - dt, cap, 0.),
                    d.point(a + dt, cap, 0.),
                    ink,
                    0.86,
                );
            }
        } else {
            band(f, d, h, (zero - 0.03, zero + 0.03), inks().dim, 0.41);
        }
        rim(f, d, c.measure.rim(), sample, a);
    }
}
fn backdrop(f: &mut PixelFb, c: Ctrl, d: Dial) {
    f.fill_bg(color_rgb(theme::pal().night_bg));
    let frame = [
        (0.023, 0.043),
        (0.968, 0.043),
        (0.987, 0.945),
        (0.017, 0.945),
    ];
    quad(f, frame, inks().panel, 0.94);
    for i in 0..4 {
        line(f, frame[i], frame[(i + 1) % 4], inks().edge, 0.45);
    }
    rect(f, (0.048, 0.063), (0.403, 0.151), inks().wall, 0.91);
    for (k, x) in [0.455, 0.713].into_iter().enumerate() {
        rect(
            f,
            (x, 0.063),
            (x + 0.244, 0.151),
            if c.week == k {
                inks().grid
            } else {
                inks().wall
            },
            0.94,
        );
    }
    clock(f, c, d);
    for (i, &s) in c.week().iter().enumerate() {
        let (h, d) = (i % H, i / H);
        let (x, y) = (X + h as f32 * CW, Y + d as f32 * CH);
        let tile = c
            .value(s)
            .map_or(crate::holo::stage25d::scale_rgb(inks().violet, 0.27), |n| {
                let (ink, v) = c.measure.ink(n);
                lerp(inks().wall, ink, v.powf(0.56) * 0.86)
            });
        rect(
            f,
            (x + 0.001, y + 0.004),
            (x + CW - 0.001, y + CH - 0.004),
            tile,
            0.98,
        );
        line(
            f,
            (x + 0.001, y + CH - 0.009),
            (x + CW - 0.001, y + CH - 0.009),
            tile,
            0.58,
        );
    }
    rect(f, (X, 0.804), (0.960, 0.917), inks().bed, 0.99);
}
fn native(f: &mut PixelFb, c: Ctrl, dial: Dial, moving: bool) {
    cache::get_or_render(
        f,
        BackdropKey {
            tag: TAG,
            w: f.w as u16,
            h: f.h as u16,
            pal_hash: display::palette_hash(),
            params: crate::holo::sig_hash(&[
                dial.key(),
                (c.week * D + c.cell / H) as u64,
                c.measure as u64,
            ]),
        },
        moving,
        |f| backdrop(f, c, dial),
    );
    let (h, d) = (c.cell % H, c.cell / H);
    let (x, y) = (X + h as f32 * CW, Y + d as f32 * CH);
    let q = [(x, y), (x + CW, y), (x + CW, y + CH), (x, y + CH)];
    for i in 0..4 {
        line(f, q[i], q[(i + 1) % 4], inks().text, 0.95);
    }
    line(
        f,
        (x + CW * 0.5, 0.207),
        (x + CW * 0.5, y),
        inks().text,
        0.22,
    );
    let a = (h + 1) as f32 * STEP;
    line(
        f,
        dial.point(a, 0.22, 0.),
        dial.point(a, 1.11, 0.),
        inks().text,
        0.66,
    );
    let r = c.value(c.week()[c.cell]).map_or(0.62, |n| {
        let (lo, hi) = c.measure.limits(n);
        if n < 0 { lo } else { hi }
    });
    let (px, py) = xy(f, dial.point(a, r, 0.));
    f.ring_aa(px, py, 4.6, inks().text, 0.96, 3.1, 0.96, true);
    f.pixel_blip(px, py, inks().text, inks().cool, 2);
}
fn labels(b: &mut Buffer, r: Rect, c: Ctrl, d: Dial) {
    at(
        b,
        r,
        (0.059, 0.108),
        &format!("{} / HOURLY MW", c.measure.name()),
        bold(TEAL),
    );
    for (k, (x, name)) in [(0.467, "14-20 JUL / CDT"), (0.725, "15-21 DEC / CST")]
        .into_iter()
        .enumerate()
    {
        at(
            b,
            r,
            (x, 0.108),
            name,
            if c.week == k { bold(MINT) } else { fg(MUTED) },
        );
    }
    let (cx, cy) = d.point(0., 0., 0.);
    at(
        b,
        r,
        (cx - 0.01, cy - 0.011),
        &format!("{:02}", c.cell % H + 1),
        bold(MINT),
    );
    for he in [6, 12, 18, 24] {
        let (x, y) = d.point(he as f32 * STEP, 1.30, 0.);
        at(b, r, (x - 0.009, y - 0.015), &format!("{he:02}"), fg(MUTED));
    }
    for h in [1, 6, 12, 18, 24] {
        at(
            b,
            r,
            (X + (h - 1) as f32 * CW, 0.182),
            &format!("{h:02}"),
            fg(MUTED),
        );
    }
    for (d, ss) in c.week().as_chunks::<H>().0.iter().enumerate() {
        at(
            b,
            r,
            (0.438, Y + (d as f32 + 0.42) * CH),
            &ss[0].date[8..],
            if d == c.cell / H {
                bold(MINT)
            } else {
                fg(MUTED)
            },
        );
    }
    match c.measure {
        Measure::Battery => {
            at(b, r, (0.481, 0.822), "DRAW -5 GW", rgb(inks().violet));
            at(b, r, (0.692, 0.822), "OUTPUT +5 GW", rgb(inks().cool));
        }
        Measure::Solar => at(b, r, (0.481, 0.822), "SOLAR   0 TO 28 GW", rgb(inks().warm)),
        Measure::Demand => at(
            b,
            r,
            (0.481, 0.822),
            "DEMAND   0 TO 80 GW",
            rgb(inks().frost),
        ),
    }
    let (caption, ink) = if c.measure == Measure::Demand {
        ("RIM HEIGHT / SOLAR 0-28 GW", inks().warm)
    } else {
        ("RIM HEIGHT / DEMAND 0-80 GW", inks().frost)
    };
    at(b, r, (0.481, 0.879), caption, rgb(ink));
}
fn mw(v: Option<i32>, signed: bool) -> String {
    match (v, signed) {
        (None, _) => "NR".into(),
        (Some(v), true) => format!("{v:+}"),
        (Some(v), false) => v.to_string(),
    }
}
fn compact(b: &mut Buffer, r: Rect, c: Ctrl, zone: &str) {
    let s = c.week()[c.cell];
    let rows = display::readout(
        b,
        r,
        &[
            &format!("{} HE {:02} {zone}", s.date, s.he),
            &format!("{} {} MW", c.measure.name(), mw(c.value(s), true)),
            &format!("DEMAND {} MW", mw(s.demand, false)),
            &format!("SOLAR {} MW", mw(s.solar, false)),
            &format!("BATTERY {} MW", mw(s.battery, true)),
            &format!("{} UTC", s.utc[0..16].replace('T', " ")),
            "NEGATIVE = NET DRAW",
        ],
    );
    display::plot(
        b,
        rows,
        &format!("{} MW / HE 01-24", c.measure.name()),
        H,
        c.cell % H,
        |i| c.value(c.day()[i]).map(|x| x as f32),
    );
}
pub(super) fn render(b: &mut Buffer, r: Rect, st: &SceneState) {
    let c = current(st);
    let s = c.week()[c.cell];
    let zone = if c.week == 0 { "CDT" } else { "CST" };
    let Some(plot) = Ctrl::canvas(r, st) else {
        return compact(b, r, c, zone);
    };
    let a = plot.area;
    let dial = dial(st.camera).fitted(a);
    display::present(b, a, TAG, (c, dial.key()), |f| {
        native(f, c, dial, st.camera.moving())
    });
    if let Some(r) = plot.summary {
        let label = match c.measure {
            Measure::Battery if a.width < 32 => "NET MW",
            m => m.name(),
        };
        display::tag(b, a, [0.048, 0.106, 0.403], label, TEAL);
        for (i, (l, name)) in [(0.455, "JUL"), (0.713, "DEC")].into_iter().enumerate() {
            display::tag(
                b,
                a,
                [l, 0.106, l + 0.244],
                name,
                if c.week == i { MINT } else { MUTED },
            );
        }
        let legend = match c.measure {
            Measure::Battery => "DRAW / OUTPUT",
            Measure::Solar => "0 TO 28 GW",
            Measure::Demand => "0 TO 80 GW",
        };
        display::tag(b, a, [0.465, 0.867, 0.955], legend, TEAL);
        return compact(b, r, c, zone);
    }
    display::header(
        b,
        r,
        &format!(
            "TEXAS   /   EIA-930 ERCOT   /   {}   /   {}",
            c.measure.name(),
            display::mode(c.tour)
        ),
        &format!(
            "{}   /   HOUR ENDING {:02} {zone}   /   {} UTC",
            s.date,
            s.he,
            s.utc[..16].replace('T', " ")
        ),
        &format!(
            "BATTERY {} MW   /   SOLAR {} MW   /   DEMAND {} MW",
            mw(s.battery, true),
            mw(s.solar, false),
            mw(s.demand, false)
        ),
    );
    labels(b, a, c, dial);
    display::footer(
        b,
        r,
        "HOURLY AVERAGES   /   NEGATIVE BATTERY MW = NET DRAW   /   NR = NOT REPORTED",
    );
}
fn pick_norm(dial: Dial, (x, y): P) -> Option<Pick> {
    if (0.063..0.151).contains(&y) {
        if (0.455..0.699).contains(&x) {
            return Some(Pick::Week(0));
        }
        if (0.713..0.957).contains(&x) {
            return Some(Pick::Week(1));
        }
    }
    if (X..X + H as f32 * CW).contains(&x) && (Y..Y + D as f32 * CH).contains(&y) {
        return Some(Pick::Cell(
            ((y - Y) / CH) as usize * H + ((x - X) / CW) as usize,
        ));
    }
    let (angle, _) = dial.polar((x, y))?;
    let hour = (angle / STEP).round() as i32;
    Some(Pick::Hour((hour - 1).rem_euclid(H as i32) as usize))
}
pub(super) fn pick(hit: display::Hit, st: &SceneState) -> Option<Pick> {
    pick_norm(dial(st.camera).fitted(hit.area), hit.point)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn archive_is_two_complete_local_weeks_with_utc_rollover() {
        assert_eq!(samples().len(), 2 * HOURS);
        assert!(samples().iter().enumerate().all(|(i, s)| s.he == i % H + 1));
        assert_eq!(Ctrl::default().week()[14].battery, Some(-3956));
        assert_eq!(Ctrl::default().week()[14].solar, Some(19_770));
        assert_eq!(samples()[23].utc, "2025-07-15T05:00:00Z");
        assert_eq!(samples()[HOURS + 23].utc, "2025-12-16T06:00:00Z");
        assert_eq!(samples()[0].solar, Some(0));
    }

    #[test]
    fn demand_peaks_and_day_steps_preserve_local_hours() {
        let mut c = Ctrl::default();
        c.action(WidgetOp::View, 0);
        c.action(WidgetOp::View, 0);
        assert_eq!(c.measure, Measure::Demand);
        c.action(WidgetOp::Verb, 0);
        let row = c.week()[c.cell];
        assert_eq!(row.demand, c.day().iter().filter_map(|s| s.demand).max());
        c.action(WidgetOp::Zoom(1), 0);
        assert_eq!(c.week()[c.cell].he, row.he);
        assert_ne!(c.week()[c.cell].date, row.date);
    }
    #[test]
    fn clicks_follow_hour_orientation_and_seven_day_grid() {
        for yaw_off in [-1., 0., 1.] {
            let dial = dial(OrbitCamera {
                yaw_off,
                ..Default::default()
            });
            for h in 0..H {
                let p = dial.point((h + 1) as f32 * STEP, 0.75, 0.);
                assert_eq!(pick_norm(dial, p), Some(Pick::Hour(h)));
            }
        }
        let k = 4 * H + 17;
        assert_eq!(
            pick_norm(dial(Default::default()), (X + 17.5 * CW, Y + 4.5 * CH)),
            Some(Pick::Cell(k))
        );
        let mut c = Ctrl::default();
        c.action(WidgetOp::Tour, 0);
        assert_eq!(c.resolved(30).cell, 17);
        c.set(Pick::Cell(k), 30);
        assert_eq!(c.resolved(500).cell, k);
        c.action(WidgetOp::Item(1), 500);
        assert_eq!(c.cell, k + 1);
        c.action(WidgetOp::Tab(1), 500);
        assert_eq!(c.week, 0);
        assert_eq!(c.cell, k + 1);
    }
}
