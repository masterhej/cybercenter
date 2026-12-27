//! Regional Natural Earth maps for the Places locator and buoy tracks.
use crate::{
    holo::{self, color_rgb, fb::PixelFb, grid},
    palette::Palette,
};
use ratatui::layout::Rect;
type Geo = (f64, f64);
type XY = (f32, f32);
fn size(fb: &PixelFb) -> XY {
    ((fb.w - 1) as f32, (fb.h - 1) as f32)
}
use std::sync::LazyLock;

#[derive(Clone, Copy)]
pub(crate) struct Region {
    pub(crate) center: Geo,
    half: Geo,
}

fn wrap(delta: f64) -> f64 {
    (delta + 180.).rem_euclid(360.) - 180.
}

impl Region {
    pub(crate) fn from_bounds((south, north, west, east): (f64, f64, f64, f64)) -> Self {
        Self {
            center: ((north + south) * 0.5, (east + west) * 0.5),
            half: ((north - south) * 0.5, (east - west) * 0.5),
        }
    }

    // For Nearby keep the reference point fixed, widening in steps until
    // both it and the highlighted result fit. Distant pairs use the globe.
    pub(crate) fn new(anchor: Geo, focus: Geo, plot: Rect) -> Option<Self> {
        let (w, h) = grid::pixels(plot);
        let aspect = (w as f64 / h.max(1) as f64).clamp(0.6, 4.);
        let scale = aspect / anchor.0.to_radians().cos().max(0.24);
        for lat in [3., 6., 12., 24.] {
            let lon = (lat * scale).min(150.);
            if (focus.0 - anchor.0).abs() <= lat * 0.86
                && wrap(focus.1 - anchor.1).abs() <= lon * 0.90
            {
                return Some(Self {
                    center: anchor,
                    half: (lat, lon),
                });
            }
        }
        None
    }

    pub(crate) fn signature(self) -> u64 {
        holo::sig_hash(&[
            self.center.0.to_bits(),
            self.center.1.to_bits(),
            self.half.0.to_bits(),
            self.half.1.to_bits(),
        ])
    }

    pub(crate) fn pin(self, (lat, lon): Geo, dims: XY) -> Option<XY> {
        let delta = (lat - self.center.0, wrap(lon - self.center.1));
        if delta.0.abs() >= 0.96 * self.half.0 || delta.1.abs() >= 0.98 * self.half.1 {
            return None;
        }
        Some(self.point(delta, dims))
    }

    fn point(self, (lat, lon): Geo, (w, h): XY) -> XY {
        (
            (0.5 + 0.5 * lon / self.half.1) as f32 * w,
            (0.5 - 0.5 * lat / self.half.0) as f32 * h,
        )
    }

    pub(crate) fn backdrop(self, fb: &mut PixelFb, pal: Palette) {
        self.geography(fb, pal);
        self.graticule(fb, pal);
    }

    pub(crate) fn geography(self, fb: &mut PixelFb, pal: Palette) {
        let ink = color_rgb(pal.secondary);
        fb.fill_bg(color_rgb(pal.panel));
        let [land, rivers, lakes] = &*LAYERS;
        let draw = |fb: &mut PixelFb, paths: &[Path], style| {
            for path in paths {
                for shift in [-360., 0., 360.] {
                    if path.overlaps(self, shift) {
                        self.draw_path(fb, path, shift, style);
                    }
                }
            }
        };
        draw(fb, land, (Some((ink, 40)), ink, 0.79));
        draw(fb, rivers, (None, ink, 0.49));
        draw(fb, lakes, (Some((color_rgb(pal.panel), 255)), ink, 0.84));
    }

    fn graticule(self, fb: &mut PixelFb, pal: Palette) {
        let step = ((self.half.0 / 3.) as usize).max(1);
        let dims = size(fb);
        let color = color_rgb(pal.muted);
        for lon in (-180..180).step_by(step) {
            if let Some((x, _)) = self.pin((self.center.0, lon as f64), dims) {
                fb.vline_1px(x as usize, color, 0.24, 4);
            }
        }
        for lat in (-90..=90).step_by(step) {
            if let Some((_, y)) = self.pin((lat as f64, self.center.1), dims) {
                fb.hline_1px(y as usize, color, 0.24, 4);
            }
        }
    }

