//! A phone's channel sheet: opened by the header's title, it holds the channel's mark, name and topic, the quick actions
//! of the bell, the search and the channel's menu, and the tabs of its members and its pins.

use super::menu::Opened;
use super::*;
use crate::place::{Pane, Slot};

/// A tab of the channel sheet.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum DetailsTab {
    /// The server's members.
    #[default]
    Members,
    /// The channel's pinned messages.
    Pins,
}

/// What a press in the channel sheet does.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DetailsMessage {
    /// A tab chosen.
    Tab(DetailsTab),
    /// The topic's fold pressed: it opens to its whole length or folds to its lines.
    Fold,
    /// The topic pressed: the sheet goes and the topic opens whole.
    Topic,
    /// The bell: the menu of the channel's notifications.
    Bell,
    /// The search: the sheet goes and the search sheet opens.
    Search,
    /// More: the sheet goes and the channel's menu opens.
    More,
}

/// The channel sheet, open.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DetailsOpen {
    /// The server whose channel it is.
    pub place: PlaceId,
    /// The pane whose header opened it.
    pub pane: Pane,
    /// The tab chosen.
    pub tab: DetailsTab,
    /// The topic is unfolded.
    pub unfolded: bool,
}

/// The channel sheet as drawn.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DetailsView {
    /// Where it is open.
    pub open: DetailsOpen,
    /// The channel's name.
    pub name: String,
    /// The channel is private, so its mark is the lock.
    pub private: bool,
    /// The line under the name: the channel's kind, as a text channel's discussion alone opens the sheet.
    pub kind: Phrase,
    /// The topic as one run of text; none for a channel with none.
    pub topic: Option<String>,
    /// Whether the channel is muted, and so whether the bell says "Unmute"; none where there is no bell.
    pub muted: Option<bool>,
    /// The header holds a search to give the focus to.
    pub search: bool,
}

impl Window {
    /// A phone header's title pressed: the channel's sheet opens on its members; a conversation's title has none yet.
    pub(super) fn open_details(&mut self, id: PlaceId, pane: Pane) -> Vec<Ask> {
        if !self.mobile() || pane != Pane::Content {
            return Vec::new();
        }
        let named = self.place(id).and_then(|place| place.discussion().map(|open| place.title(open)));
        if !matches!(named, Some(place::Title::Channel(_))) {
            return Vec::new();
        }
        self.desk.menu =
            Some(Opened::Details(DetailsOpen { place: id, pane, tab: DetailsTab::Members, unfolded: false }));
        self.desk.toast = None;
        Vec::new()
    }

    /// The channel sheet open now, as drawn; none where its channel is no longer the pane's.
    pub fn details(&self) -> Option<DetailsView> {
        let Some(Opened::Details(open)) = self.desk.menu.as_ref() else { return None };
        if !self.mobile() {
            return None;
        }
        let place = self.place(open.place)?;
        let discussion = place.in_pane(open.pane)?;
        let place::Title::Channel(name) = place.title(discussion) else { return None };
        let private = discussion.owner.channel().and_then(|channel| place.private_line(channel)).is_some();
        let bar = place.toolbar(discussion, open.pane, self.wall());
        Some(DetailsView {
            open: *open,
            name,
            private,
            kind: Phrase::TextChannel,
            topic: place.topic_line(discussion).filter(|topic| !topic.is_empty()),
            muted: bar.bell.map(|bell| bell.muted),
            search: bar.search,
        })
    }

    /// A press in the channel sheet.
    pub(super) fn on_details(&mut self, message: DetailsMessage, at: Moment) -> Vec<Ask> {
        let Some(view) = self.details() else { return Vec::new() };
        let DetailsOpen { place: id, pane, .. } = view.open;
        match message {
            DetailsMessage::Tab(tab) => {
                if let Some(Opened::Details(open)) = self.desk.menu.as_mut() {
                    open.tab = tab;
                }
                self.sheet_pins(id, pane, tab == DetailsTab::Pins, at)
            }
            DetailsMessage::Fold => {
                if let Some(Opened::Details(open)) = self.desk.menu.as_mut() {
                    open.unfolded = !open.unfolded;
                }
                Vec::new()
            }
            DetailsMessage::Topic => {
                self.desk.menu = None;
                self.open_topic(id)
            }
            DetailsMessage::Bell => {
                self.desk.menu = None;
                self.tool(id, pane, Slot::Bell, at)
            }
            DetailsMessage::Search => {
                self.desk.menu = None;
                self.open_search_sheet()
            }
            DetailsMessage::More => {
                self.desk.menu = None;
                match self.place(id).and_then(|place| place.discussion()?.owner.channel().cloned()) {
                    Some(channel) => self.open_list_menu(id, place::ListKey::Channel(channel)),
                    None => Vec::new(),
                }
            }
        }
    }

    /// The pins read or put away for the sheet's tab, remembering that the sheet opened them.
    fn sheet_pins(&mut self, id: PlaceId, pane: Pane, wanted: bool, at: Moment) -> Vec<Ask> {
        let open = self.place(id).and_then(|place| place.in_pane(pane)).is_some_and(|open| open.pins.is_some());
        if open == wanted {
            return Vec::new();
        }
        self.desk.sheet_pins = wanted.then_some((id, pane));
        self.at(id, pane.carrying(place::DiscussionMessage::TogglePins), at)
    }

