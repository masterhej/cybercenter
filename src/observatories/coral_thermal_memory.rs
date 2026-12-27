//! NOAA's daily regional record, on a shared scale and month/day clock.
//! A blank cell represents a missing date. Zero DHW has a visible blue tile.
use super::{
    comparison as chart,
    display::{self, MONTHS, Pane, Point, Stage, inks, label, line, rgb},
};
use crate::{
    holo::{
        fb::PixelFb,
        stage25d::{Box3D, lerp_rgb},
    },
    input::OrbitCamera,
    keymap::WidgetOp,
    places::Place,
    scenes::SceneState,
};
use ratatui::{buffer::Buffer, layout::Rect};
use std::sync::OnceLock;

pub(super) const BANDS: (u16, u16) = (3, 1);
pub(super) const KEYS: crate::keymap::WidgetKeys =
    super::keys("Day", "Week", "DHW/SST", "Aug 15", None);
pub(super) const SOURCES: &[&str] = &[
    "NOAA Coral Reef Watch / regional virtual stations / 5 km",
    "https://coralreefwatch.noaa.gov/product/vs/index.php",
    "https://coralreefwatch.noaa.gov/product/vs/data.php",
    "2023 and 2024 daily SST and published Degree Heating Weeks (DHW).",
    "Regional station coordinates are reference points. The selected pixel can move.",
    "Each calendar shows 84 date slots ending at the cursor. No interpolation on Feb 29.",
];

macro_rules! reef {
    ($id:literal,$name:literal,$region:literal,$lat:expr,$lon:expr,$aliases:literal) => {
        Place::new(
            $id,
            $name,
            $region,
            "NOAA Coral Reef Watch / 2023-24",
            concat!(
                "https://coralreefwatch.noaa.gov/product/vs/data/",
                $id,
                ".txt"
            ),
        )
        .coords($lat, $lon)
        .aliases($aliases)
    };
}
pub(crate) const PLACES: &[Place] = include!(concat!(
    env!("WORLDDATA_FIXTURES_DIR"),
    "/rd6_rebuilt/reefs.in"
));
const OFFSETS: &[usize] = include!(concat!(
    env!("WORLDDATA_FIXTURES_DIR"),
    "/rd6_rebuilt/reef-offsets.in"
));
const PACKED: &[u8] = include_bytes!(concat!(
    env!("WORLDDATA_FIXTURES_DIR"),
    "/rd6_rebuilt/reefs.z"
));
const SLOTS: usize = 366;
const AUG15: usize = 227;
const HISTORY: usize = 84;
const START: [usize; 12] = [0, 31, 60, 91, 121, 152, 182, 213, 244, 274, 305, 335];
const PROFILE: Pane = Pane(0.075, 0.681, 0.966, 0.905);

#[derive(Clone, Copy, Debug)]
struct Reading {
    low: i32,
    high: i32,
    temp: i32,
    heat: i32,
}
impl Reading {
    fn value(self, sst: bool) -> f32 {
        if sst {
            self.temp as f32 / 100.
        } else {
            self.heat as f32 / 10_000.
        }
    }
    fn exact(self, sst: bool) -> String {
        if sst {
            format!("{:.4}", f64::from(self.temp) / 100.)
        } else {
            format!("{:.4}", f64::from(self.heat) / 10000.)
        }
    }
}

struct Record {
    days: Vec<Reading>,
    temp: (f32, f32),
    heat: f32,
}

fn decode(i: usize) -> Record {
    let raw = crate::asset_codec::inflate_zlib(&PACKED[OFFSETS[i]..OFFSETS[i + 1]]);
    const N: usize = 731;
    assert_eq!(raw.len(), 10 * N);
    let mut values = [0; 4];
    let days: Vec<_> = (0..N)
        .map(|d| {
            for (j, col) in values[..3].iter_mut().enumerate() {
                let k = (j * N + d) * 2;
                *col += i32::from(i16::from_le_bytes([raw[k], raw[k + 1]]));
            }
            let k = 6 * N + d * 4;
            values[3] += i32::from_le_bytes(raw[k..k + 4].try_into().unwrap());
            let [low, high, temp, heat] = values;
            Reading {
                low,
                high,
                temp,
                heat,
            }
        })
        .collect();
    let min = days.iter().map(|r| r.temp).min().unwrap() / 100;
    let max = days.iter().map(|r| r.temp).max().unwrap() / 100 + 1;
    let peak = days.iter().map(|r| r.heat).max().unwrap();
    Record {
        days,
        temp: (min as f32, max as f32),
        heat: ((peak + 39999) / 40000).max(1) as f32 * 4.,
    }
}

