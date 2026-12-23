use super::*;
use crate::{
    holo::{
        self,
        kitty::{self, GpuCaps, GpuMode},
    },
    keymap::WidgetOp,
    layout::{DeskLayout, HitMap, HitTarget},
};
use ratatui::{Terminal, backend::TestBackend};

const NATIVE: GpuCaps = GpuCaps {
    mode: GpuMode::KittyDirect,
    cell_w: 6,
    cell_h: 12,
};

fn wall(kinds: &[Kind]) -> ViewState {
    let mut s = tests::state();
    s.tick = 72;
    s.nav.screen_area = Rect::new(0, 0, 132, 34);
    let d = &mut s.config.dashboards[0];
    d.home = kinds.to_vec();
    d.layout = DeskLayout::CommandGrid;
    s.selected = d.index_of(kinds[0]).unwrap();
    s.secondary = d.index_of(kinds[1]).unwrap();
    s
}

#[test]
fn list_comparison_and_detail_tabs_keep_a_grid_plot() {
    use Kind::*;
    let kinds = [
        GlobalThreats,
        Opsec,
        System,
        Flights,
        OceanDrifters,
        Satellites,
    ];
    let mut st = wall(&kinds);
    let empty = Sources::new();
    for (kind, tabs, views) in [
        (GlobalThreats, 3, 0),
        (Opsec, 3, 0),
        (System, 5, 0),
        (Flights, 0, 1),
        (OceanDrifters, 0, 1),
        (Satellites, 0, 2),
    ] {
        st.selected = st.config.dashboards[0].index_of(kind).unwrap();
        for _ in 0..tabs {
            st.track(&empty, WidgetOp::Tab(1));
        }
        for _ in 0..views {
            st.track(&empty, WidgetOp::View);
        }
    }
    st.selected = st.config.dashboards[0].index_of(kinds[0]).unwrap();
    kitty::set_runtime_caps(NATIVE);
    let mut hits = HitMap::default();
    let mut term = Terminal::new(TestBackend::new(132, 34)).unwrap();
    term.draw(|f| draw_with_fx(f, &st, &empty, &mut hits, None))
        .unwrap();
    let mut count = 0;
    for hit in hits.regions.iter().flatten() {
        if let HitTarget::Pane(i) = hit.target {
            let kind = st.widgets()[i].kind;
            assert!(
                holo::skip_rects(|rs| rs.iter().any(|r| hit.rect.intersection(*r) == *r)),
                "no plot for {kind:?}"
            );
            count += 1;
        }
    }
    assert_eq!(count, kinds.len());
    st.screen = Screen::Fullscreen;
    for kind in kinds {
        st.selected = st.config.dashboards[0].index_of(kind).unwrap();
        for size in [(80, 24), (112, 32)] {
            st.nav.screen_area = Rect::new(0, 0, size.0, size.1);
            check_instrument(&st);
        }
    }
    kitty::cleanup_on_exit(&mut std::io::sink());
    kitty::set_runtime_caps(GpuCaps::default());
}

#[test]
fn compact_archive_picks_are_projected_into_the_rendered_area() {
    for screen in [Screen::Dashboard, Screen::Fullscreen] {
        check_archive_picks(screen);
    }
}

fn check_archive_picks(screen: Screen) {
    use Kind::*;
    let kinds = [
        PolarIce,
        OceanCargo,
        CanyonRelief,
        TransitLab,
        Ridgecrest,
        SolarRadio,
        AerosolPrism,
        GridEclipse,
        WaveSpectrum,
        KilaueaPressure,
        CascadiaGps,
        SierraSnow,
        Wasp39,
        Supernova,
    ];
    let mut st = wall(&kinds[..6]);
    st.screen = screen;
    let empty = Sources::new();
    let r = Rect::new(9, 5, 41, 13);
    for kind in kinds {
        st.selected = st.config.dashboards[0].index_of(kind).unwrap();
        let widget = st.widget();
        let data = instance_snapshots(&st, st.selected, &empty);
        for caps in [GpuCaps::default(), NATIVE] {
            kitty::set_runtime_caps(caps);
            holo::begin_frame(caps, false, false, false);
            let mut sc = scene(&st, widget, &data);
            fit_pane(&mut sc, kind, r);
            scenes::render(&mut ratatui::buffer::Buffer::empty(r), r, kind, &sc);
            let plot = holo::skip_rects(|rs| {
                assert_eq!(rs.len(), 1, "{kind:?}");
                rs[0]
            });
            let pick = |p: ratatui::layout::Position| {
                !matches!(
                    find_map_pick(&st, widget, &data, r, p.x, p.y),
                    MapPick::None
                )
            };
            assert!(
                plot.positions().any(pick),
                "no hit inside {kind:?} {plot:?}"
            );
            let readout = Rect {
                height: plot.y - r.y,
                ..r
            };
            assert!(
                !readout.positions().any(pick),
                "hit outside {kind:?} {plot:?}"
            );
            kitty::cleanup_on_exit(&mut std::io::sink());
        }
    }
    kitty::set_runtime_caps(GpuCaps::default());
    holo::begin_frame(GpuCaps::default(), false, false, false);
}

