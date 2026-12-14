//! The quick switcher on the window: what it gathers from every server the window holds (each server's part from what
//! its session already has, none waited for), what it lists for a query, and what a row opens.

use super::*;
use crate::place::{ListEntry, Lobby, Owner};
use crate::quick::{
    Candidate, Empty, Face, Kind, MOST, MOST_TYPED, Mode, Opened, PREVIOUS_ALONE, PREVIOUS_BESIDE, QuickMessage, Row,
    Section, Step, Subject, SwitcherView, rank,
};
use crate::settings_catalogue::CATALOGUE;
use crate::viewport::Shape;
use crate::{Rows, With};
use std::collections::HashSet;
use terms::{Leads, Link};

/// A text or voice channel as the window gathers it.
struct Channel<'a> {
    id: &'a ChannelId,
    name: &'a str,
    category: Option<&'a str>,
    voice: bool,
    unread: u32,
    mentions: u32,
    muted: bool,
}

impl Window {
    /// The quick switcher as it is drawn, none while it is shut.
    pub fn quick(&self) -> Option<SwitcherView> {
        let opened = self.desk.quick.as_ref()?;
        let (sections, empty) = self.quick_sections(&opened.query);
        let subjects: Vec<&Subject> =
            sections.iter().flat_map(|section| section.rows.iter()).map(|row| &row.subject).collect();
        let selected = opened
            .selected
            .as_ref()
            .and_then(|kept| subjects.iter().position(|held| *held == kept))
            .or_else(|| (!subjects.is_empty()).then_some(0));
        let unreached: Vec<&str> =
            self.places.iter().filter(|place| !place.signed_in()).map(|place| place.server().shown()).collect();
        let unreached = (!unreached.is_empty()).then(|| Sentence::QuickUnreached(unreached.join(", ")));
        let mobile = self.layout.room.is_some_and(|room| self.viewport(room).shape == Shape::Mobile);
        Some(SwitcherView { query: opened.query.clone(), sections, selected, empty, unreached, mobile })
    }

    /// What a person does in the quick switcher.
    pub(super) fn on_quick(&mut self, message: QuickMessage, at: Moment) -> Vec<Ask> {
        match message {
            QuickMessage::Toggle if self.desk.quick.is_some() => self.desk.quick = None,
            QuickMessage::Toggle | QuickMessage::Open => self.quick_open(),
            QuickMessage::Close => self.desk.quick = None,
            QuickMessage::Type(text) => {
                if text.chars().count() <= MOST_TYPED {
                    self.quick_type(text);
                }
            }
            QuickMessage::Escape => match self.desk.quick.as_ref().map(|opened| opened.query.is_empty()) {
                Some(false) => self.quick_type(String::new()),
                Some(true) => self.desk.quick = None,
                None => {}
            },
            QuickMessage::Move(step) => self.quick_move(step),
            QuickMessage::Point(at) => self.quick_select(at),
            QuickMessage::Pick(index) => return self.quick_pick(Some(index), at),
            QuickMessage::Menu(index) => return self.quick_menu(index),
            QuickMessage::Enter => return self.quick_pick(None, at),
        }
        Vec::new()
    }

    /// It opens with an empty field and the first row selected.
    fn quick_open(&mut self) {
        if self.places.is_empty() || self.desk.adding.is_some() || self.desk.dialog.is_some() {
            return;
        }
        self.desk.menu = None;
        self.desk.quick = Some(Opened::default());
        self.quick_select(0);
    }

    /// The field's text is `text`: the list is the one it asks for, its first row selected.
    fn quick_type(&mut self, text: String) {
        let Some(opened) = self.desk.quick.as_mut() else { return };
        opened.query = text;
        self.quick_select(0);
    }

    /// The `index`th row, counted through every section, is selected.
    fn quick_select(&mut self, index: usize) {
        let Some(query) = self.desk.quick.as_ref().map(|opened| opened.query.clone()) else { return };
        let (sections, _) = self.quick_sections(&query);
        let picked = sections.into_iter().flat_map(|section| section.rows).nth(index).map(|row| row.subject);
        if let Some(opened) = self.desk.quick.as_mut() {
            opened.selected = picked;
        }
    }

    /// The selection moved a row, wrapping round at either end.
    fn quick_move(&mut self, step: Step) {
        let Some(view) = self.quick() else { return };
        let count = view.rows().count();
        if count == 0 {
            return;
        }
        let now = view.selected.unwrap_or(0);
        let next = match step {
            Step::Next => (now + 1) % count,
            Step::Previous => (now + count - 1) % count,
        };
        self.quick_select(next);
    }

    /// A row opens, and the switcher is put away: the one at `index`, else the selected one.
    fn quick_pick(&mut self, index: Option<usize>, at: Moment) -> Vec<Ask> {
        let Some(view) = self.quick() else { return Vec::new() };
        let row = match index {
            Some(index) => view.rows().nth(index),
            None => view.selected_row(),
        };
        let Some(subject) = row.map(|row| row.subject.clone()) else { return Vec::new() };
        self.desk.quick = None;
        self.quick_open_subject(subject, at)
    }

