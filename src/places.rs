//! Stable geographic choices for a channel. Store IDs in the desk, resolve
//! them to array indices only while the dashboard is open.
use crate::{
    catalog::{Kind, Source},
    config::Widget,
    observatories as archive,
    scenes::SceneState,
    tracking::Tracking,
};

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Place {
    pub id: &'static str,
    pub name: &'static str,
    pub region: &'static str,
    pub detail: &'static str,
    pub url: &'static str,
    pub coordinates: Option<(f64, f64)>,
    pub aliases: &'static str,
}

impl Place {
    pub const fn new(
        id: &'static str,
        name: &'static str,
        region: &'static str,
        detail: &'static str,
        url: &'static str,
    ) -> Self {
        Self {
            id,
            name,
            region,
            detail,
            url,
            coordinates: None,
            aliases: "",
        }
    }

    pub const fn coords(mut self, lat: f64, lon: f64) -> Self {
        self.coordinates = Some((lat, lon));
        self
    }

    pub const fn aliases(mut self, aliases: &'static str) -> Self {
        self.aliases = aliases;
        self
    }
}

pub(crate) fn index(state: &SceneState<'_>) -> usize {
    state.tracking.map_or(0, |track| track.place)
}

/// Returns the display order for this instrument. The first entry is the
/// default. Persist the ID, since the remaining order may change.
pub fn list(kind: Kind) -> &'static [Place] {
    match kind {
        Kind::RiverGauge => crate::providers::river::PLACES,
        Kind::GammaLab => crate::providers::gamma::PLACES,
        Kind::Coastal => crate::coastal_view::PLACES,
        Kind::CanyonRelief => crate::canyon_relief::PLACES,
        Kind::Ridgecrest => crate::ridgecrest::PLACES,
        Kind::KilaueaPressure => crate::kilauea_pressure::PLACES,
        Kind::CascadiaGps => crate::cascadia_gps::PLACES,
        Kind::Magnetometer => crate::magnetometer_view::PLACES,
        Kind::SoundingDesk => crate::sounding_view::PLACES,
        Kind::DartTsunami => crate::dart_view::PLACES,
        Kind::SierraSnow => crate::sierra_snow::PLACES,
        Kind::WaveWatch => crate::wave_view::PLACES,
        Kind::WaveSpectrum => crate::wave_spectrum::PLACES,
        Kind::HarborClockwork => crate::harbor_view::PLACES,
        Kind::OceanCargo => crate::ocean_cargo_ctrl::PLACES,
        Kind::OceanDrifters => crate::providers::drifters::PLACES,
        Kind::GridEclipse => crate::grid_eclipse::PLACES,
        Kind::GridPulse => crate::providers::grid::PLACES,
        Kind::AerosolPrism => crate::aerosol_prism::PLACES,
        _ => archive::get(kind).map_or(&[], |instrument| instrument.places),
    }
}

/// The per-widget TOML field to use for a location. Numeric station
/// settings remain interoperable with existing saved dashboards.
pub fn setting(kind: Kind) -> &'static str {
    match kind {
        Kind::RiverGauge => "river_station",
        Kind::Coastal => "coastal_station",
        Kind::WaveWatch => "wave_station",
        _ => "place",
    }
}

fn station_field(kind: Kind) -> bool {
    setting(kind) != "place"
}

/// Availability at one location. A channel that mixes live and archived
/// data can have a different answer for every row of the same list.
pub fn source(kind: Kind, index: usize) -> Option<Source> {
    list(kind).get(index)?;
    Some(Choice { kind, index }.source())
}

pub(crate) fn saved_id(widget: &Widget) -> Option<&str> {
    let id = match widget.kind {
        Kind::RiverGauge => &widget.river_station,
        Kind::Coastal => &widget.coastal_station,
        Kind::WaveWatch => &widget.wave_station,
        _ => &widget.place,
    };
    id.as_deref().map(str::trim)
}

/// `None` also covers manually configured IDs outside the directory.
/// A custom station must never borrow the first station's name or data.
pub(crate) fn configured(widget: &Widget) -> Option<usize> {
    let entries = list(widget.kind);
    let id = saved_id(widget).unwrap_or(entries.first()?.id);
    entries.iter().position(|p| p.id == id)
}

pub(crate) fn validate(widget: &Widget) -> Result<(), String> {
    if let Some(id) = &widget.place
        && (station_field(widget.kind) || configured(widget).is_none())
    {
        return Err(format!(
            "Unknown place {id:?} for {}",
            widget.kind.config_key()
        ));
    }
    Ok(())
}

