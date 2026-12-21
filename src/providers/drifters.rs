//! NOAA AOML Global Drifter Program (GDP):
//! - Live keyless hourly Iridium SBD real-time ocean drifters (`SBD_RealTime`, 1,000+ global buoys).
//! - Authentic embedded NOAA GDP v2.01 North Atlantic 2012 4-drifter eddy experiment
//!   (`36300`, `37658`, `37663`, `37702`, `expno 6129`, doi:10.25921/x46c-3620, CC BY 4.0).
use sgp4::chrono::{DateTime, NaiveDateTime};
use std::{
    collections::BTreeMap,
    sync::{Arc, OnceLock},
};

mod regions;
pub(crate) use regions::{PLACES, bind_sector, demo_at};

const LIVE_URL: &str = "https://erddap.aoml.noaa.gov/gdp/erddap/tabledap/SBD_RealTime.csv";
const LIVE_COLUMNS: &str =
    "Platform_ID,Platform_WMO,Timestamp_UTC,GPS_Latitude_deg,GPS_Longitude_deg,SST_degC,SLP_mB";
const LIMIT: usize = 4 * 1024 * 1024;
const EARTH_M_PER_DEG: f64 = 111_320.0;
const WINDOW_SECS: u64 = 18 * 3600;
const RECENT_SECS: u64 = 3 * 3600;

#[derive(Clone, Copy)]
struct UtcWindow {
    start: u64,
    end: u64,
}

impl UtcWindow {
    fn ending_at(end: u64) -> Self {
        let hour = (end / 3600) * 3600;
        Self {
            start: hour.saturating_sub(WINDOW_SECS),
            end,
        }
    }

    fn contains(self, utc: u64) -> bool {
        (self.start..=self.end).contains(&utc)
    }
}

struct SbdRow {
    id: String,
    wmo: String,
    fix: Fix,
}

#[derive(Clone, Copy, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Fix {
    pub utc: u64,
    pub lat: f64,
    pub lon: f64,
    pub ve_ms: Option<f64>,
    pub vn_ms: Option<f64>,
    pub sst_c: Option<f64>,
    pub slp_hpa: Option<f64>,
}

impl Fix {
    pub fn speed_ms(self) -> Option<f64> {
        Some(self.ve_ms?.hypot(self.vn_ms?))
    }

    pub fn heading_deg(self) -> Option<f64> {
        let (ve, vn) = (self.ve_ms?, self.vn_ms?);
        if ve.hypot(vn) < 1e-4 {
            return None;
        }
        Some((ve.atan2(vn).to_degrees() + 360.0) % 360.0)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct SwarmFix {
    pub lat: f64,
    pub lon: f64,
    pub sst_c: Option<f64>,
}

#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct DrifterTrack {
    pub id: String,
    pub label: String,
    pub wmo: Option<String>,
    pub drogue_attached: Option<bool>,
    pub fixes: Vec<Fix>,
}

impl DrifterTrack {
    pub fn max_speed_ms(&self) -> f64 {
        self.fixes
            .iter()
            .filter_map(|f| f.speed_ms())
            .fold(0.0_f64, f64::max)
    }

    pub fn fix_near(&self, utc: u64, max_gap_s: u64) -> Option<Fix> {
        if self.fixes.is_empty() {
            return None;
        }
        let pos = self.fixes.partition_point(|f| f.utc < utc);
        let closest = self
            .fixes
            .get(pos)
            .into_iter()
            .chain(pos.checked_sub(1).and_then(|i| self.fixes.get(i)))
            .min_by_key(|f| f.utc.abs_diff(utc))?;
        // An unmatched hour should stay empty, including the first and
        // last missing hours of the SPURS gap.
        (closest.utc.abs_diff(utc) <= max_gap_s.min(1800)).then_some(*closest)
    }
}

#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct DrifterArray {
    pub live: bool,
    pub title: String,
    pub tracks: Vec<DrifterTrack>,
    pub swarm: Vec<SwarmFix>,
}

impl DrifterArray {
    pub fn time_grid(&self) -> Vec<u64> {
        let mut set = std::collections::BTreeSet::new();
        for tr in &self.tracks {
            for f in &tr.fixes {
                set.insert((f.utc.saturating_add(1800) / 3600) * 3600);
            }
        }
        set.into_iter().collect()
    }

    pub fn max_speed_ms(&self) -> f64 {
        self.tracks
            .iter()
            .map(DrifterTrack::max_speed_ms)
            .fold(0.25_f64, f64::max)
    }

