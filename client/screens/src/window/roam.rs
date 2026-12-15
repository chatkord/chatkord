//! A search of more than one place: the scope the header's search looks through, and the matches of every server it
//! asks gathered here, as no one server's search can hold another's. Each server is asked apart with its own search, and
//! answers, fails or is slow on its own; none is told of another.

use super::*;
use crate::Paged;
use crate::discussion::{FoundFile, extended};
use crate::place::{Pane, ops};
use chat::{Fields, Found, MessageId};
use choices::SearchScope;
use terms::LinkError;

/// What is done with a search of many places.
#[derive(Clone, Debug, PartialEq)]
pub enum RoamMessage {
    /// "Try again" over a search none of whose servers answered: each is asked again.
    Retry,
    /// "Show more": each server that has more is asked for its next page.
    More,
    /// The results are put away, the text staying.
    Close,
    /// A match pressed: its server opens and its timeline where it stands.
    Open(PlaceId, Box<Found>),
}

/// Where one server's part of a search stands.
#[derive(Debug)]
enum Part {
    /// The first page is asked and not yet answered.
    Asking,
    /// Answered.
    Found {
        /// Every match read, newest first, whatever the scope takes.
        found: Paged<Vec<Found>, MessageId>,
        /// A page after the last is asked and not yet answered.
        reading: bool,
    },
    /// The first page could not be had.
    Failed,
    /// Not asked: the server cannot search one kind of timeline alone, and the scope asks for one.
    Unnarrowed,
}

/// What the window holds of a search of many places.
#[derive(Debug, Default)]
pub(super) struct Roam {
    /// What the search looks through.
    scope: SearchScope,
    /// The place and pane whose field the search was run from, and what it asked.
    origin: Option<(PlaceId, Pane)>,
    query: Option<Fields>,
    /// Each server asked, in the order of the window's places.
    parts: Vec<(PlaceId, Part)>,
}

/// A match of a search of many places, with the server it was found at.
#[derive(Clone, Copy, Debug)]
pub struct Hit<'a> {
    /// The server it was written at.
    pub place: &'a Place,
    /// The match.
    pub found: &'a Found,
}

/// A search of many places, as the results column shows it.
#[derive(Debug)]
pub struct Roamed<'a> {
    /// The scope it looked through.
    pub scope: SearchScope,
    /// The matches the scope takes, newest first across every server.
    pub hits: Vec<Hit<'a>>,
    /// The servers that could not be searched, each named once.
    pub unreached: Vec<&'a Place>,
    /// The servers not asked, as they cannot search only what the scope looks through, each named once.
    pub unnarrowed: Vec<&'a Place>,
    /// Some server has not answered its first page.
    pub asking: bool,
    /// Every server asked failed.
    pub failed: bool,
    /// Some server has more matches and none is being read.
    pub more: bool,
}

impl Roamed<'_> {
    /// The attachments whose names matched, newest message first.
    pub fn files(&self) -> impl Iterator<Item = (&Place, FoundFile<'_>)> {
        self.hits.iter().flat_map(|hit| {
            hit.found.files.iter().filter_map(move |file| {
                let attached = hit.found.message.attachments.iter().find(|attached| attached.file == *file)?;
                Some((hit.place, FoundFile { found: hit.found, attached }))
            })
        })
    }
}

impl Roam {
    fn clear(&mut self) {
        self.origin = None;
        self.query = None;
        self.parts.clear();
    }
}

impl Window {
    /// What the header's search looks through now.
    pub fn search_scope(&self) -> SearchScope {
        self.roam.scope
    }

    /// The scopes the menu offers, in order, the place the search is in first: a conversation's has no search of the
    /// servers' channels alone.
    pub fn search_scopes(&self) -> Vec<SearchScope> {
        let in_conversation = self.finding().is_some_and(|(_, pane)| pane == Pane::Home);
        SearchScope::ALL.into_iter().filter(|scope| !(in_conversation && *scope == SearchScope::AllServers)).collect()
    }

