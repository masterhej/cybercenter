//! Published basin averages, not simulated floods or physical water depths.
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
    theme::{self, MINT, MUTED, bold, fg},
};
use ratatui::{buffer::Buffer, layout::Rect};
use std::sync::OnceLock;

use super::display::{self, Stage, inks, label as hint, line, px, quad, rgb};
pub(super) const BANDS: (u16, u16) = (3, 1);
pub(super) const KEYS: crate::keymap::WidgetKeys =
    super::keys("Basin", "Date", "Delta", "Window", Some("Pair"));
pub(super) const SOURCES: &[&str] = &[
    "GFZ GRAVIS / GRACE + GRACE-FO / TERRESTRIAL WATER STORAGE",
    URL,
    "Water-equivalent anomalies, not physical depth. Mission gaps and unmatched dates are preserved.",
];

impl Ctrl {
    pub(super) fn is_3d(self) -> bool {
        true
    }
}

const URL: &str = "https://gravis.gfz.de/tws";
const TAG: u16 = Ctrl::TAG;
// Generate the picker, compact card labels and zlib byte ranges from the
// same records. Each stream can be inflated without opening any other basin.
macro_rules! basins {
    ($(($id:literal, $name:literal, $title:literal, $region:literal, $aliases:literal,
        $source:literal, $lat:expr, $lon:expr, $range:expr),)+) => {
        pub(crate) const PLACES: &[crate::places::Place] = &[
            $(crate::places::Place::new(
                $id, $name, $region, "Basin water storage / Apr 2002-Oct 2026",
                concat!("https://gravis.gfz.de/chartdata/TWS/tws/rivbas/", $source),
            ).coords($lat, $lon).aliases($aliases),)+
        ];
        const TITLES: [&str; PLACES.len()] = [$($title,)+];
        static RANGES: [std::ops::Range<usize>; PLACES.len()] = [$($range,)+];
    };
}
include!(concat!(env!("WORLDDATA_FIXTURES_DIR"), "/gravis/basins.in"));

const CARDS: [f32; 3] = [0.080, 0.373, 0.666];
const CW: f32 = 0.251;
type P = (f32, f32);
type Ink = [u8; 3];
const XL: f32 = 0.097;
const XR: f32 = 0.954;
const YT: f32 = 0.490;
const YB: f32 = 0.840;

#[derive(Clone, Copy)]
struct Stat {
    v: f32,
    e: f32,
}
struct Epoch {
    date: &'static str,
    day: i32,
    stat: [Option<Stat>; 2],
}
struct Basin {
    epochs: Vec<Epoch>,
    vertices: Vec<P>,
    faces: Vec<[usize; 3]>,
}

