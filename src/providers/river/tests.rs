use super::*;

#[test]
fn chronological_series_never_mix_methods_sites_or_units() {
    let raw = serde_json::json!({"features": [
            f("method-a", "USGS-01646500", "00060", "2026-12-16T12:05:00+00:00", "-27", "ft^3/s", "Provisional"),
            f("method-b", "USGS-01646500", "00060", "2026-12-16T12:01:00+00:00", "9001", "ft^3/s", "Approved"),
            f("method-a", "USGS-01646500", "00060", "2026-12-16T12:00:00+00:00", "-20", "ft^3/s", "Approved"),
            f("method-a", "USGS-06646500", "00060", "2026-12-16T12:06:00+00:00", "123", "ft^3/s", "Approved"),
            f("method-a", "USGS-01646500", "00060", "2026-12-16T12:07:00+00:00", "456", "ft", "Approved"),
            f("method-a", "USGS-01646500", "00065", "2026-12-16T12:08:00+00:00", "789", "ft^3/s", "Approved"),
        ]}).to_string();
    let rows = Window {
        id: "01646500",
        start: 0,
        end: u64::MAX,
    }
    .decode(&raw)
    .unwrap()
    .flow;
    assert_eq!(rows.len(), 2);
    assert_eq!(rows[0].value, -20.0);
    assert!(!rows[0].provisional);
    assert_eq!(rows[1].value, -27.0);
    assert!(rows[1].provisional);
    assert!(rows[0].time < rows[1].time);
    assert!(
        Window::ending("01646500", 200)
            .decode(&raw)
            .unwrap()
            .flow
            .is_empty()
    );
}

fn f(
    series: &str,
    site: &str,
    code: &str,
    t: &str,
    value: &str,
    unit: &str,
    status: &str,
) -> serde_json::Value {
    serde_json::json!({"properties": {
        "time_series_id":series,"monitoring_location_id":site,"parameter_code":code,
        "time":t,"value":value,"unit_of_measure":unit,"approval_status":status
    }})
}

#[test]
fn every_picker_station_has_its_own_chronological_day() {
    let mut ids = std::collections::BTreeSet::new();
    assert_eq!(PLACES[0].id, RIVER_DEFAULT_STATION);
    assert_eq!(PLACES.len(), RANGES.len());
    for p in PLACES {
        assert!(ids.insert(p.id));
        assert!(valid_river_station(p.id));
        assert!(p.url.starts_with("https://") && p.coordinates.is_some());
        let snap = archive(p.id).unwrap_or_else(|| panic!("no recording for {}", p.id));
        let report = snap.river.as_deref().unwrap();
        assert_eq!(station_id(report), p.id);
        assert!(snap.source.starts_with("ARCHIVE 2026-12-20 / "));
        assert_eq!(report.end - report.start, DAY);
        assert_eq!(
            snap.observed,
            report
                .flow
                .iter()
                .chain(&report.height)
                .map(|s| s.time)
                .max()
                .unwrap()
        );
        for series in [&report.flow, &report.height] {
            assert!(series.windows(2).all(|pair| pair[0].time < pair[1].time));
            assert!(
                series
                    .iter()
                    .all(|s| (report.start..=report.end).contains(&s.time) && s.value.is_finite())
            );
        }
    }
}

#[test]
fn agency_readings_at_midnight_utc_preserve_units_and_offsets() {
    for (id, flow, height) in [
        ("01646500", 15300.0, 4.50),
        ("CA-08MF005", 997.0, 3.205),
        ("DE-25700100", 1250.0, 1.63),
        ("FR-F700000103", 195.0, 0.992),
        ("UK-4085", 2002.75 / 86.4, 0.767),
        ("UK-2200TH", 37.058, 6.833),
        ("AU-143001C", 8.4608, 1.462),
        ("CZ-200100", 41.82783, 0.43),
        ("NZ-FERNHILL", 3.597, 2.523),
        ("NZ-MARUMARU", 7.944, -0.101),
        ("CH-2135", 80.366, 502.028),
        ("CH-2067", 3.3408290000000003, 1028.27),
        ("NL-lobith_bovenrijn_tolkamer", 1811.33, 8.85),
        ("NL-maastricht_sintpieter", 217.84, 44.09),
        ("NL-weesp_amsterdamrijnkanaal", 25.39, -0.41),
    ] {
        let report = archive(id).unwrap().river.unwrap();
        assert_eq!(report.flow[0].time, report.start);
        assert_eq!(report.height[0].time, report.start);
        assert_eq!(report.flow[0].value, flow);
        assert_eq!(report.height[0].value, height);
        assert!(report.flow[0].provisional && report.height[0].provisional);
    }
}

