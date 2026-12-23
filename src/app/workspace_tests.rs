use super::{tests::test_app, *};
use crate::{
    catalog::{Collection, Match, PANELS, Topic},
    layout::{HitTarget, Navigation},
    workspace::{DirectoryPage, LibraryScope, Row},
};
use crossterm::event::{KeyCode::*, KeyModifiers, MouseButton};
use ratatui::backend::TestBackend;

fn home() -> App {
    test_app(&Config::default())
}

fn press_all(app: &mut App, keys: impl IntoIterator<Item = KeyCode>) {
    for key in keys {
        assert!(!app.control(key));
    }
}

fn search(app: &mut App, query: &str) {
    app.control(Char('/'));
    app.paste(query);
    app.control(Enter);
}

fn visible(app: &App) -> Vec<Kind> {
    app.view
        .visible_widget_indices()
        .iter()
        .map(|&i| app.view.widgets()[i].kind)
        .collect()
}

fn check_active(app: &App, expected: &[Kind]) {
    let desk = &app.view.config.dashboards[app.view.dashboard];
    let ids = expected
        .iter()
        .map(|&kind| desk.widgets[desk.index_of(kind).unwrap()].id.clone())
        .collect();
    assert_eq!(app.feeds.active_instances(), &ids);
}

#[test]
fn feed_manager_uses_real_initial_size_and_keeps_previews_out_of_the_schedule() {
    let mut app = App::with_size(
        &Config::default(),
        &Options {
            mode: Mode::Demo,
            config: Some(std::env::temp_dir().join(crate::config::new_id())),
            ..Default::default()
        },
        80,
        24,
    );
    check_active(&app, &[Kind::Globe, Kind::System]);
    app.control(Char('/'));
    app.paste("ship");
    app.resize(160, 50);
    render(&mut app);
    app.poll_feeds();
    check_active(&app, &[Kind::Globe, Kind::System]);
    app.control(Esc);
    app.poll_feeds();
    check_active(&app, crate::config::HOME_KINDS);
    search(&mut app, "logistics shipping");
    check_active(&app, Collection::Shipping.members());
    app.resize(52, 14);
    app.poll_feeds();
    check_active(&app, &[Kind::OceanCargo]);
    app.control(Tab);
    app.poll_feeds();
    check_active(&app, &[Kind::HarborClockwork]);
}

fn render(app: &mut App) {
    let r = app.screen_area;
    let mut terminal = Terminal::new(TestBackend::new(r.width, r.height)).unwrap();
    terminal
        .draw(|f| draw_with_fx(f, &app.view, &app.snapshots, &mut app.hits, None))
        .unwrap();
}

fn click(app: &mut App, target: HitTarget) {
    let r = app
        .hits
        .regions
        .iter()
        .flatten()
        .find(|hit| hit.target == target)
        .unwrap_or_else(|| panic!("missing target {target:?}"))
        .rect;
    for kind in [
        MouseEventKind::Down(MouseButton::Left),
        MouseEventKind::Up(MouseButton::Left),
    ] {
        app.mouse_event(MouseEvent {
            kind,
            column: r.x,
            row: r.y,
            modifiers: KeyModifiers::NONE,
        });
    }
}

#[test]
fn shipping_has_two_paths_and_independent_persistent_controllers() {
    let mut app = home();
    assert_eq!(visible(&app), crate::config::HOME_KINDS);
    search(&mut app, "ship");
    assert_eq!(
        app.view.ops.workspace.wall,
        Wall::Collection(Topic::Ocean, Collection::Shipping)
    );
    assert_eq!(visible(&app), Collection::Shipping.members());
    let cargo = app.view.widget().id.clone();
    press_all(&mut app, [Enter, Char('v'), Esc, Char('2')]);
    assert_eq!(app.view.tracking[&cargo].ocean_cargo.filter, 1);
    let harbor = app.view.widget().id.clone();
    assert_ne!(cargo, harbor);
    press_all(&mut app, [Enter, Right, Esc]);
    assert_eq!(app.view.tracking[&harbor].ext.view, 1);
    search(&mut app, "logistics shipping");
    assert_eq!(
        app.view.ops.workspace.wall,
        Wall::Collection(Topic::Logistics, Collection::Shipping)
    );
    assert_eq!(app.view.widget().id, cargo);
    assert_eq!(app.view.tracking[&cargo].ocean_cargo.filter, 1);
    assert_eq!(app.view.tracking[&harbor].ext.view, 1);
    assert_eq!(app.view.config.dashboards.len(), 1);
    assert!(!app.path.exists());
}

