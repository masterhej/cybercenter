//! Observed water and wind over the December 2022 Lake Erie storm.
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
    scenes::SceneState,
    theme::{self, AMBER, MINT, MUTED, TEAL, bold, fg},
};
use ratatui::{buffer::Buffer, layout::Rect};

use super::display::{self, Pane, Stage, fill, inks, label, line, px};
pub(super) const BANDS: (u16, u16) = (3, 1);
pub(super) const KEYS: crate::keymap::WidgetKeys =
    super::keys("Gauge", "Hour", "Level/Wind", "Peak gap", Some("6 min"));
pub(super) const SOURCES: &[&str] = &[
    "NOAA CO-OPS / LAKE ERIE / DECEMBER 2022 ARCHIVE",
    URL,
    "Four six-minute gauge records with independent wind and water quality masks. No interpolated observations.",
];

impl Ctrl {
    pub(super) fn is_3d(self) -> bool {
        true
    }
}

const URL: &str = "https://tidesandcurrents.noaa.gov/inundationdb/inundation.html?id=9063020";
const END: u16 = 959;
const REFERENCE: u16 = 450;
const TAG: u16 = Ctrl::TAG;
type Pt = (f32, f32);
type Ink = [u8; 3];
fn colors() -> [Ink; 4] {
    let k = inks();
    [k.blue, k.violet, k.primary, k.warm]
}
const NAMES: [&str; 4] = ["Toledo", "Cleveland", "Fairport", "Buffalo"];
const CODES: [&str; 4] = ["TOL", "CLE", "FAI", "BUF"];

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
struct Archive {
    frames: Vec<Frame>,
    coast: Vec<Vec<Pt>>,
    sites: [Pt; 4],
}
fn archive() -> &'static Archive {
    static ARCHIVE: OnceLock<Archive> = OnceLock::new();
    ARCHIVE.get_or_init(|| {
        let frames = archive_labels!("erie/observations.csv")
            .lines()
            .skip(1)
            .map(|line| {
                let mut f = line.split(',');
                Frame {
                    utc: f.next().unwrap(),
                    gauges: std::array::from_fn(|_| {
                        let mut read = || f.next().unwrap().parse::<f32>().ok();
                        let water = read();
                        let wind = match (read(), read(), read()) {
                            (Some(speed), Some(from), Some(gust)) => {
                                Some(Wind { speed, from, gust })
                            }
                            _ => None,
                        };
                        Obs { water, wind }
                    }),
                }
            })
            .collect();
        let sites = archive_text!("erie/stations.csv")
            .lines()
            .skip(1)
            .map(|line| {
                let mut f = line.split(',').skip(2);
                (
                    f.next().unwrap().parse().unwrap(),
                    f.next().unwrap().parse().unwrap(),
                )
            })
            .collect::<Vec<_>>()
            .try_into()
            .unwrap();
        let mut coast = vec![Vec::new(); 4];
        for line in archive_text!("erie/shore.csv").lines().skip(1) {
            let mut f = line.split(',');
            let i: usize = f.next().unwrap().parse().unwrap();
            coast[i].push((
                f.next().unwrap().parse().unwrap(),
                f.next().unwrap().parse().unwrap(),
            ));
        }
        Archive {
            frames,
            coast,
            sites,
        }
    })
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) enum Pick {
    Station(usize),
    Time(u16),
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Hash)]
pub(crate) struct Ctrl {
    time: u16,
    station: usize,
    wind: bool,
    tour: Option<u64>,
}
impl Default for Ctrl {
    fn default() -> Self {
        Self {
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
            WidgetOp::Verb => self.set(Pick::Time(REFERENCE), tick),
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
        &archive().frames[usize::from(self.time)]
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
fn world((lon, lat): Pt) -> Pt {
    (2. * (lon + 83.6) / 4.9 - 1., (43.08 - lat) / 1.83 - 0.5)
}
fn station(s: Stage, i: usize) -> Pt {
    let (x, z) = world(archive().sites[i]);
    s.at(x, 0., z)
}
fn endpoint(c: Ctrl, s: Stage, i: usize) -> Option<Pt> {
    let (x, z) = world(archive().sites[i]);
    let o = c.frame().gauges[i];
    if c.wind {
        let w = o.wind?;
        // NOAA reports where the wind comes from. Draw toward its destination.
        let a = w.from.to_radians();
        let d = 0.24 * w.speed / 36.;
        Some(s.at(x - a.sin() * d, 0., z + a.cos() * d))
    } else {
        Some(s.at(x, 0.39 * (1. - value_v(o.water?, false)), z))
    }
}
fn marker(f: &mut PixelFb, s: Stage, c: Ctrl, i: usize, ink: Ink, alpha: f32) {
    let base = station(s, i);
    dot(f, base, if i == c.station { 7. } else { 5. }, ink, alpha);
    let Some(tip) = endpoint(c, s, i) else { return };
    if c.wind {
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
    } else {
        let (x, z) = world(archive().sites[i]);
        let h = 0.39 * (1. - value_v(c.frame().gauges[i].water.unwrap(), false));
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
fn value_v(v: f32, wind: bool) -> f32 {
    if wind { 1. - v / 36. } else { (177. - v) / 6. }
}
fn shoreline(f: &mut PixelFb, s: Stage) {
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
        let rings: Vec<Vec<Pt>> = archive()
            .coast
            .iter()
            .map(|ring| {
                ring.iter()
                    .map(|&ll| {
                        let (x, z) = world(ll);
                        px(f, s.at(x, -depth, z))
                    })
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
fn chart(f: &mut PixelFb, wind: bool) {
    grid(f, PLOT, 8, 6);
    for (i, ink) in colors().into_iter().enumerate() {
        let mut prev = None;
        for (index, obs) in archive().frames.iter().enumerate() {
            let next = chart_value(obs.gauges[i], wind)
                .map(|v| PLOT.pt(time_u(index as u16), value_v(v, wind)));
            if let (Some(a), Some(b)) = (prev, next) {
                line(f, a, b, ink, 0.63);
            }
            prev = next;
        }
    }
    let u = time_u(REFERENCE);
    line(f, PLOT.pt(u, 0.), PLOT.pt(u, 1.), colors()[3], 0.36);
}
fn draw(f: &mut PixelFb, c: Ctrl, s: Stage, moving: bool) {
    let pal = theme::pal();
    let key = BackdropKey {
        tag: TAG,
        w: f.w as u16,
        h: f.h as u16,
        pal_hash: display::palette_hash(),
        params: crate::holo::sig_hash(&[s.key(), c.wind as u64]),
    };
    cache::get_or_render(f, key, moving, |f| {
        f.fill_bg(color_rgb(pal.night_bg));
        fill(f, RAIL, inks().panel, 0.9);
        shoreline(f, s);
        chart(f, c.wind);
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
                PLOT.pt(u, value_v(value, c.wind)),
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
    let gap = g[3].water.zip(g[0].water);
    [
        format!(
            "{} / {}",
            NAMES[c.station],
            ["9063085", "9063063", "9063053", "9063020"][c.station]
        ),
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
        gap.map_or_else(
            || "BUF-TOL  NO PAIR".into(),
            |(b, t)| format!("BUF-TOL  {:+.3} m", b - t),
        ),
    ]
}
fn labels(buf: &mut Buffer, r: Rect, c: Ctrl, s: Stage) {
    label(
        buf,
        r,
        (0.075, 0.09),
        if c.wind {
            "LAKE ERIE / DOWNWIND VECTORS"
        } else {
            "LAKE ERIE / FOUR GAUGE COLUMNS"
        },
        bold(TEAL),
    );
    for (i, name) in CODES.into_iter().enumerate() {
        let (x, y) = station(s, i);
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
    for (i, text) in if c.wind {
        ["36", "18", " 0"]
    } else {
        ["177", "174", "171"]
    }
    .into_iter()
    .enumerate()
    {
        label(
            buf,
            r,
            (0.056, PLOT.pt(0., i as f32 * 0.5).1),
            text,
            fg(MUTED),
        );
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
    for (i, s) in readouts(c).iter().enumerate() {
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
            &lines[0],
            &lines[1],
            &lines[5],
            &c.frame().utc[..16].replace('T', " "),
            &lines[2],
            &lines[3],
            &lines[4],
            "NOAA / UTC / IGLD 1985",
        ],
    );
    let name = if c.wind { "GUST m/s" } else { "LEVEL m" };
    display::plot(
        buf,
        area,
        &format!("{name} / DEC 22-25"),
        archive().frames.len(),
        c.time.into(),
        |i| chart_value(archive().frames[i].gauges[c.station], c.wind),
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
            display::tag(buf, a, [0.754, 0.40, 0.966], "NO OBS", MUTED);
        }
        return compact(buf, r, c);
    }
    let lines = readouts(c);
    display::header(
        buf,
        r,
        "NOAA CO-OPS   /   LAKE ERIE STORM   /   DEC 22-25 2022",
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
    let note = if c.wind {
        "ARROWS POINT DOWNWIND   /   LOGGED ANGLES ARE FROM TRUE NORTH   /   TRACE = GUST"
    } else {
        "IGLD 1985   /   COLUMNS START AT 171 m   /   BUFFALO MINUS TOLEDO AT MATCHED TIMES"
    };
    display::footer(buf, r, note);
}

fn gauge_distance(c: Ctrl, s: Stage, p: Pt, aspect: f32, i: usize) -> f32 {
    let base = station(s, i);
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
        let a = archive();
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
    fn select_a_column_or_arrow_after_rotating_the_lake() {
        for yaw_off in [-1., 0., 1.] {
            let s = lake(OrbitCamera {
                yaw_off,
                ..Default::default()
            });
            for wind in [false, true] {
                let c = Ctrl {
                    wind,
                    ..Default::default()
                };
                for i in 0..4 {
                    if let Some(p) = endpoint(c, s, i) {
                        assert_eq!(pick_norm(c, s, p, 1.6), Some(Pick::Station(i)));
                    }
                }
            }
        }
    }
    #[test]
    fn shared_hit_geometry_and_tour() {
        assert_eq!(
            pick_norm(
                Ctrl::default(),
                lake(Default::default()),
                station(lake(Default::default()), 1),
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
