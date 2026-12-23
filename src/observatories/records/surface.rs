//! Frequency and calendar slices share a projection. Selection follows the
//! same measured vertices used to paint the ridges, even on a rotated tile.

use super::*;

impl View {
    // The overview always shows whole years, independent of the detail zoom.
    // A chirp follows the zoomed time window, in increasing detector frequency.
    fn slices(&self) -> (usize, usize) {
        if self.page.shape == Shape::Chirp {
            (self.series().power.len(), self.window.len().min(192))
        } else {
            (self.page.x.len() / 12, 12)
        }
    }
    fn vertex(&self, row: usize, column: usize) -> Option<(Point, f32, usize)> {
        let (rows, columns) = self.slices();
        let u = chart::position(column, columns);
        let (index, h) = if self.page.shape == Shape::Chirp {
            // Detector samples are uniformly spaced in time.
            let i = self.window.start + chart::nearest(u, self.window.len());
            (i, self.series().power[row][i] as f32 / 255.)
        } else {
            let i = row * 12 + column;
            let v = self.series().values[i]?;
            (i, self.series().summary().bounds.normal(v))
        };
        let z = chart::position(row, rows);
        Some((
            self.stage
                .at(4.9 * (u - 0.5), 0.035 + 1.18 * h, 2. * z - 1.),
            h,
            index,
        ))
    }
    fn ramp(&self, h: f32) -> Ink {
        let k = inks();
        let colors = if self.page.shape == Shape::Chirp {
            [k.bed, k.blue, k.violet, k.alert, k.warm, k.frost]
        } else {
            [k.blue, k.cool, k.primary, k.frost, k.warm, k.alert]
        };
        let t = 5. * h.clamp(0., 1.);
        let i = (t as usize).min(4);
        lerp_rgb(colors[i], colors[i + 1], t - i as f32)
    }

    pub(super) fn grid(&self, f: &mut PixelFb) {
        let k = inks();
        for j in 0..=6 {
            let z = j as f32 / 3. - 1.;
            line(
                f,
                self.stage.at(-2.45, 0., z),
                self.stage.at(2.45, 0., z),
                k.grid,
                0.66,
            );
        }
        for i in 0..=12 {
            let x = 4.9 * (i as f32 / 12. - 0.5);
            line(
                f,
                self.stage.at(x, 0., -1.),
                self.stage.at(x, 0., 1.),
                k.edge,
                0.44,
            );
        }
    }

    pub(super) fn waterfall(&self, f: &mut PixelFb) {
        self.grid(f);
        let (rows, columns) = self.slices();
        let chirp = self.page.shape == Shape::Chirp;
        let mut prev = vec![None; columns];
        let focus = if chirp {
            chart::nearest(self.u(self.s.cursor), columns)
        } else {
            self.s.cursor % 12
        };
        let reversed = self.stage.depth(0., 0., 1.) < self.stage.depth(0., 0., -1.);
        for i in 0..rows {
            let row = if reversed { rows - 1 - i } else { i };
            let ridge = Ridge {
                chirp,
                focus,
                highlight: !chirp && row == self.s.cursor / 12,
            };
            let mut left = None;
            let mut back: Option<Point> = None;
            for (col, prev_p) in prev.iter_mut().enumerate() {
                let here = self.vertex(row, col).map(|(p, h, _)| (p, h, self.ramp(h)));
                if let Some((p, h, ink)) = here {
                    if let Some((a, _, prev_ink)) = left {
                        ridge.segment(f, a, p, back.zip(*prev_p), lerp_rgb(ink, prev_ink, 0.5));
                    }
                    if let Some(b) = *prev_p {
                        ridge.crossbar(f, b, p, ink, col);
                    }
                    ridge.dot(f, p, ink, h);
                }
                // Discard both neighbours at gaps. A missing cell must never form a face.
                left = here;
                back = *prev_p;
                *prev_p = here.map(|(p, _, _)| p);
            }
        }
        if !chirp {
            self.selected_year(f, focus);
        }
    }

    // A later row can mask an earlier year. Trace the selection last without
    // bridging a missing month, including when looking at the back of the stage.
    fn selected_year(&self, f: &mut PixelFb, focus: usize) {
        let mut prev = None;
        for month in 0..12 {
            let point = self.vertex(self.s.cursor / 12, month).map(|v| v.0);
            if let (Some(a), Some(b)) = (prev, point) {
                f.line_aa(px(f, a), px(f, b), inks().text, 0.9, 1.8, 0.9, true);
            }
            if month == focus
                && let Some(p) = point
            {
                chart::gem(f, p, inks().warm);
            }
            prev = point;
        }
    }

