//! EPICA Dome C: measured isotope profile and two modeled clocks.
use std::sync::OnceLock;

use super::display::{self, Pane, fill, inks, label, line, px};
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
pub(super) const BANDS: (u16, u16) = (3, 1);
pub(super) const KEYS: crate::keymap::WidgetKeys =
    super::keys("Depth", "20 bags", "Proxy", "Max gap", Some("Bag"));
pub(super) const SOURCES: &[&str] = &[
    "NOAA WDS PALEOCLIMATOLOGY / EPICA DOME C ARCHIVE",
    URL,
    "Reported isotope and local temperature estimates. Modeled EDC3 ice and air ages at the same sample bag.",
];

impl Ctrl {
    pub(super) fn is_3d(self) -> bool {
        true
    }
}

const URL: &str = "https://www.ncei.noaa.gov/access/paleo-search/study/6080";
const TAG: u16 = Ctrl::TAG;
type Pt = (f32, f32);
type Ink = [u8; 3];
const WINDOWS: [(usize, usize, &str); 3] = [
    (0, 5799, "FULL CORE"),
    (0, 1518, "UPPER 835 m"),
    (4436, 5799, "DEEP SECTION"),
];
const DEFAULT: usize = 1058;

#[derive(Clone, Copy)]
struct Sample {
    depth: f32,
    ice: f64,
    air: Option<f64>,
    dd: Option<f32>,
    temp: Option<f32>,
}
impl Sample {
    fn gap(self) -> Option<f32> {
        self.air.map(|a| (self.ice - a) as f32)
    }
}
fn samples() -> &'static [Sample] {
    static CORE: OnceLock<Vec<Sample>> = OnceLock::new();
    CORE.get_or_init(|| {
        archive_text!("ice_core/samples.csv")
            .lines()
            .skip(1)
            .map(|line| {
                let mut f = line.split(',').skip(1);
                Sample {
                    depth: f.next().unwrap().parse().unwrap(),
                    ice: f.next().unwrap().parse().unwrap(),
                    air: f.next().unwrap().parse().ok(),
                    dd: f.next().unwrap().parse().ok(),
                    temp: f.next().unwrap().parse().ok(),
                }
            })
            .collect()
    })
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Pick {
    Window(usize),
    Bag(usize),
}
#[derive(Clone, Copy, Debug, Eq, PartialEq, Hash)]
pub(crate) struct Ctrl {
    window: usize,
    bag: usize,
    delta_d: bool,
    tour: Option<u64>,
}
impl Default for Ctrl {
    fn default() -> Self {
        Self {
            window: 0,
            bag: DEFAULT,
            delta_d: false,
            tour: None,
        }
    }
}
impl Ctrl {
    fn bounds(self) -> (usize, usize) {
        let (l, r, _) = WINDOWS[self.window];
        (l, r)
    }
    fn resolved(self, tick: u64) -> Self {
        let Some(start) = self.tour else {
            return self;
        };
        let (lo, hi) = self.bounds();
        let len = hi - lo + 1;
        let step = ((tick.saturating_sub(start) / 2) % (len as u64)) as usize;
        Self {
            bag: lo + (self.bag - lo + step * 5) % len,
            ..self
        }
    }
    fn sample(self) -> Sample {
        samples()[self.bag]
    }
    fn closest_gap(self) -> usize {
        let (l, r) = self.bounds();
        (l..=r)
            .filter_map(|i| samples()[i].gap().map(|v| (i, v)))
            .max_by(|a, b| a.1.total_cmp(&b.1))
            .map_or(self.bag, |x| x.0)
    }
    pub(super) fn set(&mut self, pick: Pick, tick: u64) {
        *self = self.resolved(tick);
        self.tour = None;
        match pick {
            Pick::Window(i) => self.window = i.min(2),
            Pick::Bag(i) => self.bag = i,
        }
        let (lo, hi) = self.bounds();
        self.bag = self.bag.clamp(lo, hi);
    }
    pub(super) fn action(&mut self, op: WidgetOp, tick: u64) {
        let c = self.resolved(tick);
        match op {
            WidgetOp::Tab(i) => self.set(
                Pick::Window((c.window as i8 + i).rem_euclid(3) as usize),
                tick,
            ),
            WidgetOp::Item(i) => self.set(
                Pick::Bag(c.bag.saturating_add_signed(i as isize * 20)),
                tick,
            ),
            WidgetOp::Zoom(i) => self.set(Pick::Bag(c.bag.saturating_add_signed(i.into())), tick),
            WidgetOp::Verb => self.set(Pick::Bag(c.closest_gap()), tick),
            WidgetOp::View => self.delta_d = !self.delta_d,
            WidgetOp::Tour => {
                *self = c;
                self.tour = self.tour.is_none().then_some(tick);
            }
            _ => {}
        }
    }
    fn u(self, index: usize) -> f32 {
        let (l, r) = self.bounds();
        (index - l) as f32 / (r - l) as f32
    }
    fn bag_at(self, u: f32) -> usize {
        let (l, r) = self.bounds();
        l + (u.clamp(0., 1.) * (r - l) as f32).round() as usize
    }
}

