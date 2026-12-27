//! One inverse projection for rendering and hit testing. Coastlines,
//! international borders and graticules are sampled in geographic space.
use super::{ECONOMIES, View, WORLD, display, inflate_zlib, inks};
use crate::{
    holo::{
        fb::PixelFb,
        stage25d::{lerp_rgb, scale_rgb},
    },
    input::OrbitCamera,
};
use display::{Inks, Pane, Point, px};
use ratatui::layout::Rect;
use std::{
    f32::consts::{PI, TAU},
    sync::LazyLock,
};
type Ink = [u8; 3];
const WIDTH: usize = 2880;
const HEIGHT: usize = WIDTH / 2;
const CENTER: Point = (0.253, 0.456);
static LAND: LazyLock<Vec<u8>> = LazyLock::new(|| {
    inflate_zlib(include_bytes!(concat!(
        env!("WORLDDATA_FIXTURES_DIR"),
        "/atlas/borders.z"
    )))
});

pub(super) fn color(k: Inks, t: f32) -> Ink {
    let ramp = [
        lerp_rgb(k.blue, k.panel, 0.26),
        k.cool,
        k.primary,
        k.warm,
        k.alert,
    ];
    let t = (1. - (1. - t).sqrt()) * 3.999;
    let i = t as usize;
    lerp_rgb(ramp[i], ramp[i + 1], t - i as f32)
}

struct Texture {
    land: [Ink; WORLD + 2],
    k: Inks,
    focus: usize,
}
impl Texture {
    fn new(v: &View) -> Self {
        let k = inks();
        let mut land = [lerp_rgb(k.dim, k.panel, 0.55); WORLD + 2];
        land[0] = lerp_rgb(k.blue, k.night, 0.84);
        for &peer in &v.ranking {
            land[v.group.sites[peer.site] + 2] = color(k, v.fraction(peer));
        }
        Self {
            land,
            k,
            focus: v.id + 2,
        }
    }
    fn sample(&self, (i, j): (usize, usize), light: f32, rim: f32) -> Ink {
        let k = self.k;
        let index = j * WIDTH + i;
        let code = LAND[index] as usize;
        let mut base = self.land[code];
        let boundary = LAND[index] != LAND[index.saturating_sub(1)]
            || LAND[index] != LAND[index.saturating_sub(WIDTH)];
        if boundary {
            base = if code == self.focus {
                k.text
            } else {
                lerp_rgb(k.night, k.frost, 0.46)
            };
        } else if code == self.focus {
            base = lerp_rgb(base, k.text, 0.14);
        }
        if i.is_multiple_of(120) || j.is_multiple_of(120) {
            base = lerp_rgb(base, k.frost, if code == 0 { 0.24 } else { 0.10 });
        }
        lerp_rgb(scale_rgb(base, light), k.cool, rim * 0.62)
    }
}

