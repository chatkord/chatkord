//! A message's words handed to the layout: its body made a flow, held under the row's key, each custom emoji with the
//! slot of its picture, so the view needs only the key and the revision to ask for the pieces at its width.

use crate::flow;
use design::Palette;
use screens::chat::{Around, Body, EmojiId, Flow};

/// A body made ready to lay out.
pub(super) struct Made {
    /// What the layout holds it by.
    pub(super) key: String,
    /// Which of its versions the layout holds.
    pub(super) revision: i32,
    /// The words as a screen reader says them.
    pub(super) said: String,
}

/// `body` as a flow in `around`, held by the layout under `key` with its roles' colours from `palette`; `picture`
/// gives the slot of a custom emoji's picture where it has one.
pub(super) fn made(
    key: String,
    body: &Body,
    around: &Around<'_>,
    palette: &Palette,
    picture: &dyn Fn(&EmojiId) -> Option<i32>,
) -> Made {
    let flow = Flow::new(body, around);
    let said = flow.said().to_owned();
    let pictures = flow.emojis().iter().map(|emoji| picture(&emoji.id)).collect();
    let revision = flow::hold(&key, flow, pictures, around.hidden, palette);
    Made { key, revision, said }
}