    pub fn bounds(&self) -> (f64, f64, f64, f64) {
        let origin = self
            .tracks
            .iter()
            .find_map(|t| t.fixes.first())
            .map_or(0., |f| f.lon);
        let (mut lat0, mut lat1) = (f64::INFINITY, f64::NEG_INFINITY);
        let (mut lon0, mut lon1) = (f64::INFINITY, f64::NEG_INFINITY);
        for tr in &self.tracks {
            for f in &tr.fixes {
                lat0 = lat0.min(f.lat);
                lat1 = lat1.max(f.lat);
                let local = relative_lon(f.lon, origin);
                lon0 = lon0.min(local);
                lon1 = lon1.max(local);
            }
        }
        if !lat0.is_finite() {
            return (22.0, 27.0, -39.0, -34.0);
        }
        let pad_lat = ((lat1 - lat0) * 0.16).max(0.45);
        let pad_lon = ((lon1 - lon0) * 0.16).max(0.55);
        (
            (lat0 - pad_lat).max(-90.0),
            (lat1 + pad_lat).min(90.0),
            lon0 - pad_lon,
            lon1 + pad_lon,
        )
    }
}

/// Longitude nearest the center of a chart, including across the date line.
pub(crate) fn relative_lon(lon: f64, center: f64) -> f64 {
    center + (lon - center + 180.).rem_euclid(360.) - 180.
}

fn bad() -> super::FeedError {
    super::FeedError::new("Invalid NOAA AOML Global Drifter Program feed")
}

fn parse_utc(raw: &str) -> Option<u64> {
    let s = raw.trim();
    if let Ok(dt) = DateTime::parse_from_rfc3339(s) {
        return u64::try_from(dt.timestamp()).ok();
    }
    let dt = NaiveDateTime::parse_from_str(s, "%Y-%m-%d %H:%M:%S").ok()?;
    u64::try_from(dt.and_utc().timestamp()).ok()
}

fn parse_opt_f64(raw: &str, min: f64, max: f64) -> Option<f64> {
    let v: f64 = raw.trim().parse().ok()?;
    (v.is_finite() && (min..=max).contains(&v)).then_some(v)
}

fn parse_gdp_row(line: &str) -> Option<(String, Fix)> {
    let cols: Vec<&str> = line.split(',').collect();
    if cols.len() < 6 {
        return None;
    }
    let id = cols[0].trim();
    if id.is_empty() {
        return None;
    }
    let utc = parse_utc(cols[1])?;
    let lat = parse_opt_f64(cols[2], -89.5, 89.5)?;
    let lon = parse_opt_f64(cols[3], -180.0, 180.0)?;
    let ve_ms = parse_opt_f64(cols[4], -5.0, 5.0);
    let vn_ms = parse_opt_f64(cols[5], -5.0, 5.0);
    Some((
        id.to_string(),
        Fix {
            utc,
            lat,
            lon,
            ve_ms,
            vn_ms,
            sst_c: None,
            slp_hpa: None,
        },
    ))
}

const ATLANTIC_2012_ZLIB: &[u8] =
    include_bytes!(concat!(env!("OUT_DIR"), "/north-atlantic-2012.csv.zlib"));

fn parse_atlantic_2012_fixture() -> Arc<DrifterArray> {
    let body = crate::asset_codec::inflate_zlib_str(ATLANTIC_2012_ZLIB);
    let mut grouped: BTreeMap<String, Vec<Fix>> = BTreeMap::new();
    for line in body.lines().skip(2) {
        if let Some((id, fix)) = parse_gdp_row(line) {
            grouped.entry(id).or_default().push(fix);
        }
    }
    let labels = [
        ("36300", "GDP-36300 N-EDDY"),
        ("37658", "GDP-37658 CORE-W"),
        ("37663", "GDP-37663 CORE-E"),
        ("37702", "GDP-37702 S-RIM"),
    ];
    let mut tracks = Vec::new();
    for (id, name) in labels {
        if let Some(mut fixes) = grouped.remove(id) {
            fixes.sort_by_key(|f| f.utc);
            tracks.push(DrifterTrack {
                id: id.into(),
                label: name.into(),
                wmo: Some(format!("EXP6129-{id}")),
                drogue_attached: Some(true),
                fixes,
            });
        }
    }
    Arc::new(DrifterArray {
        live: false,
        title: "2012 N.ATLANTIC EDDY DRIFTERS (NOAA GDP v2.01)".into(),
        tracks,
        swarm: Vec::new(),
    })
}

