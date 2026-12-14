//! A body as a front end lays it out: one flat text, the spans that say how each stretch of it looks, what it names and
//! what pressing it does, and the custom emoji whose pictures are held standing between the words as objects.

use std::ops::Range;

use design::Syntax;
use proto::rules::Colour;
use terms::{ChannelId, MemberId, RoleId};

use crate::ansi::Ansi;
use crate::block::{Alert, Line};
use crate::body::{Body, Run, RunKind};
use crate::mark::{EmojiId, MarkKind, link_opens};
use crate::markdown::{Code, SpoilerId, Time};
use crate::table::Align;

/// What pressing a span of a body does.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Press {
    /// A mention of a person.
    Person(MemberId),
    /// A mention of a role.
    Role(RoleId),
    /// A mention of a channel that opens for this reader.
    Channel(ChannelId),
    /// A link to the web, by its text.
    Link(String),
    /// A spoiler, hidden until pressed.
    Spoiler(SpoilerId),
}

/// How a span's glyphs are drawn.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Look {
    /// Heavier.
    pub bold: bool,
    /// Slanted.
    pub italic: bool,
    /// Struck through.
    pub strike: bool,
    /// Underlined.
    pub underline: bool,
    /// In code, on its own ground and font; none outside code.
    pub code: Option<Code>,
    /// On a quote line.
    pub quote: bool,
    /// What its line is beside words: a heading, subtext, a list item; none on a line of words.
    pub line: Option<Line>,
    /// In an alert, its title line and its body.
    pub alert: Option<Alert>,
    /// In a highlighted code block: what its code is, which the front end paints in its scheme's ink.
    pub syntax: Option<Syntax>,
    /// In an `ansi` code block: the colours its escape sequences set, which the front end paints in its scheme's.
    pub ansi: Option<Ansi>,
    /// One Unicode emoji, to be drawn in the emoji font.
    pub emoji: bool,
}

/// What a span names, which the front end gives a ground of its own.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Ground {
    /// A member.
    Mention,
    /// A role, in its colour where it has one.
    Role(Option<Colour>),
    /// Everyone who may read the channel.
    Everyone,
    /// Everyone who may read the channel and is online.
    Here,
    /// A channel this reader can open; one they cannot is its text alone.
    Channel,
    /// A link that opens; one of another scheme is its text alone.
    Link,
    /// The shown text of a masked link that opens: a link whose address is not its text, which a tooltip under the
    /// pointer names.
    Masked,
    /// A time token said where the reader is, on its faint ground.
    Time,
}

/// The spoiler a span is part of.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Veil {
    /// The spoiler, one of its message.
    pub id: SpoilerId,
    /// Whether it is still hidden: its text is laid out all the same, so showing it moves no line, but no ink is drawn
    /// over its ground.
    pub hidden: bool,
}

/// A stretch of the flow's text drawn one way.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Span {
    /// Where it is in [`Flow::text`], in bytes, on character boundaries.
    pub bytes: Range<usize>,
    /// How its glyphs look.
    pub look: Look,
    /// What it names; none for words.
    pub ground: Option<Ground>,
    /// The spoiler it is in, if any.
    pub veil: Option<Veil>,
    /// The time token it is, if one: the moment and what its tooltip says.
    pub stamp: Option<Stamp>,
    /// What pressing it does, if anything; a hidden spoiler's is [`Press::Spoiler`] whatever it holds.
    pub press: Option<Press>,
}

/// A time token drawn on its ground: what it names and what the pointer resting on it reads.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Stamp {
    /// The token's moment and style, which keeps two tokens side by side apart.
    pub time: Time,
    /// The full date and time, and under it how long ago or from now; the reader's own.
    pub tip: String,
}

/// A time token said where the reader is.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TimeSaid {
    /// What the token reads in its style.
    pub text: String,
    /// What its tooltip reads.
    pub tip: String,
}

