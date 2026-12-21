//! S1094b: the InSight waveform and the subsequently imaged Amazonis crater.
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
    scenes::SceneState,
    theme::{self, MUTED, TEAL, bold, fg},
};
use ratatui::{buffer::Buffer, layout::Rect};

use super::display::{self, inks, label, line, px, quad, rect, rgb};
pub(super) const BANDS: (u16, u16) = (3, 1);
pub(super) const KEYS: crate::keymap::WidgetKeys =
    super::keys("Min/col", "Sec/row", "Range", "Phase", Some("Axis"));
pub(super) const SOURCES: &[&str] = &[
    "MARS S1094b / INSIGHT ELYSE AND MRO HIRISE",
    URL,
    SEIS_URL,
    "Stereo elevation V.E. X3.5. Archived raw counts. Compare independent surface-distance estimates.",
];

impl Ctrl {
    pub(super) fn is_3d(self) -> bool {
        true
    }
}

const URL: &str = "https://www.uahirise.org/dtm/ESP_073578_2155";
const SEIS_URL: &str = "https://doi.org/10.18715/SEIS.INSIGHT.XB_2016";
const TAG: u16 = Ctrl::TAG;
const SIDE: usize = 144;
const SEC: usize = 1792;
static DEM: std::sync::LazyLock<Vec<u8>> =
    archive_bytes!("mars_impact/crater-3m.i16le", SIDE * SIDE * 2);
static SPANS: std::sync::LazyLock<Vec<u8>> =
    archive_bytes!("mars_impact/elyse-counts-1s.i16le", SEC * 18);
const SITE: Node = Node(71, 73);
const PHASES: [(usize, &str, &str); 4] = [
    (174, "O", "CATALOG ORIGIN"),
    (601, "P", "P ARRIVAL"),
    (943, "S", "S ARRIVAL"),
    (1422, "R1", "SURFACE ARRIVAL R1"),
];
const CH: [&str; 3] = ["BHU", "BHV", "BHW"];
type Point = (f32, f32);
type Ink = [u8; 3];
fn wave_inks() -> [Ink; 3] {
    let k = inks();
    [k.cool, k.primary, k.violet]
}
const MESH: usize = 3;
const LEFT: f32 = 0.536;
const RIGHT: f32 = 0.951;
const WAVE_TOP: f32 = 0.198;
const WAVE_BODY: f32 = 0.184;
const WAVE_STEP: f32 = 0.227;
const PROFILE: [f32; 4] = [0.058, 0.788, 0.444, 0.910];

#[derive(Clone, Copy, Debug, Eq, PartialEq, Hash)]
pub(super) struct Node(usize, usize);
fn z(Node(x, y): Node) -> f32 {
    let off = (y * SIDE + x) * 2;
    -3940. + f32::from(i16::from_le_bytes([DEM[off], DEM[off + 1]])) / 100.
}

