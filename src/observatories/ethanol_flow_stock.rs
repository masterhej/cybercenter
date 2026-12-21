//! Two separately scaled EIA measures. Keep weekly rate, ending stocks and
//! the two-year weekly peaks in the district the user actually selected.
use super::{
    comparison as chart,
    display::{self, Pane, Point, Stage, inks, label, line, quad, rgb},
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
use std::{f32::consts::TAU, sync::LazyLock};

pub(super) const BANDS: (u16, u16) = (3, 1);
pub(super) const KEYS: crate::keymap::WidgetKeys =
    super::keys("4 wk", "Week", "Years", "Jan 26", None);
pub(super) const SOURCES: &[&str] = &[
    "US Energy Information Administration / weekly fuel ethanol",
    "https://www.eia.gov/dnav/pet/PET_PNP_WPRODE_S1_W.htm",
    "https://www.eia.gov/dnav/pet/pet_stoc_wstk_a_EPOOXE_sae_mbbl_w.htm",
    "US and PADD 1-5 / 104 Fridays per series / Jan 2024 to Dec 2025",
    "Production is a daily rate. Stocks are a volume at the end of the week.",
    "Tanks show a fraction of each series peak in this archive, not storage capacity.",
    "Overlay aligns Fridays by ordinal week. The faint trace shows the other year.",
];
macro_rules! district {
    ($id:literal,$name:literal,$key:literal,$terms:literal) => {
        Place::new(
            $id,
            $name,
            "United States",
            "EIA / weekly ethanol / 2024-25",
            concat!(
                "https://www.eia.gov/dnav/pet/hist/LeafHandler.ashx?f=W&n=PET&s=W_EPOOXE_YOP_",
                $key,
                "_MBBLD"
            ),
        )
        .aliases(concat!("USA ", $key, " ", $terms))
    };
}
pub(crate) const PLACES: &[Place] = &[
    district!("us", "US national", "NUS", "national total"),
    district!(
        "padd1",
        "East Coast / PADD 1",
        "R10",
        "Atlantic New England Maine Massachusetts New Hampshire Vermont Connecticut Rhode Island New York New Jersey Pennsylvania Delaware Maryland District of Columbia DC Virginia West Virginia North Carolina South Carolina Georgia Florida"
    ),
    district!(
        "padd2",
        "Midwest / PADD 2",
        "R20",
        "Illinois Indiana Iowa Kansas Kentucky Michigan Minnesota Missouri Nebraska North Dakota Ohio Oklahoma South Dakota Tennessee Wisconsin"
    ),
    district!(
        "padd3",
        "Gulf Coast / PADD 3",
        "R30",
        "Alabama Arkansas Louisiana Mississippi New Mexico Texas"
    ),
    district!(
        "padd4",
        "Rocky Mountain / PADD 4",
        "R40",
        "Colorado Idaho Montana Utah Wyoming"
    ),
    district!(
        "padd5",
        "West Coast / PADD 5",
        "R50",
        "Alaska Arizona California Hawaii Nevada Oregon Washington"
    ),
];

const N: usize = 104;
const HOME: usize = 3;
const RANGES: [Pane; 2] = [
    Pane(0.317, 0.097, 0.963, 0.390),
    Pane(0.317, 0.534, 0.963, 0.832),
];
const STRIP: Pane = Pane(0.317, 0.899, 0.963, 0.974);

#[derive(Clone, Copy, Debug)]
struct Week {
    date: &'static str,
    values: [i32; 2],
}
fn week(row: &'static str) -> Week {
    let mut fields = row.split(',');
    let date = fields.next().unwrap();
    let values = std::array::from_fn(|_| fields.next().unwrap().parse().unwrap());
    assert!(fields.next().is_none());
    Week { date, values }
}

struct Region {
    weeks: [Week; N],
    peak: [i32; 2],
    axis: [(i32, i32); 2],
}
impl Region {
    fn new(weeks: [Week; N]) -> Self {
        let peak = std::array::from_fn(|j| weeks.iter().map(|w| w.values[j]).max().unwrap());
        let axis = std::array::from_fn(|j| {
            let min = weeks.iter().map(|w| w.values[j]).min().unwrap();
            let step = match peak[j] - min {
                0..=20 => 1,
                21..=200 => 10,
                201..=600 => 50,
                601..=2000 => 100,
                _ => 500,
            };
            (((min - 1) / step) * step, (peak[j] / step + 1) * step)
        });
        Self { weeks, peak, axis }
    }
    fn fraction(&self, i: usize, j: usize) -> f32 {
        let (a, z) = self.axis[j];
        (self.weeks[i].values[j] - a) as f32 / (z - a) as f32
    }
}

fn regions() -> &'static [Region; 6] {
    static DATA: LazyLock<[Region; 6]> = LazyLock::new(|| {
        let mut us = archive_labels!("rd6_rebuilt/ethanol_flow_stock.csv")
            .lines()
            .skip(1);
        let mut regional = archive_labels!("rd6_rebuilt/ethanol_regions.csv")
            .lines()
            .skip(1);
        let arrays = std::array::from_fn(|i| {
            let code = ["NUS", "R10", "R20", "R30", "R40", "R50"][i];
            Region::new(std::array::from_fn(|_| {
                if i == 0 {
                    return week(us.next().unwrap());
                }
                let (key, row) = regional.next().unwrap().split_once(',').unwrap();
                assert_eq!(key, code);
                week(row)
            }))
        });
        assert!(us.next().is_none() && regional.next().is_none());
        arrays
    });
    &DATA
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Hash)]
pub(crate) struct Ctrl {
    area: usize,
    i: usize,
    overlay: bool,
    tour: Option<u64>,
}
impl Default for Ctrl {
    fn default() -> Self {
        Self {
            area: 0,
            i: HOME,
            overlay: false,
            tour: None,
        }
    }
}
impl Ctrl {
    pub(super) fn is_3d(self) -> bool {
        true
    }
    pub(super) fn locate(&mut self, index: usize) {
        self.area = index.min(PLACES.len() - 1)
    }
    fn data(self) -> &'static Region {
        &regions()[self.area]
    }
    fn current(self) -> Week {
        self.data().weeks[self.i]
    }
    fn size(self) -> usize {
        if self.overlay { 52 } else { N }
    }
    fn offset(self) -> usize {
        self.i / self.size() * self.size()
    }
    fn at(mut self, tick: u64) -> Self {
        self.i = chart::tour(self.i, N, self.tour, tick, 22);
        self
    }
    pub(super) fn set(&mut self, i: usize, _tick: u64) {
        self.i = i.min(N - 1);
        self.tour = None;
    }
    pub(super) fn action(&mut self, op: WidgetOp, tick: u64) {
        let c = self.at(tick);
        match op {
            WidgetOp::Item(d) => self.set(chart::stepped(c.i, d.into(), N), tick),
            WidgetOp::Tab(d) => self.set(chart::stepped(c.i, isize::from(d) * 4, N), tick),
            WidgetOp::View => {
                *self = Self {
                    overlay: !c.overlay,
                    tour: None,
                    ..c
                }
            }
            WidgetOp::Verb => {
                *self = Self {
                    area: c.area,
                    ..Self::default()
                }
            }
            WidgetOp::Tour => {
                *self = Self {
                    tour: c.tour.is_none().then_some(tick),
                    ..c
                }
            }
            _ => {}
        }
    }
    fn other(self) -> Option<Week> {
        let j = if self.overlay {
            (self.i + 52) % N
        } else {
            self.i.checked_sub(1)?
        };
        Some(self.data().weeks[j])
    }
    fn ratio(self, j: usize) -> f32 {
        self.current().values[j] as f32 / self.data().peak[j] as f32
    }
    fn mode(self) -> &'static str {
        if self.overlay {
            "YEAR OVERLAY"
        } else {
            "104 WEEKS"
        }
    }
}