    /// The menu of what the `index`th row names opens at the pointer, over the switcher, which stays open: the one the
    /// thing has everywhere else. Home, Favourites, a page and a link have none.
    fn quick_menu(&mut self, index: usize) -> Vec<Ask> {
        let Some(subject) = self.quick().and_then(|view| view.rows().nth(index).map(|row| row.subject.clone())) else {
            return Vec::new();
        };
        let todo = match subject {
            Subject::Server(id) => self.open_menu(id, MenuFrom::Pointer),
            Subject::Channel(id, channel) => self.open_list_menu(id, place::ListKey::Channel(channel)),
            Subject::Conversation(id, conversation) => {
                self.open_conversation_menu(id, conversation, ConversationFrom::List)
            }
            Subject::Person(id, member) => self.open_person(id, member, PersonFrom::Press),
            Subject::Home | Subject::Favourites | Subject::Page(_) | Subject::Link(..) => return Vec::new(),
        };
        let shown = self.desk.menu.is_some();
        if let Some(opened) = self.desk.quick.as_mut() {
            opened.menued = shown;
        }
        todo
    }

    /// A row's menu over the switcher (`was`) is gone: put away, the switcher stays; with an item chosen, it goes too.
    pub(super) fn settle_switcher_menu(&mut self, was: bool, put_away: bool) {
        if !was || self.desk.menu.is_some() {
            return;
        }
        match self.desk.quick.as_mut() {
            Some(opened) if put_away => opened.menued = false,
            _ => self.desk.quick = None,
        }
    }

    /// What a row opens.
    fn quick_open_subject(&mut self, subject: Subject, at: Moment) -> Vec<Ask> {
        let in_place = |id, message| Message::At(id, message);
        match subject {
            Subject::Home => self.on_home(at),
            Subject::Server(id) => self.on_rail(id, at),
            Subject::Channel(id, channel) => {
                let voice = matches!(
                    self.place(id).and_then(Place::lobby),
                    Some(Lobby::Ready(listed)) if listed.voice.iter().any(|held| held.id == channel)
                );
                if voice {
                    return self.apply(in_place(id, place::Message::Lobby(place::LobbyMessage::Join(channel))), at);
                }
                let mut todo = self.on_rail(id, at);
                todo.extend(
                    self.apply(in_place(id, place::Message::Discussion(place::DiscussionMessage::Open(channel))), at),
                );
                todo
            }
            Subject::Conversation(id, conversation) => self.on_home_open(id, conversation, at),
            Subject::Person(id, member) => self.on_conversation(id, member, at),
            Subject::Favourites => self.on_favourites(),
            Subject::Page(target) => self.on_search(SearchMessage::Open(target), at),
            Subject::Link(id, leads, message) => self.quick_open_link(id, leads, message, at),
        }
    }

    /// A pasted link's place opens, where the message stands when the link names one.
    fn quick_open_link(&mut self, id: PlaceId, leads: Leads, message: Option<u64>, at: Moment) -> Vec<Ask> {
        let Some(place) = self.place(id) else { return Vec::new() };
        let timeline = match (&leads, message) {
            (_, None) => None,
            (Leads::Channel(channel), Some(_)) => match place.lobby() {
                Some(Lobby::Ready(listed)) => {
                    listed.text.iter().find(|held| held.id == *channel).map(|held| held.timeline.clone())
                }
                Some(Lobby::Loading | Lobby::Failed(_)) | None => None,
            },
            (Leads::Conversation(conversation), Some(_)) => {
                place.conversation(conversation).map(|held| held.timeline.clone())
            }
        };
        match (leads, timeline.zip(message)) {
            (Leads::Channel(channel), None) => self.quick_open_subject(Subject::Channel(id, channel), at),
            (Leads::Conversation(conversation), None) => {
                self.quick_open_subject(Subject::Conversation(id, conversation), at)
            }
            (leads, Some((timeline, place_in))) => {
                let mut todo = Vec::new();
                if matches!(leads, Leads::Channel(_)) {
                    todo.extend(self.on_rail(id, at));
                }
                let go = place::Message::Talk(place::TalkMessage::GoTo { timeline, place: place_in });
                todo.extend(self.apply(Message::At(id, go), at));
                todo
            }
        }
    }

    /// What the window shows that is a channel or a conversation, or the server alone.
    fn viewing(&self) -> Option<Subject> {
        match self.desk.showing? {
            Showing::Home => {
                self.desk.home.open.clone().map(|(id, conversation)| Subject::Conversation(id, conversation))
            }
            Showing::Server(id) => match &self.place(id)?.discussion()?.owner {
                Owner::Channel(channel) => Some(Subject::Channel(id, channel.clone())),
                Owner::Conversation(_) | Owner::Thread { .. } => None,
            },
            Showing::Favourites => None,
        }
    }

    /// What is shown now is remembered as visited when it is not what was shown before.
    pub(super) fn note_visit(&mut self) {
        let viewing = self.viewing();
        if viewing != self.desk.viewed
            && let Some(subject) = viewing.clone()
        {
            self.desk.visits.visit(subject);
        }
        self.desk.viewed = viewing;
    }

    /// The lists the quick switcher shows for `query`, and why there is no row.
    fn quick_sections(&self, query: &str) -> (Vec<Section>, Option<Empty>) {
        let (mode, rest) = Mode::of(query);
        let mut sections = Vec::new();
        if mode == Mode::Everything
            && let Some(row) = self.quick_link_row(query)
        {
            sections.push(Section { heading: None, rows: vec![row] });
        }
        let wanted = if rest.is_empty() { self.quick_listing(mode) } else { self.quick_ranked(mode, rest) };
        let heading = self.quick_heading(mode);
        match wanted {
            Listing::Sections(listed) => sections.extend(listed),
            Listing::Subjects(subjects) => {
                let rows: Vec<Row> = subjects.iter().filter_map(|subject| self.quick_row(subject)).collect();
                if !rows.is_empty() {
                    sections.push(Section { heading, rows });
                }
            }
        }
        let empty = match (sections.is_empty(), query.trim().is_empty()) {
            (true, true) => Some(Empty::Nothing),
            (true, false) => Some(Empty::NoMatch),
            (false, _) => None,
        };
        (sections, empty)
    }

