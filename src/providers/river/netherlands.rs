//! DDAPI can return predictions alongside measurements and the same gauge
//! referenced to different vertical datums. Follow one method per channel.
use super::{
    FeedError, RWS_FLOW, Window,
    decoders::{Readings, chronological},
    fetch_pair, query_date, timestamp,
};
use crate::model::RiverSample;
use crate::providers::post;
use serde::Deserialize;

const URL: &str = "https://ddapi20-waterwebservices.rijkswaterstaat.nl/ONLINEWAARNEMINGENSERVICES/OphalenWaarnemingen";

pub(super) fn flow_method(id: &str) -> Option<&'static str> {
    RWS_FLOW.iter().find(|row| row.0 == id).map(|row| row.1)
}

impl Window<'_> {
    pub(super) fn netherlands(
        self,
        agent: &ureq::Agent,
        id: &str,
    ) -> Result<(Readings, Option<u64>), FeedError> {
        let date = |time| query_date(time).replace('Z', ".000+00:00");
        let station = id.replace('_', ".");
        let channel = |key| {
            let body = serde_json::json!({
                "Locatie": {"Code": station},
                "AquoPlusWaarnemingMetadata": {"AquoMetadata": {
                    "Compartiment": {"Code": "OW"}, "Grootheid": {"Code": key}
                }},
                "Periode": {"Begindatumtijd": date(self.start), "Einddatumtijd": date(self.end)}
            })
            .to_string();
            let (raw, _, _) = post(agent, URL, "application/json", body.as_str(), 512 * 1024)?;
            self.decode(&raw)
        };
        if flow_method(self.id).is_none() {
            return Ok((channel("WATHTE")?, None));
        }
        let pair = fetch_pair(|| channel("WATHTE"), || channel("Q"))?;
        Ok((
            Readings {
                height: pair.left.unwrap_or_default().height,
                flow: pair.right.unwrap_or_default().flow,
            },
            pair.retry_after,
        ))
    }

    pub(super) fn rws(self, id: &str, doc: Response) -> Readings {
        let mut data = Readings::default();
        if !doc.succesvol {
            return data;
        }
        let station = id.replace('_', ".");
        for row in doc.waarnemingen_lijst {
            if row.locatie.code != station {
                continue;
            }
            let Some((series, divisor)) = row.aquo_metadata.channel(self.id, &mut data) else {
                continue;
            };
            if !series.is_empty() {
                continue;
            }
            series.extend(
                row.metingen_lijst
                    .into_iter()
                    .filter_map(|p| p.sample(self, divisor)),
            );
            chronological(series);
        }
        data
    }
}

#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
pub(super) struct Response {
    succesvol: bool,
    waarnemingen_lijst: Vec<Series>,
}

#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct Series {
    locatie: Code,
    aquo_metadata: Metadata,
    metingen_lijst: Vec<Point>,
}

#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct Metadata {
    proces_type: String,
    compartiment: Code,
    eenheid: Code,
    grootheid: Code,
    hoedanigheid: Code,
    waarde_bepalings_methode: Code,
}

impl Metadata {
    fn channel<'a>(
        &self,
        id: &str,
        data: &'a mut Readings,
    ) -> Option<(&'a mut Vec<RiverSample>, f64)> {
        if self.proces_type != "meting" || self.compartiment.code != "OW" {
            return None;
        }
        match (
            self.grootheid.code.as_str(),
            self.eenheid.code.as_str(),
            self.hoedanigheid.code.as_str(),
            self.waarde_bepalings_methode.code.as_str(),
        ) {
            ("WATHTE", "cm", "NAP", "other:F007" | "other:F155") => Some((&mut data.height, 100.0)),
            ("Q", "m3/s", "NVT", method) if Some(method) == flow_method(id) => {
                Some((&mut data.flow, 1.0))
            }
            _ => None,
        }
    }
}

#[derive(Deserialize)]
struct Code {
    #[serde(rename = "Code")]
    code: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct Point {
    tijdstip: String,
    meetwaarde: Measurement,
    waarneming_metadata: Quality,
}

impl Point {
    fn sample(self, window: Window<'_>, divisor: f64) -> Option<RiverSample> {
        let quality = self.waarneming_metadata;
        let value = self.meetwaarde.value?;
        if quality.kwaliteitswaardecode != "00"
            || quality.bemonsteringshoogte != "0"
            || value.abs() >= 99_999_999.0
        {
            return None;
        }
        window.at(timestamp(&self.tijdstip)?, value / divisor)
    }
}

#[derive(Deserialize)]
struct Measurement {
    #[serde(rename = "Waarde_Numeriek")]
    value: Option<f64>,
}

#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct Quality {
    kwaliteitswaardecode: String,
    bemonsteringshoogte: String,
}
