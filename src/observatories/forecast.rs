//! Weather's local-time forecast. All tracks share one hour cursor.
//! Keep precipitation probability separate from the amount in mm.
use super::{
    comparison as chart,
    display::{self, Pane, inks, line, tag},
    history::{Sample, Scale, Series},
};
use crate::{
    holo::{fb::PixelFb, grid},
    model::{CityWeather, ForecastHour},
    scenes::SceneState,
    theme,
    tracking::Tracking,
};
use ratatui::{buffer::Buffer, layout::Rect};
use std::{
    hash::{Hash, Hasher},
    ops::Range,
};

#[derive(Clone, Copy)]
enum Field {
    Temp,
    Rain,
    Wind,
    Uv,
    Cloud,
    Visibility,
    Humidity,
    Dew,
}
const FIELDS: [Field; 4] = [Field::Temp, Field::Rain, Field::Wind, Field::Uv];
const SKY: [Field; 4] = [Field::Cloud, Field::Visibility, Field::Humidity, Field::Dew];
fn fields(sky: bool) -> [Field; 4] {
    if sky { SKY } else { FIELDS }
}
impl Field {
    fn sample(self, h: &ForecastHour) -> Option<Sample> {
        let value = match self {
            Self::Temp => h.temperature,
            Self::Rain => h.rain_pct,
            Self::Wind => h.wind_ms,
            Self::Uv => h.uv,
            Self::Cloud => h.sky.cover,
            Self::Visibility => h.sky.visibility_km,
            Self::Humidity => h.sky.humidity,
            Self::Dew => h.sky.dew_c,
        }? as f32;
        Some(Sample::exact(value))
    }
    fn scale(self, hours: &[ForecastHour], values: &[Option<Sample>]) -> Option<Scale> {
        let range = Scale::of(values.iter().flatten().copied());
        match self {
            Self::Temp => range,
            Self::Cloud | Self::Humidity | Self::Rain => Some(Scale { min: 0., max: 100. }),
            Self::Dew => Scale::of(
                values.iter().flatten().copied().chain(
                    hours
                        .iter()
                        .filter_map(|h| Some(Sample::exact(h.temperature? as f32))),
                ),
            ),
            Self::Visibility | Self::Uv => Some(Scale {
                min: 0.,
                max: range.map_or(1., |r| r.max.max(1.)),
            }),
            Self::Wind => {
                let peak = hours.iter().filter_map(|h| h.gust_ms).fold(1., f64::max) as f32;
                Some(Scale {
                    min: 0.,
                    max: peak.max(range.map_or(0., |r| r.max)),
                })
            }
        }
    }
    fn reading(self, h: &ForecastHour) -> (&'static str, String) {
        match self {
            Self::Temp => ("TEMP", format!("{} C", num(h.temperature))),
            Self::Rain => ("PRECIP", format!("{} %", num(h.rain_pct))),
            Self::Wind => ("WIND", format!("{} m/s", num(h.wind_ms))),
            Self::Uv => ("UV INDEX", num(h.uv)),
            Self::Cloud => ("CLOUDS", format!("{} %", num(h.sky.cover))),
            Self::Visibility => ("VISIBILITY", format!("{} km", num(h.sky.visibility_km))),
            Self::Humidity => ("HUMIDITY", format!("{} %", num(h.sky.humidity))),
            Self::Dew => ("DEW POINT", format!("{} C", num(h.sky.dew_c))),
        }
    }
}
fn num(v: Option<f64>) -> String {
    v.map_or_else(|| "N/A".into(), |v| format!("{v:.1}"))
}
fn stamp(h: &ForecastHour) -> String {
    h.local_time
        .get(5..16)
        .map_or_else(|| "N/A".into(), |s| s.replace('T', " "))
}

