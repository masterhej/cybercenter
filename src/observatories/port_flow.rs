//! Monthly or quarterly port throughput, with direction and load status where reported.
use crate::{
    holo::{
        cache::{self, BackdropKey},
        color_rgb,
        fb::PixelFb,
        stage25d::{self, Box3D, StageBox25},
    },
    input::OrbitCamera,
    keymap::WidgetOp,
    places::Place,
    scenes::SceneState,
    theme::{self, AMBER, BAR, CORAL, MINT, MUTED, TEAL, bold, fg, row, write},
};
use ratatui::{buffer::Buffer, layout::Rect};
use std::sync::OnceLock;

use super::display::{self, MONTHS, Pane, fill, inks, label, line, px, quad};
pub(super) const BANDS: (u16, u16) = (3, 1);
pub(super) const KEYS: crate::keymap::WidgetKeys =
    super::keys("Series", "Period", "Change", "Oct/Q4 2024", Some("Year"));
pub(super) const SOURCES: &[&str] = &[
    "PORT CONTAINER FLOW / MONTHS OR QUARTERS 2019-2025",
    URL,
    "Compare TEU with the same month or quarter a year earlier. Total uses reported throughput or the sum of available lanes. Coverage varies by port.",
];

impl Ctrl {
    pub(super) fn is_3d(self) -> bool {
        true
    }
}

const URL: &str = "https://portoflosangeles.org/business/statistics/container-statistics";
const TIPC: &str = "https://data.gov.tw/en/datasets/8368";
const STATFIN: &str = "https://pxdata.stat.fi/PxWeb/pxweb/en/StatFin/StatFin__uvliik/12iy.px/";
const FINLAND: &str = "Foreign imports and exports, no load split / monthly TEU 2019-2025";
const FIGS: &str = "https://mot-analytics.gitlab.io/insights-and-analytics/figs/containers/figs-dashboard/main.html";
const P048: &str = "https://www.observatoriologistico.cl/datos/contenedores-transferidos-en-terminales-estatales-mensualizado";
const HANDLING: &str = "Loaded and empty movements / monthly TEU 2019-2025";
const FOUR: &str = "Loaded and empty imports and exports / monthly TEU 2019-2025";
const TWO: &str = "Inbound and outbound, no load split / monthly TEU 2019-2025";
const NZ: &str = "FIGS imports and exports, full and empty / monthly TEU 2019-2025";
const ESTAT: &str = "https://www.e-stat.go.jp/stat-search/files?page=1&layout=datalist&toukei=00600280&tstat=000001135203&cycle=0&tclass1val=0";
const fn mlit(
    id: &'static str,
    name: &'static str,
    region: &'static str,
    aliases: &'static str,
) -> Place {
    Place::new(
        id,
        name,
        region,
        "Foreign trade, no load split / monthly TEU 2019-2025",
        ESTAT,
    )
    .aliases(aliases)
}

