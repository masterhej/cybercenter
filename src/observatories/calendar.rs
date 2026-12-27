//! Seasonal relief and calendar. Each cell represents one reported month.
//! Annual values are a separate series from the publisher, never filled in.
mod regional;
use super::{
    comparison::{self as chart, Ink},
    display::{self, Hit, MONTHS, Pane, Point, Stage, inks, line, px, quad, tag},
    history::{Sample, Scale, Series, cycle},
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
use std::sync::LazyLock;

pub(super) const KEYS: crate::keymap::WidgetKeys =
    super::keys("Data", "Year", "Grid", "Latest", Some("Month"));
const BASE: usize = 1850;
const BLEND: &str = "https://www.metoffice.gov.uk/hadobs/hadcrut5/";
const LAND: &str = "https://www.metoffice.gov.uk/hadobs/crutem5/";
const OCEAN: &str = "https://www.metoffice.gov.uk/hadobs/hadsst4/";
const fn region(id: &'static str, name: &'static str) -> Place {
    Place::new(
        id,
        name,
        "Earth",
        "Met Office / surface temperature anomalies, 1850-2025",
        BLEND,
    )
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Record {
    Climate,
    Regional,
    Solar,
    Tide,
}

#[derive(Clone, Copy)]
pub(super) struct Group {
    pub places: &'static [Place],
    pub sources: &'static [&'static str],
    record: Record,
    first: usize,
    names: &'static [&'static str],
    credit: &'static str,
    unit: &'static str,
}

pub(super) const COUNTRY: Group = regional::ARCHIVE;
pub(super) const TEMPERATURE: Group = Group {
    record: Record::Climate,
    first: 0,
    names: &["Land + ocean", "Land air", "Sea surface"],
    credit: "MET OFFICE / CRU",
    unit: "deg C",
    places: &[
        region("global", "Global"),
        region("north", "Northern Hemisphere"),
        region("south", "Southern Hemisphere"),
    ],
    sources: &[
        "Met Office Hadley Centre and University of East Anglia CRU / OGL v3",
        "Monthly and annual anomalies from 1961-1990 means, 1850-2025.",
        "HadCRUT 5.2 analysis and CRUTEM 5.2 show 2.5th to 97.5th percentile bounds.",
        "HadSST 4.2 shows +/- total uncertainty. These bounds are not the bias-only interval.",
        BLEND,
        LAND,
        OCEAN,
    ],
};
pub(super) const SEA: Group = Group {
    record: Record::Tide,
    first: 4,
    names: &["Mean sea level", "Mean high water", "Mean low water"],
    credit: "NOAA CO-OPS",
    unit: "m",
    places: crate::coastal_view::HISTORY,
    sources: &[
        "NOAA CO-OPS / verified monthly means / records within 1900-2025",
        "https://api.tidesandcurrents.noaa.gov/api/prod/",
        "https://tidesandcurrents.noaa.gov/datum_options.html",
        "MSL, MHW, MLW in metres relative to the local MSL datum. Inferred months omitted.",
        "Relative water levels include local land motion. Each station has its own vertical reference.",
    ],
};
pub(super) const SUN: Group = Group {
    record: Record::Solar,
    first: 3,
    names: &["Observed", "Smoothed"],
    credit: "NOAA SWPC",
    unit: "SSN",
    places: &[],
    sources: &[
        "NOAA Space Weather Prediction Center / observed solar cycle indices",
        "https://www.swpc.noaa.gov/products/solar-cycle-progression",
        "https://services.swpc.noaa.gov/json/solar-cycle/observed-solar-cycle-indices.json",
        "Monthly SWPC sunspot number from 1997. The smoothed series lags observations.",
        "Only observed_swpc_ssn and smoothed_swpc_ssn. Negative source sentinels omitted.",
    ],
};

struct Archive {
    first: usize,
    rows: Vec<[Option<Sample>; 13]>,
}
impl Archive {
    fn value(&self, year: usize, month: usize) -> Option<Sample> {
        self.rows.get(year.checked_sub(self.first)?)?[month]
    }
    fn last(&self) -> usize {
        self.first + self.rows.len() - 1
    }
    fn latest(&self) -> (usize, usize) {
        let row = self.rows.last().unwrap();
        (
            self.last(),
            if row[0].is_some() {
                0
            } else {
                row.iter().rposition(Option::is_some).unwrap()
            },
        )
    }
}

