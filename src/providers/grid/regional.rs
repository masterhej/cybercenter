//! NESO's regional "generationmix" describes forecast consumption, including flows
//! across network boundaries. Regional periods never contain a metered observation.
use super::{
    Acquired, FeedError, FuelRow, GridMix, GridPeriod, GridReport, Intensity, LIMIT, PERIOD,
    Response, Snapshot, acquired, fuel_mix, get, half_hour, intensity, snapshot, stamp,
};
use crate::places::Place;
use serde::Deserialize;
use std::{
    collections::BTreeMap,
    sync::{Arc, OnceLock},
};

const DOCS: &str = "https://carbonintensity.org.uk/";

const fn region(
    id: &'static str,
    name: &'static str,
    area: &'static str,
    aliases: &'static str,
) -> Place {
    Place::new(
        id,
        name,
        area,
        "NESO / 30 min carbon intensity and consumption mix forecasts",
        DOCS,
    )
    .aliases(aliases)
}

// Place indices 1–17 match NESO region IDs. Omit their GB aggregate (#18)
// because the national channel already serves Great Britain.
pub(crate) const PLACES: &[Place] = &[
    Place::new(
        "gb",
        "Great Britain",
        "United Kingdom",
        "NESO / national intensity and generation mix, 48h forecast",
        DOCS,
    )
    .aliases("UK Britain"),
    region(
        "north-scotland",
        "North Scotland",
        "Scotland, GB",
        "Scottish Hydro Electric Power Distribution",
    ),
    region(
        "south-scotland",
        "South Scotland",
        "Scotland, GB",
        "SP Distribution",
    ),
    region(
        "north-west-england",
        "North West England",
        "England, GB",
        "Electricity North West",
    ),
    region(
        "north-east-england",
        "North East England",
        "England, GB",
        "NPG North East",
    ),
    region("yorkshire", "Yorkshire", "England, GB", "NPG Yorkshire"),
    region(
        "north-wales-merseyside",
        "North Wales & Merseyside",
        "Wales and England, GB",
        "SP Manweb",
    ),
    region("south-wales", "South Wales", "Wales, GB", "WPD South Wales"),
    region(
        "west-midlands",
        "West Midlands",
        "England, GB",
        "WPD West Midlands",
    ),
    region(
        "east-midlands",
        "East Midlands",
        "England, GB",
        "WPD East Midlands",
    ),
    region("east-england", "East England", "England, GB", "UKPN East"),
    region(
        "south-west-england",
        "South West England",
        "England, GB",
        "WPD South West",
    ),
    region("south-england", "South England", "England, GB", "SSE South"),
    region("london", "London", "England, GB", "UKPN London"),
    region(
        "south-east-england",
        "South East England",
        "England, GB",
        "UKPN South East",
    ),
    region("england", "England", "Great Britain", "country"),
    region("scotland", "Scotland", "Great Britain", "country"),
    region("wales", "Wales", "Great Britain", "country"),
    Place::new(
        "dk1",
        "DK1 West Denmark",
        "Denmark",
        "Energinet / 30 min mean CO2 forecast, no fuel mix",
        super::denmark::DOCS,
    )
    .aliases("Jutland Funen"),
    Place::new(
        "dk2",
        "DK2 East Denmark",
        "Denmark",
        "Energinet / 30 min mean CO2 forecast, no fuel mix",
        super::denmark::DOCS,
    )
    .aliases("Zealand Copenhagen"),
];

#[derive(Deserialize)]
struct Region {
    regionid: u8,
    data: Vec<Point>,
}

#[derive(Deserialize)]
struct Point {
    from: String,
    to: String,
    intensity: Option<Intensity>,
    #[serde(default, deserialize_with = "optional_shares")]
    generationmix: Option<Vec<FuelRow>>,
}

// A missing or malformed share does not invalidate the intensity forecast.
fn optional_shares<'de, D: serde::Deserializer<'de>>(
    deserializer: D,
) -> Result<Option<Vec<FuelRow>>, D::Error> {
    let raw = serde_json::Value::deserialize(deserializer)?;
    Ok(serde_json::from_value(raw).ok())
}

