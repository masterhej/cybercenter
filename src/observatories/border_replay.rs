//! Historical, inbound-only BTS counts. No inferred routes or live wait estimates.
use crate::{
    holo::{
        self,
        cache::{self, BackdropKey},
        color_rgb,
        fb::PixelFb,
        stage25d::{Box3D, lerp_rgb},
    },
    input::OrbitCamera,
    keymap::WidgetOp,
    scenes::SceneState,
    theme::{self, MINT, MUTED, TEAL, bold, fg},
};
use ratatui::{buffer::Buffer, layout::Rect};
use std::sync::OnceLock;

use super::display::{self, MONTHS, Stage, inks, label as at, line, px as xy, quad, rect, rgb};
pub(super) const BANDS: (u16, u16) = (3, 1);
pub(super) const KEYS: crate::keymap::WidgetKeys =
    super::keys("Month", "Port", "Measure", "April", None);
pub(super) const SOURCES: &[&str] = &[
    "US BTS / CBP / INBOUND BORDER CROSSING ARCHIVE",
    URL,
    "Historical inbound crossings, not unique people or vehicles, freight value, or wait times.",
];

impl Ctrl {
    pub(super) fn is_3d(self) -> bool {
        true
    }
}

const URL: &str =
    "https://data.bts.gov/Research-and-Statistics/Border-Crossing-Entry-Data/keg4-3bc2";