fn record(index: usize) -> &'static Record {
    static DATA: [OnceLock<Record>; PLACES.len()] = [const { OnceLock::new() }; PLACES.len()];
    DATA[index].get_or_init(|| decode(index))
}
impl Record {
    fn sample(&self, year: usize, day: usize) -> Option<Reading> {
        let i = match (year, day) {
            (0, 59) => return None,
            (0, _) => day - usize::from(day > 59),
            _ => 365 + day,
        };
        self.days.get(i).copied()
    }
    fn range(&self, sst: bool) -> (f32, f32) {
        if sst { self.temp } else { (0., self.heat) }
    }
    fn height(&self, sst: bool, r: Reading) -> f32 {
        let (low, high) = self.range(sst);
        (r.value(sst) - low) / (high - low)
    }
}

fn date(day: usize) -> String {
    let month = START.partition_point(|&d| d <= day) - 1;
    format!("{} {:02}", MONTHS[month], day + 1 - START[month])
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Hash)]
pub(crate) struct Ctrl {
    site: usize,
    day: usize,
    sst: bool,
    tour: Option<u64>,
}
impl Default for Ctrl {
    fn default() -> Self {
        Self {
            site: 0,
            day: AUG15,
            sst: false,
            tour: None,
        }
    }
}
impl Ctrl {
    pub(super) fn is_3d(self) -> bool {
        true
    }
    pub(super) fn locate(&mut self, index: usize) {
        self.site = index.min(PLACES.len() - 1)
    }
    fn at(mut self, tick: u64) -> Self {
        self.day = chart::tour(self.day, SLOTS, self.tour, tick, 38);
        self
    }
    pub(super) fn set(&mut self, day: usize, _tick: u64) {
        self.day = day.min(SLOTS - 1);
        self.tour = None;
    }
    pub(super) fn action(&mut self, op: WidgetOp, tick: u64) {
        let c = self.at(tick);
        match op {
            WidgetOp::Tab(d) => self.set(chart::stepped(c.day, d.into(), SLOTS), tick),
            WidgetOp::Item(d) => self.set(chart::stepped(c.day, isize::from(d) * 7, SLOTS), tick),
            WidgetOp::View => {
                *self = Self {
                    sst: !c.sst,
                    tour: None,
                    ..c
                }
            }
            WidgetOp::Verb => self.set(AUG15, tick),
            WidgetOp::Tour => {
                *self = Self {
                    tour: c.tour.is_none().then_some(tick),
                    ..c
                }
            }
            _ => {}
        }
    }
    fn data(self) -> &'static Record {
        record(self.site)
    }
    fn name(self) -> &'static str {
        PLACES[self.site].name
    }
    fn unit(self) -> &'static str {
        if self.sst { "SST / C" } else { "DHW / C-weeks" }
    }
    fn values(self, sst: bool) -> [String; 2] {
        [0, 1].map(|y| {
            self.data()
                .sample(y, self.day)
                .map_or_else(|| "---".into(), |r| r.exact(sst))
        })
    }
    fn slot(self, i: usize) -> Option<usize> {
        (self.day + i).checked_sub(HISTORY - 1)
    }
}

fn table(cam: OrbitCamera, year: usize) -> Stage {
    let left = 0.022 + year as f32 * 0.503;
    Stage::fit(
        -0.19 + cam.yaw_off * 0.60,
        (0.86 + cam.pitch_off * 0.48).clamp(0.36, 1.04),
        Box3D::new(0., 12., 0., 3., 0., 7.),
        [left, 0.073, left + 0.453, 0.604],
    )
}

fn tint(t: f32, sst: bool) -> chart::Ink {
    let k = inks();
    let ramp = if sst {
        [k.violet, k.blue, k.cool, k.warm, k.alert]
    } else {
        [
            lerp_rgb(k.bed, k.blue, 0.54),
            k.violet,
            k.alert,
            k.warm,
            lerp_rgb(k.warm, k.text, 0.6),
        ]
    };
    let v = t.clamp(0., 1.) * 4.;
    let i = (v as usize).min(3);
    lerp_rgb(ramp[i], ramp[i + 1], v - i as f32)
}

