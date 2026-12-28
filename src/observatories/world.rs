//! WDI observations have country coverage, not point coordinates. The
//! projection uses separate geography for selection and navigation only.
pub(super) mod globe;
use super::{
    comparison as chart,
    display::{self, Hit, Pane, inks, line, tag},
    history::{Sample, Scale, Series, cycle},
};
use crate::{
    asset_codec::inflate_zlib,
    holo::{fb::PixelFb, grid::Plot},
    keymap::WidgetOp,
    places::Place,
    scenes::SceneState,
    theme,
};
use ratatui::{buffer::Buffer, layout::Rect};
use std::sync::LazyLock;

pub(super) const KEYS: crate::keymap::WidgetKeys =
    super::keys("Metric", "Year", "Map", "Latest", Some("Place"));
const CREDIT: &str = "World Bank / World Development Indicators / CC BY 4.0";
const COVERAGE: &str = "Annual archive, 1990-2025 where reported. World is the WDI aggregate. Median uses reporting economies only.";
const COLOR_KEY: &str = "Color runs from low to high rank within this year's reporting economies. Ties share a rank. Slate means no report.";
const MAP: &str = "Natural Earth 1:50m, public domain. Label points locate economies. Boundaries are approximate.";
const START: usize = 1990;
const YEARS: usize = 36;
const WORLD: usize = ECONOMIES.len();

#[derive(Clone, Copy)]
struct Economy {
    place: Place,
    lat: f32,
    lon: f32,
}
macro_rules! economy {
    ($code:literal,$name:literal,$region:literal,$alias:literal,$lat:expr,$lon:expr) => {
        Economy {
            place: Place::new(
                $code,
                $name,
                $region,
                "World Bank / annual indicators",
                concat!("https://data.worldbank.org/country/", $code),
            )
            .aliases($alias),
            lat: $lat,
            lon: $lon,
        }
    };
}
const fn places<const N: usize>(indices: [usize; N]) -> [Place; N] {
    let mut out = [ECONOMIES[0].place; N];
    let mut i = 0;
    while i < N {
        out[i] = ECONOMIES[indices[i]].place;
        i += 1;
    }
    out
}
#[derive(Clone, Copy)]
struct Metric {
    label: &'static str,
    short: &'static str,
    unit: &'static str,
    signed: bool,
    offset: usize,
}
#[derive(Clone, Copy)]
pub(super) struct Group {
    pub places: &'static [Place],
    pub sources: &'static [&'static str],
    provider: &'static str,
    sites: &'static [usize],
    metrics: &'static [Metric],
}

include!(concat!(env!("WORLDDATA_FIXTURES_DIR"), "/atlas/world.inc"));

const fn external_places<const N: usize>(
    indices: [usize; N],
    label: &'static str,
    url: &'static str,
) -> [Place; N] {
    let mut out = places(indices);
    let mut i = 0;
    while i < N {
        out[i].detail = label;
        out[i].url = url;
        i += 1;
    }
    out
}
include!(concat!(
    env!("WORLDDATA_FIXTURES_DIR"),
    "/observations/economic.inc"
));

include!(concat!(
    env!("WORLDDATA_FIXTURES_DIR"),
    "/observations/indicators.inc"
));

include!(concat!(
    env!("WORLDDATA_FIXTURES_DIR"),
    "/observations/prices.inc"
));

include!(concat!(
    env!("WORLDDATA_FIXTURES_DIR"),
    "/observations/pulse-world.inc"
));

include!(concat!(
    env!("WORLDDATA_FIXTURES_DIR"),
    "/observations/currents-world.inc"
));