const TAG: u16 = Ctrl::TAG;
const YEARS: [u16; 3] = [2019, 2020, 2025];
// Keep the original north/south comparison. Each regional list fits in the
// same panel and offers its full set of port names to the place picker.
// Regional pins use the BTS coordinates for the first (initially selected)
// port code. The mixed comparison has no single geographic location.
macro_rules! regions {
    ($(($id:literal, $name:literal, $border:literal, $aliases:literal, $codes:expr $(, $lat:literal, $lon:literal)?),)+) => {
        pub(crate) const PLACES: &[crate::places::Place] = &[
            $(crate::places::Place::new($id, $name, $border,
                "Monthly inbound crossings / 2019, 2020, 2025", URL).aliases($aliases)$(.coords($lat, $lon))?,)+
        ];
        const GROUPS: &[&[&str]] = &[$(&$codes,)+];
    };
}
regions! {
    ("highlights", "Nine gateways", "US / Canada and Mexico",
        "Blaine, Detroit, Port Huron, Buffalo Niagara Falls, San Ysidro, Otay Mesa, Nogales, El Paso, Laredo",
        ["3004", "3801", "3802", "0901", "2504", "2506", "2604", "2402", "2304"]),
    ("alaska", "Alaska", "US / Canada",
        "Alcan, Dalton Cache, Skagway, Ketchikan",
        ["3104", "3106", "3103", "3102"], 62.614961, -141.001444),
    ("washington-west", "Western Washington", "US / Canada",
        "Blaine, Sumas, Kenneth G Ward, Point Roberts, Friday Harbor, Anacortes, Port Angeles",
        ["3004", "3009", "3023", "3017", "3014", "3010", "3007"], 48.994045, -122.748884),
    ("washington-east", "Eastern Washington", "US / Canada",
        "Oroville, Nighthawk, Ferry, Danville, Laurier, Frontier, Boundary, Metaline Falls",
        ["3019", "3011", "3013", "3012", "3016", "3020", "3015", "3025"], 49.000083, -119.461833),
    ("idaho-montana", "Idaho and western Montana", "US / Canada",
        "Porthill, Eastport, Roosville, Chief Mountain Mt Poe, Piegan, Del Bonita, Sweetgrass",
        ["3308", "3302", "3318", "3315", "3316", "3322", "3310"], 48.999861, -116.49925),
    ("montana-east", "Eastern Montana", "US / Canada",
        "Whitlash, Wildhorse, Willow Creek, Turner, Morgan, Opheim, Scobey, Raymond",
        ["3321", "3323", "3325", "3306", "3319", "3317", "3309", "3301"], 48.99725, -111.257916),
    ("north-dakota-west", "Western North Dakota", "US / Canada",
        "Portal, Fortuna, Ambrose, Noonan, Northgate, Sherwood, Antler, Westhope, Carbury",
        ["3403", "3417", "3410", "3420", "3406", "3414", "3413", "3419", "3421"], 48.998944, -102.551944),
    ("north-dakota-east", "Eastern North Dakota", "US / Canada",
        "Pembina, Dunseith, St John, Hansboro, Sarles, Hannah, Maida, Walhalla, Neche",
        ["3401", "3422", "3405", "3415", "3409", "3408", "3416", "3407", "3404"], 49.000453, -97.237036),
    ("minnesota", "Minnesota", "US / Canada",
        "International Falls, Lancaster, Pinecreek, Roseau, Warroad, Baudette, Grand Portage",
        ["3604", "3430", "3425", "3426", "3423", "3424", "3613"], 48.6078, -93.401355),
    ("michigan", "Michigan", "US / Canada",
        "Detroit, Sault Sainte Marie, Algonac, Port Huron",
        ["3801", "3803", "3814", "3802"], 42.331685, -83.047924),
    ("new-york", "New York", "US / Canada",
        "Buffalo Niagara Falls, Cape Vincent, Alexandria Bay, Ogdensburg, Massena, Trout River, Champlain Rouses Point",
        ["0901", "0706", "0708", "0701", "0704", "0715", "0712"], 43.09549, -79.055847),
    ("vermont", "Vermont", "US / Canada",
        "Highgate Springs, Richford, Derby Line, Norton, Beecher Falls",
        ["0212", "0203", "0209", "0211", "0206"], 45.015414, -73.085037),
    ("maine-north", "Northern Maine", "US / Canada",
        "Fort Kent, Madawaska, Van Buren, Limestone, Fort Fairfield, Bridgewater",
        ["0110", "0109", "0108", "0118", "0107", "0127"], 47.249206, -68.603918),
    ("maine-south", "Jackman to Eastport, Maine", "US / Canada",
        "Calais, Jackman, Bar Harbor, Houlton, Vanceboro, Eastport",
        ["0115", "0104", "0112", "0106", "0105", "0103"], 45.188548, -67.275381),
    ("california", "California", "US / Mexico",
        "San Ysidro, Cross Border Xpress, Otay Mesa, Tecate, Calexico, Calexico East, Andrade",
        ["2504", "2582", "2506", "2505", "2503", "2507", "2502"], 32.542528, -117.028761),
    ("arizona-new-mexico", "Arizona and New Mexico", "US / Mexico",
        "Nogales, San Luis, Lukeville, Sasabe, Naco, Douglas, Columbus, Santa Teresa",
        ["2604", "2608", "2602", "2606", "2603", "2601", "2406", "2408"], 31.332839, -110.942516),
    ("texas-west", "Western Texas", "US / Mexico",
        "El Paso, Ysleta, Tornillo, Presidio, Boquillas, Del Rio",
        ["2402", "2401", "2404", "2403", "2410", "2302"], 31.764363, -106.451188),
    ("texas-lower", "Eagle Pass to Brownsville, Texas", "US / Mexico",
        "Laredo, Eagle Pass, Roma, Rio Grande City, Hidalgo, Progreso, Brownsville",
        ["2304", "2303", "2310", "2307", "2305", "2309", "2301"], 27.499561, -99.507412),
}
const MODES: [&str; 3] = [
    "TRUCK CROSSINGS",
    "PERSONAL VEHICLE PASSENGERS",
    "PEDESTRIAN CROSSINGS",
];
const SOURCE: [&str; 3] = ["Trucks", "Personal Vehicle Passengers", "Pedestrians"];
const LEFT: f32 = 0.089;
const RIGHT: f32 = 0.638;
const LEVELS: [f32; 3] = [0.365, 0.598, 0.831];
const PEER_LEFT: f32 = 0.818;
const PEER_RIGHT: f32 = 0.962;
const PEER_TOP: f32 = 0.238;
const PEER_STEP: f32 = 0.068;
type Point = (f32, f32);
type Ink = [u8; 3];
fn period() -> [Ink; 3] {
    let k = inks();
    [k.cool, k.warm, k.violet]
}

