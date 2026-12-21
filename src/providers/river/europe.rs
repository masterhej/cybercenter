//! Station-specific data from SMHI, the Irish OPW and the Czech CHMI.
use super::{
    FeedError, Window,
    decoders::{Readings, chronological},
    fetch_pair, get,
};
use serde::Deserialize;
use sgp4::chrono::{DateTime, NaiveDateTime};

const CHMI: &str = "https://opendata.chmi.cz/hydrology";

impl Window<'_> {
    pub(super) fn sweden(self, id: &str, doc: Sweden) -> Readings {
        let mut data = Readings::default();
        if doc.station.key != id
            || doc.station.owner != "SMHI"
            || doc.parameter.key != "2"
            || doc.parameter.unit != "m³/s"
        {
            return data;
        }
        // latest-day can start earlier than 24 hours ago. Times are Unix ms.
        data.flow = doc
            .value
            .into_iter()
            .filter(|v| v.quality == "O")
            .filter_map(|v| self.at(v.date / 1000, v.value?))
            .collect();
        chronological(&mut data.flow);
        data
    }

    pub(super) fn ireland(self, csv: &str) -> Result<Readings, FeedError> {
        // The station and sensor appear only in the request URL. For
        // sensor 0001 the second column is always the primary gauge.
        let mut lines = csv.lines();
        if !matches!(
            lines.next(),
            Some("datetime,value" | "datetime,value,backup_value")
        ) {
            return Err(FeedError::new("OPW gauge response unavailable"));
        }
        let mut data = Readings::default();
        for line in lines {
            let mut fields = line.split(',');
            let Some(stamp) = fields.next().and_then(opw_time) else {
                continue;
            };
            if let Some(v) = fields.next().and_then(|value| value.parse().ok()) {
                data.height.extend(self.at(stamp, v));
            }
        }
        chronological(&mut data.height);
        Ok(data)
    }

    // CHMI moves complete UTC days to recent/. Around rollover one file may
    // still be missing. Keep any valid observations from the other file.
    pub(super) fn czechia(
        self,
        agent: &ureq::Agent,
        id: &str,
    ) -> Result<(Readings, Option<u64>), FeedError> {
        let day = DateTime::from_timestamp(self.start as i64, 0)
            .ok_or_else(|| FeedError::new("Invalid CHMI query day"))?;
        let suffix = format!("0-203-1-{id}.json");
        let download = |path: &str| {
            let (raw, _, _) = get(agent, &format!("{CHMI}/{path}{suffix}"), 512 * 1024)?;
            self.decode(&raw)
        };
        let pair = fetch_pair(
            || download("now/data/"),
            || download(&format!("recent/data/{}_", day.format("%Y%m%d"))),
        )?;
        let mut data = pair.left.unwrap_or_default();
        if let Some(earlier) = pair.right {
            data.flow.extend(earlier.flow);
            data.height.extend(earlier.height);
        }
        chronological(&mut data.flow);
        chronological(&mut data.height);
        Ok((data, pair.retry_after))
    }

    pub(super) fn chmi(self, id: &str, doc: Czech) -> Readings {
        let key = format!("0-203-1-{id}");
        let mut data = Readings::default();
        let Some(site) = doc.sites.into_iter().find(|s| s.id == key) else {
            return data;
        };
        for channel in site.series {
            // H_F and Q_F are model forecasts in the same files. Skip them
            // and samples marked as affected (e.g. ice).
            let (series, divisor) = match (channel.code.as_str(), channel.unit.as_str()) {
                ("H", "CM") => (&mut data.height, 100.0),
                ("Q", "M3_S") => (&mut data.flow, 1.0),
                _ => continue,
            };
            series.extend(
                channel
                    .points
                    .into_iter()
                    .filter(|p| p.affected == Some(0))
                    .filter_map(|p| self.at(super::timestamp(&p.dt)?, p.value? / divisor)),
            );
        }
        chronological(&mut data.flow);
        chronological(&mut data.height);
        data
    }
}

// OPW uses UTC throughout the year, including Irish summer time.
fn opw_time(text: &str) -> Option<u64> {
    let utc = NaiveDateTime::parse_from_str(text, "%Y-%m-%d %H:%M").ok()?;
    u64::try_from(utc.and_utc().timestamp()).ok()
}

#[derive(Deserialize)]
pub(super) struct Sweden {
    station: SeStation,
    parameter: SeParameter,
    value: Vec<SeValue>,
}

#[derive(Deserialize)]
struct SeStation {
    key: String,
    owner: String,
}

#[derive(Deserialize)]
struct SeParameter {
    key: String,
    unit: String,
}

#[derive(Deserialize)]
struct SeValue {
    date: u64,
    value: Option<f64>,
    quality: String,
}

#[derive(Deserialize)]
pub(super) struct Czech {
    #[serde(rename = "objList")]
    sites: Vec<CzStation>,
}

#[derive(Deserialize)]
struct CzStation {
    #[serde(rename = "objID")]
    id: String,
    #[serde(rename = "tsList")]
    series: Vec<CzSeries>,
}

#[derive(Deserialize)]
struct CzSeries {
    #[serde(rename = "tsConID")]
    code: String,
    unit: String,
    #[serde(rename = "tsData")]
    points: Vec<CzValue>,
}

#[derive(Deserialize)]
struct CzValue {
    dt: String,
    value: Option<f64>,
    affected: Option<u8>,
}
