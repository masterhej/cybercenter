//! Fixed-reference tropical Pacific ERSSTv6 comparisons, not an operational index.
use super::display::{self, Stage, inks, label as text_at, line, px as xy, quad, rgb};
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
pub(super) const BANDS: (u16, u16) = (3, 1);
pub(super) const KEYS: crate::keymap::WidgetKeys =
    super::keys("Season", "Month", "SST mode", "Peak", Some("Lon"));
pub(super) const SOURCES: &[&str] = &[
    "NOAA NCEI / ERSST V6 / MONTHLY RECONSTRUCTED SEA SURFACE TEMPERATURE",
    URL,
    "1991–2020 fixed climate reference. The regional contrast is not the operational NOAA index.",
];

impl Ctrl {
    pub(super) fn is_3d(self) -> bool {
        true
    }
}

const URL: &str = "https://psl.noaa.gov/data/gridded/data.noaa.ersst.v6.html";
const TAG: u16 = Ctrl::TAG;
const W: usize = 84;
const H: usize = 29;
const CELLS: usize = W * H;
const SEP: [u16; 3] = [1997, 2015, 2023];
const PERIODS: [&str; 3] = ["1997-98", "2015-16", "2023-24"];
const MONTH: [&str; 7] = ["SEP", "OCT", "NOV", "DEC", "JAN", "FEB", "MAR"];
const TABS: [f32; 3] = [0.073, 0.371, 0.669];
const TAB_W: f32 = 0.254;

const X0: f32 = 0.107;
const X1: f32 = 0.931;
const Y0: f32 = 0.772;
const Y1: f32 = 0.893;
type P = (f32, f32);
type Ink = [u8; 3];
fn palette_inks() -> [Ink; 3] {
    let k = inks();
    [k.cool, k.warm, k.violet]
}
static BASE: std::sync::LazyLock<Vec<u8>> =
    archive_bytes!("enso_replay/climatology.bin", 7 * CELLS * 2);
static DATA: [std::sync::LazyLock<Vec<u8>>; 3] = [
    archive_bytes!("enso_replay/1997.bin", 7 * CELLS * 2),
    archive_bytes!("enso_replay/2015.bin", 7 * CELLS * 2),
    archive_bytes!("enso_replay/2023.bin", 7 * CELLS * 2),
];