    /// The sheet goes with its phone shape or its channel, the pins it opened go with it, and the sheet goes with
    /// the pins a jump put away.
    pub(super) fn settle_details(&mut self, at: Moment) -> Vec<Ask> {
        if matches!(self.desk.menu, Some(Opened::Details(_))) && self.details().is_none() {
            self.desk.menu = None;
        }
        let Some((id, pane)) = self.desk.sheet_pins else { return Vec::new() };
        let sheet = matches!(self.desk.menu, Some(Opened::Details(open)) if open.place == id && open.pane == pane);
        let pins = self.place(id).and_then(|place| place.in_pane(pane)).is_some_and(|open| open.pins.is_some());
        if sheet && pins {
            return Vec::new();
        }
        self.desk.sheet_pins = None;
        if sheet {
            self.desk.menu = None;
            return Vec::new();
        }
        if pins { self.at(id, pane.carrying(place::DiscussionMessage::TogglePins), at) } else { Vec::new() }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::window::more_menu::tests::{at, on_a_phone};

    fn pins_open(window: &Window) -> bool {
        window.open().and_then(|place| place.discussion()).is_some_and(|open| open.pins.is_some())
    }

    #[test]
    fn a_phones_title_opens_the_sheet_on_the_members_and_a_desktops_does_nothing() {
        let (mut window, owls, clock) = on_a_phone();
        window.update(Message::Details(owls, Pane::Content), clock.at());
        let view = window.details().expect("the sheet opens");
        assert_eq!(view.open.tab, DetailsTab::Members);
        assert_eq!(view.name, "general");
        assert_eq!(window.more_menu(), None, "the sheet holds what More options did");
        let (mut desk, owls, clock) = at(1200.0);
        desk.update(Message::Details(owls, Pane::Content), clock.at());
        assert_eq!(desk.details(), None, "the title is a button on a phone only");
    }

    #[test]
    fn the_pins_tab_reads_the_pins_and_leaving_the_tab_or_the_sheet_puts_them_away() {
        let (mut window, owls, clock) = on_a_phone();
        window.update(Message::Details(owls, Pane::Content), clock.at());
        window.update(Message::DetailsAct(DetailsMessage::Tab(DetailsTab::Pins)), clock.at());
        assert!(pins_open(&window));
        window.update(Message::DetailsAct(DetailsMessage::Tab(DetailsTab::Members)), clock.at());
        assert!(!pins_open(&window), "the members tab shows no pins");
        window.update(Message::DetailsAct(DetailsMessage::Tab(DetailsTab::Pins)), clock.at());
        window.update(Message::CloseMenu, clock.at());
        assert_eq!(window.details(), None);
        assert!(!pins_open(&window), "pins the sheet opened go with it");
    }

    #[test]
    fn widening_past_a_phone_puts_the_sheet_and_the_pins_it_opened_away() {
        let (mut window, owls, clock) = at(390.0);
        assert!(window.mobile(), "a pointer's narrow window is a phone's shape");
        window.update(Message::Details(owls, Pane::Content), clock.at());
        window.update(Message::DetailsAct(DetailsMessage::Tab(DetailsTab::Pins)), clock.at());
        window.set_room(crate::frame::Room { width: 1200.0, height: 800.0 });
        window.update(Message::Input, clock.at());
        assert_eq!(window.desk.menu, None, "no sheet stays open unseen");
        assert!(!pins_open(&window), "the pins the sheet opened go with it");
    }

    #[test]
    fn pins_opened_by_their_own_button_stay_when_the_sheet_closes() {
        let (mut window, owls, clock) = on_a_phone();
        window.update(Message::Tool(owls, Pane::Content, Slot::Pins), clock.at());
        window.update(Message::Details(owls, Pane::Content), clock.at());
        window.update(Message::CloseMenu, clock.at());
        assert!(pins_open(&window));
    }

    #[test]
    fn the_bell_says_whether_the_channel_is_muted() {
        let (mut window, owls, clock) = on_a_phone();
        let muted = |window: &mut Window| {
            window.update(Message::Details(owls, Pane::Content), clock.at());
            window.details().and_then(|view| view.muted)
        };
        assert_eq!(muted(&mut window), Some(false));
        let notify = place::Message::Notify(crate::NotifyMessage::Read(Ok(crate::Notifying::default())));
        crate::harness::tell(&mut window, &clock, owls, notify);
        let key = place::ListKey::Channel(crate::harness::channel_id("general"));
        window.update(Message::ListMenu(owls, key.clone()), clock.at());
        window.update(Message::ListPick(owls, key.clone(), crate::ListPick::Open(crate::ListSub::Mute)), clock.at());
        window.update(Message::ListPick(owls, key, crate::ListPick::MuteFor(crate::MuteFor::ALL[0])), clock.at());
        assert_eq!(muted(&mut window), Some(true), "the bell says Unmute");
    }

    #[test]
    fn the_topic_folds_and_the_bell_and_more_close_the_sheet_for_their_menus() {
        let (mut window, owls, clock) = on_a_phone();
        window.update(Message::Details(owls, Pane::Content), clock.at());
        window.update(Message::DetailsAct(DetailsMessage::Fold), clock.at());
        assert!(window.details().is_some_and(|view| view.open.unfolded));
        window.update(Message::DetailsAct(DetailsMessage::Bell), clock.at());
        assert_eq!(window.details(), None);
        assert!(window.list_menu().is_some_and(|open| open.menu.bell));
        window.update(Message::Details(owls, Pane::Content), clock.at());
        window.update(Message::DetailsAct(DetailsMessage::More), clock.at());
        assert!(window.list_menu().is_some_and(|open| !open.menu.bell), "the channel's own menu");
    }
}
