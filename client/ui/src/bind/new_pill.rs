//! The "New" pill over a list, as Slint draws it: the one place the core's pill becomes a view, which the rail and the
//! channel list both read.

use crate::NewPillView;
use screens::{Edge, NewPill};

/// A pill not shown yet, hanging from the list's top, or from its foot.
pub(super) fn idle(top: bool) -> NewPillView {
    NewPillView { top, ..NewPillView::default() }
}

/// The pill to draw for `now`: `kept` holds the last one shown, whose edge, kind and target the pill keeps while it
/// leaves.
pub(super) fn drawn(kept: &mut NewPillView, now: Option<&NewPill>) -> NewPillView {
    if let Some(pill) = now {
        *kept = NewPillView { shown: true, top: pill.edge == Edge::Top, mention: pill.mention, to: pill.scroll_to };
    }
    NewPillView { shown: now.is_some(), ..kept.clone() }
}