struct Layout {
    area: Rect,
    lanes: usize,
    left: f32,
}
impl Layout {
    fn new(r: Rect, st: &SceneState) -> Option<Self> {
        if !grid::supports_plot(st) || !grid::fits(r, st) {
            return None;
        }
        let rows = if r.height >= 10 { 3 } else { 2 };
        let area = Rect::new(r.x, r.y + rows, r.width, r.height - rows);
        let lanes = match area.height {
            0..=4 => 1,
            5..=11 => 2,
            _ => 4,
        };
        let left = if area.width >= 36 && area.height >= 10 {
            (11. / area.width as f32).max(0.188)
        } else {
            0.04
        };
        Some(Self { area, lanes, left })
    }
    fn lane(&self, i: usize) -> Pane {
        let h = if self.area.height >= 9 { 0.9 } else { 1. } / self.lanes as f32;
        Pane(
            self.left,
            h * (i as f32 + 0.05),
            0.971,
            h * (i as f32 + 0.92),
        )
    }
    fn draw(&self, f: &mut PixelFb, hours: &[ForecastHour], selected: usize, sky: bool) {
        let k = inks();
        let colors = [k.warm, k.cool, k.primary, k.violet];
        for (i, &field) in fields(sky)[..self.lanes].iter().enumerate() {
            let p = self.lane(i);
            let values: Vec<_> = hours.iter().map(|h| field.sample(h)).collect();
            if matches!(field, Field::Cloud) {
                cloud_bands(f, p, hours, selected);
            } else if let Some(scale) = field.scale(hours, &values) {
                Series {
                    values: &values,
                    selected,
                    ink: colors[i],
                }
                .draw(f, p, scale, true);
                if matches!(field, Field::Wind | Field::Dew) {
                    chart::trace(f, p, hours.len(), k.warm, 0., |idx| {
                        let v = if matches!(field, Field::Wind) {
                            hours[idx].gust_ms
                        } else {
                            hours[idx].temperature
                        };
                        v.map(|v| 1. - scale.y(v as f32))
                    });
                }
            } else {
                chart::frame(f, p, 6, 4);
            }
            for (j, _) in hours
                .iter()
                .enumerate()
                .filter(|(_, h)| h.local_time.ends_with("T00:00"))
            {
                let u = chart::position(j, hours.len());
                line(f, p.pt(u, 0.), p.pt(u, 1.), k.frost, 0.48);
            }
        }
    }
    fn annotate(&self, b: &mut Buffer, hours: &[ForecastHour], selected: usize, sky: bool) {
        let p = theme::pal();
        let colors = [p.warn, p.secondary, p.primary, p.reticle];
        if self.left > 0.1 {
            for (i, &field) in fields(sky)[..self.lanes].iter().enumerate() {
                let pane = self.lane(i);
                if matches!(field, Field::Cloud) && self.area.height >= 18 {
                    cloud_labels(b, self, pane, &hours[selected]);
                    continue;
                }
                let (name, v) = field.reading(&hours[selected]);
                tag(
                    b,
                    self.area,
                    [0., pane.pt(0., 0.25).1, self.left],
                    name,
                    colors[i],
                );
                tag(
                    b,
                    self.area,
                    [0., pane.pt(0., 0.69).1, self.left],
                    &v,
                    p.text,
                );
            }
        }
        if self.area.height >= 9 {
            let p0 = self.lane(0);
            for i in 0..=4 {
                let j = (i * hours.len() / 4).min(hours.len() - 1);
                let x = p0
                    .pt(chart::position(j, hours.len()), 0.)
                    .0
                    .clamp(0.06, 0.94);
                let t = hours[j].local_time.get(11..16).unwrap_or("N/A");
                tag(b, self.area, [x - 0.059, 0.95, x + 0.059], t, p.muted);
            }
        }
    }
}

/// One checked selection shared by the plot, text table and mouse mapping.
pub(crate) struct Hours<'a> {
    hours: &'a [ForecastHour],
    selected: usize,
    sky: bool,
}

impl<'a> Hours<'a> {
    pub(crate) fn new(city: &'a CityWeather, track: &Tracking) -> Option<Self> {
        let hours = &city.hours;
        if !track.hourly || hours.len() < 2 {
            return None;
        }
        Some(Self {
            hours,
            selected: track.hour.min(hours.len() - 1),
            sky: track.sky,
        })
    }

