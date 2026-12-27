//! Observer-local Sun and twilight. Day boundaries follow the city's IANA
//! zone, including 23/25 hour days. The chart always spans elapsed time.
mod drawing;

use super::{
    comparison as chart,
    display::{self, Hit, Pane},
    history::cycle,
};
use crate::{astro, keymap::WidgetOp, places::Place, scenes::SceneState};
use chrono_tz::Tz;
use ratatui::{buffer::Buffer, layout::Rect};
use sgp4::chrono::{DateTime, Datelike, Duration, NaiveDate, TimeZone};
include!(concat!(
    env!("WORLDDATA_FIXTURES_DIR"),
    "/observations/cities.inc"
));

pub(super) const BANDS: (u16, u16) = (3, 1);
pub(super) const KEYS: crate::keymap::WidgetKeys =
    super::keys("Day", "Light", "Year", "Now", Some("Week"));
pub(super) const SOURCES: &[&str] = &[
    "Calculated locally with the Cybercenter solar ephemeris. Approximate times for a level horizon. Terrain and weather are excluded.",
    "Sunrise at centre altitude -0.833 degrees. Civil, nautical and astronomical twilight at -6, -12 and -18 degrees.",
    "https://aa.usno.navy.mil/faq/RST_defs",
    "City names and coordinates from GeoNames, CC BY 4.0. Civil clock rules from IANA via chrono-tz. A custom city without a matching zone uses UTC.",
    "https://www.geonames.org/",
    "https://www.iana.org/time-zones",
    "A/D day, W/S twilight threshold, +/- week. V switches the dome and annual calendar. Click the lower trace to inspect a time. F resets to now.",
];

const LIGHT: [(&str, f64); 4] = [
    ("Sun", -0.833),
    ("Civil", -6.),
    ("Nautical", -12.),
    ("Astronomical", -18.),
];
const YEAR: Pane = Pane(0.04, 0.052, 0.96, 0.51);
const TRACK: Pane = Pane(0.04, 0.64, 0.96, 0.92);
const STEPS: usize = 288;

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, Hash)]
pub(crate) struct Ctrl {
    site: usize,
    delta: i16,
    light: usize,
    year: bool,
    manual: Option<u16>,
    tour: Option<u64>,
}

impl Ctrl {
    pub(super) fn locate(&mut self, index: usize) {
        self.site = index.min(SITES.len() - 1);
    }
    pub(super) fn is_3d(self) -> bool {
        !self.year
    }
    fn at(mut self, tick: u64) -> Self {
        if self.tour.is_some() {
            self.delta =
                chart::tour((self.delta + 366) as usize, 733, self.tour, tick, 8) as i16 - 366;
        }
        self
    }
    pub(super) fn action(&mut self, op: WidgetOp, tick: u64) {
        *self = self.at(tick);
        self.tour = (op == WidgetOp::Tour && self.tour.is_none()).then_some(tick);
        match op {
            WidgetOp::Tab(d) => self.delta = (self.delta + i16::from(d)).clamp(-366, 366),
            WidgetOp::Zoom(d) => self.delta = (self.delta + 7 * i16::from(d)).clamp(-366, 366),
            WidgetOp::Item(d) => self.light = cycle(self.light, d, LIGHT.len()),
            WidgetOp::View => self.year = !self.year,
            WidgetOp::Verb => {
                self.delta = 0;
                self.manual = None;
            }
            _ => {}
        }
    }
    pub(super) fn set(&mut self, mut selected: Self, _: u64) {
        selected.tour = None;
        *self = selected;
    }
}

#[derive(Clone, Copy)]
struct Observer<'a> {
    name: &'a str,
    lat: f64,
    lon: f64,
    zone: Tz,
}

type Site<'a> = (&'a str, f64, f64);

impl<'a> Observer<'a> {
    fn new(index: usize, location: Site<'a>) -> Self {
        let (name, lat, lon) = location;
        let place = SITES[index];
        let (name, lat, lon, zone) = if let Some((lat, lon)) = place.coordinates {
            (place.name, lat, lon, ZONES[index])
        } else {
            // A matching city name alone is ambiguous. Never infer a time zone
            // from longitude or use the desktop clock for a different city.
            let zone = SITES
                .iter()
                .enumerate()
                .find_map(|(i, p)| {
                    (p.name.eq_ignore_ascii_case(name)
                        && p.coordinates.is_some_and(|point| {
                            crate::places::distance_km(point, (lat, lon)) < 15.
                        }))
                    .then_some(ZONES[i])
                })
                .unwrap_or("UTC");
            (name, lat, lon, zone)
        };
        Self {
            name,
            lat,
            lon,
            zone: zone.parse().unwrap_or(Tz::UTC),
        }
    }
    fn angle(self, t: i64) -> f64 {
        astro::solar_elevation_deg(t as u64, self.lat, self.lon)
    }
    fn start(self, date: NaiveDate) -> i64 {
        // Some rules advance the clock at midnight. Choose the first legal
        // minute, and the first occurrence if midnight repeats.
        let midnight = date.and_hms_opt(0, 0, 0).unwrap();
        (0..=1440)
            .find_map(|m| {
                self.zone
                    .from_local_datetime(&(midnight + Duration::minutes(m)))
                    .earliest()
            })
            .unwrap()
            .timestamp()
    }
    fn local(self, t: i64) -> DateTime<Tz> {
        DateTime::from_timestamp(t, 0)
            .expect("valid scene clock")
            .with_timezone(&self.zone)
    }
}

