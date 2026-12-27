use crate::places::distance_km;
use crate::providers::drifters::{
    DrifterArray, DrifterTrack, Fix, parse_sbd_csv, reference_atlantic_2012, regions::*,
};
use crate::{
    config::{Config, Widget},
    credentials::Credentials,
    model::{Mode, Snapshot},
    providers::FeedManager,
    scenes::Kind,
};
use std::collections::HashSet;
use std::sync::Arc;

const CAPTURE_START_UTC: u64 = 1_797_786_000;
const CAPTURE_END_UTC: u64 = 1_797_850_800;

fn demo_snapshot(index: usize) -> Snapshot {
    let mut snapshot = Snapshot::default();
    demo_at(&mut snapshot, index);
    snapshot
}

fn selection(arr: &DrifterArray) -> Vec<String> {
    let mut ids: Vec<_> = arr.tracks.iter().map(|track| track.id.clone()).collect();
    ids.sort_unstable();
    ids
}

fn expect_demo_region(index: usize, snapshot: &Snapshot) -> Vec<String> {
    let place = &PLACES[index];
    let arr = snapshot
        .drifters
        .as_ref()
        .unwrap_or_else(|| panic!("{} has no regional demo", place.id));
    let center = place.coordinates.expect("sector coordinates");
    assert!(!arr.live);
    assert_eq!(arr.title, place.name);
    assert_eq!(arr.tracks.len(), 4, "{}", place.id);
    assert!(snapshot.error.is_none(), "{}", place.id);
    for track in &arr.tracks {
        let last = track.fixes.last().expect("regional track fix");
        assert!(
            distance_km(center, (last.lat, last.lon)) <= RADIUS_KM,
            "{} {}",
            place.id,
            track.id
        );
        assert!(
            snapshot.observed.saturating_sub(last.utc) <= 3 * 3600,
            "{} {}",
            place.id,
            track.id
        );
        assert!(
            (CAPTURE_START_UTC..=CAPTURE_END_UTC).contains(&last.utc),
            "{} {}",
            place.id,
            track.id
        );
        assert!(
            track.fixes.windows(2).all(|pair| pair[1].utc > pair[0].utc),
            "{} {}",
            place.id,
            track.id
        );
    }
    assert_eq!(
        snapshot.observed,
        arr.tracks
            .iter()
            .map(|t| t.fixes.last().unwrap().utc)
            .max()
            .unwrap(),
        "{}",
        place.id
    );
    assert!(
        arr.swarm
            .iter()
            .all(|fix| distance_km(center, (fix.lat, fix.lon)) <= RADIUS_KM)
    );
    let ids = selection(arr);
    assert!(
        ids.windows(2).all(|pair| pair[0] != pair[1]),
        "{}",
        place.id
    );
    ids
}

#[test]
fn regional_capture_is_complete_and_unique_for_every_place() {
    let fleet = recorded_fleet();
    let mut seen = HashSet::new();
    for (index, place) in PLACES.iter().enumerate() {
        let snapshot = demo_snapshot(index);
        let ids = expect_demo_region(index, &snapshot);
        let center = place.coordinates.unwrap();
        let distance = |track: &DrifterTrack| {
            let fix = track.fixes.last().unwrap();
            distance_km(center, (fix.lat, fix.lon))
        };
        let farthest = snapshot
            .drifters
            .as_ref()
            .unwrap()
            .tracks
            .iter()
            .map(distance)
            .fold(0., f64::max);
        assert!(
            fleet
                .tracks
                .iter()
                .all(|t| ids.contains(&t.id) || distance(t) >= farthest),
            "{}",
            place.id
        );
        assert!(
            seen.insert(ids),
            "{} repeats another sector selection",
            place.id
        );
    }
}

fn place_index(id: &str) -> usize {
    PLACES.iter().position(|place| place.id == id).expect(id)
}

fn drifter_widget(config: &Config, index: usize) -> Widget {
    let mut widget = Widget::new(Kind::OceanDrifters, config);
    widget.place = Some(PLACES[index].id.into());
    widget
}

fn recorded_fleet() -> Arc<DrifterArray> {
    let csv = crate::asset_codec::inflate_zlib_str(CAPTURE);
    parse_sbd_csv(&csv).expect("checked NOAA SBD recording")
}

fn fleet_snapshot(fleet: Arc<DrifterArray>) -> Snapshot {
    let observed = fleet
        .tracks
        .iter()
        .filter_map(|track| track.fixes.last().map(|fix| fix.utc))
        .max()
        .unwrap_or_default();
    Snapshot {
        id: "drifters".into(),
        source: "NOAA AOML GDP SBD".into(),
        observed,
        fetched: observed,
        drifters: Some(fleet),
        ..Snapshot::default()
    }
}

fn inject_fleet(feeds: &mut FeedManager, fleet: Arc<DrifterArray>) {
    let key = feeds.bindings[0].key.clone();
    feeds
        .entries
        .get_mut(&key)
        .expect("shared drifter entry")
        .snapshot = Some(fleet_snapshot(fleet));
}

fn expect_bound_region(snapshot: &Snapshot, widget: &Widget, index: usize) -> Vec<String> {
    let place = &PLACES[index];
    let arr = snapshot.drifters.as_ref().expect("bound regional data");
    let center = place.coordinates.expect("sector coordinates");
    assert_eq!(snapshot.id, format!("{}:drifters", widget.id));
    assert_eq!(arr.title, place.name);
    assert!(snapshot.source.ends_with(place.name));
    assert_eq!(arr.tracks.len(), 4);
    assert!(arr.tracks.iter().all(|track| {
        track
            .fixes
            .last()
            .is_some_and(|fix| distance_km(center, (fix.lat, fix.lon)) <= RADIUS_KM)
    }));
    selection(arr)
}

