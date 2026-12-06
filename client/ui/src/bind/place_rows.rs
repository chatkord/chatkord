//! The rows of a pane's list: of those the discussion holds, only the window the model says to build, under what
//! stands over them. A row's view is built again only once what it is built from changed; a list that only says where
//! it is moves the pictures round its view and builds nothing else, and only the rows near the view name their
//! pictures.

use super::Held;
use super::keyed::Keyed;
use super::place_held::{Colouring, author_colouring, author_picture};
use crate::flow;
use crate::picture::Painted;
use crate::{AttachmentView, MessageRowView, ReactionView, TimelineRow};
use proto::files::{AttachmentName, FileId};
use screens::chat::{Author, MessageId, ReactionEmoji, Row, RowKey};
use screens::{Discussion, Pane, PersonFrom, PickFor, Place, Quoted, Revision, TimelineStanding, Window};
use slint::VecModel;
use std::collections::HashMap;
use std::ops::Range;
use std::rc::Rc;

/// What a row of a pane's list is known by: one of the discussion's rows, or what stands over them.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub(super) enum ListKey {
    /// The beginning of the channel or conversation.
    Start,
    /// A thread's root.
    Root,
    /// The line saying older messages are read.
    Loading,
    /// A row of the discussion.
    Row(RowKey),
    /// The row after the last, which shows nothing: built last, it is how the list knows its rows are all built.
    Foot,
}

/// The models of a row's lists, kept for as long as the row is held so its view stays equal while nothing changed.
pub(super) struct Nested {
    pub(super) reactions: Rc<VecModel<ReactionView>>,
    pub(super) pictures: Rc<VecModel<AttachmentView>>,
    pub(super) files: Rc<VecModel<AttachmentView>>,
}

impl Nested {
    pub(super) fn new() -> Nested {
        Nested {
            reactions: Rc::new(VecModel::default()),
            pictures: Rc::new(VecModel::default()),
            files: Rc::new(VecModel::default()),
        }
    }
}

/// What a row holds that Slint may not.
#[derive(Clone, Default)]
pub(super) struct RowHold {
    /// Its key in the list.
    pub(super) key: Option<RowKey>,
    /// The message, for a message row.
    pub(super) message: Option<MessageId>,
    /// Its author.
    pub(super) author: Option<Author>,
    /// What the layout holds its words by.
    pub(super) body: Option<String>,
    /// The place of the message it answers.
    pub(super) quoted: Option<u64>,
    /// The link its card opens.
    pub(super) card: Option<String>,
    /// Its pictures and files.
    pub(super) pictures: Vec<(FileId, AttachmentName)>,
    pub(super) files: Vec<(FileId, AttachmentName)>,
    /// Its reactions' emoji.
    pub(super) reactions: Vec<ReactionEmoji>,
}

/// What every row of a pane is built from alike: a change builds them all again. The channels are by id alone, which
/// is all a link to one is drawn from.
#[derive(Clone, PartialEq)]
struct Context {
    language: words::Language,
    look: choices::Look,
    theme: Option<crate::theme::Look>,
    zoom: u32,
    today: Option<screens::chat::Date>,
    zone: screens::chat::TimeZone,
    me: Option<terms::MemberId>,
    may_react: bool,
    may_send: bool,
    emoji: Vec<screens::ServerEmoji>,
    roles: screens::RoleList,
    channels: Vec<terms::ChannelId>,
}

impl Context {
    fn of(window: &Window, place: &Place, open: &Discussion, pane: Pane, held: &Held) -> Context {
        Context {
            language: window.words().language(),
            look: window.look(),
            theme: held.look.get(),
            zoom: held.zoom.get().to_bits(),
            today: window.today(),
            zone: open.zone().clone(),
            me: place.me().cloned(),
            may_react: place.may_react(pane),
            may_send: place.may_send(pane),
            emoji: place.emoji().all().to_vec(),
            roles: place.role_list().clone(),
            channels: match place.lobby() {
                Some(screens::Lobby::Ready(listed)) => {
                    let text = listed.text.iter().map(|channel| channel.id.clone());
                    text.chain(listed.voice.iter().map(|channel| channel.id.clone())).collect()
                }
                _ => Vec::new(),
            },
        }
    }
}

/// What a person's face in a row is drawn from.
#[derive(Clone, PartialEq)]
struct Who {
    name: Option<String>,
    colouring: Colouring,
    picture: Option<FileId>,
}

