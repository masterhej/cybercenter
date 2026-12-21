//! Queensland WMIP returns Hydstra point times in station-local AEST. Ask
//! for stage and the agency's rating of that stage to discharge separately.
use super::{
    FeedError, Window,
    decoders::{Readings, chronological},
    fetch_pair, get,
};
use serde::Deserialize;
use sgp4::chrono::{DateTime, NaiveDateTime};

const URL: &str = "https://water-monitoring.information.qld.gov.au/cgi/webservice.exe?";
const AEST: i64 = 36_000;
const FORMAT: &str = "%Y%m%d%H%M%S";

fn local_time(time: u64) -> String {
    DateTime::from_timestamp(time as i64 + AEST, 0)
        .map_or_else(String::new, |d| d.format(FORMAT).to_string())
}

fn utc(time: u64) -> Option<u64> {
    let local = NaiveDateTime::parse_from_str(&time.to_string(), FORMAT).ok()?;
    u64::try_from(local.and_utc().timestamp() - AEST).ok()
}

impl Window<'_> {
    fn wmip_url(self, id: &str, code: &str) -> String {
        // The query is a single percent-encoded JSON value, without a key.
        let body = serde_json::json!({
            "function": "get_ts_traces", "version": "2",
            "params": {
                "site_list": id, "datasource": "AT",
                "varfrom": "100.00", "varto": code,
                "start_time": local_time(self.start),
                "end_time": local_time(self.end),
                "data_type": "point", "interval": "hour", "multiplier": "1"
            }
        });
        format!("{URL}{}", super::encoded(&body.to_string()))
    }

    pub(super) fn queensland(
        self,
        agent: &ureq::Agent,
        id: &str,
    ) -> Result<(Readings, Option<u64>), FeedError> {
        let channel = |code| {
            let (body, _, _) = get(agent, &self.wmip_url(id, code), 512 * 1024)?;
            self.decode(&body)
        };
        let pair = fetch_pair(|| channel("100.00"), || channel("140.00"))?;
        Ok((
            Readings {
                height: pair.left.unwrap_or_default().height,
                flow: pair.right.unwrap_or_default().flow,
            },
            pair.retry_after,
        ))
    }

    pub(super) fn wmip(self, id: &str, doc: Response) -> Readings {
        let mut result = Readings::default();
        if doc.error_num != 0 {
            return result;
        }
        for channel in doc.body.traces {
            if !channel.matches(id) {
                continue;
            }
            let field = channel.varto_details;
            let series = match (field.variable.as_str(), field.units.as_str()) {
                ("100.00", "Metres") => &mut result.height,
                ("140.00", "Cumecs") => &mut result.flow,
                _ => continue,
            };
            // Only use uncoded telemetry (quality 130) as provisional.
            series.extend(
                channel
                    .trace
                    .into_iter()
                    .filter(|p| p.q == 130)
                    .filter_map(|p| self.at(utc(p.t)?, p.v?.parse().ok()?)),
            );
        }
        chronological(&mut result.flow);
        chronological(&mut result.height);
        result
    }
}

#[derive(Deserialize)]
pub(super) struct Response {
    error_num: u32,
    #[serde(rename = "return")]
    body: Body,
}

#[derive(Deserialize)]
struct Body {
    traces: Vec<Trace>,
}

#[derive(Deserialize)]
struct Trace {
    site: String,
    error_num: u32,
    site_details: Site,
    varfrom_details: Variable,
    varto_details: Variable,
    trace: Vec<Point>,
}

impl Trace {
    fn matches(&self, id: &str) -> bool {
        self.error_num == 0
            && self.site == id
            && self.site_details.timezone == "10.0"
            && self.varfrom_details.variable == "100.00"
            && self.varfrom_details.units == "Metres"
    }
}

#[derive(Deserialize)]
struct Site {
    timezone: String,
}

#[derive(Deserialize)]
struct Variable {
    variable: String,
    units: String,
}

#[derive(Deserialize)]
struct Point {
    t: u64,
    q: u32,
    v: Option<String>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn request_uses_aest_and_a_rated_point_series() {
        let utc = super::super::timestamp("2026-12-21T00:00:00Z").unwrap();
        let url = Window::ending("AU-143001C", utc).wmip_url("143001C", "140.00");
        for term in [
            "site_list%22%3A%22143001C",
            "data_type%22%3A%22point",
            "varfrom%22%3A%22100.00",
            "varto%22%3A%22140.00",
            "start_time%22%3A%2220261220100000",
            "end_time%22%3A%2220261221100000",
        ] {
            assert!(url.contains(term));
        }
    }

    #[test]
    fn reject_unverified_timezones_and_unknown_flags() {
        let window = Window::ending(
            "AU-143001C",
            super::super::timestamp("2026-12-21T00:00:00Z").unwrap(),
        );
        let response = r#"{"error_num":0,"return":{"traces":[{
            "site":"143001C","error_num":0,"site_details":{"timezone":"10.0"},
            "varfrom_details":{"variable":"100.00","units":"Metres"},
            "varto_details":{"variable":"140.00","units":"Cumecs"},
            "trace":[{"v":"8.4608","t":20261220100000,"q":130}]
        }]}}"#;
        assert_eq!(window.decode(response).unwrap().flow[0].time, window.start);
        for (term, replacement) in [
            ("10.0", "11.0"),
            ("130", "255"),
            ("143001C", "143007A"),
            ("Cumecs", "Metres"),
        ] {
            let data = window.decode(&response.replace(term, replacement)).unwrap();
            assert!(data.flow.is_empty() && data.height.is_empty());
        }
    }
}
