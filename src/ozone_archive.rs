//! NASA Ozone Watch archived browse plates and daily Antarctic summaries.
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
use std::{io::Cursor, sync::OnceLock};

pub(crate) const URL: &str =
    "https://ozonewatch.gsfc.nasa.gov/meteorology/ozone_2023_MERRA2_SH.html";
const N: usize = 61;
const MAP_DAYS: [usize; 5] = [0, 9, 20, 30, 49];
const SOURCE: &[u8] = include_bytes!("providers/fixtures/ozone_archive/daily.bin");
const PLATES: &[u8] = include_bytes!("providers/fixtures/ozone_archive/maps.bin");
const CHART: [f32; 4] = [0.088, 0.742, 0.919, 0.915];
const MAP_COLS: [f32; 2] = [0.187, 0.491];
const MAP_Y: f32 = 0.359;
const LEGEND: usize = 369;
const YEAR: [&str; 2] = ["2019", "2023"];
type Point = (f32, f32);

#[derive(Clone, Copy, Debug)]
pub(crate) enum Pick {
    Chart(usize),
    MapDate,
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct Ctrl {
    map: usize,
    day: usize,
    minimum: bool,
    since: Option<u64>,
}
impl Default for Ctrl {
    fn default() -> Self {
        Self {
            map: 2,
            day: 20,
            minimum: false,
            since: None,
        }
    }
}
impl Ctrl {
    fn day(self, tick: u64) -> usize {
        (self.day
            + self
                .since
                .map_or(0, |s| (tick.saturating_sub(s) / 48 % N as u64) as usize))
            % N
    }
    pub fn pick(&mut self, p: Pick) {
        self.since = None;
        self.day = match p {
            Pick::Chart(d) => d.min(N - 1),
            Pick::MapDate => MAP_DAYS[self.map],
        };
    }
    pub fn action(&mut self, op: WidgetOp, tick: u64) {
        let d = self.day(tick);
        match op {
            WidgetOp::Item(dir) => {
                self.pick(Pick::Chart(d.saturating_add_signed(isize::from(dir))))
            }
            WidgetOp::Zoom(dir) => {
                self.pick(Pick::Chart(d.saturating_add_signed(isize::from(dir) * 7)))
            }
            WidgetOp::View => self.minimum = !self.minimum,
            WidgetOp::Verb => {
                self.map = (self.map + 1) % MAP_DAYS.len();
                self.pick(Pick::MapDate);
            }
            WidgetOp::Tour => {
                self.day = d;
                self.since = self.since.is_none().then_some(tick);
            }
            _ => {}
        }
    }
}

fn sample(year: usize, day: usize, minimum: bool) -> Option<f32> {
    if year >= 2 || day >= N {
        return None;
    }
    let i = 4 + 4 * (year * N + day) + 2 * usize::from(minimum);
    let v = i16::from_le_bytes(SOURCE.get(i..i + 2)?.try_into().ok()?);
    (v != i16::MIN).then(|| f32::from(v) / if minimum { 10. } else { 100. })
}

fn day_name(d: usize) -> String {
    if d < 30 {
        format!("SEP {:02}", d + 1)
    } else {
        format!("OCT {:02}", d - 29)
    }
}

fn decoded() -> &'static [Vec<u8>] {
    static MAPS: OnceLock<Vec<Vec<u8>>> = OnceLock::new();
    MAPS.get_or_init(|| parse_plates().unwrap_or_default())
}
fn parse_plates() -> Option<Vec<Vec<u8>>> {
    let mut body = PLATES.strip_prefix(b"OZM1")?;
    let mut all = Vec::with_capacity(10);
    for _ in 0..(2 * MAP_DAYS.len()) {
        let len = u32::from_le_bytes(body.get(..4)?.try_into().ok()?) as usize;
        let data = body.get(4..4 + len)?;
        body = body.get(4 + len..)?;
        let rgb = jpeg_decoder::Decoder::new(Cursor::new(data))
            .decode()
            .ok()?;
        if rgb.len() != 256 * 256 * 3 {
            return None;
        }
        all.push(rgb);
    }
    (body.len() == LEGEND * 3).then_some(all)
}
fn xy(f: &PixelFb, x: f32, y: f32) -> Point {
    (f.w as f32 * x, f.h as f32 * y)
}
fn line(f: &mut PixelFb, a: Point, b: Point, ink: [u8; 3], alpha: f32) {
    f.line_aa(a, b, ink, 0.8, 2.1, alpha, false);
}
fn area(r: Rect) -> Option<Rect> {
    (r.width >= 90 && r.height >= 27).then(|| Rect::new(r.x, r.y + 2, r.width, r.height - 3))
}
fn map_radius(w: f32, h: f32) -> f32 {
    (w * 0.128).min(h * 0.25)
}