    fn table_range(&self, r: Rect) -> Range<usize> {
        let count = usize::from(r.height.saturating_sub(4)).min(self.hours.len());
        let first = self
            .selected
            .saturating_sub(count / 2)
            .min(self.hours.len() - count);
        first..first + count
    }

    pub(crate) fn hits(&self, r: Rect, st: &SceneState) -> Vec<(Rect, u16)> {
        let Some(layout) = Layout::new(r, st) else {
            return self
                .table_range(r)
                .enumerate()
                .map(|(row, i)| (theme::row(r, 4 + row as u16), i as u16))
                .collect();
        };
        let area = layout.area;
        let p = layout.lane(0);
        // The hit map has a fixed budget shared by the entire desk. A wide
        // plot needs at most one region per hour, regardless of cell count.
        let mut hits: Vec<(Rect, u16)> = Vec::with_capacity(self.hours.len());
        for x in 0..area.width {
            let Some((u, _)) = p.hit(((x as f32 + 0.5) / area.width as f32, p.1)) else {
                continue;
            };
            let hour = chart::nearest(u, self.hours.len()) as u16;
            if let Some((rect, last)) = hits.last_mut()
                && *last == hour
            {
                rect.width += 1;
            } else {
                hits.push((Rect::new(area.x + x, area.y, 1, area.height), hour));
            }
        }
        hits
    }

    pub(crate) fn render(&self, b: &mut Buffer, r: Rect, st: &SceneState) {
        let Self {
            hours,
            selected: i,
            sky,
        } = *self;
        let h = &hours[i];
        let p = theme::pal();
        let (short, full, extra) = if sky {
            sky_lines(h, hours, r.width)
        } else {
            surface_lines(h, hours.len())
        };
        theme::ellipsize(
            b,
            theme::row(r, 1),
            if r.width >= full.len() as u16 {
                &full
            } else {
                &short
            },
            theme::bold(p.text),
        );
        if r.height >= 10 {
            theme::ellipsize(b, theme::row(r, 2), &extra, theme::fg(p.warn));
        }
        if let Some(layout) = Layout::new(r, st) {
            display::present(b, layout.area, 1600, (self, layout.lanes), |f| {
                layout.draw(f, hours, i, sky)
            });
            layout.annotate(b, hours, i, sky);
        } else {
            self.table(b, r);
        }
    }

    fn table(&self, b: &mut Buffer, r: Rect) {
        let Self {
            hours,
            selected,
            sky,
        } = *self;
        let p = theme::pal();
        theme::ellipsize(
            b,
            theme::row(r, 3),
            if sky {
                " Local time   Low%   Mid%  High%  Vis km   RH%   Dew C     hPa"
            } else {
                " Local time    Temp C   Wet %     mm    Wind    Gust m/s   UV"
            },
            theme::fg(p.secondary),
        );

        for (j, i) in self.table_range(r).enumerate() {
            let h = &hours[i];
            let text = if sky {
                sky_row(h)
            } else {
                format!(
                    " {}  {:>7} {:>7} {:>6} {:>7} {:>7} {:>8}",
                    stamp(h),
                    num(h.temperature),
                    num(h.rain_pct),
                    num(h.precipitation_mm),
                    num(h.wind_ms),
                    num(h.gust_ms),
                    num(h.uv)
                )
            };
            let ink = if i == selected { p.primary } else { p.text };
            theme::ellipsize(b, theme::row(r, 4 + j as u16), &text, theme::fg(ink));
        }
    }
}