// Approximate harbor references. See the fixture notes for WPI numbers and multi-port coverage.
const MONTHLY: &[Place] = &[
    Place::new("los-angeles", "Los Angeles", "California, USA", FOUR, URL)
        .coords(33.75, -118.25)
        .aliases("LA, POLA, San Pedro, Wilmington, Terminal Island"),
    Place::new(
        "seattle-tacoma",
        "Seattle / Tacoma",
        "Washington, USA",
        "NWSA international only / monthly TEU 2019-2025 / Seattle pin",
        "https://www.nwseaportalliance.com/about-us/cargo-statistics",
    )
    .coords(47.6, -122.333)
    .aliases("NWSA, Northwest Seaport Alliance, Puget Sound"),
    Place::new(
        "houston",
        "Houston",
        "Texas, USA",
        "Port Houston facilities, includes estimates / monthly TEU 2019-2025",
        "https://porthouston.com/about/our-port/statistics/",
    )
    .coords(29.75, -95.283)
    .aliases("Bayport, Barbours Cut"),
    Place::new(
        "savannah",
        "Savannah",
        "Georgia, USA",
        "All terminals, whole TEU / monthly 2019-2025",
        "https://gaports.com/sales/by-the-numbers/",
    )
    .coords(32.083, -81.083),
    Place::new(
        "virginia",
        "Port of Virginia",
        "Virginia, USA",
        "Loaded and empty containers / monthly TEU 2019-2025 / Norfolk pin",
        "https://operations.portofvirginia.com/port-statistics/",
    )
    .coords(36.85, -76.3)
    .aliases("Norfolk, Portsmouth, Hampton Roads"),
    Place::new(
        "baltimore",
        "Baltimore",
        "Maryland, USA",
        "MPA public terminals / monthly TEU 2019-2025",
        "https://opendata.maryland.gov/Transportation/Maryland-Port-Administration-General-Cargo/2ir4-626w",
    )
    .coords(39.267, -76.583),
    Place::new("kaohsiung", "Kaohsiung", "Taiwan", TWO, TIPC)
        .coords(22.617, 120.25)
        .aliases("Kao-Hsiung"),
    Place::new("keelung", "Keelung", "Taiwan", TWO, TIPC)
        .coords(25.133, 121.767)
        .aliases("Chi-Lung"),
    Place::new("taichung", "Taichung", "Taiwan", TWO, TIPC)
        .coords(24.3, 120.5)
        .aliases("Tai-Chung"),
    Place::new("taipei", "Taipei", "Taiwan", TWO, TIPC)
        .coords(25.16, 121.36)
        .aliases("Bali District, New Taipei"),
    Place::new("tauranga", "Tauranga", "New Zealand", NZ, FIGS).coords(-37.633, 176.167),
    Place::new("napier", "Napier", "New Zealand", NZ, FIGS).coords(-39.483, 176.917),
    Place::new("wellington", "Wellington", "New Zealand", NZ, FIGS)
        .coords(-41.283, 174.783)
        .aliases("CentrePort, Port Nicholson"),
    Place::new("nelson", "Nelson", "New Zealand", NZ, FIGS).coords(-41.267, 173.267),
    Place::new("lyttelton", "Lyttelton", "New Zealand", NZ, FIGS)
        .coords(-43.607, 172.718)
        .aliases("Christchurch"),
    Place::new("otago", "Port Otago", "New Zealand", NZ, FIGS)
        .coords(-45.817, 170.633)
        .aliases("Dunedin, Port Chalmers, Otago Harbour"),
    Place::new("bluff", "Bluff", "New Zealand", NZ, FIGS)
        .coords(-46.6, 168.333)
        .aliases("South Port"),
    Place::new("arica", "Arica", "Chile", HANDLING, P048)
        .coords(-18.467, -70.333)
        .aliases("TPA"),
    Place::new("iquique", "Iquique", "Chile", HANDLING, P048)
        .coords(-20.2, -70.167)
        .aliases("EPI, ITI"),
    Place::new(
        "antofagasta-ati",
        "Antofagasta ATI",
        "Chile",
        "ATI terminal only / monthly TEU 2019-2025",
        P048,
    )
    .coords(-23.65, -70.417),
    Place::new("valparaiso", "Valparaiso", "Chile", HANDLING, P048)
        .coords(-33.033, -71.617)
        .aliases("TPS, TPV, Valparaíso"),
    Place::new("san-antonio", "San Antonio", "Chile", HANDLING, P048)
        .coords(-33.583, -71.617)
        .aliases("STI, DP World"),
    Place::new(
        "talcahuano",
        "Talcahuano / San Vicente",
        "Chile",
        "Terminal movements / monthly TEU 2019-2025 / San Vicente pin",
        P048,
    )
    .coords(-36.733, -73.167)
    .aliases("SVTI, TTP"),
    Place::new(
        "punta-arenas-cat",
        "Punta Arenas CAT",
        "Chile",
        "Mardones terminal only / monthly TEU 2019-2025",
        P048,
    )
    .coords(-53.125, -70.856)
    .aliases("Austral, Jose de los Santos Mardones, Bahia Catalina"),
    Place::new(
        "yokohama",
        "Yokohama",
        "Japan",
        "Foreign trade / monthly TEU 2019-2025 / 2025 provisional",
        "https://www.city.yokohama.lg.jp/city-info/yokohamashi/yokohamako/kkihon/tokei/ypopendata/index.html",
    )
    .coords(35.45, 139.583)
    .aliases("Kanagawa, Tokyo Bay, 横浜"),
    mlit("tokyo", "Tokyo", "Tokyo, Japan", "東京, Tokyo Bay").coords(35.667, 139.75),
    mlit("nagoya", "Nagoya", "Aichi, Japan", "名古屋").coords(35.067, 136.867),
    mlit("osaka", "Osaka", "Osaka, Japan", "大阪").coords(34.65, 135.433),
    mlit("kobe", "Kobe", "Hyogo, Japan", "神戸").coords(34.65, 135.183),
    mlit("hakata", "Hakata", "Fukuoka, Japan", "博多").coords(33.6, 130.4),
    mlit("kitakyushu", "Kitakyushu", "Fukuoka, Japan", "北九州, Moji").coords(33.95, 130.967),
    mlit("shimizu", "Shimizu", "Shizuoka, Japan", "清水").coords(35.017, 138.5),
    mlit("tomakomai", "Tomakomai", "Hokkaido, Japan", "苫小牧").coords(42.633, 141.633),
    mlit("yokkaichi", "Yokkaichi", "Mie, Japan", "四日市").coords(34.967, 136.633),
    mlit("hiroshima", "Hiroshima", "Hiroshima, Japan", "広島").coords(34.35, 132.467),
    mlit("niigata", "Niigata", "Niigata, Japan", "新潟, Niigata East, Higashi")
        .coords(38.017, 139.233),
    mlit("sendai-shiogama", "Sendai-Shiogama", "Miyagi, Japan", "仙台塩釜, Siogama")
        .coords(38.317, 141.033),
    mlit("mizushima", "Mizushima", "Okayama, Japan", "水島, Kurashiki").coords(34.5, 133.75),
    mlit("kawasaki", "Kawasaki", "Kanagawa, Japan", "川崎, Tokyo Bay").coords(35.5, 139.767),
    mlit("shibushi", "Shibushi", "Kagoshima, Japan", "志布志").coords(31.467, 131.1),
    mlit("mishima-kawanoe", "Mishima-Kawanoe", "Ehime, Japan", "三島川之江").coords(34.0, 133.55),
    mlit("fukuyama", "Fukuyama", "Hiroshima, Japan", "福山").coords(34.433, 133.433),
    mlit("fushiki-toyama", "Fushiki-Toyama", "Toyama, Japan", "伏木富山").coords(36.767, 137.133),
    mlit("kanazawa", "Kanazawa", "Ishikawa, Japan", "金沢").coords(36.617, 136.6),
    mlit("imari", "Imari", "Saga, Japan", "伊万里").coords(33.283, 129.883),
    mlit("akita", "Akita", "Akita, Japan", "秋田, Akita Funakawa").coords(39.781, 140.015),
    mlit("chiba", "Chiba", "Chiba, Japan", "千葉, Tokyo Bay").coords(35.583, 140.067),
    mlit("shimonoseki", "Shimonoseki", "Yamaguchi, Japan", "下関").coords(33.933, 130.933),
    mlit("takamatsu", "Takamatsu", "Kagawa, Japan", "高松").coords(34.35, 134.05),
    mlit("matsuyama", "Matsuyama", "Ehime, Japan", "松山").coords(33.85, 132.7),
    mlit("oita", "Oita", "Oita, Japan", "大分").coords(33.25, 131.667),
    mlit("hachinohe", "Hachinohe", "Aomori, Japan", "八戸").coords(40.533, 141.55),
    mlit("tsuruga", "Tsuruga", "Fukui, Japan", "敦賀").coords(35.65, 136.067),
    mlit("iwakuni", "Iwakuni", "Yamaguchi, Japan", "岩国").coords(34.183, 132.25),
    mlit("naoetsu", "Naoetsu", "Niigata, Japan", "直江津, Joetsu").coords(37.183, 138.25),
    mlit("sakai-senboku", "Sakai-Senboku", "Osaka, Japan", "堺泉北, Sakai Semboku")
        .coords(34.55, 135.433),
    mlit("ibaraki", "Ibaraki", "Ibaraki, Japan", "茨城, Hitachinaka, Hitachi, Oarai")
        .coords(36.422, 140.63),
    mlit("sakai", "Sakai", "Tottori, Japan", "境, Sakaiminato").coords(35.55, 133.25),
    mlit("imabari", "Imabari", "Ehime, Japan", "今治").coords(34.067, 133.017),
    mlit("kushiro", "Kushiro", "Hokkaido, Japan", "釧路").coords(42.983, 144.367),
    mlit("onahama", "Onahama", "Fukushima, Japan", "小名浜, Iwaki").coords(36.933, 140.9),
    mlit("yatsushiro", "Yatsushiro", "Kumamoto, Japan", "八代").coords(32.5, 130.533),
    mlit("hososhima", "Hososhima", "Miyazaki, Japan", "細島").coords(32.433, 131.667),
    mlit("mikawa", "Mikawa", "Aichi, Japan", "三河").coords(34.717, 137.3),
    mlit("sakata", "Sakata", "Yamagata, Japan", "酒田").coords(38.933, 139.817),
    mlit("sendai", "Sendai", "Kagoshima, Japan", "川内, Satsumasendai").coords(31.857, 130.187),
    mlit("mitajiri-nakanoseki", "Mitajiri-Nakanoseki", "Yamaguchi, Japan", "三田尻中関, Hofu")
        .coords(34.0, 131.543),
    mlit("maizuru", "Maizuru", "Kyoto, Japan", "舞鶴").coords(35.517, 135.333),
    mlit("tokushima-komatsushima", "Tokushima-Komatsushima", "Tokushima, Japan", "徳島小松島")
        .coords(34.017, 134.6),
    mlit("otaru", "Otaru", "Hokkaido, Japan", "小樽").coords(43.2, 141.017),
    mlit("kochi", "Kochi", "Kochi, Japan", "高知").coords(33.5, 133.567),
    mlit("kumamoto", "Kumamoto", "Kumamoto, Japan", "熊本").coords(32.757, 130.565),
    mlit("nagasaki", "Nagasaki", "Nagasaki, Japan", "長崎").coords(32.717, 129.85),
    mlit("hamada", "Hamada", "Shimane, Japan", "浜田").coords(34.9, 132.083),
    mlit("kamaishi", "Kamaishi", "Iwate, Japan", "釜石").coords(39.267, 141.9),
    Place::new(
        "koper",
        "Koper (monthly)",
        "Slovenia",
        "SURS arrivals and departures / converted to TEU / monthly 2019-2025",
        "https://pxweb.stat.si/SiStatData/pxweb/en/Data/-/2219407S.px",
    )
    .coords(45.55, 13.733)
    .aliases("Luka Koper, Capodistria, Adriatic"),
    Place::new(
        "singapore",
        "Singapore",
        "Singapore",
        "MPA total throughput / monthly TEU 2019-2025",
        "https://data.gov.sg/datasets/d_da030f7028200d19ffcbe4a2d71af39c/view",
    )
    .coords(1.283, 103.85)
    .aliases("Keppel Harbour, Pasir Panjang, Tuas, PSA"),
    Place::new(
        "hong-kong",
        "Hong Kong",
        "Hong Kong SAR, China",
        "All terminals / total monthly TEU 2019-2025 / nearest 1,000",
        "https://data.gov.hk/en-data/dataset/hk-tlb-tlb-mpb/resource/342f3752-d2d0-41f2-9083-c924f9915777",
    )
    .coords(22.267, 114.2)
    .aliases("Kwai Tsing, Victoria Harbour"),
    Place::new("hanko", "Hanko", "Finland", FINLAND, STATFIN)
        .coords(59.817, 22.95)
        .aliases("FIHKO, Hango"),
    Place::new("kemi", "Kemi", "Finland", FINLAND, STATFIN)
        .coords(65.733, 24.567)
        .aliases("FIKEM, Ajos"),
    Place::new("kokkola", "Kokkola", "Finland", FINLAND, STATFIN)
        .coords(63.85, 23.017)
        .aliases("FIKOK, Ykspihlaja, Karleby"),
    Place::new("oulu", "Oulu", "Finland", FINLAND, STATFIN)
        .coords(65.017, 25.4)
        .aliases("FIOUL, Uleaborg"),
];

const QUARTERLY: &[Place] = &include!(concat!(
    env!("WORLDDATA_FIXTURES_DIR"),
    "/port_flow/eu-places.in"
));
pub(crate) const PLACES: &[Place] = &{
    let mut all = [MONTHLY[0]; MONTHLY.len() + QUARTERLY.len()];
    let mut i = 0;
    while i < MONTHLY.len() {
        all[i] = MONTHLY[i];
        i += 1;
    }
    while i < all.len() {
        all[i] = QUARTERLY[i - MONTHLY.len()];
        i += 1;
    }
    all
};
const QUARTERS: [&str; 4] = ["Q1", "Q2", "Q3", "Q4"];
const TOTAL: usize = 4;

const TAG: u16 = Ctrl::TAG;
const ANCHOR: usize = 9;
const LANES: [&str; 4] = [
    "LOADED IMPORT",
    "EMPTY IMPORT",
    "LOADED EXPORT",
    "EMPTY EXPORT",
];
const RACK_LABELS: [&str; 4] = ["IN / LOADED", "IN / EMPTY", "OUT / LOADED", "OUT / EMPTY"];
type Amount = i64; // hundredths of twenty-foot equivalent units
const FIRST: usize = 2019;
const YEARS: usize = 7;
#[derive(Clone, Copy, Default)]
struct Record {
    lanes: [Amount; 4],
    flagged: bool,
}
type P = (f32, f32);
type Ink = [u8; 3];
const KTEU: Amount = 100_000;
type Series = [Vec<Record>; YEARS];
struct Archive {
    records: Series,
    lanes: usize,
    split: Scale,
    total: Scale,
}

impl Archive {
    fn new(records: Series, lanes: usize) -> Self {
        Self {
            split: Scale::new(&records, lanes),
            total: Scale::new(&records, 0),
            records,
            lanes,
        }
    }
}

impl Record {
    fn amount(self, lane: usize) -> Amount {
        if lane == TOTAL {
            self.lanes.iter().sum()
        } else {
            self.lanes[lane]
        }
    }
}

