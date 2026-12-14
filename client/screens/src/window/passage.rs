//! Text selected where no timeline holds it: a channel's topic opened whole and a person's bio. Both are bodies of
//! words the timeline's selection reads ([`crate::selecting`]), by the passage that holds them, and each is read live
//! from where it is shown, so a selection goes with its dialog or card, and with the words it was made in.

use super::*;
use crate::discussion::CodeCopy;
use crate::selecting::{Laying, Spot};
use chat::Body;
use std::time::Instant;
use terms::MemberId;

/// A body of words outside the timeline that can be selected, at one server.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Passage {
    /// The topic of a channel, open whole in its dialog.
    Topic(PlaceId, ChannelId),
    /// What a person wrote about themselves, shown on their card or profile.
    Bio(PlaceId, MemberId),
}

impl Passage {
    /// The server it is at.
    fn place(&self) -> PlaceId {
        match self {
            Passage::Topic(place, _) | Passage::Bio(place, _) => *place,
        }
    }
}

/// What is done to a passage.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PassageMessage {
    /// The pointer went down at `spot` in `passage`: a caret, or a word or a paragraph on a second or third press.
    Pressed {
        /// The passage pressed.
        passage: Passage,
        /// Where in its text.
        spot: Spot,
    },
    /// The pointer moved to `spot` with the press held.
    Dragged(Spot),
    /// The press was let go.
    Released,
    /// Copy was asked for with a passage in focus.
    Copy,
    /// The copy button of `passage`'s `block`th code block, from its words' start, was pressed.
    CopyCode {
        /// The passage.
        passage: Passage,
        /// Which of its code blocks.
        block: usize,
    },
}

impl Window {
    /// The words `passage` shows now; none where it is not on show, or says nothing.
    fn passage_text(&self, passage: &Passage) -> Option<String> {
        match passage {
            Passage::Topic(place, channel) => {
                let shown = self.topic_dialog().filter(|shown| shown.place == *place && shown.channel == channel)?;
                Some(shown.topic.to_owned())
            }
            Passage::Bio(place, user) => {
                let cards = [self.person(), self.you(), self.profile_dialog().map(|shown| shown.card)];
                cards
                    .into_iter()
                    .flatten()
                    .find(|card| card.open.place == *place && card.open.user_id == *user)
                    .and_then(|card| match card.profile {
                        CardProfile::Shown { bio, .. } => bio.filter(|bio| !bio.trim().is_empty()),
                        CardProfile::Loading | CardProfile::Failed(_) => None,
                    })
            }
        }
    }

