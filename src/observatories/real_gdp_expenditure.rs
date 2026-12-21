//! One BEA vintage. Never add a parent to its children, negate imports
//! twice, or derive total inventories from the separately rounded parts.
use super::{
    comparison as chart,
    display::{self, Pane, Point, Stage, inks, label, line, rgb},
};
use crate::{
    holo::{fb::PixelFb, stage25d::Box3D},
    input::OrbitCamera,
    keymap::WidgetOp,
    scenes::SceneState,
};
use ratatui::{buffer::Buffer, layout::Rect};
use std::sync::LazyLock;

pub(super) const BANDS: (u16, u16) = (3, 1);
pub(super) const KEYS: crate::keymap::WidgetKeys =
    super::keys("Row", "Qtr", "Detail", "Latest", None);
pub(super) const SOURCES: &[&str] = &[
    "US Bureau of Economic Analysis / 2025 Q1 third estimate",
    "https://www.bea.gov/sites/default/files/2025-06/gdp1q25-3rd.pdf#page=8",
    "Table 2 of the June 26, 2025 release / 2021 Q2 through 2025 Q1",
    "Real GDP is a seasonally adjusted annual growth rate (percent).",
    "Contributions are percentage points. Imports already carry their contribution sign.",
    "Total private inventories use line 40. Farm and nonfarm are lines 41 and 42.",
    "The published components are rounded independently and may not sum exactly.",
];

const N: usize = 16;
const TOTAL: [(usize, &str); 4] = [
    (1, "Consumption"),
    (4, "Investment"),
    (7, "Net exports"),
    (10, "Government"),
];
const DETAIL: [(usize, &str); 8] = [
    (2, "Goods"),
    (3, "Services"),
    (5, "Fixed investment"),
    (6, "Inventories"),
    (8, "Exports"),
    (9, "Imports"),
    (11, "Federal"),
    (12, "State & local"),
];
const PLOT: Pane = Pane(0.238, 0.075, 0.793, 0.632);
const TIMELINE: Pane = Pane(0.058, 0.686, 0.937, 0.932);
const MID: f32 = (PLOT.0 + PLOT.2) * 0.5;

#[derive(Clone, Copy, Debug)]
struct Quarter {
    date: &'static str,
    values: [f32; 15],
}
fn archive() -> &'static [Quarter; N] {
    static DATA: LazyLock<[Quarter; N]> = LazyLock::new(|| {
        let mut data = archive_labels!("rd6_rebuilt/real_gdp_expenditure.csv")
            .lines()
            .skip(1);
        let all = std::array::from_fn(|_| {
            let mut fields = data.next().unwrap().split(',');
            let date = fields.next().unwrap();
            let values = std::array::from_fn(|_| fields.next().unwrap().parse().unwrap());
            assert!(fields.next().is_none());
            Quarter { date, values }
        });
        assert!(data.next().is_none());
        all
    });
    &DATA
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) enum Pick {
    Quarter(usize),
    Row(usize),
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Hash)]
pub(crate) struct Ctrl {
    quarter: usize,
    row: usize,
    detail: bool,
    tour: Option<u64>,
}
impl Default for Ctrl {
    fn default() -> Self {
        Self {
            quarter: N - 1,
            row: 2,
            detail: false,
            tour: None,
        }
    }
}
impl Ctrl {
    pub(super) fn is_3d(self) -> bool {
        true
    }
    fn rows(self) -> &'static [(usize, &'static str)] {
        if self.detail { &DETAIL } else { &TOTAL }
    }
    fn at(mut self, tick: u64) -> Self {
        self.quarter = chart::tour(self.quarter, N, self.tour, tick, 50);
        self
    }
    pub(super) fn set(&mut self, pick: Pick, tick: u64) {
        *self = self.at(tick);
        self.tour = None;
        match pick {
            Pick::Quarter(q) => self.quarter = q.min(N - 1),
            Pick::Row(i) => self.row = i.min(self.rows().len() - 1),
        }
    }
    pub(super) fn action(&mut self, op: WidgetOp, tick: u64) {
        let c = self.at(tick);
        match op {
            WidgetOp::Tab(d) => self.set(
                Pick::Row(chart::stepped(c.row, d.into(), c.rows().len())),
                tick,
            ),
            WidgetOp::Item(d) => {
                self.set(Pick::Quarter(chart::stepped(c.quarter, d.into(), N)), tick)
            }
            WidgetOp::View => {
                let row = if c.detail { c.row / 2 } else { c.row * 2 };
                *self = Self {
                    row,
                    detail: !c.detail,
                    tour: None,
                    ..c
                };
            }
            WidgetOp::Verb => *self = Self::default(),
            WidgetOp::Tour => {
                *self = Self {
                    tour: c.tour.is_none().then_some(tick),
                    ..c
                }
            }
            _ => {}
        }
    }
    fn current(self) -> Quarter {
        archive()[self.quarter]
    }
    fn prior(self) -> Option<Quarter> {
        self.quarter.checked_sub(1).map(|q| archive()[q])
    }
    fn mode(self) -> &'static str {
        if self.detail { "DETAIL" } else { "TOTALS" }
    }
    fn range(self) -> f32 {
        let peak = self
            .rows()
            .iter()
            .flat_map(|&(j, _)| {
                [
                    self.current().values[j],
                    self.prior().map_or(0., |v| v.values[j]),
                ]
            })
            .map(f32::abs)
            .fold(0., f32::max);
        [1., 2., 3., 5., 8., 10.]
            .into_iter()
            .find(|&v| peak <= v)
            .unwrap_or(peak.ceil())
    }
    fn selected(self) -> String {
        let (i, name) = self.rows()[self.row];
        let value = self.current().values[i];
        let then = self.prior().map_or_else(
            || "first quarter".to_owned(),
            |p| format!("previous {:+.2} pp", p.values[i]),
        );
        format!("{name}    {value:+.2} pp    /    {then}")
    }
    fn growth(self) -> String {
        let q = self.current();
        let then = self.prior().map_or_else(
            || "first quarter in archive".to_owned(),
            |p| format!("{}  {:+.1}%", p.date, p.values[0]),
        );
        format!(
            "{}  {:+.1}%  /  {then}  /  annualized real growth",
            q.date, q.values[0]
        )
    }
    fn note(self, plot: bool) -> String {
        let (j, _) = self.rows()[self.row];
        if matches!(j, 4 | 6) {
            let q = self.current().values;
            return format!(
                "Inventories  {:+.2} pp  /  farm {:+.2}  /  nonfarm {:+.2}",
                q[6], q[13], q[14]
            );
        }
        if plot {
            "pp = percentage points  /  thin = prior  /  columns = GDP %".into()
        } else {
            "BEA / June 26, 2025 release".into()
        }
    }
}

