//! U.S. Treasury daily par yield curve reference observations (delegated to worlddata-sources).
use super::{Acquired, FeedError, acquired, get, snapshot};
use crate::model::now;
use sgp4::chrono::{DateTime, NaiveDate};
use worlddata_sources::{SourceError, SourcePayload, providers::treasury as wd};

pub(super) fn fetch(agent: &ureq::Agent) -> Result<Acquired, FeedError> {
    let today = DateTime::from_timestamp(now() as i64, 0)
        .ok_or_else(|| FeedError::new("Invalid clock"))?
        .date_naive();
    fetch_from(agent, wd::URL, today)
}

fn to_feed_error(err: SourceError) -> FeedError {
    FeedError {
        message: err.message,
        retry_after: err.retry_after,
    }
}

fn fetch_from(agent: &ureq::Agent, base: &str, today: NaiveDate) -> Result<Acquired, FeedError> {
    let data = wd::fetch_from_with(
        base,
        |url| {
            get(agent, url, 128 * 1024)
                .map(|(body, _, _)| (body, None))
                .map_err(|err| SourceError {
                    message: err.message,
                    retry_after: err.retry_after,
                })
        },
        today,
    )
    .map_err(to_feed_error)?;
    let SourcePayload::Treasury(curve) = data.payload else {
        return Err(FeedError::new("Unexpected Treasury payload"));
    };
    let mut snap = snapshot(data.source_key, data.source_label, data.observed_unix);
    snap.lines = data.lines;
    snap.treasury = Some(std::sync::Arc::new(curve));
    Ok(acquired(snap).respecting_retry_after(data.retry_after))
}

#[cfg(test)]
fn parse(xml: &str, today: NaiveDate) -> Result<Vec<crate::model::TreasuryYield>, FeedError> {
    wd::parse_xml(xml, today).map_err(to_feed_error)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_only_matching_maturities_and_preserves_unknown_values() {
        let xml = r#"<feed xmlns="http://www.w3.org/2005/Atom" xmlns:m="http://schemas.microsoft.com/ado/2007/08/dataservices/metadata" xmlns:d="http://schemas.microsoft.com/ado/2007/08/dataservices">
        <entry><content><m:properties><d:NEW_DATE>2026-12-15T00:00:00</d:NEW_DATE><d:BC_3MONTH>4.32</d:BC_3MONTH><d:BC_2YEAR>4.55</d:BC_2YEAR><d:BC_10YEAR m:null="true">9.99</d:BC_10YEAR><d:BC_30YEARDISPLAY>6.00</d:BC_30YEARDISPLAY></m:properties></content></entry></feed>"#;
        let rows = parse(xml, NaiveDate::from_ymd_opt(2026, 12, 16).unwrap()).unwrap();
        assert_eq!(
            rows[0].basis_points,
            [Some(432), None, None, Some(455), None, None, None]
        );
        assert!(
            parse(
                "<!DOCTYPE feed><feed/>",
                NaiveDate::from_ymd_opt(2026, 12, 16).unwrap()
            )
            .is_err()
        );
    }
    #[test]
    fn month_boundary_looks_back_for_previous_report_not_calendar_yesterday() {
        use crate::providers::tests::accept_deadline;
        use std::{
            io::{BufRead, BufReader, Write},
            net::TcpListener,
            time::Duration,
        };

        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let base = format!("http://{}", listener.local_addr().unwrap());
        let server = std::thread::spawn(move || {
            for (month, date, yield_pct) in [
                ("202701", "2027-01-04", "4.41"),
                ("202612", "2026-12-31", "4.38"),
            ] {
                let mut stream =
                    accept_deadline(listener.try_clone().unwrap()).expect("month request");
                let mut first_line = String::new();
                BufReader::new(&mut stream)
                    .read_line(&mut first_line)
                    .unwrap();
                assert!(first_line.contains(&format!("field_tdr_date_value_month={month}")));
                let body = format!(
                    r#"<feed xmlns="http://www.w3.org/2005/Atom" xmlns:m="http://schemas.microsoft.com/ado/2007/08/dataservices/metadata" xmlns:d="http://schemas.microsoft.com/ado/2007/08/dataservices">
                <entry><content><m:properties><d:NEW_DATE>{date}T00:00:00</d:NEW_DATE><d:BC_10YEAR>{yield_pct}</d:BC_10YEAR></m:properties></content></entry></feed>"#
                );
                write!(
                    stream,
                    "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                    body.len()
                )
                .unwrap();
            }
        });
        let agent = ureq::Agent::config_builder()
            .proxy(None)
            .timeout_global(Some(Duration::from_secs(2)))
            .build()
            .into();
        let result =
            fetch_from(&agent, &base, NaiveDate::from_ymd_opt(2027, 1, 4).unwrap()).unwrap();
        let report = result.snapshot.treasury.unwrap();
        assert_eq!(report.latest.date, "2027-01-04");
        assert_eq!(report.latest.basis_points[5], Some(441));
        assert_eq!(report.prior.as_ref().unwrap().date, "2026-12-31");
        assert_eq!(report.prior.as_ref().unwrap().basis_points[5], Some(438));
        server.join().unwrap();
    }
}