#[derive(Default)]
struct Passage {
    rise: Option<i64>,
    set: Option<i64>,
    above: i64,
}

struct Day<'a> {
    observer: Observer<'a>,
    state: Ctrl,
    date: NaiveDate,
    start: i64,
    span: i64,
    cursor: i64,
    samples: Vec<f64>,
    gates: [Passage; 4],
}

impl<'a> Day<'a> {
    fn new(observer: Observer<'a>, state: Ctrl, clock: i64) -> Self {
        let today = observer.local(clock).date_naive();
        let date = today + Duration::days(i64::from(state.delta));
        let start = observer.start(date);
        // An international date-line change can skip a whole civil date.
        let date = observer.local(start).date_naive();
        let span = observer.start(date.succ_opt().unwrap()) - start;
        let cursor = if let Some(step) = state.manual {
            start + (span * i64::from(step) / STEPS as i64).min(span - 1)
        } else if state.delta == 0 {
            clock
        } else {
            // Inspect the same time of day when moving through the year.
            let target = date.and_time(observer.local(clock).time());
            observer
                .zone
                .from_local_datetime(&target)
                .earliest()
                .map_or(start + span / 2, |t| t.timestamp())
        };
        let samples = (0..=STEPS)
            .map(|i| observer.angle(start + span * i as i64 / STEPS as i64))
            .collect();
        let mut day = Self {
            observer,
            state,
            date,
            start,
            span,
            cursor,
            samples,
            gates: Default::default(),
        };
        day.gates = std::array::from_fn(|j| day.passages(LIGHT[j].1));
        day
    }
    fn passages(&self, h: f64) -> Passage {
        let mut result = Passage::default();
        let mut mark = self.start;
        for (i, values) in self.samples.windows(2).enumerate() {
            let rising = values[1] >= h;
            if (values[0] >= h) == rising {
                continue;
            }
            let mut a = self.start + self.span * i as i64 / STEPS as i64;
            let mut b = self.start + self.span * (i + 1) as i64 / STEPS as i64;
            while b - a > 1 {
                let t = (a + b) / 2;
                if (self.observer.angle(t) >= h) == rising {
                    b = t;
                } else {
                    a = t;
                }
            }
            if rising {
                result.rise.get_or_insert(b);
            } else {
                result.set = Some(b);
                result.above += b - mark;
            }
            mark = b;
        }
        if self.samples[STEPS] >= h {
            result.above += self.start + self.span - mark;
        }
        result
    }
    fn time(&self, t: Option<i64>) -> String {
        t.map_or_else(
            || "--:--".into(),
            |t| self.observer.local(t + 30).format("%H:%M").to_string(),
        )
    }
    fn year_range(&self) -> (NaiveDate, usize) {
        let year = self.date.year();
        let start = NaiveDate::from_ymd_opt(year, 1, 1).unwrap();
        let next = NaiveDate::from_ymd_opt(year + 1, 1, 1).unwrap();
        (start, (next - start).num_days() as usize)
    }
    fn lines(&self, small: bool) -> [String; 3] {
        let o = self.observer;
        let mode = if self.state.year { "YEAR" } else { "DOME" };
        let gate = &self.gates[self.state.light];
        let name = LIGHT[self.state.light].0;
        let times = if gate.above == 0 {
            format!("{name} below all day")
        } else if gate.above == self.span {
            format!("{name} above all day")
        } else {
            let (open, close) = if self.state.light == 0 {
                ("Rise", "Set")
            } else {
                ("Dawn", "Dusk")
            };
            format!(
                "{open} {}  {close} {}",
                self.time(gate.rise),
                self.time(gate.set)
            )
        };
        let minutes = (self.gates[0].above + 30) / 60;
        let duration = format!("{}h {:02}m", minutes / 60, minutes % 60);
        let clock = o.local(self.cursor);
        if small {
            return [
                format!("{mode}  {}  {}", o.name, clock.format("%Z")),
                times,
                format!("{}  {duration} light", self.date),
            ];
        }
        [
            format!(
                "{}   /   {}   /   {}   /   {mode}",
                o.name,
                self.date,
                clock.format("%H:%M %Z")
            ),
            format!(
                "{times}    {name} {:+.3} deg    Daylight {duration}",
                LIGHT[self.state.light].1
            ),
            format!(
                "Altitude {:+.1} deg    {}    UTC{}    {}",
                o.angle(self.cursor),
                o.zone,
                clock.format("%:z"),
                display::mode(self.state.tour)
            ),
        ]
    }
    fn text(&self, b: &mut Buffer, r: Rect, ascii: bool) {
        let a = display::observation_rows(b, r, self.lines(r.height <= 3), ascii);
        let selected = ((self.cursor - self.start) * STEPS as i64 / self.span) as usize;
        display::plot(b, a, "Solar elevation", self.samples.len(), selected, |i| {
            Some(self.samples[i] as f32)
        });
    }
}

