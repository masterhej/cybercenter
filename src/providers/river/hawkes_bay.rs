//! HBRC's Hilltop server uses literal site names. Request WaterML 2.0
//! because it includes the clock offset on every measurement.
use super::{
    FeedError, HBRC, Window,
    decoders::{Readings, chronological},
    encoded, fetch_pair, get, timestamp,
};
use crate::model::RiverSample;
use roxmltree::{Document, Node};
use serde::Deserialize;

const URL: &str = "https://data.hbrc.govt.nz/Envirodata/EMAR.hts?service=Hilltop&request=GetData";
const XLINK: &str = "http://www.w3.org/1999/xlink";
const WML: &str = "http://www.opengis.net/waterml/2.0";

#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct Recording {
    stage: String,
    flow: Option<String>,
}

fn unavailable() -> FeedError {
    FeedError::new("HBRC gauge response unavailable")
}

fn station(id: &str) -> Result<(&'static str, bool), FeedError> {
    HBRC.iter()
        .find(|(key, _, _)| *key == id)
        .map(|&(_, name, flow)| (name, flow))
        .ok_or_else(unavailable)
}

impl Window<'_> {
    pub(super) fn hawkes_bay(
        self,
        agent: &ureq::Agent,
    ) -> Result<(Readings, Option<u64>), FeedError> {
        let (name, rated) = station(self.id)?;
        let channel = |key| {
            let site = encoded(name);
            let url = format!(
                "{URL}&Site={site}&Measurement={key}%5BWater%20Level%5D&TimeInterval=P1D&Format=WML2"
            );
            let (body, _, _) = get(agent, &url, 512 * 1024)?;
            self.waterml(&body, name, key)
        };
        if !rated {
            let data = Readings {
                height: channel("Stage")?,
                ..Default::default()
            };
            return Ok((data, None));
        }
        let pair = fetch_pair(|| channel("Stage"), || channel("Flow"))?;
        Ok((
            Readings {
                height: pair.left.unwrap_or_default(),
                flow: pair.right.unwrap_or_default(),
            },
            pair.retry_after,
        ))
    }

    pub(super) fn hbrc_archive(self, body: &str) -> Result<Readings, FeedError> {
        let (name, rated) = station(self.id)?;
        let doc: Recording = serde_json::from_str(body).map_err(|_| unavailable())?;
        let flow = match (rated, doc.flow) {
            (true, Some(xml)) => self.waterml(&xml, name, "Flow")?,
            (false, None) => vec![],
            _ => return Err(unavailable()),
        };
        Ok(Readings {
            height: self.waterml(&doc.stage, name, "Stage")?,
            flow,
        })
    }

    fn waterml(self, xml: &str, name: &str, channel: &str) -> Result<Vec<RiverSample>, FeedError> {
        let doc = Document::parse(xml).map_err(|_| unavailable())?;
        let obs = observation(&doc, name, channel).ok_or_else(unavailable)?;
        let mut values: Vec<_> = obs
            .descendants()
            .filter(|n| n.has_tag_name((WML, "MeasurementTVP")))
            .filter_map(|n| {
                let time = timestamp(
                    n.children()
                        .find(|c| c.has_tag_name((WML, "time")))?
                        .text()?,
                )?;
                let value = n
                    .children()
                    .find(|c| c.has_tag_name((WML, "value")))?
                    .text()?;
                // Source mm and L/s to metres and cubic metres per second.
                self.at(time, value.parse::<f64>().ok()? / 1000.0)
            })
            .collect();
        chronological(&mut values);
        Ok(values)
    }
}

fn observation<'a>(doc: &'a Document<'_>, name: &str, channel: &str) -> Option<Node<'a, 'a>> {
    let provider = doc.descendants().find(|n| n.has_tag_name("name"))?.text()?;
    let obs = doc
        .descendants()
        .find(|n| n.has_tag_name("OM_Observation"))?;
    let title = |tag: &str| {
        obs.children()
            .find(|n| n.has_tag_name(tag))?
            .attribute((XLINK, "title"))
    };
    let unit = obs
        .descendants()
        .find(|n| n.has_tag_name((WML, "uom")))?
        .attribute("code")?;
    (provider == "HBRC"
        && title("featureOfInterest")? == name
        && title("procedure")? == "Water Level"
        && title("observedProperty")? == channel
        && matches!((channel, unit), ("Stage", "mm") | ("Flow", "l/s")))
    .then_some(obs)
}