// Hash only the pixels' inputs. Pressure and the other header values are
// drawn as text each frame. A midnight marker can occur at any sample.
impl Hash for Hours<'_> {
    fn hash<H: Hasher>(&self, state: &mut H) {
        (self.selected, self.sky, self.hours.len()).hash(state);
        for h in self.hours {
            h.local_time.ends_with("T00:00").hash(state);
            h.temperature.map(f64::to_bits).hash(state);
            let values = if self.sky {
                let q = &h.sky;
                q.clouds.map(|v| v.map(f64::to_bits)).hash(state);
                [q.visibility_km, q.humidity, q.dew_c, q.cover]
            } else {
                [h.rain_pct, h.wind_ms, h.gust_ms, h.uv]
            };
            values.map(|v| v.map(f64::to_bits)).hash(state);
        }
    }
}

fn surface_lines(h: &ForecastHour, count: usize) -> (String, String, String) {
    let short = format!(
        "{}  {} C  {}% wet",
        stamp(h),
        num(h.temperature),
        num(h.rain_pct)
    );
    let full = format!(
        "{} LOCAL   /   {} h forecast   /   Temp {} C   Precip {}%",
        stamp(h),
        count,
        num(h.temperature),
        num(h.rain_pct)
    );
    let extra = format!(
        "{} mm   Wind {}   Gust {} m/s   UV {}",
        num(h.precipitation_mm),
        num(h.wind_ms),
        num(h.gust_ms),
        num(h.uv)
    );

    (short, full, extra)
}

