use super::{COLS, Cell, DAY, Quake, ROWS};
use crate::places::Place;
use std::sync::LazyLock;

macro_rules! events {
    ($(($key:literal, $usgs:literal, $name:literal, $area:literal, $date:literal, $lat:literal, $lon:literal)),+ $(,)?) => {
        pub(crate) const PLACES: &[Place] = &[$(
            Place::new($key, $name, $area, concat!($date, " / USGS slip model & 7-day catalog"),
                concat!("https://earthquake.usgs.gov/earthquakes/eventpage/", $usgs, "/finite-fault"))
                .coords($lat, $lon).aliases($usgs)
        ),+];
    };
}

events! {
    ("ridgecrest-2019", "ci38457511", "Ridgecrest", "California, USA", "2019-07-06 UTC / M7.1", 35.7695, -117.59933),
    ("kilauea-2018", "hv70116556", "Kilauea", "Hawaii, USA", "2018-05-04 UTC / M6.9", 19.3181667, -154.9996667),
    ("tehuantepec-2017", "us2000ahv0", "Tehuantepec", "Mexico", "2017-09-08 UTC / M8.2", 15.0222, -93.8993),
    ("michoacan-2022", "us7000i9bw", "Michoacan", "Mexico", "2022-09-19 UTC / M7.6", 18.4552, -102.9561),
    ("nippes-2021", "us6000f65h", "Nippes", "Haiti", "2021-08-14 UTC / M7.2", 18.4335, -73.4822),
    ("muisne-2016", "us20005j32", "Muisne", "Ecuador", "2016-04-16 UTC / M7.8", 0.3819, -79.9218),
    ("atiquipa-2024", "us6000n8tq", "Atiquipa", "Peru", "2024-06-28 UTC / M7.2", -15.8277, -74.454),
    ("illapel-2015", "us20003k7a", "Illapel", "Chile", "2015-09-16 UTC / M8.3", -31.5729, -71.6744),
    ("drake-2025", "us7000pwkn", "Drake Passage", "Southern Ocean", "2025-05-02 UTC / M7.4", -56.8094, -68.1019),
    ("al-haouz-2023", "us7000kufc", "Al Haouz", "Morocco", "2023-09-08 UTC / M6.8", 31.058, -8.3847),
    ("samos-2020", "us7000c7y0", "Samos", "Greece, Aegean Sea", "2020-10-30 UTC / M7.0", 37.8973, 26.7838),
    ("zagros-2017", "us2000bmcg", "Zagros Mountains", "Iran / Iraq border", "2017-11-12 UTC / M7.3", 34.9109, 45.9592),
    ("tibet-2025", "us6000pi9w", "Tibetan Plateau", "Tibet, China", "2025-01-07 UTC / M7.1", 28.6036, 87.3781),
    ("kamchatka-2025", "us7000qdyl", "Eastern Kamchatka", "Russia", "2025-07-20 UTC / M7.4", 52.8301, 160.6816),
    ("kumamoto-2016", "us20005iis", "Kumamoto", "Japan", "2016-04-15 UTC / M7.0", 32.7906, 130.7543),
    ("noto-2024", "us6000m0xl", "Noto Peninsula", "Japan", "2024-01-01 UTC / M7.5", 37.4874, 137.271),
    ("hyuganada-2024", "us6000nith", "Hyuganada Sea", "Japan", "2024-08-08 UTC / M7.1", 31.7599, 131.5021),
    ("hualien-2024", "us7000m9g4", "Hualien", "Taiwan", "2024-04-02 UTC / M7.4", 23.8356, 121.5976),
    ("luzon-2022", "us6000i5rd", "Northern Luzon", "Philippines", "2022-07-27 UTC / M7.0", 17.5207, 120.8181),
    ("mindanao-2023", "us7000lff4", "Mindanao", "Philippines", "2023-12-02 UTC / M7.6", 8.5266, 126.4161),
    ("palu-2018", "us1000h3p4", "Palu", "Indonesia", "2018-09-28 UTC / M7.5", -0.2559, 119.8462),
    ("flores-2021", "us6000gc2a", "Flores Sea", "Indonesia", "2021-12-14 UTC / M7.3", -7.6033, 122.2274),
    ("tari-2018", "us2000d7q6", "Tari", "Papua New Guinea", "2018-02-25 UTC / M7.5", -6.0699, 142.7536),
    ("gisborne-2016", "us10006jbi", "Offshore Gisborne", "New Zealand", "2016-09-01 UTC / M7.0", -37.3586, 179.1461),
    ("tonga-2025", "us7000pntq", "Pangai", "Tonga", "2025-03-30 UTC / M7.0", -20.3036, -174.0718),
    ("vanuatu-2024", "us7000nzf3", "Port Vila", "Vanuatu", "2024-12-17 UTC / M7.3", -17.6914, 168.0842),
    ("malango-2022", "us7000irfb", "Malango", "Solomon Islands", "2022-11-22 UTC / M7.0", -9.8198, 159.6033),
}

