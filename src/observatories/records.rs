//! Shared instrument for irregular and interrupted records. Each selection
//! has its own zlib stream. Rendering and picking both use physical x.
mod geometry;
mod plot;
mod surface;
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
use std::{ops::Range, sync::OnceLock};

#[derive(Clone, Copy)]
pub(super) struct Group {
    pub places: &'static [Place],
    pub sources: &'static [&'static str],
    book: &'static Book,
    first: usize,
    // Single-field collections can step through sites instead of fields.
    browse: Option<&'static str>,
}
impl Group {
    pub(super) const fn keys(self) -> crate::keymap::WidgetKeys {
        let item = match self.browse {
            Some(label) => label,
            None => "Field",
        };
        super::keys("Step", item, "View", "Peak", Some("Zoom"))
    }
}
include!(concat!(
    env!("WORLDDATA_FIXTURES_DIR"),
    "/observations/records.inc"
));
include!(concat!(
    env!("WORLDDATA_FIXTURES_DIR"),
    "/observations/atlas.inc"
));
include!(concat!(
    env!("WORLDDATA_FIXTURES_DIR"),
    "/observations/horizon.inc"
));
include!(concat!(
    env!("WORLDDATA_FIXTURES_DIR"),
    "/observations/pulse.inc"
));
include!(concat!(
    env!("WORLDDATA_FIXTURES_DIR"),
    "/observations/currents.inc"
));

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
    Lines,
    Chirp,
    Seasons,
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
    #[serde(default)]
    flags: Vec<String>,
    #[serde(default)]
    power: Vec<Vec<u8>>,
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
        let flag = match self.flags.get(i).map(String::as_str) {
            Some("e") => " est",
            Some("p") => " prov",
            Some("ep") => " est/prov",
            Some("i") => " imputed",
            _ => "",
        };
        self.values[i].map_or_else(
            || "gap".into(),
            |v| format!("{} {}{flag}", qty(v), self.unit),
        )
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
// Independent archives keep old editions byte-stable when another batch
// of observations is refreshed. Each selection is inflated on first use.
struct Book {
    bytes: &'static [u8],
    offsets: &'static [usize],
    pages: OnceLock<Vec<OnceLock<Record>>>,
}

impl Book {
    const fn new(bytes: &'static [u8], offsets: &'static [usize]) -> Self {
        Self {
            bytes,
            offsets,
            pages: OnceLock::new(),
        }
    }
}

static BOOK: Book = Book::new(
    include_bytes!(concat!(
        env!("WORLDDATA_FIXTURES_DIR"),
        "/observations/records.z"
    )),
    OFFSETS,
);
static ATLAS_BOOK: Book = Book::new(
    include_bytes!(concat!(
        env!("WORLDDATA_FIXTURES_DIR"),
        "/observations/atlas.z"
    )),
    ATLAS_OFFSETS,
);
static HORIZON_BOOK: Book = Book::new(
    include_bytes!(concat!(
        env!("WORLDDATA_FIXTURES_DIR"),
        "/observations/horizon.z"
    )),
    HORIZON_OFFSETS,
);
static PULSE_BOOK: Book = Book::new(
    include_bytes!(concat!(
        env!("WORLDDATA_FIXTURES_DIR"),
        "/observations/pulse.z"
    )),
    PULSE_OFFSETS,
);
static CURRENTS_BOOK: Book = Book::new(
    include_bytes!(concat!(
        env!("WORLDDATA_FIXTURES_DIR"),
        "/observations/currents.z"
    )),
    CURRENTS_OFFSETS,
);

