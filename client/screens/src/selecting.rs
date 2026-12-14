//! Text selected inside one body of words, wherever it stands (a message in a timeline, a topic, a bio): kept as byte
//! offsets into the body's flow, never points, so a resize or a scroll keeps it, with the clicks that place, widen and
//! extend it counted here. What holds a selection says which body it is by a key of its own.

use chat::{Around, Body, EmojiId, Flow, SpoilerId, Time, TimeSaid};
use design::DOUBLE_PRESS_WITHIN;
use std::borrow::Borrow;
use std::ops::Range;
use std::time::Instant;

/// Where the pointer is in a body's text, as the front end's layout finds it: offsets into [`Flow::text`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Spot {
    /// The offset the pointer is nearest.
    pub at: usize,
    /// The word around it.
    pub word: Range<usize>,
    /// The paragraph around it: the stretch between line breaks.
    pub paragraph: Range<usize>,
}

/// How a body is laid out for its text and offsets to be found: which spoilers are open, which custom emoji have a
/// picture and how each time token is said. Offsets made in one layout hold in another only where the text is the
/// same.
#[derive(Clone, Copy)]
pub(crate) struct Laying<'a> {
    /// Whether a spoiler is open.
    pub(crate) revealed: &'a dyn Fn(SpoilerId) -> bool,
    /// Whether a custom emoji has its picture.
    pub(crate) pictured: &'a dyn Fn(&EmojiId) -> bool,
    /// What a time token says, as the clock says it.
    pub(crate) time: &'a dyn Fn(Time) -> Option<TimeSaid>,
}

impl Laying<'_> {
    /// `body` as laid out, in what is shown of it only so far as its text and offsets go, which no spoiler changes.
    fn flow(&self, body: &Body) -> Flow {
        let around = Around {
            opens: &|_| false,
            colour: &|_| None,
            revealed: self.revealed,
            pictured: self.pictured,
            hidden: "",
            time: self.time,
        };
        Flow::new(body, &around)
    }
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
struct Held<K> {
    key: K,
    /// The body it was made in, so an edit of it lets it go.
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
struct Click<K> {
    key: K,
    at: Instant,
    by: By,
}

/// The selection among the bodies of words one place holds, one at a time by their `K`, and the last press that
/// counts toward a double or a triple.
#[derive(Clone, Debug)]
pub(crate) struct Selecting<K> {
    held: Option<Held<K>>,
    last: Option<Click<K>>,
}

impl<K> Default for Selecting<K> {
    fn default() -> Self {
        Selecting { held: None, last: None }
    }
}

/// The selection a drag to `to` makes of one that began as `unit`, by words or paragraphs: whole units either side.
fn extended(unit: &Range<usize>, to: Range<usize>) -> (usize, usize) {
    if to.start < unit.start { (unit.end, to.start) } else { (unit.start, to.end.max(unit.end)) }
}

impl<K: Clone + PartialEq> Selecting<K> {
    /// The body holding the selection, or the caret.
    pub(crate) fn key(&self) -> Option<&K> {
        self.held.as_ref().map(|held| &held.key)
    }

    /// Whether a selection or a caret is held.
    pub(crate) fn is_held(&self) -> bool {
        self.held.is_some()
    }

    /// The selected range of `key`'s text, in bytes of its [`Flow::text`] as `laying` lays it out, and in order; none
    /// where nothing in it is selected, or it was selected in a flow that is not this one.
    pub(crate) fn range_in(&self, key: &K, laying: &Laying<'_>) -> Option<Range<usize>> {
        let held = self.held.as_ref().filter(|held| &held.key == key && held.anchor != held.focus)?;
        (laying.flow(&held.body).text() == held.text).then(|| held.anchor.min(held.focus)..held.anchor.max(held.focus))
    }