impl Who {
    fn of(place: &Place, open: &Discussion, author: &Author) -> Who {
        Who {
            name: place.author_shown(open, author),
            colouring: author_colouring(place, author),
            picture: author_picture(place, author),
        }
    }
}

/// What one row is built from besides its pane's [`Context`].
#[derive(Clone, PartialEq)]
enum Facts {
    /// A day line: its day, which is its key.
    Day,
    /// A message.
    Message(Box<MessageFacts>),
}

#[derive(Clone, PartialEq)]
struct MessageFacts {
    revision: u64,
    starts_run: bool,
    opened: Opened,
    near: bool,
    author: Who,
    quote: Option<Option<(u64, Who)>>,
    editing: Option<String>,
    selected: Option<Range<usize>>,
    held: bool,
    /// Its author's card is open, opened from it.
    carded: bool,
    thread: Option<TimelineStanding>,
    reacted: Vec<bool>,
    revealed: usize,
    mentions_me: bool,
    /// Whether the host holds the picture of each custom emoji of its body, then of its reactions.
    pictured: Vec<bool>,
}

/// The message of `place` whose author's card is open, opened from that message's author.
pub(super) fn carded<'a>(window: &'a Window, place: &Place) -> Option<&'a MessageId> {
    let open = window.person_open().filter(|open| open.place == place.id())?;
    match &open.from {
        PersonFrom::Author(at) => Some(at),
        _ => None,
    }
}

/// The facts of `row`, a message near the view or not, `carded` naming the message whose author's card is open.
fn facts(
    place: &Place,
    open: &Discussion,
    row: &Row<'_>,
    opened: Opened,
    near: bool,
    carded: Option<&MessageId>,
) -> Facts {
    let Row::Message { message, starts_run } = row else { return Facts::Day };
    let quote = message.reply.as_ref().map(|reply| match open.quote(reply) {
        Some(Quoted::Message(quoted)) => Some((quoted.revision, Who::of(place, open, &quoted.author))),
        Some(Quoted::Deleted) | None => None,
    });
    Facts::Message(Box::new(MessageFacts {
        revision: message.revision,
        starts_run: *starts_run,
        opened,
        near,
        author: Who::of(place, open, &message.author),
        quote,
        editing: open
            .editing
            .as_ref()
            .filter(|editing| editing.id == message.id)
            .map(|editing| editing.draft.text().to_owned()),
        selected: open.selection_in(&row.key(), &|emoji| place.emoji_picture(emoji).is_some()),
        held: open.menu.as_ref() == Some(&message.id)
            || open.picking.as_ref().is_some_and(|picking| picking.target == PickFor::Message(message.id.clone())),
        carded: *starts_run && carded == Some(&message.id),
        thread: message.thread.as_ref().map(|thread| place.thread_standing(&thread.timeline)),
        reacted: message.reactions.iter().map(|reaction| open.reacted(message, &reaction.emoji)).collect(),
        revealed: open.revealed_in(&message.id),
        mentions_me: place.mentions_me(message),
        pictured: custom_emoji(message).map(|emoji| place.emoji_picture(emoji).is_some()).collect(),
    }))
}

/// The custom emoji `message` shows: those of its body, then those of its reactions.
fn custom_emoji(message: &screens::chat::Message) -> impl Iterator<Item = &screens::chat::EmojiId> {
    let marks = message.body.iter().flat_map(|body| body.marks());
    let written = marks.filter_map(|mark| match &mark.kind {
        screens::chat::MarkKind::CustomEmoji(emoji) => Some(emoji),
        _ => None,
    });
    written.chain(message.reactions.iter().filter_map(|reaction| match &reaction.emoji {
        ReactionEmoji::Custom(emoji) => Some(emoji),
        ReactionEmoji::Unicode(_) => None,
    }))
}

/// A row's view as last built, what it was built from, and the pictures it named.
struct Built {
    facts: Facts,
    view: MessageRowView,
    hold: RowHold,
    painted: Vec<Painted>,
}

/// What builds one row's view: its row, what opens it from above, its nested models and its hold.
pub(super) type Build<'a> = dyn FnMut(&Row<'_>, Opened, &Nested, &mut RowHold) -> MessageRowView + 'a;

/// What opens a message's row from above: the row before it, a day line, or the line where the unread begin (drawn
/// above it, under a day line or not).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Opened {
    /// The row before it.
    Row,
    /// A day line.
    Day,
    /// The "New" line, which this row draws.
    New,
}

