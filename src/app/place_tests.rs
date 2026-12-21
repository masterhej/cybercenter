use super::{tests::test_app, *};
use crate::{
    config::{Dashboard, Widget},
    places::{self, Choice},
};
use crossterm::event::KeyCode::*;
use ratatui::backend::TestBackend;

fn current(app: &App) -> Option<Choice> {
    let widget = app.view.widget();
    places::active(widget, app.view.tracking.get(&widget.id))
}

fn search(app: &mut App, query: &str) {
    app.control(Char('p'));
    app.paste(query);
    app.control(Enter);
    assert!(
        matches!(app.view.screen, Screen::Dashboard | Screen::Fullscreen),
        "{}",
        app.view.notice
    );
}

fn single(kind: Kind) -> App {
    let mut config = Config::default();
    let catalog = Dashboard::catalog(&config);
    config
        .dashboards
        .push(catalog.from_slots("Places".into(), &[catalog.index_of(kind).unwrap()]));
    test_app(&config)
}

fn draw(app: &mut App) -> String {
    let size = app.screen_area;
    let mut terminal = Terminal::new(TestBackend::new(size.width, size.height)).unwrap();
    terminal
        .draw(|f| draw_with_fx(f, &app.view, &app.snapshots, &mut app.hits, None))
        .unwrap();
    terminal
        .backend()
        .buffer()
        .content
        .iter()
        .map(|c| c.symbol())
        .collect()
}

#[test]
fn station_pick_in_a_saved_desk_changes_only_the_focused_instance() {
    let mut config = Config::default();
    let mut desk = Dashboard::catalog(&config).from_slots("Two rivers".into(), &[0]);
    desk.widgets = (0..2)
        .map(|_| Widget::new(Kind::RiverGauge, &config))
        .collect();
    config.dashboards.push(desk);
    let mut app = test_app(&config);
    let before = app.view.widget().id.clone();
    search(&mut app, "01491000");
    assert_eq!(app.view.widget().id, before);
    assert_eq!(app.view.widget().river_station.as_deref(), Some("01491000"));
    assert!(app.view.widgets()[1].river_station.is_none());
    app.control(Tab);
    search(&mut app, "DE-906");
    assert_eq!(current(&app).unwrap().place().id, "DE-906");
    let saved = Config::load(Some(&app.path)).unwrap();
    assert_eq!(saved.dashboards.len(), 1);
    let mut again = test_app(&saved);
    assert_eq!(current(&again).unwrap().place().id, "01491000");
    again.control(Tab);
    assert_eq!(current(&again).unwrap().place().id, "DE-906");
    std::fs::remove_file(app.path).unwrap();
}

#[test]
fn global_search_previews_without_feeds_or_side_effects_then_opens_a_shared_channel() {
    let mut app = test_app(&Config::default());
    let active = app.feeds.active_instances().clone();
    let original_home = app.view.config.dashboards[0].home.clone();
    app.control(Char('/'));
    app.paste("Titicaca");
    app.control(Tab);
    assert!(matches!(
        app.view.screen,
        Screen::Places { channel: None, .. }
    ));
    for (w, h) in [(18, 6), (40, 12), (69, 20), (80, 24), (160, 50)] {
        app.resize(w, h);
        let text = draw(&mut app);
        if w >= 70 {
            assert!(text.contains("Titicaca"), "{w}x{h}");
        }
        assert_eq!(&active, app.feeds.active_instances());
    }
    app.control(Esc);
    assert!(matches!(&app.view.screen,Screen::Library {query,..} if query=="Titicaca"));
    assert!(!app.path.exists());
    app.control(Tab);
    app.control(Enter);
    assert_eq!(app.view.widget().kind, Kind::SwotWater);
    assert_eq!(current(&app).unwrap().place().id, "titicaca");
    assert_eq!(app.view.config.dashboards[0].home, original_home);
    assert!(app.view.config.favorites.is_empty());
    app.control(Char('p'));
    app.paste("Baikal");
    app.control(Enter);
    assert_eq!(app.view.widget().place.as_deref(), Some("baikal"));
    app.control(Backspace);
    assert_eq!(app.view.ops.workspace.wall, Wall::Desk);
    let saved = Config::load(Some(&app.path)).unwrap();
    let mut again = test_app(&saved);
    again.control(Char('/'));
    again.paste("swot_water");
    again.control(Enter);
    assert_eq!(current(&again).unwrap().place().id, "baikal");
    std::fs::remove_file(app.path).unwrap();
}

