//! Text selected inside one message: kept as byte offsets into the body's flow, never points, so a resize or a scroll
//! keeps it, with the clicks that place, widen and extend it counted here.

use super::*;
use chat::{Around, Body, EmojiId, Flow, Time, TimeSaid};
use design::DOUBLE_PRESS_WITHIN;
use std::ops::Range;

/// Where the pointer is in a message's text, as the front end's layout finds it: offsets into [`Flow::text`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Spot {
    /// The offset the pointer is nearest.
    pub at: usize,
    /// The word around it.
    pub word: Range<usize>,
    /// The paragraph around it: the stretch between line breaks.
    pub paragraph: Range<usize>,
}

/// What a press selects, and by what a drag extends it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum By {
    /// A first press: a caret, which a drag extends by characters.
    Characters,
    /// A second press: the word.
    Words,
    /// A third press: the paragraph.
    Paragraphs,
}

impl By {
    /// What a press soon after one that made `self` makes: a fourth press begins again.
    fn next(self) -> By {
        match self {
            By::Characters => By::Words,
            By::Words => By::Paragraphs,
            By::Paragraphs => By::Characters,
        }
    }
}

#[derive(Clone, Debug)]
struct Held {
    row: RowKey,
    message: MessageId,
    /// The body it was made in, so an edit of the message lets it go.
    body: Body,
    /// The text of the flow it was made in, so a custom emoji's picture coming or going, which moves the offsets,
    /// lets it go.
    text: String,
    by: By,
    /// What the press selected, which a drag by words or paragraphs keeps whole.
    unit: Range<usize>,
    anchor: usize,
    focus: usize,
    dragging: bool,
}

#[derive(Clone, Debug)]
struct Click {
    row: RowKey,
    at: Instant,
    by: By,
}

/// The selection in a discussion, and the last press that counts toward a double or a triple.
#[derive(Clone, Debug, Default)]
pub(super) struct Selecting {
    held: Option<Held>,
    last: Option<Click>,
}

/// `body` as laid out with each custom emoji `pictured` or not and each time token said as `time` says it, in what is
/// shown of it only so far as its text and offsets go, which no spoiler changes.
fn flowed(
    body: &Body,
    revealed: &dyn Fn(chat::SpoilerId) -> bool,
    pictured: &dyn Fn(&EmojiId) -> bool,
    time: &dyn Fn(Time) -> Option<TimeSaid>,
) -> Flow {
    Flow::new(body, &Around { opens: &|_| false, colour: &|_| None, revealed, pictured, hidden: "", time })
}

/// The selection a drag to `to` makes of one that began as `unit`, by words or paragraphs: whole units either side.
fn extended(unit: &Range<usize>, to: Range<usize>) -> (usize, usize) {
    if to.start < unit.start { (unit.end, to.start) } else { (unit.start, to.end.max(unit.end)) }
}

impl Discussion {
    /// The message a row is, if it is a message still held.
    fn message_of(&self, row: &RowKey) -> Option<&chat::Message> {
        match row {
            RowKey::Message(place) => self.timeline()?.at(*place),
            RowKey::Day(_) => None,
        }
    }

    /// The selected range of `row`'s text, in bytes of its [`Flow::text`] with each custom emoji `pictured` or not,
    /// and in order; none where nothing in it is selected, or it was selected in a flow that is not this one.
    pub fn selection_in(
        &self,
        row: &RowKey,
        pictured: &dyn Fn(&EmojiId) -> bool,
        time: &dyn Fn(Time) -> Option<TimeSaid>,
    ) -> Option<Range<usize>> {
        let held = self.selecting.held.as_ref().filter(|held| &held.row == row && held.anchor != held.focus)?;
        let flow = flowed(&held.body, &|spoiler| self.revealed(&held.message, spoiler), pictured, time);
        (flow.text() == held.text).then(|| held.anchor.min(held.focus)..held.anchor.max(held.focus))
    }