fn archives() -> &'static [Archive] {
    static DATA: LazyLock<Vec<Archive>> = LazyLock::new(|| {
        let mut data: Vec<_> = (0..(SEA.first + SEA.places.len()) * 3)
            .map(|_| Archive {
                first: BASE,
                rows: Vec::new(),
            })
            .collect();
        let bytes = inflate_zlib(include_bytes!(concat!(
            env!("WORLDDATA_FIXTURES_DIR"),
            "/atlas/monthly.z"
        )));
        assert!(bytes.len().is_multiple_of(16));
        for r in bytes.as_chunks::<16>().0 {
            let stream = &mut data[r[0] as usize * 3 + r[1] as usize];
            let date = u16::from_le_bytes([r[2], r[3]]) as usize;
            let (year, month) = (date / 13, date % 13);
            if stream.rows.len() <= year - BASE {
                stream.rows.resize(year - BASE + 1, [None; 13]);
            }
            let read = |i: usize| f32::from_le_bytes(r[i..i + 4].try_into().unwrap());
            stream.rows[year - BASE][month] = Some(Sample {
                value: read(4),
                low: read(8),
                high: read(12),
            });
        }
        for stream in &mut data {
            let offset = stream
                .rows
                .iter()
                .position(|r| r.iter().any(Option::is_some))
                .unwrap_or(0);
            stream.rows.drain(..offset);
            stream.first += offset;
        }
        data
    });
    &DATA
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub(crate) struct State {
    site: Option<usize>,
    metric: usize,
    year: usize,
    month: usize,
    pub flat: bool,
    pub(super) tour: Option<u64>,
}
impl State {
    pub(super) fn place(self) -> usize {
        self.site.unwrap_or(0)
    }
    pub(super) fn retarget(&mut self, g: Group, index: usize) {
        self.tour = None;
        self.locate(g, index);
    }
    fn archive(self, g: Group) -> &'static Archive {
        if g.record == Record::Regional {
            return regional::archive(self.place(), self.metric);
        }
        &archives()[(g.first + self.place()) * 3 + self.metric]
    }
    pub(super) fn locate(&mut self, g: Group, index: usize) {
        let site = index.min(g.places.len().saturating_sub(1));
        if self.site != Some(site) {
            let keep = g.record == Record::Regional && self.site.is_some();
            self.site = Some(site);
            if !keep {
                (self.year, self.month) = self.archive(g).latest();
            }
        }
    }
    fn at(mut self, g: Group, tick: u64) -> Self {
        let a = self.archive(g);
        self.year = a.first + chart::tour(self.year - a.first, a.rows.len(), self.tour, tick, 32);
        self
    }
    pub(super) fn action(&mut self, g: Group, op: WidgetOp, tick: u64) {
        *self = self.at(g, tick);
        let a = self.archive(g);
        self.tour = (op == WidgetOp::Tour && self.tour.is_none()).then_some(tick);
        match op {
            WidgetOp::Item(d) => {
                self.year = self
                    .year
                    .saturating_add_signed(d.into())
                    .clamp(a.first, a.last())
            }
            WidgetOp::Tab(d) => {
                self.metric = cycle(self.metric, d, g.names.len());
                let next = self.archive(g);
                self.year = self.year.clamp(next.first, next.last());
            }
            WidgetOp::Zoom(d) => {
                let min = usize::from(matches!(g.record, Record::Solar | Record::Tide));
                self.month = min + cycle(self.month - min, d, 13 - min);
            }
            WidgetOp::View => self.flat = !self.flat,
            WidgetOp::Verb => (self.year, self.month) = a.latest(),
            _ => {}
        }
    }
    pub(super) fn pick(self, g: Group, hit: Hit, st: &SceneState) -> Option<Self> {
        let mut next = self.at(g, st.tick);
        next.tour = None;
        let view = View::new(g, next, hit.area, st.camera);
        if let Some((u, _)) = TIMELINE.hit(hit.point) {
            next.year = view.a.first + chart::nearest(u, view.a.rows.len());
        } else {
            (next.year, next.month) = view.pick(hit.point)?;
        }
        Some(next)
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
        let s = self.at(g, st.tick);
        let v = View::new(g, s, plot.map_or(r, |p| p.area), st.camera);
        let Some(plot) = plot else {
            return v.compact(b, r);
        };
        display::present(b, plot.area, key, (s, v.stage.key()), |f| v.draw(f));
        v.labels(b, plot.area);
        if let Some(summary) = plot.summary {
            return v.compact(b, summary);
        }
        let [title, value, note] = v.lines(false);
        display::header(b, r, &title, &value, &note);
        display::footer(
            b,
            r,
            match g.record {
                Record::Climate => {
                    "Anomaly vs 1961-90   /   Select a month or annual mean   /   Gaps = no report"
                }
                Record::Regional if s.flat => {
                    "Grid = departure from 1991-2020 for each month   /   Timeline = actual   /   CRU-CY ODbL"
                }
                Record::Regional => "Area means   /   Gold line = 1991-2020 mean   /   CRU-CY ODbL",
                Record::Tide => {
                    "Local MSL datum   /   Station-specific heights   /   Inferred months excluded"
                }
                Record::Solar => {
                    "SWPC sunspot number   /   Smoothed readings lag observations   /   Gaps = no report"
                }
            },
        );
    }
}

