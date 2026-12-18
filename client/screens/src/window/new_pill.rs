//! The "New" pill over a scrolling list: which unread row beyond an edge it is for, and where the list scrolls to,
//! pressed. The rail and the channel list both read it; each says which rows it holds and where they stand.

use design::NEW_PILL_CLEAR;

/// Which edge of a list an unread row is beyond.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Edge {
    /// Above what shows.
    Top,
    /// Below what shows.
    Bottom,
}

/// The pill that says an unread row is out of view.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct NewPill {
    /// The edge it hangs from.
    pub edge: Edge,
    /// The row it is for mentions the person.
    pub mention: bool,
    /// The row it is for, by its place among the list's rows.
    pub row: usize,
    /// Where the list scrolls to, pressed, to put that row clear of the edge.
    pub scroll_to: f32,
}

/// The pill each edge of a list shows, if it has one.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct EdgePills {
    /// The one hanging from the top.
    pub top: Option<NewPill>,
    /// The one hanging from the bottom.
    pub bottom: Option<NewPill>,
}

/// What a list needs to know of a row to place it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Placed {
    /// Its top, from the start of what scrolls.
    pub top: f32,
    /// Its height.
    pub height: f32,
    /// It has something unread.
    pub unread: bool,
    /// What is unread in it mentions the person.
    pub mention: bool,
}

/// Which of the unread rows beyond an edge its pill is for, after a mention wins.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Reach {
    /// The one farthest from the view.
    Farthest,
    /// The one nearest the view.
    Nearest,
}

/// What a list holds a row beyond its edge to need.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Cut {
    /// Only a row wholly beyond an edge needs one: a row the edge still cuts shows enough of itself.
    Whole,
    /// A row the edge cuts needs one: the list ends at its edge and shows none of what lies past it.
    Part,
}

/// The pills for the unread rows out of the view `scrolled` from the list's start and `view` high: at each edge a
/// mention wins, else the row `reach` names. A row still partly in view is out of it only where `cut` says a
/// row the edge cuts is.
pub(super) fn pills(rows: &[Placed], scrolled: f32, view: f32, reach: Reach, cut: Cut) -> EdgePills {
    let above = |row: &Placed| match cut {
        Cut::Whole => row.top + row.height <= scrolled,
        Cut::Part => row.top < scrolled,
    };
    let below = |row: &Placed| match cut {
        Cut::Whole => row.top >= scrolled + view,
        Cut::Part => row.top + row.height > scrolled + view,
    };
    let chosen = |beyond: &dyn Fn(&Placed) -> bool, top_edge: bool| {
        let mut found: Vec<usize> = (0..rows.len()).filter(|at| rows[*at].unread && beyond(&rows[*at])).collect();
        // From the farthest row to the nearest.
        if !top_edge {
            found.reverse();
        }
        if reach == Reach::Nearest {
            found.reverse();
        }
        let mention = found.iter().copied().find(|at| rows[*at].mention);
        mention.or_else(|| found.first().copied())
    };
    let top = chosen(&above, true).map(|row| {
        let scroll_to = (rows[row].top - NEW_PILL_CLEAR).max(0.0);
        NewPill { edge: Edge::Top, mention: rows[row].mention, row, scroll_to }
    });
    let bottom = chosen(&below, false).map(|row| {
        let scroll_to = (rows[row].top + rows[row].height + NEW_PILL_CLEAR - view).max(0.0);
        NewPill { edge: Edge::Bottom, mention: rows[row].mention, row, scroll_to }
    });
    EdgePills { top, bottom }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn row(top: f32, unread: bool, mention: bool) -> Placed {
        Placed { top, height: 48.0, unread, mention }
    }

    #[test]
    fn each_edge_has_its_own_pill_and_a_row_partly_in_view_is_not_out_of_it() {
        let rows = [row(4.0, true, false), row(58.0, false, false), row(500.0, true, false), row(554.0, true, false)];
        let seen = pills(&rows, 100.0, 400.0, Reach::Nearest, Cut::Whole);
        assert_eq!(seen.top.map(|pill| (pill.edge, pill.row)), Some((Edge::Top, 0)));
        assert_eq!(seen.bottom.map(|pill| (pill.edge, pill.row)), Some((Edge::Bottom, 2)));
        assert_eq!(seen.top.map(|pill| pill.scroll_to), Some(0.0), "never before the list's start");
        assert_eq!(seen.bottom.map(|pill| pill.scroll_to), Some(500.0 + 48.0 + NEW_PILL_CLEAR - 400.0));
        assert_eq!(pills(&rows, 0.0, 120.0, Reach::Nearest, Cut::Whole).top, None, "a row partly in view is in view");
        assert_eq!(pills(&rows, 0.0, 900.0, Reach::Nearest, Cut::Whole), EdgePills::default(), "everything is in view");
        // Where the list ends at its edge, a row the edge cuts is out of it at either edge.
        let short = [row(4.0, true, false), row(58.0, true, false), row(112.0, true, false)];
        assert_eq!(pills(&short, 0.0, 120.0, Reach::Nearest, Cut::Whole), EdgePills::default());
        assert_eq!(pills(&short, 0.0, 120.0, Reach::Nearest, Cut::Part).bottom.map(|pill| pill.row), Some(2));
        assert_eq!(pills(&short, 150.0, 400.0, Reach::Nearest, Cut::Whole).top.map(|pill| pill.row), Some(1));
        assert_eq!(pills(&short, 150.0, 400.0, Reach::Nearest, Cut::Part).top.map(|pill| pill.row), Some(2));
    }

    #[test]
    fn a_mention_wins_its_edge_and_then_the_nearest_or_farthest_row_by_the_reach() {
        let rows = [
            row(4.0, true, false),
            row(58.0, true, false),
            row(112.0, true, true),
            row(166.0, true, true),
            row(220.0, true, false),
            row(600.0, true, false),
            row(654.0, true, true),
            row(708.0, true, true),
            row(762.0, true, false),
        ];
        let at = |pills: EdgePills| (pills.top.map(|pill| pill.row), pills.bottom.map(|pill| pill.row));
        assert_eq!(
            at(pills(&rows, 260.0, 300.0, Reach::Nearest, Cut::Whole)),
            (Some(3), Some(6)),
            "the nearest mention"
        );
        assert_eq!(
            at(pills(&rows, 260.0, 300.0, Reach::Farthest, Cut::Whole)),
            (Some(2), Some(7)),
            "the farthest mention"
        );
        let plain = [row(4.0, true, false), row(58.0, true, false), row(112.0, true, false), row(600.0, true, false)];
        assert_eq!(
            at(pills(&plain, 200.0, 300.0, Reach::Nearest, Cut::Whole)),
            (Some(2), Some(3)),
            "no mention: the nearest row"
        );
        assert_eq!(
            at(pills(&plain, 200.0, 300.0, Reach::Farthest, Cut::Whole)),
            (Some(0), Some(3)),
            "no mention: the farthest"
        );
    }
}
