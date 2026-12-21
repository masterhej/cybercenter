//! Monthly Port of Los Angeles throughput by direction and load status.
use crate::{
    holo::{
        cache::{self, BackdropKey},
        color_rgb,
        fb::PixelFb,
        stage25d::{self, Box3D, StageBox25},
    },
    input::OrbitCamera,
    keymap::WidgetOp,
    scenes::SceneState,
    theme::{self, AMBER, BAR, CORAL, MINT, MUTED, TEAL, bold, fg, row, write},
};
use ratatui::{buffer::Buffer, layout::Rect};
use std::sync::OnceLock;

use super::display::{self, MONTHS, Pane, fill, inks, label, line, px, quad};
pub(super) const BANDS: (u16, u16) = (3, 1);
pub(super) const KEYS: crate::keymap::WidgetKeys =
    super::keys("Lane", "Month", "Change", "Oct 2024", Some("Year"));
pub(super) const SOURCES: &[&str] = &[
    "PORT OF LOS ANGELES / CALENDAR MONTHS 2019-2025",
    URL,
    "Twenty-foot equivalent units by direction and load status. Net change uses the sum of the four reported lanes.",
];

impl Ctrl {
    pub(super) fn is_3d(self) -> bool {
        true
    }
}

const URL: &str = "https://portoflosangeles.org/business/statistics/container-statistics";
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
type Archive = [[Record; 12]; YEARS];
type P = (f32, f32);
type Ink = [u8; 3];
const LIMIT: Amount = 55_000_000;
const DELTA_LIMIT: Amount = 28_000_000;

