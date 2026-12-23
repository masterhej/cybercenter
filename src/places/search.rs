//! Build the folded index once. Search does not open archives, touch a
//! provider, or materialize a catalog in a custom preset.
use super::{Choice, Kind, Nearby, Source, list};
use crate::catalog::PANELS;
use std::sync::LazyLock;
use unicode_normalization::{UnicodeNormalization, char::is_combining_mark};

fn fold(input: &str) -> String {
    let mut text = String::with_capacity(input.len());
    for c in input
        .nfkd()
        .filter(|&c| !is_combining_mark(c))
        .flat_map(char::to_lowercase)
    {
        match c {
            'ø' => text.push('o'),
            'ł' => text.push('l'),
            'ß' => text.push_str("ss"),
            'æ' => text.push_str("ae"),
            'œ' => text.push_str("oe"),
            c if c.is_alphanumeric() => text.push(c),
            _ if !text.is_empty() && !text.ends_with(' ') => text.push(' '),
            _ => {}
        }
    }
    if text.ends_with(' ') {
        text.pop();
    }
    text
}

struct Entry {
    choice: Choice,
    name: String,
    code: String,
    region: String,
    aliases: String,
    channel: String,
    details: String,
    labels: std::sync::Arc<str>,
}

fn region_aliases(region: &str) -> String {
    let mut region = fold(region);
    if region.split_whitespace().any(|s| matches!(s, "us" | "usa")) {
        region.push_str(" usa united states");
    }
    if region.split_whitespace().any(|s| matches!(s, "uk" | "gb")) || region == "great britain" {
        region.push_str(" uk united kingdom great britain");
    }
    region
}

// Use paths, not channel aliases. Historical aliases often contain the
// original site name, which would make every port match Los Angeles.
fn path_labels(kind: Kind) -> std::sync::Arc<str> {
    let mut labels = Vec::new();
    for (topic, collection) in kind.paths() {
        labels.extend([topic.label(), collection.label()]);
        if matches!(
            collection,
            crate::catalog::Collection::Shipping | crate::catalog::Collection::Ports
        ) {
            labels.push("nautical maritime");
        }
    }
    fold(&labels.join(" ")).into()
}

static INDEX: LazyLock<Vec<Entry>> = LazyLock::new(|| {
    PANELS
        .iter()
        .flat_map(|&kind| {
            // Legacy keys often mention the original site only. They
            // cannot describe every location added to that instrument.
            let channel = fold(&format!("{} {}", kind.title(), kind.short()));
            let labels = path_labels(kind);
            list(kind).iter().enumerate().map(move |(index, p)| Entry {
                choice: Choice { kind, index },
                name: fold(p.name),
                code: fold(p.id),
                region: region_aliases(p.region),
                aliases: fold(p.aliases),
                channel: channel.clone(),
                details: fold(p.detail),
                labels: labels.clone(),
            })
        })
        .collect()
});

impl Entry {
    fn word_cost(&self, word: &str) -> Option<usize> {
        match word {
            "local" => return (self.choice.source() == Source::Local).then_some(0),
            "feed" | "live" => return (self.choice.source() == Source::Feed).then_some(0),
            "archive" | "recorded" => {
                return (self.choice.source() == Source::Archive).then_some(0);
            }
            _ => {}
        }
        // Match name tokens as the Library does. Arbitrary substrings used
        // to put "Township" wells ahead of the Shipping collection for "ship".
        // Identifiers still accept fragments from a station or cast number.
        let prefix = |field: &str| field.split_whitespace().any(|part| part.starts_with(word));
        let primary = [
            &self.name,
            &self.code,
            &self.region,
            &self.aliases,
            &self.channel,
        ];
        if let Some(i) = primary.iter().position(|field| prefix(field)) {
            return Some(i);
        }
        // Collection tags outrank incidental words in provenance, e.g. the
        // GO-SHIP credit on an ocean section. Avoid broad one-letter tags.
        if self.labels.split_whitespace().any(|label| {
            (word.len() >= 3 && label == word) || (word.len() >= 4 && label.starts_with(word))
        }) {
            return Some(primary.len());
        }
        if prefix(&self.details) {
            return Some(primary.len() + 1);
        }
        (word.len() >= 3 && self.code.contains(word)).then_some(primary.len() + 2)
    }

