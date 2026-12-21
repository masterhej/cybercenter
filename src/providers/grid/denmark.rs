//! Energinet's updated CO2EmisProg data, in g CO2/kWh. Forecasts exclude
//! transmission and distribution losses. No fuel-share data are inferred.
use super::{
    Acquired, FeedError, GridPeriod, GridReport, PERIOD, Snapshot, acquired, get, now, snapshot,
    stamp,
};
use serde::Deserialize;
use sgp4::chrono::NaiveDateTime;
use std::{
    collections::BTreeMap,
    sync::{Arc, Mutex, OnceLock},
    time::Instant,
};

pub(super) const DOCS: &str = "https://www.energidataservice.dk/tso-electricity/CO2EmisProg";
const API: &str = "https://api.energidataservice.dk/dataset/CO2EmisProg";
const LIMIT: usize = 192 * 1024;
const CODES: [&str; 2] = ["DK1", "DK2"];
const FIRST: usize = 18;

#[derive(Deserialize)]
struct Response {
    dataset: String,
    records: Vec<Reading>,
}

#[derive(Deserialize)]
struct Reading {
    #[serde(rename = "Minutes5UTC")]
    utc: String,
    #[serde(rename = "PriceArea")]
    zone: String,
    #[serde(rename = "CO2Emission")]
    emission: Option<f64>,
}

type Slots = BTreeMap<u64, [Option<f64>; 6]>;

fn utc_seconds(s: &str) -> Option<u64> {
    let t = NaiveDateTime::parse_from_str(s, "%Y-%m-%dT%H:%M:%S").ok()?;
    let seconds = u64::try_from(t.and_utc().timestamp()).ok()?;
    seconds.is_multiple_of(300).then_some(seconds)
}

fn half_hours(rows: Slots, i: usize) -> GridReport {
    let periods = rows
        .into_iter()
        .filter_map(|(start, values)| {
            // A time mean of six equal durations. Missing five-minute rates and
            // partial half-hours are never rounded down to zero or extrapolated.
            let sum = values.into_iter().sum::<Option<f64>>()?;
            Some(GridPeriod {
                start,
                actual: None,
                forecast: Some((sum / 6.).round() as u16),
            })
        })
        .collect();
    GridReport {
        region_id: Some((FIRST + i) as u8),
        periods,
        ..GridReport::default()
    }
}

fn decode(raw: &[u8], start: u64) -> Result<[GridReport; 2], FeedError> {
    let data: Response = serde_json::from_slice(raw)
        .map_err(|_| FeedError::new("Energinet forecast unavailable"))?;
    if data.dataset != "CO2EmisProg" {
        return Err(FeedError::new("Wrong Energinet dataset"));
    }
    let mut slots = [Slots::new(), Slots::new()];
    let window = start..start.saturating_add(96 * PERIOD);
    for row in data.records {
        let Some(i) = CODES.iter().position(|&code| code == row.zone) else {
            continue;
        };
        let Some(t) = utc_seconds(&row.utc).filter(|t| window.contains(t)) else {
            continue;
        };
        let bin = slots[i].entry(t / PERIOD * PERIOD).or_default();
        let point = &mut bin[(t % PERIOD / 300) as usize];
        if point.is_some() {
            return Err(FeedError::new("Duplicate Energinet interval"));
        }
        *point = row.emission.filter(|v| (0.0..=2000.).contains(v));
    }
    let [west, east] = slots;
    Ok([half_hours(west, 0), half_hours(east, 1)])
}

fn load(agent: &ureq::Agent, clock: u64) -> Result<[GridReport; 2], FeedError> {
    let start = clock / PERIOD * PERIOD;
    let from = stamp(start)?;
    let to = stamp(start + 96 * PERIOD)?;
    let url = format!(
        "{API}?start={}&end={}&timezone=utc&limit=1152",
        from.trim_end_matches('Z'),
        to.trim_end_matches('Z')
    );
    let (body, ..) = get(agent, &url, LIMIT)?;
    decode(body.as_bytes(), start)
}

// Both bidding zones are delivered by one query. Serialize simultaneous
// first loads and share even a failed attempt for the provider's update
// interval. A longer Retry-After always takes precedence.
struct Batch {
    at: Instant,
    fetched: u64,
    result: Result<[GridReport; 2], FeedError>,
}

impl Batch {
    fn remaining(&self, at: Instant) -> u64 {
        let delay = self
            .result
            .as_ref()
            .err()
            .and_then(|err| err.retry_after)
            .unwrap_or(0);
        delay
            .max(300)
            .saturating_sub(at.saturating_duration_since(self.at).as_secs())
    }

