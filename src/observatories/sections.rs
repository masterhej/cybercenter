//! Repeat sections in the GO-SHIP Easy Ocean grid. Pressure increases downwards.
//! Keep each survey's mask, date interval and section number together.
use super::{
    comparison as chart,
    display::{self, Hit, Inks, Pane, Point, inks, line, px, tag},
    history::{Scale, cycle},
    world::globe,
};
use crate::{
    asset_codec::inflate_zlib,
    holo::{
        fb::PixelFb,
        grid::Plot,
        stage25d::{lerp_rgb, scale_rgb},
    },
    input::OrbitCamera,
    keymap::WidgetOp,
    places::Place,
    scenes::SceneState,
    theme,
};
use ratatui::{buffer::Buffer, layout::Rect};
use std::{ops::Range, sync::OnceLock};

const LINK: &str = "https://zenodo.org/records/16991635";
pub(super) const KEYS: crate::keymap::WidgetKeys =
    super::keys("Field", "Pressure", "Upper", "Survey", Some("Column"));
#[derive(Clone, Copy)]
pub(super) struct Group {
    pub places: &'static [Place],
    pub sources: &'static [&'static str],
}
pub(super) const HYDROGRAPHY: Group = Group {
    places: PLACES,
    sources: &[
        "GO-SHIP Easy Ocean, Katsumata et al. / 2025 update / CC BY 4.0",
        LINK,
        "https://doi.org/10.1038/s41597-022-01212-1",
        "Gridded sections sampled along a nominal line. Pressure (dbar) increases downward.",
        "ITS-90 temperature, PSS-78 practical salinity (unitless), dissolved oxygen in umol/kg.",
        "Missing grid cells and negative oxygen are masked. Surveys are sorted by median sample date.",
        "F advances to the next survey with this field. V enlarges the top 1000 dbar.",
        "Natural Earth coastlines / public domain. The line shows the grid axis, not a vessel track.",
    ],
};
struct Section {
    start: f32,
    fixed: f32,
    along_lat: bool,
    step: f32,
    width: usize,
    span: Range<usize>,
    scales: [f32; 6],
}
impl Section {
    fn axis(&self, col: usize) -> f32 {
        let x = self.start + col as f32 * self.step;
        if self.along_lat {
            x
        } else {
            (x + 180.).rem_euclid(360.) - 180.
        }
    }
    fn coordinates(&self, col: usize) -> Point {
        if self.along_lat {
            (self.axis(col), self.fixed)
        } else {
            (self.fixed, self.axis(col))
        }
    }
    fn casts(&self) -> &'static [Cast] {
        &CASTS[self.span.clone()]
    }
    fn scale(&self, field: usize) -> Scale {
        Scale {
            min: self.scales[field * 2],
            max: self.scales[field * 2 + 1],
        }
    }
}
struct Cast {
    ordinal: usize,
    first: &'static str,
    last: &'static str,
    mid: &'static str,
    mask: u8,
    bytes: Range<usize>,
    grid: OnceLock<Box<[u16]>>,
}
impl Cast {
    const fn new(
        ordinal: usize,
        first: &'static str,
        last: &'static str,
        mid: &'static str,
        mask: u8,
        bytes: Range<usize>,
    ) -> Self {
        Self {
            ordinal,
            first,
            last,
            mid,
            mask,
            bytes,
            grid: OnceLock::new(),
        }
    }
    fn has(&self, field: usize) -> bool {
        self.mask & (1 << field) != 0
    }
    fn grid(&self, width: usize) -> &[u16] {
        self.grid.get_or_init(|| {
            let raw = inflate_zlib(
                &include_bytes!(concat!(env!("WORLDDATA_FIXTURES_DIR"), "/atlas/sections.z"))
                    [self.bytes.clone()],
            );
            assert_eq!(raw.len(), width * PRESSURES.len() * 3 * 2);
            let mut samples: Vec<_> = raw
                .as_chunks::<2>()
                .0
                .iter()
                .copied()
                .map(u16::from_le_bytes)
                .collect();
            for row in samples.chunks_exact_mut(width) {
                for i in 1..width {
                    row[i] = row[i].wrapping_add(row[i - 1]);
                }
            }
            samples.into_boxed_slice()
        })
    }
}
include!(concat!(
    env!("WORLDDATA_FIXTURES_DIR"),
    "/atlas/sections.inc"
));
const NAMES: [&str; 3] = ["Temperature", "Practical salinity", "Dissolved oxygen"];
const UNITS: [&str; 3] = ["deg C", "PSS-78", "umol/kg"];
const SLICE: Pane = Pane(0.075, 0.085, 0.747, 0.741);
const LOCATOR: Pane = Pane(0.76, 0.004, 0.997, 0.429);
const PROFILE: Pane = Pane(0.782, 0.475, 0.976, 0.754);
const REPEATS: Pane = Pane(0.074, 0.862, 0.976, 0.94);

