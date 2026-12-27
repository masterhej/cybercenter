//! USGS daily mean discharge on paired gauges and local 3DEP terrain.
use crate::{
    holo::{
        cache::{self, BackdropKey},
        color_rgb,
        fb::PixelFb,
        stage25d,
    },
    input::OrbitCamera,
    keymap::WidgetOp,
    scenes::SceneState,
    theme::{self, AMBER, MINT, MUTED, TEAL, bold, fg},
};
use ratatui::{buffer::Buffer, layout::Rect};
use sgp4::chrono::{Days, NaiveDate};
use std::sync::LazyLock;

use super::display::{self, Pane, Stage, fill, inks, label, line, px};
pub(super) const BANDS: (u16, u16) = (3, 1);
pub(super) const KEYS: crate::keymap::WidgetKeys =
    super::keys("Gauge", "Day", "Plan/relief", "July 1", Some("Peaks"));
pub(super) const SOURCES: &[&str] = &[
    "USGS DAILY MEAN DISCHARGE / APR-JUL 2022 AND 2023",
    "https://api.waterdata.usgs.gov/ogcapi/v1/collections/daily",
    "Cubic feet per second, USGS site dates. 3DEP shows static terrain only.",
    "EST = estimate, REV = revised, EQUIP = equipment flag, INTERP = USGS interpolation flag.",
    "https://elevation.nationalmap.gov/arcgis/rest/services/3DEPElevation/ImageServer",
];

impl Ctrl {
    pub(super) fn is_3d(self) -> bool {
        !self.plan
    }
}

const TAG: u16 = Ctrl::TAG;
const DAYS: usize = 122;
const JULY: usize = 91;
const W: usize = 120;
const H: usize = 60;
type P = (f32, f32);
type Ink = [u8; 3];
type Sites = [(&'static str, &'static str); 2];
type Archive = [[[Option<Reading>; DAYS]; 2]; 2];

// Keep place, station IDs, gauge labels and data together. The picker points
// to gauge B, the default selection. Only a visited corridor is inflated.
macro_rules! corridors {
    ($(($id:literal, $name:literal, $region:literal, $a:literal, $left:literal,
        $b:literal, $right:literal, $lat:literal, $lon:literal),)+) => {
        pub(crate) const PLACES: &[crate::places::Place] = &[
            crate::places::Place::new("yosemite", "Merced / Yosemite", "California",
                "Daily mean cfs / Apr-Jul 2022 and 2023",
                "https://waterdata.usgs.gov/monitoring-location/USGS-11266500/")
                .coords(37.716278, -119.665665)
                .aliases("Happy Isles 11264500 Pohono Bridge 11266500"),
            $(crate::places::Place::new($id, $name, $region,
                "Daily mean cfs / Apr-Jul 2022 and 2023",
                concat!("https://waterdata.usgs.gov/monitoring-location/USGS-", $b, "/"))
                .coords($lat, $lon)
                .aliases(concat!($left, " ", $a, " ", $right, " ", $b)),)+
        ];
        static RIVERS: [LazyLock<River>; PLACES.len()] = [
            LazyLock::new(yosemite),
            $(LazyLock::new(|| unpack([($a, $left), ($b, $right)],
                include_bytes!(concat!(env!("WORLDDATA_FIXTURES_DIR"), "/merced/", $id, ".z")))),)+
        ];
    };
}
corridors! {
    ("chattahoochee", "Chattahoochee River", "Georgia",
        "02335000", "NORCROSS", "02336000", "ATLANTA", 33.859167, -84.454444),
    ("glenwood", "Colorado / Glenwood", "Colorado",
        "09070500", "DOTSERO", "09085100", "GLENWOOD SPRINGS", 39.554982, -107.337554),
    ("grand-canyon", "Colorado / Grand Canyon", "Arizona",
        "09380000", "LEES FERRY", "09402500", "GRAND CANYON", 36.101372, -112.086279),
    ("columbia", "Columbia River", "Washington",
        "12436500", "GRAND COULEE", "12438000", "BRIDGEPORT", 48.006533, -119.665330),
    ("connecticut", "Connecticut River", "Massachusetts / Connecticut",
        "01172010", "HOLYOKE", "01184000", "THOMPSONVILLE", 41.987205, -72.605348),
    ("cumberland", "Cumberland River", "Tennessee",
        "03431500", "NASHVILLE", "03431790", "ASHLAND CITY", 36.270556, -87.076111),
    ("cuyahoga", "Cuyahoga River", "Ohio",
        "04206425", "JAITE", "04208000", "INDEPENDENCE", 41.395331, -81.629848),
    ("delaware", "Delaware River", "New York / New Jersey",
        "01434000", "PORT JERVIS", "01438500", "MONTAGUE", 41.309167, -74.795278),
    ("french-broad", "French Broad River", "North Carolina",
        "03451500", "ASHEVILLE", "03453500", "MARSHALL", 35.786389, -82.660833),
    ("guadalupe", "Guadalupe River", "Texas",
        "08165500", "HUNT", "08166200", "KERRVILLE", 30.053266, -99.163375),
    ("hudson", "Hudson River", "New York",
        "01318500", "HADLEY", "01327750", "FORT EDWARD", 43.269389, -73.595833),
    ("kanawha", "Kanawha River", "West Virginia",
        "03193000", "KANAWHA FALLS", "03198000", "CHARLESTON", 38.371484, -81.702070),
    ("kenai", "Kenai River", "Alaska",
        "15258000", "COOPER LANDING", "15266110", "SKILAK OUTLET", 60.466076, -150.601071),
    ("kennebec", "Kennebec River", "Maine",
        "01042500", "THE FORKS", "01046500", "BINGHAM", 45.051944, -69.885556),
    ("maumee", "Maumee River", "Indiana",
        "04182900", "FORT WAYNE", "04183000", "NEW HAVEN", 41.085021, -85.022152),
    ("st-louis", "Mississippi / St. Louis", "Illinois / Missouri",
        "05587450", "GRAFTON", "07010000", "ST. LOUIS", 38.629000, -90.179778),
    ("st-paul", "Mississippi / St. Paul", "Minnesota",
        "05331000", "ST. PAUL", "05331580", "HASTINGS", 44.746086, -92.847875),
    ("missouri", "Missouri River", "Missouri",
        "06893000", "KANSAS CITY", "06894650", "NAPOLEON", 39.133611, -94.063889),
    ("halawa", "North Halawa Stream", "Oahu / Hawaii",
        "16226200", "HONOLULU", "16226400", "HALAWA", 21.371885, -157.912728),
    ("ohio", "Ohio River / Louisville", "Kentucky",
        "03292494", "WATER TOWER", "03294500", "LOUISVILLE", 38.280347, -85.799131),
    ("platte", "Platte River", "Nebraska",
        "06768000", "OVERTON", "06770200", "KEARNEY", 40.658056, -99.086111),
    ("potomac", "Potomac River", "Maryland / Washington DC",
        "01638500", "POINT OF ROCKS", "01646500", "LITTLE FALLS", 38.949778, -77.127639),
    ("rio-grande", "Rio Grande / Big Bend", "Texas",
        "08374550", "CASTOLON", "08375300", "RIO GRANDE VLG", 29.185833, -102.975000),
    ("manati", "Rio Grande de Manati", "Puerto Rico",
        "50031000", "MOROVIS", "50035000", "CIALES", 18.324431, -66.459953),
    ("snake", "Snake River", "Wyoming",
        "13011000", "MORAN", "13013650", "MOOSE", 43.654056, -110.715472),
    ("susquehanna", "Susquehanna River", "Pennsylvania",
        "01538700", "BLOOMSBURG", "01540500", "DANVILLE", 40.958142, -76.619122),
    ("suwannee", "Suwannee River", "Florida",
        "02319500", "ELLAVILLE", "02320500", "BRANFORD", 29.955785, -82.927628),
    ("virgin", "Virgin River", "Utah",
        "09406000", "VIRGIN", "09408150", "HURRICANE", 37.162760, -113.395229),
    ("willamette", "Willamette River", "Oregon",
        "14171600", "CORVALLIS", "14174000", "ALBANY", 44.638733, -123.106762),
    ("winooski", "Winooski River", "Vermont",
        "04286000", "MONTPELIER", "04290500", "ESSEX JUNCTION", 44.478939, -73.138738),
    ("wisconsin", "Wisconsin River", "Wisconsin",
        "05404000", "WISCONSIN DELLS", "05407000", "MUSCODA", 43.198056, -90.443333),
    ("yellowstone", "Yellowstone River", "Montana",
        "06191500", "CORWIN SPRINGS", "06192500", "LIVINGSTON", 45.597211, -110.566497),
}

