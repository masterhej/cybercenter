//! Shared ranking for the Library, command palette, settings and slot picker.
use super::{Collection, Kind, PANELS, Topic};
use std::sync::LazyLock;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Match {
    Collection(Collection),
    Path(Topic, Collection),
    Channel(Kind),
    Topic(Topic),
}

impl Match {
    pub fn title(self) -> &'static str {
        match self {
            Self::Collection(group) | Self::Path(_, group) => group.label(),
            Self::Channel(kind) => kind.title(),
            Self::Topic(topic) => topic.label(),
        }
    }

    pub fn kinds(self) -> &'static [Kind] {
        match self {
            Self::Collection(group) | Self::Path(_, group) => group.members(),
            Self::Channel(kind) => &PANELS[kind as usize..=kind as usize],
            Self::Topic(topic) => topic.members(),
        }
    }

    /// Honor a path explicitly mentioned in the query, then the current topic.
    pub fn path(self, query: &str, current: Option<Topic>) -> (Topic, Option<Collection>) {
        match self {
            Self::Topic(topic) => (topic, None),
            Self::Path(topic, group) => (topic, Some(group)),
            Self::Collection(group) => {
                choose_path(group.parents().iter().map(|&t| (t, group)), query, current)
            }
            Self::Channel(kind) => choose_path(kind.paths(), query, current),
        }
    }
}

fn choose_path(
    paths: impl Iterator<Item = (Topic, Collection)>,
    query: &str,
    current: Option<Topic>,
) -> (Topic, Option<Collection>) {
    let query = normalize(query);
    let (topic, group) = paths
        .min_by_key(|&(topic, group)| {
            let topic_words = normalize(topic.label());
            let group_words = normalize(group.label());
            // In "Logistics / Ocean Cargo Radar", the topic precedes a
            // channel title which also happens to name another topic.
            let mention = |words: &str| {
                query
                    .split_whitespace()
                    .position(|t| {
                        t.len() >= 3 && words.split_whitespace().any(|w| w.starts_with(t))
                    })
                    .unwrap_or(usize::MAX)
            };
            (
                mention(&topic_words),
                mention(&group_words),
                Some(topic) != current,
            )
        })
        .expect("non-empty catalog paths");
    (topic, Some(group))
}

struct Entry {
    item: Match,
    title: String,
    key: String,
    aliases: String,
    path: String,
    description: String,
}

fn normalize(value: &str) -> String {
    value
        .split(|c: char| !c.is_alphanumeric())
        .filter(|s| !s.is_empty())
        .collect::<Vec<_>>()
        .join(" ")
        .to_lowercase()
}

impl Entry {
    fn new(item: Match) -> Self {
        let mut entry = Self {
            item,
            title: normalize(item.title()),
            key: String::new(),
            aliases: String::new(),
            path: String::new(),
            description: String::new(),
        };
        match item {
            Match::Collection(group) | Match::Path(_, group) => {
                entry.aliases = normalize(group.aliases());
                entry.path = normalize(
                    &group
                        .parents()
                        .iter()
                        .map(|t| t.label())
                        .collect::<Vec<_>>()
                        .join(" "),
                );
            }
            Match::Channel(kind) => {
                entry.key = normalize(kind.config_key());
                entry.description = normalize(kind.description());
                entry.aliases = normalize(&format!("{} {}", kind.short(), kind.info().aliases));
                entry.path = normalize(
                    &kind
                        .paths()
                        .map(|(topic, group)| {
                            format!("{} {} {}", topic.label(), group.label(), group.aliases())
                        })
                        .collect::<Vec<_>>()
                        .join(" "),
                );
            }
            Match::Topic(_) => {}
        }
        entry
    }

    fn rank(&self, query: &str) -> Option<u8> {
        if self.title == query || self.key == query {
            return Some(0);
        }
        if self.title.starts_with(query) || self.key.starts_with(query) {
            return Some(if matches!(self.item, Match::Collection(_)) {
                1
            } else {
                2
            });
        }
        query
            .split_whitespace()
            .map(|term| self.term_rank(term, query.len() > 1))
            .try_fold(0, |worst, rank| Some(worst.max(rank?)))
    }