fn coord(x: f32, lat: bool) -> String {
    let ends = if lat { ['S', 'N'] } else { ['W', 'E'] };
    format!("{:.1}{}", x.abs(), ends[usize::from(x >= 0.)])
}
fn level_at(dbar: f32) -> usize {
    let hi = PRESSURES
        .partition_point(|&v| (v as f32) < dbar)
        .min(PRESSURES.len() - 1);
    let lo = hi.saturating_sub(1);
    if dbar - PRESSURES[lo] as f32 <= PRESSURES[hi] as f32 - dbar {
        lo
    } else {
        hi
    }
}
fn fmt(value: f32, field: usize) -> String {
    match field {
        1 => format!("{value:.3}"),
        2 => format!("{value:.1}"),
        _ => format!("{value:.2}"),
    }
}
#[derive(Clone, Copy, Default, Debug, PartialEq, Eq, Hash)]
pub(crate) struct State {
    site: Option<usize>,
    survey: usize,
    field: usize,
    col: usize,
    level: usize,
    pub flat: bool,
    pub(super) tour: Option<u64>,
}
impl State {
    pub(super) fn place(self) -> usize {
        self.site.unwrap_or(0)
    }
    fn section(self) -> &'static Section {
        &SECTIONS[self.place()]
    }
    fn cast(self) -> &'static Cast {
        &self.section().casts()[self.survey]
    }
    fn max_level(self) -> usize {
        if self.flat {
            level_at(1000.)
        } else {
            PRESSURES.len() - 1
        }
    }
    fn sample(self, col: usize, row: usize) -> Option<f32> {
        let w = self.section().width;
        let data = self.cast().grid(w);
        let raw = data[(PRESSURES.len() * self.field + row) * w + col];
        match (raw, self.field) {
            (65535, _) => None,
            (v, 0) => Some((v as f32 - 5000.) / 1000.),
            (v, 1) => Some(v as f32 / 1000.),
            (v, _) => Some(v as f32 / 100.),
        }
    }
    pub(super) fn locate(&mut self, g: Group, index: usize) {
        if self.site == Some(index) {
            return;
        }
        let initial = self.site.is_none();
        self.site = Some(index.min(g.places.len() - 1));
        let section = self.section();
        let surveys = section.casts();
        self.survey = surveys
            .iter()
            .rposition(|c| c.has(self.field))
            .unwrap_or(surveys.len() - 1);
        if !self.cast().has(self.field) {
            self.field = 0;
        }
        self.col = section.width / 2;
        if initial {
            self.level = level_at(250.);
        }
        self.center_on_data();
    }
    fn center_on_data(&mut self) {
        let w = self.section().width;
        let col = (0..w)
            .filter(|&c| self.sample(c, self.level).is_some())
            .min_by_key(|&c| c.abs_diff(w / 2));
        if let Some(x) = col {
            self.col = x;
            return;
        }
        if let Some((_, row, c)) = (0..=self.max_level())
            .flat_map(|r| (0..w).map(move |c| (r, c)))
            .filter(|&(r, c)| self.sample(c, r).is_some())
            .map(|(r, c)| (r.abs_diff(self.level) + c.abs_diff(w / 2), r, c))
            .min()
        {
            self.level = row;
            self.col = c;
        }
    }
    pub(super) fn retarget(&mut self, g: Group, index: usize) {
        self.tour = None;
        self.locate(g, index);
    }
    fn at(mut self, tick: u64) -> Self {
        self.col = chart::tour(self.col, self.section().width, self.tour, tick, 5);
        self
    }
    fn advance(&mut self) {
        let casts = self.section().casts();
        self.survey = (1..=casts.len())
            .map(|i| (self.survey + i) % casts.len())
            .find(|&i| casts[i].has(self.field))
            .unwrap();
    }
    pub(super) fn action(&mut self, _: Group, op: WidgetOp, tick: u64) {
        *self = self.at(tick);
        self.tour = (op == WidgetOp::Tour && self.tour.is_none()).then_some(tick);
        match op {
            WidgetOp::Tab(d) => {
                self.field = cycle(self.field, d, 3);
                if !self.cast().has(self.field) {
                    self.field = cycle(self.field, d, 3);
                    if !self.cast().has(self.field) {
                        self.field = 0;
                    }
                }
            }
            WidgetOp::Item(d) => {
                self.level = chart::stepped(self.level, d as isize, self.max_level() + 1)
            }
            WidgetOp::Zoom(d) => {
                self.col = chart::stepped(self.col, d as isize, self.section().width)
            }
            WidgetOp::Verb => self.advance(),
            WidgetOp::View => {
                self.flat = !self.flat;
                self.level = self.level.min(self.max_level())
            }
            _ => {}
        }
    }
    pub(super) fn pick(self, _: Group, hit: Hit, st: &SceneState) -> Option<Self> {
        let mut s = self.at(st.tick);
        s.tour = None;
        if let Some((u, _)) = REPEATS.hit(hit.point) {
            let casts = s.section().casts();
            let i = (u * casts.len() as f32) as usize;
            if !casts.get(i)?.has(s.field) {
                return None;
            }
            s.survey = i;
        } else {
            let y = if let Some((x, y)) = SLICE.hit(hit.point) {
                s.col = chart::nearest(x, s.section().width);
                y
            } else {
                PROFILE.hit(hit.point)?.1
            };
            s.level = level_at(y * PRESSURES[s.max_level()] as f32);
        }
        Some(s)
    }
    pub(super) fn render(
        self,
        _: Group,
        b: &mut Buffer,
        r: Rect,
        st: &SceneState,
        plot: Option<Plot>,
        key: u16,
    ) {
        let s = self.at(st.tick);
        let v = View::new(s);
        let Some(plot) = plot else {
            return v.compact(b, r);
        };
        let cam = if s.flat {
            OrbitCamera::default()
        } else {
            st.camera
        };
        display::present(
            b,
            plot.area,
            key,
            (s, display::orbit_key(cam, s.flat)),
            |f| v.draw(f, cam),
        );
        v.labels(b, plot.area);
        if let Some(summary) = plot.summary {
            return v.compact(b, summary);
        }
        let [title, value, note] = v.lines(false);
        display::header(b, r, &title, &value, &note);
        display::footer(
            b,
            r,
            "Gridded GO-SHIP section   /   Pressure in dbar   /   Click a cell or survey   /   Blank = no estimate",
        );
    }
}

