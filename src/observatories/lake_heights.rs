//! SWOT LakeSP and RiverSP observations. Elevation moves a static reference
//! outline or reach line. Neither implies a depth or a pass footprint.
use std::sync::OnceLock;

use crate::{
    holo::{
        color_rgb,
        fb::PixelFb,
        stage25d::{self, Box3D},
    },
    input::OrbitCamera,
    keymap::WidgetOp,
    places::Place,
    scenes::SceneState,
    theme::{self, AMBER, MINT, MUTED, TEAL, bold, fg},
};
use ratatui::{buffer::Buffer, layout::Rect};

use super::display::{self, Pane, Point, Stage, fill, inks, label, line, px};

mod lakes {
    use crate::places::Place;
    include!(concat!(
        env!("WORLDDATA_FIXTURES_DIR"),
        "/lake_heights/catalog.in"
    ));
    pub(super) const PACKED: &[u8] = include_bytes!(concat!(
        env!("WORLDDATA_FIXTURES_DIR"),
        "/lake_heights/passes.z"
    ));
}

mod rivers {
    use crate::places::Place;
    include!(concat!(
        env!("WORLDDATA_FIXTURES_DIR"),
        "/lake_heights/rivers.in"
    ));
    pub(super) const PACKED: &[u8] = include_bytes!(concat!(
        env!("WORLDDATA_FIXTURES_DIR"),
        "/lake_heights/rivers.z"
    ));
}

const LAKES: usize = lakes::PLACES.len();
pub(crate) const PLACES: &[Place] = &{
    let mut all = [lakes::PLACES[0]; LAKES + rivers::PLACES.len()];
    let mut i = 0;
    while i < all.len() {
        all[i] = if i < LAKES {
            lakes::PLACES[i]
        } else {
            rivers::PLACES[i - LAKES]
        };
        i += 1;
    }
    all
};

fn unpack(index: usize) -> String {
    let (packed, offsets, i) = if index < LAKES {
        (lakes::PACKED, lakes::OFFSETS, index)
    } else {
        (rivers::PACKED, rivers::OFFSETS, index - LAKES)
    };
    crate::asset_codec::inflate_zlib_str(&packed[offsets[i]..offsets[i + 1]])
}

pub(super) const BANDS: (u16, u16) = (3, 1);
pub(super) const KEYS: crate::keymap::WidgetKeys =
    super::keys("Year", "Pass", "Measure", "Median", None);
pub(super) const SOURCES: &[&str] = &[
    "NASA / CNES SWOT / LAKESP AND RIVERSP / VERSION D",
    "https://doi.org/10.5067/SWOT-LAKESP-D",
    "https://doi.org/10.5067/SWOT-RIVERSP-D",
    "Water surface elevation (WSE) in metres relative to EGM2008. U is reported uncertainty. Heights use each site's sample median.",
    "Lakes use Q0 only. Detected water area can be partial. A rounded zero does not indicate perfect accuracy.",
    "River widths in metres. Q1 SUSPECT passes can contain large errors. See Version D release note 390.",
    "Natural Earth shoreline and SWORD reach geometry are static references. No bottom, inundation or discharge data.",
    "https://podaac.github.io/hydrocron/",
];

// All plots share the same elapsed-time scale, including leap day 2024.
const START: f32 = 181.;
const STOP: f32 = 1449.;
const YEARS: [f32; 5] = [START, 365., 731., 1096., STOP];
const CHART: Pane = Pane(0.48, 0.19, 0.96, 0.71);
const MAP: Pane = Pane(0.025, 0.12, 0.393, 0.81);
const INSET: f32 = 0.025;

struct Reach {
    width_u: f64,
    fraction: f64,
    cycle: u16,
    track: u16,
    suspect: bool,
}

