//! Daily water readings paired with monthly vessel passages or downbound grain tonnage.
use crate::{
    holo::{
        self,
        cache::{self, BackdropKey},
        color_rgb,
        fb::PixelFb,
        stage25d::{OrthoCam25, lerp_rgb, scale_rgb},
    },
    input::OrbitCamera,
    keymap::WidgetOp,
    places::Place,
    scenes::SceneState,
    theme::{self, MINT, MUTED, TEAL},
};
use ratatui::{buffer::Buffer, layout::Rect, style::Color};
use std::sync::OnceLock;

use super::display::{self, inks, label as text_at, line, px, quad, rect};
pub(super) const BANDS: (u16, u16) = (3, 1);
pub(super) const KEYS: crate::keymap::WidgetKeys =
    super::keys("Month", "Day", "Totals/Rate", "Key Dates", Some("Week"));
pub(super) const SOURCES: &[&str] = &[
    "WATER AND TRAFFIC / 2024 ARCHIVE",
    URL,
    "Panama Canal Authority / Jan-Aug. Daily lake elevation and monthly oceangoing transits by beam.",
    SEAWAY,
    "GLS and SLSMC / Mar-Oct. Toll traffic at one or more section locks. NOAA CO-OPS daily means.",
    "https://api.tidesandcurrents.noaa.gov/api/prod/",
    GRAIN,
    "USDA AMS / Mar-Oct. Monthly downbound grain at USACE locks, short tons. Water varies by gauge.",
    "https://water.usace.army.mil/data",
    "https://www.nwd.usace.army.mil/CRWM/Water-Control-Data/Project-Data/",
    BRITTANY,
    "Région Bretagne, 27 Nov 2026 / Boat passages. Malestroit Mar-Oct, others Apr-Nov.",
    "https://www.data.gouv.fr/datasets/donnees-aux-stations-hydrometriques",
    "Système d'Information sur l'Eau, 12 May 2026 / PHyC local stage. Includes raw measurements.",
    "Both French datasets use Licence Ouverte 2.0.",
    "https://www.data.gouv.fr/pages/legal/licences/etalab-2-0",
    "NOAA ETOPO relief. Water masks adapted from ESA WorldCover 2021 (CC BY 4.0).",
    "https://doi.org/10.5281/zenodo.7254221",
];

const URL: &str = "https://evtms-rpts.pancanal.com/eng/h2o/index.html";
const SEAWAY: &str =
    "https://greatlakes-seaway.com/wp-content/uploads/2025/04/traffic_report_2024_en.pdf";
const GRAIN: &str =
    "https://agtransport.usda.gov/Barge/Monthly-Grain-and-Fertilizer-Barge-Movements/sthp-khuk";
const BRITTANY: &str = "https://www.data.gouv.fr/datasets/trafic-aux-ecluses-2009-2026";
const POOL: &str = "Pool elevation at 12 UTC and downbound grain / Mar-Oct 2024";
const STAGE: &str = "Stage at 12 UTC and downbound grain / Mar-Oct 2024";
const FOREBAY: &str = "Daily mean forebay and downbound grain / Mar-Oct 2024";

pub(crate) const PLACES: &[Place] = &[
    Place::new(
        "gatun",
        "Gatun Lake",
        "Panama Canal, Panama",
        "Daily lake level and oceangoing transits / Jan-Aug 2024",
        URL,
    )
    .coords(9.16, -79.88)
    .aliases("Gatún Atlantic Pacific"),
    Place::new(
        "welland",
        "Welland Canal",
        "Ontario, Canada",
        "Lake Erie at Buffalo and canal transits / Mar-Oct 2024",
        SEAWAY,
    )
    .coords(42.877445, -78.89047)
    .aliases("Niagara Seaway Buffalo New York US"),
    Place::new(
        "seaway",
        "Montreal - Lake Ontario",
        "St. Lawrence, Canada / US",
        "Ogdensburg daily mean and section transits / Mar-Oct 2024",
        SEAWAY,
    )
    .coords(44.702778, -75.494446)
    .aliases("Montréal Saint Lawrence Seaway New York Ogdensburg"),
    Place::new(
        "mi06",
        "Trempealeau Lock 6",
        "Mississippi River, US",
        POOL,
        GRAIN,
    )
    .coords(44.001275, -91.439344)
    .aliases("Wisconsin Minnesota"),
    Place::new(
        "mi15",
        "Rock Island Lock 15",
        "Mississippi River, US",
        STAGE,
        GRAIN,
    )
    .coords(41.517, -90.566246)
    .aliases("Davenport Iowa Illinois Quad Cities"),
    Place::new(
        "mi27",
        "Chain of Rocks Locks 27",
        "Mississippi River, US",
        POOL,
        GRAIN,
    )
    .coords(38.703025, -90.180286)
    .aliases("Granite City St Louis Missouri Illinois canal"),
    Place::new("il07", "Peoria Lock", "Illinois River, US", POOL, GRAIN)
        .coords(40.63057, -89.62592)
        .aliases("Creve Coeur"),
    Place::new("il08", "La Grange Lock", "Illinois River, US", POOL, GRAIN)
        .coords(39.939514, -90.53526)
        .aliases("Versailles Beardstown"),
    Place::new("oh42", "McAlpine Locks", "Ohio River, US", STAGE, GRAIN)
        .coords(38.281219, -85.702404)
        .aliases("Louisville Kentucky Indiana Portland Canal"),
    Place::new("oh52", "Olmsted Locks", "Ohio River, US", STAGE, GRAIN)
        .coords(37.183424, -89.063253)
        .aliases("Illinois Kentucky"),
    Place::new(
        "mk01",
        "Norrell Lock 1",
        "Arkansas Waterway, US",
        POOL,
        GRAIN,
    )
    .coords(34.019549, -91.194082)
    .aliases("McClellan Kerr Arkansas Post Canal White River"),
    Place::new("mk13", "Trimble Lock 13", "Arkansas River, US", POOL, GRAIN)
        .coords(35.351516, -94.298794)
        .aliases("McClellan Kerr Fort Smith"),
    Place::new(
        "co01",
        "Bonneville Lock",
        "Columbia River, US",
        FOREBAY,
        GRAIN,
    )
    .coords(45.633056, -121.960833)
    .aliases("Oregon Washington Cascade"),
    Place::new("co24", "McNary Lock", "Columbia River, US", FOREBAY, GRAIN)
        .coords(45.932683, -119.296591)
        .aliases("Oregon Washington Lake Wallula Umatilla"),
    Place::new(
        "fr25",
        "Malestroit Lock 25",
        "Nantes-Brest Canal, France",
        "Downstream stage at 12 UTC and boat passages / Mar-Oct 2024",
        BRITTANY,
    )
    .coords(47.811987, -2.382824)
    .aliases("Brittany Bretagne Oust Morbihan Canal de Nantes à Brest"),
    Place::new(
        "fr21",
        "Le Guéslin Lock 21",
        "Nantes-Brest Canal, France",
        "Upstream stage at 12 UTC and boat passages / Apr-Nov 2024",
        BRITTANY,
    )
    .coords(47.739362, -2.257254)
    .aliases("Brittany Bretagne Oust Guelin Guéslin Gueslin Saint-Gravé Morbihan"),
    Place::new(
        "fr12",
        "Guipry Lock 12",
        "Vilaine River, France",
        "Stage at 12 UTC and boat passages / Apr-Nov 2024",
        BRITTANY,
    )
    .coords(47.822475, -1.822065)
    .aliases("Brittany Bretagne Guipry-Messac Ille-et-Vilaine"),
    Place::new(
        "fr13",
        "Mâlon Lock 13",
        "Vilaine River, France",
        "Upstream stage at 12 UTC and boat passages / Apr-Nov 2024",
        BRITTANY,
    )
    .coords(47.798417, -1.842606)
    .aliases("Brittany Bretagne Malon Guipry-Messac Ille-et-Vilaine"),
    Place::new(
        "fr237",
        "Guily Glas Lock 237",
        "Aulne River, France",
        "Daily high at tide gauge and boat passages / Apr-Nov 2024",
        BRITTANY,
    )
    .coords(48.212669, -4.095193)
    .aliases("Brittany Bretagne Guily Glaz Nantes Brest Canal Port-Launay Finistère"),
];

