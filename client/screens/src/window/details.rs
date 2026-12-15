//! A phone's channel or conversation sheet: opened by the header's title, it holds the channel's mark, name and topic or
//! the person's picture and name, the quick actions of the bell, the search and the menu, and the tabs of its members
//! and its pins.

use super::conversation_menu::ConversationFrom;
use super::menu::Opened;
use super::*;
use crate::place::{Pane, Slot};
use terms::MemberId;

/// A tab of the sheet.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum DetailsTab {
    /// The server's members, or a conversation's two.
    #[default]
    Members,
    /// The pinned messages.
    Pins,
}

/// What a press in the sheet does.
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
    /// More: the sheet goes and the channel's or the conversation's menu opens.
    More,
}

/// The sheet, open.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DetailsOpen {
    /// The server whose channel or conversation it is.
    pub place: PlaceId,
    /// The pane whose header opened it.
    pub pane: Pane,
    /// The tab chosen.
    pub tab: DetailsTab,
    /// The topic is unfolded.
    pub unfolded: bool,
}

/// What the sheet is about.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum DetailsSubject {
    /// A channel.
    Channel {
        /// It is private, so its mark is the lock.
        private: bool,
        /// The line under the name: its kind, as a text channel's discussion alone opens the sheet.
        kind: Phrase,
        /// The topic as one run of text; none for a channel with none.
        topic: Option<String>,
    },
    /// A conversation, with the other person; none for someone gone.
    Person(Option<MemberId>),
}

/// The sheet as drawn.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DetailsView {
    /// Where it is open.
    pub open: DetailsOpen,
    /// The channel's name, or the other person's ("Former member" for someone gone whose name was never known).
    pub name: String,
    /// What it is about.
    pub subject: DetailsSubject,
    /// Whether the channel is muted, and so whether the bell says "Unmute"; none where there is no bell.
    pub muted: Option<bool>,
    /// The search sheet can hold its search, so the sheet offers it.
    pub search: bool,
}

impl Window {
    /// A phone header's title pressed: the channel's or the conversation's sheet opens on its members.
    pub(super) fn open_details(&mut self, id: PlaceId, pane: Pane) -> Vec<Ask> {
        if !self.mobile() || !matches!(pane, Pane::Content | Pane::Home) {
            return Vec::new();
        }
        let named = self.place(id).and_then(|place| place.in_pane(pane).map(|open| place.title(open)));
        if !matches!(named, Some(place::Title::Channel(_) | place::Title::Person(_))) {
            return Vec::new();
        }
        self.desk.menu =
            Some(Opened::Details(DetailsOpen { place: id, pane, tab: DetailsTab::Members, unfolded: false }));
        self.desk.toast = None;
        Vec::new()
    }

    /// The sheet open now, as drawn; none where its channel or conversation is no longer the pane's.
    pub fn details(&self) -> Option<DetailsView> {
        let Some(Opened::Details(open)) = self.desk.menu.as_ref() else { return None };
        if !self.mobile() {
            return None;
        }
        let place = self.place(open.place)?;
        let discussion = place.in_pane(open.pane)?;
        let (name, subject) = match place.title(discussion) {
            place::Title::Channel(name) => {
                let private = discussion.owner.channel().and_then(|channel| place.private_line(channel)).is_some();
                let topic = place.topic_line(discussion).filter(|topic| !topic.is_empty());
                (name, DetailsSubject::Channel { private, kind: Phrase::TextChannel, topic })
            }
            place::Title::Person(name) => (
                name.unwrap_or_else(|| self.words().phrase(Phrase::FormerMember).into_owned()),
                DetailsSubject::Person(place.conversation_member(discussion).cloned()),
            ),
            place::Title::Thread { .. } => return None,
        };
        let bar = place.toolbar(discussion, open.pane, self.wall());
        Some(DetailsView {
            open: *open,
            name,
            subject,
            muted: bar.bell.map(|bell| bell.muted),
            search: self.sheet_searches(open.place, open.pane),
        })
    }

