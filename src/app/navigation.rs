use super::*;
use crate::{
    catalog::Match,
    config::Dashboard,
    workspace::{DirectoryPage, LibraryScope, Row, Visit, Wall},
};

impl App {
    fn capture_wall(&self) -> Visit {
        let view = &self.view;
        let desk = &view.config.dashboards[view.dashboard];
        let id = |i: usize| desk.widgets.get(i).map(|w| w.id.clone());
        Visit {
            wall: view.ops.workspace.wall,
            directory: view.ops.workspace.directory,
            layout: view.ops.workspace.layout,
            dashboard: desk.id.clone(),
            selected: view.widget().id.clone(),
            hero: view.nav.hero.and_then(id),
            pins: view.nav.pins.map(|p| p.and_then(id)),
            focus: view.nav.focus,
            fullscreen: matches!(view.screen, Screen::Fullscreen),
        }
    }

    pub(super) fn previous_wall(&mut self) {
        while let Some(visit) = self.view.ops.workspace.history.pop_back() {
            let Some(index) = self
                .view
                .config
                .dashboards
                .iter()
                .position(|d| d.id == visit.dashboard)
            else {
                continue;
            };
            self.restore_wall(index, visit);
            return;
        }
        self.view.notice = "No previous wall  ·  H Home  / Library".into();
    }

    fn restore_wall(&mut self, index: usize, visit: Visit) {
        let changed = self.view.dashboard != index;
        self.view.dashboard = index;
        let desk = &self.view.config.dashboards[index];
        let find = |id: &String| desk.widgets.iter().position(|w| w.id == *id);
        self.view.selected = find(&visit.selected).unwrap_or(0);
        self.view.nav = DeskNav {
            focus: visit.focus,
            fullscreen_from: visit.focus,
            screen_area: self.screen_area,
            hero: visit.hero.as_ref().and_then(find),
            pins: visit.pins.each_ref().map(|v| v.as_ref().and_then(find)),
            ..Default::default()
        };
        self.view.ops.workspace.wall = visit.wall;
        self.view.ops.workspace.directory = visit.directory;
        self.view.ops.workspace.layout = visit.layout;
        self.finish_wall_change(changed, true);
        if visit.fullscreen && !self.view.wall_indices().is_empty() {
            self.view.screen = Screen::Fullscreen;
            self.sync_active_feeds();
        }
    }

    pub(super) fn open_desk(&mut self, index: usize, animate: bool) {
        if index < self.view.config.dashboards.len() {
            self.activate(index, Wall::Desk, None, animate);
        }
    }

    /// A self-contained --config preset may consist entirely of custom desks.
    /// Browsing it is read-only. Materialize the library only on first open.
    pub(super) fn catalog_index(&mut self) -> usize {
        if let Some(index) = self.view.config.catalog_index() {
            return index;
        }
        let config = &mut self.view.config;
        let mut desk = Dashboard::catalog(config);
        let used: std::collections::HashSet<_> = config
            .dashboards
            .iter()
            .flat_map(|d| std::iter::once(&d.id).chain(d.widgets.iter().map(|w| &w.id)))
            .collect();
        for id in std::iter::once(&mut desk.id).chain(desk.widgets.iter_mut().map(|w| &mut w.id)) {
            if used.contains(id) {
                *id = crate::config::new_id();
            }
        }
        config.dashboards.push(desk);
        config.dashboards.len() - 1
    }

    pub(super) fn open_wall(&mut self, wall: Wall, kind: Option<Kind>) {
        let index = self.catalog_index();
        self.activate(index, wall, kind, true);
    }