fn consumption(start: u64, shares: Vec<FuelRow>) -> Option<GridMix> {
    let n = shares.len();
    let mix = fuel_mix(start, shares).ok()?;
    let total = mix.fuels.iter().map(|f| f.percent).sum::<f64>();
    let unique = mix
        .fuels
        .iter()
        .map(|f| &f.name)
        .collect::<std::collections::BTreeSet<_>>();
    // Shares are rounded to 0.1%. Never renormalize a partial or invalid set.
    (unique.len() == n && (99.5..=100.5).contains(&total)).then_some(mix)
}

struct Forecast {
    report: Arc<GridReport>,
    mixes: BTreeMap<u64, GridMix>,
}

fn report(region: Region, index: usize, start: u64) -> Result<Forecast, FeedError> {
    if usize::from(region.regionid) != index {
        return Err(FeedError::new("NESO region mismatch"));
    }
    let mut mixes = BTreeMap::new();
    let mut forecasts = BTreeMap::new();
    let range = start..start.saturating_add(96 * PERIOD);
    for point in region.data {
        let Some(t) = half_hour(&point.from, &point.to).filter(|t| range.contains(t)) else {
            continue;
        };
        if let Some(mix) = point.generationmix.and_then(|v| consumption(t, v)) {
            mixes.insert(t, mix);
        }
        let value = intensity(point.intensity.and_then(|i| i.forecast));
        if forecasts.insert(t, value).is_some() {
            return Err(FeedError::new("Duplicate NESO forecast period"));
        }
    }
    let periods: Vec<_> = forecasts
        .into_iter()
        .filter_map(|(start, forecast)| {
            forecast.map(|_| GridPeriod {
                start,
                forecast,
                actual: None,
            })
        })
        .collect();
    let mix = mixes.get(&start).cloned();
    if periods.is_empty() && mix.is_none() {
        return Err(FeedError::new("No NESO regional forecasts in this window"));
    }
    let report = Arc::new(GridReport {
        region_id: Some(region.regionid),
        periods,
        mix,
        ..GridReport::default()
    });
    Ok(Forecast { report, mixes })
}

pub(super) fn fetch(
    agent: &ureq::Agent,
    base: &str,
    clock: u64,
    index: usize,
) -> Result<Acquired, FeedError> {
    let place = PLACES
        .get(index)
        .ok_or_else(|| FeedError::new("Unknown NESO region"))?;
    let current = clock / PERIOD * PERIOD;
    let url = format!(
        "{base}/regional/intensity/{}/fw48h/regionid/{index}",
        stamp(current)?
    );
    let (body, _, retry) = get(agent, &url, LIMIT)?;
    let response: Response<Region> = serde_json::from_str(&body)
        .map_err(|_| FeedError::new("NESO regional forecast unavailable"))?;
    let mut forecast = report(response.data, index, current)?.report;
    let mut snap = snapshot(
        "grid",
        &format!("NESO / {} / consumption forecast", place.name),
        0,
    );
    let usable = !forecast.periods.is_empty();
    Arc::make_mut(&mut forecast).intensity_fetched = usable.then_some(snap.fetched);
    snap.grid = Some(forecast);
    Ok(acquired(snap).respecting_retry_after(retry))
}

pub(crate) fn demo_at(snap: &mut Snapshot, index: usize) {
    if index == 0 {
        crate::grid_view::demo(snap);
        return;
    }
    if super::is_danish(index) {
        super::denmark::demo(snap, index);
        return;
    }
    snap.grid = None;
    let Some(place) = PLACES.get(index) else {
        return;
    };
    snap.source = format!("NESO / {} / 2026-10-04 forecast archive", place.name);
    snap.observed = 0;
    snap.grid = archive(index).map(|f| Arc::clone(&f.report));
}

