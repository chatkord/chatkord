//! Searching the messages this account reads, from the field at the server's level that every page of the server shows:
//! one search per place, always of the whole server; and, in the conversation Home shows, a search of its own, always
//! of that conversation. What is typed in the header's field, words and `key:value`
//! filters ([`chat::Typed`]), is asked of the server once typing pauses; Enter asks it at once and opens a column
//! in the members' place listing the matches newest first as messages and as files, and a press on one opens where it was
//! written, at the message.

use super::*;
use crate::place::ops;
use chat::{Fields, Fill, Found, Home, RowKey, Scroll, Typed};
use choices::SearchOf;
use proto::rules::MAX_SEARCH_CHARS;

/// How long typing must pause before what is typed is asked of the server.
pub const SEARCH_PAUSE: Duration = Duration::from_millis(300);

/// A search being made: what is typed, whether its results column is open, and where it stands.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Search {
    /// What is typed, within [`MAX_SEARCH_CHARS`] scalar values.
    pub typed: String,
    /// The results column is open; its close and a press outside it where it is over the content put it away, the text
    /// staying; clearing the field closes it too.
    pub open: bool,
    /// Where it stands.
    pub stage: SearchStage,
    /// Where the caret is in `typed`, in characters.
    pub caret: usize,
    /// Where the host is to put the caret, after taking a suggestion; cleared by the next edit.
    pub place: Option<usize>,
    /// The suggestions are put away until something is typed: Escape or Enter closed them.
    pub quiet: bool,
    /// The entry the arrow keys reached; none while they have not been used.
    pub reached: Option<usize>,
}

/// A step of the arrow keys through the suggestions.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Walk {
    /// Down: the next entry, the first after the last.
    Next,
    /// Up: the previous entry, the last before the first.
    Previous,
}

/// Where a search stands.
#[derive(Clone, Debug, Default, PartialEq)]
pub enum SearchStage {
    /// What is typed holds no word and no filter that names something, so there is nothing to ask.
    #[default]
    Blank,
    /// Typed, and asked once typing has paused since `at`.
    Waiting {
        /// What it looks for.
        query: Fields,
        /// When it was last typed.
        at: Instant,
    },
    /// The first page is asked and not yet answered.
    Asking(Fields),
    /// Answered.
    Found {
        /// What it looked for.
        query: Fields,
        /// The matches read, newest first, none when nothing matches; and the last's message, where more follow it.
        found: crate::Paged<Vec<Found>, MessageId>,
        /// A page after the last is asked and not yet answered.
        reading: bool,
    },
    /// The first page could not be had.
    Failed {
        /// What it looked for.
        query: Fields,
        /// Why not.
        why: LinkError,
    },
}

/// An attachment whose name matched, with the message it is attached to.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FoundFile<'a> {
    /// The message the file is attached to; pressing the file opens it.
    pub found: &'a Found,
    /// The file, as the message carries it.
    pub attached: &'a chat::Attachment,
}

impl FoundFile<'_> {
    /// Whether it is a picture, which its row shows as one; else a file.
    pub fn picture(&self) -> bool {
        matches!(self.attached.media, proto::files::MediaType::Picture(_))
    }
}

/// What the search column asks of the place.
#[derive(Clone, Debug, PartialEq)]
pub enum SearchMessage {
    /// Enter in the header's field holding text: what it says is asked at once and the results column opens, with what
    /// it has to say where there is nothing to ask.
    Run,
    /// The column's close, or a press on the scrim of one over the content: it is put away, the text staying.
    Close,
    /// The field's text changed.
    Type(String),
    /// The field's caret is at this byte of the text.
    Caret(usize),
    /// An arrow key walks the suggestions.
    Walk(Walk),
    /// The suggestion at this place was pressed: it is taken.
    Take(usize),
    /// The field gained the focus: its suggestions, put away when the place changed or Escape closed them, show again.
    Focus,
    /// "Clear" over the recent searches: those of the place searched are forgotten.
    ClearRecent,
    /// Escape while suggestions are shown: they are put away, the text staying.
    Quiet,
    /// The field's clear button, or Escape in it: the text goes and the results column is put away.
    Clear,
    /// "Try again" over a search that could not be had.
    Retry,
    /// "Show more" under the matches.
    More,
    /// A page of the server's answer to the search asked.
    Answered {
        /// What was asked.
        query: Box<Fields>,
        /// The match the page follows; none for the first page.
        before: Option<MessageId>,
        /// The page, or why it could not be had.
        page: Result<chat::Results, LinkError>,
    },
    /// A message or a file listed was pressed: the timeline opens where the message stands.
    OpenFound(MessageId),
    /// A match of a search the window made of many servers, pressed in this one: its timeline opens where it stands.
    Open(Box<Found>),
    /// A page of this server's answer to a search the window asked of many servers.
    Roamed {
        /// What was asked.
        query: Box<Fields>,
        /// The match the page follows; none for the first page.
        before: Option<MessageId>,
        /// The page, or why it could not be had.
        page: Result<chat::Results, LinkError>,
    },
}

impl Search {
    /// What was typed, ready to be asked at `now`; `ask` is what it says, none when that is nothing to ask.
    fn typed(text: String, ask: Option<Fields>, now: Instant, was: Option<&Search>) -> Search {
        let stage = match ask {
            None => SearchStage::Blank,
            // Another space or mark changes no field: the answer in hand stands.
            Some(query) => match was.map(|was| &was.stage) {
                Some(
                    SearchStage::Waiting { query: held, .. }
                    | SearchStage::Asking(held)
                    | SearchStage::Found { query: held, .. }
                    | SearchStage::Failed { query: held, .. },
                ) if *held == query => was.map_or(SearchStage::Blank, |was| was.stage.clone()),
                _ => SearchStage::Waiting { query, at: now },
            },
        };
        let caret = text.chars().count();
        Search { typed: text, open: was.is_some_and(|was| was.open), stage, caret, ..Search::default() }
    }

    /// The entry the keys are on in `suggestions`: the one the arrows reached, else the one it starts on.
    pub fn highlighted(&self, suggestions: &chat::Suggestions) -> Option<usize> {
        self.reached.filter(|at| *at < suggestions.entries.len()).or(suggestions.starts_on())
    }

    /// The matches shown, when there are answered ones.
    pub fn found(&self) -> &[Found] {
        match &self.stage {
            SearchStage::Found { found, .. } => found.items(),
            SearchStage::Blank | SearchStage::Waiting { .. } | SearchStage::Asking(_) | SearchStage::Failed { .. } => {
                &[]
            }
        }
    }

    /// The matches whose message text matched, newest first: the column's Messages.
    pub fn messages(&self) -> impl Iterator<Item = &Found> {
        self.found().iter().filter(|found| found.in_body)
    }

    /// The attachments whose names matched, newest message first and each message's in the order sent: the column's
    /// Files. A file its message does not carry is passed over.
    pub fn files(&self) -> impl Iterator<Item = FoundFile<'_>> {
        self.found().iter().flat_map(|found| {
            found.files.iter().filter_map(move |file| {
                let attached = found.message.attachments.iter().find(|attached| attached.file == *file)?;
                Some(FoundFile { found, attached })
            })
        })
    }

    /// Whether Show more is offered under the matches: more follow the last, and none are being read.
    pub fn more(&self) -> bool {
        matches!(&self.stage, SearchStage::Found { found, reading: false, .. } if found.more())
    }

    /// What is searched for, as the column says it found nothing for it: what is typed, without the spaces around it.
    pub fn searched(&self) -> &str {
        self.typed.trim()
    }

    /// When a search that waits for typing to pause may be asked.
    fn due(&self) -> Option<Instant> {
        match &self.stage {
            SearchStage::Waiting { at, .. } => Some(*at + SEARCH_PAUSE),
            SearchStage::Blank | SearchStage::Asking(_) | SearchStage::Found { .. } | SearchStage::Failed { .. } => {
                None
            }
        }
    }
}

