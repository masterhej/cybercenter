//! Small true-color tiles. Resolve each cell from 2×4 samples: thin
//! highlights use the Braille lattice, wider regions use filled quadrants.
//! Cache the resolved terminal cells to keep the per-panel footprint small.
use super::{MAX_FB_H, MAX_FB_W, PixelFb, reduce};
use crate::holo::{
    self, PresentMode,
    encode::{ASCII_STRS, luma, solve_quad_str},
};
use ratatui::{buffer::Buffer, layout::Rect, style::Color};
use std::collections::VecDeque;

type Rgb = [u8; 3];
const DOTS: [u32; 8] = [1, 8, 2, 16, 4, 32, 64, 128];
// Several instruments have separate plots for the model and each trace.
// A wall of six instruments can use more than a dozen surfaces.
pub(super) const CACHE_SIZE: usize = 16;

#[derive(Default)]
pub(super) struct Frames {
    mode: Option<PresentMode>,
    scratch: PixelFb,
    samples: PixelFb,
    pub(super) recent: VecDeque<(u64, Frame)>,
}

#[derive(Default)]
pub(super) struct Frame {
    size: (usize, usize),
    cells: Vec<Ink>,
}

#[derive(Clone, Copy)]
struct Ink(char, Color, Color);

fn rgb([r, g, b]: Rgb) -> Color {
    Color::Rgb(r, g, b)
}

fn size(area: Rect) -> (usize, usize) {
    (
        usize::from(area.width).min(MAX_FB_W as usize),
        usize::from(area.height).min(MAX_FB_H as usize / 2),
    )
}

fn scale((w, h): (usize, usize)) -> usize {
    let desired = if w < 76 || h < 16 { 6 } else { 4 };
    (MAX_FB_W as usize / w.max(1))
        .min(MAX_FB_H as usize / (h * 2).max(1))
        .min(desired)
}

pub(super) fn pixels(area: Rect) -> (usize, usize) {
    let (w, h) = size(area);
    let n = scale((w, h));
    (w * n, 2 * h * n)
}

impl Frames {
    pub(super) fn present(
        &mut self,
        buf: &mut Buffer,
        area: Rect,
        key: u64,
        draw: impl FnOnce(&mut PixelFb),
    ) {
        let mode = holo::frame_mode();
        if self.mode.replace(mode) != Some(mode) {
            self.recent.clear();
        }
        let dims = size(area);
        let hit = self
            .recent
            .iter()
            .position(|(sig, f)| *sig == key && (key == 0 || f.size == dims));
        // Recycle the temporary surface for uncacheable draws without
        // pushing a fresh copy into the cache on every animation frame.
        let mut frame = if let Some(index) = hit {
            self.recent.remove(index).unwrap().1
        } else if self.recent.len() >= CACHE_SIZE {
            self.recent.pop_back().unwrap().1
        } else {
            Frame::default()
        };
        if key == 0 || hit.is_none() {
            frame.size = dims;
            let (w, h) = pixels(area);
            self.scratch
                .resize_fill_bg(w, h, crate::holo::color_rgb(crate::theme::pal().panel));
            draw(&mut self.scratch);
            frame.encode(&self.scratch, &mut self.samples, mode);
        }
        frame.show(buf, area);
        self.recent.push_front((key, frame));
    }
}

impl Frame {
    fn encode(&mut self, fb: &PixelFb, samples: &mut PixelFb, mode: PresentMode) {
        self.cells.clear();
        let (w, h) = self.size;
        let n = scale(self.size);
        let detail = n >= 2 && n.is_multiple_of(2);
        let base = holo::color_rgb(crate::theme::pal().panel);
        let pitch = if detail { 2 } else { 1 };
        let source = if n > 1 {
            samples.resize_no_clear(w * pitch, 2 * h * pitch);
            reduce(fb, samples, n / pitch, 2);
            &*samples
        } else {
            fb
        };
        let rgba = source.rgba.as_chunks::<4>().0;
        self.cells.reserve(w * h);
        for y in 0..h {
            for x in 0..w {
                let start = (y * 2 * source.w + x) * pitch;
                let sample = |i: usize| {
                    let [r, g, b, _] = rgba[start + i / pitch * source.w + i % pitch];
                    [r, g, b]
                };
                let ink = match (mode, detail) {
                    (PresentMode::HdrQuadrant, true) => subcell(std::array::from_fn(sample)),
                    (PresentMode::HdrQuadrant, false) => Ink('▀', rgb(sample(0)), rgb(sample(1))),
                    (_, true) => limited(std::array::from_fn(sample), mode, base),
                    (_, false) => limited(std::array::from_fn(|i| sample(i / 4)), mode, base),
                };
                self.cells.push(ink);
            }
        }
    }

