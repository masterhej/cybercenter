//! Interactive instruments and shared plots. A catalog entry with a module name
//! supplies both the Library metadata and the typed dispatch below.
//! Only the active instrument occupies space in each widget's tracking state.

mod comparison;
mod display;
pub(crate) mod forecast;
mod history;
mod sections;
mod spectra;
#[cfg(test)]
mod tests;
use crate::{
    catalog::Kind,
    keymap::{WidgetKeys, WidgetOp},
    scenes::SceneState,
};
use ratatui::{buffer::Buffer, layout::Rect};

pub(crate) struct Instrument {
    pub keys: WidgetKeys,
    pub places: &'static [crate::places::Place],
    pub sources: &'static [&'static str],
    pub render: fn(&mut Buffer, Rect, &SceneState),
    pub action: fn(&mut Control, WidgetOp, u64, usize),
    pub pick: fn(Rect, u16, u16, &SceneState) -> Option<Control>,
    pub orbit: fn(Control) -> bool,
}

// Decode inside the module's lazy archive initializer. Pre-compressed
// assets (.z) are included directly without a second compression pass.
macro_rules! packed {
    ($path:literal) => {
        include_bytes!(concat!(
            env!("WORLDDATA_COMPRESSED_DIR"),
            "/",
            $path,
            ".zlib"
        ))
    };
}

macro_rules! archive_text {
    ($path:literal) => {
        crate::asset_codec::inflate_zlib_str(packed!($path))
    };
}

// Some records retain a borrowed source label or a date. Keep exactly
// one backing string for those tables, owned by the declaring module.
macro_rules! archive_labels {
    ($path:literal) => {{
        static TEXT: std::sync::LazyLock<String> =
            std::sync::LazyLock::new(|| archive_text!($path));
        TEXT.as_str()
    }};
}

macro_rules! archive_bytes {
    ($path:literal, $size:expr) => {
        std::sync::LazyLock::new(|| {
            let data = crate::asset_codec::inflate_zlib(packed!($path));
            assert_eq!(data.len(), $size);
            data
        })
    };
}

// A registered location table requires a matching controller method. A
// missing binding is a compile error, even for a newly added instrument.
macro_rules! locations {
    ($module:ident, $sites:ident) => {
        const PLACES: &'static [crate::places::Place] = $module::$sites;
    };
    ($module:ident) => {
        const PLACES: &'static [crate::places::Place] = &[];
        fn locate(&mut self, _index: usize) {}
    };
}

mod calendar;
mod records;
mod world;

// A family provides a single layout, controller and hit test. Each dataset
// still owns its catalog identity, saved places, cache tag and source card.
macro_rules! instrument_keys {
    (records::$group:ident) => {
        family::$group.keys()
    };
    ($family:ident::$group:ident) => {
        family::KEYS
    };
}
macro_rules! instrument_module {
    ($module:ident) => {
        mod $module;
    };
    ($module:ident => $family:ident::$group:ident) => {
        mod $module {
            use super::{Buffer, Rect, SceneState, WidgetOp, display, $family as family};
            pub(super) const GROUP: family::Group = family::$group;
            pub(super) const PLACES: &[crate::places::Place] = GROUP.places;
            pub(super) const SOURCES: &[&str] = GROUP.sources;
            pub(super) const BANDS: (u16, u16) = (3, 1);
            pub(super) const KEYS: crate::keymap::WidgetKeys = instrument_keys!($family::$group);

            #[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
            pub(crate) struct Ctrl(pub(crate) family::State);
            impl Ctrl {
                pub(super) fn locate(&mut self, index: usize) {
                    self.0.locate(GROUP, index);
                }
                pub(super) fn is_3d(self) -> bool {
                    !self.0.flat
                }
                pub(super) fn action(&mut self, op: WidgetOp, tick: u64) {
                    self.0.action(GROUP, op, tick);
                }
                pub(super) fn set(&mut self, hit: family::State, _tick: u64) {
                    self.0 = hit;
                }
            }
            pub(super) fn render(b: &mut Buffer, r: Rect, st: &SceneState) {
                let state = Ctrl::read(st).0;
                state.render(GROUP, b, r, st, Ctrl::canvas(r, st), Ctrl::TAG);
            }
            pub(super) fn pick(hit: display::Hit, st: &SceneState) -> Option<family::State> {
                Ctrl::read(st).0.pick(GROUP, hit, st)
            }
        }
    };
}

