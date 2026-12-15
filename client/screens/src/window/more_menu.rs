//! What a channel header's toolbar does, and the menu under its More options: the buttons its width has no room for.

use super::menu::Opened;
use super::*;
use crate::place::{Pane, Slot};

/// The More options menu, open.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MoreMenu {
    /// The server whose header it hangs from.
    pub place: PlaceId,
    /// The pane whose header it is.
    pub pane: Pane,
}

/// An entry of the More options menu: a button the header has no room for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MoreItem {
    /// The button it stands for, and what choosing it does.
    pub slot: Slot,
    /// Its words, those the button's tooltip has.
    pub said: Phrase,
}

/// The More options menu as drawn: where it is open and its entries.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MoreMenuView {
    /// Where it is open.
    pub menu: MoreMenu,
    /// Its name, for a screen reader.
    pub title: Phrase,
    /// Its entries, in the toolbar's order; never none.
    pub items: Vec<MoreItem>,
}

impl Window {
    /// How wide the header of `pane` is drawn in the room now; none where the pane has no toolbar or no room is known.
    pub fn header_width(&self, id: PlaceId, pane: Pane) -> Option<f32> {
        let frame = self.frame(self.layout.room?);
        match pane {
            Pane::Home => Some(frame.content),
            Pane::Content => {
                let place = self.place(id)?;
                let thread = place.thread().filter(|_| place.panel() == place::Panel::Discussion);
                Some(frame.channel_width(thread.map(|_| frame.thread_column())))
            }
            Pane::CallChat | Pane::Thread => None,
        }
    }

    /// The buttons of the header of `pane` that its width has no room for, in order.
    pub fn hidden_tools(&self, id: PlaceId, pane: Pane) -> Vec<Slot> {
        if self.mobile() {
            let (Some(place), true) = (self.place(id), matches!(pane, Pane::Content | Pane::Home)) else {
                return Vec::new();
            };
            let Some(open) = place.in_pane(pane) else { return Vec::new() };
            return place.toolbar(open, pane, self.wall()).folded();
        }
        let (Some(width), Some(place)) = (self.header_width(id, pane), self.place(id)) else { return Vec::new() };
        let Some(open) = place.in_pane(pane) else { return Vec::new() };
        place.toolbar(open, pane, self.wall()).hidden(width)
    }

    /// The header of `pane` offers More options: it hides a button, and the window is not a phone's, whose channel
    /// sheet holds what the header does not.
    pub fn offers_more(&self, id: PlaceId, pane: Pane) -> bool {
        !self.mobile() && !self.hidden_tools(id, pane).is_empty()
    }

    /// The header of `pane` holds the search: wherever the server offers one, but on a phone in a channel alone.
    pub fn header_search(&self, id: PlaceId, pane: Pane) -> bool {
        let Some(place) = self.place(id) else { return false };
        let Some(open) = place.in_pane(pane) else { return false };
        place.toolbar(open, pane, self.wall()).search && (!self.mobile() || open.owner.channel().is_some())
    }

    /// The More options menu open, as drawn; none where its header no longer offers it.
    pub fn more_menu(&self) -> Option<MoreMenuView> {
        let Some(Opened::More(menu)) = self.desk.menu.as_ref() else { return None };
        if !self.offers_more(menu.place, menu.pane) {
            return None;
        }
        let place = self.place(menu.place)?;
        let open = place.in_pane(menu.pane)?;
        let room = self.layout.room?;
        let frame = self.frame(room);
        let thread =
            place.thread().filter(|_| place.panel() == place::Panel::Discussion).map(|_| frame.thread_column());
        let bar = place.toolbar(open, menu.pane, self.wall());
        let items: Vec<_> = self
            .hidden_tools(menu.place, menu.pane)
            .into_iter()
            .filter_map(|slot| {
                let said = match slot {
                    Slot::Threads => Phrase::Threads,
                    Slot::Pins => Phrase::PinnedMessages,
                    Slot::Bell => Phrase::NotificationSettings,
                    Slot::Members if frame.members_open(thread) => Phrase::HideMembers,
                    Slot::Members => Phrase::ShowMembers,
                    Slot::Star => {
                        let star = bar.star.as_ref()?;
                        if star.set { Phrase::RemoveFromFavourites } else { Phrase::AddToFavourites }
                    }
                };
                Some(MoreItem { slot, said })
            })
            .collect();
        (!items.is_empty()).then_some(MoreMenuView { menu: *menu, title: Phrase::MoreOptions, items })
    }

    /// The More options menu asked for from the header of `pane`; none opens where it hides nothing.
    pub(super) fn open_more_menu(&mut self, id: PlaceId, pane: Pane) -> Vec<Ask> {
        self.desk.menu = Some(Opened::More(MoreMenu { place: id, pane }));
        self.desk.toast = None;
        if self.more_menu().is_none() {
            self.desk.menu = None;
        }
        Vec::new()
    }