    fn activate(&mut self, index: usize, wall: Wall, kind: Option<Kind>, animate: bool) {
        let changed = self.view.dashboard != index;
        let switching = changed || self.view.ops.workspace.wall != wall;
        if switching && animate {
            let visit = self.capture_wall();
            self.view.ops.workspace.remember(visit);
        }
        self.view.dashboard = index;
        let desk = &self.view.config.dashboards[index];
        let indices = wall.indices(&self.view.config, index);
        let selected = kind
            .and_then(|k| desk.index_of(k))
            .filter(|i| indices.contains(i))
            .or_else(|| indices.first().copied())
            .unwrap_or(0);
        let focus = if wall == Wall::Desk && desk.layout == DeskLayout::Cinema {
            FocusMode::Widget
        } else {
            FocusMode::Mainframe
        };
        self.view.selected = selected;
        self.view.secondary = selected;
        self.view.nav = DeskNav {
            focus,
            hero: Some(selected),
            screen_area: self.screen_area,
            ..DeskNav::default()
        };
        self.view.ops.workspace.wall = wall;
        self.view.ops.workspace.layout = (wall != Wall::Desk).then_some(DeskLayout::ControlDesk);
        self.view.ops.workspace.directory.page = match wall {
            Wall::Desk if desk.is_catalog() => DirectoryPage::Root,
            Wall::Desk => DirectoryPage::Desks,
            _ => DirectoryPage::Members,
        };
        self.sync_directory_cursor();
        self.finish_wall_change(changed, switching && animate);
    }

    fn finish_wall_change(&mut self, changed: bool, animate: bool) {
        self.view.screen = Screen::Dashboard;
        self.view.ops.workspace.overlay_bindings = None;
        self.view.notice.clear();
        self.rotation_elapsed = Duration::ZERO;
        self.clear_targets();
        if changed {
            self.configure_feeds();
        } else {
            self.view.normalize_selection();
            self.sync_active_feeds();
        }
        if animate {
            self.trigger_switch_fx();
        }
    }

    pub(super) fn clear_targets(&mut self) {
        self.hits.clear();
        self.mouse.reset();
        self.dirty = true;
    }

    pub(super) fn sync_directory_cursor(&mut self) {
        let wanted = match self.view.ops.workspace.directory.page {
            DirectoryPage::Members => Row::Member(self.view.selected),
            DirectoryPage::Desks => Row::Desk(self.view.dashboard),
            _ => return,
        };
        self.move_directory_to(wanted);
    }

    fn move_directory_to(&mut self, wanted: Row) {
        let rows = self.view.directory_rows();
        self.view.ops.workspace.directory.cursor =
            rows.iter().position(|&r| r == wanted).unwrap_or(0);
    }

    pub(super) fn focus_directory(&mut self) {
        self.view.nav.zone = DeskZone::Rail;
        self.view.nav.focus = FocusMode::Mainframe;
        self.view.ops.workspace.directory.hidden = false;
        self.view.nav.last_move = None;
        self.clear_targets();
    }

    pub(super) fn exit_directory(&mut self) {
        self.view.nav.zone = DeskZone::Pane(
            self.view
                .current_plan()
                .slot_for_widget(self.view.selected)
                .unwrap_or(0),
        );
        self.view.nav.last_move = None;
        self.clear_targets();
    }

    pub(super) fn toggle_directory(&mut self) {
        if matches!(self.view.screen, Screen::Fullscreen) {
            self.view.screen = Screen::Dashboard;
            self.focus_directory();
        } else if self.view.current_plan().rail.is_some() {
            self.view.ops.workspace.directory.hidden = true;
            self.exit_directory();
        } else if self.view.directory_focused() {
            self.exit_directory();
        } else {
            self.focus_directory();
        }
        self.view.normalize_selection();
    }

    pub(super) fn directory_step(&mut self, delta: isize) {
        let count = self.view.directory_rows().len();
        self.view.ops.workspace.directory.step(delta, count);
        self.focus_directory();
    }

    pub(super) fn directory_move(&mut self, dir: Dir) {
        match dir {
            Dir::Up => self.directory_step(-1),
            Dir::Down => self.directory_step(1),
            Dir::Left => self.directory_up(),
            Dir::Right => match self.current_row() {
                Some(Row::Topic(_) | Row::Desks) => self.open_row(),
                _ => self.exit_directory(),
            },
        }
    }

    fn directory_page(&mut self, page: DirectoryPage, cursor: usize) {
        self.view.ops.workspace.directory.page = page;
        self.view.ops.workspace.directory.cursor = cursor;
        self.focus_directory();
    }