    pub(super) fn surface_pick(&self, (x, y): Point) -> Option<usize> {
        if self.page.shape == Shape::Lines {
            let (a, b) = self.stage.plane((x, y), 0.);
            return (a.abs() < 2.7 && b.abs() < 1.4)
                .then(|| self.index_at(self.window.clone(), (a / 4.9 + 0.5).clamp(0., 1.)));
        }
        let (rows, cols) = self.slices();
        let mut best = 0.069_f32.powi(2);
        let mut result = None;
        for row in 0..rows {
            for col in 0..cols {
                if let Some(((u, v), _, i)) = self.vertex(row, col) {
                    let d = (u - x).powi(2) + (v - y).powi(2);
                    if d < best {
                        best = d;
                        result = Some(i);
                    }
                }
            }
        }
        result
    }

    // An absolute wavelength always has the same hue, including when zoomed.
    pub(super) fn spectral_color(wave: f64) -> Ink {
        let k = inks();
        let stops = [
            (380., k.violet),
            (442., k.blue),
            (490., k.cool),
            (530., [81, 239, 140]),
            (585., [255, 220, 89]),
            (620., k.warm),
            (688., k.alert),
            (780., [189, 67, 107]),
        ];
        for &[(a, left), (b, right)] in stops.array_windows() {
            if wave <= b {
                return lerp_rgb(left, right, ((wave - a) / (b - a)).clamp(0., 1.) as f32);
            }
        }
        k.alert
    }
    pub(super) fn spectroscope(&self, f: &mut PixelFb) {
        self.grid(f);
        let k = inks();
        let scale = self.scales[0];
        for i in self.window.clone() {
            let x = (self.u(i) - 0.5) * 4.9;
            let h = scale
                .normal(self.series().values[i].unwrap_or_default())
                .sqrt();
            let ink = Self::spectral_color(self.page.x[i]);
            let active = i == self.s.cursor;
            let point = |z, height| self.stage.at(x, height, z);
            let a = point(-1., 0.);
            let b = point(1., 0.);
            let c = point(1., 1.21 * h);
            let d = point(-1., 1.21 * h);
            quad(f, [a, b, c, d], ink, 0.10 + 0.37 * h);
            for (u, v) in [(a, b), (a, d), (b, c), (c, d)] {
                line(f, u, v, if active { k.text } else { ink }, 0.44 + 0.56 * h);
            }
            let (sx, sy) = px(f, d);
            f.dot_glow(sx, sy, ink, 0.8 + 1.4 * h, 2.1, 0.9, true);
            if active {
                chart::gem(f, c, ink)
            }
        }
    }
    pub(super) fn stems(&self, f: &mut PixelFb, p: Pane) {
        for i in self.window.clone() {
            let u = self.u(i);
            let height = self.scales[0].normal(self.series().values[i].unwrap_or_default());
            let a = p.pt(u, 1.);
            let b = p.pt(u, 1. - height);
            let ink = Self::spectral_color(self.page.x[i]);
            let (x, y) = px(f, b);
            let (_, bottom) = px(f, a);
            f.line_aa((x, y), (x, bottom), ink, 1.15, 2.4, 0.85, true);
            f.dot_glow(x, y, ink, 1.15, 1.8, 1., true);
        }
    }
}

struct Ridge {
    chirp: bool,
    focus: usize,
    highlight: bool,
}
impl Ridge {
    fn dot(&self, f: &mut PixelFb, p: Point, ink: Ink, h: f32) {
        if !self.chirp || h > 0.78 {
            let (x, y) = px(f, p);
            f.dot_glow(
                x,
                y,
                ink,
                0.85,
                1.6,
                if self.highlight { 1. } else { 0.52 },
                true,
            );
        }
    }
    fn segment(
        &self,
        f: &mut PixelFb,
        from: Point,
        to: Point,
        back: Option<(Point, Point)>,
        ink: Ink,
    ) {
        let k = inks();
        if let Some((b, d)) = back {
            let face = [b, d, to, from];
            quad(f, face, k.panel, 0.88);
            quad(f, face, ink, if self.chirp { 0.7 } else { 0.45 });
        }
        line(
            f,
            from,
            to,
            if self.highlight { k.text } else { ink },
            if self.chirp { 0.75 } else { 1. },
        );
    }
    fn crossbar(&self, f: &mut PixelFb, from: Point, to: Point, ink: Ink, col: usize) {
        if col == self.focus {
            line(f, from, to, inks().text, 0.96);
        } else if !self.chirp || col.is_multiple_of(16) {
            line(f, from, to, ink, 0.45);
        }
    }
}
