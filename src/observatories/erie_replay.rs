//! Observed water and wind across the Great Lakes during the December 2022 storm.
use std::sync::OnceLock;

use crate::{
    holo::{
        cache::{self, BackdropKey},
        color_rgb,
        fb::PixelFb,
        stage25d,
    },
    input::OrbitCamera,
    keymap::WidgetOp,
    places::Place,
    scenes::SceneState,
    theme::{self, AMBER, MINT, MUTED, TEAL, bold, fg},
};
use ratatui::{buffer::Buffer, layout::Rect};

use super::display::{self, Pane, Stage, fill, inks, label, line, px};
pub(super) const BANDS: (u16, u16) = (3, 1);
pub(super) const KEYS: crate::keymap::WidgetKeys =
    super::keys("Gauge", "Hour", "Level/Wind", "Peak gap", Some("6 min"));
pub(super) const SOURCES: &[&str] = &[
    "NOAA CO-OPS / GREAT LAKES / DECEMBER 2022 ARCHIVE",
    "https://api.tidesandcurrents.noaa.gov/api/prod/",
    "Four US gauges per lake. Verified levels in metres IGLD 1985. Six-minute wind and level gaps are independent.",
    "Peak gap compares two named gauges at matching times within this storm. Shorelines from Natural Earth.",
];

pub(crate) const PLACES: &[Place] = &[
    Place::new(
        "erie",
        "Lake Erie",
        "Ohio and New York, US",
        "4 gauges with wind / Dec 22-25 2022",
        "https://tidesandcurrents.noaa.gov/inundationdb/inundation.html?id=9063020",
    )
    .coords(42.877445, -78.89047)
    .aliases("Toledo Cleveland Fairport Buffalo"),
    Place::new(
        "superior",
        "Lake Superior",
        "Minnesota and Michigan, US",
        "4 gauges, 3 with wind / Dec 22-25 2022",
        "https://tidesandcurrents.noaa.gov/stationhome.html?id=9099004",
    )
    .coords(46.484444, -84.63084)
    .aliases("Duluth Grand Marais Marquette Point Iroquois"),
    Place::new(
        "michigan",
        "Lake Michigan",
        "Wisconsin, Illinois and Michigan, US",
        "4 gauges with wind / Dec 22-25 2022",
        "https://tidesandcurrents.noaa.gov/stationhome.html?id=9087031",
    )
    .coords(42.773335, -86.212776)
    .aliases("Green Bay East Calumet Harbor Chicago Port Inland Holland"),
    Place::new(
        "huron",
        "Lake Huron",
        "Michigan, US",
        "4 gauges with wind / Dec 22-25 2022",
        "https://tidesandcurrents.noaa.gov/stationhome.html?id=9075014",
    )
    .coords(43.84639, -82.64306)
    .aliases("Mackinaw City De Tour Village Alpena Harbor Beach"),
    Place::new(
        "ontario",
        "Lake Ontario",
        "New York, US",
        "4 gauges, Oswego wind / Dec 22-25 2022",
        "https://tidesandcurrents.noaa.gov/stationhome.html?id=9052030",
    )
    .coords(43.46417, -76.51183)
    .aliases("Olcott Rochester Oswego Cape Vincent"),
];

impl Ctrl {
    pub(super) fn is_3d(self) -> bool {
        true
    }
}

const END: u16 = 959;
const REFERENCE: u16 = 450;
const TAG: u16 = Ctrl::TAG;
type Pt = (f32, f32);
type Ink = [u8; 3];
fn colors() -> [Ink; 4] {
    let k = inks();
    [k.blue, k.violet, k.primary, k.warm]
}

#[derive(Clone, Copy)]
struct Wind {
    speed: f32,
    from: f32,
    gust: f32,
}
#[derive(Clone, Copy)]
struct Obs {
    water: Option<f32>,
    wind: Option<Wind>,
}
struct Frame {
    utc: &'static str,
    gauges: [Obs; 4],
}
impl Frame {
    fn parse(row: &'static str) -> Self {
        let mut f = row.split(',');
        Frame {
            utc: f.next().unwrap(),
            gauges: std::array::from_fn(|_| {
                let mut read = || f.next().unwrap().parse::<f32>().ok();
                let water = read();
                let wind = match (read(), read(), read()) {
                    (Some(speed), Some(from), Some(gust)) => Some(Wind { speed, from, gust }),
                    _ => None,
                };
                Obs { water, wind }
            }),
        }
    }
    fn gap(&self) -> Option<f32> {
        Some(self.gauges[3].water? - self.gauges[0].water?)
    }
}

