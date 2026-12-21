//! Offline, interactive instruments. A catalog entry with a module name
//! supplies both the Library metadata and the typed dispatch below.
//! Only the active instrument occupies space in each widget's tracking state.

mod comparison;
mod display;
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
        include_bytes!(concat!(env!("OUT_DIR"), "/", $path, ".zlib"))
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

macro_rules! instruments {
    ($($kind:ident => $module:ident $([$sites:ident])?,)+) => {
        $(mod $module;)+

        #[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
        pub(crate) enum Control {
            #[default]
            Empty,
            $($kind($module::Ctrl),)+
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
