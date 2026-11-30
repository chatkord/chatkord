//! Where a discussion's list is, as the list says it, where the model puts it, and when it reads another page.

use super::*;
use crate::place::ops;

/// A page is read once the list comes this close to the end of what is held.
const LOAD_MARGIN: f32 = 800.0;

/// Within this many pixels of its end, the list is at its newest end.
pub(super) const AT_END: f32 = 2.0;

/// Rows over the one at the view's bottom whose pictures show: a tall screen of one-line messages, and a page more.
const PICTURED_ABOVE: usize = 100;

/// Rows under it whose pictures show.
const PICTURED_BELOW: usize = 30;

/// How much of a list stands over and under its view, in pixels, as the list said.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Viewed {
    /// Over its top.
    pub(super) above: f32,
    /// Under its bottom.
    pub(super) below: f32,
}

impl Discussion {
    /// The first page to read: around the row it was left at, else the newest; none for a thread yet to begin.
    pub(crate) fn first_page(&self) -> Option<Ask> {
        let anchor = match &self.scroll {
            Scroll::At(RowKey::Message(place)) => terms::Anchor::Around(*place),
            Scroll::At(RowKey::Day(_)) | Scroll::Newest => terms::Anchor::Newest,
        };
        Some(ops::history(self.timeline_id()?.clone(), anchor, None))
    }

    /// The timeline changed: a selection in a message no longer held, or edited, goes.
    pub(super) fn rows_changed(&mut self) {
        self.selection_checked();
    }

    /// The first page is read: a list left at a row is put back at it.
    pub(super) fn first_page_read(&mut self) {
        if let Scroll::At(row) = self.scroll.clone() {
            self.put(Scroll::At(row));
        }
    }

    /// Back to the newest end.
    pub(super) fn scroll_to_newest(&mut self) {
        self.put(Scroll::Newest);
    }

    /// The model moves the list to `at`, which the front end does each time [`Discussion::moved`] changes.
    pub(super) fn put(&mut self, at: Scroll) {
        self.scroll = at.clone();
        self.put = at;
        self.moved += 1;
    }

    /// The list's rows, oldest first. A thread's replies follow its root, so the day of the first is said only when
    /// it is not the root's.
    pub fn rows(&self) -> Vec<Row<'_>> {
        let mut rows = self.timeline().map(|timeline| chat::rows(timeline, &self.zone)).unwrap_or_default();
        let root_day = self.root.as_ref().and_then(Root::sent_at).and_then(|at| chat::local(at, &self.zone));
        if let (Some(root), Some(Row::Day(first))) = (root_day, rows.first())
            && root.date() == *first
        {
            rows.remove(0);
        }
        rows
    }

    /// How far the view's bottom is above the list's end, as the list last said; none before it said.
    pub fn scrolled_up(&self) -> Option<f32> {
        self.viewed.map(|viewed| viewed.below)
    }

    /// Where the list is, by the row at the bottom of its view: where it reopens.
    pub fn scroll(&self) -> &Scroll {
        &self.scroll
    }

    /// Where the model last put the list, which the front end moves it to each time [`Discussion::moved`] changes.
    pub fn put_at(&self) -> &Scroll {
        &self.put
    }

    /// How many times the model put the list somewhere, rather than following where the list said it was.
    pub fn moved(&self) -> u64 {
        self.moved
    }

    /// Which of `rows`, the list's rows in order, are near enough its view to show their pictures: round the row at
    /// the view's bottom, or the newest while the list is at its end. Far from it, a row shows none, so a long list
    /// fetches and holds only a few screens of pictures.
    pub fn pictured(&self, rows: &[RowKey]) -> std::ops::Range<usize> {
        let bottom = match &self.scroll {
            Scroll::At(row) => rows.iter().position(|each| each == row),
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
        let viewed = self.viewed?;
        if self.reading.is_some() {
            return None;
        }
        let (end, anchor) = if timeline.older() && viewed.above < LOAD_MARGIN {
            (End::Older, terms::Anchor::Before(timeline.first()?.place))
        } else if timeline.newer() && viewed.below < LOAD_MARGIN {
            (End::Newer, terms::Anchor::After(timeline.last()?.place))
        } else {
            return None;
        };
        let timeline = self.timeline_id()?.clone();
        self.reading = Some(end);
        Some(ops::history(timeline, anchor, Some(end)))
    }
}

/// The list says where it is: `above` pixels of it over its view, `below` under it, and `row` at the view's bottom.
/// A list holding no message yet says nothing of where it was left.
pub(super) fn scrolled(open: &mut Discussion, above: f32, below: f32, row: Option<RowKey>) -> Vec<Ask> {
    let below = below.max(0.0);
    open.viewed = Some(Viewed { above: above.max(0.0), below });
    if open.timeline().is_some_and(|timeline| timeline.messages().next().is_some()) {
        if below <= AT_END {
            open.scroll = Scroll::Newest;
        } else if let Some(row) = row {
            open.scroll = Scroll::At(row);
        }
    }
    open.read_more().into_iter().collect()
}