pub(super) struct Projection {
    center: Point,
    flat: bool,
    latitude: f32,
    longitude: f32,
    sin: f32,
    cos: f32,
    radius: Point,
}
impl Projection {
    pub fn new(area: Rect, cam: OrbitCamera, v: &View) -> Self {
        let site = ECONOMIES[v.id];
        let flat = v.state.flat;
        let q = |a: f32| (a * 160.).round() / 160.;
        let latitude = (site.lat.to_radians() + q(cam.pitch_off)).clamp(-1.5, 1.5);
        let longitude = site.lon.to_radians() + q(cam.yaw_off);
        let (sin, cos) = latitude.sin_cos();
        let (w, h) = display::pixels(area);
        let r = (w as f32 * 0.218).min(h as f32 * 0.409);
        let radius = if flat {
            // Plate carrée covers 360 by 180 degrees. Fit the actual pixel
            // surface so a square tile or a tall font cannot stretch continents.
            let rx = (w as f32 * 0.237).min(h as f32 * 0.70);
            (rx / w as f32, 0.5 * rx / h as f32)
        } else {
            (r / w as f32, r / h as f32)
        };
        Self {
            center: CENTER,
            flat,
            latitude,
            longitude,
            sin,
            cos,
            radius,
        }
    }
    pub fn key(&self) -> (u32, u32) {
        (self.latitude.to_bits(), self.longitude.to_bits())
    }
    fn unproject(&self, x: f32, y: f32) -> Option<(usize, usize)> {
        let (u, v) = if self.flat {
            if x.abs() > 1. || y.abs() > 1. {
                return None;
            }
            (0.5 + x * 0.5, 0.5 - y * 0.5)
        } else {
            let depth = 1. - x * x - y * y;
            if depth < 0. {
                return None;
            }
            let z = depth.sqrt();
            let lon = self.longitude + x.atan2(z * self.cos - y * self.sin);
            let lat = (y * self.cos + z * self.sin).clamp(-1., 1.).asin();
            (0.5 + lon / TAU, 0.5 - lat / PI)
        };
        Some((
            (u.rem_euclid(1.) * WIDTH as f32) as usize % WIDTH,
            ((v * HEIGHT as f32) as usize).min(HEIGHT - 1),
        ))
    }
    pub fn pick(&self, p: Point) -> Option<usize> {
        let (i, j) = self.unproject(
            (p.0 - self.center.0) / self.radius.0,
            (self.center.1 - p.1) / self.radius.1,
        )?;
        (LAND[j * WIDTH + i] as usize).checked_sub(2)
    }
    fn focus(&self, v: &View) -> Option<Point> {
        let site = ECONOMIES[v.id];
        self.project(site.lat, site.lon)
    }
    fn project(&self, lat: f32, lon: f32) -> Option<Point> {
        let (x, y) = if self.flat {
            (lon / 180., lat / 90.)
        } else {
            let (a, b) = (lon.to_radians() - self.longitude).sin_cos();
            let (c, d) = lat.to_radians().sin_cos();
            if c * self.sin + d * self.cos * b < 0. {
                return None;
            }
            (d * a, c * self.cos - d * self.sin * b)
        };
        Some((
            self.center.0 + x * self.radius.0,
            self.center.1 - y * self.radius.1,
        ))
    }
    pub fn draw(&self, f: &mut PixelFb, v: &View) {
        let texture = Texture::new(v);
        let k = texture.k;
        let (cx, cy) = px(f, self.center);
        let radius = self.radius.0 * f.w as f32;
        if self.flat {
            self.rulers(f, k);
        } else {
            self.dial(f, (cx, cy), radius, k);
        }
        self.paint(f, &texture);
        if let Some(p) = self.focus(v) {
            let (x, y) = px(f, p);
            let r = (radius * 0.039).clamp(2.5, 12.);
            f.ring_aa(x, y, r + 1.4, k.night, 1.8, 2.2, 0.92, false);
            f.ring_aa(x, y, r, k.text, 1.1, 3., 1., true);
            f.ring_aa(x, y, r * 1.65, k.text, 0.55, 0.95, 0.68, true);
            f.dot_glow(x, y, k.warm, 1.7, 2.7, 1., true);
        }
        let [a, y, b, z] = Pane(0.115, 0.945, 0.391, 0.961).bounds(f);
        for x in a..b {
            let ink = color(k, (x - a) as f32 / (b - a) as f32);
            for j in y..z.max(y + 1).min(f.h) {
                f.set_px(x, j, ink[0], ink[1], ink[2], 255);
            }
        }
    }
    fn rulers(&self, f: &mut PixelFb, k: Inks) {
        let (cx, cy) = self.center;
        let (w, h) = self.radius;
        for edge in [-1., 1.] {
            let a = cx + w * edge;
            let b = cy + h * edge;
            display::line(f, (cx - w, b), (cx + w, b), k.blue, 0.82);
            display::line(f, (a, cy - h), (a, cy + h), k.blue, 0.82);
            for i in -6..=6 {
                let x = cx + w * (i as f32 / 6.);
                display::line(f, (x, b), (x, b + 0.016 * edge), k.cool, 0.9);
            }
            for i in -3..=3 {
                let y = cy + h * (i as f32 / 3.);
                display::line(f, (a, y), (a + 0.009 * edge, y), k.cool, 0.9);
            }
        }
    }
    pub(super) fn map_labels(&self, b: &mut ratatui::buffer::Buffer, r: Rect, v: &View) {
        if !self.flat || r.height < 12 || self.radius.1 > 0.27 {
            return;
        }
        let (Some(high), Some(low)) = (v.ranking.first(), v.ranking.last()) else {
            return;
        };
        let p = crate::theme::pal();
        let report = |peer: &super::Peer| {
            let place = v.group.places[peer.site];
            format!("{} {}", place.id, super::number(Some(peer.value)))
        };
        let span = format!("{} - {}", report(low), report(high));
        let caption = format!("{} REPORTS", v.ranking.len());
        display::tag(b, r, [0.018, 0.12, 0.49], &caption, p.secondary);
        display::tag(b, r, [0.01, 0.811, 0.50], &span, p.text);
    }
    fn dial(&self, f: &mut PixelFb, (x, y): Point, r: f32, k: Inks) {
        f.ring_aa(x, y, r, k.cool, 1., (r * 0.055).max(2.), 0.8, true);
        f.ring_aa(x, y, r * 1.048, k.blue, 0.6, 1., 0.62, true);
        for i in 0..120 {
            let (a, b) = (i as f32 * TAU / 120.).sin_cos();
            let at = |s: f32| (x + a * r * s, y + b * r * s);
            let (t, ink) = if i % 10 == 0 {
                (1.087, k.primary)
            } else {
                (1.062, k.edge)
            };
            f.line_aa(at(1.044), at(t), ink, 0.78, 0.9, 0.88, true);
        }
    }
    fn paint(&self, f: &mut PixelFb, tex: &Texture) {
        let (dx, dy) = self.radius;
        let [l, t, r, b] = Pane(
            self.center.0 - dx,
            self.center.1 - dy,
            self.center.0 + dx,
            self.center.1 + dy,
        )
        .bounds(f);
        for j in t..b {
            let y = (self.center.1 - (j as f32 + 0.5) / f.h as f32) / dy;
            for i in l..r {
                let x = ((i as f32 + 0.5) / f.w as f32 - self.center.0) / dx;
                let Some(id) = self.unproject(x, y) else {
                    continue;
                };
                let (light, rim) = if self.flat {
                    (1., 0.)
                } else {
                    let z = (1. - x * x - y * y).max(0.).sqrt();
                    let edge = (1. - z) * (1. - z);
                    (0.6 + 0.43 * z + 0.19 * (y - x), edge * edge)
                };
                let [red, g, b] = tex.sample(id, light, rim);
                f.set_px(i, j, red, g, b, 255);
            }
        }
    }
}

