//! Local projection for the Fintraffic basin. Use the identical transform
//! for the cached chart and the changing AIS fixes.
use super::*;
use std::sync::OnceLock;

const LAND: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/harbor-coast.txt.zlib"));
type Point = (f32, f32);

pub(super) struct Basin {
    pub width: usize,
    center: Point,
    scale: f32,
}

impl Basin {
    pub fn new(fb: &PixelFb) -> Self {
        // Spare width on a shallow shelf holds a square speed/course rose.
        let width = if fb.w > 3 * fb.h { fb.w - fb.h } else { fb.w };
        let (w, h) = (width as f32, fb.h as f32);
        Self {
            width,
            center: (w * 0.5, h * 0.5),
            scale: (w / 3.85).min(h / 1.48),
        }
    }

    pub fn project(&self, lon: f32, lat: f32) -> Point {
        // At 60° N one degree of longitude spans half a degree of latitude.
        (
            self.center.0 + (lon - 24.1) * 0.5 * self.scale,
            self.center.1 + (60.075 - lat) * self.scale,
        )
    }

    /// The modeled wake is a glyph. Bound both it and the heading line by
    /// the closest edge so the two sides always make the same angle.
    pub fn symbol_scale(&self, (x, y): Point) -> f32 {
        let margin = x
            .min(self.width as f32 - x)
            .min(y)
            .min(2. * self.center.1 - y);
        (self.scale / 216.).min((margin - 2.) / 106.).clamp(0., 1.)
    }

    pub fn backdrop(&self, fb: &mut PixelFb, pal: Palette) {
        if self.width == fb.w {
            self.land(fb, pal);
        } else {
            ext_ui::subpanel(fb, 0, self.width, |map| self.land(map, pal));
            fb.vline_1px(self.width, color_rgb(pal.secondary), 0.55, 2);
        }
    }

    fn land(&self, fb: &mut PixelFb, pal: Palette) {
        static RINGS: OnceLock<Vec<Vec<Point>>> = OnceLock::new();
        let rings = RINGS.get_or_init(|| crate::asset_codec::land_rings(LAND, |x, y| (x, y)));
        let projected: Vec<Vec<_>> = rings
            .iter()
            .map(|ring| ring.iter().map(|&(x, y)| self.project(x, y)).collect())
            .collect();
        let slices: Vec<_> = projected.iter().map(Vec::as_slice).collect();
        let edge = color_rgb(pal.edge);
        let base = color_rgb(pal.night_bg);
        let rim = stage25d::lerp_rgb(edge, color_rgb(pal.secondary), 0.66);
        fb.fill_poly_even_odd(&slices, 0, fb.h, |fb, y, start, end| {
            let t = 0.54 - 0.23 * y as f32 / fb.h as f32;
            let land = stage25d::lerp_rgb(base, edge, t);
            fb.blend_span_u8(y, start, end, land, 243);
        });
        for line in projected.iter().flat_map(|p| p.windows(2)) {
            fb.line_aa(line[0], line[1], rim, 0.64, 1.3, 0.72, false);
        }
        self.chart_edges(fb, pal);
        for meridian in 20..=28 {
            let x = self.project(meridian as f32, 60.).0;
            if x >= 0. {
                fb.vline_1px(x as usize, edge, 0.66, 4);
            }
        }
        for half in 117..=123 {
            let y = self.project(24., half as f32 * 0.5).1;
            if y >= 0. {
                fb.hline_1px(y as usize, edge, 0.62, 4);
            }
        }
        stage25d::draw_chamber_frame(fb, edge, color_rgb(pal.primary));
    }

    // On very tall or wide panes the edges of the cropped land polygons
    // can be visible. Mark the chart limits instead of drawing false coasts.
    fn chart_edges(&self, fb: &mut PixelFb, pal: Palette) {
        let (left, top) = self.project(19.5, 61.8);
        let (right, bottom) = self.project(28.7, 58.4);
        let shade = color_rgb(pal.panel);
        let grid = color_rgb(pal.edge);
        for (lo, hi, boundary) in [(0., left + 1., left), (right - 1., fb.w as f32, right)] {
            if boundary >= 0. && boundary < fb.w as f32 {
                fb.fill_rect_over(lo as usize, 0, (hi - lo).ceil() as usize, fb.h, shade, 1.);
                fb.vline_1px(boundary as usize, grid, 0.85, 0);
            }
        }
        for (lo, hi, boundary) in [(0., top + 1., top), (bottom - 1., fb.h as f32, bottom)] {
            if boundary >= 0. && boundary < fb.h as f32 {
                fb.fill_rect_over(0, lo as usize, fb.w, (hi - lo).ceil() as usize, shade, 1.);
                fb.hline_1px(boundary as usize, grid, 0.85, 0);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn projected_shore_and_fixes_share_the_same_scale_at_each_aspect() {
        for (w, h) in [(192, 80), (400, 156), (360, 90), (144, 312)] {
            let mut fb = PixelFb::default();
            fb.resize_clear(w, h);
            let chart = Basin::new(&fb);
            let p = chart.project(24., 60.);
            let q = chart.project(25., 60.5);
            assert!((q.0 - p.0 - (p.1 - q.1)).abs() < 0.001);
            for lon in [21., 27.2] {
                for lat in [59.6, 60.55] {
                    let (x, y) = chart.project(lon, lat);
                    let pad = 106. * chart.symbol_scale((x, y));
                    assert!(x > pad && x + pad < chart.width as f32);
                    assert!(y > pad && y + pad < h as f32);
                }
            }
            chart.backdrop(&mut fb, theme::pal());
            assert!(fb.rgba.as_chunks::<4>().0.iter().any(|p| p[1] > 60));
        }
    }
}