/// A custom emoji between the words: an object with no text of its own.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Emoji {
    /// The byte offset in [`Flow::text`] it stands at: before the character there, or at the end.
    pub at: usize,
    /// Its picture's id at the server.
    pub id: EmojiId,
    /// It written, `:name:`, which a copy and a screen reader give.
    pub written: String,
    /// Whether it is in a spoiler still hidden.
    pub hidden: bool,
}

/// What the reader's context decides about a body.
#[derive(Clone, Copy)]
pub struct Around<'a> {
    /// Whether a channel mark opens its channel for this reader.
    pub opens: &'a dyn Fn(&ChannelId) -> bool,
    /// A role's colour, where it has one.
    pub colour: &'a dyn Fn(&RoleId) -> Option<Colour>,
    /// Whether a spoiler was pressed open.
    pub revealed: &'a dyn Fn(SpoilerId) -> bool,
    /// Whether the host holds a custom emoji's picture: one it does not stands as its written `:name:` among the
    /// words until it does, so the line is never left with an empty box.
    pub pictured: &'a dyn Fn(&EmojiId) -> bool,
    /// What a screen reader says in a hidden spoiler's place.
    pub hidden: &'a str,
    /// A time token said where the reader is: in their time zone, by their clock; none says it as it was written, with
    /// no ground of its own.
    pub time: &'a dyn Fn(Time) -> Option<TimeSaid>,
}

/// A body made ready to lay out.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Flow {
    text: String,
    spans: Vec<Span>,
    emojis: Vec<Emoji>,
    tables: Vec<Tabled>,
    said: String,
    jumbo: bool,
}

/// A table standing in a flow: its place in the text, which is an empty line of its own, its columns' alignments and
/// its rows, the header first, each cell a flow of its own that holds no table.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Tabled {
    /// The byte offset in [`Flow::text`] of the empty line it stands on.
    pub at: usize,
    /// How each column's words stand.
    pub aligns: Vec<Align>,
    /// The rows, the header first, each as many cells as `aligns`.
    pub rows: Vec<Vec<Flow>>,
}

impl Flow {
    /// `body` as it is laid out in `around`. Spans are cut only where the look, the name, the spoiler or the press
    /// changes, since every cut costs kerning.
    pub fn new(body: &Body, around: &Around<'_>) -> Flow {
        Flow::gather(body, &mut body.runs(), around, body.jumbo(around.pictured))
    }

