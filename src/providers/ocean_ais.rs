//! Public, commercial AIS reports from Kystverket / Kystdatahuset.
//! A receiver footprint, not a registry, global inventory, or navigation aid.

use serde::{
    Deserialize, Deserializer,
    de::{DeserializeOwned, IgnoredAny, MapAccess, SeqAccess, Visitor},
};
use sgp4::chrono::{DateTime, NaiveDateTime};
use std::{
    collections::BTreeMap,
    sync::{Arc, Mutex, OnceLock},
    time::{Duration, Instant},
};

pub(crate) mod regions;

pub const URL: &str = "https://kystdatahuset.kystverket.no/ws/api/ais/realtime/geojson";
pub const SOURCE: &str = "KYSTVERKET / NORWEGIAN AIS NETWORK";
const MAX_REPORT_AGE: i64 = 12 * 60;
const BODY_LIMIT: u64 = 12 * 1024 * 1024;
const DEMO_AS_OF: i64 = 1_797_672_690;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Class {
    Cargo,
    Tanker,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Fix {
    pub lat: f32,
    pub lon: f32,
}

#[derive(Clone, Debug)]
pub struct Vessel {
    pub mmsi: u32,
    pub name: String,
    pub class: Class,
    pub reported_at: i64,
    pub speed_kt: Option<f32>,
    pub course_deg: Option<f32>,
    pub heading_deg: Option<f32>,
    pub length_m: Option<u16>,
    // Provider's recent fixes, oldest to latest; gaps remain explicit.
    pub trail: Vec<Option<Fix>>,
    pub latest: Fix,
}

#[derive(Clone, Debug)]
pub struct OceanSnapshot {
    pub as_of: i64,
    pub archive: bool,
    pub vessels: Vec<Vessel>,
}

#[derive(Deserialize)]
pub(super) struct Collection<T> {
    #[serde(rename = "type")]
    pub kind: String,
    #[serde(rename = "dataUpdatedTime")]
    pub updated: Option<String>,
    pub features: Vec<T>,
}

// Only retry with per-row recovery if the direct typed decode failed.
// A malformed vessel should not discard the other reports in a packet.
#[derive(Deserialize)]
#[serde(untagged)]
pub(super) enum Row<T> {
    Valid(T),
    Invalid(IgnoredAny),
}

impl<T> Row<T> {
    pub(super) fn valid(self) -> Option<T> {
        match self {
            Self::Valid(row) => Some(row),
            Self::Invalid(_) => None,
        }
    }
}

pub(super) fn collection<T: DeserializeOwned>(bytes: &[u8]) -> Option<Collection<T>> {
    if let Ok(packet) = serde_json::from_slice(bytes) {
        return Some(packet);
    }
    let packet: Collection<Row<T>> = serde_json::from_slice(bytes).ok()?;
    Some(Collection {
        kind: packet.kind,
        updated: packet.updated,
        features: packet.features.into_iter().filter_map(Row::valid).collect(),
    })
}

#[derive(Deserialize)]
struct Feature {
    geometry: Geometry,
    properties: Properties,
}

#[derive(Deserialize)]
struct Geometry {
    #[serde(rename = "type")]
    kind: String,
    coordinates: Vec<Coordinate>,
}

#[derive(Deserialize)]
struct Properties {
    mmsi: u32,
    ship_type: Option<u8>,
    date_time_utc: Option<String>,
    #[serde(default)]
    ship_name: Option<String>,
    #[serde(default)]
    speed: Option<f32>,
    #[serde(default)]
    cog: Option<f32>,
    #[serde(default)]
    true_heading: Option<f32>,
    #[serde(default)]
    length: Option<f32>,
}

// Decode GeoJSON positions directly. An invalid position breaks the trail
// without erasing the rest of the vessel's history.
pub(super) struct Coordinate(pub Option<Fix>);

impl<'de> Deserialize<'de> for Coordinate {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        deserializer.deserialize_any(CoordinateVisitor)
    }
}

struct CoordinateVisitor;

impl<'de> Visitor<'de> for CoordinateVisitor {
    type Value = Coordinate;

    fn expecting(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str("a GeoJSON position or a gap")
    }