/// `page` added to the matches `found`, a match read before passed over; more follow the last where the page says so.
pub(crate) fn extended(found: &mut crate::Paged<Vec<Found>, MessageId>, page: chat::Results) {
    let held = found.items();
    let fresh: Vec<Found> =
        page.found.into_iter().filter(|new| held.iter().all(|old| old.message.id != new.message.id)).collect();
    let last = fresh.last().or(held.last()).map(|last| last.message.id.clone());
    found.extend(fresh, last.filter(|_| page.older));
}

/// Where a search's match was written, as its card names it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum FoundIn {
    /// A channel, by its name.
    Channel(String),
    /// A thread, by its channel's name.
    Thread(String),
    /// A conversation, by the other person's name; none for one who is gone.
    Person(Option<String>),
    /// A timeline this window does not know.
    Unknown,
}

impl chat::Names for Place {
    fn members(&self, name: &str) -> Vec<terms::MemberId> {
        self.directory.named(name)
    }

    fn me(&self) -> Option<terms::MemberId> {
        Place::me(self).cloned()
    }

    fn channel(&self, name: &str) -> Option<TimelineId> {
        let Some(Lobby::Ready(listed)) = self.lobby() else { return None };
        let channel = listed.text.iter().find(|channel| channel.name.eq_ignore_ascii_case(name))?;
        Some(channel.timeline.clone())
    }
}

impl Place {
    /// The search of the whole server, unless the server does not serve search: then there is none to show.
    pub fn search(&self) -> Option<&Search> {
        self.search_of(Pane::Content)
    }

    /// The search in `pane`: the server's in its content, the conversation's in Home's seat while it shows one; none
    /// elsewhere, or where the server does not serve search.
    pub fn search_of(&self, pane: Pane) -> Option<&Search> {
        if !self.served.on(proto::rules::Switch::Search) {
            return None;
        }
        match pane {
            Pane::Content => Some(&self.search),
            Pane::Home => self.search_site(pane).map(|_| &self.home_search),
            Pane::CallChat | Pane::Thread => None,
        }
    }

    /// What the search in `pane` asks of: the whole server, or the conversation Home shows; none where `pane` has no
    /// search.
    fn search_site(&self, pane: Pane) -> Option<SearchOf> {
        match pane {
            Pane::Content => Some(SearchOf::Server),
            Pane::Home => match self.home_discussion().map(|open| &open.owner) {
                Some(Owner::Conversation(id)) => Some(SearchOf::Conversation(id.clone())),
                Some(Owner::Channel(_) | Owner::Thread { .. }) | None => None,
            },
            Pane::CallChat | Pane::Thread => None,
        }
    }

    /// The search state of `pane`, held whether or not it is shown.
    fn finding(&self, pane: Pane) -> &Search {
        match pane {
            Pane::Home => &self.home_search,
            Pane::Content | Pane::CallChat | Pane::Thread => &self.search,
        }
    }

    /// The search state of `pane`, to change.
    fn lens(&mut self, pane: Pane) -> &mut Search {
        match pane {
            Pane::Home => &mut self.home_search,
            Pane::Content | Pane::CallChat | Pane::Thread => &mut self.search,
        }
    }

    /// How the writer of the match `found` is shown, whether or not the timeline it was written in is open.
    pub fn author_of_found(&self, found: &Found) -> AuthorShown {
        self.author_in(self.owner_of(&found.timeline).as_ref(), &found.message.author)
    }

    /// Where `found` was written.
    pub fn found_in(&self, found: &Found) -> FoundIn {
        match &found.home {
            Home::Thread { channel, .. } => FoundIn::Thread(self.channel_name(channel).unwrap_or_default().to_owned()),
            Home::Timeline => match self.owner_of(&found.timeline) {
                Some(Owner::Channel(id)) => FoundIn::Channel(self.channel_name(&id).unwrap_or_default().to_owned()),
                Some(Owner::Conversation(id)) => FoundIn::Person(
                    self.conversation(&id).and_then(|conversation| self.conversation_name(conversation)),
                ),
                Some(Owner::Thread { channel, .. }) => {
                    FoundIn::Thread(self.channel_name(&channel).unwrap_or_default().to_owned())
                }
                None => FoundIn::Unknown,
            },
        }
    }

    /// What `text` says, asked once typing pauses; the caret at its end until the host says where it is. In a
    /// conversation the timeline is that conversation's, whatever the text names, and names no search alone.
    fn retype(&mut self, pane: Pane, text: String, at: Moment) {
        if text.chars().count() > MAX_SEARCH_CHARS {
            return;
        }
        let mut fields = Typed::parse(&text).fields(&*self, &self.zone, at.wall);
        let scope = match pane {
            Pane::Home => self.in_pane(pane).and_then(|open| open.timeline_id().cloned()),
            Pane::Content | Pane::CallChat | Pane::Thread => None,
        };
        if scope.is_some() {
            fields.timelines.clear();
        }
        let asks = ops::ask(&fields).is_some();
        fields.timelines.extend(scope);
        let next = Search::typed(text, asks.then_some(fields), at.now, Some(self.finding(pane)));
        *self.lens(pane) = next;
    }

    /// The first or a later page of `query` asked of this server, none where the window asks it with the others' or
    /// where it is out of shape.
    fn ask_search(&self, query: Fields, before: Option<MessageId>, pane: Pane) -> Option<Ask> {
        if self.roaming {
            return None;
        }
        // A timeline named by the field is the place's own to search; with none, a server's search is of its channels,
        // or of everything where the server cannot narrow it.
        let channels = query.timelines.is_empty() && self.searches_among(choices::SearchAmong::Channels);
        let among = if channels { choices::SearchAmong::Channels } else { choices::SearchAmong::Everything };
        ops::search(query, before, pane, among)
    }

    /// Whether this server can be asked to search `among` what it holds, as its greeting said: everything always.
    pub fn searches_among(&self, among: choices::SearchAmong) -> bool {
        among == choices::SearchAmong::Everything || self.served.offers(proto::chatkord_v1::Feature::SearchAmong)
    }

    /// Whether the window asks this server's part of a search beside others': see [`Place::roaming`].
    pub(crate) fn set_roaming(&mut self, roaming: bool) {
        self.roaming = roaming;
    }

    /// What `pane`'s search is asking, once it has been asked.
    pub(crate) fn asking(&self, pane: Pane) -> Option<&Fields> {
        match &self.search_of(pane)?.stage {
            SearchStage::Asking(query) => Some(query),
            SearchStage::Blank
            | SearchStage::Waiting { .. }
            | SearchStage::Found { .. }
            | SearchStage::Failed { .. } => None,
        }
    }

    /// `pane`'s search asked again from its first page, as its scope changed: the ask, none where the window asks it.
    pub(crate) fn search_again(&mut self, pane: Pane) -> Vec<Ask> {
        let Some(search) = self.search_of(pane).filter(|search| search.open) else { return Vec::new() };
        let (SearchStage::Found { query, .. } | SearchStage::Failed { query, .. } | SearchStage::Asking(query)) =
            &search.stage
        else {
            return Vec::new();
        };
        let query = query.clone();
        self.lens(pane).stage = SearchStage::Asking(query.clone());
        self.ask_search(query, None, pane).into_iter().collect()
    }

