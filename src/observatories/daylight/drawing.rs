//! Local east/up/south coordinates, a second projection for the date grid,
//! and one elapsed-time altitude trace shared by both.
use super::*;
use crate::{
    holo::{
        fb::PixelFb,
        stage25d::{Box3D, lerp_rgb},
    },
    input::OrbitCamera,
    observatories::{
        comparison::Ink,
        display::{Point, Stage, inks, line, px, quad, tag},
        world::globe,
    },
    theme,
};
use std::f32::consts::TAU;

fn tint(alt: f64) -> Ink {
    let k = inks();
    let steps = [
        (-90., k.night),
        (-18., k.bed),
        (-12., k.blue),
        (-6., k.violet),
        (-0.833, k.alert),
        (9., k.warm),
        (42., k.cool),
        (90., k.frost),
    ];
    for &[(a, left), (b, right)] in steps.array_windows() {
        if alt <= b {
            return lerp_rgb(left, right, ((alt - a) / (b - a)).clamp(0., 1.) as f32);
        }
    }
    k.text
}
fn projection(cam: OrbitCamera) -> Stage {
    Stage::fit(
        0.30 + cam.yaw_off,
        (0.44 + cam.pitch_off).clamp(0.20, 1.15),
        Box3D::new(-1.08, 1.08, -0.34, 1.05, -1.08, 1.08),
        [0.027, 0.014, 0.667, 0.545],
    )
}
fn horizon(stage: Stage, az: f32, h: f32) -> Point {
    let radius = (1. - h * h).max(0.).sqrt();
    stage.at(radius * az.sin(), h, -radius * az.cos())
}

