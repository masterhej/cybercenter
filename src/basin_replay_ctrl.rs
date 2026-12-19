use crate::{basin_replay_data::N, keymap::WidgetOp};

#[derive(Clone, Copy, Debug)]
pub(crate) enum Pick {
    Wipe(u8),
    Day(usize),
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct BasinCtrl {
    /// Percentage of the screen occupied by the first image.
    pub wipe: u8,
    pub storage: bool,
    day: usize,
    since: Option<u64>,
}

impl Default for BasinCtrl {
    fn default() -> Self {
        Self {
            wipe: 50,
            storage: false,
            day: 0,
            since: None,
        }
    }
}

impl BasinCtrl {
    pub fn touring(self) -> bool {
        self.since.is_some()
    }
    pub fn day(self, tick: u64) -> usize {
        (self.day
            + self
                .since
                .map_or(0, |t| (tick.saturating_sub(t) / 8 % N as u64) as usize))
            % N
    }
    pub fn pick(&mut self, hit: Pick, tick: u64) {
        self.day = self.day(tick);
        self.since = None;
        match hit {
            Pick::Wipe(x) => self.wipe = x.min(100),
            Pick::Day(d) => self.day = d.min(N - 1),
        }
    }
    pub fn action(&mut self, op: WidgetOp, tick: u64) {
        use WidgetOp::*;
        let day = self.day(tick);
        match op {
            Tab(dir) => self.pick(Pick::Wipe(self.wipe.saturating_add_signed(dir * 5)), tick),
            Item(dir) => self.pick(Pick::Day(day.saturating_add_signed(isize::from(dir))), tick),
            Zoom(dir) => self.pick(
                Pick::Day(day.saturating_add_signed(isize::from(dir) * 14)),
                tick,
            ),
            View => self.storage = !self.storage,
            Tour => {
                let touring = self.touring();
                self.pick(Pick::Day(day), tick);
                self.since = (!touring).then_some(tick);
            }
            Verb => {
                let end = day < N / 2;
                self.pick(Pick::Day(if end { N - 1 } else { 0 }), tick);
                self.wipe = if end { 0 } else { 100 };
            }
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn curtain_and_date_are_independent_until_capture_jump() {
        let mut l = BasinCtrl::default();
        l.pick(Pick::Wipe(22), 0);
        l.pick(Pick::Day(173), 0);
        assert_eq!((l.wipe, l.day(600)), (22, 173));
        l.action(WidgetOp::Tour, 600);
        assert_eq!(l.day(616), 175);
        l.action(WidgetOp::Tour, 616);
        assert_eq!(l.day(999), 175);
        l.action(WidgetOp::Verb, 999);
        assert_eq!((l.wipe, l.day(999)), (0, N - 1));
    }
}