#[derive(Clone, Copy)]
struct Tile {
    day: Option<usize>,
    x: f32,
    z: f32,
    t: f32,
}
impl Tile {
    fn new(c: Ctrl, y: usize, i: usize) -> Self {
        let selected = c
            .slot(i)
            .and_then(|d| c.data().sample(y, d).map(|r| (d, r)));
        Self {
            day: selected.map(|(d, _)| d),
            x: (i / 7) as f32,
            z: (i % 7) as f32,
            t: selected.map_or(0., |(_, r)| c.data().height(c.sst, r)),
        }
    }
    fn top(self) -> f32 {
        0.18 + self.t * 2.66
    }
    fn draw(self, f: &mut PixelFb, c: Ctrl, s: Stage) {
        let Self { day, x, z, t } = self;
        let Some(d) = day else {
            line(
                f,
                s.at(x + 0.21, 0., z + 0.78),
                s.at(x + 0.78, 0., z + 0.21),
                inks().edge,
                0.5,
            );
            return;
        };
        let active = d == c.day;
        let b = Box3D::new(x + 0.055, x + 0.945, 0., self.top(), z + 0.055, z + 0.945);
        s.prism(f, b, tint(t, c.sst), active);
        if active {
            chart::gem(f, s.at(x + 0.5, self.top(), z + 0.5), inks().text);
        }
    }
    fn hit(self, s: Stage, point: Point) -> bool {
        // The top and visible sides project to the convex hull of both faces.
        let (u, v) = s.plane(point, 0.);
        let (p, q) = s.plane(point, self.top());
        let mut enter = 0_f32;
        let mut exit = 1_f32;
        for (a, b) in [(u - self.x, p - u), (v - self.z, q - v)] {
            if b.abs() < 1e-6 {
                if !(0.0..=1.0).contains(&a) {
                    return false;
                }
                continue;
            }
            let lo = -a / b;
            let hi = (1. - a) / b;
            enter = enter.max(lo.min(hi));
            exit = exit.min(lo.max(hi));
        }
        enter <= exit
    }
}

fn tiles(c: Ctrl, y: usize, s: Stage) -> [Tile; HISTORY] {
    let mut tiles = std::array::from_fn(|i| Tile::new(c, y, i));
    tiles.sort_unstable_by(|a, b| s.depth(a.x, 0., a.z).total_cmp(&s.depth(b.x, 0., b.z)));
    tiles
}

fn floor(f: &mut PixelFb, s: Stage) {
    let k = inks();
    display::quad(
        f,
        [
            s.at(0., 0., 0.),
            s.at(12., 0., 0.),
            s.at(12., 0., 7.),
            s.at(0., 0., 7.),
        ],
        k.bed,
        0.95,
    );
    for i in 0..=12 {
        let x = i as f32;
        line(f, s.at(x, 0., 0.), s.at(x, 0., 7.), k.grid, 0.65);
    }
    for j in 0..=7 {
        let z = j as f32;
        line(f, s.at(0., 0., z), s.at(12., 0., z), k.grid, 0.65);
    }
}

fn profile(f: &mut PixelFb, c: Ctrl) {
    let k = inks();
    let u = chart::position(c.day, SLOTS);
    let start = chart::position(c.slot(0).unwrap_or(0), SLOTS);
    chart::frame(f, PROFILE, 1, 3);
    display::rect(f, PROFILE.pt(start, 0.), PROFILE.pt(u, 1.), k.blue, 0.11);
    for d in START {
        let x = chart::position(d, SLOTS);
        line(f, PROFILE.pt(x, 0.), PROFILE.pt(x, 1.), k.edge, 0.42);
    }
    chart::cursor(f, PROFILE, u);
    for (y, ink) in [k.cool, k.warm].into_iter().enumerate() {
        let value = |d| c.data().sample(y, d).map(|r| c.data().height(c.sst, r));
        chart::trace(f, PROFILE, SLOTS, ink, 0.11, value);
        if let Some(t) = value(c.day) {
            chart::gem(f, PROFILE.pt(u, 1. - t), ink);
        }
    }
}

fn draw(f: &mut PixelFb, c: Ctrl, stages: [Stage; 2]) {
    for (y, s) in stages.into_iter().enumerate() {
        floor(f, s);
        for tile in tiles(c, y, s) {
            tile.draw(f, c, s);
        }
    }
    profile(f, c);
    for i in 0..48 {
        let t = i as f32 / 48.;
        let a = 0.475 + 0.32 * t;
        display::rect(f, (a, 0.625), (a + 0.32 / 48., 0.645), tint(t, c.sst), 0.91);
    }
}

