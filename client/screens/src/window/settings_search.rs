//! The search over the person's settings: typed words applied after a pause, the pages and the items that fit.

use super::*;
use crate::AccountPage;
use crate::settings_catalogue::search::{Searched, keywords, query_words, score};
use crate::settings_catalogue::{CATALOGUE, Note, PageEntry, RowId, SectionId};

/// A person's act on the search.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SearchMessage {
    /// The field's text changed.
    Typed(String),
    /// The field cleared.
    Cleared,
    /// A found page's card pressed: its items open or shut.
    Card(SettingsTarget),
    /// A found page opened.
    Open(SettingsTarget),
}

/// What the search holds.
#[derive(Debug, Default)]
pub(super) struct SearchState {
    typed: String,
    query: String,
    due: Option<Instant>,
    shut: Vec<SettingsTarget>,
}

impl SearchState {
    /// When the typed words apply.
    pub(super) fn due(&self) -> Option<Instant> {
        self.due
    }

    /// The query applied at `now`, once it is due.
    pub(super) fn apply(&mut self, now: Instant) {
        if self.due.is_some_and(|due| due <= now) {
            self.query.clone_from(&self.typed);
            self.due = None;
            self.shut.clear();
        }
    }

    /// Nothing typed or applied.
    pub(super) fn clear(&mut self) {
        *self = SearchState::default();
    }
}

/// What a search found.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Found {
    /// The pages with something found, best first.
    pub pages: Vec<PageFound>,
}

/// One page's finds.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PageFound {
    /// The page.
    pub target: SettingsTarget,
    /// What fit, in the page's order.
    pub items: Vec<FoundItem>,
    /// Whether its card shows them.
    pub open: bool,
}

/// One thing found.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FoundItem {
    /// A section, by its heading.
    Section(SectionId),
    /// A row.
    Row(RowId),
}

impl Window {
    /// What is typed in the field, applied or not.
    pub fn settings_search_typed(&self) -> &str {
        &self.search.typed
    }

    /// What the applied query found, none while no query is applied.
    pub fn settings_found(&self) -> Option<Found> {
        let words = query_words(&self.search.query);
        if words.is_empty() {
            return None;
        }
        let mut pages: Vec<(u32, PageFound)> = Vec::new();
        for page in
            CATALOGUE.iter().filter(|page| self.offers(page.needs) && !matches!(page.target, SettingsTarget::Server(_)))
        {
            let (best, items) = self.found_on(page, &words);
            if items.is_empty() {
                continue;
            }
            pages
                .push((best, PageFound { target: page.target, items, open: !self.search.shut.contains(&page.target) }));
        }
        pages.sort_by_key(|(best, _)| std::cmp::Reverse(*best));
        Some(Found { pages: pages.into_iter().map(|(_, page)| page).collect() })
    }

    fn found_on(&self, page: &PageEntry, words: &[String]) -> (u32, Vec<FoundItem>) {
        let spoken = self.words();
        let mut best = 0;
        let mut items = Vec::new();
        for section in page.sections {
            if let Some(heading) = section.heading {
                let label = spoken.phrase(heading);
                let note = match section.description {
                    Some(Note::Phrase(phrase)) => Some(spoken.phrase(phrase).into_owned()),
                    Some(Note::Text(text)) => Some(spoken.text(text).into_owned()),
                    Some(Note::Said) | None => None,
                };
                let keys = section.keywords.map(|text| spoken.text(text).into_owned()).unwrap_or_default();
                let got =
                    score(&Searched { label: &label, description: note.as_deref(), keywords: keywords(&keys) }, words);
                if got > 0 {
                    best = best.max(got);
                    items.push(FoundItem::Section(section.id));
                }
            }
            for row in section.rows().filter(|row| self.offers(row.needs) && self.row(row.id).is_some()) {
                let label = spoken.phrase(row.label);
                let note = match row.note {
                    Some(Note::Phrase(phrase)) => Some(spoken.phrase(phrase).into_owned()),
                    Some(Note::Text(text)) => Some(spoken.text(text).into_owned()),
                    Some(Note::Said) | None => None,
                };
                let keys = row.keywords.map(|text| spoken.text(text).into_owned()).unwrap_or_default();
                let got =
                    score(&Searched { label: &label, description: note.as_deref(), keywords: keywords(&keys) }, words);
                if got > 0 {
                    best = best.max(got);
                    items.push(FoundItem::Row(row.id));
                }
            }
        }
        (best, items)
    }

    /// A person's act on the search, at `at`.
    pub(super) fn on_search(&mut self, message: SearchMessage, at: Moment) -> Vec<Ask> {
        match message {
            SearchMessage::Typed(text) => {
                self.search.typed = text;
                self.search.due = Some(at.now + design::SETTINGS_SEARCH_DEBOUNCE);
                Vec::new()
            }
            SearchMessage::Cleared => {
                self.search.clear();
                Vec::new()
            }
            SearchMessage::Card(target) => {
                match self.search.shut.iter().position(|each| *each == target) {
                    Some(at) => {
                        self.search.shut.remove(at);
                    }
                    None => self.search.shut.push(target),
                }
                Vec::new()
            }
            SearchMessage::Open(target) => {
                self.search.clear();
                match target {
                    SettingsTarget::Device(page) => self.open_device(page),
                    SettingsTarget::Profile => self.open_account_page(AccountPage::Profile, at),
                    SettingsTarget::Account => self.open_account_page(AccountPage::Account, at),
                    SettingsTarget::Server(_) | SettingsTarget::Channel(_) => Vec::new(),
                }
            }
        }
    }