    /// An entry of the More options menu: what the menu no longer offers does nothing, else it does what its button
    /// does.
    pub(super) fn more_pick(&mut self, id: PlaceId, pane: Pane, slot: Slot, at: Moment) -> Vec<Ask> {
        let offered = self.more_menu().is_some_and(|open| {
            open.menu.place == id && open.menu.pane == pane && open.items.iter().any(|item| item.slot == slot)
        });
        self.desk.menu = None;
        if !offered {
            return Vec::new();
        }
        self.tool(id, pane, slot, at)
    }

    /// A button of the header of `pane` pressed, or its entry of More options chosen: the one place that says what
    /// each does. A button the toolbar does not hold now does nothing.
    pub(super) fn tool(&mut self, id: PlaceId, pane: Pane, slot: Slot, at: Moment) -> Vec<Ask> {
        let Some(place) = self.place(id) else { return Vec::new() };
        let Some(open) = place.in_pane(pane) else { return Vec::new() };
        let bar = place.toolbar(open, pane, self.wall());
        match slot {
            Slot::Threads if bar.threads => {
                self.at(id, place::Message::Talk(place::TalkMessage::Show(place::Roll::Threads)), at)
            }
            Slot::Pins if bar.pins => self.at(id, pane.carrying(place::DiscussionMessage::TogglePins), at),
            Slot::Bell => bar.bell.map_or_else(Vec::new, |bell| self.open_bell_menu(id, bell.channel)),
            Slot::Members if bar.members => self.toggle_members(),
            Slot::Star => bar.star.map_or_else(Vec::new, |star| self.on_star(id, star.target, at)),
            Slot::Threads | Slot::Pins | Slot::Members => Vec::new(),
        }
    }

    /// The More options menu goes with its header: the room grew, or the pane changed.
    pub(super) fn settle_more_menu(&mut self) {
        if matches!(self.desk.menu, Some(Opened::More(_))) && self.more_menu().is_none() {
            self.desk.menu = None;
        }
    }
}

#[cfg(test)]
pub(super) mod tests {
    use super::*;
    use crate::frame::Room;
    use crate::harness::{Clock, chatting, every_switch_on, with_favourites};
    use std::time::Instant;

    fn room(width: f32) -> Room {
        Room { width, height: 800.0 }
    }

    /// Ada in #general at a server that offers every button, in a room `width` wide.
    pub(in crate::window) fn at(width: f32) -> (Window, PlaceId, Clock) {
        let clock = Clock(Instant::now());
        let (mut window, owls) = chatting(&clock);
        every_switch_on(&mut window, &clock, owls);
        with_favourites(&mut window, &clock, owls);
        window.set_room(room(width));
        (window, owls, clock)
    }

    fn toolbar(window: &Window) -> crate::Toolbar {
        let place = window.open().expect("a server is open");
        place.toolbar(place.discussion().expect("a channel is open"), Pane::Content, window.wall())
    }

    #[test]
    fn the_menu_holds_the_buttons_the_header_gave_up_and_no_other() {
        let mut gave = std::collections::BTreeSet::new();
        for width in (640..1600).step_by(5) {
            let (mut window, owls, clock) = at(width as f32);
            let wide = window.header_width(owls, Pane::Content).expect("the content's width");
            let hidden = toolbar(&window).hidden(wide);
            assert_eq!(window.hidden_tools(owls, Pane::Content), hidden, "{width}");
            window.update(Message::MoreMenu(owls, Pane::Content), clock.at());
            let slots: Vec<Slot> =
                window.more_menu().map_or_else(Vec::new, |menu| menu.items.iter().map(|item| item.slot).collect());
            assert_eq!(slots, hidden, "{width}: the menu follows what is hidden");
            gave.insert(hidden.len());
        }
        assert!(
            gave.contains(&0) && gave.iter().any(|count| *count > 0),
            "the rooms tried cross the threshold: {gave:?}"
        );
    }

    /// A room in which the header hides exactly `count` buttons, the widest one.
    fn hiding(count: usize) -> f32 {
        (640..2000)
            .rev()
            .map(|width| width as f32)
            .find(|width| {
                let (window, owls, _) = at(*width);
                window.hidden_tools(owls, Pane::Content).len() == count
            })
            .expect("a room that hides that many")
    }

    #[test]
    fn a_wider_room_puts_the_menu_away_and_a_header_that_hides_nothing_opens_none() {
        let (mut window, owls, clock) = at(hiding(0));
        window.update(Message::MoreMenu(owls, Pane::Content), clock.at());
        assert_eq!(window.more_menu(), None, "nothing hidden, nothing to open");
        let (mut window, owls, clock) = at(hiding(1));
        window.update(Message::MoreMenu(owls, Pane::Content), clock.at());
        assert!(window.more_menu().is_some());
        window.set_room(room(hiding(0)));
        window.update(Message::Input, clock.at());
        assert_eq!(window.more_menu(), None, "the room grew: the star is back in the header");
    }

