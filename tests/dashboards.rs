use cybercenter::config::{Config, Dashboard, new_id};
use cybercenter::scenes::Kind;

fn path() -> std::path::PathBuf {
    std::env::temp_dir().join(format!("cybercenter-config-{}.toml", new_id()))
}

#[test]
fn installed_version_needs_no_terminal_or_config() {
    for flag in ["--version", "-V"] {
        let result = std::process::Command::new(env!("CARGO_BIN_EXE_cybercenter"))
            .args(["--config", ".", flag])
            .output()
            .unwrap();
        assert!(result.status.success());
        assert!(result.stderr.is_empty());
        assert_eq!(
            result.stdout,
            concat!("cybercenter ", env!("CARGO_PKG_VERSION"), "\n").as_bytes()
        );
    }
}

#[test]
fn legacy_migration_is_delayed_until_successful_save() {
    let path = path();
    let legacy = "symbols = ['AMD']\nanimation = false\n[refresh]\nstocks = 120\n";
    std::fs::write(&path, legacy).unwrap();
    let config = Config::load(Some(&path)).unwrap();
    assert_eq!(config.dashboards.len(), 1);
    assert_eq!(
        config.dashboards[0].widgets.len(),
        Dashboard::default_kinds().len()
    );
    assert!(config.dashboards[0].widgets.len() >= 78);
    assert_eq!(config.dashboards[0].widgets[0].symbols, ["AMD"]);
    assert_eq!(config.dashboards[0].widgets[0].refresh.stocks, 120);
    assert!(!config.animation);
    assert_eq!(std::fs::read_to_string(&path).unwrap(), legacy);
    config.save(&path).unwrap();
    let loaded = Config::load(Some(&path)).unwrap();
    assert_eq!(loaded.dashboards[0].id, config.dashboards[0].id);
    assert_eq!(
        loaded.dashboards[0].widgets[0].id,
        config.dashboards[0].widgets[0].id
    );
    assert!(
        std::fs::read_to_string(&path)
            .unwrap()
            .contains("version = 3")
    );
    std::fs::remove_file(path).unwrap();
}
#[test]
fn duplicates_have_independent_settings_and_new_ids() {
    let mut config = Config::default();
    config.ensure_dashboards();
    let mut copy = config.dashboards[0].duplicate();
    copy.widgets[0].symbols = vec!["AMD".into()];
    copy.widgets[0].title = "Independent".into();
    assert_ne!(copy.id, config.dashboards[0].id);
    for (a, b) in copy.widgets.iter().zip(&config.dashboards[0].widgets) {
        assert_ne!(a.id, b.id);
    }
    assert_ne!(
        copy.widgets[0].symbols,
        config.dashboards[0].widgets[0].symbols
    );
    config.dashboards.push(copy);
    config.dashboards.swap(0, 1);
    config.validate().unwrap();
}
#[test]
fn invalid_save_does_not_replace_valid_file() {
    let path = path();
    let mut config = Config::default();
    config.ensure_dashboards();
    config.save(&path).unwrap();
    let before = std::fs::read(&path).unwrap();
    config.dashboards[0].widgets[0].speed = f64::NAN;
    assert!(config.save(&path).is_err());
    assert_eq!(std::fs::read(&path).unwrap(), before);
    std::fs::remove_file(path).unwrap();
}
#[test]
fn saved_desks_fit_the_full_library_and_enforce_the_slot_limit() {
    use cybercenter::config::{MAX_DASHBOARD_WIDGETS, Widget};
    let mut config = Config::default();
    let mut desk = Dashboard::new(&config);
    assert_eq!(desk.widgets.len(), Dashboard::default_kinds().len());
    desk.widgets
        .resize_with(MAX_DASHBOARD_WIDGETS, || Widget::new(Kind::System, &config));
    config.dashboards.push(desk);
    config.validate().unwrap();
    let extra = Widget::new(Kind::System, &config);
    config.dashboards[0].widgets.push(extra);
    assert!(config.validate().unwrap_err().contains("positions"));
}

