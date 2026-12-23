//! Shared coordinates and series for instrument charts. Calendar slots are
//! equally spaced, including blanks. Measured axes use the actual coordinates.
use super::{
    comparison::{self as chart, Ink},
    display::{Pane, Point, inks, line, px, quad},
};
use crate::holo::{fb::PixelFb, stage25d::lerp_rgb};

#[derive(Clone, Copy, Debug)]
pub(super) struct Sample {
    pub value: f32,
    pub low: f32,
    pub high: f32,
}

impl Sample {
    pub fn exact(value: f32) -> Self {
        Self {
            value,
            low: value,
            high: value,
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub(super) struct Scale {
    pub min: f32,
    pub max: f32,
}
impl Scale {
    pub fn of(values: impl Iterator<Item = Sample>) -> Option<Self> {
        let mut scale = Self {
            min: f32::INFINITY,
            max: f32::NEG_INFINITY,
        };
        for v in values {
            scale.min = scale.min.min(v.low);
            scale.max = scale.max.max(v.high);
        }
        (scale.max >= scale.min).then_some(scale)
    }
    pub fn fraction(self, v: f32) -> f32 {
        if self.min == self.max {
            return 0.5;
        }
        ((v - self.min) / (self.max - self.min)).clamp(0., 1.)
    }
    pub fn y(self, v: f32) -> f32 {
        0.93 - self.fraction(v) * 0.86
    }
}

pub(super) struct Series<'a> {
    pub values: &'a [Option<Sample>],
    pub selected: usize,
    pub ink: Ink,
}
impl Series<'_> {
    pub fn draw(&self, f: &mut PixelFb, p: Pane, scale: Scale, detail: bool) {
        let k = inks();
        let u = |i| chart::position(i, self.values.len());
        let at = |i, v| p.pt(u(i), scale.y(v));
        if detail {
            chart::frame(f, p, 6, 4);
            if scale.min < 0. && scale.max > 0. {
                line(f, at(0, 0.), at(self.values.len() - 1, 0.), k.dim, 0.82);
            }
        }
        let mut points = Vec::new();
        for (i, s) in self.values.iter().enumerate() {
            let Some(s) = s else {
                self.segment(f, p, &points, detail);
                points.clear();
                continue;
            };
            if let Some(prev) = i.checked_sub(1).and_then(|j| self.values[j])
                && s.high > s.low
            {
                quad(
                    f,
                    [
                        at(i - 1, prev.low),
                        at(i - 1, prev.high),
                        at(i, s.high),
                        at(i, s.low),
                    ],
                    k.warm,
                    0.38,
                );
            }
            points.push(px(f, at(i, s.value)));
        }
        self.segment(f, p, &points, detail);
        if detail {
            chart::cursor(f, p, u(self.selected));
        }
        if let Some(s) = self.values[self.selected] {
            chart::gem(f, at(self.selected, s.value), k.warm);
        }
    }
    fn segment(&self, f: &mut PixelFb, p: Pane, points: &[Point], detail: bool) {
        if points.is_empty() {
            return;
        }
        if let &[(x, y)] = points {
            f.dot_glow(x, y, self.ink, 1.5, 2., 1., true);
            return;
        }
        let light = lerp_rgb(self.ink, inks().text, 0.33);
        let floor = px(f, p.pt(0., 1.)).1;
        f.area_fill_polyline_grad(points, floor, self.ink, if detail { 0.35 } else { 0.2 });
        for w in points.windows(2) {
            f.line_aa(
                w[0],
                w[1],
                self.ink,
                if detail { 1.6 } else { 0.85 },
                2.6,
                0.8,
                true,
            );
            if detail {
                f.line_aa(w[0], w[1], light, 0.66, 0.7, 0.98, true);
            }
        }
        if detail && points.len() <= 48 {
            for &(x, y) in points {
                f.dot_glow(x, y, light, 1.25, 2., 0.9, true);
            }
        }
    }
}

pub(super) fn cycle(i: usize, step: i8, n: usize) -> usize {
    (i as isize + isize::from(step)).rem_euclid(n as isize) as usize
}

/// Find the closest sample on a nonempty ascending axis. Ties go to the
/// later sample, matching the rounding used for equally spaced slots.
pub(super) fn nearest_by<T>(data: &[T], x: f64, coordinate: impl Fn(&T) -> f64) -> usize {
    let hi = data
        .partition_point(|p| coordinate(p) < x)
        .min(data.len() - 1);
    let lo = hi.saturating_sub(1);
    if x - coordinate(&data[lo]) < coordinate(&data[hi]) - x {
        lo
    } else {
        hi
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nearest_on_irregular_axes_clamps_and_breaks_ties_consistently() {
        let positions = [-3., 1., 2., 100.];
        for (x, expected) in [(-4., 0), (-1., 1), (2., 2), (45., 2), (51., 3), (110., 3)] {
            assert_eq!(nearest_by(&positions, x, |&v| v), expected);
        }
        assert_eq!(nearest_by(&[10.], 11., |&v| v), 0);
    }
}