macro_rules! instruments {
    ($($kind:ident => $module:ident $([$sites:ident])? $(=> $family:ident::$group:ident)?,)+) => {
        $(instrument_module!($module $(=> $family::$group)?);)+

        #[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
        pub(crate) enum Control {
            #[default]
            Empty,
            $($kind($module::Ctrl),)+
        }

        impl Control {
            // Preserve the selected measurement when comparing places within
            // a family. Standalone replay controllers continue to reset.
            pub(crate) fn retarget(self, index: usize, tick: u64) -> Self {
                match self {
                    $($(Self::$kind(mut c) => {
                        // A playing controller stores the starting sample. Stop it
                        // through its normal action to commit the visible sample.
                        if c.0.tour.is_some() {
                            c.action(WidgetOp::Tour, tick);
                        }
                        let group: $family::Group = $module::GROUP;
                        c.0.retarget(group, index);
                        Self::$kind(c)
                    },)?)+
                    _ => Self::Empty,
                }
            }
            pub(crate) fn atlas_place(self) -> Option<usize> {
                match self {
                    $($(Self::$kind(c) => Some($family::State::place(c.0)),)?)+
                    _ => None,
                }
            }
        }

        $(
            impl From<Control> for $module::Ctrl {
                fn from(value: Control) -> Self {
                    if let Control::$kind(c) = value { c } else { Self::default() }
                }
            }
            impl $module::Ctrl {
                locations!($module $(, $sites)?);
                const KIND: Kind = Kind::$kind;
                const TAG: u16 = 1100 + Self::KIND as u16;

                fn canvas(r:Rect, state:&SceneState)->Option<crate::holo::grid::Plot>{
                    crate::holo::grid::Plot::layout(Self::KIND, r, state, $module::BANDS)
                }
                fn read(state: &SceneState) -> Self {
                    let mut ctrl = state.tracking.map(|t| Self::from(t.observatory)).unwrap_or_default();
                    ctrl.locate(crate::places::index(state));
                    ctrl
                }
            }
        )+

        pub(crate) fn get(kind: Kind) -> Option<&'static Instrument> {
            match kind {
                $(Kind::$kind => Some(&Instrument {
                    keys: $module::KEYS,
                    places: $module::Ctrl::PLACES,
                    sources: $module::SOURCES,
                    render: $module::render,
                    action: |control, op, tick, place| {
                        let mut c = $module::Ctrl::from(*control);
                        c.locate(place);
                        c.action(op, tick);
                        *control = Control::$kind(c);
                    },
                    pick: |r, x, y, state| {
                        let area=$module::Ctrl::canvas(r,state)?.area;
                        let hit=$module::pick(display::Hit::new(area, x, y)?,state)?;
                        let mut c = $module::Ctrl::read(state);
                        c.set(hit, state.tick);
                        Some(Control::$kind(c))
                    },
                    orbit: |control| $module::Ctrl::from(control).is_3d(),
                }),)+
                _ => None,
            }
        }
    };
}

crate::catalog::each_observatory!(instruments);

const fn keys(
    tab: &'static str,
    item: &'static str,
    view: &'static str,
    verb: &'static str,
    zoom: Option<&'static str>,
) -> WidgetKeys {
    WidgetKeys {
        tab: Some(tab),
        item: Some(item),
        orbit: false,
        view: Some(view),
        tour: Some("Tour"),
        verb: Some(verb),
        zoom,
    }
}
