//! USGS one-minute ground observatory arrays (X north, Y east, Z down).
use serde::Deserialize;
use sgp4::chrono::DateTime;
use std::sync::{Arc, OnceLock};

const ENDPOINT: &str = "https://geomag.usgs.gov/ws/data/";
const LIMIT: usize = 512 * 1024;
pub(crate) const GROUPS: [[&str; 3]; 5] = [
    ["CMO", "BOU", "TUC"],
    ["BRW", "DED", "SHU"],
    ["SIT", "NEW", "FRN"],
    ["FRD", "BSL", "SJG"],
    ["SHU", "HON", "GUA"],
];

fn supported(code: &str) -> bool {
    GROUPS.iter().any(|group| group.contains(&code))
}

// A single available station in its original slot identifies a group. SHU
// belongs to two arrays but occupies a different slot in each.
pub(crate) fn group_index(arr: &Array) -> Option<usize> {
    arr.iter().flatten().next()?;
    GROUPS.iter().position(|codes| {
        arr.iter().zip(codes).all(|(station, code)| {
            station
                .as_ref()
                .is_none_or(|s| s.code == *code && s.quality == "adjusted")
        })
    })
}

#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Sample {
    pub utc: u64,
    pub nt: [Option<f64>; 3],
}

#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Station {
    pub code: String,
    pub name: String,
    pub lat: f64,
    pub lon: f64,
    pub quality: String,
    pub samples: Vec<Sample>,
}

impl Station {
    /// First valid baseline reading for `axis` (`0=X, 1=Y, 2=Z`).
    pub fn baseline(&self, axis: usize) -> Option<f64> {
        self.samples
            .iter()
            .find_map(|s| s.nt.get(axis).copied().flatten())
    }

    /// Deviation from station baseline at index `i` (nT).
    pub fn delta(&self, i: usize, axis: usize) -> Option<f64> {
        let base = self.baseline(axis)?;
        let val = self.samples.get(i)?.nt.get(axis).copied().flatten()?;
        Some(val - base)
    }

    /// Total 3D vector perturbation magnitude `|ΔB|` (nT) at index `i`.
    pub fn delta_mag(&self, i: usize) -> Option<f64> {
        let dx = self.delta(i, 0)?;
        let dy = self.delta(i, 1)?;
        let dz = self.delta(i, 2)?;
        Some((dx * dx + dy * dy + dz * dz).sqrt())
    }

    /// Difference between adjacent reported 60s minutes (nT/min). Never bridges gaps.
    pub fn change(&self, i: usize, axis: usize) -> Option<f64> {
        let a = self.samples.get(i.checked_sub(1)?)?;
        let b = self.samples.get(i)?;
        if b.utc.checked_sub(a.utc)? != 60 {
            return None;
        }
        Some(b.nt.get(axis).copied().flatten()? - a.nt.get(axis).copied().flatten()?)
    }

    /// 3D vector rate-of-change `|dB/dt|` (nT/min) across adjacent 60s minutes.
    pub fn rate_mag(&self, i: usize) -> Option<f64> {
        let dx = self.change(i, 0)?;
        let dy = self.change(i, 1)?;
        let dz = self.change(i, 2)?;
        Some((dx * dx + dy * dy + dz * dz).sqrt())
    }
}

pub type Array = [Option<Station>; 3];

#[derive(Deserialize)]
struct Response {
    #[serde(rename = "type")]
    kind: String,
    metadata: Metadata,
    times: Vec<String>,
    values: Vec<Field>,
}

#[derive(Deserialize)]
struct Metadata {
    status: u16,
    intermagnet: Intermagnet,
}

#[derive(Deserialize)]
struct Intermagnet {
    imo: Observatory,
    data_type: String,
    sampling_period: f64,
    reported_orientation: String,
}

#[derive(Deserialize)]
struct Observatory {
    iaga_code: String,
    name: String,
    coordinates: [f64; 3],
}

#[derive(Deserialize)]
struct Field {
    id: String,
    values: Vec<Option<f64>>,
}

fn bad() -> super::FeedError {
    super::FeedError::new("Invalid USGS geomagnetic time series")
}

fn valid_station_meta(imo: &Observatory, code: &str) -> bool {
    let [lon, lat, _] = imo.coordinates;
    let name_ok =
        !imo.name.is_empty() && imo.name.len() <= 80 && !imo.name.chars().any(char::is_control);
    let coords_ok = (-90.0..=90.0).contains(&lat) && (-180.0..=180.0).contains(&lon);
    supported(code) && imo.iaga_code == code && name_ok && coords_ok
}