impl Reach {
    fn parse(mut f: std::str::Split<'_, char>) -> Option<Self> {
        Some(Self {
            width_u: f.next()?.parse().unwrap(),
            fraction: f.next().unwrap().parse().unwrap(),
            cycle: f.next().unwrap().parse().unwrap(),
            track: f.next().unwrap().parse().unwrap(),
            suspect: match f.next().unwrap() {
                "0" => false,
                "1" => true,
                _ => panic!("invalid RiverSP flag"),
            },
        })
    }

    fn quality(&self) -> &'static str {
        if self.suspect {
            "Q1 SUSPECT"
        } else {
            "Q0 GOOD"
        }
    }
}

struct Pass {
    utc: String,
    day: f32,
    wse: f64,
    uncertainty: f64,
    extent: f64,
    river: Option<Reach>,
    partial: bool,
    dynamic_ice: bool,
}
impl Pass {
    fn parse(s: &str) -> Self {
        let mut fields = s.split(',');
        let utc = fields.next().unwrap().to_owned();
        let mut read = || fields.next().unwrap().parse::<f64>().unwrap();
        Self {
            utc,
            day: (read() / 86400.) as f32,
            wse: read(),
            uncertainty: read(),
            extent: read(),
            partial: read() == 1.,
            dynamic_ice: read() == 0.,
            river: Reach::parse(fields),
        }
    }

    fn coverage(&self) -> &'static str {
        if let Some(reach) = &self.river {
            return reach.quality();
        }
        if self.partial { "PARTIAL" } else { "FULL" }
    }

    fn size_u(&self) -> f64 {
        self.river.as_ref().map_or(0., |r| r.width_u)
    }

    fn dimensions(&self) -> String {
        if let Some(r) = &self.river {
            return format!(
                "{} / Width {:.1} +/- {:.2} m / {:.1}% nodes",
                r.quality(),
                self.extent,
                r.width_u,
                100. * r.fraction
            );
        }
        format!("{} / {:.2} km2 detected / Q0", self.coverage(), self.extent)
    }

    fn wse_text(&self) -> String {
        let precision = if self.river.is_some() { 4 } else { 3 };
        format!(
            "WSE {:.*} m EGM2008 / {}",
            precision,
            self.wse,
            self.uncertainty()
        )
    }

    fn uncertainty(&self) -> String {
        if self.uncertainty == 0. {
            "U rounded 0.000 m".into()
        } else {
            format!(
                "U {:.*} m",
                if self.river.is_some() { 5 } else { 3 },
                self.uncertainty
            )
        }
    }

    fn u(&self) -> f32 {
        elapsed(self.day)
    }
}

fn elapsed(day: f32) -> f32 {
    INSET + (1. - 2. * INSET) * (day - START) / (STOP - START)
}

struct Series {
    id: String,
    rings: Vec<Vec<Point>>,
    samples: Vec<Pass>,
    median: f64,
    height: f64,
    max_extent: f64,
}

fn vertex(s: &str) -> Point {
    let (x, z) = s.split_once(',').unwrap();
    (
        x.parse::<f32>().unwrap() / 10000.,
        z.parse::<f32>().unwrap() / 10000.,
    )
}

impl Series {
    fn load(index: usize) -> Self {
        let text = unpack(index);
        let (shape, rows) = text.split_once("\n\n").unwrap();
        let mut lines = shape.lines();
        let id = lines.next().unwrap().to_owned();
        let rings = lines
            .map(|row| row.split_whitespace().map(vertex).collect())
            .collect();
        let samples: Vec<_> = rows.lines().map(Pass::parse).collect();
        let mut levels: Vec<_> = samples.iter().map(|p| p.wse).collect();
        levels.sort_by(f64::total_cmp);
        let n = levels.len();
        let median = (levels[(n - 1) / 2] + levels[n / 2]) * 0.5;
        let height = samples
            .iter()
            .map(|p| (p.wse - median).abs() + p.uncertainty)
            .fold(0.01, f64::max)
            * 1.08;
        let max_extent = samples
            .iter()
            .map(|p| p.extent + p.size_u())
            .fold(0., f64::max)
            * 1.08;
        Self {
            id,
            rings,
            samples,
            median,
            height,
            max_extent,
        }
    }