    fn term_rank(&self, term: &str, details: bool) -> Option<u8> {
        // Match word prefixes so "ship" finds shipping but not censorship.
        let includes = |field: &str| field.split_whitespace().any(|word| word.starts_with(term));
        // The parent is part of the collection name in a breadcrumb. A query
        // such as "Logistics / Shipping" should open the group, even when
        // both terms also match aliases of its individual instruments.
        if includes(&self.title) || includes(&self.key) {
            Some(3)
        } else if includes(&self.aliases) {
            Some(4)
        } else if details && includes(&self.path) {
            Some(if matches!(self.item, Match::Collection(_)) {
                3
            } else {
                5
            })
        } else if details && includes(&self.description) {
            Some(6)
        } else {
            None
        }
    }
}

static INDEX: LazyLock<Vec<Entry>> = LazyLock::new(|| {
    super::logical()
        .iter()
        .copied()
        .map(Match::Channel)
        .chain(Collection::ALL.iter().copied().map(Match::Collection))
        .chain(Topic::ALL.iter().copied().map(Match::Topic))
        .map(Entry::new)
        .collect()
});

pub fn search(query: &str) -> Vec<Match> {
    search_with_titles(query, std::iter::empty())
}

/// Additional labels belong to a user's standard instruments. Do not mutate
/// the shared index, or let an alias displace an exact configuration key.
pub(super) fn search_with_titles<'a>(
    query: &str,
    labels: impl Iterator<Item = (Kind, &'a str)>,
) -> Vec<Match> {
    let query = normalize(query);
    if query.is_empty() {
        return Collection::ALL
            .iter()
            .copied()
            .map(Match::Collection)
            .chain(PANELS.iter().copied().map(Match::Channel))
            .collect();
    }
    let mut matches: Vec<_> = INDEX
        .iter()
        .filter_map(|entry| Some((entry.rank(&query)?, entry.item)))
        .collect();
    for (kind, title) in labels.filter(|(_, title)| !title.is_empty()) {
        let mut entry = Entry::new(Match::Channel(kind));
        entry.title = normalize(title);
        if let Some(rank) = entry.rank(&query) {
            let score = rank.max(1);
            if let Some((old, _)) = matches.iter_mut().find(|(_, item)| *item == entry.item) {
                *old = (*old).min(score);
            } else {
                matches.push((score, entry.item));
            }
        }
    }
    // Preserve editorial order for ties. A full title beats a collection alias.
    matches.sort_by_key(|&(score, _)| score);
    matches.into_iter().map(|(_, item)| item).collect()
}

pub fn search_channels(query: &str) -> Vec<Kind> {
    if query.trim().is_empty() {
        return super::alphabetical().to_vec();
    }
    channels_only(search(query))
}

pub(super) fn channels_only(items: Vec<Match>) -> Vec<Kind> {
    items
        .into_iter()
        .filter_map(|item| match item {
            Match::Channel(kind) => Some(kind),
            _ => None,
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_parent_in_a_breadcrumb_beats_the_channel_title_and_current_topic() {
        let query = "Logistics / Ocean Cargo Radar";
        let item = search(query)[0];
        assert_eq!(item, Match::Channel(Kind::OceanCargo));
        assert_eq!(
            item.path(query, Some(Topic::Ocean)),
            (Topic::Logistics, Some(Collection::Shipping))
        );
        assert_eq!(
            item.path("cargo", Some(Topic::Logistics)).0,
            Topic::Logistics
        );
    }

    #[test]
    fn routes_aliases_and_order_are_shared_by_all_pickers() {
        assert!(!search_channels("ship").contains(&Kind::OoniPressure));
        assert_eq!(search("ship")[0], Match::Collection(Collection::Shipping));
        assert_eq!(search("ocean cargo")[0], Match::Channel(Kind::OceanCargo));
        for (query, expected) in [
            ("logistics shipping", Topic::Logistics),
            ("logistics / ship", Topic::Logistics),
            ("shipping ocean", Topic::Ocean),
        ] {
            let item = search(query)[0];
            assert_eq!(item, Match::Collection(Collection::Shipping), "{query}");
            assert_eq!(item.path(query, None).0, expected);
        }
        assert_eq!(search("cpu")[0], Match::Channel(Kind::System));
        assert_eq!(search_channels("AIR_QUALITY")[0], Kind::AirQuality);
        for name in [
            "nautical",
            "ship",
            "vessel",
            "tanker",
            "maritime",
            "AIS",
            "logistics sea",
        ] {
            let kinds = search_channels(name);
            assert!(
                kinds.contains(&Kind::OceanCargo) && kinds.contains(&Kind::HarborClockwork),
                "{name}"
            );
        }
        assert!(search_channels("earthquake").contains(&Kind::Ridgecrest));
        assert!(search("typo-no-such-vessel").is_empty());
        assert_eq!(search_channels(""), crate::catalog::alphabetical());
    }
}