#[test]
fn place_picker_cancels_and_retains_original_selection_and_display_depth() {
    let mut app = single(Kind::SuperiorIce);
    app.view.screen = Screen::Fullscreen;
    app.control(Char('p'));
    app.control(Down);
    app.control(Tab);
    assert!(matches!(
        app.view.screen,
        Screen::Places { channel: None, .. }
    ));
    app.control(Tab);
    assert!(matches!(
        app.view.screen,
        Screen::Places {
            channel: Some(Kind::SuperiorIce),
            cursor: 1,
            ..
        }
    ));
    app.control(Esc);
    assert!(matches!(app.view.screen, Screen::Fullscreen));
    assert_eq!(current(&app).unwrap().index, 0);
    assert!(!app.path.exists());
    search(&mut app, "huron");
    assert_eq!(current(&app).unwrap().place().id, "huron");
    assert!(matches!(app.view.screen, Screen::Fullscreen));
    app.control(Char('x'));
    let info = draw(&mut app);
    assert!(info.to_lowercase().contains("huron"));
    assert!(info.contains("glerl.noaa.gov"));
    std::fs::remove_file(app.path).unwrap();
}

#[test]
fn custom_station_remains_distinct_from_the_first_named_station() {
    let mut app = single(Kind::RiverGauge);
    app.view.config.dashboards[0].widgets[0].river_station = Some("00000000".into());
    app.configure_feeds();
    assert!(current(&app).is_none());
    app.view.screen = Screen::Fullscreen;
    let text = draw(&mut app);
    assert!(
        text.contains("No archived samples") && text.contains("00000000"),
        "{text}"
    );
    assert!(!text.contains("POTOMAC"));
    app.control(Char('x'));
    assert!(draw(&mut app).contains("CUSTOM STATION"));
}

#[test]
fn saving_a_different_station_removes_only_its_old_recording() {
    let mut app = single(Kind::Coastal);
    let key = format!("{}:coastal", app.view.widget().id);
    for id in [key.as_str(), "other:coastal"] {
        app.record_snapshot(Snapshot {
            id: id.into(),
            source: "previous station".into(),
            ..Default::default()
        });
    }
    assert_eq!(app.dvr.total_frames(), 2);
    let next = places::list(Kind::Coastal)[1];
    search(&mut app, next.id);
    assert_eq!(app.view.widget().coastal_station.as_deref(), Some(next.id));
    assert_eq!(app.dvr.total_frames(), 1);
    app.dvr.enter_scrub(app.view.clock());
    let stored = app.dvr.active_sources().unwrap();
    assert!(!stored.contains_key(&key));
    assert!(stored.contains_key("other:coastal"));
    std::fs::remove_file(app.path).unwrap();
}

#[test]
fn failed_save_does_not_switch_station_or_poll_a_new_feed() {
    let mut app = single(Kind::WaveWatch);
    let path = app.path.clone();
    std::fs::create_dir(&path).unwrap();
    let initial = current(&app);
    app.control(Char('p'));
    app.control(Down);
    app.control(Enter);
    assert!(matches!(app.view.screen, Screen::Places { cursor: 1, .. }));
    assert_eq!(current(&app), initial);
    assert!(!app.view.notice.is_empty());
    std::fs::remove_dir(path).unwrap();
}

#[test]
fn non_observatory_controllers_are_restored_and_follow_the_active_place() {
    for kind in [
        Kind::WaveSpectrum,
        Kind::GridEclipse,
        Kind::AerosolPrism,
        Kind::Ridgecrest,
        Kind::OceanCargo,
        Kind::SierraSnow,
        Kind::CanyonRelief,
    ] {
        let mut app = single(kind);
        app.control(Char('p'));
        app.control(End);
        app.control(Enter);
        let last = places::list(kind).len() - 1;
        let selected = Some(Choice { kind, index: last });
        assert_eq!(current(&app), selected);
        let mut again = test_app(&Config::load(Some(&app.path)).unwrap());
        assert_eq!(current(&again), selected);
        again.control(Char('p'));
        assert!(matches!(again.view.screen,Screen::Places{cursor,..} if cursor == last));
        std::fs::remove_file(app.path).unwrap();
    }
}