#[derive(Clone, Copy)]
struct Span {
    n: i16,
    min: i16,
    max: i16,
}
fn span(t: usize, ch: usize) -> Span {
    let i = t * 18 + ch * 6;
    let read = |o| i16::from_le_bytes([SPANS[i + o], SPANS[i + o + 1]]);
    Span {
        n: read(0),
        min: read(2),
        max: read(4),
    }
}
fn elapsed(t: usize) -> String {
    let t = 35 * 60 + 8 + t;
    format!("{:02}:{:02}:{:02}", 22 + t / 3600, t / 60 % 60, t % 60)
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) enum Pick {
    Time(usize, Option<usize>),
    Point(Node),
}
#[derive(Clone, Copy, Debug, Eq, PartialEq, Hash)]
pub(crate) struct Ctrl {
    time: usize,
    point: Node,
    channel: usize,
    compare: bool,
    tour: Option<u64>,
}
impl Default for Ctrl {
    fn default() -> Self {
        Self {
            time: PHASES[3].0,
            point: SITE,
            channel: 2,
            compare: false,
            tour: None,
        }
    }
}
impl Ctrl {
    fn resolved(mut self, tick: u64) -> Self {
        if let Some(start) = self.tour {
            self.time =
                (self.time + ((tick.saturating_sub(start) / 3) % SEC as u64) as usize) % SEC;
        }
        self
    }
    pub(super) fn set(&mut self, p: Pick, tick: u64) {
        *self = self.resolved(tick);
        self.tour = None;
        match p {
            Pick::Time(t, ch) => {
                self.time = t.min(SEC - 1);
                if let Some(ch) = ch {
                    self.channel = ch.min(2);
                }
            }
            Pick::Point(p) => self.point = p,
        }
    }
    pub(super) fn action(&mut self, op: WidgetOp, tick: u64) {
        let c = self.resolved(tick);
        let jump = |d| Pick::Time(c.time.saturating_add_signed(d), None);
        match op {
            WidgetOp::Tab(d) if c.compare => self.set(
                Pick::Point(Node(
                    c.point.0.saturating_add_signed(d.into()).min(SIDE - 1),
                    c.point.1,
                )),
                tick,
            ),
            WidgetOp::Item(d) if c.compare => self.set(
                Pick::Point(Node(
                    c.point.0,
                    c.point.1.saturating_add_signed(d.into()).min(SIDE - 1),
                )),
                tick,
            ),
            WidgetOp::Zoom(d) => self.set(
                Pick::Time(
                    c.time,
                    Some((c.channel as isize + isize::from(d)).rem_euclid(3) as usize),
                ),
                tick,
            ),
            WidgetOp::Item(d) => self.set(jump(isize::from(d)), tick),
            WidgetOp::Tab(d) => self.set(jump(isize::from(d) * 60), tick),
            WidgetOp::Verb => self.set(
                Pick::Time(
                    PHASES.iter().find(|p| p.0 > c.time).unwrap_or(&PHASES[0]).0,
                    None,
                ),
                tick,
            ),
            WidgetOp::View => self.compare = !self.compare,
            WidgetOp::Tour => {
                *self = c;
                self.tour = self.tour.is_none().then_some(tick);
            }
            _ => (),
        }
    }
}
#[derive(Clone, Copy)]
struct Plate(OrthoCam25);
impl Plate {
    fn new(c: OrbitCamera) -> Self {
        let yaw = -0.27 + (c.yaw_off * 0.42).clamp(-0.34, 0.51);
        let pitch = (1.00 + c.pitch_off * 0.36).clamp(0.78, 1.14);
        Self(display::camera(yaw, pitch, 0.249, 0.405, 1., 9.))
    }
    fn project(self, Node(x, y): Node, elev: f32) -> (Point, f32) {
        let axis = |k| 2. * k as f32 / (SIDE - 1) as f32 - 1.;
        let c = self.0;
        // Vertical magnification is applied to this displayed surface only.
        let ((u, v), depth, _) = c.project((axis(x), (elev + 3947.) * (7.0 / 431.), axis(y)));
        (
            (c.cx + (u - c.cx) * 0.163, c.cy + (v - c.cy) * 0.245),
            depth,
        )
    }
    fn point(self, n: Node) -> Point {
        self.project(n, z(n)).0
    }
}
fn terrain_faces(p: Plate) -> Vec<(f32, [Point; 4], Ink)> {
    let mut faces = Vec::with_capacity(SIDE * SIDE / (MESH * MESH));
    for y in (0..SIDE - 1).step_by(MESH) {
        for x in (0..SIDE - 1).step_by(MESH) {
            let (a, b) = ((x + MESH).min(SIDE - 1), (y + MESH).min(SIDE - 1));
            let n = [Node(x, y), Node(a, y), Node(a, b), Node(x, b)];
            let h = n.map(z);
            let q = n.map(|n| p.project(n, z(n)));
            let mean = h.iter().sum::<f32>() * 0.25;
            let light = (0.90
                + ((h[0] + h[1] - h[2] - h[3]) * 0.18)
                + ((h[1] + h[2] - h[3] - h[0]) * 0.06))
                .clamp(0.39, 1.30);
            let t = ((mean + 3962.) / 25.).clamp(0., 1.);
            let base = lerp_rgb(
                crate::holo::stage25d::scale_rgb(inks().blue, 0.33),
                inks().soil,
                t.powf(0.85),
            );
            let contour = if ((mean + 3962.) % 4.) < 0.25 {
                0.86
            } else {
                1.
            };
            faces.push((
                (q[0].1 + q[2].1) * 0.5,
                q.map(|(a, _)| a),
                scale_rgb(base, light * contour),
            ));
        }
    }
    faces.sort_by(|a, b| a.0.total_cmp(&b.0));
    faces
}
fn crater(f: &mut PixelFb, p: Plate) {
    let a = SIDE - 1;
    let corners = [Node(0, 0), Node(a, 0), Node(a, a), Node(0, a)];
    let bottom = corners.map(|n| p.project(n, -3965.).0);
    let shadow = corners.map(|n| p.project(n, -3971.).0);
    quad(f, shadow, inks().night, 0.86);
    quad(f, bottom, inks().grid, 0.79);
    for (j, [n0, n1]) in corners
        .into_iter()
        .zip(corners.into_iter().cycle().skip(1))
        .map(|(a, b)| [a, b])
        .enumerate()
    {
        line(f, bottom[j], bottom[(j + 1) % 4], inks().warm, 0.49);
        let side = |k| match j {
            0 => Node(k, 0),
            1 => Node(a, k),
            2 => Node(a - k, a),
            _ => Node(0, a - k),
        };
        let face = if j == 1 || j == 2 {
            crate::holo::stage25d::scale_rgb(inks().warm, 0.41)
        } else {
            crate::holo::stage25d::scale_rgb(inks().violet, 0.3)
        };
        for k in (0..a).step_by(MESH) {
            let n = side(k);
            let m = side((k + MESH).min(a));
            quad(
                f,
                [
                    p.point(n),
                    p.point(m),
                    p.project(m, -3965.).0,
                    p.project(n, -3965.).0,
                ],
                face,
                1.,
            );
        }
        line(f, p.point(n0), bottom[j], inks().warm, 0.30);
        line(f, p.point(n1), bottom[(j + 1) % 4], inks().warm, 0.30);
    }
    for (_, q, ink) in terrain_faces(p) {
        // Center-sampled scanlines share projected edges without leaving
        // pinholes between the small facets.
        let q = q.map(|v| px(f, v));
        let lo = q.iter().map(|q| q.1).fold(f32::INFINITY, f32::min);
        let hi = q.iter().map(|q| q.1).fold(f32::NEG_INFINITY, f32::max);
        f.fill_poly_even_odd(
            &[&q],
            lo.floor().max(0.) as usize,
            hi.ceil() as usize,
            |f, y, x0, x1| f.blend_span_u8(y, x0, x1, ink, 256),
        );
    }
    // The arrow follows the camera; increasing raster row goes south.
    let pin = Node(12, 22);
    let tip = Node(12, 0);
    let level = -3932.;
    let project = |n| p.project(n, level).0;
    line(f, project(pin), project(tip), inks().text, 0.88);
    for i in [8, 16] {
        line(f, project(tip), project(Node(i, 7)), inks().text, 0.88);
    }
}
fn tx(t: usize) -> f32 {
    LEFT + (RIGHT - LEFT) * t as f32 / SEC as f32
}
fn top(ch: usize) -> f32 {
    WAVE_TOP + ch as f32 * WAVE_STEP
}
fn wy(ch: usize, sample: i16) -> f32 {
    top(ch) + WAVE_BODY * (1. - (f32::from(sample) + 17000.) / 18000.)
}
fn wave_back(f: &mut PixelFb) {
    let width = ((RIGHT - LEFT) * f.w as f32).round().clamp(1., SEC as f32) as usize;
    for (ch, ink) in wave_inks().into_iter().enumerate() {
        let t = top(ch);
        rect(f, (LEFT, t), (RIGHT, t + WAVE_BODY), inks().bed, 0.72);
        for k in [-16000, -12000, -8000, -4000, 0] {
            line(f, (LEFT, wy(ch, k)), (RIGHT, wy(ch, k)), inks().dim, 0.19);
        }
        for j in 0..width {
            let i = j * SEC / width;
            let i2 = ((j + 1) * SEC / width).min(SEC);
            let x = tx(i);
            let mut bounds = None::<(i16, i16)>;
            for second in i..i2 {
                let s = span(second, ch);
                if s.n != 0 {
                    let b = bounds.get_or_insert((s.min, s.max));
                    *b = (b.0.min(s.min), b.1.max(s.max));
                }
            }
            if let Some((a, b)) = bounds {
                line(
                    f,
                    (x, wy(ch, a)),
                    (x, wy(ch, b) - 0.7 / f.h as f32),
                    ink,
                    0.81,
                );
            }
        }
    }
    for (t, _, _) in PHASES {
        let x = tx(t);
        for ch in 0..3 {
            let y = top(ch);
            line(f, (x, y), (x, y + WAVE_BODY), inks().warm, 0.66);
        }
    }
}
const DIST: [f32; 3] = [3170., 3530., 3890.];
const ORBITAL: f32 = 3460.;
fn dx(km: f32) -> f32 {
    LEFT + (RIGHT - LEFT) * ((km - 3000.) / 1000.)
}
fn distance_back(f: &mut PixelFb) {
    rect(f, (LEFT, 0.27), (RIGHT, 0.729), inks().bed, 0.75);
    for i in 0..=5 {
        let x = dx(3000. + 200. * i as f32);
        line(f, (x, 0.27), (x, 0.729), inks().dim, 0.33);
    }
    rect(
        f,
        (dx(DIST[0]), 0.37),
        (dx(DIST[2]), 0.47),
        inks().warm,
        0.18,
    );
    line(
        f,
        (dx(DIST[0]), 0.42),
        (dx(DIST[2]), 0.42),
        inks().warm,
        0.85,
    );
    let [a, b] = [dx(DIST[1]), dx(ORBITAL)];
    line(f, (a, 0.34), (a, 0.50), inks().warm, 0.91);
    line(f, (b, 0.56), (b, 0.67), wave_inks()[0], 0.95);
    let (x, y) = px(f, (b, 0.615));
    f.pixel_blip(x, y, wave_inks()[0], inks().text, 2);
    line(f, (a, 0.50), (b, 0.56), inks().text, 0.60);
}
fn backdrop(f: &mut PixelFb, p: Plate, compare: bool) {
    f.fill_bg(color_rgb(theme::pal().night_bg));
    let frame = color_rgb(theme::pal().edge);
    line(f, (0.024, 0.089), (0.976, 0.089), frame, 0.54);
    line(f, (0.492, 0.132), (0.492, 0.930), frame, 0.42);
    line(f, (0.024, 0.942), (0.976, 0.942), frame, 0.37);
    crater(f, p);
    let [x, y, a, b] = PROFILE;
    rect(f, (x, y), (a, b), inks().panel, 0.87);
    for k in 0..=4 {
        let v = x + (a - x) * k as f32 / 4.;
        line(f, (v, y), (v, b), inks().dim, 0.25);
    }
    if compare {
        distance_back(f)
    } else {
        wave_back(f)
    }
}
fn surface_overlay(f: &mut PixelFb, p: Plate, n: Node) {
    let (x, y) = px(f, p.point(n));
    f.ring_aa(x, y, 7.5, inks().text, 0.91, 3.9, 0.98, true);
    f.ring_aa(x, y, 10.4, inks().warm, 0.60, 2.0, 0.55, true);
    f.line_aa(
        (x + 7., y),
        (x + 14., y),
        inks().text,
        0.85,
        2.1,
        0.90,
        false,
    );
    f.line_aa(
        (x - 7., y),
        (x - 14., y),
        inks().text,
        0.85,
        2.1,
        0.90,
        false,
    );
    f.pixel_blip(x, y, inks().text, inks().warm, 1);
    let [a, t, b, bot] = PROFILE;
    let point = |k| {
        (
            a + (b - a) * k as f32 / (SIDE - 1) as f32,
            bot - (bot - t) * (z(Node(k, n.1)) + 3963.) / 28.,
        )
    };
    for k in 0..SIDE - 1 {
        let (u, v) = point(k);
        let (x, y) = point(k + 1);
        quad(f, [(u, v), (x, y), (x, bot), (u, bot)], inks().warm, 0.16);
        line(f, (u, v), (x, y), inks().warm, 0.92);
    }
    let xy = point(n.0);
    line(f, (xy.0, t), (xy.0, bot), inks().text, 0.61);
    let (x, y) = px(f, xy);
    f.pixel_blip(x, y, inks().warm, inks().text, 1);
}
fn native(f: &mut PixelFb, c: Ctrl, p: Plate, moving: bool) {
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
                u64::from(c.compare),
            ]),
        },
        moving,
        |f| backdrop(f, p, c.compare),
    );
    surface_overlay(f, p, c.point);
    if c.compare {
        return;
    }
    let x = tx(c.time);
    for (ch, ink) in wave_inks().into_iter().enumerate() {
        let t = top(ch);
        line(
            f,
            (x, t),
            (x, t + WAVE_BODY),
            inks().text,
            if ch == c.channel { 0.93 } else { 0.48 },
        );
        let s = span(c.time, ch);
        if s.n > 0 {
            let a = (x, wy(ch, s.min));
            let b = (x, wy(ch, s.max));
            line(f, a, b, ink, 1.);
            let (x, y) = px(f, b);
            f.pixel_blip(x, y, ink, inks().text, 1);
        }
    }
}
fn labels(b: &mut Buffer, r: Rect, c: Ctrl) {
    label(b, r, (0.036, 0.029), "MRO / HiRISE STEREO", bold(TEAL));
    label(b, r, (0.036, 0.105), "NORTH ARROW", fg(MUTED));
    label(
        b,
        r,
        (LEFT, 0.029),
        if c.compare {
            "S1094b / DISTANCE CHECK"
        } else {
            "INSIGHT SEIS / XB.ELYSE.02"
        },
        bold(TEAL),
    );
    label(
        b,
        r,
        (0.058, 0.722),
        "W-E SECTION / ELEVATION RELIEF",
        rgb(inks().warm),
    );
    label(
        b,
        r,
        (0.060, 0.949),
        "431 m CROP / DISPLAY HEIGHT x3.5",
        fg(MUTED),
    );
    if c.compare {
        for km in [3000, 3400, 3800] {
            label(
                b,
                r,
                (dx(km as f32), 0.748),
                &km.to_string(),
                rgb(inks().dim),
            );
        }
        for (y, s, ink) in [
            (0.19, "TWO METHODS / SURFACE DISTANCE", inks().dim),
            (0.32, "SEISMIC 3530 +/-360 km", inks().warm),
            (0.52, "ORBITAL 3460 km", wave_inks()[0]),
            (0.82, "70 km APART / WITHIN ESTIMATE BAND", inks().text),
            (0.90, "SURFACE DISTANCES ONLY", inks().dim),
        ] {
            label(b, r, (LEFT, y), s, rgb(ink));
        }
    } else {
        for (ch, ink) in wave_inks().into_iter().enumerate() {
            let name = if ch == c.channel {
                format!("{}   /   SELECTED", CH[ch])
            } else {
                CH[ch].into()
            };
            label(b, r, (LEFT, top(ch) - 0.049), &name, rgb(ink));
        }
        for (t, mark, _) in PHASES {
            label(
                b,
                r,
                (tx(t), 0.875),
                mark,
                if c.time == t {
                    bold(TEAL)
                } else {
                    rgb(inks().warm)
                },
            );
        }
        label(b, r, (0.514, 0.875), "22:35", fg(MUTED));
        label(b, r, (0.927, 0.875), "23:05", fg(MUTED));
        label(
            b,
            r,
            (LEFT, 0.949),
            "UTC / RAW COUNTS (SAME SCALE)",
            fg(MUTED),
        );
    }
}
fn phase(t: usize) -> String {
    // Offsets use the nearest published analyst pick. No arrival is
    // inferred from the size of the recorded one-second envelope.
    let &(second, mark, name) = PHASES.iter().min_by_key(|p| p.0.abs_diff(t)).unwrap();
    if t == second {
        name.into()
    } else {
        format!("{mark} {:+} S", t as isize - second as isize)
    }
}