    fn nearest(&self, target: f32) -> usize {
        self.samples
            .iter()
            .enumerate()
            .min_by(|(_, a), (_, b)| (a.u() - target).abs().total_cmp(&(b.u() - target).abs()))
            .unwrap()
            .0
    }

    fn median_pass(&self) -> usize {
        self.samples
            .iter()
            .enumerate()
            .min_by(|(_, a), (_, b)| {
                (a.wse - self.median)
                    .abs()
                    .total_cmp(&(b.wse - self.median).abs())
            })
            .unwrap()
            .0
    }

    fn value(&self, p: &Pass, size: bool) -> f64 {
        if size { p.extent } else { p.wse - self.median }
    }

    fn point(&self, p: &Pass, size: bool) -> Point {
        let v = if size {
            1. - p.extent / self.max_extent
        } else {
            0.5 - 0.5 * (p.wse - self.median) / self.height
        };
        CHART.pt(p.u(), v as f32)
    }
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, Hash)]
pub(crate) struct Ctrl {
    place: u16,
    pass: u16,
    size: bool,
    tour: Option<u64>,
}

impl Ctrl {
    pub(super) fn locate(&mut self, index: usize) {
        let place = if index < PLACES.len() {
            index as u16
        } else {
            0
        };
        if self.place != place {
            self.place = place;
            self.pass = 0;
            self.tour = None;
        }
    }

    pub(super) fn is_3d(self) -> bool {
        true
    }

    fn data(self) -> &'static Series {
        static DATA: [OnceLock<Series>; PLACES.len()] = [const { OnceLock::new() }; PLACES.len()];
        let i = usize::from(self.place);
        DATA[i].get_or_init(|| Series::load(i))
    }

    fn place(self) -> Place {
        PLACES[usize::from(self.place)]
    }

    fn sample(self) -> &'static Pass {
        &self.data().samples[usize::from(self.pass)]
    }

    fn resolved(mut self, tick: u64) -> Self {
        if let Some(t) = self.tour {
            let step = tick.saturating_sub(t) / 15;
            self.pass = ((u64::from(self.pass) + step) % self.data().samples.len() as u64) as u16;
        }
        self
    }

    pub(super) fn set(&mut self, index: usize, _tick: u64) {
        self.pass = index.min(self.data().samples.len() - 1) as u16;
        self.tour = None;
    }

    fn year(self, d: i8) -> usize {
        let year = YEARS.partition_point(|&day| day <= self.sample().day) - 1;
        let target = (year as i8 + d).rem_euclid(4) as usize;
        self.data()
            .samples
            .partition_point(|p| p.day < YEARS[target])
    }

    pub(super) fn action(&mut self, op: WidgetOp, tick: u64) {
        let current = self.resolved(tick);
        match op {
            WidgetOp::Tab(d) => self.set(current.year(d), tick),
            WidgetOp::Item(d) => {
                let n = self.data().samples.len() as i32;
                self.set(
                    (i32::from(current.pass) + i32::from(d)).rem_euclid(n) as usize,
                    tick,
                );
            }
            WidgetOp::View => self.size = !self.size,
            WidgetOp::Verb => self.set(self.data().median_pass(), tick),
            WidgetOp::Tour => {
                *self = current;
                self.tour = self.tour.is_none().then_some(tick);
            }
            _ => {}
        }
    }

    fn title(self) -> &'static str {
        if !self.size {
            return "HEIGHT FROM MEDIAN / m";
        }
        if self.sample().river.is_some() {
            "REACH WIDTH / m"
        } else {
            "DETECTED WATER / km2"
        }
    }

    fn value(self) -> String {
        let p = self.sample();
        if !self.size {
            return format!("{:+.3} m", p.wse - self.data().median);
        }
        if p.river.is_some() {
            format!("{:.1} m", p.extent)
        } else {
            format!("{:.2} km2", p.extent)
        }
    }

    fn compact_title(self) -> String {
        let p = self.sample();
        let measure = match (self.size, p.river.is_some()) {
            (false, _) => "vs median",
            (true, false) => "detected",
            (true, true) => "width",
        };
        if let Some(reach) = &p.river {
            format!(
                "{} / {} {measure} / {}",
                reach.quality(),
                self.value(),
                self.place().name
            )
        } else {
            format!("{} {measure} / {}", self.value(), self.place().name)
        }
    }
}

