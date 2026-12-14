//! Where a discussion's list is, as the list says it, which rows it builds, where the model puts it, and when it reads
//! another page.

use super::*;
use crate::place::ops;

/// Pixels of rows built above and below the view, so a scroll shows them before they are measured.
const OVERSCAN: f32 = 600.0;

/// The rows built stand until the view comes this close to their edge.
const STANDS: f32 = OVERSCAN / 2.0;

/// What opens a message's line from above.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Opened {
    /// The line before it, a message.
    Row,
    /// A day line, which says "New" itself when the message is the first unread.
    Day,
    /// The "New" line, drawn by the message's own row above it.
    New,
}

/// One line of a discussion's list, as it is drawn.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TimelineLine<'a> {
    /// The day the messages under it were sent.
    Day {
        /// The day, said whole.
        day: chat::Date,
        /// The first unread message is the one under it: the day line carries the "New" mark.
        new: bool,
    },
    /// A message.
    Message {
        /// The message.
        message: &'a chat::Message,
        /// It starts a run: its author's name and picture are shown, else it carries one on.
        starts_run: bool,
        /// What opens it from above.
        opened: Opened,
    },
}

impl TimelineLine<'_> {
    /// What the line is known by: the key of the row it is, so a list keeps its place across the change.
    pub fn key(&self) -> RowKey {
        match self {
            TimelineLine::Day { day, .. } => RowKey::Day(*day),
            TimelineLine::Message { message, .. } => RowKey::Message(message.place),
        }
    }
}

/// What a list's view is given that where the list says it is can change: a report that leaves it as it was is not
/// drawn.
#[derive(Debug, PartialEq)]
struct Placing {
    window: chat::Window,
    anchor: Option<(RowKey, bool)>,
    pictured: std::ops::Range<usize>,
    reading: Option<End>,
}

/// A row's height until one is measured: a one-line message.
pub(super) const FIRST_GUESS: f32 = 44.0;

/// The view's height until the list says it: tall, so the first screen is whole on any monitor.
pub(super) const FIRST_VIEWPORT: f32 = 2400.0;

/// A page is read once the list comes this close to the end of what is held.
const LOAD_MARGIN: f32 = 800.0;

/// Within this many pixels of its end, the list is at its newest end.
pub(super) const AT_END: f32 = 2.0;

/// Rows over the one in view whose pictures show: a tall screen of one-line messages, and a page more.
const PICTURED_ABOVE: usize = 100;

/// Rows under it whose pictures show.
const PICTURED_BELOW: usize = 30;

impl Discussion {
    /// The first page to read: around the row it was left at, else the newest; none for a thread yet to begin.
    pub(crate) fn first_page(&self) -> Option<Ask> {
        let anchor = match &self.scroll {
            Scroll::At { row: RowKey::Message(place), .. } | Scroll::Foot(RowKey::Message(place)) => {
                terms::Anchor::Around(*place)
            }
            Scroll::At { row: RowKey::Day(_), .. } | Scroll::Foot(RowKey::Day(_)) | Scroll::Newest => {
                terms::Anchor::Newest
            }
        };
        Some(ops::history(self.timeline_id()?.clone(), anchor, None))
    }

    /// The timeline changed: each row's shape is told, heights of rows let go are forgotten, the row in view stays where it was, and a selection
    /// in a message no longer held, or edited, goes. The list keeps that row in place itself, so nothing is moved.
    pub(super) fn rows_changed(&mut self) {
        let rows = self.rows();
        let (keys, shapes) = (rows.iter().map(Row::key).collect(), chat::shapes(&rows));
        self.keys = keys;
        self.heights.shaped(shapes);
        self.heights.retain(&self.keys);
        self.follow_scroll();
        self.selection_checked();
        self.stand();
    }

    /// The rows built are those the window names now, until the view nears their edge.
    fn stand(&mut self) {
        let built = self.window_keeping(&self.keys, &[]);
        self.stood = self.keys.get(built.first).cloned().zip(self.keys.get(built.end.wrapping_sub(1)).cloned());
    }