    /// The people the sheet's Members tab lists where it is a conversation's: the other person and the account, as
    /// the members column groups and orders them; none for a channel's, which lists the column's own.
    pub fn details_people(&self) -> Option<place::Roster<'_>> {
        let open = self.details()?.open;
        let place = self.place(open.place)?;
        let discussion = place.in_pane(open.pane)?;
        matches!(discussion.owner, place::Owner::Conversation(_)).then(|| place.conversation_roster(discussion))
    }

    /// A press in the sheet.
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
                let owner = self.place(id).and_then(|place| place.in_pane(pane)).map(|open| open.owner.clone());
                match owner {
                    Some(place::Owner::Channel(channel)) => self.open_list_menu(id, place::ListKey::Channel(channel)),
                    Some(place::Owner::Conversation(conversation)) => {
                        self.open_conversation_menu(id, conversation, ConversationFrom::List)
                    }
                    Some(place::Owner::Thread { .. }) | None => Vec::new(),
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
    use crate::harness::Clock;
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

    fn conversing(width: Option<f32>) -> (Window, PlaceId, Clock) {
        let (mut window, owls, clock) = width.map_or_else(on_a_phone, at);
        crate::harness::people_listed(&mut window, &clock, owls);
        let told = crate::harness::conversation_wire("c-bo", Some("bo"), true);
        crate::harness::conversation_told(&mut window, &clock, owls, told);
        window.update(Message::Home, clock.at());
        let bo = terms::ConversationId::parse("c-bo").expect("an id");
        window.update(Message::HomeOpen(owls, bo), clock.at());
        window.update(Message::Details(owls, Pane::Home), clock.at());
        (window, owls, clock)
    }

    fn listed(window: &Window) -> Vec<String> {
        let roster = window.details_people().expect("a conversation's sheet lists its people");
        roster
            .lines
            .iter()
            .map(|line| match line {
                place::RosterLine::Heading(group, members) => format!("{group:?} {members}"),
                place::RosterLine::Member(member) => member.name.to_owned(),
            })
            .collect()
    }

    #[test]
    fn a_phones_conversation_title_opens_its_sheet_with_the_person_and_the_two_of_them_listed() {
        let (window, _, _) = conversing(None);
        let view = window.details().expect("the conversation's sheet opens");
        assert_eq!(view.name, "Bo");
        assert_eq!(view.subject, DetailsSubject::Person(Some(crate::harness::member("bo"))));
        assert_eq!(view.open.tab, DetailsTab::Members);
        assert_eq!(view.muted, None, "a conversation has no bell of its own");
        assert!(view.search, "its search opens the search sheet");
        assert_eq!(listed(&window), ["Online 2", "Ada", "Bo"], "the account and the other, as the column orders them");
    }

    #[test]
    fn a_conversations_people_are_grouped_as_the_column_groups_them_and_a_channels_sheet_has_none_of_its_own() {
        let (mut window, owls, clock) = conversing(None);
        let shown = vec![(crate::harness::member("bo"), proto::status::Shown::Offline.into())];
        let gone = place::PeopleMessage::Presence { generation: 2, shown };
        crate::harness::tell(&mut window, &clock, owls, place::Message::People(gone));
        assert_eq!(listed(&window), ["Online 1", "Ada", "Offline 1", "Bo"]);
        let (mut channel, owls, clock) = on_a_phone();
        channel.update(Message::Details(owls, Pane::Content), clock.at());
        assert!(channel.details().is_some());
        assert!(channel.details_people().is_none(), "a channel's sheet lists the members column's own");
    }

    #[test]
    fn a_conversations_more_opens_its_menu_and_its_pins_tab_reads_its_pins() {
        let (mut window, _, clock) = conversing(None);
        window.update(Message::DetailsAct(DetailsMessage::Tab(DetailsTab::Pins)), clock.at());
        let pins = |window: &Window| window.places()[0].in_pane(Pane::Home).is_some_and(|open| open.pins.is_some());
        assert!(pins(&window), "the conversation's pins are read");
        window.update(Message::DetailsAct(DetailsMessage::More), clock.at());
        assert_eq!(window.details(), None);
        assert!(!pins(&window), "the pins the sheet opened go with it");
        let menu = window.conversation_menu().expect("the conversation's own menu");
        assert_eq!(menu.title, "Bo");
    }

    #[test]
    fn widening_past_a_phone_puts_a_conversations_sheet_away() {
        let (mut window, _, clock) = conversing(Some(390.0));
        assert!(window.details().is_some(), "a pointer's narrow window is a phone's shape");
        window.set_room(crate::frame::Room { width: 1200.0, height: 800.0 });
        window.update(Message::Input, clock.at());
        assert_eq!(window.desk.menu, None, "no sheet stays open unseen");
    }

    #[test]
    fn a_desktops_conversation_title_opens_no_sheet() {
        let (window, _, _) = conversing(Some(1200.0));
        assert_eq!(window.details(), None);
        assert_eq!(window.desk.menu, None);
    }
}
