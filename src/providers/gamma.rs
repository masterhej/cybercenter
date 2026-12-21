//! Hourly ambient gamma dose rates from Germany's BfS ODL network.
//! A single response covers the country. Each state is a contiguous slice.
use super::http;
use serde_json::Value;
use sgp4::chrono::{DateTime, Utc};
use std::sync::{Arc, LazyLock};

// Country first, then the 16 state groups in official code order. All later
// places identify exactly one station by its BfS international ID.
pub(crate) const REGIONS: usize = 17;

macro_rules! site {
    ($id:literal, $name:literal, $state:literal, $lat:literal, $lon:literal, $search:literal) => {
        crate::places::Place::new($id, $name, $state, concat!("BfS ODL / 1h / ", $id), URL)
            .coords($lat, $lon)
            .aliases($search)
    };
}

include!("fixtures/gamma_lab/places.in");

#[derive(Debug)]
pub struct GammaStation {
    pub id: String,
    pub name: String,
    pub altitude_m: Option<i64>,
    pub total_usvh: f64,
    pub cosmic_usvh: Option<f64>,
    pub terrestrial_usvh: Option<f64>,
    pub end: DateTime<Utc>,
    state: usize,
}

#[derive(Clone, Copy, Debug, Default)]
struct Summary {
    start: usize,
    count: usize,
    mean: f64,
    peak: f64,
    latest: Option<u64>,
}

#[derive(Clone, Debug)]
pub struct GammaSnapshot {
    pub live: bool,
    stations: Arc<[GammaStation]>,
    groups: [Summary; REGIONS],
    by_id: Arc<[usize]>,
}

pub(crate) struct Group<'a> {
    pub name: &'static str,
    pub live: bool,
    pub stations: &'a [GammaStation],
    pub mean_usvh: f64,
    pub peak_usvh: f64,
    pub latest: Option<u64>,
}

impl GammaSnapshot {
    pub fn last_observed(&self) -> u64 {
        self.groups[0].latest.expect("snapshot has observations")
    }

    pub(crate) fn group(&self, place: usize) -> Group<'_> {
        let stats = self
            .groups
            .get(place)
            .copied()
            .or_else(|| self.individual(PLACES.get(place)?.id))
            .unwrap_or_default();
        Group {
            name: PLACES.get(place).map_or("Unknown region", |p| p.name),
            live: self.live,
            stations: &self.stations[stats.start..stats.start + stats.count],
            mean_usvh: stats.mean,
            peak_usvh: stats.peak,
            latest: stats.latest,
        }
    }

    fn individual(&self, id: &str) -> Option<Summary> {
        let index = self
            .by_id
            .binary_search_by(|&i| self.stations[i].id.as_str().cmp(id))
            .ok()?;
        let start = self.by_id[index];
        let station = &self.stations[start];
        Some(Summary {
            start,
            count: 1,
            mean: station.total_usvh,
            peak: station.total_usvh,
            latest: Some(station.end.timestamp() as u64),
        })
    }
}

pub fn fetch_live(agent: &ureq::Agent) -> Option<GammaSnapshot> {
    let val = http::get_json_bounded_with_timeout::<Value>(agent, URL, 2 * 1024 * 1024, 9).ok()?;
    parse_bfs_odl(&val)
}

fn rate(field: &Value) -> Option<f64> {
    field.as_f64().filter(|v| v.is_finite() && *v >= 0.)
}

fn tested_gamma(p: &Value) -> bool {
    // Only active stations (status 1) with a tested reading (validated 1).
    p["site_status"] == 1
        && p["validated"] == 1
        && p["duration"] == "1h"
        && p["nuclide"] == "Gamma-ODL-Brutto"
        && matches!(p["unit"].as_str(), Some("µSv/h" | "μSv/h"))
}

fn federal_state(code: &str) -> Option<usize> {
    if code.len() != 9 || !code.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    let state = code[..2].parse().ok()?;
    (1..REGIONS).contains(&state).then_some(state)
}

fn end_of_hour(p: &Value) -> Option<DateTime<Utc>> {
    let start = DateTime::parse_from_rfc3339(p["start_measure"].as_str()?).ok()?;
    let end = DateTime::parse_from_rfc3339(p["end_measure"].as_str()?).ok()?;
    if end.signed_duration_since(start) != sgp4::chrono::Duration::hours(1) || end.timestamp() < 0 {
        return None;
    }
    Some(end.with_timezone(&Utc))
}