    fn show(&self, buf: &mut Buffer, area: Rect) {
        let (w, h) = self.size;
        let clip = Rect::new(area.x, area.y, w as u16, h as u16).intersection(buf.area);
        if clip.is_empty() {
            return;
        }
        for y in clip.y..clip.bottom() {
            let src = usize::from(y - area.y) * w + usize::from(clip.x - area.x);
            let dst = usize::from(y - buf.area.y) * usize::from(buf.area.width)
                + usize::from(clip.x - buf.area.x);
            let width = usize::from(clip.width);
            for (cell, &Ink(glyph, fg, bg)) in buf.content[dst..dst + width]
                .iter_mut()
                .zip(&self.cells[src..src + width])
            {
                cell.set_char(glyph).set_fg(fg).set_bg(bg);
            }
        }
    }
}

/// Retain narrow bright strokes without converting the empty background
/// to a field of punctuation. A two-by-four ordered dither keeps the
/// intensity of solid areas visible when the terminal has just one ink.
fn limited(samples: [Rgb; 8], mode: PresentMode, base: Rgb) -> Ink {
    let light = samples.map(|c| luma(c).saturating_sub(luma(base)));
    let (brightest, &peak) = light.iter().enumerate().max_by_key(|&(_, v)| v).unwrap();
    if mode == PresentMode::Ascii {
        let energy = (light.iter().sum::<u32>() / 8 + peak) / 2;
        let k = if energy < 42 {
            0
        } else {
            (1 + energy / 122).min(9)
        };
        let ch = ASCII_STRS[k as usize].as_bytes()[0] as char;
        let ink = samples[brightest].map(|channel| channel.saturating_add(24));
        return Ink(ch, rgb(ink), rgb(base));
    }
    const THRESHOLDS: [u32; 8] = [60, 540, 780, 300, 420, 900, 660, 180];
    let mut mask = 0;
    for i in 0..8 {
        if light[i] >= THRESHOLDS[i] {
            mask |= DOTS[i];
        }
    }
    if mask == 0 && peak > 170 {
        mask = DOTS[brightest];
    }
    let ch = if mask == 0 {
        ' '
    } else {
        char::from_u32(0x2800 + mask).unwrap()
    };
    Ink(ch, Color::White, Color::Black)
}

fn subcell(samples: [Rgb; 8]) -> Ink {
    let light = samples.map(luma);
    let lo = light.into_iter().min().unwrap();
    let hi = light.into_iter().max().unwrap();
    if hi - lo >= 7 * 17 {
        let cutoff = lo + (hi - lo) * 5 / 9;
        let on = light.map(|v| v > cutoff);
        let n = on.iter().filter(|&&v| v).count();
        let detail = [0, 1, 4, 5].into_iter().any(|i| on[i] != on[i + 2]);
        if detail && (n <= 3 || n <= 5 && lo < 7 * 45) {
            return trace(samples, on, n as u16);
        }
    }
    let quads = std::array::from_fn(|i| {
        let j = i / 2 * 4 + i % 2;
        std::array::from_fn(|k| u8::midpoint(samples[j][k], samples[j + 2][k]))
    });
    match solve_quad_str(quads, [0; 3]) {
        Some((" ", fg, bg)) => Ink('▀', fg, bg),
        Some((s, fg, bg)) => Ink(s.chars().next().unwrap(), fg, bg),
        None => Ink('▀', rgb(quads[0]), rgb(quads[2])),
    }
}

fn trace(samples: [Rgb; 8], on: [bool; 8], count: u16) -> Ink {
    let mut bits = 0;
    let mut sums = [[0u16; 3]; 2];
    for (i, sample) in samples.iter().enumerate() {
        let lane = usize::from(on[i]);
        bits |= DOTS[i] * lane as u32;
        for (total, c) in sums[lane].iter_mut().zip(sample) {
            *total += u16::from(*c);
        }
    }
    let ink = sums[1].map(|v| (v * 3 / (2 * count)).min(255) as u8);
    let base = sums[0].map(|v| (v / (8 - count)) as u8);
    Ink(char::from_u32(0x2800 + bits).unwrap(), rgb(ink), rgb(base))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_display_mode_change_reencodes_a_cached_plot_without_sending_images() {
        let mut frames = Frames::default();
        let area = Rect::new(1, 1, 27, 8);
        let mut buf = Buffer::empty(area);
        for (ascii, reduced) in [(false, false), (true, false), (false, true), (false, false)] {
            holo::begin_frame(Default::default(), ascii, reduced, false);
            let mut did_draw = false;
            frames.present(&mut buf, area, 42, |fb| {
                fb.fill_bg([143, 237, 190]);
                did_draw = true;
            });
            assert!(did_draw);
            assert!(buf.content.iter().all(|c| c.symbol().is_ascii() == ascii));
            assert_eq!(buf[(1, 1)].fg == Color::White, reduced);
            frames.present(&mut buf, area, 42, |_| panic!("stable display redrawn"));
        }
    }
    #[test]
    fn thin_diagonals_and_filled_regions_remain_distinct() {
        let lit = [180, 245, 200];
        let dark = [9, 20, 22];
        let Ink(glyph, _, _) = subcell([lit, dark, dark, lit, dark, dark, dark, lit]);
        assert_eq!(glyph, '\u{2891}');
        let Ink(glyph, fg, bg) = subcell([lit, dark, lit, dark, lit, dark, lit, dark]);
        assert_eq!((glyph, fg, bg), ('▌', rgb(lit), rgb(dark)));
    }
}