type Counts = [[[Option<u32>; 12]; 3]; 3];

#[derive(Clone)]
struct Port {
    code: &'static str,
    name: &'static str,
    country: &'static str,
    series: Counts,
}
impl Port {
    fn short(&self) -> &'static str {
        const SHORT: &[(&str, &str)] = &[
            ("0107", "Fairfield"),
            ("0127", "Bridgewtr."),
            ("0206", "Beecher F."),
            ("0212", "Highgate"),
            ("0706", "Cape Vinc."),
            ("0708", "Alex. Bay"),
            ("0712", "Champlain"),
            ("0715", "Trout R."),
            ("0901", "Buffalo"),
            ("2301", "Brownsv."),
            ("2307", "Rio Grande"),
            ("2408", "Sta Teresa"),
            ("2507", "Calexico E"),
            ("2582", "CBX"),
            ("3007", "Pt Angeles"),
            ("3014", "Friday Hbr"),
            ("3017", "Pt Roberts"),
            ("3023", "K. G. Ward"),
            ("3025", "Metaline"),
            ("3106", "Dalton C."),
            ("3315", "Chief Mtn"),
            ("3325", "Willow Cr."),
            ("3604", "Intl Falls"),
            ("3613", "G. Portage"),
            ("3803", "Sault Ste."),
        ];
        SHORT
            .iter()
            .find(|(code, _)| *code == self.code)
            .map_or(self.name, |p| p.1)
    }
}
fn read_port(lines: &[&'static str]) -> Port {
    let mut fields = lines[0].split(',');
    let code = fields.next().unwrap();
    let name = fields.next().unwrap();
    let country = match fields.nth(1).unwrap() {
        "US-Canada Border" => "CANADA",
        "US-Mexico Border" => "MEXICO",
        _ => unreachable!(),
    };
    let mut series = Counts::default();
    for (i, line) in lines.iter().enumerate() {
        let mut c = line.split(',');
        assert_eq!(c.next(), Some(code));
        assert_eq!(c.nth(3), Some(SOURCE[i / 3]));
        assert_eq!(c.next().unwrap().parse::<u16>().unwrap(), YEARS[i % 3]);
        series[i / 3][i % 3] = std::array::from_fn(|_| {
            let s = c.next().expect("twelve source months");
            (!s.is_empty()).then(|| s.parse().unwrap())
        });
        assert!(c.next().is_none());
    }
    Port {
        code,
        name,
        country,
        series,
    }
}

fn archive() -> &'static [Vec<Port>] {
    static DATA: OnceLock<Vec<Vec<Port>>> = OnceLock::new();
    DATA.get_or_init(|| {
        let rows: Vec<_> = archive_labels!("border_replay/monthly.csv")
            .lines()
            .skip(1)
            .collect();
        let ports: Vec<_> = rows.chunks(9).map(read_port).collect();
        GROUPS
            .iter()
            .map(|group| {
                group
                    .iter()
                    .map(|code| {
                        let i = ports.binary_search_by_key(code, |p| p.code).unwrap();
                        ports[i].clone()
                    })
                    .collect()
            })
            .collect()
    })
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) enum Pick {
    Month(usize),
    Port(usize),
}
#[derive(Clone, Copy, Debug, Eq, PartialEq, Hash)]
pub(crate) struct Ctrl {
    group: u8,
    port: usize,
    month: usize,
    mode: usize,
    tour: Option<u64>,
}
impl Default for Ctrl {
    fn default() -> Self {
        Self {
            group: 0,
            port: 0,
            month: 3,
            mode: 1,
            tour: None,
        }
    }
}
impl Ctrl {
    pub(super) fn locate(&mut self, index: usize) {
        if usize::from(self.group) != index && index < GROUPS.len() {
            *self = Self {
                group: index as u8,
                ..Self::default()
            };
        }
    }
    fn ports(self) -> &'static [Port] {
        &archive()[usize::from(self.group)]
    }
    fn current(self) -> &'static Port {
        &self.ports()[self.port]
    }
    fn resolved(mut self, tick: u64) -> Self {
        if let Some(t) = self.tour {
            self.month = (self.month + ((tick.saturating_sub(t) / 44) % 12) as usize) % 12;
        }
        self
    }
    pub(super) fn set(&mut self, p: Pick, tick: u64) {
        *self = self.resolved(tick);
        self.tour = None;
        match p {
            Pick::Month(m) => self.month = m,
            Pick::Port(p) => self.port = p,
        }
    }
    pub(super) fn action(&mut self, op: WidgetOp, tick: u64) {
        let c = self.resolved(tick);
        match op {
            WidgetOp::Tab(d) => self.set(
                Pick::Month(c.month.saturating_add_signed(d.into()).min(11)),
                tick,
            ),
            WidgetOp::Item(d) => self.set(
                Pick::Port(
                    c.port
                        .saturating_add_signed(d.into())
                        .min(c.ports().len() - 1),
                ),
                tick,
            ),
            WidgetOp::View => {
                *self = c;
                self.tour = None;
                self.mode = (self.mode + 1) % 3;
            }
            WidgetOp::Verb => self.set(Pick::Month(3), tick),
            WidgetOp::Tour => {
                *self = c;
                self.tour = self.tour.is_none().then_some(tick);
            }
            _ => {}
        }
    }
    fn vals(self, p: usize) -> [Option<u32>; 3] {
        self.ports()[p].series[self.mode].map(|m| m[self.month])
    }
    fn annual(self) -> [Option<u32>; 3] {
        // Never present a partial year or a missing measure as a zero.
        self.current().series[self.mode].map(|series| series.into_iter().sum())
    }

    fn limit(self) -> f32 {
        let max = self.current().series[self.mode]
            .iter()
            .flatten()
            .flatten()
            .copied()
            .max()
            .unwrap_or(1) as f32;
        let power = 10_f32.powf(max.max(1.).log10().floor());
        ((max / power).ceil() * power).max(1.)
    }
}
fn ratio(n: Option<u32>, base: Option<u32>) -> Option<f32> {
    n.zip(base.filter(|&b| b != 0))
        .map(|(n, b)| n as f32 / b as f32)
}
fn ratio_cap(c: Ctrl) -> f32 {
    let mut max = 2_f32;
    for p in 0..c.ports().len() {
        let [a, b, d] = c.vals(p);
        for n in [b, d] {
            if let Some(x) = ratio(n, a) {
                max = max.max(x);
            }
        }
    }
    max.ceil()
}
fn frame(f: &mut PixelFb, (x, y): Point, (u, v): Point, ink: Ink) {
    rect(f, (x, y), (u, v), ink, 0.10);
    for (a, b) in [
        ((x, y), (u, y)),
        ((x, v), (u, v)),
        ((x, y), (x, v)),
        ((u, y), (u, v)),
    ] {
        line(f, a, b, ink, 0.26);
    }
    for (a, b) in [(x, y), (u, y), (x, v), (u, v)] {
        line(
            f,
            (a, b),
            (a + if a == x { 0.018 } else { -0.018 }, b),
            ink,
            0.68,
        );
        line(
            f,
            (a, b),
            (a, b + if b == y { 0.038 } else { -0.038 }),
            ink,
            0.68,
        );
    }
}
fn edge(m: usize) -> f32 {
    LEFT + (RIGHT - LEFT) * m as f32 / 12.
}
fn midpoint(m: usize) -> f32 {
    (edge(m) + edge(m + 1)) / 2.
}
// Each month owns one cell regardless of camera pose. Preserve a common
// vertical axis while turning the three calendars' columns in unison.
#[derive(Clone, Copy)]
struct Calendar(f32, f32);
impl Calendar {
    fn new(c: OrbitCamera) -> Self {
        let (y, p) = display::angles(0.37 + c.yaw_off * 0.6, 0.43 + c.pitch_off * 0.45);
        Self(y, p)
    }
    fn prism(self, f: &mut PixelFb, x: f32, y: f32, fraction: f32, ink: Ink, active: bool) {
        let bounds = Box3D::new(-0.5, 0.5, 0., 6., -0.34, 0.34);
        let s = Stage::fit(self.0, self.1, bounds, [x - 0.017, y - 0.186, x + 0.017, y]);
        s.prism(
            f,
            Box3D {
                y1: 6. * fraction,
                ..bounds
            },
            ink,
            active,
        );
        if active {
            let (x, y) = xy(f, s.at(0., 6. * fraction, 0.));
            f.pixel_blip(x, y, ink, inks().text, 1);
        }
    }
}
fn bar(f: &mut PixelFb, cal: Calendar, p: Point, value: Option<u32>, peak: f32, color: Ink) {
    let (x, y) = p;
    match value {
        Some(0) => {
            let (x, y) = xy(f, p);
            f.ring_aa(x, y, 2.7, color, 0.82, 2., 0.8, true);
        }
        Some(n) => cal.prism(f, x, y, n as f32 / peak, color, false),
        None => line(
            f,
            (x - 0.008, y - 0.021),
            (x + 0.008, y - 0.021),
            inks().text,
            0.55,
        ),
    }
}
fn backdrop(f: &mut PixelFb, c: Ctrl, cal: Calendar) {
    let p = theme::pal();
    let ink = lerp_rgb(color_rgb(p.edge), inks().cool, 0.22);
    f.fill_bg(color_rgb(p.night_bg));
    frame(f, (0.017, 0.078), (0.66, 0.943), ink);
    frame(f, (0.677, 0.078), (0.982, 0.943), ink);
    let peak = c.limit();
    for (year, ((base, series), color)) in LEVELS
        .into_iter()
        .zip(c.current().series[c.mode].iter())
        .zip(period())
        .enumerate()
    {
        let dx = 0.011;
        quad(
            f,
            [
                (LEFT, base),
                (RIGHT, base),
                (RIGHT + dx, base - 0.039),
                (LEFT + dx, base - 0.039),
            ],
            ink,
            0.34,
        );
        quad(
            f,
            [
                (LEFT, base),
                (RIGHT, base),
                (RIGHT, base + 0.014),
                (LEFT, base + 0.014),
            ],
            color,
            0.18,
        );
        line(f, (LEFT, base), (RIGHT, base), color, 0.47);
        line(f, (LEFT, base - 0.176), (RIGHT, base - 0.176), ink, 0.23);
        for (m, v) in series.iter().copied().enumerate() {
            let x = midpoint(m);
            line(f, (edge(m), base), (edge(m) + dx, base - 0.039), ink, 0.37);
            bar(f, cal, (x, base), v, peak, color);
        }
        if year > 0 {
            line(f, (0.035, base - 0.213), (0.64, base - 0.213), ink, 0.21);
        }
    }
}
fn overlay(f: &mut PixelFb, c: Ctrl, cal: Calendar) {
    let limit = c.limit();
    for (i, (base, n)) in LEVELS.into_iter().zip(c.vals(c.port)).enumerate() {
        rect(
            f,
            (edge(c.month) + 0.002, base - 0.18),
            (edge(c.month + 1) - 0.002, base + 0.014),
            inks().text,
            0.11,
        );
        if let Some(n) = n.filter(|&n| n > 0) {
            cal.prism(
                f,
                midpoint(c.month),
                base,
                n as f32 / limit,
                period()[i],
                true,
            );
        }
    }
    let cap = ratio_cap(c);
    let at = |n| PEER_LEFT + (PEER_RIGHT - PEER_LEFT) * n / cap;
    let divider = at(1.);
    line(
        f,
        (divider, PEER_TOP - 0.028),
        (
            divider,
            PEER_TOP + (c.ports().len() - 1) as f32 * PEER_STEP + 0.029,
        ),
        inks().text,
        0.66,
    );
    if c.group == 0 {
        let border_y = PEER_TOP + 3.47 * PEER_STEP;
        line(f, (0.689, border_y), (0.973, border_y), inks().cool, 0.30);
    }
    for i in 0..c.ports().len() {
        let y = PEER_TOP + i as f32 * PEER_STEP;
        let [base, r, t] = c.vals(i);
        if i == c.port {
            rect(f, (0.69, y - 0.035), (0.974, y + 0.025), inks().cool, 0.13);
        }
        line(f, (PEER_LEFT, y), (PEER_RIGHT, y), inks().cool, 0.20);
        for (j, n) in [r, t].into_iter().enumerate() {
            let y = y + [-0.012, 0.013][j];
            if let Some(q) = ratio(n, base) {
                let x = at(q);
                line(f, (divider, y), (x, y), period()[j + 1], 0.76);
                let (x, y) = xy(f, (x, y));
                f.pixel_blip(x, y, period()[j + 1], inks().text, 1);
            } else {
                line(f, (PEER_LEFT, y), (PEER_LEFT + 0.012, y), inks().text, 0.29);
            }
        }
    }
}
fn native(f: &mut PixelFb, c: Ctrl, cal: Calendar, moving: bool) {
    cache::get_or_render(
        f,
        BackdropKey {
            tag: TAG,
            w: f.w as u16,
            h: f.h as u16,
            pal_hash: display::palette_hash(),
            params: holo::sig_hash(&[
                c.group.into(),
                c.port as u64,
                c.mode as u64,
                cal.0.to_bits().into(),
                cal.1.to_bits().into(),
            ]),
        },
        moving,
        |f| backdrop(f, c, cal),
    );
    overlay(f, c, cal);
}