fn count(n: i32) -> String {
    if n < 1000 {
        n.to_string()
    } else {
        format!("{},{:03}", n / 1000, n % 1000)
    }
}

fn compare(c: Ctrl) -> String {
    let Some(prior) = c.other() else {
        return "First Friday of the archive".to_owned();
    };
    let [rate, stock] = c.current().values;
    format!(
        "vs {}    {:+} thousand BBL/day    {:+} thousand BBL",
        prior.date,
        rate - prior.values[0],
        stock - prior.values[1]
    )
}

fn tank_stage(cam: OrbitCamera, j: usize) -> Stage {
    let y = j as f32 * 0.438;
    Stage::fit(
        -0.24 + cam.yaw_off,
        (0.31 + cam.pitch_off * 0.45).clamp(0.16, 0.72),
        Box3D::new(-1.05, 1.05, 0., 1.85, -1.05, 1.05),
        [0.025, 0.013 + y, 0.213, 0.406 + y],
    )
}

fn ring(s: Stage, height: f32, radius: f32, i: usize) -> Point {
    let (x, z) = (i as f32 * TAU / 48.).sin_cos();
    s.at(radius * x, height, radius * z)
}

fn hoop(f: &mut PixelFb, s: Stage, h: f32, r: f32, ink: chart::Ink, opacity: f32) {
    for i in 0..48 {
        line(f, ring(s, h, r, i), ring(s, h, r, i + 1), ink, opacity);
    }
}