    fn window_keeping(&self, rows: &[RowKey], kept: &[RowKey]) -> chat::Window {
        let stood = self.stood.as_ref().and_then(|(first, last)| {
            let first = rows.iter().position(|row| row == first)?;
            let last = rows.get(first..)?.iter().position(|row| row == last)? + first;
            Some(first..last + 1)
        });
        self.heights.window_standing(rows, self.from_end, self.viewport, OVERSCAN, STANDS, stood, kept)
    }

    fn placing(&self) -> Placing {
        Placing {
            window: self.window(&self.keys),
            anchor: self.anchor().map(|(row, foot)| (row.clone(), foot)),
            pictured: self.pictured(&self.keys),
            reading: self.reading,
        }
    }

    /// A report from the list is taken by `take`; whether it changed what the list's view is given is counted.
    fn reported(&mut self, take: impl FnOnce(&mut Discussion) -> Vec<Ask>) -> Vec<Ask> {
        let before = self.placing();
        let asked = take(self);
        self.stand();
        if self.placing() != before {
            self.placed += 1;
        }
        asked
    }

    /// How many reports from the list changed what its view is given.
    pub(crate) fn placed(&self) -> u64 {
        self.placed
    }

    /// The row the list keeps where it stands on screen as rows above it are built, measured or let go, and whether by
    /// its foot: the row in view, the newest at the end, by its top so one that arrives pushes nothing up in a list
    /// the person has just moved away; none while no row is held.
    pub fn anchor(&self) -> Option<(&RowKey, bool)> {
        match &self.scroll {
            Scroll::Newest => self.keys.last().map(|row| (row, false)),
            Scroll::Foot(row) => Some((row, true)),
            Scroll::At { row, .. } => Some((row, false)),
        }
    }

    /// The distance at which the row in view is where it was, which the list comes to by keeping that row in place; a
    /// row no longer held leaves the list as it is.
    fn follow_scroll(&mut self) {
        match self.heights.distance(&self.keys, &self.scroll) {
            Some(from_end) => self.from_end = from_end,
            None if self.keys.is_empty() => {}
            None => self.scroll = self.heights.scroll(&self.keys, self.from_end),
        }
    }

    /// Back to the newest end.
    pub(super) fn scroll_to_newest(&mut self) {
        self.scroll = Scroll::Newest;
        self.put();
    }

    /// The list is put to show all of `row`.
    pub(super) fn put_on(&mut self, row: RowKey) {
        self.scroll = Scroll::Foot(row);
        self.put();
    }

    /// The model puts the list where `scroll` says, which the front end does each time [`Discussion::moved`] changes.
    pub(super) fn put(&mut self) {
        self.follow_scroll();
        self.moved += 1;
        self.put_from_end = self.from_end;
        self.put_at = self.scroll.clone();
        self.stand();
    }