impl Opened {
    /// What opens the message at `at` among `keys`, the first unread being `first_unread`.
    fn of(keys: &[RowKey], at: usize, first_unread: Option<u64>) -> Opened {
        match (keys.get(at), at.checked_sub(1).and_then(|before| keys.get(before))) {
            (Some(RowKey::Message(place)), _) if first_unread == Some(*place) => Opened::New,
            (_, Some(RowKey::Day(_))) => Opened::Day,
            _ => Opened::Row,
        }
    }
}

/// The rows of one pane's list.
pub(super) struct Rows {
    /// What Slint reads of the rows in the window.
    pub(super) list: Rc<Keyed<ListKey, MessageRowView>>,
    /// What stands over the rows.
    pub(super) heads: Rc<Keyed<ListKey, MessageRowView>>,
    /// What each row of the window holds, by its place in the list.
    pub(super) holds: Vec<RowHold>,
    built: HashMap<ListKey, Built>,
    nested: HashMap<RowKey, Nested>,
    context: Option<Context>,
    seen: Option<Revision>,
    /// The discussion's rows, in order, as last built.
    keys: Vec<RowKey>,
    /// What stands over them, by key.
    head_keys: Vec<ListKey>,
    /// Which of the rows are built, and the space the rest make up either side.
    window: screens::chat::Window,
    /// The discussion's rows whose pictures show, by their place among them.
    near: Range<usize>,
    /// The message whose author's card is open, as last shown.
    carded: Option<MessageId>,
    /// How many row views were built: what a list only saying where it is must not add to.
    pub(super) made: u64,
}

/// What the list knows `row` by.
pub(super) fn named(row: &RowKey) -> slint::SharedString {
    match row {
        RowKey::Day(day) => slint::format!("d{day}"),
        RowKey::Message(place) => slint::format!("m{place}"),
    }
}

impl Rows {
    pub(super) fn new() -> Rows {
        Rows {
            list: Rc::new(Keyed::default()),
            heads: Rc::new(Keyed::default()),
            holds: Vec::new(),
            built: HashMap::new(),
            nested: HashMap::new(),
            context: None,
            seen: None,
            keys: Vec::new(),
            head_keys: Vec::new(),
            window: screens::chat::Window::default(),
            near: 0..0,
            carded: None,
            made: 0,
        }
    }

    /// No discussion is shown.
    pub(super) fn clear(&mut self) {
        let made = self.made;
        *self = Rows::new();
        self.made = made;
        self.list.set(Vec::new());
        self.heads.set(Vec::new());
    }

    /// The rows built and the space the rest make up either side, as last shown.
    pub(super) fn window(&self) -> screens::chat::Window {
        self.window
    }

    /// The row built that the list knows by `name`.
    pub(super) fn keyed(&self, name: &str) -> Option<RowKey> {
        self.keys.get(self.window.first..self.window.end)?.iter().find(|built| named(built) == name).cloned()
    }

    /// Shows the window of `open`'s rows under `heads`, what stands over them, each row built by `build` only where
    /// what it is built from changed; while the rows built stand where they did, only where the list is is followed.
    #[expect(clippy::too_many_arguments, reason = "the rows of one pane, from the window, the place and the pane")]
    pub(super) fn show(
        &mut self,
        window: &Window,
        place: &Place,
        open: &Discussion,
        pane: Pane,
        heads: Vec<(ListKey, MessageRowView)>,
        held: &Held,
        build: &mut Build<'_>,
    ) {
        let context = Context::of(window, place, open, pane, held);
        if self.context.as_ref() != Some(&context) {
            self.built.clear();
            self.context = Some(context);
            self.seen = None;
        }
        self.carded = carded(window, place).cloned();
        let head_keys: Vec<ListKey> = heads.iter().map(|(key, _)| key.clone()).collect();
        let revision = window.rows_revision();
        let rows = (self.seen != Some(revision)).then(|| open.rows());
        if let Some(rows) = &rows {
            self.seen = Some(revision);
            self.keys = rows.iter().map(Row::key).collect();
        }
        let wanted = open.window(&self.keys);
        let stands = rows.is_none()
            && head_keys == self.head_keys
            && (wanted.first, wanted.end) == (self.window.first, self.window.end);
        self.window = wanted;
        if stands {
            self.follow(place, open, heads, held, build);
        } else {
            let rows = rows.unwrap_or_else(|| open.rows());
            self.rebuild(place, open, &rows, heads, held, build);
        }
    }