fn caption(c: Ctrl, y: usize) -> String {
    let Some(v) = c.data().sample(y, c.day) else {
        return "2023    FEB 29 / NO DATE".into();
    };
    format!(
        "{}   SST range {:.2}-{:.2} C",
        2023 + y,
        v.low as f32 / 100.,
        v.high as f32 / 100.
    )
}
fn labels(b: &mut Buffer, r: Rect, c: Ctrl) {
    let k = inks();
    for (y, ink) in [k.cool, k.warm].into_iter().enumerate() {
        label(b, r, (0.045 + y as f32 * 0.5, 0.), &caption(c, y), rgb(ink));
    }
    let (low, high) = c.data().range(c.sst);
    let start = date(c.slot(0).unwrap_or(0));
    label(
        b,
        r,
        (0.075, 0.617),
        &format!("{start} - {}", date(c.day)),
        rgb(k.text),
    );
    label(b, r, (0.415, 0.617), &format!("{low:.0}"), rgb(k.dim));
    label(
        b,
        r,
        (0.811, 0.617),
        &format!("{high:.0} {}", if c.sst { "C" } else { "C-weeks" }),
        rgb(k.dim),
    );
    for (v, at) in [(high, 0.688), (low, 0.87)] {
        label(b, r, (0.015, at), &format!("{v:.0}"), rgb(k.dim));
    }
    for (d, m) in START.into_iter().zip(MONTHS) {
        let x = PROFILE.pt(chart::position(d, SLOTS), 0.).0;
        label(b, r, (x, 0.944), m, rgb(k.dim));
    }
}

fn tile_labels(b: &mut Buffer, r: Rect, c: Ctrl) {
    if r.height < 7 {
        return;
    }
    let p = crate::theme::pal();
    display::tag(b, r, [0.015, 0., 0.475], "2023", p.secondary);
    display::tag(b, r, [0.525, 0., 0.985], "2024", p.warn);
    let (low, high) = c.data().range(c.sst);
    let limits = format!("{low:.0} - {high:.0} {}", if c.sst { "C" } else { "C-wk" });
    display::tag(b, r, [0.025, 0.61, 0.448], &limits, p.text);
    if r.height >= 12 {
        for (i, m) in [(0, "JAN"), (6, "JUL"), (11, "DEC")] {
            let x = PROFILE.pt(chart::position(START[i], SLOTS), 0.).0;
            display::tag(
                b,
                r,
                [(x - 0.06).max(0.), 0.946, (x + 0.06).min(1.)],
                m,
                p.muted,
            );
        }
    }
}

fn compact(b: &mut Buffer, r: Rect, c: Ctrl) {
    let [last, now] = c.values(c.sst);
    let unit = if c.sst { "SST" } else { "DHW" };
    let [a, z] = c.values(!c.sst);
    let other = if c.sst { "DHW C-weeks" } else { "SST C" };
    let title = if r.height == 1 {
        format!("2024 {now} {unit}")
    } else {
        format!("{}  {unit}  {}", date(c.day), c.name())
    };
    let first = if r.height == 2 {
        format!("23 {last}  24 {now}")
    } else {
        format!("2023  {last}  {}", c.unit())
    };
    let area = display::readout(
        b,
        r,
        &[
            &title,
            &first,
            &format!("2024  {now}  {}", c.unit()),
            &format!("{other}   2023 {a}   2024 {z}"),
            &caption(c, 0),
            &caption(c, 1),
            "NOAA Coral Reef Watch / regional archive",
        ],
    );
    display::plot(b, area, "2024", SLOTS, c.day, |d| {
        c.data().sample(1, d).map(|r| r.value(c.sst))
    });
}