    /// The list's lines, oldest first, as the list draws them: the rows with the "New" line decided. The first
    /// message past the read mark `me` did not write opens with the "New" line, merged into the day line over it when
    /// the day begins there, else drawn on its own; it stays while the discussion stays open.
    pub fn lines(&self, me: Option<&MemberId>) -> Vec<TimelineLine<'_>> {
        let first_unread = self.first_unread(me);
        let mut lines = Vec::new();
        for row in self.rows() {
            match row {
                Row::Day(day) => lines.push(TimelineLine::Day { day, new: false }),
                Row::Message { message, starts_run } => {
                    let unread = first_unread == Some(message.place);
                    let opened = match (lines.last_mut(), unread) {
                        (Some(TimelineLine::Day { new, .. }), unread) => {
                            *new = unread;
                            Opened::Day
                        }
                        (_, true) => Opened::New,
                        (_, false) => Opened::Row,
                    };
                    lines.push(TimelineLine::Message { message, starts_run, opened });
                }
            }
        }
        lines
    }

    /// The list's rows, oldest first. A thread's replies follow its root, so the day of the first is said only when
    /// it is not the root's.
    pub(super) fn rows(&self) -> Vec<Row<'_>> {
        let mut rows = self.timeline().map(|timeline| chat::rows(timeline, &self.zone)).unwrap_or_default();
        let root_day = self.root.as_ref().and_then(Root::sent_at).and_then(|at| chat::local(at, &self.zone));
        if let (Some(root), Some(Row::Day(first))) = (root_day, rows.first())
            && root.date() == *first
        {
            rows.remove(0);
        }
        rows
    }

    /// Which of `rows`, the list's rows in order, to build for where the list is: those round its view, and those
    /// holding a selection, which stay built so the selection outlives a scroll.
    pub fn window(&self, rows: &[RowKey]) -> chat::Window {
        self.window_keeping(rows, &self.selected_rows())
    }

    /// How far the view's bottom is above the list's end: where the list is, as it last said or the model put it.
    pub fn scrolled_up(&self) -> f32 {
        self.from_end
    }

    /// Where the list is, by the row in view: where it reopens.
    pub fn scroll(&self) -> &Scroll {
        &self.scroll
    }

    /// Where the model last put the list, as a distance from its end, which the front end moves it to each time
    /// [`Discussion::moved`] changes.
    pub fn put_from_end(&self) -> f32 {
        self.put_from_end
    }

    /// Where the model last put the list, by a row: unlike [`Discussion::scroll`], it changes only as the model puts it.
    pub fn put_at(&self) -> &Scroll {
        &self.put_at
    }

    /// How many times the model put the list somewhere, rather than following where the list said it was.
    pub fn moved(&self) -> u64 {
        self.moved
    }

    /// Which of `rows`, the list's rows in order, are near enough its view to show their pictures: round the row in
    /// view, or the newest while the list is at its end. Far from it, a row shows none, so a long list fetches and
    /// holds only a few screens of pictures.
    pub fn pictured(&self, rows: &[RowKey]) -> std::ops::Range<usize> {
        let bottom = match &self.scroll {
            Scroll::At { row, .. } | Scroll::Foot(row) => rows.iter().position(|each| each == row),
            Scroll::Newest => None,
        };
        let bottom = bottom.unwrap_or(rows.len().saturating_sub(1));
        bottom.saturating_sub(PICTURED_ABOVE)..(bottom + PICTURED_BELOW + 1).min(rows.len())
    }

    /// Older messages are being read.
    pub fn reading_older(&self) -> bool {
        self.reading == Some(End::Older)
    }

    /// The newest messages are not held: the list offers to jump to them.
    pub fn behind_present(&self) -> bool {
        self.timeline().is_some_and(Timeline::newer)
    }

    /// The start of the channel is held: nothing older exists, and its start stands above the rows.
    pub fn at_start(&self) -> bool {
        self.timeline().is_some_and(|timeline| !timeline.older())
    }

    /// A channel or a conversation whose whole history is held and holds no message: its start is told by a card in the
    /// middle, not by a line over rows that are not there.
    pub fn is_blank(&self) -> bool {
        !matches!(self.owner, Owner::Thread { .. })
            && self
                .timeline()
                .is_some_and(|timeline| !timeline.older() && !timeline.newer() && timeline.messages().next().is_none())
    }

    /// A page asked for at `end` of the timeline, if none is out and that end has more.
    pub(super) fn read_more(&mut self) -> Option<Ask> {
        let timeline = self.timeline()?;
        if self.reading.is_some() {
            return None;
        }
        let above = self.heights.total(&self.keys) - self.from_end - self.viewport;
        let (end, anchor) = if timeline.older() && above < LOAD_MARGIN {
            (End::Older, terms::Anchor::Before(timeline.first()?.place))
        } else if timeline.newer() && self.from_end < LOAD_MARGIN {
            (End::Newer, terms::Anchor::After(timeline.last()?.place))
        } else {
            return None;
        };
        let timeline = self.timeline_id()?.clone();
        self.reading = Some(end);
        Some(ops::history(timeline, anchor, Some(end)))
    }
}

/// The list says where it is: the view's bottom `from_end` pixels above its end, the view `viewport` tall. Said again
/// as it was, it is the list holding its place through a resize and moves nothing; a list holding no row yet says
/// nothing of where it was left.
pub(super) fn scrolled(open: &mut Discussion, from_end: f32, viewport: f32) -> Vec<Ask> {
    open.reported(|open| {
        open.viewport = viewport.max(1.0);
        let from_end = from_end.max(0.0);
        if (from_end - open.reported).abs() >= 0.5 {
            open.reported = from_end;
            open.from_end = from_end;
            if !open.keys.is_empty() {
                open.scroll = open.heights.scroll(&open.keys, from_end);
            }
        }
        open.read_more().into_iter().collect()
    })
}

