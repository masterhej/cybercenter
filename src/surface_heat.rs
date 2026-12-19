//! Landsat 9 Collection 2 Level-2 land surface temperature, July 2024.
use crate::{
    holo::{
        self,
        cache::{self, BackdropKey},
        color_rgb,
        fb::PixelFb,
        kitty, stage25d,
    },
    keymap::WidgetOp,
    palette::Palette,
    scenes::SceneState,
    theme::{self, BAR, MINT, MUTED, TEAL, bold, fg, row, write},
};
use ratatui::{buffer::Buffer, layout::Rect, style::Style};

pub(crate) const URL: &str =
    "https://www.usgs.gov/landsat-missions/landsat-collection-2-surface-temperature";
const W: usize = 200;
const H: usize = 140;
const MISSING: i16 = i16::MIN;
const T_MIN: f32 = 350.;
const T_SPAN: f32 = 350.;
const DELTA: f32 = 100.;
const GRID: &[u8] = include_bytes!("providers/fixtures/surface_heat/las-vegas.bin");
const PLATE: [f32; 4] = [0.038, 0.13, 0.685, 0.80];
const PROFILE: [f32; 4] = [0.733, 0.565, 0.965, 0.769];
const MAP_DATES: [&str; 2] = ["JUL 08", "JUL 24"];
const MARKS: [(Pick, &str); 3] = [
    (Pick(77, 92), "LAS VEGAS STRIP"),
    (Pick(100, 112), "SUNSET PARK"),
    (Pick(137, 97), "WETLANDS PARK"),
];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Pick(usize, usize);

#[derive(Clone, Copy, Debug)]
pub(crate) struct Ctrl {
    mode: usize,
    cell: Pick,
    mark: usize,
}
impl Default for Ctrl {
    fn default() -> Self {
        Self {
            mode: 0,
            cell: MARKS[0].0,
            mark: 0,
        }
    }
}
impl Ctrl {
    pub fn pick(&mut self, cell: Pick) {
        self.cell = cell;
    }
    pub fn action(&mut self, op: WidgetOp) {
        match op {
            WidgetOp::Tab(d) => {
                self.cell.0 = self.cell.0.saturating_add_signed(isize::from(d)).min(W - 1)
            }
            WidgetOp::Item(d) => {
                self.cell.1 = self.cell.1.saturating_add_signed(isize::from(d)).min(H - 1)
            }
            WidgetOp::View => self.mode = (self.mode + 1) % 3,
            WidgetOp::Verb => {
                self.mark = (self.mark + 1) % MARKS.len();
                self.cell = MARKS[self.mark].0;
            }
            _ => {}
        }
    }
    fn caption(self) -> &'static str {
        match self.mode {
            0 => "JUL 08 / LANDSAT 9",
            1 => "JUL 24 / LANDSAT 9",
            _ => "JUL 24 MINUS JUL 08",
        }
    }
}

fn sample(plate: usize, Pick(x, y): Pick) -> Option<i16> {
    if plate >= 2 || x >= W || y >= H {
        return None;
    }
    let off = 8 + 2 * ((plate * H + y) * W + x);
    let v = i16::from_le_bytes(GRID.get(off..off + 2)?.try_into().ok()?);
    (v != MISSING).then_some(v)
}
fn value(mode: usize, cell: Pick) -> Option<i16> {
    if mode < 2 {
        sample(mode, cell)
    } else {
        Some(sample(1, cell)? - sample(0, cell)?)
    }
}
fn heat(p: &Palette, mode: usize, n: i16) -> [u8; 3] {
    if mode == 2 {
        let cold = color_rgb(p.primary);
        let hot = [255, 129, 34];
        let center = [23, 31, 53];
        return mix(
            center,
            if n < 0 { cold } else { hot },
            (f32::from(n).abs() / DELTA).min(1.),
        );
    }
    let stops = [
        [16, 35, 53],
        [41, 73, 134],
        [136, 45, 135],
        [241, 100, 41],
        [255, 231, 133],
    ];
    let heat = ((f32::from(n) - T_MIN) * 4. / T_SPAN).clamp(0., 4.);
    let i = (heat as usize).min(3);
    mix(stops[i], stops[i + 1], heat - i as f32)
}
fn mix(a: [u8; 3], b: [u8; 3], k: f32) -> [u8; 3] {
    std::array::from_fn(|i| (f32::from(a[i]) * (1. - k) + f32::from(b[i]) * k) as u8)
}