    fn rank(&self, query: &str) -> Option<usize> {
        if self.code == query || self.name == query {
            return Some(0);
        }
        // Apply access filters even when a word prefixes a name (e.g.
        // "live" in "Liverpool"). Prefix matches only affect ordering.
        let total: usize = query
            .split_whitespace()
            .map(|w| self.word_cost(w))
            .sum::<Option<_>>()?;
        Some(if self.name.starts_with(query) {
            1
        } else if self
            .name
            .match_indices(query)
            .any(|(i, _)| i > 0 && self.name.as_bytes()[i - 1] == b' ')
        {
            2
        } else {
            3 + total
        })
    }
}

/// Strong geographic matches outrank descriptive words such as "Buffalo"
/// in a channel's search terms. Explicit Library titles and keys still win.
pub(crate) fn exact(query: &str) -> bool {
    let Some(&choice) = results(None, query).first() else {
        return false;
    };
    let place = choice.place();
    let q = fold(query);
    !q.is_empty() && (q == fold(place.name) || q == fold(place.id))
}

/// When a named gauge or crossing belongs to a group, show which search
/// terms came from its list of alternate names or member stations.
pub(crate) fn related(choice: Choice, query: &str) -> Option<String> {
    let p = choice.place();
    if p.aliases.is_empty() || query.trim().is_empty() {
        return None;
    }
    let visible = fold(&format!(
        "{} {} {} {} {} {}",
        p.name,
        p.id,
        p.region,
        p.detail,
        choice.kind.title(),
        choice.kind.short()
    ));
    let q = fold(query);
    let terms: Vec<_> = q
        .split_whitespace()
        .filter(|w| w.len() >= 2 && !visible.contains(w))
        .collect();
    if terms.is_empty() {
        return None;
    }
    let matches = |text: &&str| {
        let value = fold(text);
        terms.iter().any(|&term| value.contains(term))
    };
    let names = if p.aliases.contains(", ") {
        p.aliases
            .split(", ")
            .filter(matches)
            .take(3)
            .collect::<Vec<_>>()
            .join(", ")
    } else {
        p.aliases
            .split_whitespace()
            .filter(matches)
            .take(5)
            .collect::<Vec<_>>()
            .join(" ")
    };
    (!names.is_empty()).then_some(names)
}

// The chooser redraws while its preview animates. Reuse a query across
// frames and keystrokes. Two slots cover a local search and its global hint.
type Matches = std::rc::Rc<[Choice]>;
struct Recent {
    channel: Option<Kind>,
    anchor: Option<Choice>,
    query: String,
    rows: Matches,
}

thread_local! {
    static RECENT: std::cell::RefCell<std::collections::VecDeque<Recent>> =
        const { std::cell::RefCell::new(std::collections::VecDeque::new()) };
}

pub(crate) fn results(kind: Option<Kind>, query: &str) -> Matches {
    ordered(kind, query, None)
}

pub(crate) fn ordered(kind: Option<Kind>, query: &str, near: Option<&Nearby>) -> Matches {
    let anchor = near.map(|n| n.anchor);
    RECENT.with_borrow_mut(|cache| {
        if let Some(found) = cache
            .iter()
            .find(|entry| entry.channel == kind && entry.anchor == anchor && entry.query == query)
        {
            return found.rows.clone();
        }
        let mut rows = search(kind, query);
        if let Some(n) = near {
            rows.retain(|c| c.place().coordinates.is_some());
            rows.sort_by_cached_key(|&choice| {
                let metres = (n.distance(choice).unwrap() * 1000.).round() as u32;
                (choice != n.anchor, metres)
            });
        }
        let rows: Matches = rows.into();
        cache.truncate(1);
        cache.push_front(Recent {
            channel: kind,
            anchor,
            query: query.to_owned(),
            rows: rows.clone(),
        });
        rows
    })
}