/// A row was laid out at `height`: the list keeps the row in view where it was, so only where that leaves the list is
/// followed.
pub(super) fn row_measured(open: &mut Discussion, row: RowKey, height: f32) -> Vec<Ask> {
    open.reported(|open| {
        if open.heights.measured(row, height) {
            open.follow_scroll();
        }
        open.read_more().into_iter().collect()
    })
}

#[cfg(test)]
mod tests {
    use crate::harness::wire;
    use crate::harness::{ADA, Clock, GENERAL, channels, chatting, discussion, first_page, said, tell, told};
    use crate::place;
    use crate::place::PlaceId;
    use crate::window::Window;
    use std::time::Instant;

    fn scrolled(from_end: f32, viewport: f32) -> place::Message {
        discussion(place::DiscussionMessage::Scrolled { from_end, viewport })
    }

    fn reads_before(todo: &[crate::Ask], place: u64) -> bool {
        matches!(
            todo,
            [crate::Ask::At(_, ask)]
            if matches!(ask.op(), Some(crate::harness::Body::History(read)) if read.anchor == Some(wire::history::Anchor::Before(place)))
        )
    }

    fn reads_around(todo: &[crate::Ask], place: u64) -> bool {
        matches!(
            todo,
            [crate::Ask::At(_, ask)]
            if matches!(ask.op(), Some(crate::harness::Body::History(read)) if read.anchor == Some(wire::history::Anchor::Around(place)))
        )
    }

    fn open(window: &Window) -> super::Discussion {
        window.places()[0].discussion().cloned().unwrap()
    }

    /// The kind and opening of each line of #general's list: a day, said with whether it says "New", or a message
    /// by its place and what opens it.
    fn shape(window: &Window) -> Vec<String> {
        let place = &window.places()[0];
        let lines = place.discussion().map(|open| open.lines(place.me())).unwrap_or_default();
        lines
            .iter()
            .map(|line| match line {
                super::TimelineLine::Day { new, .. } => format!("day new={new}"),
                super::TimelineLine::Message { message, opened, .. } => format!("m{} {opened:?}", message.place),
            })
            .collect()
    }

    #[test]
    fn the_new_line_merges_into_the_day_line_at_a_day_boundary() {
        let clock = Clock(Instant::now());
        let (mut window, owls) = crate::harness::chatting_read(&clock, 1, 2);
        let next = chat::Message { created_at: 1_763_035_200 + 24 * 3_600, ..said(2, 6, "bo", "morning") };
        tell(&mut window, &clock, owls, told(next));
        tell(
            &mut window,
            &clock,
            owls,
            told(chat::Message { created_at: 1_763_035_200 + 24 * 3_600, ..said(3, 7, "bo", "hi") }),
        );
        assert_eq!(
            shape(&window),
            ["day new=false", "m1 Day", "day new=true", "m2 Day", "m3 Row"],
            "the day line carries it and its message opens under the day"
        );
        let place = &window.places()[0];
        let keys: Vec<_> = open(&window).lines(place.me()).iter().map(super::TimelineLine::key).collect();
        let rows: Vec<_> = open(&window).rows().iter().map(chat::Row::key).collect();
        assert_eq!(keys, rows, "a list keeps its place: the keys are the rows'");
    }

    #[test]
    fn the_new_line_stands_alone_mid_day() {
        let clock = Clock(Instant::now());
        let (mut window, owls) = crate::harness::chatting_read(&clock, 1, 2);
        tell(&mut window, &clock, owls, told(said(2, 6, "bo", "hi")));
        tell(&mut window, &clock, owls, told(said(3, 7, "bo", "there")));
        assert_eq!(shape(&window), ["day new=false", "m1 Day", "m2 New", "m3 Row"]);
        window.update(crate::WindowMessage::Focused, clock.at());
        assert_eq!(shape(&window), ["day new=false", "m1 Day", "m2 New", "m3 Row"], "reading it keeps the line");
    }

