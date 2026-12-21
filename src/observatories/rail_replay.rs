//! Three completed runs per passenger service: Digitraffic GPS and independent station logs.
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
    "FINTRAFFIC / DIGITRAFFIC / PASSENGER RAIL ARCHIVE / CC BY 4.0",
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
const fn service(
    id: &'static str,
    name: &'static str,
    region: &'static str,
    aliases: &'static str,
) -> crate::places::Place {
    crate::places::Place::new(
        id,
        name,
        region,
        "GPS speed and stop logs / 17-19 Dec 2026",
        URL,
    )
    .aliases(aliases)
}

// Each route opens at its central commercial stop. Use its Digitraffic station
// coordinates so routes sharing a terminus have distinct map targets.
pub(crate) const PLACES: &[crate::places::Place] = &[
    service(
        "945",
        "Helsinki to Turku",
        "Finland",
        "IC 945 Pasila Leppävaara Leppavaara Karjaa Salo Kupittaa",
    ).coords(60.068724, 23.66126), // Karjaa
    service(
        "21",
        "Helsinki to Oulu",
        "Finland",
        "IC 21 S 21 Pasila Tikkurila Tampere Seinäjoki Seinajoki Kauhava Kokkola Ylivieska",
    ).coords(62.792016, 22.844217), // Seinäjoki
    service(
        "401",
        "Oulu to Haparanda",
        "Finland / Sweden",
        "IC 401 Kemi Tornio-Itäinen Tornio Haaparanta pohjoinen",
    ).coords(65.850823, 24.18508), // Tornio-Itäinen
    service(
        "150",
        "Jyväskylä to Helsinki",
        "Finland",
        "IC 150 Jyvaskyla Jämsä Jamsa Orivesi Tampere Tikkurila Pasila",
    ).coords(61.498236, 23.773454), // Tampere
    service(
        "723",
        "Pieksämäki to Joensuu",
        "Finland",
        "HDM 723 Pieksamaki Varkaus Heinävesi Heinavesi Vihtari Viinijärvi Viinijarvi",
    ).coords(62.380739, 29.029282), // Vihtari
    service(
        "2",
        "Imatra to Helsinki",
        "Finland",
        "S 2 IC 2 Lappeenranta Kouvola Lahti Tikkurila Pasila",
    ).coords(60.97647, 25.657397), // Lahti
    service(
        "1661",
        "Lahti to Kouvola",
        "Finland",
        "HL 1661 Line O Villähde Villahde Nastola Uusikylä Uusikyla Kausala Koria",
    ).coords(60.927722, 25.993966), // Uusikylä
    service(
        "461",
        "Tampere to Pori",
        "Finland",
        "IC 461 Tesoma Nokia Karkku Vammala Kokemäki Kokemaki Harjavalta",
    ).coords(61.349519, 22.887664), // Vammala
    service(
        "910",
        "Tampere to Turku",
        "Finland",
        "IC 910 Toijala Humppila Loimaa",
    ).coords(60.919507, 23.362536), // Humppila
    service(
        "8039",
        "Helsinki to Leppävaara",
        "Finland",
        "HL 8039 Line A Leppavaara Pasila Ilmala Huopalahti Valimo Pitäjänmäki Pitajanmaki Mäkkylä Makkyla",
    ).coords(60.222028, 24.87583), // Valimo
];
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
    kind: &'static str,
    fixes: Vec<Fix>,
    stops: Vec<Stop>,
}
struct Station {
    code: &'static str,
    name: &'static str,
    point: Pt,
}