    /// The rows in the window looked at again, each built anew only where what it is built from changed.
    fn rebuild(
        &mut self,
        place: &Place,
        open: &Discussion,
        rows: &[Row<'_>],
        heads: Vec<(ListKey, MessageRowView)>,
        held: &Held,
        build: &mut Build<'_>,
    ) {
        self.near = open.pictured(&self.keys);
        let first_unread = open.first_unread(place.me());
        self.head_keys = heads.iter().map(|(key, _)| key.clone()).collect();
        self.heads.set(heads);
        let shown = rows.get(self.window.first..self.window.end).unwrap_or_default();
        let mut listed = Vec::with_capacity(shown.len());
        let mut holds = Vec::with_capacity(shown.len());
        let mut old = std::mem::take(&mut self.built);
        for (at, row) in (self.window.first..).zip(shown) {
            let opened = Opened::of(&self.keys, at, first_unread);
            let facts = facts(place, open, row, opened, self.near.contains(&at), self.carded.as_ref());
            let key = ListKey::Row(row.key());
            let built = match old.remove(&key) {
                Some(built) if built.facts == facts => {
                    held.pictures.borrow_mut().name_again(&built.painted);
                    if let Some(body) = &built.hold.body {
                        flow::touch(body);
                    }
                    built
                }
                Some(_) | None => self.make(row, opened, facts, held, build),
            };
            listed.push((key.clone(), built.view.clone()));
            holds.push(built.hold.clone());
            self.built.insert(key, built);
        }
        self.nested.retain(|key, _| self.built.contains_key(&ListKey::Row(key.clone())));
        self.holds = holds;
        let foot = MessageRowView { kind: TimelineRow::Foot, key: "foot".into(), ..MessageRowView::default() };
        listed.push((ListKey::Foot, foot));
        self.list.set(listed);
    }

    /// Only where the list is changed: the rows coming near the view or going from it are built again with their
    /// pictures or without, those near it name theirs again, and what stands over the rows is set again.
    fn follow(
        &mut self,
        place: &Place,
        open: &Discussion,
        heads: Vec<(ListKey, MessageRowView)>,
        held: &Held,
        build: &mut Build<'_>,
    ) {
        for (at, (_, view)) in heads.into_iter().enumerate() {
            self.heads.set_row(at, view);
        }
        let near = open.pictured(&self.keys);
        let first_unread = open.first_unread(place.me());
        let standing = self.window.first..self.window.end;
        let (low, high) = (near.start.min(self.near.start), near.end.max(self.near.end));
        for at in (low..high).filter(|at| standing.contains(at)) {
            let (was, is) = (self.near.contains(&at), near.contains(&at));
            let Some(key) = self.keys.get(at).cloned() else { continue };
            let list_key = ListKey::Row(key.clone());
            if was == is {
                if let Some(built) = self.built.get(&list_key).filter(|_| is) {
                    held.pictures.borrow_mut().name_again(&built.painted);
                }
                continue;
            }
            let RowKey::Message(place_at) = key else { continue };
            let Some(message) = open.timeline().and_then(|timeline| timeline.at(place_at)) else { continue };
            let starts_run = match self.built.get(&list_key).map(|built| &built.facts) {
                Some(Facts::Message(facts)) => facts.starts_run,
                Some(Facts::Day) | None => continue,
            };
            let row = Row::Message { message, starts_run };
            let opened = Opened::of(&self.keys, at, first_unread);
            let facts = facts(place, open, &row, opened, is, self.carded.as_ref());
            let made = self.make(&row, opened, facts, held, build);
            let listed = at - standing.start;
            self.list.set_row(listed, made.view.clone());
            if let Some(hold) = self.holds.get_mut(listed) {
                *hold = made.hold.clone();
            }
            self.built.insert(list_key, made);
        }
        self.near = near;
    }

    /// `row` built, its pictures named only while it is near the view.
    fn make(&mut self, row: &Row<'_>, opened: Opened, facts: Facts, held: &Held, build: &mut Build<'_>) -> Built {
        let near = match &facts {
            Facts::Message(facts) => facts.near,
            Facts::Day => false,
        };
        let key = row.key();
        let nested = self.nested.entry(key.clone()).or_insert_with(Nested::new);
        let mut hold = RowHold { key: Some(key.clone()), ..RowHold::default() };
        let mark = {
            let mut pictures = held.pictures.borrow_mut();
            pictures.withhold(!near);
            pictures.mark()
        };
        let mut view = build(row, opened, nested, &mut hold);
        view.key = named(&key);
        let painted = {
            let mut pictures = held.pictures.borrow_mut();
            pictures.withhold(false);
            pictures.named_since(mark)
        };
        self.made += 1;
        Built { facts, view, hold, painted }
    }
}