pub(super) fn render(b: &mut Buffer, r: Rect, st: &SceneState) {
    let c = Ctrl::read(st).at(st.tick);
    let Some(plot) = Ctrl::canvas(r, st) else {
        return compact(b, r, c);
    };
    let stages = [0, 1].map(|y| table(st.camera, y));
    display::present(b, plot.area, Ctrl::TAG, (c, stages[0].key()), |f| {
        draw(f, c, stages)
    });
    if let Some(summary) = plot.summary {
        tile_labels(b, plot.area, c);
        return compact(b, summary, c);
    }
    let [a, z] = c.values(false);
    let [s, t] = c.values(true);
    let dhw = format!("DHW   2023  {a}   /   2024  {z}   C-weeks");
    let sst = format!("SST   2023  {s}   /   2024  {t}   C   selected pixel");
    let (first, second) = if c.sst { (&sst, &dhw) } else { (&dhw, &sst) };
    display::header(
        b,
        r,
        &format!(
            "{}  /  {}  /  {}  /  {}   NOAA CRW",
            date(c.day),
            c.unit(),
            display::mode(c.tour),
            c.name()
        ),
        first,
        second,
    );
    labels(b, plot.area, c);
    display::footer(
        b,
        r,
        if r.width >= 86 {
            "Read down each week, then right   /   84 date slots to cursor   /   blank = no date"
        } else {
            "Read down, then right  /  blank = no date  /  12 weeks"
        },
    );
}
pub(super) fn pick(hit: display::Hit, st: &SceneState) -> Option<usize> {
    if let Some((u, _)) = PROFILE.hit(hit.point) {
        return Some(chart::nearest(u, SLOTS));
    }
    let c = Ctrl::read(st).at(st.tick);
    let y = usize::from(hit.point.0 > 0.5);
    let s = table(st.camera, y);
    tiles(c, y, s)
        .into_iter()
        .rev()
        .find(|t| t.day.is_some() && t.hit(s, hit.point))?
        .day
}

#[cfg(test)]
mod tests {
    use super::*;
    use sgp4::chrono::{Datelike, NaiveDate};
    #[test]
    fn puerto_rico_handoff_matches_every_calendar_slot_and_unit() {
        let csv = include_str!(concat!(
            env!("WORLDDATA_FIXTURES_DIR"),
            "/rd6_rebuilt/coral_thermal_memory.csv"
        ));
        assert_eq!(csv.lines().count(), 732);
        for line in csv.lines().skip(1) {
            let (ymd, values) = line.split_once(',').unwrap();
            let date: NaiveDate = ymd.parse().unwrap();
            let d = START[date.month0() as usize] + date.day0() as usize;
            let row = record(0).sample((date.year() - 2023) as usize, d).unwrap();
            let low = f64::from(row.low) / 100.;
            let high = f64::from(row.high) / 100.;
            assert_eq!(
                format!(
                    "{low:.4},{high:.4},{},{}",
                    row.exact(true),
                    row.exact(false)
                ),
                values,
                "{date}"
            );
        }
    }

    #[test]
    fn every_reef_has_two_complete_years_and_shared_comparable_scales() {
        assert_eq!(PLACES.len(), 214);
        assert_eq!(OFFSETS.len(), PLACES.len() + 1);
        assert_eq!(OFFSETS.last(), Some(&PACKED.len()));
        for (site, place) in PLACES.iter().enumerate() {
            let data = record(site);
            assert!(place.url.ends_with(&format!("/{}.txt", place.id)));
            assert!(data.sample(0, 59).is_none());
            assert!(data.sample(1, 59).is_some());
            assert_eq!(data.days.len(), 731);
            for &r in &data.days {
                assert!(
                    r.low > 0 && r.low <= r.temp && r.temp <= r.high && r.high <= 4500,
                    "{place:?}"
                );
                for sst in [true, false] {
                    assert!((0.0..=1.).contains(&data.height(sst, r)), "{place:?}");
                }
            }
        }
    }

    #[test]
    fn no_future_or_fabricated_history_at_the_new_year_or_leap_day() {
        let mut c = Ctrl::default();
        assert_eq!(date(c.day), "AUG 15");
        assert_eq!(c.values(false), ["3.2929", "12.5871"]);
        c.set(0, 0);
        assert_eq!(c.slot(HISTORY - 1), Some(0));
        assert_eq!(c.slot(HISTORY - 2), None);
        c.set(59, 0);
        assert_eq!(date(c.day), "FEB 29");
        assert!(Tile::new(c, 0, HISTORY - 1).day.is_none());
        assert_eq!(Tile::new(c, 1, HISTORY - 1).day, Some(59));
        c.action(WidgetOp::Tour, 50);
        c.action(WidgetOp::View, 88);
        assert_eq!(date(c.day), "MAR 01");
        assert!(c.sst && c.tour.is_none());
    }

    #[test]
    fn selected_tile_remains_pickable_as_the_projection_turns() {
        let c = Ctrl::default();
        for yaw_off in [-1., 0., 1.] {
            let cam = OrbitCamera {
                yaw_off,
                ..Default::default()
            };
            for y in 0..2 {
                let s = table(cam, y);
                let tile = Tile::new(c, y, HISTORY - 1);
                let p = s.at(tile.x + 0.5, tile.top(), tile.z + 0.5);
                assert!(tile.hit(s, p));
                assert!(!tile.hit(s, (0., 0.)));
            }
        }
    }
}