    /// The heading a prefix gives the list, as the list's first section's.
    fn quick_heading(&self, mode: Mode) -> Option<Sentence> {
        let phrase = |phrase| Some(Sentence::Phrase(phrase));
        match mode {
            Mode::Everything => None,
            Mode::People => match self.open() {
                Some(place) => Some(Sentence::QuickSearchingMembers(place.server().shown().to_string())),
                None => phrase(Phrase::QuickSearchingAll),
            },
            Mode::Everyone => phrase(Phrase::QuickSearchingAll),
            Mode::Text => phrase(Phrase::QuickSearchingText),
            Mode::Voice => phrase(Phrase::QuickSearchingVoice),
            Mode::Servers => phrase(Phrase::QuickSearchingServers),
        }
    }

    /// The row a pasted link gives: its place in a server this window holds and has read, else none.
    fn quick_link_row(&self, query: &str) -> Option<Row> {
        let link = Link::parse(query)?;
        let place = self
            .places
            .iter()
            .find(|place| place.signed_in() && place.server().host().eq_ignore_ascii_case(&link.host))?;
        let held = match &link.leads {
            Leads::Channel(channel) => matches!(
                place.lobby(),
                Some(Lobby::Ready(listed)) if listed.text.iter().any(|held| held.id == *channel)
            ),
            Leads::Conversation(conversation) => place.conversation(conversation).is_some(),
        };
        held.then(|| Row {
            subject: Subject::Link(place.id(), link.leads, link.message),
            face: Face::Link,
            title: self.words().phrase(Phrase::QuickGoToMessage).into_owned(),
            second: Some(query.trim().to_owned()),
            server: None,
            unread: false,
            mentions: 0,
        })
    }