#[test]
fn dashboard_limits_and_unique_ids_are_validated() {
    let mut config = Config::default();
    for _ in 0..99 {
        config.dashboards.push(Dashboard::new(&config));
    }
    config.validate().unwrap();
    config.dashboards.push(Dashboard::new(&config));
    assert!(config.validate().is_err());
    config.dashboards.pop();
    config.dashboards[1].id = config.dashboards[0].id.clone();
    assert!(config.validate().is_err());
    config.dashboards.clear();
    assert!(config.save(&path()).is_err());
}
#[test]
fn replacement_keeps_neighbor_assignments_after_roundtrip() {
    let path = path();
    let mut config = Config::default();
    config.dashboards.push(Dashboard::new(&config));
    let ids: Vec<_> = config.dashboards[0]
        .widgets
        .iter()
        .map(|w| w.id.clone())
        .collect();
    config.dashboards[0].widgets[4].kind = Kind::Weather;
    config.save(&path).unwrap();
    let restored = Config::load(Some(&path)).unwrap();
    assert_eq!(restored.dashboards[0].widgets[4].kind, Kind::Weather);
    assert_eq!(
        restored.dashboards[0]
            .widgets
            .iter()
            .map(|w| w.id.clone())
            .collect::<Vec<_>>(),
        ids
    );
    std::fs::remove_file(path).unwrap();
}
#[test]
fn write_failure_preserves_existing_target() {
    let path = path();
    std::fs::create_dir(&path).unwrap();
    let mut config = Config::default();
    config.ensure_dashboards();
    assert!(config.save(&path).is_err());
    assert!(path.is_dir());
    std::fs::remove_dir(path).unwrap();
}

#[test]
fn shipped_example_loads() {
    let example = std::path::PathBuf::from("config.example.toml");
    let config = Config::load(Some(&example)).unwrap();
    assert_eq!(config.dashboards.len(), 1);
    assert_eq!(config.rotation.seconds, 12);
}

#[test]
fn legacy_enabled_list_only_seeds_allowed_types() {
    let mut config: Config = toml::from_str("enabled = ['weather']").unwrap();
    config.ensure_dashboards();
    assert!(
        config.dashboards[0]
            .widgets
            .iter()
            .all(|w| w.kind == Kind::Weather)
    );
}

#[test]
fn catalog_includes_the_complete_library_and_home_opens_with_global_tracking() {
    let dashboard = Dashboard::catalog(&Config::default());
    assert_eq!(dashboard.home, cybercenter::config::HOME_KINDS);
    assert_eq!(dashboard.home[0], Kind::Globe);
    assert_eq!(dashboard.widgets.len(), cybercenter::catalog::PANELS.len());
    assert!(dashboard.widgets.iter().any(|w| w.kind == Kind::Globe));
    for kind in [
        Kind::Threats,
        Kind::GlobalThreats,
        Kind::Wireframe,
        Kind::Matrix,
        Kind::Starfield,
        Kind::Plasma,
        Kind::Opsec,
    ] {
        assert!(dashboard.widgets.iter().any(|w| w.kind == kind));
    }
    let th = dashboard
        .widgets
        .iter()
        .position(|w| w.kind == Kind::Threats)
        .unwrap();
    assert_eq!(dashboard.widgets[th + 1].kind, Kind::GlobalThreats);
    assert!(cybercenter::scenes::PANELS.contains(&Kind::Globe));
}
#[test]
fn saved_globe_assignment_is_preserved() {
    let path = path();
    let mut config = Config::default();
    config.dashboards.push(Dashboard::new(&config));
    config.dashboards[0].widgets[4].kind = Kind::Globe;
    config.save(&path).unwrap();
    let restored = Config::load(Some(&path)).unwrap();
    assert_eq!(restored.dashboards[0].widgets[4].kind, Kind::Globe);
    std::fs::remove_file(path).unwrap();
}
#[test]
fn widget_catalogue_keys_are_stable_and_unique() {
    let mut keys = std::collections::HashSet::new();
    for kind in cybercenter::scenes::PANELS {
        assert!(keys.insert(kind.config_key()));
        let encoded = serde_json::to_string(kind).unwrap();
        assert_eq!(encoded, format!("\"{}\"", kind.config_key()));
        assert_eq!(serde_json::from_str::<Kind>(&encoded).unwrap(), *kind);
        assert!(!kind.title().is_empty());
    }
}

