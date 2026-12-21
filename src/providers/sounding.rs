//! Iowa Environmental Mesonet upper-air station groups and paired measured flights.
//! The original Quillayute benchmark uses NOAA IGRA 2.2 with its quality flags.
use serde::{Deserialize, Serialize};
use sgp4::chrono::{DateTime, Duration, Timelike, Utc};
use std::sync::{Arc, OnceLock};

const RAOB_URL: &str = "https://mesonet.agron.iastate.edu/json/raob.py";
const LIMIT: usize = 512 * 1024;
const BEFORE_IGRA_ZLIB: &[u8] =
    include_bytes!(concat!(env!("OUT_DIR"), "/2021-06-24T12.igra.zlib"));
const HEAT_IGRA_ZLIB: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/2021-06-28T12.igra.zlib"));

type Station = (&'static str, &'static str);
const IEM: &str = "https://mesonet.agron.iastate.edu/archive/raob/";

// A group's first launch site is its geographic reference. The same entries
// drive search, the bounded live request list, and the archived comparison.
macro_rules! regions {
    ($($id:literal, $name:literal, $region:literal, ($lat:expr, $lon:expr) =>
        [$(($code:literal, $station:literal),)+],)+) => {
        pub(crate) const PLACES: &[crate::places::Place] = &[
            $(crate::places::Place::new(
                $id, $name, $region, concat!($($code," ",)+"/ 00Z + 12Z"), IEM
            ).coords($lat,$lon).aliases(concat!($($station, " ",)+)),)+
        ];
        const GROUPS: &[&[Station]] = &[$(&[$(($code, $station),)+],)+];
    };
}