#[test]
fn small_terminal_splits_retain_alternate_and_idle_plots() {
    let empty = Sources::new();
    kitty::set_runtime_caps(NATIVE);
    for (kind, action, steps) in [
        (Kind::System, WidgetOp::Tab(1), 6),
        (Kind::Satellites, WidgetOp::View, 3),
        (Kind::Scope, WidgetOp::Tab(1), 7),
    ] {
        let mut state = wall(&[kind, Kind::Weather]);
        state.nav.screen_area = Rect::new(0, 0, 18, 6);
        state.capacity = 1;
        let mut term = Terminal::new(TestBackend::new(18, 6)).unwrap();
        for step in 0..steps {
            state.track(&empty, action);
            term.draw(|f| draw(f, &state, &empty)).unwrap();
            assert!(holo::skip_rects(|rs| !rs.is_empty()), "{kind:?} {step}");
            kitty::flush_pending(&mut std::io::sink()).unwrap();
        }
    }
    kitty::cleanup_on_exit(&mut std::io::sink());
    kitty::set_runtime_caps(GpuCaps::default());
}

#[test]
fn close_overlay_and_toggle_character_modes_restore_the_whole_wall() {
    use Kind::*;
    let mut st = wall(&[
        Collision,
        MigrationRadar,
        PortFlow,
        PolarIce,
        SierraSnow,
        BatteryClock,
    ]);
    let mut term = Terminal::new(TestBackend::new(132, 34)).unwrap();
    let empty = Sources::new();
    kitty::set_runtime_caps(NATIVE);
    let mut frame = |st: &ViewState| {
        term.draw(|f| draw(f, st, &empty)).unwrap();
        let mut wire = Vec::new();
        kitty::flush_pending(&mut wire).unwrap();
        String::from_utf8(wire).unwrap()
    };
    for step in 0..3 {
        assert_eq!(frame(&st).matches("\x1b_Ga=T,").count(), 6);
        assert!(
            frame(&st).is_empty(),
            "unchanged frame should reuse all tiles"
        );
        match step {
            0 => st.screen = Screen::Help,
            1 => st.ascii = true,
            _ => st.reduced_color = true,
        }
        let covered = frame(&st);
        assert!(covered.contains("a=d,d=A"));
        assert!(!covered.contains("a=T,"));
        assert_eq!(holo::skip_rects(<[Rect]>::len), 6);
        st.screen = Screen::Dashboard;
        st.ascii = false;
        st.reduced_color = false;
    }
    assert_eq!(frame(&st).matches("\x1b_Ga=T,").count(), 6);
    kitty::cleanup_on_exit(&mut std::io::sink());
    kitty::set_runtime_caps(GpuCaps::default());
}

fn draw_feed_wall(st: &ViewState, data: &Sources) -> String {
    let area = st.nav.screen_area;
    let mut term = Terminal::new(TestBackend::new(area.width, area.height)).unwrap();
    term.draw(|f| draw(f, st, data)).unwrap();
    let buf = term.backend().buffer();
    let plots = holo::skip_rects(|rs| rs.to_vec());
    assert!(!plots.is_empty());
    for r in plots {
        for pos in r.positions() {
            let ch = buf[pos].symbol();
            assert!(
                !ch.contains(char::is_alphabetic),
                "text {ch} in {r:?} at {pos:?}"
            );
        }
    }
    let text = buf.content.iter().map(|cell| cell.symbol()).collect();
    kitty::flush_pending(&mut std::io::sink()).unwrap();
    text
}