fn day<'a>(st: &SceneState<'a>) -> Day<'a> {
    let s = Ctrl::read(st).at(st.tick);
    let clock = (st.clock as i64 / 60 * 60).clamp(63_072_000, 4_102_444_800);
    Day::new(Observer::new(s.site, st.observer), s, clock)
}

pub(super) fn render(b: &mut Buffer, r: Rect, st: &SceneState) {
    let d = day(st);
    let Some(plot) = Ctrl::canvas(r, st) else {
        return d.text(b, r, st.ascii);
    };
    let o = d.observer;
    let key = (
        d.state,
        d.start,
        d.cursor,
        o.lat.to_bits(),
        o.lon.to_bits(),
        display::orbit_key(st.camera, d.state.year),
    );
    display::present(b, plot.area, Ctrl::TAG, key, |f| {
        d.draw(f, st.camera, plot.area)
    });
    d.labels(b, plot.area);
    if let Some(area) = plot.summary {
        return d.text(b, area, st.ascii);
    }
    let [a, c, e] = d.lines(false);
    display::header(b, r, &a, &c, &e);
    display::footer(
        b,
        r,
        "Level horizon estimate   /   W/S twilight   /   Click a time below   /   F now",
    );
}

pub(super) fn pick(hit: Hit, st: &SceneState) -> Option<Ctrl> {
    let d = day(st);
    let mut s = d.state;
    if let Some((u, _)) = TRACK.hit(hit.point) {
        s.manual = Some(chart::nearest(u, STEPS + 1) as u16);
    } else if s.year {
        let (u, v) = YEAR.hit(hit.point)?;
        let (jan, n) = d.year_range();
        let date = jan + Duration::days(chart::nearest(u, n) as i64);
        s.delta = (i64::from(s.delta) + (date - d.date).num_days()).clamp(-366, 366) as i16;
        s.manual = Some(chart::nearest(1. - v, STEPS + 1) as u16);
    } else {
        s.manual = Some(d.pick_arc(hit, st.camera)?);
    }
    Some(s)
}

#[cfg(test)]
mod tests {
    use super::*;
    fn noon(o: Observer<'static>, month: u32, day: u32) -> Day<'static> {
        let clock = o
            .zone
            .with_ymd_and_hms(2024, month, day, 12, 0, 0)
            .unwrap()
            .timestamp();
        Day::new(o, Ctrl::default(), clock)
    }

    #[test]
    fn zone_lookup_requires_a_nearby_match_and_handles_clock_changes() {
        assert_eq!(SITES.len(), ZONES.len());
        for &z in ZONES {
            assert!(z.parse::<Tz>().is_ok(), "{z}");
        }
        let sf = Observer::new(0, ("San Francisco", 37.7749, -122.4194));
        assert_eq!(sf.zone, chrono_tz::America::Los_Angeles);
        assert_eq!(noon(sf, 3, 10).span, 23 * 3600);
        assert_eq!(noon(sf, 11, 3).span, 25 * 3600);
        assert_eq!(Observer::new(0, ("San Francisco", 0., 0.)).zone, Tz::UTC);
    }

    #[test]
    fn twilight_extends_beyond_sunrise_and_handles_polar_night() {
        let o = Observer::new(0, ("Greenwich", 51.4779, 0.));
        let d = noon(o, 3, 20);
        assert_eq!(d.year_range().1, 366);
        assert!((359..=367).contains(&((d.gates[0].rise.unwrap() - d.start) / 60)));
        assert!((1090..=1099).contains(&((d.gates[0].set.unwrap() - d.start) / 60)));
        assert!(d.gates.windows(2).all(|w| w[0].above < w[1].above));
        let arctic = Observer::new(0, ("Longyearbyen", 78.22, 15.65));
        let summer = noon(arctic, 6, 21);
        let winter = noon(arctic, 12, 21);
        assert_eq!(summer.gates[0].above, summer.span);
        assert_eq!(winter.gates[0].above, 0);
        assert!(winter.gates[0].rise.is_none() && summer.gates[0].set.is_none());
        // The winter Sun at 78 N only reaches nautical twilight.
        assert_eq!(winter.gates[1].above, 0);
        assert!(winter.gates[2].above > 0);
    }

    #[test]
    fn skipped_date_is_safe_and_now_clears_manual_time() {
        let observer = Observer {
            name: "Apia",
            lat: -13.83,
            lon: -171.75,
            zone: chrono_tz::Pacific::Apia,
        };
        let clock = observer
            .zone
            .with_ymd_and_hms(2011, 12, 29, 12, 0, 0)
            .unwrap()
            .timestamp();
        let mut s = Ctrl {
            delta: 1,
            manual: Some(200),
            ..Default::default()
        };
        let skipped = Day::new(observer, s, clock);
        assert_eq!(skipped.date.day(), 31);
        assert_eq!(skipped.span, 86400);
        s.action(WidgetOp::Verb, 0);
        assert_eq!(Day::new(observer, s, clock).cursor, clock);
    }
}