// These percentages have independent denominators. Never stack the heights
// into a total. The published total appears separately in the header.
fn cloud_bands(f: &mut PixelFb, p: Pane, hours: &[ForecastHour], selected: usize) {
    let k = inks();
    chart::frame(f, p, 8, 3);
    let dx = 0.48 / (hours.len() - 1) as f32;
    for (i, h) in hours.iter().enumerate() {
        let u = chart::position(i, hours.len());
        for (j, ink) in [k.primary, k.cool, k.violet].into_iter().enumerate() {
            let Some(value) = h.sky.clouds[j] else {
                continue;
            };
            let q = value as f32 / 100.;
            let y = (2 - j) as f32 / 3.;
            let a = p.pt((u - dx).max(0.), y + 0.012);
            let b = p.pt((u + dx).min(1.), y + 1. / 3. - 0.012);
            let t = b.1 - (b.1 - a.1) * q;
            Pane(a.0, a.1, b.0, b.1).fill(f, ink, 0.075 + 0.13 * q);
            Pane(a.0, t, b.0, b.1).fill(f, ink, 0.37 + 0.40 * q);
            line(f, (a.0, t), (b.0, t), ink, 0.58 + 0.4 * q);
        }
    }
    chart::cursor(f, p, chart::position(selected, hours.len()));
}
fn cloud_labels(b: &mut Buffer, l: &Layout, pane: Pane, h: &ForecastHour) {
    let p = theme::pal();
    for (j, (name, ink)) in [
        ("LOW", p.primary),
        ("MID", p.secondary),
        ("HIGH", p.reticle),
    ]
    .iter()
    .enumerate()
    {
        let v = h.sky.clouds[j].map_or_else(|| "-".into(), |v| format!("{v:.0}%"));
        let y = pane.pt(0., (2.5 - j as f32) / 3.).1;
        tag(b, l.area, [0., y, l.left], &format!("{name} {v}"), *ink);
    }
}
fn sky_lines(h: &ForecastHour, hours: &[ForecastHour], width: u16) -> (String, String, String) {
    let q = &h.sky;
    let [l, m, high] = q.clouds.map(num);
    let short = format!(
        "{} SKY {}%  {} km",
        stamp(h),
        num(q.cover),
        num(q.visibility_km)
    );
    let with_pressure = format!("{short}   {} hPa", num(q.pressure));
    let short = if with_pressure.len() <= width as usize {
        with_pressure
    } else {
        short
    };
    let full = format!(
        "{} LOCAL   /   SKY   Cloud {}%   Visibility {} km   {} hPa",
        stamp(h),
        num(q.cover),
        num(q.visibility_km),
        num(q.pressure)
    );
    let mut note = format!(
        "Low {l}%  Mid {m}%  High {high}%   RH {}%   Dew {} C   Air {} C (gold)",
        num(q.humidity),
        num(q.dew_c),
        num(h.temperature)
    );
    if note.len() > width as usize {
        let [l, m, high] = q
            .clouds
            .map(|v| v.map_or_else(|| "-".into(), |n| format!("{n:.0}")));
        let layers = format!("Low {l}%  Mid {m}%  High {high}%");
        let humidity = format!("{layers}   RH {}%", num(q.humidity));
        note = if humidity.len() <= width as usize {
            humidity
        } else {
            layers
        };
    }
    if !hours
        .iter()
        .any(|h| h.sky.clouds.iter().any(Option::is_some))
    {
        note = "Cloud layers unavailable   /   +/- Surface".to_string();
    }
    (short, full, note)
}
fn sky_row(h: &ForecastHour) -> String {
    let q = &h.sky;
    let [l, m, high] = q.clouds.map(num);
    format!(
        " {} {l:>6} {m:>6} {high:>6} {:>7} {:>5} {:>7} {:>7}",
        stamp(h),
        num(q.visibility_km),
        num(q.humidity),
        num(q.dew_c),
        num(q.pressure)
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wide_chart_and_scrolled_table_hit_the_hours_they_display() {
        let city = CityWeather {
            hours: vec![ForecastHour::default(); 48],
            ..Default::default()
        };
        let mut track = Tracking::default();
        assert!(Hours::new(&city, &track).is_none());
        track.hourly = true;
        track.hour = 60;
        assert!(Hours::new(&CityWeather::default(), &track).is_none());
        let forecast = Hours::new(&city, &track).unwrap();
        assert_eq!(forecast.selected, 47);
        let snapshots = std::collections::BTreeMap::new();
        let mut st = SceneState::demo_for_test(&snapshots, &track);
        let r = Rect::new(3, 7, 512, 12);
        let hits = forecast.hits(r, &st);
        assert_eq!(hits.len(), 48);
        for (i, (rect, hour)) in hits.iter().enumerate() {
            assert_eq!(usize::from(*hour), i);
            assert!(rect.width > 1);
        }
        assert!(hits.windows(2).all(|pair| pair[0].0.right() == pair[1].0.x));
        st.ascii = true;
        let hits = forecast.hits(r, &st);
        assert_eq!(hits.len(), 8);
        assert_eq!(hits[0], (theme::row(r, 4), 40));
        assert_eq!(hits[7], (theme::row(r, 11), 47));
    }

    #[test]
    fn chart_key_tracks_midnights_and_secondary_curves() {
        let mut city = CityWeather {
            hours: vec![ForecastHour::default(); 3],
            ..Default::default()
        };
        let mut track = Tracking::default();
        track.hourly = true;
        let key = |c: &CityWeather| {
            let mut h = std::hash::DefaultHasher::new();
            Hours::new(c, &track).unwrap().hash(&mut h);
            h.finish()
        };
        let first = key(&city);
        city.hours[2].local_time = "2026-12-22T00:00".into();
        let midnight = key(&city);
        assert_ne!(first, midnight);
        city.hours[2].gust_ms = Some(12.);
        assert_ne!(midnight, key(&city));
    }

    #[test]
    fn sky_summary_keeps_cloud_layers_and_whole_units_in_a_grid_tile() {
        let h = ForecastHour {
            local_time: "2026-12-22T17:00".into(),
            sky: crate::model::SkyHour {
                clouds: [Some(100.), Some(14.5), Some(31.)],
                cover: Some(100.),
                visibility_km: Some(100.),
                pressure: Some(1013.25),
                humidity: Some(100.),
                ..Default::default()
            },
            ..Default::default()
        };
        for width in [36, 42, 50, 64, 80, 120] {
            let (short, _, note) = sky_lines(&h, std::slice::from_ref(&h), width);
            assert!(
                note.contains("High ") && note.len() <= width as usize,
                "{note}"
            );
            assert!(short.len() <= width as usize, "{short}");
            if width >= 50 {
                assert!(short.ends_with("hPa"));
            }
        }
    }
}