#[test]
fn ports_keep_the_same_settings_across_both_routes_and_clickable_keys() {
    let mut app = home();
    app.resize(108, 33);
    search(&mut app, "ocean ports");
    assert_eq!(
        app.view.ops.workspace.wall,
        Wall::Collection(Topic::Ocean, Collection::Ports)
    );
    assert_eq!(visible(&app), [Kind::GatunReplay, Kind::PortFlow]);
    let canal = app.view.widget().id.clone();
    press_all(
        &mut app,
        [
            Enter,
            Char('f'),
            Char('t'),
            Char('t'),
            Esc,
            Char('2'),
            Enter,
            Char('v'),
        ],
    );
    let port = app.view.widget().id.clone();
    let control = |app: &App, id: &String| app.view.tracking[id].observatory;
    let canal_view = control(&app, &canal);
    let before = control(&app, &port);
    assert_ne!(canal_view, before);
    render(&mut app);
    click(
        &mut app,
        HitTarget::Navigate(Navigation::Shortcut(Char('d'))),
    );
    assert_ne!(control(&app, &port), before);
    app.control(Char('a'));
    assert_eq!(control(&app, &port), before);
    click(
        &mut app,
        HitTarget::Navigate(Navigation::Shortcut(Char('-'))),
    );
    let changed = control(&app, &port);
    assert_ne!(changed, before);
    press_all(&mut app, [Char('+'), Char('w'), Char('s')]);
    assert_eq!(control(&app, &port), before);
    press_all(&mut app, [Char('-'), Esc]);
    search(&mut app, "logistics ports");
    assert_eq!(
        app.view.ops.workspace.wall,
        Wall::Collection(Topic::Logistics, Collection::Ports)
    );
    assert_eq!(app.view.widget().id, canal);
    assert_eq!(control(&app, &canal), canal_view);
    app.control(Char('2'));
    assert_eq!(app.view.widget().id, port);
    assert_eq!(control(&app, &port), changed);
    assert_eq!(
        app.view.config.dashboards[0].home,
        crate::config::HOME_KINDS
    );
    assert!(!app.path.exists());
}

#[test]
fn approved_viewers_are_findable_and_do_not_change_home() {
    let mut app = home();
    for (query, kind) in [
        ("cern", Kind::Collision),
        ("bird migration", Kind::MigrationRadar),
        ("ozone watch", Kind::PolarSoundings),
    ] {
        search(&mut app, query);
        assert_eq!(app.view.widget().kind, kind, "{query}");
        assert!(app.view.widget().kind.source_key().is_none());
        app.control(Char('h'));
        assert_eq!(visible(&app), crate::config::HOME_KINDS);
    }
    assert!(!app.path.exists());
}

#[test]
fn library_and_directory_leave_active_bindings_and_fullscreen_unchanged_until_open() {
    let mut app = home();
    app.resize(80, 24);
    let initial = visible(&app);
    press_all(&mut app, [Char('\\'), Down, Down]);
    assert!(app.view.drawer_open());
    assert_eq!(visible(&app), initial);
    press_all(&mut app, [Esc, Enter, Char('/')]);
    assert_eq!(visible(&app), [Kind::Globe]);
    app.paste("nautical");
    press_all(&mut app, [Down, Up]);
    render(&mut app);
    assert_eq!(visible(&app), [Kind::Globe]);
    assert!(
        !app.hits
            .regions
            .iter()
            .flatten()
            .any(|r| matches!(r.target, HitTarget::Pane(_)))
    );
    app.control(Esc);
    assert!(matches!(app.view.screen, Screen::Fullscreen));
    assert!(app.hits.is_empty());
    search(&mut app, "ocean cargo");
    assert_eq!(app.view.widget().kind, Kind::OceanCargo);
    assert_eq!(visible(&app).len(), 2);
    app.control(Backspace);
    assert!(matches!(app.view.screen, Screen::Fullscreen));
    assert_eq!(app.view.widget().kind, Kind::Globe);
}