// Each scale stays fixed across the seven years. Summed throughput has a separate axis.
struct Scale {
    volume: Amount,
    change: Amount,
    tier: Amount,
}
impl Scale {
    fn new(records: &Series, lanes: usize) -> Self {
        let mut peak = 0;
        let mut change = 0;
        let range = if lanes == 0 {
            TOTAL..TOTAL + 1
        } else {
            0..lanes
        };
        for (year, periods) in records.iter().enumerate() {
            for (i, record) in periods.iter().enumerate() {
                for lane in range.clone() {
                    let value = record.amount(lane);
                    peak = peak.max(value);
                    if year > 0 {
                        let old = records[year - 1][i].amount(lane);
                        change = change.max((value - old).abs());
                    }
                }
            }
        }
        let step = match peak {
            0..25_000 => KTEU / 100,
            25_000..500_000 => KTEU / 10,
            _ => KTEU,
        };
        let tier = ((peak + 5 * step - 1) / (5 * step)).max(1) * step;
        Self {
            volume: tier * 5,
            change: ((change + step - 1) / step).max(1) * step,
            tier,
        }
    }
    fn norm(&self, n: Amount, delta: bool) -> f32 {
        if delta {
            0.5 + 0.5 * n as f32 / self.change as f32
        } else {
            n as f32 / self.volume as f32
        }
    }
}

fn axis(n: Amount) -> String {
    if n % KTEU == 0 {
        format!("{}k", n / KTEU)
    } else {
        (n / 100).to_string()
    }
}

fn cents(raw: &str) -> Amount {
    let (units, part) = raw.split_once('.').expect("two decimal places");
    assert_eq!(part.len(), 2);
    assert!(units.bytes().all(|b| b.is_ascii_digit()) && part.bytes().all(|b| b.is_ascii_digit()));
    units.parse::<Amount>().unwrap() * 100 + part.parse::<Amount>().unwrap()
}

fn read_record(row: &str, date: &str, lanes: usize) -> Record {
    let mut fields = row.split(',');
    assert_eq!(fields.next(), Some(date));
    let mut record = Record::default();
    let offset = match lanes {
        4 => 0,
        2 => 4,
        1 => 6,
        _ => unreachable!(),
    };
    for _ in 0..offset {
        assert_eq!(fields.next(), Some(""));
    }
    for value in &mut record.lanes[..lanes] {
        let raw = fields.next().unwrap();
        *value = if date.contains('Q') {
            raw.parse::<Amount>().unwrap() * 100
        } else {
            cents(raw)
        };
        assert!(*value >= 0);
    }
    record.flagged = match fields.next_back() {
        Some("1") => true,
        Some("0") => false,
        _ => panic!("invalid archive flag"),
    };
    assert!(fields.all(|v| v.is_empty()));
    record
}

fn los_angeles() -> Archive {
    let csv = archive_text!("port_flow/portla-flow.csv");
    let mut rows = csv.lines().skip(1);
    let records = std::array::from_fn(|y| {
        (1..=12)
            .map(|m| read_record(rows.next().unwrap(), &format!("{}-{m:02}", FIRST + y), 4))
            .collect()
    });
    assert!(rows.next().is_none());
    // Preserve the original Los Angeles scale and 100k tiers.
    let mut la = Archive::new(records, 4);
    la.split = Scale {
        volume: 550 * KTEU,
        change: 280 * KTEU,
        tier: 100 * KTEU,
    };
    la
}

fn archive(csv: &str, places: &[Place], periods: usize) -> Vec<Archive> {
    let mut rows = csv.lines().skip(1).peekable();
    let mut ports = Vec::with_capacity(places.len());
    for place in places {
        let lanes = match rows
            .peek()
            .unwrap()
            .split(',')
            .skip(2)
            .position(|s| !s.is_empty())
        {
            Some(0) => 4,
            Some(4) => 2,
            Some(6) => 1,
            _ => panic!("missing throughput"),
        };
        let records = std::array::from_fn(|y| {
            (1..=periods)
                .map(|period| {
                    let (id, row) = rows.next().unwrap().split_once(',').unwrap();
                    assert_eq!(id, place.id);
                    let year = FIRST + y;
                    let date = if periods == 4 {
                        format!("{year}-Q{period}")
                    } else {
                        format!("{year}-{period:02}")
                    };
                    read_record(row, &date, lanes)
                })
                .collect()
        });
        ports.push(Archive::new(records, lanes));
    }
    assert!(rows.next().is_none());
    ports
}

fn other_ports() -> Vec<Archive> {
    archive(&archive_text!("port_flow/ports.csv"), &MONTHLY[1..], 12)
}
fn quarterly_ports() -> Vec<Archive> {
    let csv = crate::asset_codec::inflate_zlib_str(include_bytes!(concat!(
        env!("WORLDDATA_FIXTURES_DIR"),
        "/port_flow/eu-quarters.z"
    )));
    archive(&csv, QUARTERLY, 4)
}

impl Ctrl {
    fn data(self) -> &'static Archive {
        static LA: OnceLock<Archive> = OnceLock::new();
        static PORTS: OnceLock<Vec<Archive>> = OnceLock::new();
        static EU: OnceLock<Vec<Archive>> = OnceLock::new();
        match self.port as usize {
            0 => LA.get_or_init(los_angeles),
            i if i < MONTHLY.len() => &PORTS.get_or_init(other_ports)[i - 1],
            i => &EU.get_or_init(quarterly_ports)[i - MONTHLY.len()],
        }
    }
    fn place(self) -> Place {
        PLACES[self.port as usize]
    }
    pub(super) fn locate(&mut self, index: usize) {
        let port = if index < PLACES.len() {
            index as u16
        } else {
            0
        };
        if self.port != port {
            let old = self.data().lanes;
            let periods = self.periods();
            self.port = port;
            self.period = self.period * self.periods() / periods;
            let lanes = self.data().lanes;
            self.lane = if lanes == 1 || self.total() {
                TOTAL
            } else {
                self.lane * lanes / old
            };
        }
    }
    fn quarterly(self) -> bool {
        self.port as usize >= MONTHLY.len()
    }
    fn periods(self) -> usize {
        self.labels().len()
    }
    fn labels(self) -> &'static [&'static str] {
        if self.quarterly() { &QUARTERS } else { &MONTHS }
    }
    fn frequency(self) -> &'static str {
        if self.quarterly() {
            "QUARTERLY"
        } else {
            "MONTHLY"
        }
    }
    fn center(self, i: usize) -> f32 {
        (i as f32 + 0.5) / self.periods() as f32
    }
    fn total(self) -> bool {
        self.lane == TOTAL
    }
    fn scale(self) -> &'static Scale {
        if self.total() {
            &self.data().total
        } else {
            &self.data().split
        }
    }
    fn visible(self) -> usize {
        if self.total() { 1 } else { self.data().lanes }
    }
    fn next_lane(self, d: i8) -> usize {
        let lanes = self.data().lanes;
        if lanes == 1 {
            return TOTAL;
        }
        let i = self.lane.min(lanes);
        let next = (i as i16 + i16::from(d)).rem_euclid(lanes as i16 + 1) as usize;
        if next == lanes { TOTAL } else { next }
    }
    // These tables describe inbound and outbound handling, including domestic traffic.
    fn movements(self) -> bool {
        self.quarterly() || matches!(self.place().region, "Chile" | "Slovenia")
    }
    fn lane_name(self) -> &'static str {
        if self.total() {
            "TOTAL"
        } else if self.data().lanes == 2 {
            ["INBOUND", "OUTBOUND"][self.lane]
        } else if self.movements() {
            [
                "LOADED INBOUND",
                "EMPTY INBOUND",
                "LOADED OUTBOUND",
                "EMPTY OUTBOUND",
            ][self.lane]
        } else {
            LANES[self.lane]
        }
    }
    fn racks(self) -> &'static [&'static str] {
        if self.total() {
            &["TOTAL"]
        } else if self.data().lanes == 2 {
            &["INBOUND", "OUTBOUND"]
        } else {
            &RACK_LABELS
        }
    }
    fn records(self) -> [Record; 2] {
        let data = &self.data().records;
        [
            data[self.year - 1][self.period],
            data[self.year][self.period],
        ]
    }
    fn totals(self) -> [Amount; 2] {
        self.records().map(|r| r.amount(TOTAL))
    }
    fn amounts(self, lane: usize) -> [Amount; 2] {
        self.records().map(|r| r.amount(lane))
    }
    fn flagged(self) -> bool {
        self.records().iter().any(|r| r.flagged)
    }
    fn year(self) -> usize {
        FIRST + self.year
    }
}
fn spread([a, b]: [Amount; 2]) -> Amount {
    b - a
}
fn ratio(a: Amount, b: Amount) -> f64 {
    a as f64 / b as f64
}
fn receipt(n: Amount, sign: bool) -> String {
    let a = n.unsigned_abs();
    let whole = (a / 100).to_string();
    let sep = if n < 0 {
        "-"
    } else if sign {
        "+"
    } else {
        ""
    };
    let mut s = sep.to_owned();
    for (i, b) in whole.bytes().enumerate() {
        if i > 0 && (whole.len() - i).is_multiple_of(3) {
            s.push(',');
        }
        s.push(char::from(b));
    }
    s.push_str(&format!(".{:02}", a % 100));
    s
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) enum Pick {
    Lane(usize),
    Period(usize),
    Year(usize),
}
#[derive(Clone, Copy, Debug, Eq, PartialEq, Hash)]
pub(crate) struct Ctrl {
    port: u16,
    lane: usize,
    period: usize,
    year: usize,
    delta: bool,
    tour: Option<u64>,
}
impl Default for Ctrl {
    fn default() -> Self {
        Self {
            port: 0,
            lane: 3,
            period: ANCHOR,
            year: 5,
            delta: false,
            tour: None,
        }
    }
}
impl Ctrl {
    fn resolved(self, tick: u64) -> Self {
        self.tour.map_or(self, |t| Self {
            period: (self.period + ((tick.saturating_sub(t) / 29) % 12) as usize) % self.periods(),
            ..self
        })
    }
    pub(super) fn set(&mut self, p: Pick, tick: u64) {
        *self = self.resolved(tick);
        self.tour = None;
        match p {
            Pick::Lane(i) => {
                self.lane = if self.data().lanes == 1 || i >= self.data().lanes {
                    TOTAL
                } else {
                    i
                }
            }
            Pick::Period(m) => self.period = m.min(self.periods() - 1),
            Pick::Year(i) => self.year = i.clamp(1, YEARS - 1),
        }
    }
    pub(super) fn action(&mut self, op: WidgetOp, tick: u64) {
        let c = self.resolved(tick);
        match op {
            WidgetOp::Tab(d) => self.set(Pick::Lane(c.next_lane(d)), tick),
            WidgetOp::Item(d) => {
                self.set(Pick::Period(c.period.saturating_add_signed(d.into())), tick)
            }
            WidgetOp::Verb => {
                self.set(Pick::Period(ANCHOR * self.periods() / 12), tick);
                self.year = 5;
            }
            WidgetOp::Zoom(d) => self.set(Pick::Year(c.year.saturating_add_signed(d.into())), tick),
            WidgetOp::View => self.delta = !self.delta,
            WidgetOp::Tour => {
                *self = c;
                self.tour = self.tour.is_none().then_some(tick);
            }
            _ => {}
        }
    }
}

