//! Spitzer/IRS. All charts, cursors and picks use wavelength coordinates,
//! not bin indices. The upper relief compares shapes at individual scales.
use super::{
    comparison::{self as chart, Ink},
    display::{self, Hit, Pane, Point, Stage, inks, line, px, quad, tag},
    history::{Sample, Scale, cycle, nearest_by},
};
use crate::{
    asset_codec::inflate_zlib,
    holo::{
        fb::PixelFb,
        grid::Plot,
        stage25d::{Box3D, lerp_rgb},
    },
    input::OrbitCamera,
    keymap::WidgetOp,
    places::Place,
    scenes::SceneState,
    theme,
};
use ratatui::{buffer::Buffer, layout::Rect};
use std::{ops::Range, sync::LazyLock};

#[derive(Clone, Copy)]
pub(super) struct Group {
    pub places: &'static [Place],
    pub sources: &'static [&'static str],
}
pub(super) const SASS: Group = Group {
    places: PLACES,
    sources: &[
        "Spitzer Atlas of Stellar Spectra / Ardila et al. 2010 / NASA-IPAC IRSA",
        "https://doi.org/10.26131/IRSA184",
        "https://irsa.ipac.caltech.edu/data/SPITZER/SASS/overview.html",
        "https://irsa.ipac.caltech.edu/data_use_terms.html",
        "Mid-infrared spectra in janskys with source errors. Wavelengths in micrometres.",
        "The strip uses false color for wavelength and brightness for flux within this target.",
        "Each ridge spans one star's flux range. Neighbors follow catalog order. Lower chart is in Jy.",
        "A/D selects a bin, W/S selects a star. V expands the chart. F selects peak flux.",
    ],
};
pub(super) const KEYS: crate::keymap::WidgetKeys =
    super::keys("Bin", "Star", "Chart", "Peak", Some("Zoom"));
const ORDERS: [&str; 4] = ["SL2", "SL1", "LL2", "LL1"];
struct Target {
    range: Range<usize>,
    observed: &'static str,
}
include!(concat!(
    env!("WORLDDATA_FIXTURES_DIR"),
    "/atlas/spectra.inc"
));