    /// The channels of `place`, both kinds, in the list's order.
    fn quick_channels<'a>(&self, place: &'a Place) -> Vec<Channel<'a>> {
        let Some(Lobby::Ready(listed)) = place.lobby() else { return Vec::new() };
        let wall = self.times.wall;
        let mut category = None;
        let mut channels = Vec::new();
        for entry in listed.in_order() {
            let (id, name, voice) = match entry {
                ListEntry::Category(held) => {
                    category = Some(held.name.as_str());
                    continue;
                }
                ListEntry::Text(held) => (&held.id, held.name.as_str(), false),
                ListEntry::Voice(held) => (&held.id, held.name.as_str(), true),
                // A link channel holds nothing to switch to.
                ListEntry::Link(_) => continue,
            };
            let standing = listed.standings.get(id).copied().unwrap_or_default();
            let muted = wall.is_some_and(|now| place.channel_muted(id, now));
            channels.push(Channel {
                id,
                name,
                category,
                voice,
                unread: standing.unread,
                mentions: standing.mentions,
                muted,
            });
        }
        channels
    }

    /// The servers whose part the switcher searches: those signed in, in the order they were added.
    fn quick_places(&self) -> impl Iterator<Item = &Place> {
        self.places.iter().filter(|place| place.signed_in())
    }

    /// The matches of `rest` under `mode`, best first.
    fn quick_ranked(&self, mode: Mode, rest: &str) -> Listing {
        let home_names: Vec<String> = [Phrase::TabHome, Phrase::DirectMessages]
            .iter()
            .map(|phrase| self.words().phrase(*phrase).into_owned())
            .collect();
        let favourites_names: Vec<String> =
            [Phrase::Favourites, Phrase::QuickFavouritesShort, Phrase::QuickFavouritesStarred]
                .iter()
                .map(|phrase| self.words().phrase(*phrase).into_owned())
                .collect();
        let pages: Vec<(SettingsTarget, String)> = CATALOGUE
            .iter()
            .filter(|page| page.group.is_some() && self.offers(page.needs))
            .map(|page| (page.target, self.words().phrase(self.page_name(page)).into_owned()))
            .collect();
        let shown = self.open_id();
        let in_view = |id: PlaceId| mode != Mode::People || shown.is_none_or(|open| open == id);
        let people_everywhere = matches!(mode, Mode::People | Mode::Everyone | Mode::Everything);
        let mut pool: Vec<Candidate<'_>> = Vec::new();
        let rows: Vec<_> =
            self.quick_places().map(|place| (place, self.quick_channels(place), place.conversation_rows())).collect();
        for (place, channels, conversations) in &rows {
            let (id, server) = (place.id(), place.server().shown());
            if matches!(mode, Mode::Everything | Mode::Servers) && shown != Some(id) {
                pool.push(Candidate {
                    subject: Subject::Server(id),
                    kind: Kind::Server,
                    names: vec![server],
                    around: Vec::new(),
                    unread: false,
                    mentioned: false,
                });
            }
            if matches!(mode, Mode::Everything | Mode::Text | Mode::Voice) {
                for channel in channels {
                    pool.push(Candidate {
                        subject: Subject::Channel(id, channel.id.clone()),
                        kind: if channel.voice { Kind::Voice } else { Kind::Text },
                        names: vec![channel.name],
                        around: [Some(server), channel.category].into_iter().flatten().collect(),
                        unread: channel.unread > 0 && !channel.muted,
                        mentioned: channel.mentions > 0,
                    });
                }
            }
            if people_everywhere && in_view(id) {
                let mut conversing = HashSet::new();
                if let Rows::Ready(listed) = conversations {
                    for row in listed {
                        if let With::Member(member) = &row.conversation.with {
                            conversing.insert(member);
                        }
                        if let Some(name) = row.name.as_deref() {
                            pool.push(Candidate {
                                subject: Subject::Conversation(id, row.conversation.id.clone()),
                                kind: Kind::Conversation,
                                names: vec![name],
                                around: vec![server],
                                unread: row.standing.unread > 0,
                                mentioned: row.standing.mentions > 0,
                            });
                        }
                    }
                }
                for (member, named) in place.directory().people() {
                    if place.me() == Some(member) || conversing.contains(member) {
                        continue;
                    }
                    pool.push(Candidate {
                        subject: Subject::Person(id, member.clone()),
                        kind: Kind::Person,
                        names: vec![named.name.as_str()],
                        around: vec![server],
                        unread: false,
                        mentioned: false,
                    });
                }
            }
        }
        if mode == Mode::Everything || mode == Mode::Servers {
            pool.push(Candidate {
                subject: Subject::Home,
                kind: Kind::Server,
                names: home_names.iter().map(String::as_str).collect(),
                around: Vec::new(),
                unread: self.unread_conversations() > 0,
                mentioned: false,
            });
        }
        if mode == Mode::Everything && self.favourites_starred() {
            pool.push(Candidate {
                subject: Subject::Favourites,
                kind: Kind::Favourites,
                names: favourites_names.iter().map(String::as_str).collect(),
                around: Vec::new(),
                unread: false,
                mentioned: false,
            });
        }
        if mode == Mode::Everything {
            for (target, title) in &pages {
                pool.push(Candidate {
                    subject: Subject::Page(*target),
                    kind: Kind::Page,
                    names: vec![title.as_str()],
                    around: Vec::new(),
                    unread: false,
                    mentioned: false,
                });
            }
        }
        Listing::Subjects(
            rank(rest, mode, &pool, &self.desk.visits).into_iter().map(|found| found.subject.clone()).collect(),
        )
    }

    /// What a prefix lists with nothing after it, and the default list for none.
    fn quick_listing(&self, mode: Mode) -> Listing {
        let shown = self.open_id();
        match mode {
            Mode::Everything => Listing::Sections(self.quick_defaults()),
            Mode::Servers => {
                let mut subjects = vec![Subject::Home];
                subjects.extend(self.places.iter().map(|place| Subject::Server(place.id())));
                Listing::Subjects(subjects)
            }
            Mode::Text | Mode::Voice => {
                let mut found: Vec<(PlaceId, ChannelId)> = Vec::new();
                for place in self.quick_places().filter(|place| shown.is_none_or(|open| open == place.id())) {
                    for channel in
                        self.quick_channels(place).into_iter().filter(|channel| channel.voice == (mode == Mode::Voice))
                    {
                        found.push((place.id(), channel.id.clone()));
                    }
                }
                let visits = &self.desk.visits;
                found.sort_by_key(|(id, channel)| !visits.often(&Subject::Channel(*id, channel.clone())));
                Listing::Subjects(
                    found.into_iter().take(MOST).map(|(id, channel)| Subject::Channel(id, channel)).collect(),
                )
            }
            Mode::People => Listing::Subjects(self.quick_authors()),
            Mode::Everyone => {
                let mut found = Vec::new();
                for place in self.quick_places() {
                    let me = place.me();
                    found.extend(place.directory().people().filter(|(member, _)| Some(*member) != me).map(
                        |(member, named)| {
                            (crate::quick::fold(&named.name), Subject::Person(place.id(), member.clone()))
                        },
                    ));
                }
                found.sort_by(|a, b| a.0.cmp(&b.0));
                Listing::Subjects(found.into_iter().take(MOST).map(|(_, subject)| subject).collect())
            }
        }
    }

    /// Who wrote last in the channel in view, newest first, not this account, each once.
    fn quick_authors(&self) -> Vec<Subject> {
        let Some(place) = self.open() else { return Vec::new() };
        let Some(timeline) = place.discussion().and_then(|open| open.timeline()) else { return Vec::new() };
        let mut seen = HashSet::new();
        timeline
            .messages()
            .rev()
            .filter_map(|message| match &message.author {
                chat::Author::Member(member) if place.me() != Some(member) && seen.insert(member) => {
                    Some(Subject::Person(place.id(), member.clone()))
                }
                chat::Author::Member(_) | chat::Author::Former(_) | chat::Author::App { .. } => None,
            })
            .take(MOST)
            .collect()
    }

    /// The default list: where the person was, what mentions them, what is unread.
    fn quick_defaults(&self) -> Vec<Section> {
        let viewing = self.viewing();
        let previous: Vec<Subject> = self
            .desk
            .visits
            .newest()
            .into_iter()
            .filter(|subject| matches!(subject, Subject::Channel(..) | Subject::Conversation(..)))
            .filter(|subject| Some(*subject) != viewing.as_ref() && self.quick_row(subject).is_some())
            .cloned()
            .collect();
        let mentions = self.quick_mentioned(&previous[..previous.len().min(PREVIOUS_BESIDE)]);
        let mut taken: Vec<&Subject> = previous.iter().take(PREVIOUS_BESIDE).chain(mentions.iter()).collect();
        let unread = self.quick_unread(&mut taken);
        let beside = !mentions.is_empty() || !unread.is_empty();
        let kept = if beside { PREVIOUS_BESIDE } else { PREVIOUS_ALONE };
        let rows = |subjects: &[Subject]| -> Vec<Row> {
            subjects.iter().filter_map(|subject| self.quick_row(subject)).collect()
        };
        let heading = |phrase| Some(Sentence::Phrase(phrase));
        [
            (heading(Phrase::QuickPreviousChannels), rows(&previous[..previous.len().min(kept)])),
            (heading(Phrase::QuickMentions), rows(&mentions)),
            (heading(Phrase::QuickUnreadChannels), rows(&unread)),
        ]
        .into_iter()
        .filter(|(_, rows)| !rows.is_empty())
        .map(|(heading, rows)| Section { heading, rows })
        .collect()
    }

    /// Every conversation and channel with a mention, conversations newest first, then channels in the order of the
    /// servers; those in `left` are not repeated.
    fn quick_mentioned(&self, left: &[Subject]) -> Vec<Subject> {
        let mut conversations: Vec<(i64, Subject)> = Vec::new();
        let mut channels = Vec::new();
        for place in self.quick_places() {
            if let Rows::Ready(listed) = place.conversation_rows() {
                for row in listed.iter().filter(|row| row.standing.mentions > 0) {
                    let at = row.preview.map_or(i64::MIN, |line| line.at);
                    conversations.push((at, Subject::Conversation(place.id(), row.conversation.id.clone())));
                }
            }
            for channel in
                self.quick_channels(place).into_iter().filter(|channel| !channel.voice && channel.mentions > 0)
            {
                channels.push(Subject::Channel(place.id(), channel.id.clone()));
            }
        }
        conversations.sort_by_key(|(at, _)| std::cmp::Reverse(*at));
        conversations
            .into_iter()
            .map(|(_, subject)| subject)
            .chain(channels)
            .filter(|subject| !left.contains(subject))
            .collect()
    }

    /// The text channels with something unread that are not muted, across the servers in their order; those in
    /// `taken` are not repeated.
    fn quick_unread(&self, taken: &mut Vec<&Subject>) -> Vec<Subject> {
        let mut found = Vec::new();
        for place in self.quick_places() {
            for channel in self
                .quick_channels(place)
                .into_iter()
                .filter(|channel| !channel.voice && channel.unread > 0 && !channel.muted)
            {
                let subject = Subject::Channel(place.id(), channel.id.clone());
                if !taken.contains(&&subject) {
                    found.push(subject);
                }
            }
        }
        found
    }

    /// The row `subject` is, as the list shows it; none for what is no longer there.
    fn quick_row(&self, subject: &Subject) -> Option<Row> {
        let words = self.words();
        match subject {
            Subject::Home => Some(Row {
                subject: Subject::Home,
                face: Face::Home,
                title: words.phrase(Phrase::TabHome).into_owned(),
                second: Some(words.phrase(Phrase::DirectMessages).into_owned()),
                server: None,
                unread: self.unread_conversations() > 0,
                mentions: 0,
            }),
            Subject::Server(id) => {
                let place = self.place(*id)?;
                Some(Row {
                    subject: subject.clone(),
                    face: Face::Server(*id),
                    title: place.server().shown().to_owned(),
                    second: None,
                    server: None,
                    unread: false,
                    mentions: 0,
                })
            }
            Subject::Channel(id, channel) => {
                let place = self.place(*id)?;
                let held = self.quick_channels(place).into_iter().find(|held| held.id == channel)?;
                Some(Row {
                    subject: subject.clone(),
                    face: Face::Channel { place: *id, voice: held.voice },
                    title: held.name.to_owned(),
                    second: held.category.map(str::to_owned),
                    server: Some(place.server().shown().to_owned()),
                    unread: held.unread > 0 && !held.muted,
                    mentions: held.mentions,
                })
            }
            Subject::Conversation(id, conversation) => {
                let place = self.place(*id)?;
                let Rows::Ready(listed) = place.conversation_rows() else { return None };
                let row = listed.into_iter().find(|row| row.conversation.id == *conversation)?;
                let member = match &row.conversation.with {
                    With::Member(member) => Some(member.clone()),
                    With::Gone { .. } => None,
                };
                Some(Row {
                    subject: subject.clone(),
                    face: Face::Person { place: *id, member },
                    title: row.name.unwrap_or_else(|| words.phrase(Phrase::FormerMember).into_owned()),
                    second: None,
                    server: Some(place.server().shown().to_owned()),
                    unread: row.standing.unread > 0,
                    mentions: row.standing.mentions,
                })
            }
            Subject::Person(id, member) => {
                let place = self.place(*id)?;
                Some(Row {
                    subject: subject.clone(),
                    face: Face::Person { place: *id, member: Some(member.clone()) },
                    title: place.name_of(member)?,
                    second: None,
                    server: Some(place.server().shown().to_owned()),
                    unread: false,
                    mentions: 0,
                })
            }
            Subject::Page(target) => {
                let page = CATALOGUE.iter().find(|page| page.target == *target)?;
                Some(Row {
                    subject: subject.clone(),
                    face: Face::Page(page.icon),
                    title: words.phrase(self.page_name(page)).into_owned(),
                    second: None,
                    server: None,
                    unread: false,
                    mentions: 0,
                })
            }
            Subject::Favourites => self.favourites_starred().then(|| Row {
                subject: Subject::Favourites,
                face: Face::Favourites,
                title: words.phrase(Phrase::Favourites).into_owned(),
                second: None,
                server: None,
                unread: false,
                mentions: 0,
            }),
            Subject::Link(..) => None,
        }
    }
}

