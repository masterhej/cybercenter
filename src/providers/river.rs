//! One UTC day of observed river flow and water levels. USGS uses ft³/s and
//! ft. Other agencies use m³/s and m after normalization in `decoders`.
use super::{Acquired, FeedError, acquired, fetch_pair, get, snapshot};
use crate::{
    config::{Config, RIVER_DEFAULT_STATION, valid_river_station},
    model::{RiverReport, Snapshot, now},
    places::Place,
};
use sgp4::chrono::DateTime;
use std::{fmt::Write, io::Read, sync::Arc};

mod decoders;
mod europe;
mod hawkes_bay;
mod netherlands;
mod queensland;
mod swiss;
include!("fixtures/river/stations.rs");

const DAY: u64 = 86_400;
const USGS: &str = "https://api.waterdata.usgs.gov/ogcapi/v1/collections/continuous/items";
const ECCC: &str = "https://api.weather.gc.ca/collections/hydrometric-realtime/items";
const PEGEL: &str = "https://www.pegelonline.wsv.de/webservices/rest-api/v2/stations";
const HUB: &str = "https://hubeau.eaufrance.fr/api/v2/hydrometrie/observations_tr";
const EA: &str = "https://environment.data.gov.uk/flood-monitoring/id/stations";
const SMHI: &str = "https://opendata-download-hydroobs.smhi.se/api/version/1.0/parameter/2/station";

pub(super) fn station(config: &Config) -> &str {
    config
        .river_station
        .as_deref()
        .unwrap_or(RIVER_DEFAULT_STATION)
}

pub(crate) fn place(id: &str) -> Option<&'static Place> {
    PLACES.iter().find(|p| p.id == id)
}

/// Non-USGS codes are opaque catalog choices. Do not accept URL fragments
/// or infer an agency from unrecognized text in settings.
pub(crate) fn valid_extra(id: &str) -> bool {
    id.contains('-') && place(id).is_some()
}

pub(crate) fn agency(id: &str) -> &'static str {
    match id.split_once('-') {
        Some(("AU", _)) => "WMIP",
        Some(("CA", _)) => "ECCC",
        Some(("CH", _)) => "FOEN",
        Some(("CZ", _)) => "CHMI",
        Some(("DE", _)) => "WSV",
        Some(("FR", _)) => "Hub'Eau",
        Some(("IE", _)) => "OPW",
        Some(("NL", _)) => "RWS",
        Some(("NZ", _)) => "HBRC",
        Some(("SE", _)) => "SMHI",
        Some(("UK", _)) => "EA",
        _ => "USGS",
    }
}

pub(crate) fn station_id(report: &RiverReport) -> &str {
    report.site.strip_prefix("USGS-").unwrap_or(&report.site)
}

pub(crate) fn elevation(report: &RiverReport) -> bool {
    NAVD88.contains(&station_id(report))
}

pub(crate) fn swiss(report: &RiverReport) -> bool {
    report.site.starts_with("CH-")
}

pub(crate) fn nap(report: &RiverReport) -> bool {
    report.site.starts_with("NL-")
}

pub(crate) fn ten_minute_flow(report: &RiverReport) -> bool {
    swiss(report) || netherlands::flow_method(&report.site) == Some("other:F103")
}

pub(crate) fn mean_flow(id: &str) -> bool {
    matches!(id, "UK-1490TH" | "UK-2200TH")
}

pub(crate) fn rated_flow(id: &str) -> bool {
    id.starts_with("AU-")
        || id.starts_with("NZ-")
        || matches!(
            netherlands::flow_method(id),
            Some("other:F006" | "other:F230")
        )
}

fn encoded(input: &str) -> String {
    let mut result = String::with_capacity(input.len());
    for b in input.bytes() {
        if b.is_ascii_alphanumeric() || matches!(b, b'_' | b'.' | b'-' | b'~') {
            result.push(char::from(b));
        } else {
            let _ = write!(result, "%{b:02X}");
        }
    }
    result
}

fn height_code(id: &str) -> &'static str {
    if NAVD88.contains(&id) {
        "62615"
    } else {
        "00065"
    }
}

pub(super) fn fetch(agent: &ureq::Agent, id: &str) -> Result<Acquired, FeedError> {
    if !valid_river_station(id) {
        return Err(FeedError::new("Invalid river gauge station ID"));
    }
    let window = Window::ending(id, now());
    let (data, retry) = match id.split_once('-') {
        Some(("AU", station)) => window.queensland(agent, station)?,
        Some(("CH", station)) => window.foen(agent, station)?,
        Some(("CZ", station)) => window.czechia(agent, station)?,
        Some(("DE", station)) => window.germany(agent, station)?,
        Some(("NL", station)) => window.netherlands(agent, station)?,
        Some(("NZ", _)) => window.hawkes_bay(agent)?,
        _ => {
            let (body, _, retry) = get(agent, &window.url(), 2 * 1024 * 1024)?;
            (window.decode(&body)?, retry)
        }
    };
    let source = if id.contains('-') {
        agency(id)
    } else {
        "USGS Water Data"
    };
    let mut result = acquired(window.snapshot(data, source)?).respecting_retry_after(retry);
    // Apply transmission intervals to this gauge alone.
    result.min_delay = match id.split_once('-') {
        Some(("AU" | "CZ", _)) => Some(3600),
        Some(("IE" | "SE" | "NZ", _)) => Some(900),
        _ => None,
    };
    Ok(result)
}