pub fn reference_atlantic_2012() -> Arc<DrifterArray> {
    static REF: OnceLock<Arc<DrifterArray>> = OnceLock::new();
    Arc::clone(REF.get_or_init(parse_atlantic_2012_fixture))
}

fn valid_platform_id(id: &str) -> bool {
    !id.is_empty() && id.len() <= 24 && id.bytes().all(|c| c.is_ascii_digit())
}

fn parse_wmo(raw: &str) -> String {
    let wmo = raw.trim();
    if (5..=9).contains(&wmo.len()) && wmo.bytes().all(|c| c.is_ascii_digit()) {
        wmo.to_string()
    } else {
        String::new()
    }
}

fn parse_sbd_row(line: &str) -> Option<SbdRow> {
    let cols: Vec<&str> = line.split(',').collect();
    if cols.len() < 7 {
        return None;
    }
    let id = cols[0].trim();
    if !valid_platform_id(id) {
        return None;
    }
    let utc = parse_utc(cols[2])?;
    let lat = parse_opt_f64(cols[3], -89.5, 89.5)?;
    let lon = parse_opt_f64(cols[4], -180.0, 180.0)?;
    if lat == 0.0 && lon == 0.0 {
        return None;
    }
    Some(SbdRow {
        id: id.to_string(),
        wmo: parse_wmo(cols[1]),
        fix: Fix {
            utc,
            lat,
            lon,
            ve_ms: None,
            vn_ms: None,
            sst_c: parse_opt_f64(cols[5], -3.0, 40.0),
            slp_hpa: parse_opt_f64(cols[6], 850.0, 1085.0),
        },
    })
}

fn derive_velocities(fixes: &mut [Fix]) {
    for i in 1..fixes.len() {
        let dt = fixes[i].utc.saturating_sub(fixes[i - 1].utc) as f64;
        if !(600.0..=10_800.0).contains(&dt) {
            continue;
        }
        let mid_lat = (fixes[i].lat + fixes[i - 1].lat) * 0.5;
        let mut dlon = fixes[i].lon - fixes[i - 1].lon;
        if dlon > 180.0 {
            dlon -= 360.0;
        } else if dlon < -180.0 {
            dlon += 360.0;
        }
        let dlat = fixes[i].lat - fixes[i - 1].lat;
        let ve = (dlon * EARTH_M_PER_DEG * mid_lat.to_radians().cos()) / dt;
        let vn = (dlat * EARTH_M_PER_DEG) / dt;
        if ve.hypot(vn) <= 3.5 {
            fixes[i].ve_ms = Some(ve);
            fixes[i].vn_ms = Some(vn);
        }
    }
}

fn sbd_rows(body: &str) -> Vec<SbdRow> {
    body.lines().skip(2).filter_map(parse_sbd_row).collect()
}

fn capture_end(rows: &[SbdRow]) -> Option<u64> {
    let mut times: Vec<u64> = rows.iter().map(|row| row.fix.utc).collect();
    times.sort_unstable();
    times
        .windows(2)
        .filter(|pair| pair[1] - pair[0] <= RECENT_SECS)
        .map(|pair| pair[1])
        .next_back()
        .or_else(|| times.last().copied())
}

fn group_sbd_rows(rows: impl IntoIterator<Item = SbdRow>) -> BTreeMap<String, (String, Vec<Fix>)> {
    let mut by_id = BTreeMap::new();
    for row in rows {
        let entry = by_id
            .entry(row.id)
            .or_insert_with(|| (String::new(), Vec::new()));
        if entry.0.is_empty() {
            entry.0 = row.wmo;
        }
        entry.1.push(row.fix);
    }
    by_id
}

fn prepare_fixes(mut fixes: Vec<Fix>) -> Vec<Fix> {
    fixes.sort_by_key(|f| f.utc);
    fixes.dedup_by_key(|f| f.utc);
    derive_velocities(&mut fixes);
    fixes
}

fn recent_swarm(fixes: &[Fix], end: u64) -> Option<SwarmFix> {
    let last = fixes.last()?;
    (end.saturating_sub(last.utc) <= RECENT_SECS).then_some(SwarmFix {
        lat: last.lat,
        lon: last.lon,
        sst_c: last.sst_c,
    })
}

fn drifter_label(id: &str, wmo: &str) -> String {
    let short = if wmo.len() >= 5 {
        wmo
    } else {
        &id[id.len().saturating_sub(6)..]
    };
    format!("SBD-{short}")
}