#[derive(Clone, Copy, Debug)]
enum Quality {
    Reported,
    Estimated,
    Ice,
    RevisedEstimate,
    Equipment,
    Revised,
    Interpolation,
}
#[derive(Clone, Copy, Debug)]
struct Reading {
    q: f32,
    quality: Quality,
}
fn reading(raw: &str, code: &str) -> Option<Reading> {
    if raw.is_empty() {
        assert!(code.is_empty());
        return None;
    }
    let q: f32 = raw.parse().unwrap();
    assert!((0. ..1_000_000.).contains(&q));
    let quality = match code {
        "" => Quality::Reported,
        "EST" => Quality::Estimated,
        "EST_ICE" => Quality::Ice,
        "EST_REV" => Quality::RevisedEstimate,
        "EST_EQUIP" => Quality::Equipment,
        "REV" => Quality::Revised,
        "INTERP" => Quality::Interpolation,
        _ => unreachable!(),
    };
    Some(Reading { q, quality })
}

fn observations(sites: Sites, csv: &str) -> Archive {
    let mut rows = csv.lines().skip(1);
    let archive = sites.map(|(site, _)| {
        [2022, 2023].map(|year| {
            let start = NaiveDate::from_ymd_opt(year, 4, 1).unwrap();
            std::array::from_fn(|d| {
                let mut row = rows.next().unwrap().split(',');
                assert_eq!(row.next(), Some(site));
                let date = row.next().unwrap().parse::<NaiveDate>().unwrap();
                assert_eq!(date, start + Days::new(d as u64));
                let observation = reading(row.next().unwrap(), row.next().unwrap());
                assert!(row.next().is_none());
                observation
            })
        })
    });
    assert!(rows.next().is_none());
    archive
}

#[derive(Clone, Copy)]
struct Gauge {
    id: &'static str,
    name: &'static str,
    lon: f64,
    lat: f64,
    uv: P,
}

struct River {
    gauges: [Gauge; 2],
    daily: Box<Archive>,
    max_q: f32,
    heights: Vec<f32>,
    depth: f32,
}

fn chart_limit(daily: &Archive) -> f32 {
    // One common zero and upper limit for both sites and years.
    let peak = daily
        .iter()
        .flatten()
        .flatten()
        .flatten()
        .map(|r| r.q)
        .fold(0., f32::max);
    let step = match peak {
        ..100. => 10.,
        ..1000. => 100.,
        ..100_000. => 1000.,
        _ => 10_000.,
    };
    ((peak / step).floor() + 1.) * step
}