#[test]
fn unavailable_live_tiles_keep_notices_separate_from_their_plots() {
    use Kind::*;
    let mut st = wall(&[
        DsnNow,
        TraceLab,
        HarborClockwork,
        GridHum,
        FleetRack,
        CosmicImpact,
    ]);
    st.mode = Mode::Live;
    kitty::set_runtime_caps(NATIVE);
    let text = draw_feed_wall(&st, &Sources::new());
    assert!(!text.contains("ACTIVE DISHES"));
    assert!(!text.contains("SILJA SERENADE"));
    assert_eq!(text.matches("AWAITING DATA").count(), 4, "{text}");
    assert!(text.contains("NO CURRENT AIS POSITIONS"));
    assert!(text.contains(" SIM "), "No microphone present");
    let data = Sources::from([(
        format!("{}:dsn_now", st.widget().id),
        Snapshot {
            source: "DSN".into(),
            lines: vec!["Last contact 06:00".into()],
            error: Some("Feed unreachable".into()),
            ..Default::default()
        },
    )]);
    let offline = draw_feed_wall(&st, &data);
    assert!(offline.contains("FEED OFFLINE"));
    assert!(offline.contains("Feed unreachable"));
    assert!(!offline.contains("ACTIVE DISHES"));
    kitty::cleanup_on_exit(&mut std::io::sink());
    kitty::set_runtime_caps(GpuCaps::default());
}

#[test]
fn typed_samples_keep_their_sim_label_and_instrument_when_space_is_tight() {
    let mut st = wall(&[Kind::DsnNow, Kind::HarborClockwork]);
    st.mode = Mode::Live;
    st.capacity = 1;
    let mut data = Snapshot {
        source: "NASA JPL".into(),
        ..Default::default()
    };
    crate::providers::demo_ext("dsn_now", &mut data);
    let samples = Sources::from([(format!("{}:dsn_now", st.widget().id), data)]);
    kitty::set_runtime_caps(NATIVE);
    for (w, h) in [(16, 5), (18, 6), (32, 11), (42, 14)] {
        st.nav.screen_area = Rect::new(0, 0, w, h);
        let text = draw_feed_wall(&st, &samples);
        assert!(text.contains("SIM"), "{text}");
        assert!(text.contains("ACTIVE DISHES 8"), "{text}");
        assert!(!text.contains("AWAITING DATA"));
    }
    kitty::cleanup_on_exit(&mut std::io::sink());
    kitty::set_runtime_caps(GpuCaps::default());
}

fn place_plot(st: &ViewState, widget: &Widget, bounds: Rect) {
    let raw = Sources::new();
    let data = ready_demo_sources(st, widget, &raw);
    let mut sc = scene(st, widget, &data);
    sc.tiled = true;
    let kind = widget.kind;
    let id = crate::places::saved_id(widget);
    holo::begin_frame(NATIVE, false, false, false);
    kitty::set_viewport(bounds);
    kitty::begin_instrument(kind, &widget.id);
    let mut buf = ratatui::buffer::Buffer::empty(bounds);
    scenes::render(&mut buf, bounds, kind, &sc);
    let areas = holo::skip_rects(|rs| rs.to_vec());
    assert!(!areas.is_empty(), "missing {kind:?} {id:?} at {bounds:?}");
    // Some plots deliberately place text legends on the image. Require a
    // visible reading above it and actual image output within the tile.
    for r in &areas {
        assert_eq!(r.intersection(bounds), *r, "{kind:?} {id:?}");
    }
    assert!(
        bounds
            .positions()
            .any(|p| !areas.iter().any(|r| r.contains(p))
                && buf[p].symbol().contains(char::is_alphanumeric)),
        "no reading outside plot for {kind:?} {id:?}"
    );
    let mut image = Vec::new();
    kitty::flush_pending(&mut image).unwrap();
    assert!(
        image.windows(7).any(|s| s == b"\x1b_Ga=T,"),
        "no image transmitted for {kind:?} {id:?}"
    );
}

#[test]
fn every_place_channel_keeps_a_native_grid_preview_after_browsing() {
    let mut st = tests::state();
    for &kind in crate::catalog::PANELS {
        let n = crate::places::list(kind).len();
        if n == 0 {
            continue;
        }
        let mut widget = Widget::new(kind, &st.config);
        for index in [n - 1, 0] {
            let selected = crate::places::Choice { kind, index };
            selected.apply(&mut widget);
            st.tracking.insert(widget.id.clone(), selected.tracking());
            place_plot(&st, &widget, Rect::new(0, 0, 36, 10));
        }
    }
    kitty::cleanup_on_exit(&mut std::io::sink());
}