const TAG: u16 = Ctrl::TAG;
const PANAMA: [usize; 9] = [0, 31, 60, 91, 121, 152, 182, 213, 244];
const LOCKS: [usize; 9] = [0, 31, 61, 92, 122, 153, 184, 214, 245];
const APRIL: [usize; 9] = [0, 30, 61, 91, 122, 153, 183, 214, 244];
const ANCHORS: [usize; 3] = [45, 113, 227];
static LEVELS: std::sync::LazyLock<Vec<u8>> =
    archive_bytes!("gatun_replay/levels.bin", PANAMA[8] * 2);
const NX: usize = 101;
const NY: usize = 86;
const XL: f32 = 0.554;
const XR: f32 = 0.961;
const WT: f32 = 0.160;
const WB: f32 = 0.486;
const TT: f32 = 0.625;
const TB: f32 = 0.875;

type P = (f32, f32);
type Ink = [u8; 3];
fn class_inks() -> [Ink; 3] {
    let k = inks();
    [k.primary, k.blue, k.warm]
}
#[derive(Clone, Copy, Debug)]
struct Month {
    class: [u32; 3],
    total: u32,
}
impl Month {
    fn new(class: [u32; 3]) -> Self {
        let total = class.iter().sum();
        assert!(total > 0);
        Self { class, total }
    }
}

#[derive(Clone, Copy, PartialEq)]
enum Cargo {
    Ocean,
    Seaway,
    Grain,
    Boats,
}

struct Replay {
    place: Place,
    cargo: Cargo,
    start: &'static [usize; 9],
    water: Vec<u16>,
    traffic: [Month; 8],
    bounds: [f32; 4],
    relief: Vec<u8>,
    cover: Vec<u8>,
    anchors: [usize; 3],
    low: usize,
    high: usize,
    ticks: [f32; 4],
    totals: f32,
    rates: f32,
}

fn gatun() -> &'static Replay {
    static CACHE: OnceLock<Replay> = OnceLock::new();
    CACHE.get_or_init(|| {
        let values: Vec<_> = archive_text!("gatun_replay/transits.csv")
            .lines()
            .skip(1)
            .enumerate()
            .map(|(i, line)| {
                let v: Vec<_> = line.split(',').collect();
                assert_eq!(v.len(), 5);
                assert_eq!(v[0], format!("2024-{:02}", i + 1));
                let read = |j: usize| v[j].parse::<u32>().unwrap();
                let item = Month::new([read(1), read(2), read(3)]);
                assert_eq!(item.total, read(4));
                item
            })
            .collect();
        let relief = crate::asset_codec::inflate_zlib(include_bytes!(concat!(
            env!("WORLDDATA_FIXTURES_DIR"),
            "/gatun_replay/relief.z"
        )));
        assert_eq!(relief.len(), 2 * NX * NY);
        Replay {
            place: PLACES[0],
            cargo: Cargo::Ocean,
            start: &PANAMA,
            water: levels(&LEVELS),
            traffic: values.try_into().unwrap(),
            bounds: [-80.181_25, 8.802_083, -79.347_916, 9.510_416],
            relief,
            cover: Vec::new(),
            anchors: ANCHORS,
            low: 113,
            high: 243,
            ticks: [80., 82., 84., 86.],
            totals: 1000.,
            rates: 35.,
        }
    })
}

fn levels(bytes: &[u8]) -> Vec<u16> {
    let (values, rest) = bytes.as_chunks::<2>();
    assert!(rest.is_empty());
    values.iter().copied().map(u16::from_le_bytes).collect()
}

fn replay(site: usize) -> &'static Replay {
    if site == 0 {
        return gatun();
    }
    static CACHE: OnceLock<Vec<Replay>> = OnceLock::new();
    let locks = CACHE.get_or_init(|| {
        let bytes = crate::asset_codec::inflate_zlib(include_bytes!(concat!(
            env!("WORLDDATA_FIXTURES_DIR"),
            "/gatun_replay/locks.z"
        )));
        let mut data = bytes.as_slice();
        let records = PLACES[1..]
            .iter()
            .map(|&place| Replay::load(place, &mut data))
            .collect();
        assert!(data.is_empty());
        records
    });
    &locks[site - 1]
}

fn take<const N: usize>(data: &mut &[u8]) -> [u8; N] {
    data.split_off(..N).unwrap().try_into().unwrap()
}

impl Replay {
    fn load(place: Place, data: &mut &[u8]) -> Self {
        let id = take::<8>(data);
        assert_eq!(
            std::str::from_utf8(&id).unwrap().trim_end_matches('\0'),
            place.id
        );
        let bounds = std::array::from_fn(|_| f32::from_le_bytes(take(data)));
        let (cargo, start) = match place.id {
            "welland" | "seaway" => (Cargo::Seaway, &LOCKS),
            "fr25" => (Cargo::Boats, &LOCKS),
            "fr21" | "fr12" | "fr13" | "fr237" => (Cargo::Boats, &APRIL),
            _ => (Cargo::Grain, &LOCKS),
        };
        let water = levels(data.split_off(..start[8] * 2).unwrap());
        let traffic = std::array::from_fn(|_| {
            Month::new(std::array::from_fn(|_| u32::from_le_bytes(take(data))))
        });
        let relief = data.split_off(..2 * NX * NY).unwrap().to_vec();
        let cover = data.split_off(..(NX / 2) * (NY / 2)).unwrap().to_vec();
        let mut rec = Self {
            place,
            cargo,
            start,
            water,
            traffic,
            bounds,
            relief,
            cover,
            anchors: [0; 3],
            low: 0,
            high: 0,
            ticks: [0.; 4],
            totals: 0.,
            rates: 0.,
        };
        rec.scale();
        rec
    }