fn valid_header(doc: &Response, code: &str, quality: &str) -> bool {
    let m = &doc.metadata.intermagnet;
    doc.kind == "Timeseries"
        && doc.metadata.status == 200
        && m.data_type == quality
        && m.reported_orientation == "XYZ"
        && m.sampling_period == 60.0
        && !doc.times.is_empty()
        && doc.times.len() <= 1500
        && valid_station_meta(&m.imo, code)
}

fn extract_axes(doc: &Response) -> Result<[&Vec<Option<f64>>; 3], super::FeedError> {
    let mut axes: [Option<&Vec<Option<f64>>>; 3] = [None; 3];
    for field in &doc.values {
        let i = match field.id.as_str() {
            "X" => 0,
            "Y" => 1,
            "Z" => 2,
            _ => continue,
        };
        if field.values.len() != doc.times.len() || axes[i].replace(&field.values).is_some() {
            return Err(bad());
        }
    }
    Ok([
        axes[0].ok_or_else(bad)?,
        axes[1].ok_or_else(bad)?,
        axes[2].ok_or_else(bad)?,
    ])
}

fn parse_samples(
    times: &[String],
    axes: [&Vec<Option<f64>>; 3],
) -> Result<Vec<Sample>, super::FeedError> {
    let mut samples = Vec::with_capacity(times.len());
    for (i, t) in times.iter().enumerate() {
        let stamp = DateTime::parse_from_rfc3339(t).map_err(|_| bad())?;
        let utc: u64 = stamp.timestamp().try_into().map_err(|_| bad())?;
        if stamp.timestamp_subsec_nanos() != 0
            || !utc.is_multiple_of(60)
            || samples.last().is_some_and(|v: &Sample| v.utc >= utc)
        {
            return Err(bad());
        }
        let nt = axes.map(|a| a[i].filter(|x| x.is_finite() && x.abs() <= 100_000.0));
        samples.push(Sample { utc, nt });
    }
    if !samples.iter().any(|v| v.nt.iter().any(Option::is_some)) {
        return Err(super::FeedError::new(
            "USGS has no field readings for this station/window",
        ));
    }
    Ok(samples)
}

pub(super) fn parse(body: &str, code: &str, quality: &str) -> Result<Station, super::FeedError> {
    let doc: Response = serde_json::from_str(body).map_err(|_| bad())?;
    station(&doc, code, quality)
}

fn station(doc: &Response, code: &str, quality: &str) -> Result<Station, super::FeedError> {
    if !valid_header(doc, code, quality) {
        return Err(bad());
    }
    let axes = extract_axes(doc)?;
    let samples = parse_samples(&doc.times, axes)?;
    let imo = &doc.metadata.intermagnet.imo;
    Ok(Station {
        code: code.into(),
        name: imo.name.clone(),
        lat: imo.coordinates[1],
        lon: imo.coordinates[0],
        quality: quality.to_owned(),
        samples,
    })
}

pub(super) fn fetch_station(
    agent: &ureq::Agent,
    code: &str,
    start: u64,
    end: u64,
) -> Result<Station, super::FeedError> {
    if !supported(code) || end < start || end - start > 86_400 {
        return Err(super::FeedError::new("Invalid station or request window"));
    }
    let fmt = |t: u64| {
        DateTime::from_timestamp(i64::try_from(t).ok()?, 0)
            .map(|d| d.format("%Y-%m-%dT%H%%3A%M%%3A%SZ").to_string())
    };
    let err = || super::FeedError::new("Invalid USGS request timestamp");
    let url = format!(
        "{ENDPOINT}?id={code}&starttime={}&endtime={}&elements=X%2CY%2CZ&sampling_period=60&type=adjusted&format=json",
        fmt(start).ok_or_else(err)?,
        fmt(end).ok_or_else(err)?
    );
    let (data, ..) = super::get(agent, &url, LIMIT)?;
    parse_window(&data, code, start, end)
}

fn parse_window(data: &str, code: &str, start: u64, end: u64) -> Result<Station, super::FeedError> {
    let series = parse(data, code, "adjusted")?;
    if series
        .samples
        .iter()
        .any(|s| !(start..=end).contains(&s.utc))
    {
        return Err(bad());
    }
    Ok(series)
}