/// A checked reference into a channel's stable, default-first place table.
/// Never stored on disk. UI rows, previews and assignments share this lookup.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Choice {
    pub kind: Kind,
    pub index: usize,
}

impl Choice {
    pub(crate) fn place(self) -> &'static Place {
        &list(self.kind)[self.index]
    }

    pub(crate) fn source(self) -> Source {
        match self.kind {
            Kind::OceanCargo => {
                let mut cargo = crate::ocean_cargo_ctrl::CargoCtrl::default();
                cargo.set_place(self.index);
                if cargo.archive() {
                    Source::Archive
                } else {
                    Source::Feed
                }
            }
            Kind::DartTsunami => Source::Feed,
            kind => kind.info().source,
        }
    }

    pub(crate) fn apply(self, widget: &mut Widget) {
        debug_assert_eq!(self.kind, widget.kind);
        let id = self.place().id;
        match self.kind {
            Kind::RiverGauge => widget.river_station = Some(id.into()),
            Kind::Coastal => widget.coastal_station = Some(id.into()),
            Kind::WaveWatch => widget.wave_station = Some(id.into()),
            _ => widget.place = Some(id.into()),
        }
    }

    pub(crate) fn tracking(self) -> Tracking {
        let mut t = Tracking::default();
        t.place = self.index;
        match self.kind {
            Kind::OceanCargo => t.ocean_cargo.set_place(self.index),
            Kind::GridEclipse => t.grid_eclipse.locate(self.index),
            Kind::AerosolPrism => t.aerosol_prism.locate(self.index),
            Kind::Ridgecrest => t.ridgecrest.locate(self.index),
            Kind::WaveSpectrum => t.wave_spectrum.select_station(self.place().id),
            Kind::SierraSnow => t.sierra_snow.locate(self.index),
            Kind::CanyonRelief => t.canyon_relief.locate(self.index),
            _ => {}
        }
        t
    }
}

/// A channel can also move between peers with its own controls. Reflect
/// the current selection while leaving the saved starting point alone.
fn current_index(kind: Kind, t: &Tracking) -> usize {
    match kind {
        Kind::OceanCargo => t.ocean_cargo.zone,
        Kind::GridEclipse => t.grid_eclipse.place(),
        Kind::AerosolPrism => t.aerosol_prism.place(),
        Kind::CanyonRelief => t.canyon_relief.place(),
        Kind::WaveSpectrum => list(kind)
            .iter()
            .position(|p| p.id == t.wave_spectrum.station())
            .unwrap_or(t.place),
        _ => match t.observatory {
            archive::Control::Gravis(c) => c.place(),
            archive::Control::CarbonHelix(c) => c.place(),
            archive::Control::MigrationRadar(c) => c.place(),
            archive::Control::SoilPulse(c) => c.place(),
            other => other.atlas_place().unwrap_or(t.place),
        },
    }
}

pub(crate) fn active(widget: &Widget, tracking: Option<&Tracking>) -> Option<Choice> {
    let kind = widget.kind;
    let index = if station_field(kind) || tracking.is_none() {
        configured(widget)?
    } else {
        current_index(kind, tracking?)
    };
    (index < list(kind).len()).then_some(Choice { kind, index })
}

pub(crate) fn restore(view: &mut crate::ui::ViewState) {
    for widget in view.config.dashboards.iter().flat_map(|desk| &desk.widgets) {
        if saved_id(widget).is_none() || view.tracking.contains_key(&widget.id) {
            continue;
        }
        if let Some(choice) = active(widget, None) {
            view.tracking.insert(widget.id.clone(), choice.tracking());
        } else if station_field(widget.kind) {
            view.tracking.entry(widget.id.clone()).or_default().place = usize::MAX;
        }
    }
}

/// Locations for an unsaved desk live only while the picker is open.
/// A name is present while reviewing the desk before saving it.
#[derive(Default)]
pub struct Draft {
    pub(crate) marks: Vec<Choice>,
    pub(crate) name: Option<String>,
    pub(crate) cursor: usize,
}

impl Draft {
    pub(crate) fn clear(&mut self) -> bool {
        if self.name.take().is_some() {
            return true;
        }
        let changed = !self.marks.is_empty();
        self.marks.clear();
        changed
    }

    pub(crate) fn desk(&self, config: &crate::config::Config) -> crate::config::Dashboard {
        let widgets = self
            .marks
            .iter()
            .map(|&choice| {
                let mut widget = Widget::new(choice.kind, config);
                choice.apply(&mut widget);
                widget
            })
            .collect();
        crate::config::Dashboard {
            id: crate::config::new_id(),
            name: self.name.as_deref().unwrap_or_default().trim().to_owned(),
            layout: crate::layout::DeskLayout::CommandGrid,
            home: Vec::new(),
            widgets,
        }
    }
}