fn archive(index: usize) -> Option<&'static Forecast> {
    static ARCHIVE: OnceLock<Vec<Forecast>> = OnceLock::new();
    ARCHIVE
        .get_or_init(|| {
            let bytes = crate::asset_codec::inflate_zlib(include_bytes!(
                "../fixtures/grid_pulse/region.json.z"
            ));
            let responses: Vec<Region> =
                serde_json::from_slice(&bytes).expect("NESO regional sample");
            responses
                .into_iter()
                .enumerate()
                .map(|(i, region)| report(region, i + 1, 1_791_072_000).expect("NESO forecast"))
                .collect()
        })
        .get(index.checked_sub(1)?)
}

pub(crate) fn preview_mix(index: usize, start: u64) -> Option<&'static GridMix> {
    archive(index)?.mixes.get(&start)
}

#[cfg(test)]
mod tests {
    use super::*;
    const START: u64 = 1_791_072_000;

    #[test]
    fn every_demo_has_96_real_forecasts_and_96_aligned_consumption_mixes() {
        let expected = [
            0, 0, 22, 1, 135, 91, 391, 115, 213, 150, 382, 195, 170, 188, 148, 0, 217,
        ];
        for (i, first) in expected.into_iter().enumerate() {
            let mut snap = Snapshot::default();
            demo_at(&mut snap, i + 1);
            let report = snap.grid.unwrap();
            assert_eq!(report.region_id, Some((i + 1) as u8));
            assert_eq!(report.periods.len(), 96);
            assert_eq!(report.periods[0].forecast, Some(first));
            for (j, p) in report.periods.iter().enumerate() {
                assert_eq!(p.start, START + j as u64 * PERIOD);
                assert_eq!(p.actual, None);
                assert!(p.forecast.is_some());
                let mix = preview_mix(i + 1, p.start).unwrap();
                assert_eq!(mix.start, p.start);
                assert_eq!(mix.fuels.len(), 9);
            }
            assert!(preview_mix(i + 1, START + 96 * PERIOD).is_none());
        }
    }

    #[test]
    fn future_only_never_supplies_a_current_mix_or_actual() {
        let decode = || {
            serde_json::from_str::<Response<Region>>(r#"{"data":{"regionid":13,"data":[
            {"from":"2026-10-03T23:30Z","to":"2026-10-04T00:00Z","intensity":{"forecast":230}},
            {"from":"2026-10-04T00:00Z","to":"2026-10-04T00:30Z","intensity":{"actual":4,"forecast":null},
              "generationmix":[{"fuel":"wind","perc":19.5}]},
            {"from":"2026-10-04T00:30Z","to":"2026-10-04T01:00Z","intensity":{"actual":4,"forecast":121},
              "generationmix":[{"fuel":"wind","perc":100}]},
            {"from":"2026-10-04T01:00Z","to":"2026-10-04T02:00Z","intensity":{"forecast":122}},
            {"from":"2026-10-04T01:30Z","to":"2026-10-04T02:00Z","intensity":{"forecast":0},
              "generationmix":[{"fuel":"gas","perc":null}]}
        ]}}"#).unwrap().data
        };
        assert!(report(decode(), 15, START).is_err());
        assert!(report(decode(), 13, START + 10 * PERIOD).is_err());
        let data = report(decode(), 13, START).unwrap();
        assert_eq!(data.report.periods.len(), 2);
        let first = data.report.periods[0];
        assert_eq!(first.start, START + PERIOD);
        assert_eq!(first.actual, None);
        assert_eq!(first.forecast, Some(121));
        assert_eq!(data.report.periods[1].forecast, Some(0));
        assert!(data.report.mix.is_none());
        assert_eq!(data.mixes.len(), 1);
    }

    #[test]
    fn retention_never_blends_national_or_forecast_issues() {
        let mut previous = Snapshot::default();
        let mut fresh = Snapshot::default();
        for (old, new) in [(0, 3), (3, 0), (2, 15), (13, 13), (3, 18)] {
            demo_at(&mut previous, old);
            demo_at(&mut fresh, new);
            let r = Arc::make_mut(fresh.grid.as_mut().unwrap());
            r.periods.clear();
            r.mix = None;
            super::super::retain_partial(&previous, &mut fresh);
            let report = fresh.grid.as_ref().unwrap();
            assert!(report.periods.is_empty());
            assert!(report.mix.is_none());
        }
    }
}
