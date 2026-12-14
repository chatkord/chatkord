//! A channel's or category's Overview tab: its name, a text channel's topic and a voice channel's participant limit,
//! edited as one draft and saved as one `EditChannel`.

use crate::channels::address;
use crate::draft::{Draft, Editing, Merge};
use crate::place::{self, ChannelList, ListEntry, ListKey, ops};
use proto::chatkord_v1::{EditChannel, LimitChange, TextChange, edit_channel};
use proto::rules::{Kind, MAX_NAME_CHARS, MAX_TOPIC_CHARS, MAX_VOICE_LIMIT, TextRefused, VoiceLimit};
use proto::rules::{lines_shape, text_shape};
use words::{Phrase, Sentence};

/// The numbers the participant limit slider marks, as the canvas draws them.
pub const LIMIT_MARKS: [u32; 5] = [0, 25, 50, 75, 99];

/// What the tab edits.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OverviewKind {
    /// A text channel: a name and a topic.
    Text,
    /// A voice channel: a name and a participant limit.
    Voice,
    /// A link channel: a name and the address it opens.
    Link,
    /// A category: a name.
    Category,
}

/// The fields of the tab: the name, a text channel's topic and a voice channel's limit, kept as typed.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ChannelValues {
    /// The name.
    pub name: String,
    /// A text channel's topic; empty for none, and for every other kind.
    pub topic: String,
    /// A voice channel's limit; none for no limit, and for every other kind.
    pub limit: Option<VoiceLimit>,
    /// A link channel's address; empty for every other kind.
    pub url: String,
}

impl Merge for ChannelValues {
    fn merge(was: &Self, edited: &Self, now: &Self) -> Self {
        let keep = |was: &String, edited: &String, now: &String| {
            if edited != was { edited.clone() } else { now.clone() }
        };
        ChannelValues {
            name: keep(&was.name, &edited.name, &now.name),
            topic: keep(&was.topic, &edited.topic, &now.topic),
            limit: if edited.limit != was.limit { edited.limit } else { now.limit },
            url: keep(&was.url, &edited.url, &now.url),
        }
    }
}

/// Why the tab cannot be saved.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OverviewProblem {
    /// The name is blank.
    NameRequired,
    /// The name is over its bound in characters.
    NameTooLong,
    /// The name holds a line break or another control character.
    NameCharacters,
    /// The topic is over its bound in characters.
    TopicTooLong,
    /// The topic holds a control character other than a line break.
    TopicCharacters,
    /// The address is not one a link channel may open.
    UrlInvalid,
}

impl OverviewProblem {
    /// What the field says.
    pub fn said(self) -> Sentence {
        match self {
            OverviewProblem::NameRequired => Sentence::Phrase(Phrase::ChannelNameRequired),
            OverviewProblem::NameTooLong => Sentence::TextTooLong,
            OverviewProblem::NameCharacters => Sentence::Phrase(Phrase::NameCharacters),
            OverviewProblem::TopicTooLong => Sentence::Phrase(Phrase::TopicTooLong),
            OverviewProblem::TopicCharacters => Sentence::Phrase(Phrase::PlainTextOnly),
            OverviewProblem::UrlInvalid => Sentence::Phrase(Phrase::InvalidUrl),
        }
    }

    /// What it adds under that, where it adds anything.
    pub const fn note(self) -> Option<Phrase> {
        match self {
            OverviewProblem::TopicTooLong => Some(Phrase::TopicTooLongNote),
            OverviewProblem::NameRequired
            | OverviewProblem::NameTooLong
            | OverviewProblem::NameCharacters
            | OverviewProblem::TopicCharacters
            | OverviewProblem::UrlInvalid => None,
        }
    }
}

/// What a person does in the tab.
#[derive(Clone, Debug)]
pub enum Message {
    /// The name typed.
    Name(String),
    /// The topic typed.
    Topic(String),
    /// A link channel's address typed.
    Url(String),
    /// The slider moved: 0 for no limit, else the number of participants, at most [`MAX_VOICE_LIMIT`].
    Limit(u32),
}

/// The Overview tab, open.
#[derive(Clone, Debug, PartialEq)]
pub struct ChannelOverview {
    key: ListKey,
    kind: OverviewKind,
    draft: Draft<ChannelValues>,
    problem: Option<OverviewProblem>,
}