static FLAGS: LazyLock<Vec<u8>> = LazyLock::new(|| {
    let mut flags = inflate_zlib(include_bytes!(concat!(
        env!("WORLDDATA_FIXTURES_DIR"),
        "/observations/flags.z"
    )));
    flags.extend(inflate_zlib(include_bytes!(concat!(
        env!("WORLDDATA_FIXTURES_DIR"),
        "/observations/indicators-flags.z"
    ))));
    flags.extend(inflate_zlib(include_bytes!(concat!(
        env!("WORLDDATA_FIXTURES_DIR"),
        "/observations/prices-flags.z"
    ))));
    flags.extend(inflate_zlib(include_bytes!(concat!(
        env!("WORLDDATA_FIXTURES_DIR"),
        "/observations/pulse-world-flags.z"
    ))));
    flags.extend(inflate_zlib(include_bytes!(concat!(
        env!("WORLDDATA_FIXTURES_DIR"),
        "/observations/currents-world-flags.z"
    ))));
    flags
});
static VALUES: LazyLock<Vec<f64>> = LazyLock::new(|| {
    let mut data = inflate_zlib(include_bytes!(concat!(
        env!("WORLDDATA_FIXTURES_DIR"),
        "/atlas/annual.z"
    )));
    data.extend(inflate_zlib(include_bytes!(concat!(
        env!("WORLDDATA_FIXTURES_DIR"),
        "/observations/economic.z"
    ))));
    data.extend(inflate_zlib(include_bytes!(concat!(
        env!("WORLDDATA_FIXTURES_DIR"),
        "/observations/indicators.z"
    ))));
    data.extend(inflate_zlib(include_bytes!(concat!(
        env!("WORLDDATA_FIXTURES_DIR"),
        "/observations/prices.z"
    ))));
    data.extend(inflate_zlib(include_bytes!(concat!(
        env!("WORLDDATA_FIXTURES_DIR"),
        "/observations/pulse-world.z"
    ))));
    data.extend(inflate_zlib(include_bytes!(concat!(
        env!("WORLDDATA_FIXTURES_DIR"),
        "/observations/currents-world.z"
    ))));
    let (rows, tail) = data.as_chunks::<8>();
    assert!(tail.is_empty());
    rows.iter().copied().map(f64::from_le_bytes).collect()
});
impl Metric {
    fn value(self, site: usize, year: usize) -> Option<f64> {
        let v = VALUES[self.offset + site * YEARS + year];
        v.is_finite().then_some(v)
    }
    fn flag(self, site: usize, year: usize) -> &'static str {
        let index = self.offset + site * YEARS + year;
        let flag = index
            .checked_sub(VALUES.len() - FLAGS.len())
            .and_then(|i| FLAGS.get(i));
        match flag {
            Some(b'A') => "official",
            Some(b'E') => "estimated",
            Some(b'I') => "imputed",
            Some(b'X') => "external",
            _ => "",
        }
    }
    fn latest(self, site: usize) -> Option<usize> {
        (0..YEARS).rev().find(|&y| self.value(site, y).is_some())
    }
    fn history(self, site: usize) -> [Option<Sample>; YEARS] {
        std::array::from_fn(|y| self.value(site, y).map(|v| Sample::exact(v as f32)))
    }
}

#[derive(Clone, Copy, Default, Debug, PartialEq, Eq, Hash)]
pub(crate) struct State {
    home: Option<usize>,
    site: usize,
    metric: usize,
    year: Option<usize>,
    pub flat: bool,
    pub(super) tour: Option<u64>,
}

impl State {
    pub(super) fn place(self) -> usize {
        self.site
    }
    pub(super) fn retarget(&mut self, g: Group, index: usize) {
        let site = index.min(g.sites.len() - 1);
        self.home = Some(site);
        self.site = site;
        self.tour = None;
    }
    pub(super) fn locate(&mut self, g: Group, index: usize) {
        let site = index.min(g.sites.len() - 1);
        if self.home == Some(site) {
            return;
        }
        self.home = Some(site);
        self.site = site;
        self.year = None;
        self.metric = g
            .metrics
            .iter()
            .position(|m| m.latest(g.sites[site]).is_some())
            .unwrap_or(0);
    }
    fn at(self, g: Group, tick: u64) -> usize {
        let year = self
            .year
            .or_else(|| g.metrics[self.metric].latest(g.sites[self.site]))
            .unwrap_or(YEARS - 1);
        chart::tour(year, YEARS, self.tour, tick, 36)
    }
    pub(super) fn action(&mut self, g: Group, op: WidgetOp, tick: u64) {
        let current = self.at(g, tick);
        if self.tour.take().is_some() {
            self.year = Some(current);
        } else if op == WidgetOp::Tour {
            self.tour = Some(tick);
        }
        match op {
            WidgetOp::Item(d) => self.year = Some(chart::stepped(current, d.into(), YEARS)),
            WidgetOp::Tab(d) => self.metric = cycle(self.metric, d, g.metrics.len()),
            WidgetOp::Zoom(d) => self.site = cycle(self.site, d, g.sites.len()),
            WidgetOp::View => self.flat = !self.flat,
            WidgetOp::Verb => self.year = None,
            _ => {}
        }
    }

