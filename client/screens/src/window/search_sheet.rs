//! A phone's search: the header's round Search, or the channel sheet's, opens it as a sheet from the window's foot,
//! holding the field and the results a wide window shows in the header and in the members column's place.

use super::*;
use crate::place::Pane;

/// The phone's search sheet, open.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SearchSheetView {
    /// The server searched.
    pub place: PlaceId,
    /// The pane whose search it holds.
    pub pane: Pane,
    /// The search was run: its results stand under the field.
    pub results: bool,
}

impl Window {
    /// The sheet can hold the search of `pane`: on a phone, wherever the server offers one there, as the phone's
    /// every search is the sheet's.
    pub(super) fn sheet_searches(&self, id: PlaceId, pane: Pane) -> bool {
        self.mobile()
            && matches!(pane, Pane::Content | Pane::Home)
            && self.place(id).is_some_and(|place| place.search_of(pane).is_some())
    }

    /// The search sheet asked for: it opens on a phone over the search the window shows.
    pub(super) fn open_search_sheet(&mut self) -> Vec<Ask> {
        let Some((place, pane)) = self.finding().map(|(place, pane)| (place.id(), pane)) else { return Vec::new() };
        if !self.sheet_searches(place, pane) {
            return Vec::new();
        }
        self.desk.search_sheet = Some((place, pane));
        self.desk.menu = None;
        self.desk.toast = None;
        Vec::new()
    }

    /// The search sheet open now; none where the window is no phone's or shows another search.
    pub fn search_sheet(&self) -> Option<SearchSheetView> {
        let (place, pane) = self.desk.search_sheet?;
        let (shown, searched) = self.finding()?;
        (shown.id() == place && searched == pane && self.sheet_searches(place, pane)).then(|| SearchSheetView {
            place,
            pane,
            results: self.results_open(),
        })
    }

    /// The sheet goes, and the results it holds with it, the text staying.
    pub(super) fn close_search_sheet(&mut self, at: Moment) -> Vec<Ask> {
        if self.desk.search_sheet.take().is_none() {
            return Vec::new();
        }
        self.on_roam(RoamMessage::Close, at)
    }