struct Site {
    id: &'static str,
    name: &'static str,
    position: Pt,
}

struct Archive {
    frames: Vec<Frame>,
    coast: Vec<Vec<Pt>>,
    sites: [Site; 4],
    codes: [&'static str; 4],
    levels: [f32; 2],
    peak: u16,
    north_right: bool,
}

fn point<'a>(mut fields: impl Iterator<Item = &'a str>) -> Pt {
    let mut read = || fields.next().unwrap().parse::<f32>().unwrap();
    (read(), read())
}

// In the tall Michigan basin north points right. Rotate the observed
// wind vectors with the map, before applying the shared orbit camera.
fn orient((east, south): Pt, north_right: bool) -> Pt {
    if north_right {
        (-south, east)
    } else {
        (east, south)
    }
}

fn project(coast: &mut [Vec<Pt>], sites: &mut [Site]) -> bool {
    let (mut west, mut south) = coast[0][0];
    let (mut east, mut north) = (west, south);
    for &(x, y) in &coast[0] {
        west = west.min(x);
        south = south.min(y);
        east = east.max(x);
        north = north.max(y);
    }
    let center = ((east + west) * 0.5, (north + south) * 0.5);
    let cos_lat = center.1.to_radians().cos();
    let (width, height) = ((east - west) * cos_lat, north - south);
    let north_right = height > width;
    let (w, h) = if north_right {
        (height, width)
    } else {
        (width, height)
    };
    let scale = (1.9 / w).min(0.95 / h);
    let positions = sites.iter_mut().map(|site| &mut site.position);
    for pos in coast.iter_mut().flatten().chain(positions) {
        *pos = orient(
            (
                (pos.0 - center.0) * cos_lat * scale,
                (center.1 - pos.1) * scale,
            ),
            north_right,
        );
    }
    north_right
}

impl Archive {
    fn parse(
        observations: &'static str,
        stations: &'static str,
        shoreline: &str,
        codes: [&'static str; 4],
        levels: [f32; 2],
    ) -> Self {
        let frames: Vec<_> = observations.lines().skip(1).map(Frame::parse).collect();
        // Compare only simultaneous pairs at the archive's millimetre precision.
        let peak = frames
            .iter()
            .enumerate()
            .filter_map(|(i, f)| Some((i, (f.gap()? * 1000.).round() as i32)))
            .max_by_key(|p| p.1)
            .unwrap()
            .0 as u16;
        let mut rows = stations.lines().skip(1);
        let mut sites: [Site; 4] = std::array::from_fn(|_| {
            let mut f = rows.next().unwrap().split(',');
            Site {
                id: f.next().unwrap(),
                name: f.next().unwrap(),
                position: point(f),
            }
        });
        let mut coast = Vec::new();
        for line in shoreline.lines().skip(1) {
            let mut f = line.split(',');
            let i: usize = f.next().unwrap().parse().unwrap();
            if i == coast.len() {
                coast.push(Vec::new());
            }
            coast[i].push(point(f));
        }
        let north_right = project(&mut coast, &mut sites);
        Self {
            frames,
            coast,
            sites,
            codes,
            levels,
            peak,
            north_right,
        }
    }
    fn value_v(&self, v: f32, wind: bool) -> f32 {
        let [lo, hi] = if wind { [0., 36.] } else { self.levels };
        (hi - v) / (hi - lo)
    }
}

impl Ctrl {
    fn archive(self) -> &'static Archive {
        static ARCHIVES: [OnceLock<Archive>; PLACES.len()] =
            [const { OnceLock::new() }; PLACES.len()];
        ARCHIVES[self.place as usize].get_or_init(|| match self.place {
            0 => Archive::parse(
                archive_labels!("erie/observations.csv"),
                archive_labels!("erie/stations.csv"),
                &archive_text!("erie/shore.csv"),
                ["TOL", "CLE", "FAI", "BUF"],
                [171., 177.],
            ),
            1 => Archive::parse(
                archive_labels!("erie/superior/observations.csv"),
                archive_labels!("erie/superior/stations.csv"),
                &archive_text!("erie/superior/shore.csv"),
                ["DUL", "GMA", "MAR", "IRO"],
                [183.2, 184.],
            ),
            2 => Archive::parse(
                archive_labels!("erie/michigan/observations.csv"),
                archive_labels!("erie/michigan/stations.csv"),
                &archive_text!("erie/michigan/shore.csv"),
                ["GBE", "CAL", "PIN", "HOL"],
                [175.8, 176.8],
            ),
            3 => Archive::parse(
                archive_labels!("erie/huron/observations.csv"),
                archive_labels!("erie/huron/stations.csv"),
                &archive_text!("erie/huron/shore.csv"),
                ["MAC", "DET", "ALP", "HBR"],
                [176.2, 176.8],
            ),
            4 => Archive::parse(
                archive_labels!("erie/ontario/observations.csv"),
                archive_labels!("erie/ontario/stations.csv"),
                &archive_text!("erie/ontario/shore.csv"),
                ["OLC", "ROC", "OSW", "CVE"],
                [74.1, 75.1],
            ),
            _ => unreachable!(),
        })
    }