    fn visit_seq<A: SeqAccess<'de>>(self, mut seq: A) -> Result<Coordinate, A::Error> {
        let lon = seq.next_element::<Row<f64>>()?.and_then(Row::valid);
        let lat = seq.next_element::<Row<f64>>()?.and_then(Row::valid);
        // Ignore optional altitude and any further dimensions.
        while seq.next_element::<IgnoredAny>()?.is_some() {}
        Ok(Coordinate(lon.zip(lat).and_then(fix)))
    }

    fn visit_unit<E>(self) -> Result<Coordinate, E> {
        Ok(Coordinate(None))
    }

    fn visit_str<E>(self, _: &str) -> Result<Coordinate, E> {
        Ok(Coordinate(None))
    }

    fn visit_bool<E>(self, _: bool) -> Result<Coordinate, E> {
        Ok(Coordinate(None))
    }

    fn visit_f64<E>(self, _: f64) -> Result<Coordinate, E> {
        Ok(Coordinate(None))
    }

    fn visit_i64<E>(self, _: i64) -> Result<Coordinate, E> {
        Ok(Coordinate(None))
    }

    fn visit_u64<E>(self, _: u64) -> Result<Coordinate, E> {
        Ok(Coordinate(None))
    }

    fn visit_map<A: MapAccess<'de>>(self, mut map: A) -> Result<Coordinate, A::Error> {
        while map.next_entry::<IgnoredAny, IgnoredAny>()?.is_some() {}
        Ok(Coordinate(None))
    }
}

fn fix((lon, lat): (f64, f64)) -> Option<Fix> {
    ((-180. ..=180.).contains(&lon) && (-90. ..=90.).contains(&lat)).then_some(Fix {
        lon: lon as f32,
        lat: lat as f32,
    })
}

fn utc(input: &str) -> Option<i64> {
    DateTime::parse_from_rfc3339(input)
        .map(|x| x.timestamp())
        .ok()
        .or_else(|| {
            NaiveDateTime::parse_from_str(input, "%Y-%m-%dT%H:%M:%S%.f")
                .ok()
                .map(|x| x.and_utc().timestamp())
        })
}

pub(super) fn vessel_name(name: Option<&str>, mmsi: u32) -> String {
    let s: String = name
        .unwrap_or("")
        .trim()
        .chars()
        .filter(|c| c.is_alphanumeric() || " .-_'".contains(*c))
        .take(35)
        .collect();
    if s.is_empty() {
        format!("MMSI {mmsi}")
    } else {
        s
    }
}

pub(super) fn class(n: u8) -> Option<Class> {
    match n {
        70..=79 => Some(Class::Cargo),
        80..=89 => Some(Class::Tanker),
        _ => None,
    }
}

impl Feature {
    fn position(&self, clock: i64) -> Option<super::baltic_ais::Position> {
        let p = &self.properties;
        if self.geometry.kind != "LineString" || !(100_000_000..=999_999_999).contains(&p.mmsi) {
            return None;
        }
        let reported_at = utc(p.date_time_utc.as_deref()?)?;
        if !(-60..=MAX_REPORT_AGE).contains(&clock.saturating_sub(reported_at)) {
            return None;
        }
        Some(super::baltic_ais::Position {
            mmsi: p.mmsi,
            reported_at,
            latest: self.geometry.coordinates.last()?.0?,
            speed_kt: p.speed.filter(|x| (0. ..102.3).contains(x)),
            course_deg: p.cog.filter(|x| (0. ..360.).contains(x)),
            heading_deg: p.true_heading.filter(|x| (0. ..360.).contains(x)),
        })
    }

    fn normalized(&self, clock: i64) -> Option<Vessel> {
        let p = &self.properties;
        let class = class(p.ship_type?)?;
        let pos = self.position(clock)?;
        let coordinates = &self.geometry.coordinates;
        let trail = coordinates[coordinates.len().saturating_sub(160)..]
            .iter()
            .map(|coord| coord.0)
            .collect();
        Some(Vessel {
            name: vessel_name(p.ship_name.as_deref(), p.mmsi),
            mmsi: pos.mmsi,
            class,
            reported_at: pos.reported_at,
            latest: pos.latest,
            trail,
            speed_kt: pos.speed_kt,
            course_deg: pos.course_deg,
            heading_deg: pos.heading_deg,
            length_m: p
                .length
                .filter(|x| (1. ..=500.).contains(x))
                .map(|x| x.round() as u16),
        })
    }
}

// Sharing one chart feed among several basins must not multiply network
// requests. A failed poll is also shared. A cached packet is still checked
// against its original report times on every use.
pub(super) struct DownloadCache(Mutex<Option<Download>>);
struct Download {
    attempted: Instant,
    bytes: Option<Arc<Vec<u8>>>,
}