fn tank(f: &mut PixelFb, s: Stage, ratio: f32, ink: chart::Ink) {
    let k = inks();
    const LOW: f32 = 0.14;
    const TOP: f32 = 1.78;
    let level = LOW + ratio * (TOP - LOW);
    hoop(f, s, LOW, 1., ink, 0.6);
    hoop(f, s, 0.06, 1., k.edge, 0.9);
    for j in 0..48 {
        let a = ring(s, level, 0.84, j);
        let b = ring(s, level, 0.84, j + 1);
        let z = ring(s, LOW, 0.84, j);
        let t = ring(s, LOW, 0.84, j + 1);
        if a.0 > b.0 {
            continue;
        }
        let luma = (a.0 - s.at(0., 0., 0.).0) / 0.09;
        let light = (1. - (luma + 0.24).abs() * 1.45).max(0.);
        let body = lerp_rgb(k.bed, ink, 0.43 + 0.45 * light);
        quad(f, [a, b, t, z], body, 0.91);
        line(f, a, z, ink, 0.15 + 0.25 * light);
    }
    for j in 0..24 {
        quad(
            f,
            [
                ring(s, level, 0.84, j),
                ring(s, level, 0.84, j + 1),
                ring(s, level, 0.84, 47 - j),
                ring(s, level, 0.84, 48 - j),
            ],
            ink,
            0.29,
        );
    }
    for i in 0..=4 {
        hoop(
            f,
            s,
            LOW + (TOP - LOW) * i as f32 * 0.25,
            0.92,
            k.edge,
            0.58,
        );
    }
    for i in (0..48).step_by(8) {
        line(
            f,
            ring(s, LOW, 0.92, i),
            ring(s, TOP, 0.92, i),
            k.text,
            0.35,
        );
    }
    hoop(f, s, level, 0.84, k.text, 0.94);
    hoop(f, s, level, 0.71, ink, 0.93);
    hoop(f, s, TOP, 0.92, ink, 0.86);
}

fn history(f: &mut PixelFb, c: Ctrl, j: usize, ink: chart::Ink) {
    let p = RANGES[j];
    let n = c.size();
    let k = inks();
    let u = chart::position(c.i % n, n);
    chart::frame(f, p, if c.overlay { 4 } else { 8 }, 4);
    if c.overlay {
        let other = 52 - c.offset();
        chart::trace(f, p, n, k.dim, 0., |i| {
            Some(c.data().fraction(i + other, j))
        });
    } else {
        line(f, p.pt(0.5, 0.), p.pt(0.5, 1.), k.dim, 0.91);
    }
    chart::trace(f, p, n, ink, 0.18, |i| {
        Some(c.data().fraction(i + c.offset(), j))
    });
    chart::cursor(f, p, u);
    let point = p.pt(u, 1. - c.data().fraction(c.i, j));
    line(f, (p.0, point.1), point, ink, 0.52);
    chart::gem(f, point, ink);
}

