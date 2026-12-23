use super::*;
use crate::{
    catalog::{PANELS, Source},
    holo::{
        self,
        kitty::{self, GpuCaps, GpuMode},
    },
    keymap,
    palette::ThemeId,
    scenes, theme,
    tracking::Tracking,
};
use std::collections::{BTreeMap, HashSet};

#[test]
fn fitted_stage_agrees_with_picking_at_every_drag_limit() {
    let bounds = holo::stage25d::Box3D::new(-2., 2., -0.2, 0.6, -1., 1.);
    for yaw in [-100., -0.4, 0., 0.6, 100.] {
        for pitch in [-10., 0.26, 0.9, 10.] {
            let s = display::Stage::fit(yaw, pitch, bounds, [0.1, 0.2, 0.8, 0.9]);
            for (x, h, z) in bounds.corners() {
                let p = s.at(x, h, z);
                assert!((0.099..0.801).contains(&p.0) && (0.199..0.901).contains(&p.1));
                let (a, b) = s.plane(p, h);
                assert!((a - x).abs() < 1e-4 && (b - z).abs() < 1e-4);
            }
        }
    }
}

fn instruments() -> impl Iterator<Item = (Kind, &'static Instrument)> {
    PANELS
        .iter()
        .copied()
        .filter_map(|k| get(k).map(|instrument| (k, instrument)))
}

#[test]
fn changing_places_during_a_tour_matches_stopping_on_the_visible_sample() {
    for kind in [
        Kind::PacificWavefront,
        Kind::StellarSpectra,
        Kind::PopulationAtlas,
        Kind::CountryClimate,
    ] {
        let instrument = get(kind).unwrap();
        let mut playing = Control::Empty;
        (instrument.action)(&mut playing, WidgetOp::Tour, 10, 0);
        let mut stopped = playing;
        (instrument.action)(&mut stopped, WidgetOp::Tour, 190, 0);
        let moved = playing.retarget(1, 190);
        assert_eq!(moved.atlas_place(), Some(1));
        assert_eq!(moved, stopped.retarget(1, 190), "{kind:?}");
    }
}

fn frame(kind: Kind, r: Rect, sc: &SceneState, caps: GpuCaps) -> Buffer {
    holo::begin_frame(caps, sc.ascii, sc.reduced_color, false);
    let mut buf = Buffer::empty(r);
    scenes::render(&mut buf, r, kind, sc);
    buf
}

fn minimum(kind: Kind) -> Rect {
    let (w, h) = kind.info().size.graphics.expect("minimum graphics area");
    Rect::new(5, 3, w, h)
}

#[test]
fn catalog_metadata_wires_the_entire_viewer() {
    for (kind, instrument) in instruments() {
        assert_eq!(
            kind.info().source,
            if kind == Kind::Daylight {
                Source::Local
            } else {
                Source::Archive
            }
        );
        assert!(kind.source_key().is_none(), "{kind:?}");
        assert!(kind.is_interactive(), "{kind:?}");
        assert!(
            instrument.sources.iter().any(|s| s.starts_with("https://")),
            "{kind:?}"
        );
        assert!(instrument.sources.len() >= 3, "{kind:?}");
        assert_eq!(keymap::widget_keys(kind), instrument.keys);
        assert!(instrument.keys.tab.is_some() && instrument.keys.item.is_some());
        let mut ctrl = Control::Empty;
        (instrument.action)(&mut ctrl, WidgetOp::Tab(1), 120, 0);
        assert_ne!(ctrl, Control::Empty, "{kind:?}");
    }
}

#[test]
fn primary_controls_fit_an_eighty_column_terminal_even_when_paused() {
    for (kind, _) in instruments() {
        let keys = keymap::widget_footer_entries(kind, true);
        let width: usize = keys
            .iter()
            .take_while(|(k, _)| *k != "E")
            .map(|(k, v)| k.len() + v.len() + 3)
            .sum();
        assert!(width <= 70, "{kind:?} needs {} columns", width + 10);
    }
}