    pub(super) fn locate(&mut self, index: usize) {
        let place = if index < PLACES.len() { index as u8 } else { 0 };
        if place != self.place {
            self.place = place;
            self.time = self.archive().peak;
            // Only Oswego has a wind record on Ontario.
            self.station = if place == 4 { 2 } else { 3 };
            self.tour = None;
        }
    }

    fn name(self) -> &'static str {
        PLACES[self.place as usize].name
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) enum Pick {
    Station(usize),
    Time(u16),
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Hash)]
pub(crate) struct Ctrl {
    place: u8,
    time: u16,
    station: usize,
    wind: bool,
    tour: Option<u64>,
}
impl Default for Ctrl {
    fn default() -> Self {
        Self {
            place: 0,
            time: REFERENCE,
            station: 3,
            wind: false,
            tour: None,
        }
    }
}
impl Ctrl {
    fn resolved(self, tick: u64) -> Self {
        let Some(start) = self.tour else {
            return self;
        };
        let step = tick.saturating_sub(start) / 4;
        Self {
            time: ((u64::from(self.time) + step) % (u64::from(END) + 1)) as u16,
            ..self
        }
    }
    pub(super) fn set(&mut self, pick: Pick, tick: u64) {
        *self = self.resolved(tick);
        self.tour = None;
        match pick {
            Pick::Time(i) => self.time = i.min(END),
            Pick::Station(i) => self.station = i.min(3),
        }
    }
    pub(super) fn action(&mut self, op: WidgetOp, tick: u64) {
        match op {
            WidgetOp::Tab(d) => self.set(
                Pick::Station((self.station as i8 + d).rem_euclid(4) as usize),
                tick,
            ),
            WidgetOp::Item(d) => self.step(i16::from(d) * 10, tick),
            WidgetOp::Zoom(d) => self.step(i16::from(d), tick),
            WidgetOp::View => self.wind = !self.wind,
            WidgetOp::Verb => self.set(Pick::Time(self.archive().peak), tick),
            WidgetOp::Tour => {
                *self = self.resolved(tick);
                self.tour = self.tour.is_none().then_some(tick);
            }
            _ => {}
        }
    }
    fn step(&mut self, d: i16, tick: u64) {
        self.set(
            Pick::Time(self.resolved(tick).time.saturating_add_signed(d)),
            tick,
        );
    }
    fn frame(self) -> &'static Frame {
        &self.archive().frames[usize::from(self.time)]
    }
}

fn dot(f: &mut PixelFb, p: Pt, r: f32, color: Ink, alpha: f32) {
    let (x, y) = px(f, p);
    f.ring_aa(x, y, r, color, 0.95, 2.65, alpha, false);
}
fn grid(f: &mut PixelFb, p: Pane, num: usize, lines: usize) {
    fill(f, p, inks().night, 0.91);
    for i in 0..=num {
        let u = i as f32 / num as f32;
        line(
            f,
            p.pt(u, 0.),
            p.pt(u, 1.),
            inks().cool,
            if i % 2 == 0 { 0.35 } else { 0.16 },
        );
    }
    for i in 0..=lines {
        let v = i as f32 / lines as f32;
        line(f, p.pt(0., v), p.pt(1., v), inks().cool, 0.21);
    }
}