fn sbd_track(id: String, wmo: String, fixes: Vec<Fix>) -> DrifterTrack {
    let label = drifter_label(&id, &wmo);
    DrifterTrack {
        id,
        label,
        wmo: (!wmo.is_empty()).then_some(wmo),
        drogue_attached: None,
        fixes,
    }
}

fn decode_sbd_rows(rows: Vec<SbdRow>, end: u64) -> Result<Arc<DrifterArray>, super::FeedError> {
    let window = UtcWindow::ending_at(end);
    let grouped = group_sbd_rows(rows.into_iter().filter(|row| window.contains(row.fix.utc)));
    if grouped.is_empty() {
        return Err(bad());
    }
    let mut swarm = Vec::new();
    let mut candidates = Vec::new();
    for (id, (wmo, fixes)) in grouped {
        let fixes = prepare_fixes(fixes);
        if let Some(fix) = recent_swarm(&fixes, end) {
            swarm.push(fix);
        }
        if regions::usable(&fixes, end) {
            candidates.push(sbd_track(id, wmo, fixes));
        }
    }
    regions::trim_fleet(&mut candidates);
    if candidates.is_empty() {
        return Err(bad());
    }
    Ok(Arc::new(DrifterArray {
        live: true,
        title: format!("NOAA AOML LIVE IRIDIUM DRIFTERS ({} ACTIVE)", swarm.len()),
        tracks: candidates,
        swarm,
    }))
}

fn parse_sbd_csv_at(body: &str, now: u64) -> Result<Arc<DrifterArray>, super::FeedError> {
    decode_sbd_rows(sbd_rows(body), now)
}

fn parse_sbd_csv(body: &str) -> Result<Arc<DrifterArray>, super::FeedError> {
    let rows = sbd_rows(body);
    let end = capture_end(&rows).ok_or_else(bad)?;
    decode_sbd_rows(rows, end)
}

fn erddap_time(utc: u64) -> Option<String> {
    let seconds = i64::try_from(utc).ok()?;
    let dt = DateTime::from_timestamp(seconds, 0)?;
    Some(dt.format("%Y-%m-%d%%20%H:%M:%S").to_string())
}

fn live_url(window: UtcWindow) -> Result<String, super::FeedError> {
    let start = erddap_time(window.start).ok_or_else(bad)?;
    let end = erddap_time(window.end).ok_or_else(bad)?;
    Ok(format!(
        "{LIVE_URL}?{LIVE_COLUMNS}&Timestamp_UTC%3E=%22{start}%22&Timestamp_UTC%3C=%22{end}%22"
    ))
}

pub(super) fn fetch(agent: &ureq::Agent) -> Result<Arc<DrifterArray>, super::FeedError> {
    let now = super::now();
    let url = live_url(UtcWindow::ending_at(now))?;
    let (body, ..) = super::get(agent, &url, LIMIT)?;
    parse_sbd_csv_at(&body, now)
}

