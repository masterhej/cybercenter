//! Modeled air quality from Open-Meteo / CAMS ENSEMBLE (delegated to worlddata-sources).
use super::{Acquired, FeedError, acquired, get, snapshot};
use crate::config::City;
use std::sync::Arc;
use worlddata_model::GeoCity;
use worlddata_sources::{SourceError, SourcePayload, providers::air as wd};

pub(super) const MAX_CITIES: usize = wd::MAX_CITIES;

fn to_geo(cities: &[City]) -> Vec<GeoCity> {
    cities
        .iter()
        .map(|c| GeoCity {
            name: c.name.clone(),
            lat: c.lat,
            lon: c.lon,
        })
        .collect()
}

fn to_feed_error(err: SourceError) -> FeedError {
    FeedError {
        message: err.message,
        retry_after: err.retry_after,
    }
}

pub(super) fn fetch(agent: &ureq::Agent, cities: &[City]) -> Result<Acquired, FeedError> {
    let geo = to_geo(cities);
    let data = wd::fetch_with(&geo, |url| {
        get(agent, url, 128 * 1024)
            .map(|(body, _, _)| (body, None))
            .map_err(|err| SourceError {
                message: err.message,
                retry_after: err.retry_after,
            })
    })
    .map_err(to_feed_error)?;
    let SourcePayload::AirQuality(air) = data.payload else {
        return Err(FeedError::new("Unexpected air quality payload"));
    };
    let mut snap = snapshot(data.source_key, data.source_label, data.observed_unix);
    snap.lines = data.lines;
    snap.air = Some(Arc::new(air));
    Ok(acquired(snap).respecting_retry_after(data.retry_after))
}

#[cfg(test)]
fn normalize(raw: &str, cities: &[City]) -> Result<Vec<crate::model::AirCity>, FeedError> {
    wd::normalize(raw, &to_geo(cities)).map_err(to_feed_error)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cities() -> Vec<City> {
        vec![
            City {
                name: "First".into(),
                lat: 0.0,
                lon: 0.0,
            },
            City {
                name: "Second".into(),
                lat: 1.0,
                lon: 1.0,
            },
        ]
    }

    #[test]
    fn location_indexes_and_unavailable_measurements_are_preserved() {
        let raw = r#"[
            {"location_id":1,"current":{"time":1800000000,"us_aqi":0,"pm2_5":-7,"pm10":2.4}},
            {"current":{"time":1800000000,"us_aqi":31,"pm2_5":8.2,"pm10":null},
             "hourly":{"time":[1800003600,1800000000],"us_aqi":[null,33],"pm2_5":[7]}}
        ]"#;
        let rows = normalize(raw, &cities()).unwrap();
        assert_eq!(rows[0].name, "First");
        assert_eq!(rows[0].current.unwrap().us_aqi, Some(31));
        assert_eq!(rows[0].hourly[0].us_aqi, Some(33));
        assert_eq!(rows[0].hourly[1].us_aqi, None);
        assert_eq!(rows[0].hourly[1].pm25, Some(7.0));
        assert_eq!(rows[1].current.unwrap().us_aqi, Some(0));
        assert_eq!(rows[1].current.unwrap().pm25, None);
    }

    #[test]
    fn mismatched_location_counts_and_duplicate_ids_are_rejected() {
        assert!(normalize(r#"{"current":{"time":1800000000,"us_aqi":22}}"#, &cities()).is_err());
        assert!(normalize(r#"[{"current":{"time":1800000000,"us_aqi":22}},{"location_id":0,"current":{"time":1800000000,"us_aqi":12}}]"#,&cities()).is_err());
    }
}
