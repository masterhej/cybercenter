use crate::keymap::Dir;
use ratatui::layout::Rect;

#[derive(
    Clone, Copy, Debug, Default, Eq, PartialEq, Hash, serde::Serialize, serde::Deserialize,
)]
#[serde(rename_all = "snake_case")]
pub enum DeskLayout {
    #[default]
    ControlDesk,
    CommandGrid,
    DualScope,
    Cinema,
}

impl DeskLayout {
    pub fn next(self) -> Self {
        match self {
            Self::ControlDesk => Self::CommandGrid,
            Self::CommandGrid => Self::DualScope,
            Self::DualScope => Self::Cinema,
            Self::Cinema => Self::ControlDesk,
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Self::ControlDesk => "Control Desk",
            Self::CommandGrid => "Command Grid",
            Self::DualScope => "Dual Scope",
            Self::Cinema => "Cinema",
        }
    }

    pub fn short(self) -> &'static str {
        match self {
            Self::ControlDesk => "DESK",
            Self::CommandGrid => "GRID",
            Self::DualScope => "DUAL",
            Self::Cinema => "CINE",
        }
    }
}

/// Which spatial element carries the highlight cursor in Mainframe mode.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Hash)]
pub enum DeskZone {
    Rail,
    Pane(usize),
}

impl Default for DeskZone {
    fn default() -> Self {
        Self::Pane(0)
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct PaneSlot {
    pub index: usize,
    pub rect: Rect,
    pub primary: bool,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Hash)]
pub enum Navigation {
    Shortcut(crossterm::event::KeyCode),
    Scope(crate::workspace::LibraryScope),
    Places,
    PlaceScope(bool),
    PlaceFilter(&'static str),
    PlaceMap(Rect),
    Nearby,
    MarkPlace,
    RemovePlace,
    ClearQuery,
    Directory,
    Home,
    Previous,
    Library,
    Star,
    Close,
    Result(usize),
    Open,
    Page(i8),
    Settings,
    Replace,
    Engage,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Hash)]
pub enum HitTarget {
    Navigate(Navigation),
    Pane(usize),
    RailSlot(usize),
    LayoutPill,
    ThemePill,
    ScopeTab(u8),
    TelemetryTab(u8),
    PlasmaTab(u8),
    StarfieldTab(u8),
    MatrixTab(u8),
    AirProjTab(u8),
    OpsecTab(u8),
    OpsecStrike,
    GlobalThreatTab(u8),
    SeismicTab(u8),
    RadarTab(u8),
    RadarProjTab(u8),
    FlightSearch,
    ToggleTour,
    SelectTrackItem(u16),
    ForecastHour(u16),
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct HitRegion {
    pub rect: Rect,
    pub target: HitTarget,
}

#[derive(Clone, Debug)]
pub struct HitMap {
    pub regions: [Option<HitRegion>; 256],
    pub focused_inner: Option<Rect>,
}

impl Default for HitMap {
    fn default() -> Self {
        Self {
            regions: [None; 256],
            focused_inner: None,
        }
    }
}

impl HitMap {
    pub fn clear(&mut self) {
        self.regions = [None; 256];
        self.focused_inner = None;
    }

    pub fn push(&mut self, rect: Rect, target: HitTarget) -> bool {
        let Some(slot) = self.regions.iter_mut().find(|region| region.is_none()) else {
            return false;
        };
        *slot = Some(HitRegion { rect, target });
        true
    }

    pub fn hit_test(&self, col: u16, row: u16) -> Option<HitTarget> {
        self.regions
            .iter()
            .rev()
            .flatten()
            .find(|region| contains(region.rect, col, row))
            .map(|region| region.target)
    }

    pub fn len(&self) -> usize {
        self.regions.iter().flatten().count()
    }

    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct LayoutPlan {
    pub mode: DeskLayout,
    pub rail: Option<Rect>,
    pub panes: [Option<PaneSlot>; 6],
    pub pane_count: usize,
    pub page_size: usize,
    pub page_start: usize,
    pub page_len: usize,
}

impl LayoutPlan {
    pub fn panes_slice(&self) -> &[Option<PaneSlot>] {
        let end = self.pane_count.min(self.panes.len());
        &self.panes[..end]
    }