#[test]
fn opsec_is_only_a_channel_and_can_be_disabled() {
    let kind = Kind::Opsec;
    let flag = format!("--{}", kind.config_key());
    assert!(cybercenter::config::Options::parse([flag]).is_err());
    let mut config = Config::default();
    config.ensure_dashboards();
    config.set_channel_disabled(kind, true);
    let saved = toml::to_string(&config).unwrap();
    let mut restored: Config = toml::from_str(&saved).unwrap();
    assert!(restored.is_channel_disabled(kind));
    restored.set_channel_disabled(kind, false);
    assert!(!restored.is_channel_disabled(kind));
}

#[test]
fn research_wall_example_keeps_two_explicit_desks_and_unique_widgets() {
    use cybercenter::scenes::Kind;
    let config = Config::load(Some(&std::path::PathBuf::from(
        "examples/research-wall.toml",
    )))
    .unwrap();
    config.validate().unwrap();
    assert!(!config.rotation.enabled);
    assert_eq!(config.dashboards.len(), 2);
    let bay = &config.dashboards[0];
    let ops = &config.dashboards[1];
    assert_eq!(bay.name, "Bay Area Field Desk");
    assert_eq!(ops.name, "Operations Desk");
    assert_eq!(bay.widgets.len(), 6);
    assert_eq!(ops.widgets.len(), 6);
    assert_eq!(bay.widgets[0].wave_station.as_deref(), Some("46026"));
    assert_eq!(bay.widgets[1].kind, Kind::ReleaseRadar);
    assert!(
        ops.widgets
            .iter()
            .any(|widget| widget.kind == Kind::YieldCurve)
    );
    let widget_ids: std::collections::BTreeSet<_> = config
        .dashboards
        .iter()
        .flat_map(|dashboard| dashboard.widgets.iter().map(|widget| &widget.id))
        .collect();
    assert_eq!(widget_ids.len(), 12);
}

#[test]
fn explicit_one_widget_desk_round_trips_without_appending_default_feeds() {
    let path = path();
    let mut config = Config::default();
    config.dashboards.push(Dashboard::new(&config));
    config.dashboards[0].widgets.truncate(1);
    let id = config.dashboards[0].widgets[0].id.clone();
    config.dashboards[0].widgets[0].kind = Kind::ReleaseRadar;
    config.save(&path).unwrap();
    let mut restored = Config::load(Some(&path)).unwrap();
    restored.ensure_dashboards();
    assert_eq!(restored.dashboards[0].widgets.len(), 1);
    assert_eq!(restored.dashboards[0].widgets[0].id, id);
    assert_eq!(restored.dashboards[0].widgets[0].kind, Kind::ReleaseRadar);
    restored.dashboards[0].widgets.clear();
    assert!(restored.validate().is_err());
    std::fs::remove_file(path).unwrap();
}

#[test]
fn every_shipped_preset_keeps_its_explicit_desks() {
    let mut presets = 0;
    for entry in std::fs::read_dir("examples").unwrap() {
        let file = entry.unwrap().path();
        if file.extension().and_then(|ext| ext.to_str()) != Some("toml") {
            continue;
        }
        let raw = std::fs::read_to_string(&file).unwrap();
        let expected: Config = toml::from_str(&raw).unwrap();
        assert_eq!(expected.version, cybercenter::config::CONFIG_VERSION);
        let loaded =
            Config::load(Some(&file)).unwrap_or_else(|e| panic!("{}: {e}", file.display()));
        assert_eq!(
            serde_json::to_value(loaded.dashboards).unwrap(),
            serde_json::to_value(expected.dashboards).unwrap(),
            "{}",
            file.display()
        );
        assert_eq!(std::fs::read_to_string(&file).unwrap(), raw);
        presets += 1;
    }
    assert!(presets > 0);
}