    fn select(&self, i: usize, at: Instant) -> Result<Acquired, FeedError> {
        let zones = self.result.as_ref().map_err(|err| FeedError {
            message: err.message.clone(),
            retry_after: err.retry_after.map(|_| self.remaining(at)),
        })?;
        let mut report = zones[i].clone();
        if report.periods.is_empty() {
            return Err(FeedError::new("No complete Energinet forecast periods"));
        }
        report.intensity_fetched = Some(self.fetched);
        let mut snap = snapshot(
            "grid",
            &format!("Energinet / {} / Denmark forecast", CODES[i]),
            0,
        );
        snap.grid = Some(Arc::new(report));
        snap.fetched = self.fetched;
        Ok(acquired(snap))
    }
}

fn shared(
    cache: &mut Option<Batch>,
    index: usize,
    at: Instant,
    fetch: impl FnOnce() -> Result<[GridReport; 2], FeedError>,
) -> Result<Acquired, FeedError> {
    if cache.as_ref().is_none_or(|c| c.remaining(at) == 0) {
        let result = fetch();
        *cache = Some(Batch {
            at: at.max(Instant::now()),
            result,
            fetched: now(),
        });
    }
    cache.as_ref().unwrap().select(index - FIRST, at)
}

pub(super) fn fetch(agent: &ureq::Agent, index: usize) -> Result<Acquired, FeedError> {
    static CACHE: Mutex<Option<Batch>> = Mutex::new(None);
    let mut cache = CACHE.lock().unwrap_or_else(|e| e.into_inner());
    shared(&mut cache, index, Instant::now(), || load(agent, now()))
}

pub(super) fn demo(snap: &mut Snapshot, index: usize) {
    static ARCHIVE: OnceLock<[Arc<GridReport>; 2]> = OnceLock::new();
    let zones = ARCHIVE.get_or_init(|| {
        let raw = crate::asset_codec::inflate_zlib(include_bytes!(
            "../fixtures/grid_pulse/denmark.json.z"
        ));
        decode(&raw, 1_791_072_000)
            .expect("Energinet sample")
            .map(Arc::new)
    });
    let i = index - FIRST;
    snap.source = format!(
        "Energinet / {} Denmark / 2026-10-04 forecast archive",
        CODES[i]
    );
    snap.observed = 0;
    snap.grid = Some(Arc::clone(&zones[i]));
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;
    const START: u64 = 1_791_072_000;

    fn raw() -> Vec<u8> {
        crate::asset_codec::inflate_zlib(include_bytes!("../fixtures/grid_pulse/denmark.json.z"))
    }

    #[test]
    fn complete_half_hours_use_six_equal_five_minute_forecasts() {
        for (index, first, last) in [(18, 109, 81), (19, 28, 24)] {
            let mut snap = Snapshot::default();
            super::super::demo_at(&mut snap, index);
            let report = snap.grid.unwrap();
            assert_eq!(report.region_id, Some(index as u8));
            assert_eq!(report.periods.len(), 96);
            assert!(report.mix.is_none());
            assert_eq!(report.periods[0].forecast, Some(first));
            assert_eq!(report.periods[95].forecast, Some(last));
            for (j, p) in report.periods.iter().enumerate() {
                assert_eq!(p.start, START + j as u64 * PERIOD);
                assert!(p.actual.is_none());
            }
        }
    }

    #[test]
    fn omissions_and_invalid_five_minute_rates_leave_a_gap_in_the_right_zone() {
        let mut data: serde_json::Value = serde_json::from_slice(&raw()).unwrap();
        let records = data["records"].as_array_mut().unwrap();
        let last = records.pop().unwrap();
        assert_eq!(last["PriceArea"], "DK2");
        records.last_mut().unwrap()["CO2Emission"] = serde_json::Value::Null;
        let [west, east] = decode(&serde_json::to_vec(&data).unwrap(), START).unwrap();
        assert_eq!(west.periods.len(), 95);
        assert_eq!(east.periods.len(), 95);
        assert_eq!(east.periods[0].start, START + PERIOD);
        assert_eq!(west.periods[0].forecast, Some(107));
        data["dataset"] = "CO2Emis".into();
        assert!(decode(&serde_json::to_vec(&data).unwrap(), START).is_err());
    }

    #[test]
    fn both_zones_share_the_request_clock_and_honor_a_longer_retry_after() {
        let start = Instant::now() + Duration::from_secs(10);
        let mut cache = None;
        let west = shared(&mut cache, 18, start, || decode(&raw(), START)).unwrap();
        let at = |s| start + Duration::from_secs(s);
        let east = shared(&mut cache, 19, at(299), || panic!("duplicate fetch")).unwrap();
        assert_eq!(west.snapshot.fetched, east.snapshot.fetched);
        assert_eq!(east.snapshot.grid.unwrap().region_id, Some(19));
        let denied = shared(&mut cache, 19, at(300), || {
            Err(FeedError {
                message: "busy".into(),
                retry_after: Some(750),
            })
        });
        assert_eq!(denied.err().unwrap().retry_after, Some(750));
        let held = shared(&mut cache, 18, at(900), || panic!("premature retry"));
        assert_eq!(held.err().unwrap().retry_after, Some(150));
        assert!(shared(&mut cache, 18, at(1050), || decode(&raw(), START)).is_ok());
    }
}