#[derive(Clone, Copy)]
struct Bin {
    order: usize,
    wave: f64,
    flux: f64,
    error: f64,
}
impl Bin {
    fn bounds(self) -> Sample {
        Sample {
            value: self.flux as f32,
            low: (self.flux - self.error) as f32,
            high: (self.flux + self.error) as f32,
        }
    }
}
static DATA: LazyLock<Vec<Bin>> = LazyLock::new(|| {
    let raw = inflate_zlib(include_bytes!(concat!(
        env!("WORLDDATA_FIXTURES_DIR"),
        "/atlas/spectra.z"
    )));
    let (bins, tail) = raw.as_chunks::<25>();
    assert!(tail.is_empty());
    bins.iter()
        .map(|row| {
            let n = |i: usize| f64::from_le_bytes(row[i..i + 8].try_into().unwrap());
            Bin {
                order: row[0] as usize,
                wave: n(1),
                flux: n(9),
                error: n(17),
            }
        })
        .collect()
});
fn bins(i: usize) -> &'static [Bin] {
    &DATA[TARGETS[i].range.clone()]
}
fn nearest(data: &[Bin], wave: f64) -> usize {
    nearest_by(data, wave, |p| p.wave)
}
fn peak(i: usize) -> usize {
    bins(i)
        .iter()
        .enumerate()
        .max_by(|a, b| a.1.flux.total_cmp(&b.1.flux))
        .unwrap()
        .0
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub(crate) struct State {
    home: Option<usize>,
    site: usize,
    cursor: usize,
    zoom: u8,
    pub flat: bool,
    pub(super) tour: Option<u64>,
}
impl State {
    pub(super) fn place(self) -> usize {
        self.site
    }
    pub(super) fn retarget(&mut self, g: Group, index: usize) {
        let was = self.current().wave;
        let first = self.home.is_none();
        self.site = index.min(g.places.len() - 1);
        self.home = Some(self.site);
        self.cursor = if first {
            peak(self.site)
        } else {
            nearest(bins(self.site), was)
        };
        self.tour = None;
    }
    pub(super) fn locate(&mut self, g: Group, index: usize) {
        if self.home != Some(index) {
            self.retarget(g, index)
        }
    }
    fn current(self) -> Bin {
        bins(self.site)[self.cursor]
    }
    fn at(mut self, tick: u64) -> Self {
        self.cursor = chart::tour(self.cursor, bins(self.site).len(), self.tour, tick, 6);
        self
    }
    pub(super) fn action(&mut self, g: Group, op: WidgetOp, tick: u64) {
        *self = self.at(tick);
        self.tour = (op == WidgetOp::Tour && self.tour.is_none()).then_some(tick);
        match op {
            WidgetOp::Tab(d) => {
                self.cursor = chart::stepped(self.cursor, d as isize, bins(self.site).len())
            }
            WidgetOp::Item(d) => {
                let prev = self.current().wave;
                self.site = cycle(self.site, d, g.places.len());
                self.cursor = nearest(bins(self.site), prev);
            }
            WidgetOp::Verb => self.cursor = peak(self.site),
            WidgetOp::Zoom(d) => self.zoom = self.zoom.saturating_add_signed(d).min(4),
            WidgetOp::View => self.flat = !self.flat,
            _ => {}
        }
    }
    pub(super) fn pick(self, _: Group, hit: Hit, st: &SceneState) -> Option<Self> {
        let mut s = self.at(st.tick);
        s.tour = None;
        let v = View::new(s, st.camera);
        if let Some((u, _)) = STRIP.hit(hit.point) {
            s.cursor = nearest(bins(s.site), v.full.wave(u));
        } else if let Some((u, _)) = v.plot.hit(hit.point) {
            s.cursor = nearest(bins(s.site), v.window.wave(u));
        } else if !s.flat {
            (s.site, s.cursor) = v.pick(hit.point)?;
        } else {
            return None;
        }
        Some(s)
    }
    pub(super) fn render(
        self,
        _: Group,
        b: &mut Buffer,
        r: Rect,
        st: &SceneState,
        plot: Option<Plot>,
        key: u16,
    ) {
        let s = self.at(st.tick);
        let v = View::new(s, st.camera);
        let Some(plot) = plot else {
            return v.compact(b, r);
        };
        display::present(b, plot.area, key, (s, v.stage.key()), |f| v.draw(f));
        v.labels(b, plot.area);
        if let Some(a) = plot.summary {
            return v.compact(b, a);
        }
        let [name, flux, extra] = v.lines(false);
        display::header(b, r, &name, &flux, &extra);
        let text = if s.flat {
            "Flux density in Jy   /   Band = reported error   /   Strip = false color by wavelength"
        } else {
            "Five nearby catalog entries, scaled separately   /   Front = selected   /   Flux and error below"
        };
        display::footer(b, r, text);
    }
}
#[derive(Clone, Copy)]
struct Window(f64, f64);
impl Window {
    fn uv(self, w: f64) -> f32 {
        ((w - self.0) / (self.1 - self.0)) as f32
    }
    fn wave(self, u: f32) -> f64 {
        self.0 + (self.1 - self.0) * u as f64
    }
    fn zoom(self, center: f64, n: u8) -> Self {
        if n == 0 {
            return self;
        }
        let w = (self.1 - self.0) / (1 << n) as f64;
        let lo = (center - 0.5 * w).clamp(self.0, self.1 - w);
        Self(lo, lo + w)
    }
}
const STRIP: Pane = Pane(0.055, 0.875, 0.955, 0.939);
struct View {
    s: State,
    full: Window,
    window: Window,
    plot: Pane,
    scale: Scale,
    data: &'static [Bin],
    stage: Stage,
}
fn qty(val: f64) -> String {
    if val != 0. && val.abs() < 0.001 {
        format!("{val:.2e}")
    } else {
        format!("{val:.5}")
    }
}
impl View {
    fn new(s: State, cam: OrbitCamera) -> Self {
        let all = bins(s.site);
        let full = Window(all[0].wave, all.last().unwrap().wave);
        let window = full.zoom(s.current().wave, s.zoom);
        let lo = all.partition_point(|p| p.wave < window.0 - 1e-8);
        let hi = all.partition_point(|p| p.wave <= window.1 + 1e-8);
        let data = &all[lo..hi];
        let scale = Scale::of(data.iter().map(|v| v.bounds())).unwrap();
        let plot = Pane(0.055, if s.flat { 0.10 } else { 0.548 }, 0.955, 0.831);
        let stage = Stage::fit(
            -0.195 + cam.yaw_off,
            (0.43 + cam.pitch_off).clamp(0.22, 0.94),
            Box3D::new(-2.4, 2.4, 0., 1.05, -1.1, 1.1),
            [0.05, 0.019, 0.947, 0.464],
        );
        Self {
            s,
            full,
            window,
            plot,
            scale,
            data,
            stage,
        }
    }
    fn lines(&self, small: bool) -> [String; 3] {
        let s = self.s;
        let p = PLACES[s.site];
        let b = s.current();
        let band = ORDERS[b.order];
        let level = 1 << s.zoom;
        let flux = format!("{} +/- {} Jy", qty(b.flux), qty(b.error));
        if small {
            return [
                format!("{}  {}  /  {band}", p.name, p.region),
                format!("{:.5} um   {level}x", b.wave),
                flux,
            ];
        }
        [
            format!(
                "{}   /   {}   /   SPITZER IRS   {}",
                p.name, p.region, TARGETS[s.site].observed
            ),
            format!("{:.5} um   {band}   |   {flux}", b.wave),
            format!(
                "Target {}/{}   |   Bin {}/{}   |   {level}x  {:.2}-{:.2} um   {}",
                s.site + 1,
                TARGETS.len(),
                s.cursor + 1,
                bins(s.site).len(),
                self.window.0,
                self.window.1,
                display::mode(s.tour)
            ),
        ]
    }
    fn compact(&self, b: &mut Buffer, r: Rect) {
        let [x, y, z] = self.lines(r.height <= 3);
        let mut a = display::readout(b, r, &[&x, &y, &z]);
        if !self.s.flat && a.width >= 36 && a.height >= 11 {
            self.text_ridges(b, a);
            a.y += 6;
            a.height -= 6;
        }
        display::scatter(
            b,
            a,
            "Flux Jy",
            self.data.len(),
            nearest(self.data, self.s.current().wave),
            |i| self.window.uv(self.data[i].wave),
            |i| Some(self.data[i].flux as f32),
        );
    }
    fn text_ridges(&self, b: &mut Buffer, a: Rect) {
        let k = theme::pal();
        theme::write(
            b,
            theme::row(a, 0),
            "Full spectra / independent scales",
            theme::bold(k.secondary),
        );
        let n = usize::from(a.width) - 17;
        for (i, star, scale) in self.ridges() {
            let mut line = vec![0u8; n];
            for bin in bins(star) {
                let u = (bin.wave as f32 - 5.) / 30.;
                let col = chart::nearest(u.clamp(0., 1.), n);
                let level = (scale.fraction(bin.flux as f32) * 8.).round() as u8;
                // Keep narrow peaks even when several bins share one column.
                line[col] = line[col].max(1 + level);
            }
            let trace: String = line
                .into_iter()
                .map(|v| b" ._-~=+*#@"[v as usize] as char)
                .collect();
            let label = format!("{:<16.16} {trace}", PLACES[star].name);
            let style = if star == self.s.site {
                theme::bold(k.primary)
            } else {
                theme::fg(k.secondary)
            };
            theme::write(b, theme::row(a, i as u16 + 1), &label, style);
        }
    }
    fn ridges(&self) -> impl Iterator<Item = (usize, usize, Scale)> {
        let start = self.s.site.saturating_sub(2).min(TARGETS.len() - 5);
        let selected = self.s.site;
        (start..start + 5)
            .filter(move |&i| i != selected)
            .chain([selected])
            .enumerate()
            .map(|(i, star)| {
                let scale =
                    Scale::of(bins(star).iter().map(|p| Sample::exact(p.flux as f32))).unwrap();
                (i, star, scale)
            })
    }
    fn ridge(&self, i: usize, b: Bin, scale: Scale) -> Point {
        self.stage.at(
            ((b.wave as f32 - 5.) / 30. - 0.5) * 4.8,
            scale.fraction(b.flux as f32),
            -1.1 + i as f32 * 0.55,
        )
    }
    fn pick(&self, p: Point) -> Option<(usize, usize)> {
        let mut best = 0.046_f32.powi(2);
        let mut result = None;
        for (i, star, scale) in self.ridges() {
            for (j, &b) in bins(star).iter().enumerate() {
                let (x, y) = self.ridge(i, b, scale);
                let d = (x - p.0).powi(2) + (y - p.1).powi(2);
                if d < best {
                    result = Some((star, j));
                    best = d;
                }
            }
        }
        result
    }
}

fn wavelength_ink(t: f32) -> Ink {
    let k = inks();
    let colors = [k.violet, k.blue, k.cool, k.primary, k.warm, k.alert];
    let x = t.clamp(0., 1.) * 4.999;
    let i = x as usize;
    lerp_rgb(colors[i], colors[i + 1], x - i as f32)
}
impl View {
    fn draw(&self, f: &mut PixelFb) {
        if !self.s.flat {
            self.relief(f);
        }
        chart::frame(f, self.plot, 8, 4);
        self.spectrum(f);
        self.strip(f);
    }
    fn relief(&self, f: &mut PixelFb) {
        let k = inks();
        let colors = [k.blue, k.violet, k.warm, k.cool, k.primary];
        for (i, star, scale) in self.ridges() {
            let mut prev = None;
            let mut low = None;
            for (j, &b) in bins(star).iter().enumerate() {
                let at = self.ridge(i, b, scale);
                let base = self.ridge(
                    i,
                    Bin {
                        flux: scale.min as f64,
                        ..b
                    },
                    scale,
                );
                let color = if star == self.s.site {
                    wavelength_ink(self.full.uv(b.wave))
                } else {
                    colors[i]
                };
                if let (Some(a), Some(bottom)) = (prev, low) {
                    quad(f, [a, at, base, bottom], lerp_rgb(k.bed, color, 0.26), 0.88);
                    f.line_aa(px(f, a), px(f, at), color, 1.24, 2., 0.93, true);
                }
                if j.is_multiple_of(5) {
                    line(f, base, at, color, 0.36);
                }
                prev = Some(at);
                low = Some(base);
            }
            if star == self.s.site {
                chart::gem(f, self.ridge(i, self.s.current(), scale), k.frost);
            }
        }
    }
    fn spectrum(&self, f: &mut PixelFb) {
        let k = inks();
        let u = |b: Bin| self.window.uv(b.wave).clamp(0., 1.);
        let at = |b: Bin, d: f64| {
            self.plot
                .pt(u(b), self.scale.y((b.flux + d * b.error) as f32))
        };
        for pair in self.data.windows(2) {
            let (a, b) = (pair[0], pair[1]);
            let ink = wavelength_ink(self.full.uv(a.wave));
            if a.order != b.order {
                line(
                    f,
                    self.plot.pt(u(b), 0.),
                    self.plot.pt(u(b), 1.),
                    k.frost,
                    0.51,
                );
                continue;
            }
            quad(f, [at(a, -1.), at(a, 1.), at(b, 1.), at(b, -1.)], ink, 0.41);
            quad(
                f,
                [
                    at(a, 0.),
                    at(b, 0.),
                    self.plot.pt(u(b), 1.),
                    self.plot.pt(u(a), 1.),
                ],
                ink,
                0.12,
            );
            f.line_aa(
                px(f, at(a, 0.)),
                px(f, at(b, 0.)),
                ink,
                1.5,
                2.1,
                0.96,
                true,
            );
        }
        let current = self.s.current();
        chart::cursor(f, self.plot, u(current));
        line(f, at(current, -1.), at(current, 1.), k.text, 1.);
        chart::gem(f, at(current, 0.), k.text);
    }
    fn strip(&self, f: &mut PixelFb) {
        let k = inks();
        let [l, t, r, b] = STRIP.bounds(f);
        let all = bins(self.s.site);
        let peak = all[peak(self.s.site)].flux.max(f64::EPSILON);
        for x in l..r {
            let u = (x - l) as f32 / (r - l) as f32;
            let datum = all[nearest(all, self.full.wave(u))];
            let strength = (datum.flux / peak).clamp(0., 1.).sqrt() as f32;
            let hue = wavelength_ink(u);
            let ink = lerp_rgb(k.bed, hue, 0.14 + 0.86 * strength);
            for y in t..b {
                let [red, g, blue] = ink;
                f.set_px(x, y, red, g, blue, 255);
            }
        }
        for x in [self.window.0, self.window.1] {
            let u = self.full.uv(x);
            line(f, STRIP.pt(u, -0.18), STRIP.pt(u, 1.2), k.text, 1.);
        }
        chart::gem(
            f,
            STRIP.pt(self.full.uv(self.s.current().wave), 0.5),
            k.text,
        );
    }
    fn labels(&self, b: &mut Buffer, r: Rect) {
        if r.height < 7 {
            return;
        }
        let k = theme::pal();
        let y = self.plot.1 - 0.044;
        tag(
            b,
            r,
            [0., y, 0.27],
            &format!("{:.2} um", self.window.0),
            k.secondary,
        );
        tag(
            b,
            r,
            [0.73, y, 1.],
            &format!("{:.2} um", self.window.1),
            k.warn,
        );
        let mode = if self.s.flat {
            "FLUX  +/-  ERROR"
        } else {
            "FLUX  /  Jy"
        };
        tag(b, r, [0.275, y, 0.725], mode, k.text);
        if r.height > 12 {
            let label = format!(
                "{}  /  {} BINS",
                ORDERS[self.s.current().order],
                self.data.len()
            );
            tag(b, r, [0.20, 0.968, 0.80], &label, k.primary);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn full_catalog_uses_native_irregular_wavelengths_and_measured_errors() {
        assert_eq!((TARGETS.len(), DATA.len()), (159, 50659));
        let mut s = State::default();
        s.locate(SASS, 0);
        assert_eq!(s.current().wave, 6.94104);
        assert_eq!(s.current().flux, 0.08749);
        assert_eq!(s.current().error, 0.00264);
        for i in 0..TARGETS.len() {
            let all = bins(i);
            assert!(all.windows(2).all(|p| p[0].wave < p[1].wave));
            assert!(
                all.iter()
                    .all(|b| b.order < 4 && b.error >= 0. && b.flux.is_finite())
            );
            s.retarget(SASS, i);
            for edge in [0, all.len() - 1] {
                s.cursor = edge;
                s.zoom = 4;
                let v = View::new(s, OrbitCamera::default());
                assert!(v.data.len() > 1);
                assert!(
                    (v.window.uv(s.current().wave) - if edge == 0 { 0. } else { 1. }).abs() < 1e-5
                );
            }
        }
    }
    #[test]
    fn cursor_moves_between_targets_without_reverting_to_the_home_target() {
        let mut s = State::default();
        s.locate(SASS, 0);
        let first = s.current().wave;
        s.action(SASS, WidgetOp::Item(1), 0);
        s.locate(SASS, 0);
        assert_eq!((s.site, s.current().wave), (1, first));
    }
}