fn stage(cam: OrbitCamera, area: Rect) -> Stage {
    Stage::fit(
        (-0.18 + cam.yaw_off * 0.62).clamp(-1., 1.),
        (0.84 + cam.pitch_off * 0.5).clamp(0.32, 1.04),
        Box3D::new(-0.57, 0.57, -0.25, 0.25, -0.57, 0.57),
        [MAP.0, MAP.1, MAP.2, MAP.3],
    )
    .fitted(area, (0., 0., 0.))
}

type Ink = [u8; 3];

fn outline(f: &mut PixelFb, s: Stage, lake: &Series, h: f32, color: Ink, solid: bool) {
    let rings: Vec<Vec<_>> = lake
        .rings
        .iter()
        .map(|ring| ring.iter().map(|&(x, z)| px(f, s.at(x, h, z))).collect())
        .collect();
    if solid {
        let refs: Vec<_> = rings.iter().map(Vec::as_slice).collect();
        let k = inks();
        f.fill_poly_even_odd(&refs, 0, f.h, |f, y, l, r| {
            let t = 1. - y as f32 / f.h as f32;
            let base = stage25d::lerp_rgb(k.ocean, color, 0.12 + 0.55 * t);
            let ink = if y % 5 == 0 {
                stage25d::lerp_rgb(base, k.frost, 0.15)
            } else {
                base
            };
            f.blend_span_u8(y, l, r, ink, 235);
        });
    }
    for ring in rings {
        for edge in ring.windows(2) {
            f.line_aa(
                edge[0],
                edge[1],
                color,
                0.58,
                1.45,
                if solid { 0.96 } else { 0.51 },
                false,
            );
        }
    }
}

fn reach_line(f: &mut PixelFb, s: Stage, line: &[Point], h: f32, ink: Ink) {
    for edge in line.windows(2) {
        let [(x, z), (xx, zz)] = [edge[0], edge[1]];
        let a = px(f, s.at(x, h, z));
        let b = px(f, s.at(xx, h, zz));
        f.line_aa(a, b, ink, 1.15, 3.8, 0.95, false);
    }
    for &(x, z) in [line.first().unwrap(), line.last().unwrap()] {
        let (cx, cy) = px(f, s.at(x, h, z));
        f.ring_aa(cx, cy, 4., ink, 0.82, 1.6, 0.96, false);
    }
}

fn surface(f: &mut PixelFb, s: Stage, c: Ctrl) {
    let k = inks();
    let a = c.data();
    let h = (0.23 * (c.sample().wse - a.median) / a.height) as f32;
    let ink = if h >= 0. { k.primary } else { k.cool };
    // North is the negative z direction on the rotated grid.
    let origin = s.at(0., 0., 0.);
    let north = s.at(0., 0., -0.12);
    let tip = (0.336 + north.0 - origin.0, 0.12 + north.1 - origin.1);
    line(f, (0.336, 0.12), tip, k.frost, 0.9);
    for x in [-0.022, 0.022] {
        let side = s.at(x, 0., -0.075);
        line(
            f,
            tip,
            (0.336 + side.0 - origin.0, 0.12 + side.1 - origin.1),
            k.frost,
            0.92,
        );
    }
    for i in -4..=4 {
        let t = i as f32 / 8.;
        line(f, s.at(t, 0., -0.5), s.at(t, 0., 0.5), k.cool, 0.22);
        line(f, s.at(-0.5, 0., t), s.at(0.5, 0., t), k.cool, 0.22);
    }
    // Vertical ties show the exaggerated excursion from the sample median.
    // There is no solid extrusion or implied lake bed.
    let rim = &a.rings[0];
    for &(x, z) in rim.iter().step_by((rim.len() / 12).max(1)) {
        line(f, s.at(x, 0., z), s.at(x, h, z), ink, 0.43);
    }
    if c.sample().river.is_some() {
        reach_line(f, s, rim, 0., k.warm);
        reach_line(f, s, rim, h, ink);
        return;
    }
    if h >= 0. {
        outline(f, s, a, 0., k.warm, false);
    }
    outline(f, s, a, h, ink, true);
    if h < 0. {
        outline(f, s, a, 0., k.warm, false);
    }
}

