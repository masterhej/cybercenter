//! One rolling NOAA report supplies every visible sector. Keep only the
//! tracks that can appear in a view and the latest points for the globes.
use super::{Arc, DrifterArray, DrifterTrack, Fix, parse_sbd_csv};
use crate::{
    model::Snapshot,
    places::{Place, distance_km},
};
use std::sync::LazyLock;

const RADIUS_KM: f64 = 1200.;
const URL: &str = "https://erddap.aoml.noaa.gov/gdp/erddap/info/SBD_RealTime/index.html";
const CAPTURE: &[u8] = include_bytes!("../fixtures/drifters/iridium-20261221.csv.zlib");

const fn sector(
    id: &'static str,
    name: &'static str,
    ocean: &'static str,
    lat: f64,
    lon: f64,
    aliases: &'static str,
) -> Place {
    Place::new(
        id,
        name,
        ocean,
        "NOAA SBD / four nearest tracks within 1200 km",
        URL,
    )
    .coords(lat, lon)
    .aliases(aliases)
}

pub(crate) static PLACES: &[Place] = include!("sectors.in");

/// Only consider recent positions and contiguous, plausible movement.
/// Counts can exceed one per hour. Derive speed using the actual interval.
pub(super) fn usable(fixes: &[Fix], latest: u64) -> bool {
    if fixes.len() < 6 || latest.saturating_sub(fixes.last().unwrap().utc) > 3 * 3600 {
        return false;
    }
    if fixes.iter().filter(|p| p.speed_ms().is_some()).count() < 4 {
        return false;
    }
    fixes.windows(2).all(|pair| {
        let (a, b) = (pair[0], pair[1]);
        let dt = b.utc.saturating_sub(a.utc) as f64;
        distance_km((a.lat, a.lon), (b.lat, b.lon)) * 1000. <= 3.5 * dt
    })
}

fn nearest(tracks: &[DrifterTrack], center: (f64, f64)) -> Vec<usize> {
    let mut candidates: Vec<_> = tracks
        .iter()
        .enumerate()
        .filter_map(|(i, track)| {
            let last = track.fixes.last()?;
            let km = distance_km(center, (last.lat, last.lon));
            (km <= RADIUS_KM).then_some((i, km))
        })
        .collect();
    // The fleet is in stable platform ID order, also our tie breaker.
    candidates.sort_by(|a, b| a.1.total_cmp(&b.1));
    candidates.into_iter().take(4).map(|(i, _)| i).collect()
}

pub(super) fn trim_fleet(tracks: &mut Vec<DrifterTrack>) {
    let mut keep = vec![false; tracks.len()];
    for center in PLACES.iter().filter_map(|p| p.coordinates) {
        for i in nearest(tracks, center) {
            keep[i] = true;
        }
    }
    let mut flags = keep.into_iter();
    tracks.retain(|_| flags.next().unwrap());
}

fn regional(fleet: &DrifterArray, p: &Place, live: bool) -> Option<Arc<DrifterArray>> {
    let center = p.coordinates?;
    let tracks: Vec<_> = nearest(&fleet.tracks, center)
        .into_iter()
        .map(|i| fleet.tracks[i].clone())
        .collect();
    if tracks.is_empty() {
        return None;
    }
    let swarm = fleet
        .swarm
        .iter()
        .copied()
        .filter(|fix| distance_km(center, (fix.lat, fix.lon)) <= RADIUS_KM)
        .collect();
    Some(Arc::new(DrifterArray {
        live,
        title: p.name.into(),
        tracks,
        swarm,
    }))
}

fn deliver(s: &mut Snapshot, data: Option<Arc<DrifterArray>>) {
    s.observed = data
        .as_ref()
        .into_iter()
        .flat_map(|arr| &arr.tracks)
        .filter_map(|tr| tr.fixes.last().map(|f| f.utc))
        .max()
        .unwrap_or(0);
    if let Some(sector) = &data {
        let mode = if sector.live { "SBD" } else { "SBD demo" };
        s.source = format!("NOAA AOML {mode} / {}", sector.title);
        s.lines = vec![format!(
            "{} / {} tracks / {} platforms",
            sector.title,
            sector.tracks.len(),
            sector.swarm.len()
        )];
    } else if s.error.is_none() {
        s.error = Some("No qualifying tracks within 1200 km".into());
    }
    s.drifters = data;
}

pub(crate) fn bind_sector(s: &mut Snapshot, index: usize) {
    if let Some(fleet) = s.drifters.take() {
        let data = PLACES.get(index).and_then(|p| regional(&fleet, p, true));
        deliver(s, data);
    }
}

pub(crate) fn demo_at(s: &mut Snapshot, index: usize) {
    static DEMOS: LazyLock<Vec<Option<Arc<DrifterArray>>>> = LazyLock::new(|| {
        let csv = crate::asset_codec::inflate_zlib_str(CAPTURE);
        let fleet = parse_sbd_csv(&csv).expect("checked NOAA SBD recording");
        PLACES.iter().map(|p| regional(&fleet, p, false)).collect()
    });
    deliver(s, DEMOS.get(index).cloned().flatten());
}

#[cfg(test)]
mod tests;