const DEMO_CMO_ZLIB: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/CMO.json.zlib"));
const DEMO_BOU_ZLIB: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/BOU.json.zlib"));
const DEMO_TUC_ZLIB: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/TUC.json.zlib"));

pub(super) fn demo_stations() -> Vec<Station> {
    [DEMO_CMO_ZLIB, DEMO_BOU_ZLIB, DEMO_TUC_ZLIB]
        .into_iter()
        .zip(GROUPS[0])
        .map(|(blob, code)| {
            let body = crate::asset_codec::inflate_zlib_str(blob);
            parse(&body, code, "adjusted").expect("trusted USGS demo fixture")
        })
        .collect()
}

fn demo_group(index: usize) -> Arc<Array> {
    static DATA: [OnceLock<Arc<Array>>; GROUPS.len()] = [const { OnceLock::new() }; GROUPS.len()];
    DATA[index]
        .get_or_init(|| {
            if index == 0 {
                let mut stations = demo_stations().into_iter();
                return Arc::new(std::array::from_fn(|_| stations.next()));
            }
            const REGIONAL: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/regional.json.zlib"));
            static ARCHIVE: OnceLock<Vec<Response>> = OnceLock::new();
            let archive = ARCHIVE.get_or_init(|| {
                let body = crate::asset_codec::inflate_zlib_str(REGIONAL);
                serde_json::from_str(&body).expect("checked USGS 2024 archive")
            });
            Arc::new(GROUPS[index].map(|code| {
                let doc = archive
                    .iter()
                    .find(|d| d.metadata.intermagnet.imo.iaga_code == code)
                    .expect("missing USGS observatory");
                if code == "HON" {
                    // Honolulu returned timestamps but no XYZ values during this storm window.
                    assert!(
                        doc.values
                            .iter()
                            .all(|v| v.values.iter().all(Option::is_none))
                    );
                    return None;
                }
                Some(station(doc, code, "adjusted").expect("checked USGS observatory"))
            }))
        })
        .clone()
}

pub(crate) fn demo_snapshot(snap: &mut crate::model::Snapshot) {
    demo_at(snap, 0);
}

pub(crate) fn demo_at(snap: &mut crate::model::Snapshot, index: usize) {
    snap.magnetometer = None;
    snap.lines.clear();
    let Some(codes) = GROUPS.get(index) else {
        return;
    };
    let arr = demo_group(index);
    snap.source = format!("USGS GEOMAGNETISM / {} / MAY 2024 ARCHIVE", codes.join("/"));
    snap.lines
        .push(format!("MAY 2024 G5 STORM / {} ARCHIVE", codes.join(" / ")));
    if arr.iter().any(Option::is_none) {
        snap.lines.push("PARTIAL ARRAY / HON NO REPORT".into());
    }
    snap.magnetometer = Some(arr);
}

pub(super) fn fetch_at(
    agent: &ureq::Agent,
    index: usize,
) -> Result<super::Acquired, super::FeedError> {
    let end = (super::now() / 60) * 60 - 1200;
    let start = end - 6 * 3600;
    acquire(index, |code| fetch_station(agent, code, start, end))
}