#[test]
fn favorite_order_and_home_swaps_survive_a_real_round_trip() {
    let mut app = home();
    let globe = app.view.widget().id.clone();
    press_all(&mut app, [Char('*'), Char('2'), Char('*'), Char('r')]);
    app.paste("global tracking");
    app.control(Enter);
    let config = Config::load(Some(&app.path)).unwrap();
    assert_eq!(config.favorites, [Kind::Globe, Kind::System]);
    assert_eq!(
        &config.dashboards[0].home[..2],
        &[Kind::System, Kind::Globe]
    );
    assert_eq!(app.view.widget().id, globe);
    assert_eq!(visible(&app)[0], Kind::System);
    let mut again = test_app(&config);
    press_all(&mut again, [Left, Down, Enter]);
    assert_eq!(visible(&again), config.favorites);
    press_all(&mut again, [Char('*'), Char('*')]);
    assert!(again.view.wall_indices().is_empty());
    render(&mut again);
    assert!(
        !again
            .hits
            .regions
            .iter()
            .flatten()
            .any(|hit| matches!(hit.target, HitTarget::Pane(_)))
    );
    assert!(
        Config::load(Some(&again.path))
            .unwrap()
            .favorites
            .is_empty()
    );
    std::fs::remove_file(again.path).unwrap();
    std::fs::remove_file(app.path).unwrap();
}

#[test]
fn a_saved_collection_is_independent_and_back_restores_focus_layout_and_path() {
    let mut app = home();
    search(&mut app, "logistics shipping");
    press_all(&mut app, [Char('v'), Char('2')]);
    assert_eq!(app.view.layout(), DeskLayout::CommandGrid);
    let old = app.view.widget().id.clone();
    let plan = app.view.current_plan();
    app.control(Char('r'));
    assert!(matches!(app.view.screen, Screen::SaveDesk { .. }));
    app.control(Esc);
    assert_eq!(app.view.config.dashboards.len(), 1);
    press_all(&mut app, [Char('r'), Enter]);
    assert!(matches!(app.view.screen, Screen::Picker { .. }));
    assert_eq!(app.view.config.dashboards.len(), 2);
    assert_eq!(
        app.view.widgets().len(),
        Collection::Shipping.members().len()
    );
    assert_ne!(old, app.view.widget().id);
    assert_eq!(app.view.widget().kind, Kind::HarborClockwork);
    app.paste("weather radar");
    app.control(Enter);
    assert_eq!(app.view.widget().kind, Kind::WeatherRadar);
    app.control(Backspace);
    assert_eq!(app.view.current_plan(), plan);
    assert_eq!(app.view.widget().id, old);
    assert_eq!(app.view.widget().kind, Kind::HarborClockwork);
    assert_eq!(
        app.view.ops.workspace.wall,
        Wall::Collection(Topic::Logistics, Collection::Shipping)
    );
    let saved = Config::load(Some(&app.path)).unwrap();
    assert_eq!(saved.dashboards[0].layout, DeskLayout::ControlDesk);
    assert_eq!(saved.dashboards[1].layout, DeskLayout::CommandGrid);
    assert_eq!(saved.dashboards[1].widgets[1].kind, Kind::WeatherRadar);
    std::fs::remove_file(app.path).unwrap();
}

#[test]
fn every_channel_is_searchable_and_has_a_visible_number_on_open() {
    let mut app = home();
    app.resize(80, 24);
    for &kind in PANELS {
        search(&mut app, kind.config_key());
        assert_eq!(app.view.widget().kind, kind);
        assert!(visible(&app).contains(&kind), "{kind:?}");
        assert_eq!(app.view.channel_number(app.view.selected), 1, "{kind:?}");
        app.control(Char('h'));
    }
    assert!(app.view.ops.workspace.history.len() <= 64);
    assert!(!app.path.exists());
}

#[test]
fn all_and_topic_pages_visit_each_enabled_widget_once_and_suspend_rotation() {
    let mut app = home();
    app.view
        .config
        .dashboards
        .push(app.view.config.dashboards[0].duplicate());
    app.view.config.rotation.enabled = true;
    app.view.config.rotation.seconds = 1;
    app.view.config.set_channel_disabled(Kind::Solar, true);
    for wall in [Wall::All, Wall::Topic(Topic::Space)] {
        app.open_wall(wall, None);
        let expected = app.view.wall_indices();
        assert!(!visible(&app).contains(&Kind::Solar));
        let mut seen = Vec::new();
        let pages = expected.len().div_ceil(app.view.current_plan().page_size);
        for _ in 0..pages {
            seen.extend(app.view.visible_widget_indices());
            app.control(PageDown);
        }
        assert_eq!(seen, expected);
        app.update(Duration::from_secs(3));
        assert_eq!(app.view.dashboard, 0);
        assert_eq!(app.view.ops.workspace.wall, wall);
    }
    app.control(Char('h'));
    app.update(Duration::from_secs(1));
    assert_eq!(app.view.dashboard, 1);
}