    pub(super) fn pick(mut self, g: Group, hit: Hit, st: &SceneState) -> Option<Self> {
        let v = View::new(g, self, st.tick);
        let layout = Layout::new(hit.area);
        self.tour = None;
        self.year = Some(v.year);
        if let Some((u, _)) = layout.plot.hit(hit.point) {
            self.year = Some(chart::nearest(u, YEARS));
        } else if let Some(i) = layout.row_at(hit.point) {
            if self.flat {
                self.site = v.peers(layout.rows).get(i)?.site;
            } else {
                self.metric = v.related(i);
                if v.state.tour.is_none() {
                    self.year = v.state.year;
                }
            }
        } else {
            let id = globe::Projection::new(hit.area, st.camera, &v).pick(hit.point)?;
            self.site = g.sites.iter().position(|&s| s == id)?;
        }
        Some(self)
    }
    pub(super) fn render(
        self,
        g: Group,
        b: &mut Buffer,
        r: Rect,
        st: &SceneState,
        plot: Option<Plot>,
        key: u16,
    ) {
        let v = View::new(g, self, st.tick);
        let Some(plot) = plot else {
            return v.compact(b, r);
        };
        let layout = Layout::new(plot.area);
        let projection = globe::Projection::new(plot.area, st.camera, &v);
        display::present(b, plot.area, key, (self, v.year, projection.key()), |f| {
            projection.draw(f, &v);
            layout.draw(f, &v);
        });
        projection.map_labels(b, plot.area, &v);
        layout.labels(b, plot.area, &v);
        if let Some(summary) = plot.summary {
            return v.compact(b, summary);
        }
        let [title, value, context] = v.lines(false);
        display::header(b, r, &title, &value, &context);
        display::footer(
            b,
            r,
            if self.flat {
                "Color = annual rank   |   Bars = values from zero   |   Slate = no data"
            } else {
                "Color = annual rank   |   Slate = no data   |   Independent chart scales"
            },
        );
    }
}