fn area(r: Rect) -> Option<Rect> {
    (r.width >= 88 && r.height >= 25).then(|| Rect::new(r.x, r.y + 2, r.width, r.height - 3))
}
fn coordinate(rect: [f32; 4], x: f32, y: f32) -> (f32, f32) {
    let [l, t, r, b] = rect;
    (l + (r - l) * x, t + (b - t) * y)
}
fn pixels(f: &PixelFb, (x, y): (f32, f32)) -> (f32, f32) {
    (x * f.w as f32, y * f.h as f32)
}
fn in_rect(rect: [f32; 4], x: f32, y: f32) -> Option<(f32, f32)> {
    let [l, t, r, b] = rect;
    ((l..r).contains(&x) && (t..b).contains(&y)).then(|| ((x - l) / (r - l), (y - t) / (b - t)))
}

fn map_point(f: &PixelFb, Pick(x, y): Pick) -> (f32, f32) {
    pixels(
        f,
        coordinate(
            PLATE,
            (x as f32 + 0.5) / W as f32,
            (y as f32 + 0.5) / H as f32,
        ),
    )
}

fn paint_plate(f: &mut PixelFb, p: &Palette, mode: usize) {
    let width = f.w as f32;
    let height = f.h as f32;
    let edge_x = |i| coordinate(PLATE, i as f32 / W as f32, 0.).0 * width;
    let edge_y = |j| coordinate(PLATE, 0., j as f32 / H as f32).1 * height;
    for y in 0..H {
        for x in 0..W {
            let shade = value(mode, Pick(x, y)).map_or_else(
                || {
                    if (x + y) % 6 < 2 {
                        [38, 43, 57]
                    } else {
                        [20, 25, 38]
                    }
                },
                |v| heat(p, mode, v),
            );
            for row in edge_y(y) as usize..edge_y(y + 1) as usize {
                f.blend_span_u8(row, edge_x(x) as usize, edge_x(x + 1) as usize, shade, 256);
            }
        }
    }
}

fn grid(f: &mut PixelFb, p: &Palette, rect: [f32; 4], divisions: usize) {
    let ink = color_rgb(p.edge);
    for i in 0..=divisions {
        let a = i as f32 / divisions as f32;
        f.line_aa(
            pixels(f, coordinate(rect, 0., a)),
            pixels(f, coordinate(rect, 1., a)),
            ink,
            0.72,
            1.7,
            0.68,
            false,
        );
        f.line_aa(
            pixels(f, coordinate(rect, a, 0.)),
            pixels(f, coordinate(rect, a, 1.)),
            ink,
            0.72,
            1.7,
            0.68,
            false,
        );
    }
}

fn legend(f: &mut PixelFb, p: &Palette, mode: usize) {
    let (x, y) = pixels(f, (0.05, 0.886));
    let n = (f.w as f32 * 0.57) as usize;
    for i in 0..n {
        let t = i as f32 / n as f32;
        let v = if mode == 2 {
            (2. * t - 1.) * DELTA
        } else {
            T_MIN + t * T_SPAN
        };
        for j in y as usize..y as usize + 7 {
            f.blend_span_u8(
                j,
                x as usize + i,
                x as usize + i + 1,
                heat(p, mode, v as i16),
                256,
            );
        }
    }
}

fn backdrop(f: &mut PixelFb, p: &Palette, mode: usize) {
    f.fill_bg(color_rgb(p.night_bg));
    paint_plate(f, p, mode);
    grid(f, p, PLATE, 6);
    grid(f, p, PROFILE, 4);
    legend(f, p, mode);
    stage25d::draw_chamber_frame(f, color_rgb(p.edge), color_rgb(p.primary));
}

fn profile(f: &mut PixelFb, p: &Palette, ctrl: Ctrl) {
    for (plate, color) in [p.secondary, p.warn].into_iter().enumerate() {
        let mut last = None;
        for x in 0..W {
            let at = sample(plate, Pick(x, ctrl.cell.1)).map(|n| {
                let t = ((f32::from(n) - T_MIN) / T_SPAN).clamp(0., 1.);
                pixels(f, coordinate(PROFILE, (x as f32 + 0.5) / W as f32, 1. - t))
            });
            if let (Some(a), Some(b)) = (last, at) {
                f.line_aa(a, b, color_rgb(color), 1.0, 2.1, 0.99, false);
            }
            last = at;
        }
    }
    let x = (ctrl.cell.0 as f32 + 0.5) / W as f32;
    let ink = color_rgb(p.reticle);
    f.line_aa(
        pixels(f, coordinate(PROFILE, x, 0.)),
        pixels(f, coordinate(PROFILE, x, 1.)),
        ink,
        0.7,
        1.6,
        0.9,
        false,
    );
}