const MAP: Pane = Pane(0.075, 0.17, 0.72, 0.54);
const PLOT: Pane = Pane(0.10, 0.66, 0.72, 0.91);
const RAIL: Pane = Pane(0.75, 0.09, 0.965, 0.94);
const SELECT: Pane = Pane(0.769, 0.81, 0.946, 0.9);
fn lake(cam: OrbitCamera) -> Stage {
    Stage::fit(
        (-0.12 + cam.yaw_off * 0.52).clamp(-0.58, 0.58),
        (0.71 + cam.pitch_off * 0.42).clamp(0.4, 1.04),
        stage25d::Box3D::new(-1., 1., -0.06, 0.39, -0.51, 0.51),
        [MAP.0, MAP.1, MAP.2, MAP.3],
    )
}
fn station(c: Ctrl, s: Stage, i: usize) -> Pt {
    let (x, z) = c.archive().sites[i].position;
    s.at(x, 0., z)
}
fn endpoint(c: Ctrl, s: Stage, i: usize) -> Option<Pt> {
    let (x, z) = c.archive().sites[i].position;
    let o = c.frame().gauges[i];
    if c.wind {
        let w = o.wind?;
        // NOAA reports where the wind comes from. Draw toward its destination.
        let a = w.from.to_radians();
        let d = 0.24 * w.speed / 36.;
        let (dx, dz) = orient((-a.sin() * d, a.cos() * d), c.archive().north_right);
        Some(s.at(x + dx, 0., z + dz))
    } else {
        Some(s.at(x, 0.39 * (1. - c.archive().value_v(o.water?, false)), z))
    }
}
fn arrow(f: &mut PixelFb, base: Pt, tip: Pt, ink: Ink, alpha: f32) {
    let v = (tip.0 - base.0, tip.1 - base.1);
    line(f, base, tip, ink, alpha);
    for sign in [-1., 1.] {
        line(
            f,
            tip,
            (
                tip.0 - v.0 * 0.24 + sign * v.1 * 0.11,
                tip.1 - v.1 * 0.24 - sign * v.0 * 0.28,
            ),
            ink,
            alpha,
        );
    }
}

fn north_arrow(f: &mut PixelFb, s: Stage, a: &Archive) {
    let (x, z) = orient((0., -1.), a.north_right);
    let origin = s.at(0., 0., 0.);
    let north = s.at(x, 0., z);
    let (dx, dy) = (north.0 - origin.0, north.1 - origin.1);
    let scale = 0.028 / dx.hypot(dy);
    let point = |t: f32| (0.675 + t * dx * scale, 0.106 + t * dy * scale);
    arrow(f, point(-1.), point(1.), inks().primary, 0.9);
}