/// The kind and fields the list holds for `key`; none for one no longer listed.
pub(crate) fn listed(key: &ListKey, list: &ChannelList) -> Option<(OverviewKind, ChannelValues)> {
    match key {
        ListKey::Channel(id) => match list.find(id)? {
            ListEntry::Text(channel) => Some((
                OverviewKind::Text,
                ChannelValues {
                    name: channel.name.clone(),
                    topic: channel.topic.clone().unwrap_or_default(),
                    limit: None,
                    url: String::new(),
                },
            )),
            ListEntry::Voice(channel) => Some((
                OverviewKind::Voice,
                ChannelValues {
                    name: channel.name.clone(),
                    topic: String::new(),
                    limit: channel.limit,
                    url: String::new(),
                },
            )),
            ListEntry::Link(channel) => Some((
                OverviewKind::Link,
                ChannelValues {
                    name: channel.name.clone(),
                    topic: String::new(),
                    limit: None,
                    url: channel.url.as_str().to_owned(),
                },
            )),
            ListEntry::Category(_) => None,
        },
        ListKey::Category(id) => {
            let category = list.categories.iter().find(|category| category.id == *id)?;
            Some((
                OverviewKind::Category,
                ChannelValues { name: category.name.clone(), topic: String::new(), limit: None, url: String::new() },
            ))
        }
    }
}

impl ChannelOverview {
    /// The tab on `key` as the list holds it; none for one not listed.
    pub(crate) fn of(key: ListKey, list: &ChannelList) -> Option<ChannelOverview> {
        let (kind, values) = listed(&key, list)?;
        Some(ChannelOverview { key, kind, draft: Draft::new(values), problem: None })
    }

    /// What it edits.
    pub fn kind(&self) -> OverviewKind {
        self.kind
    }

    /// The kind of channel, for a tab that edits one.
    pub fn channel_kind(&self) -> Option<Kind> {
        match self.kind {
            OverviewKind::Text => Some(Kind::Text),
            OverviewKind::Voice => Some(Kind::Voice),
            OverviewKind::Link => Some(Kind::Link),
            OverviewKind::Category => None,
        }
    }

    /// The name as it is typed.
    pub fn name(&self) -> &str {
        &self.draft.edited().name
    }

    /// The name as the server last said it: the window's title.
    pub fn saved_name(&self) -> &str {
        &self.draft.saved().name
    }

    /// The topic as it is typed.
    pub fn topic(&self) -> &str {
        &self.draft.edited().topic
    }

    /// A link channel's address as it is typed.
    pub fn url(&self) -> &str {
        &self.draft.edited().url
    }

    /// The limit as the slider shows it: 0 for no limit.
    pub fn limit(&self) -> u32 {
        self.draft.edited().limit.map_or(0, VoiceLimit::get)
    }

    /// Why the last Save was not sent; cleared by the next change.
    pub fn problem(&self) -> Option<OverviewProblem> {
        self.problem
    }

    /// Whether a Save is out.
    pub fn saving(&self) -> bool {
        self.draft.saving()
    }

    /// The list says the channel changed.
    pub(crate) fn follow(&mut self, values: ChannelValues) {
        self.draft.follow(values);
    }

    /// The answer to the save: taken, the edit is what the server keeps; refused, it stays.
    pub(crate) fn answered(&mut self, taken: bool) {
        self.draft.answered(taken);
    }

    /// What `message` does.
    pub(crate) fn update(&mut self, message: Message) {
        let kind = self.kind;
        let Some(edit) = self.draft.edit() else { return };
        match message {
            Message::Name(name) => edit.name = name,
            Message::Topic(topic) if kind == OverviewKind::Text => edit.topic = topic,
            Message::Limit(limit) if kind == OverviewKind::Voice => {
                edit.limit = VoiceLimit::of(limit.min(MAX_VOICE_LIMIT));
            }
            Message::Url(url) if kind == OverviewKind::Link => edit.url = url,
            Message::Topic(_) | Message::Limit(_) | Message::Url(_) => return,
        }
        self.problem = None;
    }

    /// The first thing wrong with what is typed.
    fn wrong(&self) -> Option<OverviewProblem> {
        let edited = self.draft.edited();
        let name = match text_shape(&edited.name, MAX_NAME_CHARS) {
            Ok(_) => None,
            Err(TextRefused::Empty) => Some(OverviewProblem::NameRequired),
            Err(TextRefused::TooLong) => Some(OverviewProblem::NameTooLong),
            Err(TextRefused::ControlCharacter) => Some(OverviewProblem::NameCharacters),
        };
        let topic = match lines_shape(&edited.topic, MAX_TOPIC_CHARS) {
            Ok(_) | Err(TextRefused::Empty) => None,
            Err(TextRefused::TooLong) => Some(OverviewProblem::TopicTooLong),
            Err(TextRefused::ControlCharacter) => Some(OverviewProblem::TopicCharacters),
        };
        let url =
            (self.kind == OverviewKind::Link && address(&edited.url).is_none()).then_some(OverviewProblem::UrlInvalid);
        name.or(topic.filter(|_| self.kind == OverviewKind::Text)).or(url)
    }
}

