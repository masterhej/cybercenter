//! Local projections for Fintraffic and Kystverket. Use the identical transform
//! for the cached chart and the changing AIS fixes.
use super::*;
use std::sync::OnceLock;

const LAND: &[u8] = include_bytes!(concat!(
    env!("WORLDDATA_COMPRESSED_DIR"),
    "/harbor-coast.txt.zlib"
));
type Point = (f32, f32);

pub(super) struct Basin {
    pub width: usize,
    place: usize,
    center: Point,
    origin: Point,
    degrees: Point,
    longitude_scale: f32,
    scale: f32,
}

impl Basin {
    pub fn new(fb: &PixelFb, place: usize) -> Self {
        // Spare width on a shallow shelf holds a square speed/course rose.
        let width = if fb.w > 3 * fb.h { fb.w - fb.h } else { fb.w };
        let (w, h) = (width as f32, fb.h as f32);
        let area = BASINS[place];
        let origin = (
            (area.east + area.west) * 0.5,
            (area.north + area.south) * 0.5,
        );
        let degrees = (area.east - area.west, area.north - area.south);
        let longitude_scale = origin.1.to_radians().cos();
        Self {
            place,
            width,
            center: (w * 0.5, h * 0.5),
            origin,
            degrees,
            longitude_scale,
            scale: (w / (1.24 * degrees.0 * longitude_scale)).min(h / (1.52 * degrees.1)),
        }
    }

    pub fn project(&self, lon: f32, lat: f32) -> Point {
        (
            self.center.0 + (lon - self.origin.0) * self.longitude_scale * self.scale,
            self.center.1 + (self.origin.1 - lat) * self.scale,
        )
    }

    /// The modeled wake is a glyph. Bound both it and the heading line by
    /// the closest edge so the two sides always make the same angle.
    pub fn symbol_scale(&self, (x, y): Point) -> f32 {
        let margin = x
            .min(self.width as f32 - x)
            .min(y)
            .min(2. * self.center.1 - y);
        (self.scale * self.degrees.1 / 205.)
            .min((margin - 2.) / 106.)
            .clamp(0., 1.)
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
        static CHARTS: OnceLock<String> = OnceLock::new();
        let data = CHARTS.get_or_init(|| crate::asset_codec::inflate_zlib_str(LAND));
        let projected = regions::chart(data, self.place, false, |p| self.project(p.lon, p.lat));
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
        self.graticule(fb, edge);
        stage25d::draw_chamber_frame(fb, edge, color_rgb(pal.primary));
    }

    fn graticule(&self, fb: &mut PixelFb, edge: [u8; 3]) {
        let (lon, lat) = self.origin;
        let (dx, dy) = self.degrees;
        let lon_step = if dx < 2. { 0.25 } else { 0.5 };
        let lat_step = if dy < 1. { 0.25 } else { 0.5 };
        let first = ((lon - dx * 0.75) / lon_step).ceil() as i32;
        let last = ((lon + dx * 0.75) / lon_step).floor() as i32;
        for i in first..=last {
            let x = self.project(i as f32 * lon_step, lat).0;
            if x >= 0. {
                fb.vline_1px(x as usize, edge, 0.66, 4);
            }
        }
        let first = ((lat - dy) / lat_step).ceil() as i32;
        let last = ((lat + dy) / lat_step).floor() as i32;
        for i in first..=last {
            let y = self.project(lon, i as f32 * lat_step).1;
            if y >= 0. {
                fb.hline_1px(y as usize, edge, 0.62, 4);
            }
        }
    }

    // On very tall or wide panes the edges of the cropped land polygons
    // can be visible. Mark the chart limits instead of drawing false coasts.
    fn chart_edges(&self, fb: &mut PixelFb, pal: Palette) {
        let (lon, lat) = self.origin;
        let (dx, dy) = self.degrees;
        let (left, top) = self.project(lon - dx * 0.75, lat + dy);
        let (right, bottom) = self.project(lon + dx * 0.75, lat - dy);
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
            for (i, area) in BASINS.iter().enumerate() {
                let chart = Basin::new(&fb, i);
                let (lon, lat) = chart.origin;
                let p = chart.project(lon, lat);
                let q = chart.project(lon + 1., lat + lat.to_radians().cos());
                assert!((q.0 - p.0 - (p.1 - q.1)).abs() < 0.003);
                for x in [area.west, area.east] {
                    for y in [area.south, area.north] {
                        let (x, y) = chart.project(x, y);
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
}