#[derive(Clone, Copy)]
struct Window<'a> {
    id: &'a str,
    start: u64,
    end: u64,
}

impl<'a> Window<'a> {
    fn ending(id: &'a str, end: u64) -> Self {
        Self {
            id,
            start: end.saturating_sub(DAY),
            end,
        }
    }

    fn url(self) -> String {
        let start = query_date(self.start);
        let end = query_date(self.end);
        match self.id.split_once('-') {
            Some(("CA", id)) => {
                format!("{ECCC}?f=json&STATION_NUMBER={id}&limit=1500&datetime={start}/{end}")
            }
            Some(("FR", id)) => format!(
                "{HUB}?code_entite={id}&date_debut_obs={start}&date_fin_obs={end}&size=3000\
                &fields=code_station,grandeur_hydro,date_obs,resultat_obs,code_qualification_obs"
            ),
            Some(("UK", id)) => format!("{EA}/{id}/readings?since={start}&_limit=1000"),
            Some(("IE", id)) => format!("https://waterlevel.ie/data/day/{id}_0001.csv"),
            Some(("SE", id)) => format!("{SMHI}/{id}/period/latest-day/data.json"),
            _ => format!(
                "{USGS}?monitoring_location_id=USGS-{}&parameter_code=00060,{}\
                &time={start}/{end}&sortby=-time&limit=3000&f=json",
                self.id,
                height_code(self.id),
            ),
        }
    }

    // WSV's response carries no station or unit fields. Only request the
    // exact catalog station number and channels checked by the exporter.
    fn germany(
        self,
        agent: &ureq::Agent,
        id: &str,
    ) -> Result<(decoders::Readings, Option<u64>), FeedError> {
        let channel = |name| {
            let url = format!("{PEGEL}/{id}/{name}/measurements.json?start=P1D");
            let (body, _, _) = get(agent, &url, 256 * 1024)?;
            self.wsv(&body, name)
        };
        if WSV_LEVEL_ONLY.contains(&self.id) {
            let data = decoders::Readings {
                height: channel("W")?,
                ..Default::default()
            };
            return Ok((data, None));
        }
        let pair = fetch_pair(|| channel("W"), || channel("Q"))?;
        Ok((
            decoders::Readings {
                height: pair.left.unwrap_or_default(),
                flow: pair.right.unwrap_or_default(),
            },
            pair.retry_after,
        ))
    }

    fn snapshot(self, data: decoders::Readings, source: &str) -> Result<Snapshot, FeedError> {
        let observed = data
            .flow
            .last()
            .into_iter()
            .chain(data.height.last())
            .map(|s| s.time)
            .max()
            .ok_or_else(|| {
                FeedError::new(format!(
                    "No matching {} observations in the last 24 h",
                    agency(self.id)
                ))
            })?;
        let site = if self.id.contains('-') {
            self.id.to_owned()
        } else {
            format!("USGS-{}", self.id)
        };
        let mut snap = snapshot("river", source, observed);
        let label = place(self.id).map_or_else(|| site.clone(), |p| format!("{} / {site}", p.name));
        snap.lines.push(label);
        snap.river = Some(Arc::new(RiverReport {
            site,
            start: self.start,
            end: self.end,
            flow: data.flow,
            height: data.height,
        }));
        Ok(snap)
    }
}

fn query_date(time: u64) -> String {
    DateTime::from_timestamp(time as i64, 0)
        .map_or_else(String::new, |d| d.format("%Y-%m-%dT%H:%M:%SZ").to_string())
}

fn timestamp(time: &str) -> Option<u64> {
    u64::try_from(DateTime::parse_from_rfc3339(time).ok()?.timestamp()).ok()
}

/// Explicit place replays only. Never insert a recording into a live cache.
pub(crate) fn archive(id: &str) -> Option<Snapshot> {
    const PACKED: &[u8] = include_bytes!("fixtures/river/observations.z");
    let index = PLACES.iter().position(|p| p.id == id)?;
    let bytes = PACKED.get(RANGES.get(index)?.clone())?;
    let mut body = String::new();
    flate2::read::ZlibDecoder::new(bytes)
        .take(2 * 1024 * 1024)
        .read_to_string(&mut body)
        .ok()?;
    let end = timestamp(&format!("{ARCHIVE_DAY}T00:00:00Z"))? + DAY;
    let window = Window::ending(id, end);
    let data = window.decode(&body).ok()?;
    let source = format!("ARCHIVE {ARCHIVE_DAY} / {}", agency(id));
    let mut snap = window.snapshot(data, &source).ok()?;
    snap.fetched = end;
    Some(snap)
}

#[cfg(test)]
mod tests;