    /// Whether the scope's menu is open.
    pub fn search_scope_menu(&self) -> bool {
        self.desk.menu == Some(menu::Opened::SearchScope)
    }

    /// The scope's menu asked for from the magnifier: it opens, or closes while it is open.
    pub(super) fn on_search_scope_menu(&mut self) -> Vec<Ask> {
        self.desk.menu = match self.desk.menu {
            Some(menu::Opened::SearchScope) => None,
            _ if self.search_scopes().len() > 1
                && self.finding().is_some_and(|(place, pane)| place.search_of(pane).is_some()) =>
            {
                Some(menu::Opened::SearchScope)
            }
            _ => None,
        };
        Vec::new()
    }

    /// Chooses what the search looks through; what was asked is asked again from its first page.
    pub(super) fn on_search_scope(&mut self, scope: SearchScope) -> Vec<Ask> {
        if self.desk.menu == Some(menu::Opened::SearchScope) {
            self.desk.menu = None;
        }
        if self.roam.scope == scope || !self.search_scopes().contains(&scope) {
            return Vec::new();
        }
        self.roam.scope = scope;
        self.roam.clear();
        self.settle_roaming();
        let Some((id, pane)) = self.finding().map(|(place, pane)| (place.id(), pane)) else { return Vec::new() };
        let Some(place) = self.places.iter_mut().find(|place| place.id() == id) else { return Vec::new() };
        place.search_again(pane).into_iter().map(|ask| Ask::At(id, ask)).collect()
    }

    fn settle_roaming(&mut self) {
        if !self.search_scopes().contains(&self.roam.scope) {
            self.roam.scope = SearchScope::Current;
            self.roam.clear();
        }
        if self.search_scope_menu() && self.finding().is_none_or(|(place, pane)| place.search_of(pane).is_none()) {
            self.desk.menu = None;
        }
        let roaming = !self.roam.scope.is_current();
        self.places.iter_mut().for_each(|place| place.set_roaming(roaming));
    }

    /// Asks every server signed in for its part of the search the field's place has just begun to ask, once.
    pub(super) fn settle_roam(&mut self) -> Vec<Ask> {
        self.settle_roaming();
        if self.roam.scope.is_current() {
            self.roam.clear();
            return Vec::new();
        }
        let Some((id, pane)) = self.finding().map(|(place, pane)| (place.id(), pane)) else { return Vec::new() };
        let Some(asked) = self.place(id).and_then(|place| place.asking(pane)).cloned() else { return Vec::new() };
        if self.roam.query.as_ref() == Some(&asked) {
            return Vec::new();
        }
        // The timelines a field names are those of the place it was typed in.
        let query = Fields { timelines: Vec::new(), ..asked.clone() };
        self.roam.origin = Some((id, pane));
        self.roam.query = Some(asked);
        self.roam.parts.clear();
        let mut todo = Vec::new();
        let among = self.roam.scope.among();
        for place in self.places.iter().filter(|place| place.signed_in() && place.search().is_some()) {
            if !place.searches_among(among) {
                self.roam.parts.push((place.id(), Part::Unnarrowed));
            } else if let Some(ask) = ops::roam(query.clone(), None, among) {
                self.roam.parts.push((place.id(), Part::Asking));
                todo.push(Ask::At(place.id(), ask));
            }
        }
        todo
    }

    /// The query a place's part was asked with: what the field asked, without the timelines of its own place.
    fn roam_query(&self) -> Option<Fields> {
        let asked = self.roam.query.as_ref()?;
        Some(Fields { timelines: Vec::new(), ..asked.clone() })
    }

