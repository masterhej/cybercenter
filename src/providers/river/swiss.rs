//! The FOEN data_live product retains only 12 hours. Request one consistent
//! 24-hour series of published 10-minute means instead. Each timestamp is
//! the start of the interval. W is metres above sea level.
use super::{
    FeedError, Window,
    decoders::{Readings, chronological},
    query_date, timestamp,
};
use crate::providers::post;
use serde::Deserialize;

const URL: &str = "https://data.bafu.admin.ch/api";
const QUERY: &str = r#"query River($station: String!, $start: AWSDateTime!, $end: AWSDateTime!) {
  water { observations { data_10min_mean(where: {
    station: {no: {_eq: $station}}, parameterName: {_in: ["W", "Q"]},
    timestamp: {_gte: $start, _lt: $end}
  }) { station { no } parameterName unitSymbol timestamp value } } }
}"#;

impl Window<'_> {
    pub(super) fn foen(
        self,
        agent: &ureq::Agent,
        id: &str,
    ) -> Result<(Readings, Option<u64>), FeedError> {
        let body = serde_json::json!({
            "query": QUERY,
            "variables": {"station": id, "start": query_date(self.start), "end": query_date(self.end)}
        }).to_string();
        let (raw, _, retry) = post(agent, URL, "application/json", body.as_str(), 512 * 1024)?;
        Ok((self.swiss_means(id, &raw)?, retry))
    }

    pub(super) fn swiss_means(self, id: &str, raw: &str) -> Result<Readings, FeedError> {
        let unavailable = || FeedError::new("FOEN ten-minute means unavailable");
        let doc: Response = serde_json::from_str(raw).map_err(|_| unavailable())?;
        if !doc.errors.is_empty() {
            return Err(unavailable());
        }
        let mut readings = Readings::default();
        for row in doc.data.water.observations.data_10min_mean {
            if row.station.no != id {
                continue;
            }
            let series = match (row.parameter_name.as_str(), row.unit_symbol.as_str()) {
                ("W", "m ü.M.") => &mut readings.height,
                ("Q", "m3/s" | "m³/s") => &mut readings.flow,
                _ => continue,
            };
            if let (Some(t), Some(v)) = (timestamp(&row.timestamp), row.value)
                && t < self.end
            {
                series.extend(self.at(t, v));
            }
        }
        chronological(&mut readings.height);
        chronological(&mut readings.flow);
        Ok(readings)
    }
}

#[derive(Deserialize)]
struct Response {
    data: Data,
    #[serde(default)]
    errors: Vec<serde::de::IgnoredAny>,
}

#[derive(Deserialize)]
struct Data {
    water: Water,
}

#[derive(Deserialize)]
struct Water {
    observations: Observations,
}

#[derive(Deserialize)]
struct Observations {
    data_10min_mean: Vec<Record>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Record {
    station: Station,
    parameter_name: String,
    unit_symbol: String,
    timestamp: String,
    value: Option<f64>,
}

#[derive(Deserialize)]
struct Station {
    no: String,
}