    /// Runs `then` with how `passage`'s words are laid out here: every spoiler closed, each custom emoji with its
    /// picture or not as its server has it, each time token said by the clock.
    fn laid<R>(&self, passage: &Passage, then: impl FnOnce(&Laying<'_>) -> R) -> R {
        let place = self.place(passage.place());
        let pictured = |emoji: &chat::EmojiId| place.is_some_and(|place| place.emoji_picture(emoji).is_some());
        then(&Laying { revealed: &|_| false, pictured: &pictured, time: &|time| self.time_said(time) })
    }

    /// A passage was pressed, dragged over, let go or copied.
    pub(super) fn on_passage(&mut self, message: PassageMessage, at: Moment) -> Vec<Ask> {
        let mut selecting = std::mem::take(&mut self.desk.passage);
        match message {
            PassageMessage::Pressed { passage, spot } => {
                let body = self.passage_text(&passage).map(Body::plain);
                self.laid(&passage.clone(), |laying| selecting.pressed(passage, body.as_ref(), spot, at.now, laying));
            }
            PassageMessage::Dragged(spot) => {
                if let Some(passage) = selecting.key().cloned() {
                    self.laid(&passage, |laying| selecting.dragged(spot, laying));
                }
            }
            PassageMessage::CopyCode { passage, block } => {
                self.desk.passage = selecting;
                return self.copy_passage_code(passage, block);
            }
            PassageMessage::Released => selecting.released(),
            PassageMessage::Copy => {
                let copied = selecting.key().and_then(|passage| {
                    let text = self.laid(passage, |laying| selecting.copied(laying))?;
                    Some((passage.place(), text))
                });
                if let Some((place, text)) = copied {
                    self.desk.copying =
                        Some(Copying { place: Some(place), text: Secret::new(text), what: Copied::Message });
                }
            }
        }
        self.desk.passage = selecting;
        Vec::new()
    }

    /// The copy button of `passage`'s `block`th code block was pressed: its text goes on the clipboard, which the
    /// button says once it went.
    pub(super) fn copy_passage_code(&mut self, passage: Passage, block: usize) -> Vec<Ask> {
        let text = self.passage_text(&passage).and_then(|words| Body::plain(words).code_block(block));
        if let Some(text) = text {
            let place = passage.place();
            self.desk.copying =
                Some(Copying { place: Some(place), text: Secret::new(text), what: Copied::PassageCode });
            self.desk.passage_code = Some(CodeCopy::asked(passage, block));
        }
        Vec::new()
    }

    /// The clipboard took, or did not take, the code block last asked for at `now`.
    pub(super) fn passage_code_done(&mut self, done: bool, now: Instant) {
        self.desk.passage_code = self.desk.passage_code.take().and_then(|copy| copy.taken(done, now));
    }

    /// Which of `passage`'s code blocks has a copy button that says it copied at `now`, by its place from the words'
    /// start.
    pub fn passage_code_copied(&self, passage: &Passage, now: Instant) -> Option<usize> {
        self.desk.passage_code.as_ref()?.copied(passage, now)
    }

    /// When a passage's code block copy button stops saying it copied, which the window wakes for.
    pub(super) fn passage_code_due(&self) -> Option<Instant> {
        self.desk.passage_code.as_ref()?.due()
    }

    /// The passage holding the selection or its caret.
    pub fn passage_held(&self) -> Option<&Passage> {
        self.desk.passage.key()
    }

    /// The selected range of `passage`'s words, in bytes of its flow, for the front end to paint; none where nothing
    /// in it is selected.
    pub fn passage_selection(&self, passage: &Passage) -> Option<std::ops::Range<usize>> {
        self.laid(passage, |laying| self.desk.passage.range_in(passage, laying))
    }

    /// What was shown changed: a selection goes where its passage is no longer on show or its words are not the ones
    /// it was made in.
    pub(super) fn passage_checked(&mut self) {
        if let Some(shown) = self.desk.passage_code.as_ref().map(|copy| copy.of().clone())
            && self.passage_text(&shown).is_none()
        {
            self.desk.passage_code = None;
        }
        if !self.desk.passage.is_held() {
            return;
        }
        let mut selecting = std::mem::take(&mut self.desk.passage);
        selecting.checked(|passage| self.passage_text(passage).map(Body::plain));
        self.desk.passage = selecting;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::harness::{Clock, chatting, general_topic, member, people_listed, tell};
    use design::DOUBLE_PRESS_WITHIN;
    use proto::chatkord_v1 as wire;
    use std::time::Instant;

    /// A spot in `Plans, **games**\nand more`'s plain text, the word and the paragraph around the second line's word.
    fn spot(at: usize, word: std::ops::Range<usize>) -> Spot {
        Spot { at, word, paragraph: 0..32 }
    }

    fn say(window: &mut Window, clock: &Clock, message: PassageMessage) {
        window.update(Message::Passage(message), clock.at());
    }

    fn press(window: &mut Window, clock: &Clock, passage: &Passage, at: Spot) {
        say(window, clock, PassageMessage::Pressed { passage: passage.clone(), spot: at });
    }

    fn topic_open(clock: &Clock) -> (Window, PlaceId, Passage) {
        let (mut window, owls) = chatting(clock);
        general_topic(&mut window, clock, owls, Some("Plans, games\nand more"), 1);
        window.update(Message::OpenTopic(owls), clock.at());
        let channel = window.topic_dialog().expect("open").channel.clone();
        (window, owls, Passage::Topic(owls, channel))
    }

    #[test]
    fn the_topic_dialogs_text_is_selected_by_a_drag_and_a_double_press_and_copies_what_is_selected() {
        let mut clock = Clock(Instant::now());
        let (mut window, _, topic) = topic_open(&clock);
        press(&mut window, &clock, &topic, spot(0, 0..5));
        assert_eq!(window.passage_selection(&topic), None, "a press is a caret");
        say(&mut window, &clock, PassageMessage::Copy);
        assert_eq!(window.copying(), None, "a caret copies nothing");
        say(&mut window, &clock, PassageMessage::Dragged(spot(5, 0..5)));
        say(&mut window, &clock, PassageMessage::Released);
        assert_eq!(window.passage_selection(&topic), Some(0..5));
        say(&mut window, &clock, PassageMessage::Copy);
        assert_eq!(window.copying(), Some("Plans"));
        clock.pass(DOUBLE_PRESS_WITHIN * 2);
        press(&mut window, &clock, &topic, spot(15, 13..16));
        clock.pass(DOUBLE_PRESS_WITHIN / 2);
        press(&mut window, &clock, &topic, spot(15, 13..16));
        assert_eq!(window.passage_selection(&topic), Some(13..16), "a double press selects the word");
        say(&mut window, &clock, PassageMessage::Copy);
        assert_eq!(window.copying(), Some("and"));
    }

    #[test]
    fn a_topic_selection_goes_with_its_dialog_or_its_words() {
        let clock = Clock(Instant::now());
        let (mut window, owls, topic) = topic_open(&clock);
        press(&mut window, &clock, &topic, spot(0, 0..5));
        say(&mut window, &clock, PassageMessage::Dragged(spot(5, 0..5)));
        assert!(window.passage_selection(&topic).is_some());
        general_topic(&mut window, &clock, owls, Some("Other plans"), 2);
        assert_eq!(window.passage_selection(&topic), None, "the topic changed under it");
        press(&mut window, &clock, &topic, spot(0, 0..5));
        say(&mut window, &clock, PassageMessage::Dragged(spot(5, 0..5)));
        window.update(Message::Home, clock.at());
        window.update(Message::Rail(owls), clock.at());
        window.update(Message::OpenTopic(owls), clock.at());
        assert_eq!(window.passage_selection(&topic), None, "closed, it let go");
        say(&mut window, &clock, PassageMessage::Copy);
        assert_eq!(window.copying(), None);
    }

    fn bio_told(window: &mut Window, clock: &Clock, owls: PlaceId, bio: &str) {
        let profile = wire::Profile { bio: Some(bio.into()), ..Default::default() };
        let told = place::PeopleMessage::Profile { user_id: member("bo"), answer: Ok(profile) };
        tell(window, clock, owls, place::Message::People(told));
    }

    #[test]
    fn a_code_block_in_a_topic_or_a_bio_copies_its_text_and_says_so_for_two_seconds() {
        let clock = Clock(Instant::now());
        let (mut window, owls) = chatting(&clock);
        people_listed(&mut window, &clock, owls);
        window.update(Message::Person(owls, member("bo"), PersonFrom::Members), clock.at());
        bio_told(&mut window, &clock, owls, "```rs\nlet a;\n```\nand\n```\nmake\n```");
        let bio = Passage::Bio(owls, member("bo"));
        say(&mut window, &clock, PassageMessage::CopyCode { passage: bio.clone(), block: 1 });
        assert_eq!(window.copying(), Some("make"));
        assert_eq!(window.passage_code_copied(&bio, clock.0), None, "not until it went");
        let todo = window.update(Message::Copied(Ok(())), clock.at());
        let later = clock.0 + std::time::Duration::from_secs(2);
        assert_eq!(window.passage_code_copied(&bio, clock.0), Some(1));
        assert!(todo.iter().any(|ask| matches!(ask, Ask::WakeAt(when) if *when == later)), "woken then: {todo:?}");
        assert_eq!(window.passage_code_copied(&bio, later), None, "two seconds");
        say(&mut window, &clock, PassageMessage::CopyCode { passage: bio.clone(), block: 5 });
        assert_eq!(window.copying(), None, "no such block copies nothing");
        let (mut window, _, topic) = topic_open(&clock);
        say(&mut window, &clock, PassageMessage::CopyCode { passage: topic.clone(), block: 0 });
        assert_eq!(window.copying(), None, "a topic with no code block");
        let (owls, channel) = (
            match &topic {
                Passage::Topic(place, _) => *place,
                Passage::Bio(place, _) => *place,
            },
            window.topic_dialog().expect("open").channel.clone(),
        );
        general_topic(&mut window, &clock, owls, Some("Run `x`\n```\nmake\n```"), 2);
        say(&mut window, &clock, PassageMessage::CopyCode { passage: Passage::Topic(owls, channel), block: 0 });
        assert_eq!(window.copying(), Some("make"));
    }

    #[test]
    fn a_bio_on_a_card_is_selected_and_copied_and_goes_with_the_card_or_the_bio() {
        let clock = Clock(Instant::now());
        let (mut window, owls) = chatting(&clock);
        people_listed(&mut window, &clock, owls);
        window.update(Message::Person(owls, member("bo"), PersonFrom::Members), clock.at());
        bio_told(&mut window, &clock, owls, "Plays at night");
        let bio = Passage::Bio(owls, member("bo"));
        press(&mut window, &clock, &bio, spot(6, 0..5));
        say(&mut window, &clock, PassageMessage::Dragged(spot(8, 0..5)));
        assert_eq!(window.passage_selection(&bio), Some(6..8));
        say(&mut window, &clock, PassageMessage::Copy);
        assert_eq!(window.copying(), Some("at"));
        bio_told(&mut window, &clock, owls, "Plays by day");
        assert_eq!(window.passage_selection(&bio), None, "the bio was written again");
        press(&mut window, &clock, &bio, spot(6, 0..5));
        say(&mut window, &clock, PassageMessage::Dragged(spot(8, 0..5)));
        window.update(Message::PersonCardPick(PersonCardPick::Profile), clock.at());
        assert!(window.person().is_none() && window.profile_dialog().is_some());
        assert_eq!(window.passage_selection(&bio), Some(6..8), "the dialog shows the same bio");
        window.update(Message::Dialog(DialogMessage::Cancel), clock.at());
        assert_eq!(window.passage_selection(&bio), None, "no card shows it: it let go");
    }
}