#[test]
fn station_validation_and_requests_keep_literal_ids() {
    for id in [
        "CA-08MF005",
        "DE-906",
        "FR-F700000103",
        "UK-F0908",
        "AU-143001C",
    ] {
        assert!(valid_extra(id));
    }
    for id in [
        "CA-08MF005&",
        "DE-000",
        "CA-08MF006",
        "UK-../",
        "AU-143001C,143007A",
        "IE-41001",
        "SE-20059",
        "CZ-001000_F",
        "NZ-FERNHILL?",
        "CH-2392",
        "NL-lobith.bovenrijn.tolkamer",
        "USGS-01646500",
        "00000000",
    ] {
        assert!(!valid_extra(id));
        assert!(archive(id).is_none());
    }
    let query = |id| Window::ending(id, DAY).url();
    assert!(query("01000000").contains("USGS-01000000&parameter_code=00060,00065"));
    assert!(query("09379900").contains("USGS-09379900&parameter_code=00060,62615"));
    assert!(query("CA-08MF005").contains("STATION_NUMBER=08MF005"));
    assert!(query("UK-F0908").contains("/F0908/readings?since=1970-01-01T00:00:00Z"));
    assert!(query("FR-F700000103").contains("code_entite=F700000103"));
    assert!(query("IE-01043").ends_with("/data/day/01043_0001.csv"));
    assert!(query("SE-17").ends_with("/parameter/2/station/17/period/latest-day/data.json"));
    assert_eq!(
        encoded("Waipawa River at RDS/SH2"),
        "Waipawa%20River%20at%20RDS%2FSH2"
    );
}

#[test]
fn single_channel_and_lake_stations_never_impute_discharge_or_stage() {
    for id in [
        "DE-906",
        "CA-05SB006",
        "10337000",
        "09379900",
        "FR-V133001001",
        "IE-22071",
        "CZ-200700",
        "NZ-WHAKAKI",
        "CH-2028",
        "NL-lemmer_ijsselmeer",
    ] {
        let r = archive(id).unwrap().river.unwrap();
        assert!(r.flow.is_empty());
        assert!(!r.height.is_empty());
        assert_eq!(elevation(&r), id == "09379900");
    }
    let r = archive("07032000").unwrap().river.unwrap();
    assert!(r.height.is_empty());
    assert!(!r.flow.is_empty());
}

#[test]
fn rws_excludes_predictions_other_datums_and_flagged_measurements() {
    let id = "NL-lobith_bovenrijn_tolkamer";
    let report = archive(id).unwrap().river.unwrap();
    assert!(rated_flow(id) && nap(&report));
    assert_eq!((report.flow.len(), report.height.len()), (145, 145));
    let window = Window::ending(id, report.end);
    let raw = r#"{"Succesvol":true,"WaarnemingenLijst":[{
        "Locatie":{"Code":"lobith.bovenrijn.tolkamer"},
        "AquoMetadata":{"Compartiment":{"Code":"OW"},"Eenheid":{"Code":"cm"},
            "Grootheid":{"Code":"WATHTE"},"Hoedanigheid":{"Code":"NAP"},
            "ProcesType":"meting","WaardeBepalingsMethode":{"Code":"other:F007"}},
        "MetingenLijst":[{"Tijdstip":"2026-12-20T01:00:00.000+01:00",
            "Meetwaarde":{"Waarde_Numeriek":885.0},
            "WaarnemingMetadata":{"Bemonsteringshoogte":"0","Kwaliteitswaardecode":"00"}}]
    }]}"#;
    assert_eq!(window.decode(raw).unwrap().height[0].value, 8.85);
    for (key, replacement) in [
        ("meting", "verwachting"),
        ("NAP", "TAW"),
        ("cm", "m"),
        ("lobith.bovenrijn.tolkamer", "arnhem.nederrijn"),
        ("F007", "F230"),
        (r#""00""#, r#""25""#),
        ("885.0", "999999999.0"),
    ] {
        let rejected = window.decode(&raw.replace(key, replacement)).unwrap();
        assert!(rejected.height.is_empty() && rejected.flow.is_empty());
    }
}

#[test]
fn foen_means_check_the_station_elevation_unit_and_graphql_errors() {
    let lake = archive("CH-2028").unwrap().river.unwrap();
    assert_eq!(lake.height.len(), 144);
    assert_eq!(lake.height[0].value, 372.163);
    assert_eq!(lake.height.last().unwrap().time, lake.end - 600);
    assert!(lake.flow.is_empty() && swiss(&lake));
    let raw = r#"{"data":{"water":{"observations":{"data_10min_mean":[
        {"station":{"no":"2028"},"parameterName":"W","unitSymbol":"m ü.M.","timestamp":"2026-12-20T00:00:00Z","value":372.163}
    ]}}}}"#;
    let window = Window::ending("CH-2028", lake.end);
    for body in [raw.replace("2028", "2135"), raw.replace("m ü.M.", "m")] {
        assert!(window.decode(&body).unwrap().height.is_empty());
    }
    let partial = raw.replacen('{', r#"{"errors":[{}],"#, 1);
    assert!(window.decode(&partial).is_err());
}

