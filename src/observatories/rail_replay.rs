//! Three completed IC 945 runs: Digitraffic GPS and independent station logs.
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
    super::keys("Run", "Time", "Offset", "Stops", Some("Log"));
pub(super) const SOURCES: &[&str] = &[
    "FINTRAFFIC / DIGITRAFFIC / IC 945 ARCHIVE / CC BY 4.0",
    URL,
    "Actual station logs and GPS samples are separate. Downsampled fixes. Missing fixes are not filled.",
];

impl Ctrl {
    pub(super) fn is_3d(self) -> bool {
        !self.compare
    }
}

const URL: &str = "https://www.digitraffic.fi/en/railway-traffic/";
const DAYS: [&str; 3] = ["2026-12-17", "2026-12-18", "2026-12-19"];
const NAMES: [&str; 7] = [
    "Helsinki",
    "Pasila",
    "Leppävaara",
    "Karjaa",
    "Salo",
    "Kupittaa",
    "Turku",
];
const CODES: [&str; 7] = ["HKI", "PSL", "LPV", "KR", "SLO", "KUT", "TKU"];
const SPAN: u16 = 7680;
const TAG: u16 = Ctrl::TAG;
const GPS_RADIUS: u16 = 7;
fn colors() -> [Ink; 3] {
    let k = inks();
    [k.violet, k.cool, k.warm]
}
type Ink = [u8; 3];
type Pt = (f32, f32);

#[derive(Clone, Copy, Debug)]
struct Fix {
    t: u16,
    lon: f32,
    lat: f32,
    kmh: u8,
    link: bool,
}
#[derive(Clone, Copy, Debug)]
struct Stop {
    station: usize,
    arrival: bool,
    planned: u16,
    actual: u16,
}
impl Stop {
    fn delta(self) -> i32 {
        i32::from(self.actual) - i32::from(self.planned)
    }
    fn description(self) -> &'static str {
        if self.arrival { "ARRIVAL" } else { "DEPARTURE" }
    }
}
#[derive(Default)]
struct Trip {
    fixes: Vec<Fix>,
    stops: Vec<Stop>,
}
struct Archive {
    trips: [Trip; 3],
    stations: [Pt; 7],
}
fn day_index(s: &str) -> usize {
    DAYS.iter().position(|&d| d == s).unwrap()
}
fn archive() -> &'static Archive {
    static DATA: OnceLock<Archive> = OnceLock::new();
    DATA.get_or_init(|| {
        let mut trips: [Trip; 3] = std::array::from_fn(|_| Trip::default());
        for line in archive_text!("rail_replay/fixes.csv").lines().skip(1) {
            let f: Vec<_> = line.split(',').collect();
            trips[day_index(f[0])].fixes.push(Fix {
                t: f[1].parse().unwrap(),
                lon: f[2].parse().unwrap(),
                lat: f[3].parse().unwrap(),
                kmh: f[4].parse().unwrap(),
                link: f[5] == "1",
            });
        }
        for line in archive_text!("rail_replay/stops.csv").lines().skip(1) {
            let s: Vec<_> = line.split(',').collect();
            trips[day_index(s[0])].stops.push(Stop {
                station: s[1].parse().unwrap(),
                arrival: s[2] == "A",
                planned: s[3].parse().unwrap(),
                actual: s[4].parse().unwrap(),
            });
        }
        let mut stations = [(0., 0.); 7];
        for (i, line) in archive_text!("rail_replay/stations.csv")
            .lines()
            .skip(1)
            .enumerate()
        {
            let s: Vec<_> = line.split(',').collect();
            assert_eq!(s[0], CODES[i]);
            stations[i] = (s[1].parse().unwrap(), s[2].parse().unwrap());
        }
        assert!(
            trips
                .iter()
                .all(|t| t.stops.len() == 12 && !t.fixes.is_empty())
        );
        Archive { trips, stations }
    })
}
fn trip(day: usize) -> &'static Trip {
    &archive().trips[day]
}
fn first_event(station: usize) -> usize {
    station.saturating_mul(2).saturating_sub(1)
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) enum Pick {
    Time(u16),
    Stop(usize),
    Log(usize, usize),
    Day(usize),
}
#[derive(Clone, Copy, Debug, Eq, PartialEq, Hash)]
pub(crate) struct Ctrl {
    day: usize,
    time: u16,
    inspected: Option<usize>,
    compare: bool,
    tour: Option<u64>,
}
impl Default for Ctrl {
    fn default() -> Self {
        Self {
            day: 2,
            time: 4082,
            inspected: Some(5),
            compare: false,
            tour: None,
        }
    }
}
impl Ctrl {
    fn resolved(mut self, tick: u64) -> Self {
        if let Some(t) = self.tour {
            let d = (tick.saturating_sub(t) / 3) % (u64::from(SPAN) + 1);
            self.time = ((u64::from(self.time) + d * 10) % (u64::from(SPAN) + 1)) as u16;
            self.inspected = None;
        }
        self
    }
    fn stop(self) -> (Stop, bool) {
        let rows = &trip(self.day).stops;
        if let Some(i) = self.inspected {
            return (rows[i], true);
        }
        let last = rows.partition_point(|s| s.actual <= self.time);
        (rows[last.saturating_sub(1)], last > 0)
    }
    fn log_index(self) -> usize {
        let s = self.stop().0;
        first_event(s.station) + usize::from(!s.arrival && s.station > 0)
    }
    fn delays(self) -> String {
        let i = self.log_index();
        let [a, b, c] = [0, 1, 2].map(|d| offset(trip(d).stops[i].delta()));
        let s = self.stop().0;
        format!(
            "{} {}   /   DEC 17 {a}   18 {b}   19 {c}",
            CODES[s.station],
            s.description()
        )
    }