fn cents(raw: &str) -> Amount {
    let (units, part) = raw.split_once('.').expect("two decimal places");
    assert_eq!(part.len(), 2);
    assert!(units.bytes().all(|b| b.is_ascii_digit()) && part.bytes().all(|b| b.is_ascii_digit()));
    units.parse::<Amount>().unwrap() * 100 + part.parse::<Amount>().unwrap()
}
fn data() -> &'static Archive {
    static DATA: OnceLock<Archive> = OnceLock::new();
    DATA.get_or_init(|| {
        let mut out = [[Record::default(); 12]; YEARS];
        let csv = archive_text!("port_flow/portla-flow.csv");
        let mut n = 0;
        for (i, line) in csv.lines().skip(1).enumerate() {
            let mut fields = line.split(',');
            let (year, month) = (FIRST + i / 12, i % 12 + 1);
            assert_eq!(fields.next(), Some(format!("{year}-{month:02}").as_str()));
            out[i / 12][i % 12].lanes = std::array::from_fn(|_| cents(fields.next().unwrap()));
            out[i / 12][i % 12].flagged = match fields.next() {
                Some("1") => true,
                Some("0") => false,
                _ => panic!("invalid archive flag"),
            };
            assert!(fields.next().is_none());
            n += 1;
        }
        assert_eq!(n, 12 * YEARS);
        out
    })
}
impl Ctrl {
    fn records(self) -> [Record; 2] {
        [
            data()[self.year - 1][self.month],
            data()[self.year][self.month],
        ]
    }
    fn totals(self) -> [Amount; 2] {
        self.records().map(|r| r.lanes.into_iter().sum())
    }
    fn amounts(self, lane: usize) -> [Amount; 2] {
        self.records().map(|r| r.lanes[lane])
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
    Month(usize),
    Year(usize),
}
#[derive(Clone, Copy, Debug, Eq, PartialEq, Hash)]
pub(crate) struct Ctrl {
    lane: usize,
    month: usize,
    year: usize,
    delta: bool,
    tour: Option<u64>,
}
impl Default for Ctrl {
    fn default() -> Self {
        Self {
            lane: 3,
            month: ANCHOR,
            year: 5,
            delta: false,
            tour: None,
        }
    }
}
impl Ctrl {
    fn resolved(self, tick: u64) -> Self {
        self.tour.map_or(self, |t| Self {
            month: (self.month + ((tick.saturating_sub(t) / 29) % 12) as usize) % 12,
            ..self
        })
    }
    pub(super) fn set(&mut self, p: Pick, tick: u64) {
        *self = self.resolved(tick);
        self.tour = None;
        match p {
            Pick::Lane(i) => self.lane = i.min(3),
            Pick::Month(m) => self.month = m.min(11),
            Pick::Year(i) => self.year = i.clamp(1, YEARS - 1),
        }
    }
    pub(super) fn action(&mut self, op: WidgetOp, tick: u64) {
        let c = self.resolved(tick);
        match op {
            WidgetOp::Tab(d) => {
                self.set(Pick::Lane((c.lane as i8 + d).rem_euclid(4) as usize), tick)
            }
            WidgetOp::Item(d) => {
                self.set(Pick::Month(c.month.saturating_add_signed(d.into())), tick)
            }
            WidgetOp::Verb => {
                self.set(Pick::Month(ANCHOR), tick);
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
const STRIDE: f32 = (RACK.3 - RACK.1) / 4.;
fn y(lane: usize) -> f32 {
    RACK.1 + (lane as f32 + 0.5) * STRIDE
}
fn month_u(m: usize) -> f32 {
    (m as f32 + 0.5) / 12.
}
fn norm_v(n: Amount, delta: bool) -> f32 {
    if delta {
        0.5 + 0.5 * n as f32 / DELTA_LIMIT as f32
    } else {
        n as f32 / LIMIT as f32
    }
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

// A paired stack per lane. The camera fits all eight prisms at the
// fixed 550k limit so switching months never changes the visual scale.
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
fn stacks(c: Ctrl, s: &StageBox25) -> [Stack; 8] {
    let mut result = std::array::from_fn(|i| {
        let lane = i / 2;
        let (x, z) = (lane as f32 - 1.5, i as f32 % 2. - 0.5);
        let h = 1.92 * norm_v(c.amounts(lane)[i % 2], false);
        Stack {
            lane,
            old: i % 2 == 0,
            b: Box3D::new(x - 0.39, x + 0.39, 0., h, z - 0.34, z + 0.34),
            depth: s.pt((x, 0., z)).1,
        }
    });
    result.sort_by(|a, b| a.depth.total_cmp(&b.depth));
    result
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
            let h = 1.92 * j as f32 / 5.5;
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
fn backdrop(f: &mut PixelFb, stage: &StageBox25) {
    let p = theme::pal();
    f.fill_bg(color_rgb(p.night_bg));
    stage25d::draw_chamber_frame(f, color_rgb(p.edge), color_rgb(p.primary));
    stage25d::draw_floor_grid(f, stage, (-2., 2.), (-1., 1.), 0., 8, 4, inks().blue, 0.53);
    fill(f, RACK, inks().bed, 0.92);
    fill(f, HISTORY, inks().bed, 0.92);
    for i in 0..=12 {
        let u = i as f32 / 12.;
        line(f, HISTORY.pt(u, 0.), HISTORY.pt(u, 1.), inks().blue, 0.23);
    }
    for i in 1..4 {
        let u = i as f32 / 4.;
        line(f, HISTORY.pt(0., u), HISTORY.pt(1., u), inks().blue, 0.15);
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
fn bars(f: &mut PixelFb, c: Ctrl) {
    let zero = TRACK.pt(norm_v(0, c.delta), 0.).0;
    line(f, (zero, RACK.1), (zero, RACK.3), inks().text, 0.45);
    for i in 0..4 {
        let y = y(i);
        if c.lane == i {
            let p = Pane(RACK.0, y - STRIDE * 0.49, RACK.2, y + STRIDE * 0.49);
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
                TRACK.pt(norm_v(n, true), 0.).0,
                y,
                if n < 0 { inks().alert } else { inks().cool },
                0.93,
            );
        } else {
            for (n, y, ink) in [
                (vals[0], y - 0.014, inks().warm),
                (vals[1], y + 0.019, inks().cool),
            ] {
                bar(f, zero, TRACK.pt(norm_v(n, false), 0.).0, y, ink, 0.93);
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
    let u = c.month as f32 / 12.;
    let p = HISTORY.pt(u, 0.);
    let q = HISTORY.pt(u + 1. / 12., 1.);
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
    let plot = |m, n| HISTORY.pt(month_u(m), 1. - norm_v(n, c.delta));
    let mut prev: Option<(P, Amount)> = None;
    for m in 0..12 {
        let a = Ctrl { month: m, ..c }.amounts(c.lane);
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
        if m == c.month {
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
            params: crate::holo::sig_hash(&[angles.0.to_bits().into(), angles.1.to_bits().into()]),
        },
        cam.moving(),
        |f| backdrop(f, &stage),
    );
    yard(f, c, &stage);
    bars(f, c);
    history(f, c);
}
fn info(c: Ctrl) -> String {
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
        format!(
            "{:.1}% OF {} EXPORTS EMPTY",
            ratio(year[3], out) * 100.,
            c.year()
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
    label(buf, a, (0.060, 0.581), "TIERS EVERY 100k TEU", fg(MUTED));
    if c.delta {
        label(buf, a, (0.331, 0.058), "NET CHANGE / TEU", bold(TEAL));
        for (u, t) in [(0., "-280k"), (0.5, "0"), (1., "+280k")] {
            label(buf, a, (TRACK.pt(u, 0.).0 - 0.013, 0.129), t, fg(MUTED));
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
        label(buf, a, (TRACK.2 - 0.049, 0.129), "550k", fg(MUTED));
    }
}
fn labels(buf: &mut Buffer, a: Rect, c: Ctrl) {
    scale_labels(buf, a, c);
    for (i, name) in RACK_LABELS.into_iter().enumerate() {
        let at = y(i);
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
            let text = format!("{:.1}/{:.1}", ratio(q, 100_000), ratio(r, 100_000));
            label(buf, a, (0.814, at - 0.017), &text, tone);
        }
    }
    if !c.delta {
        label(
            buf,
            a,
            (0.811, 0.128),
            &format!("{}/{} kTEU", c.year() % 100 - 1, c.year() % 100),
            fg(MUTED),
        );
    }
    history_labels(buf, a, c);
}
fn history_labels(buf: &mut Buffer, a: Rect, c: Ctrl) {
    let name = format!(
        "{} / MONTHLY {}",
        LANES[c.lane],
        if c.delta { "CHANGE" } else { "VOLUME" }
    );
    label(buf, a, (0.080, 0.676), &name, bold(TEAL));
    if a.width >= 105 {
        label(buf, a, (0.597, 0.676), &info(c), fg(MUTED));
    }
    label(
        buf,
        a,
        (0.019, 0.743),
        if c.delta { "+280k" } else { "550k" },
        fg(MUTED),
    );
    label(
        buf,
        a,
        (0.019, 0.870),
        if c.delta { "-280k" } else { "0" },
        fg(MUTED),
    );
    for (m, s) in MONTHS.into_iter().enumerate() {
        label(
            buf,
            a,
            (HISTORY.pt(month_u(m), 1.).0 - 0.013, 0.920),
            s,
            if m == c.month { bold(MINT) } else { fg(MUTED) },
        );
    }
}
fn state(st: &SceneState) -> Ctrl {
    Ctrl::read(st).resolved(st.tick)
}
fn compact(buf: &mut Buffer, r: Rect, c: Ctrl) {
    let amounts = c.amounts(c.lane);
    let old = c.year() - 1;
    let new = c.year();
    let notice = if c.flagged() {
        "* CHECK SOURCE TOTALS"
    } else {
        "PORT OF LOS ANGELES"
    };
    let area = display::readout(
        buf,
        r,
        &[
            &format!("{} / {}", MONTHS[c.month], LANES[c.lane]),
            &format!("{new} {} TEU", receipt(amounts[1], false)),
            &format!("{old} {} TEU", receipt(amounts[0], false)),
            &format!("YOY {} TEU", receipt(spread(amounts), true)),
            notice,
            &info(c),
            &format!("ALL LANES {} TEU", receipt(c.totals()[1], false)),
        ],
    );
    let label = if c.delta {
        "CHANGE / TEU"
    } else {
        "VOLUME / TEU"
    };
    display::categories(
        buf,
        area,
        &format!("{label}  JAN-DEC {new}"),
        &MONTHS,
        c.month,
        |month| {
            let v = Ctrl { month, ..c }.amounts(c.lane);
            Some(if c.delta { spread(v) } else { v[1] } as f32 / 100.)
        },
    );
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
        " PORT OF LOS ANGELES   /   MONTHLY CONTAINERS   /   2019-2025",
        bold(TEAL),
    );
    write(
        buf,
        row(r, 1),
        &format!(
            " {} {}   /   {}   /   {}   /   ALL LANES {} TEU",
            MONTHS[c.month],
            c.year(),
            LANES[c.lane],
            if c.tour.is_some() { "TOUR" } else { "LOCK" },
            receipt(c.totals()[1], false)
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
    let note = if c.flagged() {
        " * PUBLISHED TOTALS DISAGREE OR ARE MALFORMED / ALL LANES USES THE FOUR LANE SUM"
    } else {
        " TEU = TWENTY-FOOT EQUIVALENT UNIT   /   SAME MONTH, PRIOR YEAR   /   PORT OF LA"
    };
    write(
        buf,
        row(r, r.height - 1),
        note,
        if c.flagged() { bold(AMBER) } else { fg(MUTED) },
    );
}
fn pick_norm(p: P) -> Option<Pick> {
    if let Some((_, v)) = RACK.hit(p) {
        return Some(Pick::Lane(((v * 4.) as usize).min(3)));
    }
    if let Some((u, _)) = Pane(HISTORY.0, HISTORY.1, HISTORY.2, 0.973).hit(p) {
        return Some(Pick::Month(((u * 12.) as usize).min(11)));
    }
    None
}
pub(super) fn pick(hit: display::Hit, st: &SceneState) -> Option<Pick> {
    let pos = hit.point;
    if let Some(hit) = pick_norm(pos) {
        return Some(hit);
    }
    YARD.hit(pos)?;
    let (w, h) = display::pixels(hit.area);
    let s = stage(pose(st.camera), w, h);
    let px = (pos.0 * w as f32, pos.1 * h as f32);
    stacks(state(st), &s)
        .into_iter()
        .rev()
        .map(|t| (t.lane, t.distance(&s, px)))
        .min_by(|a, b| a.1.total_cmp(&b.1))
        .filter(|(_, d)| *d <= s.cam.scale * 0.45 + 0.6 * (h as f32 / hit.area.height as f32))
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
                    data()[5][9].lanes[3],
                    data()[5][9].lanes[2] + data()[5][9].lanes[3]
                ) * 100.
            ),
            "72.22"
        );
        assert_eq!(receipt(-1, true), "-0.01");
        assert_eq!(receipt(8_712_325, true), "+87,123.25");
        for year in 1..YEARS {
            for m in 0..12 {
                for k in 0..4 {
                    let a = Ctrl {
                        year,
                        month: m,
                        ..c
                    }
                    .amounts(k);
                    assert!(a.into_iter().all(|v| (0..=LIMIT).contains(&v)));
                    assert!(spread(a).abs() <= DELTA_LIMIT);
                }
            }
        }
    }
    #[test]
    fn every_pair_uses_consecutive_years_and_preserves_source_flags() {
        let mut c = Ctrl::default();
        assert_eq!(data().iter().flatten().filter(|r| r.flagged).count(), 5);
        c.action(WidgetOp::Zoom(1), 1);
        assert_eq!(c.year(), 2025);
        assert_eq!(c.totals()[1], 84_842_425);
        assert!(c.flagged());
        c.action(WidgetOp::Zoom(-9), 2);
        assert_eq!(c.year(), 2020);
        c.set(Pick::Month(6), 2);
        assert_eq!(c.totals()[1], 85_638_910);
        assert!(c.flagged());
    }
    #[test]
    fn controls_resolve_tour_and_choose_real_months() {
        let mut c = Ctrl::default();
        c.action(WidgetOp::Tour, 100);
        assert_eq!(c.resolved(129).month, 10);
        c.action(WidgetOp::Tour, 129);
        assert_eq!(c.resolved(400).month, 10);
        c.action(WidgetOp::View, 400);
        assert!(c.delta);
        let p = pick_norm((0.63, y(0))).unwrap();
        c.set(p, 400);
        assert_eq!(c.lane, 0);
        let h = pick_norm(HISTORY.pt(month_u(3), 0.50)).unwrap();
        c.set(h, 400);
        assert_eq!(c.month, 3);
        c.action(WidgetOp::Verb, 400);
        assert_eq!(c.month, 9);
    }
}