    fn directory_up(&mut self) {
        use DirectoryPage::*;
        let prev = self.view.ops.workspace.directory.page;
        let wall = self.view.ops.workspace.wall;
        if prev == Root {
            self.exit_directory();
        } else if prev == Members
            && let Some(t) = wall.topic()
        {
            self.directory_page(Topic(t), 1);
            self.move_directory_to(match wall {
                Wall::Collection(_, g) => Row::Group(t, g),
                Wall::Topic(_) => Row::TopicAll(t),
                _ => Row::Overview(t),
            });
        } else {
            self.directory_page(Root, 0);
            self.move_directory_to(match (prev, wall) {
                (Topic(t), _) => Row::Topic(t),
                (Desks, _) => Row::Desks,
                (_, Wall::Favorites) => Row::Favorites,
                (_, Wall::All) => Row::All,
                _ => Row::Home,
            });
        }
    }

    pub(super) fn current_row(&self) -> Option<Row> {
        self.view
            .directory_rows()
            .get(self.view.ops.workspace.directory.cursor)
            .copied()
    }

    pub(super) fn open_row(&mut self) {
        let Some(row) = self.current_row() else {
            return;
        };
        match row {
            Row::Up => self.directory_up(),
            Row::Library => self.open_library(),
            Row::Home => self.open_wall(Wall::Desk, None),
            Row::Favorites => self.open_wall(Wall::Favorites, None),
            Row::All => self.open_wall(Wall::All, None),
            Row::Desks => self.directory_page(DirectoryPage::Desks, 0),
            Row::Desk(index) => self.open_desk(index, true),
            Row::Topic(t) => self.directory_page(DirectoryPage::Topic(t), 1),
            Row::Overview(t) => self.open_wall(Wall::Overview(t), None),
            Row::TopicAll(t) => self.open_wall(Wall::Topic(t), None),
            Row::Group(t, g) => self.open_wall(Wall::Collection(t, g), None),
            Row::AlsoIn(t, g) => {
                self.open_wall(Wall::Collection(t, g), Some(self.view.widget().kind))
            }
            Row::Member(i) => {
                self.exit_directory();
                self.set_desk_hero(i);
                self.sync_directory_cursor();
            }
        }
    }

    fn library_scope(&mut self, scope: LibraryScope) {
        if let Screen::Library { cursor, .. } = &mut self.view.screen {
            *cursor = 0;
            self.view.ops.workspace.library = scope;
            self.view.notice.clear();
            self.clear_targets();
        }
    }

    pub(super) fn library_key(&mut self, code: KeyCode) -> bool {
        self.view.notice.clear();
        let current = self.view.ops.workspace.library;
        match code {
            KeyCode::Tab | KeyCode::BackTab => self.open_places(),
            KeyCode::Left => self.library_scope(current.step(-1)),
            KeyCode::Right => self.library_scope(current.step(1)),
            KeyCode::Char('*') => self.favorite(),
            _ => return false,
        }
        true
    }

    pub(super) fn open_library(&mut self) {
        self.view.ops.workspace.library = LibraryScope::Explore;
        self.open_overlay(Screen::Library {
            query: String::new(),
            cursor: 0,
        });
    }

    pub(super) fn open_match(&mut self, item: Match, query: &str) {
        if item
            .kinds()
            .iter()
            .all(|&k| self.view.config.is_channel_disabled(k))
        {
            self.open_channel_settings(Some(item.kinds()[0]));
            return;
        }
        let (topic, group) = item.path(query, self.view.ops.workspace.wall.topic());
        let selected = if let Match::Channel(kind) = item {
            Some(kind)
        } else {
            None
        };
        if matches!(self.view.screen, Screen::Library { .. }) {
            self.return_screen();
        }
        let wall = group.map_or(Wall::Overview(topic), |g| Wall::Collection(topic, g));
        self.open_wall(wall, selected);
    }

    pub(super) fn library_current(&self) -> Option<Match> {
        let Screen::Library { query, cursor } = &self.view.screen else {
            return None;
        };
        self.view
            .ops
            .workspace
            .library
            .items(&self.view.config, query)
            .get(*cursor)
            .copied()
    }