const YARD: Pane = Pane(0.026, 0.124, 0.308, 0.548);
const RACK: Pane = Pane(0.329, 0.175, 0.953, 0.624);
const TRACK: Pane = Pane(0.498, 0.175, 0.790, 0.624);
const HISTORY: Pane = Pane(0.08, 0.750, 0.950, 0.894);
fn stride(c: Ctrl) -> f32 {
    (RACK.3 - RACK.1) / c.visible() as f32
}
fn y(c: Ctrl, lane: usize) -> f32 {
    RACK.1 + (lane as f32 + 0.5) * stride(c)
}
fn border(f: &mut PixelFb, b: Pane, ink: Ink, a: f32) {
    let q = [b.pt(0., 0.), b.pt(1., 0.), b.pt(1., 1.), b.pt(0., 1.)];
    for i in 0..4 {
        line(f, q[i], q[(i + 1) % 4], ink, a);
    }
}
fn at(p: P, q: P, s: f32) -> P {
    (p.0 + (q.0 - p.0) * s, p.1 + (q.1 - p.1) * s)
}
fn add(p: P, q: P) -> P {
    (p.0 + q.0, p.1 + q.1)
}

// A paired stack per reported lane, on the port's fixed scale.
fn pose(cam: OrbitCamera) -> (f32, f32) {
    display::angles(
        -0.43 + cam.yaw_off * 0.48,
        (0.52 + cam.pitch_off * 0.36).clamp(0.25, 0.91),
    )
}
fn stage(angles: (f32, f32), w: usize, h: usize) -> StageBox25 {
    let (w, h) = (w as f32, h as f32);
    StageBox25::fit(
        angles.0,
        angles.1,
        12.,
        Box3D::new(-2., 2., 0., 1.98, -1., 1.),
        [YARD.0 * w, YARD.1 * h, (1. - YARD.2) * w, (1. - YARD.3) * h],
        w,
        h,
    )
}
#[derive(Clone, Copy)]
struct Stack {
    lane: usize,
    old: bool,
    b: Box3D,
    depth: f32,
}
impl Stack {
    fn anchor(self, s: &StageBox25, h: f32) -> P {
        s.pt((
            (self.b.x0 + self.b.x1) * 0.5,
            h,
            (self.b.z0 + self.b.z1) * 0.5,
        ))
        .0
    }
    fn distance(self, s: &StageBox25, p: P) -> f32 {
        let (x, y) = self.anchor(s, 0.);
        let (dx, dy) = self.anchor(s, self.b.y1);
        let (u, v) = (dx - x, dy - y);
        let k = (((p.0 - x) * u + (p.1 - y) * v) / (u * u + v * v).max(0.01)).clamp(0., 1.);
        (x + k * u - p.0).hypot(y + k * v - p.1)
    }
}
fn stacks(c: Ctrl, s: &StageBox25) -> impl DoubleEndedIterator<Item = Stack> + use<> {
    let lanes = c.visible();
    let width = 4. / lanes as f32;
    let mut result: [Stack; 8] = std::array::from_fn(|i| {
        let lane = if c.total() { TOTAL } else { (i / 2) % lanes };
        let (x, z) = ((lane as f32 + 0.5) * width - 2., i as f32 % 2. - 0.5);
        let (x, z, width) = if c.total() {
            // Separate the two years along the long axis so neither total hides behind the other.
            (if i % 2 == 0 { -0.96 } else { 0.96 }, 0., 1.84)
        } else {
            (x, z, width)
        };
        let h = 1.92 * c.scale().norm(c.amounts(lane)[i % 2], false);
        Stack {
            lane,
            old: i % 2 == 0,
            b: Box3D::new(
                x - 0.39 * width,
                x + 0.39 * width,
                0.,
                h,
                z - 0.34,
                z + 0.34,
            ),
            depth: s.pt((x, 0., z)).1,
        }
    });
    result[..2 * lanes].sort_by(|a, b| a.depth.total_cmp(&b.depth));
    result.into_iter().take(2 * lanes)
}
fn yard(f: &mut PixelFb, c: Ctrl, s: &StageBox25) {
    let k = inks();
    for t in stacks(c, s) {
        let ink = if t.old { k.warm } else { k.cool };
        let selected = t.lane == c.lane;
        let corners = t.b.corners().map(|p| s.pt(p).0);
        let top = [4, 5, 6, 7].map(|i| corners[i]);
        let face = [3, 2, 6, 7].map(|i| corners[i]);
        f.fill_quad_over(face, ink, if selected { 0.35 } else { 0.20 });
        f.fill_quad_over(top, ink, if selected { 0.58 } else { 0.35 });
        stage25d::draw_glass_prism(
            f,
            s,
            t.b,
            ink,
            if selected { k.text } else { ink },
            if selected { 224 } else { 164 },
            false,
        );
        for j in 1..=5 {
            let h = 1.92 * j as f32 / (c.scale().volume as f32 / c.scale().tier as f32);
            if h >= t.b.y1 {
                break;
            }
            let a = s.pt((t.b.x0, h, t.b.z1)).0;
            let b = s.pt((t.b.x1, h, t.b.z1)).0;
            f.line_aa(a, b, k.night, 0.6, 0., 0.82, false);
        }
        if selected {
            let (x, y) = t.anchor(s, t.b.y1);
            f.dot_glow(x, y, k.text, 1.4, 4., 0.91, false);
        }
    }
}
fn backdrop(f: &mut PixelFb, stage: &StageBox25, c: Ctrl) {
    let lanes = c.visible();
    let p = theme::pal();
    f.fill_bg(color_rgb(p.night_bg));
    stage25d::draw_chamber_frame(f, color_rgb(p.edge), color_rgb(p.primary));
    stage25d::draw_floor_grid(f, stage, (-2., 2.), (-1., 1.), 0., 8, 4, inks().blue, 0.53);
    fill(f, RACK, inks().bed, 0.92);
    fill(f, HISTORY, inks().bed, 0.92);
    for i in 0..=c.periods() {
        let u = i as f32 / c.periods() as f32;
        line(f, HISTORY.pt(u, 0.), HISTORY.pt(u, 1.), inks().blue, 0.23);
    }
    for i in 1..4 {
        let u = i as f32 / 4.;
        line(f, HISTORY.pt(0., u), HISTORY.pt(1., u), inks().blue, 0.15);
    }
    for i in 1..lanes {
        let u = i as f32 / lanes as f32;
        line(f, RACK.pt(0., u), RACK.pt(1., u), inks().blue, 0.19);
    }
    for i in 0..=4 {
        let u = i as f32 / 4.;
        line(f, TRACK.pt(u, 0.), TRACK.pt(u, 1.), inks().blue, 0.25);
    }
    border(f, RACK, inks().blue, 0.63);
    border(f, HISTORY, inks().blue, 0.63);
}
fn bar(f: &mut PixelFb, x0: f32, x1: f32, y: f32, ink: Ink, opacity: f32) {
    let l = x0.min(x1);
    let r = x0.max(x1);
    if r > l {
        let a = (l, y - 0.009);
        let b = (r, y - 0.009);
        let c = (r, y + 0.009);
        let d = (l, y + 0.009);
        fill(f, Pane(l, a.1, r, c.1), ink, 0.37 * opacity);
        if r - l > 0.012 {
            quad(
                f,
                [a, b, add(b, (0.003, -0.006)), add(a, (0.003, -0.006))],
                ink,
                0.49 * opacity,
            );
        }
        line(f, a, b, ink, 0.76 * opacity);
        line(f, d, c, ink, 0.70 * opacity);
    }
    // End cap locates even a subpixel value without inflating the filled magnitude.
    line(f, (x1, y - 0.012), (x1, y + 0.012), ink, opacity);
}
fn total_bars(f: &mut PixelFb, c: Ctrl, zero: f32) {
    let [old, new] = c.totals();
    let k = inks();
    let mut draw = |y: f32, value: Amount, ink: Ink| {
        let end = TRACK.pt(c.scale().norm(value, c.delta), 0.).0;
        let fill_area = Pane(zero.min(end), y - 0.037, zero.max(end), y + 0.037);
        fill(f, fill_area, ink, 0.47);
        line(f, (end, y - 0.042), (end, y + 0.042), ink, 1.);
    };
    if c.delta {
        draw(0.4, new - old, if new < old { k.alert } else { k.cool });
    } else {
        draw(0.31, old, k.warm);
        draw(0.49, new, k.cool);
    }
}
fn bars(f: &mut PixelFb, c: Ctrl) {
    let zero = TRACK.pt(c.scale().norm(0, c.delta), 0.).0;
    line(f, (zero, RACK.1), (zero, RACK.3), inks().text, 0.45);
    if c.total() {
        return total_bars(f, c, zero);
    }
    for i in 0..c.data().lanes {
        let y = y(c, i);
        if c.lane == i {
            let p = Pane(RACK.0, y - stride(c) * 0.49, RACK.2, y + stride(c) * 0.49);
            fill(f, p, inks().cool, 0.085);
            line(
                f,
                (RACK.0, y - 0.023),
                (RACK.0, y + 0.024),
                inks().cool,
                0.98,
            );
        }
        let vals = c.amounts(i);
        if c.delta {
            let n = spread(vals);
            bar(
                f,
                zero,
                TRACK.pt(c.scale().norm(n, true), 0.).0,
                y,
                if n < 0 { inks().alert } else { inks().cool },
                0.93,
            );
        } else {
            for (n, y, ink) in [
                (vals[0], y - 0.014, inks().warm),
                (vals[1], y + 0.019, inks().cool),
            ] {
                bar(
                    f,
                    zero,
                    TRACK.pt(c.scale().norm(n, false), 0.).0,
                    y,
                    ink,
                    0.93,
                );
            }
        }
    }
}
fn segment(f: &mut PixelFb, delta: bool, (q, old): (P, Amount), (p, n): (P, Amount), ink: Ink) {
    if delta && (old < 0) != (n < 0) {
        let cross = at(q, p, ratio(old.abs(), old.abs() + n.abs()) as f32);
        line(
            f,
            q,
            cross,
            if old < 0 { inks().alert } else { inks().cool },
            0.67,
        );
        line(f, cross, p, ink, 0.67);
    } else {
        line(f, q, p, ink, 0.67);
    }
}
fn history(f: &mut PixelFb, c: Ctrl) {
    let u = c.period as f32 / c.periods() as f32;
    let p = HISTORY.pt(u, 0.);
    let q = HISTORY.pt(u + 1. / c.periods() as f32, 1.);
    fill(f, Pane(p.0, p.1, q.0, q.1), inks().cool, 0.14);
    if c.delta {
        line(
            f,
            HISTORY.pt(0., 0.5),
            HISTORY.pt(1., 0.5),
            inks().text,
            0.45,
        );
    }
    for seq in 0..if c.delta { 1 } else { 2 } {
        history_series(f, c, seq);
    }
}
fn history_series(f: &mut PixelFb, c: Ctrl, seq: usize) {
    let plot = |m, n| HISTORY.pt(c.center(m), 1. - c.scale().norm(n, c.delta));
    let mut prev: Option<(P, Amount)> = None;
    for m in 0..c.periods() {
        let a = Ctrl { period: m, ..c }.amounts(c.lane);
        let n = if c.delta { spread(a) } else { a[seq] };
        let p = plot(m, n);
        let ink = if c.delta && n < 0 {
            inks().alert
        } else if c.delta || seq == 1 {
            inks().cool
        } else {
            inks().warm
        };
        if let Some((q, old)) = prev {
            segment(f, c.delta, (q, old), (p, n), ink);
        }
        let (x, y) = px(f, p);
        f.dot_glow(x, y, ink, 1.6, 4., 0.84, false);
        if m == c.period {
            f.ring_aa(x, y, 5.1, ink, 0.90, 2.8, 0.96, false);
        }
        prev = Some((p, n));
    }
}
fn draw(f: &mut PixelFb, c: Ctrl, cam: OrbitCamera) {
    let angles = pose(cam);
    let stage = stage(angles, f.w, f.h);
    cache::get_or_render(
        f,
        BackdropKey {
            tag: TAG,
            w: f.w as u16,
            h: f.h as u16,
            pal_hash: display::palette_hash(),
            params: crate::holo::sig_hash(&[
                angles.0.to_bits().into(),
                angles.1.to_bits().into(),
                c.visible() as u64,
                c.periods() as u64,
            ]),
        },
        cam.moving(),
        |f| backdrop(f, &stage, c),
    );
    yard(f, c, &stage);
    bars(f, c);
    history(f, c);
}
fn info(c: Ctrl) -> String {
    if c.total() {
        let [a, b] = c.totals();
        return format!("{:+.2}% YEAR ON YEAR", 100. * ratio(b - a, a));
    }
    if c.delta {
        let lane = spread(c.amounts(c.lane));
        let net = spread(c.totals());
        if net > 0 && (0..=net).contains(&lane) {
            return format!("{:.1}% OF NET INCREASE", 100. * ratio(lane, net));
        }
        if net < 0 && (net..=0).contains(&lane) {
            return format!("{:.1}% OF NET DECREASE", 100. * ratio(lane, net));
        }
        return format!("OTHER LANES {} TEU", receipt(net - lane, true));
    }
    if c.lane == 3 {
        let year = c.records()[1].lanes;
        let out = year[2] + year[3];
        if out == 0 {
            return "NO OUTBOUND VOLUME".into();
        }
        format!(
            "{:.1}% OF {} {} EMPTY",
            ratio(year[3], out) * 100.,
            c.year(),
            if c.movements() { "OUTBOUND" } else { "EXPORTS" }
        )
    } else {
        let pair = c.amounts(c.lane);
        format!(
            "{:.1}% OF {} LANE SUM",
            ratio(pair[1], c.totals()[1]) * 100.,
            c.year()
        )
    }
}
fn scale_labels(buf: &mut Buffer, a: Rect, c: Ctrl) {
    label(buf, a, (0.052, 0.058), "PAIRED STACKS / TEU", bold(TEAL));
    let scale = c.scale();
    label(
        buf,
        a,
        (0.060, 0.581),
        &format!("TIERS EVERY {} TEU", axis(scale.tier)),
        fg(MUTED),
    );
    if c.delta {
        label(buf, a, (0.331, 0.058), "NET CHANGE / TEU", bold(TEAL));
        for (u, t) in [
            (0., format!("-{}", axis(scale.change))),
            (0.5, "0".to_owned()),
            (1., format!("+{}", axis(scale.change))),
        ] {
            label(buf, a, (TRACK.pt(u, 0.).0 - 0.013, 0.129), &t, fg(MUTED));
        }
        label(
            buf,
            a,
            (0.815, 0.059),
            &format!("{}-{}", c.year(), c.year() - 1),
            fg(MUTED),
        );
    } else {
        label(buf, a, (0.331, 0.058), "VOLUME / TEU", bold(TEAL));
        label(
            buf,
            a,
            (0.604, 0.059),
            &(c.year() - 1).to_string(),
            bold(AMBER),
        );
        label(buf, a, (0.703, 0.059), &c.year().to_string(), bold(MINT));
        label(buf, a, (TRACK.0, 0.129), "0", fg(MUTED));
        label(
            buf,
            a,
            (TRACK.2 - 0.049, 0.129),
            &axis(scale.volume),
            fg(MUTED),
        );
    }
}
fn total_labels(buf: &mut Buffer, a: Rect, c: Ctrl) {
    let [old, new] = c.totals();
    if c.delta {
        let delta = new - old;
        let tone = if delta < 0 { CORAL } else { MINT };
        label(buf, a, (0.342, 0.38), "CHANGE", bold(tone));
        label(buf, a, (0.80, 0.38), &receipt(delta, true), bold(tone));
    } else {
        for (year, value, y, ink) in [
            (c.year() - 1, old, 0.29, AMBER),
            (c.year(), new, 0.47, MINT),
        ] {
            label(buf, a, (0.342, y), &year.to_string(), bold(ink));
            label(buf, a, (0.80, y), &receipt(value, false), bold(ink));
        }
    }
    label(buf, a, (0.342, 0.575), &info(c), fg(MUTED));
}
fn labels(buf: &mut Buffer, a: Rect, c: Ctrl) {
    scale_labels(buf, a, c);
    if c.total() {
        total_labels(buf, a, c);
        return history_labels(buf, a, c);
    }
    for (i, name) in c.racks().iter().enumerate() {
        let at = y(c, i);
        let tone = if i == c.lane { bold(MINT) } else { fg(MUTED) };
        label(buf, a, (0.342, at - 0.020), name, tone);
        let [q, r] = c.amounts(i);
        if c.delta {
            label(
                buf,
                a,
                (0.814, at - 0.020),
                &receipt(r - q, true),
                if r < q { bold(CORAL) } else { tone },
            );
        } else {
            let text = if c.scale().volume <= 50 * KTEU {
                format!("{}/{}", q / 100, r / 100)
            } else {
                format!("{:.1}/{:.1}", ratio(q, KTEU), ratio(r, KTEU))
            };
            label(buf, a, (0.814, at - 0.017), &text, tone);
        }
    }
    if !c.delta {
        label(
            buf,
            a,
            (0.811, 0.128),
            &format!(
                "{}/{} {}",
                c.year() % 100 - 1,
                c.year() % 100,
                if c.scale().volume <= 50 * KTEU {
                    "TEU"
                } else {
                    "kTEU"
                }
            ),
            fg(MUTED),
        );
    }
    history_labels(buf, a, c);
}
fn history_labels(buf: &mut Buffer, a: Rect, c: Ctrl) {
    let name = format!(
        "{} / {} {}",
        c.lane_name(),
        c.frequency(),
        if c.delta { "CHANGE" } else { "VOLUME" }
    );
    label(buf, a, (0.080, 0.676), &name, bold(TEAL));
    if a.width >= 124 && !c.total() {
        label(buf, a, (0.43, 0.676), &info(c), fg(MUTED));
    }
    if c.data().lanes > 1 {
        let button = if c.total() { "[ LANES ]" } else { "[ TOTAL ]" };
        label(buf, a, (0.81, 0.676), button, bold(MINT));
    }
    label(
        buf,
        a,
        (0.019, 0.743),
        &if c.delta {
            format!("+{}", axis(c.scale().change))
        } else {
            axis(c.scale().volume)
        },
        fg(MUTED),
    );
    label(
        buf,
        a,
        (0.019, 0.870),
        &if c.delta {
            format!("-{}", axis(c.scale().change))
        } else {
            "0".to_owned()
        },
        fg(MUTED),
    );
    for (m, &s) in c.labels().iter().enumerate() {
        label(
            buf,
            a,
            (HISTORY.pt(c.center(m), 1.).0 - 0.013, 0.920),
            s,
            if m == c.period { bold(MINT) } else { fg(MUTED) },
        );
    }
}
fn state(st: &SceneState) -> Ctrl {
    Ctrl::read(st).resolved(st.tick)
}
fn scope(c: Ctrl) -> &'static str {
    if c.quarterly() {
        return "EUROSTAT / QUARTERLY MOVEMENTS";
    }
    match c.place().id {
        "los-angeles" => "PORT OF LOS ANGELES",
        "seattle-tacoma" => "NWSA / INTERNATIONAL ONLY",
        "houston" => "PORT HOUSTON / INCLUDES ESTIMATES",
        "savannah" => "ALL TERMINALS / WHOLE TEU",
        "virginia" => "VIRGINIA PORT AUTHORITY",
        "baltimore" => "MPA PUBLIC TERMINALS",
        "yokohama" => "FOREIGN TRADE ONLY / 2025 PROVISIONAL",
        "koper" => "SURS / TEU CONVERTED FROM BOX COUNTS",
        "singapore" => "MPA / TOTAL THROUGHPUT ONLY",
        "hong-kong" => "TLB / TOTAL ONLY, NEAREST 1,000 TEU",
        _ if c.place().url == ESTAT => "MLIT / FOREIGN TRADE, NO LOAD SPLIT",
        _ if c.place().url == STATFIN => "STATFIN / FOREIGN ONLY, NO LOAD SPLIT",
        _ if c.data().lanes == 2 => "TIPC / NO LOAD SPLIT",
        _ if c.place().region == "Chile" => "MTT / TERMINAL MOVEMENTS, EXCLUDES RESTOWS",
        _ => "NZ FIGS / IMPORTS AND EXPORTS ONLY",
    }
}
fn note(c: Ctrl) -> String {
    if c.place().url == STATFIN && c.flagged() {
        return " * STATFIN FOREIGN ONLY / SOURCE TOTAL DIFFERS BY 1 TEU / USING DIRECTION SUM"
            .into();
    }
    if c.quarterly() && c.flagged() {
        return " * EUROSTAT TOTAL OR EMPTY SUBTOTAL DIFFERS / DISPLAY USES THE FOUR LANE SUM"
            .into();
    }
    if c.flagged() {
        return if c.place().id == "savannah" {
            " * WHOLE TEU / SOURCE SUBTOTALS DIFFER BY 1 TEU / TOTAL USES THE LANE SUM".into()
        } else {
            " * PUBLISHED TOTALS DISAGREE OR ARE MALFORMED / TOTAL USES THE FOUR LANE SUM".into()
        };
    }
    if c.port == 0 {
        return " TEU = TWENTY-FOOT EQUIVALENT UNIT   /   SAME MONTH, PRIOR YEAR   /   PORT OF LA"
            .into();
    }
    format!(" TEU = TWENTY-FOOT EQUIVALENT UNIT   /   {}", scope(c))
}
fn summary(c: Ctrl) -> String {
    if !c.total() {
        return format!("TOTAL {} TEU", receipt(c.totals()[1], false));
    }
    if c.data().lanes == 1 {
        "PUBLISHED TOTAL".into()
    } else {
        "SUM OF REPORTED LANES".into()
    }
}