#[cfg(test)]
mod tests {
    use crate::harness::wire;
    use crate::harness::{ADA, Clock, GENERAL, channels, chatting, discussion, first_page, said, tell};
    use crate::place;
    use crate::place::PlaceId;
    use crate::window::Window;
    use std::time::Instant;

    fn scrolled(above: f32, below: f32, row: Option<u64>) -> place::Message {
        discussion(place::DiscussionMessage::Scrolled { above, below, row: row.map(chat::RowKey::Message) })
    }

    fn reads_before(todo: &[crate::Ask], place: u64) -> bool {
        matches!(
            todo,
            [crate::Ask::At(_, ask)]
            if matches!(ask.op(), Some(crate::harness::Body::History(read)) if read.anchor == Some(wire::history::Anchor::Before(place)))
        )
    }

    #[test]
    fn scrolling_near_the_oldest_held_reads_the_page_before_it_once() {
        let clock = Clock(Instant::now());
        let (mut window, owls) = chatting(&clock);
        tell(&mut window, &clock, owls, discussion(place::DiscussionMessage::JumpToPresent));
        let messages = (10..60).map(|n| said(n, n, ADA, "line")).collect();
        let todo = tell(
            &mut window,
            &clock,
            owls,
            first_page(chat::Page { messages, older: true, newer: false, revision: 60 }),
        );
        assert!(todo.is_empty(), "nothing read before the list says where it is: {todo:?}");
        let todo = tell(&mut window, &clock, owls, scrolled(1_900.0, 0.0, Some(59)));
        assert!(todo.is_empty(), "the newest page is far from its oldest: {todo:?}");
        let todo = tell(&mut window, &clock, owls, scrolled(300.0, 1_600.0, Some(20)));
        assert!(reads_before(&todo, 10), "{todo:?}");
        assert!(
            tell(&mut window, &clock, owls, scrolled(200.0, 1_700.0, Some(19))).is_empty(),
            "one page out at a time"
        );
    }

    /// #general holding messages 10 to 59, its list scrolled up to message 30 at the bottom of its view.
    fn scrolled_up(clock: &Clock) -> (Window, PlaceId) {
        let (mut window, owls) = chatting(clock);
        tell(&mut window, clock, owls, discussion(place::DiscussionMessage::JumpToPresent));
        let messages = (10..60).map(|n| said(n, n, ADA, "line")).collect();
        tell(&mut window, clock, owls, first_page(chat::Page { messages, older: false, newer: false, revision: 60 }));
        tell(&mut window, clock, owls, scrolled(800.0, 1_000.0, Some(30)));
        (window, owls)
    }

    fn open(window: &Window) -> super::Discussion {
        window.places()[0].discussion().cloned().unwrap()
    }

    /// The list saying where it is, however it came there, is no scroll: a message's menu opened by then stays, and
    /// the person moving the list puts it away.
    #[test]
    fn where_the_list_is_keeps_a_messages_menu_open_and_the_person_moving_it_puts_it_away() {
        let clock = Clock(Instant::now());
        let (mut window, owls) = scrolled_up(&clock);
        let menu = place::DiscussionMessage::Menu(crate::harness::message_id(30));
        tell(&mut window, &clock, owls, place::Message::Discussion(menu));
        let shown = |window: &Window| window.places()[0].discussion().is_some_and(|open| open.menu.is_some());
        assert!(shown(&window), "the menu is open");
        tell(&mut window, &clock, owls, scrolled(780.0, 1_020.0, Some(30)));
        assert!(shown(&window), "the list saying where it is is not a scroll");
        tell(&mut window, &clock, owls, discussion(place::DiscussionMessage::Flicked));
        assert!(!shown(&window), "the person moving it puts it away");
    }

    /// The list says where it is by the row at its view's bottom, and at its end it follows what arrives.
    #[test]
    fn the_list_is_left_at_the_row_it_says_and_at_its_end_at_the_newest() {
        let clock = Clock(Instant::now());
        let (mut window, owls) = scrolled_up(&clock);
        assert_eq!(open(&window).scroll(), &chat::Scroll::At(chat::RowKey::Message(30)));
        assert_eq!(open(&window).scrolled_up(), Some(1_000.0));
        tell(&mut window, &clock, owls, scrolled(1_800.0, 1.0, Some(59)));
        assert_eq!(open(&window).scroll(), &chat::Scroll::Newest, "within a pixel or two of its end");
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
        assert_eq!(open(&window).put_at(), &chat::Scroll::At(chat::RowKey::Message(12)));
        assert_eq!(open(&window).moved(), moved + 1);
        let todo = tell(&mut window, &clock, owls, discussion(place::DiscussionMessage::Jump(3)));
        assert!(
            matches!(&todo[..], [crate::Ask::At(_, ask)]
                if matches!(ask.op(), Some(crate::harness::Body::History(read)) if read.anchor == Some(wire::history::Anchor::Around(3)))),
            "{todo:?}"
        );
        assert_eq!(open(&window).moved(), moved + 1, "not put until it is read");
        let messages = (1..6).map(|n| said(n, n, ADA, "line")).collect();
        tell(&mut window, &clock, owls, first_page(chat::Page { messages, older: false, newer: true, revision: 60 }));
        assert_eq!(open(&window).put_at(), &chat::Scroll::At(chat::RowKey::Message(3)));
        assert_eq!(open(&window).moved(), moved + 2);
    }