#[test]
fn mouse_directory_and_library_never_leak_hits_into_the_previous_wall() {
    let mut app = home();
    app.resize(80, 24);
    render(&mut app);
    click(&mut app, HitTarget::Navigate(Navigation::Directory));
    assert!(app.view.drawer_open());
    render(&mut app);
    assert!(
        !app.hits
            .regions
            .iter()
            .flatten()
            .any(|hit| matches!(hit.target, HitTarget::Pane(_)))
    );
    let index = app
        .view
        .directory_rows()
        .iter()
        .position(|&r| r == Row::Topic(Topic::Logistics))
        .unwrap();
    click(&mut app, HitTarget::RailSlot(index));
    assert!(app.hits.is_empty());
    assert_eq!(
        app.view.ops.workspace.directory.page,
        DirectoryPage::Topic(Topic::Logistics)
    );
    render(&mut app);
    click(&mut app, HitTarget::RailSlot(3));
    assert_eq!(
        app.view.ops.workspace.wall,
        Wall::Collection(Topic::Logistics, Collection::Shipping)
    );
    render(&mut app);
    click(&mut app, HitTarget::Navigate(Navigation::Library));
    render(&mut app);
    click(
        &mut app,
        HitTarget::Navigate(Navigation::Scope(LibraryScope::Channels)),
    );
    app.paste("ocean cargo");
    assert_eq!(
        app.library_current(),
        Some(Match::Channel(Kind::OceanCargo))
    );
    render(&mut app);
    click(&mut app, HitTarget::Navigate(Navigation::Open));
    assert_eq!(app.view.widget().kind, Kind::OceanCargo);
    assert!(app.hits.is_empty());
}

fn save_settings_and_close(app: &mut App) {
    app.key(KeyEvent::new(Char('s'), KeyModifiers::CONTROL));
    press_all(app, [Esc, Esc]);
    assert!(matches!(app.view.screen, Screen::Dashboard));
}

#[test]
fn disabled_channels_are_off_everywhere_and_search_can_reenable_them() {
    let mut app = home();
    search(&mut app, "shipping");
    press_all(&mut app, [Char('g'), Char('/')]);
    app.paste("ocean cargo");
    press_all(&mut app, [Enter, Char('g'), Esc, Char(' ')]);
    assert!(!app.view.config.is_channel_disabled(Kind::OceanCargo));
    save_settings_and_close(&mut app);
    assert_eq!(visible(&app), &Collection::Shipping.members()[1..]);
    assert!(app.view.config.is_channel_disabled(Kind::OceanCargo));
    search(&mut app, "logistics / shipping");
    assert_eq!(visible(&app), &Collection::Shipping.members()[1..]);
    search(&mut app, "ocean cargo");
    assert!(matches!(app.view.screen, Screen::Settings(_)));
    render(&mut app);
    assert!(app.hits.is_empty());
    app.control(Char(' '));
    save_settings_and_close(&mut app);
    assert!(!app.view.config.is_channel_disabled(Kind::OceanCargo));
    assert_eq!(visible(&app).len(), Collection::Shipping.members().len());
    std::fs::remove_file(app.path).unwrap();
}

#[test]
fn a_wall_with_no_eligible_members_never_polls_or_edits_a_hidden_instrument() {
    let mut config = Config::default();
    for &kind in Collection::Shipping.members() {
        config.set_channel_disabled(kind, true);
    }
    let mut app = test_app(&config);
    let wall = Wall::Collection(Topic::Ocean, Collection::Shipping);
    app.open_wall(wall, None);
    assert!(visible(&app).is_empty());
    assert!(!app.screen_tracks());
    app.control(Char('x'));
    assert!(matches!(app.view.screen, Screen::Dashboard));
    app.control(Char('g'));
    app.control(Char(' '));
    save_settings_and_close(&mut app);
    assert_eq!(visible(&app), [Kind::OceanCargo]);
    assert_eq!(app.view.ops.workspace.wall, wall);
    std::fs::remove_file(app.path).unwrap();
}