impl DownloadCache {
    pub(super) const fn new() -> Self {
        Self(Mutex::new(None))
    }

    pub(super) fn read(&self, load: impl FnOnce() -> Option<Vec<u8>>) -> Option<Arc<Vec<u8>>> {
        let mut last = self.0.lock().ok()?;
        if let Some(packet) = last.as_ref()
            && packet.attempted.elapsed() < Duration::from_secs(40)
        {
            return packet.bytes.clone();
        }
        let attempted = Instant::now();
        let bytes = load().map(Arc::new);
        *last = Some(Download {
            attempted,
            bytes: bytes.clone(),
        });
        bytes
    }
}

pub(super) type HarborReport = (super::baltic_ais::Position, String, u8);

pub(super) fn harbor_reports(bytes: &[u8], now: Option<i64>) -> Option<(i64, Vec<HarborReport>)> {
    let packet = collection::<Feature>(bytes)?;
    if packet.kind != "FeatureCollection" {
        return None;
    }
    let clock = now.or_else(|| utc(packet.updated.as_deref()?))?;
    let rows: Vec<_> = packet
        .features
        .into_iter()
        .filter_map(|f| {
            let ship_type = f.properties.ship_type.filter(|n| (60..90).contains(n))?;
            let position = f.position(clock)?;
            let name = vessel_name(f.properties.ship_name.as_deref(), position.mmsi);
            Some((position, name, ship_type))
        })
        .collect();
    let as_of = rows.iter().map(|(p, _, _)| p.reported_at).max()?;
    Some((as_of, rows))
}

pub fn parse(bytes: &[u8], as_of: i64, archive: bool) -> Option<OceanSnapshot> {
    let c = collection::<Feature>(bytes)?;
    if c.kind != "FeatureCollection" {
        return None;
    }
    let rows = c.features.iter().filter_map(|f| f.normalized(as_of));
    let mut by_id = BTreeMap::<u32, Vessel>::new();
    for v in rows {
        if by_id
            .get(&v.mmsi)
            .is_none_or(|old| old.reported_at < v.reported_at)
        {
            by_id.insert(v.mmsi, v);
        }
    }
    Some(OceanSnapshot {
        as_of,
        archive,
        vessels: by_id.into_values().collect(),
    })
}

pub fn fetch(agent: &ureq::Agent, as_of: i64) -> Option<OceanSnapshot> {
    let bytes = packet(agent)?;
    let mut snapshot = parse(&bytes, as_of, false)?;
    // This receiver has no collection timestamp. For cached packets keep
    // the latest actual observation time, never a later retrieval clock.
    snapshot.as_of = snapshot.vessels.iter().map(|v| v.reported_at).max()?;
    Some(snapshot)
}

pub(super) fn packet(agent: &ureq::Agent) -> Option<Arc<Vec<u8>>> {
    static PACKET: DownloadCache = DownloadCache::new();
    PACKET.read(|| download(agent, URL))
}

fn download(agent: &ureq::Agent, url: &str) -> Option<Vec<u8>> {
    let mut response = agent
        .get(url)
        .config()
        .timeout_global(Some(Duration::from_secs(18)))
        .build()
        .call()
        .ok()?;
    response
        .body_mut()
        .with_config()
        .limit(BODY_LIMIT)
        .read_to_vec()
        .ok()
}

const KYSTVERKET_ZLIB: &[u8] =
    include_bytes!(concat!(env!("OUT_DIR"), "/kystverket-cargo.json.zlib"));