#[test]
fn archive_id_validation_and_station_compatibility() {
    let mut app = single(Kind::PortFlow);
    let mut invalid = app.view.config.clone();
    invalid.dashboards[0].widgets[0].place = Some("unknown-port".into());
    assert!(invalid.validate().unwrap_err().contains("Unknown place"));
    search(&mut app, "savannah");
    let old = app.view.widget().id.clone();
    app.control(Char('r'));
    app.paste("matrix");
    app.control(Enter);
    assert_eq!(app.view.widget().id, old);
    assert!(app.view.widget().place.is_none());
    assert!(app.view.config.validate().is_ok());
    std::fs::remove_file(app.path).unwrap();
}

#[test]
fn direct_place_results_win_over_channel_aliases_and_keep_custom_desks() {
    let mut app = single(Kind::Weather);
    let original = app.view.widget().id.clone();
    app.control(Char('/'));
    app.paste("Lake Victoria");
    assert!(draw(&mut app).contains("Lake Victoria"));
    assert_eq!(app.view.config.dashboards.len(), 1);
    app.control(Enter);
    assert_eq!(app.view.widget().kind, Kind::SwotWater);
    assert_eq!(app.view.widget().place.as_deref(), Some("victoria"));
    let saved = Config::load(Some(&app.path)).unwrap();
    assert!(saved.catalog_index().is_some());
    assert_eq!(saved.dashboards[0].widgets[0].id, original);
    app.control(Backspace);
    assert_eq!(app.view.widget().id, original);
    std::fs::remove_file(app.path).unwrap();
}

#[test]
fn place_on_disabled_channel_routes_to_settings_without_writes() {
    let mut app = single(Kind::Weather);
    app.view.config.set_channel_disabled(Kind::RiverGauge, true);
    app.control(Char('p'));
    app.paste("01491000");
    assert!(draw(&mut app).contains("Channel settings"));
    app.control(Enter);
    assert!(matches!(app.view.screen, Screen::Settings(_)));
    assert!(app.view.config.is_channel_disabled(Kind::RiverGauge));
    assert!(!app.path.exists());
    assert_eq!(app.view.config.dashboards.len(), 1);
}

#[test]
fn cargo_switches_poll_only_the_current_receiver_and_suspend_at_replays() {
    let mut app = single(Kind::OceanCargo);
    let id = app.view.widget().id.clone();
    assert_eq!(app.feeds.active_providers(&id), ["ocean_ais"]);
    search(&mut app, "gulf-finland");
    assert_eq!(app.feeds.active_providers(&id), ["baltic_ais"]);
    app.view
        .track(&app.snapshots, crate::keymap::WidgetOp::Tab(-1));
    app.poll_feeds();
    assert_eq!(current(&app).unwrap().place().id, "new-york-bight");
    assert!(app.feeds.active_providers(&id).is_empty());
    app.control(Char('x'));
    assert!(draw(&mut app).contains("New York Bight"));
    app.control(Esc);
    search(&mut app, "north-sea");
    assert_eq!(app.feeds.active_providers(&id), ["ocean_ais"]);
    std::fs::remove_file(app.path).unwrap();
}

#[test]
fn nearby_search_is_temporary_sorted_and_uses_real_gauges_across_channels() {
    let mut app = single(Kind::Coastal);
    app.control(Char('p'));
    app.paste("NO-BGO");
    app.control(F(2));
    let Screen::Places {
        near: Some(n),
        channel: None,
        query,
        cursor,
        ..
    } = &app.view.screen
    else {
        panic!("Expected nearest places")
    };
    assert!(query.is_empty());
    assert_eq!(*cursor, 0);
    let rows = places::ordered(None, "", Some(n));
    assert_eq!(rows[0].place().id, "NO-BGO");
    let nearby = rows[1];
    assert!(
        rows.windows(2)
            .all(|pair| n.distance(pair[0]).unwrap() <= n.distance(pair[1]).unwrap() + 0.001)
    );
    assert!(n.distance(nearby).unwrap() < 100.);
    app.paste("harbor");
    let text = draw(&mut app);
    assert!(text.contains("Bergen") && text.contains("HARBOR"), "{text}");
    app.control(F(2));
    assert!(
        matches!(&app.view.screen, Screen::Places {channel: Some(Kind::Coastal),query,near:None,..} if query=="NO-BGO")
    );
    assert!(!app.path.exists());
    app.control(F(2));
    app.paste("harbor");
    app.control(Enter);
    assert_eq!(app.view.widget().kind, Kind::HarborClockwork);
    assert_eq!(places::saved_id(app.view.widget()), Some("bergen"));
    std::fs::remove_file(app.path).unwrap();
}