fn river(sites: Sites, geo: [f64; 7], elevation: impl Iterator<Item = i16>, csv: &str) -> River {
    let [west, north, width, ax, ay, bx, by] = geo;
    let gauges = std::array::from_fn(|i| {
        let (id, name) = sites[i];
        let (lon, lat) = [(ax, ay), (bx, by)][i];
        let uv = (
            ((lon - west) / width) as f32,
            ((north - lat) * 2. / width) as f32,
        );
        Gauge {
            id,
            name,
            lon,
            lat,
            uv,
        }
    });
    // Each WGS84 tile spans twice as many degrees in longitude as latitude.
    let depth = (north - width / 4.).to_radians().cos().recip() as f32;
    let mut heights: Vec<_> = elevation.map(f32::from).collect();
    assert_eq!(heights.len(), W * H);
    let low = heights.iter().copied().fold(f32::INFINITY, f32::min);
    let high = heights.iter().copied().fold(f32::NEG_INFINITY, f32::max);
    assert!(high > low);
    for h in &mut heights {
        *h = (*h - low) / (high - low);
    }
    let daily = observations(sites, csv);
    River {
        gauges,
        max_q: chart_limit(&daily),
        daily: Box::new(daily),
        heights,
        depth,
    }
}

fn yosemite() -> River {
    let dem = crate::asset_codec::inflate_zlib(packed!("merced/merced-3dep-120x60.i16le"));
    river(
        [("11264500", "HAPPY ISLES"), ("11266500", "POHONO BRIDGE")],
        [
            -119.716,
            37.7825,
            0.171,
            -119.55902,
            37.731304,
            -119.665665,
            37.716278,
        ],
        dem.as_chunks::<2>()
            .0
            .iter()
            .copied()
            .map(i16::from_le_bytes),
        &archive_text!("merced/merced-daily-2022-2023.csv"),
    )
}

fn unpack(sites: Sites, bytes: &[u8]) -> River {
    let unpacked = crate::asset_codec::inflate_zlib(bytes);
    let (dem, text) = unpacked.split_at(W * H * 2);
    let (lo, hi) = dem.split_at(W * H);
    let (bounds, csv) = std::str::from_utf8(text).unwrap().split_once('\n').unwrap();
    let mut fields = bounds.split(',');
    let geo = std::array::from_fn(|_| fields.next().unwrap().parse().unwrap());
    assert!(fields.next().is_none());
    river(
        sites,
        geo,
        lo.iter().zip(hi).map(|(&a, &b)| i16::from_le_bytes([a, b])),
        csv,
    )
}

fn day(d: usize) -> String {
    (NaiveDate::from_ymd_opt(2023, 4, 1).unwrap() + Days::new(d as u64))
        .format("%m-%d")
        .to_string()
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) enum Pick {
    Site(usize),
    Datum(usize, usize),
}
#[derive(Clone, Copy, Debug, Eq, PartialEq, Hash)]
pub(crate) struct Ctrl {
    place: u8,
    site: usize,
    day: usize,
    plan: bool,
    tour: Option<u64>,
}
impl Default for Ctrl {
    fn default() -> Self {
        Self {
            place: 0,
            site: 1,
            day: JULY,
            plan: false,
            tour: None,
        }
    }
}
impl Ctrl {
    pub(super) fn locate(&mut self, index: usize) {
        self.place = if index < PLACES.len() { index as u8 } else { 0 };
    }
    fn river(self) -> &'static River {
        &RIVERS[usize::from(self.place)]
    }
    fn name(self) -> &'static str {
        PLACES[usize::from(self.place)].name
    }
    fn peak(self, year: usize) -> Option<usize> {
        self.river().daily[self.site][year]
            .iter()
            .enumerate()
            .filter_map(|(day, r)| r.map(|v| (day, v.q)))
            .max_by(|a, b| a.1.total_cmp(&b.1))
            .map(|v| v.0)
    }
    fn resolved(self, t: u64) -> Self {
        self.tour.map_or(self, |start| Self {
            day: (self.day + ((t.saturating_sub(start) / 9) % DAYS as u64) as usize) % DAYS,
            ..self
        })
    }
    pub(super) fn set(&mut self, p: Pick, t: u64) {
        *self = self.resolved(t);
        self.tour = None;
        match p {
            Pick::Site(s) => self.site = s.min(1),
            Pick::Datum(s, d) => {
                self.site = s.min(1);
                self.day = d.min(DAYS - 1);
            }
        }
    }
    pub(super) fn action(&mut self, op: WidgetOp, t: u64) {
        let c = self.resolved(t);
        match op {
            WidgetOp::Tab(_) => self.set(Pick::Site(1 - c.site), t),
            WidgetOp::Item(d) => self.set(
                Pick::Datum(c.site, c.day.saturating_add_signed(d.into())),
                t,
            ),
            WidgetOp::Zoom(d) => {
                if let Some(day) = c.peak(usize::from(d > 0)) {
                    self.set(Pick::Datum(c.site, day), t);
                }
            }
            WidgetOp::Verb => self.set(Pick::Datum(c.site, JULY), t),
            WidgetOp::View => self.plan = !self.plan,
            WidgetOp::Tour => {
                *self = c;
                self.tour = self.tour.is_none().then_some(t);
            }
            _ => {}
        }
    }
}

const ROOM: Pane = Pane(0.047, 0.133, 0.552, 0.771);
const PLAN: Pane = Pane(0.055, 0.210, 0.536, 0.689);
const CHART: [Pane; 2] = [
    Pane(0.656, 0.218, 0.953, 0.409),
    Pane(0.656, 0.570, 0.953, 0.761),
];
const CARD: Pane = Pane(0.047, 0.818, 0.953, 0.937);

