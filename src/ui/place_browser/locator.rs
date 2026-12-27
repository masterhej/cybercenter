//! World locator for the current results. Use the same projection for
//! graphics, text terminals and pointer hits. Nearby zooms around the
//! reference point. All pins stay in geographic coordinates.
use super::*;
use crate::holo::region::Region;
use crate::{
    holo::{
        self, Signature,
        cache::{self, BackdropKey},
        color_rgb,
        fb::PixelFb,
        grid, kitty,
    },
    palette::Palette,
};

type Geo = (f64, f64);
type XY = (f32, f32);

/// Keep room for at least seven selectable rows. In Library search the
/// locator can use space below the last result without changing paging.
pub(super) fn split(list: Rect, choices: &[Choice], library: bool) -> (Rect, Rect) {
    if list.width < 28
        || list.height < 18
        || !choices.iter().any(|c| c.place().coordinates.is_some())
    {
        return (list, Rect::default());
    }
    let height = (list.width / 4 + 2).min(list.height / 2);
    let top = Rect {
        height: list.height - height,
        ..list
    };
    if library && choices.len() + 2 > usize::from(top.height) {
        return (list, Rect::default());
    }
    (
        top,
        Rect {
            y: top.bottom(),
            height,
            ..list
        },
    )
}

pub(super) fn draw(
    frame: &mut Frame,
    area: Rect,
    hits: &mut HitMap,
    results: &[Choice],
    cursor: usize,
    near: Option<&Nearby>,
) {
    if area.is_empty() || cursor >= results.len() {
        return;
    }
    let selected = results[cursor];
    let region = focus(near, selected, inset(area, 1, 1));
    let mut signature = Signature::new();
    signature.push(region.map_or(0, Region::signature));
    let pal = theme::pal();
    signature.push(u64::from(holo::palette_hash(pal)));
    signature.push(cursor as u64);
    let mut n = 0;
    for choice in results {
        signature.push(((choice.kind as u64) << 32) | choice.index as u64);
        if project(region, *choice, (1., 1.)).is_some() {
            n += 1;
        }
    }
    let (title, tag) = if region.is_some() {
        ("REGION", format!("{n} of {}", results.len()))
    } else if selected.place().coordinates.is_some() {
        ("LOCATOR", format!("{n} mapped"))
    } else {
        ("LOCATOR", "No pin for selection".into())
    };
    let plot = theme::plate(frame, area, title, &tag, TEAL);
    hits.push(plot, HitTarget::Navigate(Navigation::PlaceMap(plot)));
    kitty::begin_instrument(selected.kind, "place-locator");
    grid::present(frame.buffer_mut(), plot, signature.finish(), |fb| {
        paint(fb, pal, results, selected, region, n);
    });
}

fn xy((lat, lon): Geo, (w, h): XY) -> XY {
    // Keep the outermost targets inside the frame at every resolution.
    (
        (0.025 + 0.95 * ((lon + 180.) / 360.) as f32) * w,
        (0.05 + 0.90 * ((90. - lat) / 180.) as f32) * h,
    )
}

fn size(fb: &PixelFb) -> XY {
    ((fb.w - 1) as f32, (fb.h - 1) as f32)
}

fn focus(near: Option<&Nearby>, selected: Choice, plot: Rect) -> Option<Region> {
    Region::new(
        near?.anchor.place().coordinates?,
        selected.place().coordinates?,
        plot,
    )
}

fn project(region: Option<Region>, choice: Choice, dims: XY) -> Option<XY> {
    let geo = choice.place().coordinates?;
    match region {
        Some(r) => r.pin(geo, dims),
        None => Some(xy(geo, dims)),
    }
}

fn paint(
    fb: &mut PixelFb,
    pal: Palette,
    results: &[Choice],
    selected: Choice,
    region: Option<Region>,
    n: usize,
) {
    let key = BackdropKey {
        tag: 0x7a11,
        w: fb.w as u16,
        h: fb.h as u16,
        pal_hash: holo::palette_hash(pal),
        params: region.map_or(0, Region::signature),
    };
    cache::get_or_render(fb, key, false, |fb| match region {
        Some(r) => r.backdrop(fb, pal),
        None => backdrop(fb, pal),
    });
    let dims = size(fb);
    let color = color_rgb(pal.primary);
    let many = n > 60;
    for (x, y) in results.iter().filter_map(|&c| project(region, c, dims)) {
        if many {
            fb.dot_glow(x, y, color, 0.8, 2.8, 0.60, false);
        } else {
            fb.dot_glow(x, y, color, 1.4, 4.6, 0.92, true);
        }
    }
    if region.is_some() {
        // The fixed reference stays visible even if filtered out.
        fb.ring_aa(
            dims.0 * 0.5,
            dims.1 * 0.5,
            (dims.0 * 0.011).clamp(2., 7.),
            color,
            1.,
            2.,
            0.8,
            false,
        );
    }
    if let Some((x, y)) = project(region, selected, dims) {
        let target = color_rgb(pal.warn);
        let r = (dims.0 * 0.02).clamp(3., 12.);
        fb.vline_1px(x as usize, target, 0.60, 4);
        fb.hline_1px(y as usize, target, 0.60, 4);
        fb.ring_aa(x, y, r, color_rgb(pal.night_bg), 2.1, 0., 0.90, false);
        fb.ring_aa(x, y, r, target, 0.86, 2.5, 1., false);
        fb.dot_glow(x, y, target, r * 0.36, r, 1., false);
    }
}

