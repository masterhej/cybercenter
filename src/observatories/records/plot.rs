//! The upper relief and lower charts share sample reduction and hit coordinates.
use super::*;

/// Retain both extrema in observation order. A missing observation or a
/// change of segment ends the column even if the next point shares its pixel.
struct Column {
    pixel: usize,
    low: Point,
    high: Point,
}

impl Column {
    fn add(&mut self, point: Point) {
        if point.1 < self.low.1 {
            self.low = point;
        }
        if point.1 >= self.high.1 {
            self.high = point;
        }
    }

    fn emit(self, out: &mut Vec<Option<Point>>) {
        let (a, b) = if self.low.0 <= self.high.0 {
            (self.low, self.high)
        } else {
            (self.high, self.low)
        };
        out.push(Some(a));
        if a != b {
            out.push(Some(b));
        }
    }
}

fn reduce(
    samples: impl Iterator<Item = (bool, Option<Point>)>,
    width: usize,
) -> Vec<Option<Point>> {
    let mut out = Vec::new();
    let mut current: Option<Column> = None;
    for (split, point) in samples {
        if (split || point.is_none())
            && let Some(column) = current.take()
        {
            column.emit(&mut out);
            out.push(None);
        }
        let Some(point) = point else { continue };
        let pixel = (point.0 * width as f32) as usize;
        if let Some(column) = &mut current
            && column.pixel == pixel
        {
            column.add(point);
            continue;
        }
        let next = Column {
            pixel,
            low: point,
            high: point,
        };
        if let Some(column) = current.replace(next) {
            column.emit(&mut out);
        }
    }
    if let Some(column) = current {
        column.emit(&mut out);
    }
    out
}

impl View {
    fn samples(&self, j: usize, width: usize) -> Vec<Option<Point>> {
        let series = &self.page.series[j];
        let scale = self.scales[j];
        let samples = self.window.clone().map(|i| {
            let point = series.values[i].map(|v| (self.u(i), scale.normal(v)));
            (self.break_before(j, i), point)
        });
        reduce(samples, width)
    }