    /// The list saying where it is, or that the person moved it, leaves what its rows show as it was; a message told
    /// does not.
    #[test]
    fn where_the_list_is_leaves_its_rows_as_they_were() {
        let clock = Clock(Instant::now());
        let (mut window, owls) = scrolled_up(&clock);
        let rows = window.rows_revision();
        tell(&mut window, &clock, owls, scrolled(780.0, 1_020.0, Some(29)));
        tell(&mut window, &clock, owls, discussion(place::DiscussionMessage::Flicked));
        assert_eq!(window.rows_revision(), rows);
        tell(&mut window, &clock, owls, crate::harness::told(said(60, 61, ADA, "new")));
        assert_ne!(window.rows_revision(), rows);
    }

    /// The rows that show their pictures are those round the row at the view's bottom, the newest at the end.
    #[test]
    fn pictures_show_only_round_the_view() {
        let clock = Clock(Instant::now());
        let (mut window, owls) = chatting(&clock);
        tell(&mut window, &clock, owls, discussion(place::DiscussionMessage::JumpToPresent));
        let messages = (1..=400).map(|n| said(n, n, ADA, "line")).collect();
        tell(&mut window, &clock, owls, first_page(chat::Page { messages, older: false, newer: false, revision: 400 }));
        tell(&mut window, &clock, owls, scrolled(8_000.0, 8_000.0, Some(200)));
        let rows: Vec<chat::RowKey> = open(&window).rows().iter().map(chat::Row::key).collect();
        let at = rows.iter().position(|row| *row == chat::RowKey::Message(200)).unwrap();
        let near = open(&window).pictured(&rows);
        assert!(near.contains(&at) && near.len() < rows.len(), "{near:?} of {}", rows.len());
        tell(&mut window, &clock, owls, scrolled(16_000.0, 0.0, Some(400)));
        let near = open(&window).pictured(&rows);
        assert!(near.end == rows.len() && near.start > 0, "the newest at the end: {near:?}");
    }

    #[test]
    fn a_channel_reopened_reads_around_where_it_was_left() {
        let clock = Clock(Instant::now());
        let (mut window, owls) = scrolled_up(&clock);
        let mut listed = channels();
        let timeline = terms::TimelineId::parse("t-random").unwrap();
        listed.text.push(place::TextChannel {
            id: crate::harness::channel_id("random"),
            name: "random".into(),
            timeline,
            revision: 0,
        });
        tell(&mut window, &clock, owls, place::Message::Lobby(place::LobbyMessage::Channels(Ok(listed))));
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
        assert!(
            matches!(&todo[..], [crate::Ask::At(_, ask)]
                if matches!(ask.op(), Some(crate::harness::Body::History(read)) if read.anchor == Some(wire::history::Anchor::Around(30)))),
            "{todo:?}"
        );
        tell(&mut window, &clock, owls, scrolled(0.0, 0.0, None));
        let messages = (20..40).map(|n| said(n, n, ADA, "line")).collect();
        tell(&mut window, &clock, owls, first_page(chat::Page { messages, older: true, newer: true, revision: 60 }));
        assert_eq!(
            open(&window).put_at(),
            &chat::Scroll::At(chat::RowKey::Message(30)),
            "the empty list saying where it is while it is read leaves the row it is put back at"
        );
    }

    #[test]
    fn a_channel_left_for_a_call_reads_around_where_it_was_left() {
        let clock = Clock(Instant::now());
        let (mut window, owls) = scrolled_up(&clock);
        let lounge = place::LobbyMessage::Join(crate::harness::channel_id("lounge"));
        tell(&mut window, &clock, owls, place::Message::Lobby(lounge));
        assert!(window.places()[0].discussion().is_none(), "the call is shown");
        let general = place::DiscussionMessage::Open(crate::harness::channel_id(GENERAL));
        let todo = tell(&mut window, &clock, owls, discussion(general));
        assert!(
            matches!(&todo[..], [crate::Ask::At(_, ask)]
                if matches!(ask.op(), Some(crate::harness::Body::History(read)) if read.anchor == Some(wire::history::Anchor::Around(30)))),
            "{todo:?}"
        );
    }
}
