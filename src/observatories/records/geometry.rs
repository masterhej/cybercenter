//! Native-coordinate variations. The relief and hit tests use the same
//! transformed subfault centers and the same bearing dial.
use super::*;
use display::Dial;
use std::f32::consts::TAU;

impl Record {
    fn limits(&self) -> [f32; 5] {
        let mut b = [
            f32::INFINITY,
            f32::NEG_INFINITY,
            f32::INFINITY,
            f32::NEG_INFINITY,
            0.,
        ];
        for &(x, y, z, _) in &self.points {
            b = [
                b[0].min(x),
                b[1].max(x),
                b[2].min(y),
                b[3].max(y),
                b[4].max(z),
            ];
        }
        b
    }
    pub(super) fn model_stage(&self, cam: OrbitCamera) -> Option<Stage> {
        if self.points.is_empty() {
            return None;
        }
        let [xmin, xmax, ymin, ymax, depth] = self.limits();
        // FSP X is east, Y is north. Keep depth positive in the readout.
        let yaw = if self.shape == Shape::Radar {
            0.
        } else {
            -0.62
        };
        Some(Stage::fit(
            yaw + cam.yaw_off,
            (0.64 + cam.pitch_off).clamp(0.20, 1.24),
            Box3D::new(xmin, xmax, -depth, 0., -ymax, -ymin),
            [0.04, 0.026, 0.785, 0.43],
        ))
    }
}