fn draw(f: &mut PixelFb, c: Ctrl, tanks: [Stage; 2]) {
    let k = inks();
    for (j, ink) in [k.cool, k.warm].into_iter().enumerate() {
        tank(f, tanks[j], c.ratio(j), ink);
        history(f, c, j, ink);
        let u = j as f32 * 0.5;
        let l = STRIP.pt(u, 0.);
        let r = STRIP.pt(u + 0.49, 1.);
        chart::bar(
            f,
            Pane(l.0, l.1, r.0, r.1),
            if c.i / 52 == j { k.blue } else { k.edge },
            if c.i / 52 == j { 0.46 } else { 0.26 },
        );
    }
}
fn label_axis(b: &mut Buffer, r: Rect, c: Ctrl, j: usize, p: Pane, ink: chart::Ink) {
    let title = [
        "PRODUCTION  /  thousand BBL per day",
        "ENDING STOCKS  /  thousand BBL",
    ][j];
    label(b, r, (p.0, p.1 - 0.077), title, rgb(ink));
    let (low, high) = c.data().axis[j];
    for (a, y) in [(low, p.3 - 0.023), (high, p.1)] {
        label(
            b,
            r,
            (p.0 - 7. / f32::from(r.width), y),
            &format!("{:>6}", count(a)),
            rgb(inks().dim),
        );
    }
    let percent = if r.width < 86 {
        format!("{:.1}% peak", 100. * c.ratio(j))
    } else {
        format!("{:.1}% of peak", 100. * c.ratio(j))
    };
    label(b, r, (0.034, p.3 + 0.026), &percent, rgb(ink));
}
fn labels(b: &mut Buffer, r: Rect, c: Ctrl) {
    let k = inks();
    for (j, ink) in [k.cool, k.warm].into_iter().enumerate() {
        label_axis(b, r, c, j, RANGES[j], ink);
        let name = if c.overlay {
            format!("{}   WK 01-52", 2024 + j)
        } else {
            format!("{}   JAN-DEC", 2024 + j)
        };
        let color = if c.i / 52 == j { k.frost } else { k.text };
        label(
            b,
            r,
            STRIP.pt(
                0.25 + j as f32 * 0.5
                    - (name.len() as f32 * 0.5 / (r.width as f32 * (STRIP.2 - STRIP.0))),
                0.42,
            ),
            &name,
            rgb(color),
        );
    }
}
fn tile_labels(b: &mut Buffer, r: Rect, c: Ctrl) {
    if r.height < 6 {
        return;
    }
    let pal = crate::theme::pal();
    for i in 0..2 {
        let left = STRIP.pt(i as f32 * 0.5, 0.).0;
        let right = STRIP.pt(i as f32 * 0.5 + 0.49, 0.).0;
        let color = if c.i / 52 == i { pal.primary } else { pal.text };
        display::tag(b, r, [left, 0.936, right], ["2024", "2025"][i], color);
        let peak = format!("{:.0}%", c.ratio(i) * 100.);
        let y = RANGES[i].3 + 0.01;
        if r.height >= 12 {
            display::tag(b, r, [0.017, y, 0.23], &peak, pal.muted);
        }
    }
}
fn compact(b: &mut Buffer, r: Rect, c: Ctrl) {
    let w = c.current();
    let [rate, stock] = w.values;
    let title = if r.height == 1 {
        format!("{rate} kBBL/day")
    } else {
        format!("{}  {}  {}", w.date, PLACES[c.area].name, c.mode())
    };
    let area = display::readout(
        b,
        r,
        &[
            &title,
            &format!("{rate} kBBL/day  production"),
            &format!("{} kBBL  ending stocks", count(stock)),
            &compare(c),
            &format!(
                "{} / EIA weekly ethanol / kBBL = thousand barrels",
                c.mode()
            ),
        ],
    );
    let split = if area.height >= 10 {
        area.height / 2
    } else {
        area.height
    };
    for (j, (name, dy, h)) in [
        ("Production", 0, split),
        ("Stocks", split, area.height - split),
    ]
    .into_iter()
    .enumerate()
    {
        let chart = Rect::new(area.x, area.y + dy, area.width, h);
        display::plot(b, chart, name, c.size(), c.i % c.size(), |i| {
            Some(c.data().weeks[c.offset() + i].values[j] as f32)
        });
    }
}
pub(super) fn render(b: &mut Buffer, r: Rect, st: &SceneState) {
    let c = Ctrl::read(st).at(st.tick);
    let Some(plot) = Ctrl::canvas(r, st) else {
        return compact(b, r, c);
    };
    let tanks = [0, 1].map(|j| tank_stage(st.camera, j));
    display::present(b, plot.area, Ctrl::TAG, (c, tanks[0].key()), |f| {
        draw(f, c, tanks)
    });
    if let Some(summary) = plot.summary {
        tile_labels(b, plot.area, c);
        return compact(b, summary, c);
    }
    let w = c.current();
    display::header(
        b,
        r,
        &format!(
            "EIA  /  {}  /  {}  /  {}  {}",
            PLACES[c.area].name,
            w.date,
            c.mode(),
            display::mode(c.tour)
        ),
        &format!(
            "Output  {} thousand BBL/day    Stocks  {} thousand BBL",
            w.values[0],
            count(w.values[1])
        ),
        &compare(c),
    );
    labels(b, plot.area, c);
    display::footer(
        b,
        r,
        if c.overlay {
            "Faint = other year   /   gauges use each two-year peak"
        } else {
            "Week ends Friday   /   gauges use each two-year peak"
        },
    );
}