    /// Enter with nothing taken: what is typed is asked at once and the results column opens.
    fn run_search(&mut self, pane: Pane) -> Vec<Ask> {
        let search = self.lens(pane);
        if search.typed.trim().is_empty() {
            return Vec::new();
        }
        search.quiet = true;
        search.open = true;
        let mut todo = self.search_recorded(pane);
        let search = self.lens(pane);
        let SearchStage::Waiting { query, .. } = &search.stage else { return todo };
        let query = query.clone();
        search.stage = SearchStage::Asking(query.clone());
        todo.extend(self.ask_search(query, None, pane));
        todo
    }

    /// What is typed remembered as the latest search run where `pane` searches, and kept when that changed the history.
    fn search_recorded(&mut self, pane: Pane) -> Vec<Ask> {
        let Some(site) = self.search_site(pane) else { return Vec::new() };
        let typed = self.finding(pane).typed.clone();
        if !self.searched.ran(&site, &typed) {
            return Vec::new();
        }
        vec![Ask::KeepSearched { server: self.server.url.clone(), histories: self.searched.clone() }]
    }

    /// The searches run here, as this device keeps them for this server.
    pub fn searched(&self) -> &choices::SearchHistories {
        &self.searched
    }

    /// The searches this device kept for this server, as the host read them at the start.
    pub(crate) fn set_searched(&mut self, searched: choices::SearchHistories) {
        self.searched = searched;
    }

    /// The suggestions are put away, as when the header that held the field went: they show again once the field has
    /// the focus or something is typed.
    pub(crate) fn quiet_search(&mut self) {
        self.search.quiet = true;
        self.home_search.quiet = true;
    }

    /// The conversation Home shows has changed or gone: its search starts again.
    pub(crate) fn reset_home_search(&mut self) {
        self.home_search = Search::default();
    }

    /// The suggestions for the word under the caret, none while they are put away, where search is not served or for
    /// a word that is no filter's. `wall` is now, in seconds since the epoch.
    pub fn suggestions(&self, pane: Pane, wall: i64) -> Option<chat::Suggestions> {
        let search = self.search_of(pane)?;
        let site = self.search_site(pane)?;
        if search.quiet {
            return None;
        }
        let mut members: Vec<_> = self.directory.people().map(|(id, named)| (id.clone(), named.name.clone())).collect();
        members.sort_by_cached_key(|(id, name)| (name.to_lowercase(), id.clone()));
        let channels = match (self.lobby(), &site) {
            (Some(Lobby::Ready(listed)), SearchOf::Server) => {
                listed.text.iter().map(|channel| (channel.timeline.clone(), channel.name.clone())).collect()
            }
            _ => Vec::new(),
        };
        // The wire has no field the server serves in part: search is on, or it is not asked; a conversation's search
        // has its timeline fixed, so no `in:`.
        let recent = self.searched.of(&site).searches().to_vec();
        let serves = |fill: Fill| site == SearchOf::Server || fill != Fill::TimelineId;
        let pool = chat::Pool { serves: &serves, members, channels, now: chat::local(wall, &self.zone)?, recent };
        chat::Suggestions::at(&search.typed, search.caret, &pool)
    }

    /// Takes suggestion `index`: the word under the caret becomes the filter, the caret goes after it, and a value
    /// asks the search at once.
    fn take_suggestion(&mut self, pane: Pane, index: usize, at: Moment) -> Vec<Ask> {
        let Some(shown) = self.suggestions(pane, at.wall) else { return Vec::new() };
        let Some(taken) = shown.take(&self.finding(pane).typed, index) else { return Vec::new() };
        if taken.text.chars().count() > MAX_SEARCH_CHARS {
            return Vec::new();
        }
        self.retype(pane, taken.text, at);
        let search = self.lens(pane);
        search.caret = taken.caret;
        search.place = Some(taken.caret);
        if taken.submit { self.run_search(pane) } else { Vec::new() }
    }

    /// When a search, if it waits for typing to pause, may be asked.
    pub(crate) fn search_due(&self) -> Option<Instant> {
        [Pane::Content, Pane::Home].into_iter().filter_map(|pane| self.search_of(pane)?.due()).min()
    }

    /// What the place owes the server for its searches after a change: the first page, once typing has paused.
    pub(super) fn search_asks(&mut self, now: Instant) -> Vec<Ask> {
        [Pane::Content, Pane::Home].into_iter().flat_map(|pane| self.search_ask(pane, now)).collect()
    }

    /// The first page of the search in `pane`, once typing has paused.
    fn search_ask(&mut self, pane: Pane, now: Instant) -> Option<Ask> {
        self.search_of(pane)?;
        let SearchStage::Waiting { query, at } = &self.finding(pane).stage else { return None };
        if now.saturating_duration_since(*at) < SEARCH_PAUSE {
            return None;
        }
        let query = query.clone();
        self.lens(pane).stage = SearchStage::Asking(query.clone());
        self.ask_search(query, None, pane)
    }

    /// The results column of `pane`'s search put away, what is typed and found staying.
    pub(crate) fn close_search(&mut self, pane: Pane) {
        self.lens(pane).open = false;
    }

    /// What is done in the search, or reported for it. Nothing from a server that does not serve search, and nothing
    /// that opens or types before this account is signed in.
    pub(crate) fn on_search(
        &mut self,
        pane: Pane,
        message: SearchMessage,
        told: &mut Option<Told>,
        at: Moment,
    ) -> Vec<Ask> {
        if self.search_of(pane).is_none() {
            return Vec::new();
        }
        match message {
            SearchMessage::OpenFound(id) => return self.open_found(pane, &id, told),
            SearchMessage::Open(found) => return self.open_match(&found, told),
            _ => {}
        }
        let signed = matches!(self.status, Status::Signed(_));
        match message {
            SearchMessage::Type(text) => {
                if signed {
                    self.retype(pane, text, at);
                }
            }
            SearchMessage::Caret(caret) => {
                let search = self.lens(pane);
                let typed = &search.typed;
                let caret = typed.get(..caret).map_or_else(|| typed.chars().count(), |before| before.chars().count());
                if caret != search.caret {
                    search.caret = caret;
                    search.reached = None;
                }
            }
            SearchMessage::Quiet => self.lens(pane).quiet = true,
            SearchMessage::Focus => {
                let search = self.lens(pane);
                search.quiet = false;
                search.reached = None;
            }
            SearchMessage::ClearRecent => {
                self.lens(pane).reached = None;
                let Some(site) = self.search_site(pane) else { return Vec::new() };
                if self.searched.clear(&site) {
                    let histories = self.searched.clone();
                    return vec![Ask::KeepSearched { server: self.server.url.clone(), histories }];
                }
            }
            SearchMessage::Walk(walk) => {
                let Some(shown) = self.suggestions(pane, at.wall) else { return Vec::new() };
                let last = shown.entries.len() - 1;
                let now = self.finding(pane).highlighted(&shown);
                self.lens(pane).reached = Some(match (walk, now) {
                    (Walk::Next, Some(now)) if now < last => now + 1,
                    (Walk::Next, _) => 0,
                    (Walk::Previous, Some(now)) if now > 0 => now - 1,
                    (Walk::Previous, _) => last,
                });
            }
            SearchMessage::Take(index) if signed => return self.take_suggestion(pane, index, at),
            SearchMessage::Run if signed => {
                let reached = self.suggestions(pane, at.wall).and_then(|shown| self.finding(pane).highlighted(&shown));
                return match reached {
                    Some(index) => self.take_suggestion(pane, index, at),
                    None => self.run_search(pane),
                };
            }
            SearchMessage::Clear => {
                *self.lens(pane) = Search::typed(String::new(), None, at.now, None);
            }
            SearchMessage::Close => self.lens(pane).open = false,
            SearchMessage::Retry => {
                let SearchStage::Failed { query, .. } = &self.finding(pane).stage else { return Vec::new() };
                let query = query.clone();
                self.lens(pane).stage = SearchStage::Asking(query.clone());
                return self.ask_search(query, None, pane).into_iter().collect();
            }
            SearchMessage::More => {
                let SearchStage::Found { query, found, reading: reading @ false } = &mut self.lens(pane).stage else {
                    return Vec::new();
                };
                let Some(before) = found.next().cloned() else { return Vec::new() };
                *reading = true;
                let query = query.clone();
                return self.ask_search(query, Some(before), pane).into_iter().collect();
            }
            SearchMessage::Answered { query, before, page } => {
                let query = *query;
                let search = self.lens(pane);
                search.stage = match (std::mem::take(&mut search.stage), before, page) {
                    (SearchStage::Asking(asked), None, Ok(page)) if asked == query => {
                        let mut found = crate::Paged::new();
                        extended(&mut found, page);
                        SearchStage::Found { query, found, reading: false }
                    }
                    (SearchStage::Asking(asked), None, Err(why)) if asked == query => {
                        SearchStage::Failed { query, why }
                    }
                    (SearchStage::Found { query: held, mut found, reading: true }, Some(_), page) if held == query => {
                        if let Ok(page) = page {
                            extended(&mut found, page);
                        }
                        SearchStage::Found { query: held, found, reading: false }
                    }
                    // An answer to a question no longer asked.
                    (other, _, _) => other,
                };
            }
            SearchMessage::Take(_)
            | SearchMessage::Run
            | SearchMessage::OpenFound(_)
            | SearchMessage::Open(_)
            | SearchMessage::Roamed { .. } => {}
        }
        Vec::new()
    }

