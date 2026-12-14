//! A form saved through the window's unsaved-changes bar: the value as the server last said it, the one being edited,
//! and whether a Save is out.

/// A value that can follow the server while it is being edited.
pub trait Merge: Clone + PartialEq {
    /// What the edit becomes when the server's value moved from `was` to `now`: each part edited here stays as edited,
    /// every other part takes `now`'s.
    fn merge(was: &Self, edited: &Self, now: &Self) -> Self;
}

/// A value as the server last said it and as it is being edited.
#[derive(Clone, Debug, PartialEq)]
pub struct Draft<V> {
    saved: V,
    edited: V,
    saving: bool,
}

impl<V: Merge> Draft<V> {
    /// A draft with nothing edited.
    pub(crate) fn new(saved: V) -> Self {
        Draft { edited: saved.clone(), saved, saving: false }
    }

    /// What the server last said.
    pub fn saved(&self) -> &V {
        &self.saved
    }

    /// What is being edited.
    pub fn edited(&self) -> &V {
        &self.edited
    }

    /// Whether the edit differs from what the server said.
    pub fn dirty(&self) -> bool {
        self.edited != self.saved
    }

    /// Whether a Save is out.
    pub fn saving(&self) -> bool {
        self.saving
    }

    /// The edit, while no Save is out: a change made meanwhile would be lost to its answer.
    pub(crate) fn edit(&mut self) -> Option<&mut V> {
        (!self.saving).then_some(&mut self.edited)
    }

    /// Back to what the server said, unless a Save is out.
    pub(crate) fn reset(&mut self) {
        if !self.saving {
            self.edited = self.saved.clone();
        }
    }

    /// The server says the value is now `now`: the parts not edited here follow it.
    pub(crate) fn follow(&mut self, now: V) {
        self.edited = V::merge(&self.saved, &self.edited, &now);
        self.saved = now;
    }

    /// Save pressed: the saved and edited values to build the one edit from, unless nothing changed or a Save is out.
    pub(crate) fn ask(&mut self) -> Option<(&V, &V)> {
        if !self.dirty() || self.saving {
            return None;
        }
        self.saving = true;
        Some((&self.saved, &self.edited))
    }

    /// The answer: taken, the edit is what the server keeps; refused, the edit stays.
    pub(crate) fn answered(&mut self, taken: bool) {
        self.saving = false;
        if taken {
            self.saved = self.edited.clone();
        }
    }
}

/// What the window's bar reads of the open tab's form, and nothing else.
pub(crate) trait Editing {
    /// A save is out: the bar's buttons wait for its answer.
    fn saving(&self) -> bool;
    /// A change not yet saved: the bar shows, and leaving is refused.
    fn unsaved(&self) -> bool;
    /// Back to what the server last said.
    fn reset(&mut self);
    /// The one edit op, unless nothing is to send or a field is out of bounds (which then says so itself).
    fn save(&mut self) -> Option<crate::place::Ask>;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Clone, Debug, PartialEq)]
    struct Two {
        name: String,
        note: String,
    }

    impl Merge for Two {
        fn merge(was: &Self, edited: &Self, now: &Self) -> Self {
            let keep = |was: &String, edited: &String, now: &String| {
                if edited != was { edited.clone() } else { now.clone() }
            };
            Two { name: keep(&was.name, &edited.name, &now.name), note: keep(&was.note, &edited.note, &now.note) }
        }
    }

    fn two(name: &str, note: &str) -> Two {
        Two { name: name.to_owned(), note: note.to_owned() }
    }

    #[test]
    fn a_draft_is_dirty_until_reset_or_saved() {
        let mut draft = Draft::new(two("a", "x"));
        assert!(!draft.dirty());
        if let Some(value) = draft.edit() {
            value.name = "b".to_owned();
        }
        assert!(draft.dirty());
        draft.reset();
        assert!(!draft.dirty());
        if let Some(value) = draft.edit() {
            value.name = "b".to_owned();
        }
        assert!(draft.ask().is_some());
        draft.answered(true);
        assert!(!draft.dirty());
        assert_eq!(draft.saved(), &two("b", "x"));
    }

    #[test]
    fn a_refused_save_keeps_the_edit() {
        let mut draft = Draft::new(two("a", "x"));
        if let Some(value) = draft.edit() {
            value.name = "b".to_owned();
        }
        assert!(draft.ask().is_some());
        draft.answered(false);
        assert!(draft.dirty());
        assert!(!draft.saving());
        assert_eq!(draft.edited(), &two("b", "x"));
        assert_eq!(draft.saved(), &two("a", "x"));
    }

    #[test]
    fn a_change_elsewhere_reaches_the_fields_not_edited_here() {
        let mut draft = Draft::new(two("a", "x"));
        if let Some(value) = draft.edit() {
            value.name = "mine".to_owned();
        }
        draft.follow(two("theirs", "y"));
        assert_eq!(draft.edited(), &two("mine", "y"));
        assert_eq!(draft.saved(), &two("theirs", "y"));
    }

    #[test]
    fn nothing_is_edited_while_a_save_is_out() {
        let mut draft = Draft::new(two("a", "x"));
        if let Some(value) = draft.edit() {
            value.name = "b".to_owned();
        }
        assert!(draft.ask().is_some());
        assert!(draft.edit().is_none());
        assert!(draft.ask().is_none());
        draft.reset();
        assert_eq!(draft.edited(), &two("b", "x"));
    }
}
