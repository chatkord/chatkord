//! The channel list's "New messages" pills: which unread channels are out of the list's view, from where its front end
//! says it is scrolled and the heights the core gives its rows.

use super::new_pill::{self, EdgePills, Placed, Reach};
use super::*;
use design::PANE_LIST_PAD;

/// How the channel list is scrolled and how much of it shows, as its front end last said, in unzoomed pixels.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(super) struct PaneSeen {
    scrolled: f32,
    lead: f32,
    view: f32,
}

impl Window {
    /// The channel list scrolled, or its room changed.
    pub(super) fn on_pane_scrolled(&mut self, scrolled: f32, lead: f32, view: f32) -> Vec<Ask> {
        self.desk.pane_seen = PaneSeen { scrolled, lead, view };
        Vec::new()
    }

    /// The pills over `place`'s channel list: at each edge the nearest unread channel out of view, a mention
    /// winning. None until the list says how much of it shows.
    pub fn pane_pills(&self, place: &Place) -> EdgePills {
        let PaneSeen { scrolled, lead, view } = self.desk.pane_seen;
        if view <= 0.0 {
            return EdgePills::default();
        }
        let mut top = lead + PANE_LIST_PAD;
        let rows: Vec<Placed> = place
            .pane_stands(self.wall())
            .into_iter()
            .map(|stand| {
                let (unread, mention) =
                    stand.asks.map_or((false, false), |asks| (asks.unread || asks.mentions > 0, asks.mentions > 0));
                let at = Placed { top, height: stand.height, unread, mention };
                top += stand.height;
                at
            })
            .collect();
        new_pill::pills(&rows, scrolled, view, Reach::Nearest, new_pill::Cut::Whole)
    }
}