    pub fn slot_for_widget(&self, widget_index: usize) -> Option<usize> {
        self.panes_slice()
            .iter()
            .enumerate()
            .find_map(|(slot, p)| p.filter(|s| s.index == widget_index).map(|_| slot))
    }
}

/// The top bar, two footer rows and pane frame must leave at least four
/// instrument rows. Adding chrome earlier makes plots disappear on resize.
pub(crate) fn has_chrome(area: Rect) -> bool {
    area.width >= 20 && area.height >= 9
}

/// Pure desk body geometry given full terminal `area` and top-bar `header_height`.
pub fn body_rect(area: Rect, header_height: u16) -> Rect {
    if !has_chrome(area) {
        return area;
    }
    let pad = u16::from(area.width >= 64);
    Rect::new(
        area.x + pad,
        area.y + header_height,
        area.width.saturating_sub(pad * 2),
        area.height.saturating_sub(header_height + 2),
    )
}

/// The directory has its own scroll position. It never determines how many
/// instruments are in a page.
pub const DIRECTORY_WIDTH: u16 = 25;

pub fn can_dock(mode: DeskLayout, body: Rect) -> bool {
    mode == DeskLayout::ControlDesk && body.width >= DIRECTORY_WIDTH + 1 + 76 && body.height >= 15
}

#[derive(Clone, Copy)]
pub struct Geometry {
    mode: DeskLayout,
    rail: Option<Rect>,
    stage: Rect,
    pub page_size: usize,
    minimum: (u16, u16),
}

impl Geometry {
    pub fn new(
        mode: DeskLayout,
        body: Rect,
        capacity: usize,
        hide_rail: bool,
        compact: (u16, u16),
    ) -> Self {
        let mut stage = body;
        let rail = if !hide_rail && capacity > 1 && can_dock(mode, body) {
            stage.x += DIRECTORY_WIDTH + 1;
            stage.width -= DIRECTORY_WIDTH + 1;
            Some(Rect {
                width: DIRECTORY_WIDTH,
                ..body
            })
        } else {
            None
        };
        let minimum = (compact.0 + 2, compact.1 + 2);
        let page_size = if capacity <= 1 {
            1
        } else {
            page_capacity(mode, stage, minimum)
        };
        Self {
            mode,
            stage,
            rail,
            page_size,
            minimum,
        }
    }

    pub fn page<'a>(&self, enabled: &'a [usize], anchor: usize) -> (usize, &'a [usize]) {
        let pos = enabled.iter().position(|&i| i == anchor).unwrap_or(0);
        let start = (pos / self.page_size) * self.page_size;
        (
            start,
            &enabled[start..(start + self.page_size).min(enabled.len())],
        )
    }

    pub fn solve(
        &self,
        enabled: &[usize],
        selected: usize,
        hero: usize,
        pins: [Option<usize>; 5],
        graphics: Option<(u16, u16)>,
    ) -> LayoutPlan {
        let anchor = if self.mode == DeskLayout::ControlDesk {
            hero
        } else {
            selected
        };
        let (page_start, page) = self.page(enabled, anchor);
        let mut plan = LayoutPlan {
            mode: self.mode,
            rail: self.rail,
            page_start,
            page_size: self.page_size,
            page_len: page.len(),
            ..LayoutPlan::default()
        };
        if page.is_empty() {
            return plan;
        }
        if page.len() == 1 {
            add_pane_raw(&mut plan, page[0], self.stage, true);
            return plan;
        }
        match self.mode {
            DeskLayout::ControlDesk => {
                let hero = if page.contains(&hero) { hero } else { page[0] };
                let pins = sync_desk_pins(pins, page, hero);
                self.control_desk(&mut plan, hero, pins, graphics);
            }
            DeskLayout::CommandGrid => command_grid_anchored(&mut plan, self.stage, page, selected),
            DeskLayout::DualScope => dual_scope_anchored(&mut plan, self.stage, page, selected),
            DeskLayout::Cinema => unreachable!("Cinema has one instrument per page"),
        }
        plan
    }

    fn control_desk(
        &self,
        plan: &mut LayoutPlan,
        hero: usize,
        pins: [Option<usize>; 5],
        graphics: Option<(u16, u16)>,
    ) {
        let work = self.stage;
        let count = plan.page_len;
        if count == 2 && stack_pair(work, self.minimum) {
            let gap = u16::from(work.height > self.minimum.1 * 2);
            let (top, bottom) = split_vertical(work, (work.height - gap) / 2, gap);
            add_pane_raw(plan, hero, top, true);
            add_pane_raw(plan, pins[0].unwrap(), bottom, false);
        } else if count == 4 && !wants_large_hero(work, graphics, self.minimum) {
            for (i, index) in std::iter::once(hero)
                .chain(pins.into_iter().flatten())
                .enumerate()
            {
                add_pane_raw(
                    plan,
                    index,
                    grid_cell(work, i as u32 % 2, i as u32 / 2, 2, 2),
                    i == 0,
                );
            }
        } else {
            self.hero_and_companions(plan, hero, pins, graphics);
        }
    }

