//! The emoji this device picked lately, latest first, and the skin tone the picker shows
//! hands in.

use chat::ReactionEmoji;
use chat::emoji::SkinTone;

/// How many emoji the picker's Recent keeps: three rows of its grid.
pub const RECENT_EMOJI: usize = 3 * design::EMOJI_GRID_COLUMNS;

/// How many emoji the bar over a message offers to react with at once.
pub(crate) const QUICK_REACTIONS: usize = 3;
/// What the bar offers while little was picked: thumbs up, ok hand, party popper, red heart.
const QUICK_DEFAULTS: [&str; 4] = ["\u{1F44D}", "\u{1F44C}", "\u{1F389}", "\u{2764}\u{FE0F}"];

/// What the picker remembers on this device.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EmojiPicks {
    /// Latest first, each once, at most [`RECENT_EMOJI`].
    recent: Vec<ReactionEmoji>,
    /// The tone hands are shown and picked in.
    pub tone: SkinTone,
}

impl Default for EmojiPicks {
    fn default() -> EmojiPicks {
        EmojiPicks { recent: Vec::new(), tone: SkinTone::Default }
    }
}

impl EmojiPicks {
    /// The picks `recent` names, latest first, in `tone`: a repeat after its first is passed over and past the most
    /// the rest go.
    pub fn new(recent: impl IntoIterator<Item = ReactionEmoji>, tone: SkinTone) -> EmojiPicks {
        let mut kept: Vec<ReactionEmoji> = Vec::with_capacity(RECENT_EMOJI);
        for emoji in recent {
            if kept.len() == RECENT_EMOJI {
                break;
            }
            if !kept.contains(&emoji) {
                kept.push(emoji);
            }
        }
        EmojiPicks { recent: kept, tone }
    }

    /// The emoji picked lately, latest first.
    pub fn recent(&self) -> &[ReactionEmoji] {
        &self.recent
    }

    /// The emoji the bar over a message offers to react with: the ones picked lately that `usable` accepts, then
    /// The defaults, each once, [`QUICK_REACTIONS`] at most.
    pub fn quick(&self, usable: impl Fn(&ReactionEmoji) -> bool) -> Vec<ReactionEmoji> {
        let defaults = QUICK_DEFAULTS.iter().map(|glyph| ReactionEmoji::Unicode((*glyph).to_owned()));
        let mut offered: Vec<ReactionEmoji> = Vec::with_capacity(QUICK_REACTIONS);
        for emoji in self.recent.iter().cloned().chain(defaults) {
            if offered.len() == QUICK_REACTIONS {
                break;
            }
            if usable(&emoji) && !offered.contains(&emoji) {
                offered.push(emoji);
            }
        }
        offered
    }

    /// What the debug report may say of the picks: the tone's place in the picker's row, and how many emoji are
    /// remembered, never which.
    pub(crate) fn facts(&self) -> (Option<usize>, usize) {
        let EmojiPicks { recent, tone } = self;
        (chat::emoji::TONES.iter().position(|offered| offered == tone), recent.len())
    }

    /// `emoji` picked now: first in Recent, once.
    pub fn picked(&mut self, emoji: ReactionEmoji) {
        self.recent.retain(|held| *held != emoji);
        self.recent.insert(0, emoji);
        self.recent.truncate(RECENT_EMOJI);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn unicode(glyph: &str) -> ReactionEmoji {
        ReactionEmoji::Unicode(glyph.to_owned())
    }

    #[test]
    fn the_bar_offers_what_was_picked_lately_then_the_defaults_three_at_most() {
        let mut picks = EmojiPicks::default();
        let glyphs =
            |picks: &EmojiPicks, usable: fn(&ReactionEmoji) -> bool| -> Vec<ReactionEmoji> { picks.quick(usable) };
        assert_eq!(
            glyphs(&picks, |_| true),
            vec![unicode("\u{1F44D}"), unicode("\u{1F44C}"), unicode("\u{1F389}")],
            "the defaults while nothing was picked"
        );
        picks.picked(unicode("\u{1F44C}"));
        picks.picked(unicode("x"));
        assert_eq!(glyphs(&picks, |_| true), vec![unicode("x"), unicode("\u{1F44C}"), unicode("\u{1F44D}")]);
        assert_eq!(
            glyphs(&picks, |emoji| *emoji != unicode("x")),
            vec![unicode("\u{1F44C}"), unicode("\u{1F44D}"), unicode("\u{1F389}")],
            "an emoji that cannot be used is passed over"
        );
    }

    #[test]
    fn a_pick_comes_first_once_and_the_oldest_goes_past_the_most() {
        let mut picks = EmojiPicks::default();
        for at in 0..=RECENT_EMOJI {
            picks.picked(unicode(&at.to_string()));
        }
        assert_eq!(picks.recent().len(), RECENT_EMOJI);
        assert_eq!(picks.recent().last(), Some(&unicode("1")), "the first picked went");
        picks.picked(unicode("5"));
        assert_eq!(picks.recent().first(), Some(&unicode("5")));
        assert_eq!(picks.recent().iter().filter(|held| **held == unicode("5")).count(), 1);
    }
}
