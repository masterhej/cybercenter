//! Permanent Norwegian gauges at their own chart datum.
//! Stationdata, unlike locationdata, needs no positional interpolation.
use super::*;
use roxmltree::Node;

const ENDPOINT: &str = "https://vannstand.kartverket.no/tideapi.php";
const DATUM: CoastalDatum = CoastalDatum::Chart;

pub(super) fn fetch(agent: &ureq::Agent, id: &str) -> Result<Acquired, FeedError> {
    let step = DATUM.interval_secs();
    let end = now() / step * step;
    let url = request(ENDPOINT, id, end)?;
    let (body, _, _) = get(agent, &url, LIMIT)?;
    let report = normalize(&body, id, end)?;
    Ok(complete(
        report,
        "Kartverket / Norwegian Mapping Authority, Hydrographic Service",
    ))
}

fn request(endpoint: &str, id: &str, end: u64) -> Result<String, FeedError> {
    let code = id
        .strip_prefix("NO-")
        .filter(|_| {
            crate::coastal_view::PLACES
                .iter()
                .any(|place| place.id == id)
        })
        .ok_or_else(|| FeedError::new("Unknown Kartverket tide station"))?;
    let date = |seconds| {
        DateTime::from_timestamp(seconds as i64, 0)
            .map_or_else(String::new, |t| t.format("%Y-%m-%dT%H:%M").to_string())
    };
    Ok(format!(
        "{endpoint}?tide_request=stationdata&stationcode={code}&fromtime={}&totime={}&datatype=all&refcode=cd&interval=10&dst=0&tzone=0&lang=en",
        date(end.saturating_sub(WINDOW)),
        date(end.saturating_add(FORECAST)),
    ))
}

fn series<'a>(location: Node<'a, 'a>, kind: &str) -> Result<Node<'a, 'a>, FeedError> {
    location
        .children()
        .find(|n| n.has_tag_name("data") && n.attribute("type") == Some(kind))
        .filter(|n| n.attribute("unit") == Some("cm") && n.attribute("reflevelcode") == Some("CD"))
        .ok_or_else(|| {
            FeedError::new("Expected Kartverket observations and tide predictions in cm CD")
        })
}

fn sample(row: Node<'_, '_>, flag: &str, start: u64, end: u64) -> Option<(u64, f64)> {
    // Some 'observation' series include tide predictions in missing slots.
    if !row.has_tag_name("waterlevel") || row.attribute("flag") != Some(flag) {
        return None;
    }
    let time = DateTime::parse_from_rfc3339(row.attribute("time")?)
        .ok()?
        .timestamp()
        .try_into()
        .ok()?;
    let metres = row.attribute("value")?.parse::<f64>().ok()? / 100.0;
    ((start..=end).contains(&time)
        && time % DATUM.interval_secs() == 0
        && metres.is_finite()
        && metres.abs() <= 100.0)
        .then_some((time, metres))
}

fn normalize(xml: &str, id: &str, end: u64) -> Result<CoastalReport, FeedError> {
    let doc = roxmltree::Document::parse_with_options(
        xml,
        roxmltree::ParsingOptions {
            allow_dtd: false,
            nodes_limit: 3000,
            ..Default::default()
        },
    )
    .map_err(|_| FeedError::new("Invalid Kartverket tide data"))?;
    let location = doc
        .descendants()
        .find(|n| {
            n.has_tag_name("location") && n.parent().is_some_and(|p| p.has_tag_name("stationdata"))
        })
        .filter(|n| n.attribute("code") == id.strip_prefix("NO-"))
        .ok_or_else(|| FeedError::new("Kartverket station ID did not match"))?;
    let start = end.saturating_sub(WINDOW);
    let obs = series(location, "observation")?
        .children()
        .filter_map(|r| sample(r, "obs", start, end).map(|(t, v)| (t, (v, true))))
        .collect();
    let pred = series(location, "prediction")?
        .children()
        .filter_map(|r| sample(r, "pre", start, end.saturating_add(FORECAST)))
        .collect();
    let name = sanitize(location.attribute("name").unwrap_or("Kartverket"));
    assemble(format!("{name} / {id}"), DATUM, start, end, obs, pred)
}

#[cfg(test)]
mod tests {
    use super::*;

    const DATA: &str = r#"<tide><stationdata><location code="BGO" name="Bergen">
      <data type="observation" unit="cm" reflevelcode="CD">
        <waterlevel value="132.5" time="2026-12-21T08:50:00+01:00" flag="obs"/>
        <waterlevel value="61.0" time="2026-12-21T08:00:00+00:00" flag="pre"/>
        <waterlevel value="2.5" time="2026-12-21T08:10:00+00:00" flag="obs"/>
      </data>
      <data type="prediction" unit="cm" reflevelcode="CD">
        <waterlevel value="133.0" time="2026-12-21T07:50:00Z" flag="pre"/>
        <waterlevel value="61.0" time="2026-12-21T08:00:00Z" flag="pre"/>
        <waterlevel value="199.0" time="2026-12-21T20:00:00Z" flag="pre"/>
      </data></location></stationdata></tide>"#;

    #[test]
    fn chart_datum_predictions_are_never_used_as_readings() {
        let end = 1_797_840_000;
        let id = "NO-BGO";
        let url = request(ENDPOINT, id, end).unwrap();
        assert!(url.contains("stationcode=BGO&fromtime=2026-12-20T08:00&totime=2026-12-21T20:00"));
        assert!(url.contains("refcode=cd&interval=10&dst=0&tzone=0"));
        assert!(request(ENDPOINT, "NO-BGO,TRD", end).is_err());
        assert!(request(ENDPOINT, "NO-XYZ", end).is_err());
        let report = normalize(DATA, id, end).unwrap();
        assert_eq!(report.station, "Bergen / NO-BGO");
        assert_eq!(report.datum, DATUM);
        assert_eq!(report.samples.len(), 217);
        assert_eq!(report.samples[143].observed, Some(1.325));
        assert_eq!(report.samples[144].observed, None);
        assert_eq!(report.samples[144].predicted, Some(0.61));
        assert_eq!(report.samples[145].observed, None);
        assert_eq!(report.samples[216].predicted, Some(1.99));
        assert!(normalize(DATA, "NO-TRD", end).is_err());
        assert!(normalize(&DATA.replace("CD", "MSL"), id, end).is_err());
        assert!(normalize(&DATA.replace("cm", "m"), id, end).is_err());
    }
}
