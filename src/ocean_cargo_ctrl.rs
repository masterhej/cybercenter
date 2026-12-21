use crate::{
    keymap::WidgetOp,
    model::{ExtPayload, Snapshot, SnapshotLookup},
    ocean_cargo_lanes::{Cell, YEARS, archive_focus},
    providers::{
        baltic_ais,
        ocean_ais::{self, Class, OceanSnapshot, Vessel},
    },
};

use ocean_ais::regions::{self, Feed};
pub(crate) use ocean_ais::regions::{Area as Sector, SECTORS};

pub(crate) const PLACES: &[crate::places::Place] = &regions::places::<{ SECTORS.len() }>(SECTORS);

#[derive(Clone, Copy, Debug)]
pub(crate) enum Pick {
    Ship(u32),
    Minute(usize),
    Lane(Cell),
}
#[derive(Clone, Copy, Debug)]
pub(crate) struct CargoCtrl {
    pub zone: usize,
    pub filter: usize,
    pub selected: Option<u32>,
    minute: usize,
    pub lanes: bool,
    pub lane_year: usize,
    pub lane_cell: Cell,
    since: Option<u64>,
}
impl Default for CargoCtrl {
    fn default() -> Self {
        Self {
            zone: 0,
            filter: 0,
            selected: None,
            minute: 20,
            lanes: false,
            lane_year: 1,
            lane_cell: Cell(0, 0),
            since: None,
        }
    }
}

pub(crate) fn source(
    data: &dyn SnapshotLookup,
    demo: bool,
    c: CargoCtrl,
    tick: u64,
) -> Option<&OceanSnapshot> {
    from_snapshot(data.get(c.provider()), demo, c, tick)
}

pub(crate) fn from_snapshot(
    snap: Option<&Snapshot>,
    demo: bool,
    c: CargoCtrl,
    tick: u64,
) -> Option<&OceanSnapshot> {
    if let Feed::Noaa(index) = SECTORS[c.zone].feed {
        return Some(ocean_ais::noaa(index, c.minute(tick)));
    }
    if demo {
        return Some(if c.baltic() {
            baltic_ais::demo()
        } else {
            ocean_ais::demo()
        });
    }
    match snap?.ext.as_deref()? {
        ExtPayload::OceanCargo(s) if !s.archive => Some(s),
        _ => None,
    }
}

pub(crate) fn visible(s: Option<&OceanSnapshot>, c: CargoCtrl, clock: u64) -> Vec<&Vessel> {
    let Some(s) = s else {
        return vec![];
    };
    let clock = if s.archive { s.as_of } else { clock as i64 };
    s.vessels
        .iter()
        .filter(|v| {
            let fresh = s.archive || (-60..=720).contains(&(clock - v.reported_at));
            fresh && SECTORS[c.zone].contains(v.latest) && c.admits(v.class)
        })
        .collect()
}