#[derive(Clone, Copy)]
struct Peer {
    site: usize,
    value: f64,
    rank: usize,
}
struct View {
    group: Group,
    state: State,
    metric: Metric,
    year: usize,
    id: usize,
    ranking: Vec<Peer>,
}
impl View {
    fn new(g: Group, s: State, tick: u64) -> Self {
        let m = g.metrics[s.metric];
        let year = s.at(g, tick);
        let mut ranking: Vec<_> = g
            .sites
            .iter()
            .enumerate()
            .filter_map(|(site, &id)| {
                m.value(id, year).map(|value| Peer {
                    site,
                    value,
                    rank: 0,
                })
            })
            .collect();
        ranking.sort_by(|a, b| b.value.total_cmp(&a.value));
        for i in 0..ranking.len() {
            ranking[i].rank = if i > 0 && ranking[i - 1].value == ranking[i].value {
                ranking[i - 1].rank
            } else {
                i + 1
            };
        }
        Self {
            group: g,
            state: s,
            metric: m,
            year,
            id: g.sites[s.site],
            ranking,
        }
    }
    fn position(&self) -> Option<usize> {
        self.ranking.iter().position(|p| p.site == self.state.site)
    }
    fn peers(&self, count: usize) -> &[Peer] {
        let start = self
            .position()
            .unwrap_or(0)
            .saturating_sub(count / 2)
            .min(self.ranking.len().saturating_sub(count));
        &self.ranking[start..(start + count).min(self.ranking.len())]
    }
    fn fraction(&self, peer: Peer) -> f32 {
        1. - (peer.rank - 1) as f32 / self.ranking.len().saturating_sub(1).max(1) as f32
    }
    fn related(&self, row: usize) -> usize {
        (self.state.metric + row + 1) % self.group.metrics.len()
    }
    fn reference(&self) -> String {
        if let Some(total) = self.metric.value(WORLD, self.year) {
            return format!("World {}", number(Some(total)));
        }
        let peers = &self.ranking;
        let n = peers.len();
        if n == 0 {
            return "No reports".into();
        }
        let v = (peers[n / 2].value + peers[(n - 1) / 2].value) * 0.5;
        format!("Median {}", number(Some(v)))
    }
    fn lines(&self, small: bool) -> [String; 3] {
        let place = self.group.places[self.state.site];
        let m = self.metric;
        let year = self.year + START;
        let name = place.name;
        let mode = if self.state.flat { "MAP" } else { "GLOBE" };
        let status = if self.state.tour.is_some() {
            "TOUR"
        } else if self.state.year.is_some() {
            "FIXED"
        } else {
            "LATEST"
        };
        let value = m.value(self.id, self.year);
        let rank = self
            .position()
            .map(|i| format!("#{} / {}", self.ranking[i].rank, self.ranking.len()))
            .unwrap_or_else(|| "N/A".into());
        let reference = self.reference();
        let flag = m.flag(self.id, self.year);
        let source = self.group.provider;
        if small {
            return [
                format!("{year}  {name}  {mode}  {source} {flag}"),
                format!("{} {}  {}", number(value), m.unit, m.label),
                format!("{rank}  {reference}"),
            ];
        }
        let previous = self.year.checked_sub(1).and_then(|y| m.value(self.id, y));
        let note = if value.is_some() {
            format!("Prior year {}", number(previous))
        } else if let Some(y) = m.latest(self.id) {
            format!("Last report {}  [F]", y + START)
        } else {
            "No series here".into()
        };
        [
            format!("{year}   {name}  /  {mode}   {status}  /  {source} {flag}"),
            format!(
                "{}   {} {}    [{}/{}]",
                m.label,
                number(value),
                m.unit,
                self.state.metric + 1,
                self.group.metrics.len()
            ),
            format!("Rank {rank}   |   {note}   |   {reference} {}", m.unit),
        ]
    }
    fn compact(&self, b: &mut Buffer, r: Rect) {
        let [a, d, c] = self.lines(r.height <= 3);
        let area = display::readout(b, r, &[&a, &d, &c]);
        display::plot(b, area, "1990-2025", YEARS, self.year, |y| {
            self.metric.value(self.id, y).map(|v| v as f32)
        });
    }
}

fn number(value: Option<f64>) -> String {
    let Some(v) = value else {
        return "N/A".into();
    };
    for (limit, suffix) in [(1e12, "T"), (1e9, "B"), (1e6, "M"), (1e4, "k")] {
        if v.abs() >= limit {
            let scale = if suffix == "k" { 1e3 } else { limit };
            return format!("{:.2}{}", v / scale, suffix);
        }
    }
    if v.fract() == 0. {
        format!("{v:.0}")
    } else if v.abs() < 0.01 {
        format!("{v:.1e}")
    } else {
        format!("{v:.2}")
    }
}