pub(crate) fn demo(snapshot: &mut crate::model::Snapshot) {
    let arr = reference_atlantic_2012();
    snapshot.source = "NOAA GDP v2.01 / Atlantic 2012 reference".into();
    snapshot.observed = arr
        .tracks
        .iter()
        .filter_map(|t| t.fixes.last().map(|f| f.utc))
        .max()
        .unwrap_or_default();
    snapshot.lines.push(arr.title.clone());
    snapshot.drifters = Some(arr);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn atlantic_2012_fixture_preserves_four_tracks_and_15h_gap() {
        let arr = reference_atlantic_2012();
        assert!(!arr.live);
        assert_eq!(arr.tracks.len(), 4);
        assert_eq!(arr.tracks[0].id, "36300");
        assert_eq!(arr.tracks[0].fixes.len(), 321);
        assert_eq!(arr.tracks[1].fixes.len(), 336);
        assert!(arr.max_speed_ms() > 0.55);
    }

    #[test]
    fn live_sbd_csv_parser_derives_drift_velocity_and_swarm() {
        let sample = concat!(
            "Platform_ID,Platform_WMO,Timestamp_UTC,GPS_Latitude_deg,GPS_Longitude_deg,SST_degC,SLP_mB\n",
            ",,degrees_north,degrees_east,,,\n",
            "300234010626080,1501788,2026-12-18 00:00:00,34.000,-65.000,21.5,1016.2\n",
            "300234010626080,1501788,2026-12-18 01:00:00,34.010,-64.990,21.6,1016.1\n",
            "300234010626080,1501788,2026-12-18 02:00:00,34.020,-64.980,21.5,1016.0\n",
            "300234010626080,1501788,2026-12-18 03:00:00,34.030,-64.970,21.4,1015.9\n",
            "300234010626080,1501788,2026-12-18 04:00:00,34.040,-64.960,21.3,1015.8\n",
            "300234010626080,1501788,2026-12-18 05:00:00,34.050,-64.950,21.3,1015.7\n",
        );
        let arr = parse_sbd_csv(sample).expect("valid SBD CSV");
        assert!(arr.live);
        assert_eq!(arr.tracks.len(), 1);
        assert_eq!(arr.swarm.len(), 1);
        let spd = arr.tracks[0].fixes[5].speed_ms().expect("derived velocity");
        assert!(spd > 0.30 && spd < 0.60);
    }

    #[test]
    fn live_decoder_discards_out_of_window_and_malformed_sbd() {
        let now = parse_utc("2026-12-18 05:30:00").expect("valid test time");
        let sample = concat!(
            "Platform_ID,Platform_WMO,Timestamp_UTC,GPS_Latitude_deg,GPS_Longitude_deg,SST_degC,SLP_mB\n",
            ",,degrees_north,degrees_east,,,\n",
            "300234010626080,1501788,2026-12-17 10:59:59,33.900,-65.100,21.5,1016.2\n",
            "300234010626080,1501788,2026-12-18 00:00:00,34.000,-65.000,21.5,1016.2\n",
            "300234010626080,1501788,2026-12-18 01:00:00,34.010,-64.990,21.6,1016.1\n",
            "300234010626080,1501788,2026-12-18 02:00:00,34.020,-64.980,21.5,1016.0\n",
            "300234010626080,1501788,2026-12-18 03:00:00,34.030,-64.970,21.4,1015.9\n",
            "300234010626080,1501788,2026-12-18 04:00:00,34.040,-64.960,21.3,1015.8\n",
            "300234010626080,1501788,2026-12-18 05:00:00,34.050,-64.950,21.3,1015.7\n",
            "300234010626080,1501788,2026-12-18 05:30:01,34.060,-64.940,21.3,1015.7\n",
            "invalid-id,1501788,2026-12-18 04:00:00,34.040,-64.960,21.3,1015.8\n",
            "300234010626080,1501788,not-a-time,34.040,-64.960,21.3,1015.8\n",
            "300234010626080,1501788,2026-12-18 04:30:00,,-64.960,21.3,1015.8\n",
            "300234010626080,1501788,2026-12-18 04:45:00,91.0,-64.960,21.3,1015.8\n",
        );
        let arr = parse_sbd_csv_at(sample, now).expect("valid windowed SBD CSV");
        assert_eq!(arr.tracks.len(), 1);
        assert_eq!(arr.tracks[0].fixes.len(), 6);
        assert!(arr.tracks[0].fixes.iter().all(|fix| fix.utc <= now));
    }

    #[test]
    fn recording_parser_ignores_isolated_future_timestamp() {
        let sample = concat!(
            "Platform_ID,Platform_WMO,Timestamp_UTC,GPS_Latitude_deg,GPS_Longitude_deg,SST_degC,SLP_mB\n",
            ",,degrees_north,degrees_east,,,\n",
            "300234010626080,1501788,2026-12-18 00:00:00,34.000,-65.000,21.5,1016.2\n",
            "300234010626080,1501788,2026-12-18 01:00:00,34.010,-64.990,21.6,1016.1\n",
            "300234010626080,1501788,2026-12-18 02:00:00,34.020,-64.980,21.5,1016.0\n",
            "300234010626080,1501788,2026-12-18 03:00:00,34.030,-64.970,21.4,1015.9\n",
            "300234010626080,1501788,2026-12-18 04:00:00,34.040,-64.960,21.3,1015.8\n",
            "300234010626080,1501788,2026-12-18 05:00:00,34.050,-64.950,21.3,1015.7\n",
            "300234010626080,1501788,2027-01-01 00:00:00,34.060,-64.940,21.3,1015.7\n",
        );
        let arr = parse_sbd_csv(sample).expect("valid recorded SBD CSV");
        assert_eq!(arr.tracks[0].fixes.len(), 6);
        assert_eq!(
            arr.tracks[0].fixes[5].utc,
            capture_end(&sbd_rows(sample)).unwrap()
        );
    }
}