// The locator uses closed Natural Earth polygons for the land wash.
// The existing world chart's open coastline strokes carry the fine detail.
fn land(fb: &mut PixelFb, pal: Palette) {
    use std::sync::LazyLock;
    static DATA: LazyLock<Vec<u8>> = LazyLock::new(|| {
        crate::asset_codec::inflate_zlib(include_bytes!(concat!(
            env!("WORLDDATA_ASSETS_DIR"),
            "/locator-land.z"
        )))
    });
    let dims = size(fb);
    let mut bytes = DATA.as_slice();
    let mut polygons = Vec::new();
    while let Some((n, tail)) = bytes.split_first_chunk::<2>() {
        let (points, rest) = tail.split_at(usize::from(u16::from_le_bytes(*n)) * 4);
        bytes = rest;
        let ring: Vec<_> = points
            .as_chunks::<4>()
            .0
            .iter()
            .map(|&[a, b, c, d]| {
                let lon = f64::from(i16::from_le_bytes([a, b])) / 100.;
                let lat = f64::from(i16::from_le_bytes([c, d])) / 100.;
                xy((lat, lon), dims)
            })
            .collect();
        polygons.push(ring);
    }
    let color = color_rgb(pal.secondary);
    let rings = polygons.iter().map(Vec::as_slice).collect::<Vec<_>>();
    fb.fill_poly_even_odd(&rings, 0, fb.h, |f, y, x0, x1| {
        f.blend_span_u8(y, x0, x1, color, 33)
    });
}

fn backdrop(fb: &mut PixelFb, pal: Palette) {
    fb.fill_bg(color_rgb(pal.panel));
    land(fb, pal);
    let dims = size(fb);
    let grid = color_rgb(pal.muted);
    for i in (-180..=180).step_by(30) {
        let x = xy((0., i as f64), dims).0;
        fb.vline_1px(x as usize, grid, 0.21, 3);
    }
    for i in (-60..=60).step_by(30) {
        let y = xy((i as f64, 0.), dims).1;
        fb.hline_1px(y as usize, grid, 0.21, 3);
    }
    let ink = color_rgb(pal.secondary);
    for coast in crate::maps::coasts_lod(fb.w, 1.) {
        for line in coast.verts.windows(2) {
            let a = xy((line[0].lat, line[0].lon), dims);
            let b = xy((line[1].lat, line[1].lon), dims);
            fb.line_aa(a, b, ink, 0.52, 0., 0.67, false);
        }
    }
}

/// Clicking a dense cluster again cycles its near-coincident entries.
/// A hit only moves the highlight. Applying the selection is explicit.
pub(crate) fn pick(screen: &Screen, area: Rect, col: u16, row: u16) -> Option<usize> {
    if !area.contains((col, row).into()) {
        return None;
    }
    let (rows, current, nearby) = match screen {
        Screen::Places {
            channel,
            query,
            cursor,
            near,
            ..
        } => (
            places::ordered(*channel, query, near.as_deref()),
            *cursor,
            near.as_deref(),
        ),
        Screen::Library { query, cursor } => (places::results(None, query), *cursor, None),
        _ => return None,
    };
    let region = focus(nearby, *rows.get(current)?, area);
    let (w, h) = grid::pixels(area);
    let cw = w as f32 / f32::from(area.width);
    let ch = h as f32 / f32::from(area.height);
    let tx = (f32::from(col - area.x) + 0.5) * cw - 0.5;
    let ty = (f32::from(row - area.y) + 0.5) * ch - 0.5;
    let mut near: Vec<_> = rows
        .iter()
        .enumerate()
        .filter_map(|(i, choice)| {
            let (x, y) = project(region, *choice, ((w - 1) as f32, (h - 1) as f32))?;
            let distance = (x - tx).hypot(y - ty);
            (distance <= cw.hypot(ch) * 0.8).then_some((distance, i))
        })
        .collect();
    near.sort_by(|a, b| a.0.total_cmp(&b.0));
    let nearest = near.first()?.0;
    near.retain(|(d, _)| d - nearest < cw * 0.65);
    let offset = near
        .iter()
        .position(|&(_, i)| i == current)
        .map_or(0, |j| (j + 1) % near.len());
    Some(near[offset].1)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn locator_projects_neither_world_edge_out_of_view_and_selects_search_results() {
        for geo in [(-90., -180.), (90., 180.), (0., 0.)] {
            let (x, y) = xy(geo, (264., 170.));
            assert!(x > 0. && x < 264. && y > 0. && y < 170.);
        }
        let bounds = Rect::new(15, 20, 52, 14);
        let screen = Screen::Places {
            channel: Some(Kind::SuperiorIce),
            cursor: 0,
            query: String::new(),
            library: None,
            near: None,
            draft: Default::default(),
        };
        let matches: std::collections::HashSet<_> = bounds
            .positions()
            .filter_map(|p| pick(&screen, bounds, p.x, p.y))
            .collect();
        assert!(matches.len() >= 2);
        assert!(pick(&screen, bounds, 2, 4).is_none());
        let text = Screen::Library {
            query: "Choptank".to_owned(),
            cursor: 0,
        };
        let geo = places::results(None, "Choptank")[0]
            .place()
            .coordinates
            .unwrap();
        let (x, y) = xy(geo, (51., 13.));
        assert_eq!(
            pick(
                &text,
                bounds,
                bounds.x + x.round() as u16,
                bounds.y + y.round() as u16
            ),
            Some(0)
        );
        assert_eq!(pick(&text, bounds, bounds.x, bounds.y), None);
    }

    #[test]
    fn every_geographic_crop_fits_the_available_height() {
        let examples = places::results(None, "erie");
        for h in [0, 5, 17, 18, 26, 42] {
            let r = Rect::new(2, 5, 35, h);
            let (list, map) = split(r, &examples, false);
            assert!(!list.intersects(map));
            assert_eq!(list.height + map.height, h);
            if h >= 18 {
                assert!(list.height >= 9 && map.height >= 9);
            }
        }
    }
}
