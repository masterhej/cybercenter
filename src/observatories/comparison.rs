//! Normalized plot geometry shared by the thermal, fuel and GDP comparisons.
use super::display::{Pane, Point, inks, line, px, quad, rect};
use crate::holo::{fb::PixelFb, stage25d::lerp_rgb};

pub(super) type Ink = [u8; 3];

pub(super) fn frame(f: &mut PixelFb, p: Pane, x: usize, y: usize) {
    let k = inks();
    p.fill(f, k.bed, 0.70);
    for i in 0..=x {
        let u = i as f32 / x as f32;
        line(
            f,
            p.pt(u, 0.),
            p.pt(u, 1.),
            k.grid,
            if i.is_multiple_of(3) { 0.57 } else { 0.28 },
        );
    }
    for j in 0..=y {
        let v = j as f32 / y as f32;
        line(
            f,
            p.pt(0., v),
            p.pt(1., v),
            k.edge,
            if j == 0 || j == y { 0.63 } else { 0.26 },
        );
    }
}

pub(super) fn position(i: usize, n: usize) -> f32 {
    i as f32 / (n - 1) as f32
}

pub(super) fn nearest(u: f32, n: usize) -> usize {
    (u.clamp(0., 1.) * (n - 1) as f32).round() as usize
}

/// Use a luminance edge so dim themes and the cell renderer retain the mark.
pub(super) fn gem(f: &mut PixelFb, point: Point, ink: Ink) {
    let (x, y) = px(f, point);
    let r = (f.h.min(f.w) as f32 * 0.014).clamp(1.8, 5.5);
    f.ring_aa(x, y, r, ink, 1.15, 2.6, 0.98, true);
    f.dot_glow(x, y, inks().text, 1.0, 1.5, 1., true);
}

pub(super) fn cursor(f: &mut PixelFb, p: Pane, u: f32) {
    let k = inks();
    let edge = (u + 0.003).min(1.);
    line(f, p.pt(edge, 0.), p.pt(edge, 1.), k.blue, 0.53);
    line(f, p.pt(u, 0.), p.pt(u, 1.), k.text, 0.93);
}

pub(super) fn trace(
    f: &mut PixelFb,
    p: Pane,
    n: usize,
    ink: Ink,
    wash: f32,
    value: impl Fn(usize) -> Option<f32>,
) {
    let mut prev = None;
    for i in 0..n {
        let u = position(i, n);
        let Some(v) = value(i) else {
            prev = None;
            continue;
        };
        let b = p.pt(u, 1. - v);
        if let Some(a) = prev {
            let (x, _) = a;
            if wash > 0. {
                quad(f, [a, b, (b.0, p.3), (x, p.3)], ink, wash);
            }
            let a = px(f, a);
            let b = px(f, b);
            f.line_aa(a, b, ink, 0.92, 1.7, 0.93, true);
        }
        prev = Some(b);
    }
}

/// A bar's end and its axis stay at the actual value. Bevels are inset.
pub(super) fn bar(f: &mut PixelFb, p: Pane, ink: Ink, strength: f32) {
    let light = lerp_rgb(ink, inks().text, 0.43);
    let depth = lerp_rgb(ink, inks().night, 0.53);
    rect(f, p.pt(0., 0.), p.pt(1., 1.), depth, strength);
    rect(f, p.pt(0., 0.04), p.pt(1., 0.78), ink, strength * 0.9);
    line(f, p.pt(0., 0.03), p.pt(1., 0.03), light, strength);
    line(f, p.pt(0., 0.24), p.pt(1., 0.24), light, strength * 0.42);
    line(f, p.pt(0., 1.), p.pt(1., 1.), ink, strength * 0.87);
}

pub(super) fn stepped(i: usize, step: isize, n: usize) -> usize {
    i.saturating_add_signed(step).min(n - 1)
}

pub(super) fn tour(i: usize, n: usize, start: Option<u64>, tick: u64, period: u64) -> usize {
    start.map_or(i, |epoch| {
        (i + (tick.saturating_sub(epoch) / period % n as u64) as usize) % n
    })
}