    #[test]
    fn scrolling_near_the_oldest_held_reads_the_page_before_it_once() {
        let clock = Clock(Instant::now());
        let (mut window, owls) = chatting(&clock);
        tell(&mut window, &clock, owls, discussion(place::DiscussionMessage::JumpToPresent));
        tell(&mut window, &clock, owls, scrolled(0.0, 300.0));
        let messages = (10..60).map(|n| said(n, n, ADA, "line")).collect();
        let page = chat::Page { messages, older: true, newer: false, revision: 60 };
        let todo = tell(&mut window, &clock, owls, first_page(page));
        assert!(todo.is_empty(), "the newest page fills a short view: {todo:?}");
        let todo = tell(&mut window, &clock, owls, scrolled(1_900.0, 300.0));
        assert!(reads_before(&todo, 10), "{todo:?}");
        assert!(tell(&mut window, &clock, owls, scrolled(1_900.0, 300.0)).is_empty(), "one page out at a time");
    }

    /// #general holding messages 10 to 59, each row measured 40 pixels tall, its view 300 tall and scrolled up 1,000.
    fn scrolled_up(clock: &Clock) -> (Window, PlaceId) {
        let (mut window, owls) = chatting(clock);
        tell(&mut window, clock, owls, discussion(place::DiscussionMessage::JumpToPresent));
        let messages = (10..60).map(|n| said(n, n, ADA, "line")).collect();
        tell(&mut window, clock, owls, first_page(chat::Page { messages, older: false, newer: false, revision: 60 }));
        for row in open(&window).rows().iter().map(chat::Row::key) {
            tell(&mut window, clock, owls, discussion(place::DiscussionMessage::Measured { row, height: 40.0 }));
        }
        tell(&mut window, clock, owls, scrolled(1_000.0, 300.0));
        (window, owls)
    }

    /// The list saying where it is, however it came there, is no scroll: a message's menu opened by then stays, and
    /// the person moving it puts it away.
    #[test]
    fn where_the_list_is_keeps_a_messages_menu_open_and_the_person_moving_it_puts_it_away() {
        let clock = Clock(Instant::now());
        let (mut window, owls) = scrolled_up(&clock);
        let menu = place::DiscussionMessage::Menu(crate::harness::message_id(30));
        tell(&mut window, &clock, owls, place::Message::Discussion(menu));
        let shown = |window: &Window| window.places()[0].discussion().is_some_and(|open| open.menu.is_some());
        assert!(shown(&window), "the menu is open");
        tell(&mut window, &clock, owls, scrolled(1_020.0, 300.0));
        let measured = place::DiscussionMessage::Measured { row: chat::RowKey::Message(30), height: 60.0 };
        tell(&mut window, &clock, owls, discussion(measured));
        assert!(shown(&window), "the list saying where it is or how tall a row is is not a scroll");
        tell(&mut window, &clock, owls, discussion(place::DiscussionMessage::Flicked));
        assert!(!shown(&window), "the person moving it puts it away");
    }

    /// The list says where it is by the distance of its view's bottom from its end, from which the row in view is
    /// known, and at its end it follows what arrives.
    #[test]
    fn the_list_is_left_at_the_row_it_says_and_at_its_end_at_the_newest() {
        let clock = Clock(Instant::now());
        let (mut window, owls) = scrolled_up(&clock);
        let chat::Scroll::At { row: chat::RowKey::Message(_), offset } = open(&window).scroll().clone() else {
            panic!("scrolled up to a message: {:?}", open(&window).scroll())
        };
        assert_eq!(offset, 40.0, "the view's bottom at the foot of the row");
        assert_eq!(open(&window).scrolled_up(), 1_000.0);
        tell(&mut window, &clock, owls, scrolled(0.4, 300.0));
        assert_eq!(open(&window).scroll(), &chat::Scroll::Newest, "within half a pixel of its end");
    }