    pub(super) fn favorite(&mut self) {
        let kind = if matches!(self.view.screen, Screen::Library { .. }) {
            let Some(Match::Channel(kind)) = self.library_current() else {
                self.view.notice = "Choose an instrument to favorite".into();
                return;
            };
            kind
        } else if self.view.directory_focused() {
            let Some(Row::Member(i)) = self.current_row() else {
                return;
            };
            self.view.widgets()[i].kind
        } else if self.view.wall_indices().is_empty() {
            self.open_library();
            return;
        } else {
            self.view.widget().kind
        };
        let mut candidate = self.view.config.clone();
        let stars = &mut candidate.favorites;
        if let Some(index) = stars.iter().position(|&k| k == kind) {
            stars.remove(index);
        } else {
            stars.push(kind);
        }
        if self.save_candidate(candidate) {
            self.refresh_favorites();
        }
    }

    fn refresh_favorites(&mut self) {
        if let Screen::Library { query, cursor } = &mut self.view.screen {
            let count = self
                .view
                .ops
                .workspace
                .library
                .items(&self.view.config, query)
                .len();
            *cursor = (*cursor).min(count.saturating_sub(1));
        }
        if self.view.ops.workspace.wall == Wall::Favorites {
            self.view.normalize_selection();
            self.sync_directory_cursor();
            if self.view.wall_indices().is_empty() {
                self.return_fullscreen = false;
                self.view.nav.focus = FocusMode::Mainframe;
                if matches!(self.view.screen, Screen::Fullscreen) {
                    self.view.screen = Screen::Dashboard;
                }
            }
            self.sync_active_feeds();
        }
        self.clear_targets();
    }

    pub(super) fn prompt_for_desk(&mut self) {
        if self.view.wall_indices().is_empty() {
            self.view.notice = "This wall has no enabled channels".into();
            return;
        }
        if self.view.config.saved_desk_count() >= crate::config::MAX_SAVED_DESKS {
            self.view.notice = "Maximum of 99 desks reached".into();
            return;
        }
        let title = self.view.wall_label();
        let stem = title.rsplit(" / ").next().unwrap_or(&title);
        let name = format!("{} desk", stem.chars().take(72).collect::<String>());
        self.open_overlay(Screen::SaveDesk { name });
    }

    pub(super) fn save_desk_key(&mut self, key: KeyEvent) {
        let Screen::SaveDesk { name } = &mut self.view.screen else {
            return;
        };
        match key.code {
            KeyCode::Esc => self.return_screen(),
            KeyCode::Backspace => {
                name.pop();
            }
            KeyCode::Char('u') if key.modifiers.contains(event::KeyModifiers::CONTROL) => {
                name.clear()
            }
            KeyCode::Char(c) if !c.is_control() && name.chars().count() < 80 => name.push(c),
            KeyCode::Enter if !name.trim().is_empty() => {
                let name = name.trim().to_owned();
                self.save_desk(name);
            }
            _ => {}
        }
    }

    fn save_desk(&mut self, name: String) {
        let mut slots = self.view.wall_indices();
        // Keep the visible page in its current order, including any channel
        // promoted to the large pane. Other pages follow the directory.
        let plan = self.view.current_plan();
        for (slot, pane) in slots
            .iter_mut()
            .skip(plan.page_start)
            .zip(plan.panes_slice().iter().flatten())
        {
            *slot = pane.index;
        }
        if slots.len() > crate::config::MAX_DASHBOARD_WIDGETS {
            self.view.notice = "Choose a smaller collection to save as a desk".into();
            return;
        }
        let selected = slots
            .iter()
            .position(|&i| i == self.view.selected)
            .unwrap_or(0);
        let mut candidate = self.view.config.clone();
        let mut desk = candidate.dashboards[self.view.dashboard].from_slots(name, &slots);
        desk.layout = self.view.layout();
        let index = candidate.dashboards.len();
        candidate.dashboards.push(desk);
        if self.save_candidate(candidate) {
            self.return_screen();
            self.open_desk(index, true);
            self.select_channel_preserving_depth(selected);
            self.open_picker();
        }
    }