fn archive(k: usize) -> &'static Basin {
    const CALENDAR: &str = include_str!(concat!(
        env!("WORLDDATA_FIXTURES_DIR"),
        "/gravis/calendar.csv"
    ));
    const BYTES: &[u8] =
        include_bytes!(concat!(env!("WORLDDATA_FIXTURES_DIR"), "/gravis/basins.z"));
    static DATA: [OnceLock<Basin>; PLACES.len()] = [const { OnceLock::new() }; PLACES.len()];
    DATA[k].get_or_init(|| {
        let raw = crate::asset_codec::inflate_zlib_str(&BYTES[RANGES[k].clone()]);
        let (readings, shape) = raw.split_once("\n\n").unwrap();
        let (points, triangles) = shape.split_once("\n\n").unwrap();
        assert_eq!(CALENDAR.lines().count(), readings.lines().count());
        let epochs = CALENDAR
            .lines()
            .zip(readings.lines())
            .map(|(clock, row)| {
                let (date, day) = clock.split_once(',').unwrap();
                let mut fields = row.split(',');
                let stat = std::array::from_fn(|_| {
                    let v = fields.next().unwrap();
                    let e = fields.next().unwrap();
                    if v.is_empty() {
                        assert!(e.is_empty());
                        return None;
                    }
                    let v = v.parse::<f32>().unwrap();
                    let e = e.parse::<f32>().unwrap();
                    assert!(v.is_finite() && e.is_finite() && e > 0.);
                    Some(Stat { v, e })
                });
                assert!(fields.next().is_none());
                Epoch {
                    date,
                    day: day.parse().unwrap(),
                    stat,
                }
            })
            .collect::<Vec<_>>();
        let vertices = points
            .lines()
            .map(|line| {
                let (x, y) = line.split_once(',').unwrap();
                (x.parse().unwrap(), y.parse().unwrap())
            })
            .collect::<Vec<_>>();
        let faces = triangles
            .lines()
            .map(|line| {
                let mut ids = line.split(',');
                std::array::from_fn(|_| ids.next().unwrap().parse().unwrap())
            })
            .collect::<Vec<[_; 3]>>();
        assert!(epochs.windows(2).all(|w| w[0].day < w[1].day));
        assert!(faces.iter().flatten().all(|i| *i < vertices.len()));
        Basin {
            epochs,
            vertices,
            faces,
        }
    })
}
fn epochs() -> &'static [Epoch] {
    &archive(0).epochs
}
fn day(year: i32) -> i32 {
    let span = year - 2002;
    let y = year - 1;
    365 * span + y / 4 - y / 100 + y / 400 - (2001 / 4 - 2001 / 100 + 2001 / 400)
}
fn anchor() -> usize {
    epochs()
        .iter()
        .position(|p| p.date == "2024-10-16")
        .unwrap()
}
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) enum Pick {
    Basin(usize),
    Epoch(usize),
}
#[derive(Clone, Copy, Debug, Eq, PartialEq, Hash)]
pub(crate) struct Ctrl {
    base: u8,
    basin: u8,
    epoch: usize,
    delta: bool,
    full: bool,
    tour: Option<u64>,
}
impl Default for Ctrl {
    fn default() -> Self {
        Self {
            base: 0,
            basin: 0,
            epoch: anchor(),
            delta: false,
            full: false,
            tour: None,
        }
    }
}
impl Ctrl {
    pub(crate) fn locate(&mut self, index: usize) {
        // The desk supplies the same configured place on every frame.
        // Keep the current tab while that configured place is unchanged.
        let base = if index < PLACES.len() { index as u8 } else { 0 };
        if self.base != base {
            self.base = base;
            self.basin = base;
        }
    }
    pub(crate) fn place(self) -> usize {
        usize::from(self.basin)
    }
    fn card(self, slot: usize) -> usize {
        // The last three Australian basins share a complete comparison page.
        let first = (self.place() / CARDS.len() * CARDS.len()).min(PLACES.len() - CARDS.len());
        first + slot
    }
    fn start(self) -> usize {
        if self.full {
            0
        } else {
            epochs().partition_point(|r| r.day < day(2019))
        }
    }
    fn range(self) -> (i32, i32) {
        (day(if self.full { 2002 } else { 2019 }), day(2027))
    }
    fn resolved(mut self, t: u64) -> Self {
        if let Some(started) = self.tour {
            let start = self.start();
            let len = epochs().len() - start;
            self.epoch = start
                + (self.epoch - start + (t.saturating_sub(started) / 18 % len as u64) as usize)
                    % len;
        }
        self
    }
    fn report(self, k: usize) -> &'static Epoch {
        &archive(k).epochs[self.epoch]
    }
    pub(super) fn set(&mut self, p: Pick, t: u64) {
        *self = self.resolved(t);
        self.tour = None;
        match p {
            Pick::Basin(k) => self.basin = k.min(PLACES.len() - 1) as u8,
            Pick::Epoch(i) => self.epoch = i.clamp(self.start(), epochs().len() - 1),
        }
    }
    pub(super) fn action(&mut self, op: WidgetOp, t: u64) {
        let c = self.resolved(t);
        match op {
            WidgetOp::Tab(d) => self.set(
                Pick::Basin(
                    (i32::from(c.basin) + i32::from(d)).rem_euclid(PLACES.len() as i32) as usize,
                ),
                t,
            ),
            WidgetOp::Item(d) => self.set(Pick::Epoch(c.epoch.saturating_add_signed(d.into())), t),
            WidgetOp::Zoom(d) => {
                let mut i = c.epoch;
                while let Some(next) = i
                    .checked_add_signed(d.signum().into())
                    .filter(|&j| j != i && j >= c.start() && j < epochs().len())
                {
                    i = next;
                    if derived(&archive(c.place()).epochs[i]).is_some() {
                        self.set(Pick::Epoch(i), t);
                        break;
                    }
                }
            }
            WidgetOp::View => self.delta = !self.delta,
            WidgetOp::Verb => {
                *self = c;
                self.tour = None;
                self.full = !c.full;
                if self.epoch < self.start() {
                    self.epoch = anchor();
                }
            }
            WidgetOp::Tour => {
                *self = c;
                self.tour = self.tour.is_none().then_some(t);
            }
            _ => {}
        }
    }
}
fn derived(e: &Epoch) -> Option<f32> {
    Some(e.stat[0]?.v - e.stat[1]?.v)
}
fn scale(delta: bool) -> f32 {
    if delta { 14. } else { 60. }
}
fn panel(f: &mut PixelFb, l: f32, t: f32, r: f32, b: f32, ink: Ink, a: f32) {
    let q = [(l + 0.015, t), (r, t), (r - 0.015, b), (l, b)];
    quad(f, q, ink, a);
    line(f, q[0], q[1], ink, (a + 0.10).min(1.));
    line(f, q[2], q[3], ink, (a + 0.10).min(1.));
}
fn coords(c: Ctrl, day: i32, v: f32) -> P {
    let (lo, hi) = c.range();
    (
        XL + (XR - XL) * (day - lo) as f32 / (hi - lo) as f32,
        (YT + YB) * 0.5 - v / scale(c.delta) * (YB - YT) * 0.5,
    )
}
fn stages(cam: OrbitCamera) -> [Stage; 3] {
    CARDS.map(|l| {
        Stage::fit(
            0.37 + cam.yaw_off * 0.62,
            (0.65 + cam.pitch_off * 0.42).clamp(0.32, 0.98),
            stage25d::Box3D::new(-0.52, 0.52, -0.42, 0.42, -0.52, 0.52),
            [l + 0.019, 0.126, l + 0.209, 0.359],
        )
    })
}
fn mean(e: &Epoch, delta: bool) -> Option<f32> {
    if delta {
        derived(e)
    } else {
        e.stat[0].map(|s| s.v)
    }
}
fn plinth(b: &Basin, s: Stage) -> Vec<P> {
    b.vertices.iter().map(|&(x, y)| s.at(x, 0., -y)).collect()
}
fn solid(f: &mut PixelFb, b: &Basin, pts: &[P], shift: f32, i: Ink, alpha: f32) {
    for face in &b.faces {
        let p = face.map(|j| {
            let (x, y) = pts[j];
            px(f, (x, y + shift))
        });
        f.fill_tri_over(p[0], p[1], p[2], i, alpha);
    }
}
fn contour(f: &mut PixelFb, pts: &[P], shift: f32, i: Ink, alpha: f32) {
    for j in 0..pts.len() {
        let (x, y) = pts[j];
        let (u, v) = pts[(j + 1) % pts.len()];
        line(f, (x, y + shift), (u, v + shift), i, alpha);
    }
}
fn card(f: &mut PixelFb, c: Ctrl, slot: usize, s: Stage) {
    let l = CARDS[slot];
    let k = c.card(slot);
    let i = inks();
    panel(f, l, 0.053, l + CW, 0.365, i.grid, 0.77);
    quad(
        f,
        [
            (l, 0.365),
            (l + CW - 0.015, 0.365),
            (l + CW - 0.026, 0.383),
            (l + 0.012, 0.383),
        ],
        i.blue,
        0.45,
    );
    let at = |x, z| s.at(x, 0., z);
    let bed = [
        at(-0.52, -0.52),
        at(0.52, -0.52),
        at(0.52, 0.52),
        at(-0.52, 0.52),
    ];
    quad(f, bed, i.bed, 0.91);
    for j in 0..=6 {
        let u = j as f32 / 6. - 0.5;
        line(f, at(u, -0.5), at(u, 0.5), i.blue, 0.39);
        line(f, at(-0.5, u), at(0.5, u), i.blue, 0.25);
    }
    let b = archive(k);
    let p = plinth(b, s);
    solid(f, b, &p, 0., i.blue, 0.31);
    contour(f, &p, 0., i.blue, 0.49);
}
fn whiskers(f: &mut PixelFb, l: f32, e: &Epoch) {
    let y = |v: f32| 0.252 - 0.092 * v / scale(false);
    line(f, (l + 0.192, y(0.)), (l + 0.235, y(0.)), inks().dim, 0.85);
    for (j, v) in e.stat.iter().enumerate() {
        let Some(v) = v else { continue };
        let x = l + 0.202 + j as f32 * 0.018;
        let ink = [inks().cool, inks().violet][j];
        line(f, (x, y(0.)), (x, y(v.v)), ink, 0.58);
        line(f, (x, y(v.v - v.e)), (x, y(v.v + v.e)), ink, 1.);
        for a in [v.v - v.e, v.v + v.e] {
            line(f, (x - 0.005, y(a)), (x + 0.005, y(a)), ink, 0.98);
        }
    }
}
fn relief(f: &mut PixelFb, c: Ctrl, slot: usize, s: Stage) {
    let l = CARDS[slot];
    let k = c.card(slot);
    if c.place() == k {
        panel(f, l, 0.053, l + CW, 0.365, inks().cool, 0.14);
    }
    let report = c.report(k);
    if !c.delta {
        whiskers(f, l, report);
    }
    let Some(v) = mean(report, c.delta) else {
        return;
    };
    let b = archive(k);
    let pts = plinth(b, s);
    let z = s.at(0., 0.42 * v / scale(c.delta), 0.).1 - s.at(0., 0., 0.).1;
    let ink = if v >= 0. { inks().cool } else { inks().warm };
    for (j, &(x, y)) in pts.iter().enumerate() {
        let (u, w) = pts[(j + 1) % pts.len()];
        if (u > x) == (z < 0.) {
            quad(f, [(x, y), (u, w), (u, w + z), (x, y + z)], ink, 0.45);
        }
    }
    solid(f, b, &pts, z, ink, 0.69);
    contour(f, &pts, z, ink, 0.94);
    contour(f, &pts, 0., inks().text, 0.54);
}
fn mission_gap() -> (i32, i32) {
    let edges = epochs()
        .windows(2)
        .max_by_key(|e| e[1].day - e[0].day)
        .unwrap();
    (edges[0].day, edges[1].day)
}
fn backdrop(f: &mut PixelFb, c: Ctrl, views: [Stage; 3]) {
    let pal = theme::pal();
    f.fill_bg(color_rgb(pal.night_bg));
    stage25d::draw_chamber_frame(f, color_rgb(pal.edge), color_rgb(pal.primary));
    for (k, s) in views.into_iter().enumerate() {
        card(f, c, k, s);
    }
    axes(f, c);
    history(f, c);
}
fn axes(f: &mut PixelFb, c: Ctrl) {
    panel(f, 0.035, 0.457, 0.975, 0.856, inks().wall, 0.97);
    let limit = scale(c.delta);
    let (start, _) = c.range();
    if c.full {
        let gap = mission_gap();
        let l = coords(c, gap.0, 0.).0;
        let r = coords(c, gap.1, 0.).0;
        quad(
            f,
            [(l, YT), (r, YT), (r, YB), (l, YB)],
            crate::holo::stage25d::scale_rgb(inks().warm, 0.59),
            0.22,
        );
    }
    for i in -2..=2 {
        let y = coords(c, start, limit * i as f32 / 2.).1;
        line(
            f,
            (XL, y),
            (XR, y),
            if i == 0 { inks().text } else { inks().blue },
            if i == 0 { 0.65 } else { 0.48 },
        );
    }
    let (y1, step) = if c.full { (2002, 5) } else { (2019, 2) };
    for y in (y1..=2027).step_by(step) {
        let x = coords(c, day(y), 0.).0;
        line(f, (x, YT), (x, YB), inks().blue, 0.50);
    }
}
fn history(f: &mut PixelFb, c: Ctrl) {
    let (start, end) = c.range();
    for e in archive(c.place())
        .epochs
        .iter()
        .filter(|e| (start..end).contains(&e.day))
    {
        if c.delta {
            if let Some(v) = derived(e) {
                let (x, y) = px(f, coords(c, e.day, v));
                f.pixel_blip(x, y, inks().primary, inks().primary, 1);
            }
        } else {
            for (i, stat) in e.stat.iter().enumerate() {
                let Some(s) = stat else { continue };
                let ink = [inks().cool, inks().violet][i];
                line(
                    f,
                    coords(c, e.day, s.v - s.e),
                    coords(c, e.day, s.v + s.e),
                    ink,
                    0.52,
                );
                let (x, y) = px(f, coords(c, e.day, s.v));
                f.pixel_blip(x, y, ink, ink, 1);
            }
        }
    }
}
fn render_native(f: &mut PixelFb, c: Ctrl, views: [Stage; 3], moving: bool) {
    let key = BackdropKey {
        tag: TAG,
        w: f.w as u16,
        h: f.h as u16,
        pal_hash: display::palette_hash(),
        params: crate::holo::sig_hash(&[
            views[0].key(),
            c.basin as u64,
            c.delta as u64,
            c.full as u64,
        ]),
    };
    cache::get_or_render(f, key, moving, |f| backdrop(f, c, views));
    for (k, s) in views.into_iter().enumerate() {
        relief(f, c, k, s);
    }
    let e = c.report(c.place());
    let x = coords(c, e.day, 0.).0;
    quad(
        f,
        [
            (x - 0.003, YT),
            (x + 0.003, YT),
            (x + 0.003, YB),
            (x - 0.003, YB),
        ],
        inks().text,
        0.13,
    );
    line(f, (x, YT), (x, YB), inks().text, 0.78);
    let mark = |f: &mut PixelFb, v: f32, i: Ink| {
        let (x, y) = px(f, coords(c, e.day, v));
        f.ring_aa(x, y, 5.8, i, 1.0, 3.1, 0.96, true);
        f.pixel_blip(x, y, i, inks().text, 2);
    };
    if c.delta {
        if let Some(v) = derived(e) {
            mark(f, v, inks().primary);
        }
    } else {
        for (s, i) in e.stat.into_iter().zip([inks().cool, inks().violet]) {
            if let Some(s) = s {
                mark(f, s.v, i);
            }
        }
    }
}
fn state(st: &SceneState) -> Ctrl {
    Ctrl::read(st).resolved(st.tick)
}
fn labels(buf: &mut Buffer, r: Rect, c: Ctrl) {
    for (slot, l) in CARDS.into_iter().enumerate() {
        let k = c.card(slot);
        let value = mean(c.report(k), c.delta);
        let n = value.map_or_else(|| "N/A".to_string(), |v| format!("{v:+.2}"));
        let text = format!("{}  {n}", TITLES[k]);
        hint(
            buf,
            r,
            (l + 0.020, 0.087),
            &text,
            if k == c.place() {
                bold(MINT)
            } else {
                fg(MUTED)
            },
        );
    }
    legend(buf, r, c);
    axis_labels(buf, r, c);
}
fn legend(buf: &mut Buffer, r: Rect, c: Ctrl) {
    hint(
        buf,
        r,
        (0.098, 0.413),
        if c.delta {
            "PAIRED DIFFERENCE / GFZ - COST-G"
        } else {
            "GFZ RL06"
        },
        if c.delta {
            rgb(inks().primary)
        } else {
            rgb(inks().cool)
        },
    );
    if !c.delta {
        hint(buf, r, (0.230, 0.413), "COST-G RL02", rgb(inks().violet));
        hint(
            buf,
            r,
            (0.609, 0.413),
            "WHISKERS / PUBLISHED 1 SIGMA",
            fg(MUTED),
        );
    } else {
        hint(buf, r, (0.626, 0.413), "EXACT MATCHES ONLY", fg(MUTED));
    }
}
fn axis_labels(buf: &mut Buffer, r: Rect, c: Ctrl) {
    for i in -2..=2 {
        let v = scale(c.delta) * i as f32 / 2.;
        let y = coords(c, c.range().0, v).1;
        hint(buf, r, (0.044, y), &format!("{v:.0}"), fg(MUTED));
    }
    let (y1, n) = if c.full { (2002, 5) } else { (2019, 2) };
    for yr in (y1..=2027).step_by(n) {
        let x = coords(c, day(yr), 0.).0;
        hint(buf, r, (x - 0.02, 0.883), &yr.to_string(), fg(MUTED));
    }
    hint(
        buf,
        r,
        (0.098, 0.953),
        if c.full {
            "2002-2026 / SHADED = 2017-18 MISSION GAP"
        } else {
            "2019-2026 / GRACE-FO"
        },
        fg(MUTED),
    );
    hint(
        buf,
        r,
        (0.625, 0.953),
        "OUTLINES NOT TO COMMON SCALE",
        fg(MUTED),
    );
}
fn readout(c: Ctrl) -> String {
    let e = c.report(c.place());
    if c.delta {
        return derived(e).map_or_else(
            || " GFZ - COST-G  NO DATE MATCH".into(),
            |v| format!(" GFZ - COST-G  {v:+.2} cm  /  NO COMBINED UNCERTAINTY"),
        );
    }
    let part = |i: usize| {
        e.stat[i].map_or_else(
            || "NO SAMPLE".to_string(),
            |s| format!("{:+.2} +/- {:.2} cm", s.v, s.e),
        )
    };
    format!(" GFZ {}  /  COST-G {}", part(0), part(1))
}
fn compact(buf: &mut Buffer, r: Rect, c: Ctrl) {
    let e = c.report(c.place());
    let other = |slot: usize| {
        let k = c.card(slot);
        let value =
            mean(c.report(k), c.delta).map_or_else(|| "N/A".into(), |v| format!("{v:+.2} cm"));
        format!("{} {value}", TITLES[k])
    };
    let rows = display::readout(
        buf,
        r,
        &[
            &format!(
                "{} {}  {}/{}",
                TITLES[c.place()],
                e.date,
                c.place() + 1,
                PLACES.len()
            ),
            readout(c).trim(),
            &other(0),
            &other(1),
            &other(2),
            "cm EQUIVALENT WATER",
            "BASE 2002-04 TO 2020-03",
        ],
    );
    let data = &archive(c.place()).epochs[c.start()..];
    let (lo, hi) = c.range();
    let name = if c.delta { "GFZ - COST-G" } else { "GFZ" };
    display::scatter(
        buf,
        rows,
        &format!("{name} cm / {}-2026", if c.full { 2002 } else { 2019 }),
        data.len(),
        c.epoch - c.start(),
        |i| (data[i].day - lo) as f32 / (hi - lo) as f32,
        |i| mean(&data[i], c.delta),
    );
}
pub(super) fn render(buf: &mut Buffer, r: Rect, st: &SceneState) {
    let c = state(st);
    let Some(plot) = Ctrl::canvas(r, st) else {
        return compact(buf, r, c);
    };
    let a = plot.area;
    let views = stages(st.camera);
    display::present(buf, a, TAG, (c, views[0].key()), |f| {
        render_native(f, c, views, st.camera.moving())
    });
    if let Some(r) = plot.summary {
        return compact(buf, r, c);
    }
    display::header(
        buf,
        r,
        "GFZ GRAVIS   /   GRACE + GRACE-FO   /   TERRESTRIAL WATER STORAGE",
        &format!(
            "{}   /   {}   /   {}   /   {}   /   {}/{}",
            PLACES[c.place()].name.to_ascii_uppercase(),
            c.report(c.place()).date,
            if c.delta {
                "PAIRED DIFFERENCE"
            } else {
                "GFZ ANOMALY"
            },
            display::mode(c.tour),
            c.place() + 1,
            PLACES.len()
        ),
        readout(c).trim(),
    );
    labels(buf, a, c);
    display::footer(
        buf,
        r,
        "cm WATER EQUIVALENT VS APR 2002-MAR 2020   /   POSITIVE RAISED   /   NEGATIVE LOWERED",
    );
}
fn pick_norm((x, y): P, c: Ctrl) -> Option<Pick> {
    if (0.053..0.385).contains(&y) {
        return CARDS
            .iter()
            .position(|l| (*l..*l + CW).contains(&x))
            .map(|slot| Pick::Basin(c.card(slot)));
    }
    if !(XL..=XR).contains(&x) || !(YT..=0.901).contains(&y) {
        return None;
    }
    let (lo, hi) = c.range();
    let d = lo as f32 + (hi - lo) as f32 * (x - XL) / (XR - XL);
    let sub = &epochs()[c.start()..];
    let i = sub.iter().enumerate().min_by(|(_, a), (_, b)| {
        (a.day as f32 - d)
            .abs()
            .total_cmp(&(b.day as f32 - d).abs())
    })?;
    ((i.1.day as f32 - d).abs() <= 28.).then(|| Pick::Epoch(c.start() + i.0))
}
pub(super) fn pick(hit: display::Hit, st: &SceneState) -> Option<Pick> {
    pick_norm(hit.point, state(st))
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn dates_and_measurements_are_not_filled() {
        let c = Ctrl::default();
        let a = c.report(0);
        assert_eq!(a.date, "2024-10-16");
        assert!((derived(a).unwrap() - 1.488318).abs() < 1e-4);
        assert_eq!(epochs().len(), 279);
        let mut c = c;
        c.set(Pick::Epoch(epochs().len() - 1), 0);
        assert_eq!(c.report(0).date, "2026-10-16");
        assert!(derived(c.report(0)).is_none());
        assert!(c.report(0).stat[1].is_none());
        for index in 0..PLACES.len() {
            let b = archive(index);
            assert_eq!(b.vertices.len(), b.faces.len() + 2);
            assert_eq!(b.epochs.iter().filter(|e| e.stat[0].is_some()).count(), 262);
            assert_eq!(b.epochs.iter().filter(|e| e.stat[1].is_some()).count(), 261);
            assert_eq!(b.epochs.iter().filter_map(derived).count(), 244);
            for e in &b.epochs {
                for s in e.stat.iter().flatten() {
                    assert!(s.v.abs() + s.e <= scale(false));
                }
                assert!(derived(e).is_none_or(|v| v.abs() <= scale(true)));
            }
        }
    }
    #[test]
    fn location_and_control_changes_keep_date_and_update_map_picks() {
        let mut c = Ctrl::default();
        let nile = PLACES.iter().position(|p| p.id == "nile").unwrap();
        c.locate(nile);
        assert_eq!(c.place(), nile);
        assert!((derived(c.report(c.place())).unwrap() + 4.137096).abs() < 1e-4);
        c.action(WidgetOp::Tab(1), 0);
        c.locate(nile);
        assert_eq!(PLACES[c.place()].id, "congo");
        c.action(WidgetOp::Item(-1), 0);
        let previous = c.report(c.place()).date;
        c.locate(PLACES.len() - 1);
        assert_eq!(PLACES[c.place()].id, "fitzroy");
        assert_eq!(c.report(c.place()).date, previous);
        c.action(WidgetOp::Tab(1), 0);
        assert_eq!(c.place(), 0);
        c.action(WidgetOp::Tab(-1), 0);
        assert_eq!(c.place(), PLACES.len() - 1);
        c.locate(usize::MAX);
        assert_eq!(c.place(), 0);
        assert_eq!(PLACES.len(), 100);
        for index in 0..PLACES.len() {
            c.locate(index);
            let cards = [c.card(0), c.card(1), c.card(2)];
            assert!(cards.contains(&index));
            for (x, id) in CARDS.into_iter().zip(cards) {
                assert!(id < PLACES.len());
                assert_eq!(pick_norm((x + CW / 2., 0.2), c), Some(Pick::Basin(id)));
            }
        }
    }
    #[test]
    fn mission_gap_has_no_click_target_and_tour_can_lock() {
        let mut c = Ctrl::default();
        c.action(WidgetOp::Verb, 0);
        assert!(c.full);
        let (before, after) = mission_gap();
        assert_eq!(after - before, 370);
        let mut gap = c;
        gap.epoch = epochs().len() - 1;
        assert!(derived(gap.report(0)).is_none());
        gap.action(WidgetOp::Zoom(-1), 0);
        assert!(derived(gap.report(0)).is_some());
        let x = coords(c, day(2017) + 300, 0.).0;
        assert_eq!(pick_norm((x, 0.65), c), None);
        c.action(WidgetOp::Tour, 9);
        let expected = c.resolved(35).epoch;
        assert_ne!(expected, c.epoch);
        c.action(WidgetOp::Tour, 35);
        assert_eq!(c.resolved(800).epoch, expected);
    }
}