fn acquire(
    index: usize,
    mut request: impl FnMut(&str) -> Result<Station, super::FeedError>,
) -> Result<super::Acquired, super::FeedError> {
    let codes = GROUPS.get(index).ok_or_else(bad)?;
    let mut failure = None;
    let mut retry = None;
    let stations = codes.map(|code| {
        if retry.is_some() {
            return None;
        }
        match request(code) {
            Ok(station) => Some(station),
            Err(err) => {
                retry = err.retry_after;
                failure = Some(err);
                None
            }
        }
    });
    let Some(observed) = stations
        .iter()
        .flatten()
        .filter_map(|s| s.samples.iter().rfind(|v| v.nt.iter().any(Option::is_some)))
        .map(|s| s.utc)
        .max()
    else {
        return Err(failure.unwrap_or_else(bad));
    };
    let source = format!("USGS GEOMAGNETISM / {}", codes.join("/"));
    let mut snap = super::snapshot("magnetometer", &source, observed);
    if let Some(err) = failure {
        let missing = stations
            .iter()
            .zip(codes)
            .filter_map(|(s, code)| s.is_none().then_some(*code))
            .collect::<Vec<_>>()
            .join("/");
        snap.lines
            .push(format!("PARTIAL ARRAY / {missing} / {}", err.message));
    } else {
        snap.lines
            .push(format!("USGS 3-STATION XYZ ARRAY ({})", codes.join("/")));
    }
    snap.magnetometer = Some(Arc::new(stations));
    Ok(super::acquired(snap).respecting_retry_after(retry))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn archived_g5_stations_keep_minute_time_and_three_components() {
        let stations = demo_stations();
        assert_eq!(stations.len(), 3);
        for st in stations {
            assert_eq!(st.samples.len(), 361);
            assert!(st.samples.last().unwrap().nt.iter().all(Option::is_some));
            assert!(st.change(1, 0).is_some());
            assert!(st.rate_mag(1).is_some());
            assert!(st.delta_mag(10).is_some());
        }
    }

    #[test]
    fn regional_storm_captures_match_group_ids_and_minutes() {
        let mut snap = crate::model::Snapshot::default();
        let reference = demo_group(0);
        let minutes = &reference[0].as_ref().unwrap().samples;
        for (i, codes) in GROUPS.iter().enumerate() {
            demo_at(&mut snap, i);
            assert!(snap.source.contains(&codes.join("/")));
            let arr = snap.magnetometer.as_deref().unwrap();
            assert_eq!(group_index(arr), Some(i));
            let anchor = arr[0].as_ref().unwrap();
            assert_eq!(
                crate::magnetometer_view::PLACES[i].coordinates,
                Some((anchor.lat, anchor.lon))
            );
            for (slot, &code) in arr.iter().zip(codes) {
                if code == "HON" {
                    assert!(slot.is_none());
                    assert!(snap.lines.iter().any(|s| s.contains("HON NO REPORT")));
                    continue;
                }
                let station = slot.as_ref().unwrap();
                assert_eq!(station.code, code);
                assert_eq!(station.samples.len(), minutes.len());
                assert!(
                    station
                        .samples
                        .iter()
                        .zip(minutes)
                        .all(|(a, b)| a.utc == b.utc)
                );
            }
        }
        assert_eq!(
            demo_group(1)[0].as_ref().unwrap().samples[0].nt[0],
            Some(9179.484)
        );
        assert_eq!(
            demo_group(4)[2].as_ref().unwrap().samples[0].nt[2],
            Some(7683.879)
        );
    }

    #[test]
    fn partial_refresh_keeps_station_slots_and_request_budget() {
        let expected = demo_group(3);
        let mut calls = Vec::new();
        let result = acquire(3, |code| {
            calls.push(code.to_owned());
            if code == "BSL" {
                return Err(bad());
            }
            expected[calls.len() - 1].clone().ok_or_else(bad)
        })
        .unwrap();
        assert_eq!(calls, GROUPS[3]);
        let arr = result.snapshot.magnetometer.as_deref().unwrap();
        assert_eq!(group_index(arr), Some(3));
        assert!(arr[1].is_none());
        assert_eq!(arr[2], expected[2]);
        assert!(result.snapshot.lines[0].contains("BSL"));
        assert!(acquire(GROUPS.len(), |_| panic!("unknown array requested")).is_err());
        assert!(acquire(0, |_| Err(bad())).is_err());
    }

    #[test]
    fn request_identity_checks_include_code_time_and_response_quality() {
        let body = crate::asset_codec::inflate_zlib_str(DEMO_CMO_ZLIB);
        let base = demo_group(0);
        let start = base[0].as_ref().unwrap().samples[0].utc;
        assert!(parse_window(&body, "CMO", start, start + 21600).is_ok());
        assert!(parse_window(&body, "BRW", start, start + 21600).is_err());
        assert!(parse_window(&body, "CMO", start + 60, start + 21600).is_err());
        assert!(parse(&body, "CMO", "definitive").is_err());
        let mixed = [base[0].clone(), demo_group(1)[1].clone(), None];
        assert_eq!(group_index(&mixed), None);
        assert_eq!(group_index(&[None, None, None]), None);
    }

    #[test]
    fn minute_change_never_bridges_gaps() {
        let mut s = demo_stations().remove(0);
        assert_eq!(s.change(0, 0), None);
        assert_eq!(s.change(1, 7), None);
        s.samples[0].nt[0] = None;
        assert_eq!(s.change(1, 0), None);
        assert!(s.change(1, 1).is_some());
        s.samples.remove(1);
        assert_eq!(s.change(1, 1), None);
    }
}