fn row_point(c: Ctrl, i: usize, v: f32) -> f32 {
    PLOT.pt(0., (i as f32 + v) / c.rows().len() as f32).1
}
fn bar_range(c: Ctrl, i: usize, v: f32, limit: f32, previous: bool) -> Pane {
    let x = MID + v / limit * (PLOT.2 - MID);
    let (t, b) = if previous {
        (0.12, 0.30)
    } else {
        (0.397, 0.854)
    };
    Pane(
        MID.min(x),
        row_point(c, i, t),
        MID.max(x),
        row_point(c, i, b),
    )
}
fn contributions(f: &mut PixelFb, c: Ctrl) {
    let k = inks();
    let rows = c.rows();
    let range = c.range();
    chart::frame(f, PLOT, 8, rows.len());
    let y0 = row_point(c, c.row, 0.);
    let y1 = row_point(c, c.row, 1.);
    Pane(0.009, y0, 0.993, y1).fill(f, k.blue, 0.14);
    line(f, (0.012, y0), (0.012, y1), k.primary, 0.94);
    for (i, &(j, _)) in rows.iter().enumerate() {
        if let Some(q) = c.prior() {
            let p = bar_range(c, i, q.values[j], range, true);
            chart::bar(f, p, k.dim, 0.88);
        }
        let v = c.current().values[j];
        let p = bar_range(c, i, v, range, false);
        let ink = if v >= 0. { k.cool } else { k.warm };
        chart::bar(f, p, ink, if c.row == i { 1. } else { 0.79 });
        if c.row == i {
            let x = if v < 0. { p.0 } else { p.2 };
            chart::gem(f, (x, (p.1 + p.3) / 2.), ink);
        }
    }
    line(f, (MID, PLOT.1), (MID, PLOT.3), k.text, 0.88);
}
fn stage(cam: OrbitCamera) -> Stage {
    Stage::fit(
        (-0.065 + cam.yaw_off * 0.36).clamp(-0.52, 0.52),
        (0.309 + cam.pitch_off * 0.46).clamp(0.16, 0.63),
        Box3D::new(0., 16., -1.5, 8., -0.65, 0.65),
        [TIMELINE.0, TIMELINE.1, TIMELINE.2, TIMELINE.3],
    )
}
fn columns(f: &mut PixelFb, c: Ctrl, s: Stage) {
    let k = inks();
    for h in [0., 4., 8.] {
        line(f, s.at(0., h, 0.), s.at(16., h, 0.), k.edge, 0.63);
    }
    for (i, q) in archive().iter().enumerate() {
        let x = i as f32;
        let v = q.values[0];
        let ink = if v < 0. { k.warm } else { k.cool };
        let ink = if c.quarter == i {
            ink
        } else {
            crate::holo::stage25d::lerp_rgb(ink, k.blue, 0.47)
        };
        let block = Box3D::new(x + 0.115, x + 0.885, v.min(0.), v.max(0.), -0.58, 0.58);
        s.prism(f, block, ink, c.quarter == i);
    }
    line(f, s.at(0., 0., 0.61), s.at(16., 0., 0.61), k.dim, 0.92);
    let x = c.quarter as f32 + 0.5;
    let h = c.current().values[0];
    chart::gem(f, s.at(x, h, 0.), if h < 0. { k.warm } else { k.cool });
}
fn draw(f: &mut PixelFb, c: Ctrl, s: Stage) {
    contributions(f, c);
    columns(f, c, s);
}
fn axis(b: &mut Buffer, r: Rect, c: Ctrl, s: Stage) {
    let k = inks();
    let limit = c.range();
    for (x, text) in [
        (0.023, "CONTRIBUTION".into()),
        (PLOT.0, format!("-{limit} pp")),
        (MID, "0".into()),
        (PLOT.2 - 0.069, format!("+{limit} pp")),
        (0.815, "PREV".into()),
        (0.908, "NOW".into()),
    ] {
        label(b, r, (x, 0.), &text, rgb(k.dim));
    }
    for i in [0, 3, 7, 11, 15] {
        let x = s.at(i as f32 + 0.5, 0., 0.).0;
        let width = 7. / r.width as f32;
        label(
            b,
            r,
            ((x - width * 0.5).clamp(0., 1. - width), 0.96),
            archive()[i].date,
            rgb(k.dim),
        );
    }
}
fn labels(b: &mut Buffer, r: Rect, c: Ctrl, s: Stage) {
    let k = inks();
    axis(b, r, c, s);
    for (i, &(j, name)) in c.rows().iter().enumerate() {
        let y = row_point(c, i, 0.50);
        let value = c.current().values[j];
        let prior = c
            .prior()
            .map_or_else(|| "  ---".into(), |q| format!("{:+.2}", q.values[j]));
        let active = if i == c.row { k.primary } else { k.text };
        let name = if j == 5 && r.width < 80 {
            "Fixed inv."
        } else {
            name
        };
        label(b, r, (0.025, y), name, rgb(active));
        label(b, r, (0.815, y), &prior, rgb(k.dim));
        label(
            b,
            r,
            (0.908, y),
            &format!("{value:+.2}"),
            rgb(if value < 0. { k.warm } else { k.cool }),
        );
    }
}