fn reconfigure(
    feeds: &mut FeedManager,
    one: &mut Widget,
    two: &mut Widget,
    first: usize,
    second: usize,
) -> Vec<Snapshot> {
    one.place = Some(PLACES[first].id.into());
    two.place = Some(PLACES[second].id.into());
    feeds.configure(&[one.clone(), two.clone()], &Credentials::default());
    assert_eq!(feeds.entries.len(), 1);
    assert_eq!(
        [feeds.bindings[0].place, feeds.bindings[1].place],
        [first, second]
    );
    feeds.bound_snapshots(true, false)
}

#[test]
fn shared_recorded_fleet_rebinds_two_widgets_without_sector_leakage() {
    let config = Config::default();
    let first = place_index("mid-atlantic");
    let second = place_index("chatham");
    let mut one = drifter_widget(&config, first);
    let mut two = drifter_widget(&config, second);
    let mut feeds = FeedManager::new(&config, Mode::Demo);
    feeds.configure(&[one.clone(), two.clone()], &Credentials::default());
    assert_eq!(feeds.entries.len(), 1);
    assert_eq!(feeds.bindings.len(), 2);
    assert!(
        feeds
            .bindings
            .iter()
            .all(|binding| binding.key == feeds.bindings[0].key)
    );
    inject_fleet(&mut feeds, recorded_fleet());

    let output = feeds.bound_snapshots(true, false);
    assert_eq!(output.len(), 2);
    let first_ids = expect_bound_region(&output[0], &one, first);
    let second_ids = expect_bound_region(&output[1], &two, second);
    assert_ne!(first_ids, second_ids);

    let next_first = place_index("gulf-stream");
    let next_second = place_index("fiji");
    let output = reconfigure(&mut feeds, &mut one, &mut two, next_first, next_second);
    assert_eq!(output.len(), 2);
    expect_bound_region(&output[0], &one, next_first);
    expect_bound_region(&output[1], &two, next_second);
    for old in [first, second] {
        assert!(
            output
                .iter()
                .all(|snapshot| !snapshot.source.ends_with(PLACES[old].name))
        );
    }

    let empty = Arc::new(DrifterArray {
        live: true,
        title: "empty".into(),
        tracks: Vec::new(),
        swarm: Vec::new(),
    });
    inject_fleet(&mut feeds, empty);
    let output = feeds.bound_snapshots(true, false);
    assert_eq!(output.len(), 2);
    assert!(output.iter().all(|snapshot| snapshot.drifters.is_none()));
    assert!(output.iter().all(|snapshot| {
        snapshot.error.as_deref() == Some("No qualifying tracks within 1200 km")
    }));
    assert!(output.iter().all(|snapshot| snapshot.lines.is_empty()));
}

#[test]
fn spurs_gap_edge_hours_have_no_interpolated_fix() {
    let arr = reference_atlantic_2012();
    let track = arr
        .tracks
        .iter()
        .find(|track| track.id == "36300")
        .expect("SPURS drifter 36300");
    let before = 1_348_912_800;
    let first_missing = 1_348_916_400;
    let last_missing = 1_348_966_800;
    let after = 1_348_970_400;
    assert_eq!(last_missing - first_missing, 14 * 3600);
    assert!(
        track
            .fixes
            .iter()
            .all(|fix| !(first_missing..=last_missing).contains(&fix.utc))
    );
    assert!(track.fix_near(before, 3600).is_some());
    assert!(track.fix_near(first_missing, 3600).is_none());
    assert!(track.fix_near(last_missing, 3600).is_none());
    assert!(track.fix_near(after, 3600).is_some());
}

fn test_fix(utc: u64, lat: f64, lon: f64) -> Fix {
    Fix {
        utc,
        lat,
        lon,
        ve_ms: Some(0.2),
        vn_ms: Some(0.0),
        sst_c: None,
        slp_hpa: None,
    }
}

fn test_track(id: &str, fixes: Vec<Fix>) -> DrifterTrack {
    DrifterTrack {
        id: id.into(),
        label: id.into(),
        wmo: None,
        drogue_attached: None,
        fixes,
    }
}

#[test]
fn dateline_crossing_track_keeps_chart_width_narrow() {
    let arr = DrifterArray {
        live: false,
        title: "dateline".into(),
        tracks: vec![
            test_track(
                "east-of-line",
                vec![test_fix(0, -19.0, 179.96), test_fix(3600, -19.0, 179.99)],
            ),
            test_track(
                "west-of-line",
                vec![test_fix(0, -19.1, -179.98), test_fix(3600, -19.1, -179.95)],
            ),
        ],
        swarm: Vec::new(),
    };
    let (_, _, lon0, lon1) = arr.bounds();
    assert!(lon1 - lon0 < 2.0, "width {}", lon1 - lon0);
}

#[test]
fn usable_accepts_dateline_drift_but_rejects_gps_jumps() {
    let start = 1_800_000_000;
    let fixes = [179.96, 179.97, 179.98, 179.99, -180.0, -179.99]
        .into_iter()
        .enumerate()
        .map(|(hour, lon)| test_fix(start + hour as u64 * 3600, 20.0, lon))
        .collect::<Vec<_>>();
    let latest = fixes.last().expect("drift fixes").utc;
    assert!(usable(&fixes, latest));
    let mut jumped = fixes;
    jumped[5].lat = 22.0;
    assert!(!usable(&jumped, latest));
}