#[test]
fn editing_home_and_saving_slots_keeps_catalog_identity_and_wall_order() {
    let mut app = home();
    let widgets = serde_json::to_value(app.view.widgets()).unwrap();
    app.open_visible_widgets_settings();
    app.key(KeyEvent::new(Down, KeyModifiers::SHIFT));
    app.control(Enter);
    app.paste("ocean cargo");
    app.control(Enter);
    assert_eq!(
        app.view.config.dashboards[0].home,
        crate::config::HOME_KINDS
    );
    save_settings_and_close(&mut app);
    assert_eq!(&visible(&app)[..2], &[Kind::System, Kind::OceanCargo]);
    assert_eq!(serde_json::to_value(app.view.widgets()).unwrap(), widgets);
    assert_eq!(app.view.wall_indices().len(), 6);
    assert_eq!(app.view.widgets().len(), PANELS.len());
    let saved = Config::load(Some(&app.path)).unwrap();
    assert_eq!(saved.dashboards[0].home, visible(&app));
    std::fs::remove_file(app.path).unwrap();
}

#[test]
fn shift_arrows_move_instruments_visibly_on_home_and_saved_desks() {
    let mut app = home();
    let custom = app.view.config.dashboards[0].duplicate();
    app.view.config.dashboards.push(custom);
    for i in 0..2 {
        app.open_desk(i, false);
        let original = app.view.widget().id.clone();
        let mut expected = visible(&app);
        app.key(KeyEvent::new(Right, KeyModifiers::SHIFT));
        let destination = app.view.channel_number(app.view.selected) - 1;
        assert_ne!(destination, 0);
        expected.swap(0, destination);
        assert_eq!(visible(&app), expected);
        assert_eq!(app.view.widget().id, original);
    }
    std::fs::remove_file(app.path).unwrap();
}

#[test]
fn explicit_preset_gains_library_on_demand_without_saving_an_implicit_migration() {
    let mut config = Config::default();
    let custom = crate::config::Dashboard::catalog(&config).duplicate();
    let initial_id = custom.widgets[0].id.clone();
    config.dashboards.push(custom);
    let mut app = test_app(&config);
    assert_eq!(app.view.config.catalog_index(), None);
    press_all(&mut app, [Enter, Char('\\')]);
    assert!(app.view.directory_focused());
    assert!(app.view.current_plan().rail.is_some());
    press_all(&mut app, [Esc, Char('/'), Esc]);
    assert_eq!(app.view.config.catalog_index(), None);
    search(&mut app, "shipping");
    assert_eq!(app.view.config.catalog_index(), Some(1));
    assert_eq!(visible(&app), Collection::Shipping.members());
    app.control(Backspace);
    assert_eq!(app.view.widget().id, initial_id);
    assert_eq!(app.view.dashboard, 0);
    assert!(!app.path.exists());
}

#[test]
fn library_scopes_group_paths_and_deduplicate_search() {
    let mut app = home();
    app.control(Char('/'));
    let items = LibraryScope::Explore.items(&app.view.config, "");
    let paths: Vec<_> = items
        .into_iter()
        .filter_map(|item| {
            if let Match::Path(t, Collection::Shipping) = item {
                Some(t)
            } else {
                None
            }
        })
        .collect();
    assert_eq!(paths, [Topic::Ocean, Topic::Logistics]);
    // A common alias may grow new results, but a channel or collection
    // with two parent paths must still appear just once in search.
    let found = LibraryScope::Explore.items(&app.view.config, "ship");
    for item in [
        Match::Collection(Collection::Shipping),
        Match::Channel(Kind::OceanCargo),
        Match::Channel(Kind::HarborClockwork),
        Match::Channel(Kind::PortFlow),
        Match::Channel(Kind::GatunReplay),
    ] {
        assert_eq!(found.iter().filter(|&&m| m == item).count(), 1, "{item:?}");
    }
    app.control(Right);
    app.paste("ocean cargo");
    press_all(&mut app, [Char('*'), Right]);
    assert_eq!(
        app.library_current(),
        Some(Match::Channel(Kind::OceanCargo))
    );
    app.control(Char('*'));
    assert_eq!(app.library_current(), None);
    assert_eq!(visible(&app), crate::config::HOME_KINDS);
    std::fs::remove_file(app.path).unwrap();
}