struct View {
    s: State,
    section: &'static Section,
    scale: Scale,
    ceiling: f32,
}
impl View {
    fn new(s: State) -> Self {
        let section = s.section();
        Self {
            s,
            section,
            scale: section.scale(s.field),
            ceiling: PRESSURES[s.max_level()] as f32,
        }
    }
    fn lines(&self, small: bool) -> [String; 3] {
        let s = self.s;
        let c = s.cast();
        let (lat, lon) = self.section.coordinates(s.col);
        let axis = coord(self.section.axis(s.col), self.section.along_lat);
        let field = NAMES[s.field];
        let z = PRESSURES[s.level];
        let unit = UNITS[s.field];
        let name = PLACES[s.place()].name;
        let value = s
            .sample(s.col, s.level)
            .map_or_else(|| "N/A".into(), |v| fmt(v, s.field));
        if small {
            return [
                format!("{name}  {}", c.mid),
                format!("{value} {unit}  {field}"),
                format!(
                    "{z} dbar  {axis}   Survey {}/{}",
                    s.survey + 1,
                    self.section.casts().len()
                ),
            ];
        }
        [
            format!(
                "{name}   /   GO-SHIP   /   {} to {}   /   #{}",
                c.first, c.last, c.ordinal
            ),
            format!(
                "{field}  {value} {unit}   /   {z} dbar   /   {}  {}",
                coord(lat, true),
                coord(lon, false)
            ),
            format!(
                "Survey {}/{}   |   0-{} dbar   |   Column {}/{}   {}",
                s.survey + 1,
                self.section.casts().len(),
                self.ceiling,
                s.col + 1,
                self.section.width,
                display::mode(s.tour)
            ),
        ]
    }
    fn compact(&self, b: &mut Buffer, r: Rect) {
        let [a, v, c] = self.lines(r.height <= 3);
        let area = display::readout(b, r, &[&a, &v, &c]);
        display::plot(b, area, "Section", self.section.width, self.s.col, |x| {
            self.s.sample(x, self.s.level)
        });
    }
    fn color(&self, k: Inks, t: f32) -> chart::Ink {
        let palette = match self.s.field {
            0 => [
                k.night,
                lerp_rgb(k.blue, k.wall, 0.53),
                k.blue,
                k.primary,
                k.warm,
                k.alert,
                k.frost,
            ],
            1 => [k.wall, k.primary, k.cool, k.blue, k.violet, k.warm, k.text],
            _ => [k.alert, k.warm, k.violet, k.blue, k.cool, k.primary, k.text],
        };
        let t = if self.s.field == 0 {
            4. * t / (1. + 3. * t)
        } else {
            t
        };
        let q = t * 5.999;
        let i = q as usize;
        lerp_rgb(palette[i], palette[i + 1], q - i as f32)
    }
    fn draw(&self, f: &mut PixelFb, cam: OrbitCamera) {
        self.curtain(f);
        self.profile(f);
        self.surveys(f);
        let path: Vec<_> = (0..self.section.width)
            .map(|i| self.section.coordinates(i))
            .collect();
        globe::locator(f, LOCATOR, &path, self.s.col, cam);
    }
    fn curtain(&self, f: &mut PixelFb) {
        let k = inks();
        let [l, t, r, b] = SLICE.bounds(f);
        let w = self.section.width;
        let mut above = vec![None; w];
        let columns: Vec<_> = (l..r)
            .map(|i| chart::nearest((i - l) as f32 / (r - l - 1).max(1) as f32, w))
            .collect();
        let mut row = Vec::with_capacity(w);
        for j in t..b {
            let y = (j - t) as f32 / (b - t - 1).max(1) as f32;
            let level = level_at(y * self.ceiling);
            row.clear();
            for (col, last) in above.iter_mut().enumerate() {
                let val = self.s.sample(col, level).map(|v| self.scale.fraction(v));
                let ink = self.shade(k, *last, val, y);
                *last = val;
                row.push(ink);
            }
            for (i, &col) in columns.iter().enumerate() {
                let [red, g, blue] = row[col];
                f.set_px(l + i, j, red, g, blue, 255);
            }
        }
        self.axes(f);
    }
    fn shade(&self, k: Inks, above: Option<f32>, val: Option<f32>, y: f32) -> chart::Ink {
        let Some(v) = val else {
            return if above.is_some() { k.dim } else { k.bed };
        };
        let ink = self.color(k, v);
        let base = scale_rgb(ink, 0.96 - y * 0.20);
        if above.is_some_and(|a| (a * 18.).floor() != (v * 18.).floor()) {
            return lerp_rgb(base, k.frost, 0.26);
        }
        base
    }
    fn axes(&self, f: &mut PixelFb) {
        let k = inks();
        let s = self.s;
        let u = chart::position(s.col, self.section.width);
        let v = PRESSURES[s.level] as f32 / self.ceiling;
        let n = if s.flat { 5 } else { 13 };
        for i in 0..=n {
            let y = i as f32 / n as f32;
            line(f, SLICE.pt(0., y), SLICE.pt(1., y), k.frost, 0.13);
            line(f, SLICE.pt(-0.011, y), SLICE.pt(0., y), k.primary, 0.89);
        }
        for i in 0..=10 {
            let x = i as f32 / 10.;
            line(f, SLICE.pt(x, 0.), SLICE.pt(x, 1.), k.frost, 0.10);
            line(f, SLICE.pt(x, 1.), SLICE.pt(x, 1.018), k.cool, 0.85);
        }
        line(f, SLICE.pt(0., 0.), SLICE.pt(1., 0.), k.text, 0.85);
        for (a, b) in [
            (SLICE.pt(u, 0.), SLICE.pt(u, 1.)),
            (SLICE.pt(0., v), SLICE.pt(1., v)),
        ] {
            f.line_aa(px(f, a), px(f, b), k.night, 2.9, 0., 0.68, false);
            line(f, a, b, k.text, 0.93);
        }
        if s.sample(s.col, s.level).is_some() {
            chart::gem(f, SLICE.pt(u, v), k.warm);
        }
        let [l, t, r, b] = Pane(0.19, 0.034, 0.631, 0.048).bounds(f);
        for i in l..r {
            let [a, g, c] = self.color(k, (i - l) as f32 / (r - l) as f32);
            for j in t..b.max(t + 1).min(f.h) {
                f.set_px(i, j, a, g, c, 255);
            }
        }
    }
    fn profile(&self, f: &mut PixelFb) {
        let s = self.s;
        let k = inks();
        chart::frame(f, PROFILE, 3, 4);
        let mut prev = None;
        for (i, &p) in PRESSURES[..=s.max_level()].iter().enumerate() {
            let Some(v) = s.sample(s.col, i) else {
                prev = None;
                continue;
            };
            let x = self.scale.fraction(v);
            let pt = PROFILE.pt(x, p as f32 / self.ceiling);
            if let Some(a) = prev {
                f.line_aa(px(f, a), px(f, pt), self.color(k, x), 1.65, 2.3, 0.90, true);
                line(f, a, pt, k.frost, 0.63);
            }
            prev = Some(pt);
        }
        let y = PRESSURES[s.level] as f32 / self.ceiling;
        line(f, PROFILE.pt(0., y), PROFILE.pt(1., y), k.warm, 0.88);
        if let Some(v) = s.sample(s.col, s.level) {
            chart::gem(f, PROFILE.pt(self.scale.fraction(v), y), k.text);
        }
    }
    fn surveys(&self, f: &mut PixelFb) {
        let k = inks();
        let list = self.section.casts();
        let w = 1. / list.len() as f32;
        for (i, c) in list.iter().enumerate() {
            let start = i as f32 * w;
            let color = if i == self.s.survey {
                k.warm
            } else if c.has(self.s.field) {
                k.cool
            } else {
                k.edge
            };
            let a = REPEATS.pt(start + 0.016 * w, 0.);
            let b = REPEATS.pt(start + 0.984 * w, 1.);
            display::rect(f, a, b, color, if i == self.s.survey { 0.44 } else { 0.16 });
            line(f, a, (b.0, a.1), color, 0.88);
            if i == self.s.survey {
                line(f, (a.0, b.1), b, color, 0.86);
            }
        }
    }
    fn labels(&self, b: &mut Buffer, r: Rect) {
        if r.height < 8 {
            return;
        }
        let k = theme::pal();
        for (i, x) in [self.scale.min, self.scale.max].into_iter().enumerate() {
            let a = if i == 0 { 0.068 } else { 0.638 };
            tag(b, r, [a, 0.033, a + 0.113], &fmt(x, self.s.field), k.text);
        }
        self.pressure_labels(b, r);
        self.axis_labels(b, r);
        self.survey_labels(b, r);
    }
    fn pressure_labels(&self, b: &mut Buffer, r: Rect) {
        let k = theme::pal();
        let step = if self.s.flat { 200 } else { 1000 };
        for i in (0..=self.ceiling as usize).step_by(step) {
            if r.height < 15 && !i.is_multiple_of(step * 2) {
                continue;
            }
            let label = if r.width < 55 && i >= 1000 {
                format!("{}k", i / 1000)
            } else {
                i.to_string()
            };
            tag(
                b,
                r,
                [0., SLICE.pt(0., i as f32 / self.ceiling).1, 0.069],
                &label,
                k.muted,
            );
        }
    }
    fn axis_labels(&self, b: &mut Buffer, r: Rect) {
        let k = theme::pal();
        let s = self.s;
        for (i, u) in [0., 0.5, 1.].into_iter().enumerate() {
            let x = chart::nearest(u, self.section.width);
            let l = [0.048, 0.317, 0.609][i];
            tag(
                b,
                r,
                [l, 0.793, l + 0.17],
                &coord(self.section.axis(x), self.section.along_lat),
                k.text,
            );
        }
        tag(b, r, [0.765, 0.428, 0.997], "PROFILE", k.secondary);
        tag(
            b,
            r,
            [0.77, 0.793, 0.996],
            &format!("{} dbar", PRESSURES[s.level]),
            k.warn,
        );
    }
    fn survey_labels(&self, b: &mut Buffer, r: Rect) {
        let s = self.s;
        let k = theme::pal();
        let list = self.section.casts();
        let w = 1. / list.len() as f32;
        for (i, c) in list.iter().enumerate() {
            let (x, y) = REPEATS.pt(i as f32 * w, 0.48);
            let width = (REPEATS.2 - REPEATS.0) * w;
            let label = if !c.has(s.field) {
                "-"
            } else if width * r.width as f32 >= 8. {
                c.mid
            } else {
                &c.mid[..4]
            };
            tag(
                b,
                r,
                [x, y, x + width],
                label,
                if i == s.survey { k.warn } else { k.text },
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn matches_the_original_p16_grid_and_respects_the_pressure_axis() {
        let mut s = State::default();
        s.locate(HYDROGRAPHY, 0);
        assert_eq!(PLACES[0].id, "P16");
        assert_eq!(s.cast().ordinal, 3);
        let row = level_at(240.);
        for (field, expected) in [16.952, 35.312, 126.93].into_iter().enumerate() {
            s.field = field;
            assert_eq!(s.sample(126, row), Some(expected));
        }
        s.level = level_at(5200.);
        s.action(HYDROGRAPHY, WidgetOp::View, 0);
        assert_eq!(PRESSURES[s.level], 1000);
        s.action(HYDROGRAPHY, WidgetOp::Item(1), 0);
        assert_eq!(s.level, s.max_level());
    }
    #[test]
    fn all_grid_offsets_surveys_and_picks_are_consistent() {
        assert_eq!((SECTIONS.len(), CASTS.len()), (47, 208));
        for (i, section) in SECTIONS.iter().enumerate() {
            let mut s = State::default();
            s.locate(HYDROGRAPHY, i);
            assert!(s.sample(s.col, s.level).is_some());
            for (j, c) in section.casts().iter().enumerate() {
                assert!(c.first <= c.last);
                s.survey = j;
                let grid = c.grid(section.width);
                for (k, v) in grid
                    .chunks_exact(section.width * PRESSURES.len())
                    .enumerate()
                {
                    assert_eq!(c.has(k), v.iter().any(|&x| x != u16::MAX));
                    s.field = k;
                    if c.has(k) {
                        s.advance();
                        assert!(s.cast().has(k));
                        s.survey = j;
                    }
                }
            }
        }
    }
    #[test]
    fn wrapped_longitudes_preserve_native_order_and_no_oxygen_is_invented() {
        let p = &SECTIONS[PLACES.iter().position(|p| p.id == "P06").unwrap()];
        assert!(p.axis(0) > 150. && p.axis(p.width - 1) < -60.);
        for col in 1..p.width {
            let delta = (p.axis(col) - p.axis(col - 1)).rem_euclid(360.);
            assert!((delta - p.step).abs() < 0.001);
        }
        let mut s = State::default();
        s.locate(HYDROGRAPHY, 1);
        s.survey = 0;
        assert!(!s.cast().has(2));
        s.action(HYDROGRAPHY, WidgetOp::Tab(-1), 0);
        assert_eq!(s.field, 1);
    }
}