    pub(super) fn replace_home_channel(&mut self, kind: Kind) {
        let mut candidate = self.view.config.clone();
        candidate.set_channel_disabled(kind, false);
        let desk = &mut candidate.dashboards[self.view.dashboard];
        let Some(slot) = desk.home.iter().position(|&k| k == self.view.widget().kind) else {
            return;
        };
        let was_disabled = self.view.config.is_channel_disabled(kind);
        let Some(index) = desk.index_of(kind) else {
            return;
        };
        desk.replace_home(slot, kind);
        if self.save_candidate(candidate) {
            self.return_screen();
            self.swap_nav_refs(self.view.selected, index);
            self.view.selected = index;
            self.view.normalize_selection();
            if was_disabled {
                self.configure_feeds();
            } else {
                self.sync_active_feeds();
            }
        }
    }

    pub(super) fn reorder_home(&mut self, a: usize, b: usize) {
        let mut candidate = self.view.config.clone();
        let desk = &mut candidate.dashboards[self.view.dashboard];
        let find = |i: usize| desk.home.iter().position(|&k| k == desk.widgets[i].kind);
        if let (Some(first), Some(second)) = (find(a), find(b)) {
            desk.home.swap(first, second);
            if self.save_candidate(candidate) {
                self.swap_nav_refs(a, b);
                self.view.normalize_selection();
                self.clear_targets();
            }
        }
    }
}

impl App {
    pub(super) fn overlay_mouse(&mut self, event: MouseEvent) {
        let search = matches!(
            self.view.screen,
            Screen::Library { .. }
                | Screen::Places { .. }
                | Screen::Picker { .. }
                | Screen::Commands { .. }
        );
        if !search && !matches!(self.view.screen, Screen::SaveDesk { .. }) {
            return;
        }
        self.dirty = true;
        match event.kind {
            MouseEventKind::ScrollUp if search => {
                self.search_key(KeyCode::Up);
            }
            MouseEventKind::ScrollDown if search => {
                self.search_key(KeyCode::Down);
            }
            _ => {
                let now = self.started.elapsed().as_millis() as u64;
                if let MouseAction::Navigate(target) = self.mouse.handle(event, &self.hits, now) {
                    self.navigate(target, event.column, event.row);
                }
            }
        }
    }

    pub(super) fn navigate(&mut self, target: crate::layout::Navigation, col: u16, row: u16) {
        use crate::layout::Navigation::*;
        match target {
            Shortcut(code) => {
                self.handle_desk_key(KeyEvent::new(code, event::KeyModifiers::NONE));
            }
            Scope(scope) => self.library_scope(scope),
            Places => self.open_places(),
            Nearby => self.toggle_nearby(),
            MarkPlace => self.mark_place(),
            RemovePlace => self.remove_place(),
            ClearQuery => self.clear_place_text(),
            PlaceScope(all) => self.place_scope(all),
            PlaceFilter(label) => self.filter_places(label),
            PlaceMap(area) => {
                if let Some(i) =
                    crate::ui::place_browser::map_pick(&self.view.screen, area, col, row)
                {
                    self.navigate(Result(i), col, row);
                }
            }
            Close if matches!(self.view.screen, Screen::Places { .. }) => self.close_places(),
            Directory => self.toggle_directory(),
            Home => self.open_wall(Wall::Desk, None),
            Previous => self.previous_wall(),
            Library => self.open_library(),
            Star => self.favorite(),
            Settings => self.open_settings(true),
            Replace => self.open_picker(),
            Engage => self.engage(),
            Page(delta) => self.page(isize::from(delta)),
            Close
                if self.view.directory_focused()
                    && matches!(self.view.screen, Screen::Dashboard) =>
            {
                self.exit_directory()
            }
            Close => self.return_screen(),
            Result(i) => match &mut self.view.screen {
                Screen::Places { draft, .. } if draft.name.is_some() => {
                    draft.cursor = i.min(draft.marks.len().saturating_sub(1));
                    self.clear_targets();
                }
                Screen::Library { cursor, .. }
                | Screen::Places { cursor, .. }
                | Screen::Picker { cursor, .. }
                | Screen::Commands { cursor, .. } => {
                    *cursor = i;
                    self.view.notice.clear();
                    self.hits.clear();
                }
                _ => {}
            },
            Open if matches!(self.view.screen, Screen::SaveDesk { .. }) => {
                self.save_desk_key(KeyEvent::new(KeyCode::Enter, event::KeyModifiers::NONE))
            }
            Open => {
                self.accept_search();
            }
        }
    }
}