fn axes(f: &mut PixelFb, size: bool) {
    let k = inks();
    fill(f, CHART, k.bed, 0.82);
    for day in YEARS {
        let x = elapsed(day);
        line(f, CHART.pt(x, 0.), CHART.pt(x, 1.), k.cool, 0.31);
    }
    for i in 0..=8 {
        let y = i as f32 / 8.;
        if i == 4 && !size {
            line(f, CHART.pt(0., y), CHART.pt(1., y), k.warm, 0.78);
        } else {
            line(f, CHART.pt(0., y), CHART.pt(1., y), k.cool, 0.19);
        }
    }
}

fn plot(f: &mut PixelFb, c: Ctrl) {
    let a = c.data();
    let k = inks();
    axes(f, c.size);
    let rad = (f.h as f32 * 0.006).clamp(0.85, 3.1);
    for p in &a.samples {
        let (x, y) = a.point(p, c.size);
        let u = if c.size {
            p.size_u() / a.max_extent
        } else {
            0.5 * p.uncertainty / a.height
        };
        let u = u as f32 * (CHART.3 - CHART.1);
        if u > 0. {
            line(f, (x, y - u), (x, y + u), k.text, 0.75);
        }
        let (x, y) = px(f, (x, y));
        if p.river.as_ref().is_some_and(|r| r.suspect) {
            f.ring_aa(x, y, rad, k.warm, 0.76, 1.45, 0.94, false);
        } else if p.partial {
            f.ring_aa(x, y, rad, k.cool, 0.67, 1.45, 0.94, false);
        } else {
            f.dot_glow(x, y, k.primary, rad, rad + 1.5, 1., false);
        }
    }
    let p = c.sample();
    let tip = a.point(p, c.size);
    line(f, (tip.0, CHART.1), (tip.0, CHART.3), k.warm, 0.92);
    let (x, y) = px(f, tip);
    f.ring_aa(x, y, rad * 2.6, k.warm, 1., 2.6, 1., false);
    f.dot_glow(x, y, k.text, rad, rad + 1.5, 1., false);
}

fn draw(f: &mut PixelFb, c: Ctrl, s: Stage) {
    let pal = theme::pal();
    f.fill_bg(color_rgb(pal.night_bg));
    let k = inks();
    fill(f, Pane(0.015, 0.04, 0.397, 0.96), k.panel, 0.82);
    surface(f, s, c);
    plot(f, c);
    stage25d::draw_chamber_frame(f, color_rgb(pal.edge), color_rgb(pal.primary));
}