fn station_identity(p: &Value) -> Option<(&str, &str)> {
    let id = p["id"].as_str()?.trim();
    let name = p["name"].as_str()?.trim();
    if id.is_empty()
        || !id.bytes().all(|b| b.is_ascii_alphanumeric())
        || name.is_empty()
        || name.contains(char::is_control)
    {
        return None;
    }
    Some((id, name))
}

fn station(p: &Value) -> Option<GammaStation> {
    if !tested_gamma(p) {
        return None;
    }
    let state = federal_state(p["kenn"].as_str()?)?;
    let (id, name) = station_identity(p)?;
    Some(GammaStation {
        id: id.into(),
        name: name.into(),
        state,
        altitude_m: p["height_above_sea"].as_i64(),
        total_usvh: rate(&p["value"])?,
        cosmic_usvh: rate(&p["value_cosmic"]),
        terrestrial_usvh: rate(&p["value_terrestrial"]),
        end: end_of_hour(p)?,
    })
}

pub fn parse_bfs_odl(val: &Value) -> Option<GammaSnapshot> {
    let rows = val["features"].as_array()?;
    if ["numberMatched", "numberReturned", "totalFeatures"]
        .iter()
        .any(|key| val[key].as_u64().is_some_and(|n| n != rows.len() as u64))
    {
        return None;
    }
    // A broken row or inactive station should not hide its neighbors. Keep
    // the latest tested observation per international station ID.
    let mut stations: Vec<_> = rows
        .iter()
        .filter_map(|f| station(&f["properties"]))
        .collect();
    if stations.is_empty() {
        return None;
    }
    stations.sort_unstable_by(|a, b| a.id.cmp(&b.id).then_with(|| b.end.cmp(&a.end)));
    stations.dedup_by(|a, b| a.id == b.id);
    // Keep navigation stable when WFS order or measured values change.
    stations.sort_by_cached_key(|s| (s.state, s.name.to_lowercase()));
    let mut by_id: Vec<_> = (0..stations.len()).collect();
    by_id.sort_unstable_by_key(|&i| &stations[i].id);
    let groups = std::array::from_fn(|state| {
        let start = stations.partition_point(|s| s.state < state);
        let stop = if state == 0 {
            stations.len()
        } else {
            stations.partition_point(|s| s.state <= state)
        };
        let group = &stations[start..stop];
        Summary {
            start,
            count: group.len(),
            mean: group.iter().map(|s| s.total_usvh).sum::<f64>() / group.len().max(1) as f64,
            peak: group.iter().map(|s| s.total_usvh).fold(0., f64::max),
            latest: group.iter().map(|s| s.end.timestamp() as u64).max(),
        }
    });
    Some(GammaSnapshot {
        live: true,
        stations: stations.into(),
        groups,
        by_id: by_id.into(),
    })
}

pub(crate) fn recorded() -> &'static GammaSnapshot {
    static ARCHIVE: LazyLock<GammaSnapshot> = LazyLock::new(|| {
        let stream =
            flate2::read::ZlibDecoder::new(&include_bytes!("fixtures/gamma_lab/stations.z")[..]);
        let json = serde_json::from_reader(stream).expect("BfS station archive");
        let mut snapshot = parse_bfs_odl(&json).expect("recorded BfS measurements");
        snapshot.live = false;
        snapshot
    });
    &ARCHIVE
}