fn compact_header(c: Ctrl, r: Rect) -> String {
    let mark = if c.flagged() { "*" } else { "" };
    let width = usize::from(r.width).saturating_sub(mark.len());
    let title = compact_title(c, r.height, width);
    format!("{mark}{title}")
}

fn compact_title(c: Ctrl, height: u16, width: usize) -> String {
    let period = c.labels()[c.period];
    let lane = c.lane_name();
    if c.port == 0 && height > 3 {
        return format!("{period} / {lane}");
    }
    let name = c.place().name.to_ascii_uppercase();
    let header = format!("{name} / {period} / {lane}");
    if height > 3 || header.len() <= width {
        return header;
    }
    let short = if c.total() {
        "TOTAL"
    } else if c.data().lanes == 2 {
        ["IN", "OUT"][c.lane]
    } else {
        ["FULL IN", "EMPTY IN", "FULL OUT", "EMPTY OUT"][c.lane]
    };
    let suffix = format!("{period} {short}");
    if name.len() + suffix.len() < width {
        return format!("{name} {suffix}");
    }
    let id = c.place().id.trim_start_matches("eu-").to_ascii_uppercase();
    let code = id.split('-').next().unwrap();
    let n = code.len().min(width.saturating_sub(suffix.len() + 1));
    format!("{} {suffix}", &code[..n])
}