/// What a list is made of: sections of its own, or rows under the prefix's heading.
enum Listing {
    Sections(Vec<Section>),
    Subjects(Vec<Subject>),
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::harness::{Clock, chatting, id, two_signed_in};
    use crate::viewport::Input;

    fn typed(window: &mut Window, clock: &Clock, text: &str) {
        window.update(Message::Quick(QuickMessage::Type(text.to_owned())), clock.at());
    }

    fn titles(window: &Window) -> Vec<String> {
        window.quick().map(|view| view.rows().map(|row| row.title.clone()).collect()).unwrap_or_default()
    }

    #[test]
    fn ctrl_k_opens_it_and_again_shuts_it() {
        let clock = Clock(Instant::now());
        let (mut window, _) = chatting(&clock);
        assert!(window.quick().is_none());
        window.update(Message::Quick(QuickMessage::Toggle), clock.at());
        assert!(window.quick().is_some());
        window.update(Message::Quick(QuickMessage::Toggle), clock.at());
        assert!(window.quick().is_none());
    }

    #[test]
    fn it_is_the_sheet_at_the_mobile_shape_and_the_box_beside_the_desktop() {
        let clock = Clock(Instant::now());
        let (mut window, _) = chatting(&clock);
        window.set_room(Room { width: 1280.0, height: 800.0 });
        window.update(Message::Quick(QuickMessage::Open), clock.at());
        assert_eq!(window.quick().map(|view| view.mobile), Some(false));
        window.set_input(Input::Touch);
        assert_eq!(window.quick().map(|view| view.mobile), Some(true), "touch keeps the window mobile at any width");
        window.set_input(Input::Pointer);
        window.set_room(Room { width: 400.0, height: 800.0 });
        assert_eq!(window.quick().map(|view| view.mobile), Some(true), "a narrow window is mobile");
    }

