//! The active option of a searchable picker, moved by the keys of its search field.

/// How many options Page Up and Page Down walk.
const PAGE: usize = 5;

/// A key of the search field that moves the active option.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Move {
    /// Down arrow: the next option, the first after the last.
    Next,
    /// Up arrow: the previous option, the last before the first.
    Previous,
    /// Home: the first option.
    First,
    /// End: the last option.
    Last,
    /// Page Down: five on, the first past the last.
    PageNext,
    /// Page Up: five back, the last before the first.
    PagePrevious,
}

/// Which option of a picker is active: the first until a key moves it, and the first again once the search changes.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Cursor(usize);

impl Cursor {
    /// The option active among `rows`, none for a picker offering none; a place the options no longer reach is the
    /// first.
    #[must_use]
    pub fn active(self, rows: usize) -> Option<usize> {
        (rows > 0).then_some(if self.0 < rows { self.0 } else { 0 })
    }

    /// The cursor after `key` among `rows`.
    #[must_use]
    pub fn moved(self, key: Move, rows: usize) -> Cursor {
        let Some(at) = self.active(rows) else { return Cursor::default() };
        let by = |forward: bool, steps: usize| {
            if forward {
                let to = at + steps;
                if to < rows { to } else { 0 }
            } else {
                at.checked_sub(steps).unwrap_or(rows - 1)
            }
        };
        Cursor(match key {
            Move::Next => by(true, 1),
            Move::Previous => by(false, 1),
            Move::PageNext => by(true, PAGE),
            Move::PagePrevious => by(false, PAGE),
            Move::First => 0,
            Move::Last => rows - 1,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_first_option_is_active_and_none_where_nothing_is_offered() {
        assert_eq!(Cursor::default().active(3), Some(0));
        assert_eq!(Cursor::default().active(0), None);
    }

    #[test]
    fn the_arrows_walk_the_options_and_wrap_at_either_end() {
        let rows = 3;
        let down = Cursor::default().moved(Move::Next, rows);
        assert_eq!(down.active(rows), Some(1));
        assert_eq!(down.moved(Move::Next, rows).moved(Move::Next, rows).active(rows), Some(0));
        assert_eq!(Cursor::default().moved(Move::Previous, rows).active(rows), Some(2));
        assert_eq!(down.moved(Move::Previous, rows).active(rows), Some(0));
    }

    #[test]
    fn home_and_end_go_to_the_ends() {
        let rows = 12;
        let end = Cursor::default().moved(Move::Last, rows);
        assert_eq!(end.active(rows), Some(11));
        assert_eq!(end.moved(Move::First, rows).active(rows), Some(0));
    }

    #[test]
    fn a_page_is_five_options_and_wraps_past_either_end() {
        let rows = 12;
        let page = Cursor::default().moved(Move::PageNext, rows);
        assert_eq!(page.active(rows), Some(5));
        assert_eq!(page.moved(Move::PageNext, rows).active(rows), Some(10));
        assert_eq!(page.moved(Move::PageNext, rows).moved(Move::PageNext, rows).active(rows), Some(0));
        assert_eq!(Cursor::default().moved(Move::PagePrevious, rows).active(rows), Some(11));
        assert_eq!(page.moved(Move::PagePrevious, rows).active(rows), Some(0));
    }

    #[test]
    fn a_place_the_options_no_longer_reach_is_the_first() {
        let end = Cursor::default().moved(Move::Last, 9);
        assert_eq!(end.active(4), Some(0));
        assert_eq!(end.moved(Move::Next, 0), Cursor::default());
    }
}