#[test]
fn tiny_receipts_and_text_only_modes_never_advertise_an_invisible_plot() {
    let snapshots = BTreeMap::new();
    let track = Tracking::default();
    let mut sc = SceneState::demo_for_test(&snapshots, &track);
    for (kind, instrument) in instruments() {
        let min = minimum(kind);
        for (w, h, ascii, reduced) in [
            (0, 0, false, false),
            (1, 1, false, false),
            (10, 5, true, false),
            (24, 7, false, false),
            (53, 14, false, false),
            (min.width - 1, min.height, false, false),
            (min.width, min.height - 1, false, false),
            (148, 44, true, false),
            (148, 44, false, true),
        ] {
            let r = Rect::new(7, 3, w, h);
            sc.ascii = ascii;
            sc.reduced_color = reduced;
            let buf = frame(kind, r, &sc, GpuCaps::default());
            // A place name may contain Unicode. A text receipt must never
            // include a Braille plot or block pixels. ASCII mode is stricter.
            let text: String = buf.content.iter().map(|c| c.symbol()).collect();
            assert!(!ascii || text.is_ascii(), "{kind:?} {r:?}");
            assert!(
                !text.contains(['▀', '▄', '█'])
                    && !text
                        .chars()
                        .any(|ch| ('\u{2800}'..='\u{28ff}').contains(&ch)),
                "{kind:?} {r:?}"
            );
            if w >= 24 {
                assert!(
                    text.chars().any(|c| c.is_ascii_digit()),
                    "no reading on {kind:?} {r:?}: {text}"
                );
            }
            holo::skip_rects(|v| assert!(v.is_empty(), "{kind:?} {r:?}"));
            assert!(
                (instrument.pick)(r, r.x + w / 2, r.y + h / 2, &sc).is_none(),
                "{kind:?}"
            );
        }
    }
    holo::begin_frame(Default::default(), false, false, false);
}

#[test]
fn every_view_key_changes_the_text_readout() {
    let snapshots = BTreeMap::new();
    let r = Rect::new(2, 2, 76, 19);
    let text = |kind, track: &Tracking| {
        let mut sc = SceneState::demo_for_test(&snapshots, track);
        sc.ascii = true;
        frame(kind, r, &sc, GpuCaps::default())
            .content
            .into_iter()
            .map(|cell| cell.symbol().to_owned())
            .collect::<String>()
    };
    for (kind, instrument) in instruments() {
        let mut track = Tracking::default();
        let original = text(kind, &track);
        (instrument.action)(&mut track.observatory, WidgetOp::View, 0, track.place);
        let changed = text(kind, &track);
        assert!(changed.is_ascii(), "{kind:?}");
        assert!(
            changed != original,
            "View had no effect on {kind:?} in ASCII"
        );
    }
}

fn blocks(buf: &Buffer) -> Vec<(ratatui::style::Color, ratatui::style::Color)> {
    buf.content
        .iter()
        .filter(|cell| crate::holo::grid::is_graphic_cell(cell))
        .map(|c| (c.fg, c.bg))
        .collect()
}

fn checked_plot(r: Rect) -> Rect {
    holo::skip_rects(|v| {
        assert_eq!(v.len(), 1);
        assert_eq!(r.intersection(v[0]), v[0]);
        v[0]
    })
}

#[test]
fn every_theme_reaches_both_graphics_backends() {
    let snapshots = BTreeMap::new();
    let track = Tracking::default();
    let sc = SceneState::demo_for_test(&snapshots, &track);
    let caps = GpuCaps {
        mode: GpuMode::KittyDirect,
        cell_w: 4,
        cell_h: 8,
    };
    for (kind, _) in instruments() {
        let r = minimum(kind);
        let mut images = HashSet::new();
        let mut blocks_set = HashSet::new();
        for id in ThemeId::ALL {
            theme::with_palette(id.palette(), || {
                let buf = frame(kind, r, &sc, GpuCaps::default());
                let area = checked_plot(r);
                let colors = blocks(&buf);
                assert!(
                    colors.len() > 500
                        && colors.windows(2).any(|pair| pair[0] != pair[1])
                        && blocks_set.insert(colors),
                    "{kind:?} {id:?}"
                );
                let gpu = frame(kind, r, &sc, caps);
                assert_eq!(area, checked_plot(r));
                assert!(blocks(&gpu).is_empty());
                let mut data = Vec::new();
                kitty::flush_pending(&mut data).unwrap();
                assert!(data.len() > 1000 && images.insert(data), "{kind:?} {id:?}");
            });
        }
    }
    holo::begin_frame(Default::default(), false, false, false);
}

fn probe_hits(instrument: &Instrument, r: Rect, sc: &SceneState) -> bool {
    (r.y..r.bottom()).step_by(2).any(|y| {
        (r.x..r.right())
            .step_by(3)
            .any(|x| (instrument.pick)(r, x, y, sc).is_some())
    })
}