fn dot(f: &mut PixelFb, p: Pt, r: f32, color: Ink, alpha: f32) {
    let (x, y) = px(f, p);
    f.ring_aa(x, y, r, color, 0.95, 2.65, alpha, false);
}
fn grid(f: &mut PixelFb, p: Pane, num: usize, lines: usize) {
    fill(f, p, inks().night, 0.91);
    for i in 0..=num {
        let u = i as f32 / num as f32;
        line(
            f,
            p.pt(u, 0.),
            p.pt(u, 1.),
            inks().cool,
            if i % 2 == 0 { 0.35 } else { 0.16 },
        );
    }
    for i in 0..=lines {
        let v = i as f32 / lines as f32;
        line(f, p.pt(0., v), p.pt(1., v), inks().cool, 0.21);
    }
}

const CORE: Pane = Pane(0.104, 0.214, 0.713, 0.401);
const PROXY: Pane = Pane(0.104, 0.553, 0.713, 0.676);
const GAP: Pane = Pane(0.104, 0.765, 0.713, 0.897);
const RAIL: Pane = Pane(0.743, 0.088, 0.963, 0.943);
const CHIPS: Pane = Pane(0.762, 0.864, 0.946, 0.935);
fn deviation(s: Sample, dd: bool) -> Option<f32> {
    if dd {
        s.dd.map(|v| (v + 455.) / 100.)
    } else {
        s.temp.map(|v| (v + 11.) / 17.)
    }
}
fn ice_rgb(q: f32, palette: [Ink; 4]) -> Ink {
    let t = q.clamp(0., 1.) * 3.;
    let i = (t as usize).min(2);
    stage25d::lerp_rgb(palette[i], palette[i + 1], t - i as f32)
}