fn photo(f: &mut PixelFb, p: &Palette, col: f32, year: usize, map: usize) {
    let (cx, cy) = xy(f, col, MAP_Y);
    let r = map_radius(f.w as f32, f.h as f32);
    let ink = color_rgb(if year == 0 { p.secondary } else { p.warn });
    if let Some(rgb) = decoded().get(map * 2 + year) {
        raster(f, (cx, cy), r, rgb);
    }
    f.ring_aa(cx, cy, r, ink, 1.05, 3.2, 0.94, false);
    f.ring_aa(cx, cy, r + 5.0, ink, 0.68, 1.55, 0.39, false);
}
fn raster(f: &mut PixelFb, (cx, cy): Point, r: f32, src: &[u8]) {
    for y in (cy - r).ceil() as usize..(cy + r).floor() as usize {
        let dy = (y as f32 + 0.5 - cy) / r;
        let dx = r * (1. - dy * dy).max(0.).sqrt();
        let sy = ((dy + 1.) * 128.).clamp(0., 255.) as usize;
        for x in (cx - dx).ceil() as usize..(cx + dx).floor() as usize {
            let sx = (((x as f32 + 0.5 - cx) / r + 1.) * 128.).clamp(0., 255.) as usize;
            let i = (sy * 256 + sx) * 3;
            f.blend_over(x, y, [src[i], src[i + 1], src[i + 2]], 1.);
        }
    }
}

fn chart_v(v: f32, minimum: bool) -> f32 {
    if minimum {
        ((v - 80.) / 240.).clamp(0., 1.)
    } else {
        (v / 30.).clamp(0., 1.)
    }
}
fn chart_xy(f: &PixelFb, d: f32, v: f32) -> Point {
    let [l, t, r, b] = CHART;
    xy(f, l + d * (r - l), b - v * (b - t))
}
fn trace(f: &mut PixelFb, p: &Palette, year: usize, minimum: bool) {
    let c = color_rgb(if year == 0 { p.secondary } else { p.warn });
    let mut last = None;
    for d in 0..N {
        let at = sample(year, d, minimum)
            .map(|v| chart_xy(f, d as f32 / (N - 1) as f32, chart_v(v, minimum)));
        if let (Some(a), Some(b)) = (last, at) {
            f.line_aa(a, b, c, 1.1, 2.7, 0.96, false);
        }
        last = at;
    }
}
fn chart(f: &mut PixelFb, p: &Palette, minimum: bool) {
    let edge = color_rgb(p.edge);
    for i in 0..=4 {
        let j = i as f32 / 4.;
        line(f, chart_xy(f, 0., j), chart_xy(f, 1., j), edge, 0.7);
        line(f, chart_xy(f, j, 0.), chart_xy(f, j, 1.), edge, 0.7);
    }
    if minimum {
        let y = chart_v(220., true);
        for i in (0..30).step_by(2) {
            line(
                f,
                chart_xy(f, i as f32 / 30., y),
                chart_xy(f, (i + 1) as f32 / 30., y),
                color_rgb(p.reticle),
                0.54,
            );
        }
    }
    trace(f, p, 0, minimum);
    trace(f, p, 1, minimum);
}
fn legend(f: &mut PixelFb) {
    let (x, y) = xy(f, 0.695, 0.551);
    let len = (f.w as f32 * 0.258) as usize;
    for i in 0..len {
        let offset = PLATES.len() - LEGEND * 3 + (i * LEGEND / len) * 3;
        let ink = [PLATES[offset], PLATES[offset + 1], PLATES[offset + 2]];
        for j in y as usize..y as usize + 6 {
            f.blend_span_u8(j, x as usize + i, x as usize + i + 1, ink, 256);
        }
    }
}
fn backdrop(f: &mut PixelFb, p: &Palette, c: Ctrl) {
    f.fill_bg(color_rgb(p.night_bg));
    for (yr, col) in MAP_COLS.into_iter().enumerate() {
        photo(f, p, col, yr, c.map);
    }
    chart(f, p, c.minimum);
    legend(f);
    stage25d::draw_chamber_frame(f, color_rgb(p.edge), color_rgb(p.primary));
}
fn draw(f: &mut PixelFb, p: &Palette, c: Ctrl, day: usize) {
    let key = BackdropKey {
        tag: 998,
        w: f.w as u16,
        h: f.h as u16,
        pal_hash: holo::palette_hash(*p),
        params: (c.map * 2 + usize::from(c.minimum)) as u64,
    };
    cache::get_or_render(f, key, false, |f| backdrop(f, p, c));
    let x = day as f32 / (N - 1) as f32;
    line(
        f,
        chart_xy(f, x, 0.),
        chart_xy(f, x, 1.),
        color_rgb(p.reticle),
        0.93,
    );
    for year in 0..2 {
        if let Some(v) = sample(year, day, c.minimum) {
            let (a, b) = chart_xy(f, x, chart_v(v, c.minimum));
            f.dot_glow(
                a,
                b,
                color_rgb(if year == 0 { p.secondary } else { p.warn }),
                2.4,
                6.5,
                1.,
                true,
            );
        }
    }
}