fn marker(f: &mut PixelFb, s: Stage, c: Ctrl, i: usize, ink: Ink, alpha: f32) {
    let base = station(c, s, i);
    dot(f, base, if i == c.station { 7. } else { 5. }, ink, alpha);
    let Some(tip) = endpoint(c, s, i) else { return };
    if c.wind {
        arrow(f, base, tip, ink, alpha);
    } else {
        let (x, z) = c.archive().sites[i].position;
        let h = 0.39
            * (1.
                - c.archive()
                    .value_v(c.frame().gauges[i].water.unwrap(), false));
        s.prism(
            f,
            stage25d::Box3D::new(x - 0.018, x + 0.018, 0., h, z - 0.018, z + 0.018),
            ink,
            c.station == i,
        );
        dot(f, tip, if c.station == i { 7. } else { 4.3 }, ink, alpha);
    }
}
fn time_u(index: u16) -> f32 {
    f32::from(index) / f32::from(END)
}
fn shoreline(f: &mut PixelFb, s: Stage, a: &Archive) {
    let k = inks();
    for i in 0..=12 {
        let x = i as f32 / 6. - 1.;
        line(f, s.at(x, 0., -0.5), s.at(x, 0., 0.5), k.cool, 0.21);
    }
    for i in 0..=6 {
        let z = i as f32 / 6. - 0.5;
        line(f, s.at(-1., 0., z), s.at(1., 0., z), k.cool, 0.21);
    }
    for (depth, tint, alpha) in [
        (0.032, inks().bed, 220),
        (0.016, inks().grid, 245),
        (0., crate::holo::stage25d::scale_rgb(inks().blue, 0.33), 250),
    ] {
        let rings: Vec<Vec<Pt>> = a
            .coast
            .iter()
            .map(|ring| {
                ring.iter()
                    .map(|&(x, z)| px(f, s.at(x, -depth, z)))
                    .collect()
            })
            .collect();
        let refs: Vec<&[Pt]> = rings.iter().map(Vec::as_slice).collect();
        f.fill_poly_even_odd(&refs, 0, f.h, |f, y, l, r| {
            let ramp = 1. - y as f32 / f.h as f32;
            let ink = if depth == 0. {
                stage25d::lerp_rgb(tint, k.cool, 0.24 * ramp)
            } else {
                tint
            };
            f.blend_span_u8(y, l, r, ink, alpha);
        });
        for ring in &rings {
            for edge in ring.windows(2) {
                f.line_aa(
                    edge[0],
                    edge[1],
                    inks().cool,
                    0.55,
                    1.6,
                    if depth == 0. { 0.82 } else { 0.24 },
                    false,
                );
            }
        }
    }
}
fn chart_value(o: Obs, wind: bool) -> Option<f32> {
    if wind {
        o.wind.map(|w| w.gust)
    } else {
        o.water
    }
}
fn chart(f: &mut PixelFb, c: Ctrl) {
    let a = c.archive();
    grid(f, PLOT, 8, 6);
    for (i, ink) in colors().into_iter().enumerate() {
        let mut prev = None;
        for (index, obs) in a.frames.iter().enumerate() {
            let next = chart_value(obs.gauges[i], c.wind)
                .map(|v| PLOT.pt(time_u(index as u16), a.value_v(v, c.wind)));
            if let (Some(a), Some(b)) = (prev, next) {
                line(f, a, b, ink, 0.63);
            }
            prev = next;
        }
    }
    let u = time_u(a.peak);
    line(f, PLOT.pt(u, 0.), PLOT.pt(u, 1.), colors()[3], 0.36);
}
fn draw(f: &mut PixelFb, c: Ctrl, s: Stage, moving: bool) {
    let pal = theme::pal();
    let key = BackdropKey {
        tag: TAG,
        w: f.w as u16,
        h: f.h as u16,
        pal_hash: display::palette_hash(),
        params: crate::holo::sig_hash(&[s.key(), c.wind as u64, u64::from(c.place)]),
    };
    cache::get_or_render(f, key, moving, |f| {
        f.fill_bg(color_rgb(pal.night_bg));
        fill(f, RAIL, inks().panel, 0.9);
        shoreline(f, s, c.archive());
        north_arrow(f, s, c.archive());
        chart(f, c);
        stage25d::draw_chamber_frame(f, color_rgb(pal.edge), color_rgb(pal.primary));
    });
    let u = time_u(c.time);
    line(f, PLOT.pt(u, 0.), PLOT.pt(u, 1.), inks().primary, 0.69);
    for (i, ink) in colors().into_iter().enumerate() {
        let active = i == c.station;
        let alpha = if active { 1. } else { 0.78 };
        let o = c.frame().gauges[i];
        marker(f, s, c, i, ink, alpha);
        if let Some(value) = chart_value(o, c.wind) {
            dot(
                f,
                PLOT.pt(u, c.archive().value_v(value, c.wind)),
                if active { 6. } else { 3.8 },
                ink,
                alpha,
            );
        }
        let (l, top) = SELECT.pt(i as f32 / 4., 0.);
        let (r, b) = SELECT.pt((i + 1) as f32 / 4., 1.);
        fill(
            f,
            Pane(l, top, r - 0.002, b),
            ink,
            if active { 0.43 } else { 0.15 },
        );
    }
}
fn readouts(c: Ctrl) -> [String; 6] {
    let g = c.frame().gauges;
    let o = g[c.station];
    let a = c.archive();
    let site = &a.sites[c.station];
    let pair = format!("{}-{}", a.codes[3], a.codes[0]);
    [
        format!("{} / {}", site.name, site.id),
        o.water.map_or_else(
            || "LEVEL  NO OBS".into(),
            |w| format!("LEVEL  {w:.3} m IGLD"),
        ),
        o.wind.map_or_else(
            || "WIND   NO OBS".into(),
            |w| format!("WIND   {:.1} m/s", w.speed),
        ),
        o.wind.map_or_else(
            || "GUST   NO OBS".into(),
            |w| format!("GUST   {:.1} m/s", w.gust),
        ),
        o.wind.map_or_else(
            || "FROM   NO OBS".into(),
            |w| format!("FROM   {:03.0} deg T", w.from),
        ),
        c.frame().gap().map_or_else(
            || format!("{pair}  NO PAIR"),
            |gap| format!("{pair}  {gap:+.3} m"),
        ),
    ]
}
fn labels(buf: &mut Buffer, r: Rect, c: Ctrl, s: Stage) {
    let a = c.archive();
    let view = if c.wind {
        "DOWNWIND VECTORS"
    } else {
        "FOUR GAUGE COLUMNS"
    };
    label(
        buf,
        r,
        (0.075, 0.09),
        &format!("{} / {view}", c.name().to_ascii_uppercase()),
        bold(TEAL),
    );
    label(buf, r, (0.614, 0.09), "N", bold(TEAL));
    for (i, name) in a.codes.into_iter().enumerate() {
        let (x, y) = station(c, s, i);
        label(
            buf,
            r,
            (x - 0.013, (y + 0.035).min(0.536)),
            name,
            bold(if i == c.station { MINT } else { MUTED }),
        );
        label(
            buf,
            r,
            SELECT.pt((i as f32 + 0.15) / 4., 0.35),
            name,
            bold(if i == c.station { MINT } else { MUTED }),
        );
    }
    label(
        buf,
        r,
        (0.1, 0.586),
        if c.wind {
            "UTC HISTORY / GUST (m/s)"
        } else {
            "UTC HISTORY / WATER LEVEL (m IGLD 1985)"
        },
        bold(TEAL),
    );
    let [lo, hi] = if c.wind { [0., 36.] } else { a.levels };
    for (i, value) in [hi, (lo + hi) * 0.5, lo].into_iter().enumerate() {
        let text = if value.fract() == 0. {
            format!("{value:.0}")
        } else {
            format!("{value:.1}")
        };
        let x = (0.095 - text.len() as f32 / f32::from(r.width)).max(0.);
        label(buf, r, (x, PLOT.pt(0., i as f32 * 0.5).1), &text, fg(MUTED));
    }
    for (i, day) in ["DEC 22", "DEC 23", "DEC 24", "DEC 25"]
        .into_iter()
        .enumerate()
    {
        label(
            buf,
            r,
            (PLOT.pt(i as f32 / 4., 1.).0, 0.943),
            day,
            fg(MUTED),
        );
    }
    label(buf, r, (0.772, 0.13), "NOAA / CO-OPS", bold(TEAL));
    let mut lines = readouts(c);
    lines[0] = a.sites[c.station].name.into();
    if r.width < 104 {
        lines[1] = lines[1].trim_end_matches(" IGLD").into();
    }
    for (i, s) in lines.iter().enumerate() {
        label(
            buf,
            r,
            (0.774, 0.235 + i as f32 * 0.091),
            s,
            bold(if i == 5 { AMBER } else { MINT }),
        );
    }
}
fn compact(buf: &mut Buffer, r: Rect, c: Ctrl) {
    let lines = readouts(c);
    let area = display::readout(
        buf,
        r,
        &[
            &format!("{} / {}", c.name(), c.archive().sites[c.station].name),
            if c.wind { &lines[3] } else { &lines[1] },
            &lines[5],
            &c.frame().utc[..16].replace('T', " "),
            &lines[2],
            if c.wind { &lines[1] } else { &lines[3] },
            &lines[4],
            &lines[0],
            "NOAA / UTC / IGLD 1985",
        ],
    );
    let name = if c.wind { "GUST m/s" } else { "LEVEL m" };
    display::plot(
        buf,
        area,
        &format!("{name} / DEC 22-25"),
        c.archive().frames.len(),
        c.time.into(),
        |i| chart_value(c.archive().frames[i].gauges[c.station], c.wind),
    );
}
pub(super) fn render(buf: &mut Buffer, r: Rect, st: &SceneState) {
    let c = Ctrl::read(st).resolved(st.tick);
    let Some(plot) = Ctrl::canvas(r, st) else {
        return compact(buf, r, c);
    };
    let a = plot.area;
    let s = lake(st.camera);
    display::present(buf, a, TAG, (c, s.key()), |f| {
        draw(f, c, s, st.camera.moving())
    });
    if let Some(r) = plot.summary {
        if let Some(w) = c.frame().gauges[c.station].wind {
            let speed = |value: f32| {
                if a.width < 40 {
                    format!("{value:.0}m/s")
                } else {
                    format!("{value:.1}m/s")
                }
            };
            display::legend(
                buf,
                a,
                [0.769, 0.1, 0.954, 0.82],
                &[
                    ("WIND", &speed(w.speed)),
                    ("GUST", &speed(w.gust)),
                    ("FROM", &format!("{:03.0} deg", w.from)),
                ],
            );
        } else {
            display::tag(buf, a, [0.754, 0.40, 0.966], "NO WIND", MUTED);
        }
        return compact(buf, r, c);
    }
    let lines = readouts(c);
    display::header(
        buf,
        r,
        &format!(
            "NOAA CO-OPS   /   {} STORM   /   DEC 22-25 2022",
            c.name().to_ascii_uppercase()
        ),
        &format!(
            "{} UTC   /   {}   /   {}   /   {}",
            c.frame().utc[..16].replace('T', " "),
            lines[0],
            lines[5],
            display::mode(c.tour)
        ),
        &format!("{}   /   {}   /   {}", lines[1], lines[2], lines[3]),
    );
    labels(buf, a, c, s);
    let a = c.archive();
    let note = if c.wind {
        let coverage = match c.place {
            1 => "NO WIND AT GRAND MARAIS",
            4 => "OSWEGO WIND ONLY",
            _ => "TRACE = GUST",
        };
        format!("ARROWS DOWNWIND   /   ANGLES FROM TRUE NORTH   /   {coverage}")
    } else {
        format!(
            "IGLD 1985   /   COLUMNS START AT {} m   /   {} MINUS {} AT MATCHED TIMES",
            a.levels[0],
            a.sites[3].name.to_ascii_uppercase(),
            a.sites[0].name.to_ascii_uppercase()
        )
    };
    display::footer(buf, r, &note);
}