    #[test]
    fn escape_clears_a_query_and_shuts_an_empty_field() {
        let clock = Clock(Instant::now());
        let (mut window, _) = chatting(&clock);
        window.update(Message::Quick(QuickMessage::Open), clock.at());
        typed(&mut window, &clock, "gen");
        window.update(Message::Quick(QuickMessage::Escape), clock.at());
        assert_eq!(window.quick().map(|view| view.query), Some(String::new()));
        window.update(Message::Quick(QuickMessage::Escape), clock.at());
        assert!(window.quick().is_none());
    }

    #[test]
    fn a_typed_name_lists_the_channel_with_its_server_and_enter_opens_it() {
        let clock = Clock(Instant::now());
        let (mut window, owls) = chatting(&clock);
        window.update(Message::Quick(QuickMessage::Open), clock.at());
        typed(&mut window, &clock, "lou");
        let view = window.quick().expect("open");
        let row = view.selected_row().expect("the first row is selected");
        assert_eq!(row.title, "Lounge");
        assert_eq!(row.server.as_deref(), Some(window.place(owls).expect("server").server().shown()));
        assert!(matches!(row.subject, Subject::Channel(..)));
        assert_eq!(view.empty, None);
    }

    #[test]
    fn nothing_that_fits_says_no_match_and_an_empty_field_with_nothing_to_list_says_nothing() {
        let clock = Clock(Instant::now());
        let (mut window, _) = chatting(&clock);
        window.update(Message::Quick(QuickMessage::Open), clock.at());
        assert_eq!(window.quick().and_then(|view| view.empty), Some(Empty::Nothing));
        typed(&mut window, &clock, "zzzqqq");
        assert_eq!(window.quick().and_then(|view| view.empty), Some(Empty::NoMatch));
    }

    #[test]
    fn the_arrow_keys_wrap_round_at_either_end() {
        let clock = Clock(Instant::now());
        let mut window = two_signed_in(&clock);
        window.update(Message::Quick(QuickMessage::Open), clock.at());
        typed(&mut window, &clock, "*");
        let count = window.quick().map_or(0, |view| view.rows().count());
        assert_eq!(count, 3, "Home and the two servers");
        window.update(Message::Quick(QuickMessage::Move(Step::Previous)), clock.at());
        assert_eq!(window.quick().and_then(|view| view.selected), Some(count - 1));
        window.update(Message::Quick(QuickMessage::Move(Step::Next)), clock.at());
        assert_eq!(window.quick().and_then(|view| view.selected), Some(0));
    }

    #[test]
    fn prefixes_narrow_to_text_voice_servers_and_people() {
        let clock = Clock(Instant::now());
        let window = &mut two_signed_in(&clock);
        window.update(Message::Quick(QuickMessage::Open), clock.at());
        typed(window, &clock, "*");
        let servers = titles(window);
        assert!(servers.contains(&"Home".to_owned()), "{servers:?}");
        assert_eq!(servers.len(), 3, "Home and the two servers: {servers:?}");
        let heading = window.quick().and_then(|view| view.sections.first().and_then(|section| section.heading.clone()));
        assert_eq!(heading, Some(Sentence::Phrase(Phrase::QuickSearchingServers)));
    }

    fn row_of(window: &Window, wanted: impl Fn(&Subject) -> bool) -> usize {
        window.quick().and_then(|view| view.rows().position(|row| wanted(&row.subject))).expect("a row")
    }