/// A temporary geographic sort remembers the previous query so a second
/// press restores the list that led to the selected reference point.
pub struct Nearby {
    pub(crate) anchor: Choice,
    pub(crate) channel: Option<Kind>,
    pub(crate) query: String,
    pub(crate) cursor: usize,
}

impl Nearby {
    pub(crate) fn distance(&self, choice: Choice) -> Option<f64> {
        Some(distance_km(
            self.anchor.place().coordinates?,
            choice.place().coordinates?,
        ))
    }
}

pub(crate) fn distance_km((lat, lon): (f64, f64), (other_lat, other_lon): (f64, f64)) -> f64 {
    let sine = |degrees: f64| (degrees.to_radians() * 0.5).sin().powi(2);
    let a = sine(other_lat - lat)
        + lat.to_radians().cos() * other_lat.to_radians().cos() * sine(other_lon - lon);
    2. * crate::orbit::EARTH_KM * a.sqrt().min(1.).asin()
}

/// The filter row edits ordinary search words. It has no hidden state,
/// so a mouse selection and the same typed query always agree.
pub(crate) const FILTERS: &[&str] = &[
    "Live",
    "Archive",
    "Local",
    "Water",
    "Ports",
    "Shipping",
    "Tides",
    "Energy",
    "Weather",
    "Earth",
    "Ocean",
    "Logistics",
];

pub(crate) fn toggle_term(query: &str, label: &str) -> Option<String> {
    let access = |s: &str| {
        matches!(
            s.to_ascii_lowercase().as_str(),
            "live" | "feed" | "archive" | "recorded" | "local"
        )
    };
    let active = query
        .split_whitespace()
        .any(|s| s.eq_ignore_ascii_case(label));
    let mut next = query
        .split_whitespace()
        .filter(|s| !s.eq_ignore_ascii_case(label) && (active || !access(label) || !access(s)))
        .collect::<Vec<_>>();
    if !active {
        next.push(label);
    }
    let mut combined = next.join(" ");
    if !combined.is_empty() && combined.chars().count() < 80 {
        combined.push(' ');
    }
    (combined.chars().count() <= 80).then_some(combined)
}

mod search;
pub(crate) use search::{exact, ordered, related, results};

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{catalog::PANELS, config::Config};

    #[test]
    fn all_places_have_stable_unique_ids_provenance_and_valid_desk_bindings() {
        let config = Config::default();
        for &kind in PANELS {
            let mut ids = std::collections::HashSet::new();
            for (index, place) in list(kind).iter().enumerate() {
                assert!(ids.insert(place.id), "duplicate {kind:?} {place:?}");
                assert!(
                    place
                        .id
                        .bytes()
                        .all(|c| c.is_ascii_alphanumeric() || c == b'-' || c == b'_'),
                    "{place:?}"
                );
                for s in [place.id, place.name, place.region, place.detail] {
                    assert!(
                        !s.trim().is_empty() && !s.contains(char::is_control),
                        "{place:?}"
                    );
                }
                assert!(
                    place.url.starts_with("https://") && !place.url.contains(char::is_whitespace),
                    "{place:?}"
                );
                if let Some((lat, lon)) = place.coordinates {
                    assert!(
                        (-90.0..=90.0).contains(&lat) && (-180.0..=180.0).contains(&lon),
                        "{place:?}"
                    );
                }
                let mut w = Widget::new(kind, &config);
                let selection = Choice { kind, index };
                selection.apply(&mut w);
                assert_eq!(configured(&w), Some(index), "{place:?}");
                assert_eq!(saved_id(&w), Some(place.id));
                assert!(matches!(
                    selection.source(),
                    Source::Feed | Source::Archive | Source::Local
                ));
                assert_eq!(
                    active(&w, Some(&selection.tracking())),
                    Some(selection),
                    "{place:?}"
                );
                assert!(
                    validate(&w).is_ok() && w.feed_config().validate().is_ok(),
                    "{place:?}"
                );
            }
        }
    }

    #[test]
    fn saved_stations_and_regions_use_their_existing_toml_fields() {
        for &kind in PANELS {
            let Some(p) = list(kind).get(1) else {
                continue;
            };
            let mut w = Widget::new(kind, &Config::default());
            Choice { kind, index: 1 }.apply(&mut w);
            let text = toml::to_string(&w).unwrap();
            let copy: Widget = toml::from_str(&text).unwrap();
            assert_eq!(configured(&copy), Some(1));
            assert_eq!(saved_id(&copy), Some(p.id));
            assert_eq!(copy.place.is_none(), station_field(kind));
        }
    }
}