    #[test]
    fn the_star_is_the_one_entry_while_one_button_is_hidden_and_choosing_it_stars_the_channel() {
        let (mut window, owls, clock) = at(hiding(1));
        window.update(Message::MoreMenu(owls, Pane::Content), clock.at());
        let menu = window.more_menu().expect("the menu");
        assert_eq!(menu.items, [MoreItem { slot: Slot::Star, said: Phrase::AddToFavourites }]);
        window.update(Message::MorePick(owls, Pane::Content, Slot::Star), clock.at());
        assert_eq!(window.more_menu(), None, "a pick puts the menu away");
        assert!(toolbar(&window).star.is_some_and(|star| star.set), "the star is set, as its button sets it");
        window.update(Message::MoreMenu(owls, Pane::Content), clock.at());
        assert_eq!(window.more_menu().expect("the menu").items[0].said, Phrase::RemoveFromFavourites);
    }

    #[test]
    fn every_entry_does_what_its_button_does() {
        let all = [
            (Slot::Threads, Phrase::Threads),
            (Slot::Pins, Phrase::PinnedMessages),
            (Slot::Bell, Phrase::NotificationSettings),
            (Slot::Members, Phrase::ShowMembers),
            (Slot::Star, Phrase::AddToFavourites),
        ];
        // The room that hides most at a desktop's shape, the narrowest the window has.
        let (gave, narrow) = (640u16..1200)
            .map(|width| {
                let (window, owls, _) = at(f32::from(width));
                (window.hidden_tools(owls, Pane::Content).len(), width)
            })
            .max_by_key(|(count, width)| (*count, std::cmp::Reverse(*width)))
            .map(|(count, width)| (count, f32::from(width)))
            .expect("rooms");
        assert!(gave >= 1, "some desktop room hides a button");
        let said = |window: &mut Window, owls, clock: &Clock| {
            window.update(Message::MoreMenu(owls, Pane::Content), clock.at());
            window
                .more_menu()
                .expect("the menu")
                .items
                .into_iter()
                .map(|item| (item.slot, item.said))
                .collect::<Vec<_>>()
        };
        let (mut window, owls, clock) = at(narrow);
        assert_eq!(said(&mut window, owls, &clock), all[5 - gave..]);
        for (slot, _) in &all[5 - gave..] {
            let slot = *slot;
            let (mut by_menu, owls, clock) = at(narrow);
            let (mut by_button, _, _) = at(narrow);
            by_menu.update(Message::MoreMenu(owls, Pane::Content), clock.at());
            by_menu.update(Message::MorePick(owls, Pane::Content, slot), clock.at());
            by_button.update(Message::Tool(owls, Pane::Content, slot), clock.at());
            let seen = |window: &Window| {
                let place = window.open().expect("a server");
                (
                    place.discussion().and_then(|open| open.pins.as_ref()).is_some(),
                    window.look().members.shown,
                    place
                        .discussion()
                        .and_then(|open| place.toolbar(open, Pane::Content, window.wall()).star)
                        .map(|star| star.set),
                    place.panel(),
                    window.list_menu().map(|open| open.menu.bell),
                )
            };
            assert_eq!(seen(&by_menu), seen(&by_button), "{slot:?}");
        }
        let (mut window, owls, clock) = at(narrow);
        window.update(Message::Tool(owls, Pane::Content, Slot::Pins), clock.at());
        assert!(window.open().and_then(|place| place.discussion()).is_some_and(|open| open.pins.is_some()));
        window.update(Message::Tool(owls, Pane::Content, Slot::Bell), clock.at());
        assert!(window.list_menu().is_some_and(|open| open.menu.bell), "the bell opens the notify items");
    }

    /// Ada in #general at a phone's width, where the header holds the star, threads and search alone.
    pub(in crate::window) fn on_a_phone() -> (Window, PlaceId, Clock) {
        let (mut window, owls, clock) = at(390.0);
        window.set_input(crate::viewport::Input::Touch);
        window.update(Message::Input, clock.at());
        (window, owls, clock)
    }

    #[test]
    fn a_phones_header_holds_the_star_and_threads_and_gives_the_rest_to_the_details() {
        let (window, owls, _) = on_a_phone();
        assert!(window.mobile());
        assert_eq!(window.hidden_tools(owls, Pane::Content), [Slot::Pins, Slot::Bell, Slot::Members]);
    }

    #[test]
    fn a_phones_header_offers_no_more_options_as_the_channel_sheet_holds_its_entries() {
        let (mut window, owls, clock) = on_a_phone();
        assert!(!window.offers_more(owls, Pane::Content));
        assert!(window.header_search(owls, Pane::Content), "a channel's header keeps its search");
        window.update(Message::MoreMenu(owls, Pane::Content), clock.at());
        assert_eq!(window.more_menu(), None);
        window.update(Message::MorePick(owls, Pane::Content, Slot::Pins), clock.at());
        assert!(window.open().and_then(|place| place.discussion()).is_some_and(|open| open.pins.is_none()));
    }

    #[test]
    fn an_entry_the_menu_does_not_offer_does_nothing() {
        let (mut window, owls, clock) = at(hiding(1));
        window.update(Message::MoreMenu(owls, Pane::Content), clock.at());
        window.update(Message::MorePick(owls, Pane::Content, Slot::Pins), clock.at());
        assert_eq!(window.more_menu(), None);
        assert!(!window.open().and_then(|place| place.discussion()).is_some_and(|open| open.pins.is_some()));
    }
}