fn reticle(f: &mut PixelFb, p: &Palette, ctrl: Ctrl) {
    let (x, y) = map_point(f, ctrl.cell);
    let c = color_rgb(p.reticle);
    let (l, r) = (f.w as f32 * PLATE[0], f.w as f32 * PLATE[2]);
    f.line_aa((l, y), (r, y), c, 0.68, 1.6, 0.52, false);
    for (cell, _) in MARKS {
        let (a, b) = map_point(f, cell);
        f.ring_aa(a, b, 4., color_rgb(p.warn), 0.72, 2.0, 0.78, false);
    }
    f.ring_aa(x, y, 9., c, 0.9, 3.2, 1., false);
    f.dot_glow(x, y, c, 1.7, 7., 0.94, true);
}

fn draw(f: &mut PixelFb, p: &Palette, ctrl: Ctrl) {
    let key = BackdropKey {
        tag: 997,
        w: f.w as u16,
        h: f.h as u16,
        pal_hash: holo::palette_hash(*p),
        params: ctrl.mode as u64,
    };
    cache::get_or_render(f, key, false, |f| backdrop(f, p, ctrl.mode));
    reticle(f, p, ctrl);
    profile(f, p, ctrl);
}

fn temp(n: Option<i16>, delta: bool, ascii: bool) -> String {
    match n {
        Some(n) if delta => format!(
            "{:+.1} {}",
            f32::from(n) / 10.,
            if ascii { "C" } else { "°C" }
        ),
        Some(n) => format!(
            "{:.1} {}",
            f32::from(n) / 10.,
            if ascii { "C" } else { "°C" }
        ),
        None => "MASKED / NO DATA".into(),
    }
}
fn readouts(ctrl: Ctrl, ascii: bool) -> [String; 3] {
    std::array::from_fn(|i| {
        format!(
            "{}  {}",
            if i < 2 { MAP_DATES[i] } else { "CHANGE" },
            temp(value(i, ctrl.cell), i == 2, ascii)
        )
    })
}
fn mark(ctrl: Ctrl) -> &'static str {
    MARKS
        .iter()
        .find(|&&(p, _)| p == ctrl.cell)
        .map_or("SELECTED CELL", |m| m.1)
}
fn text(buf: &mut Buffer, a: Rect, x: f32, y: f32, s: &str, style: Style) {
    let left = (x * f32::from(a.width)) as u16;
    write(
        buf,
        Rect::new(
            a.x + left,
            a.y + (y * f32::from(a.height)) as u16,
            a.width - left,
            1,
        ),
        s,
        style,
    );
}