    // Key dates are observed extrema and the largest absolute seven-day
    // change on a different date. A gap never contributes to the ranking.
    fn scale(&mut self) {
        let dates = 0..self.water.len();
        self.low = dates
            .clone()
            .filter(|&d| self.water[d] != 0)
            .min_by_key(|&d| self.water[d])
            .unwrap();
        self.high = dates.clone().max_by_key(|&d| self.water[d]).unwrap();
        let change = dates
            .filter(|&d| d != self.low && d != self.high)
            .filter_map(|d| Some((self.change(d)?.abs(), d)))
            .max()
            .unwrap()
            .1;
        self.anchors = [self.low, self.high, change];
        self.anchors.sort_unstable();
        let first = self.daily(self.low).unwrap().floor();
        let step = ((self.daily(self.high).unwrap() - first) / 3.)
            .ceil()
            .max(1.);
        self.ticks = std::array::from_fn(|i| first + step * i as f32);
        let step = if self.cargo == Cargo::Grain {
            100_000.
        } else {
            50.
        };
        let maximum = self.traffic.iter().map(|t| t.total).max().unwrap() as f32;
        self.totals = (maximum / step).ceil() * step;
        let step = if self.cargo == Cargo::Grain {
            2000.
        } else {
            2.
        };
        let maximum = (0..8).map(|m| self.rate(m)).fold(0., f32::max);
        self.rates = (maximum / step).ceil() * step;
    }