pub fn demo() -> &'static OceanSnapshot {
    static DEMO: std::sync::OnceLock<OceanSnapshot> = std::sync::OnceLock::new();
    DEMO.get_or_init(|| {
        let raw = crate::asset_codec::inflate_zlib(KYSTVERKET_ZLIB);
        parse(&raw, DEMO_AS_OF, true).expect("pinned Kystverket commercial snapshot")
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn commercial_geojson_enters_the_live_http_path() {
        use crate::providers::tests::accept_deadline;
        use std::io::{BufRead, BufReader, Read, Write};
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("http://{}/positions", listener.local_addr().unwrap());
        let body = include_str!("fixtures/ocean_ais/kystverket-cargo.json");
        let worker = std::thread::spawn(move || {
            let mut stream = accept_deadline(listener).expect("request");
            let request: Vec<String> = BufReader::new(&stream)
                .lines()
                .map(Result::unwrap)
                .take_while(|line| !line.is_empty())
                .collect();
            assert!(request[0].starts_with("GET /positions "));
            write!(
                stream,
                "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                body.len()
            )
            .unwrap();
            stream.flush().unwrap();
            let _ = stream.shutdown(std::net::Shutdown::Write);
            let _ = stream.read(&mut [0u8; 1]);
        });
        let agent = ureq::Agent::config_builder()
            .proxy(None)
            .timeout_global(Some(Duration::from_secs(2)))
            .build()
            .into();
        let data = download(&agent, &url).unwrap();
        let result = parse(&data, DEMO_AS_OF, false).unwrap();
        assert!(!result.archive);
        assert_eq!(result.vessels.len(), demo().vessels.len());
        drop(agent);
        worker.join().unwrap();
    }

    #[test]
    fn multiple_widgets_share_a_single_poll_even_when_the_source_fails() {
        let cache = DownloadCache::new();
        let a = cache.read(|| Some(vec![1])).unwrap();
        let b = cache.read(|| panic!("second request")).unwrap();
        assert!(Arc::ptr_eq(&a, &b));
        let failed = DownloadCache::new();
        assert!(failed.read(|| None).is_none());
        assert!(failed.read(|| panic!("retry too soon")).is_none());
    }

    #[test]
    fn source_fixture_is_not_simulated_and_has_both_classes() {
        let d = demo();
        assert!(d.archive && d.vessels.len() >= 12);
        assert!(d.vessels.iter().any(|v| v.class == Class::Cargo));
        assert!(d.vessels.iter().any(|v| v.class == Class::Tanker));
        assert!(
            d.vessels
                .iter()
                .all(|v| v.trail.last().copied().flatten() == Some(v.latest))
        );
    }

    #[test]
    fn drops_noncommercial_and_bad_latest_skips_missing_units() {
        let mut v = serde_json::json!({
            "geometry":{"type":"LineString","coordinates":[[10.0,60.0],null,[10.4,60.4]]},
            "properties":{"mmsi":123456789,"ship_type":70,"date_time_utc":"2026-12-19T09:30:00.000","ship_name":"A\u{001b}B","speed":102.3,"cog":360.0,"true_heading":511.0,"length":0}
        });
        let clock = utc("2026-12-19T09:31:00Z").unwrap();
        let convert = |v: &serde_json::Value, t| {
            parse(
                &serde_json::to_vec(
                    &serde_json::json!({"type":"FeatureCollection","features":[null,{},v]}),
                )
                .unwrap(),
                t,
                false,
            )
            .unwrap()
        };
        let snap = convert(&v, clock);
        let report = &snap.vessels[0];
        assert_eq!(
            ("AB", None, None, None, None),
            (
                report.name.as_str(),
                report.speed_kt,
                report.course_deg,
                report.heading_deg,
                report.trail[1]
            )
        );
        assert!(convert(&v, clock + 900).vessels.is_empty());
        v["properties"]["ship_type"] = 35.into();
        assert!(convert(&v, clock).vessels.is_empty());
        v["properties"]["ship_type"] = 80.into();
        v["geometry"]["coordinates"][2][0] = 181.into();
        assert!(convert(&v, clock).vessels.is_empty());
    }
}

pub const NOAA: &str = "https://coast.noaa.gov/accessais/";
pub const NOAA_START: i64 = 1_736_899_200;
const FIRST_JULY: usize = 19;
fn start_utc(region: usize) -> i64 {
    if region >= FIRST_JULY {
        1_752_537_600
    } else {
        NOAA_START
    }
}
pub const REPLAY_MINUTES: usize = 21;

#[derive(Deserialize)]
struct UsRecord {
    region: usize,
    name: String,
    mmsi: u32,
    ship_type: u8,
    fixes: Vec<(String, f32, f32, f32, f32)>,
}

fn us_fix(text: &str, lon: f32, lat: f32, start: i64) -> Option<(i64, Fix)> {
    let t = NaiveDateTime::parse_from_str(text, "%Y-%m-%d %H:%M:%S")
        .ok()?
        .and_utc()
        .timestamp();
    ((start..=start + 1200).contains(&t)
        && (-180. ..=180.).contains(&lon)
        && (-90. ..=90.).contains(&lat))
    .then_some((t, Fix { lat, lon }))
}

fn us_vessel(r: &UsRecord, end: i64) -> Option<Vessel> {
    let start = start_utc(r.region);
    let fixes: Vec<_> = r
        .fixes
        .iter()
        .filter_map(|(s, x, y, sog, cog)| {
            let (t, p) = us_fix(s, *x, *y, start)?;
            (t <= end).then_some((t, p, *sog, *cog))
        })
        .collect();
    let &(reported_at, latest, sog, cog) = fixes.last()?;
    if end - reported_at > 180 {
        return None;
    }
    let mut trail = Vec::with_capacity(fixes.len() * 2);
    let mut last = reported_at;
    for (t, p, _, _) in fixes {
        if t - last > 180 {
            trail.push(None);
        }
        trail.push(Some(p));
        last = t;
    }
    Some(Vessel {
        mmsi: r.mmsi,
        name: vessel_name(Some(&r.name), r.mmsi),
        class: class(r.ship_type)?,
        reported_at,
        latest,
        trail,
        speed_kt: (0. ..102.3).contains(&sog).then_some(sog),
        course_deg: (0. ..360.).contains(&cog).then_some(cog),
        heading_deg: None,
        length_m: None,
    })
}

const NOAA_ZLIB: &[u8] = include_bytes!(concat!(
    env!("OUT_DIR"),
    "/ocean_ais/noaa-20250115.json.zlib"
));

#[derive(Default)]
struct Replay {
    rows: Vec<UsRecord>,
    frames: [OnceLock<OceanSnapshot>; REPLAY_MINUTES],
}

pub fn noaa(region: usize, minute: usize) -> &'static OceanSnapshot {
    static DATA: OnceLock<BTreeMap<usize, Replay>> = OnceLock::new();
    static EMPTY: OnceLock<Replay> = OnceLock::new();
    let data = DATA.get_or_init(|| {
        let mut recordings = BTreeMap::<usize, Replay>::new();
        let summer = include_bytes!(concat!(
            env!("OUT_DIR"),
            "/ocean_ais/noaa-20250715.json.zlib"
        ));
        for bytes in [NOAA_ZLIB, summer] {
            let raw = crate::asset_codec::inflate_zlib(bytes);
            let rows: Vec<UsRecord> = serde_json::from_slice(&raw).expect("pinned NOAA slice");
            for row in rows {
                recordings.entry(row.region).or_default().rows.push(row);
            }
        }
        recordings
    });
    let replay = data
        .get(&region)
        .unwrap_or_else(|| EMPTY.get_or_init(Replay::default));
    let minute = minute.min(REPLAY_MINUTES - 1);
    replay.frames[minute].get_or_init(|| {
        let as_of = start_utc(region) + minute as i64 * 60;
        OceanSnapshot {
            as_of,
            archive: true,
            vessels: replay
                .rows
                .iter()
                .filter_map(|r| us_vessel(r, as_of))
                .collect(),
        }
    })
}