fn tile_labels(b: &mut Buffer, r: Rect, c: Ctrl) {
    const SHORT: [&str; 13] = [
        "",
        "Spend",
        "Goods",
        "Services",
        "Invest",
        "Fixed",
        "Inventory",
        "Trade",
        "Exports",
        "Imports",
        "Govt",
        "Federal",
        "Local",
    ];
    let pal = crate::theme::pal();
    if r.height < if c.detail { 15 } else { 8 } {
        return;
    }
    for (i, &(j, _)) in c.rows().iter().enumerate() {
        let y = row_point(c, i, 0.50);
        let ink = if c.row == i { pal.primary } else { pal.text };
        display::tag(b, r, [0.005, y, 0.23], SHORT[j], ink);
        let v = c.current().values[j];
        display::tag(
            b,
            r,
            [0.799, y, 1.],
            &format!("{v:+.2}"),
            if v < 0. { pal.warn } else { pal.secondary },
        );
    }
    if r.height >= 12 {
        display::tag(b, r, [0.02, 0.95, 0.35], "2021 Q2", pal.muted);
        display::tag(b, r, [0.68, 0.95, 0.99], "2025 Q1", pal.muted);
    }
}

fn compact(b: &mut Buffer, r: Rect, c: Ctrl) {
    let q = c.current();
    let prev = c.prior().map_or_else(
        || "First quarter".to_owned(),
        |p| format!("{}  {:+.1}%  previous", p.date, p.values[0]),
    );
    let area = display::readout(
        b,
        r,
        &[
            &format!("{}  {:+.1}%  GDP  {}", q.date, q.values[0], c.mode()),
            &c.selected(),
            &prev,
            "Real growth at annual rates / contributions in percentage points",
            &c.note(false),
        ],
    );
    let n = c.rows().len();
    let take = if area.height >= n as u16 { n as u16 } else { 0 };
    for (i, &(j, name)) in c.rows().iter().take(take as usize).enumerate() {
        let ink = if i == c.row {
            crate::theme::pal().primary
        } else {
            crate::theme::pal().text
        };
        let text = format!("{name:<18} {:+.2} pp", q.values[j]);
        crate::theme::write(
            b,
            crate::theme::row(area, i as u16),
            &text,
            crate::theme::fg(ink),
        );
    }
    let plot = Rect::new(area.x, area.y + take, area.width, area.height - take);
    display::plot(b, plot, "GDP %", N, c.quarter, |i| {
        Some(archive()[i].values[0])
    });
}
pub(super) fn render(b: &mut Buffer, r: Rect, st: &SceneState) {
    let c = Ctrl::read(st).at(st.tick);
    let Some(plot) = Ctrl::canvas(r, st) else {
        return compact(b, r, c);
    };
    let s = stage(st.camera);
    display::present(b, plot.area, Ctrl::TAG, (c, s.key()), |f| draw(f, c, s));
    if let Some(summary) = plot.summary {
        tile_labels(b, plot.area, c);
        return compact(b, summary, c);
    }
    display::header(
        b,
        r,
        &format!(
            "US real GDP  /  {}  /  BEA 26 JUN 2025  /  {}",
            c.mode(),
            display::mode(c.tour)
        ),
        &c.growth(),
        &c.selected(),
    );
    labels(b, plot.area, c, s);
    display::footer(b, r, &c.note(true));
}

