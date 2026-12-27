//! A wall is a projection onto widget instances. Directory browsing and search
//! own independent cursors, so moving either never changes the active feeds.
use crate::{
    catalog::{Collection, Kind, Match, Topic},
    config::Config,
    keymap::FocusMode,
    layout::DeskLayout,
};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Wall {
    #[default]
    Desk,
    All,
    Favorites,
    Overview(Topic),
    Topic(Topic),
    Collection(Topic, Collection),
}

impl Wall {
    pub fn topic(self) -> Option<Topic> {
        match self {
            Self::Overview(t) | Self::Topic(t) | Self::Collection(t, _) => Some(t),
            _ => None,
        }
    }

    pub fn label(self, desk: &str) -> String {
        match self {
            Self::Desk => desk.to_owned(),
            Self::All => "All channels".into(),
            Self::Favorites => "Favorites".into(),
            Self::Overview(t) => format!("{} / Overview", t.label()),
            Self::Topic(t) => format!("{} / All", t.label()),
            Self::Collection(t, group) => format!("{} / {}", t.label(), group.label()),
        }
    }

    pub fn indices(self, config: &Config, dashboard: usize) -> Vec<usize> {
        let desk = &config.dashboards[dashboard];
        let enabled = |kind| !config.is_channel_disabled(kind);
        let group = |kinds: &[Kind]| {
            kinds
                .iter()
                .copied()
                .filter(|&k| enabled(k))
                .filter_map(|k| desk.index_of(k))
                .collect()
        };
        match self {
            Self::Desk => desk
                .slots()
                .into_iter()
                .filter(|&i| enabled(desk.widgets[i].kind))
                .collect(),
            Self::All => group(&config.ordered_channels()),
            Self::Favorites => group(&config.favorites),
            Self::Overview(topic) => group(&topic.overview(enabled)),
            Self::Topic(topic) => group(topic.members()),
            Self::Collection(_, collection) => group(collection.members()),
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum DirectoryPage {
    #[default]
    Root,
    Desks,
    Topic(Topic),
    Members,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Row {
    Up,
    Library,
    Home,
    Favorites,
    All,
    Desks,
    Desk(usize),
    Topic(Topic),
    Overview(Topic),
    TopicAll(Topic),
    Group(Topic, Collection),
    Member(usize),
    AlsoIn(Topic, Collection),
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Directory {
    pub page: DirectoryPage,
    pub cursor: usize,
    pub hidden: bool,
}

impl Directory {
    pub fn rows(
        &self,
        config: &Config,
        wall: Wall,
        members: &[usize],
        selected: Option<Kind>,
    ) -> Vec<Row> {
        match self.page {
            DirectoryPage::Root => {
                let mut rows = vec![
                    Row::Home,
                    Row::Favorites,
                    Row::All,
                    Row::Library,
                    Row::Desks,
                ];
                rows.extend(Topic::by_domain().iter().copied().map(Row::Topic));
                rows
            }
            DirectoryPage::Desks => {
                let mut rows = vec![Row::Up];
                rows.extend(
                    config
                        .dashboards
                        .iter()
                        .enumerate()
                        .filter(|(_, d)| !d.is_catalog())
                        .map(|(i, _)| Row::Desk(i)),
                );
                rows
            }
            DirectoryPage::Topic(topic) => {
                let mut rows = vec![Row::Up, Row::Overview(topic), Row::TopicAll(topic)];
                rows.extend(topic.collections().map(|g| Row::Group(topic, g)));
                rows
            }
            DirectoryPage::Members => member_rows(wall, members, selected),
        }
    }

    pub fn step(&mut self, delta: isize, count: usize) {
        self.cursor = (self.cursor as isize + delta).rem_euclid(count.max(1) as isize) as usize;
    }
}

fn member_rows(wall: Wall, members: &[usize], selected: Option<Kind>) -> Vec<Row> {
    let mut rows = vec![Row::Up];
    rows.extend(members.iter().copied().map(Row::Member));
    if let Wall::Collection(topic, group) = wall {
        for &other in group.parents() {
            if other != topic {
                rows.push(Row::AlsoIn(other, group));
            }
        }
        if let Some(kind) = selected {
            for (other, next) in kind.paths() {
                if next != group {
                    rows.push(Row::AlsoIn(other, next));
                }
            }
        }
        for sibling in topic.collections() {
            if sibling != group && !rows.contains(&Row::AlsoIn(topic, sibling)) {
                rows.push(Row::Group(topic, sibling));
            }
        }
    }
    rows
}

/// Capture persistent IDs so history survives desk and slot reordering.
#[derive(Clone, Debug)]
pub struct Visit {
    pub dashboard: String,
    pub wall: Wall,
    pub directory: Directory,
    pub layout: Option<DeskLayout>,
    pub selected: String,
    pub hero: Option<String>,
    pub pins: [Option<String>; 5],
    pub focus: FocusMode,
    pub fullscreen: bool,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum LibraryScope {
    #[default]
    Explore,
    Channels,
    Favorites,
    Live,
    Archive,
    Alphabetical,
}

fn prefer_place(matches: &[Match], config: &Config, query: &str) -> bool {
    let q = query.trim();
    if !crate::places::exact(q) {
        return false;
    }
    !matches.iter().any(|item| {
        item.title().eq_ignore_ascii_case(q)
            || matches!(item, Match::Channel(k) if k.config_key().eq_ignore_ascii_case(q)
                || config.channel_label(*k).eq_ignore_ascii_case(q))
    })
}

impl LibraryScope {
    pub const ALL: [Self; 6] = [
        Self::Explore,
        Self::Channels,
        Self::Favorites,
        Self::Live,
        Self::Archive,
        Self::Alphabetical,
    ];

    pub fn step(self, delta: isize) -> Self {
        Self::ALL[(self as isize + delta).rem_euclid(Self::ALL.len() as isize) as usize]
    }

    /// Explore can show locations. The dedicated channel and favorite
    /// filters only return items in their stated scope.
    pub(crate) fn place_fallback(
        self,
        query: &str,
    ) -> Option<std::rc::Rc<[crate::places::Choice]>> {
        if self != Self::Explore || query.trim().is_empty() {
            return None;
        }
        let choices = crate::places::results(None, query);
        (!choices.is_empty()).then_some(choices)
    }

    pub(crate) fn result_count(self, config: &Config, query: &str) -> usize {
        let items = self.items(config, query);
        if items.is_empty() {
            self.place_fallback(query).map_or(0, |rows| rows.len())
        } else {
            items.len()
        }
    }

    pub fn items(self, config: &Config, query: &str) -> Vec<Match> {
        if !query.trim().is_empty() {
            let matches = config.catalog_search(query);
            if self == Self::Explore && prefer_place(&matches, config, query) {
                return Vec::new();
            }
            return matches
                .into_iter()
                .filter(|&item| self.accepts(item, config))
                .collect();
        }
        match self {
            Self::Explore => Topic::ALL
                .iter()
                .flat_map(|&topic| {
                    std::iter::once(Match::Topic(topic)).chain(
                        topic
                            .collections()
                            .map(move |group| Match::Path(topic, group)),
                    )
                })
                .collect(),
            Self::Channels => config
                .logical_channels(worlddata_catalog::Facet::All)
                .into_iter()
                .map(Match::Channel)
                .collect(),
            Self::Favorites => config
                .favorites
                .iter()
                .copied()
                .map(Match::Channel)
                .collect(),
            Self::Live => config
                .logical_channels(worlddata_catalog::Facet::Live)
                .into_iter()
                .map(Match::Channel)
                .collect(),
            Self::Archive => config
                .logical_channels(worlddata_catalog::Facet::Archive)
                .into_iter()
                .map(Match::Channel)
                .collect(),
            Self::Alphabetical => config
                .ordered_channels()
                .iter()
                .copied()
                .map(Match::Channel)
                .collect(),
        }
    }

    fn accepts(self, item: Match, config: &Config) -> bool {
        match self {
            Self::Explore => true,
            Self::Channels | Self::Alphabetical => matches!(item, Match::Channel(_)),
            Self::Favorites => {
                matches!(item, Match::Channel(kind) if config.favorites.contains(&kind))
            }
            Self::Live => matches!(
                item,
                Match::Channel(kind)
                    if kind
                        .metadata()
                        .is_some_and(|m| worlddata_catalog::Facet::Live.matches(m))
            ),
            Self::Archive => matches!(
                item,
                Match::Channel(kind)
                    if kind
                        .metadata()
                        .is_some_and(|m| worlddata_catalog::Facet::Archive.matches(m))
            ),
        }
    }
}

#[derive(Clone, Debug, Default)]
pub struct Workspace {
    pub library: LibraryScope,
    pub wall: Wall,
    pub directory: Directory,
    pub layout: Option<DeskLayout>,
    pub history: std::collections::VecDeque<Visit>,
    /// Frozen binding set while an overlay is previewing other instruments.
    pub overlay_bindings: Option<Vec<usize>>,
}

impl Workspace {
    pub fn remember(&mut self, visit: Visit) {
        if self.history.len() == 64 {
            self.history.pop_front();
        }
        self.history.push_back(visit);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shared_projections_resolve_to_one_pair_of_widgets() {
        let mut config = Config::default();
        config.ensure_dashboards();
        let indices = |t| Wall::Collection(t, Collection::Shipping).indices(&config, 0);
        assert_eq!(indices(Topic::Ocean), indices(Topic::Logistics));
        let pair = indices(Topic::Ocean);
        assert_ne!(
            config.dashboards[0].widgets[pair[0]].id,
            config.dashboards[0].widgets[pair[1]].id
        );
        assert_eq!(Wall::Desk.indices(&config, 0).len(), 6);
        assert_eq!(
            Wall::All.indices(&config, 0).len(),
            crate::catalog::PANELS.len()
        );
        config.set_channel_disabled(Kind::OceanCargo, true);
        assert_eq!(
            Wall::Collection(Topic::Ocean, Collection::Shipping).indices(&config, 0),
            &pair[1..]
        );
        assert_eq!(Wall::Overview(Topic::Ocean).indices(&config, 0)[0], pair[1]);
    }
}