#[cfg(test)]
mod replay_tests {
    use super::*;
    #[test]
    fn every_noaa_replay_contains_its_own_reports_at_the_correct_time() {
        for area in regions::SECTORS {
            let regions::Feed::Noaa(region) = area.feed else {
                continue;
            };
            assert!(noaa(region, 20).vessels.len() >= 3, "{}", area.place.id);
            for minute in 0..REPLAY_MINUTES {
                let snap = noaa(region, minute);
                assert_eq!(snap.as_of, start_utc(region) + minute as i64 * 60);
                for v in &snap.vessels {
                    assert!((0..=180).contains(&(snap.as_of - v.reported_at)));
                    assert!(v.trail.iter().flatten().all(|p| area.contains(*p)));
                    assert_eq!(v.trail.last(), Some(&Some(v.latest)));
                }
            }
        }
        assert!(noaa(usize::MAX, 20).vessels.is_empty());
    }

    #[test]
    fn archive_uses_only_fixes_already_observed_and_has_both_regions() {
        assert_eq!(utc("2025-01-15T00:00:00Z"), Some(NOAA_START));
        assert_eq!(utc("2025-07-15T00:00:00Z"), Some(start_utc(FIRST_JULY)));
        for region in 0..2 {
            let s = noaa(region, 20);
            assert!(s.vessels.len() >= 8);
            assert!(
                s.vessels
                    .iter()
                    .all(|v| v.reported_at <= s.as_of && v.speed_kt.is_some())
            );
            assert!(s.vessels.iter().any(|v| v.trail.len() > 5));
        }
    }
}
