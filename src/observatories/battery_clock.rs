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
    places::Place,
    scenes::SceneState,
    theme::{self, MINT, MUTED, TEAL, bold, fg},
};
use ratatui::{buffer::Buffer, layout::Rect};
use std::{f32::consts::TAU, sync::OnceLock};
pub(super) const BANDS: (u16, u16) = (3, 1);
pub(super) const KEYS: crate::keymap::WidgetKeys =
    super::keys("Week", "Hour", "Measure", "Peak", Some("Day"));
pub(super) const SOURCES: &[&str] = &[
    "EIA-930 / REPORTED HOURLY NET GENERATION",
    URL,
    "Battery net draw/output is not stored energy or a dispatch forecast.",
];

impl Ctrl {
    pub(super) fn is_3d(self) -> bool {
        true
    }
}

const URL: &str = "https://www.eia.gov/electricity/930-content/about.html";
const DETAIL: &str = "Battery, solar and demand (MW) / Jul 14-20 and Dec 15-21, 2025";
pub(crate) const PLACES: &[Place] = &[
    Place::new("erco", "ERCOT", "Texas, US", DETAIL, URL)
        .aliases("Electric Reliability Council of Texas"),
    Place::new(
        "iid",
        "Imperial Irrigation District",
        "California, US",
        DETAIL,
        URL,
    ),
    Place::new(
        "ldwp",
        "Los Angeles Water and Power",
        "California, US",
        DETAIL,
        URL,
    )
    .aliases("LADWP"),
    Place::new("ipco", "Idaho Power", "Idaho and Oregon, US", DETAIL, URL),
    Place::new("azps", "Arizona Public Service", "Arizona, US", DETAIL, URL).aliases("APS"),
    Place::new("srp", "Salt River Project", "Arizona, US", DETAIL, URL),
    Place::new("tepc", "Tucson Electric Power", "Arizona, US", DETAIL, URL).aliases("TEP"),
    Place::new(
        "pnm",
        "Public Service of New Mexico",
        "New Mexico, US",
        DETAIL,
        URL,
    ),
    Place::new("miso", "MISO", "Midwest and South, US", DETAIL, URL).aliases("Midcontinent"),
    Place::new("soco", "Southern Company", "Southeast, US", DETAIL, URL),
    Place::new(
        "cple",
        "Duke Energy Progress East",
        "Carolinas, US",
        DETAIL,
        URL,
    ),
    Place::new("isne", "ISO New England", "Northeast, US", DETAIL, URL).aliases("ISO-NE"),
];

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
    zone: &'static str,
    utc: &'static str,
    he: usize,
    battery: Option<i32>,
    solar: Option<i32>,
    demand: Option<i32>,
}
struct Grid {
    ba: &'static str,
    samples: Vec<Sample>,
    scales: [Scale; 3],
}

fn grid(index: usize) -> &'static Grid {
    static ARCHIVE: OnceLock<Vec<Grid>> = OnceLock::new();
    &ARCHIVE.get_or_init(|| {
        let mut rows = archive_labels!("battery_clock/reported.csv")
            .lines()
            .skip(1);
        let mut grids = Vec::new();
        for place in PLACES {
            let mut samples = Vec::with_capacity(2 * HOURS);
            let mut ba = "";
            for row in rows.by_ref().take(2 * HOURS) {
                let mut c = row.split(',');
                ba = c.next().unwrap();
                assert!(ba.eq_ignore_ascii_case(place.id));
                let date = c.next().unwrap();
                let he = c.next().unwrap().parse().unwrap();
                let zone = c.next().unwrap();
                let utc = c.next().unwrap();
                let mut read = || {
                    let v = c.next().unwrap();
                    (!v.is_empty()).then(|| v.parse().expect("checked EIA decimal MW"))
                };
                samples.push(Sample {
                    date,
                    he,
                    zone,
                    utc,
                    battery: read(),
                    solar: read(),
                    demand: read(),
                });
            }
            assert_eq!(samples.len(), 2 * HOURS);
            let scales = [Measure::Battery, Measure::Solar, Measure::Demand]
                .map(|m| Scale::new(m, &samples));
            grids.push(Grid {
                ba,
                samples,
                scales,
            });
        }
        assert!(rows.next().is_none());
        grids
    })[index]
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
    fn rim(self) -> Self {
        if self == Self::Demand {
            Self::Solar
        } else {
            Self::Demand
        }
    }
}