fn label_plate(buf: &mut Buffer, a: Rect, ctrl: Ctrl, readings: &[String; 3]) {
    text(buf, a, 0.038, 0.048, ctrl.caption(), bold(TEAL));
    text(buf, a, 0.733, 0.055, mark(ctrl), bold(TEAL));
    text(
        buf,
        a,
        0.733,
        0.106,
        &format!("GRID {:03}/{:03} / 250 M", ctrl.cell.0 + 1, ctrl.cell.1 + 1),
        fg(MUTED),
    );
    for (i, line) in readings.iter().enumerate() {
        text(buf, a, 0.733, 0.158 + i as f32 * 0.066, line, bold(MINT));
    }
    text(buf, a, 0.733, 0.491, "EAST-WEST PROFILE", bold(TEAL));
    let p = theme::pal();
    text(
        buf,
        a,
        0.733,
        0.785,
        "08 JUL",
        Style::default().fg(p.secondary),
    );
    text(buf, a, 0.834, 0.785, "24 JUL", Style::default().fg(p.warn));
    text(buf, a, 0.733, 0.871, "35–70 °C / SAME ROW", fg(MUTED));
    text(
        buf,
        a,
        0.050,
        0.824,
        "HATCH = MASKED     LAND SURFACE, NOT AIR",
        fg(MUTED),
    );
    let (lo, mid, hi) = if ctrl.mode == 2 {
        ("≤−10 °C", "0", "≥+10 °C")
    } else {
        ("≤35 °C", "52.5", "≥70 °C")
    };
    text(buf, a, 0.05, 0.937, lo, fg(MUTED));
    text(buf, a, 0.325, 0.937, mid, fg(MUTED));
    text(buf, a, 0.57, 0.937, hi, fg(MUTED));
}
fn compact(buf: &mut Buffer, r: Rect, ctrl: Ctrl, lines: &[String; 3]) {
    write(
        buf,
        row(r, 3),
        &format!(" {} | {}", mark(ctrl), ctrl.caption()),
        bold(TEAL),
    );
    for (i, line) in lines.iter().enumerate() {
        write(buf, row(r, i as u16 + 4), line, bold(MINT));
    }
    write(
        buf,
        row(r, 8),
        " A/D W/S Cursor  V Date/Difference  F Landmark",
        fg(MUTED),
    );
}
fn gpu(buf: &mut Buffer, r: Rect, st: &SceneState, ctrl: Ctrl, lines: &[String; 3]) -> bool {
    let Some(a) = area(r).filter(|_| !st.ascii && !st.reduced_color) else {
        return false;
    };
    let p = theme::pal();
    let sig = holo::sig_hash(&[
        997,
        ctrl.mode as u64,
        ctrl.cell.0 as u64,
        ctrl.cell.1 as u64,
        u64::from(holo::palette_hash(p)),
    ]);
    if !kitty::render_panel_raw(a, sig, |f| draw(f, &p, ctrl)) {
        return false;
    }
    holo::register_rect(a);
    label_plate(buf, a, ctrl, lines);
    write(
        buf,
        row(r, r.height - 1),
        " A/D W/S Cursor  Click Map/Profile  V Date/Difference  F Landmark",
        fg(MUTED),
    );
    true
}
pub(crate) fn render(buf: &mut Buffer, r: Rect, st: &SceneState) {
    let ctrl = st.tracking.map(|s| s.surface_heat).unwrap_or_default();
    theme::fill(buf, row(r, 0), BAR);
    write(buf, row(r, 0), " SURFACE HEAT ATLAS", bold(TEAL));
    write(
        buf,
        row(r, 1),
        " LAS VEGAS / JULY 2024 / LAND SURFACE, NOT AIR",
        fg(MUTED),
    );
    let lines = readouts(ctrl, st.ascii);
    if !gpu(buf, r, st, ctrl, &lines) {
        compact(buf, r, ctrl, &lines);
    }
}
pub(crate) fn pick(r: Rect, col: u16, y: u16, st: &SceneState) -> Option<Pick> {
    let a = area(r)?;
    if st.ascii
        || st.reduced_color
        || !kitty::runtime_caps().enabled()
        || !a.contains((col, y).into())
    {
        return None;
    }
    let x = (f32::from(col - a.x) + 0.5) / f32::from(a.width);
    let y = (f32::from(y - a.y) + 0.5) / f32::from(a.height);
    if let Some((x, y)) = in_rect(PLATE, x, y) {
        return Some(Pick((x * W as f32) as usize, (y * H as f32) as usize));
    }
    let ctrl = st.tracking.map(|s| s.surface_heat).unwrap_or_default();
    in_rect(PROFILE, x, y).map(|(x, _)| Pick((x * W as f32) as usize, ctrl.cell.1))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn fixture_and_controller_keep_observations_aligned() {
        assert_eq!(GRID.len(), 8 + 4 * W * H);
        assert_eq!(&GRID[..8], b"ST01\xc8\x00\x8c\x00");
        let mut c = Ctrl::default();
        let a = sample(0, c.cell).unwrap();
        let b = sample(1, c.cell).unwrap();
        assert!((200..700).contains(&a));
        assert!((200..700).contains(&b));
        assert_eq!(value(2, c.cell), Some(b - a));
        c.action(WidgetOp::View);
        assert_eq!(c.cell, MARKS[0].0);
        assert_eq!(c.mode, 1);
        c.action(WidgetOp::Verb);
        assert_eq!(c.cell, MARKS[1].0);
        c.action(WidgetOp::Tab(-1));
        assert_eq!(c.cell.0, MARKS[1].0.0 - 1);
        assert_eq!(sample(0, Pick(W, 0)), None);
    }
}