    /// The runs of `body` (its own, or a table cell's) as a flow.
    fn gather<'a>(body: &'a Body, runs: &mut dyn Iterator<Item = Run<'a>>, around: &Around<'_>, jumbo: bool) -> Flow {
        let mut flow = Flow {
            text: String::new(),
            spans: Vec::new(),
            emojis: Vec::new(),
            tables: Vec::new(),
            said: String::new(),
            jumbo,
        };
        let mut said_for: Option<SpoilerId> = None;
        for run in runs {
            let hidden = run.style.spoiler.filter(|spoiler| !(around.revealed)(*spoiler));
            let said_time = run.style.time.and_then(|time| (around.time)(time).map(|said| (time, said)));
            let stamp = said_time.as_ref().map(|(time, said)| Stamp { time: *time, tip: said.tip.clone() });
            let run = Run { text: said_time.as_ref().map_or(run.text, |(_, said)| said.text.as_str()), ..run };
            match hidden {
                Some(spoiler) if said_for == Some(spoiler) => {}
                Some(spoiler) => {
                    said_for = Some(spoiler);
                    flow.said.push_str(around.hidden);
                }
                None => {
                    said_for = None;
                    flow.said.push_str(run.text);
                }
            }
            if let RunKind::Mark(MarkKind::CustomEmoji(id)) = run.kind
                && (around.pictured)(id)
            {
                let at = flow.text.len();
                flow.emojis.push(Emoji { at, id: id.clone(), written: run.text.to_owned(), hidden: hidden.is_some() });
                continue;
            }
            if let Some(table) = run.style.table.and_then(|id| body.table(id)) {
                let rows = table
                    .rows()
                    .iter()
                    .map(|row| {
                        row.iter().map(|cell| Flow::gather(body, &mut body.cell_runs(cell), around, false)).collect()
                    })
                    .collect();
                flow.tables.push(Tabled { at: flow.text.len(), aligns: table.aligns().to_vec(), rows });
                continue;
            }
            if run.text.is_empty() {
                continue;
            }
            let start = flow.text.len();
            flow.text.push_str(run.text);
            let span = Span {
                bytes: start..flow.text.len(),
                look: Look {
                    bold: run.style.bold,
                    italic: run.style.italic,
                    strike: run.style.strike,
                    underline: run.style.underline,
                    code: run.style.code,
                    quote: run.style.quote,
                    line: run.style.line,
                    alert: run.style.alert,
                    syntax: run.style.syntax,
                    ansi: run.style.ansi,
                    emoji: run.style.emoji,
                },
                ground: if stamp.is_some() { Some(Ground::Time) } else { ground_of(&run, around) },
                stamp,
                veil: run.style.spoiler.map(|id| Veil { id, hidden: hidden.is_some() }),
                press: match hidden {
                    Some(spoiler) => Some(Press::Spoiler(spoiler)),
                    None => press_of(&run, around),
                },
            };
            match flow.spans.last_mut() {
                Some(last)
                    if last.look == span.look
                        && last.ground == span.ground
                        && last.stamp == span.stamp
                        && last.veil == span.veil
                        && last.press == span.press =>
                {
                    last.bytes.end = span.bytes.end;
                }
                _ => flow.spans.push(span),
            }
        }
        flow
    }

    /// The text to lay out, every custom emoji standing as an object left out of it.
    pub fn text(&self) -> &str {
        &self.text
    }

    /// The spans, in order, together the whole of the text.
    pub fn spans(&self) -> &[Span] {
        &self.spans
    }

    /// The tables standing in the text, in order of their offsets.
    pub fn tables(&self) -> &[Tabled] {
        &self.tables
    }

    /// What pressing each stretch does, in order: this flow's spans, then each table's cells', row by row.
    pub fn presses(&self) -> Box<dyn Iterator<Item = &Press> + '_> {
        let own = self.spans.iter().filter_map(|span| span.press.as_ref());
        let cells = self.tables.iter().flat_map(|table| table.rows.iter().flatten()).flat_map(Flow::presses);
        Box::new(own.chain(cells))
    }

    /// Whether the body is emoji alone, which is drawn large.
    pub fn jumbo(&self) -> bool {
        self.jumbo
    }

    /// The custom emoji standing as objects, in order of their offsets.
    pub fn emojis(&self) -> &[Emoji] {
        &self.emojis
    }

    /// Every custom emoji standing as an object, in the order a layout is given their pictures: this flow's, then each
    /// table's cells', row by row.
    pub fn pictured(&self) -> Box<dyn Iterator<Item = &Emoji> + '_> {
        let cells = self.tables.iter().flat_map(|table| table.rows.iter().flatten()).flat_map(Flow::pictured);
        Box::new(self.emojis.iter().chain(cells))
    }

    /// The body as a screen reader says it: a custom emoji by its name, a hidden spoiler as the phrase given.
    pub fn said(&self) -> &str {
        &self.said
    }

    /// `range` of the text moved outward to the nearest character boundaries within the text.
    pub fn snapped(&self, range: Range<usize>) -> Range<usize> {
        let mut start = range.start.min(self.text.len());
        while !self.text.is_char_boundary(start) {
            start = start.saturating_sub(1);
        }
        let mut end = range.end.min(self.text.len());
        while !self.text.is_char_boundary(end) {
            end += 1;
        }
        start..end.max(start)
    }

    /// The text in `range` (snapped to characters, see [`Flow::snapped`]) as it is copied: each custom emoji written
    /// `:name:` where it stands, a hidden spoiler's text and emoji left out. An emoji at the range's start is in it,
    /// one at its end is not, unless the end is the text's own and something is selected; an empty range copies nothing.
    pub fn copy(&self, range: Range<usize>) -> String {
        let Range { start, end } = self.snapped(range);
        if start >= end {
            return String::new();
        }
        let mut out = String::new();
        let mut from = start;
        for emoji in &self.emojis {
            let inside = emoji.at >= start && (emoji.at < end || (emoji.at == end && end == self.text.len()));
            if !inside {
                continue;
            }
            self.shown_between(from, emoji.at, &mut out);
            from = emoji.at;
            if !emoji.hidden {
                out.push_str(&emoji.written);
            }
        }
        self.shown_between(from, end, &mut out);
        out
    }

    /// The text from `from` to `to` that is not in a hidden spoiler, added to `out`.
    fn shown_between(&self, from: usize, to: usize, out: &mut String) {
        for span in self.spans.iter().filter(|span| !span.veil.is_some_and(|veil| veil.hidden)) {
            let (low, high) = (from.max(span.bytes.start), to.min(span.bytes.end));
            if low < high {
                out.push_str(self.text.get(low..high).unwrap_or_default());
            }
        }
    }
}

