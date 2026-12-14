//! The submenu every menu draws beside the item it hangs from: its items, each a pick of the menu it belongs to.

use words::{Phrase, Sentence};

/// An item of a submenu, as it is drawn.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SubItem<P> {
    /// What choosing it does, a pick of the menu the submenu hangs from.
    pub pick: P,
    /// Its words: a phrase, or a name that is the person's own.
    pub said: Sentence,
    /// What is written beside it: the server's level beside "Use server default".
    pub note: Option<Phrase>,
    /// The one taken, of a submenu of choices; none of a submenu of actions.
    pub chosen: Option<bool>,
}

impl<P> SubItem<P> {
    /// An action of a submenu, by its words alone.
    pub fn action(pick: P, said: Phrase) -> SubItem<P> {
        SubItem { pick, said: Sentence::Phrase(said), note: None, chosen: None }
    }

    /// The same item as a pick of another menu.
    pub fn map<Q>(self, pick: impl FnOnce(P) -> Q) -> SubItem<Q> {
        SubItem { pick: pick(self.pick), said: self.said, note: self.note, chosen: self.chosen }
    }
}

/// A submenu as drawn: the item of the menu it hangs from, by its place among that menu's items, and its items.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SubMenu<P> {
    /// The place in the menu's items of the item it hangs from.
    pub from: usize,
    /// Its items, in order.
    pub items: Vec<SubItem<P>>,
}

impl<P: PartialEq> SubMenu<P> {
    /// Whether `pick` is one of its items.
    pub fn offers(&self, pick: &P) -> bool {
        self.items.iter().any(|item| item.pick == *pick)
    }
}