/// A nominal section locator uses the same coastlines and camera as the
/// country viewer. Project from geographic coordinates even across 180°.
pub(in crate::observatories) fn locator(
    f: &mut PixelFb,
    pane: Pane,
    points: &[Point],
    selected: usize,
    cam: OrbitCamera,
) {
    let k = inks();
    let (lat, lon) = points[points.len() / 2];
    let latitude = (lat.to_radians() + cam.pitch_off).clamp(-1.56, 1.56);
    let (sin, cos) = latitude.sin_cos();
    let r = 0.434 * ((pane.2 - pane.0) * f.w as f32).min((pane.3 - pane.1) * f.h as f32);
    let center = pane.pt(0.5, 0.5);
    let globe = Projection {
        center,
        flat: false,
        latitude,
        longitude: lon.to_radians() + cam.yaw_off,
        sin,
        cos,
        radius: (r / f.w as f32, r / f.h as f32),
    };
    let mut land = [lerp_rgb(k.shelf, k.blue, 0.25); WORLD + 2];
    land[0] = k.ocean;
    globe.dial(f, px(f, center), r, k);
    globe.paint(
        f,
        &Texture {
            land,
            k,
            focus: usize::MAX,
        },
    );
    let project = |(a, b)| globe.project(a, b);
    let points_px: Vec<_> = points
        .iter()
        .map(|&pt| project(pt).map(|p| px(f, p)))
        .collect();
    for w in points_px.windows(2) {
        if let [Some(u), Some(v)] = *w {
            f.line_aa(u, v, k.warm, 1.1, 1.65, 0.89, true);
        }
    }
    if let Some((x, y)) = points_px[selected] {
        f.ring_aa(x, y, (r * 0.058).max(2.5), k.text, 1., 2., 1., true);
        f.dot_glow(x, y, k.alert, 1.75, 2., 1., true);
    }
}

#[cfg(test)]
mod tests {
    use super::super::{PEOPLE, State};
    use super::*;
    #[test]
    fn geography_and_cell_selection_use_the_same_indices() {
        assert_eq!(LAND.len(), WIDTH * HEIGHT);
        assert!(LAND.iter().all(|&id| id as usize <= WORLD + 1));
        for code in [
            "IND", "AUS", "BRA", "CAN", "KEN", "USA", "DEU", "EGY", "CHN",
        ] {
            let site = PEOPLE.places.iter().position(|p| p.id == code).unwrap();
            for flat in [true, false] {
                let s = State {
                    site,
                    flat,
                    ..Default::default()
                };
                let v = View::new(PEOPLE, s, 0);
                for (width, height) in [(90, 25), (40, 20), (120, 12)] {
                    let area = Rect::new(3, 5, width, height);
                    let p = Projection::new(area, OrbitCamera::default(), &v);
                    assert_eq!(p.pick(p.focus(&v).unwrap()), Some(v.id), "{code}");
                    let (w, h) = display::pixels(area);
                    let ratio = (p.radius.0 * w as f32) / (p.radius.1 * h as f32);
                    assert!((ratio - if flat { 2. } else { 1. }).abs() < 0.001);
                }
            }
        }
    }
}