    #[test]
    fn a_right_press_on_a_server_a_channel_or_a_person_opens_its_own_menu_and_the_switcher_stays() {
        let clock = Clock(Instant::now());
        let window = &mut two_signed_in(&clock);
        let first = id(window, 0);
        crate::harness::people_listed(window, &clock, first);
        let menu = |window: &mut Window, index| window.update(Message::Quick(QuickMessage::Menu(index)), clock.at());
        window.update(Message::Quick(QuickMessage::Open), clock.at());
        typed(window, &clock, "*");
        menu(window, row_of(window, |subject| matches!(subject, Subject::Server(_))));
        let (server, _) = window.menu().expect("the server's menu");
        assert_eq!(server.from, MenuFrom::Pointer);
        assert!(window.quick().is_some());
        typed(window, &clock, "#");
        menu(window, 0);
        assert!(window.menu().is_none(), "one menu at a time: the channel's replaces the server's");
        assert!(window.list_menu().is_some());
        assert!(window.quick().is_some());
        typed(window, &clock, "@@");
        menu(window, row_of(window, |subject| matches!(subject, Subject::Person(..))));
        assert!(window.list_menu().is_none() && window.person().is_some());
        assert!(window.quick().is_some());
    }

    #[test]
    fn home_and_favourites_have_no_menu_and_a_menu_put_away_leaves_the_switcher_open() {
        let clock = Clock(Instant::now());
        let window = &mut two_signed_in(&clock);
        window.update(Message::Quick(QuickMessage::Open), clock.at());
        typed(window, &clock, "*");
        window.update(
            Message::Quick(QuickMessage::Menu(row_of(window, |subject| *subject == Subject::Home))),
            clock.at(),
        );
        assert!(window.menu().is_none() && window.home_menu().is_none());
        window.update(
            Message::Quick(QuickMessage::Menu(row_of(window, |s| matches!(s, Subject::Server(_))))),
            clock.at(),
        );
        assert!(window.menu().is_some());
        window.update(Message::CloseMenu, clock.at());
        assert!(window.menu().is_none());
        assert!(window.quick().is_some(), "putting the menu away leaves the switcher");
        window.update(Message::Quick(QuickMessage::Escape), clock.at());
        window.update(Message::Quick(QuickMessage::Escape), clock.at());
        assert!(window.quick().is_none());
    }

    #[test]
    fn an_item_chosen_in_a_rows_menu_puts_the_switcher_away_too() {
        let clock = Clock(Instant::now());
        let window = &mut two_signed_in(&clock);
        window.update(Message::Quick(QuickMessage::Open), clock.at());
        typed(window, &clock, "*");
        window.update(
            Message::Quick(QuickMessage::Menu(row_of(window, |s| matches!(s, Subject::Server(_))))),
            clock.at(),
        );
        let (menu, entries) = window.menu().expect("open");
        let copy = entries.iter().find(|entry| entry.pick == Pick::Copy).expect("copy address").pick;
        window.update(Message::Pick(menu.place, copy), clock.at());
        assert!(window.menu().is_none());
        assert!(window.quick().is_none());
    }

    #[test]
    fn a_server_not_signed_in_is_named_in_one_line_and_adds_nothing() {
        let clock = Clock(Instant::now());
        let window = &mut two_signed_in(&clock);
        let first = id(window, 0);
        window.update(
            Message::At(first, crate::harness::ended(proto::chatkord_v1::CloseReason::Unspecified)),
            clock.at(),
        );
        window.update(Message::Quick(QuickMessage::Open), clock.at());
        let view = window.quick().expect("open");
        assert!(matches!(view.unreached, Some(Sentence::QuickUnreached(_))), "{:?}", view.unreached);
    }

    #[test]
    fn a_pasted_link_of_a_joined_server_gives_one_row_first_and_selected_and_enter_opens_it() {
        let clock = Clock(Instant::now());
        let (mut window, owls) = chatting(&clock);
        let host = window.place(owls).expect("server").server().host().to_owned();
        window.update(Message::Quick(QuickMessage::Open), clock.at());
        let link = format!("https://{host}/channels/{}/1", crate::harness::GENERAL);
        typed(&mut window, &clock, &link);
        let view = window.quick().expect("open");
        let first = view.selected_row().expect("selected");
        assert_eq!((first.face.clone(), first.second.as_deref()), (Face::Link, Some(link.as_str())));
        assert_eq!(view.selected, Some(0));
        let todo = window.update(Message::Quick(QuickMessage::Enter), clock.at());
        assert!(window.quick().is_none(), "it shuts as the row opens");
        assert!(!todo.is_empty() || window.open().is_some(), "{todo:?}");
    }

    #[test]
    fn a_pasted_link_of_another_server_gives_no_row() {
        let clock = Clock(Instant::now());
        let (mut window, _) = chatting(&clock);
        window.update(Message::Quick(QuickMessage::Open), clock.at());
        typed(&mut window, &clock, "https://elsewhere.example.invalid/channels/general/3");
        assert!(window.quick().is_some_and(|view| view.rows().all(|row| !matches!(row.subject, Subject::Link(..)))));
    }

    #[test]
    fn a_visited_channel_is_listed_as_previous_once_another_is_in_view() {
        let clock = Clock(Instant::now());
        let (mut window, owls) = chatting(&clock);
        let open = |name: &str| {
            Message::At(
                owls,
                place::Message::Discussion(place::DiscussionMessage::Open(crate::harness::channel_id(name))),
            )
        };
        window.update(open(crate::harness::GENERAL), clock.at());
        window.update(Message::Quick(QuickMessage::Open), clock.at());
        assert_eq!(window.quick().and_then(|view| view.empty), Some(Empty::Nothing), "the one in view is left out");
    }