fn at(bytes: &[u8], m: usize, cell: usize) -> Option<f32> {
    let i = (CELLS * m + cell) * 2;
    let v = i16::from_le_bytes([bytes[i], bytes[i + 1]]);
    (v != i16::MIN).then_some(f32::from(v) * 0.01)
}
fn observed(k: usize, m: usize, i: usize) -> Option<f32> {
    at(&DATA[k], m, i)
}
fn delta(k: usize, m: usize, i: usize) -> Option<f32> {
    Some(observed(k, m, i)? - at(&BASE, m, i)?)
}
fn area() -> &'static [[f32; 7]; 3] {
    static AREA: OnceLock<[[f32; 7]; 3]> = OnceLock::new();
    AREA.get_or_init(|| {
        assert!(DATA.iter().chain([&BASE]).all(|b| b.len() == 7 * CELLS * 2));
        std::array::from_fn(|k| {
            std::array::from_fn(|m| {
                let (mut val, mut weight) = (0_f64, 0_f64);
                for r in 12..=16 {
                    let center = 28. - 2. * r as f64;
                    let lat_weight =
                        (center + 1.).to_radians().sin() - (center - 1.).to_radians().sin();
                    for c in 32..=57 {
                        let w = lat_weight * if c == 32 || c == 57 { 1. } else { 2. };
                        let d = delta(k, m, r * W + c)
                            .expect("complete Niño 3.4 coverage in shipped archive");
                        val += f64::from(d) * w;
                        weight += w;
                    }
                }
                (val / weight) as f32
            })
        })
    })
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) enum Pick {
    Season(usize),
    Month(usize),
    Cell(usize),
}
#[derive(Clone, Copy, Debug, Eq, PartialEq, Hash)]
pub(crate) struct Ctrl {
    k: usize,
    m: usize,
    cell: usize,
    absolute: bool,
    tour: Option<u64>,
}
impl Default for Ctrl {
    fn default() -> Self {
        Self {
            k: 0,
            m: 3,
            cell: 14 * W + 50,
            absolute: false,
            tour: None,
        }
    }
}
impl Ctrl {
    fn resolved(mut self, tick: u64) -> Self {
        if let Some(b) = self.tour {
            self.m = (self.m + (tick.saturating_sub(b) / 24 % 7) as usize) % 7;
        }
        self
    }
    pub(super) fn set(&mut self, p: Pick, tick: u64) {
        *self = self.resolved(tick);
        self.tour = None;
        match p {
            Pick::Season(k) => self.k = k,
            Pick::Month(m) => self.m = m,
            Pick::Cell(i) => self.cell = i,
        }
    }
    pub(super) fn action(&mut self, op: WidgetOp, tick: u64) {
        let c = self.resolved(tick);
        match op {
            WidgetOp::Tab(d) => {
                self.set(Pick::Season((c.k as i8 + d).rem_euclid(3) as usize), tick)
            }
            WidgetOp::Item(d) => self.set(
                Pick::Month(c.m.saturating_add_signed(d.into()).min(6)),
                tick,
            ),
            WidgetOp::Zoom(d) => {
                let x = (c.cell % W).saturating_add_signed(d.into()).min(W - 1);
                self.set(Pick::Cell(c.cell / W * W + x), tick);
            }
            WidgetOp::View => self.absolute = !self.absolute,
            WidgetOp::Verb => {
                let m = (0..7)
                    .max_by(|&a, &b| area()[c.k][a].total_cmp(&area()[c.k][b]))
                    .unwrap();
                self.set(Pick::Month(m), tick);
            }
            WidgetOp::Tour => {
                *self = c;
                self.tour = self.tour.is_none().then_some(tick);
            }
            _ => {}
        }
    }
}