impl Group {
    fn get(self, i: usize) -> &'static Record {
        let id = self.first + i;
        let b = self.book;
        let pages = b
            .pages
            .get_or_init(|| b.offsets.windows(2).map(|_| OnceLock::new()).collect());
        pages[id].get_or_init(|| {
            let data = inflate_zlib(&b.bytes[b.offsets[id]..b.offsets[id + 1]]);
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
    home: Option<usize>,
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
        if self.home != Some(index) {
            self.retarget(g, index)
        }
    }
    pub(super) fn retarget(&mut self, g: Group, index: usize) {
        self.home = Some(index);
        self.select(g, index);
    }
    fn select(&mut self, g: Group, index: usize) {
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
            WidgetOp::Item(d) if g.browse.is_some() => {
                self.select(g, cycle(self.place(), d, g.places.len()));
            }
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
            return v.compact(b, r, st.ascii);
        };
        // The locator and compass move independently of the clamped stage.
        let camera = display::orbit_key(v.camera, v.s.flat);
        display::present(b, plot.area, key, (v.s, camera), |f| v.draw(f));
        v.labels(b, plot.area);
        if let Some(a) = plot.summary {
            return v.compact(b, a, st.ascii);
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
        let elevation = match page.shape {
            Shape::Seasons if page.x.len() > 240 => 0.96,
            Shape::Chirp => 0.7,
            _ => 0.45,
        };
        let stage = page.model_stage(camera).unwrap_or_else(|| {
            Stage::fit(
                -0.235 + camera.yaw_off,
                (elevation + camera.pitch_off).clamp(0.20, 1.07),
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
                let scale = if matches!(page.shape, Shape::Volume | Shape::Lines) {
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
    fn compact(&self, b: &mut Buffer, r: Rect, ascii: bool) {
        let area = display::observation_rows(b, r, self.lines(r.height <= 3), ascii);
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
    fn measured_lines_and_detector_bins_keep_their_native_axes() {
        let hydrogen = ELEMENTS.get(position(ELEMENTS, "hydrogen-I"));
        assert_eq!(hydrogen.x.last(), Some(&656.28518));
        assert_eq!(hydrogen.sample(hydrogen.x.len() - 1), "656.28518 nm");
        let burst = CHIRPS.get(position(CHIRPS, "GW150914-v3"));
        assert_eq!((burst.x[0], burst.x[768], burst.x[1024]), (-375., 0., 125.));
        assert_eq!(burst.series.len(), 2);
        for s in &burst.series {
            assert_eq!(s.power.len(), 81);
            assert!(s.power.iter().all(|bin| bin.len() == burst.x.len()));
            assert!(burst.x[s.peak()].abs() < 50.);
        }
        assert_ne!(burst.series[0].power, burst.series[1].power);
    }

    #[test]
    fn browsing_single_field_sites_survives_redraw_until_the_place_changes() {
        for group in [WELLS, ELEMENTS, SNOW_COVER] {
            let mut s = State::default();
            s.locate(group, 0);
            s.action(group, WidgetOp::Item(1), 0);
            s.locate(group, 0);
            assert_eq!(s.place(), 1);
            s.locate(group, 2);
            assert_eq!(s.place(), 2);
        }
    }

    #[test]
    fn monthly_measurements_keep_native_units_and_flags() {
        assert_eq!(BASINS.get(0).series[0].values[0], Some(-1.99));
        let brent = &BENCHMARKS.get(position(BENCHMARKS, "crude")).series[0];
        assert_eq!(
            (brent.unit.as_str(), brent.values[431]),
            ("$/bbl", Some(62.7))
        );
        assert!(
            TRAVEL.get(position(TRAVEL, "CH")).series[0]
                .reading(0)
                .ends_with("est")
        );
        let hr = NIGHTS.get(position(NIGHTS, "HR"));
        assert_eq!(hr.series[0].values[55], Some(27746323.));
        assert_eq!(
            HEATING.get(position(HEATING, "PT")).series[0].values[0],
            None
        );
    }

    #[test]
    fn full_series_summary_preserves_the_last_peak_and_zoomed_gaps() {
        let series = Series {
            name: "Flow".into(),
            unit: "m3/s".into(),
            values: vec![None, Some(5.), None, None, Some(-2.), Some(5.)],
            flags: Vec::new(),
            power: Vec::new(),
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
        for (groups, book) in [
            (GROUPS, &BOOK),
            (ATLAS_GROUPS, &ATLAS_BOOK),
            (HORIZON_GROUPS, &HORIZON_BOOK),
            (PULSE_GROUPS, &PULSE_BOOK),
            (CURRENTS_GROUPS, &CURRENTS_BOOK),
        ] {
            let mut count = 0;
            for &group in groups {
                assert!(std::ptr::eq(group.book, book));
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
            assert_eq!(count + 1, book.offsets.len());
            assert_eq!(book.offsets[count], book.bytes.len());
        }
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

    fn assert_percentile_bounds(page: &Record) {
        for i in 0..page.x.len() {
            let triple = [0, 1, 2].map(|j| page.series[j].values[i]);
            if let [Some(med), Some(lo), Some(hi)] = triple {
                assert!(lo <= med && med <= hi, "{i}: {lo} {med} {hi}");
            } else {
                assert_eq!(triple, [None, None, None], "{i}");
            }
        }
    }

    fn name_and_unit(series: &Series) -> (&str, &str) {
        (&series.name, &series.unit)
    }

    #[test]
    fn ocean_heat_preserves_depths_units_and_2005_start() {
        let expected = [
            ("0-700 m heat anom", "10^22 J"),
            ("0-700 m SE", "10^22 J"),
            ("0-2000 m heat anom", "10^22 J"),
            ("0-2000 m SE", "10^22 J"),
            ("0-700 m temp anom", "deg C"),
            ("0-700 m salt anom", "PSS"),
        ];
        assert_eq!(OCEAN_HEAT.places.len(), 4);
        let no_coords = OCEAN_HEAT.places.iter().all(|p| p.coordinates.is_none());
        assert!(no_coords);
        for i in 0..OCEAN_HEAT.places.len() {
            let page = OCEAN_HEAT.get(i);
            assert!(!page.overlay);
            assert_eq!(page.x.len(), 71);
            assert_eq!((page.x[0], page.x[70]), (1955., 2025.));
            assert_eq!(page.x[50], 2005.);
            let fields: Vec<_> = page.series.iter().map(name_and_unit).collect();
            assert_eq!(fields, expected, "basin {i}");
            for deep in [2, 3, 5] {
                let values = &page.series[deep].values;
                assert!(values[..50].iter().all(Option::is_none));
                assert!(values[50].is_some(), "basin {i}, field {deep}");
            }
        }
    }

    fn check_horizon_glaciers() {
        assert_eq!(GLACIER_REGIONS.places.len(), 21);
        assert_eq!(GLACIER_REGIONS.places[0].id, "global");
        let places = GLACIER_REGIONS.places;
        assert!(places.iter().all(|p| p.coordinates.is_none()));
        assert!(places.iter().any(|p| p.id == "rgi-sa1"));
        assert!(places.iter().any(|p| p.id == "rgi-sa2"));
        let glaciers = GLACIER_REGIONS.get(0);
        assert!(!glaciers.overlay);
        assert_eq!(glaciers.series.len(), 4);
        assert!(glaciers.series.iter().all(|s| s.unit != "mmsle"));
        for sigma in [1, 3] {
            let vals = &glaciers.series[sigma].values;
            assert!(vals.iter().flatten().all(|&v| v >= 0.));
        }
    }

    fn check_horizon_snow_and_paleo() {
        assert_eq!(SNOW_COVER.places.len(), 3);
        assert_eq!(SNOW_COVER.browse, Some("Region"));
        let sources = SNOW_COVER.sources;
        assert!(sources.iter().any(|s| s.contains("W/S steps regions.")));
        let nh = SNOW_COVER.get(position(SNOW_COVER, "nh-land"));
        assert!(nh.shape == Shape::Seasons);
        assert_eq!(nh.x.len(), 708);
        assert_eq!(nh.x[0] % 12., 0.);
        assert_eq!(nh.series.len(), 1);
        let first = nh.labels[0].as_str();
        let last = nh.labels[707].as_str();
        assert_eq!((first, last), ("1967-01", "2025-12"));
        let vals = &nh.series[0].values;
        let missing: Vec<&str> = nh
            .labels
            .iter()
            .zip(vals)
            .filter_map(|(label, v)| v.is_none().then_some(label.as_str()))
            .collect();
        let expected = "1968-07 1969-06 1969-07 1969-08 1969-09 1969-10 1971-07 1971-08 1971-09";
        assert_eq!(missing.join(" "), expected);
        assert_eq!(COMMON_ERA.places.len(), 8);
        for i in 0..COMMON_ERA.places.len() {
            let page = COMMON_ERA.get(i);
            assert!(page.overlay);
            assert_eq!(page.x.len(), 2000);
            assert_eq!((page.x[0], page.x[1999]), (1., 2000.));
            assert_eq!(page.series.len(), 3);
            assert_percentile_bounds(page);
        }
        assert_eq!(DEEP_TIME.places.len(), 8);
        for i in 0..DEEP_TIME.places.len() {
            let page = DEEP_TIME.get(i);
            assert_eq!(page.axis, "ka BP");
            assert!(page.x.iter().all(|&x| x <= 0.));
            assert!(page.x.windows(2).all(|w| w[0] < w[1]));
            assert!(page.sample(0).ends_with(" ka BP"));
            assert!(!page.labels[0].starts_with('-'));
        }
        assert_eq!(DEEP_TIME.get(0).series.len(), 1);
        assert_eq!(DEEP_TIME.get(0).series[0].unit, "m");
        for i in 1..DEEP_TIME.places.len() {
            let page = DEEP_TIME.get(i);
            assert_eq!(page.series.len(), 3);
            assert_eq!(name_and_unit(&page.series[2]), ("Points", "count"));
        }
    }

    fn assert_breaks(page: &Record, fields: usize, years: &[&str]) {
        assert_eq!(page.series.len(), fields);
        for &year in years {
            let i = page.labels.iter().position(|label| label == year).unwrap();
            for series in &page.series {
                assert_eq!(series.values[i], None, "{} in {year}", series.name);
            }
        }
    }

    #[test]
    fn eurostat_preserves_aggregates_and_break_gaps() {
        for group in [HOUSING_SPACE, CONSUMER_PRICES] {
            for id in ["EU", "EA"] {
                assert!(group.places.iter().any(|p| p.id == id), "missing {id}");
            }
        }
        let ie = HOUSING_SPACE.get(position(HOUSING_SPACE, "IE"));
        assert_breaks(ie, 3, &["2019", "2020"]);
        let fr = CULTURAL_WORK.get(position(CULTURAL_WORK, "FR"));
        assert_breaks(fr, 4, &["2013", "2014", "2021", "2024"]);
    }

    fn check_horizon_society() {
        assert_eq!(CONSUMER_PRICES.places[0].id, "DE");
        let de = CONSUMER_PRICES.get(position(CONSUMER_PRICES, "DE"));
        assert!(de.overlay);
        assert_eq!(de.series.len(), 5);
        assert_eq!(name_and_unit(&de.series[1]), ("Food & non-alc.", "%"));
        assert!(de.series.iter().all(|s| s.unit == "%"));
        let has_neg = de
            .series
            .iter()
            .flat_map(|s| &s.values)
            .flatten()
            .any(|&v| v < 0.);
        assert!(has_neg);
        assert_eq!(HOUSING_SPACE.places[0].id, "IT");
        let it = HOUSING_SPACE.get(0);
        assert!(it.overlay);
        assert_eq!(it.series.len(), 3);
        assert!(it.series.iter().all(|s| s.unit == "%"));
        assert_eq!(GREEN_ECONOMY.places[0].id, "DE");
        let ee = GREEN_ECONOMY.get(position(GREEN_ECONOMY, "EE"));
        assert!(!ee.overlay);
        assert!(ee.shape == Shape::Volume);
        assert_eq!(name_and_unit(&ee.series[0]), ("EGSS FTE", "FTE"));
        let spending = ee.series.iter().find(|s| s.unit == "% GDP").unwrap();
        assert!(spending.values.contains(&Some(-0.3)));
        assert_eq!(CULTURAL_WORK.places[0].id, "FR");
        let fr = CULTURAL_WORK.get(0);
        assert!(!fr.overlay);
        assert!(fr.shape == Shape::Volume);
        assert_eq!(fr.series.len(), 4);
        assert_eq!(name_and_unit(&fr.series[0]), ("Cultural emp.", "k persons"));
    }

    #[test]
    fn horizon_records_preserve_gaps_bounds_and_geological_axes() {
        check_horizon_glaciers();
        check_horizon_snow_and_paleo();
        check_horizon_society();
    }

    fn page_mentions(group: Group, i: usize, token: &str) -> bool {
        let in_name = group.places[i].name.contains(token);
        let in_series = group.get(i).series.iter().any(|s| s.name.contains(token));
        in_name || in_series
    }

    fn is_seasonal_name(series: &Series) -> bool {
        series.name.contains("Winter") || series.name.contains("Summer")
    }

    fn check_pulse_climate() {
        assert_eq!(TEMP_BENCHMARKS.places.len(), 9);
        let has_djf = (0..9).any(|i| page_mentions(TEMP_BENCHMARKS, i, "DJF"));
        let has_jja = (0..9).any(|i| page_mentions(TEMP_BENCHMARKS, i, "JJA"));
        assert!(has_djf && has_jja);
        for i in 0..9 {
            assert!(!TEMP_BENCHMARKS.get(i).series.iter().any(is_seasonal_name));
        }
        assert_eq!(GHG_FORCING.places.len(), 2);
        for i in 0..2 {
            let page = GHG_FORCING.get(i);
            assert!(page.labels[0].starts_with("1979"));
            assert!(page.labels.last().unwrap().starts_with("2025"));
        }
    }

    fn check_pulse_ocean_ice() {
        assert_eq!(SEA_ICE_INDEX.places.len(), 2);
        for i in 0..2 {
            assert!(SEA_ICE_INDEX.get(i).shape == Shape::Seasons);
        }
        assert_eq!(OCEAN_CHEMISTRY.places.len(), 2);
        for i in 0..2 {
            let page = OCEAN_CHEMISTRY.get(i);
            assert!(page.labels[0].starts_with("1988"));
            assert!(page.labels.last().unwrap().starts_with("2024"));
        }
    }

    fn check_pulse_transition() {
        assert_eq!(RENEWABLE_SHARES.places.len(), 36);
        assert_eq!(MUNICIPAL_WASTE.places.len(), 37);
        assert_eq!(RD_INTENSITY.places.len(), 39);
        assert_eq!(BUSINESS_DYNAMICS.places.len(), 2);
        for group in [RENEWABLE_SHARES, MUNICIPAL_WASTE, RD_INTENSITY] {
            assert!(!group.get(0).series.is_empty());
        }
        for i in 0..2 {
            let page = BUSINESS_DYNAMICS.get(i);
            assert!(page.labels[0].starts_with("1978"));
            assert!(page.labels.last().unwrap().starts_with("2023"));
        }
    }

    #[test]
    fn pulse_records_cover_all_eight_wave4_groups() {
        check_pulse_climate();
        check_pulse_ocean_ice();
        check_pulse_transition();
    }

    #[test]
    fn currents_records_cover_all_three_wave5_groups() {
        assert_eq!(ENERGY_PRICES.places.len(), 43);
        assert_eq!(ENERGY_PRICES.places[0].id, "DE");
        assert_eq!(AIR_TRANSPORT.places.len(), 37);
        assert_eq!(AIR_TRANSPORT.places[0].id, "DE");
        assert_eq!(METHANE_NITROUS.places.len(), 2);
        assert_eq!(METHANE_NITROUS.places[0].id, "global-ch4");
        assert_eq!(METHANE_NITROUS.places[1].id, "global-n2o");
    }
}