    fn draw_path(self, fb: &mut PixelFb, path: &Path, shift: f64, (fill, ink, gain): Stroke) {
        let dims = size(fb);
        let points: Vec<_> = path
            .points
            .iter()
            .map(|&(y, x)| self.point((y - self.center.0, x + shift - self.center.1), dims))
            .collect();
        if let Some((color, opacity)) = fill {
            let y0 = self.point((path.north - self.center.0, 0.), dims).1 as usize;
            let y1 = self.point((path.south - self.center.0, 0.), dims).1 as usize + 2;
            fb.fill_poly_even_odd(&[&points], y0, y1, |fb, y, x0, x1| {
                fb.blend_span_u8(y, x0, x1, color, opacity)
            });
        }
        for (line, geo) in points.windows(2).zip(path.points.windows(2)) {
            // Polygon seams along the antimeridian are not coastlines.
            if geo[0].1.abs() != 180. || geo[1].1.abs() != 180. {
                fb.line_aa(line[0], line[1], ink, 0.68, 0., gain, false);
            }
        }
    }
}

type Stroke = (Option<([u8; 3], u32)>, [u8; 3], f32);

struct Path {
    points: Box<[Geo]>,
    south: f64,
    west: f64,
    north: f64,
    east: f64,
}

impl Path {
    fn decode(bytes: &[u8]) -> Self {
        let (mut y, mut x) = (0_i16, 0_i16);
        let points: Box<[_]> = bytes
            .as_chunks::<4>()
            .0
            .iter()
            .map(|&[a, b, c, d]| {
                x += i16::from_le_bytes([a, b]);
                y += i16::from_le_bytes([c, d]);
                (f64::from(y) / 100., f64::from(x) / 100.)
            })
            .collect();
        let mut path = Self {
            points,
            south: 90.,
            west: 180.,
            north: -90.,
            east: -180.,
        };
        for &(lat, lon) in &path.points {
            path.south = path.south.min(lat);
            path.north = path.north.max(lat);
            path.west = path.west.min(lon);
            path.east = path.east.max(lon);
        }
        path
    }

    fn overlaps(&self, view: Region, shift: f64) -> bool {
        let (lat, lon) = view.center;
        let (y, x) = view.half;
        self.east + shift >= lon - x
            && self.west + shift <= lon + x
            && self.north >= lat - y
            && self.south <= lat + y
    }
}

// Three zero-terminated lists of Natural Earth polylines. Keep this
// geography out of the working set until a regional view opens.
static LAYERS: LazyLock<[Vec<Path>; 3]> = LazyLock::new(|| {
    let data = crate::asset_codec::inflate_zlib(include_bytes!(concat!(
        env!("WORLDDATA_ASSETS_DIR"),
        "/locator-region.z"
    )));
    let mut bytes = data.as_slice();
    let layers = std::array::from_fn(|_| {
        let mut paths = Vec::new();
        while let Some((n, tail)) = bytes.split_first_chunk::<2>() {
            let (coords, rest) = tail.split_at(usize::from(u16::from_le_bytes(*n)) * 4);
            bytes = rest;
            if coords.is_empty() {
                break;
            }
            paths.push(Path::decode(coords));
        }
        paths
    });
    assert!(bytes.is_empty());
    layers
});

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn regional_bounds_know_about_wrap_and_discrete_scale() {
        let plot = Rect::new(0, 0, 52, 14);
        let region = Region::new((45., 179.), (45., -179.), plot).unwrap();
        let dims = (100., 50.);
        let (x, y) = region.pin((45., -179.), dims).unwrap();
        assert!(x > 50. && x < 100. && y == 25.);
        assert!(region.pin((45., 0.), dims).is_none());
        assert!(Region::new((45., 179.), (-45., 179.), plot).is_none());
        for paths in LAYERS.iter() {
            assert!(paths.len() > 400);
            for path in paths {
                assert!(path.north <= 90. && path.south >= -90.);
                assert!(path.east <= 180. && path.west >= -180.);
            }
        }
    }
}
