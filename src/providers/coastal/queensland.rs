//! Queensland Government Coastal Data System. The seven-day product reports
//! contemporaneous tides and levels, with no future prediction window.
use super::*;

const RESOURCE: &str = "7afe7233-fae0-4024-bc98-3a72f05675bd";
const ENDPOINT: &str = "https://www.data.qld.gov.au/api/3/action/datastore_search";
const DATUM: CoastalDatum = CoastalDatum::Lat;

pub(super) fn fetch(agent: &ureq::Agent, station: &str) -> Result<Acquired, FeedError> {
    let place = crate::coastal_view::PLACES
        .iter()
        .find(|p| p.id == station)
        .ok_or_else(|| FeedError::new("Unknown Queensland tide station"))?;
    let code = station
        .strip_prefix("AU-")
        .ok_or_else(|| FeedError::new("Invalid Queensland station"))?;
    let (json, _, _) = get(agent, &url(code), LIMIT)?;
    let report = normalize(&json, code, place.name, now())?;
    Ok(complete(
        report,
        "Queensland Government / Coastal Data System",
    ))
}

fn url(code: &str) -> String {
    // Only the selected site. 180 ten-minute slots allow for reporting delay.
    format!(
        "{ENDPOINT}?resource_id={RESOURCE}&filters=%7B%22Site%22%3A%22{code}%22%7D&sort=Seconds%20desc&limit=180"
    )
}

#[derive(Deserialize)]
struct Response {
    success: bool,
    result: ResultSet,
}

#[derive(Deserialize)]
struct ResultSet {
    resource_id: String,
    records: Vec<Reading>,
}

#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct Reading {
    site: String,
    seconds: String,
    #[serde(rename = "Water Level")]
    level: String,
    prediction: String,
}

fn metres(s: &str) -> Option<f64> {
    let v = s.parse::<f64>().ok()?;
    // Missing readings are reported as -99.000, including during outages.
    (v.is_finite() && v.abs() < 99.).then_some(v)
}

fn data_time(r: &Reading, now: u64) -> Option<u64> {
    // Seconds is Unix time. The accompanying DateTime column is local AEST.
    let t = r.seconds.parse().ok()?;
    (t <= now && t % DATUM.interval_secs() == 0).then_some(t)
}

fn normalize(json: &str, site: &str, name: &str, now: u64) -> Result<CoastalReport, FeedError> {
    let res: Response =
        serde_json::from_str(json).map_err(|_| FeedError::new("Invalid Queensland tide data"))?;
    if !res.success
        || res.result.resource_id != RESOURCE
        || res.result.records.iter().any(|r| r.site != site)
    {
        return Err(FeedError::new("Queensland tide station did not match"));
    }
    // The publisher posts batches. Anchor the 24h window to the file's most recent slot.
    let end = res
        .result
        .records
        .iter()
        .filter_map(|r| data_time(r, now))
        .max()
        .filter(|&t| now - t < WINDOW)
        .ok_or_else(|| FeedError::new("No recent Queensland tide data"))?;
    let start = end.saturating_sub(WINDOW);
    let mut obs = BTreeMap::new();
    let mut pred = BTreeMap::new();
    for r in res.result.records {
        let Some(t) = data_time(&r, now).filter(|&t| t >= start) else {
            continue;
        };
        if let Some(v) = metres(&r.level) {
            obs.insert(t, (v, true));
        }
        if let Some(v) = metres(&r.prediction) {
            pred.insert(t, v);
        }
    }
    assemble(format!("{name} / AU-{site}"), DATUM, start, end, obs, pred)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn station_filters_epoch_clipping_missing_readings_and_no_forward_extension() {
        let site = "cairns";
        let url = url(site);
        assert!(url.contains("%22Site%22%3A%22cairns%22"));
        let body = serde_json::json!({
            "success": true, "result": {"resource_id":RESOURCE, "records":[
                {"Site":site,"Seconds":"1797840600","Water Level":"2","Prediction":"3"},
                {"Site":site,"Seconds":"1797840000","Water Level":"-99.000","Prediction":"1.84"},
                {"Site":site,"Seconds":"1797839900","Water Level":"3.00","Prediction":"1.0"},
                {"Site":site,"Seconds":"1797839400","Water Level":"2.03","Prediction":"-99.000"},
                {"Site":site,"Seconds":"1797838800","Water Level":"1.01","Prediction":"1.10"}
            ]}
        })
        .to_string();
        let end = 1_797_840_000;
        let report = normalize(&body, site, "Cairns", end + 180).unwrap();
        assert_eq!(report.station, "Cairns / AU-cairns");
        assert_eq!(report.datum, DATUM);
        assert_eq!(report.end, end);
        assert_eq!(report.forecast_from, None);
        assert_eq!(report.samples.len(), 145);
        assert_eq!(report.samples[144].observed, None);
        assert_eq!(report.samples[144].predicted, Some(1.84));
        assert_eq!(report.samples[143].observed, Some(2.03));
        assert_eq!(report.samples[143].predicted, None);
        assert!(normalize(&body, "kubin", "Kubin", end).is_err());
        assert!(normalize(&body, site, "Cairns", end + 2 * WINDOW).is_err());
    }
}