    /// What copying the selection puts on the clipboard, each custom emoji `pictured` or not; none where nothing is
    /// selected.
    pub fn selected_text(
        &self,
        pictured: &dyn Fn(&EmojiId) -> bool,
        time: &dyn Fn(Time) -> Option<TimeSaid>,
    ) -> Option<String> {
        let held = self.selecting.held.as_ref()?;
        let range = self.selection_in(&held.row, pictured, time)?;
        Some(flowed(&held.body, &|spoiler| self.revealed(&held.message, spoiler), pictured, time).copy(range))
    }

    /// A press at `spot` on `row`, `now`: it places the caret, selects the word or the paragraph, by how many presses
    /// of the same row came within [`DOUBLE_PRESS_WITHIN`] of each other, and begins a drag; offsets are in the flow
    /// with each custom emoji `pictured` or not and each time token said as `time` says it.
    pub(super) fn pressed(
        &mut self,
        row: RowKey,
        spot: Spot,
        now: Instant,
        pictured: &dyn Fn(&EmojiId) -> bool,
        time: &dyn Fn(Time) -> Option<TimeSaid>,
    ) {
        self.menu = None;
        let held = self.message_of(&row).and_then(|message| {
            let body = message.body.clone()?;
            let flow = flowed(&body, &|spoiler| self.revealed(&message.id, spoiler), pictured, time);
            let by = match &self.selecting.last {
                Some(last) if last.row == row && now.saturating_duration_since(last.at) <= DOUBLE_PRESS_WITHIN => {
                    last.by.next()
                }
                _ => By::Characters,
            };
            let at = flow.snapped(spot.at..spot.at).start;
            let unit = match by {
                By::Characters => at..at,
                By::Words => flow.snapped(spot.word),
                By::Paragraphs => flow.snapped(spot.paragraph),
            };
            Some((
                by,
                Held {
                    row: row.clone(),
                    message: message.id.clone(),
                    body,
                    text: flow.text().to_owned(),
                    by,
                    anchor: unit.start,
                    focus: unit.end,
                    unit,
                    dragging: true,
                },
            ))
        });
        match held {
            Some((by, held)) => {
                self.selecting = Selecting { held: Some(held), last: Some(Click { row, at: now, by }) };
            }
            None => self.selecting = Selecting::default(),
        }
    }

    /// The pointer dragged to `spot` with the press held: the selection reaches it, by what the press selected.
    pub(super) fn dragged(
        &mut self,
        spot: Spot,
        pictured: &dyn Fn(&EmojiId) -> bool,
        time: &dyn Fn(Time) -> Option<TimeSaid>,
    ) {
        let Some(held) = self.selecting.held.as_ref().filter(|held| held.dragging) else { return };
        let flow = flowed(&held.body, &|spoiler| self.revealed(&held.message, spoiler), pictured, time);
        if flow.text() != held.text {
            self.selecting.held = None;
            return;
        }
        let (anchor, focus) = match held.by {
            By::Characters => (held.anchor, flow.snapped(spot.at..spot.at).start),
            By::Words => extended(&held.unit, flow.snapped(spot.word)),
            By::Paragraphs => extended(&held.unit, flow.snapped(spot.paragraph)),
        };
        if let Some(held) = self.selecting.held.as_mut() {
            (held.anchor, held.focus) = (anchor, focus);
        }
    }

    /// The press let go: the selection stays, and a drag no longer moves it.
    pub(super) fn released(&mut self) {
        if let Some(held) = self.selecting.held.as_mut() {
            held.dragging = false;
        }
    }

    /// The row holding the selection, which the list builds wherever it is scrolled, so the selection outlives it.
    pub(super) fn selected_rows(&self) -> Vec<RowKey> {
        self.selecting.held.iter().map(|held| held.row.clone()).collect()
    }

    /// The timeline changed: the selection goes where its message is no longer held or its body is not the one it was
    /// made in.
    pub(super) fn selection_checked(&mut self) {
        let intact = self.selecting.held.as_ref().is_none_or(|held| {
            self.message_of(&held.row).and_then(|message| message.body.as_ref()) == Some(&held.body)
        });
        if !intact {
            self.selecting = Selecting::default();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::harness::{Clock, chatting, discussion, said, tell, told};
    use crate::place::DiscussionMessage;
    use crate::window::Window;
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