regions! {
    "us-transect", "US transect", "Pacific to Atlantic", (47.95, -124.55) => [
        ("KUIL", "QUILLAYUTE WA"),
        ("KOAK", "OAKLAND CA"),
        ("KDNR", "DENVER CO"),
        ("KOKX", "UPTON NY"),
    ],
    "northwest", "Pacific Northwest", "Washington and Oregon, US", (47.95, -124.55) => [
        ("KUIL", "QUILLAYUTE WA"),
        ("KOTX", "SPOKANE WA"),
        ("KSLE", "SALEM OR"),
        ("KMFR", "MEDFORD OR"),
    ],
    "sierra", "California and Nevada", "Western US", (37.73, -122.22) => [
        ("KOAK", "OAKLAND CA"),
        ("KREV", "RENO NV"),
        ("KLKN", "ELKO NV"),
        ("KVEF", "LAS VEGAS NV"),
    ],
    "rockies", "Rocky Mountains", "ID, MT, WY and CO, US", (43.57, -116.2) => [
        ("KBOI", "BOISE ID"),
        ("KTFX", "GREAT FALLS MT"),
        ("KRIW", "RIVERTON WY"),
        ("KGJT", "GRAND JUNCTION CO"),
    ],
    "southwest", "Desert Southwest", "Arizona and New Mexico, US", (35.05, -106.6) => [
        ("KABQ", "ALBUQUERQUE NM"),
        ("KEPZ", "SANTA TERESA NM"),
        ("KFGZ", "FLAGSTAFF AZ"),
    ],
    "plains", "Great Plains", "SD, KS and OK, US", (45.45, -98.4) => [
        ("KABR", "ABERDEEN SD"),
        ("KUNR", "RAPID CITY SD"),
        ("KDDC", "DODGE CITY KS"),
        ("KOUN", "NORMAN OK"),
    ],
    "texas", "Texas", "Southern US", (32.79, -96.7) => [
        ("KFWD", "FORT WORTH TX"),
        ("KDRT", "DEL RIO TX"),
        ("KCRP", "CORPUS CHRISTI TX"),
        ("KBRO", "BROWNSVILLE TX"),
    ],
    "great-lakes", "Great Lakes", "WI, MI and NY, US", (44.48, -88.1) => [
        ("KGRB", "GREEN BAY WI"),
        ("KAPX", "GAYLORD MI"),
        ("KDTX", "WHITE LAKE MI"),
        ("KBUF", "BUFFALO NY"),
    ],
    "midwest", "Upper Midwest", "MN, NE, IA and IL, US", (44.83, -93.55) => [
        ("KMPX", "CHANHASSEN MN"),
        ("KOAX", "VALLEY NE"),
        ("KDVN", "DAVENPORT IA"),
        ("KILX", "LINCOLN IL"),
    ],
    "mississippi", "Ozarks to the Gulf", "MO, AR and LA, US", (37.23, -93.3) => [
        ("KSGF", "SPRINGFIELD MO"),
        ("KLZK", "LITTLE ROCK AR"),
        ("KLCH", "LAKE CHARLES LA"),
        ("KLIX", "SLIDELL LA"),
    ],
    "florida", "Florida", "Southeastern US", (25.82, -80.2) => [
        ("KMFL", "MIAMI FL"),
        ("KJAX", "JACKSONVILLE FL"),
        ("KTBW", "TAMPA BAY FL"),
        ("KKEY", "KEY WEST FL"),
    ],
    "atlantic", "Atlantic Coast", "VA, NC and SC, US", (38.95, -77.4) => [
        ("KIAD", "DULLES VA"),
        ("KGSO", "GREENSBORO NC"),
        ("KMHX", "MOREHEAD CITY NC"),
        ("KCHS", "CHARLESTON SC"),
    ],
    "northeast", "Northeast", "New York and Maine, US", (40.8656, -72.8645) => [
        ("KOKX", "UPTON NY"),
        ("KALB", "ALBANY NY"),
        ("KGYX", "GRAY ME"),
        ("KCAR", "CARIBOU ME"),
    ],
    "alaska", "Southcentral Alaska", "Alaska, US", (61.17, -150.0) => [
        ("PANC", "ANCHORAGE AK"),
        ("PADQ", "KODIAK AK"),
    ],
    "caribbean", "Greater Antilles", "Puerto Rico and Dominican Republic", (18.43, -66.0) => [
        ("TJSJ", "SAN JUAN PR"),
        ("MDSD", "SANTO DOMINGO DR"),
    ],
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Level {
    pub pres_hpa: f64,
    pub height_m: Option<f64>,
    pub temp_c: Option<f64>,
    pub dew_c: Option<f64>,
    pub wind_dir_deg: Option<f64>,
    pub wind_ms: Option<f64>,
    pub qc_removed: bool,
}

impl Level {
    /// Meteorological wind vector `(u east, v north)` in `m/s`.
    pub fn wind_uv(&self) -> Option<(f64, f64)> {
        let spd = self.wind_ms?;
        if spd <= 0.0 {
            return Some((0.0, 0.0));
        }
        let rad = self.wind_dir_deg?.to_radians();
        let (s, c) = rad.sin_cos();
        Some((-spd * s, -spd * c))
    }

    /// Potential temperature theta (K) via Poisson's equation.
    pub fn theta_k(&self) -> Option<f64> {
        let t = self.temp_c? + 273.15;
        Some(t * (1000.0 / self.pres_hpa.max(1.0)).powf(0.286))
    }

    /// Approximate relative humidity (%) via Magnus formula.
    pub fn rh_pct(&self) -> Option<f64> {
        let (t, td) = (self.temp_c?, self.dew_c?);
        let es = (17.625 * t / (243.04 + t)).exp();
        let e = (17.625 * td / (243.04 + td)).exp();
        Some((100.0 * e / es).clamp(0.0, 100.0))
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Sounding {
    pub station: String,
    pub name: String,
    pub valid_utc: String,
    pub live: bool,
    pub levels: Vec<Level>,
    pub compare_label: Option<String>,
    pub compare_levels: Vec<Level>,
}

impl Sounding {
    /// Only a measured value at this pressure can populate the readout.
    /// At mountain sites, standard pressures may lie below the surface.
    pub fn temp_at_hpa(&self, target: f64) -> Option<f64> {
        self.levels
            .iter()
            .filter(|l| l.pres_hpa == target)
            .find_map(|l| l.temp_c)
    }

    pub fn freezing_level_m(&self) -> Option<f64> {
        for pair in self.levels.windows(2) {
            let (Some(t0), Some(t1)) = (pair[0].temp_c, pair[1].temp_c) else {
                continue;
            };
            if t0 >= 0.0 && t1 <= 0.0 {
                let (Some(h0), Some(h1)) = (pair[0].height_m, pair[1].height_m) else {
                    continue;
                };
                let frac = if (t0 - t1).abs() < 1e-6 {
                    0.0
                } else {
                    t0 / (t0 - t1)
                };
                return Some(h0 + frac * (h1 - h0));
            }
        }
        None
    }

    pub fn tropopause(&self) -> Option<(f64, f64, f64)> {
        self.levels
            .iter()
            .filter(|l| (70.0..=350.0).contains(&l.pres_hpa) && l.temp_c.is_some())
            .min_by(|a, b| a.temp_c.unwrap().total_cmp(&b.temp_c.unwrap()))
            .and_then(|l| Some((l.pres_hpa, l.height_m?, l.temp_c?)))
    }

    pub fn jet_max(&self) -> Option<(f64, f64, f64)> {
        let tropo = self
            .levels
            .iter()
            .filter(|l| (100.0..=500.0).contains(&l.pres_hpa) && l.wind_ms.is_some())
            .max_by(|a, b| a.wind_ms.unwrap().total_cmp(&b.wind_ms.unwrap()));
        let best = tropo.or_else(|| {
            self.levels
                .iter()
                .filter(|l| l.wind_ms.is_some())
                .max_by(|a, b| a.wind_ms.unwrap().total_cmp(&b.wind_ms.unwrap()))
        });
        best.map(|l| {
            (
                l.pres_hpa,
                l.wind_ms.unwrap(),
                l.wind_dir_deg.unwrap_or(0.0),
            )
        })
    }

    /// Measure 6 km from the lowest wind report, accounting for launch
    /// elevation. Interpolate vector components only between observed winds.
    pub fn shear_0_6km_ms(&self) -> Option<f64> {
        let mut winds = self
            .levels
            .iter()
            .filter_map(|l| Some((l.height_m?, l.wind_uv()?)));
        let (base, (u0, v0)) = winds.next()?;
        let target = base + 6000.0;
        let mut lower = (base, (u0, v0));
        for (h, (u, v)) in winds {
            if h >= target {
                let (z, (a, b)) = lower;
                let t = (target - z) / (h - z);
                return Some((a + t * (u - a) - u0).hypot(b + t * (v - b) - v0));
            }
            lower = (h, (u, v));
        }
        None
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Catalog {
    #[serde(default)]
    pub place: usize,
    pub live: bool,
    pub soundings: Vec<Sounding>,
}

impl Catalog {
    pub(crate) fn requested(&self) -> usize {
        GROUPS.get(self.place).map_or(0, |group| group.len())
    }
}

fn bad() -> super::FeedError {
    super::FeedError::new("Invalid atmospheric radiosonde sounding")
}

#[derive(Deserialize)]
struct RaobEnvelope {
    profiles: Vec<RaobProfile>,
}

#[derive(Deserialize)]
struct RaobProfile {
    station: String,
    valid: String,
    profile: Vec<RaobRow>,
}

#[derive(Deserialize)]
struct RaobRow {
    pres: Option<f64>,
    hght: Option<f64>,
    tmpc: Option<f64>,
    dwpc: Option<f64>,
    drct: Option<f64>,
    sknt: Option<f64>,
}

fn parse_raob(body: &str, code: &str, name: &str, ts: &str) -> Result<Sounding, super::FeedError> {
    let doc: RaobEnvelope = serde_json::from_str(body).map_err(|_| bad())?;
    let prof = doc
        .profiles
        .into_iter()
        .find(|p| p.station == code)
        .ok_or_else(bad)?;
    let when = DateTime::parse_from_rfc3339(&prof.valid)
        .map_err(|_| bad())?
        .with_timezone(&Utc);
    if when.format("%Y%m%d%H%M").to_string() != ts {
        return Err(bad());
    }
    unpack(prof, name, true)
}

fn unpack(prof: RaobProfile, name: &str, live: bool) -> Result<Sounding, super::FeedError> {
    let mut levels: Vec<Level> = prof
        .profile
        .into_iter()
        .filter_map(|r| {
            let p = r.pres?;
            if !(5.0..=1100.0).contains(&p) {
                return None;
            }
            Some(Level {
                pres_hpa: p,
                height_m: r.hght.filter(|h| (-500.0..=45_000.0).contains(h)),
                temp_c: r.tmpc.filter(|t| (-110.0..=65.0).contains(t)),
                dew_c: r.dwpc.filter(|d| (-130.0..=45.0).contains(d)),
                wind_dir_deg: r.drct.filter(|d| (0.0..=360.0).contains(d)),
                wind_ms: r
                    .sknt
                    .filter(|s| (0.0..=350.0).contains(s))
                    .map(|k| k * 0.514_444),
                qc_removed: false,
            })
        })
        .collect();
    if levels.len() < 8 {
        return Err(bad());
    }
    levels.sort_by(|a, b| b.pres_hpa.total_cmp(&a.pres_hpa));
    Ok(Sounding {
        station: prof.station,
        name: name.into(),
        valid_utc: prof.valid,
        live,
        levels,
        compare_label: None,
        compare_levels: Vec::new(),
    })
}

fn candidate_synoptic_times(now: DateTime<Utc>) -> [String; 3] {
    let hr = if now.hour() >= 12 { 12 } else { 0 };
    let base = now
        .date_naive()
        .and_hms_opt(hr, 0, 0)
        .expect("valid synoptic hour")
        .and_utc();
    [
        base.format("%Y%m%d%H%M").to_string(),
        (base - Duration::hours(12))
            .format("%Y%m%d%H%M")
            .to_string(),
        (base - Duration::hours(24))
            .format("%Y%m%d%H%M")
            .to_string(),
    ]
}

fn fetch_station(
    agent: &ureq::Agent,
    code: &str,
    name: &str,
    times: &[String; 3],
) -> Result<Sounding, super::FeedError> {
    let mut last_err = bad();
    for ts in times {
        let url = format!("{RAOB_URL}?station={code}&ts={ts}");
        match super::get(agent, &url, LIMIT).and_then(|(b, ..)| parse_raob(&b, code, name, ts)) {
            Ok(s) => return Ok(s),
            Err(e) => last_err = e,
        }
    }
    Err(last_err)
}

pub(super) fn fetch_at(
    agent: &ureq::Agent,
    index: usize,
) -> Result<Arc<Catalog>, super::FeedError> {
    let now = DateTime::from_timestamp(super::now() as i64, 0).ok_or_else(bad)?;
    let times = candidate_synoptic_times(now);
    fetch_group(index, |code, name| fetch_station(agent, code, name, &times))
}

fn fetch_group(
    index: usize,
    mut fetch: impl FnMut(&str, &str) -> Result<Sounding, super::FeedError>,
) -> Result<Arc<Catalog>, super::FeedError> {
    let mut soundings = Vec::new();
    let mut last_err = None;
    for &(code, name) in *GROUPS.get(index).ok_or_else(bad)? {
        match fetch(code, name) {
            Ok(s) => soundings.push(s),
            Err(e) => last_err = Some(e),
        }
    }
    if soundings.is_empty() {
        return Err(last_err.unwrap_or_else(bad));
    }
    Ok(Arc::new(Catalog {
        place: index,
        live: true,
        soundings,
    }))
}

fn igra_item(line: &str, a: usize, b: usize) -> Option<i32> {
    line.get(a..b)?.trim().parse().ok()
}

fn igra_opt(v: i32) -> Option<i32> {
    if v == -8888 || v == -9999 {
        None
    } else {
        Some(v)
    }
}

fn parse_igra_line(line: &str) -> Option<Level> {
    let p = igra_opt(igra_item(line, 9, 15)?)?;
    if !(500..=110_000).contains(&p) {
        return None;
    }
    let h = igra_opt(igra_item(line, 16, 21)?).map(f64::from);
    let t_raw = igra_item(line, 22, 27)?;
    let dp_raw = igra_item(line, 34, 39)?;
    let dir = igra_opt(igra_item(line, 40, 45)?).map(f64::from);
    let spd = igra_opt(igra_item(line, 46, 51)?).map(|v| f64::from(v) * 0.1);
    let temp = igra_opt(t_raw).map(|v| f64::from(v) * 0.1);
    let dew = temp
        .zip(igra_opt(dp_raw))
        .map(|(t, d)| t - f64::from(d) * 0.1);
    Some(Level {
        pres_hpa: f64::from(p) / 100.0,
        height_m: h,
        temp_c: temp,
        dew_c: dew,
        wind_dir_deg: dir,
        wind_ms: spd,
        qc_removed: t_raw == -8888,
    })
}

fn parse_igra(raw: &str) -> Vec<Level> {
    let mut levels: Vec<Level> = raw.lines().skip(1).filter_map(parse_igra_line).collect();
    levels.sort_by(|a, b| b.pres_hpa.total_cmp(&a.pres_hpa));
    levels
}

fn build_heat_dome_ref() -> Arc<Catalog> {
    let before_raw = crate::asset_codec::inflate_zlib_str(BEFORE_IGRA_ZLIB);
    let before = parse_igra(&before_raw);
    drop(before_raw);
    let heat_raw = crate::asset_codec::inflate_zlib_str(HEAT_IGRA_ZLIB);
    let heat = parse_igra(&heat_raw);
    drop(heat_raw);
    Arc::new(Catalog {
        place: 0,
        live: false,
        soundings: vec![
            Sounding {
                station: "KUIL".into(),
                name: "QUILLAYUTE WA (PNW HEAT DOME)".into(),
                valid_utc: "2021-06-28T12:00Z".into(),
                live: false,
                levels: heat.clone(),
                compare_label: Some("2021-06-24 BASELINE".into()),
                compare_levels: before.clone(),
            },
            Sounding {
                station: "KUIL".into(),
                name: "QUILLAYUTE WA (PRE-EVENT)".into(),
                valid_utc: "2021-06-24T12:00Z".into(),
                live: false,
                levels: before,
                compare_label: Some("2021-06-28 HEAT DOME".into()),
                compare_levels: heat,
            },
        ],
    })
}

pub fn reference_heat_dome() -> Arc<Catalog> {
    static REF: OnceLock<Arc<Catalog>> = OnceLock::new();
    Arc::clone(REF.get_or_init(build_heat_dome_ref))
}

fn regional_flights() -> Vec<Arc<Catalog>> {
    let raw = crate::asset_codec::inflate_zlib(include_bytes!("fixtures/sounding/december-2026.z"));
    let mut pairs: std::collections::BTreeMap<String, [RaobProfile; 2]> =
        serde_json::from_slice(&raw).expect("paired IEM soundings");
    let mut catalogs = Vec::new();
    for (place, group) in GROUPS.iter().enumerate().skip(1) {
        let mut soundings = Vec::new();
        for &(code, name) in *group {
            let [active, prior] = pairs.remove(code).expect("regional IEM station");
            assert_eq!(active.station, code);
            assert_eq!(prior.station, code);
            let mut snd = unpack(active, name, false).expect("measured regional sounding");
            let baseline = unpack(prior, name, false).expect("previous day's flight");
            snd.compare_label = Some(baseline.valid_utc);
            snd.compare_levels = baseline.levels;
            soundings.push(snd);
        }
        catalogs.push(Arc::new(Catalog {
            place,
            live: false,
            soundings,
        }));
    }
    assert!(pairs.is_empty());
    catalogs
}

pub(crate) fn reference_at(index: usize) -> Arc<Catalog> {
    static CATALOGS: OnceLock<Vec<Arc<Catalog>>> = OnceLock::new();
    if index == 0 || index >= GROUPS.len() {
        return reference_heat_dome();
    }
    Arc::clone(&CATALOGS.get_or_init(regional_flights)[index - 1])
}

pub(crate) fn demo_at(snapshot: &mut crate::model::Snapshot, index: usize) {
    if index == 0 || index >= GROUPS.len() {
        return demo(snapshot);
    }
    snapshot.source = format!(
        "Iowa Environmental Mesonet RAOB / {} / Dec 20-21 2026 00Z archive",
        PLACES[index].name
    );
    snapshot.sounding = Some(reference_at(index));
}

pub(crate) fn demo(snapshot: &mut crate::model::Snapshot) {
    snapshot.source = "IEM RAOB / NOAA IGRA 2.2 (demo: 2021 PNW Heat Dome)".into();
    snapshot.sounding = Some(reference_heat_dome());
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn heat_dome_igra_fixture_shows_29c_850hpa_and_qc_removed_layer() {
        let cat = reference_heat_dome();
        assert_eq!(cat.soundings.len(), 2);
        let heat = &cat.soundings[0];
        let base = &cat.soundings[1];
        let t_heat = heat.temp_at_hpa(850.0).unwrap();
        let t_base = base.temp_at_hpa(850.0).unwrap();
        assert!((t_heat - 29.3).abs() < 0.2, "got {t_heat}");
        assert!((t_base - 14.9).abs() < 0.2, "got {t_base}");
        assert!(heat.levels.iter().filter(|l| l.qc_removed).count() >= 10);
    }

    #[test]
    fn raob_json_parser_handles_live_payload() {
        let raw = r#"{"profiles":[{"station":"KUIL","valid":"2026-12-18T12:00:00Z","profile":[
            {"pres":1010.0,"hght":62.0,"tmpc":9.8,"dwpc":7.1,"drct":240.0,"sknt":5.0},
            {"pres":925.0,"hght":780.0,"tmpc":5.2,"dwpc":3.1,"drct":250.0,"sknt":18.0},
            {"pres":850.0,"hght":1460.0,"tmpc":0.5,"dwpc":-1.2,"drct":260.0,"sknt":26.0},
            {"pres":700.0,"hght":3010.0,"tmpc":-7.4,"dwpc":-12.0,"drct":265.0,"sknt":42.0},
            {"pres":500.0,"hght":5540.0,"tmpc":-24.1,"dwpc":-31.5,"drct":270.0,"sknt":68.0},
            {"pres":300.0,"hght":9120.0,"tmpc":-49.5,"dwpc":-58.0,"drct":272.0,"sknt":112.0},
            {"pres":250.0,"hght":10350.0,"tmpc":-56.8,"dwpc":null,"drct":270.0,"sknt":124.0},
            {"pres":200.0,"hght":11780.0,"tmpc":-54.2,"dwpc":null,"drct":268.0,"sknt":95.0}
        ]}]}"#;
        let s = parse_raob(raw, "KUIL", "QUILLAYUTE WA", "202612181200").unwrap();
        assert!(parse_raob(raw, "PADQ", "KODIAK AK", "202612181200").is_err());
        assert!(parse_raob(raw, "KUIL", "QUILLAYUTE WA", "202612180000").is_err());
        assert_eq!(s.levels.len(), 8);
        assert!(s.freezing_level_m().is_some());
        assert_eq!(s.tropopause().unwrap().0, 250.0);
        assert!(s.jet_max().unwrap().1 > 60.0);
    }

    #[test]
    fn regional_archive_pairs_every_launch_with_its_own_previous_day() {
        let mut count = 0;
        let mut stations = std::collections::BTreeSet::new();
        for (index, group) in GROUPS.iter().enumerate().skip(1) {
            let mut snap = crate::model::Snapshot::default();
            demo_at(&mut snap, index);
            assert!(snap.source.contains(PLACES[index].name));
            let cat = snap.sounding.unwrap();
            assert_eq!(cat.place, index);
            assert!(!cat.live);
            assert_eq!(cat.soundings.len(), group.len());
            assert!((2..=4).contains(&cat.requested()));
            for (snd, &(code, name)) in cat.soundings.iter().zip(*group) {
                assert!(stations.insert(code));
                assert_eq!(snd.station, code);
                assert_eq!(snd.name, name);
                assert!(!snd.live);
                assert_eq!(snd.valid_utc, "2026-12-21T00:00:00Z");
                assert_eq!(snd.compare_label.as_deref(), Some("2026-12-20T00:00:00Z"));
                for profile in [&snd.levels, &snd.compare_levels] {
                    assert!(profile.len() >= 8);
                    assert!(profile.windows(2).all(|p| p[0].pres_hpa >= p[1].pres_hpa));
                    count += profile.len();
                }
            }
        }
        assert_eq!(stations.len(), 51);
        assert_eq!(count, 16_748);
    }

    #[test]
    fn capture_preserves_units_and_missing_values_across_regions() {
        let site = |id: &str| reference_at(PLACES.iter().position(|p| p.id == id).unwrap());
        let alaska = site("alaska");
        let panc = &alaska.soundings[0];
        assert_eq!(panc.station, "PANC");
        assert_eq!(panc.temp_at_hpa(850.), Some(-15.9));
        let lv = panc.levels.iter().find(|l| l.pres_hpa == 850.).unwrap();
        assert_eq!(lv.wind_ms, Some(9. * 0.514_444));
        assert_eq!(lv.height_m, Some(1311.));
        assert_eq!(site("caribbean").soundings[1].temp_at_hpa(850.), Some(17.8));
        let sw = site("southwest");
        let level = sw.soundings[0]
            .levels
            .iter()
            .find(|l| l.pres_hpa == 850.)
            .unwrap();
        assert_eq!((level.temp_c, level.wind_ms), (None, None));
        assert_eq!(sw.soundings[0].temp_at_hpa(850.), None);
        assert_eq!(sw.soundings[0].temp_at_hpa(838.), Some(14.6));
        assert_eq!(site("sierra").soundings[1].temp_at_hpa(850.), None);
    }

    #[test]
    fn mountain_shear_uses_six_km_above_the_launch_site() {
        let index = PLACES.iter().position(|p| p.id == "southwest").unwrap();
        let mut abq = reference_at(index).soundings[0].clone();
        // 1,619 m launch, with 7,420 and 7,711.37 m bracketing 7,619 m.
        assert!((abq.shear_0_6km_ms().unwrap() - 15.004).abs() < 0.001);
        abq.levels.retain(|l| l.height_m.is_some_and(|h| h < 7619.));
        assert_eq!(abq.shear_0_6km_ms(), None);
    }

    #[test]
    fn fetch_only_asks_for_the_selected_stations_and_keeps_partial_results() {
        let index = PLACES.iter().position(|p| p.id == "alaska").unwrap();
        let mut asked = Vec::new();
        let cat = fetch_group(index, |code, _| {
            asked.push(code.to_owned());
            if code == "PANC" {
                return Err(bad());
            }
            let mut item = reference_at(index).soundings[1].clone();
            item.live = true;
            Ok(item)
        })
        .unwrap();
        assert_eq!(asked, ["PANC", "PADQ"]);
        assert!(cat.live);
        assert_eq!(cat.place, index);
        assert_eq!(cat.requested(), 2);
        assert_eq!(cat.soundings.len(), 1);
        assert_eq!(cat.soundings[0].station, "PADQ");
        assert!(fetch_group(0, |_, _| Err(bad())).is_err());
        assert!(fetch_group(usize::MAX, |_, _| panic!("unexpected network call")).is_err());
    }
}