impl Day<'_> {
    fn path_point(&self, stage: Stage, i: usize) -> Point {
        let t = self.start + self.span * i as i64 / STEPS as i64;
        let (lat, lon) = astro::subsolar(t as u64);
        let (sd, cd) = lat.to_radians().sin_cos();
        let (sl, cl) = self.observer.lat.to_radians().sin_cos();
        let (sh, ch) = (self.observer.lon - lon).to_radians().sin_cos();
        stage.at(
            (-cd * sh) as f32,
            (sl * sd + cl * cd * ch) as f32,
            (sl * cd * ch - cl * sd) as f32,
        )
    }
    pub(super) fn pick_arc(&self, hit: Hit, cam: OrbitCamera) -> Option<u16> {
        let stage = projection(cam);
        let dist = |i| {
            let (x, y) = self.path_point(stage, i);
            (hit.point.0 - x).powi(2) + (hit.point.1 - y).powi(2)
        };
        (0..=STEPS)
            .filter(|&i| self.samples[i] >= -18.)
            .min_by(|&i, &j| dist(i).total_cmp(&dist(j)))
            .filter(|&i| dist(i) < 0.008)
            .map(|i| i as u16)
    }
    fn sky_mesh(&self, f: &mut PixelFb, stage: Stage) {
        let k = inks();
        for j in 0..120 {
            let a = TAU * j as f32 / 120.;
            let b = TAU * (j + 1) as f32 / 120.;
            for (n, h) in [-0.309, -0.208, -0.105, 0., 0.259, 0.5, 0.707, 0.866, 0.966]
                .into_iter()
                .enumerate()
            {
                let p = horizon(stage, a, h);
                let q = horizon(stage, b, h);
                if n < 3 {
                    let lower = [-0.208, -0.105, 0.][n];
                    quad(
                        f,
                        [p, q, horizon(stage, b, lower), horizon(stage, a, lower)],
                        tint(-15. + 6. * n as f64),
                        0.25,
                    );
                }
                let focus = n + self.state.light == 3;
                line(
                    f,
                    p,
                    q,
                    if focus {
                        k.warm
                    } else if n == 3 {
                        k.primary
                    } else {
                        k.edge
                    },
                    if focus || n == 3 { 0.87 } else { 0.4 },
                );
            }
            Self::spoke(f, stage, a, j % 10 == 0);
        }
    }
    fn spoke(f: &mut PixelFb, stage: Stage, a: f32, major: bool) {
        let k = inks();
        let (s, c) = a.sin_cos();
        let r = if major { 0.87 } else { 0.967 };
        line(
            f,
            horizon(stage, a, 0.),
            stage.at(s * r, 0., -c * r),
            k.text,
            if major { 0.91 } else { 0.51 },
        );
        if major {
            let mut prev = horizon(stage, a, 0.);
            for i in 1..=20 {
                let p = horizon(stage, a, (i as f32 * TAU / 80.).sin());
                line(f, prev, p, k.grid, 0.48);
                prev = p;
            }
        }
    }
    fn sun_path(&self, f: &mut PixelFb, stage: Stage) {
        let k = inks();
        let mut previous = None;
        for (i, &alt) in self.samples.iter().enumerate() {
            if alt < -18. {
                previous = None;
                continue;
            }
            let p = self.path_point(stage, i);
            let ink = if alt > 0. {
                lerp_rgb(k.warm, k.frost, (alt / 100.) as f32)
            } else {
                tint(alt)
            };
            if let Some(a) = previous {
                f.line_aa(px(f, a), px(f, p), ink, 1.0, 4.0, 0.99, true);
            }
            if i % 12 == 0 {
                chart::gem(f, p, ink);
            }
            previous = Some(p);
        }
        let i = chart::nearest(self.fraction(), STEPS + 1);
        if self.samples[i] >= -18. {
            let p = self.path_point(stage, i);
            let (x, y) = px(f, p);
            let r = (f.h as f32 * 0.026).clamp(3., 16.);
            f.dot_glow(x, y, k.warm, r, r * 2.5, 1., true);
            f.dot_glow(x, y, k.frost, r * 0.63, 1.4, 1., true);
        }
    }
    fn dome(&self, f: &mut PixelFb, cam: OrbitCamera) {
        let stage = projection(cam);
        self.sky_mesh(f, stage);
        self.sun_path(f, stage);
        let o = self.observer;
        globe::locator(
            f,
            Pane(0.665, 0., 0.995, 0.56),
            &[(o.lat as f32, o.lon as f32)],
            0,
            cam,
        );
    }
    fn calendar(&self, f: &mut PixelFb) {
        let (jan, n) = self.year_range();
        let mut t = self.observer.start(jan);
        let [x0, y0, x1, y1] = YEAR.bounds(f);
        for d in 0..n {
            let next = self.observer.start(jan + Duration::days(d as i64 + 1));
            let l = x0 + (x1 - x0) * d / n;
            let r = x0 + (x1 - x0) * (d + 1) / n;
            if l < r {
                for y in y0..y1 {
                    let seconds = (next - t) * (y1 - y) as i64 / (y1 - y0) as i64;
                    let h = self.observer.angle(t + seconds);
                    let ink = tint(h);
                    for x in l..r {
                        f.blend_over(
                            x,
                            y,
                            ink,
                            if h >= LIGHT[self.state.light].1 {
                                0.96
                            } else {
                                0.44
                            },
                        );
                    }
                }
            }
            t = next;
        }
        let k = inks();
        for month in 1..=12 {
            let u = NaiveDate::from_ymd_opt(jan.year(), month, 1)
                .unwrap()
                .ordinal0() as f32
                / n as f32;
            line(f, YEAR.pt(u, 0.), YEAR.pt(u, 1.), k.text, 0.32);
        }
        let u = chart::position(self.date.ordinal0() as usize, n);
        chart::cursor(f, YEAR, u);
        chart::gem(f, YEAR.pt(u, 1. - self.fraction()), k.warm);
    }
    fn fraction(&self) -> f32 {
        (self.cursor - self.start) as f32 / self.span as f32
    }

    pub(super) fn draw(&self, f: &mut PixelFb, cam: OrbitCamera, _area: Rect) {
        let k = inks();
        f.fill_bg(k.night);
        if self.state.year {
            self.calendar(f)
        } else {
            self.dome(f, cam)
        }
        chart::frame(f, TRACK, 24, 4);
        let y = |h: f64| 0.5 - h as f32 / 180.;
        for (j, (_, alt)) in LIGHT.into_iter().enumerate() {
            let v = y(alt);
            line(
                f,
                TRACK.pt(0., v),
                TRACK.pt(1., v),
                if j == self.state.light {
                    k.text
                } else {
                    k.edge
                },
                if j == self.state.light { 0.9 } else { 0.32 },
            );
        }
        for (i, values) in self.samples.windows(2).enumerate() {
            let u = chart::position(i, STEPS + 1);
            let v = chart::position(i + 1, STEPS + 1);
            let a = TRACK.pt(u, y(values[0]));
            let b = TRACK.pt(v, y(values[1]));
            let color = tint(values[0]);
            let base = y(LIGHT[self.state.light].1);
            quad(
                f,
                [a, b, TRACK.pt(v, base), TRACK.pt(u, base)],
                lerp_rgb(k.blue, color, 0.78),
                0.56,
            );
            quad(
                f,
                [
                    TRACK.pt(u, 0.),
                    TRACK.pt(v, 0.),
                    TRACK.pt(v, 0.041),
                    TRACK.pt(u, 0.041),
                ],
                color,
                1.,
            );
            f.line_aa(
                px(f, a),
                px(f, b),
                if values[0] < -18. { k.blue } else { color },
                0.96,
                2.,
                1.,
                true,
            );
        }
        let gate = &self.gates[self.state.light];
        for time in [gate.rise, gate.set].into_iter().flatten() {
            let u = (time - self.start) as f32 / self.span as f32;
            line(f, TRACK.pt(u, 0.), TRACK.pt(u, 1.), k.warm, 0.9);
            chart::gem(f, TRACK.pt(u, y(LIGHT[self.state.light].1)), k.warm);
        }
        chart::cursor(f, TRACK, self.fraction());
        chart::gem(
            f,
            TRACK.pt(self.fraction(), y(self.observer.angle(self.cursor))),
            k.text,
        );
    }
    pub(super) fn labels(&self, b: &mut Buffer, r: Rect) {
        if r.height < 7 {
            return;
        }
        let k = theme::pal();
        if self.state.year && r.width >= 56 && r.height >= 12 {
            for (i, name) in display::MONTHS.iter().enumerate() {
                let a = YEAR.pt(i as f32 / 12., 0.).0;
                let end = YEAR.pt((i + 1) as f32 / 12., 0.).0;
                tag(b, r, [a, 0., end], name, k.secondary);
            }
        }
        let level = LIGHT[self.state.light].0;
        let clock = self.observer.local(self.cursor);
        tag(b, r, [0., 0.558, 0.31], level, k.secondary);
        tag(
            b,
            r,
            [0.31, 0.558, 0.69],
            &clock.format("%H:%M %Z").to_string(),
            k.text,
        );
        tag(
            b,
            r,
            [0.69, 0.558, 1.],
            &format!("{:+.1} deg", self.observer.angle(self.cursor)),
            k.warn,
        );
        if r.height >= 10 {
            for i in 0..=4 {
                let t = self.observer.local(self.start + self.span * i / 4);
                let u = TRACK.pt(i as f32 / 4., 0.).0;
                tag(
                    b,
                    r,
                    [(u - 0.062).max(0.), 0.945, (u + 0.062).min(1.)],
                    &t.format("%H:%M").to_string(),
                    k.secondary,
                );
            }
        }
    }
}