    /// The search of many places as it stands, while the place it was run from still asks it and shows its results.
    pub fn roamed(&self) -> Option<Roamed<'_>> {
        let (id, pane) = self.roam.origin?;
        let asked = self.roam.query.as_ref()?;
        let origin = self.place(id)?;
        if !origin.search_of(pane).is_some_and(|search| search.open) || origin.asking(pane) != Some(asked) {
            return None;
        }
        let scope = self.roam.scope;
        let mut hits = Vec::new();
        let (mut unreached, mut unnarrowed) = (Vec::new(), Vec::new());
        let asked = self.roam.parts.iter().filter(|(_, part)| !matches!(part, Part::Unnarrowed)).count();
        let (mut asking, mut more, mut failed) = (false, false, asked > 0);
        for (id, part) in &self.roam.parts {
            let Some(place) = self.place(*id) else { continue };
            match part {
                Part::Asking => (asking, failed) = (true, false),
                Part::Failed => unreached.push(place),
                Part::Unnarrowed => unnarrowed.push(place),
                Part::Found { found, reading } => {
                    failed = false;
                    more |= found.more() && !reading;
                    asking |= *reading;
                    hits.extend(found.items().iter().map(|found| Hit { place, found }));
                }
            }
        }
        hits.sort_by(|a, b| {
            (b.found.message.created_at, b.found.message.id.as_str())
                .cmp(&(a.found.message.created_at, a.found.message.id.as_str()))
        });
        Some(Roamed { scope, hits, unreached, unnarrowed, asking, failed, more })
    }

    /// Whether a search's results column is open: one place's own, or the window's of many.
    pub(super) fn results_open(&self) -> bool {
        self.roamed().is_some()
            || self.finding().is_some_and(|(place, pane)| place.search_of(pane).is_some_and(|search| search.open))
    }

    /// What is done with the search of many places.
    pub(super) fn on_roam(&mut self, message: RoamMessage, at: Moment) -> Vec<Ask> {
        match message {
            RoamMessage::Retry => {
                let Some(query) = self.roam_query() else { return Vec::new() };
                let scope = self.roam.scope;
                let mut todo = Vec::new();
                for (id, part) in &mut self.roam.parts {
                    if matches!(part, Part::Failed)
                        && let Some(ask) = ops::roam(query.clone(), None, scope.among())
                    {
                        *part = Part::Asking;
                        todo.push(Ask::At(*id, ask));
                    }
                }
                todo
            }
            RoamMessage::More => {
                let Some(query) = self.roam_query() else { return Vec::new() };
                let scope = self.roam.scope;
                let mut todo = Vec::new();
                for (id, part) in &mut self.roam.parts {
                    let Part::Found { found, reading: reading @ false } = part else { continue };
                    let Some(before) = found.next().cloned() else { continue };
                    if let Some(ask) = ops::roam(query.clone(), Some(before), scope.among()) {
                        *reading = true;
                        todo.push(Ask::At(*id, ask));
                    }
                }
                todo
            }
            RoamMessage::Close => {
                let shown = self.finding().map(|(place, pane)| (place.id(), pane));
                let mut todo = Vec::new();
                for (id, pane) in self.roam.origin.into_iter().chain(shown) {
                    let close = crate::SearchMessage::Close;
                    let message = match pane {
                        Pane::Home => place::Message::HomeSearch(close),
                        Pane::Content | Pane::CallChat | Pane::Thread => place::Message::Search(close),
                    };
                    todo.extend(self.at(id, message, at));
                }
                todo
            }
            RoamMessage::Open(id, found) => {
                let mut todo = self.close_search_sheet(at);
                todo.extend(if self.open_id() == Some(id) { Vec::new() } else { self.open_place(id) });
                todo.extend(self.at(id, place::Message::Search(crate::SearchMessage::Open(found)), at));
                todo
            }
        }
    }

    /// A page of server `id`'s part of the search of many places, answered.
    pub(super) fn on_roamed(
        &mut self,
        id: PlaceId,
        query: &Fields,
        before: Option<MessageId>,
        page: Result<chat::Results, LinkError>,
    ) -> Vec<Ask> {
        if self.roam_query().as_ref() != Some(query) {
            return Vec::new();
        }
        let Some((_, part)) = self.roam.parts.iter_mut().find(|(held, _)| *held == id) else { return Vec::new() };
        match (part, before, page) {
            (part @ Part::Asking, None, Ok(page)) => {
                let mut found = Paged::new();
                extended(&mut found, page);
                *part = Part::Found { found, reading: false };
            }
            (part @ Part::Asking, None, Err(_)) => *part = Part::Failed,
            (Part::Found { found, reading: reading @ true }, Some(_), page) => {
                if let Ok(page) = page {
                    extended(found, page);
                }
                *reading = false;
            }
            (_, _, _) => {}
        }
        Vec::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::SearchMessage;
    use crate::discussion::SEARCH_PAUSE;
    use crate::harness::{ADA, Clock, accepted_as, books, flow, general_timeline, id, owls, said, tell, token};
    use crate::window::{Ask as WindowAsk, Message as WindowMessage, Window};
    use chat::Home;
    use choices::SearchAmong;
    use std::time::{Duration, Instant};

    /// Night Owls and Book club, both signed in and serving search among one kind of timeline, Night Owls shown.
    fn both() -> (Window, Clock, PlaceId, PlaceId) {
        let clock = Clock(Instant::now());
        let rows = vec![door::Opening::Account(owls(), ADA.into()), door::Opening::Account(books(), ADA.into())];
        let (mut window, _) = Window::launch(rows, None, clock.0);
        let (night, club) = (id(&window, 0), id(&window, 1));
        for place in [night, club] {
            tell(&mut window, &clock, place, flow(token()));
            tell(&mut window, &clock, place, flow(accepted_as(ADA)));
            crate::harness::every_switch_on(&mut window, &clock, place);
            crate::harness::offering(&mut window, &clock, place, &[proto::chatkord_v1::Feature::SearchAmong]);
        }
        (window, clock, night, club)
    }

    fn fields(typed: &str) -> Fields {
        Fields { words: typed.to_owned(), ..Fields::default() }
    }

    /// Types `text` in Night Owls's field and presses Enter: what the window then asks.
    fn typed(window: &mut Window, clock: &mut Clock, night: PlaceId, text: &str) -> Vec<WindowAsk> {
        tell(window, clock, night, place::Message::Search(SearchMessage::Type(text.into())));
        let mut todo = tell(window, clock, night, place::Message::Search(SearchMessage::Run));
        clock.pass(SEARCH_PAUSE + Duration::from_millis(1));
        todo.extend(window.update(WindowMessage::Tick, clock.at()));
        todo
    }

    fn scoped(window: &mut Window, clock: &Clock, scope: SearchScope) -> Vec<WindowAsk> {
        window.update(WindowMessage::SearchScope(scope), clock.at())
    }

    /// The servers asked, and the match each page follows.
    fn asked_of(todo: &[WindowAsk]) -> Vec<(PlaceId, Option<MessageId>)> {
        todo.iter()
            .filter_map(|done| match done {
                WindowAsk::At(place, ask) => match ask.op() {
                    Some(crate::harness::Body::Search(search)) => {
                        assert!(search.timeline_id.is_none(), "no server is told of another's timeline");
                        Some((*place, search.before.as_ref().and_then(|before| MessageId::parse(&before.message_id))))
                    }
                    _ => None,
                },
                _ => None,
            })
            .collect()
    }

    /// What each search asked is to look among, as the wire says it.
    fn among_of(todo: &[WindowAsk]) -> Vec<(PlaceId, Option<proto::chatkord_v1::SearchAmong>)> {
        todo.iter()
            .filter_map(|done| match done {
                WindowAsk::At(place, ask) => match ask.op() {
                    Some(crate::harness::Body::Search(search)) => {
                        Some((*place, search.among.map(|among| among.try_into().expect("a known kind"))))
                    }
                    _ => None,
                },
                _ => None,
            })
            .collect()
    }

    fn hit(number: u64, at: i64) -> Found {
        let mut message = said(number, number, ADA, "the dice are here");
        message.created_at = at;
        Found { message, timeline: general_timeline(), home: Home::Timeline, files: Vec::new(), in_body: true }
    }

    fn page(found: Vec<Found>, older: bool) -> Result<chat::Results, LinkError> {
        Ok(chat::Results { found, older })
    }

    fn answers(
        window: &mut Window,
        clock: &Clock,
        at: PlaceId,
        before: Option<MessageId>,
        page: Result<chat::Results, LinkError>,
    ) -> Vec<WindowAsk> {
        let answered = SearchMessage::Roamed { query: Box::new(fields("dice")), before, page };
        tell(window, clock, at, place::Message::Search(answered))
    }

    fn ids(window: &Window) -> Vec<String> {
        let roamed = window.roamed().expect("a search of many");
        roamed.hits.iter().map(|hit| hit.found.message.id.as_str().to_owned()).collect()
    }

    #[test]
    fn a_scope_of_many_servers_asks_each_signed_in_server_once_among_what_its_name_says() {
        let (mut window, mut clock, night, club) = both();
        scoped(&mut window, &clock, SearchScope::AllDms);
        let asked = typed(&mut window, &mut clock, night, "dice");
        assert_eq!(asked_of(&asked), [(night, None), (club, None)]);
        assert_eq!(window.search_scope().among(), SearchAmong::Conversations);
        assert!(window.roamed().is_some_and(|roamed| roamed.asking && roamed.hits.is_empty()));
        assert!(typed(&mut window, &mut clock, night, "dice").is_empty(), "the same ask is not made twice");
    }

    #[test]
    fn a_server_that_cannot_narrow_a_search_is_not_asked_and_is_named_while_the_others_are_asked_among_one_kind() {
        let (mut window, mut clock, night, club) = both();
        crate::harness::every_switch_on(&mut window, &clock, club);
        scoped(&mut window, &clock, SearchScope::AllDms);
        let asked = typed(&mut window, &mut clock, night, "dice");
        assert_eq!(among_of(&asked), [(night, Some(proto::chatkord_v1::SearchAmong::AmongConversations))]);
        answers(&mut window, &clock, night, None, page(vec![hit(1, 100)], false));
        let roamed = window.roamed().expect("results");
        assert_eq!(roamed.unnarrowed.iter().map(|place| place.id()).collect::<Vec<_>>(), [club]);
        assert!(roamed.unreached.is_empty() && !roamed.failed && !roamed.asking);
        assert!(window.update(WindowMessage::Roam(RoamMessage::Retry), clock.at()).is_empty(), "Retry asks nothing");
        let both = scoped(&mut window, &clock, SearchScope::AllDmsAndServers);
        assert_eq!(among_of(&both), [(night, None), (club, None)], "everything is asked of every server");
    }

    #[test]
    fn the_current_scope_asks_among_channels_only_of_a_server_that_offers_it() {
        let (mut window, mut clock, night, _) = both();
        let asked = typed(&mut window, &mut clock, night, "dice");
        assert_eq!(among_of(&asked), [(night, Some(proto::chatkord_v1::SearchAmong::AmongChannels))]);
        crate::harness::every_switch_on(&mut window, &clock, night);
        let asked = typed(&mut window, &mut clock, night, "owls");
        assert_eq!(among_of(&asked), [(night, None)], "an older server searches everything, as before");
    }

    #[test]
    fn the_current_scope_asks_the_one_server_as_before() {
        let (mut window, mut clock, night, _) = both();
        let asked = typed(&mut window, &mut clock, night, "dice");
        assert_eq!(asked_of(&asked), [(night, None)]);
        assert!(window.roamed().is_none());
    }

    #[test]
    fn hits_of_every_server_merge_newest_first() {
        let (mut window, mut clock, night, club) = both();
        scoped(&mut window, &clock, SearchScope::AllServers);
        typed(&mut window, &mut clock, night, "dice");
        answers(&mut window, &clock, night, None, page(vec![hit(3, 300), hit(1, 100)], false));
        assert!(window.roamed().is_some_and(|roamed| roamed.asking), "Book club has not answered");
        answers(&mut window, &clock, club, None, page(vec![hit(2, 200)], false));
        assert_eq!(ids(&window), ["m3", "m2", "m1"]);
        let roamed = window.roamed().expect("results");
        assert!(!roamed.asking && !roamed.failed && roamed.unreached.is_empty() && !roamed.more);
    }

    #[test]
    fn one_server_failing_leaves_the_others_hits_and_says_which() {
        let (mut window, mut clock, night, club) = both();
        scoped(&mut window, &clock, SearchScope::AllDmsAndServers);
        typed(&mut window, &mut clock, night, "dice");
        answers(&mut window, &clock, night, None, page(vec![hit(1, 100)], false));
        answers(&mut window, &clock, club, None, Err(LinkError::Lost));
        let roamed = window.roamed().expect("results");
        assert_eq!(ids(&window), ["m1"]);
        assert_eq!(roamed.unreached.iter().map(|place| place.id()).collect::<Vec<_>>(), [club]);
        assert!(!roamed.failed && !roamed.asking);
    }

    #[test]
    fn every_server_failing_is_a_failed_search_and_retry_asks_only_the_failed() {
        let (mut window, mut clock, night, club) = both();
        scoped(&mut window, &clock, SearchScope::AllServers);
        typed(&mut window, &mut clock, night, "dice");
        answers(&mut window, &clock, night, None, Err(LinkError::Lost));
        answers(&mut window, &clock, club, None, Err(LinkError::Lost));
        assert!(window.roamed().is_some_and(|roamed| roamed.failed));
        let retried = window.update(WindowMessage::Roam(RoamMessage::Retry), clock.at());
        assert_eq!(asked_of(&retried), [(night, None), (club, None)]);
        answers(&mut window, &clock, night, None, page(vec![hit(1, 100)], false));
        answers(&mut window, &clock, club, None, Err(LinkError::Lost));
        let retried = window.update(WindowMessage::Roam(RoamMessage::Retry), clock.at());
        assert_eq!(asked_of(&retried), [(club, None)], "Night Owls answered and is not asked again");
    }

    #[test]
    fn more_asks_only_the_servers_that_have_more() {
        let (mut window, mut clock, night, club) = both();
        scoped(&mut window, &clock, SearchScope::AllServers);
        typed(&mut window, &mut clock, night, "dice");
        answers(&mut window, &clock, night, None, page(vec![hit(2, 200)], true));
        answers(&mut window, &clock, club, None, page(vec![hit(1, 100)], false));
        assert!(window.roamed().is_some_and(|roamed| roamed.more));
        let more = window.update(WindowMessage::Roam(RoamMessage::More), clock.at());
        assert_eq!(asked_of(&more), [(night, MessageId::parse("m2"))]);
        assert!(window.roamed().is_some_and(|roamed| roamed.asking && !roamed.more));
        answers(&mut window, &clock, night, MessageId::parse("m2"), page(vec![hit(0, 50)], false));
        assert_eq!(ids(&window), ["m2", "m1", "m0"]);
    }

    #[test]
    fn choosing_another_scope_asks_what_is_typed_again_from_the_first_page() {
        let (mut window, mut clock, night, club) = both();
        typed(&mut window, &mut clock, night, "dice");
        let asked = scoped(&mut window, &clock, SearchScope::AllServers);
        assert_eq!(asked_of(&asked), [(night, None), (club, None)]);
        assert!(scoped(&mut window, &clock, SearchScope::AllServers).is_empty(), "the same scope asks nothing");
        let back = scoped(&mut window, &clock, SearchScope::Current);
        assert_eq!(asked_of(&back), [(night, None)]);
        assert!(window.roamed().is_none());
    }
}
