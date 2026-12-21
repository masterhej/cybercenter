//! Keep samples at their actual times. Select one instrument or method per
//! channel so an outage cannot silently switch a gauge's datum mid-chart.
use super::{FeedError, Window, agency, height_code, timestamp};
use crate::model::RiverSample;
use serde::Deserialize;
use std::collections::BTreeMap;

#[derive(Default)]
pub(super) struct Readings {
    pub flow: Vec<RiverSample>,
    pub height: Vec<RiverSample>,
}

#[derive(Default)]
struct Methods(BTreeMap<String, BTreeMap<u64, RiverSample>>);

impl Methods {
    fn add(&mut self, method: String, sample: RiverSample) {
        self.0
            .entry(method)
            .or_default()
            .entry(sample.time)
            .or_insert(sample);
    }

    fn best(self) -> Vec<RiverSample> {
        self.0
            .into_values()
            .max_by_key(|rows| (rows.last_key_value().map(|(time, _)| *time), rows.len()))
            .map(|rows| rows.into_values().collect())
            .unwrap_or_default()
    }
}

impl Window<'_> {
    fn sample(self, time: &str, value: f64) -> Option<RiverSample> {
        self.at(timestamp(time)?, value)
    }

    pub(super) fn at(self, time: u64, value: f64) -> Option<RiverSample> {
        ((self.start..=self.end).contains(&time) && value.is_finite() && value.abs() < 1.0e9)
            .then_some(RiverSample {
                time,
                value,
                provisional: true,
            })
    }

    fn invalid(self, _: serde_json::Error) -> FeedError {
        FeedError::new(format!("{} gauge response unavailable", agency(self.id)))
    }

    pub(super) fn decode(self, raw: &str) -> Result<Readings, FeedError> {
        match self.id.split_once('-') {
            Some(("AU", id)) => serde_json::from_str(raw).map(|doc| self.wmip(id, doc)),
            Some(("CA", id)) => serde_json::from_str(raw).map(|doc| self.canada(id, doc)),
            Some(("CH", id)) => return self.swiss_means(id, raw),
            Some(("CZ", id)) => serde_json::from_str(raw).map(|doc| self.chmi(id, doc)),
            Some(("DE", _)) => serde_json::from_str(raw).map(|doc| self.germany_recording(doc)),
            Some(("FR", id)) => serde_json::from_str(raw).map(|doc| self.france(id, doc)),
            Some(("IE", _)) => return self.ireland(raw),
            Some(("NL", id)) => serde_json::from_str(raw).map(|doc| self.rws(id, doc)),
            Some(("NZ", _)) => return self.hbrc_archive(raw),
            Some(("SE", id)) => serde_json::from_str(raw).map(|doc| self.sweden(id, doc)),
            Some(("UK", id)) => serde_json::from_str(raw).map(|doc| self.england(id, doc)),
            _ => serde_json::from_str(raw).map(|doc| self.usgs(doc)),
        }
        .map_err(|err| self.invalid(err))
    }

    fn usgs(self, doc: Collection<Us>) -> Readings {
        let site = format!("USGS-{}", self.id);
        let code = height_code(self.id);
        let (mut flow, mut height) = (Methods::default(), Methods::default());
        for feature in doc.features {
            let p = feature.properties;
            if p.monitoring_location_id != site {
                continue;
            }
            let series = match (p.parameter_code.as_str(), p.unit_of_measure.as_str()) {
                ("00060", "ft^3/s") => &mut flow,
                (param, "ft") if param == code => &mut height,
                _ => continue,
            };
            if let Some(value) = p.value.and_then(|s| s.parse().ok())
                && let Some(mut sample) = self.sample(&p.time, value)
            {
                sample.provisional = p.approval_status.as_deref() != Some("Approved");
                series.add(p.time_series_id, sample);
            }
        }
        Readings {
            flow: flow.best(),
            height: height.best(),
        }
    }

    fn canada(self, id: &str, doc: Collection<Ca>) -> Readings {
        let mut data = Readings::default();
        for feature in doc.features {
            let p = feature.properties;
            if p.station_number == id {
                data.flow
                    .extend(p.discharge.and_then(|v| self.sample(&p.datetime, v)));
                data.height
                    .extend(p.level.and_then(|v| self.sample(&p.datetime, v)));
            }
        }
        chronological(&mut data.flow);
        chronological(&mut data.height);
        data
    }

    fn germany_recording(self, doc: DeRecording) -> Readings {
        Readings {
            flow: self.wsv_rows(doc.q, "Q"),
            height: self.wsv_rows(doc.w, "W"),
        }
    }

    pub(super) fn wsv(self, raw: &str, channel: &str) -> Result<Vec<RiverSample>, FeedError> {
        let rows = serde_json::from_str(raw).map_err(|err| self.invalid(err))?;
        Ok(self.wsv_rows(rows, channel))
    }

    fn wsv_rows(self, rows: Vec<De>, channel: &str) -> Vec<RiverSample> {
        let divisor = if channel == "W" { 100.0 } else { 1.0 }; // cm to m
        let mut samples: Vec<_> = rows
            .into_iter()
            .filter_map(|row| self.sample(&row.timestamp, row.value? / divisor))
            .collect();
        chronological(&mut samples);
        samples
    }

    fn france(self, id: &str, doc: Hub) -> Readings {
        let mut data = Readings::default();
        for row in doc.data {
            // Qualification 12 means doubtful. H is mm, Q is L/s.
            if row.code_station != id || row.code_qualification_obs == Some(12) {
                continue;
            }
            let series = match row.grandeur_hydro.as_str() {
                "H" => &mut data.height,
                "Q" => &mut data.flow,
                _ => continue,
            };
            series.extend(
                row.resultat_obs
                    .and_then(|value| self.sample(&row.date_obs, value / 1000.0)),
            );
        }
        chronological(&mut data.flow);
        chronological(&mut data.height);
        data
    }

    fn england(self, id: &str, doc: Ea) -> Readings {
        let (mut flow, mut height) = (Methods::default(), Methods::default());
        for row in doc.items {
            let Some(key) = row
                .measure
                .rsplit('/')
                .next()
                .and_then(|s| s.strip_prefix(id))
            else {
                continue;
            };
            let Some((level, divisor)) = ea_channel(self.id, key) else {
                continue;
            };
            let Some(value) = row.value.as_f64() else {
                continue;
            };
            if let Some(sample) = self.sample(&row.time, value / divisor) {
                let series = if level { &mut height } else { &mut flow };
                series.add(row.measure, sample);
            }
        }
        Readings {
            flow: flow.best(),
            height: height.best(),
        }
    }
}