fn edge(f: &mut PixelFb, p: Pane, ink: Ink) {
    let q = [p.pt(0., 0.), p.pt(1., 0.), p.pt(1., 1.), p.pt(0., 1.)];
    for i in 0..4 {
        line(f, q[i], q[(i + 1) % 4], ink, 0.59);
    }
}
impl River {
    fn elevation(&self, x: usize, y: usize) -> f32 {
        self.heights[y * W + x]
    }
    fn elev(&self, x: f32, y: f32) -> f32 {
        let x = x.clamp(0., (W - 1) as f32);
        let y = y.clamp(0., (H - 1) as f32);
        let (i, j) = (x as usize, y as usize);
        let (a, b) = (x.fract(), y.fract());
        let (s, t) = ((i + 1).min(W - 1), (j + 1).min(H - 1));
        (self.elevation(i, j) * (1. - a) + self.elevation(s, j) * a) * (1. - b)
            + (self.elevation(i, t) * (1. - a) + self.elevation(s, t) * a) * b
    }
    fn shade(&self, x: f32, y: f32, k: display::Inks) -> Ink {
        let h = self.elev(x, y);
        let gx = (self.elev(x + 1., y) - self.elev(x - 1., y)) / 2.;
        let gy = (self.elev(x, y + 1.) - self.elev(x, y - 1.)) / 2.;
        let l = (0.67 + (gy * 5.1 - gx * 3.74)).clamp(0.18, 1.00);
        stage25d::scale_rgb(stage25d::lerp_rgb(k.shelf, k.frost, h), l)
    }
}
fn uv(i: usize, j: usize) -> P {
    ((i as f32 + 0.5) / W as f32, (j as f32 + 0.5) / H as f32)
}

#[derive(Clone, Copy)]
struct Valley {
    stage: Option<Stage>,
    river: &'static River,
    place: u8,
}
impl Valley {
    fn new(c: Ctrl, cam: OrbitCamera) -> Self {
        let river = c.river();
        let z = river.depth / 2.;
        let stage = (!c.plan).then(|| {
            Stage::fit(
                -0.24 + cam.yaw_off * 0.67,
                (0.68 + cam.pitch_off * 0.51).clamp(0.33, 1.04),
                stage25d::Box3D::new(-1., 1., 0., 0.64, -z, z),
                [0.056, 0.161, 0.539, 0.697],
            )
        });
        Self {
            stage,
            river,
            place: c.place,
        }
    }
    fn key(self) -> u64 {
        crate::holo::sig_hash(&[u64::from(self.place), self.stage.map_or(0, Stage::key)])
    }
    fn project(self, u: f32, v: f32, h: f32) -> Vertex {
        let Some(s) = self.stage else {
            return Vertex {
                p: PLAN.pt(u, v),
                near: 0.,
            };
        };
        let (x, y, z) = (2. * u - 1., h * 0.61, self.river.depth * (v - 0.5));
        Vertex {
            p: s.at(x, y, z),
            near: s.depth(x, y, z),
        }
    }
    fn site(self, site: usize) -> P {
        let (u, v) = self.river.gauges[site].uv;
        self.project(
            u,
            v,
            self.river.elev(u * W as f32 - 0.5, v * H as f32 - 0.5),
        )
        .p
    }
    fn upper_site(self) -> usize {
        usize::from(self.site(1).1 < self.site(0).1)
    }
    fn vertex_row(self, j: usize) -> [Vertex; W] {
        std::array::from_fn(|i| {
            let (u, v) = uv(i, j);
            self.project(u, v, self.river.elevation(i, j))
        })
    }
}