#[test]
fn ireland_uses_primary_staff_gauge_and_sweden_filters_owner_and_parameter() {
    let opw = archive("IE-19101").unwrap().river.unwrap();
    assert_eq!(opw.height[0].time, opw.start);
    assert_eq!(opw.height[0].value, 0.890); // backup recorded 0.881
    assert_eq!(opw.height.len(), 96);
    let csv = "datetime,value,backup_value\n2026-12-20 00:00,,0.881";
    let window = Window::ending("IE-19101", opw.end);
    assert!(window.decode(csv).unwrap().height.is_empty());
    assert!(window.decode("datetime,backup_value").is_err());

    let smhi = archive("SE-17").unwrap().river.unwrap();
    assert!(smhi.height.is_empty());
    assert_eq!(smhi.flow.len(), 97);
    assert_eq!((smhi.flow[0].time, smhi.flow[0].value), (smhi.start, 123.0));
    let raw = r#"{"station":{"key":"17","owner":"SMHI"},"parameter":{"key":"2","unit":"m³/s"},
                   "value":[{"date":1797724800000,"value":123.0,"quality":"O"}]}"#;
    let window = Window::ending("SE-17", smhi.end);
    for (from, to) in [("SMHI", "Extern"), ("17\"", "2357\""), ("m³/s", "cm")] {
        assert!(
            window
                .decode(&raw.replace(from, to))
                .unwrap()
                .flow
                .is_empty()
        );
    }
}

#[test]
fn czech_forecasts_and_affected_channels_cannot_become_observations() {
    let raw = r#"{"objList":[{"objID":"0-203-1-200100","tsList":[
       {"tsConID":"H","unit":"CM","tsData":[{"dt":"2026-12-20T00:00:00Z","value":43,"affected":0}]},
       {"tsConID":"Q","unit":"M3_S","tsData":[{"dt":"2026-12-20T00:00:00Z","value":41.82783,"affected":1}]},
       {"tsConID":"H_F","unit":"CM","tsData":[{"dt":"2026-12-20T06:00:00Z","value":43}]},
       {"tsConID":"Q_F","unit":"M3_S","tsData":[{"dt":"2026-12-20T06:00:00Z","value":41.8}]}
    ]}]}"#;
    let end = timestamp("2026-12-21T00:00:00Z").unwrap();
    let data = Window::ending("CZ-200100", end).decode(raw).unwrap();
    assert_eq!(data.height.len(), 1);
    assert!(data.flow.is_empty());
    assert!(
        Window::ending("CZ-001000", end)
            .decode(raw)
            .unwrap()
            .height
            .is_empty()
    );
}

#[test]
fn discard_mismatched_stations_methods_units_and_times() {
    let day = archive("01646500").unwrap().river.unwrap().end;
    let ca = r#"{"features":[{"properties":{"STATION_NUMBER":"08EF001","DATETIME":"2026-12-20T00:00:00Z","LEVEL":3.205,"DISCHARGE":997}},
                      {"properties":{"STATION_NUMBER":"08MF005","DATETIME":"2026-12-19T00:00:00Z","LEVEL":3.205}}]}"#;
    let fr = r#"{"data":[{"code_station":"F700000103","grandeur_hydro":"X","date_obs":"2026-12-20T00:00:00Z","resultat_obs":992.0},
                     {"code_station":"F700000103","grandeur_hydro":"H","date_obs":"2026-12-20T00:00:00Z","resultat_obs":992.0,"code_qualification_obs":12}]}"#;
    let uk = r#"{"items":[{"measure":".../2200TH-flow--i-15_min-m3_s","dateTime":"2026-12-20T00:00:00Z","value":37.058},
                     {"measure":".../2200TH-level-stage-i-15_min-ft","dateTime":"2026-12-20T00:00:00Z","value":6.833}]}"#;
    for (id, body) in [("CA-08MF005", ca), ("FR-F700000103", fr), ("UK-2200TH", uk)] {
        let window = Window::ending(id, day);
        assert!(
            window
                .snapshot(window.decode(body).unwrap(), agency(id))
                .is_err()
        );
        assert!(window.decode("<html>").is_err());
    }
}