#[test]
fn atlas_example_contains_four_desks_with_one_copy_of_each_viewer() {
    let config = Config::load(Some(&std::path::PathBuf::from(
        "examples/global-atlas.toml",
    )))
    .unwrap();
    config.validate().unwrap();
    assert_eq!(config.dashboards.len(), 4);
    let mut names = std::collections::HashSet::new();
    for (d, n) in config.dashboards.iter().zip([6, 6, 3, 6]) {
        assert_eq!(d.widgets.len(), n);
        for w in &d.widgets {
            assert!(names.insert(w.kind));
        }
    }
    assert!(names.contains(&Kind::Weather));
    assert!(names.contains(&Kind::PopulationAtlas));
    assert!(names.contains(&Kind::SeaLevelRecord));
    assert!(names.contains(&Kind::StellarSpectra));
    assert!(names.contains(&Kind::OceanSections));
    assert!(names.contains(&Kind::CountryClimate));
    assert!(names.contains(&Kind::Emissions));
    assert_eq!(names.len(), 21);
}

fn preset_kinds(file: &str, desks: usize) -> std::collections::HashSet<Kind> {
    let config = Config::load(Some(&std::path::PathBuf::from(file))).unwrap();
    config.validate().unwrap();
    assert_eq!(config.dashboards.len(), desks);
    let mut kinds = std::collections::HashSet::new();
    for d in config.dashboards {
        assert_eq!(d.widgets.len(), 6);
        for w in d.widgets {
            assert!(kinds.insert(w.kind));
        }
    }
    kinds
}

#[test]
fn explorer_desks_cover_every_new_instrument_once() {
    let kinds = preset_kinds("examples/atlas-explorer.toml", 5);
    for &kind in cybercenter::catalog::PANELS
        .iter()
        .skip_while(|&&k| k != Kind::Daylight)
        .take(28)
    {
        assert!(kinds.contains(&kind), "{kind:?}");
    }
    assert_eq!(kinds.len(), 30);
}

#[test]
fn field_records_example_covers_six_distinct_desks() {
    let kinds = preset_kinds("examples/field-records.toml", 6);
    assert!(kinds.contains(&Kind::PacificWavefront));
    assert!(kinds.contains(&Kind::PortPartners));
    assert!(kinds.contains(&Kind::StellarStandards));
}

#[test]
fn atlas_search_respects_alternate_paths_and_deduplicates_topic_walls() {
    use cybercenter::catalog::{Collection, Match, Topic, search};
    assert_eq!(search("World & Society")[0], Match::Topic(Topic::Society));
    assert_eq!(
        search("Heat & sea level")[0],
        Match::Collection(Collection::LongRecords)
    );
    assert_eq!(
        search("population_atlas")[0],
        Match::Channel(Kind::PopulationAtlas)
    );
    let transport = Match::Channel(Kind::TransportAtlas);
    for (query, topic, collection) in [
        ("ocean ports", Topic::Ocean, Collection::Ports),
        ("logistics aviation", Topic::Logistics, Collection::Aviation),
        ("world economy", Topic::Society, Collection::Commerce),
    ] {
        assert_eq!(transport.path(query, None), (topic, Some(collection)));
        let on_wall = topic
            .members()
            .iter()
            .filter(|&&k| k == Kind::TransportAtlas);
        assert_eq!(on_wall.count(), 1);
    }
}

#[test]
fn horizon_desks_cover_every_new_instrument_once() {
    use cybercenter::catalog::{Collection, Match, Topic, search};
    let kinds = preset_kinds("examples/atlas-horizons.toml", 2);
    for &kind in cybercenter::catalog::PANELS
        .iter()
        .skip_while(|&&k| k != Kind::OceanHeat)
        .take(10)
    {
        assert!(kinds.contains(&kind), "{kind:?}");
    }
    assert!(kinds.contains(&Kind::TemperatureRecord));
    assert!(kinds.contains(&Kind::GlacierBalance));
    assert_eq!(kinds.len(), 12);
    assert_eq!(search("Planet Records")[0], Match::Topic(Topic::Planet));
    assert_eq!(
        search("Ocean heat & ice")[0],
        Match::Collection(Collection::HeatBudget)
    );
    assert_eq!(
        search("Deep time")[0],
        Match::Collection(Collection::DeepTime)
    );
    assert_eq!(search("ocean_heat")[0], Match::Channel(Kind::OceanHeat));
    let chrono = Match::Channel(Kind::PolarChronology);
    assert_eq!(
        chrono.path("deep time", None),
        (Topic::Planet, Some(Collection::DeepTime))
    );
    let on_planet = Topic::Planet
        .members()
        .iter()
        .filter(|&&k| k == Kind::PolarChronology);
    assert_eq!(on_planet.count(), 1);
}