fn ctrl_u(app: &mut App) {
    app.key(KeyEvent::new(Char('u'), event::KeyModifiers::CONTROL));
}

#[test]
fn a_desk_can_compare_two_gauges_and_a_different_channel_across_searches() {
    let mut app = single(Kind::RiverGauge);
    let first = app.view.widget().id.clone();
    let active = app.feeds.active_instances().clone();
    app.control(Char('p'));
    for query in ["04166500", "CA-02HA013"] {
        ctrl_u(&mut app);
        app.paste(query);
        app.control(F(3));
    }
    app.control(Tab);
    ctrl_u(&mut app);
    app.paste("Lake Erie");
    app.control(F(3));
    app.control(F(2));
    assert!(draw(&mut app).contains("Review desk"));
    app.control(Enter);
    for (w, h) in [(0, 0), (1, 1), (18, 6), (40, 14), (90, 27), (135, 42)] {
        app.resize(w, h);
        let text = draw(&mut app);
        if w >= 90 {
            assert!(
                text.contains("NEW DESK") && text.contains("Niagara") && text.contains("Lake Erie"),
                "{text}"
            );
        }
    }
    assert!(!app.path.exists());
    assert_eq!(&active, app.feeds.active_instances());
    app.control(Esc);
    assert!(
        matches!(&app.view.screen,Screen::Places{draft,near:Some(_),..} if draft.marks.len()==3 && draft.name.is_none())
    );
    app.control(Enter);
    ctrl_u(&mut app);
    app.paste("Lake Erie comparisons");
    app.control(Enter);
    assert_eq!(app.view.dashboard, 1, "{}", app.view.notice);
    assert_eq!(app.view.layout(), DeskLayout::CommandGrid);
    assert_eq!(app.view.widgets().len(), 3);
    assert_ne!(app.view.widgets()[0].id, app.view.widgets()[1].id);
    assert_eq!(app.view.config.dashboards[0].widgets[0].id, first);
    assert!(
        app.view.config.dashboards[0].widgets[0]
            .river_station
            .is_none()
    );
    let saved = Config::load(Some(&app.path)).unwrap();
    assert_eq!(saved.dashboards.len(), 2);
    assert_eq!(saved.dashboards[1].name, "Lake Erie comparisons");
    let mut again = test_app(&saved);
    again.open_desk(1, false);
    for (widget, (kind, id)) in again.view.widgets().iter().zip([
        (Kind::RiverGauge, "04166500"),
        (Kind::RiverGauge, "CA-02HA013"),
        (Kind::SuperiorIce, "erie"),
    ]) {
        assert_eq!(widget.kind, kind);
        assert_eq!(
            places::active(widget, again.view.tracking.get(&widget.id))
                .unwrap()
                .place()
                .id,
            id
        );
    }
    std::fs::remove_file(app.path).unwrap();
}

#[test]
fn marking_removing_and_discarding_a_comparison_never_edits_home() {
    let mut app = test_app(&Config::default());
    let original = app.view.config.dashboards[0].home.clone();
    app.control(Char('p'));
    app.paste("Lake Erie");
    app.control(F(3));
    app.control(F(3));
    assert!(!draw(&mut app).contains("Review desk"));
    app.control(F(3));
    app.control(Down);
    app.control(F(3));
    app.control(Enter);
    app.control(Delete);
    assert!(
        matches!(&app.view.screen,Screen::Places{draft,..} if draft.marks.len()==1 && draft.marks[0].kind==Kind::ErieReplay)
    );
    ctrl_u(&mut app);
    app.control(Enter);
    assert!(!app.view.notice.is_empty());
    app.control(Esc);
    app.control(Esc);
    assert!(matches!(&app.view.screen,Screen::Places{draft,..} if draft.marks.is_empty()));
    app.control(Esc);
    assert!(matches!(app.view.screen, Screen::Dashboard));
    assert_eq!(app.view.config.dashboards.len(), 1);
    assert_eq!(app.view.config.dashboards[0].home, original);
    assert!(!app.path.exists());
}