fn labels(b: &mut Buffer, r: Rect, c: Ctrl) {
    let a = c.data();
    let p = c.sample();
    let river = p.river.is_some();
    let kind = if river {
        "SWOT / RIVER REACH"
    } else {
        "SWOT / LAKE HEIGHT"
    };
    label(b, r, (0.036, 0.06), kind, bold(TEAL));
    label(b, r, (0.281, 0.06), "N", bold(TEAL));
    label(
        b,
        r,
        (0.036, 0.811),
        &format!("{:+.3} m from median", p.wse - a.median),
        bold(MINT),
    );
    label(
        b,
        r,
        (0.036, 0.902),
        &format!("Median {:.4} m", a.median),
        bold(AMBER),
    );
    label(b, r, (CHART.0, 0.06), c.title(), bold(TEAL));
    let scale = if c.size {
        [a.max_extent, a.max_extent / 2., 0.]
    } else {
        [a.height, 0., -a.height]
    };
    for (i, value) in scale.into_iter().enumerate() {
        let text = if c.size {
            format!("{value:.0}")
        } else {
            format!("{value:.2}")
        };
        let x = CHART.0 - (text.len() + 1) as f32 / f32::from(r.width);
        label(b, r, (x, CHART.pt(0., i as f32 * 0.5).1), &text, fg(MUTED));
    }
    for (i, day) in YEARS.iter().take(4).enumerate() {
        label(
            b,
            r,
            CHART.pt(elapsed(*day), 1.08),
            ["Jul23", "2024", "2025", "2026"][i],
            fg(MUTED),
        );
    }
    label(
        b,
        r,
        (CHART.0, 0.83),
        &format!(
            "Pass {} of {} / {}",
            c.pass + 1,
            a.samples.len(),
            p.coverage()
        ),
        bold(MINT),
    );
    label(
        b,
        r,
        (CHART.0, 0.91),
        if river {
            "Open rings show Q1 suspect passes"
        } else {
            "Open rings show partial coverage"
        },
        fg(MUTED),
    );
}

fn compact(b: &mut Buffer, r: Rect, c: Ctrl) {
    let a = c.data();
    let p = c.sample();
    if r.height <= 3
        && r.width >= 16
        && let Some(reach) = &p.river
    {
        let metric = if c.size { "width" } else { "vs median" };
        display::readout(
            b,
            r,
            &[
                &format!("{} / {}", reach.quality(), c.place().name),
                &format!("{} {metric}", c.value()),
                &format!("{} / {:.0}% nodes", &p.utc[..10], reach.fraction * 100.),
            ],
        );
        return;
    }
    let plot = display::readout(
        b,
        r,
        &[
            &c.compact_title(),
            &format!("{} / {}", &p.utc[..10], p.coverage()),
            &p.wse_text(),
            &format!("Median {:.4} m / EGM2008", a.median),
            &p.dimensions(),
            &format!("SWOT / {} / {}", a.id, p.utc),
        ],
    );
    display::scatter(
        b,
        plot,
        c.title(),
        a.samples.len(),
        usize::from(c.pass),
        |i| a.samples[i].u(),
        |i| Some(a.value(&a.samples[i], c.size) as f32),
    );
}

pub(super) fn render(b: &mut Buffer, r: Rect, st: &SceneState) {
    let c = Ctrl::read(st).resolved(st.tick);
    let Some(plot) = Ctrl::canvas(r, st) else {
        return compact(b, r, c);
    };
    let s = stage(st.camera, plot.area);
    display::present(b, plot.area, Ctrl::TAG, (c, s.key()), |f| draw(f, c, s));
    if let Some(summary) = plot.summary {
        return compact(b, summary, c);
    }
    let p = c.sample();
    let place = c.place();
    let ice = if p.dynamic_ice { "ICE 0" } else { "ICE CLIM 0" };
    let kind = if p.river.is_some() {
        "RIVERSP"
    } else {
        "LAKESP"
    };
    display::header(
        b,
        r,
        &format!(
            "{} / {} / SWOT {kind} D / {}",
            place.name,
            place.region,
            display::mode(c.tour)
        ),
        &format!("{} / {}", p.utc, p.wse_text()),
        &format!("{} / {ice} / ID {}", p.dimensions(), c.data().id),
    );
    labels(b, plot.area, c);
    if let Some(reach) = &p.river {
        return display::footer(
            b,
            r,
            &format!(
                "Static SWORD line / height exaggerated / cycle {:03} pass {:03} / bars show uncertainty",
                reach.cycle, reach.track
            ),
        );
    }
    let note = if c.size {
        "Pass footprint varies. Detected area can cover only part of the mapped lake."
    } else {
        "Static outline / height exaggerated / bars show reported uncertainty / UTC passes"
    };
    display::footer(b, r, note);
}