#[test]
fn pulse_desks_cover_every_wave4_instrument_once() {
    use cybercenter::catalog::{Collection, Match, Topic, search};
    let kinds = preset_kinds("examples/atlas-pulse.toml", 2);
    for &kind in cybercenter::catalog::PANELS
        .iter()
        .skip_while(|&&k| k != Kind::TempBenchmarks)
        .take(10)
    {
        assert!(kinds.contains(&kind), "{kind:?}");
    }
    assert!(kinds.contains(&Kind::OceanHeat));
    assert!(kinds.contains(&Kind::GlacierRegions));
    assert_eq!(kinds.len(), 12);
    assert_eq!(
        search("Transition & People")[0],
        Match::Topic(Topic::Transition)
    );
    assert_eq!(
        search("Planetary benchmarks")[0],
        Match::Collection(Collection::PlanetaryPulse)
    );
    assert_eq!(
        search("Energy & circularity")[0],
        Match::Collection(Collection::CleanTransition)
    );
    assert_eq!(
        search("Health, firms & R&D")[0],
        Match::Collection(Collection::HumanPulse)
    );
    assert_eq!(
        search("temp_benchmarks")[0],
        Match::Channel(Kind::TempBenchmarks)
    );
    assert_eq!(
        search("health_spending")[0],
        Match::Channel(Kind::HealthSpending)
    );
    let sea_ice = Match::Channel(Kind::SeaIceIndex);
    assert_eq!(
        sea_ice.path("ocean heat", None),
        (Topic::Planet, Some(Collection::HeatBudget))
    );
    let on_planet = Topic::Planet
        .members()
        .iter()
        .filter(|&&k| k == Kind::SeaIceIndex);
    assert_eq!(on_planet.count(), 1);
}

#[test]
fn currents_desk_covers_every_wave5_instrument_once() {
    use cybercenter::catalog::{Collection, Match, search};
    let config = Config::load(Some(&std::path::PathBuf::from(
        "examples/atlas-currents.toml",
    )))
    .unwrap();
    config.validate().unwrap();
    assert_eq!(config.dashboards.len(), 1);
    assert_eq!(config.dashboards[0].widgets.len(), 4);
    let mut kinds = std::collections::HashSet::new();
    for widget in &config.dashboards[0].widgets {
        assert!(kinds.insert(widget.kind));
    }
    for &kind in cybercenter::catalog::PANELS
        .iter()
        .skip_while(|&&k| k != Kind::EnergyPrices)
        .take(4)
    {
        assert!(kinds.contains(&kind), "{kind:?}");
    }
    assert_eq!(kinds.len(), 4);
    for (kind, collection) in [
        (Kind::EnergyPrices, Collection::CleanTransition),
        (Kind::AirTransport, Collection::Aviation),
        (Kind::MethaneNitrous, Collection::PlanetaryPulse),
        (Kind::GenderParity, Collection::HumanPulse),
    ] {
        assert!(kind.collections().contains(&collection), "{kind:?}");
        assert!(collection.members().contains(&kind), "{kind:?}");
    }
    for (query, kind) in [
        ("energy_prices", Kind::EnergyPrices),
        ("air_transport", Kind::AirTransport),
        ("methane_nitrous", Kind::MethaneNitrous),
        ("gender_parity", Kind::GenderParity),
    ] {
        assert_eq!(search(query)[0], Match::Channel(kind));
    }
}