    /// A page read below the row in view, or a row below it measured, leaves the list further from its end by what it
    /// added, which the list comes to by keeping that row in place: the model never moves it for that, nor moves back a
    /// distance the list says of its own.
    #[test]
    fn a_page_read_below_keeps_the_rows_in_view_where_they_were() {
        let clock = Clock(Instant::now());
        let (mut window, owls) = scrolled_up(&clock);
        let before = open(&window).scroll().clone();
        assert!(matches!(before, chat::Scroll::At { row: chat::RowKey::Message(_), .. }), "{before:?}");
        let moved = open(&window).moved();
        tell(&mut window, &clock, owls, scrolled(1_020.0, 300.0));
        assert_eq!(open(&window).moved(), moved, "a scroll the person makes is the list's own, never moved back");
        tell(&mut window, &clock, owls, scrolled(1_000.0, 300.0));
        let below = place::DiscussionMessage::Measured { row: chat::RowKey::Message(59), height: 140.0 };
        tell(&mut window, &clock, owls, discussion(below));
        assert_eq!(open(&window).scroll(), &before, "the row in view stays the one in view");
        assert_eq!(open(&window).scrolled_up(), 1_100.0, "and the list is further from its end by what grew below it");
        assert_eq!(open(&window).moved(), moved, "which the list comes to itself, never put there");
        tell(&mut window, &clock, owls, told(said(60, 61, ADA, "new")));
        assert_eq!(open(&window).scroll(), &before, "a message told below moves nothing in view either");
        assert!(open(&window).scrolled_up() > 1_100.0);
    }

    /// A narrower window wraps the rows below the one in view and the list, holding its distance from the end, says so
    /// again with that distance, before or after the rows' new heights: neither is a scroll the person made.
    #[test]
    fn a_resize_that_wraps_the_rows_below_keeps_the_row_in_view() {
        let clock = Clock(Instant::now());
        for measured_first in [false, true] {
            let (mut window, owls) = scrolled_up(&clock);
            let before = open(&window).scroll().clone();
            let resized = scrolled(1_000.0, 280.0);
            let wrapped =
                discussion(place::DiscussionMessage::Measured { row: chat::RowKey::Message(58), height: 80.0 });
            let both = if measured_first { [wrapped, resized] } else { [resized, wrapped] };
            for message in both {
                tell(&mut window, &clock, owls, message);
            }
            assert_eq!(open(&window).scroll(), &before, "the row in view stays, measured first: {measured_first}");
            assert_eq!(open(&window).scrolled_up(), 1_040.0, "the list moves by what grew below it");
        }
    }

    /// A row not yet laid out is guessed from its shape by what rows like it measured: a long message as tall as the
    /// long ones were, a one-line message as the one-line ones.
    #[test]
    fn a_row_not_laid_out_is_guessed_as_tall_as_rows_of_its_shape() {
        let clock = Clock(Instant::now());
        let (mut window, owls) = chatting(&clock);
        tell(&mut window, &clock, owls, discussion(place::DiscussionMessage::JumpToPresent));
        let text = |n: u64| {
            if n.is_multiple_of(5) {
                "a
long
message
of five
lines"
            } else {
                "line"
            }
        };
        let messages = (10..60).map(|n| said(n, n, ADA, text(n))).collect();
        tell(&mut window, &clock, owls, first_page(chat::Page { messages, older: false, newer: false, revision: 60 }));
        let (long, short) = (chat::RowKey::Message(15), chat::RowKey::Message(16));
        for row in open(&window).rows().iter().map(chat::Row::key).filter(|row| *row != long && *row != short) {
            let height = if matches!(row, chat::RowKey::Message(n) if n % 5 == 0) { 120.0 } else { 40.0 };
            tell(&mut window, &clock, owls, discussion(place::DiscussionMessage::Measured { row, height }));
        }
        let heights = &open(&window).heights;
        assert!((heights.height(&long) - 120.0).abs() < 1.0, "{}", heights.height(&long));
        assert!((heights.height(&short) - 40.0).abs() < 1.0, "{}", heights.height(&short));
    }

