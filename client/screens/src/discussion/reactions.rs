//! Reacting to a message, and what this account has reacted with.

use super::*;
use crate::place::ops;

/// Which way a reaction's count moved at the last telling, which way its chip's count slides for it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CountMove {
    /// One more person reacted: the count slides up.
    Grew,
    /// One less: it slides down.
    Shrank,
}

impl Discussion {
    /// Which way each of `after`'s reaction counts moved against `before`'s, by emoji: counts that are new to the
    /// message or unchanged move nothing.
    fn count_moves(before: Option<&chat::Message>, after: &chat::Message) -> Vec<(chat::ReactionEmoji, CountMove)> {
        let Some(before) = before else { return Vec::new() };
        after
            .reactions
            .iter()
            .filter_map(|after| {
                let was = before.reactions.iter().find(|held| held.emoji == after.emoji)?;
                match after.count.cmp(&was.count) {
                    std::cmp::Ordering::Greater => Some((after.emoji.clone(), CountMove::Grew)),
                    std::cmp::Ordering::Less => Some((after.emoji.clone(), CountMove::Shrank)),
                    std::cmp::Ordering::Equal => None,
                }
            })
            .collect()
    }

    /// A message was told: the moves its counts made replace the ones it had, so each chip slides once, the way the
    /// count just moved.
    pub(super) fn record_moves(&mut self, message: &chat::Message, moves: Vec<(chat::ReactionEmoji, CountMove)>) {
        self.moves.retain(|(held, _), _| *held != message.id);
        for (emoji, moved) in moves {
            self.moves.insert((message.id.clone(), emoji), moved);
        }
    }

    /// Which way `message`'s reaction counts would move against the ones held: nothing, while its first page is still
    /// on its way.
    pub(super) fn moves_for(&self, message: &chat::Message) -> Vec<(chat::ReactionEmoji, CountMove)> {
        match &self.history {
            History::Ready(read) => Self::count_moves(read.get(&message.id), message),
            History::Loading { .. } | History::Failed(_) => Vec::new(),
        }
    }
}

pub(super) fn reactions_of_yours(
    open: &mut Discussion,
    message: MessageId,
    revision: u64,
    mine: Vec<chat::ReactionEmoji>,
) -> Vec<Ask> {
    open.own_reactions(message, revision, mine);
    Vec::new()
}

pub(super) fn react(open: &mut Discussion, id: &MessageId, emoji: &chat::ReactionEmoji, grants: Grants) -> Vec<Ask> {
    let message = open.timeline().and_then(|timeline| timeline.get(id)).filter(|m| !m.deleted());
    match message {
        Some(message) if !open.reacted(message, emoji) && may_react(message, emoji, grants) => {
            vec![ops::react(id, emoji, true)]
        }
        Some(_) | None => Vec::new(),
    }
}

pub(super) fn toggle_reaction(
    open: &mut Discussion,
    id: &MessageId,
    emoji: &chat::ReactionEmoji,
    grants: Grants,
) -> ControlFlow<Vec<Ask>, Vec<Ask>> {
    let message = open.timeline().and_then(|timeline| timeline.get(id)).filter(|m| !m.deleted());
    let Some(message) = message else { return ControlFlow::Break(Vec::new()) };
    let add = !open.reacted(message, emoji);
    if add && !may_react(message, emoji, grants) {
        return ControlFlow::Break(Vec::new());
    }
    let revision = message.revision;
    if add {
        open.shown_mine(id, revision, emoji.clone());
    } else {
        let mut mine = open.mine.get(id).map(|(_, mine)| mine.clone()).unwrap_or_default();
        mine.retain(|held| held != emoji);
        open.mine.insert(id.clone(), (revision, mine));
    }
    ControlFlow::Continue(vec![ops::react(id, emoji, add)])
}

pub(super) fn answered(open: &mut Discussion, answer: Result<(), LinkError>) -> Vec<Ask> {
    if let Err(failed) = answer {
        open.refused = Some(failed);
    }
    Vec::new()
}

#[cfg(test)]
mod tests {
    use super::CountMove;
    use crate::harness::{Clock, chatting, message_id, said, tell, told};
    use crate::window::Window;
    use std::time::Instant;

    #[test]
    fn a_count_that_grows_slides_up_and_one_that_shrinks_down() {
        let clock = Clock(Instant::now());
        let (mut window, owls) = chatting(&clock);
        let (joined, dice) = (chat::ReactionEmoji::Unicode("👍".into()), chat::ReactionEmoji::Unicode("🎲".into()));
        let reacted = |place, revision, counts: &[(&chat::ReactionEmoji, u32)]| {
            let mut message = said(place, revision, "grace", "still here?");
            message.reactions =
                counts.iter().map(|(emoji, count)| chat::Reaction { emoji: (*emoji).clone(), count: *count }).collect();
            message
        };
        let moved = |window: &Window, emoji: &chat::ReactionEmoji| {
            window.places()[0].discussion().unwrap().count_moved(&message_id(2), emoji)
        };
        tell(&mut window, &clock, owls, told(reacted(2, 9, &[(&joined, 3)])));
        assert_eq!(moved(&window, &joined), None, "it came in as it is: it has not moved");
        tell(&mut window, &clock, owls, told(reacted(2, 10, &[(&joined, 4), (&dice, 1)])));
        assert_eq!(moved(&window, &joined), Some(CountMove::Grew), "one more joined: up");
        assert_eq!(moved(&window, &dice), None, "a chip new to the message slides nothing");
        tell(&mut window, &clock, owls, told(reacted(2, 11, &[(&joined, 3)])));
        assert_eq!(moved(&window, &joined), Some(CountMove::Shrank), "one less: down");
        assert_eq!(moved(&window, &dice), None, "its emoji is gone, and its move with it");
    }
}