// Keep both weeks on the same scale. Some grids report signed solar too.
#[derive(Clone, Copy)]
struct Scale {
    measure: Measure,
    maximum: u32,
    signed: bool,
}
impl Scale {
    fn new(measure: Measure, samples: &[Sample]) -> Self {
        let mut maximum = 0;
        let mut signed = measure == Measure::Battery;
        for n in samples.iter().filter_map(|s| measure.read(*s)) {
            maximum = maximum.max(n.unsigned_abs());
            signed |= n < 0;
        }
        let step = match maximum {
            0..=10 => 1,
            11..=100 => 10,
            101..=999 => 100,
            1000..=9999 => 1000,
            _ => 2000,
        };
        Self {
            measure,
            maximum: maximum.max(1).next_multiple_of(step),
            signed,
        }
    }
    fn label(self) -> String {
        if self.maximum.is_multiple_of(1000) {
            format!("{} GW", self.maximum / 1000)
        } else {
            format!("{} MW", self.maximum)
        }
    }
    fn range(self) -> String {
        let start = if self.signed { "+/-" } else { "0-" };
        format!("{start}{}", self.label())
    }
    fn ink(self, n: i32) -> (Ink, f32) {
        let ink = match self.measure {
            _ if n < 0 => inks().violet,
            Measure::Battery => inks().cool,
            Measure::Solar => inks().warm,
            Measure::Demand => inks().frost,
        };
        (ink, n.unsigned_abs() as f32 / self.maximum as f32)
    }
    fn zero(self) -> f32 {
        if self.signed { 0.62 } else { 0.22 }
    }
    fn limits(self, n: i32) -> (f32, f32) {
        let (_, v) = self.ink(n);
        if !self.signed {
            (0.22, 0.22 + 0.78 * v)
        } else if n < 0 {
            (0.62 - 0.38 * v, 0.62)
        } else {
            (0.62, 0.62 + 0.38 * v)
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
    place: usize,
    week: usize,
    cell: usize,
    measure: Measure,
    tour: Option<u64>,
}
impl Default for Ctrl {
    fn default() -> Self {
        Self {
            place: 0,
            week: 1,
            cell: 14,
            measure: Measure::Battery,
            tour: None,
        }
    }
}
impl Ctrl {
    pub(super) fn locate(&mut self, index: usize) {
        self.place = if index < PLACES.len() { index } else { 0 };
    }
    fn scale(self, measure: Measure) -> Scale {
        grid(self.place).scales[measure as usize]
    }
    fn week(self) -> &'static [Sample] {
        &grid(self.place).samples[self.week * HOURS..(self.week + 1) * HOURS]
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
fn rim(f: &mut PixelFb, d: Dial, scale: Scale, s: Sample, angle: f32) {
    let Some(n) = scale.measure.read(s) else {
        return;
    };
    let (color, fraction) = scale.ink(n);
    let height = fraction * 0.32 * n.signum() as f32;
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
    let scale = c.scale(c.measure);
    let outer = c.scale(c.measure.rim());
    let zero = scale.zero();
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
            let (ink, v) = scale.ink(n);
            let range = scale.limits(n);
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
        rim(f, d, outer, sample, a);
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
    let scale = c.scale(c.measure);
    for (i, &s) in c.week().iter().enumerate() {
        let (h, d) = (i % H, i / H);
        let (x, y) = (X + h as f32 * CW, Y + d as f32 * CH);
        let tile = c
            .value(s)
            .map_or(crate::holo::stage25d::scale_rgb(inks().violet, 0.27), |n| {
                let (ink, v) = scale.ink(n);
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
                c.place as u64,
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
    let scale = c.scale(c.measure);
    let r = c.value(c.week()[c.cell]).map_or(scale.zero(), |n| {
        let (lo, hi) = scale.limits(n);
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
    for (k, (x, name)) in [(0.467, "14-20 JUL"), (0.725, "15-21 DEC")]
        .into_iter()
        .enumerate()
    {
        at(
            b,
            r,
            (x, 0.108),
            &format!("{name} / {}", grid(c.place).samples[k * HOURS].zone),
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
    let scale = c.scale(c.measure);
    match c.measure {
        Measure::Battery => {
            at(
                b,
                r,
                (0.481, 0.822),
                &format!("DRAW -{}", scale.label()),
                rgb(inks().violet),
            );
            at(
                b,
                r,
                (0.692, 0.822),
                &format!("OUTPUT +{}", scale.label()),
                rgb(inks().cool),
            );
        }
        m => at(
            b,
            r,
            (0.481, 0.822),
            &format!("{}   {}", m.name(), scale.range()),
            rgb(scale.ink(0).0),
        ),
    }
    let rim = c.scale(c.measure.rim());
    let caption = format!("RIM HEIGHT / {} {}", rim.measure.name(), rim.range());
    at(b, r, (0.481, 0.879), &caption, rgb(rim.ink(0).0));
}
fn mw(v: Option<i32>, signed: bool) -> String {
    match (v, signed) {
        (None, _) => "NR".into(),
        (Some(v), true) => format!("{v:+}"),
        (Some(v), false) => v.to_string(),
    }
}
fn compact(b: &mut Buffer, r: Rect, c: Ctrl) {
    let s = c.week()[c.cell];
    let rows = display::readout(
        b,
        r,
        &[
            &format!("{} {} HE {:02} {}", grid(c.place).ba, s.date, s.he, s.zone),
            &format!("{} {} MW", c.measure.name(), mw(c.value(s), true)),
            &format!("DEMAND {} MW", mw(s.demand, false)),
            &format!("SOLAR {} MW", mw(s.solar, false)),
            &format!("BATTERY {} MW", mw(s.battery, true)),
            &format!("{} UTC", s.utc[0..16].replace('T', " ")),
            "NEGATIVE BATTERY = NET DRAW",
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
    let Some(plot) = Ctrl::canvas(r, st) else {
        return compact(b, r, c);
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
        let legend = c.scale(c.measure).range();
        display::tag(b, a, [0.465, 0.867, 0.955], &legend, TEAL);
        return compact(b, r, c);
    }
    let authority = if c.place == 0 {
        "TEXAS   /   EIA-930 ERCOT".to_owned()
    } else {
        format!(
            "{}   /   EIA-930 {}",
            PLACES[c.place].name.to_ascii_uppercase(),
            grid(c.place).ba
        )
    };
    display::header(
        b,
        r,
        &format!(
            "{authority}   /   {}   /   {}",
            c.measure.name(),
            display::mode(c.tour)
        ),
        &format!(
            "{}   /   HOUR ENDING {:02} {}   /   {} UTC",
            s.date,
            s.he,
            s.zone,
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
        let samples = &grid(0).samples;
        assert_eq!(samples.len(), 2 * HOURS);
        assert!(samples.iter().enumerate().all(|(i, s)| s.he == i % H + 1));
        assert_eq!(Ctrl::default().week()[14].battery, Some(-3956));
        assert_eq!(Ctrl::default().week()[14].solar, Some(19_770));
        assert_eq!(samples[23].utc, "2025-07-15T05:00:00Z");
        assert_eq!(samples[HOURS + 23].utc, "2025-12-16T06:00:00Z");
        assert_eq!(samples[0].solar, Some(0));
    }

    #[test]
    fn regional_reports_preserve_hours_signs_and_scales() {
        for i in 0..PLACES.len() {
            let g = grid(i);
            for (h, &s) in g.samples.iter().enumerate() {
                assert_eq!(s.he, h % H + 1);
                assert_eq!(s.date, grid(0).samples[h].date);
                for scale in g.scales {
                    let n = scale.measure.read(s).unwrap();
                    assert!(n.unsigned_abs() <= scale.maximum);
                    assert!(n >= 0 || scale.signed);
                }
            }
        }
        assert_eq!(grid(0).scales.map(|s| s.maximum), [5000, 28000, 80000]);
        assert_eq!(grid(9).samples[HOURS + 11].solar, Some(-6059));
        let solar = grid(9).scales[Measure::Solar as usize];
        assert_eq!(solar.limits(-6059).1, solar.zero());
        assert_eq!(mw(None, true), "NR");
    }

    #[test]
    fn selected_grid_applies_its_reporting_clock_and_keeps_the_cursor() {
        use crate::tracking::Tracking;
        use std::collections::BTreeMap;
        let snapshots = BTreeMap::new();
        for (id, summer, winter, draw) in [
            ("iid", "PDT", "PST", -34),
            ("ipco", "PDT", "PST", 0),
            ("pnm", "MST", "MST", -594),
            ("miso", "EST", "EST", -148),
            ("isne", "EDT", "EST", 7),
        ] {
            let place = PLACES.iter().position(|p| p.id == id).unwrap();
            let mut track = Tracking::default();
            track.place = place;
            let mut state = SceneState::demo_for_test(&snapshots, &track);
            state.ascii = true;
            let mut c = current(&state);
            assert_eq!(c.week()[c.cell].zone, winter);
            assert_eq!(c.week()[c.cell].battery, Some(draw));
            let r = Rect::new(0, 0, 55, 9);
            let mut b = Buffer::empty(r);
            render(&mut b, r, &state);
            let text: String = b.content.iter().map(|cell| cell.symbol()).collect();
            assert!(text.contains(&format!(
                "{} 2025-12-15 HE 15 {winter}",
                id.to_ascii_uppercase()
            )));
            c.action(WidgetOp::Tab(1), 0);
            c.locate(place);
            assert_eq!(c.week()[c.cell].zone, summer);
            assert_eq!(c.week()[c.cell].he, 15);
        }
        assert_eq!(grid(3).samples[23].utc, "2025-07-15T07:00:00Z");
        assert_eq!(grid(3).samples[HOURS + 23].utc, "2025-12-16T08:00:00Z");
        assert_eq!(grid(8).samples[23].utc, "2025-07-15T05:00:00Z");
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