    /// A result pressed: the pages over the server close, and the timeline it was written in opens where the message
    /// stands, the results staying open beside it.
    fn open_found(&mut self, pane: Pane, id: &MessageId, told: &mut Option<Told>) -> Vec<Ask> {
        let Some(found) = self.finding(pane).found().iter().find(|found| found.message.id == *id).cloned() else {
            return Vec::new();
        };
        self.open_match(&found, told)
    }

    /// The timeline `found` was written in opens where it stands.
    fn open_match(&mut self, found: &Found, told: &mut Option<Told>) -> Vec<Ask> {
        let thread = match &found.home {
            Home::Timeline => None,
            Home::Thread { channel, root } => Some((channel.clone(), root.clone())),
        };
        self.go_to(&found.timeline, found.message.place, thread, told)
    }

    /// The timeline opens where the message at `place` stands, as a popup's click opens one (a conversation at Home,
    /// told to the window), the pages over the server closed; in the discussion already open, the list goes to the
    /// message at once. `thread` is the channel and root of a thread's timeline.
    pub(crate) fn go_to(
        &mut self,
        timeline: &TimelineId,
        place: u64,
        thread: Option<(terms::ChannelId, MessageId)>,
        told: &mut Option<Told>,
    ) -> Vec<Ask> {
        let mut todo = self.close_pages();
        let shown = [Pane::Content, Pane::Home]
            .into_iter()
            .find(|pane| self.in_pane(*pane).is_some_and(|open| open.shows(timeline)));
        if let Some(pane) = shown {
            if let Some(Owner::Conversation(conversation)) = self.in_pane(pane).map(|open| &open.owner) {
                *told = Some(Told::Conversation(conversation.clone()));
            }
            let (me, grants) = (self.me().cloned(), self.discussion_grants(pane));
            todo.extend(self.on_open(pane, DiscussionMessage::Jump(place), me.as_ref(), grants));
            return todo;
        }
        // The timeline is read around the message as it opens: where it was left is where it is read from.
        self.held.entry(Compose::Timeline(timeline.clone())).or_default().scroll = Scroll::Foot(RowKey::Message(place));
        let zone = self.zone.clone();
        todo.extend(match thread {
            None => self.open_timeline(timeline, zone, told),
            Some((channel, root)) => {
                let owner = Owner::Thread { channel, root: root.clone() };
                self.seat(owner, timeline.clone(), Some(Root::Brief { message: root, preview: None }), None)
            }
        });
        todo
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::harness::{
        ADA, Clock, chatting, every_switch_on, general_timeline, message_id, said, tell, timeline_id,
    };
    use crate::harness::{sends, wire};
    use crate::place::{LobbyMessage, PlaceId};
    use crate::window::{Ask as WindowAsk, Message as WindowMessage, Window};
    use proto::files::FileId;
    use proto::rules::Grant;

    const GENERAL_READ: [Grant; 2] = [Grant::ChannelRead, Grant::SendMessage];

    fn query(typed: &str) -> Fields {
        Fields { words: typed.to_owned(), ..Fields::default() }
    }

    fn searching(window: &Window) -> Search {
        window.places()[0].search().cloned().expect("a search")
    }

    fn asked(message: SearchMessage) -> Message {
        Message::Search(message)
    }

    fn type_in(window: &mut Window, clock: &Clock, owls: PlaceId, typed: &str) -> Vec<WindowAsk> {
        tell(window, clock, owls, asked(SearchMessage::Type(typed.into())))
    }

    /// The asks for a search the window owes once `by` has passed.
    fn after(window: &mut Window, clock: &mut Clock, by: Duration) -> Vec<WindowAsk> {
        clock.pass(by);
        window.update(WindowMessage::Tick, clock.at())
    }

    fn searches(todo: &[WindowAsk]) -> Vec<(Vec<String>, Option<MessageId>)> {
        todo.iter()
            .filter_map(|done| match done {
                WindowAsk::At(_, ask) => match ask.op() {
                    Some(crate::harness::Body::Search(search)) => Some((
                        search.query.split(' ').map(str::to_owned).collect(),
                        search.before.as_ref().and_then(|before| MessageId::parse(&before.message_id)),
                    )),
                    _ => None,
                },
                _ => None,
            })
            .collect()
    }

    fn found_in(timeline: &TimelineId, place: u64) -> Found {
        Found {
            message: said(place, place, ADA, "the dice are here"),
            timeline: timeline.clone(),
            home: Home::Timeline,
            files: Vec::new(),
            in_body: true,
        }
    }

    pub(super) fn answered(typed: &str, before: Option<MessageId>, found: Vec<Found>, older: bool) -> SearchMessage {
        SearchMessage::Answered { query: Box::new(query(typed)), before, page: Ok(chat::Results { found, older }) }
    }

    fn serving() -> (Window, Clock, PlaceId) {
        let clock = Clock(Instant::now());
        let (mut window, owls) = chatting(&clock);
        every_switch_on(&mut window, &clock, owls);
        (window, clock, owls)
    }

    /// Home shows the conversation `id` of `owls`, with Bo told as `c-bo` and Cy as `c-cy`.
    fn at_home_with(window: &mut Window, clock: &Clock, owls: PlaceId, id: &str) {
        for (conversation, with) in [("c-bo", "bo"), ("c-cy", "cy")] {
            let told = crate::harness::conversation_wire(conversation, Some(with), true);
            crate::harness::conversation_told(window, clock, owls, told);
        }
        window.update(WindowMessage::Home, clock.at());
        window.update(WindowMessage::HomeOpen(owls, terms::ConversationId::parse(id).expect("an id")), clock.at());
    }

    fn home_search(window: &Window) -> Search {
        window.places()[0].search_of(Pane::Home).cloned().expect("the conversation's search")
    }

    fn tell_home(window: &mut Window, clock: &Clock, owls: PlaceId, message: SearchMessage) -> Vec<WindowAsk> {
        tell(window, clock, owls, crate::place::Message::HomeSearch(message))
    }

    fn timelines(todo: &[WindowAsk]) -> Vec<Option<String>> {
        todo.iter()
            .filter_map(|done| match done {
                WindowAsk::At(_, ask) => match ask.op() {
                    Some(crate::harness::Body::Search(search)) => Some(search.timeline_id.clone()),
                    _ => None,
                },
                _ => None,
            })
            .collect()
    }

    #[test]
    fn a_conversations_search_asks_that_conversation_whatever_is_typed_and_names_no_search_alone() {
        let (mut window, mut clock, owls) = serving();
        assert!(window.places()[0].search_of(Pane::Home).is_none(), "no conversation, no search");
        at_home_with(&mut window, &clock, owls, "c-bo");
        assert_eq!(window.finding().map(|(place, pane)| (place.id(), pane)), Some((owls, Pane::Home)));
        let place = &window.places()[0];
        let toolbar = place.toolbar(place.home_discussion().expect("open"), Pane::Home, None);
        assert!(toolbar.search && !toolbar.members, "{toolbar:?}");
        tell_home(&mut window, &clock, owls, SearchMessage::Type("dice in:general".into()));
        clock.pass(SEARCH_PAUSE);
        let asked = window.update(WindowMessage::Tick, clock.at());
        assert_eq!(timelines(&asked), [Some("t-c-bo".to_owned())], "the conversation's, not the channel named");
        assert!(searching(&window).typed.is_empty(), "the server's own field is not the conversation's");
        tell_home(&mut window, &clock, owls, SearchMessage::Type("in:general".into()));
        assert_eq!(home_search(&window).stage, SearchStage::Blank, "a channel named is no search in a conversation");
    }

    #[test]
    fn the_magnifier_opens_and_closes_the_scopes_and_a_conversations_have_no_servers_alone() {
        use choices::SearchScope;
        let (mut window, clock, owls) = serving();
        assert_eq!(window.search_scopes(), SearchScope::ALL, "a server's search offers every scope");
        window.update(WindowMessage::SearchScopeMenu, clock.at());
        assert!(window.search_scope_menu());
        window.update(WindowMessage::SearchScopeMenu, clock.at());
        assert!(!window.search_scope_menu(), "pressed again, it closes");
        at_home_with(&mut window, &clock, owls, "c-bo");
        let scopes = window.search_scopes();
        assert_eq!(scopes.first(), Some(&SearchScope::Current));
        assert!(!scopes.contains(&SearchScope::AllServers) && scopes.len() == SearchScope::ALL.len() - 1, "{scopes:?}");
        window.update(WindowMessage::SearchScopeMenu, clock.at());
        assert!(window.search_scope_menu());
        window.update(WindowMessage::SearchScope(SearchScope::AllServers), clock.at());
        assert_eq!(window.search_scope(), SearchScope::Current, "a scope not offered here is not taken");
        assert!(!window.search_scope_menu(), "a choice closes the menu");
    }

    #[test]
    fn a_conversations_field_offers_no_channels_and_keeps_its_recent_searches_apart_from_the_servers_and_others() {
        let (mut window, clock, owls) = serving();
        type_in(&mut window, &clock, owls, "channels");
        tell(&mut window, &clock, owls, asked(SearchMessage::Run));
        at_home_with(&mut window, &clock, owls, "c-bo");
        let offered = |window: &Window| window.places()[0].suggestions(Pane::Home, clock.at().wall);
        tell_home(&mut window, &clock, owls, SearchMessage::Type("in:".into()));
        assert_eq!(offered(&window), None, "no channel is chosen in a conversation");
        tell_home(&mut window, &clock, owls, SearchMessage::Type(String::new()));
        let keys = offered(&window).expect("the keys");
        assert!(!keys.entries.contains(&chat::Entry::Filter(chat::Key::In)), "{keys:?}");
        assert_eq!(keys.recent_from(), None, "the server's recent searches are not the conversation's");
        tell_home(&mut window, &clock, owls, SearchMessage::Type("picnic".into()));
        let kept = tell_home(&mut window, &clock, owls, SearchMessage::Run);
        let histories: Vec<_> = kept
            .iter()
            .filter_map(|done| match done {
                WindowAsk::At(_, Ask::KeepSearched { histories, .. }) => Some(histories.clone()),
                _ => None,
            })
            .collect();
        let [histories] = &histories[..] else { panic!("one keep: {kept:?}") };
        let bo = choices::SearchOf::Conversation(terms::ConversationId::parse("c-bo").expect("an id"));
        assert_eq!(histories.of(&bo).searches(), ["picnic"]);
        assert_eq!(histories.server().searches(), ["channels"], "the server's own stays as it was");
        tell_home(&mut window, &clock, owls, SearchMessage::Type(String::new()));
        let again = offered(&window).expect("the keys");
        assert_eq!(again.entries.last(), Some(&chat::Entry::Recent("picnic".into())));
        // Another conversation starts a field of its own, with no history; Bo's comes back with Bo.
        window.update(WindowMessage::HomeOpen(owls, terms::ConversationId::parse("c-cy").expect("an id")), clock.at());
        assert_eq!(home_search(&window), Search::default(), "the field starts again");
        assert_eq!(offered(&window).and_then(|held| held.recent_from()), None);
        window.update(WindowMessage::HomeOpen(owls, terms::ConversationId::parse("c-bo").expect("an id")), clock.at());
        tell_home(&mut window, &clock, owls, SearchMessage::Focus);
        assert_eq!(
            offered(&window).map(|held| held.entries.last().cloned()),
            Some(Some(chat::Entry::Recent("picnic".into())))
        );
        // Clear forgets this conversation's alone.
        let cleared = tell_home(&mut window, &clock, owls, SearchMessage::ClearRecent);
        assert!(
            matches!(&cleared[..], [WindowAsk::At(_, Ask::KeepSearched { histories, .. })] if histories.of(&bo).is_empty() && histories.server().searches() == ["channels"]),
            "{cleared:?}"
        );
    }

    #[test]
    fn typing_asks_the_server_once_typing_pauses_and_only_for_what_is_typed_last() {
        let (mut window, mut clock, owls) = serving();
        let typed = type_in(&mut window, &clock, owls, "dice");
        assert!(searches(&typed).is_empty(), "nothing is asked while typing");
        let due = clock.0 + SEARCH_PAUSE;
        assert!(typed.iter().any(|done| matches!(done, WindowAsk::WakeAt(when) if *when == due)), "{typed:?}");
        clock.pass(SEARCH_PAUSE / 2);
        type_in(&mut window, &clock, owls, "dice ro");
        let early = after(&mut window, &mut clock, SEARCH_PAUSE / 2);
        assert!(searches(&early).is_empty(), "the pause starts over with each word typed");
        let asked = after(&mut window, &mut clock, SEARCH_PAUSE / 2);
        assert_eq!(searches(&asked), [(vec!["dice".to_string(), "ro".to_string()], None)]);
        assert!(matches!(searching(&window).stage, SearchStage::Asking(_)));
        assert!(searches(&after(&mut window, &mut clock, SEARCH_PAUSE)).is_empty(), "asked once");
    }

    #[test]
    fn a_query_with_no_word_asks_nothing_and_a_space_added_changes_no_word() {
        let (mut window, mut clock, owls) = serving();
        type_in(&mut window, &clock, owls, "!! ?");
        assert!(matches!(searching(&window).stage, SearchStage::Blank));
        assert!(searches(&after(&mut window, &mut clock, SEARCH_PAUSE)).is_empty());
        type_in(&mut window, &clock, owls, "dice");
        let asked = after(&mut window, &mut clock, SEARCH_PAUSE);
        assert_eq!(searches(&asked).len(), 1);
        type_in(&mut window, &clock, owls, "dice ");
        assert!(matches!(searching(&window).stage, SearchStage::Asking(_)), "the same words: the ask stands");
        let too_long = "x".repeat(MAX_SEARCH_CHARS + 1);
        type_in(&mut window, &clock, owls, &too_long);
        assert_eq!(searching(&window).typed, "dice ", "a keystroke past the bound is refused, never cut");
    }

    #[test]
    fn matches_are_listed_and_an_answer_to_an_earlier_query_is_dropped() {
        let (mut window, mut clock, owls) = serving();
        type_in(&mut window, &clock, owls, "dice");
        after(&mut window, &mut clock, SEARCH_PAUSE);
        tell(&mut window, &clock, owls, asked(answered("dic", None, vec![found_in(&general_timeline(), 3)], false)));
        assert!(matches!(searching(&window).stage, SearchStage::Asking(_)), "not the query asked");
        let found = vec![found_in(&general_timeline(), 3), found_in(&general_timeline(), 2)];
        tell(&mut window, &clock, owls, asked(answered("dice", None, found, true)));
        let search = searching(&window);
        assert_eq!(search.found().len(), 2);
        assert!(matches!(search.stage, SearchStage::Found { ref found, reading: false, .. } if found.more()));
    }

    #[test]
    fn nothing_found_and_a_failed_ask_are_their_own_states_and_try_again_asks_at_once() {
        let (mut window, mut clock, owls) = serving();
        type_in(&mut window, &clock, owls, "xyzzy");
        after(&mut window, &mut clock, SEARCH_PAUSE);
        tell(&mut window, &clock, owls, asked(answered("xyzzy", None, Vec::new(), false)));
        assert!(matches!(&searching(&window).stage, SearchStage::Found { found, .. } if found.items().is_empty()));
        type_in(&mut window, &clock, owls, "dice");
        after(&mut window, &mut clock, SEARCH_PAUSE);
        let failed =
            SearchMessage::Answered { query: Box::new(query("dice")), before: None, page: Err(LinkError::Timeout) };
        tell(&mut window, &clock, owls, asked(failed));
        assert!(matches!(searching(&window).stage, SearchStage::Failed { why: LinkError::Timeout, .. }));
        let again = tell(&mut window, &clock, owls, asked(SearchMessage::Retry));
        assert_eq!(searches(&again), [(vec!["dice".to_string()], None)]);
        assert!(matches!(searching(&window).stage, SearchStage::Asking(_)));
    }

    #[test]
    fn show_more_asks_the_page_after_the_last_match_once_and_adds_it_without_repeats() {
        let (mut window, mut clock, owls) = serving();
        type_in(&mut window, &clock, owls, "dice");
        after(&mut window, &mut clock, SEARCH_PAUSE);
        let general = general_timeline();
        tell(
            &mut window,
            &clock,
            owls,
            asked(answered("dice", None, vec![found_in(&general, 3), found_in(&general, 2)], true)),
        );
        let more = tell(&mut window, &clock, owls, asked(SearchMessage::More));
        assert_eq!(searches(&more), [(vec!["dice".to_string()], Some(message_id(2)))]);
        let twice = tell(&mut window, &clock, owls, asked(SearchMessage::More));
        assert!(searches(&twice).is_empty(), "a page is asked once");
        let page = answered("dice", Some(message_id(2)), vec![found_in(&general, 2), found_in(&general, 1)], false);
        tell(&mut window, &clock, owls, asked(page));
        let ids: Vec<MessageId> = searching(&window).found().iter().map(|found| found.message.id.clone()).collect();
        assert_eq!(ids, [message_id(3), message_id(2), message_id(1)]);
        assert!(
            matches!(searching(&window).stage, SearchStage::Found { ref found, reading: false, .. } if !found.more())
        );
    }

    #[test]
    fn a_server_without_search_has_no_search_and_is_never_asked() {
        let clock = Clock(Instant::now());
        let (mut window, owls) = chatting(&clock);
        let mut clock = clock;
        let typed = type_in(&mut window, &clock, owls, "dice");
        assert!(window.places()[0].search().is_none());
        assert!(typed.iter().all(|done| !matches!(done, WindowAsk::WakeAt(_))), "{typed:?}");
        assert!(searches(&after(&mut window, &mut clock, SEARCH_PAUSE)).is_empty());
    }

    #[test]
    fn a_result_in_the_open_timeline_goes_to_its_message_and_one_in_another_opens_it_there() {
        let (mut window, mut clock, owls) = serving();
        let mut listed = crate::harness::channels_holding(GENERAL_READ.into_iter().collect());
        let ideas = timeline_id("t-ideas");
        listed.text.push(TextChannel {
            id: crate::harness::channel_id("ideas"),
            name: "ideas".into(),
            timeline: ideas.clone(),
            revision: 0,
            topic: None,
        });
        tell(&mut window, &clock, owls, Message::Lobby(LobbyMessage::Channels(Ok(Box::new(listed)))));
        type_in(&mut window, &clock, owls, "dice");
        after(&mut window, &mut clock, SEARCH_PAUSE);
        let here = found_in(&general_timeline(), 1);
        let there = Found {
            message: said(7, 7, ADA, "dice in ideas"),
            timeline: ideas.clone(),
            home: Home::Timeline,
            files: Vec::new(),
            in_body: true,
        };
        tell(&mut window, &clock, owls, asked(answered("dice", None, vec![there, here], false)));
        let todo = tell(&mut window, &clock, owls, asked(SearchMessage::OpenFound(message_id(1))));
        assert!(todo.is_empty(), "the message is held: the list goes to it, nothing is asked: {todo:?}");
        type_in(&mut window, &clock, owls, "dice");
        after(&mut window, &mut clock, SEARCH_PAUSE);
        let there = Found {
            message: said(7, 7, ADA, "dice in ideas"),
            timeline: ideas.clone(),
            home: Home::Timeline,
            files: Vec::new(),
            in_body: true,
        };
        tell(&mut window, &clock, owls, asked(answered("dice", None, vec![there], false)));
        let todo = tell(&mut window, &clock, owls, asked(SearchMessage::OpenFound(message_id(7))));
        let read = |done: &WindowAsk| matches!(done, WindowAsk::At(_, ask) if sends(ask, wire::History { timeline_id: ideas.as_str().into(), anchor: Some(wire::history::Anchor::Around(7)), limit: 0 }));
        assert!(todo.iter().any(read), "{todo:?}");
        assert_eq!(window.places()[0].discussion().and_then(|open| open.timeline_id().cloned()), Some(ideas));
    }

    #[test]
    fn a_match_opened_leaves_docked_results_beside_it_and_puts_away_those_over_the_content() {
        use crate::frame::{MembersColumn, Room};
        let (mut window, mut clock, owls) = serving();
        let (wide, narrow) = (Room { width: 1280.0, height: 800.0 }, Room { width: 1000.0, height: 800.0 });
        for (room, stays) in [(wide, true), (narrow, false)] {
            window.set_room(room);
            type_in(&mut window, &clock, owls, "dice");
            tell(&mut window, &clock, owls, asked(SearchMessage::Run));
            after(&mut window, &mut clock, SEARCH_PAUSE);
            tell(
                &mut window,
                &clock,
                owls,
                asked(answered("dice", None, vec![found_in(&general_timeline(), 1)], false)),
            );
            let column = window.frame(room).members;
            assert!(matches!(column, Some(MembersColumn::Docked(_))) == stays, "{column:?}");
            tell(&mut window, &clock, owls, asked(SearchMessage::OpenFound(message_id(1))));
            assert_eq!(searching(&window).open, stays, "{column:?}");
            assert_eq!(searching(&window).typed, "dice", "what was typed stays");
        }
    }

    #[test]
    fn a_reply_found_in_a_thread_opens_that_thread_around_it() {
        let (mut window, mut clock, owls) = serving();
        type_in(&mut window, &clock, owls, "dice");
        after(&mut window, &mut clock, SEARCH_PAUSE);
        let thread = timeline_id("t-thread-1");
        let home = Home::Thread { channel: crate::harness::channel_id("general"), root: message_id(1) };
        let reply = Found {
            message: said(4, 4, ADA, "dice again"),
            timeline: thread.clone(),
            home,
            files: Vec::new(),
            in_body: true,
        };
        tell(&mut window, &clock, owls, asked(answered("dice", None, vec![reply], false)));
        let todo = tell(&mut window, &clock, owls, asked(SearchMessage::OpenFound(message_id(4))));
        let read = |done: &WindowAsk| matches!(done, WindowAsk::At(_, ask) if sends(ask, wire::History { timeline_id: thread.as_str().into(), anchor: Some(wire::history::Anchor::Around(4)), limit: 0 }));
        assert!(todo.iter().any(read), "{todo:?}");
        let open = window.places()[0].discussion().cloned().expect("a discussion");
        assert!(matches!(open.owner, Owner::Thread { .. }), "{:?}", open.owner);
    }

    #[test]
    fn typing_opens_no_layer_and_enter_asks_at_once_and_opens_it_and_a_blank_one_does_nothing() {
        let (mut window, clock, owls) = serving();
        assert!(tell(&mut window, &clock, owls, asked(SearchMessage::Run)).is_empty());
        assert!(!searching(&window).open, "nothing is typed");
        type_in(&mut window, &clock, owls, "dice");
        assert!(!searching(&window).open, "typing opens no layer");
        let todo = tell(&mut window, &clock, owls, asked(SearchMessage::Run));
        assert_eq!(searches(&todo), [(vec!["dice".to_string()], None)]);
        let search = searching(&window);
        assert!(search.open, "the layer opens over the field");
        assert!(matches!(search.stage, SearchStage::Asking(_)));
        type_in(&mut window, &clock, owls, "dice ");
        assert!(searching(&window).open, "typing in the layer's field keeps it open");
    }

    #[test]
    fn filters_typed_in_the_field_are_asked_as_the_wire_s_fields_and_alone_they_make_a_search() {
        let (mut window, mut clock, owls) = serving();
        type_in(&mut window, &clock, owls, "has:image pinned:true");
        let asked = after(&mut window, &mut clock, SEARCH_PAUSE);
        let sent: Vec<_> = asked
            .iter()
            .filter_map(|done| match done {
                WindowAsk::At(_, ask) => match ask.op() {
                    Some(crate::harness::Body::Search(search)) => Some(search.clone()),
                    _ => None,
                },
                _ => None,
            })
            .collect();
        assert_eq!(sent.len(), 1, "filters with no word are a search");
        assert_eq!(sent[0].query, "");
        assert_eq!(sent[0].has, [i32::from(wire::Has::Picture)]);
        assert_eq!(sent[0].pinned, Some(true));
        type_in(&mut window, &clock, owls, "from:nobody");
        assert!(matches!(searching(&window).stage, SearchStage::Blank), "a name that is nobody's asks nothing");
        crate::harness::bo_arrives(&mut window, &clock, owls);
        type_in(&mut window, &clock, owls, "dice from:BO in:general");
        let named = after(&mut window, &mut clock, SEARCH_PAUSE);
        let sent = named.iter().find_map(|done| match done {
            WindowAsk::At(_, ask) => match ask.op() {
                Some(crate::harness::Body::Search(search)) => Some(search.clone()),
                _ => None,
            },
            _ => None,
        });
        let sent = sent.expect("asked");
        assert_eq!(sent.query, "dice");
        assert_eq!(sent.author_ids, ["bo".to_owned()]);
        assert_eq!(sent.timeline_id.as_deref(), Some(general_timeline().as_str()));
    }

    fn attached(file: FileId, name: &str, media: proto::files::MediaType) -> chat::Attachment {
        let name = proto::files::AttachmentName::parse(name).unwrap();
        chat::Attachment { file, name, size: 1024, media, picture: None, alt: None, cover: proto::rules::Cover::Plain }
    }

    #[test]
    fn a_file_found_by_its_name_is_listed_with_its_message() {
        use proto::files::{MediaType, PictureType};
        let (mut window, mut clock, owls) = serving();
        type_in(&mut window, &clock, owls, "map");
        after(&mut window, &mut clock, SEARCH_PAUSE);
        let general = general_timeline();
        let (map, notes, gone) = [7, 8, 9].map(|byte| FileId::from_bytes([byte; FileId::LEN])).into();
        let carrying = |place: u64, files: Vec<chat::Attachment>| {
            let mut found = found_in(&general, place);
            found.message.attachments = files;
            found
        };
        let picture = attached(map, "map.png", MediaType::Picture(PictureType::Png));
        let named = Found {
            files: vec![map, gone],
            in_body: false,
            ..carrying(2, vec![picture, attached(notes, "notes.txt", MediaType::Bytes)])
        };
        let both = Found {
            files: vec![notes],
            in_body: true,
            ..carrying(1, vec![attached(notes, "map notes.txt", MediaType::Bytes)])
        };
        tell(&mut window, &clock, owls, asked(answered("map", None, vec![named, both], false)));
        let search = searching(&window);
        assert_eq!(search.messages().map(|found| found.message.place).collect::<Vec<_>>(), [1]);
        let files: Vec<_> =
            search.files().map(|found| (found.found.message.place, found.attached.file, found.picture())).collect();
        assert_eq!(
            files,
            [(2, map, true), (1, notes, false)],
            "a name that matched lists its file, whatever the body did; one the message does not carry is passed over"
        );
    }

    #[test]
    fn show_more_is_offered_while_more_follow_and_none_are_being_read() {
        let (mut window, mut clock, owls) = serving();
        type_in(&mut window, &clock, owls, "  dice ");
        after(&mut window, &mut clock, SEARCH_PAUSE);
        assert!(!searching(&window).more(), "nothing answered yet");
        assert_eq!(searching(&window).searched(), "dice");
        let general = general_timeline();
        tell(&mut window, &clock, owls, asked(answered("dice", None, vec![found_in(&general, 3)], true)));
        assert!(searching(&window).more());
        tell(&mut window, &clock, owls, asked(SearchMessage::More));
        assert!(!searching(&window).more(), "a page is being read");
    }
    fn shown(window: &Window, clock: &Clock) -> Option<chat::Suggestions> {
        window.places()[0].suggestions(Pane::Content, clock.at().wall)
    }

    fn highlighted(window: &Window, clock: &Clock) -> Option<usize> {
        let suggestions = shown(window, clock)?;
        searching(window).highlighted(&suggestions)
    }

    #[test]
    fn the_field_offers_what_the_word_under_the_caret_asks_for_and_nothing_for_a_key_unoffered() {
        let (mut window, clock, owls) = serving();
        type_in(&mut window, &clock, owls, "fr");
        let keys = shown(&window, &clock).expect("a filter's start");
        assert_eq!((keys.section, keys.entries), (chat::Section::Filters, vec![chat::Entry::Filter(chat::Key::From)]));
        assert_eq!(highlighted(&window, &clock), None, "the keys start on nothing");
        type_in(&mut window, &clock, owls, "in:");
        let channels = shown(&window, &clock).expect("the channels");
        assert_eq!(channels.section, chat::Section::Channels);
        assert!(matches!(&channels.entries[0], chat::Entry::Channel { name, .. } if name == "general"));
        assert_eq!(highlighted(&window, &clock), Some(0), "a value's list starts on its first");
        // The caret moves into the first word of two: the second is not its word.
        type_in(&mut window, &clock, owls, "in: fr");
        tell(&mut window, &clock, owls, asked(SearchMessage::Caret(3)));
        assert_eq!(shown(&window, &clock).map(|held| held.section), Some(chat::Section::Channels));
        tell(&mut window, &clock, owls, asked(SearchMessage::Caret(6)));
        assert_eq!(shown(&window, &clock).map(|held| held.section), Some(chat::Section::Filters));
        type_in(&mut window, &clock, owls, "mentions:");
        assert_eq!(shown(&window, &clock), None, "a key the wire does not fill is never offered");
    }

    #[test]
    fn the_arrows_walk_the_entries_and_enter_takes_the_one_reached_else_asks_the_search() {
        let (mut window, clock, owls) = serving();
        type_in(&mut window, &clock, owls, "dice a");
        assert_eq!(shown(&window, &clock).map(|held| held.entries.len()), Some(2), "has and after hold an a");
        tell(&mut window, &clock, owls, asked(SearchMessage::Walk(Walk::Previous)));
        assert_eq!(highlighted(&window, &clock), Some(1), "up from nothing is the last");
        tell(&mut window, &clock, owls, asked(SearchMessage::Walk(Walk::Next)));
        assert_eq!(highlighted(&window, &clock), Some(0), "down from the last is the first");
        tell(&mut window, &clock, owls, asked(SearchMessage::Run));
        let taken = searching(&window);
        assert_eq!((taken.typed.as_str(), taken.caret, taken.place, taken.open), ("dice has:", 9, Some(9), false));
        // Nothing reached on a list of keys: Enter asks the search and puts the suggestions away.
        type_in(&mut window, &clock, owls, "dice a");
        tell(&mut window, &clock, owls, asked(SearchMessage::Run));
        let run = searching(&window);
        assert_eq!((run.typed.as_str(), run.open, run.quiet), ("dice a", true, true));
        assert_eq!(shown(&window, &clock), None);
        type_in(&mut window, &clock, owls, "dice ab");
        assert!(!searching(&window).quiet, "typing brings the suggestions back");
    }

    #[test]
    fn a_value_taken_is_printed_by_the_grammar_asks_at_once_and_escape_puts_the_list_away_first() {
        let (mut window, clock, owls) = serving();
        type_in(&mut window, &clock, owls, "dice has:");
        tell(&mut window, &clock, owls, asked(SearchMessage::Take(2)));
        let taken = searching(&window);
        assert_eq!((taken.typed.as_str(), taken.caret, taken.open), ("dice has:file ", 14, true));
        assert!(matches!(taken.stage, SearchStage::Asking(_)), "a value asks the search at once");
        type_in(&mut window, &clock, owls, "dice has:");
        assert!(shown(&window, &clock).is_some());
        tell(&mut window, &clock, owls, asked(SearchMessage::Quiet));
        let put_away = searching(&window);
        assert_eq!((put_away.typed.as_str(), put_away.quiet), ("dice has:", true), "the text stays");
        assert_eq!(shown(&window, &clock), None);
        tell(&mut window, &clock, owls, asked(SearchMessage::Clear));
        assert_eq!(searching(&window).typed, "");
    }

    fn kept_searches(todo: &[WindowAsk]) -> Vec<Vec<String>> {
        todo.iter()
            .filter_map(|done| match done {
                WindowAsk::At(_, Ask::KeepSearched { histories, .. }) => Some(histories.server().searches().to_vec()),
                _ => None,
            })
            .collect()
    }

    #[test]
    fn a_search_run_is_kept_first_once_as_the_device_keeps_it_and_the_field_offers_it_again() {
        let (mut window, clock, owls) = serving();
        type_in(&mut window, &clock, owls, "dice");
        let run = tell(&mut window, &clock, owls, asked(SearchMessage::Run));
        assert_eq!(kept_searches(&run), [["dice"]]);
        type_in(&mut window, &clock, owls, "from:ada");
        let second = tell(&mut window, &clock, owls, asked(SearchMessage::Run));
        assert_eq!(kept_searches(&second), [["from:ada", "dice"]]);
        type_in(&mut window, &clock, owls, "dice");
        let again = tell(&mut window, &clock, owls, asked(SearchMessage::Run));
        assert_eq!(kept_searches(&again), [["dice", "from:ada"]], "a repeat moves to the front");
        let same = tell(&mut window, &clock, owls, asked(SearchMessage::Run));
        assert!(kept_searches(&same).is_empty(), "the latest again changes nothing to keep");
        type_in(&mut window, &clock, owls, "");
        let shown = shown(&window, &clock).expect("the keys");
        assert_eq!(shown.recent_from(), Some(shown.entries.len() - 2));
        assert_eq!(shown.entries.last(), Some(&chat::Entry::Recent("from:ada".into())));
    }

    #[test]
    fn taking_a_recent_search_puts_it_in_the_field_and_asks_it_at_once() {
        let (window, clock, owls) = serving();
        let history = choices::SearchHistory::new(["dice has:file".to_owned()]);
        let histories = choices::SearchHistories::new(history, []);
        let url = window.places()[0].server().url.as_str().to_owned();
        let mut window = window.searching(std::collections::BTreeMap::from([(url, histories)]));
        type_in(&mut window, &clock, owls, "x ");
        let from = shown(&window, &clock).and_then(|held| held.recent_from()).expect("recent searches");
        tell(&mut window, &clock, owls, asked(SearchMessage::Take(from)));
        let taken = searching(&window);
        assert_eq!((taken.typed.as_str(), taken.caret, taken.open), ("dice has:file", 13, true));
        assert!(matches!(taken.stage, SearchStage::Asking(_)));
    }

    #[test]
    fn clear_forgets_the_recent_searches_and_keeps_the_empty_list() {
        let (mut window, clock, owls) = serving();
        type_in(&mut window, &clock, owls, "dice");
        tell(&mut window, &clock, owls, asked(SearchMessage::Run));
        type_in(&mut window, &clock, owls, "");
        let cleared = tell(&mut window, &clock, owls, asked(SearchMessage::ClearRecent));
        assert_eq!(kept_searches(&cleared), [Vec::<String>::new()]);
        assert_eq!(shown(&window, &clock).and_then(|held| held.recent_from()), None);
        assert!(kept_searches(&tell(&mut window, &clock, owls, asked(SearchMessage::ClearRecent))).is_empty());
    }

    #[test]
    fn the_suggestions_close_when_the_place_changes_to_one_without_search_and_show_when_the_field_has_the_focus() {
        let clock = Clock(Instant::now());
        let mut window = crate::harness::two_signed_in(&clock);
        let (owls, books) = (crate::harness::id(&window, 0), crate::harness::id(&window, 1));
        every_switch_on(&mut window, &clock, owls);
        window.update(WindowMessage::Rail(owls), clock.at());
        type_in(&mut window, &clock, owls, "fr");
        assert!(shown(&window, &clock).is_some(), "the field holds the focus with its list shown");
        window.update(WindowMessage::Rail(books), clock.at());
        assert!(window.places()[1].search().is_none(), "the place has no search");
        assert_eq!(shown(&window, &clock), None, "the list the field held is put away");
        window.update(WindowMessage::Rail(owls), clock.at());
        assert_eq!(shown(&window, &clock), None, "coming back, the list waits for the field's focus");
        tell(&mut window, &clock, owls, asked(SearchMessage::Focus));
        assert!(shown(&window, &clock).is_some());
    }
}