    fn hero_and_companions(
        &self,
        plan: &mut LayoutPlan,
        hero: usize,
        pins: [Option<usize>; 5],
        graphics: Option<(u16, u16)>,
    ) {
        let count = plan.page_len;
        let side_count = if count >= 5 { 2 } else { count - 1 };
        let (top, bottom) = if count >= 5 {
            let preferred = graphics.map_or(0, |(_, h)| h + 2);
            let height = ((u32::from(self.stage.height - 1) * 2).div_ceil(3) as u16)
                .max(preferred)
                .clamp(
                    self.minimum.1 * 2 + 1,
                    self.stage.height - self.minimum.1 - 1,
                );
            split_vertical(self.stage, height, 1)
        } else {
            (self.stage, Rect::default())
        };
        let side_w = ((u32::from(top.width) * 29 / 100) as u16).max(self.minimum.0);
        let hero_w = (top.width - 1 - side_w)
            .max(graphics.map_or(0, |(w, _)| w + 2))
            .min(top.width - 1 - self.minimum.0);
        let main = Rect {
            width: hero_w,
            ..top
        };
        let side = Rect {
            x: main.right() + 1,
            width: top.width - hero_w - 1,
            ..top
        };
        add_pane_raw(plan, hero, main, true);
        for (i, index) in pins.into_iter().flatten().enumerate() {
            let rect = if i < side_count {
                grid_cell(side, 0, i as u32, 1, side_count as u32)
            } else {
                grid_cell(bottom, (i - side_count) as u32, 0, (count - 3) as u32, 1)
            };
            add_pane_raw(plan, index, rect, false);
        }
    }
}

fn split_vertical(rect: Rect, height: u16, gap: u16) -> (Rect, Rect) {
    let top = Rect { height, ..rect };
    let bottom = Rect {
        y: top.bottom() + gap,
        height: rect.height - height - gap,
        ..rect
    };
    (top, bottom)
}

fn stack_pair(work: Rect, minimum: (u16, u16)) -> bool {
    work.width < 82 && work.height >= minimum.1 * 2
}

fn wants_large_hero(work: Rect, graphics: Option<(u16, u16)>, minimum: (u16, u16)) -> bool {
    graphics.is_some_and(|(w, h)| {
        work.width >= w + 3 + minimum.0
            && work.height >= (h + 2).max(minimum.1 * 3 + 2)
            && (work.width < 2 * w + 5 || work.height < 2 * h + 5)
    })
}

fn page_capacity(mode: DeskLayout, stage: Rect, minimum: (u16, u16)) -> usize {
    match mode {
        DeskLayout::ControlDesk => desk_capacity(stage, minimum),
        DeskLayout::CommandGrid => {
            let (cols, rows) = grid_shape(stage);
            (cols * rows) as usize
        }
        DeskLayout::DualScope if stage.width > 2 * minimum.0 => 2,
        _ => 1,
    }
}

fn desk_capacity(stage: Rect, (w, h): (u16, u16)) -> usize {
    match (stage.width, stage.height) {
        (width, height) if width >= (w * 3 + 2).max(82) && height >= h * 3 + 2 => 6,
        (width, height) if width >= 82 && height > h * 2 => 4,
        (width, height) if width > w * 2 && height >= h => 2,
        (width, height) if width >= w && height >= 2 * h => 2,
        _ => 1,
    }
}

pub fn page_size_for(mode: DeskLayout, body: Rect, capacity: usize, _enabled_len: usize) -> usize {
    Geometry::new(mode, body, capacity, false, (24, 8)).page_size
}

pub fn page_size(mode: DeskLayout, body: Rect, capacity: usize) -> usize {
    page_size_for(mode, body, capacity, usize::MAX)
}

pub fn default_desk_pins(page: &[usize], hero: usize) -> [Option<usize>; 5] {
    sync_desk_pins([None; 5], page, hero)
}

/// Keep valid pins, compacting holes when a short final page replaces a full page.
pub fn sync_desk_pins(pins: [Option<usize>; 5], page: &[usize], hero: usize) -> [Option<usize>; 5] {
    let mut out = [None; 5];
    let mut n = 0;
    for idx in pins.into_iter().flatten().chain(page.iter().copied()) {
        if idx != hero && page.contains(&idx) && !out.contains(&Some(idx)) {
            out[n] = Some(idx);
            n += 1;
            if n == out.len() {
                break;
            }
        }
    }
    out
}

pub fn solve_anchored(
    mode: DeskLayout,
    body: Rect,
    enabled: &[usize],
    selected: usize,
    desk_hero: usize,
    desk_pins: [Option<usize>; 5],
    capacity: usize,
) -> LayoutPlan {
    Geometry::new(mode, body, capacity, false, (24, 8))
        .solve(enabled, selected, desk_hero, desk_pins, None)
}

/// Legacy compatibility entry point for tests calling positional `solve(...)`.
pub fn solve(
    mode: DeskLayout,
    body: Rect,
    selected: usize,
    _secondary: usize,
    widget_count: usize,
    capacity: usize,
) -> LayoutPlan {
    let enabled: Vec<usize> = (0..widget_count).collect();
    let sel = if widget_count == 0 {
        0
    } else {
        selected % widget_count
    };
    let page_len = page_size_for(mode, body, capacity, enabled.len());
    let pins = default_desk_pins(&enabled[..widget_count.min(page_len)], sel);
    solve_anchored(mode, body, &enabled, sel, sel, pins, capacity)
}

/// Keep the same page and reading order at every aspect ratio. The
/// terminal cell is about twice as high as it is wide. Allow for the
/// outer border and two rows of text around a roughly 16:9 plot.
/// Score the most stretched tile, including a short final row.
fn grid_rows(body: Rect, count: u32) -> u32 {
    let fit = |rows: u32| {
        let cols = count.div_ceil(rows);
        let w = (u32::from(body.width) + 1) / cols;
        let h = (u32::from(body.height) + 1) / rows;
        if w < 29 || h < 8 {
            return u32::MAX;
        }
        let wide = (u32::from(body.width) + 1) / (count / rows);
        let target = (h - 5) * 32;
        let min = (w - 3) * 9;
        let max = (wide - 3) * 9;
        (min.abs_diff(target) * 100 / min.min(target))
            .max(max.abs_diff(target) * 100 / max.min(target))
    };
    (1..=count).min_by_key(|&rows| fit(rows)).unwrap_or(1)
}

fn command_grid_anchored(plan: &mut LayoutPlan, body: Rect, mut page: &[usize], selected: usize) {
    let rows = grid_rows(body, page.len() as u32);
    for r in 0..rows {
        let cols = (page.len() as u32).div_ceil(rows - r);
        let (row, rest) = page.split_at(cols as usize);
        for (c, &index) in row.iter().enumerate() {
            let rect = grid_cell(body, c as u32, r, cols, rows);
            add_pane_raw(plan, index, rect, index == selected);
        }
        page = rest;
    }
}

fn grid_shape(body: Rect) -> (u32, u32) {
    if body.width >= 100 && body.height >= 22 {
        (3, 2)
    } else if body.width >= 60 && body.height >= 16 {
        (2, 2)
    } else {
        (1, 1)
    }
}

fn grid_cell(body: Rect, col: u32, row: u32, cols: u32, rows: u32) -> Rect {
    let col_gap = u16::from(body.width as u32 >= cols * 4);
    let row_gap = u16::from(body.height as u32 >= rows * 4);
    let (x, width) = axis_slice(body.x, body.width, col, cols, col_gap);
    let (y, height) = axis_slice(body.y, body.height, row, rows, row_gap);
    Rect::new(x, y, width, height)
}

fn axis_slice(origin: u16, size: u16, index: u32, count: u32, gap: u16) -> (u16, u16) {
    let usable = u32::from(size.saturating_sub(gap.saturating_mul((count - 1) as u16)));
    let start_units = usable * index / count;
    let end_units = usable * (index + 1) / count;
    let shift = u32::from(gap) * index;
    let start = u32::from(origin) + start_units + shift;
    let end = u32::from(origin) + end_units + shift;
    (start as u16, end.saturating_sub(start) as u16)
}

fn dual_scope_anchored(plan: &mut LayoutPlan, body: Rect, page: &[usize], selected: usize) {
    if page.len() == 1 {
        add_pane_raw(plan, page[0], body, true);
        return;
    }
    let gap = u16::from(body.width >= 8);
    let usable = body.width.saturating_sub(gap);
    let left_w = usable / 2;
    let right_w = usable - left_w;
    add_pane_raw(
        plan,
        page[0],
        Rect::new(body.x, body.y, left_w, body.height),
        page[0] == selected,
    );
    add_pane_raw(
        plan,
        page[1],
        Rect::new(
            body.x.saturating_add(left_w).saturating_add(gap),
            body.y,
            right_w,
            body.height,
        ),
        page[1] == selected,
    );
}

fn add_pane_raw(plan: &mut LayoutPlan, index: usize, rect: Rect, primary: bool) {
    if plan.pane_count >= plan.panes.len() {
        return;
    }
    if plan
        .panes_slice()
        .iter()
        .flatten()
        .any(|pane| pane.index == index)
    {
        return;
    }
    plan.panes[plan.pane_count] = Some(PaneSlot {
        index,
        rect,
        primary,
    });
    plan.pane_count += 1;
}

type NeighborCandidate = ((u8, u32, u32, usize), DeskZone);

/// Finds the spatial neighbor of `from` in direction `dir`, honoring opposite-move memory.
pub fn neighbor(
    plan: &LayoutPlan,
    from: DeskZone,
    dir: Dir,
    last_move: Option<(Dir, DeskZone)>,
) -> Option<DeskZone> {
    let origin = zone_rect(plan, from)?;
    if let Some(back) = remembered_opposite(plan, origin, dir, last_move) {
        return Some(back);
    }
    let mut best: Option<NeighborCandidate> = None;
    if let Some(rail) = plan.rail {
        consider_neighbor(&mut best, from, origin, dir, DeskZone::Rail, rail, 0);
    }
    for (slot, pane) in plan.panes_slice().iter().enumerate() {
        if let Some(p) = pane {
            consider_neighbor(
                &mut best,
                from,
                origin,
                dir,
                DeskZone::Pane(slot),
                p.rect,
                slot + 1,
            );
        }
    }
    best.map(|(_, zone)| zone)
}

fn remembered_opposite(
    plan: &LayoutPlan,
    origin: Rect,
    dir: Dir,
    last_move: Option<(Dir, DeskZone)>,
) -> Option<DeskZone> {
    let (prev_dir, prev_zone) = last_move?;
    if prev_dir != dir.opposite() {
        return None;
    }
    let cand = zone_rect(plan, prev_zone)?;
    beyond(origin, cand, dir).map(|_| prev_zone)
}

fn consider_neighbor(
    best: &mut Option<NeighborCandidate>,
    from: DeskZone,
    origin: Rect,
    dir: Dir,
    zone: DeskZone,
    rect: Rect,
    order: usize,
) {
    if zone == from {
        return;
    }
    if let Some(key) = score_candidate(origin, rect, dir, order)
        && best.is_none_or(|(best_key, _)| key < best_key)
    {
        *best = Some((key, zone));
    }
}

fn zone_rect(plan: &LayoutPlan, zone: DeskZone) -> Option<Rect> {
    match zone {
        DeskZone::Rail => plan.rail,
        DeskZone::Pane(slot) => plan.panes_slice().get(slot).and_then(|p| p.map(|s| s.rect)),
    }
}

fn beyond(from: Rect, cand: Rect, dir: Dir) -> Option<u32> {
    match dir {
        Dir::Right if u32::from(cand.x) >= rect_end(from) => {
            Some(u32::from(cand.x) - rect_end(from))
        }
        Dir::Left if rect_end(cand) <= u32::from(from.x) => {
            Some(u32::from(from.x) - rect_end(cand))
        }
        Dir::Down if u32::from(cand.y) >= rect_bottom(from) => {
            Some(u32::from(cand.y) - rect_bottom(from))
        }
        Dir::Up if rect_bottom(cand) <= u32::from(from.y) => {
            Some(u32::from(from.y) - rect_bottom(cand))
        }
        _ => None,
    }
}

fn sideways_overlap(from: Rect, cand: Rect, dir: Dir) -> bool {
    match dir {
        Dir::Left | Dir::Right => {
            u32::from(from.y) < rect_bottom(cand) && u32::from(cand.y) < rect_bottom(from)
        }
        Dir::Up | Dir::Down => {
            u32::from(from.x) < rect_end(cand) && u32::from(cand.x) < rect_end(from)
        }
    }
}

fn score_candidate(
    from: Rect,
    cand: Rect,
    dir: Dir,
    order: usize,
) -> Option<(u8, u32, u32, usize)> {
    let gap = beyond(from, cand, dir)?;
    let overlap_rank = u8::from(!sideways_overlap(from, cand, dir));
    let side_dist = match dir {
        Dir::Left | Dir::Right => {
            center2(from.y, from.height).abs_diff(center2(cand.y, cand.height))
        }
        Dir::Up | Dir::Down => center2(from.x, from.width).abs_diff(center2(cand.x, cand.width)),
    };
    Some((overlap_rank, gap, side_dist, order))
}

fn center2(start: u16, len: u16) -> u32 {
    u32::from(start) * 2 + u32::from(len)
}

fn contains(rect: Rect, col: u16, row: u16) -> bool {
    col >= rect.x
        && row >= rect.y
        && u32::from(col) < u32::from(rect.x) + u32::from(rect.width)
        && u32::from(row) < u32::from(rect.y) + u32::from(rect.height)
}

fn rect_end(rect: Rect) -> u32 {
    u32::from(rect.x) + u32::from(rect.width)
}

fn rect_bottom(rect: Rect) -> u32 {
    u32::from(rect.y) + u32::from(rect.height)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn body(width: u16, height: u16) -> Rect {
        Rect::new(2, 3, width, height)
    }

    fn assert_inside(outer: Rect, inner: Rect) {
        assert!(inner.x >= outer.x && inner.y >= outer.y);
        assert!(rect_end(inner) <= rect_end(outer));
        assert!(rect_bottom(inner) <= rect_bottom(outer));
    }

    #[test]
    fn layout_names_and_cycle_are_stable() {
        let mut layout = DeskLayout::ControlDesk;
        let mut names = Vec::new();
        for _ in 0..4 {
            names.push((layout.name(), layout.short()));
            layout = layout.next();
        }
        assert_eq!(layout, DeskLayout::ControlDesk);
        assert_eq!(names[0], ("Control Desk", "DESK"));
        assert_eq!(names[3], ("Cinema", "CINE"));
    }

    #[test]
    fn all_layouts_stay_inside_body_across_terminal_sizes() {
        let layouts = [
            DeskLayout::ControlDesk,
            DeskLayout::CommandGrid,
            DeskLayout::DualScope,
            DeskLayout::Cinema,
        ];
        let sizes = [(160, 50), (80, 24), (40, 12), (1, 1), (0, 0)];
        for layout in layouts {
            for (width, height) in sizes {
                let outer = body(width, height);
                let plan = solve(layout, outer, 2, 3, 12, 12);
                for pane in plan.panes_slice().iter().flatten() {
                    assert_inside(outer, pane.rect);
                }
                if let Some(rail) = plan.rail {
                    assert_inside(outer, rail);
                }
            }
        }
    }

    #[test]
    fn control_desk_matches_desk_geometry_for_twelve_slots() {
        let outer = Rect::new(0, 0, 160, 50);
        let plan = solve(DeskLayout::ControlDesk, outer, 4, 5, 12, 12);
        let rail = plan.rail.unwrap();
        assert_eq!(rail.width, DIRECTORY_WIDTH);
        assert_eq!(plan.pane_count, 6);
        let panes: Vec<_> = plan.panes_slice().iter().flatten().collect();
        assert_eq!(panes[0].index, 4);
        assert!(panes[0].primary);
        assert_eq!(
            panes
                .iter()
                .skip(1)
                .map(|pane| pane.index)
                .collect::<Vec<_>>(),
            vec![0, 1, 2, 3, 5]
        );
        assert_eq!(panes[0].rect, Rect::new(26, 0, 95, 33));
        assert_eq!(panes[1].rect, Rect::new(122, 0, 38, 16));
    }

    #[test]
    fn control_desk_neighbor_navigation_and_opposite_memory() {
        let outer = Rect::new(0, 0, 160, 50);
        let plan = solve(DeskLayout::ControlDesk, outer, 5, 6, 16, 16);
        assert_eq!(
            neighbor(&plan, DeskZone::Rail, Dir::Right, None),
            Some(DeskZone::Pane(0))
        );
        assert_eq!(
            neighbor(&plan, DeskZone::Pane(0), Dir::Left, None),
            Some(DeskZone::Rail)
        );
        assert_eq!(
            neighbor(&plan, DeskZone::Pane(0), Dir::Right, None),
            Some(DeskZone::Pane(1))
        );
        assert_eq!(
            neighbor(&plan, DeskZone::Pane(1), Dir::Down, None),
            Some(DeskZone::Pane(2))
        );
        assert_eq!(
            neighbor(&plan, DeskZone::Pane(2), Dir::Down, None),
            Some(DeskZone::Pane(5))
        );
        assert_eq!(
            neighbor(&plan, DeskZone::Pane(3), Dir::Left, None),
            Some(DeskZone::Rail)
        );
        assert_eq!(
            neighbor(&plan, DeskZone::Pane(3), Dir::Right, None),
            Some(DeskZone::Pane(4))
        );
        assert_eq!(
            neighbor(&plan, DeskZone::Pane(4), Dir::Right, None),
            Some(DeskZone::Pane(5))
        );
        // Opposite-move memory returns Hero -> B1 when arriving from B1 -> Up -> Hero.
        assert_eq!(
            neighbor(
                &plan,
                DeskZone::Pane(0),
                Dir::Down,
                Some((Dir::Up, DeskZone::Pane(3)))
            ),
            Some(DeskZone::Pane(3))
        );
    }

    #[test]
    fn command_grid_anchors_pages_and_traverses_2d_neighbors() {
        let outer = body(160, 50);
        let enabled: Vec<usize> = (0..10).collect();
        let p0 = solve_anchored(
            DeskLayout::CommandGrid,
            outer,
            &enabled,
            0,
            0,
            [None; 5],
            16,
        );
        let p4 = solve_anchored(
            DeskLayout::CommandGrid,
            outer,
            &enabled,
            4,
            4,
            [None; 5],
            16,
        );
        assert_eq!(p0.pane_count, 6);
        assert_eq!(p4.pane_count, 6);
        let ids0: Vec<_> = p0.panes_slice().iter().flatten().map(|s| s.index).collect();
        let ids4: Vec<_> = p4.panes_slice().iter().flatten().map(|s| s.index).collect();
        assert_eq!(ids0, vec![0, 1, 2, 3, 4, 5]);
        assert_eq!(
            ids4, ids0,
            "highlighting within a page must not shift panes"
        );
        assert_eq!(
            neighbor(&p0, DeskZone::Pane(0), Dir::Right, None),
            Some(DeskZone::Pane(1))
        );
        assert_eq!(
            neighbor(&p0, DeskZone::Pane(0), Dir::Down, None),
            Some(DeskZone::Pane(3))
        );
        assert_eq!(neighbor(&p0, DeskZone::Pane(0), Dir::Left, None), None);
        // Second page has only 4 panes (no wrapping duplicates).
        let page2 = solve_anchored(
            DeskLayout::CommandGrid,
            outer,
            &enabled,
            7,
            7,
            [None; 5],
            16,
        );
        let ids2: Vec<_> = page2
            .panes_slice()
            .iter()
            .flatten()
            .map(|s| s.index)
            .collect();
        assert_eq!(ids2, vec![6, 7, 8, 9]);
    }

    #[test]
    fn one_widget_fills_the_stage_alongside_the_directory() {
        let area = Rect::new(2, 3, 120, 35);
        for mode in [
            DeskLayout::ControlDesk,
            DeskLayout::CommandGrid,
            DeskLayout::DualScope,
            DeskLayout::Cinema,
        ] {
            let plan = solve_anchored(mode, area, &[7], 7, 7, [None; 5], 16);
            assert_eq!(plan.rail.is_some(), mode == DeskLayout::ControlDesk);
            assert_eq!(plan.page_len, 1);
            assert_eq!(plan.pane_count, 1);
            let pane = plan.panes_slice()[0].unwrap();
            assert_eq!(pane.index, 7);
            assert_eq!(pane.rect.right(), area.right());
            assert_eq!(pane.rect.height, area.height);
            assert_eq!(pane.rect.x, plan.rail.map_or(area.x, |r| r.right() + 1));
        }
    }

    #[test]
    fn grid_stretches_the_last_partial_row() {
        let area = body(160, 50);
        let plan = solve_anchored(
            DeskLayout::CommandGrid,
            area,
            &[0, 1, 2, 3, 4],
            0,
            0,
            [None; 5],
            16,
        );
        let fourth = plan.panes_slice()[3].unwrap().rect;
        let fifth = plan.panes_slice()[4].unwrap().rect;
        assert_eq!(fourth.x, area.x);
        assert_eq!(fourth.right() + 1, fifth.x);
        assert_eq!(fifth.right(), area.right());
        assert_eq!(fourth.bottom(), area.bottom());
        assert_eq!(fifth.bottom(), area.bottom());
        assert!(fourth.width > plan.panes_slice()[0].unwrap().rect.width);
        assert_eq!(
            neighbor(&plan, DeskZone::Pane(0), Dir::Down, None),
            Some(DeskZone::Pane(3))
        );
        assert_eq!(
            neighbor(&plan, DeskZone::Pane(2), Dir::Down, None),
            Some(DeskZone::Pane(4))
        );
    }

    #[test]
    fn control_desk_folds_directory_when_space_is_limited() {
        let outer = Rect::new(0, 0, 100, 30);
        let six = solve(DeskLayout::ControlDesk, outer, 2, 3, 12, 6);
        assert!(six.rail.is_none());
        assert_eq!(six.pane_count, 4);
        let one = solve(DeskLayout::ControlDesk, outer, 2, 3, 12, 1);
        assert!(one.rail.is_none());
        assert_eq!(one.panes_slice()[0].unwrap().rect, outer);
    }

    #[test]
    fn grid_fits_the_stage_and_balances_short_pages() {
        let mode = DeskLayout::CommandGrid;
        for (w, h, count, expected_rows) in [
            (160, 47, 6, 2),
            (160, 47, 4, 2),
            (198, 18, 4, 1),
            (104, 68, 6, 3),
            (132, 31, 4, 2),
            (80, 21, 4, 2),
        ] {
            let plan = solve(mode, Rect::new(1, 1, w, h), 0, 1, count, 12);
            let tiles: Vec<_> = plan.panes_slice().iter().flatten().collect();
            assert_eq!(tiles.len(), count);
            assert!(tiles.iter().map(|p| p.index).eq(0..count));
            let mut heights: Vec<_> = tiles.iter().map(|p| p.rect.y).collect();
            heights.dedup();
            assert_eq!(heights.len(), expected_rows, "{w}x{h}");
            for a in &tiles {
                assert!(a.rect.width >= 28 && a.rect.height >= 7);
                for b in &tiles {
                    if a.index != b.index {
                        assert!(!a.rect.intersects(b.rect));
                    }
                }
            }
        }
    }

    #[test]
    fn command_grid_shape_tracks_width_and_height() {
        let wide = solve(DeskLayout::CommandGrid, body(160, 50), 2, 3, 12, 12);
        let medium = solve(DeskLayout::CommandGrid, body(80, 24), 2, 3, 12, 12);
        let small = solve(DeskLayout::CommandGrid, body(40, 12), 2, 3, 12, 12);
        assert_eq!(wide.pane_count, 6);
        assert_eq!(medium.pane_count, 4);
        assert_eq!(small.pane_count, 1);
        assert!(
            wide.panes_slice()
                .iter()
                .flatten()
                .all(|pane| pane.rect.width > 0)
        );
    }

    #[test]
    fn dual_scope_anchors_pairs_and_moves_left_right() {
        let outer = body(101, 20);
        let enabled: Vec<usize> = (0..12).collect();
        let left = solve_anchored(DeskLayout::DualScope, outer, &enabled, 4, 4, [None; 5], 12);
        let right = solve_anchored(DeskLayout::DualScope, outer, &enabled, 5, 5, [None; 5], 12);
        let lp: Vec<_> = left.panes_slice().iter().flatten().collect();
        let rp: Vec<_> = right.panes_slice().iter().flatten().collect();
        assert_eq!((lp[0].index, lp[1].index), (4, 5));
        assert_eq!((rp[0].index, rp[1].index), (4, 5));
        assert_eq!(lp[0].rect.width + lp[1].rect.width, 100);
        assert_eq!(
            neighbor(&left, DeskZone::Pane(0), Dir::Right, None),
            Some(DeskZone::Pane(1))
        );
        assert_eq!(
            neighbor(&right, DeskZone::Pane(1), Dir::Left, None),
            Some(DeskZone::Pane(0))
        );
        assert_eq!(neighbor(&left, DeskZone::Pane(0), Dir::Down, None), None);
    }

    #[test]
    fn cinema_gives_selected_the_full_body() {
        let outer = body(80, 24);
        let plan = solve(DeskLayout::Cinema, outer, 7, 2, 12, 12);
        let pane = plan.panes_slice()[0].unwrap();
        assert_eq!(pane.index, 7);
        assert_eq!(pane.rect, outer);
        assert!(pane.primary);
    }

    #[test]
    fn hit_map_reports_reverse_z_order_and_clears() {
        let mut hits = HitMap::default();
        let rect = Rect::new(1, 1, 10, 4);
        assert!(hits.push(rect, HitTarget::Pane(1)));
        assert!(hits.push(Rect::new(2, 2, 3, 2), HitTarget::LayoutPill));
        assert_eq!(hits.hit_test(3, 3), Some(HitTarget::LayoutPill));
        assert_eq!(hits.hit_test(8, 3), Some(HitTarget::Pane(1)));
        assert_eq!(hits.hit_test(30, 3), None);
        hits.clear();
        assert!(hits.is_empty());
        assert_eq!(hits.hit_test(3, 3), None);
    }

    #[test]
    fn hit_map_capacity_is_fixed_at_256() {
        let mut hits = HitMap::default();
        for index in 0..256 {
            assert!(hits.push(Rect::new(0, 0, 1, 1), HitTarget::Pane(index)));
        }
        assert!(!hits.push(Rect::new(0, 0, 1, 1), HitTarget::ThemePill));
        assert_eq!(hits.len(), 256);
    }

    #[test]
    fn shipping_has_native_graphics_room_and_compact_vertical_pair() {
        let shipping = |w, h, header| {
            let b = body_rect(Rect::new(0, 0, w, h), header);
            Geometry::new(DeskLayout::ControlDesk, b, 6, false, (24, 8)).solve(
                &[63, 57],
                63,
                63,
                [None; 5],
                Some((91, 27)),
            )
        };
        let wide = shipping(160, 50, 1);
        assert_eq!(wide.rail.unwrap().width, 25);
        assert_eq!(wide.panes[0].unwrap().rect, Rect::new(27, 1, 93, 47));
        assert_eq!(wide.panes[1].unwrap().rect, Rect::new(121, 1, 38, 47));
        for header in [1, 2] {
            let small = shipping(80, 24, header);
            assert!(small.rail.is_none());
            assert_eq!(small.pane_count, 2);
            for pane in small.panes_slice().iter().flatten() {
                assert_eq!((pane.rect.width, pane.rect.height), (78, 10));
            }
        }
    }

    #[test]
    fn control_pages_are_bounded_by_real_panes_and_never_overlap() {
        for w in (0..230).step_by(3) {
            for h in (0..70).step_by(2) {
                let area = body(w, h);
                for n in 1..=7 {
                    let plan = solve(DeskLayout::ControlDesk, area, n - 1, 0, n, 12);
                    assert_eq!(plan.pane_count, plan.page_len);
                    assert!(plan.slot_for_widget(n - 1).is_some());
                    for (i, pane) in plan.panes_slice().iter().flatten().enumerate() {
                        assert_inside(area, pane.rect);
                        for other in plan.panes[..i].iter().flatten() {
                            assert!(!pane.rect.intersects(other.rect));
                        }
                        if let Some(rail) = plan.rail {
                            assert!(!pane.rect.intersects(rail));
                        }
                    }
                }
            }
        }
    }
}