impl CargoCtrl {
    pub fn baltic(self) -> bool {
        SECTORS[self.zone].feed == Feed::Fintraffic
    }
    pub fn provider(self) -> &'static str {
        if self.baltic() {
            "baltic_ais"
        } else {
            "ocean_ais"
        }
    }
    pub fn archive(self) -> bool {
        matches!(SECTORS[self.zone].feed, Feed::Noaa(_))
    }
    pub fn has_lanes(self) -> bool {
        matches!(self.zone, 3 | 4)
    }
    pub fn set_place(&mut self, place: usize) {
        if place >= SECTORS.len() {
            return;
        }
        self.zone = place;
        self.selected = None;
        self.since = None;
        self.lanes = false;
    }
    pub fn minute(self, tick: u64) -> usize {
        (self.minute
            + self
                .since
                .map_or(0, |s| (tick.saturating_sub(s) / 48 % 21) as usize))
            % 21
    }
    pub fn touring(self) -> bool {
        self.since.is_some()
    }
    pub fn admits(self, class: Class) -> bool {
        matches!(
            (self.filter, class),
            (0, _) | (1, Class::Cargo) | (2, Class::Tanker)
        )
    }
    pub fn focus<'a>(self, rows: &[&'a Vessel]) -> Option<&'a Vessel> {
        match self.selected {
            Some(id) => rows.iter().copied().find(|v| v.mmsi == id),
            None => rows.first().copied(),
        }
    }
    pub fn pick(&mut self, p: Pick, tick: u64) {
        self.minute = self.minute(tick);
        self.since = None;
        match p {
            Pick::Ship(id) => self.selected = Some(id),
            Pick::Minute(m) => self.minute = m.min(20),
            Pick::Lane(cell) if self.lanes => self.lane_cell = cell,
            Pick::Lane(_) => {}
        }
    }
    pub fn action(&mut self, op: WidgetOp, tick: u64, rows: &[&Vessel]) {
        if self.lanes {
            self.lane_action(op);
            return;
        }
        match op {
            WidgetOp::Tab(d) => {
                let zone = (self.zone as isize + isize::from(d)).rem_euclid(SECTORS.len() as isize);
                self.set_place(zone as usize);
            }
            WidgetOp::Item(d) => self.step(d, tick, rows),
            WidgetOp::View => {
                self.filter = (self.filter + 1) % 3;
                self.selected = None;
            }
            WidgetOp::Verb => self.verb(tick),
            _ if self.archive() => self.replay_action(op, tick),
            _ => {}
        }
    }
    fn verb(&mut self, tick: u64) {
        if self.has_lanes() && self.selected.is_none() {
            self.minute = self.minute(tick);
            self.since = None;
            self.lanes = true;
            self.lane_cell = archive_focus(self.zone);
        } else {
            self.selected = None;
        }
    }
    fn replay_action(&mut self, op: WidgetOp, tick: u64) {
        match op {
            WidgetOp::Zoom(d) => self.pick(
                Pick::Minute(self.minute(tick).saturating_add_signed(isize::from(d))),
                tick,
            ),
            WidgetOp::Tour => {
                self.minute = self.minute(tick);
                self.since = if self.touring() { None } else { Some(tick) };
            }
            _ => {}
        }
    }
    fn lane_action(&mut self, op: WidgetOp) {
        match op {
            WidgetOp::Verb => self.lanes = false,
            WidgetOp::View => self.lane_year = (self.lane_year + 1) % YEARS.len(),
            WidgetOp::Item(d) => self.lane_cell.jog(0, d),
            WidgetOp::Zoom(d) => self.lane_cell.jog(d, 0),
            WidgetOp::Tab(_) => {
                self.zone = if self.zone == 3 { 4 } else { 3 };
                self.lane_cell = archive_focus(self.zone);
            }
            _ => {}
        }
    }
    fn step(&mut self, d: i8, tick: u64, rows: &[&Vessel]) {
        if rows.is_empty() {
            return;
        }
        let index = self
            .focus(rows)
            .and_then(|v| rows.iter().position(|m| m.mmsi == v.mmsi))
            .unwrap_or(0);
        self.pick(
            Pick::Ship(
                rows[(index as isize + isize::from(d)).rem_euclid(rows.len() as isize) as usize]
                    .mmsi,
            ),
            tick,
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finland_and_the_two_original_noaa_archive_indices_stay_stable() {
        let mut c = CargoCtrl::default();
        c.set_place(5);
        assert!(c.baltic());
        assert!(!c.archive());
        assert_eq!(c.provider(), "baltic_ais");
        assert!(from_snapshot(None, false, c, 0).is_none());
        let demo = from_snapshot(None, true, c, 0).unwrap();
        assert!(demo.archive);
        assert!(visible(Some(demo), c, 0).len() >= 20);
        c.action(WidgetOp::Verb, 0, &[]);
        assert!(!c.lanes);
        c.action(WidgetOp::Tab(-1), 0, &[]);
        assert_eq!(c.zone, 4);
        assert!(c.archive());
        assert!(from_snapshot(None, false, c, 0).unwrap().archive);
    }

    #[test]
    fn every_sector_maps_to_the_right_capture_and_live_source() {
        let mut ctrl = CargoCtrl::default();
        for (i, area) in SECTORS.iter().enumerate() {
            assert_eq!(ctrl.zone, i);
            assert_eq!(PLACES[i], area.place);
            let snapshot = from_snapshot(None, true, ctrl, 0).unwrap();
            let rows = visible(Some(snapshot), ctrl, 0);
            assert!(snapshot.archive && !rows.is_empty(), "{}", area.place.id);
            assert!(rows.iter().all(|v| area.contains(v.latest)));
            assert_eq!(
                from_snapshot(None, false, ctrl, 0).is_some(),
                ctrl.archive()
            );
            ctrl.action(WidgetOp::Verb, 0, &rows);
            assert_eq!(ctrl.lanes, i == 3 || i == 4);
            if ctrl.lanes {
                ctrl.action(WidgetOp::Verb, 0, &[]);
            }
            ctrl.action(WidgetOp::Tab(1), 0, &[]);
        }
        assert_eq!(ctrl.zone, 0);
    }

    #[test]
    fn switching_a_chart_clears_locks_and_replay_state() {
        let mut ctrl = CargoCtrl::default();
        ctrl.set_place(3);
        ctrl.action(WidgetOp::Verb, 0, &[]);
        assert!(ctrl.lanes);
        ctrl.set_place(10);
        assert!(!ctrl.lanes);
        ctrl.pick(Pick::Ship(1), 0);
        ctrl.action(WidgetOp::Tour, 0, &[]);
        ctrl.set_place(9);
        assert!(!ctrl.touring());
        assert_eq!(ctrl.selected, None);
        assert_eq!(ctrl.provider(), "baltic_ais");
        ctrl.set_place(usize::MAX);
        assert_eq!(ctrl.zone, 9);
    }

    #[test]
    fn lanes_keep_replay_at_the_same_minute_and_use_a_linked_cursor() {
        let mut c = CargoCtrl {
            zone: 3,
            minute: 3,
            ..CargoCtrl::default()
        };
        c.action(WidgetOp::Tour, 100, &[]);
        c.action(WidgetOp::Verb, 196, &[]);
        assert!(c.lanes);
        assert!(!c.touring());
        assert_eq!(c.minute(196), 5);
        c.pick(Pick::Lane(Cell(50, 30)), 200);
        c.action(WidgetOp::View, 200, &[]);
        assert_eq!(c.lane_year, 0);
        assert_eq!(c.lane_cell, Cell(50, 30));
        c.action(WidgetOp::Zoom(-1), 200, &[]);
        c.action(WidgetOp::Item(1), 200, &[]);
        assert_eq!(c.lane_cell, Cell(49, 31));
        c.action(WidgetOp::Tab(1), 200, &[]);
        assert_eq!(c.lane_cell, archive_focus(4));
        c.action(WidgetOp::Verb, 200, &[]);
        assert!(!c.lanes);
        assert_eq!(c.minute(200), 5);
    }
}