pub(super) fn pick(hit: display::Hit, st: &SceneState) -> Option<usize> {
    let (u, _) = CHART.hit(hit.point)?;
    Some(Ctrl::read(st).data().nearest(u))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn changing_terminal_shape_keeps_the_map_scale_equal_in_both_axes() {
        for (width, height) in [(88, 55), (212, 21), (48, 9)] {
            let area = Rect::new(0, 0, width, height);
            let (w, h) = display::pixels(area);
            let s = stage(OrbitCamera::default(), area);
            let (cx, cy) = s.at(0., 0., 0.);
            let (mx, my) = MAP.pt(0.5, 0.5);
            assert!((cx - mx).abs() + (cy - my).abs() < 1e-5);
            // The rows of a scaled orthographic projection have equal length.
            let axes = [s.at(1., 0., 0.), s.at(0., 1., 0.), s.at(0., 0., 1.)];
            let sx = axes.iter().map(|p| (p.0 - cx).powi(2)).sum::<f32>().sqrt();
            let sy = axes.iter().map(|p| (p.1 - cy).powi(2)).sum::<f32>().sqrt();
            assert!((sx * w as f32 - sy * h as f32).abs() < 1e-3);
        }
    }

    #[test]
    fn titicaca_records_dates_and_reported_uncertainties() {
        let mut c = Ctrl::default();
        let a = c.data();
        assert_eq!(a.id, "6640022783");
        assert_eq!(a.samples.len(), 149);
        // Hydrocron reports quality 0 but fill values for WSE and uncertainty.
        assert!(!a.samples.iter().any(|p| p.utc == "2024-09-06T18:03:12Z"));
        assert_eq!(c.sample().utc, "2023-07-27T09:23:44Z");
        assert_eq!(c.sample().extent, 2915.283319);
        assert_eq!(c.sample().wse, 3809.807);
        assert_eq!(c.sample().uncertainty, 0.003);
        assert_eq!(a.median, 3809.91);
        assert_eq!(c.value(), "-0.103 m");
        assert!(a.samples.iter().all(|p| p.partial));
        c.action(WidgetOp::Verb, 0);
        assert_eq!(c.sample().utc, "2025-09-17T07:34:36Z");
        assert_eq!(c.sample().uncertainty, 0.);
        c.set(usize::MAX, 0);
        assert_eq!(c.sample().utc, "2026-11-08T14:36:10Z");
    }

    #[test]
    fn each_archive_has_a_shape_a_unique_series_and_usable_chart_scales() {
        assert_eq!(LAKES, 79);
        let mut c = Ctrl::default();
        let mut total = 0;
        let mut partial = 0;
        for (i, place) in lakes::PLACES.iter().enumerate() {
            c.locate(i);
            let lake = c.data();
            assert!(place.url.contains(&lake.id));
            assert!(
                lake.rings
                    .iter()
                    .all(|r| r.len() >= 4 && r.first() == r.last())
            );
            assert!(lake.samples.windows(2).all(|s| s[0].utc < s[1].utc));
            assert!(lake.samples.len() >= 24);
            for p in &lake.samples {
                total += 1;
                partial += usize::from(p.partial);
                assert!(CHART.hit(lake.point(p, false)).is_some());
                assert!(CHART.hit(lake.point(p, true)).is_some());
                assert!((p.wse - lake.median).abs() + p.uncertainty <= lake.height);
                assert!((0.0..=0.25).contains(&p.uncertainty));
                assert!(!p.dynamic_ice);
            }
        }
        assert_eq!((total, partial), (6809, 5797));
    }

    #[test]
    fn years_passes_tour_and_view_use_the_current_lake() {
        let mut c = Ctrl::default();
        for index in 0..PLACES.len() {
            c.locate(index);
            assert_eq!(c.pass, 0);
            c.action(WidgetOp::Tab(-1), 0);
            assert!(c.sample().utc.starts_with("2026"));
            c.action(WidgetOp::Tab(1), 0);
            assert_eq!(c.pass, 0);
            c.action(WidgetOp::Tour, 1);
            assert_eq!(c.resolved(31).pass, 2);
            c.action(WidgetOp::Item(-1), 31);
            c.locate(index);
            assert_eq!(c.pass, 1);
            assert!(c.tour.is_none());
        }
        c.locate(usize::MAX);
        assert_eq!(c, Ctrl::default());
        c.action(WidgetOp::View, 0);
        assert_eq!(c.value(), "2915.28 km2");
    }

    #[test]
    fn river_lines_remain_open_and_width_is_never_lake_area() {
        let mut c = Ctrl::default();
        let mut quality = [0; 2];
        assert_eq!(rivers::PLACES.len(), 128);
        for index in LAKES..PLACES.len() {
            c.locate(index);
            let a = c.data();
            assert!(c.place().url.contains(&a.id));
            assert_eq!(a.rings.len(), 1);
            assert_ne!(a.rings[0].first(), a.rings[0].last());
            assert!(a.samples.windows(2).all(|s| s[0].utc < s[1].utc));
            for p in &a.samples {
                let info = p.river.as_ref().unwrap();
                quality[usize::from(info.suspect)] += 1;
                assert!((0.8..=1.).contains(&info.fraction));
                assert!((0.0..=0.25).contains(&p.uncertainty));
                assert!((0.0..=p.extent * 0.2).contains(&info.width_u));
                assert!(p.extent > 0.);
                assert!(!p.partial);
                assert!(!p.dynamic_ice);
                assert!(CHART.hit(a.point(p, true)).is_some());
                assert!(CHART.hit(a.point(p, false)).is_some());
                assert!(!p.dimensions().contains("km2"));
            }
        }
        assert_eq!(quality, [10, 10192]);
    }

    #[test]
    fn amazon_screened_pass_is_explicitly_suspect_even_in_a_tiny_tile() {
        let mut c = Ctrl::default();
        let index = PLACES
            .iter()
            .position(|p| p.url.contains("62235900021"))
            .unwrap();
        c.locate(index);
        let pass = c.sample();
        assert_eq!(pass.utc, "2023-07-27T20:37:46Z");
        assert_eq!(pass.wse, 5.9351);
        assert_eq!(pass.uncertainty, 0.09108);
        assert_eq!(pass.extent, 6284.485678);
        assert_eq!(pass.size_u(), 2.414222);
        assert_eq!(pass.coverage(), "Q1 SUSPECT");
        c.action(WidgetOp::View, 0);
        assert_eq!(c.value(), "6284.5 m");
        for (w, h) in [(16, 1), (24, 3), (72, 15)] {
            let r = Rect::new(1, 2, w, h);
            let mut b = Buffer::empty(r);
            compact(&mut b, r, c);
            let text: String = b.content.iter().map(|cell| cell.symbol()).collect();
            assert!(text.contains("Q1 SUSPECT"));
            assert!(!text.contains("km2"));
        }
    }

    #[test]
    fn pointer_uses_elapsed_time_and_never_invents_an_observation() {
        let mut track = crate::tracking::Tracking::default();
        track.place = 1;
        let snapshots = std::collections::BTreeMap::new();
        let st = SceneState::demo_for_test(&snapshots, &track);
        let a = Ctrl::read(&st).data();
        let p = &a.samples[0];
        assert_eq!(p.utc, "2023-08-08T06:44:11Z");
        let first_gap = a.samples[1].day - p.day;
        let point = CHART.pt(elapsed(p.day + first_gap * 0.1), 0.5);
        let area = Rect::new(5, 3, 100, 24);
        assert_eq!(pick(display::Hit { area, point }, &st), Some(0));
        let point = CHART.pt(0.999, 0.5);
        assert_eq!(
            pick(display::Hit { area, point }, &st),
            Some(a.samples.len() - 1)
        );
        let point = MAP.pt(0.5, 0.5);
        assert_eq!(pick(display::Hit { area, point }, &st), None);
    }
}