#[derive(Clone, Copy)]
struct Vertex {
    p: P,
    near: f32,
}
fn cross((a, b): P, (c, d): P, (x, y): P) -> f32 {
    (c - a) * (y - b) - (d - b) * (x - a)
}
struct DepthTile<'a> {
    left: usize,
    top: usize,
    right: usize,
    bottom: usize,
    values: &'a mut [f32],
}
impl<'a> DepthTile<'a> {
    fn new(f: &PixelFb, values: &'a mut Vec<f32>) -> Self {
        let [left, top, right, bottom] = ROOM.bounds(f);
        values.resize((right - left) * (bottom - top), f32::NEG_INFINITY);
        values.fill(f32::NEG_INFINITY);
        Self {
            left,
            top,
            right,
            bottom,
            values,
        }
    }
    fn triangle(&mut self, f: &mut PixelFb, vs: [Vertex; 3], ink: Ink) {
        let points = vs.map(|v| px(f, v.p));
        let [a, b, c] = points;
        let area = cross(a, b, c);
        if area.abs() < 1e-5 {
            return;
        }
        let span = |values: [f32; 3], lo: usize, hi: usize| {
            let start =
                (values.into_iter().fold(f32::INFINITY, f32::min).floor() as usize).clamp(lo, hi);
            let end = (values.into_iter().fold(f32::NEG_INFINITY, f32::max).ceil() as usize)
                .clamp(lo, hi);
            start..end
        };
        let cols = span(points.map(|p| p.0), self.left, self.right);
        let rows = span(points.map(|p| p.1), self.top, self.bottom);
        for y in rows {
            for x in cols.clone() {
                let p = (x as f32 + 0.5, y as f32 + 0.5);
                let (u, v) = (cross(b, c, p) / area, cross(c, a, p) / area);
                let w = 1. - u - v;
                if u.min(v).min(w) < -0.0001 {
                    continue;
                }
                let depth = u * vs[0].near + v * vs[1].near + w * vs[2].near;
                let i = (y - self.top) * (self.right - self.left) + x - self.left;
                if depth >= self.values[i] {
                    self.values[i] = depth;
                    f.set_px(x, y, ink[0], ink[1], ink[2], 255);
                }
            }
        }
    }
}
fn draw_terrain(f: &mut PixelFb, v: Valley) {
    let k = inks();
    fill(f, ROOM, inks().bed, 0.88);
    if v.stage.is_none() {
        let [l, t, r, b] = PLAN.bounds(f);
        for y in t..b {
            for x in l..r {
                let u = (x - l) as f32 / (r - l) as f32 * W as f32 - 0.5;
                let row = (y - t) as f32 / (b - t) as f32 * H as f32 - 0.5;
                let c = v.river.shade(u, row, k);
                f.set_px(x, y, c[0], c[1], c[2], 255);
            }
        }
        edge(f, PLAN, inks().dim);
    } else {
        for l in 0..=8 {
            let w = l as f32 / 8.;
            line(
                f,
                v.project(w, 0., 0.).p,
                v.project(w, 1., 0.).p,
                inks().dim,
                0.27,
            );
            line(
                f,
                v.project(0., w, 0.).p,
                v.project(1., w, 0.).p,
                inks().dim,
                0.27,
            );
        }
        thread_local! {static DEPTH:std::cell::RefCell<Vec<f32>>=const{std::cell::RefCell::new(Vec::new())};}
        DEPTH.with_borrow_mut(|values| {
            let mut z = DepthTile::new(f, values);
            let mut top = v.vertex_row(0);
            for y in 1..H {
                let bottom = v.vertex_row(y);
                for x in 1..W {
                    let ink = v.river.shade(x as f32 - 0.5, y as f32 - 0.5, k);
                    z.triangle(f, [top[x - 1], top[x], bottom[x]], ink);
                    z.triangle(f, [top[x - 1], bottom[x], bottom[x - 1]], ink);
                }
                top = bottom;
            }
        });
    }
    edge(f, ROOM, inks().dim);
}
fn backdrop(f: &mut PixelFb, v: Valley) {
    let p = theme::pal();
    f.fill_bg(color_rgb(p.night_bg));
    stage25d::draw_chamber_frame(f, color_rgb(p.edge), color_rgb(p.primary));
    draw_terrain(f, v);
    for r in CHART {
        fill(f, r, inks().bed, 0.88);
        for j in 1..=2 {
            let v = j as f32 / 3.;
            line(f, r.pt(0., v), r.pt(1., v), inks().dim, 0.27);
        }
        for d in [0, 30, 61, 91] {
            let u = day_x(d);
            line(f, r.pt(u, 0.), r.pt(u, 1.), inks().dim, 0.29);
        }
        edge(f, r, inks().dim);
    }
    fill(f, CARD, inks().bed, 0.85);
    edge(f, CARD, inks().dim);
}
fn day_x(d: usize) -> f32 {
    (d as f32 + 0.5) / DAYS as f32
}
fn symbol(f: &mut PixelFb, p: P, r: f32, ink: Ink, opacity: f32) {
    let (x, y) = px(f, p);
    f.ring_aa(x, y, r, ink, 0.9, 2.95, opacity, false);
}
fn marked(v: Reading) -> bool {
    matches!(
        v.quality,
        Quality::Estimated | Quality::Ice | Quality::RevisedEstimate | Quality::Equipment
    )
}
fn chart(f: &mut PixelFb, c: Ctrl, i: usize, p: Pane) {
    let river = c.river();
    let u = day_x(c.day);
    let (a, b) = p.pt((u - 0.009).max(0.), 0.);
    let (x, y) = p.pt((u + 0.009).min(1.), 1.);
    fill(f, Pane(a, b, x, y), inks().cool, 0.16);
    for (yr, ink) in [inks().warm, inks().cool].into_iter().enumerate() {
        let mut last: Option<(P, bool)> = None;
        for (d, &v) in river.daily[i][yr].iter().enumerate() {
            let now = v.map(|v| (p.pt(day_x(d), 1. - v.q / river.max_q), marked(v)));
            if let (Some((a, m)), Some((b, n))) = (last, now) {
                if m || n {
                    line(f, a, ((a.0 + b.0) * 0.5, (a.1 + b.1) * 0.5), ink, 0.53);
                } else {
                    line(f, a, b, ink, 0.88);
                }
            }
            if let Some((point, flag)) = now {
                let (x, y) = px(f, point);
                if flag {
                    symbol(f, point, 3.1, ink, 0.81);
                } else {
                    f.dot_glow(x, y, ink, 1.15, 3., 0.66, false);
                }
                if d == c.day {
                    symbol(f, point, 6.1, ink, 0.94);
                }
            }
            last = now;
        }
    }
    line(f, p.pt(u, 0.), p.pt(u, 1.), inks().text, 0.65);
}
fn gauges(f: &mut PixelFb, c: Ctrl, v: Valley) {
    for i in 0..2 {
        let p = v.site(i);
        let (x, y) = px(f, p);
        let active = c.site == i;
        if active {
            symbol(f, p, 11.3, inks().cool, 0.73);
        }
        symbol(f, p, 5.3, inks().cool, 0.90);
        f.pixel_blip(x, y, inks().cool, inks().text, 2);
        let upper = v.upper_site() == i;
        let p2 = (
            p.0 + if upper { -0.028 } else { 0.028 },
            p.1 + if upper { -0.060 } else { 0.050 },
        );
        line(f, p, p2, inks().text, if active { 0.85 } else { 0.63 });
    }
}
fn draw(f: &mut PixelFb, c: Ctrl, v: Valley, moving: bool) {
    cache::get_or_render(
        f,
        BackdropKey {
            tag: TAG,
            w: f.w as u16,
            h: f.h as u16,
            pal_hash: display::palette_hash(),
            params: v.key(),
        },
        moving,
        |f| backdrop(f, v),
    );
    gauges(f, c, v);
    for (i, p) in CHART.into_iter().enumerate() {
        chart(f, c, i, p);
    }
}
fn report(b: Option<Reading>) -> String {
    b.map_or_else(
        || "NO DATA".into(),
        |b| {
            let flag = match b.quality {
                Quality::Reported => "",
                Quality::Estimated => " EST",
                Quality::Ice => " EST/ICE",
                Quality::RevisedEstimate => " EST/REV",
                Quality::Equipment => " EST/EQUIP",
                Quality::Revised => " REV",
                Quality::Interpolation => " INTERP",
            };
            format!("{}{flag}", b.q)
        },
    )
}
fn pair(c: Ctrl, i: usize) -> String {
    let r = c.river().daily[i].each_ref().map(|y| report(y[c.day]));
    format!("2022 {} | 2023 {} cfs", r[0], r[1])
}
fn labels(buf: &mut Buffer, r: Rect, c: Ctrl, v: Valley) {
    label(
        buf,
        r,
        (0.052, 0.056),
        &format!("{} / USGS 3DEP", c.name().to_ascii_uppercase()),
        bold(TEAL),
    );
    label(buf, r, (0.657, 0.056), "2022", bold(AMBER));
    label(buf, r, (0.753, 0.056), "2023", bold(MINT));
    let ceiling = v.river.max_q;
    let scale = if ceiling >= 10_000. {
        format!("{}k", ceiling / 1000.)
    } else {
        ceiling.to_string()
    };
    for (i, p) in CHART.into_iter().enumerate() {
        let style = if i == c.site { bold(MINT) } else { fg(TEAL) };
        let name = v.river.gauges[i].name;
        label(
            buf,
            r,
            (p.0, p.1 - 0.070),
            &format!("[{}] {name}", TAGS[i]),
            style,
        );
        label(buf, r, (p.0 - 0.054, p.1), &scale, fg(MUTED));
        label(buf, r, (p.0 - 0.054, p.3), "0", fg(MUTED));
    }
    map_labels(buf, r, c, v);
    chart_labels(buf, r, c);
}
const TAGS: [&str; 2] = ["A", "B"];
fn map_labels(buf: &mut Buffer, r: Rect, c: Ctrl, v: Valley) {
    for (i, tag) in TAGS.into_iter().enumerate() {
        let (x, y) = v.site(i);
        let name = v.river.gauges[i].name;
        let half = (name.len() + 4) as f32 / (2. * f32::from(r.width));
        let pos = if i == v.upper_site() {
            (
                (x - half - 0.028).clamp(0.055, 0.55 - 2. * half),
                (y - 0.074).max(0.151),
            )
        } else {
            (
                (x - half + 0.028).clamp(0.055, 0.55 - 2. * half),
                (y + 0.041).min(0.635),
            )
        };
        label(
            buf,
            r,
            pos,
            &format!("[{tag}] {name}"),
            if c.site == i { bold(MINT) } else { fg(TEAL) },
        );
    }
    label(
        buf,
        r,
        (0.064, 0.704),
        if c.plan {
            "NORTH UP / STATIC TERRAIN"
        } else {
            "RELIEF / EXAGGERATED HEIGHT"
        },
        fg(MUTED),
    );
}
fn chart_labels(buf: &mut Buffer, r: Rect, c: Ctrl) {
    for (d, s) in [(0, "APR"), (30, "MAY"), (61, "JUN"), (91, "JUL")] {
        label(buf, r, (CHART[1].pt(day_x(d), 1.).0, 0.793), s, fg(MUTED));
    }
    label(
        buf,
        r,
        (0.064, 0.862),
        "DAILY MEAN / cfs / OPEN POINT = ESTIMATED",
        fg(MUTED),
    );
    if r.width >= 112 {
        label(
            buf,
            r,
            (0.565, 0.862),
            "STATIC TERRAIN / NOT WATER LEVEL",
            fg(MUTED),
        );
    }
    for (i, x) in [0.064, 0.553].into_iter().enumerate() {
        label(
            buf,
            r,
            (x, 0.916),
            &format!("[{}]  {}", TAGS[i], pair(c, i)),
            if c.site == i { bold(MINT) } else { fg(TEAL) },
        );
    }
}
fn state(st: &SceneState) -> Ctrl {
    Ctrl::read(st).resolved(st.tick)
}
fn peak_note(c: Ctrl, year: usize) -> String {
    c.peak(year).map_or_else(
        || "NO DATA".into(),
        |d| {
            format!(
                "{} {} / {}",
                2022 + year,
                day(d),
                report(c.river().daily[c.site][year][d])
            )
        },
    )
}
// North-up plan using the same elevation grid and normalized station
// positions as the graphical map. Approximate a terminal cell as 1:2.
fn text_plan(buf: &mut Buffer, r: Rect, c: Ctrl) {
    let river = c.river();
    let Gauge {
        id, name, lon, lat, ..
    } = river.gauges[c.site];
    let other = 1 - c.site;
    let area = display::readout(
        buf,
        r,
        &[
            &format!("PLAN {} / [{}] {name}", day(c.day), TAGS[c.site]),
            &pair(c, c.site),
            &format!("USGS {id}   /   {lat:.4} N  {:.4} W", -lon),
            &format!(
                "{}  {}  /  {}",
                TAGS[other],
                river.gauges[other].name,
                pair(c, other)
            ),
            &format!(
                "{} / USGS DAILY MEAN / EST = ESTIMATE",
                c.name().to_ascii_uppercase()
            ),
            "USGS 3DEP / NORTH UP / . LOW TO # HIGH / TERRAIN ONLY",
        ],
    );
    if area.width < 16 || area.height < 4 {
        return;
    }
    let ratio = 4. / river.depth;
    let w = area
        .width
        .min((ratio * f32::from(area.height)).round() as u16)
        .min(W as u16);
    let h = area.height.min((f32::from(w) / ratio).round() as u16);
    let map = Rect::new(area.x + (area.width - w) / 2, area.y, w, h);
    let p = theme::pal();
    for y in 0..h {
        let j = (2 * usize::from(y) + 1) * H / (2 * usize::from(h));
        for x in 0..w {
            let i = (2 * usize::from(x) + 1) * W / (2 * usize::from(w));
            let level = (river.elevation(i, j) * 7.).round() as usize;
            let color = [
                p.edge,
                p.muted,
                p.muted,
                p.secondary,
                p.secondary,
                p.primary,
                p.primary,
                p.text,
            ][level];
            buf[(map.x + x, map.y + y)]
                .set_char(b".:-=+ox#"[level] as char)
                .set_style(fg(color));
        }
    }
    for (i, mark) in TAGS.into_iter().enumerate() {
        let (u, v) = river.gauges[i].uv;
        let x = map.x + ((u * f32::from(w)) as u16).clamp(1, w - 2);
        let y = map.y + ((v * f32::from(h)) as u16).min(h - 1);
        let (s, ink) = if i == c.site {
            (format!("[{mark}]"), p.warn)
        } else {
            (format!(" {mark} "), p.text)
        };
        theme::write(buf, Rect::new(x - 1, y, 3, 1), &s, bold(ink));
    }
}