fn quarter_at(s: Stage, point: Point) -> usize {
    // Locate the centre of the column on the baseline. The depth of each
    // column is identical. Its height must not shift a horizontal pick.
    let l = s.at(0., 0., 0.).0;
    let r = s.at(N as f32, 0., 0.).0;
    (((point.0 - l) / (r - l) * N as f32) as usize).min(N - 1)
}
pub(super) fn pick(hit: display::Hit, st: &SceneState) -> Option<Pick> {
    let c = Ctrl::read(st).at(st.tick);
    if (PLOT.1..PLOT.3).contains(&hit.point.1) {
        let v = (hit.point.1 - PLOT.1) / (PLOT.3 - PLOT.1);
        return Some(Pick::Row((v * c.rows().len() as f32) as usize));
    }
    (hit.point.1 >= TIMELINE.1).then(|| Pick::Quarter(quarter_at(stage(st.camera), hit.point)))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn table_two_keeps_line_forty_and_both_rounded_parts() {
        let v = archive()[N - 1].values;
        assert_eq!((v[0], v[7]), (-0.5, -4.61));
        assert_eq!((v[6], v[13], v[14]), (2.59, -0.07, 2.67));
        for (i, q) in archive().iter().enumerate() {
            assert_eq!(
                q.date,
                format!("{}-Q{}", 2021 + (i + 1) / 4, (i + 1) % 4 + 1)
            );
            let row = q.values;
            let headline = TOTAL.iter().map(|&(j, _)| row[j]).sum::<f32>();
            assert!((row[0] - headline).abs() <= 0.051, "{}", q.date);
            for (a, b, c) in [(1, 2, 3), (4, 5, 6), (6, 13, 14), (7, 8, 9), (10, 11, 12)] {
                assert!(
                    (row[a] - row[b] - row[c]).abs() <= 0.011,
                    "{} line {a}",
                    q.date
                );
            }
        }
    }

    #[test]
    fn every_quarter_is_reachable_and_the_first_does_not_invent_a_prior() {
        let mut c = Ctrl::default();
        assert_eq!(c.prior().unwrap().values[0], 2.4);
        c.action(WidgetOp::Tour, 10);
        c.action(WidgetOp::View, 60);
        assert!(c.tour.is_none());
        assert_eq!(c.current().date, "2021-Q2");
        assert!(c.prior().is_none());
        assert_eq!(c.rows()[c.row].1, "Exports");
        c.action(WidgetOp::Tab(1), 61);
        assert_eq!(c.rows()[c.row].1, "Imports");
        c.action(WidgetOp::View, 62);
        assert_eq!(c.rows()[c.row].1, "Net exports");
        c.action(WidgetOp::Verb, 63);
        assert_eq!(c, Ctrl::default());
    }
    #[test]
    fn projection_keeps_signed_bars_and_quarter_picks_within_bounds() {
        for (quarter, q) in archive().iter().enumerate() {
            let x = quarter as f32 + 0.5;
            for yaw_off in [-1., 0., 1.] {
                let s = stage(OrbitCamera {
                    yaw_off,
                    ..Default::default()
                });
                let p = s.at(x, q.values[0], 0.);
                assert!(TIMELINE.hit(p).is_some());
                assert_eq!(quarter_at(s, p), quarter);
            }
            for detail in [false, true] {
                let c = Ctrl {
                    quarter,
                    detail,
                    ..Ctrl::default()
                };
                for (i, &(j, _)) in c.rows().iter().enumerate() {
                    let v = q.values[j];
                    let p = bar_range(c, i, v, c.range(), false);
                    assert!(p.0 >= PLOT.0 - 1e-6 && p.2 <= PLOT.2 + 1e-6);
                    assert_eq!(if v >= 0. { p.0 } else { p.2 }, MID);
                }
            }
        }
    }
}