fn signal(c: Ctrl) -> String {
    let s = span(c.time, c.channel);
    if s.n == 0 {
        "NO SAMPLES".into()
    } else {
        format!("{} {}..{} COUNTS / N={}", CH[c.channel], s.min, s.max, s.n)
    }
}
fn compact(b: &mut Buffer, r: Rect, c: Ctrl) {
    let a = display::readout(
        b,
        r,
        &[
            &format!("S1094b {} UTC", elapsed(c.time)),
            &phase(c.time),
            &signal(c),
            &format!("HiRISE {:.2} m / Mars datum", z(c.point)),
            "24 DEC 2021 / Amazonis Planitia",
            if c.compare {
                "Seismic 3530 +/-360 km / Orbital 3460 km"
            } else {
                "InSight SEIS / Raw counts"
            },
        ],
    );
    if c.compare {
        display::plot(b, a, "W-E elevation (m) / 431 m", SIDE, c.point.0, |i| {
            Some(z(Node(i, c.point.1)))
        });
    } else {
        display::plot(
            b,
            a,
            &format!("{} count range / second", CH[c.channel]),
            SEC,
            c.time,
            |i| {
                let s = span(i, c.channel);
                (s.n > 0).then(|| f32::from(s.max) - f32::from(s.min))
            },
        );
    }
}