#[test]
fn failed_desk_save_preserves_review_and_retries_without_duplicate_widgets() {
    let mut app = single(Kind::Coastal);
    std::fs::create_dir(&app.path).unwrap();
    app.control(Char('p'));
    app.paste("NO-BGO");
    app.control(F(3));
    app.control(F(2));
    // A new port series can be closer to the gauge than the AIS anchor.
    app.paste("harbor bergen");
    for code in [F(3), Enter, Enter] {
        app.control(code);
    }
    assert!(
        matches!(&app.view.screen,Screen::Places{draft,..} if draft.marks.len()==2 && draft.name.is_some())
    );
    assert_eq!(app.view.config.dashboards.len(), 1);
    assert!(!app.view.notice.is_empty());
    std::fs::remove_dir(&app.path).unwrap();
    app.control(Enter);
    assert_eq!(app.view.config.dashboards.len(), 2);
    assert_eq!(app.view.widgets().len(), 2);
    assert_eq!(
        app.view.widgets()[0].coastal_station.as_deref(),
        Some("NO-BGO")
    );
    assert_eq!(app.view.widgets()[1].place.as_deref(), Some("bergen"));
    std::fs::remove_file(app.path).unwrap();
}

#[test]
fn water_atlas_keeps_every_widget_distinct_and_visible_in_a_grid() {
    let path = std::path::PathBuf::from("examples/water-atlas.toml");
    let saved = Config::load(Some(&path)).unwrap();
    saved.validate().unwrap();
    let mut app = test_app(&saved);
    app.resize(146, 44);
    assert_eq!(saved.dashboards.len(), 6);
    for i in 0..saved.dashboards.len() {
        app.open_desk(i, false);
        assert_eq!(app.view.widgets().len(), 6);
        let mut selected = std::collections::HashSet::new();
        for w in app.view.widgets() {
            let place = places::active(w, app.view.tracking.get(&w.id)).unwrap();
            assert!(selected.insert((place.kind, place.place().id)));
            assert_eq!(places::saved_id(w), Some(place.place().id));
        }
        let screen = draw(&mut app);
        if i > 0 {
            for w in app.view.widgets() {
                let name = places::active(w, app.view.tracking.get(&w.id))
                    .unwrap()
                    .place()
                    .name;
                assert!(screen.contains(name), "missing {name} on desk {i}");
            }
        }
    }
}

#[test]
fn a_saved_forecast_desk_reopens_three_independent_region_settings() {
    let mut app = single(Kind::GridPulse);
    app.control(Char('p'));
    let ids = ["london", "dk1", "dk2"];
    for id in ids {
        ctrl_u(&mut app);
        app.paste(id);
        app.control(F(3));
    }
    app.control(Enter);
    app.control(Enter);
    let saved = Config::load(Some(&app.path)).unwrap();
    let mut again = test_app(&saved);
    again.open_desk(1, false);
    assert_eq!(again.view.widgets().len(), ids.len());
    for (widget, id) in again.view.widgets().iter().zip(ids) {
        assert_eq!(widget.kind, Kind::GridPulse);
        assert_eq!(widget.place.as_deref(), Some(id));
        let active = places::active(widget, again.view.tracking.get(&widget.id)).unwrap();
        assert_eq!(active.place().id, id);
    }
    std::fs::remove_file(app.path).unwrap();
}