pub fn demo_gamma() -> GammaSnapshot {
    recorded().clone()
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn reading() -> Value {
        json!({"id":"DEZ0824","kenn":"064390021","name":"Bad Schwalbach",
            "site_status":1, "height_above_sea":449, "validated":1,
            "value":0.122, "value_cosmic":0.048, "value_terrestrial":0.074,
            "unit":"µSv/h","nuclide":"Gamma-ODL-Brutto","duration":"1h",
            "start_measure":"2026-12-21T08:00:00Z", "end_measure":"2026-12-21T09:00:00Z"})
    }

    #[test]
    fn missing_parts_and_station_status_are_never_estimates() {
        let mut row = reading();
        for field in ["height_above_sea", "value_cosmic", "value_terrestrial"] {
            row[field] = Value::Null;
        }
        let s = station(&row).unwrap();
        assert_eq!(s.total_usvh, 0.122);
        assert_eq!(
            (s.altitude_m, s.cosmic_usvh, s.terrestrial_usvh),
            (None, None, None)
        );
        row["height_above_sea"] = json!(-5);
        assert_eq!(station(&row).unwrap().altitude_m, Some(-5));
        for (key, value) in [
            ("site_status", json!(2)),
            ("site_status", json!(3)),
            ("validated", json!(2)),
            ("duration", json!("1d")),
            ("unit", json!("mSv/h")),
            ("value", Value::Null),
            ("nuclide", json!("unknown")),
            ("value", json!(-1)),
            ("kenn", json!("990000001")),
            ("start_measure", json!("2026-12-21T03:00:00Z")),
            ("end_measure", json!("bad")),
        ] {
            let mut invalid = row.clone();
            invalid[key] = value;
            assert!(station(&invalid).is_none(), "{key}");
        }
    }

    #[test]
    fn skips_faulty_rows_and_keeps_latest_once() {
        let mut old = reading();
        old["start_measure"] = json!("2026-12-21T04:00:00Z");
        old["end_measure"] = json!("2026-12-21T05:00:00Z");
        old["value"] = json!(0.105);
        let mut features = vec![Value::Null; 20];
        features.push(json!({"properties":old}));
        features.push(json!({"properties":reading()}));
        let mut response = json!({"features":features});
        let snap = parse_bfs_odl(&response).unwrap();
        assert!(snap.live);
        assert_eq!(snap.stations.len(), 1);
        assert!(snap.group(11).stations.is_empty());
        assert!(snap.group(usize::MAX).stations.is_empty());
        let chosen = |id| PLACES.iter().position(|p| p.id == id).unwrap();
        assert!(snap.group(chosen("DEZ2978")).stations.is_empty());
        assert_eq!(
            snap.group(chosen("DEZ0824")).stations[0].name,
            "Bad Schwalbach"
        );
        assert_eq!(snap.group(6).mean_usvh, 0.122);
        assert_eq!(snap.last_observed(), 1_797_843_600);
        response["numberMatched"] = json!(250);
        assert!(parse_bfs_odl(&response).is_none());
        assert!(parse_bfs_odl(&json!({"features":[null]})).is_none());
    }

    #[test]
    fn all_states_have_recorded_hours_and_valid_german_coordinates() {
        let archive = recorded();
        assert!(!archive.live);
        let counts = [
            1561, 116, 7, 241, 5, 151, 82, 97, 193, 303, 21, 6, 96, 86, 59, 63, 35,
        ];
        assert_eq!(REGIONS, counts.len());
        assert_eq!(PLACES.len(), REGIONS + counts[0]);
        for (i, place) in PLACES.iter().enumerate() {
            let (lat, lon) = place.coordinates.unwrap();
            assert!(
                (47.2..=55.2).contains(&lat) && (5.5..=15.5).contains(&lon),
                "{}",
                place.id
            );
            let group = archive.group(i);
            if i < REGIONS {
                assert_eq!(group.stations.len(), counts[i]);
                assert!(group.stations.iter().all(|s| i == 0 || s.state == i));
            } else {
                assert_eq!(group.stations.len(), 1);
                let station = &group.stations[0];
                assert_eq!(station.id, place.id);
                assert_eq!(station.name, place.name);
                assert!(place.region.starts_with(PLACES[station.state].name));
            }
            assert!(group.mean_usvh > 0. && group.peak_usvh >= group.mean_usvh);
        }
        assert_eq!(archive.last_observed(), 1_797_843_600);
        let all = archive.group(0);
        assert!((all.mean_usvh - 0.10917488789237668).abs() < 1e-12);
        let alpine = archive
            .group(9)
            .stations
            .iter()
            .find(|s| s.id == "DEZ2978")
            .unwrap();
        // Independent rounding at the source, so 0.093 + 0.042 differs from 0.136.
        assert_eq!(
            (
                alpine.altitude_m,
                alpine.total_usvh,
                alpine.cosmic_usvh,
                alpine.terrestrial_usvh
            ),
            (Some(2656), 0.136, Some(0.093), Some(0.042))
        );
    }
}