fn reading(year: usize, value: Amount, width: u16) -> String {
    let number = receipt(value, false);
    let line = format!("{year} {number} TEU");
    if line.len() <= width.into() {
        return line;
    }
    let digits = number.trim_end_matches(".00").replace(',', "");
    let short = format!("{year} {digits} TEU");
    if short.len() <= width.into() {
        short
    } else {
        format!("{year} {digits}")
    }
}

fn compact(buf: &mut Buffer, r: Rect, c: Ctrl) {
    let amounts = c.amounts(c.lane);
    let old = c.year() - 1;
    let new = c.year();
    let header = compact_header(c, r);
    let mut prior = reading(old, amounts[0], r.width);
    if c.flagged() && r.height <= 3 && prior.len() + 15 <= usize::from(r.width) {
        prior.push_str(" / CHECK TOTALS");
    }
    let notice = if c.quarterly() && c.flagged() {
        "* EUROSTAT TOTALS DIFFER / USING LANE SUM".into()
    } else if c.flagged() {
        format!("* CHECK SOURCE TOTALS / {}", scope(c))
    } else {
        scope(c).into()
    };
    let area = display::readout(
        buf,
        r,
        &[
            &header,
            &reading(new, amounts[1], r.width),
            &prior,
            &format!("YOY {} TEU", receipt(spread(amounts), true)),
            &notice,
            &info(c),
            &summary(c),
        ],
    );
    let label = if c.delta {
        "CHANGE / TEU"
    } else {
        "VOLUME / TEU"
    };
    let value = |period| {
        let v = Ctrl { period, ..c }.amounts(c.lane);
        Some(if c.delta { spread(v) } else { v[1] } as f32 / 100.)
    };
    if c.quarterly() {
        display::categories(
            buf,
            area,
            &format!("{label}  Q1-Q4 {new}"),
            &QUARTERS,
            c.period,
            value,
        );
    } else {
        display::categories(
            buf,
            area,
            &format!("{label}  JAN-DEC {new}"),
            &MONTHS,
            c.period,
            value,
        );
    }
}
pub(super) fn render(buf: &mut Buffer, r: Rect, st: &SceneState) {
    let c = state(st);
    let Some(plot) = Ctrl::canvas(r, st) else {
        return compact(buf, r, c);
    };
    let a = plot.area;
    let (yaw, pitch) = pose(st.camera);
    display::present(buf, a, TAG, (c, yaw.to_bits(), pitch.to_bits()), |f| {
        draw(f, c, st.camera)
    });
    if let Some(r) = plot.summary {
        return compact(buf, r, c);
    }
    let p = c.amounts(c.lane);
    theme::fill(buf, row(r, 0), BAR);
    write(
        buf,
        row(r, 0),
        &format!(
            " {}   /   {} CONTAINERS   /   2019-2025",
            if c.port == 0 {
                scope(c).to_owned()
            } else {
                c.place().name.to_ascii_uppercase()
            },
            c.frequency()
        ),
        bold(TEAL),
    );
    write(
        buf,
        row(r, 1),
        &format!(
            " {} {}   /   {}   /   {}   /   {}",
            c.labels()[c.period],
            c.year(),
            c.lane_name(),
            if c.tour.is_some() { "TOUR" } else { "LOCK" },
            summary(c)
        ),
        fg(MUTED),
    );
    write(
        buf,
        row(r, 2),
        &format!(
            " {} {}   /   {} {} TEU   /   CHANGE {} TEU",
            c.year() - 1,
            receipt(p[0], false),
            c.year(),
            receipt(p[1], false),
            receipt(spread(p), true)
        ),
        bold(MINT),
    );
    labels(buf, a, c);
    write(
        buf,
        row(r, r.height - 1),
        &note(c),
        if c.flagged() { bold(AMBER) } else { fg(MUTED) },
    );
}
fn pick_norm(c: Ctrl, p: P) -> Option<Pick> {
    if c.data().lanes > 1 && Pane(0.78, 0.63, 0.96, 0.737).hit(p).is_some() {
        return Some(Pick::Lane(if c.total() { 0 } else { TOTAL }));
    }
    if c.total() && RACK.hit(p).is_some() {
        return Some(Pick::Lane(TOTAL));
    }
    if let Some((_, v)) = RACK.hit(p) {
        let n = c.data().lanes;
        return Some(Pick::Lane(((v * n as f32) as usize).min(n - 1)));
    }
    if let Some((u, _)) = Pane(HISTORY.0, HISTORY.1, HISTORY.2, 0.973).hit(p) {
        return Some(Pick::Period(
            ((u * c.periods() as f32) as usize).min(c.periods() - 1),
        ));
    }
    None
}
pub(super) fn pick(hit: display::Hit, st: &SceneState) -> Option<Pick> {
    let pos = hit.point;
    let c = state(st);
    if let Some(hit) = pick_norm(c, pos) {
        return Some(hit);
    }
    YARD.hit(pos)?;
    let (w, h) = display::pixels(hit.area);
    let s = stage(pose(st.camera), w, h);
    let px = (pos.0 * w as f32, pos.1 * h as f32);
    let radius = 1.8 / c.visible() as f32;
    stacks(c, &s)
        .rev()
        .map(|t| (t.lane, t.distance(&s, px)))
        .min_by(|a, b| a.1.total_cmp(&b.1))
        .filter(|(_, d)| *d <= s.cam.scale * radius + 0.6 * (h as f32 / hit.area.height as f32))
        .map(|(i, _)| Pick::Lane(i))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn arithmetic_keeps_fractional_teu_and_denominators() {
        let c = Ctrl::default();
        assert_eq!(c.totals(), [72_577_455, 90_502_575]);
        assert_eq!(c.amounts(3), [23_193_425, 31_905_750]);
        let change = spread(c.totals());
        assert_eq!(change, 17_925_120);
        assert_eq!((0..4).map(|k| spread(c.amounts(k))).sum::<i64>(), change);
        assert_eq!(
            format!("{:.2}", ratio(spread(c.amounts(3)), change) * 100.),
            "48.60"
        );
        assert_eq!(
            format!(
                "{:.2}",
                ratio(
                    c.data().records[5][9].lanes[3],
                    c.data().records[5][9].lanes[2] + c.data().records[5][9].lanes[3]
                ) * 100.
            ),
            "72.22"
        );
        assert_eq!(receipt(-1, true), "-0.01");
        assert_eq!(receipt(8_712_325, true), "+87,123.25");
    }
    #[test]
    fn every_pair_uses_consecutive_years_and_preserves_source_flags() {
        let mut c = Ctrl::default();
        assert_eq!(
            c.data()
                .records
                .iter()
                .flatten()
                .filter(|r| r.flagged)
                .count(),
            5
        );
        c.action(WidgetOp::Zoom(1), 1);
        assert_eq!(c.year(), 2025);
        assert_eq!(c.totals()[1], 84_842_425);
        assert!(c.flagged());
        c.action(WidgetOp::Zoom(-9), 2);
        assert_eq!(c.year(), 2020);
        c.set(Pick::Period(6), 2);
        assert_eq!(c.totals()[1], 85_638_910);
        assert!(c.flagged());
    }
    #[test]
    fn controls_resolve_tour_and_choose_real_months() {
        let mut c = Ctrl::default();
        c.action(WidgetOp::Tour, 100);
        assert_eq!(c.resolved(129).period, 10);
        c.action(WidgetOp::Tour, 129);
        assert_eq!(c.resolved(400).period, 10);
        c.action(WidgetOp::View, 400);
        assert!(c.delta);
        let p = pick_norm(c, (0.63, y(c, 0))).unwrap();
        c.set(p, 400);
        assert_eq!(c.lane, 0);
        let h = pick_norm(c, HISTORY.pt(c.center(3), 0.50)).unwrap();
        c.set(h, 400);
        assert_eq!(c.period, 3);
        c.action(WidgetOp::Verb, 400);
        assert_eq!(c.period, 9);
    }
    fn at_port(id: &str) -> Ctrl {
        let mut ctrl = Ctrl::default();
        ctrl.locate(PLACES.iter().position(|p| p.id == id).unwrap());
        ctrl
    }

    #[test]
    fn eurostat_uses_actual_quarters_and_compares_adjacent_years() {
        let mut c = at_port("eu-nlrtm");
        assert_eq!(c.labels(), QUARTERS);
        assert_eq!(c.period, 3);
        assert_eq!(
            c.records()[1].lanes,
            [151_628_100, 21_028_600, 113_053_900, 44_551_200]
        );
        assert!(c.flagged() && note(c).contains("EUROSTAT"));
        c.set(Pick::Year(1), 0);
        c.set(Pick::Period(0), 0);
        assert_eq!(
            c.records()[0].lanes,
            [164_695_600, 24_891_600, 141_722_300, 29_853_500]
        );
        c.action(WidgetOp::Verb, 0);
        c.action(WidgetOp::Zoom(1), 0);
        assert_eq!(c.year(), 2025);
        assert_eq!(c.period, 3);
        c.set(Pick::Lane(TOTAL), 0);
        assert_eq!(c.amounts(c.lane), [330_261_800, 340_386_500]);
        assert_eq!(c.totals(), c.amounts(c.lane));
    }

    #[test]
    fn calendar_picks_and_tours_obey_the_period_count() {
        let mut c = at_port("eu-nlrtm");
        for q in 0..4 {
            assert_eq!(
                pick_norm(c, HISTORY.pt(c.center(q), 0.5)),
                Some(Pick::Period(q))
            );
        }
        c.action(WidgetOp::Item(1), 0);
        assert_eq!(c.period, 3);
        c.action(WidgetOp::Tour, 100);
        assert_eq!(c.resolved(129).period, 0);
        assert_eq!(c.resolved(216).period, 3);
        c.set(Pick::Period(1), 217);
        c.locate(at_port("koper").port.into());
        assert_eq!(c.labels()[c.period], "APR");
        c.locate(at_port("eu-sikop").port.into());
        assert_eq!(c.labels()[c.period], "Q2");
        assert_eq!(c.periods(), 4);
    }

    #[test]
    fn quarterly_totals_keep_flags_and_units_in_all_views() {
        let mut c = at_port("eu-nlrtm");
        c.set(Pick::Lane(TOTAL), 0);
        let snapshots = std::collections::BTreeMap::new();
        let mut track = crate::tracking::Tracking::default();
        track.place = c.port.into();
        track.observatory = super::super::Control::PortFlow(c);
        let mut sc = SceneState::demo_for_test(&snapshots, &track);
        for (w, h, ascii, tiled, warning) in [
            (88, 25, false, false, "EUROSTAT TOTAL"),
            (42, 12, false, true, "CHECK TOTALS"),
            (70, 20, true, false, "EUROSTAT TOTAL"),
        ] {
            sc.tiled = tiled;
            sc.ascii = ascii;
            crate::holo::begin_frame(Default::default(), ascii, false, false);
            let r = Rect::new(3, 5, w, h);
            let mut buf = Buffer::empty(r);
            render(&mut buf, r, &sc);
            let text: String = buf.content.iter().map(|cell| cell.symbol()).collect();
            for expected in ["Q4", "TOTAL", "3,302,618.00 TEU", "*", warning] {
                assert!(text.contains(expected), "{expected} {r:?}: {text}");
            }
        }
        crate::holo::begin_frame(Default::default(), false, false, false);
    }

    #[test]
    fn finland_preserves_foreign_shipments_and_whole_unit_discrepancies() {
        let hanko = at_port("hanko");
        assert_eq!(hanko.amounts(0), [263_800, 251_000]);
        assert_eq!(hanko.amounts(1), [235_400, 203_700]);
        assert!(scope(hanko).contains("FOREIGN ONLY"));
        let mut kemi = at_port("kemi");
        kemi.action(WidgetOp::Zoom(1), 0);
        assert!(kemi.flagged() && note(kemi).contains("1 TEU"));
        assert_eq!(kemi.totals()[1], 86_100);
        assert_eq!(at_port("kokkola").totals()[1], 153_700);
        assert_eq!(at_port("oulu").totals()[1], 285_600);
    }

    #[test]
    fn totals_compare_real_periods_without_inventing_directions() {
        let mut singapore = at_port("singapore");
        assert_eq!(singapore.racks(), &["TOTAL"]);
        assert_eq!(singapore.totals(), [324_116_000, 350_521_000]);
        singapore.action(WidgetOp::Tab(1), 0);
        assert_eq!(singapore.lane_name(), "TOTAL");
        singapore.action(WidgetOp::Zoom(1), 0);
        assert_eq!(singapore.totals()[1], 382_847_000);
        assert_eq!(pick_norm(singapore, (0.85, 0.67)), None);
        let hk = at_port("hong-kong");
        assert_eq!(hk.totals(), [114_300_000, 114_700_000]);
        assert!(scope(hk).contains("NEAREST 1,000"));
    }

    #[test]
    fn total_can_be_selected_by_keyboard_and_mouse_and_keeps_port_scope() {
        let mut c = Ctrl::default();
        c.action(WidgetOp::Tab(1), 0);
        assert!(c.total());
        assert_eq!(c.amounts(c.lane), [72_577_455, 90_502_575]);
        let toggle = (0.85, 0.67);
        c.set(pick_norm(c, toggle).unwrap(), 0);
        assert_eq!(c.lane_name(), "LOADED IMPORT");
        c.set(pick_norm(c, toggle).unwrap(), 0);
        assert!(c.total());
        c.locate(at_port("kaohsiung").port.into());
        assert_eq!(c.totals(), c.amounts(c.lane));
        assert_eq!(c.totals()[1], 69_426_200);
        c.action(WidgetOp::Tab(-1), 0);
        assert_eq!(c.lane_name(), "OUTBOUND");
    }

    #[test]
    fn narrow_tiles_keep_period_and_complete_amount() {
        let area = Rect::new(0, 0, 16, 3);
        for place in PLACES {
            let mut c = at_port(place.id);
            for lane in [c.lane, TOTAL] {
                c.set(Pick::Lane(lane), 0);
                let text = compact_header(c, area);
                assert!(
                    text.len() <= 16 && text.contains(c.labels()[c.period]),
                    "{text}"
                );
                assert!(reading(c.year(), c.amounts(c.lane)[1], 16).len() <= 16);
            }
        }
    }

    #[test]
    fn harbor_references_distinguish_similarly_named_ports() {
        let pin = |id| at_port(id).place().coordinates.unwrap();
        assert_eq!(pin("sendai"), (31.857, 130.187));
        assert_eq!(pin("sendai-shiogama"), (38.317, 141.033));
        assert_eq!(pin("sakai"), (35.55, 133.25));
        assert_eq!(pin("sakai-senboku"), (34.55, 135.433));
        assert_eq!(pin("punta-arenas-cat"), (-53.125, -70.856));
        for entries in [MONTHLY, QUARTERLY] {
            for (i, port) in entries.iter().enumerate() {
                assert!(port.coordinates.is_some(), "{}", port.id);
                assert!(
                    entries[..i]
                        .iter()
                        .all(|p| p.coordinates != port.coordinates)
                );
            }
        }
    }

    #[test]
    fn monthly_figures_preserve_reported_precision_and_coverage() {
        let seattle = at_port("seattle-tacoma");
        assert_eq!(seattle.amounts(1), [810_640, 304_025]);
        assert_eq!(seattle.totals()[1], 21_601_675);
        assert_eq!(at_port("houston").totals()[1], 30_962_300);
        assert_eq!(at_port("virginia").amounts(2)[1], 6_611_475);
        let mut baltimore = at_port("baltimore");
        baltimore.set(Pick::Period(3), 0);
        assert_eq!(baltimore.totals()[1], 205_300);
        assert_eq!(baltimore.amounts(1)[1], 0);
        baltimore.set(Pick::Year(2), 0);
        baltimore.set(Pick::Period(11), 0);
        assert_eq!(baltimore.totals()[1], 9_282_300);
        assert!(baltimore.flagged());
        let ga = at_port("savannah");
        assert_eq!(
            ga.data()
                .records
                .iter()
                .flatten()
                .filter(|r| r.flagged)
                .count(),
            49
        );
        let nz = at_port("tauranga");
        assert_eq!(
            nz.records()[1].lanes,
            [1_813_700, 1_220_900, 3_525_900, 544_600]
        );
        assert_eq!(at_port("nelson").amounts(3)[1], 100);
    }

    #[test]
    fn all_port_scales_cover_every_comparison_and_only_reported_lanes_are_pickable() {
        let stage = stage(pose(Default::default()), 360, 180);
        for place in PLACES {
            let mut c = at_port(place.id);
            let data = c.data();
            assert_eq!(stacks(c, &stage).count(), 2 * data.lanes);
            for lane in (0..data.lanes).filter(|_| data.lanes > 1).chain([TOTAL]) {
                c.set(Pick::Lane(lane), 0);
                let pos = if c.total() { 0 } else { lane };
                assert_eq!(pick_norm(c, (0.61, y(c, pos))), Some(Pick::Lane(lane)));
                for i in c.periods()..YEARS * c.periods() {
                    c.year = i / c.periods();
                    c.period = i % c.periods();
                    let pair = c.amounts(lane);
                    for n in pair {
                        assert!((0.0..=1.0).contains(&c.scale().norm(n, false)));
                    }
                    assert!((0.0..=1.0).contains(&c.scale().norm(spread(pair), true)));
                    assert!(c.totals()[1] > 0);
                }
            }
        }
    }

    #[test]
    fn directional_totals_never_offer_a_fictitious_load_split() {
        let mut c = at_port("kaohsiung");
        assert_eq!(c.racks(), &["INBOUND", "OUTBOUND"]);
        assert_eq!(c.lane_name(), "OUTBOUND");
        assert_eq!(c.amounts(1), [37_307_775, 34_734_075]);
        assert_eq!(c.totals()[1], 69_426_200);
        c.action(WidgetOp::Tab(1), 0);
        assert_eq!(c.lane_name(), "TOTAL");
        c.action(WidgetOp::Tab(1), 0);
        assert_eq!(c.lane_name(), "INBOUND");
        c.action(WidgetOp::Tab(-1), 0);
        c.action(WidgetOp::Tab(-1), 0);
        assert_eq!(c.lane_name(), "OUTBOUND");
        c.locate(usize::MAX);
        assert_eq!(c.port, 0);
        assert_eq!(c.lane_name(), "LOADED EXPORT");
    }

    #[test]
    fn place_selection_reaches_grid_graphics_and_text() {
        let snapshots = std::collections::BTreeMap::new();
        let mut track = crate::tracking::Tracking::default();
        for id in [
            "seattle-tacoma",
            "kaohsiung",
            "bluff",
            "yokohama",
            "tokyo",
            "kamaishi",
            "koper",
            "singapore",
            "hong-kong",
            "hanko",
            "eu-nlrtm",
            "eu-be003",
            "eu-sikop",
        ] {
            let c = at_port(id);
            track.place = c.port.into();
            let mut sc = SceneState::demo_for_test(&snapshots, &track);
            for (w, h, ascii, tiled) in [
                (88, 25, false, false),
                (42, 12, false, true),
                (70, 20, true, false),
            ] {
                sc.tiled = tiled;
                sc.ascii = ascii;
                crate::holo::begin_frame(Default::default(), ascii, false, false);
                let r = Rect::new(3, 5, w, h);
                let mut buf = Buffer::empty(r);
                render(&mut buf, r, &sc);
                let text: String = buf.content.iter().map(|cell| cell.symbol()).collect();
                assert!(
                    text.contains(&c.place().name.to_ascii_uppercase()),
                    "{id} {r:?}"
                );
                assert!(
                    text.contains(&receipt(c.amounts(c.lane)[1], false)),
                    "{id} {r:?}"
                );
                assert!(text.contains(c.lane_name()));
                if c.data().lanes == 2 {
                    assert!(!text.contains("EMPTY") && !text.contains("LOADED"));
                }
            }
        }
        crate::holo::begin_frame(Default::default(), false, false, false);
    }

    #[test]
    fn yokohama_matches_foreign_trade_series_across_the_provisional_boundary() {
        let mut c = at_port("yokohama");
        c.action(WidgetOp::Zoom(1), 1);
        assert_eq!(c.year(), 2025);
        assert_eq!(
            c.records()[0].lanes,
            [9_727_550, 831_200, 9_824_800, 3_294_700]
        );
        assert_eq!(
            c.records()[1].lanes,
            [10_307_500, 1_085_525, 9_979_950, 3_312_300]
        );
        assert_eq!(c.totals()[1], 24_685_275);
        assert!(note(c).contains("FOREIGN TRADE ONLY / 2025 PROVISIONAL"));
    }

    #[test]
    fn mlit_retains_foreign_directions_and_uses_finer_tiers_for_small_ports() {
        let tokyo = at_port("tokyo");
        assert_eq!(tokyo.amounts(0), [18_188_800, 19_994_500]);
        assert_eq!(tokyo.amounts(1), [17_079_200, 16_492_500]);
        assert_eq!(tokyo.racks(), &["INBOUND", "OUTBOUND"]);
        assert!(note(tokyo).contains("FOREIGN TRADE, NO LOAD SPLIT"));
        let mut small = at_port("kamaishi");
        small.action(WidgetOp::Zoom(1), 0);
        assert_eq!(small.totals()[1], 22_100);
        assert_eq!(axis(small.scale().tier), "100");
        assert_eq!(axis(small.scale().volume), "500");
        assert_eq!(axis(small.scale().change), "300");
        assert_eq!(axis(Ctrl::default().scale().tier), "100k");
    }

    #[test]
    fn koper_uses_eurostat_size_factors_for_vessel_arrivals_and_departures() {
        let c = at_port("koper");
        assert_eq!(c.lane_name(), "EMPTY OUTBOUND");
        assert!(note(c).contains("SURS / TEU CONVERTED"));
        assert_eq!(
            c.records()[1].lanes,
            [5_244_050, 165_000, 3_141_375, 2_247_100]
        );
        let annual = c
            .data()
            .records
            .each_ref()
            .map(|year| year.iter().flat_map(|r| r.lanes).sum::<Amount>());
        assert_eq!(annual[0], 93_405_500);
        assert_eq!(annual[6], 124_897_000);
    }

    #[test]
    fn chile_uses_inbound_and_outbound_teu_without_implying_foreign_trade() {
        let c = at_port("san-antonio");
        assert_eq!(
            c.records()[1].lanes,
            [6_569_400, 1_211_000, 3_634_400, 2_922_000]
        );
        assert_eq!(c.lane_name(), "EMPTY OUTBOUND");
        assert!(!info(c).contains("EXPORT"));
        let total: Amount = c
            .data()
            .records
            .iter()
            .flatten()
            .flat_map(|r| r.lanes)
            .sum();
        assert_eq!(total, 1_194_088_600);
        assert_eq!(at_port("punta-arenas-cat").totals()[1], 216_000);
    }
}