fn gauge_distance(c: Ctrl, s: Stage, p: Pt, aspect: f32, i: usize) -> f32 {
    let base = station(c, s, i);
    let tip = endpoint(c, s, i).unwrap_or(base);
    let d = ((tip.0 - base.0) * aspect, tip.1 - base.1);
    let v = ((p.0 - base.0) * aspect, p.1 - base.1);
    let u = ((v.0 * d.0 + v.1 * d.1) / (d.0 * d.0 + d.1 * d.1).max(1e-7)).clamp(0., 1.);
    (v.0 - u * d.0).hypot(v.1 - u * d.1)
}
fn pick_norm(c: Ctrl, s: Stage, p: Pt, aspect: f32) -> Option<Pick> {
    if let Some((u, _)) = SELECT.hit(p) {
        return Some(Pick::Station(((u * 4.) as usize).min(3)));
    }
    if let Some((u, _)) = PLOT.hit(p) {
        return Some(Pick::Time((u * f32::from(END)).round() as u16));
    }
    (0..4)
        .map(|i| (i, gauge_distance(c, s, p, aspect, i)))
        .min_by(|a, b| a.1.total_cmp(&b.1))
        .filter(|a| a.1 < 0.055)
        .map(|a| Pick::Station(a.0))
}
pub(super) fn pick(hit: display::Hit, st: &SceneState) -> Option<Pick> {
    let w = f32::from(hit.area.width);
    let h = f32::from(hit.area.height);
    pick_norm(
        Ctrl::read(st).resolved(st.tick),
        lake(st.camera),
        hit.point,
        0.5 * w / h,
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn exact_endpoint_difference_and_independent_missingness() {
        let a = Ctrl::default().archive();
        assert_eq!(a.frames.len(), 960);
        assert_eq!(a.frames[0].utc, "2022-12-22T00:00Z");
        assert_eq!(a.frames[959].utc, "2022-12-25T23:54Z");
        let n: [usize; 4] = std::array::from_fn(|i| {
            a.frames
                .iter()
                .filter(|f| f.gauges[i].water.is_none())
                .count()
        });
        assert_eq!(n, [6, 0, 0, 12]);
        assert_eq!(
            a.frames
                .iter()
                .filter(|f| f.gauges[3].wind.is_none())
                .count(),
            27
        );
        let peak = a
            .frames
            .iter()
            .enumerate()
            .filter_map(|(i, f)| Some((i, f.gauges[3].water? - f.gauges[0].water?)))
            .max_by(|a, b| a.1.total_cmp(&b.1))
            .unwrap();
        assert_eq!(peak.0, usize::from(REFERENCE));
        assert_eq!(a.frames[peak.0].utc, "2022-12-23T21:00Z");
        assert!((peak.1 - 5.085).abs() < 0.0001);
    }
    #[test]
    fn peak_action_finds_the_largest_signed_matched_difference_in_each_archive() {
        let mut c = Ctrl::default();
        let expected = [
            ("BUF-TOL", 450, 5085, 942),
            ("IRO-DUL", 660, 598, 960),
            ("HOL-GBE", 554, 539, 960),
            ("HBR-MAC", 829, 308, 959),
            ("CVE-OLC", 418, 788, 958),
        ];
        for (index, (pair, time, mm, count)) in expected.into_iter().enumerate() {
            c.locate(index);
            assert_eq!(c.time, time);
            assert!(readouts(c)[5].starts_with(pair));
            let a = c.archive();
            assert_eq!(a.frames.len(), usize::from(END) + 1);
            assert_eq!(a.frames.iter().filter_map(Frame::gap).count(), count);
            assert_eq!((c.frame().gap().unwrap() * 1000.).round() as i32, mm);
            assert!(c.frame().gauges[c.station].wind.is_some());
            c.action(WidgetOp::Item(1), 0);
            c.locate(index);
            assert_eq!(c.time, time + 10);
            c.action(WidgetOp::Verb, 1);
            assert_eq!(c.time, time);
        }
        c.locate(usize::MAX);
        assert_eq!(c, Ctrl::default());
    }

    #[test]
    fn shores_levels_and_gusts_fit_and_missing_wind_stays_missing() {
        let counts = [
            [960, 960, 960, 933],
            [960, 0, 960, 960],
            [960, 960, 960, 959],
            [960, 960, 960, 959],
            [0, 0, 960, 0],
        ];
        for (index, expected) in counts.into_iter().enumerate() {
            let mut c = Ctrl::default();
            c.locate(index);
            let a = c.archive();
            assert_eq!(a.coast.len(), [4, 17, 8, 15, 8][index]);
            assert!(
                a.coast
                    .iter()
                    .flatten()
                    .all(|(x, z)| x.abs() <= 1. && z.abs() <= 0.5)
            );
            assert_eq!(a.north_right, index == 2);
            for (i, n) in expected.into_iter().enumerate() {
                let gauge = a.frames.iter().map(|f| f.gauges[i]);
                assert_eq!(gauge.clone().filter_map(|o| o.wind).count(), n);
                for wind in [false, true] {
                    assert!(
                        gauge
                            .clone()
                            .filter_map(|o| chart_value(o, wind))
                            .all(|v| (0.0..=1.).contains(&a.value_v(v, wind)))
                    );
                }
            }
        }
    }

    #[test]
    fn select_a_column_or_arrow_after_rotating_the_lake() {
        for index in 0..PLACES.len() {
            check_rotations(index);
        }
    }

    fn check_rotations(index: usize) {
        for yaw_off in [-1., 0., 1.] {
            let s = lake(OrbitCamera {
                yaw_off,
                ..Default::default()
            });
            for wind in [false, true] {
                let mut c = Ctrl {
                    wind,
                    ..Default::default()
                };
                c.locate(index);
                for i in 0..4 {
                    if let Some(p) = endpoint(c, s, i) {
                        assert_eq!(pick_norm(c, s, p, 1.6), Some(Pick::Station(i)));
                    }
                }
            }
        }
    }
    #[test]
    fn scene_selection_changes_the_shore_and_the_readout() {
        let snapshots = std::collections::BTreeMap::new();
        let mut track = crate::tracking::Tracking::default();
        let mut f = PixelFb::default();
        f.resize_clear(360, 200);
        let mut basins = std::collections::HashSet::new();
        for (index, place) in PLACES.iter().enumerate() {
            track.place = index;
            let mut state = SceneState::demo_for_test(&snapshots, &track);
            state.ascii = true;
            let r = Rect::new(3, 2, 62, 14);
            let mut b = Buffer::empty(r);
            render(&mut b, r, &state);
            let text: String = b.content.iter().map(|cell| cell.symbol()).collect();
            assert!(text.contains(place.name));
            let c = Ctrl::read(&state);
            assert!(text.contains(c.archive().sites[c.station].id));
            draw(&mut f, c, lake(state.camera), false);
            // Compare a cross-section through the map, away from the time cursor.
            let row = 4 * f.w;
            assert!(basins.insert(f.rgba[80 * row..81 * row].to_vec()));
        }
    }

    #[test]
    fn shared_hit_geometry_and_tour() {
        assert_eq!(
            pick_norm(
                Ctrl::default(),
                lake(Default::default()),
                station(Ctrl::default(), lake(Default::default()), 1),
                1.4
            ),
            Some(Pick::Station(1))
        );
        assert_eq!(
            pick_norm(
                Ctrl::default(),
                lake(Default::default()),
                PLOT.pt(time_u(234), 0.5),
                1.4
            ),
            Some(Pick::Time(234))
        );
        let mut c = Ctrl::default();
        c.action(WidgetOp::Tour, 10);
        assert_eq!(c.resolved(18).time, REFERENCE + 2);
        c.action(WidgetOp::Zoom(-1), 18);
        assert_eq!(c.time, REFERENCE + 1);
        assert!(c.tour.is_none());
        c.action(WidgetOp::View, 40);
        assert!(c.wind);
    }
}