#[derive(serde::Deserialize)]
pub(super) struct Spec {
    pub id: String,
    pub origin: i64,
    pub magnitude: f32,
    pub main: [f32; 2],
    pub bounds: [f32; 4],
    pub cols: usize,
    pub rows: usize,
    pub width: f32,
    pub strike: f32,
    pub interval: usize,
}

#[derive(serde::Deserialize)]
struct Entry {
    #[serde(flatten)]
    spec: Spec,
    cells: Vec<Cell>,
    increments: Vec<i32>,
    quakes: Vec<Quake>,
}

impl Entry {
    fn decode(self) -> Archive {
        let mut value = 0;
        let rate = self
            .increments
            .into_iter()
            .map(|step| {
                value += step;
                value as f32 / 1_000_000.
            })
            .collect();
        Archive::new(self.spec, self.cells, rate, self.quakes)
    }
}

pub(super) fn get(index: usize) -> &'static Archive {
    static EXTRA: LazyLock<Vec<Archive>> = LazyLock::new(|| {
        let bytes = crate::asset_codec::inflate_zlib(include_bytes!(concat!(
            env!("WORLDDATA_FIXTURES_DIR"),
            "/ridgecrest/ruptures.json.z"
        )));
        let entries: Vec<Entry> =
            serde_json::from_slice(&bytes).expect("USGS finite fault archive");
        assert!(
            entries
                .iter()
                .map(|e| e.spec.id.as_str())
                .eq(PLACES[1..].iter().map(|p| p.id))
        );
        entries.into_iter().map(Entry::decode).collect()
    });
    if index == 0 {
        super::ridgecrest()
    } else {
        &EXTRA[index - 1]
    }
}

pub(super) struct Archive {
    pub spec: Spec,
    pub cells: Vec<Cell>,
    pub rate: Vec<f32>,
    pub quakes: Vec<Quake>,
    pub max_quake: usize,
    pub counts: [u16; 28],
    pub max_cell: usize,
    pub max_onset: f32,
    pub max_slip: f32,
    pub depths: [f32; 2],
    pub magnitudes: [f32; 2],
    pub cutoff_ms: i64,
}
impl Archive {
    pub(super) fn ridgecrest(cells: Vec<Cell>, rate: Vec<f32>, quakes: Vec<Quake>) -> Self {
        let spec = Spec {
            id: PLACES[0].id.to_owned(),
            origin: 1_562_383_193_040,
            magnitude: 7.1,
            main: [-117.599_33, 35.7695],
            bounds: [-118.45, -117.05, 35.1, 36.5],
            cols: COLS,
            rows: ROWS,
            width: 26.76,
            strike: 139.,
            interval: 200,
        };
        let mut archive = Self::new(spec, cells, rate, quakes);
        // Preserve the original color keys and catalog cutoff tolerance.
        archive.depths = [-1.32, 29.68];
        archive.magnitudes = [2.5, 5.5];
        archive.cutoff_ms = 1000;
        archive
    }
    fn new(spec: Spec, cells: Vec<Cell>, rate: Vec<f32>, quakes: Vec<Quake>) -> Self {
        assert_eq!(cells.len(), spec.cols * spec.rows);
        let max_quake = quakes
            .iter()
            .enumerate()
            .max_by(|(_, a), (_, b)| a.mag.total_cmp(&b.mag))
            .unwrap()
            .0;
        let max_cell = cells
            .iter()
            .enumerate()
            .max_by(|(_, a), (_, b)| a.slip.total_cmp(&b.slip))
            .unwrap()
            .0;
        let max_slip = (cells[max_cell].slip * 100.).ceil() / 100.;
        let max_onset = cells.iter().map(|s| s.onset).fold(0., f32::max).ceil();
        let mut counts = [0_u16; 28];
        for q in &quakes {
            counts[(q.time / (DAY / 4)).clamp(0, 27) as usize] += 1;
        }
        let min = quakes.iter().map(|q| q.depth).fold(0., f32::min).floor();
        let max = quakes.iter().map(|q| q.depth).fold(0., f32::max).ceil();
        let magnitudes = [2.5, quakes[max_quake].mag.ceil()];
        Self {
            spec,
            cells,
            rate,
            quakes,
            counts,
            max_quake,
            max_cell,
            max_slip,
            max_onset,
            depths: [min, max],
            magnitudes,
            cutoff_ms: 0,
        }
    }
    pub fn n_until(&self, day: usize) -> usize {
        self.quakes
            .partition_point(|q| q.time <= day as i64 * DAY + self.cutoff_ms)
    }
    pub fn quake_day(&self, q: &Quake) -> usize {
        ((q.time - self.cutoff_ms - 1).max(0) / DAY + 1).min(7) as usize
    }
    pub fn seconds(&self, frame: usize) -> f32 {
        (frame * self.spec.interval) as f32 / 1000.
    }
    pub fn steps(&self) -> usize {
        self.rate.len() - 1
    }
    pub fn duration(&self) -> f32 {
        self.seconds(self.steps())
    }
    pub fn compass(&self) -> (&'static str, &'static str) {
        let rose = ["N", "NE", "E", "SE", "S", "SW", "W", "NW"];
        let i = (self.spec.strike / 45.).round() as usize;
        (rose[(i + 4) % 8], rose[i % 8])
    }
}