/// Browse a channel in the order its author chose. Across channels, cluster
/// same-named locations together so it's easy to compare other instruments.
fn search(kind: Option<Kind>, query: &str) -> Vec<Choice> {
    let q = fold(query);
    let keyed = PANELS
        .iter()
        .copied()
        .find(|k| query.contains('_') && query.trim().eq_ignore_ascii_case(k.config_key()));
    if let Some(kind) = keyed
        .filter(|k| kind.is_none_or(|v| v == *k))
        .or_else(|| kind.filter(|_| q.is_empty()))
    {
        return (0..list(kind).len())
            .map(|index| Choice { kind, index })
            .collect();
    }
    let mut rows: Vec<_> = INDEX
        .iter()
        .filter(|e| kind.is_none_or(|k| e.choice.kind == k))
        .filter_map(|e| Some((if q.is_empty() { 0 } else { e.rank(&q)? }, e)))
        .collect();
    // Individual probes in the dense German network are also reachable
    // through their state. Surface overviews and other instruments first
    // for a broad search, while keeping exact stations at the top.
    rows.sort_unstable_by_key(|&(cost, e)| {
        let station = kind.is_none()
            && e.choice.kind == Kind::GammaLab
            && crate::providers::gamma::single_site(e.choice.index);
        (cost, station, &e.name, &e.channel, e.choice.index)
    });
    rows.into_iter().map(|(_, e)| e.choice).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn area_queries_and_availability_do_not_leak_legacy_site_names() {
        let erie = results(Some(Kind::ErieReplay), "lake erie");
        assert_eq!(erie.len(), 1);
        assert_eq!(erie[0].place().id, "erie");
        assert_eq!(results(None, "erie_replay").len(), 5);
        assert_eq!(
            results(Some(Kind::Coastal), "usa").len(),
            results(Some(Kind::Coastal), "United States").len()
        );
        let cargo = |s| results(Some(Kind::OceanCargo), s);
        for (query, access) in [
            ("live", Source::Feed),
            ("archive", Source::Archive),
            ("local", Source::Local),
        ] {
            let expected = INDEX.iter().filter(|e| e.choice.source() == access).count();
            let matches = results(None, query);
            assert_eq!(matches.len(), expected);
            assert!(matches.iter().all(|c| c.source() == access));
        }
        assert_eq!(cargo("live").len(), 8);
        assert_eq!(cargo("archive").len(), 32);
        assert_eq!(cargo("live norway").len(), 3);
        assert!(cargo("archive norway").is_empty());
    }

    #[test]
    fn shipping_outranks_credits_and_never_matches_a_township_suffix() {
        let hits = results(None, "ship");
        assert!(
            hits[0]
                .kind
                .collections()
                .contains(&crate::catalog::Collection::Shipping)
        );
        assert!(hits.iter().all(|hit| hit.kind != Kind::Groundwater));
        assert!(!results(Some(Kind::Groundwater), "township").is_empty());
        assert!(!results(Some(Kind::Groundwater), "087324601").is_empty());
    }

    #[test]
    fn one_shared_place_can_be_found_by_both_topic_paths() {
        for tag in ["ocean", "logistics", "shipping", "nautical"] {
            assert!(
                results(None, &format!("bergen {tag} live"))
                    .iter()
                    .any(|c| c.kind == Kind::HarborClockwork),
                "{tag}"
            );
        }
        for label in super::super::FILTERS {
            assert!(!results(None, label).is_empty(), "{label}");
        }
        assert_eq!(results(None, "ports rotterdam")[0].kind, Kind::PortFlow);
        assert_eq!(results(None, "energy dk1")[0].kind, Kind::GridPulse);
        assert_eq!(results(None, "DEZ0087")[0].place().name, "Ascheffel");
        assert!(
            results(None, "")
                .iter()
                .take(30)
                .all(|row| row.kind != Kind::GammaLab
                    || !crate::providers::gamma::single_site(row.index))
        );
    }

    #[test]
    fn names_are_searchable_with_or_without_accents_and_punctuation() {
        for (display, query) in [
            ("Montréal", "montreal"),
            ("Nazaré", "nazare"),
            ("Øresund", "oresund"),
            ("Müritz", "muritz"),
            ("JyväsKYLÄ", "jyvaskyla"),
            ("Trois-Rivières", "trois rivieres"),
        ] {
            assert_eq!(fold(display), query);
        }
    }

    #[test]
    fn matches_terms_across_name_region_station_and_channel() {
        assert_eq!(results(None, "01646500")[0].kind, Kind::RiverGauge);
        assert_eq!(
            results(None, "little falls maryland")[0].place().id,
            "01646500"
        );
        assert_eq!(
            results(Some(Kind::SuperiorIce), "huron")[0].place().id,
            "huron"
        );
        assert!(
            results(None, "erie")
                .iter()
                .any(|c| c.kind == Kind::ErieReplay)
        );
        assert!(results(Some(Kind::WaveWatch), "01646500").is_empty());
        assert!(results(None, "gryphon lake that does not exist").is_empty());
    }
}