    /// The account server's account shown on `page`.
    pub(super) fn open_account_page(&mut self, page: AccountPage, at: Moment) -> Vec<Ask> {
        match self.account().map(Place::id) {
            Some(id) => self.at(id, place::Message::Page(place::PageMessage::OpenAccount(page)), at),
            None => Vec::new(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::harness::{Clock, two_signed_in};
    use crate::settings_catalogue::search::query_words;
    use std::collections::BTreeMap;
    use std::time::Duration;

    fn open() -> (Clock, Window) {
        let clock = Clock(Instant::now());
        let mut window = two_signed_in(&clock);
        window.update(Message::OpenDevice(DevicePage::Appearance), clock.at());
        (clock, window)
    }

    fn typed(window: &mut Window, clock: &Clock, after: u64, text: &str) {
        let at = Moment { now: clock.0 + Duration::from_millis(after), ..clock.at() };
        window.update(Message::SettingsSearch(SearchMessage::Typed(text.into())), at);
    }

    fn tick(window: &mut Window, clock: &Clock, after: u64) {
        let at = Moment { now: clock.0 + Duration::from_millis(after), ..clock.at() };
        window.update(Message::Tick, at);
    }

    #[test]
    fn typing_applies_300_ms_after_the_last_key() {
        let (clock, mut window) = open();
        typed(&mut window, &clock, 0, "so");
        typed(&mut window, &clock, 200, "sounds");
        tick(&mut window, &clock, 400);
        assert!(window.settings_found().is_none());
        tick(&mut window, &clock, 500);
        assert!(window.settings_found().is_some());
        assert_eq!(window.settings_search_typed(), "sounds");
    }

    #[test]
    fn clearing_applies_at_once_and_picking_a_page_clears() {
        let (clock, mut window) = open();
        typed(&mut window, &clock, 0, "sounds");
        tick(&mut window, &clock, 300);
        assert!(window.settings_found().is_some());
        window.update(Message::SettingsSearch(SearchMessage::Cleared), clock.at());
        assert!(window.settings_found().is_none());
        typed(&mut window, &clock, 0, "sounds");
        tick(&mut window, &clock, 300);
        window.update(Message::OpenDevice(DevicePage::Chat), clock.at());
        assert_eq!((window.settings_found(), window.settings_search_typed()), (None, ""));
    }

    #[test]
    fn pages_sort_by_their_best_item() {
        let (clock, mut window) = open();
        typed(&mut window, &clock, 0, "sounds");
        tick(&mut window, &clock, 300);
        let found = window.settings_found().expect("applied");
        assert_eq!(found.pages[0].target, SettingsTarget::Device(DevicePage::Notifications));
    }

    #[test]
    fn a_page_not_offered_is_never_found() {
        let (clock, mut window) = open();
        typed(&mut window, &clock, 0, "tray");
        tick(&mut window, &clock, 300);
        let found = window.settings_found().expect("applied");
        assert!(found.pages.iter().all(|page| page.target != SettingsTarget::Device(DevicePage::Desktop)));
        let remembered = Remembered { startup: Some(choices::Startup::default()), ..Remembered::default() };
        let mut offering = window.remembering(remembered, BTreeMap::new());
        offering.update(Message::OpenDevice(DevicePage::Appearance), clock.at());
        typed(&mut offering, &clock, 0, "tray");
        tick(&mut offering, &clock, 300);
        let found = offering.settings_found().expect("applied");
        assert!(found.pages.iter().any(|page| page.target == SettingsTarget::Device(DevicePage::Desktop)));
    }

    #[test]
    fn the_list_keeps_only_found_pages_or_says_none() {
        let (clock, mut window) = open();
        typed(&mut window, &clock, 0, "zzzz");
        tick(&mut window, &clock, 300);
        let list = window.settings_list().expect("open");
        assert!(list.groups.is_empty());
        assert_eq!(list.searching, Searching::NoneFound);
        assert!(!list.sign_out, "Sign out goes with the pages it ends");
        typed(&mut window, &clock, 0, "sounds");
        tick(&mut window, &clock, 300);
        let list = window.settings_list().expect("open");
        assert_eq!(list.searching, Searching::Found);
        assert!(list.sign_out);
        assert!(
            list.groups
                .iter()
                .flat_map(|group| &group.items)
                .all(|item| item.target == SettingsTarget::Device(DevicePage::Notifications))
        );
    }

    #[test]
    fn cards_open_on_each_new_query_and_a_press_shuts_one() {
        let (clock, mut window) = open();
        typed(&mut window, &clock, 0, "sounds");
        tick(&mut window, &clock, 300);
        let target = window.settings_found().expect("applied").pages[0].target;
        window.update(Message::SettingsSearch(SearchMessage::Card(target)), clock.at());
        assert!(!window.settings_found().expect("applied").pages[0].open);
        typed(&mut window, &clock, 0, "sound");
        tick(&mut window, &clock, 300);
        assert!(window.settings_found().expect("applied").pages[0].open);
        assert!(query_words("x").len() == 1);
    }
}