#[test]
#[ignore = "Render every geographic choice with compact graphics and tiny text"]
fn render_every_registered_place() {
    let mut st = tests::state();
    let mut n = 0;
    for &kind in crate::catalog::PANELS {
        let mut widget = Widget::new(kind, &st.config);
        for index in 0..crate::places::list(kind).len() {
            let selected = crate::places::Choice { kind, index };
            selected.apply(&mut widget);
            st.tracking.insert(widget.id.clone(), selected.tracking());
            place_plot(&st, &widget, Rect::new(0, 0, 42, 11));
            let raw = Sources::new();
            let data = ready_demo_sources(&st, &widget, &raw);
            let mut sc = scene(&st, &widget, &data);
            sc.tiled = true;
            sc.ascii = true;
            holo::begin_frame(GpuCaps::default(), true, false, false);
            let r = Rect::new(0, 0, 22, 5);
            let mut buf = ratatui::buffer::Buffer::empty(r);
            scenes::render(&mut buf, r, kind, &sc);
            finish_cells(&mut buf, r, true, false, st.palette());
            let text: String = buf.content.iter().map(|c| c.symbol()).collect();
            assert!(
                text.is_ascii() && text.contains(char::is_alphanumeric),
                "{kind:?} {}: {text:?}",
                selected.place().id
            );
            n += 1;
        }
    }
    kitty::cleanup_on_exit(&mut std::io::sink());
    eprintln!("Verified {n} geographic choices");
}

#[test]
fn station_previews_stay_distinct_and_no_custom_gauge_borrows_a_recording() {
    for kind in [
        Kind::Coastal,
        Kind::RiverGauge,
        Kind::WaveWatch,
        Kind::DartTsunami,
        Kind::SoundingDesk,
        Kind::OceanDrifters,
        Kind::Magnetometer,
        Kind::HarborClockwork,
        Kind::GridPulse,
    ] {
        let mut widget = Widget::new(kind, &Default::default());
        let key = kind.source_key().unwrap();
        let mut sample = |index| {
            crate::places::Choice { kind, index }.apply(&mut widget);
            let snap = instance_demo_shared(key, &widget, 42, 7);
            assert!(
                snap.error.is_none() && snap.has_observations(),
                "{kind:?} {index}"
            );
            snap
        };
        let a = sample(0);
        let b = sample(1);
        assert!(!std::sync::Arc::ptr_eq(&a, &b));
        assert!(std::sync::Arc::ptr_eq(&a, &sample(0)));
        match kind {
            Kind::Coastal => widget.coastal_station = Some("0000000".into()),
            Kind::RiverGauge => widget.river_station = Some("00000000".into()),
            Kind::WaveWatch => widget.wave_station = Some("00000".into()),
            _ => continue,
        }
        let unknown = instance_demo_shared(key, &widget, 42, 7);
        assert!(
            unknown.error.is_some() && !unknown.has_observations(),
            "{kind:?}"
        );
    }
}

#[test]
fn regional_forecasts_keep_their_identity_and_source_in_the_same_frame() {
    let kind = Kind::GridPulse;
    let mut state = wall(&[kind, Kind::RiverGauge]);
    let index = state.selected;
    let widget = &mut state.config.dashboards[0].widgets[index];
    let mut forecasts = Vec::new();
    for region in [13, 18, 19, 17, 0] {
        let choice = crate::places::Choice {
            kind,
            index: region,
        };
        choice.apply(widget);
        let snap = instance_demo_shared("grid", widget, 8, 0);
        let report = snap.grid.as_ref().unwrap();
        assert_eq!(report.region_id, (region > 0).then_some(region as u8));
        assert!(!report.periods.is_empty());
        forecasts.push(snap);
    }
    let choice = crate::places::Choice { kind, index: 19 };
    choice.apply(widget);
    state.tracking.insert(widget.id.clone(), choice.tracking());
    let raw = Sources::new();
    let data = instance_snapshots(&state, index, &raw);
    let source = widget_source_lines(&state, &data).join(" ");
    assert!(source.contains("Energinet"), "{source}");
    assert!(!source.contains("carbonintensity.org.uk"), "{source}");
    assert_eq!(data.get("grid").unwrap().source, forecasts[2].source);
}

#[test]
fn a_live_location_never_borrows_the_demo_while_waiting() {
    let mut view = tests::state();
    view.mode = Mode::Default;
    let empty = Sources::new();
    for &kind in crate::catalog::PANELS {
        let Some(index) = crate::places::list(kind).len().checked_sub(1) else {
            continue;
        };
        let mut widget = Widget::new(kind, &view.config);
        for index in [0, index] {
            let choice = crate::places::Choice { kind, index };
            if choice.source() != crate::catalog::Source::Feed {
                continue;
            }
            choice.apply(&mut widget);
            let ready = ready_default_sources(&view, &widget, &empty);
            for key in widget_source_keys(kind, view.mode).into_iter().flatten() {
                assert!(ready.get(key).is_none(), "{kind:?} / {key}");
            }
            assert!(
                widget_snapshots(&view, &widget, &empty).is_empty(),
                "{kind:?}"
            );
        }
    }
}