    fn month(&self, d: usize) -> usize {
        self.start.partition_point(|&s| s <= d) - 1
    }
    fn month_name(&self, m: usize) -> &'static str {
        let first = match *self.start {
            PANAMA => 0,
            APRIL => 3,
            _ => 2,
        };
        display::MONTHS[m + first]
    }
    fn date(&self, d: usize) -> String {
        let m = self.month(d);
        format!("{} {:02}", self.month_name(m), d - self.start[m] + 1)
    }
    fn days(&self, m: usize) -> usize {
        self.start[m + 1] - self.start[m]
    }
    fn daily(&self, d: usize) -> Option<f32> {
        let v = self.water[d];
        // Offset signed millimetres so a real gauge zero is distinct from a gap.
        let zero = if self.cargo == Cargo::Boats {
            32768.
        } else {
            0.
        };
        (v != 0).then_some((f32::from(v) - zero) / self.units().0)
    }
    fn units(&self) -> (f32, &'static str, usize) {
        if self.cargo == Cargo::Boats {
            (10., "CM", 1) // PHyC stores millimetres relative to a local gauge zero.
        } else {
            (100., "FT", 2)
        }
    }
    fn level(&self, d: usize) -> String {
        let (_, unit, digits) = self.units();
        self.daily(d).map_or("NO DAILY READING".into(), |v| {
            format!("{v:.digits$} {unit}")
        })
    }
    fn change(&self, d: usize) -> Option<i32> {
        let now = self.water[d];
        let then = self.water[d.checked_sub(7)?];
        (now != 0 && then != 0).then_some(i32::from(now) - i32::from(then))
    }
    fn weekly(&self, d: usize) -> String {
        let (scale, unit, digits) = self.units();
        self.change(d).map_or_else(
            || "7D CHANGE N/A".to_string(),
            |v| format!("7D CHANGE {:+.digits$} {unit}", v as f32 / scale),
        )
    }
    fn passages(&self) -> u32 {
        self.traffic.iter().map(|row| row.total).sum()
    }
    fn passage_share(&self, m: usize) -> String {
        let total = self.passages();
        let month = self.traffic[m].total;
        format!(
            "{month} OF {total}  /  {:.1}%",
            100. * month as f32 / total as f32
        )
    }
    fn rate(&self, m: usize) -> f32 {
        self.traffic[m].total as f32 / self.days(m) as f32
    }
    fn rate_label(&self, m: usize) -> String {
        // A single passage in an entire month still has a nonzero daily rate.
        let digits = if self.cargo == Cargo::Boats { 2 } else { 1 };
        format!("{:.digits$}", self.rate(m))
    }
    fn height(&self, x: usize, y: usize) -> f32 {
        let i = 2 * (y * NX + x);
        f32::from(i16::from_le_bytes([self.relief[i], self.relief[i + 1]]))
    }
    fn water_fraction(&self, v: f32) -> f32 {
        (v - self.ticks[0]) / (self.ticks[3] - self.ticks[0])
    }
    fn tx(&self, d: usize) -> f32 {
        XL + (XR - XL) * d as f32 / self.water.len() as f32
    }
    fn wy(&self, v: f32) -> f32 {
        WB - (WB - WT) * self.water_fraction(v)
    }
    fn traffic_ticks(&self, total: bool) -> [f32; 3] {
        let limit = if total { self.totals } else { self.rates };
        [0., limit * 0.5, limit]
    }
    fn ty(&self, v: f32, total: bool) -> f32 {
        TB - (TB - TT) * v / self.traffic_ticks(total)[2]
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Pick {
    Day(usize),
    Month(usize),
    Anchor,
}
#[derive(Clone, Copy, Debug, Eq, PartialEq, Hash)]
pub(crate) struct Ctrl {
    site: usize,
    d: usize,
    totals: bool,
    tour: Option<u64>,
}
impl Default for Ctrl {
    fn default() -> Self {
        Self {
            site: 0,
            d: ANCHORS[0],
            totals: false,
            tour: None,
        }
    }
}
impl Ctrl {
    pub(super) fn is_3d(self) -> bool {
        true
    }

    pub(super) fn locate(&mut self, index: usize) {
        let site = if index < PLACES.len() { index } else { 0 };
        if self.site != site {
            *self = Self {
                site,
                d: replay(site).anchors[0],
                ..Self::default()
            };
        }
    }

    fn current(mut self, t: u64) -> Self {
        if let Some(s) = self.tour {
            let len = replay(self.site).water.len();
            self.d = (self.d + (t.saturating_sub(s) / 8 % len as u64) as usize) % len;
        }
        self
    }
    pub(super) fn set(&mut self, p: Pick, t: u64) {
        *self = self.current(t);
        let a = replay(self.site);
        let m = a.month(self.d);
        self.d = match p {
            Pick::Day(d) => d.min(a.water.len() - 1),
            Pick::Month(i) => {
                let i = i.min(7);
                a.start[i] + (self.d - a.start[m]).min(a.days(i) - 1)
            }
            Pick::Anchor => a
                .anchors
                .iter()
                .copied()
                .find(|&d| d > self.d)
                .unwrap_or(a.anchors[0]),
        };
        self.tour = None;
    }
    pub(super) fn action(&mut self, op: WidgetOp, t: u64) {
        let c = self.current(t);
        match op {
            WidgetOp::Tab(d) => self.set(
                Pick::Month(replay(c.site).month(c.d).saturating_add_signed(d.into())),
                t,
            ),
            WidgetOp::Item(d) => self.set(Pick::Day(c.d.saturating_add_signed(d.into())), t),
            WidgetOp::Zoom(d) => {
                self.set(Pick::Day(c.d.saturating_add_signed(isize::from(d) * 7)), t)
            }
            WidgetOp::Verb => self.set(Pick::Anchor, t),
            WidgetOp::View => self.totals = !self.totals,
            WidgetOp::Tour => {
                *self = c;
                self.tour = self.tour.is_none().then_some(t);
            }
            _ => {}
        }
    }
}
#[derive(Clone, Copy)]
struct Table(OrthoCam25, &'static Replay);
impl Table {
    fn new(c: OrbitCamera, site: usize) -> Self {
        Self(
            display::camera(
                -0.36 + (c.yaw_off * 0.42).clamp(-0.30, 0.48),
                (0.90 + c.pitch_off * 0.32).clamp(0.69, 1.10),
                0.251,
                0.385,
                1.,
                10.,
            ),
            replay(site),
        )
    }
    fn at(self, x: f32, y: f32, h: f32) -> (P, f32) {
        let c = self.0;
        let ((a, b), d, _) = c.project((x, h, y));
        ((c.cx + 0.169 * (a - c.cx), c.cy + 0.199 * (b - c.cy)), d)
    }
    fn geo(self, lon: f32, lat: f32, h: f32) -> P {
        let [w, s, e, n] = self.1.bounds;
        self.at(
            2. * (lon - w) / (e - w) - 1.,
            1. - 2. * (lat - s) / (n - s),
            h,
        )
        .0
    }
    fn gauge(self, h: f32) -> P {
        let (lat, lon) = self.1.place.coordinates.unwrap();
        self.geo(lon as f32, lat as f32, h)
    }
}
fn zshape(z: f32) -> f32 {
    if z >= 0. {
        (z / 11000.).sqrt() * 0.34
    } else {
        z / 3800.
    }
}
fn mesh(c: Table, x: usize, y: usize) -> (P, f32) {
    c.at(
        2. * x as f32 / (NX - 1) as f32 - 1.,
        1. - 2. * y as f32 / (NY - 1) as f32,
        zshape(c.1.height(x, y)),
    )
}
fn relief_ink(h: [f32; 4]) -> Ink {
    let m = h.iter().sum::<f32>() * 0.25;
    let k = (0.90 + (h[2] + h[3] - h[0] - h[1]) * 0.00068 + (h[1] + h[2] - h[0] - h[3]) * 0.00032)
        .clamp(0.43, 1.45);
    let ink = if m >= 0. {
        lerp_rgb(
            crate::holo::stage25d::scale_rgb(inks().primary, 0.48),
            inks().soil,
            (m / 460.).clamp(0., 1.).sqrt(),
        )
    } else {
        lerp_rgb(
            inks().ocean,
            inks().shelf,
            (1. + m / 800.).clamp(0., 1.).powf(1.25),
        )
    };
    scale_rgb(ink, k)
}
fn mesh_map(f: &mut PixelFb, c: Table) {
    let corners = [(-1., -1.), (1., -1.), (1., 1.), (-1., 1.)];
    let base = corners.map(|(x, y)| c.at(x, y, -0.34).0);
    let skirt = corners.map(|(x, y)| c.at(x, y, -0.435).0);
    quad(f, skirt, inks().night, 0.84);
    quad(f, base, inks().wall, 0.92);
    for i in 0..4 {
        let j = (i + 1) % 4;
        quad(f, [base[i], base[j], skirt[j], skirt[i]], inks().wall, 0.95);
        line(f, base[i], base[j], inks().dim, 0.52);
    }
    let coords = |n: usize, end: usize| (n + 2).min(end);
    let mut faces = Vec::new();
    for y in (0..NY - 1).step_by(2) {
        for x in (0..NX - 1).step_by(2) {
            let (a, b) = (coords(x, NX - 1), coords(y, NY - 1));
            let indices = [(x, y), (a, y), (a, b), (x, b)];
            let q = indices.map(|(x, y)| mesh(c, x, y));
            let mut ink = relief_ink(indices.map(|(x, y)| c.1.height(x, y)));
            if let Some(&coverage) = c.1.cover.get((y / 2) * (NX / 2) + x / 2) {
                // Emphasize narrow channels without changing the relief geometry.
                let fraction = f32::from(coverage) / 255.;
                ink = lerp_rgb(ink, inks().cool, fraction.sqrt().sqrt() * 0.9);
            }
            faces.push(((q[0].1 + q[2].1) * 0.5, q.map(|(p, _)| p), ink));
        }
    }
    faces.sort_by(|a, b| a.0.total_cmp(&b.0));
    for (_, q, ink) in faces {
        let q = q.map(|p| px(f, p));
        let lo = q.iter().map(|p| p.1).fold(f32::INFINITY, f32::min);
        let hi = q.iter().map(|p| p.1).fold(f32::NEG_INFINITY, f32::max);
        f.fill_poly_even_odd(
            &[&q],
            lo.floor().max(0.) as usize,
            hi.ceil() as usize,
            |f, y, x0, x1| f.blend_span_u8(y, x0, x1, ink, 256),
        );
    }
    let a = c.at(-0.82, -0.80, 0.022).0;
    let b = c.at(-0.82, -1.0, 0.022).0;
    line(f, a, b, inks().text, 0.83);
    for x in [-0.86, -0.78] {
        line(f, b, c.at(x, -0.95, 0.022).0, inks().text, 0.83);
    }
}
fn chart(f: &mut PixelFb, a: &Replay, total: bool) {
    rect(f, (XL, WT), (XR, WB), inks().wall, 0.66);
    rect(f, (XL, TT), (XR, TB), inks().wall, 0.69);
    for i in a.ticks {
        line(f, (XL, a.wy(i)), (XR, a.wy(i)), inks().dim, 0.35);
    }
    for i in a.traffic_ticks(total) {
        line(
            f,
            (XL, a.ty(i, total)),
            (XR, a.ty(i, total)),
            inks().dim,
            0.37,
        );
    }
    for &d in a.start {
        let x = a.tx(d);
        line(f, (x, WT), (x, WB), inks().dim, 0.35);
        line(f, (x, TT), (x, TB), inks().dim, 0.36);
    }
    for d in 1..a.water.len() {
        if let (Some(prev), Some(next)) = (a.daily(d - 1), a.daily(d)) {
            let x = a.tx(d - 1);
            let z = a.tx(d);
            let segment = [(x, a.wy(prev)), (z, a.wy(next))];
            quad(
                f,
                [segment[0], segment[1], (z, WB), (x, WB)],
                inks().cool,
                0.19,
            );
            line(f, segment[0], segment[1], inks().cool, 0.94);
        }
    }
    for d in a.anchors {
        if let Some(v) = a.daily(d) {
            let (x, y) = px(f, (a.tx(d), a.wy(v)));
            f.pixel_blip(x, y, inks().warm, inks().text, 2);
        }
    }
    for m in 0..8 {
        monthly_bar(f, a, m, total, false);
    }
}
fn monthly_bar(f: &mut PixelFb, a: &Replay, m: usize, total: bool, active: bool) {
    let row = &a.traffic[m];
    let left = a.tx(a.start[m]) + 0.004;
    let right = a.tx(a.start[m + 1]) - 0.004;
    let divisor = if total { 1. } else { a.days(m) as f32 };
    let mut acc = 0.;
    for (k, v) in row.class.iter().enumerate().filter(|(_, v)| **v > 0) {
        let low = a.ty(acc, total);
        acc += *v as f32 / divisor;
        let high = a.ty(acc, total);
        rect(
            f,
            (left, high),
            (right, low),
            class_inks()[k],
            if active { 0.82 } else { 0.48 },
        );
        line(
            f,
            (left, high),
            (right, high),
            class_inks()[k],
            if active { 0.95 } else { 0.70 },
        );
    }
}
fn backdrop(f: &mut PixelFb, p: Table, total: bool) {
    f.fill_bg(color_rgb(theme::pal().night_bg));
    let edge = color_rgb(theme::pal().edge);
    line(f, (0.024, 0.079), (0.977, 0.079), edge, 0.91);
    line(f, (0.497, 0.117), (0.497, 0.934), edge, 0.69);
    line(f, (0.024, 0.657), (0.470, 0.657), edge, 0.67);
    line(f, (0.024, 0.955), (0.977, 0.955), edge, 0.70);
    mesh_map(f, p);
    chart(f, p.1, total);
    for i in 0..4 {
        let x = 0.057 + i as f32 * 0.101;
        line(f, (x, 0.825), (x, 0.881), inks().dim, 0.53);
    }
}
fn dial(f: &mut PixelFb, p: Table, c: Ctrl) {
    let a = p.1;
    let p0 = p.gauge(0.018);
    let (x, y) = px(f, p0);
    f.ring_aa(x, y, 6.5, inks().cool, 0.80, 3.0, 0.78, false);
    let lo = p.gauge(0.089);
    let hi = p.gauge(0.53);
    let half = 0.012;
    let shift = |a: P, s| (a.0 + s, a.1);
    let tank = [
        shift(hi, -half),
        shift(hi, half),
        shift(lo, half),
        shift(lo, -half),
    ];
    quad(f, tank, inks().wall, 0.88);
    for (a, b) in tank.into_iter().zip(tank.into_iter().cycle().skip(1)) {
        line(f, a, b, inks().cool, 0.65);
    }
    line(f, p0, lo, inks().text, 0.62);
    for z in 0..=6 {
        let t = z as f32 / 6.;
        let p = (lo.0 + (hi.0 - lo.0) * t, lo.1 + (hi.1 - lo.1) * t);
        line(
            f,
            shift(p, -half * 0.75),
            shift(p, half * 0.87),
            inks().dim,
            0.49,
        );
    }
    if let Some(v) = a.daily(c.d) {
        let t = a.water_fraction(v).clamp(0., 1.);
        let m = (lo.0 + (hi.0 - lo.0) * t, lo.1 + (hi.1 - lo.1) * t);
        quad(
            f,
            [
                shift(m, -half),
                shift(m, half),
                shift(lo, half),
                shift(lo, -half),
            ],
            inks().cool,
            0.67,
        );
        line(
            f,
            shift(m, -half * 1.3),
            shift(m, half * 1.3),
            inks().text,
            0.98,
        );
        let (x, y) = px(f, m);
        f.pixel_blip(x, y, inks().text, inks().cool, 1);
    }
}
fn dynamic(f: &mut PixelFb, p: Table, c: Ctrl) {
    let a = p.1;
    dial(f, p, c);
    let m = a.month(c.d);
    let cx = a.tx(c.d);
    let left = a.tx(a.start[m]);
    let right = a.tx(a.start[m + 1]);
    rect(f, (left, WT), (right, WB), inks().cool, 0.071);
    rect(f, (left, TT), (right, TB), inks().cool, 0.062);
    monthly_bar(f, a, m, c.totals, true);
    if let Some(d) = c.d.checked_sub(7).filter(|_| a.change(c.d).is_some()) {
        rect(f, (a.tx(d), WT), (cx, WB), inks().warm, 0.10);
        line(f, (a.tx(d), WT), (a.tx(d), WB), inks().warm, 0.42);
    }
    line(f, (cx, WT), (cx, WB), inks().text, 0.65);
    line(
        f,
        (left + 0.004, TB + 0.010),
        (right - 0.004, TB + 0.010),
        inks().text,
        0.78,
    );
    if let Some(v) = a.daily(c.d) {
        let (x, y) = px(f, (cx, a.wy(v)));
        f.ring_aa(x, y, 6.5, inks().cool, 0.87, 3.4, 1., true);
        f.pixel_blip(x, y, inks().text, inks().cool, 2);
    }
    let row = &a.traffic[m];
    let total = if a.cargo == Cargo::Boats {
        rect(f, (0.057, 0.835), (0.36, 0.873), inks().wall, 0.9);
        a.passages()
    } else {
        row.total
    };
    let mut x = 0.057;
    for (k, v) in row.class.iter().enumerate().filter(|(_, v)| **v > 0) {
        let end = x + 0.303 * *v as f32 / total as f32;
        rect(f, (x, 0.835), (end, 0.873), class_inks()[k], 0.76);
        line(f, (x, 0.835), (end, 0.835), class_inks()[k], 0.97);
        x = end;
    }
}
fn native(f: &mut PixelFb, p: Table, c: Ctrl, moving: bool) {
    cache::get_or_render(
        f,
        BackdropKey {
            tag: TAG,
            w: f.w as u16,
            h: f.h as u16,
            pal_hash: display::palette_hash(),
            params: holo::sig_hash(&[
                u64::from(p.0.sin_y.to_bits()),
                u64::from(p.0.sin_p.to_bits()),
                u64::from(c.totals),
                c.site as u64,
            ]),
        },
        moving,
        |f| backdrop(f, p, c.totals),
    );
    dynamic(f, p, c);
}
fn current(s: &SceneState) -> Ctrl {
    Ctrl::read(s).current(s.tick)
}
struct Classes {
    keys: [&'static str; 3],
    full: [&'static str; 3],
}
struct Legend {
    scale: &'static str,
    tally: &'static str,
    measure: &'static str,
    note: &'static str,
    classes: Option<Classes>,
    credit: &'static str,
}

impl Cargo {
    fn legend(self) -> Legend {
        match self {
            Self::Ocean => Legend {
                scale: "OCEANGOING",
                tally: "BEAM MIX / ACTUAL TRANSITS",
                measure: "TRANSITS",
                note: "BY VESSEL BEAM / FT",
                classes: Some(Classes {
                    keys: ["<91 FT", "91-<107", "107+ FT"],
                    full: ["BEAM <91 FT", "91 TO <107 FT", "107+ FT"],
                }),
                credit: "ACP / ACTUAL OCEANGOING TRANSITS",
            },
            Self::Seaway => Legend {
                scale: "TOLL TRANSITS",
                tally: "SECTION TOLL TRANSITS",
                measure: "TRANSITS",
                note: "UP/DOWN LOADED / BALLAST BOTH WAYS",
                classes: Some(Classes {
                    keys: ["UP", "DOWN", "BALLAST"],
                    full: ["UP LOADED", "DOWN LOADED", "BALLAST BOTH WAYS"],
                }),
                credit: "GLS + SLSMC TOLL TRAFFIC / NOAA CO-OPS",
            },
            Self::Grain => Legend {
                scale: "GRAIN / 1000 SHORT TONS",
                tally: "DOWNBOUND GRAIN / SHORT TONS",
                measure: "SHORT TONS",
                note: "REST = WHEAT AND OTHER GRAINS",
                classes: Some(Classes {
                    keys: ["CORN", "SOY", "REST"],
                    full: ["CORN", "SOYBEANS", "WHEAT + OTHER"],
                }),
                credit: "USDA / USACE / DOWNBOUND GRAIN",
            },
            Self::Boats => Legend {
                scale: "BOAT PASSAGES",
                tally: "BOAT PASSAGES",
                measure: "BOAT PASSAGES",
                note: "SHARE OF THE EIGHT-MONTH TOTAL",
                classes: None,
                credit: "REGION BRETAGNE / EAUFRANCE PHYC",
            },
        }
    }
}
impl Replay {
    fn title(&self) -> String {
        match self.cargo {
            Cargo::Ocean => {
                "PANAMA CANAL AUTHORITY   /   GATUN LAKE & OCEANGOING TRAFFIC   /   JAN-AUG 2024"
                    .into()
            }
            Cargo::Seaway => format!(
                "GLS + SLSMC / {} / SECTION TRANSITS / MAR-OCT 2024",
                self.place.name.to_ascii_uppercase()
            ),
            Cargo::Grain => format!(
                "USACE + USDA / {} / DOWNBOUND GRAIN / MAR-OCT 2024",
                self.place.name.to_ascii_uppercase()
            ),
            Cargo::Boats => format!(
                "BRITTANY / {} / BOAT PASSAGES / {}-{} 2024",
                self.place.name.to_uppercase(),
                self.month_name(0),
                self.month_name(7)
            ),
        }
    }
    fn gauge_name(&self) -> String {
        match self.place.id {
            "gatun" => "GATUN".into(),
            "welland" => "BUFFALO".into(),
            "seaway" => "OGDENSBURG".into(),
            "fr21" => "LE GUESLIN".into(),
            "fr13" => "MALON".into(),
            _ => self
                .place
                .name
                .split(" Lock")
                .next()
                .unwrap()
                .to_ascii_uppercase(),
        }
    }
    fn measurement(&self) -> (&'static str, &'static str) {
        match self.place.id {
            "gatun" => ("LEVEL", "GATUN / DAILY LEVEL IN FEET"),
            "welland" => ("BUFFALO", "BUFFALO / DAILY MEAN FT IGLD 1985"),
            "seaway" => ("OGDENSBURG", "OGDENSBURG / DAILY MEAN FT IGLD 1985"),
            "co01" | "co24" => ("FOREBAY", "MEAN FOREBAY ELEVATION / FT"),
            "mi15" | "oh42" | "oh52" => ("STAGE", "UPPER GAUGE STAGE / 12 UTC / FT"),
            "fr25" => ("LOWER GAUGE", "DOWNSTREAM STAGE / 12 UTC / CM"),
            "fr12" => ("STAGE", "LOCAL GAUGE STAGE / 12 UTC / CM"),
            "fr13" | "fr21" => ("UPPER GAUGE", "UPSTREAM STAGE / 12 UTC / CM"),
            "fr237" => ("TIDE HIGH", "TIDE GAUGE / DAILY MAX UTC / CM"),
            _ => ("POOL", "POOL ELEVATION / 12 UTC / FT"),
        }
    }
    fn region(&self) -> String {
        match self.place.id {
            "gatun" => "PANAMA ISTHMUS / NOAA RELIEF".into(),
            "welland" => "LAKE ERIE / NOAA RELIEF".into(),
            "seaway" => "ST. LAWRENCE / NOAA RELIEF".into(),
            _ => format!(
                "{} / NOAA RELIEF",
                self.place
                    .region
                    .split(',')
                    .next()
                    .unwrap()
                    .to_ascii_uppercase()
            ),
        }
    }
    fn footer(&self) -> String {
        let source = match self.cargo {
            Cargo::Ocean => "ACP",
            Cargo::Seaway => "NOAA",
            Cargo::Grain => "USACE",
            Cargo::Boats => "PHYC",
        };
        format!(
            "7-DAY WINDOW   /   LOW {} ON {}   /   HIGH {} ON {}   /   {source}",
            self.level(self.low),
            self.date(self.low),
            self.level(self.high),
            self.date(self.high)
        )
    }
}
fn map_labels(b: &mut Buffer, r: Rect, p: Table) {
    let a = p.1;
    text_at(b, r, (0.032, 0.010), &a.region(), TEAL);
    let (x, y) = p.gauge(0.34);
    let gauge = a.gauge_name();
    text_at(
        b,
        r,
        (x - (gauge.len() + 2) as f32 / f32::from(r.width), y),
        &gauge,
        MINT,
    );
    let scale = if a.cargo == Cargo::Ocean {
        "LAKE ELEVATION"
    } else {
        "GAUGE SCALE"
    };
    let sep = if a.ticks[0] < 0. { " TO " } else { "-" };
    text_at(
        b,
        r,
        (0.038, 0.114),
        &format!(
            "{scale} / {:.0}{sep}{:.0} {}",
            a.ticks[0],
            a.ticks[3],
            a.units().1
        ),
        MUTED,
    );
    if a.cargo == Cargo::Ocean {
        for (l, (x, y)) in [
            ("CARIBBEAN", p.geo(-79.75, 9.45, 0.075)),
            ("PACIFIC", p.geo(-79.63, 8.87, 0.082)),
        ] {
            text_at(b, r, (x - 0.017, y + 0.035), l, TEAL);
        }
    } else {
        text_at(
            b,
            r,
            (0.032, 0.591),
            "WATER MASK / ESA WORLDCOVER 2021",
            MUTED,
        );
    }
}
fn labels(b: &mut Buffer, r: Rect, p: Table, c: Ctrl) {
    let a = p.1;
    let legend = a.cargo.legend();
    map_labels(b, r, p);
    text_at(b, r, (0.515, 0.010), a.measurement().1, TEAL);
    let unit = if c.totals {
        "MONTHLY"
    } else {
        "MONTHLY AVG / DAY"
    };
    text_at(
        b,
        r,
        (0.515, 0.536),
        &format!("{} / {unit}", legend.scale),
        TEAL,
    );
    text_at(
        b,
        r,
        (0.032, 0.687),
        &format!("{} {}", a.month_name(a.month(c.d)), legend.tally),
        TEAL,
    );
    text_at(b, r, (0.032, 0.916), legend.note, MUTED);
    for v in a.ticks {
        text_at(b, r, (0.514, a.wy(v) - 0.012), &format!("{v:.0}"), MUTED);
    }
    for v in a.traffic_ticks(c.totals) {
        let n = if a.cargo == Cargo::Grain {
            v / 1000.
        } else {
            v
        };
        text_at(
            b,
            r,
            (0.507, a.ty(v, c.totals) - 0.012),
            &n.to_string(),
            MUTED,
        );
    }
    for m in 0..8 {
        text_at(
            b,
            r,
            (a.tx(a.start[m]) + 0.010, 0.912),
            a.month_name(m),
            MUTED,
        );
    }
    let m = a.month(c.d);
    let t = &a.traffic[m];
    let Some(classes) = legend.classes else {
        return text_at(b, r, (0.050, 0.759), &a.passage_share(m), MINT);
    };
    for (i, key) in classes.keys.into_iter().enumerate() {
        let ink = class_inks()[i];
        let color = Color::Rgb(ink[0], ink[1], ink[2]);
        text_at(
            b,
            r,
            (0.050 + 0.143 * i as f32, 0.759),
            &format!("{key} {}", t.class[i]),
            color,
        );
    }
}
fn compact(b: &mut Buffer, r: Rect, c: Ctrl) {
    let a = replay(c.site);
    let m = a.month(c.d);
    let t = a.traffic[m];
    let key = a.cargo.legend();
    let report = if c.totals {
        format!("{} {}", t.total, key.measure)
    } else {
        format!("{} {}/DAY AVG", a.rate_label(m), key.measure)
    };
    let title = match a.place.id {
        "welland" => "WELLAND".into(),
        "seaway" => "ST. LAWRENCE".into(),
        _ => a.gauge_name(),
    };
    let (gauge, water_label) = a.measurement();
    let total = format!("{} {report}", a.month_name(m));
    let weekly = a.weekly(c.d);
    let level = if r.height <= 3 {
        format!("{gauge} {} / {weekly}", a.level(c.d))
    } else {
        format!("{gauge} {}", a.level(c.d))
    };
    let details = if let Some(classes) = key.classes {
        std::array::from_fn(|i| format!("{}  {}", classes.full[i], t.class[i]))
    } else {
        let peak = (0..8).max_by_key(|&i| a.traffic[i].total).unwrap();
        let high = format!(
            "PEAK MONTH  {}  {}",
            a.month_name(peak),
            a.traffic[peak].total
        );
        [a.passage_share(m), key.note.into(), high]
    };
    let area = display::readout(
        b,
        r,
        &[
            &format!("{title} / {} 2024", a.date(c.d)),
            &level,
            if r.height <= 3 { &total } else { &weekly },
            &total,
            &details[0],
            &details[1],
            &details[2],
            key.credit,
        ],
    );
    let axis = if a.cargo == Cargo::Ocean {
        "LEVEL FT / JAN-AUG 2024"
    } else {
        water_label
    };
    display::plot(b, area, axis, a.water.len(), c.d, |d| a.daily(d));
}
pub(super) fn render(b: &mut Buffer, r: Rect, s: &SceneState) {
    let c = current(s);
    let Some(plot) = Ctrl::canvas(r, s) else {
        return compact(b, r, c);
    };
    let area = plot.area;
    let p = Table::new(s.camera, c.site);
    display::present(
        b,
        area,
        TAG,
        (c, p.0.sin_y.to_bits(), p.0.sin_p.to_bits()),
        |f| native(f, p, c, s.camera.moving()),
    );
    if let Some(r) = plot.summary {
        return compact(b, r, c);
    }
    let a = p.1;
    let m = a.month(c.d);
    let metric = match a.cargo {
        Cargo::Ocean => "COMPLETED TRANSITS",
        Cargo::Seaway => "SECTION TOLL TRANSITS",
        Cargo::Grain => "SHORT TONS",
        Cargo::Boats => "BOAT PASSAGES",
    };
    display::header(
        b,
        r,
        &a.title(),
        &format!(
            "{} 2024   /   {}   /   {}   /   {}",
            a.date(c.d),
            a.level(c.d),
            a.weekly(c.d),
            display::mode(c.tour)
        ),
        &format!(
            "{}   /   {} {metric}   /   {} PER DAY ON AVERAGE",
            a.month_name(m),
            a.traffic[m].total,
            a.rate_label(m)
        ),
    );
    labels(b, area, p, c);
    display::footer(b, r, &a.footer());
}
fn pick_norm((x, y): P, p: Table) -> Option<Pick> {
    let archive = p.1;
    if (XL..XR).contains(&x) {
        let d = (((x - XL) / (XR - XL) * archive.water.len() as f32) as usize)
            .min(archive.water.len() - 1);
        if (WT..=0.508).contains(&y) {
            return Some(Pick::Day(d));
        }
        if (TT..=0.943).contains(&y) {
            return Some(Pick::Month(archive.month(d)));
        }
    }
    let (a, b) = p.gauge(0.34);
    (x < 0.49 && (x - a).powi(2) + 0.45 * (y - b).powi(2) < 0.038_f32.powi(2))
        .then_some(Pick::Anchor)
}
pub(super) fn pick(hit: display::Hit, s: &SceneState) -> Option<Pick> {
    pick_norm(hit.point, Table::new(s.camera, Ctrl::read(s).site))
}
#[cfg(test)]
mod tests {
    use super::*;
    use crate::tracking::Tracking;
    use std::collections::BTreeMap;
    #[test]
    fn published_water_and_transit_checks() {
        let a = gatun();
        assert_eq!((0..244).filter(|&d| a.daily(d).is_some()).count(), 244);
        assert_eq!(a.days(1), 29);
        assert_eq!(a.daily(ANCHORS[0]), Some(81.0));
        assert_eq!(a.daily(ANCHORS[1]), Some(80.17));
        assert_eq!(a.daily(ANCHORS[2]), Some(85.38));
        assert_eq!(a.traffic[1].class, [132, 329, 201]);
        assert_eq!(a.traffic[7].class, [153, 524, 280]);
        assert_eq!(format!("{:.1}/{:.1}", a.rate(1), a.rate(7)), "22.8/30.9");
    }
    #[test]
    fn seven_calendar_days_never_wraps_behind_january() {
        let a = gatun();
        assert_eq!(a.change(6), None);
        assert_eq!(
            a.change(7),
            Some(i32::from(a.water[7]) - i32::from(a.water[0]))
        );
        assert_eq!(
            a.change(a.start[2]),
            Some(i32::from(a.water[60]) - i32::from(a.water[53]))
        );
        assert_eq!(
            (0..244).filter_map(|d| a.daily(d)).reduce(f32::min),
            Some(80.17)
        );
        assert_eq!(a.daily(243), Some(85.87));
    }
    #[test]
    fn day_and_month_clicks_are_distinct() {
        let p = Table::new(OrbitCamera::default(), 0);
        let mut c = Ctrl::default();
        let x = p.1.tx(PANAMA[7] + 3);
        assert_eq!(pick_norm((x, 0.72), p), Some(Pick::Month(7)));
        c.set(Pick::Month(7), 0);
        assert_eq!(c.d, ANCHORS[2]);
        c.action(WidgetOp::Tour, 8);
        assert_eq!(c.current(32).d, 230);
        c.action(WidgetOp::Tour, 32);
        assert_eq!(c.current(200).d, 230);
        c.action(WidgetOp::Verb, 201);
        assert_eq!(c.d, ANCHORS[0]);
    }
    #[test]
    fn seaway_sections_retain_ballast_and_inferred_gaps() {
        let w = replay(1);
        assert_eq!(w.traffic[0].class, [13, 15, 51]);
        assert_eq!(w.date(44), "APR 14");
        assert_eq!(w.daily(44), None);
        assert_eq!(w.change(51), None);
        assert_eq!(w.level(0), "572.00 FT");
        assert_eq!(replay(2).traffic[1].class, [68, 98, 95]);
        assert_eq!(replay(2).traffic[1].total, 261);
    }
    #[test]
    fn lock_series_keep_their_own_days_scales_and_totals() {
        let checks = [
            (244, 2402),
            (241, 2069),
            (245, 1809500),
            (245, 3245736),
            (245, 10805274),
            (245, 2287522),
            (245, 3212270),
            (242, 1878864),
            (241, 6783145),
            (245, 880900),
            (242, 624400),
            (245, 2578110),
            (245, 2383600),
            (245, 1565),
            (244, 2237),
            (244, 1533),
            (243, 1494),
            (242, 273),
        ];
        assert_eq!(checks.len() + 1, PLACES.len());
        for (site, (count, total)) in checks.into_iter().enumerate() {
            let a = replay(site + 1);
            assert_eq!(a.water.iter().filter(|&&v| v != 0).count(), count);
            assert_eq!(a.traffic.iter().map(|m| m.total).sum::<u32>(), total);
            assert!(a.anchors[0] < a.anchors[1] && a.anchors[1] < a.anchors[2]);
            assert!(a.anchors.iter().all(|&d| a.daily(d).is_some()));
            assert!(a.daily(a.low).unwrap() >= a.ticks[0]);
            assert!(a.daily(a.high).unwrap() <= a.ticks[3]);
            assert!((0..8).all(|m| a.rate(m) <= a.rates && a.traffic[m].total as f32 <= a.totals));
            assert!(a.cover.iter().any(|&v| v > 0));
            if a.water.len() == 244 {
                assert_eq!(a.date(0), "APR 01");
                assert_eq!(a.date(243), "NOV 30");
            } else {
                assert_eq!(a.date(0), "MAR 01");
                assert_eq!(a.date(244), "OCT 31");
            }
        }
        assert_eq!(replay(5).traffic[0].class, [545500, 624900, 25300]);
        assert_eq!(replay(12).level(0), "74.30 FT");
        assert_eq!(replay(13).level(0), "338.85 FT");
    }
    #[test]
    fn breton_locks_keep_local_units_and_one_passage_total() {
        let a = replay(14);
        assert_eq!(a.place.id, "fr25");
        assert_eq!(a.level(0), "129.6 CM");
        assert_eq!(a.rate_label(0), "0.03");
        assert_eq!(a.month_name(5), "AUG");
        assert_eq!(a.traffic[5].class, [431, 0, 0]);
        assert_eq!(a.passage_share(5), "431 OF 1565  /  27.5%");
        assert!(a.cargo.legend().classes.is_none());
        let u = replay(15);
        assert_eq!(u.place.id, "fr21");
        assert_eq!(u.level(u.low), "-14.6 CM");
        assert_eq!(u.date(u.low), "NOV 19");
        let malon = replay(17);
        assert_eq!(malon.date(191), "OCT 09");
        assert_eq!(malon.daily(191), None);
        let t = replay(18);
        assert_eq!(t.place.id, "fr237");
        assert_eq!(t.level(0), "292.6 CM");
        assert_eq!(t.weekly(7), "7D CHANGE +209.1 CM");
        assert_eq!(t.level(t.high), "520.6 CM");
        assert_eq!(t.date(199), "OCT 17");
        assert_eq!(t.date(228), "NOV 15");
        assert_eq!(t.daily(199), None);
        assert_eq!(t.daily(228), None);
        assert_eq!(t.change(206), None);
        assert_eq!(t.date(243), "NOV 30");
        assert_eq!(t.rate(7), 2. / 30.);
    }
    #[test]
    fn april_window_tracks_calendar_month_lengths() {
        let mut c = Ctrl::default();
        c.locate(14);
        c.set(Pick::Day(244), 0);
        assert_eq!(replay(c.site).date(c.d), "OCT 31");
        c.locate(15);
        let a = replay(c.site);
        assert_eq!(c.d, a.anchors[0]);
        c.set(Pick::Day(213), 0);
        assert_eq!(a.date(c.d), "OCT 31");
        c.action(WidgetOp::Tab(1), 0);
        assert_eq!(a.date(c.d), "NOV 30");
        c.action(WidgetOp::Item(1), 0);
        assert_eq!(c.d, 243);
        c.action(WidgetOp::Tour, 0);
        assert_eq!(a.date(c.current(8).d), "APR 01");
    }
    #[test]
    fn switching_place_resets_controls_and_remaps_picks() {
        let snapshots = BTreeMap::new();
        let mut c = Ctrl::default();
        c.action(WidgetOp::View, 0);
        c.action(WidgetOp::Tour, 1);
        let mut track = Tracking::default();
        track.place = 5;
        track.observatory = super::super::Control::GatunReplay(c);
        let sc = SceneState::demo_for_test(&snapshots, &track);
        let mut selected = Ctrl::read(&sc);
        assert_eq!(selected.site, 5);
        assert!(!selected.totals && selected.tour.is_none());
        selected.set(Pick::Day(244), 0);
        selected.locate(5);
        assert_eq!(selected.d, 244);
        let p = Table::new(sc.camera, 5);
        let x = p.1.tx(244) + 0.0001;
        assert_eq!(pick_norm((x, 0.25), p), Some(Pick::Day(244)));
        assert_eq!(pick_norm(p.gauge(0.34), p), Some(Pick::Anchor));
        selected.action(WidgetOp::Tab(-1), 1);
        assert_eq!(p.1.date(selected.d), "SEP 30");
        selected.locate(0);
        assert_eq!(selected, Ctrl::default());
    }
    #[test]
    fn labels_follow_the_selected_place_in_full_grid_and_text() {
        let snapshots = BTreeMap::new();
        let mut track = Tracking::default();
        for (site, title, unit) in [
            (1, "WELLAND", "TRANSITS"),
            (5, "CHAIN OF ROCKS", "SHORT TONS"),
            (13, "MCNARY", "SHORT TONS"),
            (14, "MALESTROIT", "BOAT PASSAGES"),
            (15, "LE GUESLIN", "BOAT PASSAGES"),
            (16, "GUIPRY", "BOAT PASSAGES"),
            (17, "MALON", "BOAT PASSAGES"),
            (18, "GUILY GLAS", "BOAT PASSAGES"),
        ] {
            track.place = site;
            for (w, h, tiled, ascii) in [
                (92, 26, false, false),
                (38, 10, true, false),
                (56, 18, false, true),
            ] {
                let mut sc = SceneState::demo_for_test(&snapshots, &track);
                sc.tiled = tiled;
                sc.ascii = ascii;
                let r = Rect::new(3, 1, w, h);
                let mut b = Buffer::empty(r);
                holo::begin_frame(Default::default(), ascii, false, false);
                render(&mut b, r, &sc);
                let text: String = b.content.iter().map(|cell| cell.symbol()).collect();
                assert!(
                    text.contains(title) && text.contains(unit),
                    "{site} {r:?} {text}"
                );
                assert!(!ascii || text.is_ascii());
                assert!(!text.contains("GATUN") && !text.contains("BEAM"));
                if site >= 14 {
                    assert!(text.contains(" CM") && !text.contains(" FT"));
                    assert!(!text.contains("BALLAST") && !text.contains("CORN"));
                }
            }
        }
        holo::begin_frame(Default::default(), false, false, false);
    }
}