pub(super) fn chronological(series: &mut Vec<RiverSample>) {
    series.sort_by_key(|s| s.time);
    series.dedup_by_key(|s| s.time);
}

fn ea_channel(id: &str, key: &str) -> Option<(bool, f64)> {
    // The EA also publishes rainfall, downstream, daily and other measurements
    // under the same station. Only use the documented quarter-hour channels.
    match key {
        "-level-stage-i-15_min-mASD" | "-level-stage-i-15_min-m" => Some((true, 1.0)),
        "-flow--Mean-15_min-m3_s" if super::mean_flow(id) => Some((false, 1.0)),
        _ if super::mean_flow(id) => None,
        "-flow--i-15_min-m3_s" | "-flow-logged-i-15_min-m3_s" => Some((false, 1.0)),
        "-flow--i-15_min-Ml_d" => Some((false, 86.4)), // 1 ML/day = 1000 m³ / 86400 s
        _ => None,
    }
}

#[derive(Deserialize)]
struct Collection<T> {
    features: Vec<Feature<T>>,
}

#[derive(Deserialize)]
struct Feature<T> {
    properties: T,
}

#[derive(Deserialize)]
struct Us {
    time_series_id: String,
    monitoring_location_id: String,
    parameter_code: String,
    time: String,
    value: Option<String>,
    unit_of_measure: String,
    approval_status: Option<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
struct Ca {
    station_number: String,
    datetime: String,
    level: Option<f64>,
    discharge: Option<f64>,
}

#[derive(Deserialize)]
struct De {
    timestamp: String,
    value: Option<f64>,
}

#[derive(Deserialize)]
#[serde(rename_all = "UPPERCASE")]
struct DeRecording {
    #[serde(default)]
    q: Vec<De>,
    w: Vec<De>,
}

#[derive(Deserialize)]
struct Hub {
    data: Vec<Fr>,
}

#[derive(Deserialize)]
struct Fr {
    code_station: String,
    grandeur_hydro: String,
    date_obs: String,
    resultat_obs: Option<f64>,
    code_qualification_obs: Option<u8>,
}

#[derive(Deserialize)]
struct Ea {
    items: Vec<Uk>,
}

#[derive(Deserialize)]
struct Uk {
    measure: String,
    #[serde(rename = "dateTime")]
    time: String,
    // Some measures contain arrays of ambiguous readings.
    value: serde_json::Value,
}
