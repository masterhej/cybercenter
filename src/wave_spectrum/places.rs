//! Nominal station coordinates from NOAA. See providers/fixtures/coastal.
use crate::places::Place;

macro_rules! replay {
    ($id:literal, $name:literal, $region:literal, $lat:expr, $lon:expr) => {
        Place::new(
            $id,
            $name,
            $region,
            "NDBC / wind-wave and swell captures / 46 frequency bins",
            concat!("https://www.ndbc.noaa.gov/station_page.php?station=", $id),
        )
        .coords($lat, $lon)
    };
}

#[rustfmt::skip]
pub(crate) const PLACES: &[Place] = &[
    replay!("46026", "San Francisco", "California, US", 37.75, -122.838).aliases("SF Bay Area"),
    replay!("41004", "Edisto", "South Carolina, US", 32.502, -79.099).aliases("Charleston"),
    replay!("41025", "Diamond Shoals", "North Carolina, US", 35.026, -75.38),
    replay!("41040", "East of Martinique", "North Atlantic", 14.568, -53.037),
    replay!("41043", "NE Puerto Rico", "North Atlantic", 21.083, -64.853).aliases("San Juan"),
    replay!("41046", "East Bahamas", "North Atlantic", 23.84, -68.34),
    replay!("41048", "West Bermuda", "North Atlantic", 31.878, -69.722),
    replay!("42001", "Mid Gulf", "Gulf", 25.922, -89.638),
    replay!("42035", "Galveston, Texas", "Gulf", 29.235, -94.41),
    replay!("42055", "Bay of Campeche", "Gulf", 22.14, -94.112).aliases("Veracruz Mexico"),
    replay!("42056", "Yucatan Basin", "Caribbean", 19.82, -84.98).aliases("Cozumel Mexico"),
    replay!("42058", "SSE of Kingston, Jamaica", "Caribbean", 14.114, -75.949),
    replay!("44007", "Portland", "Maine, US", 43.525, -70.14),
    replay!("44013", "Boston", "Massachusetts, US", 42.346, -70.651),
    replay!("44065", "New York Harbor", "New York, US", 40.368, -73.701).aliases("NYC Breezy Point"),
    replay!("46025", "Santa Monica Basin", "California, US", 33.765, -119.077).aliases("Los Angeles LA"),
    replay!("46029", "Columbia River Bar", "Oregon, US", 46.148, -124.508).aliases("Astoria"),
    replay!("46035", "Central Bering Sea", "Alaska, US", 57.034, -177.468).aliases("Adak"),
    replay!("46072", "Central Aleutians", "Alaska, US", 51.645, -172.145).aliases("Dutch Harbor"),
    replay!("46077", "Shelikof Strait", "Alaska, US", 57.869, -154.211),
    replay!("46085", "Central Gulf of Alaska", "Alaska, US", 55.84, -142.895),
    replay!("51000", "Northern Hawaii One", "Hawaii, US", 23.534, -153.752).aliases("Honolulu"),
    replay!("51001", "Northwest Hawaii One", "Hawaii, US", 24.475, -162.03).aliases("Kauai"),
    replay!("51004", "Southeast Hawaii", "Hawaii, US", 17.504, -152.197).aliases("Hilo"),
];