#[derive(Default)]
struct Archive {
    trips: [Trip; 3],
    stations: Vec<Station>,
    start: u32,
    span: u16,
    speed: u8,
    early: i32,
    late: i32,
    bounds: [f32; 4],
}
impl Archive {
    fn measure(&mut self) {
        let mut bounds = [180_f32, 90_f32, -180_f32, -90_f32];
        let positions = self.trips.iter().flat_map(|t| &t.fixes);
        self.speed = positions
            .clone()
            .map(|f| f.kmh)
            .max()
            .unwrap()
            .next_multiple_of(20);
        for (x, y) in positions
            .map(|f| (f.lon, f.lat))
            .chain(self.stations.iter().map(|s| s.point))
        {
            bounds[0] = bounds[0].min(x);
            bounds[1] = bounds[1].min(y);
            bounds[2] = bounds[2].max(x);
            bounds[3] = bounds[3].max(y);
        }
        self.bounds = bounds;
        let deltas = self.trips.iter().flat_map(|t| &t.stops).map(|s| s.delta());
        self.early = -60 * ((-deltas.clone().min().unwrap() + 59) / 60).max(2);
        self.late = 60 * ((deltas.max().unwrap() + 59) / 60).max(3);
    }
}

fn service_index(number: &str) -> usize {
    PLACES.iter().position(|p| p.id == number).unwrap()
}
fn day_index(s: &str) -> usize {
    DAYS.iter().position(|&d| d == s).unwrap()
}
fn stations(data: &mut [Archive]) {
    for line in archive_labels!("rail_replay/stations.csv").lines().skip(1) {
        let [number, start, minutes, code, name, lon, lat] = fields(line);
        let a = &mut data[service_index(number)];
        let (h, m) = start.split_once(':').unwrap();
        a.start = h.parse::<u32>().unwrap() * 3600 + m.parse::<u32>().unwrap() * 60;
        a.span = minutes.parse::<u16>().unwrap() * 60;
        a.stations.push(Station {
            code,
            name,
            point: (lon.parse().unwrap(), lat.parse().unwrap()),
        });
    }
}
fn fields<const N: usize>(line: &str) -> [&str; N] {
    let mut row = line.split(',');
    std::array::from_fn(|_| row.next().unwrap())
}
fn archive() -> &'static [Archive; PLACES.len()] {
    static DATA: OnceLock<[Archive; PLACES.len()]> = OnceLock::new();
    DATA.get_or_init(|| {
        let mut data = std::array::from_fn(|_| Archive::default());
        stations(&mut data);
        for line in archive_text!("rail_replay/fixes.csv").lines().skip(1) {
            let [number, date, t, lon, lat, kmh, link] = fields(line);
            data[service_index(number)].trips[day_index(date)]
                .fixes
                .push(Fix {
                    t: t.parse().unwrap(),
                    lon: lon.parse().unwrap(),
                    lat: lat.parse().unwrap(),
                    kmh: kmh.parse().unwrap(),
                    link: link == "1",
                });
        }
        for line in archive_labels!("rail_replay/stops.csv").lines().skip(1) {
            let [number, date, kind, station, event, planned, actual] = fields(line);
            let trip = &mut data[service_index(number)].trips[day_index(date)];
            trip.kind = kind;
            trip.stops.push(Stop {
                station: station.parse().unwrap(),
                arrival: event == "A",
                planned: planned.parse().unwrap(),
                actual: actual.parse().unwrap(),
            });
        }
        for a in &mut data {
            a.measure();
        }
        data
    })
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
    service: u8,
    day: usize,
    time: u16,
    inspected: Option<usize>,
    compare: bool,
    tour: Option<u64>,
}
impl Default for Ctrl {
    fn default() -> Self {
        Self {
            service: 0,
            day: 2,
            time: 4082,
            inspected: Some(5),
            compare: false,
            tour: None,
        }
    }
}
impl Ctrl {
    pub(super) fn locate(&mut self, index: usize) {
        if index < PLACES.len() && index != usize::from(self.service) {
            *self = Self {
                service: index as u8,
                ..Self::default()
            };
            self.set(Pick::Stop(self.middle()), 0);
        }
    }
    fn middle(self) -> usize {
        first_event(self.data().stations.len() / 2)
    }
    fn last(self) -> usize {
        self.trip(self.day).stops.len() - 1
    }
    fn data(self) -> &'static Archive {
        &archive()[usize::from(self.service)]
    }
    fn trip(self, day: usize) -> &'static Trip {
        &self.data().trips[day]
    }
    fn train(self) -> String {
        format!(
            "{} {}",
            self.trip(self.day).kind,
            PLACES[usize::from(self.service)].id
        )
    }
    fn resolved(mut self, tick: u64) -> Self {
        if let Some(t) = self.tour {
            let d = (tick.saturating_sub(t) / 3) % (u64::from(self.data().span) + 1);
            self.time =
                ((u64::from(self.time) + d * 10) % (u64::from(self.data().span) + 1)) as u16;
            self.inspected = None;
        }
        self
    }
    fn stop(self) -> (Stop, bool) {
        let rows = &self.trip(self.day).stops;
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
        let [a, b, c] = [0, 1, 2].map(|d| offset(self.trip(d).stops[i].delta()));
        let s = self.stop().0;
        format!(
            "{} {}   /   DEC 17 {a}   18 {b}   19 {c}",
            self.data().stations[s.station].code,
            s.description()
        )
    }

    fn fix(self) -> Option<Fix> {
        let rows = &self.trip(self.day).fixes;
        let j = rows.partition_point(|s| s.t < self.time);
        [j.checked_sub(1).and_then(|i| rows.get(i)), rows.get(j)]
            .into_iter()
            .flatten()
            .copied()
            .min_by_key(|s| s.t.abs_diff(self.time))
            .filter(|s| {
                let logs = &self.trip(self.day).stops;
                self.time >= logs[0].actual
                    && self.time <= logs[self.last()].actual
                    && s.t.abs_diff(self.time) <= GPS_RADIUS
            })
    }
    pub(super) fn set(&mut self, p: Pick, tick: u64) {
        *self = self.resolved(tick);
        self.tour = None;
        match p {
            Pick::Log(day, i) => {
                self.day = day;
                self.time = self.trip(day).stops[i].actual;
                self.inspected = Some(i);
            }
            Pick::Day(day) => {
                self.day = day;
                if let Some(i) = self.inspected {
                    self.time = self.trip(day).stops[i].actual;
                }
            }
            Pick::Time(time) => {
                self.time = time;
                self.inspected = None;
            }
            Pick::Stop(i) => {
                self.time = self.trip(self.day).stops[i].actual;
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
                        .min(self.data().span),
                ),
                tick,
            ),
            WidgetOp::Zoom(d) => {
                let c = self.resolved(tick);
                let current = c.inspected.unwrap_or_else(|| {
                    c.trip(c.day)
                        .stops
                        .partition_point(|s| s.actual <= c.time)
                        .saturating_sub(1)
                });
                self.set(
                    Pick::Stop(current.saturating_add_signed(d.into()).min(self.last())),
                    tick,
                );
            }
            WidgetOp::View => self.compare = !self.compare,
            WidgetOp::Verb => self.set(
                Pick::Stop(if self.inspected == Some(self.last()) {
                    self.middle()
                } else {
                    self.last()
                }),
                tick,
            ),
            WidgetOp::Tour => {
                *self = self.resolved(tick);
                self.tour = self.tour.is_none().then_some(tick);
            }
            _ => {}
        }
    }
    fn time_ticks(self) -> impl Iterator<Item = u16> {
        let minutes = self.data().span / 60;
        let start = (self.data().start / 60) as u16;
        let step = [5, 10, 15, 20, 30, 60]
            .into_iter()
            .find(|n| *n * 6 >= minutes)
            .unwrap();
        // Keep the first clock stamp and align remaining ticks to UTC.
        std::iter::once(0).chain(
            (minutes / 7..=minutes * 9 / 10)
                .filter(move |m| (start + m).is_multiple_of(step))
                .map(|m| m * 60),
        )
    }
    fn wall(self, t: u16) -> String {
        let s = u32::from(t) + self.data().start;
        format!("{:02}:{:02}:{:02}", s / 3600, s / 60 % 60, s % 60)
    }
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
struct Route {
    stage: Option<Stage>,
    center: Pt,
    longitude_scale: f32,
    scale: Pt,
    turn: bool,
    speed: u8,
}
impl Route {
    fn new(c: Ctrl, cam: OrbitCamera, area: Rect) -> Self {
        let stage = (!c.compare).then(|| {
            Stage::fit(
                (-0.07 + cam.yaw_off * 0.42).clamp(-0.54, 0.54),
                0.57 + cam.pitch_off * 0.42,
                stage25d::Box3D::new(-1., 1., 0., 0.23, -0.31, 0.31),
                [MAP.0, MAP.1, MAP.2, MAP.3],
            )
        });
        let [west, south, east, north] = c.data().bounds;
        let center = ((west + east) * 0.5, (south + north) * 0.5);
        let cos = center.1.to_radians().cos();
        let (dx, dy) = ((east - west) * cos, north - south);
        // Keep the geographic map north up. For long north-south journeys,
        // rotate the speed relief a quarter turn so the corridor stays legible.
        let turn = !c.compare && dy > dx;
        let (width, height) = if turn { (dy, dx) } else { (dx, dy) };
        let aspect = if c.compare {
            let (w, h) = display::pixels(area);
            w.max(1) as f32 * (MAP.2 - MAP.0) / (h.max(1) as f32 * (MAP.3 - MAP.1))
        } else {
            2. / 0.62
        };
        let scale = 0.91 / (width / aspect).max(height);
        Self {
            stage,
            center,
            longitude_scale: cos,
            scale: (scale / aspect, scale),
            turn,
            speed: c.data().speed,
        }
    }
    fn key(self) -> u64 {
        self.stage.map_or(0, Stage::key)
    }
    fn at(self, u: f32, v: f32, h: f32) -> Pt {
        self.stage.map_or_else(
            || MAP.pt(u, v),
            |s| s.at(2. * u - 1., 0.23 * h, 0.62 * (v - 0.5)),
        )
    }
    fn geo(self, lon: f32, lat: f32, kmh: u8) -> Pt {
        let x = (lon - self.center.0) * self.longitude_scale;
        let y = self.center.1 - lat;
        let (u, v) = if self.turn { (-y, x) } else { (x, y) };
        self.at(
            0.5 + u * self.scale.0,
            0.5 + v * self.scale.1,
            f32::from(kmh) / f32::from(self.speed),
        )
    }
    fn fix(self, f: Fix) -> Pt {
        self.geo(f.lon, f.lat, f.kmh)
    }
    fn floor(self, f: Fix) -> Pt {
        self.geo(f.lon, f.lat, 0)
    }
}
impl Ctrl {
    fn gps_u(self, t: u16) -> f32 {
        f32::from(t) / f32::from(self.data().span)
    }
    fn station_u(self, i: usize) -> f32 {
        (i as f32 + 0.5) / self.data().stations.len() as f32
    }
    fn delay_y(self, delta: i32) -> f32 {
        let a = self.data();
        (a.late - delta) as f32 / (a.late - a.early) as f32
    }
    fn speed_y(self, kmh: u8) -> f32 {
        1. - f32::from(kmh) / f32::from(self.data().speed)
    }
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
fn map(f: &mut PixelFb, c: Ctrl, route: Route) {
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
    for pair in c.trip(c.day).fixes.windows(2) {
        let [a, b] = [pair[0], pair[1]];
        if b.link {
            let ink = tint(b.kmh);
            if route.stage.is_some() {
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
    for station in &c.data().stations {
        let (x, y) = station.point;
        dot(f, route.geo(x, y, 0), 3.8, k.cool, 0.91);
    }
}
fn stage(f: &mut PixelFb, c: Ctrl) {
    fill(f, STAGE, inks().bed, 0.78);
    line(
        f,
        STAGE.pt(c.station_u(0), 0.47),
        STAGE.pt(c.station_u(c.data().stations.len() - 1), 0.47),
        inks().cool,
        0.55,
    );
    for i in 0..c.data().stations.len() {
        let u = c.station_u(i);
        line(f, STAGE.pt(u, 0.14), STAGE.pt(u, 0.85), inks().cool, 0.30);
        dot(f, STAGE.pt(u, 0.47), 4., inks().cool, 0.85);
    }
}
fn speed_plot(f: &mut PixelFb, c: Ctrl) {
    grid(f, PLOT, 16, 4);
    let mut prev = None;
    for a in &c.trip(c.day).fixes {
        let p = PLOT.pt(c.gps_u(a.t), c.speed_y(a.kmh));
        if let Some(b) = prev.filter(|_| a.link) {
            line(f, b, p, tint(a.kmh), 0.91);
        } else {
            dot(f, p, 1.6, tint(a.kmh), 0.66);
        }
        prev = Some(p);
    }
    for a in &c.trip(c.day).stops {
        let u = c.gps_u(a.actual);
        line(f, PLOT.pt(u, 0.88), PLOT.pt(u, 1.), inks().violet, 0.86);
    }
}
fn log_u(c: Ctrl, day: usize, s: Stop) -> f32 {
    c.station_u(s.station) + (day as f32 - 1.) * 0.027 + if s.arrival { -0.010 } else { 0.010 }
}
fn log_pt(c: Ctrl, day: usize, s: Stop) -> Pt {
    PLOT.pt(log_u(c, day, s), c.delay_y(s.delta()))
}

fn delay_plot(f: &mut PixelFb, c: Ctrl) {
    grid(f, PLOT, c.data().stations.len(), 4);
    line(
        f,
        PLOT.pt(0., c.delay_y(0)),
        PLOT.pt(1., c.delay_y(0)),
        inks().cool,
        0.65,
    );
    for (day, ink) in colors().into_iter().enumerate() {
        for s in &c.trip(day).stops {
            let u = log_u(c, day, *s);
            let opacity = if day == c.day { 1. } else { 0.56 };
            let t = PLOT.pt(u, c.delay_y(s.delta()));
            line(f, PLOT.pt(u, c.delay_y(0)), t, ink, 0.28 * opacity);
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
        params: crate::holo::sig_hash(&[c.service.into(), c.day as u64, route.key()]),
    };
    cache::get_or_render(f, key, moving, |f| {
        f.fill_bg(color_rgb(pal.night_bg));
        fill(f, RAIL, inks().panel, 0.85);
        map(f, c, route);
        stage(f, c);
        if c.compare {
            delay_plot(f, c);
        } else {
            speed_plot(f, c);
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
        STAGE.pt(c.station_u(s.station), 0.47),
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
        let u = c.station_u(s.station);
        line(f, PLOT.pt(u, 0.), PLOT.pt(u, 1.), inks().primary, 0.54);
        let t = log_pt(c, c.day, s);
        dot(f, t, 5.8, inks().primary, 0.91);
    } else {
        let u = c.gps_u(c.time);
        line(f, PLOT.pt(u, 0.), PLOT.pt(u, 1.), inks().primary, 0.84);
        if let Some(a) = c.fix() {
            dot(
                f,
                PLOT.pt(c.gps_u(a.t), c.speed_y(a.kmh)),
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
                format!("GPS {:>3} km/h @{}", f.kmh, c.wall(f.t)),
                format!("{:.3}N {:.3}E", f.lat, f.lon),
            )
        },
    );
    [
        format!("{} {}", c.data().stations[s.station].name, s.description()),
        format!("PLAN   {} UTC", c.wall(s.planned)),
        if known {
            format!("LOG    {} {}", c.wall(s.actual), offset(s.delta()))
        } else {
            "LOG    NOT YET AT CURSOR".into()
        },
        fix,
        coords,
        format!("CURSOR {} UTC", c.wall(c.time)),
    ]
}
fn map_labels(buf: &mut Buffer, a: Rect, c: Ctrl, route: Route) {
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
        let radius = 0.5 / route.scale.1;
        for (v, lat) in [(0., route.center.1 + radius), (1., route.center.1 - radius)] {
            label(
                buf,
                a,
                (0.032, MAP.pt(0., v).1),
                &format!("{lat:.2}"),
                fg(MUTED),
            );
        }
        label(buf, a, (0.095, 0.447), "WEST", fg(MUTED));
        label(buf, a, (0.65, 0.447), "EAST", fg(MUTED));
    } else {
        let start = c.data().stations.first().unwrap();
        let end = c.data().stations.last().unwrap();
        let ordered = if route.turn {
            start.point.1 < end.point.1
        } else {
            start.point.0 < end.point.0
        };
        let (left, right) = if ordered { (start, end) } else { (end, start) };
        let endpoint = |s: &Station| {
            if s.name.chars().count() <= 10 {
                s.name.to_uppercase()
            } else {
                s.code.to_string()
            }
        };
        label(buf, a, (0.095, 0.147), &endpoint(left), fg(MUTED));
        let right = endpoint(right);
        let x = 0.697 - right.chars().count() as f32 / f32::from(a.width.max(1));
        label(buf, a, (x, 0.147), &right, fg(MUTED));
    }
    for (i, s) in c.data().stations.iter().enumerate() {
        label(
            buf,
            a,
            (STAGE.pt(c.station_u(i), 0.).0 - 0.013, 0.604),
            s.code,
            bold(if c.stop().0.station == i { MINT } else { MUTED }),
        );
    }
}

fn labels(buf: &mut Buffer, a: Rect, c: Ctrl, route: Route) {
    let x = 0.743;
    map_labels(buf, a, c, route);
    let heading = if c.compare {
        "02 / STATION OFFSET [MIN]   17 / 18 / 19 DEC"
    } else {
        "02 / GPS SPEED [km/h]   TICKS = STOP LOG"
    };
    label(buf, a, (0.091, 0.671), heading, bold(TEAL));
    if c.compare {
        for d in [c.data().late, 0, c.data().early] {
            label(
                buf,
                a,
                (0.052, PLOT.pt(0., c.delay_y(d)).1),
                &format!("{:+}", d / 60),
                fg(MUTED),
            );
        }
        for (i, s) in c.data().stations.iter().enumerate() {
            label(
                buf,
                a,
                (PLOT.pt(c.station_u(i), 0.).0 - 0.013, 0.934),
                s.code,
                fg(MUTED),
            );
        }
    } else {
        let cap = c.data().speed;
        for v in [cap, cap / 2, 0] {
            label(
                buf,
                a,
                (0.052, PLOT.pt(0., c.speed_y(v)).1),
                &format!("{v:3}"),
                fg(MUTED),
            );
        }
        for t in c.time_ticks() {
            label(
                buf,
                a,
                (PLOT.pt(c.gps_u(t), 0.).0, 0.934),
                &c.wall(t)[..5],
                fg(MUTED),
            );
        }
    }
    label(
        buf,
        a,
        (x, 0.11),
        &format!("{} / STOP LOG", c.train()),
        bold(TEAL),
    );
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
fn compact_log<const N: usize>(buf: &mut Buffer, area: Rect, c: Ctrl) {
    let stops = &c.trip(c.day).stops;
    let labels: [_; N] = std::array::from_fn(|i| {
        let s = stops[i];
        format!(
            "{}{}",
            c.data().stations[s.station].code.replace('Ä', "A"),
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
    )
}
fn compact(buf: &mut Buffer, r: Rect, c: Ctrl) {
    let s = readouts(c);
    let area = display::readout(
        buf,
        r,
        &[
            &format!("{} / {}", c.train(), DAYS[c.day]),
            &s[0].replace('ä', "a").replace('Ä', "A"),
            &s[2],
            &s[1],
            &s[3],
            &s[4],
            &s[5],
            &c.delays().replace('Ä', "A"),
        ],
    );
    if c.compare {
        match c.trip(c.day).stops.len() {
            8 => compact_log::<8>(buf, area, c),
            10 => compact_log::<10>(buf, area, c),
            12 => compact_log::<12>(buf, area, c),
            14 => compact_log::<14>(buf, area, c),
            16 => compact_log::<16>(buf, area, c),
            _ => unreachable!(),
        }
    } else {
        display::plot(
            buf,
            area,
            &format!("GPS km/h / {} UTC", &c.wall(0)[..5]),
            usize::from(c.data().span) / 10 + 1,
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
    let route = Route::new(c, st.camera, a);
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
                ("PLAN UTC", &c.wall(c.stop().0.planned)),
                ("TIME UTC", &c.wall(c.time)),
            ],
        );
        return compact(buf, r, c);
    }
    display::header(
        buf,
        r,
        &format!(
            "FINTRAFFIC   /   {}   /   {}   /   DEC 2026",
            c.train(),
            PLACES[usize::from(c.service)].name.to_uppercase()
        ),
        &format!(
            "{}   {} UTC   /   {}   /   {}",
            DAYS[c.day],
            c.wall(c.time),
            c.data().stations[c.stop().0.station].name,
            display::mode(c.tour)
        ),
        &c.delays(),
    );
    labels(buf, a, c, route);
    display::footer(
        buf,
        r,
        "STOP LOG OFFSET IN MM:SS   /   NEAREST GPS FIX WITHIN 7 S   /   DIGITRAFFIC CC BY 4.0",
    );
}
fn log_pick(c: Ctrl, p: Pt, aspect: f32) -> Option<Pick> {
    (0..3)
        .flat_map(|day| {
            c.trip(day).stops.iter().enumerate().map(move |(i, s)| {
                let (x, y) = log_pt(c, day, *s);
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
        return Some(Pick::Stop(first_event(
            (u * c.data().stations.len() as f32) as usize,
        )));
    }
    if let Some((u, _)) = PLOT.hit(p) {
        return Some(if c.compare {
            log_pick(c, p, aspect).unwrap_or_else(|| {
                Pick::Stop(first_event((u * c.data().stations.len() as f32) as usize))
            })
        } else {
            Pick::Time((u * f32::from(c.data().span)).round() as u16)
        });
    }
    MAP.hit(p)?;
    c.trip(c.day)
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
    pick_norm(c, Route::new(c, st.camera, hit.area), p, 0.5 * w / h)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn official_stop_log_survives_a_real_terminal_gps_gap() {
        assert_eq!(
            archive()[0].trips.each_ref().map(|t| t.fixes.len()),
            [717, 676, 743]
        );
        for t in &archive()[0].trips {
            assert!(t.fixes.windows(2).all(|a| a[1].t > a[0].t));
            assert!(
                t.fixes
                    .windows(2)
                    .any(|a| !a[1].link && a[1].t - a[0].t > 25)
            );
        }
        let mut c = Ctrl::default();
        assert_eq!(c.stop().0.delta(), 482);
        assert_eq!(c.wall(c.time), "07:43:02");
        assert_eq!(
            c.time_ticks().collect::<Vec<_>>(),
            [0, 1500, 3300, 5100, 6900]
        );
        c.set(Pick::Day(1), 0);
        c.set(Pick::Stop(11), 0);
        assert_eq!(c.stop().0.delta(), 12);
        assert_eq!(c.wall(c.time), "08:39:12");
        assert_eq!(c.trip(1).fixes.last().unwrap().t + 59, c.time);
        assert!(c.fix().is_none());
    }

    #[test]
    fn tracking_selects_oulu_and_retains_daily_train_types() {
        let snapshots = std::collections::BTreeMap::new();
        let mut track = crate::tracking::Tracking::default();
        track.place = 1;
        let mut c = Ctrl::read(&SceneState::demo_for_test(&snapshots, &track));
        assert_eq!(c.train(), "S 21");
        c.action(WidgetOp::Tab(1), 0);
        c.action(WidgetOp::Verb, 0);
        track.observatory = super::super::Control::RailReplay(c);
        let c = Ctrl::read(&SceneState::demo_for_test(&snapshots, &track));
        assert_eq!(c.train(), "IC 21");
        assert_eq!(c.wall(c.time), "10:08:00");
        assert_eq!(c.data().stations[c.stop().0.station].name, "Oulu");
    }

    fn verify_trip(c: Ctrl, area: Rect) {
        let route = Route::new(c, Default::default(), area);
        let trip = c.trip(c.day);
        assert_eq!(trip.stops.len(), 2 * c.data().stations.len() - 2);
        assert!(trip.fixes.windows(2).all(|f| f[0].t < f[1].t));
        for &fix in &trip.fixes {
            assert!(MAP.hit(route.fix(fix)).is_some());
            assert!((0.0..=1.0).contains(&c.speed_y(fix.kmh)));
        }
        for (i, &stop) in trip.stops.iter().enumerate() {
            assert!(stop.actual <= c.data().span);
            let p = STAGE.pt(c.station_u(stop.station), 0.5);
            assert_eq!(
                pick_norm(c, route, p, 1.5),
                Some(Pick::Stop(first_event(stop.station)))
            );
            assert_eq!(
                log_pick(c, log_pt(c, c.day, stop), 1.5),
                Some(Pick::Log(c.day, i))
            );
        }
    }

    #[test]
    fn route_scales_and_picks_fit_all_runs() {
        let area = Rect::new(0, 0, 120, 40);
        let mut c = Ctrl::default();
        for (service, place) in PLACES.iter().enumerate() {
            c.locate(service);
            assert_eq!(c.log_index(), c.middle());
            let (lat, lon) = place.coordinates.unwrap();
            assert_eq!(
                (lon as f32, lat as f32),
                c.data().stations[c.stop().0.station].point
            );
            for day in 0..3 {
                c.set(Pick::Day(day), 0);
                for compare in [false, true] {
                    c.compare = compare;
                    verify_trip(c, area);
                    compact(&mut Buffer::empty(area), area, c);
                }
            }
        }
    }

    #[test]
    fn timeline_and_station_clicks_use_render_geometry() {
        let mut c = Ctrl::default();
        let p = pick_norm(
            c,
            Route::new(c, Default::default(), Rect::new(0, 0, 120, 40)),
            STAGE.pt(c.station_u(6), 0.4),
            1.5,
        )
        .unwrap();
        assert_eq!(p, Pick::Stop(11));
        c.set(p, 0);
        assert_eq!(c.stop().0.delta(), 134);
        c.action(WidgetOp::Tour, 10);
        assert_eq!(c.resolved(13).time, c.time + 10);
        assert_eq!(
            pick_norm(
                c,
                Route::new(c, Default::default(), Rect::new(0, 0, 120, 40)),
                PLOT.pt(0.5, 0.5),
                1.5
            ),
            Some(Pick::Time(c.data().span / 2))
        );
        c.action(WidgetOp::View, 13);
        assert_eq!(
            pick_norm(
                c,
                Route::new(c, Default::default(), Rect::new(0, 0, 120, 40)),
                PLOT.pt(c.station_u(3), 0.91),
                1.5
            ),
            Some(Pick::Stop(5))
        );
        let f = c.trip(c.day).fixes[40];
        let route = Route::new(c, OrbitCamera::default(), Rect::new(0, 0, 120, 40));
        for day in 0..3 {
            let p = log_pt(c, day, c.trip(day).stops[6]);
            assert_eq!(pick_norm(c, route, p, 1.5), Some(Pick::Log(day, 6)));
        }
        assert!(matches!(
            pick_norm(c, route, route.fix(f), 1.5),
            Some(Pick::Time(_))
        ));
    }
}
