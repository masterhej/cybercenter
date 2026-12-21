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
    kitty::cleanup_on_exit(&mut std::io::sink());
    kitty::set_runtime_caps(GpuCaps::default());
}

#[test]
fn compact_archive_picks_are_projected_into_the_rendered_area() {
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
    let empty = Sources::new();
    let r = Rect::new(9, 5, 41, 13);
    for kind in kinds {
        st.selected = st.config.dashboards[0].index_of(kind).unwrap();
        let widget = st.widget();
        let data = instance_snapshots(&st, st.selected, &empty);
        let sc = scene(&st, widget, &data);
        for caps in [GpuCaps::default(), NATIVE] {
            kitty::set_runtime_caps(caps);
            holo::begin_frame(caps, false, false, false);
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