fn unit(v: Option<f32>, min: bool) -> String {
    match v {
        Some(x) if min => format!("{x:.0} DU"),
        Some(x) => format!("{x:.2} M km2"),
        None => "NO VALID READING".into(),
    }
}
fn labels(day: usize, min: bool) -> [String; 2] {
    std::array::from_fn(|i| format!("{}  {}", YEAR[i], unit(sample(i, day, min), min)))
}
fn txt(buf: &mut Buffer, a: Rect, x: f32, y: f32, s: &str, style: Style) {
    let col = (x * f32::from(a.width)) as u16;
    write(
        buf,
        Rect::new(
            a.x + col,
            a.y + (y * f32::from(a.height)) as u16,
            a.width - col,
            1,
        ),
        s,
        style,
    );
}
fn canvas_labels(buf: &mut Buffer, a: Rect, c: Ctrl, day: usize, v: &[String; 2]) {
    let p = theme::pal();
    txt(
        buf,
        a,
        0.072,
        0.051,
        &format!("2019 / {}", day_name(MAP_DAYS[c.map])),
        Style::default().fg(p.secondary),
    );
    txt(
        buf,
        a,
        0.377,
        0.051,
        &format!("2023 / {}", day_name(MAP_DAYS[c.map])),
        Style::default().fg(p.warn),
    );
    txt(
        buf,
        a,
        0.694,
        0.094,
        &format!("CURSOR / {}", day_name(day)),
        bold(TEAL),
    );
    txt(
        buf,
        a,
        0.694,
        0.196,
        &v[0],
        Style::default().fg(p.secondary),
    );
    txt(buf, a, 0.694, 0.267, &v[1], Style::default().fg(p.warn));
    txt(
        buf,
        a,
        0.694,
        0.361,
        if c.minimum {
            "MINIMUM TOTAL OZONE"
        } else {
            "AREA BELOW 220 DU"
        },
        bold(MINT),
    );
    txt(buf, a, 0.694, 0.486, "MAP COLORS / TOTAL DU", fg(MUTED));
    txt(buf, a, 0.694, 0.582, "0", fg(MUTED));
    txt(buf, a, 0.762, 0.582, "220", fg(MUTED));
    txt(buf, a, 0.924, 0.582, "700", fg(MUTED));
    txt(
        buf,
        a,
        0.087,
        0.666,
        if c.minimum {
            "DAILY MINIMUM / 80 TO 320 DU"
        } else {
            "DAILY AREA / 0 TO 30 MILLION KM2"
        },
        bold(TEAL),
    );
    txt(
        buf,
        a,
        0.715,
        0.666,
        if c.since.is_some() {
            "[TOUR]"
        } else {
            "[LOCK]"
        },
        bold(MINT),
    );
    txt(buf, a, 0.085, 0.947, "SEP 01", fg(MUTED));
    txt(buf, a, 0.481, 0.947, "OCT 01", fg(MUTED));
    txt(buf, a, 0.870, 0.947, "OCT 31", fg(MUTED));
}
fn compact(buf: &mut Buffer, r: Rect, c: Ctrl, day: usize, v: &[String; 2]) {
    let metric = if c.minimum {
        "MINIMUM TOTAL OZONE"
    } else {
        "AREA BELOW 220 DU"
    };
    write(
        buf,
        row(r, 3),
        &format!(" {} / {}", day_name(day), metric),
        bold(TEAL),
    );
    write(buf, row(r, 4), &v[0], bold(MINT));
    write(buf, row(r, 5), &v[1], bold(MINT));
    write(
        buf,
        row(r, 7),
        " W/S Day  +/- Week  V Area/Min  F Map Date  T Tour",
        fg(MUTED),
    );
}
fn gpu(buf: &mut Buffer, r: Rect, st: &SceneState, c: Ctrl, day: usize, v: &[String; 2]) -> bool {
    let Some(a) = area(r).filter(|_| !st.ascii && !st.reduced_color) else {
        return false;
    };
    let p = theme::pal();
    let sig = holo::sig_hash(&[
        998,
        c.map as u64,
        c.minimum as u64,
        day as u64,
        holo::palette_hash(p) as u64,
    ]);
    if !kitty::render_panel_raw(a, sig, |f| draw(f, &p, c, day)) {
        return false;
    }
    holo::register_rect(a);
    canvas_labels(buf, a, c, day, v);
    write(
        buf,
        row(r, r.height - 1),
        " W/S Day  +/- Week  V Area/Min  F Map Date  T Tour  Click Chart/Map",
        fg(MUTED),
    );
    true
}
pub(crate) fn render(buf: &mut Buffer, r: Rect, st: &SceneState) {
    let c = st.tracking.map(|s| s.ozone_archive).unwrap_or_default();
    theme::fill(buf, row(r, 0), BAR);
    write(buf, row(r, 0), " ANTARCTIC OZONE ARCHIVE", bold(TEAL));
    write(
        buf,
        row(r, 1),
        " NASA OZONE WATCH / OBSERVATIONS WITH ASSIMILATED FILL",
        fg(MUTED),
    );
    let day = c.day(st.tick);
    let v = labels(day, c.minimum);
    if !gpu(buf, r, st, c, day, &v) {
        compact(buf, r, c, day, &v);
    }
}
pub(crate) fn pick(r: Rect, x: u16, y: u16, st: &SceneState) -> Option<Pick> {
    let a = area(r)?;
    if st.ascii
        || st.reduced_color
        || !kitty::runtime_caps().enabled()
        || !a.contains((x, y).into())
    {
        return None;
    }
    let x = (f32::from(x - a.x) + 0.5) / f32::from(a.width);
    let y = (f32::from(y - a.y) + 0.5) / f32::from(a.height);
    let [l, t, right, b] = CHART;
    if (l..=right).contains(&x) && (t..=b).contains(&y) {
        return Some(Pick::Chart(
            ((x - l) / (right - l) * (N - 1) as f32).round() as usize,
        ));
    }
    // Terminal cells are nominally twice as tall as they are wide; keep
    // the hit region within the visible disk on typical aspect ratios.
    let w = f32::from(a.width);
    let h = f32::from(a.height) * 2.;
    let r = map_radius(w, h) * 0.90;
    MAP_COLS
        .into_iter()
        .any(|cx| ((x - cx) * w).hypot((y - MAP_Y) * h) < r)
        .then_some(Pick::MapDate)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn archive_presents_two_real_plates_and_reports_for_each_date() {
        assert_eq!(&SOURCE[..4], b"OZT1");
        assert_eq!(SOURCE.len(), 4 + 2 * N * 4);
        assert_eq!(decoded().len(), 10);
        assert_eq!(sample(0, 20, false), Some(6.16));
        assert_eq!(sample(1, 20, false), Some(25.96));
        assert!(sample(1, 20, true).is_some());
    }
    #[test]
    fn chart_moves_without_changing_the_map_and_tour_can_lock() {
        let mut c = Ctrl::default();
        c.pick(Pick::Chart(30));
        assert_eq!(c.day(10), 30);
        assert_eq!(MAP_DAYS[c.map], 20);
        c.action(WidgetOp::Tour, 100);
        assert_eq!(c.day(196), 32);
        c.action(WidgetOp::Tour, 196);
        assert_eq!(c.day(250), 32);
        c.pick(Pick::MapDate);
        assert_eq!(c.day(280), 20);
        c.action(WidgetOp::Verb, 300);
        assert_eq!(c.day(300), 30);
        assert_eq!(MAP_DAYS[c.map], 30);
    }
}