/// A text as one of the tab's fields keeps it once sent: trimmed, none where blank.
fn kept(text: &str) -> Option<&str> {
    let text = text.trim();
    (!text.is_empty()).then_some(text)
}

impl Editing for ChannelOverview {
    fn saving(&self) -> bool {
        self.draft.saving()
    }

    fn unsaved(&self) -> bool {
        self.draft.dirty()
    }

    fn reset(&mut self) {
        self.draft.reset();
        self.problem = None;
    }

    fn save(&mut self) -> Option<place::Ask> {
        if !self.draft.dirty() || self.draft.saving() {
            return None;
        }
        self.problem = self.wrong();
        if self.problem.is_some() {
            return None;
        }
        let (saved, edited) = (self.draft.saved(), self.draft.edited());
        let name = text_shape(&edited.name, MAX_NAME_CHARS).ok().filter(|name| *name != saved.name);
        let topic = (self.kind == OverviewKind::Text && kept(&edited.topic) != kept(&saved.topic))
            .then(|| TextChange { text: kept(&edited.topic).map(str::to_owned) });
        let limit = (self.kind == OverviewKind::Voice && edited.limit != saved.limit)
            .then(|| LimitChange { limit: edited.limit.map(VoiceLimit::get) });
        let url = (self.kind == OverviewKind::Link)
            .then(|| address(&edited.url).filter(|url| url.as_str() != saved.url))
            .flatten()
            .map(|url| url.as_str().to_owned());
        let which = match &self.key {
            ListKey::Channel(id) => edit_channel::Which::ChannelId(id.as_str().to_owned()),
            ListKey::Category(id) => edit_channel::Which::CategoryId(id.as_str().to_owned()),
        };
        let edit = EditChannel { name: name.map(str::to_owned), topic, limit, url, which: Some(which) };
        let nothing = edit.name.is_none() && edit.topic.is_none() && edit.limit.is_none() && edit.url.is_none();
        self.draft.ask()?;
        if nothing {
            self.draft.answered(true);
            return None;
        }
        Some(ops::edit_channel(self.key.clone(), edit))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::harness::{self, Clock, channel_id, holding, tell};
    use crate::{Ask, PlaceId, Window, WindowMessage};
    use proto::rules::{Grant, Grants};
    use std::time::Instant;

    fn manager(clock: &Clock) -> (Window, PlaceId) {
        holding(clock, [Grant::ManageChannel].into_iter().collect::<Grants>())
    }

    fn open(window: &mut Window, clock: &Clock, owls: PlaceId, key: ListKey) {
        tell(window, clock, owls, place::Message::Page(place::PageMessage::OpenChannelSettings(key)));
    }

    fn typed(window: &mut Window, clock: &Clock, owls: PlaceId, message: Message) {
        tell(window, clock, owls, place::Message::Page(place::PageMessage::ChannelOverview(message)));
    }

    fn save(window: &mut Window, clock: &Clock) -> Vec<Ask> {
        window.update(WindowMessage::Unsaved(crate::UnsavedMessage::Save), clock.at())
    }

    /// The `EditChannel` a save asked, if it asked one.
    fn edit(todo: &[Ask]) -> Option<EditChannel> {
        todo.iter().find_map(|done| match done {
            Ask::At(_, ask) => match ask.op() {
                Some(harness::Body::EditChannel(edit)) => Some(edit.clone()),
                _ => None,
            },
            _ => None,
        })
    }

    fn overview(window: &Window) -> &ChannelOverview {
        window.open().unwrap().channel_window().map(|open| open.overview()).expect("the channel window")
    }

    #[test]
    fn a_text_channels_name_and_topic_are_one_edit() {
        let clock = Clock(Instant::now());
        let (mut window, owls) = manager(&clock);
        open(&mut window, &clock, owls, ListKey::Channel(channel_id("general")));
        assert_eq!(overview(&window).kind(), OverviewKind::Text);
        typed(&mut window, &clock, owls, Message::Name(" talk ".into()));
        typed(&mut window, &clock, owls, Message::Topic("  What we are for  ".into()));
        let todo = save(&mut window, &clock);
        let edit = edit(&todo).expect("one EditChannel");
        assert_eq!(edit.which, Some(edit_channel::Which::ChannelId("general".into())));
        assert_eq!(edit.name.as_deref(), Some("talk"));
        assert_eq!(edit.topic, Some(TextChange { text: Some("What we are for".into()) }));
        assert_eq!(edit.limit, None, "a text channel has no limit");
        assert!(overview(&window).saving());
    }

    #[test]
    fn a_voice_limit_of_0_clears_it() {
        let clock = Clock(Instant::now());
        let (mut window, owls) = manager(&clock);
        open(&mut window, &clock, owls, ListKey::Channel(channel_id("lounge")));
        typed(&mut window, &clock, owls, Message::Limit(8));
        assert_eq!(overview(&window).limit(), 8);
        let sent = edit(&save(&mut window, &clock)).expect("an edit");
        assert_eq!(sent.limit, Some(LimitChange { limit: Some(8) }));
        assert_eq!((sent.name, sent.topic), (None, None), "only what changed");
        tell(
            &mut window,
            &clock,
            owls,
            place::Message::Page(place::PageMessage::Saved {
                form: place::Form::Channel(ListKey::Channel(channel_id("lounge"))),
                answer: Ok(()),
            }),
        );
        typed(&mut window, &clock, owls, Message::Limit(0));
        let cleared = edit(&save(&mut window, &clock)).expect("an edit");
        assert_eq!(cleared.limit, Some(LimitChange { limit: None }), "0 is none, which clears it");
        typed(&mut window, &clock, owls, Message::Topic("not a text channel".into()));
        assert_eq!(overview(&window).topic(), "", "a voice channel has no topic");
    }

    #[test]
    fn a_category_takes_its_name_alone() {
        let clock = Clock(Instant::now());
        let (mut window, owls) = manager(&clock);
        let chat = terms::CategoryId::parse("chat").unwrap();
        open(&mut window, &clock, owls, ListKey::Category(chat));
        assert_eq!(overview(&window).kind(), OverviewKind::Category);
        typed(&mut window, &clock, owls, Message::Topic("ignored".into()));
        typed(&mut window, &clock, owls, Message::Limit(5));
        assert!(!overview(&window).draft.dirty());
        typed(&mut window, &clock, owls, Message::Name("Hangouts".into()));
        let sent = edit(&save(&mut window, &clock)).expect("an edit");
        assert_eq!(sent.which, Some(edit_channel::Which::CategoryId("chat".into())));
        assert_eq!((sent.name.as_deref(), sent.topic, sent.limit), (Some("Hangouts"), None, None));
    }

    #[test]
    fn a_blank_name_is_not_sent() {
        let clock = Clock(Instant::now());
        let (mut window, owls) = manager(&clock);
        open(&mut window, &clock, owls, ListKey::Channel(channel_id("general")));
        typed(&mut window, &clock, owls, Message::Name("   ".into()));
        assert!(save(&mut window, &clock).is_empty(), "nothing is asked");
        assert_eq!(overview(&window).problem(), Some(OverviewProblem::NameRequired));
        assert!(!overview(&window).saving());
        typed(&mut window, &clock, owls, Message::Name("n".repeat(MAX_NAME_CHARS + 1)));
        assert!(save(&mut window, &clock).is_empty());
        assert_eq!(overview(&window).problem(), Some(OverviewProblem::NameTooLong));
        typed(&mut window, &clock, owls, Message::Name("general".into()));
        assert_eq!(overview(&window).problem(), None, "typing again clears it");
    }

    #[test]
    fn a_topic_of_1025_characters_is_refused_before_any_ask_and_1024_is_taken() {
        let clock = Clock(Instant::now());
        let (mut window, owls) = manager(&clock);
        open(&mut window, &clock, owls, ListKey::Channel(channel_id("general")));
        typed(&mut window, &clock, owls, Message::Topic("t".repeat(MAX_TOPIC_CHARS + 1)));
        assert!(save(&mut window, &clock).is_empty(), "nothing is asked");
        assert_eq!(overview(&window).problem(), Some(OverviewProblem::TopicTooLong));
        assert_eq!(overview(&window).topic().chars().count(), MAX_TOPIC_CHARS + 1, "what was typed is not cut");
        typed(&mut window, &clock, owls, Message::Topic("t".repeat(MAX_TOPIC_CHARS)));
        let todo = save(&mut window, &clock);
        let sent = edit(&todo).and_then(|edit| edit.topic).and_then(|topic| topic.text);
        assert_eq!(sent.map(|topic| topic.chars().count()), Some(MAX_TOPIC_CHARS));
    }

    #[test]
    fn a_change_from_elsewhere_reaches_a_field_not_edited_here() {
        let was = ChannelValues { name: "a".into(), topic: "x".into(), limit: None, url: String::new() };
        let edited = ChannelValues { name: "mine".into(), ..was.clone() };
        let now =
            ChannelValues { name: "theirs".into(), topic: "y".into(), limit: VoiceLimit::of(5), url: String::new() };
        let merged = ChannelValues::merge(&was, &edited, &now);
        assert_eq!(
            merged,
            ChannelValues { name: "mine".into(), topic: "y".into(), limit: VoiceLimit::of(5), url: String::new() }
        );
    }
}
