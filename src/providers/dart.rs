//! NOAA NDBC bottom-pressure buoys. The regional live and demo paths share
//! one parser. The 2011 Tohoku reference uses NCEI's published tide and residual.
use serde::{Deserialize, Serialize};
use sgp4::chrono::{NaiveDate, NaiveTime};
use std::sync::{Arc, OnceLock};

const LIVE_URL: &str = "https://www.ndbc.noaa.gov/data/realtime2/";
const LIMIT: usize = 512 * 1024;
const TOHOKU_START_UTC: u64 = 1_299_819_600; // 2011-03-11 05:00:00 UTC

type Bounds = (f64, f64, f64, f64);
struct Group {
    ids: [&'static str; 3],
    bounds: Bounds,
}

// A station shared by two arrays occupies different slots. This keeps even
// a partial snapshot unambiguous without persisting a picker index in it.
macro_rules! groups {
    ($(($id:literal, $name:literal, $region:literal, $aliases:literal,
        [$a:literal, $b:literal, $c:literal], $bounds:expr, ($lat:literal, $lon:literal)),)+) => {
        pub(crate) const PLACES: &[crate::places::Place] = &[
            $(crate::places::Place::new($id, $name, $region,
                concat!("DART ", $a, " / ", $b, " / ", $c, " / 24h live or 9 Dec 2026"),
                concat!("https://www.ndbc.noaa.gov/station_page.php?station=", $a))
                .coords($lat, $lon)
                .aliases(concat!($aliases, " ", $a, " ", $b, " ", $c)),)+
        ];
        const GROUPS: &[Group] = &[
            $(Group {ids: [$a, $b, $c], bounds: $bounds},)+
        ];
    };
}
groups! {
    ("cascadia", "Cascadia", "NE Pacific", "Astoria Newport Oregon Mendocino California",
        ["46404", "46407", "46411"], (33., 52., -138., -118.), (45.852, -128.745)),
    ("vancouver", "Vancouver Island", "NE Pacific", "Juneau Vancouver Canada Alaska Seattle Washington",
        ["46415", "46416", "46419"], (45., 58., -148., -121.), (53.029, -139.889)),
    ("alaska", "Gulf of Alaska", "North Pacific", "Cordova Kodiak Chirikof",
        ["46410", "46409", "46414"], (49., 63., -161., -136.), (57.641, -143.771)),
    ("alaska-peninsula", "Alaska Peninsula", "North Pacific", "Shumagin Dutch Harbor Nikolski Umnak",
        ["46403", "46402", "46408"], (45., 60., -177., -150.), (52.7, -156.983)),
    ("aleutians", "Aleutian Islands", "North Pacific", "Nikolski Umnak Adak Attu Alaska",
        ["46408", "46413", "21415"], (43., 57., 164., 198.), (49.677, -169.825)),
    ("philippine-sea", "Philippine Sea", "NW Pacific", "Japan Miyazaki Manila Guam",
        ["21420", "52404", "52405"], (7., 35., 117., 149.), (28.98, 134.973)),
    ("marianas", "Marianas to Solomons", "West Pacific", "Saipan Solomon Islands Guam",
        ["52401", "52402", "52406"], (-13., 27., 138., 177.), (19.282, 155.759)),
    ("samoa", "Solomons to Hawaii", "Central Pacific", "Samoa Apia Solomon Islands Kona",
        ["52406", "51425", "51407"], (-19., 29., 153., 216.), (-5.374, 164.99)),
    ("east-pacific", "Hawaii to Peru", "East Pacific", "Kona Mendocino California Lima",
        ["51407", "46411", "32413"], (-19., 52., -174., -72.), (19.53, -156.601)),
    ("atlantic", "Western Atlantic", "North Atlantic", "Sable Island Canada Bermuda St Thomas Virgin Islands",
        ["44403", "41425", "41421"], (17., 49., -82., -50.), (41.928, -61.664)),
    ("caribbean", "Caribbean and Gulf", "Atlantic", "St Thomas Puerto Rico Virgin Islands New Orleans Louisiana",
        ["41421", "42407", "42409"], (8., 33., -98., -54.), (23.44, -63.834)),
}

struct Site {
    id: &'static str,
    name: &'static str,
    lat: f64,
    lon: f64,
    depth_m: u32,
}

fn site(id: &str) -> Site {
    let mut cols = include_str!("fixtures/dart/ndbc-stations.csv")
        .lines()
        .find(|row| row.starts_with(id))
        .expect("known NDBC DART station")
        .split(',');
    Site {
        id: cols.next().unwrap(),
        name: cols.next().unwrap(),
        lat: cols.next().unwrap().parse().unwrap(),
        lon: cols.next().unwrap().parse().unwrap(),
        depth_m: cols.next().unwrap().parse().unwrap(),
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Sample {
    pub utc: u64,
    pub observed_m: Option<f64>,
    pub fitted_m: f64,
    pub residual_m: Option<f64>,
    pub event_mode: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Buoy {
    pub id: String,
    pub name: String,
    pub lat: f64,
    pub lon: f64,
    pub depth_m: u32,
    pub samples: Vec<Sample>,
}

impl Buoy {
    pub(crate) fn has_residuals(&self) -> bool {
        self.samples.iter().any(|s| s.residual_m.is_some())
    }

    pub fn max_abs_residual(&self) -> f64 {
        self.samples
            .iter()
            .filter_map(|s| s.residual_m.map(f64::abs))
            .fold(0.0_f64, f64::max)
    }

    pub fn peak_crest_m(&self) -> Option<(u64, f64)> {
        self.samples
            .iter()
            .filter_map(|s| s.residual_m.map(|r| (s.utc, r)))
            .max_by(|a, b| a.1.total_cmp(&b.1))
    }

    pub fn any_event_mode(&self) -> bool {
        self.samples.iter().any(|s| s.event_mode)
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Array {
    pub live: bool,
    pub title: String,
    pub epicenter: Option<(f64, f64)>,
    pub buoys: [Option<Buoy>; 3],
}

impl Array {
    pub(crate) fn region(&self) -> Option<usize> {
        self.buoys.iter().flatten().next()?;
        GROUPS.iter().position(|group| {
            group
                .ids
                .iter()
                .zip(&self.buoys)
                .all(|(id, slot)| slot.as_ref().is_none_or(|buoy| buoy.id == *id))
        })
    }

    pub(crate) fn bounds(&self) -> Bounds {
        if self.epicenter.is_some() {
            (25., 50., 128., 162.)
        } else {
            GROUPS[self.region().unwrap_or_default()].bounds
        }
    }

    pub(crate) fn basin(&self) -> &'static str {
        if self.epicenter.is_some() {
            "Tohoku 2011"
        } else {
            PLACES[self.region().unwrap_or_default()].name
        }
    }

    pub fn common_times(&self) -> Vec<u64> {
        let mut ts = Vec::new();
        for b in self.buoys.iter().flatten() {
            for s in &b.samples {
                ts.push(s.utc);
            }
        }
        ts.sort_unstable();
        ts.dedup();
        ts
    }

    pub fn max_abs_residual(&self) -> f64 {
        self.buoys
            .iter()
            .flatten()
            .map(Buoy::max_abs_residual)
            .fold(0.0_f64, f64::max)
    }
}

fn bad() -> super::FeedError {
    super::FeedError::new("Invalid NOAA NDBC DART water-column feed")
}

fn parse_ndbc_utc(cols: &[&str]) -> Option<u64> {
    let yr: i32 = cols[0].parse().ok()?;
    let mo: u32 = cols[1].parse().ok()?;
    let dy: u32 = cols[2].parse().ok()?;
    let hr: u32 = cols[3].parse().ok()?;
    let mn: u32 = cols[4].parse().ok()?;
    let sc: u32 = cols[5].parse().ok()?;
    let dt = NaiveDate::from_ymd_opt(yr, mo, dy)?.and_time(NaiveTime::from_hms_opt(hr, mn, sc)?);
    u64::try_from(dt.and_utc().timestamp()).ok()
}

fn parse_ndbc_row(line: &str) -> Option<(u64, f64, bool)> {
    if line.starts_with('#') || line.trim().is_empty() {
        return None;
    }
    let cols: Vec<&str> = line.split_whitespace().take(8).collect();
    if cols.len() < 8 {
        return None;
    }
    let mode: u8 = cols[6].parse().ok()?;
    let h: f64 = cols[7].parse().ok()?;
    if !(1..=3).contains(&mode) || !h.is_finite() || !(100.0..=9000.0).contains(&h) {
        return None;
    }
    Some((parse_ndbc_utc(&cols)?, h, mode >= 2))
}

fn basis(t_hr: f64) -> [f64; 6] {
    let w_m2 = std::f64::consts::TAU * t_hr / 12.420_601_2;
    let w_k1 = std::f64::consts::TAU * t_hr / 23.934_469_6;
    [
        1.0,
        t_hr / 24.0,
        w_m2.cos(),
        w_m2.sin(),
        w_k1.cos(),
        w_k1.sin(),
    ]
}

fn solve_6x6(mut a: [[f64; 7]; 6]) -> Option<[f64; 6]> {
    for col in 0..6 {
        let mut pivot = col;
        for row in (col + 1)..6 {
            if a[row][col].abs() > a[pivot][col].abs() {
                pivot = row;
            }
        }
        if a[pivot][col].abs() < 1e-12 {
            return None;
        }
        a.swap(col, pivot);
        let div = a[col][col];
        for entry in a[col].iter_mut().skip(col) {
            *entry /= div;
        }
        let pivot_row = a[col];
        for (row, target) in a.iter_mut().enumerate() {
            if row == col {
                continue;
            }
            let factor = target[col];
            for (dst, &src) in target[col..].iter_mut().zip(&pivot_row[col..]) {
                *dst -= factor * src;
            }
        }
    }
    Some([a[0][6], a[1][6], a[2][6], a[3][6], a[4][6], a[5][6]])
}

fn fit_harmonic_tide(raw: &[Observation]) -> Option<[f64; 6]> {
    if raw.len() < 12 {
        return None;
    }
    let mean = raw.iter().map(|r| r.1).sum::<f64>() / raw.len() as f64;
    let t0 = raw[0].0;
    let mut mat = [[0.0_f64; 7]; 6];
    for &(utc, h, _) in raw {
        let b = basis(utc.saturating_sub(t0) as f64 / 3600.0);
        for r in 0..6 {
            for c in 0..6 {
                mat[r][c] += b[r] * b[c];
            }
            mat[r][6] += b[r] * (h - mean);
        }
    }
    for (i, row) in mat.iter_mut().enumerate() {
        row[i] += 1e-6;
    }
    let mut coeff = solve_6x6(mat)?;
    coeff[0] += mean;
    Some(coeff)
}

type Observation = (u64, f64, bool);

fn parse_ndbc(body: &str) -> Vec<Observation> {
    let mut rows: Vec<_> = body.lines().filter_map(parse_ndbc_row).collect();
    rows.sort_by_key(|r| r.0);
    rows.dedup_by_key(|r| r.0);
    rows
}

fn station_window(meta: Site, mut rows: Vec<Observation>, cutoff: u64) -> Option<Buoy> {
    rows.retain(|r| r.0 >= cutoff);
    if rows.len() > 600 {
        let step = rows.len().div_ceil(600);
        // Keep the newest report at the end of a dense transmission.
        rows = rows.into_iter().rev().step_by(step).rev().collect();
    }
    let &(t0, base, _) = rows.first()?;
    let coeff = fit_harmonic_tide(&rows);
    let samples = rows
        .into_iter()
        .map(|(utc, obs, event_mode)| {
            let fitted = coeff.map(|c| {
                let b = basis(utc.saturating_sub(t0) as f64 / 3600.0);
                (0..6).map(|k| c[k] * b[k]).sum::<f64>()
            });
            Sample {
                utc,
                observed_m: Some(obs),
                // Keep raw columns centered even when a sparse feed cannot
                // support a fit. No tide or residual is displayed then.
                fitted_m: fitted.unwrap_or(base),
                residual_m: fitted.map(|tide| obs - tide),
                event_mode,
            }
        })
        .collect();
    Some(Buoy {
        id: meta.id.into(),
        name: meta.name.into(),
        lat: meta.lat,
        lon: meta.lon,
        depth_m: meta.depth_m,
        samples,
    })
}

fn assemble(
    index: usize,
    live: bool,
    mut read: impl FnMut(&str) -> Result<String, super::FeedError>,
) -> Result<Arc<Array>, super::FeedError> {
    let group = GROUPS.get(index).ok_or_else(bad)?;
    let mut last_err = None;
    let mut raw = group.ids.map(|id| match read(id) {
        Ok(body) => parse_ndbc(&body),
        Err(e) => {
            last_err = Some(e);
            Vec::new()
        }
    });
    // Anchor all stations to the same 24 hours. An old file cannot stretch
    // the plot or silently replace a missing buoy with another station.
    let newest = raw
        .iter()
        .filter_map(|v| v.last().map(|r| r.0))
        .max()
        .ok_or_else(|| last_err.unwrap_or_else(bad))?;
    let cutoff = newest.saturating_sub(24 * 3600);
    let buoys = std::array::from_fn(|i| {
        station_window(site(group.ids[i]), std::mem::take(&mut raw[i]), cutoff)
    });
    Ok(Arc::new(Array {
        live,
        title: PLACES[index].name.to_ascii_uppercase(),
        epicenter: None,
        buoys,
    }))
}

pub(super) fn fetch_at(agent: &ureq::Agent, index: usize) -> Result<Arc<Array>, super::FeedError> {
    assemble(index, true, |id| {
        super::get(agent, &format!("{LIVE_URL}{id}.dart"), LIMIT).map(|(body, ..)| body)
    })
}

fn day_file(id: &str) -> Result<String, super::FeedError> {
    static DATA: OnceLock<String> = OnceLock::new();
    let day = DATA.get_or_init(|| {
        crate::asset_codec::inflate_zlib_str(include_bytes!("fixtures/dart/ndbc-2026-12-09.z"))
    });
    day.split("\n\n")
        .filter_map(|part| part.split_once('\n'))
        .find(|(station, _)| *station == id)
        .map(|(_, body)| body.to_owned())
        .ok_or_else(bad)
}

pub(crate) fn demo_at(snapshot: &mut crate::model::Snapshot, index: usize) {
    static ARRAYS: [OnceLock<Arc<Array>>; GROUPS.len()] = [const { OnceLock::new() }; GROUPS.len()];
    let Some(cell) = ARRAYS.get(index) else {
        snapshot.dart = None;
        return;
    };
    let data = cell.get_or_init(|| assemble(index, false, day_file).expect("DART sample day"));
    snapshot.source = format!("NOAA NDBC DART / {} / 2026-12-09 UTC", data.title);
    snapshot.dart = Some(Arc::clone(data));
}

#[derive(Deserialize)]
struct FixtureDoc {
    stations: [FixtureStation; 3],
}

#[derive(Deserialize)]
struct FixtureStation {
    id: u32,
    lat: f64,
    lon: f64,
    station_depth_m: u32,
    samples: Vec<(u64, Option<i64>, i64, Option<i64>)>,
}

fn fixture_station_name(id: &str) -> String {
    match id {
        "21418" => "NE JAPAN (TOHOKU)".into(),
        "21401" => "KURIL TRENCH".into(),
        "21413" => "SE TOKYO (BONIN)".into(),
        _ => format!("DART {id}"),
    }
}

const TOHOKU_WINDOW_ZLIB: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/window.json.zlib"));

fn parse_tohoku_fixture() -> Arc<Array> {
    let raw = crate::asset_codec::inflate_zlib_str(TOHOKU_WINDOW_ZLIB);
    let doc: FixtureDoc = serde_json::from_str(&raw).expect("valid DART JSON");
    let mut buoys: [Option<Buoy>; 3] = [None, None, None];
    for (i, st) in doc.stations.into_iter().enumerate() {
        let samples = st
            .samples
            .into_iter()
            .map(|(sec, obs, fit, res)| Sample {
                utc: TOHOKU_START_UTC + sec,
                observed_m: obs.map(|v| v as f64 * 1e-5),
                fitted_m: fit as f64 * 1e-5,
                residual_m: res.map(|v| v as f64 * 1e-5),
                // NCEI does not provide a reporting-mode flag in this extract.
                event_mode: false,
            })
            .collect();
        let id_str = st.id.to_string();
        buoys[i] = Some(Buoy {
            name: fixture_station_name(&id_str),
            id: id_str,
            lat: st.lat,
            lon: st.lon,
            depth_m: st.station_depth_m,
            samples,
        });
    }
    Arc::new(Array {
        live: false,
        title: "2011-03-11 TOHOKU M9.1 TSUNAMI (NOAA NCEI)".into(),
        epicenter: Some((38.297, 142.373)),
        buoys,
    })
}

pub fn reference_tohoku() -> Arc<Array> {
    static REF: OnceLock<Arc<Array>> = OnceLock::new();
    Arc::clone(REF.get_or_init(parse_tohoku_fixture))
}

pub(crate) fn demo(snapshot: &mut crate::model::Snapshot) {
    snapshot.source = "NOAA NDBC / NCEI DART (demo: 2011 Tohoku M9.1)".into();
    snapshot.dart = Some(reference_tohoku());
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn all_ndbc_regions_use_exactly_their_own_three_stations() {
        let mut stations = std::collections::BTreeMap::new();
        assert_eq!(PLACES.len(), 11);
        for (i, group) in GROUPS.iter().enumerate() {
            let mut requested = vec![];
            let array = assemble(i, true, |id| {
                requested.push(id.to_owned());
                day_file(id)
            })
            .unwrap();
            assert_eq!(requested, group.ids);
            assert!(array.live);
            assert_eq!(array.region(), Some(i));
            assert_eq!(array.basin(), PLACES[i].name);
            let anchor = array.buoys[0].as_ref().unwrap();
            assert_eq!(PLACES[i].coordinates, Some((anchor.lat, anchor.lon)));
            for (slot, id) in group.ids.iter().enumerate() {
                let b = array.buoys[slot].as_ref().unwrap();
                assert_eq!(b.id, *id);
                assert!(!b.any_event_mode());
                assert!(b.samples.windows(2).all(|pair| pair[0].utc < pair[1].utc));
                stations.insert(*id, b.samples.len());
            }
        }
        assert_eq!(stations.len(), 28);
        assert_eq!(stations.values().sum::<usize>(), 2443);
        assert!(assemble(PLACES.len(), true, |_| panic!("invalid group fetched")).is_err());
    }

    #[test]
    fn partial_arrays_keep_each_station_in_its_own_slot() {
        for (i, group) in GROUPS.iter().enumerate() {
            for (slot, id) in group.ids.iter().enumerate() {
                let arr = assemble(i, true, |key| {
                    if key == *id {
                        day_file(key)
                    } else {
                        Err(bad())
                    }
                })
                .unwrap();
                assert_eq!(arr.buoys.iter().flatten().count(), 1);
                assert_eq!(arr.buoys[slot].as_ref().unwrap().id, *id);
                assert_eq!(arr.region(), Some(i));
            }
        }
        assert!(assemble(0, true, |_| Err(bad())).is_err());
    }

    #[test]
    fn regional_samples_and_station_depth_are_distinct() {
        let mut snap = crate::model::Snapshot::default();
        demo_at(&mut snap, 0);
        let arr = snap.dart.as_ref().unwrap();
        assert!(!arr.live);
        let astoria = arr.buoys[0].as_ref().unwrap();
        assert_eq!((astoria.lat, astoria.lon), (45.852, -128.745));
        assert_eq!(astoria.depth_m, 2780);
        let end = astoria.samples.last().unwrap();
        assert_eq!(end.utc, 1_796_859_900);
        assert_eq!(end.observed_m, Some(2737.132));
        assert_eq!(arr.buoys[2].as_ref().unwrap().samples.len(), 51);
        demo_at(&mut snap, usize::MAX);
        assert!(snap.dart.is_none());
        demo(&mut snap);
        assert!(snap.dart.unwrap().epicenter.is_some());
    }

    #[test]
    fn stale_and_missing_reports_do_not_become_observations() {
        let arr = assemble(0, true, |key| match key {
            "46404" => day_file(key),
            "46407" => Ok("2026 12 06 00 00 00 1 3267.123".into()),
            _ => Ok("2026 12 09 23 45 00 1 9999.000\n2026 12 09 23 30 00 1 MM".into()),
        })
        .unwrap();
        assert!(arr.buoys[1].is_none());
        assert!(arr.buoys[2].is_none());
        assert_eq!(arr.common_times().len(), 96);
    }

    #[test]
    fn sparse_series_keep_their_raw_measurements_without_a_spurious_residual() {
        let mut rows = parse_ndbc(&day_file("46404").unwrap());
        rows.truncate(1);
        let buoy = station_window(site("46404"), rows, 0).unwrap();
        assert!(!buoy.has_residuals());
        assert_eq!(buoy.samples[0].observed_m, Some(2736.659));
    }

    #[test]
    fn tohoku_fixture_loads_all_three_tsunami_buoys_with_expected_peaks() {
        let arr = reference_tohoku();
        assert!(!arr.live);
        assert_eq!(arr.buoys.iter().flatten().count(), 3);
        let b0 = arr.buoys[0].as_ref().unwrap();
        assert_eq!(b0.id, "21418");
        assert_eq!(b0.samples.len(), 433);
        assert!(b0.max_abs_residual() > 1.80 && b0.max_abs_residual() < 1.90);
    }

    #[test]
    fn ndbc_parser_detrends_tidal_wave_and_detects_tsunami_pulse() {
        let mut text = String::from("#YY MM DD hh mm ss T HEIGHT\n#yr mo dy hr mn s - m\n");
        for m in 0..96 {
            let hr = m / 4;
            let mn = (m % 4) * 15;
            let t_hr = m as f64 * 0.25;
            let tide = 2738.0 + 0.65 * (std::f64::consts::TAU * t_hr / 12.4206).sin();
            let pulse = if m == 60 { 0.42 } else { 0.0 };
            let mode = if m == 60 { 3 } else { 1 };
            text.push_str(&format!(
                "2026 12 18 {hr:02} {mn:02} 00 {mode} {:.3}\n",
                tide + pulse
            ));
        }
        let buoy = station_window(site("46404"), parse_ndbc(&text), 0).unwrap();
        assert_eq!(buoy.samples.len(), 96);
        assert!(buoy.any_event_mode());
        let (_, peak) = buoy.peak_crest_m().unwrap();
        assert!(
            peak > 0.35 && peak < 0.48,
            "expected ~0.42m pulse, got {peak}"
        );
    }
}
