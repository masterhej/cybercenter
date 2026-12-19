use crate::{
    basin_replay_ctrl::BasinCtrl,
    basin_replay_data::{N, Reading, plates, series},
    holo::{
        self,
        cache::{self, BackdropKey},
        color_rgb,
        fb::PixelFb,
        stage25d,
    },
    palette::Palette,
};

pub(crate) const GRAPH: [f32; 4] = [0.085, 0.809, 0.958, 0.950];
pub(crate) const LOW_DAY: usize = 202;
type Pt = (f32, f32);
type Rgb = [u8; 3];

pub(crate) fn image_rect(w: f32, h: f32) -> [f32; 4] {
    let iw = (w * 0.63).min(h * 0.588 * 1.5);
    let ih = iw / 1.5;
    let x = w * 0.353 - iw * 0.5;
    let y = h * 0.379 - ih * 0.5;
    [x, y, x + iw, y + ih]
}

fn scale(w: usize, h: usize, x: f32, y: f32) -> Pt {
    (w as f32 * x, h as f32 * y)
}

fn graph_point(f: &PixelFb, x: f32, v: f32) -> Pt {
    let [l, t, r, b] = GRAPH;
    scale(f.w, f.h, l + x * (r - l), b - v * (b - t))
}

fn wire(f: &mut PixelFb, a: Pt, b: Pt, ink: Rgb, strength: f32) {
    f.line_aa(a, b, ink, 0.74, 2., strength, false);
}

pub(crate) fn readout(d: Reading, storage: bool) -> Option<f32> {
    if storage {
        d.storage.map(|x| (x as f32 / 1e6 - 5.) / 5.)
    } else {
        d.stage.map(|x| (x - 3510.) / 80.)
    }
}

fn graph(f: &mut PixelFb, p: &Palette, storage: bool) {
    let (edge, secondary, beam) = (
        color_rgb(p.edge),
        color_rgb(p.secondary),
        color_rgb(p.primary),
    );
    let (l, t) = graph_point(f, 0., 1.);
    let (r, b) = graph_point(f, 1., 0.);
    f.fill_rect_over(
        l as usize,
        t as usize,
        (r - l) as usize,
        (b - t) as usize,
        color_rgb(p.panel),
        0.6,
    );
    for j in 0..=4 {
        let v = j as f32 / 4.;
        wire(f, graph_point(f, 0., v), graph_point(f, 1., v), edge, 0.64);
        wire(f, graph_point(f, v, 0.), graph_point(f, v, 1.), edge, 0.43);
    }
    let mut prev = None;
    for (j, d) in series().iter().enumerate() {
        let next = readout(*d, storage).map(|v| graph_point(f, j as f32 / (N - 1) as f32, v));
        if let (Some(a), Some(b)) = (prev, next) {
            f.line_aa(a, b, beam, 1.1, 3.6, 0.95, false);
        }
        prev = next;
    }
    let x = LOW_DAY as f32 / (N - 1) as f32;
    for j in 0..7 {
        wire(
            f,
            graph_point(f, x, j as f32 / 7.),
            graph_point(f, x, (j as f32 + 0.5) / 7.),
            secondary,
            0.85,
        );
    }
}

fn back(f: &mut PixelFb, p: &Palette, storage: bool) {
    f.fill_bg(color_rgb(p.night_bg));
    let edge = color_rgb(p.edge);
    for j in 0..3 {
        let x = 0.697 + j as f32 * 0.006;
        wire(
            f,
            scale(f.w, f.h, x, 0.081),
            scale(f.w, f.h, x, 0.675),
            edge,
            0.50,
        );
    }
    for y in [0.219, 0.373, 0.525, 0.665] {
        wire(
            f,
            scale(f.w, f.h, 0.727, y),
            scale(f.w, f.h, 0.956, y),
            edge,
            0.62,
        );
    }
    graph(f, p, storage);
    stage25d::draw_chamber_frame(f, edge, color_rgb(p.primary));
}

fn photo(f: &mut PixelFb, p: &Palette, wipe: u8) {
    let [l, t, r, b] = image_rect(f.w as f32, f.h as f32);
    let split = l + (r - l) * f32::from(wipe) / 100.;
    let shots = plates();
    for y in (t.ceil() as usize..b as usize).step_by(2) {
        let v = (((y as f32 - t) * 480. / (b - t)) as usize).min(479);
        for x in (l.ceil() as usize..r as usize).step_by(2) {
            let u = (((x as f32 - l) * 720. / (r - l)) as usize).min(719);
            let i = (u + v * 720) * 3;
            let [r, g, b] = shots[usize::from(x as f32 >= split)].0[i..i + 3]
                .try_into()
                .unwrap();
            f.set_block(x, y, 2, [r, g, b]);
        }
    }
    photo_trim(f, p, [l, t, r, b], split);
}

fn photo_trim(f: &mut PixelFb, p: &Palette, [l, t, r, b]: [f32; 4], split: f32) {
    let edge = color_rgb(p.edge);
    let rim = color_rgb(p.primary);
    f.fill_quad_over(
        [(l, b), (r, b), (r + 6., b + 6.), (l + 6., b + 6.)],
        edge,
        0.73,
    );
    for (a, b) in [
        ((l, t), (r, t)),
        ((r, t), (r, b)),
        ((r, b), (l, b)),
        ((l, b), (l, t)),
    ] {
        wire(f, a, b, rim, 0.72);
    }
    if split > l + 0.1 && split < r - 0.1 {
        f.line_aa((split, t), (split, b), rim, 0.92, 4., 0.95, false);
        f.ring_aa(split, (t + b) * 0.5, 8., rim, 1., 2.4, 0.99, false);
    }
}

pub(crate) fn draw(f: &mut PixelFb, p: &Palette, mode: BasinCtrl, tick: u64) {
    let key = BackdropKey {
        tag: 995,
        w: f.w as u16,
        h: f.h as u16,
        pal_hash: holo::palette_hash(*p),
        params: u64::from(mode.storage),
    };
    cache::get_or_render(f, key, false, |f| back(f, p, mode.storage));
    photo(f, p, mode.wipe);
    let day = mode.day(tick);
    let x = day as f32 / (N - 1) as f32;
    let accent = color_rgb(p.reticle);
    wire(
        f,
        graph_point(f, x, 0.),
        graph_point(f, x, 1.),
        accent,
        0.94,
    );
    if let Some(v) = readout(series()[day], mode.storage) {
        let (cx, cy) = graph_point(f, x, v);
        f.dot_glow(cx, cy, accent, 3., 11., 0.99, true);
    }
}