#[test]
fn graphic_modes_change_the_picture_and_accept_cell_picks_at_an_offset() {
    let snapshots = BTreeMap::new();
    for (kind, instrument) in instruments() {
        let mut track = Tracking::default();
        let r = Rect::new(7, 5, 118, 33);
        let mut sc = SceneState::demo_for_test(&snapshots, &track);
        let baseline = blocks(&frame(kind, r, &sc, GpuCaps::default()));
        assert!(probe_hits(instrument, r, &sc), "{kind:?}");
        assert!((instrument.pick)(r, r.x - 1, r.y, &sc).is_none());
        assert!((instrument.orbit)(Control::Empty), "default orbit {kind:?}");
        {
            sc.camera.yaw_off = 0.67;
            sc.camera.pitch_off = 0.27;
            sc.camera.yaw_vel = 0.12;
            let turned = blocks(&frame(kind, r, &sc, GpuCaps::default()));
            assert!(baseline != turned, "orbit {kind:?}");
            assert!(probe_hits(instrument, r, &sc), "{kind:?}");
        }
        (instrument.action)(&mut track.observatory, WidgetOp::View, 120, track.place);
        let sc = SceneState::demo_for_test(&snapshots, &track);
        let changed = blocks(&frame(kind, r, &sc, GpuCaps::default()));
        assert!(baseline != changed, "view {kind:?}");
    }
    holo::begin_frame(Default::default(), false, false, false);
}

#[test]
fn compact_plots_accept_picks_only_in_the_visible_graphic() {
    let snapshots = BTreeMap::new();
    let track = Tracking::default();
    let mut sc = SceneState::demo_for_test(&snapshots, &track);
    sc.tiled = true;
    let native = GpuCaps {
        mode: GpuMode::KittyDirect,
        cell_w: 7,
        cell_h: 16,
    };
    for (kind, instrument) in instruments() {
        for r in [Rect::new(9, 7, 41, 13), Rect::new(39, 11, 30, 7)] {
            for caps in [GpuCaps::default(), native] {
                kitty::set_runtime_caps(caps);
                frame(kind, r, &sc, caps);
                let plot = checked_plot(r);
                assert!(plot.y > r.y && plot.bottom() == r.bottom(), "{kind:?}");
                let pick =
                    |p: ratatui::layout::Position| (instrument.pick)(r, p.x, p.y, &sc).is_some();
                assert!(
                    plot.positions().any(pick),
                    "no pick for {kind:?} in {plot:?}"
                );
                let summary = Rect {
                    height: plot.y - r.y,
                    ..r
                };
                assert!(
                    !summary.positions().any(pick),
                    "picked a label for {kind:?}"
                );
                kitty::cleanup_on_exit(&mut std::io::sink());
            }
        }
    }
    kitty::set_runtime_caps(GpuCaps::default());
    holo::begin_frame(Default::default(), false, false, false);
}

#[test]
fn dials_preserve_their_tilt_and_mouse_projection_at_any_cell_aspect() {
    let caps = GpuCaps {
        mode: GpuMode::KittyDirect,
        cell_w: 7,
        cell_h: 17,
    };
    for backend in [GpuCaps::default(), caps] {
        kitty::set_runtime_caps(backend);
        holo::begin_frame(backend, false, false, false);
        for (w, h) in [(24, 16), (68, 5), (42, 10)] {
            let area = Rect::new(11, 5, w, h);
            let d = display::Dial::new(Default::default(), [0.03, 0.17, 0.4, 0.92]).fitted(area);
            let (pw, ph) = display::pixels(area);
            let p = d.point(0., 1., 0.);
            let q = d.point(std::f32::consts::FRAC_PI_2, 1., 0.);
            let ratio = (p.1 - q.1).abs() * ph as f32 / ((q.0 - p.0).abs() * pw as f32);
            assert!((ratio - 0.9f32.sin()).abs() < 0.01, "{area:?} {ratio}");
            let (angle, radius) = d.polar(q).unwrap();
            assert!(
                (angle - std::f32::consts::FRAC_PI_2).abs() < 1e-4 && (radius - 1.).abs() < 1e-4
            );
        }
    }
    kitty::set_runtime_caps(GpuCaps::default());
    holo::begin_frame(Default::default(), false, false, false);
}