fn compact_count(n: Option<u32>) -> String {
    n.map_or("N/A".into(), |n| n.to_string())
}
fn percent(r: Option<f32>) -> String {
    r.map_or("N/A".into(), |r| format!("{:+.1}%", 100. * (r - 1.)))
}
fn short_axis(n: f32) -> String {
    if n >= 1e6 {
        format!("{:.1}M", n / 1e6)
    } else if n >= 1e3 {
        format!("{:.0}k", n / 1e3)
    } else {
        format!("{n:.0}")
    }
}
fn labels(b: &mut Buffer, r: Rect, c: Ctrl) {
    at(b, r, (0.031, 0.091), "MONTHLY INBOUND COUNTS", bold(TEAL));
    at(b, r, (0.685, 0.091), "PORTS / VS 2019", bold(TEAL));
    let cap = ratio_cap(c);
    for (i, base) in LEVELS.into_iter().enumerate() {
        at(
            b,
            r,
            (0.029, base - 0.102),
            &YEARS[i].to_string(),
            rgb(period()[i]),
        );
        at(
            b,
            r,
            (0.028, base - 0.173),
            &short_axis(c.limit()),
            fg(MUTED),
        );
        at(b, r, (0.029, base - 0.006), "0", fg(MUTED));
    }
    for (m, label) in MONTHS.into_iter().enumerate() {
        at(
            b,
            r,
            (midpoint(m) - 0.014, 0.882),
            label,
            if m == c.month { bold(MINT) } else { fg(MUTED) },
        );
    }
    for (i, port) in c.ports().iter().enumerate() {
        at(
            b,
            r,
            (0.687, PEER_TOP + i as f32 * PEER_STEP - 0.012),
            port.short(),
            if i == c.port { bold(MINT) } else { fg(MUTED) },
        );
    }
    if cap <= 3. {
        at(b, r, (PEER_LEFT - 0.011, 0.838), "0", fg(MUTED));
    }
    let x = PEER_LEFT + (PEER_RIGHT - PEER_LEFT) / cap;
    at(b, r, (x - 0.013, 0.838), "100%", fg(MUTED));
    at(b, r, (0.939, 0.838), &format!("{cap:.0}x"), fg(MUTED));
    at(b, r, (0.687, 0.904), "2020", rgb(inks().warm));
    at(b, r, (0.746, 0.904), "2025", rgb(inks().violet));
    at(b, r, (0.810, 0.904), "DASH=N/A", fg(MUTED));
}
fn counts(vals: [Option<u32>; 3]) -> String {
    let [a, b, c] = vals.map(compact_count);
    format!("2019 {a}   /   2020 {b}   /   2025 {c}")
}