const TIMELINE: Pane = Pane(0.043, 0.753, 0.958, 0.938);
const GRID: Pane = Pane(0.096, 0.059, 0.904, 0.623);
const Z: f32 = 1.22;
const X: f32 = 2.;
struct View {
    g: Group,
    s: State,
    a: &'static Archive,
    start: usize,
    count: usize,
    scale: Scale,
    base: [Option<f32>; 13],
    stage: Stage,
}
impl View {
    fn new(g: Group, s: State, r: Rect, cam: OrbitCamera) -> Self {
        let a = s.archive(g);
        let count = (if r.height >= 20 { 28 } else { 16 }).min(a.rows.len());
        let start = s
            .year
            .saturating_sub(count / 2)
            .clamp(a.first, a.last() + 1 - count);
        let mut scale = Scale::of(
            a.rows
                .iter()
                .flat_map(|row| row[1..].iter().flatten().map(|x| Sample::exact(x.value))),
        )
        .unwrap();
        let mut base = [None; 13];
        if g.record == Record::Regional {
            base = std::array::from_fn(|m| regional::baseline(a, m));
            if s.flat {
                scale = regional::departures(a, &base);
            }
        }
        let stage = Stage::fit(
            -0.245 + cam.yaw_off,
            (0.56 + cam.pitch_off).clamp(0.27, 0.96),
            Box3D::new(-X, X, 0., 1.18, -Z, Z),
            [0.043, 0.015, 0.956, 0.632],
        );
        Self {
            g,
            s,
            a,
            start,
            count,
            scale,
            base,
            stage,
        }
    }
    fn month(&self) -> &'static str {
        if self.s.month == 0 {
            "YEAR"
        } else {
            MONTHS[self.s.month - 1]
        }
    }
    fn value(&self) -> Option<Sample> {
        self.a.value(self.s.year, self.s.month)
    }
    fn format(&self, v: f32) -> String {
        match self.g.record {
            Record::Climate => format!("{v:+.3}"),
            Record::Regional => format!("{v:.1}"),
            Record::Solar => format!("{v:.2}"),
            Record::Tide => format!("{v:+.3}"),
        }
    }
    fn lines(&self, small: bool) -> [String; 3] {
        let s = self.s;
        let site = self.g.places.get(s.site.unwrap()).map_or("Sun", |p| p.name);
        let val = self
            .value()
            .map_or_else(|| "N/A".into(), |p| self.format(p.value));
        let mode = if !s.flat {
            "RELIEF"
        } else if self.g.record == Record::Regional {
            "vs 91-20"
        } else {
            "GRID"
        };
        let m = self.g.names[s.metric];
        let prev = self
            .a
            .value(s.year - 1, s.month)
            .map_or_else(|| "N/A".into(), |p| self.format(p.value));
        let unit = match (self.g.record, s.metric) {
            (Record::Regional, 1) => "mm",
            (Record::Regional, 2 | 3) => "days",
            _ => self.g.unit,
        };
        let stamp = format!("{} {}", self.month(), s.year);
        if small {
            return [
                format!("{stamp}  {site}"),
                format!("{val} {unit}  {m}"),
                format!("{mode}  Prior {prev}"),
            ];
        }
        let info = match (self.g.record, self.value()) {
            (Record::Climate, Some(p)) if s.metric == 2 => {
                format!("Total uncertainty +/- {:.3}", p.high - p.value)
            }
            (Record::Climate, Some(p)) => format!("95% [{:+.3}, {:+.3}]", p.low, p.high),
            (Record::Regional, _) => self.base[s.month].map_or_else(
                || "No baseline".into(),
                |v| format!("1991-2020 avg {v:.1} {unit}"),
            ),
            (Record::Tide, _) => format!("Station {}", self.g.places[s.site.unwrap()].id),
            _ => format!("{}-{}", self.a.first, self.a.last()),
        };
        [
            format!(
                "{stamp}   {site}  /  {}   {mode}  {}",
                self.g.credit,
                display::mode(s.tour)
            ),
            format!(
                "{m}   {val} {unit}    [{}/{}]",
                s.metric + 1,
                self.g.names.len()
            ),
            format!("{info}   |   Prior year {prev} {unit}"),
        ]
    }
    fn compact(&self, b: &mut Buffer, r: Rect) {
        let [a, v, c] = self.lines(r.height <= 3);
        let area = display::readout(b, r, &[&a, &v, &c]);
        display::plot(
            b,
            area,
            self.month(),
            self.a.rows.len(),
            self.s.year - self.a.first,
            |i| self.a.rows[i][self.s.month].map(|p| p.value),
        );
    }

    fn departure_ink(&self, v: f32) -> Ink {
        let k = inks();
        let (below, above) = if matches!(self.s.metric, 1..=3) {
            (k.warm, k.cool)
        } else {
            (k.cool, k.alert)
        };
        let color = if v < 0. { below } else { above };
        let t = (v.abs() / self.scale.max).clamp(0., 1.);
        lerp_rgb(lerp_rgb(k.wall, color, t.sqrt()), k.text, t.powi(4) * 0.56)
    }
    fn elevation(&self, v: f32) -> f32 {
        0.045 + self.scale.fraction(v) * 1.135
    }
    fn color(&self, v: f32) -> Ink {
        let k = inks();
        if self.g.record == Record::Solar {
            let t = self.scale.fraction(v);
            let yellow = lerp_rgb(k.warm, k.frost, t.powi(4));
            return lerp_rgb(k.violet, yellow, (t * 1.6).min(1.));
        }
        if self.g.record == Record::Regional && self.s.flat {
            return self.departure_ink(v);
        }
        if self.g.record == Record::Regional && matches!(self.s.metric, 1..=3) {
            let t = self.scale.fraction(v);
            let high = if self.s.metric == 3 { k.frost } else { k.cool };
            let (low, mid) = (k.bed, k.blue);
            return if t < 0.5 {
                lerp_rgb(low, mid, t * 2.)
            } else {
                lerp_rgb(mid, high, t * 2. - 1.)
            };
        }
        // Temperature and mean sea level have a meaningful zero reference.
        // High and low water use the range of that station's own record.
        let t = if self.scale.min < 0. && self.scale.max > 0. {
            if v < 0. {
                0.5 - 0.5 * v / self.scale.min
            } else {
                0.5 + 0.5 * v / self.scale.max
            }
        } else {
            self.scale.fraction(v)
        };
        let palette = [k.blue, k.cool, k.shelf, k.warm, k.alert, k.frost];
        let t = t.clamp(0., 1.) * 4.999;
        let i = t as usize;
        lerp_rgb(palette[i], palette[i + 1], t - i as f32)
    }
    fn at(&self, i: usize, m: usize, h: f32) -> Point {
        let x = (m as f32 - 1.) / 11.;
        let z = chart::position(i, self.count);
        self.stage.at((x * 2. - 1.) * X, h, (z * 2. - 1.) * Z)
    }
    fn month_value(&self, i: usize, m: usize) -> Option<f32> {
        let val = self.a.value(self.start + i, m)?.value;
        if self.g.record == Record::Regional && self.s.flat {
            Some(val - self.base[m]?)
        } else {
            Some(val)
        }
    }
    fn pick(&self, p: Point) -> Option<(usize, usize)> {
        if self.s.flat {
            let (x, y) = GRID.hit(p)?;
            return Some((
                self.start + (y * self.count as f32) as usize,
                1 + (x * 12.) as usize,
            ));
        }
        let mut best = 0.055_f32.powi(2);
        let mut selected = None;
        for i in 0..self.count {
            for m in 1..=12 {
                let Some(v) = self.month_value(i, m) else {
                    continue;
                };
                let (x, y) = self.at(i, m, self.elevation(v));
                let d = (p.0 - x).powi(2) + (p.1 - y).powi(2);
                if d < best {
                    best = d;
                    selected = Some((self.start + i, m));
                }
            }
        }
        selected
    }
    fn draw(&self, f: &mut PixelFb) {
        if self.s.flat {
            self.calendar(f);
        } else {
            self.relief(f);
        }
        let k = inks();
        let [left, top, right, bottom] = Pane(0.14, 0.643, 0.86, 0.65).bounds(f);
        for x in left..right {
            let t = (x - left) as f32 / (right - left) as f32;
            let ink = self.color(self.scale.min + (self.scale.max - self.scale.min) * t);
            for y in top..bottom.max(top + 1) {
                f.set_px(x, y, ink[0], ink[1], ink[2], 255);
            }
        }
        let values: Vec<_> = self.a.rows.iter().map(|r| r[self.s.month]).collect();
        let normal = |year| chart::position(year - self.a.first, values.len());
        let lo = TIMELINE.pt(normal(self.start), 0.);
        let hi = TIMELINE.pt(normal(self.start + self.count - 1), 1.);
        if let Some(scale) = Scale::of(values.iter().flatten().copied()) {
            Series {
                values: &values,
                selected: self.s.year - self.a.first,
                ink: k.primary,
            }
            .draw(f, TIMELINE, scale, true);
            if let Some(base) = self.base[self.s.month] {
                let y = scale.y(base);
                for i in 0..35 {
                    line(
                        f,
                        TIMELINE.pt(i as f32 / 35., y),
                        TIMELINE.pt((i as f32 + 0.61) / 35., y),
                        k.warm,
                        0.88,
                    );
                }
            }
        } else {
            chart::frame(f, TIMELINE, 6, 3);
        }
        Pane(lo.0, lo.1, hi.0, hi.1).fill(f, k.cool, 0.07);
        line(f, lo, (hi.0, lo.1), k.cool, 1.);
        for x in [lo.0, hi.0] {
            line(f, (x, lo.1), (x, hi.1), k.cool, 0.58);
        }
    }
    fn calendar(&self, f: &mut PixelFb) {
        let k = inks();
        GRID.fill(f, k.wall, 0.46);
        for i in 0..self.count {
            let active = self.start + i == self.s.year;
            let y = i as f32 / self.count as f32;
            let h = 1. / self.count as f32;
            for m in 1..=12 {
                let x = (m - 1) as f32 / 12.;
                let (l, t) = GRID.pt(x + 0.002, y + 0.05 * h);
                let (r, b) = GRID.pt(x + 1. / 12. - 0.002, y + 0.95 * h);
                if let Some(v) = self.month_value(i, m) {
                    let color = self.color(v);
                    let opacity = if self.g.record == Record::Regional {
                        0.91
                    } else {
                        0.44 + 0.52 * self.scale.fraction(v)
                    };
                    Pane(l, t, r, b).fill(f, color, opacity);
                    line(f, (l, t), (r, t), color, 0.95);
                }
                if active && (self.s.month == m || self.s.month == 0) {
                    line(f, (l, t), (r, t), k.text, 1.);
                    line(f, (l, b), (r, b), k.text, 1.);
                    chart::gem(f, ((l + r) / 2., (t + b) / 2.), k.text);
                }
            }
        }
    }
    fn relief(&self, f: &mut PixelFb) {
        let k = inks();
        let end = self.count - 1;
        quad(
            f,
            [
                self.at(0, 1, 0.),
                self.at(0, 12, 0.),
                self.at(end, 12, 0.),
                self.at(end, 1, 0.),
            ],
            k.wall,
            0.58,
        );
        for m in 1..=12 {
            let ink = if self.s.month == m { k.warm } else { k.edge };
            line(f, self.at(0, m, 0.), self.at(end, m, 0.), ink, 0.62);
        }
        for i in 0..self.count {
            let a = self.at(i, 1, 0.);
            let b = self.at(i, 12, 0.);
            line(f, a, b, k.grid, 0.58);
            for m in 1..12 {
                self.facet(f, i, m);
            }
        }
        // Redraw the selected profile in front, even for a far-side year.
        let i = self.s.year - self.start;
        let mut last = None;
        for m in 1..=12 {
            let Some(v) = self.month_value(i, m) else {
                last = None;
                continue;
            };
            let p = self.at(i, m, self.elevation(v));
            if let Some(prev) = last {
                f.line_aa(px(f, prev), px(f, p), k.primary, 2.3, 4., 0.76, true);
                f.line_aa(px(f, prev), px(f, p), k.text, 0.85, 1., 1., true);
            }
            last = Some(p);
            let (x, y) = px(f, p);
            f.dot_glow(x, y, k.frost, 1.45, 2.7, 1., true);
            if self.s.month == m {
                line(f, p, self.at(i, m, 0.), k.warm, 0.94);
                chart::gem(f, p, k.warm);
            }
        }
    }
    fn facet(&self, f: &mut PixelFb, i: usize, m: usize) {
        let Some(a) = self.month_value(i, m) else {
            return;
        };
        let pa = self.at(i, m, self.elevation(a));
        let Some(b) = self.month_value(i, m + 1) else {
            return;
        };
        let pb = self.at(i, m + 1, self.elevation(b));
        let k = inks();
        let color = self.color((a + b) * 0.5);
        let face = lerp_rgb(k.bed, color, 0.29);
        let bottom = [self.at(i, m + 1, 0.), self.at(i, m, 0.)];
        quad(f, [pa, pb, bottom[0], bottom[1]], face, 0.88);
        let lip = [
            self.at(i, m + 1, self.elevation(b) * 0.91),
            self.at(i, m, self.elevation(a) * 0.91),
        ];
        quad(f, [pa, pb, lip[0], lip[1]], color, 0.28);
        line(f, pa, bottom[1], color, 0.25);
        f.line_aa(px(f, pa), px(f, pb), color, 1.16, 1.75, 0.91, true);
    }
    fn labels(&self, b: &mut Buffer, r: Rect) {
        if r.height < 7 {
            return;
        }
        let k = theme::pal();
        if self.s.flat {
            for (i, name) in MONTHS.iter().enumerate() {
                let l = GRID.pt(i as f32 / 12., 0.).0;
                let h = GRID.pt((i + 1) as f32 / 12., 0.).0;
                tag(
                    b,
                    r,
                    [l, 0.018, h],
                    name,
                    if self.s.month == i + 1 {
                        k.warn
                    } else {
                        k.text
                    },
                );
            }
            let i = self.s.year - self.start;
            let y = GRID.pt(0., (i as f32 + 0.5) / self.count as f32).1;
            tag(b, r, [0., y, 0.093], &self.s.year.to_string(), k.primary);
            for j in (0..self.count).step_by(5) {
                let row = GRID.pt(0., (j as f32 + 0.5) / self.count as f32).1;
                if (row - y).abs() * r.height as f32 > 1.5 {
                    tag(
                        b,
                        r,
                        [0., row, 0.093],
                        &(self.start + j).to_string(),
                        k.muted,
                    );
                }
            }
        } else {
            let lo = self.at(self.count - 1, 1, 0.);
            let hi = self.at(self.count - 1, 12, 0.);
            tag(
                b,
                r,
                [(lo.0 - 0.123).max(0.), lo.1 - 0.014, lo.0],
                "JAN",
                k.text,
            );
            tag(b, r, [hi.0 - 0.13, hi.1 + 0.05, hi.0], "DEC", k.text);
        }
        let range = if self.g.record == Record::Regional && self.s.flat {
            "vs 1991-2020".into()
        } else {
            format!("{}-{}", self.start, self.start + self.count - 1)
        };
        tag(b, r, [0.353, 0.687, 0.647], &range, k.text);
        let low = format!("LO {}", self.format(self.scale.min));
        let high = format!("HI {}", self.format(self.scale.max));
        tag(b, r, [0.01, 0.687, 0.323], &low, k.secondary);
        tag(b, r, [0.677, 0.687, 0.99], &high, k.warn);
        tag(
            b,
            r,
            [0.005, 0.972, 0.123],
            &self.a.first.to_string(),
            k.muted,
        );
        tag(
            b,
            r,
            [0.877, 0.972, 0.995],
            &self.a.last().to_string(),
            k.muted,
        );
        let caption = if self.s.month == 0 {
            "ANNUAL"
        } else {
            self.month()
        };
        tag(
            b,
            r,
            [0.21, 0.972, 0.79],
            &format!("{caption}  /  FULL RECORD"),
            k.primary,
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn published_intervals_and_monthly_gaps_are_preserved() {
        let mut s = State::default();
        s.locate(TEMPERATURE, 0);
        assert_eq!((s.year, s.month), (2025, 0));
        let global = s.archive(TEMPERATURE).value(2025, 0).unwrap();
        assert!(
            (global.value - 1.0732167).abs() < 1e-6
                && global.high > global.value
                && global.low < global.value
        );
        s.action(TEMPERATURE, WidgetOp::Tab(1), 0);
        assert!(s.archive(TEMPERATURE).value(1850, 1).is_none());
        s.action(TEMPERATURE, WidgetOp::Tab(1), 0);
        s.locate(TEMPERATURE, 2);
        let sst = s.archive(TEMPERATURE).value(2025, 1).unwrap();
        assert!((sst.high - sst.value - 0.042344).abs() < 1e-6);
    }

    #[test]
    fn swpc_has_no_sentinel_or_synthetic_endpoints() {
        let mut s = State::default();
        s.locate(SUN, 0);
        assert_eq!((s.year, s.month), (2026, 11));
        assert_eq!(s.archive(SUN).value(2026, 11).unwrap().value, 73.13);
        s.action(SUN, WidgetOp::Tab(1), 0);
        assert!(s.archive(SUN).value(2026, 11).is_none());
        s.action(SUN, WidgetOp::Verb, 0);
        assert_eq!((s.year, s.month), (2026, 5));
        assert!(
            s.archive(SUN)
                .rows
                .iter()
                .flatten()
                .flatten()
                .all(|p| p.value >= 0.)
        );
        s.action(SUN, WidgetOp::Zoom(-1), 0);
        assert_eq!(s.month, 4);
    }

    #[test]
    fn each_coastal_gauge_has_three_real_series_with_no_invented_annual_values() {
        for (i, p) in SEA.places.iter().enumerate() {
            let mut s = State::default();
            s.locate(SEA, i);
            let live = crate::coastal_view::PLACES
                .iter()
                .find(|q| q.id == p.id)
                .unwrap();
            assert_eq!(p.coordinates, live.coordinates);
            for _ in 0..3 {
                assert!(s.archive(SEA).value(s.year, s.month).is_some());
                assert!(s.archive(SEA).rows.iter().all(|r| r[0].is_none()));
                s.action(SEA, WidgetOp::Tab(1), 0);
                s.action(SEA, WidgetOp::Verb, 0);
            }
        }
        let a = &archives()[SEA.first * 3];
        assert_eq!(a.value(2025, 12).unwrap().value, 0.101);
    }
}
