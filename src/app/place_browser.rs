//! Places are widget settings. Browsing them never registers new feeds or
//! edits a saved desk. Opening one commits a single widget change.
use super::*;
use crate::{
    catalog::Match,
    places::{self, Choice},
};

impl App {
    pub(super) fn open_places(&mut self) {
        let library = match &self.view.screen {
            Screen::Library { query, cursor } => Some((query.clone(), *cursor)),
            _ => None,
        };
        let widget = self.view.widget();
        let channel = (library.is_none()
            && self.screen_tracks()
            && !self.view.directory_focused()
            && !places::list(widget.kind).is_empty())
        .then_some(widget.kind);
        let current =
            channel.and_then(|_| places::active(widget, self.view.tracking.get(&widget.id)));
        let query = library.as_ref().map(|(q, _)| q.clone()).unwrap_or_default();
        let cursor = if let Some((_, cursor)) = &library
            && self.library_current().is_none()
        {
            *cursor
        } else {
            current.map_or(0, |c| c.index)
        };
        self.view.notice.clear();
        self.open_overlay(Screen::Places {
            channel,
            query,
            cursor,
            library,
            near: None,
            draft: Default::default(),
        });
    }

    pub(super) fn close_places(&mut self) {
        if let Screen::Places { draft, .. } = &mut self.view.screen
            && draft.clear()
        {
            self.view.notice.clear();
            self.clear_targets();
            return;
        }
        if let Screen::Places { library, .. } = &mut self.view.screen
            && let Some((query, cursor)) = library.take()
        {
            self.view.notice.clear();
            self.open_overlay(Screen::Library { query, cursor });
        } else {
            self.return_screen();
        }
    }

    pub(super) fn toggle_nearby(&mut self) {
        let Screen::Places {
            channel,
            query,
            cursor,
            near,
            ..
        } = &mut self.view.screen
        else {
            return;
        };
        if let Some(old) = near.take() {
            *channel = old.channel;
            *cursor = old.cursor;
            *query = old.query;
        } else {
            let Some(&anchor) = places::results(*channel, query).get(*cursor) else {
                return;
            };
            if anchor.place().coordinates.is_none() {
                self.view.notice = "This group has no single reference point".into();
                return;
            }
            *near = Some(Box::new(places::Nearby {
                anchor,
                channel: channel.take(),
                query: std::mem::take(query),
                cursor: std::mem::take(cursor),
            }));
        }
        self.view.notice.clear();
        self.clear_targets();
    }

    pub(super) fn filter_places(&mut self, label: &str) {
        let Screen::Places { query, cursor, .. } = &mut self.view.screen else {
            return;
        };
        if let Some(next) = places::toggle_term(query, label) {
            *cursor = 0;
            *query = next;
            self.view.notice.clear();
            self.clear_targets();
        } else {
            self.view.notice = "Shorten the search to add a filter".into();
        }
    }

    pub(super) fn place_scope(&mut self, all: bool) {
        let Screen::Places {
            channel,
            query,
            cursor,
            near,
            ..
        } = &mut self.view.screen
        else {
            return;
        };
        let selected = places::ordered(*channel, query, near.as_deref())
            .get(*cursor)
            .copied();
        *channel = if all {
            None
        } else {
            selected.map(|c| c.kind).or(*channel)
        };
        *cursor = places::ordered(*channel, query, near.as_deref())
            .iter()
            .position(|c| Some(*c) == selected)
            .unwrap_or_default();
        self.view.notice.clear();
        self.clear_targets();
    }

    pub(super) fn place_key(&mut self, code: KeyCode) -> bool {
        let Screen::Places { channel, .. } = self.view.screen else {
            return false;
        };
        match code {
            KeyCode::Esc => self.close_places(),
            KeyCode::F(2) => self.toggle_nearby(),
            KeyCode::F(3) => self.mark_place(),
            KeyCode::Tab | KeyCode::BackTab => self.place_scope(channel.is_some()),
            KeyCode::Left => self.place_scope(false),
            KeyCode::Right => self.place_scope(true),
            _ => return false,
        }
        true
    }

    pub(super) fn accept_place(&mut self) {
        let Screen::Places {
            channel,
            query,
            cursor,
            library,
            near,
            draft,
        } = &self.view.screen
        else {
            return;
        };
        if !draft.marks.is_empty() {
            self.review_places();
            return;
        }
        let Some(choice) = places::ordered(*channel, query, near.as_deref())
            .get(*cursor)
            .copied()
        else {
            return;
        };
        if self.view.config.is_channel_disabled(choice.kind) {
            self.open_channel_settings(Some(choice.kind));
            return;
        }
        // An explicit choice from a slot applies only to that instance,
        // even if a saved desk contains several copies of this channel.
        let here = library.is_none()
            && self.view.wall_indices().contains(&self.view.selected)
            && choice.kind == self.view.widget().kind;
        let query = query.clone();
        let before = self.view.config.dashboards.len();
        let (dashboard, slot) = if here {
            (self.view.dashboard, self.view.selected)
        } else {
            let dashboard = self.catalog_index();
            let Some(slot) = self.view.config.dashboards[dashboard].index_of(choice.kind) else {
                return;
            };
            (dashboard, slot)
        };
        if !self.save_place(dashboard, slot, choice) {
            self.view.config.dashboards.truncate(before);
            return;
        }
        self.return_screen();
        if !here {
            self.open_match(Match::Channel(choice.kind), &query);
        }
        self.rotation_elapsed = Duration::ZERO;
    }

    fn save_place(&mut self, dashboard: usize, slot: usize, choice: Choice) -> bool {
        let mut candidate = self.view.config.clone();
        let widget = &mut candidate.dashboards[dashboard].widgets[slot];
        let id = widget.id.clone();
        choice.apply(widget);
        let old = &self.view.config.dashboards[dashboard].widgets[slot];
        let changed = places::saved_id(widget) != places::saved_id(old);
        if !changed && places::active(old, self.view.tracking.get(&id)) == Some(choice) {
            return true;
        }
        if changed && !self.save_candidate(candidate) {
            return false;
        }
        let mut tracking = choice.tracking();
        if let Some(previous) = self.view.tracking.get(&id) {
            tracking.observatory = previous.observatory.retarget(choice.index, self.view.tick);
        }
        self.view.clear_widget_state(&id);
        self.view.tracking.insert(id.clone(), tracking);
        self.view.ops.focus = None;
        self.view.notice.clear();
        // An instrument can move without changing TOML. Applying its saved
        // starting place again still retires the old view's replay state.
        if choice.kind.source_key().is_some() {
            self.dvr.forget_widget(&id);
            self.dvr.return_live();
            self.sync_dvr_view();
            if dashboard == self.view.dashboard {
                self.configure_feeds();
            }
        }
        true
    }
}
