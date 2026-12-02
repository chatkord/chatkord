//! How wide the server pane is kept on this device, as its splitter left it.

use crate::{ColumnWidth, Span};
use design::{PANE_LEAST, PANE_MOST, PANE_WIDTH};

/// The pane's width as this device keeps it: whole pixels, never outside [`PANE_LEAST`] to [`PANE_MOST`].
pub type PaneWidth = ColumnWidth<PaneSpan>;

/// The server pane's range.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct PaneSpan;

impl Span for PaneSpan {
    const START: f32 = PANE_WIDTH;
    const LEAST: f32 = PANE_LEAST;
    const MOST: f32 = PANE_MOST;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_pane_width_is_whole_and_within_its_range() {
        assert_eq!(PaneWidth::new(100.0), PaneWidth::LEAST);
        assert_eq!(PaneWidth::new(9000.0), PaneWidth::MOST);
        assert_eq!(PaneWidth::new(f32::NAN), PaneWidth::START);
        assert_eq!(PaneWidth::new(300.4).whole(), 300);
        assert_eq!(PaneWidth::default().px(), PANE_WIDTH);
        assert_eq!((PaneWidth::LEAST.px(), PaneWidth::MOST.px()), (PANE_LEAST, PANE_MOST));
    }
}