    /// The rows to build are those round the view, between the spaces the rest make up, and a scroll moves them.
    #[test]
    fn the_rows_built_are_those_round_the_view() {
        let clock = Clock(Instant::now());
        let (mut window, owls) = scrolled_up(&clock);
        let keys: Vec<chat::RowKey> = open(&window).rows().iter().map(chat::Row::key).collect();
        let built = open(&window).window(&keys);
        assert!(built.end - built.first < keys.len(), "not every row of {}: {built:?}", keys.len());
        assert!(built.before > 0.0 && built.after > 0.0, "{built:?}");
        let total = 40.0 * keys.len() as f32;
        let held: f32 = 40.0 * (built.end - built.first) as f32;
        assert!((built.before + held + built.after - total).abs() < 0.01, "the spaces make up the rest");
        tell(&mut window, &clock, owls, scrolled(0.0, 300.0));
        let newest = open(&window).window(&keys);
        assert_eq!(newest.end, keys.len());
        assert!(newest.first > built.first, "a scroll to the end moves the rows built");
    }

    /// The list saying where it is or how tall a row is, where that leaves what its view is given as it was, is not
    /// drawn, and the rows built stand until the view nears their edge.
    #[test]
    fn a_report_that_changes_nothing_is_not_drawn_and_the_rows_built_stand() {
        let clock = Clock(Instant::now());
        let (mut window, owls) = scrolled_up(&clock);
        tell(&mut window, &clock, owls, scrolled(1_005.0, 300.0));
        let keys: Vec<chat::RowKey> = open(&window).rows().iter().map(chat::Row::key).collect();
        let (drawn, built) = (window.revision(), open(&window).window(&keys));
        tell(&mut window, &clock, owls, scrolled(1_005.2, 300.0));
        tell(&mut window, &clock, owls, scrolled(1_015.0, 300.0));
        let row = chat::RowKey::Message(30);
        tell(&mut window, &clock, owls, discussion(place::DiscussionMessage::Measured { row, height: 40.2 }));
        assert_eq!(window.revision(), drawn, "the same row in view, the same rows built: nothing to draw");
        tell(&mut window, &clock, owls, scrolled(1_200.0, 300.0));
        assert_eq!(open(&window).window(&keys), built, "200 pixels on, the rows built still reach past the view");
        assert_ne!(window.revision(), drawn, "another row holds the view: drawn");
        tell(&mut window, &clock, owls, scrolled(1_500.0, 300.0));
        assert_ne!(open(&window).window(&keys), built, "near their edge, the rows built move");
    }

    /// A jump to a message held puts the list at it, a jump to one not held reads around it and puts the list there
    /// once it is read, and a list put somewhere is told so by the count of its moves.
    #[test]
    fn a_jump_puts_the_list_at_the_message_once_it_is_held() {
        let clock = Clock(Instant::now());
        let (mut window, owls) = scrolled_up(&clock);
        let moved = open(&window).moved();
        let todo = tell(&mut window, &clock, owls, discussion(place::DiscussionMessage::Jump(12)));
        assert!(todo.is_empty(), "held: {todo:?}");
        assert_eq!(open(&window).scroll(), &chat::Scroll::Foot(chat::RowKey::Message(12)));
        assert_eq!(open(&window).put_from_end(), 1_880.0, "its foot at the view's, 47 rows of 40 pixels below it");
        assert_eq!(open(&window).moved(), moved + 1);
        let todo = tell(&mut window, &clock, owls, discussion(place::DiscussionMessage::Jump(3)));
        assert!(reads_around(&todo, 3), "{todo:?}");
        assert_eq!(open(&window).moved(), moved + 1, "not put until it is read");
        let messages = (1..6).map(|n| said(n, n, ADA, "line")).collect();
        tell(&mut window, &clock, owls, first_page(chat::Page { messages, older: false, newer: true, revision: 60 }));
        assert_eq!(open(&window).scroll(), &chat::Scroll::Foot(chat::RowKey::Message(3)));
        assert_eq!(open(&window).moved(), moved + 2);
    }

    /// The list saying where it is, or that the person moved it, leaves what its rows show as it was; a message told
    /// does not.
    #[test]
    fn where_the_list_is_leaves_its_rows_as_they_were() {
        let clock = Clock(Instant::now());
        let (mut window, owls) = scrolled_up(&clock);
        let rows = window.rows_revision();
        tell(&mut window, &clock, owls, scrolled(1_020.0, 300.0));
        tell(&mut window, &clock, owls, discussion(place::DiscussionMessage::Flicked));
        let measured = place::DiscussionMessage::Measured { row: chat::RowKey::Message(30), height: 60.0 };
        tell(&mut window, &clock, owls, discussion(measured));
        assert_eq!(window.rows_revision(), rows);
        tell(&mut window, &clock, owls, told(said(60, 61, ADA, "new")));
        assert_ne!(window.rows_revision(), rows);
    }