fn check_instrument(st: &ViewState) {
    // Force fresh transmissions. On a cache hit unchanged images intentionally
    // stay in the terminal and only the text is sent.
    kitty::cleanup_on_exit(&mut std::io::sink());
    kitty::set_runtime_caps(GpuCaps {
        cell_w: 4,
        cell_h: 8,
        ..NATIVE
    });
    let size = st.nav.screen_area;
    let mut term = Terminal::new(TestBackend::new(size.width, size.height)).unwrap();
    let mut hits = HitMap::default();
    term.draw(|f| draw_with_fx(f, st, &Sources::new(), &mut hits, None))
        .unwrap();
    let pane = hits
        .regions
        .iter()
        .flatten()
        .find(|h| h.target == HitTarget::Pane(st.selected))
        .unwrap()
        .rect;
    let kind = st.widget().kind;
    let mut wire = Vec::new();
    kitty::flush_pending(&mut wire).unwrap();
    assert!(!wire.is_empty(), "{kind:?} {size:?}");
    holo::skip_rects(|plots| {
        assert!(!plots.is_empty(), "{kind:?} {size:?}");
        for &plot in plots {
            assert_eq!(pane.intersection(plot), plot, "{kind:?} {size:?}");
        }
    });
}

#[test]
#[ignore = "render the interactive catalog after each control change"]
fn render_every_instrument_control() {
    let mut frames = 0;
    for &kind in crate::catalog::PANELS {
        if !kind.is_interactive() || kind == Kind::Matrix {
            continue;
        }
        let keys = crate::keymap::widget_keys(kind);
        for (key, op, steps) in [
            (keys.tab, WidgetOp::Tab(1), 6),
            (keys.view, WidgetOp::View, 2),
            (keys.item, WidgetOp::Item(1), 1),
            (keys.verb, WidgetOp::Verb, 1),
            (keys.tour, WidgetOp::Tour, 1),
            (keys.zoom, WidgetOp::Zoom(1), 1),
        ] {
            if key.is_none() {
                continue;
            }
            let mut st = wall(&[kind, Kind::Matrix]);
            for _ in 0..steps {
                st.track(&Sources::new(), op);
                for (w, h, screen) in [
                    (40, 13, Screen::Dashboard),
                    (80, 24, Screen::Fullscreen),
                    (112, 32, Screen::Fullscreen),
                ] {
                    st.screen = screen;
                    st.nav.screen_area = Rect::new(0, 0, w, h);
                    check_instrument(&st);
                    frames += 1;
                }
            }
        }
    }
    kitty::cleanup_on_exit(&mut std::io::sink());
    kitty::set_runtime_caps(GpuCaps::default());
    println!("Rendered {frames} instrument frames");
}

#[test]
fn tracker_rows_and_map_use_disjoint_click_targets() {
    let empty = Sources::new();
    kitty::set_runtime_caps(NATIVE);
    for (kind, steps) in [(Kind::Flights, 1), (Kind::Satellites, 2)] {
        let mut st = wall(&[kind, Kind::Matrix]);
        st.screen = Screen::Fullscreen;
        for _ in 0..steps {
            st.track(&empty, WidgetOp::View);
        }
        let data = instance_snapshots(&st, st.selected, &empty);
        let widget = st.widget();
        for width in [38, 76, 108] {
            let area = Rect::new(2, 2, width, 19);
            let mut sc = scene(&st, widget, &data);
            fit_pane(&mut sc, kind, area);
            holo::begin_frame(NATIVE, false, false, false);
            let mut buf = ratatui::buffer::Buffer::empty(area);
            scenes::render(&mut buf, area, kind, &sc);
            let map = holo::skip_rects(|rs| rs[0]);
            let (_, items) = scenes::tracked_list_hits(area, kind, &sc);
            assert!(!items.is_empty());
            for (line, _) in items {
                assert!(!map.intersects(line));
                assert!(line.positions().any(|p| !buf[p].symbol().trim().is_empty()));
            }
            assert!(
                map.positions().any(|p| matches!(
                    find_map_pick(&st, widget, &data, area, p.x, p.y),
                    MapPick::Tracked(_)
                )),
                "{kind:?} {map:?}"
            );
            if width >= 76 {
                let text: String = buf.content.iter().map(|c| c.symbol()).collect();
                assert!(text.contains("LAT") && text.contains("LON"));
            }
        }
    }
    kitty::cleanup_on_exit(&mut std::io::sink());
    kitty::set_runtime_caps(GpuCaps::default());
}