    /// What copying the selection puts on the clipboard, `laying` being that of the body holding it; none where
    /// nothing is selected.
    pub(crate) fn copied(&self, laying: &Laying<'_>) -> Option<String> {
        let held = self.held.as_ref()?;
        let range = self.range_in(&held.key, laying)?;
        Some(laying.flow(&held.body).copy(range))
    }

    /// A press at `spot` on `key`'s `body`, `now`, read by `laying`: it places the caret, selects the word or the
    /// paragraph, by how many presses of the same body came within [`DOUBLE_PRESS_WITHIN`] of each other, and begins
    /// a drag. A press where there is no body lets the selection go.
    pub(crate) fn pressed(&mut self, key: K, body: Option<&Body>, spot: Spot, now: Instant, laying: &Laying<'_>) {
        let Some(body) = body else {
            *self = Selecting::default();
            return;
        };
        let flow = laying.flow(body);
        let by = match &self.last {
            Some(last) if last.key == key && now.saturating_duration_since(last.at) <= DOUBLE_PRESS_WITHIN => {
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
        let held = Held {
            key: key.clone(),
            body: body.clone(),
            text: flow.text().to_owned(),
            by,
            anchor: unit.start,
            focus: unit.end,
            unit,
            dragging: true,
        };
        *self = Selecting { held: Some(held), last: Some(Click { key, at: now, by }) };
    }

    /// The pointer dragged to `spot` with the press held, `laying` being that of the body holding the selection: the
    /// selection reaches it, by what the press selected.
    pub(crate) fn dragged(&mut self, spot: Spot, laying: &Laying<'_>) {
        let Some(held) = self.held.as_mut().filter(|held| held.dragging) else { return };
        let flow = laying.flow(&held.body);
        if flow.text() != held.text {
            self.held = None;
            return;
        }
        (held.anchor, held.focus) = match held.by {
            By::Characters => (held.anchor, flow.snapped(spot.at..spot.at).start),
            By::Words => extended(&held.unit, flow.snapped(spot.word)),
            By::Paragraphs => extended(&held.unit, flow.snapped(spot.paragraph)),
        };
    }

    /// The press let go: the selection stays, and a drag no longer moves it.
    pub(crate) fn released(&mut self) {
        if let Some(held) = self.held.as_mut() {
            held.dragging = false;
        }
    }

    /// The bodies changed: the selection goes where its body is no longer held or is not the one it was made in.
    /// `body_of` says what each key holds now.
    pub(crate) fn checked<B: Borrow<Body>>(&mut self, body_of: impl Fn(&K) -> Option<B>) {
        let intact =
            self.held.as_ref().is_none_or(|held| body_of(&held.key).is_some_and(|body| *body.borrow() == held.body));
        if !intact {
            *self = Selecting::default();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    const ONE: u8 = 1;
    const TWO: u8 = 2;

    /// A spot in `one two\nthree`: `at` anywhere, the word and the paragraph around the second word.
    fn spot(at: usize) -> Spot {
        Spot { at, word: 4..7, paragraph: 0..7 }
    }

    fn laying_of<R>(then: impl FnOnce(&Laying<'_>) -> R) -> R {
        then(&Laying { revealed: &|_| false, pictured: &|_| true, time: &|_| None })
    }

    fn body() -> Body {
        Body::plain("one two\nthree")
    }

    fn press(selecting: &mut Selecting<u8>, key: u8, spot: Spot, now: Instant) {
        laying_of(|laying| selecting.pressed(key, Some(&body()), spot, now, laying));
    }

    fn range(selecting: &Selecting<u8>, key: u8) -> Option<Range<usize>> {
        laying_of(|laying| selecting.range_in(&key, laying))
    }

    #[test]
    fn presses_in_quick_succession_on_a_body_count_to_a_word_then_a_paragraph_then_begin_again() {
        let (mut selecting, mut now) = (Selecting::default(), Instant::now());
        for (expected, said) in [
            (None, "one press is a caret"),
            (Some(4..7), "two select the word"),
            (Some(0..7), "three the paragraph"),
            (None, "a fourth begins again"),
        ] {
            press(&mut selecting, ONE, spot(5), now);
            assert_eq!(range(&selecting, ONE), expected, "{said}");
            now += DOUBLE_PRESS_WITHIN / 2;
        }
    }

    #[test]
    fn a_press_after_the_interval_or_on_another_body_is_a_first() {
        let (mut selecting, mut now) = (Selecting::default(), Instant::now());
        press(&mut selecting, ONE, spot(5), now);
        now += DOUBLE_PRESS_WITHIN * 2;
        press(&mut selecting, ONE, spot(5), now);
        assert_eq!(range(&selecting, ONE), None, "too late to be a double");
        now += DOUBLE_PRESS_WITHIN / 2;
        press(&mut selecting, TWO, spot(5), now);
        now += DOUBLE_PRESS_WITHIN / 2;
        press(&mut selecting, TWO, spot(5), now);
        assert_eq!(range(&selecting, TWO), Some(4..7), "the second press on the other body is its double");
        assert_eq!(range(&selecting, ONE), None, "a press on another body moves the selection there");
        assert_eq!(selecting.key(), Some(&TWO));
    }

    #[test]
    fn a_drag_extends_from_the_anchor_by_characters_and_stops_when_released() {
        let (mut selecting, now) = (Selecting::default(), Instant::now());
        press(&mut selecting, ONE, spot(5), now);
        laying_of(|laying| selecting.dragged(spot(9), laying));
        assert_eq!(range(&selecting, ONE), Some(5..9));
        laying_of(|laying| selecting.dragged(spot(2), laying));
        assert_eq!(range(&selecting, ONE), Some(2..5), "back past the anchor");
        selecting.released();
        laying_of(|laying| selecting.dragged(spot(11), laying));
        assert_eq!(range(&selecting, ONE), Some(2..5), "released");
    }

    #[test]
    fn a_drag_after_a_double_press_extends_by_words_keeping_the_pressed_one_whole() {
        let (mut selecting, mut now) = (Selecting::default(), Instant::now());
        press(&mut selecting, ONE, spot(5), now);
        now += DOUBLE_PRESS_WITHIN / 2;
        press(&mut selecting, ONE, spot(5), now);
        let word = |at, word| Spot { at, word, paragraph: 0..13 };
        laying_of(|laying| selecting.dragged(word(11, 8..13), laying));
        assert_eq!(range(&selecting, ONE), Some(4..13));
        laying_of(|laying| selecting.dragged(word(1, 0..3), laying));
        assert_eq!(range(&selecting, ONE), Some(0..7));
    }

    #[test]
    fn copying_gives_the_selected_text_and_nothing_where_none_is_selected() {
        let (mut selecting, now) = (Selecting::default(), Instant::now());
        assert_eq!(laying_of(|laying| selecting.copied(laying)), None);
        press(&mut selecting, ONE, spot(5), now);
        assert_eq!(laying_of(|laying| selecting.copied(laying)), None, "a caret copies nothing");
        laying_of(|laying| selecting.dragged(spot(9), laying));
        assert_eq!(laying_of(|laying| selecting.copied(laying)).as_deref(), Some("wo\nt"));
    }

    #[test]
    fn a_body_changed_or_gone_lets_its_selection_go_and_another_leaves_it() {
        let (mut selecting, now) = (Selecting::default(), Instant::now());
        press(&mut selecting, ONE, spot(5), now);
        laying_of(|laying| selecting.dragged(spot(9), laying));
        let (same, other) = (body(), Body::plain("else"));
        selecting.checked(|key| (*key == ONE).then_some(&same));
        assert!(selecting.is_held(), "its own body as it was");
        selecting.checked(|key| (*key == ONE).then_some(&other));
        assert!(!selecting.is_held(), "its body changed");
        press(&mut selecting, ONE, spot(5), now + Duration::from_secs(9));
        selecting.checked(|_| None::<Body>);
        assert!(!selecting.is_held(), "its body gone");
    }
}