// Orthographic cylinder with the same ray/surface intersection for the
// texture lookup and the mouse. Back-facing rings are dimmed. The straight
// depth axis under the cylinder stays registered to both plots.
#[derive(Clone, Copy)]
struct Core {
    front: f32,
    len: f32,
    sin: f32,
    cos: f32,
    key: u64,
}
const RADIUS: f32 = 0.051;
const Y_SCALE: f32 = 1.44;
impl Core {
    fn new(cam: OrbitCamera) -> Self {
        let (yaw, pitch) = display::angles(-0.42 + cam.yaw_off * 0.7, 0.63 + cam.pitch_off * 0.46);
        let (sin, cos) = ((pitch - 0.63) * 0.145_f32).sin_cos();
        Self {
            front: yaw.sin() * RADIUS,
            len: 0.72 + 0.28 * yaw.cos(),
            sin,
            cos,
            key: crate::holo::sig_hash(&[yaw.to_bits().into(), pitch.to_bits().into()]),
        }
    }
    fn point(self, u: f32, angle: f32) -> Pt {
        let (v, z) = angle.sin_cos();
        let t = (u - 0.5) * self.len - z * self.front;
        let x = t * self.cos - v * RADIUS * self.sin;
        let y = t * self.sin + v * RADIUS * self.cos;
        let (cx, cy) = CORE.pt(0.5, 0.5);
        (cx + x * (CORE.2 - CORE.0), cy + y * Y_SCALE)
    }
    fn hit(self, p: Pt) -> Option<(f32, f32, f32, bool)> {
        let (cx, cy) = CORE.pt(0.5, 0.5);
        let (x, y) = ((p.0 - cx) / (CORE.2 - CORE.0), (p.1 - cy) / Y_SCALE);
        let t = x * self.cos + y * self.sin;
        let v = (-x * self.sin + y * self.cos) / RADIUS;
        if v.abs() > 1. {
            return None;
        }
        let z = (1. - v * v).sqrt();
        let u = (t + z * self.front) / self.len + 0.5;
        let back = (t - z * self.front) / self.len + 0.5;
        if u.min(back) > 1. || u.max(back) < 0. {
            return None;
        }
        Some((u.clamp(0., 1.), v, z, !(0.0..=1.).contains(&u)))
    }
    fn ring(self, f: &mut PixelFb, u: f32, ink: Ink) {
        let mut previous = self.point(u, 0.);
        for i in 1..=60 {
            let a = i as f32 * std::f32::consts::TAU / 60.;
            let p = self.point(u, a);
            line(f, previous, p, ink, if a.cos() < 0. { 0.29 } else { 0.97 });
            previous = p;
        }
    }
}
fn core(f: &mut PixelFb, c: Ctrl, view: Core) {
    let k = inks();
    let palette = [k.ocean, k.blue, k.primary, k.warm];
    let samples = samples();
    let [l, t, r, b] = Pane(0.065, 0.173, 0.752, 0.433).bounds(f);
    let (w, h) = (f.w as f32, f.h as f32);
    for y in t..b {
        for x in l..r {
            let p = ((x as f32 + 0.5) / w, (y as f32 + 0.5) / h);
            let Some((u, v, z, cap)) = view.hit(p) else {
                continue;
            };
            let sample = samples[c.bag_at(u)];
            let ink = deviation(sample, c.delta_d).map_or(k.grid, |q| ice_rgb(q, palette));
            let light = if cap {
                0.48 + 0.28 * z
            } else {
                0.24 + 0.61 * z + 0.34 * (1. - (v + 0.57).abs() * 5.).max(0.)
            };
            let color = stage25d::scale_rgb(ink, light);
            f.set_px(x, y, color[0], color[1], color[2], 255);
        }
    }
    for u in [0., 1.] {
        view.ring(f, u, k.cool);
    }
    for i in 0..=4 {
        let u = i as f32 / 4.;
        line(f, CORE.pt(u, 1.08), CORE.pt(u, 1.16), k.cool, 0.68);
    }
}
fn trace(f: &mut PixelFb, c: Ctrl, p: Pane, ch: impl Fn(Sample) -> Option<f32>, ink: Ink) {
    grid(f, p, 8, 3);
    let (left, right) = c.bounds();
    let mut prev = None;
    for (i, &s) in samples().iter().enumerate().take(right + 1).skip(left) {
        let point = ch(s).map(|v| p.pt(c.u(i), 1. - v));
        if let (Some(a), Some(b)) = (prev, point) {
            line(f, a, b, ink, 0.76);
        }
        prev = point;
    }
}
fn draw(f: &mut PixelFb, c: Ctrl, view: Core, moving: bool) {
    let pal = theme::pal();
    // The two dense traces contain up to 11,600 samples. They only
    // depend on the chosen window and proxy, never on the camera. Reuse
    // those pixels on every drag, then add the rotated cylinder. Both
    // layers share the application's bounded backdrop pool.
    let chart = BackdropKey {
        tag: TAG,
        w: f.w as u16,
        h: f.h as u16,
        pal_hash: display::palette_hash(),
        params: crate::holo::sig_hash(&[c.window as u64, c.delta_d as u64]),
    };
    let pose = BackdropKey {
        params: crate::holo::sig_hash(&[view.key, c.window as u64, c.delta_d as u64]),
        ..chart
    };
    cache::get_or_render(f, pose, moving, |f| {
        cache::get_or_render(f, chart, false, |f| {
            f.fill_bg(color_rgb(pal.night_bg));
            fill(f, RAIL, inks().panel, 0.85);
            trace(f, c, PROXY, |s| deviation(s, c.delta_d), inks().cool);
            trace(f, c, GAP, |s| s.gap().map(|q| q / 5000.), inks().warm);
            stage25d::draw_chamber_frame(f, color_rgb(pal.edge), color_rgb(pal.primary));
        });
        core(f, c, view);
    });
    let u = c.u(c.bag);
    view.ring(f, u, inks().text);
    line(
        f,
        view.point(u, std::f32::consts::FRAC_PI_2),
        CORE.pt(u, 1.16),
        inks().primary,
        0.96,
    );
    for (pane, v) in [
        (PROXY, deviation(c.sample(), c.delta_d)),
        (GAP, c.sample().gap().map(|q| q / 5000.)),
    ] {
        line(f, pane.pt(u, 0.), pane.pt(u, 1.), inks().primary, 0.62);
        if let Some(v) = v {
            dot(f, pane.pt(u, 1. - v), 5., inks().primary, 0.94);
        }
    }
    for (i, ink) in [inks().cool, inks().primary, inks().violet]
        .into_iter()
        .enumerate()
    {
        let (x, y) = CHIPS.pt(i as f32 / 3., 0.);
        let (r, b) = CHIPS.pt((i + 1) as f32 / 3., 1.);
        fill(
            f,
            Pane(x, y, r - 0.002, b),
            ink,
            if i == c.window { 0.45 } else { 0.16 },
        );
    }
}
fn receipts(c: Ctrl) -> [String; 6] {
    let a = c.sample();
    [
        format!("#{:04} / {:.2} m", c.bag + 1, a.depth),
        format!("ICE  {:8.2} ka BP", a.ice / 1000.),
        a.air.map_or_else(
            || "AIR  NO ESTIMATE".into(),
            |x| format!("AIR  {:8.2} ka BP", x / 1000.),
        ),
        a.gap().map_or_else(
            || "GAP  NO PAIR".into(),
            |v| format!("GAP  {:+8.2} kyr", v / 1000.),
        ),
        a.temp.map_or_else(
            || "TEMP NO ESTIMATE".into(),
            |v| format!("TEMP    {v:+.2} deg C"),
        ),
        a.dd.map_or_else(
            || "dD   NO MEASUREMENT".into(),
            |v| format!("dD   {v:+.2} permil"),
        ),
    ]
}
fn labels(buf: &mut Buffer, r: Rect, c: Ctrl) {
    label(
        buf,
        r,
        (0.104, 0.10),
        "01 / DOME C SAMPLE CORE / TOP DEPTH",
        bold(TEAL),
    );
    label(buf, r, (0.011, 0.933), "ka BP", fg(MUTED));
    for i in 0..=4 {
        let u = i as f32 / 4.;
        let sample = samples()[c.bag_at(u)];
        let m = sample.depth;
        label(
            buf,
            r,
            ((GAP.pt(u, 1.).0 - 0.020).max(0.095), 0.933),
            &format!("{:.1}", sample.ice / 1000.),
            fg(MUTED),
        );
        label(
            buf,
            r,
            (CORE.pt(u, 0.).0 - 0.012, 0.464),
            &format!("{m:.0} m"),
            fg(MUTED),
        );
    }
    label(
        buf,
        r,
        (0.104, 0.506),
        if c.delta_d {
            "02 / MEASURED dD (permil SMOW)"
        } else {
            "02 / ESTIMATED LOCAL TEMPERATURE ANOMALY"
        },
        bold(TEAL),
    );
    for (i, name) in if c.delta_d {
        ["-355", "-455"]
    } else {
        ["+6 C", "-11 C"]
    }
    .into_iter()
    .enumerate()
    {
        label(buf, r, (0.051, PROXY.pt(0., i as f32).1), name, fg(MUTED));
    }
    label(
        buf,
        r,
        (0.104, 0.718),
        "03 / MODELED ICE AGE MINUS AIR AGE",
        bold(TEAL),
    );
    for (i, name) in ["5 kyr", "0 kyr"].into_iter().enumerate() {
        label(buf, r, (0.051, GAP.pt(0., i as f32).1), name, fg(MUTED));
    }

    label(buf, r, (0.765, 0.136), "EPICA / EDC3", bold(TEAL));
    let read = receipts(c);
    for (i, s) in read.iter().enumerate() {
        label(
            buf,
            r,
            (0.765, 0.226 + i as f32 * 0.093),
            s,
            bold(if i == 3 { AMBER } else { MINT }),
        );
    }
    label(buf, r, (0.765, 0.812), "CLOCKS ARE MODELED", fg(MUTED));
    for (i, s) in ["ALL", "TOP", "DEEP"].into_iter().enumerate() {
        label(
            buf,
            r,
            CHIPS.pt((i as f32 + 0.145) / 3., 0.3),
            s,
            bold(if i == c.window { MINT } else { MUTED }),
        );
    }
}
fn compact(buf: &mut Buffer, r: Rect, c: Ctrl) {
    let [bag, ice, air, gap, temp, dd] = receipts(c);
    let (first, second) = if c.delta_d { (dd, temp) } else { (temp, dd) };
    let area = display::readout(
        buf,
        r,
        &[
            &bag,
            &first,
            &gap,
            &ice,
            &air,
            &second,
            "EPICA / MODELED AGES",
            "BP = BEFORE 1950",
        ],
    );
    let (l, h) = c.bounds();
    let measure = if c.delta_d { "dD PERMIL" } else { "TEMP C" };
    display::plot(
        buf,
        area,
        &format!("{measure} / {}", WINDOWS[c.window].2),
        h - l + 1,
        c.bag - l,
        |i| {
            let s = samples()[l + i];
            if c.delta_d { s.dd } else { s.temp }
        },
    );
}
pub(super) fn render(buf: &mut Buffer, r: Rect, st: &SceneState) {
    let c = Ctrl::read(st).resolved(st.tick);
    let Some(plot) = Ctrl::canvas(r, st) else {
        return compact(buf, r, c);
    };
    let a = plot.area;
    let view = Core::new(st.camera);
    display::present(buf, a, TAG, (c, view.key), |f| {
        draw(f, c, view, st.camera.moving())
    });
    if let Some(r) = plot.summary {
        let sample = c.sample();
        let age = |n: f64| format!("{:.2}", n / 1000.);
        display::legend(
            buf,
            a,
            [0.754, 0.088, 0.962, 0.82],
            &[
                ("ICE ka", &age(sample.ice)),
                ("AIR ka", &sample.air.map_or_else(|| "N/A".into(), age)),
                ("MODEL", "EDC3"),
            ],
        );
        return compact(buf, r, c);
    }
    let s = receipts(c);
    display::header(
        buf,
        r,
        &format!(
            "EPICA DOME C   /   NOAA WDS   /   {}   /   {}",
            WINDOWS[c.window].2,
            display::mode(c.tour)
        ),
        &format!("{}   /   {}   /   {}", s[0], s[4], s[5]),
        &format!("{}   /   {}   /   {}", s[1], s[2], s[3]),
    );
    labels(buf, a, c);
    display::footer(
        buf,
        r,
        "TOP AXIS IN METRES   /   LOWER AXIS IN THOUSANDS OF YEARS BEFORE 1950   /   EDC3",
    );
}
fn pick_norm(p: Pt, c: Ctrl, view: Core) -> Option<Pick> {
    if let Some((u, _)) = CHIPS.hit(p) {
        return Some(Pick::Window(((u * 3.) as usize).min(2)));
    }
    if let Some((u, _, _, _)) = view.hit(p) {
        return Some(Pick::Bag(c.bag_at(u)));
    }
    for pane in [PROXY, GAP] {
        if let Some((u, _)) = pane.hit(p) {
            return Some(Pick::Bag(c.bag_at(u)));
        }
    }
    None
}
pub(super) fn pick(hit: display::Hit, st: &SceneState) -> Option<Pick> {
    pick_norm(
        hit.point,
        Ctrl::read(st).resolved(st.tick),
        Core::new(st.camera),
    )
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn independently_missing_proxy_and_modeled_clocks() {
        let s = samples();
        assert_eq!(s.len(), 5800);
        assert_eq!(s.iter().filter(|a| a.air.is_none()).count(), 180);
        assert_eq!(s.iter().filter(|a| a.dd.is_none()).count(), 15);
        assert_eq!(s.iter().filter(|a| a.temp.is_none()).count(), 12);
        assert_eq!(s[169].dd, None);
        assert_eq!(s[169].temp, Some(0.20));
        assert_eq!(s[5799].depth, 3189.45);
        let c = Ctrl::default();
        assert_eq!(c.closest_gap(), DEFAULT);
        assert_eq!(c.sample().gap(), Some(4670.375));
    }
    #[test]
    fn cylinder_hits_correspond_to_the_front_sample() {
        let c = Ctrl::default();
        for yaw_off in [-1., 0., 1.] {
            let core = Core::new(OrbitCamera {
                yaw_off,
                pitch_off: yaw_off,
                ..Default::default()
            });
            for i in [0, 231, 1058, 4302, 5799] {
                let pos = core.point(c.u(i), 0.6);
                assert_eq!(pick_norm(pos, c, core), Some(Pick::Bag(i)));
            }
        }
    }
    #[test]
    fn depth_clicks_and_tour_preserve_sample_mapping() {
        let mut c = Ctrl::default();
        let p = PROXY.pt(c.u(c.bag), 0.5);
        assert_eq!(
            pick_norm(p, c, Core::new(Default::default())),
            Some(Pick::Bag(DEFAULT))
        );
        c.action(WidgetOp::Tour, 10);
        assert_eq!(c.resolved(12).bag, DEFAULT + 5);
        c.action(WidgetOp::Tab(-1), 12);
        assert_eq!(c.bag, 4436);
        assert_eq!(c.tour, None);
    }
}
