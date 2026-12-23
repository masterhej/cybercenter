//! Shared instrument for irregular and interrupted records. Each selection
//! has its own zlib stream. Rendering and picking both use physical x.
mod geometry;
mod plot;
use super::{
    comparison::{self as chart, Ink},
    display::{self, Hit, Pane, Point, Stage, inks, line, px, quad, tag},
    history::{cycle, nearest_by},
    world::globe,
};
use crate::{
    asset_codec::inflate_zlib,
    holo::{
        fb::PixelFb,
        grid::Plot,
        stage25d::{Box3D, lerp_rgb},
    },
    input::OrbitCamera,
    keymap::WidgetOp,
    places::Place,
    scenes::SceneState,
    theme,
};
use ratatui::{buffer::Buffer, layout::Rect};
use serde::Deserialize;
use std::{
    ops::Range,
    sync::{LazyLock, OnceLock},
};

#[derive(Clone, Copy)]
pub(super) struct Group {
    pub places: &'static [Place],
    pub sources: &'static [&'static str],
    first: usize,
}
pub(super) const KEYS: crate::keymap::WidgetKeys =
    super::keys("Step", "Field", "View", "Peak", Some("Zoom"));
include!("../providers/fixtures/observations/records.inc");

#[derive(Deserialize, PartialEq, Default)]
enum Shape {
    #[default]
    Signal,
    Profile,
    Prism,
    Volume,
    Fault,
    Radar,
    Compass,
}
#[derive(Deserialize)]
struct Record {
    axis: String,
    x: Vec<f64>,
    labels: Vec<String>,
    series: Vec<Series>,
    credit: String,
    note: String,
    #[serde(default)]
    overlay: bool,
    #[serde(default)]
    shape: Shape,
    #[serde(default)]
    points: Vec<(f32, f32, f32, u8)>,
}
#[derive(Deserialize)]
struct Series {
    name: String,
    unit: String,
    values: Vec<Option<f64>>,
    #[serde(skip)]
    summary: OnceLock<Summary>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct Summary {
    bounds: Scale,
    peak: usize,
}

impl Series {
    // Pages are immutable. The initial cursor, overview strip and full
    // chart all need these same statistics, even on a cached frame.
    fn summary(&self) -> Summary {
        *self.summary.get_or_init(|| {
            let mut samples = self
                .values
                .iter()
                .enumerate()
                .filter_map(|(i, v)| v.map(|v| (i, v)));
            let (mut peak, first) = samples.next().expect("validated nonempty series");
            let mut bounds = Scale(first, first);
            for (i, value) in samples {
                if value.total_cmp(&bounds.1).is_ge() {
                    peak = i;
                    bounds.1 = value;
                }
                bounds.0 = bounds.0.min(value);
            }
            Summary { bounds, peak }
        })
    }
    fn peak(&self) -> usize {
        self.summary().peak
    }
    fn bounds(&self, window: Range<usize>) -> Option<Scale> {
        if window.len() == self.values.len() {
            return Some(self.summary().bounds);
        }
        let mut numbers = self.values[window].iter().flatten().copied();
        let first = numbers.next()?;
        Some(numbers.fold(Scale(first, first), Scale::include))
    }
    fn reading(&self, i: usize) -> String {
        self.values[i].map_or_else(|| "gap".into(), |v| format!("{} {}", qty(v), self.unit))
    }
}
fn qty(v: f64) -> String {
    match v.abs() {
        0.0 => "0".into(),
        n if !(0.001..1e8).contains(&n) => format!("{v:.3e}"),
        _ => format!("{v:.4}")
            .trim_end_matches('0')
            .trim_end_matches('.')
            .to_string(),
    }
}
static ARCHIVE: LazyLock<Vec<OnceLock<Record>>> =
    LazyLock::new(|| OFFSETS.windows(2).map(|_| OnceLock::new()).collect());
impl Group {
    fn get(self, i: usize) -> &'static Record {
        let id = self.first + i;
        ARCHIVE[id].get_or_init(|| {
            let bytes = include_bytes!("../providers/fixtures/observations/records.z");
            let data = inflate_zlib(&bytes[OFFSETS[id]..OFFSETS[id + 1]]);
            serde_json::from_slice(&data).expect("checked observation page")
        })
    }
}
impl Record {
    fn nearest(&self, x: f64) -> usize {
        nearest_by(&self.x, x, |&v| v)
    }
    fn sample(&self, i: usize) -> String {
        match self.axis.as_str() {
            "Date" | "Year" | "Month" | "Week" | "Quarter" | "Stop" => self.labels[i].clone(),
            _ => format!("{} {}", self.labels[i], self.axis),
        }
    }
    fn window(&self, s: State) -> Range<usize> {
        let a = self.x[0];
        let b = self.x[self.x.len() - 1];
        let span = (b - a) / (1 << s.zoom) as f64;
        let left = (self.x[s.cursor] - span * 0.5).max(a).min(b - span);
        let lo = self.nearest(left).min(s.cursor);
        let hi = self.nearest(left + span).max(s.cursor);
        lo.min(hi.saturating_sub(1))..(hi.max(lo + 1) + 1).min(self.x.len())
    }
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub(crate) struct State {
    site: Option<usize>,
    field: usize,
    cursor: usize,
    zoom: u8,
    pub flat: bool,
    pub(super) tour: Option<u64>,
}
impl State {
    pub(super) fn place(self) -> usize {
        self.site.unwrap_or(0)
    }
    pub(super) fn locate(&mut self, g: Group, index: usize) {
        if self.site != Some(index) {
            self.retarget(g, index)
        }
    }
    pub(super) fn retarget(&mut self, g: Group, index: usize) {
        let next = index.min(g.places.len() - 1);
        let page = g.get(next);
        let prev = self.site.map(|i| g.get(i));
        let chosen = prev.map(|r| &r.series[self.field]);
        self.field = page
            .series
            .iter()
            .position(|f| chosen.is_some_and(|p| p.name == f.name && p.unit == f.unit))
            .unwrap_or(0);
        self.cursor = prev
            .filter(|r| r.axis == page.axis)
            .and_then(|r| r.x.get(self.cursor))
            .filter(|x| (page.x[0]..=page.x[page.x.len() - 1]).contains(*x))
            .map_or_else(|| page.series[self.field].peak(), |x| page.nearest(*x));
        self.site = Some(next);
        self.tour = None;
    }
    fn at(mut self, page: &Record, tick: u64) -> Self {
        self.cursor = chart::tour(self.cursor, page.x.len(), self.tour, tick, 5);
        self
    }
    pub(super) fn action(&mut self, g: Group, op: WidgetOp, tick: u64) {
        let page = g.get(self.place());
        *self = self.at(page, tick);
        self.tour = (op == WidgetOp::Tour && self.tour.is_none()).then_some(tick);
        match op {
            WidgetOp::Tab(d) => self.cursor = chart::stepped(self.cursor, d as isize, page.x.len()),
            WidgetOp::Item(d) => self.field = cycle(self.field, d, page.series.len()),
            WidgetOp::Verb => self.cursor = page.series[self.field].peak(),
            WidgetOp::Zoom(d) => self.zoom = self.zoom.saturating_add_signed(d).min(6),
            WidgetOp::View => self.flat = !self.flat,
            _ => {}
        }
    }
    pub(super) fn pick(self, g: Group, hit: Hit, st: &SceneState) -> Option<Self> {
        let v = View::new(g, self, st, hit.area);
        let mut s = v.s;
        s.tour = None;
        if let Some((u, _)) = STRIP.hit(hit.point) {
            s.cursor = v.index_at(0..v.page.x.len(), u);
        } else if let Some((field, u)) = v.hit_chart(hit.point) {
            s.cursor = v.index_at(v.window.clone(), u);
            s.field = field;
        } else if !s.flat {
            (s.field, s.cursor) = v.hit_stage(hit.point)?;
        } else {
            return None;
        }
        Some(s)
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
        let v = View::new(g, self, st, plot.as_ref().map_or(r, |p| p.area));
        let Some(plot) = plot else {
            return v.compact(b, r);
        };
        // The locator and compass move independently of the clamped stage.
        let camera = display::orbit_key(v.camera, v.s.flat);
        display::present(b, plot.area, key, (v.s, camera), |f| v.draw(f));
        v.labels(b, plot.area);
        if let Some(a) = plot.summary {
            return v.compact(b, a);
        }
        let [name, value, window] = v.lines(false);
        display::header(b, r, &name, &value, &window);
        display::footer(b, r, &v.page.note);
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct Scale(f64, f64);
impl Scale {
    fn normal(self, n: f64) -> f32 {
        if self.1 == self.0 {
            0.5
        } else {
            ((n - self.0) / (self.1 - self.0)) as f32
        }
    }
    fn include(self, v: f64) -> Self {
        Self(self.0.min(v), self.1.max(v))
    }
    fn zero(self) -> f32 {
        self.normal(0.).clamp(0., 1.)
    }
}
const STRIP: Pane = Pane(0.045, 0.914, 0.955, 0.963);
struct View {
    s: State,
    place: Place,
    page: &'static Record,
    window: Range<usize>,
    stage: Stage,
    camera: OrbitCamera,
    scales: Vec<Scale>,
    area: Rect,
}
impl View {
    fn new(g: Group, s: State, st: &SceneState, area: Rect) -> Self {
        let camera = st.camera;
        let page = g.get(s.place());
        let s = s.at(page, st.tick);
        let window = page.window(s);
        let place = g.places[s.place()];
        let right = if place.coordinates.is_some() {
            0.735
        } else {
            0.949
        };
        let stage = page.model_stage(camera).unwrap_or_else(|| {
            Stage::fit(
                -0.235 + camera.yaw_off,
                (0.45 + camera.pitch_off).clamp(0.20, 1.07),
                Box3D::new(-2.45, 2.45, 0., 1.23, -1., 1.),
                [0.045, 0.024, right, 0.43],
            )
        });
        let scales = Self::scales(page, window.clone());
        Self {
            s,
            place,
            page,
            window,
            stage,
            camera,
            scales,
            area,
        }
    }
    fn scales(page: &Record, window: Range<usize>) -> Vec<Scale> {
        let empty = Scale(f64::INFINITY, f64::NEG_INFINITY);
        let mut all = empty;
        let mut scales: Vec<_> = page
            .series
            .iter()
            .map(|r| {
                let Some(scale) = r.bounds(window.clone()) else {
                    return Scale(0., 1.);
                };
                let scale = if page.shape == Shape::Volume {
                    scale.include(0.)
                } else {
                    scale
                };
                all = all.include(scale.0).include(scale.1);
                scale
            })
            .collect();
        if page.overlay && all.0.is_finite() {
            scales.fill(all)
        }
        scales
    }
    fn series(&self) -> &Series {
        &self.page.series[self.s.field]
    }
    fn index_at(&self, w: Range<usize>, u: f32) -> usize {
        let left = self.page.x[w.start];
        self.page
            .nearest(left + (self.page.x[w.end - 1] - left) * u as f64)
    }
    fn u(&self, i: usize) -> f32 {
        let x = &self.page.x;
        Scale(x[self.window.start], x[self.window.end - 1]).normal(x[i])
    }
    fn lines(&self, small: bool) -> [String; 3] {
        let s = self.s;
        let field = self.series();
        let label = self.page.sample(s.cursor);
        let reading = field.reading(s.cursor);
        let scale = self.scales[s.field];
        let mode = self.mode();
        if small {
            return [
                format!("{} / {}", self.place.name, mode),
                label,
                format!("{}  {reading}", field.name),
            ];
        }
        let extent = if field.values[self.window.clone()]
            .iter()
            .all(Option::is_none)
        {
            "No samples in window".to_owned()
        } else {
            format!("{} - {} {}", qty(scale.0), qty(scale.1), field.unit)
        };
        [
            format!(
                "{}   /   {}   /   {}",
                self.place.name, self.place.region, self.page.credit
            ),
            format!(
                "{label}   |   {}   {reading}   |   {} of {}",
                field.name,
                s.field + 1,
                self.page.series.len()
            ),
            format!(
                "{mode}   {}x   |   {extent}   |   {} / {}   {}",
                1 << s.zoom,
                s.cursor + 1,
                self.page.x.len(),
                display::mode(s.tour)
            ),
        ]
    }
    fn compact(&self, b: &mut Buffer, r: Rect) {
        let [a, c, d] = self.lines(r.height <= 3).map(|s| {
            s.chars()
                .map(|x| if x.is_ascii() { x } else { '?' })
                .collect::<String>()
        });
        let area = display::readout(b, r, &[&a, &c, &d]);
        let series = self.series();
        let start = self.window.start;
        display::scatter(
            b,
            area,
            &series.name,
            self.window.len(),
            self.s.cursor - start,
            |i| self.u(i + start),
            |i| series.values[i + start].map(|v| v as f32),
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn position(g: Group, id: &str) -> usize {
        g.places.iter().position(|p| p.id == id).unwrap()
    }

    #[test]
    fn full_series_summary_preserves_the_last_peak_and_zoomed_gaps() {
        let series = Series {
            name: "Flow".into(),
            unit: "m3/s".into(),
            values: vec![None, Some(5.), None, None, Some(-2.), Some(5.)],
            summary: OnceLock::new(),
        };
        assert_eq!(series.bounds(0..6), Some(Scale(-2., 5.)));
        assert_eq!(series.peak(), 5);
        assert_eq!(series.bounds(2..4), None);
        assert_eq!(series.bounds(0..3), Some(Scale(5., 5.)));
        assert_eq!(series.bounds(3..5), Some(Scale(-2., -2.)));
    }

    #[test]
    fn every_observation_decodes_at_the_declared_offset() {
        let mut count = 0;
        for &group in GROUPS {
            assert_eq!(group.first, count);
            for i in 0..group.places.len() {
                let p = group.get(i);
                assert!(p.x.windows(2).all(|x| x[0] < x[1]));
                assert_eq!(p.x.len(), p.labels.len());
                if matches!(p.shape, Shape::Fault | Shape::Radar) {
                    assert_eq!(p.points.len(), p.x.len())
                }
                for field in &p.series {
                    assert_eq!(field.values.len(), p.x.len());
                    let state = State {
                        cursor: field.peak(),
                        zoom: 6,
                        ..Default::default()
                    };
                    let w = p.window(state);
                    assert!(w.contains(&state.cursor) && w.len() >= 2);
                    assert!(field.values[state.cursor].unwrap().is_finite());
                }
                count += 1;
            }
        }
        assert_eq!(count + 1, OFFSETS.len());
        assert_eq!(
            OFFSETS[count],
            include_bytes!("../providers/fixtures/observations/records.z").len()
        );
    }

    #[test]
    fn retarget_preserves_clock_and_field_between_dart_sensors() {
        let mut state = State::default();
        state.locate(WAVEFRONT, position(WAVEFRONT, "n46407"));
        state.action(WAVEFRONT, WidgetOp::Item(1), 0);
        let p = WAVEFRONT.get(state.place());
        state.cursor = p.nearest(1800.);
        state.action(WAVEFRONT, WidgetOp::Tour, 10);
        assert_eq!(state.at(p, 15).cursor, state.cursor + 1);
        state.retarget(WAVEFRONT, position(WAVEFRONT, "n46404"));
        assert_eq!(state.tour, None);
        let q = WAVEFRONT.get(state.place());
        assert_eq!(q.x[state.cursor], 1800.);
        assert_eq!(q.series[state.field].name, "Water column");
    }

    #[test]
    fn blackwall_preserves_paired_measurements_and_gaps() {
        let page = SNOW.get(position(SNOW, "bce-2g03p"));
        for (day, water, depth) in [("2022-04-01", 749., 1.95), ("2023-04-01", 546., 1.56)] {
            let i = page.labels.iter().position(|s| s == day).unwrap();
            assert_eq!(page.series[0].values[i], Some(water));
            assert_eq!(page.series[1].values[i], Some(depth));
        }
        let values = &page.series[0];
        let gap = values.values.iter().position(|v| v.is_none()).unwrap();
        assert_eq!(values.reading(gap), "gap");
    }

    #[test]
    fn uncertainty_bounds_are_drawn_on_the_estimate_scale() {
        let p = ASSESSMENT.get(position(ASSESSMENT, "bounds"));
        let scales = View::scales(p, 0..p.x.len());
        assert!(
            scales
                .iter()
                .all(|s| s.0 == scales[0].0 && s.1 == scales[0].1)
        );
        for i in 0..p.x.len() {
            let [v, lo, hi] = [0, 1, 2].map(|j| p.series[j].values[i].unwrap());
            assert!(lo <= v && v <= hi);
        }
    }
}