#[test]
fn custom_titles_are_searchable_without_losing_the_canonical_key() {
    let mut config = Config::default();
    config.ensure_dashboards();
    let i = config.dashboards[0].index_of(Kind::OceanCargo).unwrap();
    config.dashboards[0].widgets[i].title = "A1 Port Watch".into();
    let mut app = test_app(&config);
    assert_eq!(config.ordered_channels()[0], Kind::OceanCargo);
    assert_eq!(Wall::All.indices(&config, 0)[0], i);
    assert_eq!(config.matching_channels("port watch"), [Kind::OceanCargo]);
    for q in ["A1 port watch", "ocean_cargo", "Ocean Cargo Radar"] {
        search(&mut app, q);
        assert_eq!(app.view.widget().label(), "A1 Port Watch");
        app.control(Char('h'));
    }
    assert!(
        crate::commands::items(&app.view, "A1 port watch")
            .iter()
            .any(|cmd| cmd.label == "A1 Port Watch")
    );
}

#[test]
fn selecting_a_library_result_keeps_its_position_for_double_click() {
    let mut app = home();
    app.resize(80, 24);
    press_all(&mut app, [Char('/'), Right]);
    render(&mut app);
    let page = crate::ui::library_page_size(app.screen_area);
    let last = HitTarget::Navigate(Navigation::Result(page - 1));
    let location = |a: &App| {
        a.hits
            .regions
            .iter()
            .flatten()
            .find(|r| r.target == last)
            .unwrap()
            .rect
    };
    let first = location(&app);
    click(&mut app, last);
    render(&mut app);
    assert_eq!(first, location(&app));
    let selected = app.library_current().unwrap();
    click(&mut app, last);
    assert!(matches!(app.view.screen, Screen::Dashboard));
    assert_eq!(selected, Match::Channel(app.view.widget().kind));
    press_all(&mut app, [Char('/'), Right, PageDown]);
    assert_eq!(
        app.library_current(),
        Some(Match::Channel(crate::catalog::alphabetical()[page]))
    );
}

#[test]
fn saving_a_collection_keeps_the_promoted_channel_first() {
    let mut app = home();
    search(&mut app, "harbor basin");
    assert_eq!(visible(&app), {
        let mut promoted = Collection::Shipping.members().to_vec();
        promoted.swap(0, 1);
        promoted
    });
    let before = visible(&app);
    press_all(&mut app, [Char('r'), Enter, Esc]);
    assert_eq!(visible(&app), before);
    assert_eq!(app.view.widgets()[0].kind, Kind::HarborClockwork);
    app.open_visible_widgets_settings();
    app.key(KeyEvent::new(Down, KeyModifiers::SHIFT));
    save_settings_and_close(&mut app);
    assert_eq!(visible(&app), Collection::Shipping.members());
    assert_eq!(app.view.widget().kind, Kind::HarborClockwork);
    std::fs::remove_file(app.path).unwrap();
}

#[test]
fn a_full_preset_can_browse_and_still_validate() {
    let mut config = Config::default();
    let desk = crate::config::Dashboard::catalog(&config);
    for _ in 0..crate::config::MAX_SAVED_DESKS {
        config.dashboards.push(desk.from_slots("test".into(), &[0]));
    }
    let mut app = test_app(&config);
    search(&mut app, "shipping");
    assert_eq!(visible(&app), Collection::Shipping.members());
    assert_eq!(app.view.config.saved_desk_count(), 99);
    app.view.config.validate().unwrap();
    assert!(!app.path.exists());
}

#[test]
fn place_navigation_supports_mouse_and_preserves_library_queries() {
    let mut app = home();
    app.resize(144, 42);
    search(&mut app, "river_gauge");
    render(&mut app);
    click(&mut app, HitTarget::Navigate(Navigation::Places));
    render(&mut app);
    click(&mut app, HitTarget::Navigate(Navigation::Result(1)));
    render(&mut app);
    click(&mut app, HitTarget::Navigate(Navigation::PlaceScope(true)));
    render(&mut app);
    click(&mut app, HitTarget::Navigate(Navigation::Open));
    assert_eq!(
        app.view.widget().river_station.as_deref(),
        Some(crate::places::list(Kind::RiverGauge)[1].id)
    );
    app.control(Char('/'));
    app.paste("Choptank");
    render(&mut app);
    click(&mut app, HitTarget::Navigate(Navigation::Open));
    assert_eq!(app.view.widget().river_station.as_deref(), Some("01491000"));
    std::fs::remove_file(app.path).unwrap();
}
