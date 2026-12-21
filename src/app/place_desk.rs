//! A desk can repeat the same instrument at different sites. Collect
//! selections by stable reference and instantiate widgets only on save.
use super::*;
use crate::{
    config::{MAX_DASHBOARD_WIDGETS, MAX_SAVED_DESKS},
    places,
};

impl App {
    pub(super) fn handle_place_key(&mut self, key: KeyEvent) -> bool {
        self.view.notice.clear();
        if key.modifiers.contains(event::KeyModifiers::CONTROL) {
            if key.code == KeyCode::Char('u') {
                self.clear_place_text();
            }
            return false;
        }
        self.search_key(key.code)
    }

    pub(super) fn clear_place_text(&mut self) {
        if let Screen::Places {
            query,
            cursor,
            draft,
            ..
        } = &mut self.view.screen
        {
            if let Some(name) = &mut draft.name {
                name.clear();
            } else {
                query.clear();
                *cursor = 0;
            }
            self.view.notice.clear();
            self.clear_targets();
        }
    }

    pub(super) fn mark_place(&mut self) {
        let Screen::Places {
            channel,
            query,
            near,
            cursor,
            draft,
            ..
        } = &mut self.view.screen
        else {
            return;
        };
        let rows = places::ordered(*channel, query, near.as_deref());
        let Some(&choice) = rows.get(*cursor) else {
            return;
        };
        self.view.notice.clear();
        if let Some(i) = draft.marks.iter().position(|&c| c == choice) {
            draft.marks.remove(i);
        } else if self.view.config.is_channel_disabled(choice.kind) {
            self.view.notice = "Enable this channel before adding it to a desk".into();
        } else if draft.marks.len() >= MAX_DASHBOARD_WIDGETS {
            self.view.notice = format!("A desk holds up to {MAX_DASHBOARD_WIDGETS} instruments");
        } else {
            draft.marks.push(choice);
        }
        self.clear_targets();
    }

    pub(super) fn review_places(&mut self) {
        let Screen::Places { draft, .. } = &mut self.view.screen else {
            return;
        };
        if draft.name.is_some() {
            self.save_place_desk();
        } else if self.view.config.saved_desk_count() >= MAX_SAVED_DESKS {
            self.view.notice = format!("Maximum of {MAX_SAVED_DESKS} desks reached");
        } else if let Some(first) = draft.marks.first() {
            let stem: String = first.place().name.chars().take(72).collect();
            draft.name = Some(format!("{stem} desk"));
            draft.cursor = 0;
            self.view.notice.clear();
            self.clear_targets();
        }
    }

    pub(super) fn remove_place(&mut self) {
        if let Screen::Places { draft, .. } = &mut self.view.screen
            && draft.name.is_some()
            && draft.cursor < draft.marks.len()
        {
            draft.marks.remove(draft.cursor);
            if draft.marks.is_empty() {
                draft.name = None;
            }
            draft.cursor = draft.cursor.min(draft.marks.len().saturating_sub(1));
            self.view.notice.clear();
            self.clear_targets();
        }
    }

    // The same path handles wheel and keyboard navigation during review.
    pub(super) fn review_place_key(&mut self, code: KeyCode) -> bool {
        let Screen::Places { draft, .. } = &mut self.view.screen else {
            return false;
        };
        let Some(name) = &mut draft.name else {
            return false;
        };
        self.view.notice.clear();
        match code {
            KeyCode::Esc => self.close_places(),
            KeyCode::Enter => self.save_place_desk(),
            KeyCode::Delete | KeyCode::F(3) => self.remove_place(),
            KeyCode::Up => draft.cursor = draft.cursor.saturating_sub(1),
            KeyCode::Down => {
                draft.cursor = (draft.cursor + 1).min(draft.marks.len().saturating_sub(1))
            }
            KeyCode::Backspace => {
                name.pop();
            }
            KeyCode::Char(c) if !c.is_control() && name.chars().count() < 80 => name.push(c),
            _ => {}
        }
        true
    }

    fn save_place_desk(&mut self) {
        let Screen::Places { draft, .. } = &self.view.screen else {
            return;
        };
        if draft.name.as_deref().is_none_or(|s| s.trim().is_empty()) {
            self.view.notice = "Choose a desk name".into();
            return;
        }
        let mut candidate = self.view.config.clone();
        let index = candidate.dashboards.len();
        candidate.dashboards.push(draft.desk(&candidate));
        if self.save_candidate(candidate) {
            self.return_screen();
            self.open_desk(index, true);
            self.rotation_elapsed = Duration::ZERO;
        }
    }
}