    fn ink(&self, j: usize, u: f32) -> Ink {
        let k = inks();
        if self.page.shape == Shape::Lines {
            let x = &self.page.x;
            let left = x[self.window.start];
            return Self::spectral_color(left + u as f64 * (x[self.window.end - 1] - left));
        }
        if self.page.shape == Shape::Prism {
            let wheel = [k.violet, k.blue, k.cool, k.primary, k.warm, k.alert];
            let t = u * 5.;
            let idx = (t as usize).min(4);
            return lerp_rgb(wheel[idx], wheel[idx + 1], t - idx as f32);
        }
        let colors = [k.primary, k.warm, k.cool, k.violet, k.frost, k.alert];
        colors[j % colors.len()]
    }
    fn count(&self) -> usize {
        self.page.series.len()
    }
    fn depth(&self, j: usize) -> f32 {
        if self.count() == 1 {
            0.
        } else {
            chart::position(j, self.count()) * 1.86 - 0.93
        }
    }
    fn project(&self, j: usize, u: f32, v: f32) -> Point {
        let z = self.depth(j);
        if self.page.shape == Shape::Profile {
            self.stage.at((v - 0.5) * 4.9, (1. - u) * 1.23, z)
        } else {
            self.stage.at((u - 0.5) * 4.9, v * 1.23, z)
        }
    }
    pub(super) fn hit_stage(&self, (x, y): Point) -> Option<(usize, usize)> {
        if y > 0.469 {
            return None;
        }
        if !self.page.points.is_empty() {
            return self.pick_model((x, y));
        }
        if matches!(
            self.page.shape,
            Shape::Seasons | Shape::Chirp | Shape::Lines
        ) {
            return self.surface_pick((x, y)).map(|i| (self.s.field, i));
        }
        if self.page.shape == Shape::Compass {
            return self.pick_wave((x, y));
        }
        let mut best = 0.058_f32.powi(2);
        let mut pick = None;
        for j in 0..self.count() {
            for i in self.window.clone() {
                if let Some(n) = self.page.series[j].values[i] {
                    let (a, b) = self.project(j, self.u(i), self.scales[j].normal(n));
                    let d = (x - a).powi(2) + (y - b).powi(2);
                    if d < best {
                        best = d;
                        pick = Some((j, i))
                    }
                }
            }
        }
        pick
    }
    fn plot(&self, j: usize) -> Pane {
        if !self.s.flat {
            return Pane(0.045, 0.555, 0.955, 0.851);
        }
        let h = 0.802 / self.count() as f32;
        let y = 0.063 + h * j as f32;
        Pane(0.045, y + 0.027, 0.955, y + h - 0.014)
    }
    fn tracks(&self) -> Range<usize> {
        if self.s.flat {
            0..self.count()
        } else {
            self.s.field..self.s.field + 1
        }
    }
    pub(super) fn hit_chart(&self, p: Point) -> Option<(usize, f32)> {
        self.tracks()
            .find_map(|j| self.plot(j).hit(p).map(|(u, _)| (j, u)))
    }
    pub(super) fn draw(&self, f: &mut PixelFb) {
        f.fill_bg(inks().night);
        if !self.s.flat {
            match self.page.shape {
                Shape::Compass => self.compass(f),
                Shape::Chirp | Shape::Seasons => self.waterfall(f),
                Shape::Lines => self.spectroscope(f),
                Shape::Radar | Shape::Fault => self.model(f),
                _ => self.relief(f),
            }
            if let Some((lat, lon)) = self.place.coordinates {
                globe::locator(
                    f,
                    Pane(0.739, 0., 0.974, 0.456),
                    &[(lat as f32, lon as f32)],
                    0,
                    self.camera,
                );
            }
        }
        for j in self.tracks() {
            self.track(f, j)
        }
        self.navigator(f);
    }
    fn relief(&self, f: &mut PixelFb) {
        let k = inks();
        self.grid(f);
        for j in 0..self.count() {
            self.curtain(f, j)
        }
        for j in 0..self.count() {
            let u = self.u(self.s.cursor);
            let a = self.project(j, u, 0.);
            line(f, a, self.project(j, u, 1.), k.text, 0.43);
            if let Some(n) = self.page.series[j].values[self.s.cursor] {
                let p = self.project(j, u, self.scales[j].normal(n));
                line(f, a, p, self.ink(j, u), 1.);
                chart::gem(
                    f,
                    p,
                    if j == self.s.field {
                        k.text
                    } else {
                        self.ink(j, u)
                    },
                );
            }
        }
    }
    fn curtain(&self, f: &mut PixelFb, j: usize) {
        let active = j == self.s.field;
        let mut prev = None;
        let k = inks();
        let base = self.scales[j].zero();
        let bars = self.page.shape == Shape::Volume;
        line(
            f,
            self.project(j, 0., base),
            self.project(j, 1., base),
            k.grid,
            0.76,
        );
        for sample in self.samples(j, f.w / 2) {
            let Some((u, v)) = sample else {
                prev = None;
                continue;
            };
            let p = self.project(j, u, v);
            let q = self.project(j, u, base);
            let ink = self.ink(j, u);
            if let Some((a, b)) = prev {
                quad(f, [a, p, q, b], k.panel, 0.66);
                quad(f, [a, p, q, b], ink, if active { 0.24 } else { 0.10 });
                line(f, a, p, ink, if active { 1. } else { 0.7 });
            } else {
                line(f, p, q, ink, 0.72);
            }
            if bars || (u * 137.).fract() < 0.14 {
                line(f, p, q, ink, if bars { 0.47 } else { 0.22 })
            }
            prev = Some((p, q));
        }
    }
    fn track(&self, f: &mut PixelFb, j: usize) {
        let p = self.plot(j);
        chart::frame(
            f,
            p,
            12,
            if self.s.flat && self.count() > 2 {
                2
            } else {
                4
            },
        );
        let y = 1. - self.scales[j].zero();
        line(f, p.pt(0., y), p.pt(1., y), inks().dim, 0.67);
        if self.page.overlay && !self.s.flat {
            for i in 0..self.count() {
                if i != j {
                    self.curve(f, i, p, false)
                }
            }
        }
        self.curve(f, j, p, true);
        let u = self.u(self.s.cursor);
        chart::cursor(f, p, u);
        if let Some(value) = self.page.series[j].values[self.s.cursor] {
            chart::gem(
                f,
                p.pt(u, 1. - self.scales[j].normal(value)),
                self.ink(j, u),
            );
        }
    }
    fn curve(&self, f: &mut PixelFb, j: usize, p: Pane, focused: bool) {
        if self.page.shape == Shape::Lines {
            self.stems(f, p);
            return;
        }
        let floor = 1. - self.scales[j].zero();
        let mut prev = None;
        let bars = self.page.shape == Shape::Volume;
        for sample in self.samples(j, f.w) {
            let Some((u, v)) = sample else {
                prev = None;
                continue;
            };
            let ink = self.ink(j, u);
            let b = p.pt(u, 1. - v);
            let low = p.pt(u, floor);
            if let Some((a, base)) = prev {
                if focused {
                    quad(f, [a, b, low, base], ink, 0.14)
                }
                line(f, a, b, ink, if focused { 1. } else { 0.46 });
            } else {
                let (x, y) = px(f, b);
                f.dot_glow(x, y, ink, 1., 1.2, 0.95, true);
            }
            if bars {
                line(f, b, low, ink, 0.56)
            }
            prev = Some((b, low));
        }
    }
    fn navigator(&self, f: &mut PixelFb) {
        let k = inks();
        let data = &self.series().values;
        let bounds = self.series().summary().bounds;
        let x = &self.page.x;
        let full = Scale(x[0], x[x.len() - 1]);
        STRIP.fill(f, k.bed, 1.);
        let n = (f.w * 9 / 10).max(2);
        if self.page.shape == Shape::Lines {
            for (i, &wave) in x.iter().enumerate() {
                let u = full.normal(wave);
                let ink = Self::spectral_color(wave);
                line(
                    f,
                    STRIP.pt(u, 0.05),
                    STRIP.pt(u, 0.95),
                    ink,
                    0.4 + 0.6 * bounds.normal(data[i].unwrap_or_default()),
                );
            }
        } else {
            for i in 0..n {
                let u = chart::position(i, n);
                let sample = self.page.nearest(full.0 + u as f64 * (full.1 - full.0));
                if let Some(v) = data[sample] {
                    let ink = self.ink(self.s.field, u);
                    let strength = 0.18 + 0.8 * bounds.normal(v);
                    let color = lerp_rgb(k.grid, ink, strength);
                    line(f, STRIP.pt(u, 0.12), STRIP.pt(u, 0.88), color, 0.72)
                }
            }
        }
        let left = full.normal(x[self.window.start]);
        let right = full.normal(x[self.window.end - 1]);
        for u in [left, right] {
            line(f, STRIP.pt(u, -0.13), STRIP.pt(u, 1.13), k.text, 0.92)
        }
        line(
            f,
            STRIP.pt(left, 1.1),
            STRIP.pt(right, 1.1),
            k.primary,
            0.86,
        );
        chart::cursor(f, STRIP, full.normal(x[self.s.cursor]));
    }
    fn caption(&self, b: &mut Buffer, r: Rect) {
        let k = theme::pal();
        if !self.s.flat && r.height >= 13 {
            let caption = match self.page.shape {
                Shape::Chirp => Some("TIME ms  /  32 - 352 Hz".to_owned()),
                Shape::Seasons => Some(format!(
                    "JAN - DEC  /  {}",
                    self.page.labels[self.s.cursor]
                        .split('-')
                        .next()
                        .unwrap_or_default()
                )),
                Shape::Lines => Some("AIR WAVELENGTH  /  nm".to_owned()),
                _ => None,
            };
            if let Some(hint) = caption {
                tag(b, r, [0., 0., 0.52], &hint, k.secondary);
            }
        }
    }
    pub(super) fn labels(&self, b: &mut Buffer, r: Rect) {
        if r.height < 7 {
            return;
        }
        let k = theme::pal();
        self.model_labels(b, r);
        self.caption(b, r);
        let y = if self.s.flat { 0.012 } else { 0.475 };
        tag(
            b,
            r,
            [0., y, 0.31],
            &self.short_label(self.window.start, r.width),
            k.secondary,
        );
        tag(
            b,
            r,
            [0.69, y, 1.],
            &self.short_label(self.window.end - 1, r.width),
            k.warn,
        );
        tag(
            b,
            r,
            [0.31, y, 0.69],
            &format!("{} / {}", self.series().name, self.series().unit),
            k.text,
        );
        if self.s.flat && r.height >= 2 * self.count() as u16 + 3 {
            for j in self.tracks() {
                let p = self.plot(j);
                let field = &self.page.series[j];
                let selected = j == self.s.field;
                let label = format!(
                    "{} {}   {}",
                    if selected { ">" } else { " " },
                    field.name,
                    field.reading(self.s.cursor)
                );
                tag(
                    b,
                    r,
                    [0.01, p.1 - 0.012, 0.65],
                    &label,
                    if selected { k.primary } else { k.secondary },
                );
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn one_pixel_keeps_extrema_in_time_order_and_breaks_at_gaps_and_faults() {
        let samples = [
            (false, Some((0.01, 0.6))),
            (false, Some((0.02, 0.9))),
            (false, Some((0.03, 0.1))),
            (false, None),
            (false, None),
            (false, Some((0.05, 0.4))),
            (true, Some((0.06, 0.4))),
            (false, Some((0.07, 0.4))),
            (false, Some((0.9, 0.2))),
        ];
        assert_eq!(
            reduce(samples.into_iter(), 2),
            [
                Some((0.02, 0.9)),
                Some((0.03, 0.1)),
                None,
                Some((0.05, 0.4)),
                None,
                Some((0.06, 0.4)),
                Some((0.07, 0.4)),
                Some((0.9, 0.2)),
            ]
        );
    }
}