    /// The rows that show their pictures are those round the row in view, the newest at the end.
    #[test]
    fn pictures_show_only_round_the_view() {
        let clock = Clock(Instant::now());
        let (mut window, owls) = chatting(&clock);
        tell(&mut window, &clock, owls, discussion(place::DiscussionMessage::JumpToPresent));
        let messages = (1..=400).map(|n| said(n, n, ADA, "line")).collect();
        tell(&mut window, &clock, owls, first_page(chat::Page { messages, older: false, newer: false, revision: 400 }));
        tell(&mut window, &clock, owls, scrolled(8_000.0, 300.0));
        let rows: Vec<chat::RowKey> = open(&window).rows().iter().map(chat::Row::key).collect();
        let chat::Scroll::At { row, .. } = open(&window).scroll().clone() else { panic!("scrolled up") };
        let at = rows.iter().position(|each| *each == row).unwrap();
        let near = open(&window).pictured(&rows);
        assert!(near.contains(&at) && near.len() < rows.len(), "{near:?} of {}", rows.len());
        tell(&mut window, &clock, owls, scrolled(0.0, 300.0));
        let near = open(&window).pictured(&rows);
        assert!(near.end == rows.len() && near.start > 0, "the newest at the end: {near:?}");
    }

    /// The place the list was left at, which a discussion read again is read around.
    fn left_at(window: &Window) -> u64 {
        let Some(chat::Scroll::At { row: chat::RowKey::Message(place), .. }) =
            window.places()[0].discussion().map(|open| open.scroll().clone())
        else {
            panic!("scrolled to a message")
        };
        place
    }

    #[test]
    fn a_channel_reopened_reads_around_where_it_was_left() {
        let clock = Clock(Instant::now());
        let (mut window, owls) = scrolled_up(&clock);
        let left = left_at(&window);
        let mut listed = channels();
        let timeline = terms::TimelineId::parse("t-random").unwrap();
        listed.text.push(place::TextChannel {
            id: crate::harness::channel_id("random"),
            name: "random".into(),
            timeline,
            revision: 0,
            topic: None,
        });
        tell(&mut window, &clock, owls, place::Message::Lobby(place::LobbyMessage::Channels(Ok(Box::new(listed)))));
        tell(
            &mut window,
            &clock,
            owls,
            discussion(place::DiscussionMessage::Open(crate::harness::channel_id("random"))),
        );
        let todo = tell(
            &mut window,
            &clock,
            owls,
            discussion(place::DiscussionMessage::Open(crate::harness::channel_id(GENERAL))),
        );
        assert!(reads_around(&todo, left), "{todo:?}");
        tell(&mut window, &clock, owls, scrolled(0.0, 300.0));
        let messages = (20..40).map(|n| said(n, n, ADA, "line")).collect();
        tell(&mut window, &clock, owls, first_page(chat::Page { messages, older: true, newer: true, revision: 60 }));
        assert_eq!(
            left_at(&window),
            left,
            "the empty list saying where it is while it is read leaves the row it is put back at"
        );
    }

    #[test]
    fn a_channel_left_for_a_call_reads_around_where_it_was_left() {
        let clock = Clock(Instant::now());
        let (mut window, owls) = scrolled_up(&clock);
        let left = left_at(&window);
        let lounge = place::LobbyMessage::Join(crate::harness::channel_id("lounge"));
        tell(&mut window, &clock, owls, place::Message::Lobby(lounge));
        assert!(window.places()[0].discussion().is_none(), "the call is shown");
        let general = place::DiscussionMessage::Open(crate::harness::channel_id(GENERAL));
        let todo = tell(&mut window, &clock, owls, discussion(general));
        assert!(reads_around(&todo, left), "{todo:?}");
    }
}