fn stage(cam: OrbitCamera) -> Stage {
    Stage::fit(
        (-0.075 + cam.yaw_off * 0.38).clamp(-0.37, 0.37),
        (0.79 + cam.pitch_off * 0.39).clamp(0.44, 1.04),
        stage25d::Box3D::new(-1., 1., 0., 0., -0.36, 0.36),
        [0.077, 0.195, 0.932, 0.628],
    )
}
fn point(s: Stage, u: f32, v: f32) -> P {
    s.at(u * 2. - 1., 0., (v - 0.5) * 0.72)
}
fn inv(s: Stage, p: P) -> P {
    let (x, z) = s.plane(p, 0.);
    (x * 0.5 + 0.5, z / 0.72 + 0.5)
}
fn world(lon: f32, lat: f32) -> P {
    ((lon - 125.) / 168., (29. - lat) / 58.)
}
use stage25d::lerp_rgb as mix;
fn color(v: f32, abs: bool) -> Ink {
    if abs {
        let t = ((v - 10.) / 24.).clamp(0., 1.);
        if t < 0.50 {
            mix(
                crate::holo::stage25d::scale_rgb(inks().blue, 0.43),
                inks().primary,
                t * 2.,
            )
        } else if t < 0.80 {
            mix(inks().primary, inks().warm, (t - 0.50) / 0.30)
        } else {
            mix(inks().warm, inks().alert, (t - 0.80) / 0.20)
        }
    } else {
        let t = (v.abs() / 5.).clamp(0., 1.).powf(0.71);
        if v >= 0. {
            mix(
                inks().grid,
                stage25d::lerp_rgb(inks().warm, inks().alert, 0.45),
                t,
            )
        } else {
            mix(inks().grid, inks().blue, t)
        }
    }
}
fn boundary((x, y): P, (u, v): P) -> Option<[P; 2]> {
    let d = (u - x, v - y);
    let (mut l, mut r) = (0_f32, 1_f32);
    for (p, q) in [(-d.0, x), (d.0, 1. - x), (-d.1, y), (d.1, 1. - y)] {
        if p.abs() < 1e-7 {
            if q < 0. {
                return None;
            }
        } else if p < 0. {
            l = l.max(q / p);
        } else {
            r = r.min(q / p);
        }
        if l > r {
            return None;
        }
    }
    Some([(x + l * d.0, y + l * d.1), (x + r * d.0, y + r * d.1)])
}
fn coast(f: &mut PixelFb, s: Stage) {
    for g in crate::maps::coasts() {
        for pair in g.verts.windows(2) {
            let a = &pair[0];
            let b = &pair[1];
            let lon = a.lon.rem_euclid(360.) as f32;
            let next = b.lon.rem_euclid(360.) as f32;
            if (lon - next).abs() > 180. {
                continue;
            }
            if let Some([a, b]) = boundary(world(lon, a.lat as f32), world(next, b.lat as f32)) {
                line(
                    f,
                    point(s, a.0, a.1),
                    point(s, b.0, b.1),
                    inks().frost,
                    0.75,
                );
            }
        }
    }
}
fn plot_x(m: usize) -> f32 {
    X0 + (X1 - X0) * m as f32 / 6.
}
fn plot_y(v: f32) -> f32 {
    Y1 - (Y1 - Y0) * v / 3.5
}
fn backdrop(f: &mut PixelFb, c: Ctrl, s: Stage) {
    let p = theme::pal();
    f.fill_bg(color_rgb(p.night_bg));
    stage25d::draw_chamber_frame(f, color_rgb(p.edge), color_rgb(p.primary));
    for (j, l) in TABS.into_iter().enumerate() {
        let r = l + TAB_W;
        let ink = palette_inks()[j];
        let a = if j == c.k { 0.49 } else { 0.25 };
        quad(
            f,
            [
                (l + 0.014, 0.041),
                (r, 0.041),
                (r - 0.014, 0.124),
                (l, 0.124),
            ],
            mix(inks().wall, ink, a),
            0.88,
        );
        line(
            f,
            (l + 0.014, 0.041),
            (r, 0.041),
            ink,
            if j == c.k { 1. } else { 0.38 },
        );
    }
    heat_map(f, c, s);
    history(f, c);
}
#[inline]
fn cell(s: Stage, p: P) -> Option<usize> {
    let (u, v) = inv(s, p);
    if !(0.0..1.).contains(&u) || !(0.0..1.).contains(&v) {
        return None;
    }
    Some(((v * H as f32) as usize).min(H - 1) * W + ((u * W as f32) as usize).min(W - 1))
}
// Invert once per pixel, sharing the same half-open boundaries as picks.
// Drawing separate tilted quads would leave rasterization seams.
fn raster(f: &mut PixelFb, c: Ctrl, s: Stage) {
    let grid = inks().grid;
    let colors: [Ink; CELLS] = std::array::from_fn(|n| {
        let v = if c.absolute {
            observed(c.k, c.m, n)
        } else {
            delta(c.k, c.m, n)
        };
        v.map_or(grid, |v| color(v, c.absolute))
    });
    let (w, h) = (f.w as f32, f.h as f32);
    for y in (0.19 * h) as usize..(0.63 * h).ceil() as usize {
        let v = (y as f32 + 0.5) / h;
        for x in (0.07 * w) as usize..(0.935 * w).ceil() as usize {
            if let Some(i) = cell(s, ((x as f32 + 0.5) / w, v)) {
                let [r, g, b] = colors[i];
                f.set_px(x, y, r, g, b, 255);
            }
        }
    }
}
fn heat_map(f: &mut PixelFb, c: Ctrl, s: Stage) {
    let planar = |u, v| point(s, u, v);
    let tl = planar(0., 0.);
    let tr = planar(1., 0.);
    let br = planar(1., 1.);
    let bl = planar(0., 1.);
    quad(
        f,
        [bl, br, (br.0, br.1 + 0.022), (bl.0, bl.1 + 0.022)],
        inks().grid,
        0.95,
    );
    raster(f, c, s);
    for lon in [140., 160., 180., 200., 220., 240., 260., 280.] {
        let t = world(lon, 0.).0;
        line(
            f,
            planar(t, 0.),
            planar(t, 1.),
            inks().text,
            if lon == 180. { 0.40 } else { 0.20 },
        );
    }
    for lat in [-20., -10., 0., 10., 20.] {
        let t = world(180., lat).1;
        line(
            f,
            planar(0., t),
            planar(1., t),
            inks().text,
            if lat == 0. { 0.45 } else { 0.18 },
        );
    }
    coast(f, s);
    let (l, t) = world(190., 5.);
    let (r, b) = world(240., -5.);
    let box_ = [planar(l, t), planar(r, t), planar(r, b), planar(l, b)];
    for j in 0..4 {
        line(f, box_[j], box_[(j + 1) % 4], inks().edge, 0.92);
    }
    for (a, b) in [(tl, tr), (tr, br), (br, bl), (bl, tl)] {
        line(f, a, b, inks().blue, 0.77);
    }
    line(
        f,
        (bl.0, bl.1 + 0.022),
        (br.0, br.1 + 0.022),
        inks().blue,
        0.63,
    );
}
fn history(f: &mut PixelFb, c: Ctrl) {
    let l = 0.060;
    let r = 0.961;
    quad(
        f,
        [(l, 0.746), (r, 0.746), (r, 0.915), (l, 0.915)],
        inks().wall,
        0.94,
    );
    for tick in [0., 1., 2., 3.] {
        let y = plot_y(tick);
        line(f, (X0, y), (X1, y), inks().blue, 0.52);
    }
    for m in 0..7 {
        let x = plot_x(m);
        line(f, (x, Y0), (x, Y1), inks().blue, 0.35);
    }
    for (k, y) in area().iter().enumerate() {
        let i = palette_inks()[k];
        for m in 0..6 {
            line(
                f,
                (plot_x(m), plot_y(y[m])),
                (plot_x(m + 1), plot_y(y[m + 1])),
                i,
                if k == c.k { 0.91 } else { 0.46 },
            );
        }
        for (m, &v) in y.iter().enumerate() {
            let (x, y) = xy(f, (plot_x(m), plot_y(v)));
            f.pixel_blip(x, y, i, i, 1);
        }
    }
}
// Each stem is a reconstructed anomaly at one native cell center on the
// selected parallel. Magnitude is clipped only in the drawing. Absent cells
// have no stem, including when SST is available without a climatology.
fn section(f: &mut PixelFb, c: Ctrl, s: Stage) {
    let row = c.cell / W;
    let z = ((row as f32 + 0.5) / H as f32 - 0.5) * 0.72;
    for x in 0..W {
        let Some(d) = delta(c.k, c.m, row * W + x) else {
            continue;
        };
        let u = 2. * (x as f32 + 0.5) / W as f32 - 1.;
        let p = s.at(u, 0., z);
        let tip = s.at(u, 0.008 * d.clamp(-5., 5.), z);
        let ink = if d >= 0. { inks().text } else { inks().cool };
        line(f, p, tip, ink, 0.66);
        if x == c.cell % W {
            let (x, y) = xy(f, tip);
            f.pixel_blip(x, y, ink, inks().text, 1);
        }
    }
}
fn native(f: &mut PixelFb, c: Ctrl, s: Stage, moving: bool) {
    let key = BackdropKey {
        tag: TAG,
        w: f.w as u16,
        h: f.h as u16,
        pal_hash: display::palette_hash(),
        params: crate::holo::sig_hash(&[s.key(), c.k as u64, c.m as u64, c.absolute as u64]),
    };
    cache::get_or_render(f, key, moving, |f| backdrop(f, c, s));
    section(f, c, s);
    let (u, v) = (
        (c.cell % W) as f32 / W as f32,
        (c.cell / W) as f32 / H as f32,
    );
    let (x, y) = xy(f, point(s, u + 0.5 / W as f32, v + 0.5 / H as f32));
    f.ring_aa(x, y, 5.7, inks().text, 1.05, 4.1, 0.98, true);
    f.pixel_blip(x, y, inks().cool, inks().text, 1);
    let x = plot_x(c.m);
    line(f, (x, Y0), (x, Y1), inks().text, 0.64);
    let (x, y) = xy(f, (x, plot_y(area()[c.k][c.m])));
    f.ring_aa(x, y, 4.7, palette_inks()[c.k], 0.94, 2.4, 0.97, true);
    f.pixel_blip(x, y, palette_inks()[c.k], inks().text, 1);
    for j in 0..=32 {
        let t = j as f32 / 33.;
        let l = 0.648 + t * 0.251;
        let r = l + 0.251 / 33.;
        let v = if c.absolute {
            10. + t * 24.
        } else {
            -5. + t * 10.
        };
        quad(
            f,
            [(l, 0.701), (r, 0.701), (r, 0.722), (l, 0.722)],
            color(v, c.absolute),
            0.99,
        );
    }
}
fn current(st: &SceneState) -> Ctrl {
    Ctrl::read(st).resolved(st.tick)
}
fn labels(buf: &mut Buffer, r: Rect, c: Ctrl) {
    for (k, l) in TABS.into_iter().enumerate() {
        text_at(
            buf,
            r,
            (l + 0.028, 0.086),
            &format!("{} / {:+.2} C", PERIODS[k], area()[k][c.m]),
            if c.k == k {
                bold(MINT)
            } else {
                rgb(palette_inks()[k])
            },
        );
    }
    text_at(
        buf,
        r,
        (0.091, 0.683),
        "NINO 3.4 BOX / FIXED 1991-2020",
        fg(MUTED),
    );
    text_at(
        buf,
        r,
        (0.580, 0.697),
        if c.absolute { "10 C" } else { "-5 C" },
        fg(MUTED),
    );
    text_at(
        buf,
        r,
        (0.908, 0.697),
        if c.absolute { "34" } else { "+5" },
        fg(MUTED),
    );
    for (m, name) in MONTH.into_iter().enumerate() {
        text_at(
            buf,
            r,
            (plot_x(m) - 0.012, 0.922),
            name,
            if c.m == m { bold(MINT) } else { fg(MUTED) },
        );
    }
    text_at(buf, r, (0.063, 0.781), "3 C", fg(MUTED));
    text_at(buf, r, (0.069, 0.880), "0", fg(MUTED));
    text_at(
        buf,
        r,
        (0.105, 0.972),
        "NINO 3.4 MONTHLY ANOMALY   /   NOT OFFICIAL ONI OR RONI",
        fg(MUTED),
    );
}
fn receipt(c: Ctrl) -> String {
    let lat = 28 - 2 * (c.cell / W) as i32;
    let lon = 126 + 2 * (c.cell % W);
    let loc = format!(
        "{}{} {}{}",
        lat.abs(),
        if lat < 0 { 'S' } else { 'N' },
        if lon > 180 { 360 - lon } else { lon },
        if lon > 180 { 'W' } else { 'E' }
    );
    let s = match (observed(c.k, c.m, c.cell), delta(c.k, c.m, c.cell)) {
        (Some(s), Some(d)) => format!("SST {s:.2} C / ANOM {d:+.2} C"),
        (Some(s), None) => format!("SST {s:.2} C / NO CLIMATE CELL"),
        _ => "NO SST CELL".into(),
    };
    format!(" {loc} / {s}")
}
fn compact(buf: &mut Buffer, r: Rect, c: Ctrl) {
    let rows = display::readout(
        buf,
        r,
        &[
            &format!("{} / {}", PERIODS[c.k], MONTH[c.m]),
            &format!("NINO 3.4 {:+.2} C", area()[c.k][c.m]),
            receipt(c).trim(),
            "AREA VS 1991-2020",
            &format!("1997-98 {:+.2} C", area()[0][c.m]),
            &format!("2015-16 {:+.2} C", area()[1][c.m]),
            &format!("2023-24 {:+.2} C", area()[2][c.m]),
            "MONTHLY / NOT ONI",
        ],
    );
    let label = if c.absolute {
        "CELL SST / SEP-MAR"
    } else {
        "CELL ANOMALY / SEP-MAR"
    };
    display::categories(buf, rows, label, &MONTH, c.m, |m| {
        if c.absolute {
            observed(c.k, m, c.cell)
        } else {
            delta(c.k, m, c.cell)
        }
    });
}
pub(super) fn render(buf: &mut Buffer, r: Rect, st: &SceneState) {
    let c = current(st);
    let Some(plot) = Ctrl::canvas(r, st) else {
        return compact(buf, r, c);
    };
    let a = plot.area;
    let s = stage(st.camera);
    display::present(buf, a, TAG, (c, s.key()), |f| {
        native(f, c, s, st.camera.moving())
    });
    if let Some(r) = plot.summary {
        for (i, start) in TABS.into_iter().enumerate() {
            display::tag(
                buf,
                a,
                [start, 0.086, start + TAB_W],
                PERIODS[i],
                if i == c.k { MINT } else { MUTED },
            );
        }
        return compact(buf, r, c);
    }
    let measure = if c.absolute { "SST" } else { "SST ANOMALY" };
    display::header(
        buf,
        r,
        &format!(
            "TROPICAL PACIFIC   /   NOAA ERSST V6   /   RECONSTRUCTED {measure}   /   {}",
            display::mode(c.tour)
        ),
        &format!(
            "{} {}   /   NINO 3.4 {:+.2} C   /   1991-2020 REFERENCE",
            MONTH[c.m],
            SEP[c.k] + u16::from(c.m >= 4),
            area()[c.k][c.m]
        ),
        &format!("GRID CELL  {}", receipt(c)),
    );
    labels(buf, a, c);
    display::footer(
        buf,
        r,
        "STEMS SHOW ANOMALIES ALONG THE SELECTED LATITUDE   /   MAP CELLS ARE 2 BY 2 DEGREES",
    );
}
fn pick_norm(s: Stage, (x, y): P) -> Option<Pick> {
    if (0.041..0.132).contains(&y) {
        return TABS
            .iter()
            .position(|l| (*l..*l + TAB_W).contains(&x))
            .map(Pick::Season);
    }
    if let Some(i) = cell(s, (x, y)) {
        return Some(Pick::Cell(i));
    }
    if (X0 - 0.025..=X1 + 0.025).contains(&x) && (0.746..0.953).contains(&y) {
        return Some(Pick::Month(
            (((x - X0) / (X1 - X0) * 6.).round()).clamp(0., 6.) as usize,
        ));
    }
    None
}
pub(super) fn pick(hit: display::Hit, st: &SceneState) -> Option<Pick> {
    pick_norm(stage(st.camera), hit.point)
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn region_series_and_mask_match_archive() {
        let a = area();
        assert!(a.iter().flatten().all(|v| *v > 0. && *v < 3.5));
        assert!(a[0][3] > a[2][3]);
        assert!(observed(0, 3, 14 * W + 50).unwrap() > 26.);
        assert!((0..CELLS).any(|i| observed(0, 3, i).is_none()));
    }
    #[test]
    fn projection_click_returns_cell_no_interpolation() {
        let (r, c) = (6, 17);
        for yaw_off in [-1., 0., 1.] {
            let s = stage(OrbitCamera {
                yaw_off,
                ..Default::default()
            });
            for i in 0..CELLS {
                let p = point(
                    s,
                    (i % W) as f32 / W as f32 + 0.5 / W as f32,
                    (i / W) as f32 / H as f32 + 0.5 / H as f32,
                );
                assert_eq!(pick_norm(s, p), Some(Pick::Cell(i)));
            }
        }
        let mut ctl = Ctrl::default();
        ctl.action(WidgetOp::Tour, 30);
        assert_eq!(ctl.resolved(54).m, 4);
        ctl.set(Pick::Cell(r * W + c), 54);
        assert_eq!(ctl.resolved(500).m, 4);
    }
}