pub(super) fn render(b: &mut Buffer, r: Rect, st: &SceneState) {
    let c = Ctrl::read(st).resolved(st.tick);
    let Some(plot) = Ctrl::canvas(r, st) else {
        return compact(b, r, c);
    };
    let area = plot.area;
    let p = Plate::new(st.camera);
    display::present(
        b,
        area,
        TAG,
        (c, p.0.sin_y.to_bits(), p.0.sin_p.to_bits()),
        |f| native(f, c, p, st.camera.moving()),
    );
    if let Some(r) = plot.summary {
        return compact(b, r, c);
    }
    display::header(
        b,
        r,
        &format!(
            "MARS IMPACT S1094b   /   24 DEC 2021   /   {} UTC   /   {}",
            elapsed(c.time),
            display::mode(c.tour)
        ),
        &format!("{}   /   {}", phase(c.time), signal(c)),
        &format!(
            "HiRISE {:.2} M   /   MARS DATUM   /   ROW {} COL {}",
            z(c.point),
            4634 + c.point.1 * 3,
            3095 + c.point.0 * 3
        ),
    );
    labels(b, area, c);
    display::footer(
        b,
        r,
        if c.compare {
            "AMAZONIS PLANITIA   /   CRATER ~150 M ACROSS, ~21 M DEEP   /   SECTION FOLLOWS ROW"
        } else {
            "MQS PICKS   /   O ORIGIN   /   P AND S ARRIVALS   /   R1 SURFACE WAVE"
        },
    );
}
fn pick_wave(x: f32, y: f32) -> Pick {
    let ch = (0..3).find(|&i| (top(i)..=top(i) + WAVE_BODY).contains(&y));
    if y > top(2) + WAVE_BODY
        && let Some((t, _, _)) = PHASES.iter().find(|p| (tx(p.0) - x).abs() < 0.019)
    {
        return Pick::Time(*t, None);
    }
    let second = ((x - LEFT) / (RIGHT - LEFT) * SEC as f32) as usize;
    Pick::Time(second.min(SEC - 1), ch)
}
fn pick_norm((x, y): Point, p: Plate, c: Ctrl) -> Option<Pick> {
    if !c.compare && (LEFT..RIGHT).contains(&x) && (WAVE_TOP..=0.92).contains(&y) {
        return Some(pick_wave(x, y));
    }
    let [a, t, b, bot] = PROFILE;
    if (a..=b).contains(&x) && (t..=bot).contains(&y) {
        return Some(Pick::Point(Node(
            (((x - a) / (b - a)) * (SIDE - 1) as f32).round() as usize,
            c.point.1,
        )));
    }
    if !(0.025..0.485).contains(&x) || !(0.113..0.70).contains(&y) {
        return None;
    }
    nearest((x, y), p)
}
fn nearest((x, y): Point, p: Plate) -> Option<Pick> {
    let mut best = (0.015_f32.powi(2), None);
    for j in (0..SIDE).step_by(MESH) {
        for i in (0..SIDE).step_by(MESH) {
            let n = Node(i, j);
            let (u, v) = p.point(n);
            let d = (u - x).powi(2) + 0.5 * (v - y).powi(2);
            if d < best.0 {
                best = (d, Some(Pick::Point(n)));
            }
        }
    }
    best.1
}
pub(super) fn pick(hit: display::Hit, st: &SceneState) -> Option<Pick> {
    pick_norm(
        hit.point,
        Plate::new(st.camera),
        Ctrl::read(st).resolved(st.tick),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn archive_preserves_clock_channels_and_crater() {
        assert_eq!(
            PHASES.map(|(t, _, _)| elapsed(t)),
            ["22:38:02", "22:45:09", "22:50:51", "22:58:50"]
        );
        assert_eq!(elapsed(SEC - 1), "23:04:59");
        assert_eq!(
            (0..SEC).map(|i| span(i, 2).n as usize).sum::<usize>(),
            35_840
        );
        assert_eq!((0..SEC).map(|i| span(i, 2).max).max(), Some(233));
        assert!((z(SITE) + 3960.47).abs() < 0.005);
        assert_eq!(ORBITAL, DIST[1] - 70.);
    }
    #[test]
    fn phase_labels_select_exact_seconds_and_compare_mode_can_move_the_section() {
        let mut c = Ctrl::default();
        let p = Plate::new(OrbitCamera::default());
        for (t, mark, name) in PHASES {
            assert_eq!(phase(t), name);
            assert_eq!(phase(t - 1), format!("{mark} -1 S"));
            assert_eq!(phase(t + 1), format!("{mark} +1 S"));
            assert_eq!(
                pick_norm((tx(t) + 0.006, 0.88), p, c),
                Some(Pick::Time(t, None))
            );
        }
        c.action(WidgetOp::Zoom(1), 0);
        assert_eq!(c.channel, 0);
        c.action(WidgetOp::View, 0);
        c.action(WidgetOp::Tab(1), 0);
        c.action(WidgetOp::Item(-1), 0);
        assert_eq!(c.point, Node(SITE.0 + 1, SITE.1 - 1));
        assert_eq!(c.time, PHASES[3].0);
    }
    #[test]
    fn phase_switch_and_tour_are_deterministic() {
        let mut c = Ctrl::default();
        c.action(WidgetOp::Verb, 5);
        assert_eq!(c.time, 174);
        c.action(WidgetOp::Tour, 5);
        assert_eq!(c.resolved(11).time, 176);
        c.action(WidgetOp::Tour, 11);
        assert_eq!(c.resolved(20).time, 176);
        c.action(WidgetOp::View, 20);
        assert!(c.compare);
        let plate = Plate::new(OrbitCamera::default());
        assert_eq!(
            pick_norm(plate.point(Node(72, 72)), plate, c),
            Some(Pick::Point(Node(72, 72)))
        );
    }
}
