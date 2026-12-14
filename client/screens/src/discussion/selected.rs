//! The selection in a timeline: which message's text holds it, read through the one selection every body of words
//! shares ([`crate::selecting`]), with a message's spoilers as it has opened them.

use super::*;
use crate::selecting::{Laying, Selecting};
use chat::{Body, EmojiId, Time, TimeSaid};
use std::ops::Range;

/// The selection in a discussion: one message's text at a time, by its row.
pub(super) type Selected = Selecting<RowKey>;

impl Discussion {
    /// The message a row is, if it is a message still held.
    fn message_of(&self, row: &RowKey) -> Option<&chat::Message> {
        match row {
            RowKey::Message(place) => self.timeline()?.at(*place),
            RowKey::Day(_) => None,
        }
    }

    /// Runs `then` with how the text of `row`'s message is laid out, each custom emoji `pictured` or not, each time
    /// token said as `time` says it and its spoilers as the reader has them.
    fn laid<R>(
        &self,
        row: &RowKey,
        pictured: &dyn Fn(&EmojiId) -> bool,
        time: &dyn Fn(Time) -> Option<TimeSaid>,
        then: impl FnOnce(&Laying<'_>) -> R,
    ) -> R {
        let message = self.message_of(row).map(|message| message.id.clone());
        let revealed = |spoiler| message.as_ref().is_some_and(|message| self.revealed(message, spoiler));
        then(&Laying { revealed: &revealed, pictured, time })
    }

    /// The selected range of `row`'s text, in bytes of its [`chat::Flow::text`] with each custom emoji `pictured` or
    /// not, and in order; none where nothing in it is selected, or it was selected in a flow that is not this one.
    pub fn selection_in(
        &self,
        row: &RowKey,
        pictured: &dyn Fn(&EmojiId) -> bool,
        time: &dyn Fn(Time) -> Option<TimeSaid>,
    ) -> Option<Range<usize>> {
        self.laid(row, pictured, time, |laying| self.selecting.range_in(row, laying))
    }

    /// What copying the selection puts on the clipboard, each custom emoji `pictured` or not; none where nothing is
    /// selected.
    pub fn selected_text(
        &self,
        pictured: &dyn Fn(&EmojiId) -> bool,
        time: &dyn Fn(Time) -> Option<TimeSaid>,
    ) -> Option<String> {
        let row = self.selecting.key()?;
        self.laid(row, pictured, time, |laying| self.selecting.copied(laying))
    }

    /// A press at `spot` on `row`, `now`: it places the caret, selects the word or the paragraph, by how many presses
    /// of the same row came within [`design::DOUBLE_PRESS_WITHIN`] of each other, and begins a drag; offsets are in the
    /// flow with each custom emoji `pictured` or not and each time token said as `time` says it.
    pub(super) fn pressed(
        &mut self,
        row: RowKey,
        spot: Spot,
        now: Instant,
        pictured: &dyn Fn(&EmojiId) -> bool,
        time: &dyn Fn(Time) -> Option<TimeSaid>,
    ) {
        self.menu = None;
        let body: Option<Body> = self.message_of(&row).and_then(|message| message.body.clone());
        let mut selecting = std::mem::take(&mut self.selecting);
        let laid_for = row.clone();
        self.laid(&laid_for, pictured, time, |laying| selecting.pressed(row, body.as_ref(), spot, now, laying));
        self.selecting = selecting;
    }

    /// The pointer dragged to `spot` with the press held: the selection reaches it, by what the press selected.
    pub(super) fn dragged(
        &mut self,
        spot: Spot,
        pictured: &dyn Fn(&EmojiId) -> bool,
        time: &dyn Fn(Time) -> Option<TimeSaid>,
    ) {
        let Some(row) = self.selecting.key().cloned() else { return };
        let mut selecting = std::mem::take(&mut self.selecting);
        self.laid(&row, pictured, time, |laying| selecting.dragged(spot, laying));
        self.selecting = selecting;
    }

    /// The press let go: the selection stays, and a drag no longer moves it.
    pub(super) fn released(&mut self) {
        self.selecting.released();
    }

    /// The row holding the selection, which the list builds wherever it is scrolled, so the selection outlives it.
    pub(super) fn selected_rows(&self) -> Vec<RowKey> {
        self.selecting.key().cloned().into_iter().collect()
    }

    /// The timeline changed: the selection goes where its message is no longer held or its body is not the one it was
    /// made in.
    pub(super) fn selection_checked(&mut self) {
        let mut selecting = std::mem::take(&mut self.selecting);
        selecting.checked(|row| self.message_of(row).and_then(|message| message.body.as_ref()));
        self.selecting = selecting;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::harness::{Clock, chatting, discussion, said, tell, told};
    use crate::place::DiscussionMessage;
    use crate::window::Window;
    use design::DOUBLE_PRESS_WITHIN;
    use std::time::Instant;

    use crate::harness::ADA;
    const ROW: RowKey = RowKey::Message(2);

    /// A spot in `one two\nthree`: `at` anywhere, the word and the paragraph around the second word.
    fn spot(at: usize) -> Spot {
        Spot { at, word: 4..7, paragraph: 0..7 }
    }

    fn press(window: &mut Window, clock: &Clock, owls: crate::place::PlaceId, row: RowKey, spot: Spot) {
        tell(window, clock, owls, discussion(DiscussionMessage::Pressed { row, spot }));
    }

    fn selected(window: &Window, row: &RowKey) -> Option<Range<usize>> {
        let place = &window.places()[0];
        place
            .discussion()
            .and_then(|open| open.selection_in(row, &|emoji| place.emoji_picture(emoji).is_some(), &|_| None))
    }

    fn two_messages() -> (Window, Clock, crate::place::PlaceId) {
        let clock = Clock(Instant::now());
        let (mut window, owls) = chatting(&clock);
        tell(&mut window, &clock, owls, told(said(2, 6, ADA, "one two\nthree")));
        (window, clock, owls)
    }

    #[test]
    fn presses_in_quick_succession_on_a_row_count_to_a_word_then_a_paragraph_then_begin_again() {
        let (mut window, mut clock, owls) = two_messages();
        press(&mut window, &clock, owls, ROW, spot(5));
        assert_eq!(selected(&window, &ROW), None, "one press is a caret");
        clock.pass(DOUBLE_PRESS_WITHIN / 2);
        press(&mut window, &clock, owls, ROW, spot(5));
        assert_eq!(selected(&window, &ROW), Some(4..7), "two select the word");
        clock.pass(DOUBLE_PRESS_WITHIN / 2);
        press(&mut window, &clock, owls, ROW, spot(5));
        assert_eq!(selected(&window, &ROW), Some(0..7), "three the paragraph");
        clock.pass(DOUBLE_PRESS_WITHIN / 2);
        press(&mut window, &clock, owls, ROW, spot(5));
        assert_eq!(selected(&window, &ROW), None, "a fourth begins again");
    }

    #[test]
    fn a_press_after_the_interval_or_on_another_row_is_a_first() {
        let (mut window, mut clock, owls) = two_messages();
        press(&mut window, &clock, owls, ROW, spot(5));
        clock.pass(DOUBLE_PRESS_WITHIN * 2);
        press(&mut window, &clock, owls, ROW, spot(5));
        assert_eq!(selected(&window, &ROW), None, "too late to be a double");
        clock.pass(DOUBLE_PRESS_WITHIN / 2);
        press(&mut window, &clock, owls, RowKey::Message(1), Spot { at: 1, word: 0..5, paragraph: 0..5 });
        assert_eq!(selected(&window, &RowKey::Message(1)), None, "another row's first press");
        clock.pass(DOUBLE_PRESS_WITHIN / 2);
        press(&mut window, &clock, owls, ROW, spot(5));
        press(&mut window, &clock, owls, RowKey::Message(1), spot(1));
        assert_eq!(selected(&window, &ROW), None, "a press on another row moves the selection there");
    }

    #[test]
    fn a_drag_extends_from_the_anchor_by_characters_and_stops_when_released() {
        let (mut window, clock, owls) = two_messages();
        press(&mut window, &clock, owls, ROW, spot(5));
        tell(&mut window, &clock, owls, discussion(DiscussionMessage::Dragged(spot(9))));
        assert_eq!(selected(&window, &ROW), Some(5..9));
        tell(&mut window, &clock, owls, discussion(DiscussionMessage::Dragged(spot(2))));
        assert_eq!(selected(&window, &ROW), Some(2..5), "back past the anchor");
        tell(&mut window, &clock, owls, discussion(DiscussionMessage::Released));
        tell(&mut window, &clock, owls, discussion(DiscussionMessage::Dragged(spot(11))));
        assert_eq!(selected(&window, &ROW), Some(2..5), "released");
    }

    #[test]
    fn a_drag_after_a_double_press_extends_by_words() {
        let (mut window, mut clock, owls) = two_messages();
        press(&mut window, &clock, owls, ROW, spot(5));
        clock.pass(DOUBLE_PRESS_WITHIN / 2);
        press(&mut window, &clock, owls, ROW, spot(5));
        let word = |at, word| Spot { at, word, paragraph: 0..13 };
        tell(&mut window, &clock, owls, discussion(DiscussionMessage::Dragged(word(11, 8..13))));
        assert_eq!(selected(&window, &ROW), Some(4..13));
        tell(&mut window, &clock, owls, discussion(DiscussionMessage::Dragged(word(1, 0..3))));
        assert_eq!(selected(&window, &ROW), Some(0..7), "the pressed word stays whole");
    }

    #[test]
    fn copy_writes_an_emoji_inside_the_selection_as_its_name_or_its_picture_and_nothing_where_none_is_selected() {
        use crate::{EmojiMessage, ServerEmoji, ServerMessage};
        let (mut window, mut clock, owls) = two_messages();
        let owl = chat::EmojiId::parse("e-owl").unwrap();
        let file = proto::files::FileId::from_bytes([5; proto::files::FileId::LEN]);
        let added =
            ServerEmoji { id: owl.clone(), name: proto::rules::emoji_name("owl").unwrap(), file, made_by: None };
        tell(&mut window, &clock, owls, crate::PlaceMessage::Emoji(EmojiMessage::Added(added)));
        let mut with_emoji = said(3, 7, ADA, "");
        let mark = chat::Mark { range: 0..5, kind: chat::MarkKind::CustomEmoji(owl) };
        with_emoji.body = Some(chat::Body::new(":owl:one two", vec![mark]).unwrap());
        tell(&mut window, &clock, owls, told(with_emoji));
        tell(&mut window, &clock, owls, discussion(DiscussionMessage::CopySelection));
        assert_eq!(window.copying(), None);
        let row = RowKey::Message(3);
        let select = |window: &mut Window, clock: &Clock, to: usize| {
            press(window, clock, owls, row.clone(), spot(0));
            tell(window, clock, owls, discussion(DiscussionMessage::Dragged(spot(to))));
            tell(window, clock, owls, discussion(DiscussionMessage::CopySelection));
        };

        select(&mut window, &clock, 8);
        assert_eq!(selected(&window, &row), Some(0..8), "no picture held: the name is words");
        assert_eq!(window.copying(), Some(":owl:one"));

        tell(&mut window, &clock, owls, crate::PlaceMessage::Server(ServerMessage::FileReady(file)));
        assert_eq!(selected(&window, &row), None, "the picture moved every offset after it");
        clock.pass(DOUBLE_PRESS_WITHIN * 2);
        select(&mut window, &clock, 3);
        assert_eq!(selected(&window, &row), Some(0..3), "the picture held: an object with no text");
        assert_eq!(window.copying(), Some(":owl:one"));
    }

    #[test]
    fn a_message_holding_a_time_token_is_selected_in_the_flow_the_reader_sees() {
        let (mut window, clock, owls) = two_messages();
        tell(&mut window, &clock, owls, told(said(2, 9, ADA, "at <t:1618936830:t> ok")));
        press(&mut window, &clock, owls, ROW, spot(0));
        tell(&mut window, &clock, owls, discussion(DiscussionMessage::Dragged(spot(14))));
        let place = &window.places()[0];
        let open = place.discussion().unwrap();
        let said = |time| window.time_said(time);
        let pictured = |_: &EmojiId| true;
        assert_eq!(open.selection_in(&ROW, &pictured, &said), Some(0..13));
        assert_eq!(open.selected_text(&pictured, &said).as_deref(), Some("at 4:40 PM ok"));
        assert_eq!(open.selection_in(&ROW, &pictured, &|_| None), None, "a flow that is not the one it was made in");
    }

    #[test]
    fn a_relative_time_token_wakes_the_window_at_the_second_it_says_something_else() {
        let (mut window, mut clock, owls) = two_messages();
        let wall = clock.at().wall;
        let token = Time { seconds: wall - 100, style: chat::TimeStyle::Relative };
        let todo = tell(&mut window, &clock, owls, told(said(2, 9, ADA, &format!("since <t:{}:R>", token.seconds))));
        let due = clock.0 + std::time::Duration::from_secs(20);
        assert!(todo.iter().any(|done| matches!(done, crate::Ask::WakeAt(when) if *when == due)), "{todo:?}");
        assert_eq!(window.time_said(token).map(|said| said.text).as_deref(), Some("1 minute ago"));
        clock.pass(std::time::Duration::from_secs(20));
        let later = crate::Moment { wall: wall + 20, ..clock.at() };
        let rows = window.rows_revision();
        window.update(crate::WindowMessage::Tick, later);
        assert_ne!(window.rows_revision(), rows, "the rows are built again");
        assert_eq!(window.time_said(token).map(|said| said.text).as_deref(), Some("2 minutes ago"));
    }

    #[test]
    fn a_message_edited_or_gone_lets_its_selection_go() {
        let (mut window, clock, owls) = two_messages();
        press(&mut window, &clock, owls, ROW, spot(0));
        tell(&mut window, &clock, owls, discussion(DiscussionMessage::Dragged(spot(3))));
        assert_eq!(selected(&window, &ROW), Some(0..3));
        tell(&mut window, &clock, owls, told(said(1, 8, ADA, "elsewhere")));
        assert_eq!(selected(&window, &ROW), Some(0..3), "another message changing leaves it");
        tell(&mut window, &clock, owls, told(said(2, 9, ADA, "one two three")));
        assert_eq!(selected(&window, &ROW), None, "its own body changed");
    }
}