    /// The sheet goes with its phone shape or its search, its results with it.
    pub(super) fn settle_search_sheet(&mut self, at: Moment) -> Vec<Ask> {
        if self.desk.search_sheet.is_some() && self.search_sheet().is_none() {
            return self.close_search_sheet(at);
        }
        Vec::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::SearchMessage;
    use crate::frame::Room;
    use crate::window::more_menu::tests::{at, on_a_phone};

    fn search(window: &mut Window, owls: PlaceId, message: SearchMessage, clock: &crate::harness::Clock) {
        window.update(Message::At(owls, place::Message::Search(message)), clock.at());
    }

    #[test]
    fn a_phones_search_opens_the_sheet_and_a_desktops_does_nothing() {
        let (mut window, owls, clock) = on_a_phone();
        window.update(Message::SearchSheet, clock.at());
        let view = window.search_sheet().expect("the sheet opens");
        assert_eq!((view.place, view.pane, view.results), (owls, Pane::Content, false));
        let (mut desk, _, clock) = at(1200.0);
        desk.update(Message::SearchSheet, clock.at());
        assert_eq!(desk.search_sheet(), None, "a wide window's search is the header's field");
    }

    #[test]
    fn the_channel_sheets_search_puts_it_away_for_the_search_sheet() {
        let (mut window, owls, clock) = on_a_phone();
        window.update(Message::Details(owls, Pane::Content), clock.at());
        window.update(Message::DetailsAct(DetailsMessage::Search), clock.at());
        assert_eq!(window.details(), None);
        assert!(window.search_sheet().is_some());
    }

    #[test]
    fn a_search_run_in_the_sheet_holds_its_results_and_never_the_members_column() {
        let (mut window, owls, clock) = on_a_phone();
        window.update(Message::SearchSheet, clock.at());
        search(&mut window, owls, SearchMessage::Type("dice".into()), &clock);
        search(&mut window, owls, SearchMessage::Run, &clock);
        assert!(window.search_sheet().is_some_and(|view| view.results));
        let room = window.layout.room.expect("a room");
        assert!(!window.frame(room).results, "a phone's results stand in the sheet alone");
    }

    #[test]
    fn closing_the_sheet_puts_its_results_away_and_keeps_the_text() {
        let (mut window, owls, clock) = on_a_phone();
        window.update(Message::SearchSheet, clock.at());
        search(&mut window, owls, SearchMessage::Type("dice".into()), &clock);
        search(&mut window, owls, SearchMessage::Run, &clock);
        window.update(Message::CloseSearchSheet, clock.at());
        assert_eq!(window.search_sheet(), None);
        assert!(!window.results_open(), "the results went with the sheet");
        let typed = window.open().and_then(|place| place.search_of(Pane::Content)).map(|search| search.typed.clone());
        assert_eq!(typed.as_deref(), Some("dice"));
    }

    #[test]
    fn a_match_opened_from_the_sheet_puts_it_and_its_results_away() {
        let (mut window, owls, clock) = on_a_phone();
        window.update(Message::SearchSheet, clock.at());
        search(&mut window, owls, SearchMessage::Type("dice".into()), &clock);
        search(&mut window, owls, SearchMessage::Run, &clock);
        search(&mut window, owls, SearchMessage::OpenFound(crate::harness::message_id(1)), &clock);
        assert_eq!(window.search_sheet(), None, "the timeline it opened shows");
        assert!(!window.results_open());
    }

    #[test]
    fn a_phones_call_header_opens_the_sheet_over_the_servers_search() {
        let (mut window, owls, clock) = on_a_phone();
        crate::harness::in_call(&mut window, &clock, owls);
        window.update(Message::SearchSheet, clock.at());
        let view = window.search_sheet().expect("a call's header opens the sheet as a channel's does");
        assert_eq!((view.place, view.pane), (owls, Pane::Content));
    }

    #[test]
    fn a_phones_conversation_searches_from_its_sheet() {
        let (mut window, owls, clock) = on_a_phone();
        crate::harness::people_listed(&mut window, &clock, owls);
        let told = crate::harness::conversation_wire("c-bo", Some("bo"), true);
        crate::harness::conversation_told(&mut window, &clock, owls, told);
        window.update(Message::Home, clock.at());
        let bo = terms::ConversationId::parse("c-bo").expect("an id");
        window.update(Message::HomeOpen(owls, bo), clock.at());
        assert!(!window.header_search(owls, Pane::Home), "a phone's conversation header holds no search");
        window.update(Message::Details(owls, Pane::Home), clock.at());
        assert!(window.details().is_some_and(|view| view.search), "its sheet offers the search");
        window.update(Message::DetailsAct(DetailsMessage::Search), clock.at());
        assert_eq!(window.details(), None);
        let view = window.search_sheet().expect("the search sheet opens over the conversation's search");
        assert_eq!((view.place, view.pane), (owls, Pane::Home));
    }

    #[test]
    fn widening_past_a_phone_puts_the_sheet_and_its_results_away() {
        let (mut window, owls, clock) = at(390.0);
        assert!(window.mobile(), "a pointer's narrow window is a phone's shape");
        window.update(Message::SearchSheet, clock.at());
        search(&mut window, owls, SearchMessage::Type("dice".into()), &clock);
        search(&mut window, owls, SearchMessage::Run, &clock);
        window.set_room(Room { width: 1200.0, height: 800.0 });
        window.update(Message::Input, clock.at());
        assert_eq!(window.desk.search_sheet, None, "no sheet stays open unseen");
        assert!(!window.results_open(), "the results it held go with it");
    }
}