#[test]
fn topic_filters_edit_a_visible_query_while_preserving_the_draft_and_anchor() {
    use crate::layout::Navigation::PlaceFilter;
    let mut app = single(Kind::Coastal);
    app.control(Char('p'));
    app.paste("NO-BGO");
    app.control(F(3));
    app.control(F(2));
    app.paste("Bergen");
    app.resize(146, 44);
    let text = draw(&mut app);
    assert!(
        text.contains("Shipping") && text.contains("Esc Clear"),
        "{text}"
    );
    app.navigate(PlaceFilter("Shipping"), 0, 0);
    app.navigate(PlaceFilter("Archive"), 0, 0);
    app.navigate(PlaceFilter("Live"), 0, 0);
    let Screen::Places {
        query, near, draft, ..
    } = &app.view.screen
    else {
        panic!()
    };
    assert_eq!(near.as_ref().unwrap().anchor.place().id, "NO-BGO");
    assert_eq!(draft.marks.len(), 1);
    assert_eq!(query, "Bergen Shipping Live ");
    let rows = places::ordered(None, query, near.as_deref());
    assert_eq!(rows[0].kind, Kind::HarborClockwork);
    app.navigate(PlaceFilter("Shipping"), 0, 0);
    assert!(matches!(&app.view.screen,Screen::Places { query,.. } if query=="Bergen Live "));
    app.control(Esc);
    assert!(matches!(&app.view.screen,Screen::Places { draft,.. } if draft.marks.is_empty()));
    assert!(!app.path.exists());
}

#[test]
fn rebuilt_cinema_examples_keep_their_order_and_all_three_readings() {
    let channels = [
        Kind::CoralThermalMemory,
        Kind::EthanolFlowStock,
        Kind::RealGdpExpenditure,
    ];
    for (file, expected) in [
        ("rd6-rebuilt-archives", &channels[..]),
        ("thermal-memory-and-fuel", &channels[..2]),
        ("real-gdp-expenditure", &channels[2..]),
    ] {
        let path = std::path::PathBuf::from(format!("examples/{file}.toml"));
        let config = Config::load(Some(&path)).unwrap();
        config.validate().unwrap();
        assert_eq!(config.dashboards.len(), expected.len());
        for (d, &kind) in config.dashboards.iter().zip(expected) {
            assert_eq!(d.widgets.len(), 1);
            assert_eq!(d.widgets[0].kind, kind);
        }
    }
}

#[test]
fn comparison_desks_resolve_six_distinct_areas_without_mutating_the_presets() {
    for (file, expected, kind) in [
        ("reef-atlas", 2, Kind::CoralThermalMemory),
        ("ethanol-districts", 1, Kind::EthanolFlowStock),
    ] {
        let path = std::path::PathBuf::from(format!("examples/{file}.toml"));
        let config = Config::load(Some(&path)).unwrap();
        config.validate().unwrap();
        assert_eq!(config.dashboards.len(), expected);
        let mut app = test_app(&config);
        app.resize(146, 44);
        for i in 0..expected {
            app.open_desk(i, false);
            let mut areas = std::collections::HashSet::new();
            for w in app.view.widgets() {
                assert_eq!(w.kind, kind);
                let selection = places::active(w, app.view.tracking.get(&w.id)).unwrap();
                assert!(areas.insert(selection.place().id));
                assert_eq!(places::saved_id(w), Some(selection.place().id));
            }
            assert_eq!(areas.len(), 6);
            let screen = draw(&mut app);
            assert!(screen.contains(if kind == Kind::CoralThermalMemory {
                "AUG 15"
            } else {
                "2024-01-26"
            }));
        }
        assert!(!app.path.exists());
    }
}

#[test]
fn returning_to_a_saved_receiver_from_a_temporary_sector_is_a_live_switch() {
    let mut app = single(Kind::OceanCargo);
    search(&mut app, "gulf-finland");
    let before = std::fs::read(&app.path).unwrap();
    let id = app.view.widget().id.clone();
    app.view
        .track(&app.snapshots, crate::keymap::WidgetOp::Tab(-1));
    app.poll_feeds();
    assert_eq!(current(&app).unwrap().place().id, "new-york-bight");
    for key in [format!("{id}:ocean_ais"), "other:coastal".into()] {
        app.record_snapshot(Snapshot {
            id: key,
            ..Default::default()
        });
    }
    app.dvr.enter_scrub(app.view.clock());
    assert!(app.dvr.is_replaying());
    search(&mut app, "gulf-finland");
    assert!(!app.dvr.is_replaying());
    assert_eq!(app.feeds.active_providers(&id), ["baltic_ais"]);
    assert_eq!(app.dvr.total_frames(), 1);
    assert_eq!(std::fs::read(&app.path).unwrap(), before);
    std::fs::remove_file(app.path).unwrap();
}