    fn fix(self) -> Option<Fix> {
        let rows = &trip(self.day).fixes;
        let j = rows.partition_point(|s| s.t < self.time);
        [j.checked_sub(1).and_then(|i| rows.get(i)), rows.get(j)]
            .into_iter()
            .flatten()
            .copied()
            .min_by_key(|s| s.t.abs_diff(self.time))
            .filter(|s| {
                let logs = &trip(self.day).stops;
                self.time >= logs[0].actual
                    && self.time <= logs[11].actual
                    && s.t.abs_diff(self.time) <= GPS_RADIUS
            })
    }
    pub(super) fn set(&mut self, p: Pick, tick: u64) {
        *self = self.resolved(tick);
        self.tour = None;
        match p {
            Pick::Log(day, i) => {
                self.day = day;
                self.time = trip(day).stops[i].actual;
                self.inspected = Some(i);
            }
            Pick::Day(day) => {
                self.day = day;
                if let Some(i) = self.inspected {
                    self.time = trip(day).stops[i].actual;
                }
            }
            Pick::Time(time) => {
                self.time = time;
                self.inspected = None;
            }
            Pick::Stop(i) => {
                self.time = trip(self.day).stops[i].actual;
                self.inspected = Some(i);
            }
        }
    }
    pub(super) fn action(&mut self, op: WidgetOp, tick: u64) {
        match op {
            WidgetOp::Tab(d) => self.set(
                Pick::Day((self.day as i32 + i32::from(d)).rem_euclid(3) as usize),
                tick,
            ),
            WidgetOp::Item(d) => self.set(
                Pick::Time(
                    self.resolved(tick)
                        .time
                        .saturating_add_signed(i16::from(d) * 10)
                        .min(SPAN),
                ),
                tick,
            ),
            WidgetOp::Zoom(d) => {
                let c = self.resolved(tick);
                let current = c.inspected.unwrap_or_else(|| {
                    trip(c.day)
                        .stops
                        .partition_point(|s| s.actual <= c.time)
                        .saturating_sub(1)
                });
                self.set(
                    Pick::Stop(current.saturating_add_signed(d.into()).min(11)),
                    tick,
                );
            }
            WidgetOp::View => self.compare = !self.compare,
            WidgetOp::Verb => self.set(
                Pick::Stop(if self.inspected == Some(11) { 5 } else { 11 }),
                tick,
            ),
            WidgetOp::Tour => {
                *self = self.resolved(tick);
                self.tour = self.tour.is_none().then_some(tick);
            }
            _ => {}
        }
    }
}
fn wall(t: u16) -> String {
    let s = u32::from(t) + 6 * 3600 + 35 * 60;
    format!("{:02}:{:02}:{:02}", s / 3600, s / 60 % 60, s % 60)
}
fn offset(s: i32) -> String {
    let a = s.unsigned_abs();
    format!(
        "{}{:02}:{:02}",
        if s < 0 { '-' } else { '+' },
        a / 60,
        a % 60
    )
}