fn compact(b: &mut Buffer, r: Rect, c: Ctrl) {
    let [a, d, e] = c.vals(c.port);
    let chart = display::readout(
        b,
        r,
        &[
            &format!("{} / {}", c.current().name, MONTHS[c.month]),
            MODES[c.mode],
            &format!("2019  {}", compact_count(a)),
            &format!("2020  {}  {}", compact_count(d), percent(ratio(d, a))),
            &format!("2025  {}  {}", compact_count(e), percent(ratio(e, a))),
            "INBOUND / VS 2019",
            &format!("YEAR  {}", counts(c.annual())),
        ],
    );
    let series = &c.current().series[c.mode];
    if chart.height < 12 {
        display::categories(b, chart, "2025 / JAN-DEC", &MONTHS, c.month, |m| {
            series[2][m].map(|v| v as f32)
        });
        return;
    }
    for (i, year) in YEARS.into_iter().enumerate() {
        let h = chart.height / 3;
        let a = Rect {
            y: chart.y + h * i as u16,
            height: h,
            ..chart
        };
        display::categories(b, a, &format!("{year} / JAN-DEC"), &MONTHS, c.month, |m| {
            series[i][m].map(|v| v as f32)
        });
    }
}

pub(super) fn render(b: &mut Buffer, r: Rect, st: &SceneState) {
    let c = Ctrl::read(st).resolved(st.tick);
    let Some(plot) = Ctrl::canvas(r, st) else {
        return compact(b, r, c);
    };
    let a = plot.area;
    let cal = Calendar::new(st.camera);
    display::present(b, a, TAG, (c, cal.0.to_bits(), cal.1.to_bits()), |f| {
        native(f, c, cal, st.camera.moving())
    });
    if let Some(r) = plot.summary {
        return compact(b, r, c);
    }
    let [base, d, e] = c.vals(c.port);
    let border = c.current().country;
    display::header(
        b,
        r,
        &format!(
            "BTS   /   INBOUND FROM {border}   /   {}   /   {}",
            MODES[c.mode],
            display::mode(c.tour)
        ),
        &format!(
            "{} {}   /   {}   /   VS 2019   2020 {}   2025 {}",
            c.current().name.to_ascii_uppercase(),
            c.current().code,
            MONTHS[c.month],
            percent(ratio(d, base)),
            percent(ratio(e, base))
        ),
        &format!("{}   /   {}", MONTHS[c.month], counts(c.vals(c.port))),
    );
    labels(b, a, c);
    display::footer(
        b,
        r,
        &format!(
            "FULL YEARS   /   {}   /   N/A = MISSING",
            counts(c.annual())
        ),
    );
}
fn pick_norm(c: Ctrl, x: f32, y: f32) -> Option<Pick> {
    if (LEFT..RIGHT).contains(&x) && (0.159..=0.93).contains(&y) {
        return Some(Pick::Month(
            (((x - LEFT) / (RIGHT - LEFT) * 12.) as usize).min(11),
        ));
    }
    if (0.683..=0.978).contains(&x)
        && (PEER_TOP - 0.032..PEER_TOP + (c.ports().len() - 1) as f32 * PEER_STEP + 0.030)
            .contains(&y)
    {
        let i = ((y - PEER_TOP) / PEER_STEP).round().max(0.) as usize;
        return Some(Pick::Port(i.min(c.ports().len() - 1)));
    }
    None
}
pub(super) fn pick(hit: display::Hit, st: &SceneState) -> Option<Pick> {
    let (x, y) = hit.point;
    pick_norm(Ctrl::read(st), x, y)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn archive_exact_and_missing_is_not_zero() {
        let mut c = Ctrl::default();
        assert_eq!(c.vals(0), [Some(648450), Some(9785), Some(329745)]);
        assert_eq!(percent(ratio(c.vals(0)[1], c.vals(0)[0])), "-98.5%");
        c.mode = 0;
        assert_eq!(c.vals(0), [Some(31781), Some(23609), Some(26595)]);
        assert_eq!(percent(ratio(c.vals(0)[1], c.vals(0)[0])), "-25.7%");
        assert_eq!(c.vals(4), [None; 3]);
        c.port = 4;
        assert_eq!(c.annual(), [None; 3]);
        c.port = 8;
        assert_eq!(c.annual()[2], Some(2_945_388));
        c.port = 5;
        assert_eq!(c.annual()[2], Some(990_111));
        assert_eq!(ratio(Some(0), Some(7)), Some(0.));
        assert_eq!(ratio(Some(44), Some(0)), None);
        assert_eq!(ratio(None, Some(7)), None);
    }
    #[test]
    fn every_source_port_in_one_regional_group() {
        assert!(PLACES[0].coordinates.is_none());
        assert!(PLACES[1..].iter().all(|place| place.coordinates.is_some()));
        let ports: Vec<_> = archive()[1..].iter().flatten().collect();
        let codes: std::collections::HashSet<_> = ports.iter().map(|p| p.code).collect();
        assert_eq!((ports.len(), codes.len()), (115, 115));
        assert!(ports.iter().all(|p| p.short().len() <= 10));
        for (group, place) in archive().iter().zip(PLACES) {
            assert!(group.iter().map(|p| p.name).eq(place.aliases.split(", ")));
        }
        assert_eq!(
            ports
                .iter()
                .flat_map(|p| p.series.iter().flatten().flatten().flatten())
                .count(),
            9340
        );
        assert!(GROUPS.iter().all(|g| (1..=9).contains(&g.len())));
        let mut c = Ctrl::default();
        c.locate(1);
        assert_eq!(c.current().name, "Alcan");
        c.action(WidgetOp::Item(9), 0);
        c.locate(1);
        assert_eq!(c.current().name, "Ketchikan");
        c.locate(14);
        assert_eq!(c.current().country, "MEXICO");
        assert_eq!(c.port, 0);
    }

    #[test]
    fn tracking_selects_alaska_without_losing_item_state() {
        let snapshots = std::collections::BTreeMap::new();
        let mut track = crate::tracking::Tracking::default();
        track.place = 1;
        let mut c = Ctrl::read(&SceneState::demo_for_test(&snapshots, &track));
        assert_eq!(c.current().code, "3104");
        c.action(WidgetOp::Item(1), 0);
        track.observatory = super::super::Control::BorderReplay(c);
        assert_eq!(
            Ctrl::read(&SceneState::demo_for_test(&snapshots, &track))
                .current()
                .code,
            "3106"
        );
    }

    #[test]
    fn hit_layers_and_tour_tracks_same_month() {
        let mut c = Ctrl::default();
        for m in 0..12 {
            assert_eq!(pick_norm(c, midpoint(m), 0.90), Some(Pick::Month(m)));
        }
        for group in 0..GROUPS.len() {
            c.locate(group);
            for p in 0..c.ports().len() {
                assert_eq!(
                    pick_norm(c, 0.90, PEER_TOP + p as f32 * PEER_STEP),
                    Some(Pick::Port(p))
                );
            }
            assert_eq!(
                pick_norm(c, 0.90, PEER_TOP + c.ports().len() as f32 * PEER_STEP),
                None
            );
        }
        c.locate(0);
        c.action(WidgetOp::Tour, 7);
        assert_eq!(c.resolved(95).month, 5);
        c.set(Pick::Port(8), 95);
        assert_eq!((c.resolved(600).month, c.port), (5, 8));
    }
}