pub(super) fn pick(hit: display::Hit, st: &SceneState) -> Option<usize> {
    let c = Ctrl::read(st).at(st.tick);
    if let Some((u, _)) = STRIP.hit(hit.point) {
        return Some(usize::from(u >= 0.5) * 52 + c.i % 52);
    }
    let (u, _) = RANGES.into_iter().find_map(|p| p.hit(hit.point))?;
    Some(c.offset() + chart::nearest(u, c.size()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use sgp4::chrono::{NaiveDate, TimeDelta};

    #[test]
    fn six_series_share_all_reported_fridays_and_keep_separate_scales() {
        let start = NaiveDate::from_ymd_opt(2024, 1, 5).unwrap();
        let [us, regions @ ..] = regions();
        assert_eq!(us.weeks[HOME].values, [991, 24270]);
        assert_eq!(us.weeks[N - 1].date, "2025-12-26");
        for (i, week) in us.weeks.iter().enumerate() {
            let day = start + TimeDelta::weeks(i as i64);
            assert_eq!(week.date, day.to_string());
            for j in 0..2 {
                let total = regions.iter().map(|d| d.weeks[i].values[j]).sum::<i32>();
                // EIA rounds each district separately to thousands of barrels.
                assert!((total - week.values[j]).abs() <= 2);
            }
        }
        for (d, region) in regions.iter().enumerate() {
            for (i, w) in region.weeks.iter().enumerate() {
                assert_eq!(w.date, us.weeks[i].date);
                let c = Ctrl {
                    area: d + 1,
                    i,
                    ..Ctrl::default()
                };
                for j in 0..2 {
                    assert!((0.0..=1.0).contains(&region.fraction(i, j)));
                    assert!((0.0..=1.0).contains(&c.ratio(j)));
                }
            }
        }
    }

    #[test]
    fn paired_fridays_are_52_weeks_apart_and_manual_actions_stop_time() {
        let mut c = Ctrl::default();
        c.locate(3);
        c.set(0, 0);
        assert!(c.other().is_none());
        c.action(WidgetOp::Tour, 10);
        c.action(WidgetOp::View, 32);
        assert_eq!(c.i, 1);
        assert!(c.tour.is_none());
        assert_eq!(c.other().unwrap().date, "2025-01-10");
        c.set(53, 33);
        assert_eq!(c.other().unwrap().date, "2024-01-12");
        c.action(WidgetOp::Verb, 34);
        assert_eq!(c.current().values, [21, 3898]);
        assert_eq!(c.area, 3);
        assert!(!c.overlay);
    }

    #[test]
    fn cursor_and_week_picks_agree_in_both_views() {
        for overlay in [false, true] {
            for i in 0..N {
                let c = Ctrl {
                    i,
                    overlay,
                    ..Ctrl::default()
                };
                let u = chart::position(i % c.size(), c.size());
                assert_eq!(c.offset() + chart::nearest(u, c.size()), i);
            }
        }
    }
}