fn ground_of(run: &Run<'_>, around: &Around<'_>) -> Option<Ground> {
    let (kind, text) = (run.kind, run.text);
    if let Some(target) = run.target {
        return link_opens(target).then_some(Ground::Masked);
    }
    match kind {
        RunKind::Plain => None,
        RunKind::Mark(MarkKind::Mention(_)) => Some(Ground::Mention),
        RunKind::Mark(MarkKind::Role(role)) => Some(Ground::Role((around.colour)(role))),
        RunKind::Mark(MarkKind::Everyone) => Some(Ground::Everyone),
        RunKind::Mark(MarkKind::Here) => Some(Ground::Here),
        RunKind::Mark(MarkKind::Channel(channel)) => (around.opens)(channel).then_some(Ground::Channel),
        RunKind::Mark(MarkKind::Link) => link_opens(text).then_some(Ground::Link),
        RunKind::Mark(MarkKind::CustomEmoji(_)) => None,
    }
}

fn press_of(run: &Run<'_>, around: &Around<'_>) -> Option<Press> {
    let (kind, text) = (run.kind, run.text);
    if let Some(target) = run.target {
        return link_opens(target).then(|| Press::Link(target.to_owned()));
    }
    match kind {
        RunKind::Mark(MarkKind::Mention(member)) => Some(Press::Person(member.clone())),
        RunKind::Mark(MarkKind::Role(role)) => Some(Press::Role(role.clone())),
        RunKind::Mark(MarkKind::Channel(channel)) if (around.opens)(channel) => Some(Press::Channel(channel.clone())),
        RunKind::Mark(MarkKind::Link) if link_opens(text) => Some(Press::Link(text.to_owned())),
        RunKind::Plain
        | RunKind::Mark(
            MarkKind::Everyone | MarkKind::Here | MarkKind::Channel(_) | MarkKind::CustomEmoji(_) | MarkKind::Link,
        ) => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mark::Mark;

    const ADA: &str = "ada";
    const OWL: &str = ":owl:";
    const SECRET: &str = "a spoiler";

    fn flow(body: &Body, revealed: bool) -> Flow {
        pictured_or_not(body, revealed, true)
    }

    fn pictured_or_not(body: &Body, revealed: bool, pictured: bool) -> Flow {
        let opens = |channel: &ChannelId| channel.as_str() == "general";
        let around = Around {
            opens: &opens,
            colour: &|_| None,
            revealed: &|_| revealed,
            pictured: &|_| pictured,
            hidden: SECRET,
            time: &|_| None,
        };
        Flow::new(body, &around)
    }

    fn owl(range: Range<usize>) -> Mark {
        Mark { range, kind: MarkKind::CustomEmoji(EmojiId::parse("e1").unwrap()) }
    }

    #[test]
    fn a_masked_links_shown_text_presses_its_target_and_is_a_masked_ground() {
        let target = "https://example.invalid/docs";
        let text = format!("[the docs]({target}) and more");
        let marks = crate::link::find(&text).into_iter().map(|range| Mark { range, kind: MarkKind::Link }).collect();
        let flow = flow(&Body::new(text, marks).unwrap(), false);
        assert_eq!(flow.text(), "the docs and more");
        let spans: Vec<_> = flow
            .spans()
            .iter()
            .map(|span| (flow.text().get(span.bytes.clone()).unwrap_or_default(), span.ground))
            .collect();
        assert_eq!(spans, vec![("the docs", Some(Ground::Masked)), (" and more", None)]);
        let presses: Vec<_> = flow.presses().cloned().collect();
        assert_eq!(presses, vec![Press::Link(target.into())]);
    }

    /// `:owl:ab:owl:cd:owl:`, whose text is `abcd` with an owl at 0, 2 and 4.
    fn owls() -> Flow {
        let body = Body::new(format!("{OWL}ab{OWL}cd{OWL}"), vec![owl(0..5), owl(7..12), owl(14..19)]).unwrap();
        flow(&body, false)
    }

    #[test]
    fn a_time_token_is_laid_out_as_the_reader_s_clock_says_it_on_its_own_ground_and_copies_so() {
        let body = Body::plain("meet <t:1618936830:t>, <t:9:R> or <t:1:x>");
        let said = |time: Time| {
            Some(TimeSaid { text: format!("{}:{:?}", time.seconds, time.style), tip: format!("tip {}", time.seconds) })
        };
        let around = Around {
            opens: &|_| false,
            colour: &|_| None,
            revealed: &|_| false,
            pictured: &|_| true,
            hidden: SECRET,
            time: &said,
        };
        let flow = Flow::new(&body, &around);
        assert_eq!(flow.text(), "meet 1618936830:Moment(ShortTime), 9:Relative or <t:1:x>");
        assert_eq!(flow.said(), flow.text());
        assert_eq!(flow.copy(0..flow.text().len()), flow.text());
        let cuts: Vec<_> = flow
            .spans()
            .iter()
            .map(|span| {
                (
                    flow.text().get(span.bytes.clone()).unwrap_or_default(),
                    span.ground,
                    span.stamp.as_ref().map(|stamp| stamp.tip.as_str()),
                )
            })
            .collect();
        assert_eq!(
            cuts,
            vec![
                ("meet ", None, None),
                ("1618936830:Moment(ShortTime)", Some(Ground::Time), Some("tip 1618936830")),
                (", ", None, None),
                ("9:Relative", Some(Ground::Time), Some("tip 9")),
                (" or <t:1:x>", None, None),
            ],
            "a ground only where a token was said"
        );
        let unsaid = Flow::new(&body, &Around { time: &|_| None, ..around });
        assert_eq!(unsaid.text(), body.text(), "where none says it, as written");
        assert_eq!(unsaid.spans().len(), 1, "and with no ground, so no cut");
    }

    #[test]
    fn a_flow_of_emoji_alone_is_jumbo_and_one_that_is_not_pictured_is_not() {
        let owl = Body::new(":owl:", vec![owl(0..5)]).unwrap();
        assert!(flow(&Body::plain("🙂 🙂"), false).jumbo());
        assert!(flow(&owl, false).jumbo());
        assert!(!pictured_or_not(&owl, false, false).jumbo(), "its `:name:` is text");
        assert!(!flow(&Body::plain("hi 🙂"), false).jumbo());
    }

    #[test]
    fn plain_text_is_one_span_with_no_press() {
        let flow = flow(&Body::plain("hello world"), false);
        assert_eq!(flow.text(), "hello world");
        assert_eq!(flow.spans().len(), 1);
        assert_eq!(flow.spans().first().map(|span| (span.bytes.clone(), span.press.clone())), Some((0..11, None)));
        assert_eq!(flow.said(), "hello world");
        assert_eq!(flow.copy(0..5), "hello");
    }

    #[test]
    fn bold_and_a_mention_are_cut_where_the_look_changes() {
        let ada = MemberId::parse(ADA).unwrap();
        let body =
            Body::new("hi **@Ada** there", vec![Mark { range: 5..9, kind: MarkKind::Mention(ada.clone()) }]).unwrap();
        let flow = flow(&body, false);
        assert_eq!(flow.text(), "hi @Ada there");
        let cuts: Vec<_> = flow.spans().iter().map(|span| (span.bytes.clone(), span.look.bold, span.ground)).collect();
        assert_eq!(cuts, vec![(0..3, false, None), (3..7, true, Some(Ground::Mention)), (7..13, false, None)]);
        assert_eq!(flow.spans().get(1).and_then(|span| span.press.clone()), Some(Press::Person(ada)));
        assert_eq!(flow.said(), "hi @Ada there");
    }

    #[test]
    fn a_channel_or_a_link_that_does_not_open_is_its_text_alone() {
        let general = ChannelId::parse("general").unwrap();
        let other = ChannelId::parse("other").unwrap();
        let body = Body::new(
            "#general #other https://example.invalid/a ftp://example.invalid",
            vec![
                Mark { range: 0..8, kind: MarkKind::Channel(general.clone()) },
                Mark { range: 9..15, kind: MarkKind::Channel(other) },
                Mark { range: 16..41, kind: MarkKind::Link },
                Mark { range: 42..63, kind: MarkKind::Link },
            ],
        )
        .unwrap();
        let flow = flow(&body, false);
        let marks: Vec<_> = flow
            .spans()
            .iter()
            .filter(|span| span.ground.is_some() || span.press.is_some())
            .map(|span| (flow.text().get(span.bytes.clone()).unwrap(), span.ground, span.press.clone()))
            .collect();
        let link = "https://example.invalid/a";
        assert_eq!(
            marks,
            vec![
                ("#general", Some(Ground::Channel), Some(Press::Channel(general))),
                (link, Some(Ground::Link), Some(Press::Link(link.into()))),
            ]
        );
    }

    #[test]
    fn an_emoji_is_an_object_at_an_offset_with_no_text() {
        let flow = owls();
        assert_eq!(flow.text(), "abcd");
        let at: Vec<_> = flow.emojis().iter().map(|emoji| (emoji.at, emoji.written.as_str())).collect();
        assert_eq!(at, vec![(0, OWL), (2, OWL), (4, OWL)]);
        assert_eq!(flow.spans().len(), 1, "words either side of an emoji are one span");
        assert_eq!(flow.said(), format!("{OWL}ab{OWL}cd{OWL}"));
    }

    #[test]
    fn a_table_cells_custom_emoji_is_an_object_and_its_time_has_its_tip_as_in_the_words() {
        let text = format!("| a | b |\n|---|---|\n| {OWL} | <t:9:t> |\n| c | d |");
        let at = text.find(OWL).unwrap();
        let body = Body::new(text, vec![owl(at..at + OWL.len())]).unwrap();
        let said =
            |time: Time| Some(TimeSaid { text: format!("at {}", time.seconds), tip: format!("tip {}", time.seconds) });
        let laid = |pictured: bool| {
            Flow::new(
                &body,
                &Around {
                    opens: &|_| false,
                    colour: &|_| None,
                    revealed: &|_| false,
                    pictured: &|_| pictured,
                    hidden: SECRET,
                    time: &said,
                },
            )
        };
        let held = laid(true);
        let cells = &held.tables().first().expect("a table").rows;
        let owl_cell = cells.get(1).and_then(|row| row.first()).expect("the cell");
        assert_eq!(owl_cell.emojis().len(), 1, "the owl is an object in its cell");
        assert_eq!(owl_cell.text(), "", "with no text of its own");
        assert_eq!(held.pictured().count(), 1, "the one a layout gives a picture to");
        let timed = cells.get(1).and_then(|row| row.get(1)).expect("the cell");
        assert_eq!(timed.text(), "at 9");
        assert_eq!(
            timed.spans().first().and_then(|span| span.stamp.as_ref()).map(|stamp| stamp.tip.as_str()),
            Some("tip 9")
        );
        let named = laid(false);
        let cell =
            named.tables().first().and_then(|table| table.rows.get(1)).and_then(|row| row.first()).expect("the cell");
        assert_eq!((cell.text(), named.pictured().count()), (OWL, 0), "without its picture it is its written name");
    }

    #[test]
    fn copy_writes_each_emoji_inside_the_range() {
        let flow = owls();
        assert_eq!(flow.copy(0..4), format!("{OWL}ab{OWL}cd{OWL}"), "all of it");
        assert_eq!(flow.copy(0..2), format!("{OWL}ab"), "ending at an emoji leaves it out");
        assert_eq!(flow.copy(2..3), format!("{OWL}c"), "starting at an emoji takes it");
        assert_eq!(flow.copy(1..3), format!("b{OWL}c"), "inside");
        assert_eq!(flow.copy(3..4), format!("d{OWL}"), "ending at the text's end takes the emoji there");
        assert_eq!(flow.copy(2..2), "", "nothing selected");
        assert_eq!(flow.copy(3..99), format!("d{OWL}"), "past the end is the end");
    }

    #[test]
    fn an_emoji_whose_picture_is_not_held_is_its_written_name_in_the_words_and_copies_the_same() {
        let body = Body::new(format!("{OWL}ab{OWL}cd{OWL}"), vec![owl(0..5), owl(7..12), owl(14..19)]).unwrap();
        let named = pictured_or_not(&body, false, false);
        assert_eq!(named.text(), format!("{OWL}ab{OWL}cd{OWL}"));
        assert!(named.emojis().is_empty(), "no object stands where no picture is held");
        assert_eq!(named.spans().len(), 1);
        assert_eq!(named.said(), owls().said());
        let pictured = owls();
        assert_eq!(named.copy(0..named.text().len()), pictured.copy(0..pictured.text().len()), "all of it");
        assert_eq!(named.copy(0..13), pictured.copy(0..3), "from the first owl into the c");
        assert_eq!(named.copy(6..13), pictured.copy(1..3), "from the b over an owl");
        assert_eq!(named.copy(6..7), pictured.copy(1..2), "the b alone");
    }

    #[test]
    fn copy_snaps_to_characters() {
        let flow = flow(&Body::plain("aéb"), false);
        assert_eq!(flow.copy(2..3), "é");
        assert_eq!(flow.snapped(2..2), 1..3, "a cut in the middle of a character is moved outward");
        assert_eq!(flow.copy(0..2), "aé");
    }

    #[test]
    fn a_hidden_spoiler_keeps_its_text_but_not_in_copy_and_is_said_as_the_phrase() {
        let ada = MemberId::parse(ADA).unwrap();
        let body =
            Body::new("see ||secret|| @Ada", vec![Mark { range: 15..19, kind: MarkKind::Mention(ada) }]).unwrap();
        let hidden = flow(&body, false);
        assert_eq!(hidden.text(), "see secret @Ada", "the lines do not move when it is shown");
        let veils: Vec<_> = hidden.spans().iter().map(|span| span.veil.map(|veil| veil.hidden)).collect();
        assert_eq!(veils, vec![None, Some(true), None, None]);
        assert!(matches!(hidden.spans().get(1).and_then(|span| span.press.as_ref()), Some(Press::Spoiler(_))));
        assert_eq!(hidden.copy(0..15), "see  @Ada");
        assert_eq!(hidden.said(), "see a spoiler @Ada");

        let shown = flow(&body, true);
        assert_eq!(shown.copy(0..15), "see secret @Ada");
        assert_eq!(shown.said(), "see secret @Ada");
        assert_eq!(shown.spans().get(1).and_then(|span| span.press.clone()), None);
        assert_eq!(shown.spans().get(1).and_then(|span| span.veil).map(|veil| veil.hidden), Some(false));
    }
}