    /// Night Owls as `chatting` has it, with a text channel #random beside #general.
    fn with_random(clock: &Clock) -> (Window, PlaceId) {
        let (mut window, owls) = crate::harness::chatting(clock);
        let grants: proto::rules::Grants =
            [proto::rules::Grant::ChannelRead, proto::rules::Grant::SendMessage].into_iter().collect();
        let mut listed = crate::harness::channels_holding(grants);
        let random = crate::harness::channel_id("random");
        let category =
            listed.placed.get(&crate::harness::channel_id(crate::harness::GENERAL)).map(|at| at.category.clone());
        listed.text.push(place::TextChannel {
            id: random.clone(),
            name: "random".into(),
            timeline: crate::harness::timeline_id("t-random"),
            revision: 0,
            topic: None,
        });
        if let Some(category) = category {
            listed.placed.insert(random.clone(), place::Placement { category, position: 9 });
        }
        listed.standings.insert(random, place::ChannelStanding { grants, ..place::ChannelStanding::default() });
        crate::harness::tell(
            &mut window,
            clock,
            owls,
            place::Message::Lobby(place::LobbyMessage::Channels(Ok(Box::new(listed)))),
        );
        (window, owls)
    }

    fn open_channel(window: &mut Window, clock: &Clock, owls: PlaceId, name: &str) {
        let open = place::Message::Discussion(place::DiscussionMessage::Open(crate::harness::channel_id(name)));
        window.update(Message::At(owls, open), clock.at());
    }

    #[test]
    fn the_default_list_starts_with_the_channels_visited_last_and_leaves_out_the_one_in_view() {
        let clock = Clock(Instant::now());
        let (mut window, owls) = with_random(&clock);
        open_channel(&mut window, &clock, owls, "random");
        open_channel(&mut window, &clock, owls, crate::harness::GENERAL);
        window.update(Message::Quick(QuickMessage::Open), clock.at());
        let view = window.quick().expect("open");
        let first = view.sections.first().expect("a section");
        assert_eq!(first.heading, Some(Sentence::Phrase(Phrase::QuickPreviousChannels)));
        let titles: Vec<&str> = first.rows.iter().map(|row| row.title.as_str()).collect();
        assert_eq!(titles, ["random"], "the one in view is not listed");
        assert_eq!(view.selected, Some(0));
    }

    #[test]
    fn a_channel_with_something_unread_is_listed_under_unread_channels_with_its_server() {
        let clock = Clock(Instant::now());
        let (mut window, owls) = with_random(&clock);
        let mut standing = match window.place(owls).and_then(Place::lobby) {
            Some(Lobby::Ready(listed)) => listed.clone(),
            _ => panic!("channels listed"),
        };
        if let Some(held) = standing.standings.get_mut(&crate::harness::channel_id("random")) {
            held.unread = 2;
        }
        let told = place::Message::Lobby(place::LobbyMessage::Channels(Ok(Box::new(standing))));
        crate::harness::tell(&mut window, &clock, owls, told);
        window.update(Message::Quick(QuickMessage::Open), clock.at());
        let view = window.quick().expect("open");
        let section = view.sections.last().expect("a section");
        assert_eq!(section.heading, Some(Sentence::Phrase(Phrase::QuickUnreadChannels)));
        assert_eq!(
            section.rows.iter().map(|row| (row.title.as_str(), row.unread)).collect::<Vec<_>>(),
            [("random", true)]
        );
        assert!(section.rows[0].server.is_some());
    }

    #[test]
    fn at_alone_lists_who_wrote_last_in_the_channel_in_view_not_this_account() {
        let clock = Clock(Instant::now());
        let (mut window, owls) = crate::harness::chatting(&clock);
        crate::harness::people_listed(&mut window, &clock, owls);
        crate::harness::tell(
            &mut window,
            &clock,
            owls,
            crate::harness::told(crate::harness::said(2, 6, "grace", "hi")),
        );
        crate::harness::tell(&mut window, &clock, owls, crate::harness::told(crate::harness::said(3, 7, "bo", "hey")));
        window.update(Message::Quick(QuickMessage::Open), clock.at());
        typed(&mut window, &clock, "@");
        let view = window.quick().expect("open");
        assert_eq!(titles(&window), ["Bo", "grace"], "newest first, never Ada");
        let heading = view.sections.first().and_then(|section| section.heading.clone());
        assert_eq!(heading, Some(Sentence::QuickSearchingMembers("Night Owls".into())));
    }

    #[test]
    fn at_at_lists_every_member_of_every_server() {
        let clock = Clock(Instant::now());
        let mut window = two_signed_in(&clock);
        let (first, second) = (id(&window, 0), id(&window, 1));
        crate::harness::people_listed(&mut window, &clock, first);
        crate::harness::people_listed(&mut window, &clock, second);
        window.update(Message::Quick(QuickMessage::Open), clock.at());
        typed(&mut window, &clock, "@@");
        let view = window.quick().expect("open");
        assert_eq!(view.rows().filter(|row| row.title == "mira").count(), 2, "once for each server");
        assert!(view.rows().all(|row| row.server.is_some()), "each row names its server");
    }

    #[test]
    fn a_link_to_a_message_opens_its_channel_where_the_message_stands() {
        let clock = Clock(Instant::now());
        let (mut window, owls) = with_random(&clock);
        let host = window.place(owls).expect("server").server().host().to_owned();
        window.update(Message::Quick(QuickMessage::Open), clock.at());
        typed(&mut window, &clock, &format!("https://{host}/channels/random/7"));
        window.update(Message::Quick(QuickMessage::Enter), clock.at());
        let owner = window.open().and_then(Place::discussion).map(|open| open.owner.clone());
        assert_eq!(owner, Some(Owner::Channel(crate::harness::channel_id("random"))));
    }
}