const MAP: Pane = Pane(0.091, 0.146, 0.702, 0.482);
const STAGE: Pane = Pane(0.091, 0.515, 0.702, 0.609);
const PLOT: Pane = Pane(0.091, 0.722, 0.702, 0.918);
const RAIL: Pane = Pane(0.727, 0.083, 0.961, 0.967);
const SELECT: Pane = Pane(0.743, 0.883, 0.95, 0.948);

// The height coordinate is reported speed. In the offset view the
// same fixes lie on a north-up geographic plane.
#[derive(Clone, Copy)]
struct Route(Option<Stage>);
impl Route {
    fn new(c: Ctrl, cam: OrbitCamera) -> Self {
        Self((!c.compare).then(|| {
            Stage::fit(
                (-0.07 + cam.yaw_off * 0.42).clamp(-0.54, 0.54),
                0.57 + cam.pitch_off * 0.42,
                stage25d::Box3D::new(-1., 1., 0., 0.23, -0.31, 0.31),
                [MAP.0, MAP.1, MAP.2, MAP.3],
            )
        }))
    }
    fn key(self) -> u64 {
        self.0.map_or(0, Stage::key)
    }
    fn at(self, u: f32, v: f32, h: f32) -> Pt {
        self.0.map_or_else(
            || MAP.pt(u, v),
            |s| s.at(2. * u - 1., 0.23 * h, 0.62 * (v - 0.5)),
        )
    }
    fn geo(self, lon: f32, lat: f32, kmh: u8) -> Pt {
        self.at(
            (lon - 22.16) / 2.89,
            (60.49 - lat) / 0.47,
            f32::from(kmh) / 180.,
        )
    }
    fn fix(self, f: Fix) -> Pt {
        self.geo(f.lon, f.lat, f.kmh)
    }
    fn floor(self, f: Fix) -> Pt {
        self.geo(f.lon, f.lat, 0)
    }
}
fn gps_u(t: u16) -> f32 {
    f32::from(t) / f32::from(SPAN)
}
fn station_u(i: usize) -> f32 {
    (i as f32 + 0.5) / 7.
}
fn delay_y(delta: i32) -> f32 {
    (540 - delta) as f32 / 720.
}
fn speed_y(kmh: u8) -> f32 {
    1. - f32::from(kmh) / 180.
}
fn dot(f: &mut PixelFb, p: Pt, r: f32, color: Ink, alpha: f32) {
    let (x, y) = px(f, p);
    f.ring_aa(x, y, r, color, 0.95, 2.65, alpha, false);
}
fn tint(v: u8) -> Ink {
    let q = (f32::from(v) / 175.).clamp(0., 1.).powf(0.9);
    std::array::from_fn(|i| {
        (f32::from(inks().cool[i]) + (f32::from(inks().warm[i]) - f32::from(inks().cool[i])) * q)
            as u8
    })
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
fn map(f: &mut PixelFb, day: usize, route: Route) {
    let k = inks();
    let at = |u, v| route.at(u, v, 0.);
    display::quad(
        f,
        [at(0., 0.), at(1., 0.), at(1., 1.), at(0., 1.)],
        k.wall,
        0.54,
    );
    for i in 0..=12 {
        let u = i as f32 / 12.;
        line(f, at(u, 0.), at(u, 1.), k.cool, 0.25);
    }
    for i in 0..=5 {
        let v = i as f32 / 5.;
        line(f, at(0., v), at(1., v), k.cool, 0.24);
    }
    for pair in trip(day).fixes.windows(2) {
        let [a, b] = [pair[0], pair[1]];
        if b.link {
            let ink = tint(b.kmh);
            if route.0.is_some() {
                display::quad(
                    f,
                    [route.floor(a), route.floor(b), route.fix(b), route.fix(a)],
                    ink,
                    0.28,
                );
                line(f, route.floor(a), route.floor(b), k.dim, 0.33);
            }
            line(f, route.fix(a), route.fix(b), ink, 0.89);
        } else {
            dot(f, route.fix(a), 1.6, k.violet, 0.75);
            dot(f, route.fix(b), 1.6, k.violet, 0.75);
        }
    }
    for &(x, y) in &archive().stations {
        dot(f, route.geo(x, y, 0), 3.8, k.cool, 0.91);
    }
}
fn stage(f: &mut PixelFb) {
    fill(f, STAGE, inks().bed, 0.78);
    line(
        f,
        STAGE.pt(station_u(0), 0.47),
        STAGE.pt(station_u(6), 0.47),
        inks().cool,
        0.55,
    );
    for i in 0..7 {
        let u = station_u(i);
        line(f, STAGE.pt(u, 0.14), STAGE.pt(u, 0.85), inks().cool, 0.30);
        dot(f, STAGE.pt(u, 0.47), 4., inks().cool, 0.85);
    }
}
fn speed_plot(f: &mut PixelFb, day: usize) {
    grid(f, PLOT, 16, 4);
    let mut prev = None;
    for a in &trip(day).fixes {
        let p = PLOT.pt(gps_u(a.t), speed_y(a.kmh));
        if let Some(b) = prev.filter(|_| a.link) {
            line(f, b, p, tint(a.kmh), 0.91);
        } else {
            dot(f, p, 1.6, tint(a.kmh), 0.66);
        }
        prev = Some(p);
    }
    for a in &trip(day).stops {
        let u = gps_u(a.actual);
        line(f, PLOT.pt(u, 0.88), PLOT.pt(u, 1.), inks().violet, 0.86);
    }
}
fn log_u(day: usize, s: Stop) -> f32 {
    station_u(s.station) + (day as f32 - 1.) * 0.027 + if s.arrival { -0.010 } else { 0.010 }
}
fn log_pt(day: usize, s: Stop) -> Pt {
    PLOT.pt(log_u(day, s), delay_y(s.delta()))
}

fn delay_plot(f: &mut PixelFb, active: usize) {
    grid(f, PLOT, 7, 4);
    line(
        f,
        PLOT.pt(0., delay_y(0)),
        PLOT.pt(1., delay_y(0)),
        inks().cool,
        0.65,
    );
    for (day, ink) in colors().into_iter().enumerate() {
        for s in &trip(day).stops {
            let u = log_u(day, *s);
            let opacity = if day == active { 1. } else { 0.56 };
            let t = PLOT.pt(u, delay_y(s.delta()));
            line(f, PLOT.pt(u, delay_y(0)), t, ink, 0.28 * opacity);
            dot(f, t, if s.arrival { 3.3 } else { 2. }, ink, opacity);
        }
    }
}
fn draw(f: &mut PixelFb, c: Ctrl, route: Route, moving: bool) {
    let pal = theme::pal();
    let key = BackdropKey {
        tag: TAG,
        w: f.w as u16,
        h: f.h as u16,
        pal_hash: display::palette_hash(),
        params: crate::holo::sig_hash(&[c.day as u64, route.key()]),
    };
    cache::get_or_render(f, key, moving, |f| {
        f.fill_bg(color_rgb(pal.night_bg));
        fill(f, RAIL, inks().panel, 0.85);
        map(f, c.day, route);
        stage(f);
        if c.compare {
            delay_plot(f, c.day);
        } else {
            speed_plot(f, c.day);
        }
        for (i, ink) in colors().into_iter().enumerate() {
            let (x, y) = SELECT.pt(i as f32 / 3., 0.);
            let (r, b) = SELECT.pt((i + 1) as f32 / 3., 1.);
            fill(
                f,
                Pane(x, y, r - 0.002, b),
                ink,
                if i == c.day { 0.46 } else { 0.19 },
            );
        }
        stage25d::draw_chamber_frame(f, color_rgb(pal.edge), color_rgb(pal.primary));
    });
    let (s, _) = c.stop();
    dot(
        f,
        STAGE.pt(station_u(s.station), 0.47),
        8.,
        inks().primary,
        1.,
    );
    if let Some(fix) = c.fix() {
        let (x, y) = route.fix(fix);
        line(f, route.floor(fix), (x, y), inks().text, 0.91);
        line(f, (x - 0.022, y), (x + 0.022, y), inks().primary, 0.68);
        line(f, (x, y - 0.035), (x, y + 0.035), inks().primary, 0.68);
        dot(f, (x, y), 8., inks().primary, 1.);
    }
    if c.compare {
        let u = station_u(s.station);
        line(f, PLOT.pt(u, 0.), PLOT.pt(u, 1.), inks().primary, 0.54);
        let t = log_pt(c.day, s);
        dot(f, t, 5.8, inks().primary, 0.91);
    } else {
        let u = gps_u(c.time);
        line(f, PLOT.pt(u, 0.), PLOT.pt(u, 1.), inks().primary, 0.84);
        if let Some(a) = c.fix() {
            dot(
                f,
                PLOT.pt(gps_u(a.t), speed_y(a.kmh)),
                5.,
                inks().primary,
                0.95,
            );
        }
    }
}
fn readouts(c: Ctrl) -> [String; 6] {
    let (s, known) = c.stop();
    let (fix, coords) = c.fix().map_or_else(
        || ("GPS GAP / NO FIX".into(), "+/-7s window".into()),
        |f| {
            (
                format!("GPS {:>3} km/h @{}", f.kmh, wall(f.t)),
                format!("{:.3}N {:.3}E", f.lat, f.lon),
            )
        },
    );
    [
        format!("{} {}", NAMES[s.station], s.description()),
        format!("PLAN   {} UTC", wall(s.planned)),
        if known {
            format!("LOG    {} {}", wall(s.actual), offset(s.delta()))
        } else {
            "LOG    NOT YET AT CURSOR".into()
        },
        fix,
        coords,
        format!("CURSOR {} UTC", wall(c.time)),
    ]
}
fn labels(buf: &mut Buffer, a: Rect, c: Ctrl) {
    let x = 0.743;
    label(
        buf,
        a,
        (0.091, 0.069),
        if c.compare {
            "01 / REPORTED GPS    [N UP]"
        } else {
            "01 / GPS CORRIDOR    HEIGHT = SPEED"
        },
        bold(TEAL),
    );
    if c.compare {
        label(buf, a, (0.032, 0.146), "60.49", fg(MUTED));
        label(buf, a, (0.032, 0.454), "60.02", fg(MUTED));
        label(buf, a, (0.095, 0.447), "WEST", fg(MUTED));
        label(buf, a, (0.65, 0.447), "EAST", fg(MUTED));
    } else {
        label(buf, a, (0.095, 0.147), "TURKU", fg(MUTED));
        label(buf, a, (0.595, 0.147), "HELSINKI", fg(MUTED));
    }
    for (i, s) in CODES.iter().enumerate() {
        label(
            buf,
            a,
            (STAGE.pt(station_u(i), 0.).0 - 0.013, 0.604),
            s,
            bold(if c.stop().0.station == i { MINT } else { MUTED }),
        );
    }
    let heading = if c.compare {
        "02 / STATION OFFSET [MIN]   17 / 18 / 19 DEC"
    } else {
        "02 / GPS SPEED [km/h]   TICKS = STOP LOG"
    };
    label(buf, a, (0.091, 0.671), heading, bold(TEAL));
    if c.compare {
        for (d, s) in [(540, "+9"), (0, " 0"), (-180, "-3")] {
            label(buf, a, (0.052, PLOT.pt(0., delay_y(d)).1), s, fg(MUTED));
        }
        for (i, s) in CODES.iter().enumerate() {
            label(
                buf,
                a,
                (PLOT.pt(station_u(i), 0.).0 - 0.013, 0.934),
                s,
                fg(MUTED),
            );
        }
    } else {
        for (v, s) in [(180, "180"), (90, " 90"), (0, "  0")] {
            label(buf, a, (0.052, PLOT.pt(0., speed_y(v)).1), s, fg(MUTED));
        }
        for (u, s) in [
            (0., "06:35"),
            (0.195, "07:00"),
            (0.43, "07:30"),
            (0.664, "08:00"),
            (0.898, "08:30"),
        ] {
            label(buf, a, (PLOT.pt(u, 0.).0, 0.934), s, fg(MUTED));
        }
    }
    label(buf, a, (x, 0.11), "IC 945 / STOP LOG", bold(TEAL));
    for (i, s) in readouts(c).iter().enumerate() {
        label(
            buf,
            a,
            (x, 0.202 + i as f32 * 0.098),
            s,
            bold(match i {
                2 => AMBER,
                3 => TEAL,
                _ => MINT,
            }),
        );
    }
    label(buf, a, (x, 0.803), "FINTRAFFIC", fg(MUTED));
    for i in 0..3 {
        label(
            buf,
            a,
            SELECT.pt((i as f32 + 0.16) / 3., 0.29),
            ["17", "18", "19"][i],
            bold(if i == c.day { MINT } else { MUTED }),
        );
    }
}
fn compact(buf: &mut Buffer, r: Rect, c: Ctrl) {
    let s = readouts(c);
    let area = display::readout(
        buf,
        r,
        &[
            &format!("IC 945 / {}", DAYS[c.day]),
            &s[0].replace('ä', "a"),
            &s[2],
            &s[1],
            &s[3],
            &s[4],
            &s[5],
            &c.delays(),
        ],
    );
    if c.compare {
        let stops = &trip(c.day).stops;
        let labels: [_; 12] = std::array::from_fn(|i| {
            let s = stops[i];
            format!(
                "{}{}",
                CODES[s.station],
                if s.arrival { "-A" } else { "-D" }
            )
        });
        display::categories(
            buf,
            area,
            "STOP LOG / OFFSET [S] / A ARRIVAL / D DEPARTURE",
            &labels,
            c.log_index(),
            |i| Some(stops[i].delta() as f32),
        );
    } else {
        display::plot(
            buf,
            area,
            "GPS km/h / 06:35 UTC",
            usize::from(SPAN) / 10 + 1,
            usize::from(c.time) / 10,
            |i| {
                Ctrl {
                    time: i as u16 * 10,
                    ..c
                }
                .fix()
                .map(|f| f32::from(f.kmh))
            },
        );
    }
}
pub(super) fn render(buf: &mut Buffer, r: Rect, st: &SceneState) {
    let c = Ctrl::read(st).resolved(st.tick);
    let Some(plot) = Ctrl::canvas(r, st) else {
        return compact(buf, r, c);
    };
    let a = plot.area;
    let route = Route::new(c, st.camera);
    display::present(buf, a, TAG, (c, route.key()), |f| {
        draw(f, c, route, st.camera.moving())
    });
    if let Some(r) = plot.summary {
        let speed = c
            .fix()
            .map_or_else(|| "GAP".to_owned(), |fix| fix.kmh.to_string());
        display::legend(
            buf,
            a,
            [0.735, 0.075, 0.963, 0.85],
            &[
                ("KM/H", &speed),
                ("PLAN UTC", &wall(c.stop().0.planned)),
                ("TIME UTC", &wall(c.time)),
            ],
        );
        return compact(buf, r, c);
    }
    display::header(
        buf,
        r,
        "FINTRAFFIC   /   IC 945   /   HELSINKI TO TURKU   /   DEC 2026",
        &format!(
            "{}   {} UTC   /   {}   /   {}",
            DAYS[c.day],
            wall(c.time),
            NAMES[c.stop().0.station],
            display::mode(c.tour)
        ),
        &c.delays(),
    );
    labels(buf, a, c);
    display::footer(
        buf,
        r,
        "STOP LOG OFFSET IN MM:SS   /   NEAREST GPS FIX WITHIN 7 S   /   DIGITRAFFIC CC BY 4.0",
    );
}
fn log_pick(p: Pt, aspect: f32) -> Option<Pick> {
    (0..3)
        .flat_map(|day| {
            trip(day).stops.iter().enumerate().map(move |(i, s)| {
                let (x, y) = log_pt(day, *s);
                (Pick::Log(day, i), ((x - p.0) * aspect).hypot(y - p.1))
            })
        })
        .min_by(|a, b| a.1.total_cmp(&b.1))
        .filter(|(_, d)| *d < 0.029)
        .map(|(pick, _)| pick)
}
fn pick_norm(c: Ctrl, route: Route, p: Pt, aspect: f32) -> Option<Pick> {
    if let Some((u, _)) = SELECT.hit(p) {
        return Some(Pick::Day((u * 3.) as usize));
    }
    if let Some((u, _)) = STAGE.hit(p) {
        return Some(Pick::Stop(first_event((u * 7.) as usize)));
    }
    if let Some((u, _)) = PLOT.hit(p) {
        return Some(if c.compare {
            log_pick(p, aspect).unwrap_or_else(|| Pick::Stop(first_event((u * 7.) as usize)))
        } else {
            Pick::Time((u * f32::from(SPAN)).round() as u16)
        });
    }
    MAP.hit(p)?;
    trip(c.day)
        .fixes
        .iter()
        .map(|f| {
            let (x, y) = route.fix(*f);
            (f.t, ((x - p.0) * aspect).hypot(y - p.1))
        })
        .min_by(|a, b| a.1.total_cmp(&b.1))
        .filter(|(_, d)| *d < 0.041)
        .map(|(t, _)| Pick::Time(t))
}
pub(super) fn pick(hit: display::Hit, st: &SceneState) -> Option<Pick> {
    let w = f32::from(hit.area.width);
    let h = f32::from(hit.area.height);
    let p = hit.point;
    let c = Ctrl::read(st).resolved(st.tick);
    pick_norm(c, Route::new(c, st.camera), p, 0.5 * w / h)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn official_stop_log_survives_a_real_terminal_gps_gap() {
        assert_eq!(
            archive().trips.each_ref().map(|t| t.fixes.len()),
            [717, 676, 743]
        );
        for t in &archive().trips {
            assert!(t.fixes.windows(2).all(|a| a[1].t > a[0].t));
            assert!(
                t.fixes
                    .windows(2)
                    .any(|a| !a[1].link && a[1].t - a[0].t > 25)
            );
        }
        let mut c = Ctrl::default();
        assert_eq!(c.stop().0.delta(), 482);
        assert_eq!(wall(c.time), "07:43:02");
        c.set(Pick::Day(1), 0);
        c.set(Pick::Stop(11), 0);
        assert_eq!(c.stop().0.delta(), 12);
        assert_eq!(wall(c.time), "08:39:12");
        assert_eq!(trip(1).fixes.last().unwrap().t + 59, c.time);
        assert!(c.fix().is_none());
    }

    #[test]
    fn timeline_and_station_clicks_use_render_geometry() {
        let mut c = Ctrl::default();
        let p = pick_norm(
            c,
            Route::new(c, Default::default()),
            STAGE.pt(station_u(6), 0.4),
            1.5,
        )
        .unwrap();
        assert_eq!(p, Pick::Stop(11));
        c.set(p, 0);
        assert_eq!(c.stop().0.delta(), 134);
        c.action(WidgetOp::Tour, 10);
        assert_eq!(c.resolved(13).time, c.time + 10);
        assert_eq!(
            pick_norm(c, Route::new(c, Default::default()), PLOT.pt(0.5, 0.5), 1.5),
            Some(Pick::Time(SPAN / 2))
        );
        c.action(WidgetOp::View, 13);
        assert_eq!(
            pick_norm(
                c,
                Route::new(c, Default::default()),
                PLOT.pt(station_u(3), 0.91),
                1.5
            ),
            Some(Pick::Stop(5))
        );
        let f = trip(c.day).fixes[40];
        let route = Route::new(c, OrbitCamera::default());
        for day in 0..3 {
            let p = log_pt(day, trip(day).stops[6]);
            assert_eq!(pick_norm(c, route, p, 1.5), Some(Pick::Log(day, 6)));
        }
        assert!(matches!(
            pick_norm(c, route, route.fix(f), 1.5),
            Some(Pick::Time(_))
        ));
    }
}