impl View {
    pub(super) fn mode(&self) -> &'static str {
        if self.s.flat {
            return "TRACKS";
        }
        match self.page.shape {
            Shape::Fault => "FAULTS",
            Shape::Radar => "RADAR",
            Shape::Compass => "COMPASS",
            Shape::Profile => "PROFILE",
            Shape::Prism => "SPECTRUM",
            Shape::Volume => "VOLUME",
            Shape::Signal => "RELIEF",
            Shape::Lines => "LINES",
            Shape::Chirp => "32-352 Hz",
            Shape::Seasons => "JAN-DEC",
        }
    }
    pub(super) fn short_label(&self, i: usize, width: u16) -> String {
        let text = &self.page.labels[i];
        let limit = width as usize * 29 / 100;
        if text.chars().count() <= limit {
            return text.clone();
        }
        let date = text.split_whitespace().next().unwrap_or("");
        if self.page.axis == "UTC"
            && self.page.labels[self.window.start]
                .split_whitespace()
                .next()
                == self.page.labels[self.window.end - 1]
                    .split_whitespace()
                    .next()
        {
            return text.rsplit(' ').next().unwrap_or(text).into();
        }
        date.chars().take(limit).collect()
    }
    pub(super) fn break_before(&self, j: usize, i: usize) -> bool {
        if i == 0 {
            return false;
        }
        match self.page.shape {
            Shape::Fault => self.page.points[i].3 != self.page.points[i - 1].3,
            Shape::Radar | Shape::Lines => true,
            Shape::Compass if matches!(j, 1 | 2) => {
                let row = &self.page.series[j].values;
                row[i]
                    .zip(row[i - 1])
                    .is_some_and(|(a, b)| (a - b).abs() > 180.)
            }
            _ => false,
        }
    }
    fn cell(&self, i: usize) -> Point {
        let (x, y, depth, _) = self.page.points[i];
        self.stage.at(x, -depth, -y)
    }
    pub(super) fn pick_model(&self, (x, y): Point) -> Option<(usize, usize)> {
        let dist = |i: usize| {
            let p = self.cell(i);
            (p.0 - x).powi(2) + (p.1 - y).powi(2)
        };
        let i = (0..self.page.points.len()).min_by(|&i, &j| dist(i).total_cmp(&dist(j)))?;
        (dist(i) < 0.003).then_some((self.s.field, i))
    }
    pub(super) fn model(&self, f: &mut PixelFb) {
        let [xmin, xmax, ymin, ymax, depth] = self.page.limits();
        let k = inks();
        let stage = self.stage;
        for j in 0..=10 {
            let u = j as f32 / 10.;
            let x = xmin + u * (xmax - xmin);
            let y = ymin + u * (ymax - ymin);
            line(
                f,
                stage.at(x, -depth, -ymin),
                stage.at(x, -depth, -ymax),
                k.grid,
                0.54,
            );
            line(
                f,
                stage.at(xmin, -depth, -y),
                stage.at(xmax, -depth, -y),
                k.grid,
                0.54,
            );
        }
        let mut order: Vec<_> = (0..self.page.points.len()).collect();
        let z = |i: usize| {
            let (x, y, d, _) = self.page.points[i];
            stage.depth(x, -d, -y)
        };
        order.sort_unstable_by(|&i, &j| z(i).total_cmp(&z(j)));
        for i in order {
            self.node(f, i)
        }
        let (x, y, _, _) = self.page.points[self.s.cursor];
        let p = self.cell(self.s.cursor);
        line(f, p, stage.at(x, 0., -y), k.text, 0.88);
        chart::gem(f, p, k.text);
    }
    fn node(&self, f: &mut PixelFb, i: usize) {
        let Some(n) = self.series().values[i] else {
            return;
        };
        let p = self.cell(i);
        let k = inks();
        let strength = self.scales[self.s.field].normal(n).clamp(0., 1.);
        let hue = if strength < 0.5 {
            lerp_rgb(k.blue, k.primary, 2. * strength)
        } else {
            lerp_rgb(k.primary, k.warm, 2. * strength - 1.)
        };
        let visible = self.window.contains(&i);
        let color = if visible { hue } else { k.grid };
        let (_, _, depth, plane) = self.page.points[i];
        if self.page.shape == Shape::Fault && i != 0 {
            let (_, _, prev, j) = self.page.points[i - 1];
            if prev == depth && j == plane {
                line(f, self.cell(i - 1), p, color, 0.82)
            }
        }
        let (x, y) = px(f, p);
        let size = (f.h as f32 / 310.).clamp(0.55, 1.9);
        f.dot_glow(
            x,
            y,
            color,
            size * (0.76 + 0.55 * strength),
            size * 1.6,
            if visible { 0.92 } else { 0.34 },
            true,
        );
    }
    fn dial(&self) -> Dial {
        Dial::new(self.camera, [0.055, 0.012, 0.55, 0.448]).fitted(self.area)
    }
    fn spoke(&self, dial: Dial, i: usize, j: usize) -> Option<(Point, Point)> {
        let a = (self.page.series[j].values[i]? as f32).to_radians();
        let r = self.page.series[j + 2].values[i]? as f32 * 0.01;
        Some((dial.point(a, 0., 0.), dial.point(a, r * 1.21, 0.)))
    }
    pub(super) fn pick_wave(&self, (x, y): Point) -> Option<(usize, usize)> {
        let dial = self.dial();
        let mut best = 0.0019;
        let mut hit = None;
        for i in self.window.clone() {
            for j in [1, 2] {
                if let Some((_, p)) = self.spoke(dial, i, j) {
                    let d = (p.0 - x).powi(2) + (p.1 - y).powi(2);
                    if d < best {
                        hit = Some((j, i));
                        best = d
                    }
                }
            }
        }
        hit
    }
    pub(super) fn compass(&self, f: &mut PixelFb) {
        let dial = self.dial();
        let k = inks();
        for i in 1..=5 {
            dial.ring(f, 1.21 * i as f32 / 5., k.edge, 0.65)
        }
        for j in 0..72 {
            let a = j as f32 / 72. * TAU;
            let major = j % 9 == 0;
            line(
                f,
                dial.point(a, if major { 0. } else { 1.14 }, 0.),
                dial.point(a, 1.22, 0.),
                if major { k.frost } else { k.dim },
                0.52,
            );
        }
        let selected = self.s.cursor;
        for i in self.window.clone() {
            if let Some((a, p)) = self.spoke(dial, i, 1) {
                let level = self.page.series[0].values[i].map_or(0., |n| self.scales[0].normal(n));
                line(f, a, p, k.blue, 0.13 + 0.58 * level);
            }
        }
        for (j, ink) in [(1, k.primary), (2, k.warm)] {
            if let Some((a, p)) = self.spoke(dial, selected, j) {
                line(f, a, p, ink, 1.);
                chart::gem(f, p, ink)
            }
        }
    }
    pub(super) fn model_labels(&self, b: &mut Buffer, r: Rect) {
        if self.s.flat {
            return;
        }
        if self.page.shape == Shape::Compass {
            return self.dial_labels(b, r);
        }
        if !self.page.points.is_empty() {
            self.location_labels(b, r);
        }
    }
    fn dial_labels(&self, b: &mut Buffer, r: Rect) {
        let k = theme::pal();
        let p = self.dial().point(0., 1.32, 0.);
        tag(b, r, [p.0 - 0.044, p.1, p.0 + 0.044], "N", k.text);
        for (i, j) in [1, 2, 3, 4].into_iter().enumerate() {
            let row = &self.page.series[j];
            let val = row.values[self.s.cursor].map_or_else(
                || "gap".to_owned(),
                |n| {
                    if j < 3 {
                        format!("{n:.0} deg")
                    } else {
                        format!("{:.2}", n / 100.)
                    }
                },
            );
            let title = ["MEAN", "AXIS", "R1", "R2"][i];
            if r.height > 12 {
                tag(
                    b,
                    r,
                    [0.40, 0.064 + i as f32 * 0.099, 0.755],
                    &format!("{title}  {val}"),
                    if j % 2 == 1 { k.secondary } else { k.warn },
                )
            }
        }
    }
    fn location_labels(&self, b: &mut Buffer, r: Rect) {
        let k = theme::pal();
        let (x, y, z, id) = self.page.points[self.s.cursor];
        let first = if self.page.shape == Shape::Radar {
            "LOS".into()
        } else {
            format!("PLANE {}", id + 1)
        };
        for (i, l) in [
            first,
            format!("E {x:.1}"),
            format!("N {y:.1}"),
            format!("Z {z:.1} km"),
        ]
        .into_iter()
        .enumerate()
        {
            if r.height > 10 {
                tag(b, r, [0.78, 0.06 + i as f32 * 0.10, 1.], &l, k.secondary)
            }
        }
    }
}