struct Layout {
    plot: Pane,
    rows: usize,
    wide: bool,
    narrow: bool,
}
impl Layout {
    fn new(r: Rect) -> Self {
        let rows = match r.height {
            _ if r.width < 36 => 0,
            0..=7 => 0,
            8..=13 => 2,
            14..=21 => 3,
            _ => 5,
        };
        let plot = if rows == 0 {
            Pane(0.55, 0.1, 0.974, 0.91)
        } else {
            Pane(0.55, 0.104, 0.974, 0.464)
        };
        Self {
            plot,
            rows,
            wide: r.width >= 110,
            narrow: r.width < 68,
        }
    }
    fn row(&self, i: usize) -> Pane {
        let h = 0.398 / self.rows as f32;
        let t = 0.592 + i as f32 * h;
        Pane(0.54, t, 0.98, t + h)
    }
    fn row_at(&self, p: display::Point) -> Option<usize> {
        (0..self.rows).find(|&i| self.row(i).hit(p).is_some())
    }
    fn spark(&self, i: usize) -> Pane {
        let p = self.row(i);
        if self.narrow {
            return Pane(0.763, p.pt(0., 0.15).1, 0.965, p.pt(0., 0.83).1);
        }
        let start = if self.wide { 0.711 } else { 0.72 };
        Pane(start, p.pt(0., 0.13).1, 0.854, p.pt(0., 0.85).1)
    }
    fn draw(&self, f: &mut PixelFb, v: &View) {
        let k = inks();
        line(f, (0.516, 0.041), (0.516, 0.96), k.edge, 0.78);
        let values = v.metric.history(v.id);
        if v.metric.signed
            && let Some(scale) = Scale::of(values.iter().flatten().copied())
        {
            self.changes(f, &values, scale, v.year);
        } else if let Some(scale) = Scale::of(values.iter().flatten().copied()) {
            Series {
                values: &values,
                selected: v.year,
                ink: k.primary,
            }
            .draw(f, self.plot, scale, true);
        } else {
            chart::frame(f, self.plot, 6, 4);
            chart::cursor(f, self.plot, chart::position(v.year, YEARS));
        }
        if v.state.flat {
            self.draw_peers(f, v);
        } else {
            self.draw_related(f, v);
        }
    }
    // Rates have a natural zero. Keep contractions below the axis even
    // when the preceding year's level is absent from the extract.
    fn changes(&self, f: &mut PixelFb, values: &[Option<Sample>], mut scale: Scale, year: usize) {
        let k = inks();
        let p = self.plot;
        scale.min = scale.min.min(0.);
        scale.max = scale.max.max(0.);
        chart::frame(f, p, 6, 4);
        let y0 = scale.y(0.);
        for (i, value) in values.iter().enumerate() {
            let Some(s) = value else {
                continue;
            };
            let u = chart::position(i, YEARS);
            let y = scale.y(s.value);
            let ink = if s.value < 0. { k.alert } else { k.primary };
            let (x0, a) = p.pt((u - 0.0105).max(0.), y.min(y0));
            let (x1, b) = p.pt((u + 0.0105).min(1.), y.max(y0));
            chart::bar(f, Pane(x0, a, x1, b), ink, 0.88);
        }
        line(f, p.pt(0., y0), p.pt(1., y0), k.frost, 0.8);
        let cursor = chart::position(year, YEARS);
        chart::cursor(f, p, cursor);
        if let Some(s) = values[year] {
            chart::gem(f, p.pt(cursor, scale.y(s.value)), k.warm);
        }
    }
    fn draw_related(&self, f: &mut PixelFb, v: &View) {
        let k = inks();
        let colors = [k.cool, k.warm, k.primary, k.violet, k.frost];
        for (i, ink) in colors.into_iter().take(self.rows).enumerate() {
            let p = self.spark(i);
            let row = self.row(i);
            line(f, row.pt(0., 0.), row.pt(1., 0.), k.edge, 0.47);
            let values = v.group.metrics[v.related(i)].history(v.id);
            if let Some(scale) = Scale::of(values.iter().flatten().copied()) {
                Series {
                    values: &values,
                    selected: v.year,
                    ink,
                }
                .draw(f, p, scale, false);
            }
        }
    }
    fn draw_peers(&self, f: &mut PixelFb, v: &View) {
        let peers = v.peers(self.rows);
        let min = peers.last().map_or(0., |p| p.value.min(0.));
        let max = peers.first().map_or(0., |p| p.value.max(0.));
        let fraction = |val: f64| ((val - min) / (max - min).max(f64::EPSILON)) as f32;
        for (i, &peer) in peers.iter().enumerate() {
            let p = self.spark(i);
            let k = inks();
            let q = v.fraction(peer);
            let ink = if v.state.site == peer.site {
                k.text
            } else {
                globe::color(k, q)
            };
            p.fill(f, k.edge, 0.32);
            let zero = p.pt(fraction(0.), 0.).0;
            let end = p.pt(fraction(peer.value), 0.).0;
            chart::bar(f, Pane(zero.min(end), p.1, zero.max(end), p.3), ink, 0.91);
            line(f, (zero, p.1), (zero, p.3), k.dim, 0.75);
        }
    }
    fn labels(&self, b: &mut Buffer, r: Rect, v: &View) {
        if r.height < 5 {
            return;
        }
        let k = theme::pal();
        let code = v.group.places[v.state.site].id;
        tag(b, r, [0.01, 0.04, 0.107], code, k.text);
        if self.rows == 0 {
            return;
        }
        let values = v.metric.history(v.id);
        let scale = Scale::of(values.iter().flatten().copied());
        if let Some(s) = scale {
            tag(
                b,
                r,
                [0.53, 0.039, 0.744],
                &format!("LO {}", number(Some(s.min.into()))),
                k.secondary,
            );
            tag(
                b,
                r,
                [0.76, 0.039, 0.99],
                &format!("HI {}", number(Some(s.max.into()))),
                k.primary,
            );
        } else {
            tag(b, r, [0.54, 0.27, 0.98], "NO REPORTS HERE", k.warn);
        }
        tag(b, r, [0.52, 0.525, 0.635], "1990", k.muted);
        tag(b, r, [0.882, 0.525, 0.999], "2025", k.muted);
        let caption = if v.state.flat { "RANK" } else { "RELATED" };
        tag(b, r, [0.635, 0.525, 0.882], caption, k.secondary);
        tag(b, r, [0., 0.949, 0.12], "LOW", k.muted);
        tag(b, r, [0.395, 0.949, 0.51], "HIGH", k.text);
        for i in 0..self.rows {
            self.row_label(b, r, v, i);
        }
    }
    fn row_label(&self, b: &mut Buffer, r: Rect, v: &View, i: usize) {
        let k = theme::pal();
        let y = self.row(i).pt(0., 0.5).1;
        let (label, value, ink) = if v.state.flat {
            let Some(p) = v.peers(self.rows).get(i) else {
                return;
            };
            let code = v.group.places[p.site].id;
            (
                format!("#{} {code}", p.rank),
                number(Some(p.value)),
                if p.site == v.state.site {
                    k.warn
                } else {
                    k.text
                },
            )
        } else {
            let metric = v.group.metrics[v.related(i)];
            let value = number(metric.value(v.id, v.year));
            let value_unit = format!("{value} {}", metric.unit);
            let value = if value != "N/A" && value_unit.len() as f32 <= r.width as f32 * 0.13 {
                value_unit
            } else {
                value
            };
            let width = ((self.spark(i).0 - 0.54) * r.width as f32) as usize;
            let name = if metric.label.len() > width {
                metric.short.to_string()
            } else {
                metric.label.to_string()
            };
            (name, value, k.text)
        };
        tag(b, r, [0.531, y, self.spark(i).0], &label, ink);
        if !self.narrow {
            tag(b, r, [0.864, y, 0.999], &value, k.primary);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn selecting_a_related_measure_stops_on_the_year_being_shown() {
        let area = Rect::new(0, 0, 120, 30);
        let snapshots = std::collections::BTreeMap::new();
        let track = crate::tracking::Tracking::default();
        let scene = SceneState::demo_for_test(&snapshots, &track);
        let hit = Hit {
            area,
            point: Layout::new(area).row(0).pt(0.5, 0.5),
        };
        let mut state = State::default();
        state.locate(PEOPLE, 0);
        state.action(PEOPLE, WidgetOp::Tour, 0);
        let selected = state.pick(PEOPLE, hit, &scene).unwrap();
        assert_eq!(selected.metric, 1);
        assert_eq!(selected.tour, None);
        assert_eq!(selected.year, Some(state.at(PEOPLE, scene.tick)));
    }

    #[test]
    fn selectors_include_exactly_the_economies_with_a_series() {
        let mut offset = 0;
        for &g in GROUPS
            .iter()
            .chain(&[CROPS, TOURISM])
            .chain(INDICATORS)
            .chain(PRICE_GROUPS)
            .chain(PULSE_WORLD_GROUPS)
            .chain(CURRENTS_WORLD_GROUPS)
        {
            assert_eq!(g.sites.len(), g.places.len());
            for m in g.metrics {
                assert_eq!(m.offset, offset);
                offset += (WORLD + 1) * YEARS;
                assert!(m.short.len() <= 7);
            }
            for (id, economy) in ECONOMIES.iter().enumerate() {
                assert_ne!(economy.place.id, "WLD");
                assert!(economy.place.coordinates.is_none());
                let covered = g.metrics.iter().any(|m| m.latest(id).is_some());
                assert_eq!(g.sites.contains(&id), covered);
            }
            for (i, p) in g.places.iter().enumerate() {
                let mut s = State::default();
                s.locate(g, i);
                let v = View::new(g, s, 0);
                assert_eq!(ECONOMIES[v.id].place.id, p.id);
                assert!(v.metric.value(v.id, v.year).is_some(), "{p:?}");
            }
        }
        assert_eq!(offset, VALUES.len());
        assert!(VALUES.iter().all(|v| !v.is_infinite()));
    }

    #[test]
    fn published_crop_flags_and_tourism_end_dates_survive_packing() {
        assert_eq!(CROPS.provider, "FAO");
        assert_eq!(TOURISM.provider, "WDI");
        assert_eq!(CROPS.metrics[0].offset + FLAGS.len(), VALUES.len());
        assert!(FLAGS.iter().all(|b| b" AEIX".contains(b)));
        let india = CROPS.sites[0];
        let wheat = CROPS.metrics[0];
        assert_eq!(wheat.unit, "kg/ha");
        assert_eq!(wheat.latest(india), Some(34));
        assert!(!wheat.flag(india, 34).is_empty());
        assert!(TOURISM.metrics.iter().all(|m| {
            TOURISM
                .sites
                .iter()
                .all(|&i| m.latest(i).is_none_or(|y| y <= 30))
        }));
        assert_eq!(TOURISM.metrics[0].latest(TOURISM.sites[0]), Some(30));
    }

    #[test]
    fn fixed_year_is_preserved_including_gaps_and_world_is_excluded_from_rank() {
        let mut s = State::default();
        s.locate(PEOPLE, 0);
        let v = View::new(PEOPLE, s, 0);
        assert_eq!(v.ranking.len(), 217);
        assert_eq!(v.position(), Some(0));
        assert_eq!(v.metric.value(v.id, v.year), Some(1_463_865_525.));
        assert_eq!(v.metric.value(WORLD, v.year), Some(8_216_360_214.));
        s.action(PEOPLE, WidgetOp::Item(1), 0);
        for _ in 0..2 {
            s.action(PEOPLE, WidgetOp::Tab(1), 0);
        }
        assert_eq!(s.at(PEOPLE, 0), 35);
        let v = View::new(PEOPLE, s, 0);
        assert!(v.position().is_none());
        assert!(v.lines(false)[1].contains("N/A"));
        s.action(PEOPLE, WidgetOp::Verb, 0);
        assert_eq!(s.at(PEOPLE, 0), 34);
        s.action(PEOPLE, WidgetOp::Zoom(1), 1);
        s.locate(PEOPLE, 0);
        assert_eq!(s.site, 1);
        s.retarget(PEOPLE, 4);
        assert_eq!(s.metric, 2);
        s.locate(PEOPLE, 5);
        assert_eq!(s.site, 5);
    }

    #[test]
    fn rank_ties_and_negative_growth_are_not_dropped() {
        let v = View::new(ECONOMY, State::default(), 0);
        assert!(v.ranking.iter().any(|p| p.value < 0.));
        let v = View::new(
            ACCESS,
            State {
                metric: 2,
                ..Default::default()
            },
            0,
        );
        assert!(
            v.ranking
                .windows(2)
                .any(|p| p[0].value == p[1].value && p[0].rank == p[1].rank)
        );
    }

    #[test]
    fn price_world_coverage_preserves_gni_end_gaps() {
        let counts: Vec<_> = PRICES
            .metrics
            .iter()
            .map(|m| (0..YEARS).filter(|&y| m.value(WORLD, y).is_some()).count())
            .collect();
        assert_eq!(counts, [0, 0, 36, 34, 36]);
        let gni = PRICES.metrics[3];
        assert_eq!(gni.short, "GNI-PPP");
        for year in 1990..=2025 {
            let reported = gni.value(WORLD, year - START).is_some();
            assert_eq!(reported, (1991..=2024).contains(&year), "{year}");
        }
    }

    fn price_view(metric: usize, year: usize) -> View {
        let state = State {
            metric,
            year: Some(year - START),
            ..Default::default()
        };
        View::new(PRICES, state, 0)
    }

    #[test]
    fn price_reference_uses_world_only_when_reported() {
        let cases = [
            ("GDP-PLI", "Median "),
            ("HH-PLI", "Median "),
            ("GDP-PPP", "World "),
            ("GNI-PPP", "World "),
            ("Deflat", "World "),
        ];
        for (metric, (name, expected)) in cases.into_iter().enumerate() {
            let view = price_view(metric, 2023);
            assert_eq!(view.metric.short, name);
            let reference = view.reference();
            assert!(reference.starts_with(expected), "{name}: {reference}");
        }
        for year in [1990, 2025] {
            let view = price_view(3, year);
            let reference = view.reference();
            if view.ranking.is_empty() {
                assert_eq!(reference, "No reports");
            } else {
                assert!(reference.starts_with("Median "), "{year}: {reference}");
            }
        }
    }

    #[test]
    fn price_levels_keep_signed_deflator_and_flag_alignment() {
        assert_eq!(PRICES.provider, "WDI");
        assert_eq!(PRICES.places.len(), 213);
        assert_eq!(PRICES.places[0].id, "CHE");
        assert_eq!(PRICES.metrics.len(), 5);
        let signed: Vec<&str> = PRICES
            .metrics
            .iter()
            .filter(|m| m.signed)
            .map(|m| m.short)
            .collect();
        assert_eq!(signed, ["Deflat"]);
        let deflator = PRICES.metrics[4];
        let mut has_neg = false;
        for &s in PRICES.sites {
            has_neg |= (0..YEARS).any(|y| deflator.value(s, y).is_some_and(|v| v < 0.));
        }
        assert!(has_neg);
        let base = VALUES.len() - FLAGS.len();
        assert!(PRICES.metrics[0].offset >= base);
        let end = PRICES.metrics[4].offset + (WORLD + 1) * YEARS;
        assert_eq!(end, HEALTH_SPENDING.metrics[0].offset);
        for m in PRICES.metrics {
            let start = m.offset - base;
            let slice = &FLAGS[start..start + (WORLD + 1) * YEARS];
            assert!(slice.iter().all(|b| b" AEIX".contains(b)));
            for &s in PRICES.sites {
                for y in 0..YEARS {
                    assert!(m.value(s, y).is_some() || m.flag(s, y).is_empty());
                }
            }
        }
    }

    fn assert_group_flags(group: Group) {
        let base = VALUES.len() - FLAGS.len();
        assert!(group.metrics[0].offset >= base);
        for m in group.metrics {
            let start = m.offset - base;
            let slice = &FLAGS[start..start + (WORLD + 1) * YEARS];
            assert!(slice.iter().all(|b| b" AEIX".contains(b)));
            for &s in group.sites {
                for y in 0..YEARS {
                    assert!(m.value(s, y).is_some() || m.flag(s, y).is_empty());
                }
            }
        }
    }

    #[test]
    fn pulse_world_groups_keep_coverage_defaults_and_flag_alignment() {
        assert_eq!(HEALTH_SPENDING.places.len(), 193);
        assert_eq!(HEALTH_SPENDING.places[0].id, "USA");
        assert_eq!(HEALTH_SPENDING.metrics.len(), 5);
        assert_eq!(AGE_DEPENDENCY.places.len(), 217);
        assert_eq!(AGE_DEPENDENCY.places[0].id, "JPN");
        assert_eq!(AGE_DEPENDENCY.metrics.len(), 5);
        let health_end = HEALTH_SPENDING.metrics[4].offset + (WORLD + 1) * YEARS;
        assert_eq!(health_end, AGE_DEPENDENCY.metrics[0].offset);
        let age_end = AGE_DEPENDENCY.metrics[4].offset + (WORLD + 1) * YEARS;
        assert_eq!(age_end, GENDER_PARITY.metrics[0].offset);
        assert_group_flags(HEALTH_SPENDING);
        assert_group_flags(AGE_DEPENDENCY);
    }

    #[test]
    fn gender_parity_keeps_coverage_defaults_and_flag_alignment() {
        assert_eq!(GENDER_PARITY.places.len(), 211);
        assert_eq!(GENDER_PARITY.places[0].id, "SWE");
        assert_eq!(GENDER_PARITY.metrics.len(), 5);
        assert_eq!(GENDER_PARITY.metrics[0].offset, 1828584);
        assert_group_flags(GENDER_PARITY);
        let end = GENDER_PARITY.metrics[4].offset + (WORLD + 1) * YEARS;
        assert_eq!(end, VALUES.len());
    }
}