fn compact(buf: &mut Buffer, r: Rect, c: Ctrl) {
    if c.plan {
        return text_plan(buf, r, c);
    }
    let river = c.river();
    let values = &river.daily[c.site];
    let area = display::readout(
        buf,
        r,
        &[
            &format!("{} / {}", river.gauges[c.site].name, day(c.day)),
            &format!("2022 {} cfs", report(values[0][c.day])),
            &format!("2023 {} cfs", report(values[1][c.day])),
            &format!("{} / USGS DAILY MEAN", c.name().to_ascii_uppercase()),
            "EST = ESTIMATE",
            river.gauges[1 - c.site].name,
            &pair(c, 1 - c.site),
            "APR-JUL PEAKS / cfs",
            &peak_note(c, 0),
            &peak_note(c, 1),
        ],
    );
    display::plot(buf, area, "2023 / APR-JUL / cfs", DAYS, c.day, |i| {
        values[1][i].map(|v| v.q)
    });
}
pub(super) fn render(buf: &mut Buffer, r: Rect, st: &SceneState) {
    let c = state(st);
    let Some(plot) = Ctrl::canvas(r, st) else {
        return compact(buf, r, c);
    };
    let a = plot.area;
    let v = Valley::new(c, st.camera);
    display::present(buf, a, TAG, (c, v.key()), |f| {
        draw(f, c, v, st.camera.moving())
    });
    if let Some(r) = plot.summary {
        let other = 1 - c.site;
        let rates = v.river.daily[other].each_ref().map(|y| report(y[c.day]));
        let label = v.river.gauges[other].name;
        display::tag(
            buf,
            a,
            [0.052, 0.881, 0.95],
            &format!("{label} / {} | {} cfs", rates[0], rates[1]),
            TEAL,
        );
        return compact(buf, r, c);
    }
    display::header(
        buf,
        r,
        &format!(
            "{}   /   USGS {}   /   APR-JUL",
            c.name().to_ascii_uppercase(),
            v.river.gauges[c.site].id
        ),
        &format!(
            "{}   /   {}   /   {}   /   {}",
            v.river.gauges[c.site].name,
            day(c.day),
            pair(c, c.site),
            display::mode(c.tour)
        ),
        &format!(
            "SEASON PEAKS   /   {}   /   {} cfs",
            peak_note(c, 0),
            peak_note(c, 1)
        ),
    );
    labels(buf, a, c, v);
    display::footer(
        buf,
        r,
        "USGS SITE DATES   /   cfs = CUBIC FEET PER SECOND   /   3DEP SHOWS TERRAIN ONLY",
    );
}
fn pick_norm(v: Valley, p: P, w: u16, h: u16) -> Option<Pick> {
    for (i, b) in CHART.into_iter().enumerate() {
        if let Some((u, _)) = b.hit(p) {
            return Some(Pick::Datum(i, ((u * DAYS as f32) as usize).min(DAYS - 1)));
        }
    }
    if ROOM.hit(p).is_some() {
        return (0..2)
            .map(|i| {
                let (x, y) = v.site(i);
                (
                    i,
                    ((x - p.0) * f32::from(w)).hypot(2. * (y - p.1) * f32::from(h)),
                )
            })
            .min_by(|a, b| a.1.total_cmp(&b.1))
            .filter(|(_, d)| *d <= 4.5)
            .map(|(i, _)| Pick::Site(i));
    }
    None
}
pub(super) fn pick(hit: display::Hit, st: &SceneState) -> Option<Pick> {
    pick_norm(
        Valley::new(state(st), st.camera),
        hit.point,
        hit.area.width,
        hit.area.height,
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tracking::Tracking;
    use std::collections::{BTreeMap, HashSet};

    fn at(id: &str) -> Ctrl {
        let mut c = Ctrl::default();
        c.locate(PLACES.iter().position(|place| place.id == id).unwrap());
        c
    }

    #[test]
    fn every_place_has_the_named_gauges_on_local_terrain_and_four_seasons() {
        let mut ids = HashSet::new();
        let mut heights = HashSet::new();
        for (place, river) in PLACES.iter().zip(&RIVERS) {
            let (lat, lon) = place.coordinates.unwrap();
            let b = river.gauges[1];
            assert!((b.lon - lon).abs() < 1e-6 && (b.lat - lat).abs() < 1e-6);
            assert!(place.url.contains(b.id));
            assert!(
                heights.insert(
                    river
                        .heights
                        .iter()
                        .map(|p| p.to_bits())
                        .collect::<Vec<_>>()
                )
            );
            for (site, years) in river.gauges.iter().zip(river.daily.iter()) {
                assert!(ids.insert(site.id) && place.aliases.contains(site.id));
                assert!(
                    [site.uv.0, site.uv.1]
                        .iter()
                        .all(|p| (0.05..0.95).contains(p))
                );
                assert!(
                    years
                        .iter()
                        .flatten()
                        .all(|q| q.is_some_and(|r| r.q < river.max_q))
                );
            }
        }
        assert_eq!(ids.len(), 66);
    }

    #[test]
    fn low_flows_zeroes_and_qualifiers_survive_the_archive() {
        assert!(reading("", "").is_none());
        assert_eq!(pair(at("guadalupe"), 0), "2022 6.97 | 2023 5.21 cfs");
        assert_eq!(pair(at("halawa"), 0), "2022 0 | 2023 0.79 cfs");
        let revised = at("columbia").river().daily[1][0][JULY];
        assert_eq!(report(revised), "234000 REV");
        assert!(!marked(revised.unwrap()));
        let estimate = at("manati").river().daily[0][1][16];
        assert_eq!(report(estimate), "51.8 EST/REV");
        assert!(marked(estimate.unwrap()));
        assert_eq!(
            report(at("ohio").river().daily[0][0][48]),
            "93200 EST/EQUIP"
        );
        assert_eq!(report(at("cuyahoga").river().daily[0][1][47]), "314 INTERP");
    }

    #[test]
    fn location_dispatch_uses_local_peaks_and_validates_the_index() {
        let snapshots = BTreeMap::new();
        let instrument = crate::observatories::get(Ctrl::KIND).unwrap();
        let mut track = Tracking::default();
        for (id, sign, note) in [
            ("yellowstone", -1, "2022 06-13 / 43000 EST"),
            // April 26 and 27 tie. The existing peak control uses the later day.
            ("grand-canyon", 1, "2023 04-27 / 42700"),
            ("winooski", 1, "2023 07-11 / 32400 EST"),
        ] {
            track.place = usize::from(at(id).place);
            (instrument.action)(&mut track.observatory, WidgetOp::Zoom(sign), 0, track.place);
            let c = state(&SceneState::demo_for_test(&snapshots, &track));
            let year = usize::from(sign > 0);
            assert_eq!(c.peak(year), Some(c.day));
            assert_eq!(peak_note(c, year), note);
        }
        track.place = usize::MAX;
        assert_eq!(
            state(&SceneState::demo_for_test(&snapshots, &track)).place,
            0
        );
    }

    #[test]
    fn all_maps_have_distinct_backdrops_and_project_pickable_gauges() {
        let mut keys = HashSet::new();
        for place in PLACES {
            let mut c = at(place.id);
            for plan in [false, true] {
                c.plan = plan;
                let v = Valley::new(c, OrbitCamera::default());
                assert!(keys.insert(v.key()));
                for i in [0, 1] {
                    assert_eq!(pick_norm(v, v.site(i), 88, 21), Some(Pick::Site(i)));
                }
            }
        }
    }

    #[test]
    fn same_calendar_day_values_and_usgs_flags_are_preserved() {
        let c = Ctrl::default();
        assert_eq!(day(c.day), "07-01");
        assert_eq!(pair(c, 1), "2022 175 | 2023 4580 cfs");
        assert_eq!(pair(c, 0), "2022 125 | 2023 3010 cfs");
        assert_eq!(report(c.river().daily[0][1][3]), "202 EST/ICE");
        assert_eq!(report(c.river().daily[1][0][21]), "969 EST");
        assert_eq!(report(None), "NO DATA");
    }
    #[test]
    fn text_plan_places_both_gauges_on_the_same_north_up_grid() {
        let mut c = Ctrl {
            plan: true,
            ..Ctrl::default()
        };
        let mut point = |site| {
            c.site = site;
            let r = Rect::new(3, 4, 76, 19);
            let mut b = Buffer::empty(r);
            compact(&mut b, r, c);
            let pin = if site == 0 { "A" } else { "B" };
            let pos = b
                .content
                .iter()
                .rposition(|cell| cell.symbol() == pin)
                .unwrap();
            let (x, y) = b.pos_of(pos);
            assert!(y >= r.y + 6);
            assert_eq!(b[(x - 1, y)].symbol(), "[");
            assert_eq!(b[(x + 1, y)].symbol(), "]");
            (x, y)
        };
        let (ax, ay) = point(0);
        let (bx, by) = point(1);
        assert!(ax > bx && ay < by);
    }

    #[test]
    fn map_projection_and_station_and_date_pointers_share_one_controller() {
        let mut c = Ctrl::default();
        for yaw_off in [-1., 0., 1.] {
            let v = Valley::new(
                c,
                OrbitCamera {
                    yaw_off,
                    ..Default::default()
                },
            );
            for i in 0..2 {
                assert_eq!(pick_norm(v, v.site(i), 120, 40), Some(Pick::Site(i)));
            }
        }
        c.action(WidgetOp::View, 0);
        let v = Valley::new(c, Default::default());
        assert_eq!(pick_norm(v, v.site(1), 120, 40), Some(Pick::Site(1)));
        assert_eq!(
            pick_norm(v, CHART[0].pt(day_x(3), 0.6), 120, 40),
            Some(Pick::Datum(0, 3))
        );
        c.action(WidgetOp::Tour, 100);
        assert_eq!(c.resolved(127).day, JULY + 3);
        c.action(WidgetOp::Tour, 127);
        assert_eq!(c.resolved(900).day, JULY + 3);
        c.action(WidgetOp::Verb, 900);
        assert_eq!(c.day, JULY);
    }
}
