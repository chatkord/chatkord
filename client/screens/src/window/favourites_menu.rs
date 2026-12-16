//! The menus over the Favourites place: a favourite's, a category's, the list's own and the header's popout, and what
//! each item does. Every change is made on the server that keeps the entry; a category is every server's of its name.

use super::menu::{EntryIcon, ListPick, ListSub, Opened};
use super::submenu::{SubItem, SubMenu};
use super::*;
use crate::place::{Edit, Target};

/// What a Favourites menu is open on.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum FavouriteOn {
    /// A favourite's row, by its server and what it is.
    Row(PlaceId, Target),
    /// A category's heading, by its name.
    Category(String),
    /// The list where no row is.
    List,
    /// The header's caret.
    Header,
}

/// A Favourites menu, open.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FavouriteMenu {
    /// What it is open on.
    pub on: FavouriteOn,
    /// The submenu open beside it, if one is.
    pub sub: Option<FavouriteSub>,
}

/// A submenu of a favourite's menu.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FavouriteSub {
    /// Move to: the categories it can go to.
    Move,
    /// How long to mute the channel.
    Mute,
    /// The channel's level of notifications.
    Notify,
}

/// What an item of a Favourites menu does.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum FavouritePick {
    /// An item the channel's own menu has: Invite people, Unmute, a mute or level chosen, Edit, Rename or Delete.
    Channel(ListPick),
    /// Move to ›, Mute channel ›, or Notification settings ›: its submenu opens beside it, or closes.
    Open(FavouriteSub),
    /// Change nickname: the nickname is asked.
    ChangeNickname,
    /// Open in server: the channel in its own server's view.
    OpenInServer,
    /// Moved to the end of the category of this name, or to the uncategorised ones with none.
    MoveTo(Option<String>),
    /// Remove from favorites.
    Remove,
    /// Add channel: the dialog opens, on this category when the menu is its own.
    AddChannel,
    /// Create category: its name is asked.
    CreateCategory,
    /// Hide muted channels, ticked or cleared.
    HideMuted,
    /// Rename category: its name is asked.
    RenameCategory,
    /// Collapse category, or Expand category.
    Fold,
    /// Delete category.
    DeleteCategory,
}

/// An item of a Favourites menu, as it is drawn.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FavouriteMenuItem {
    /// What choosing it does.
    pub pick: FavouritePick,
    /// Its words.
    pub said: Sentence,
    /// It removes something: drawn in the danger colour.
    pub danger: bool,
    /// A rule sets it off from the items above.
    pub rule_before: bool,
    /// It opens a submenu: drawn with a chevron at its end.
    pub opens: bool,
    /// A checkbox's state, for an item that is one; none for an action.
    pub checked: Option<bool>,
    /// The icon at its end, in the header's popout.
    pub icon: Option<EntryIcon>,
}

/// A Favourites menu as drawn: what it is open on, its title and its items.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FavouriteMenuView {
    /// Where it is open.
    pub menu: FavouriteMenu,
    /// Its name: the favourite's, the category's, or Favorites.
    pub title: String,
    /// Its items, in order.
    pub items: Vec<FavouriteMenuItem>,
    /// The submenu open beside it, if one is.
    pub sub: Option<SubMenu<FavouritePick>>,
}

fn action(pick: FavouritePick, said: Phrase) -> FavouriteMenuItem {
    FavouriteMenuItem {
        pick,
        said: Sentence::Phrase(said),
        danger: false,
        rule_before: false,
        opens: false,
        checked: None,
        icon: None,
    }
}

impl FavouriteMenuItem {
    fn after_rule(self) -> FavouriteMenuItem {
        FavouriteMenuItem { rule_before: true, ..self }
    }

    fn danger(self) -> FavouriteMenuItem {
        FavouriteMenuItem { danger: true, ..self }
    }

    fn opening(self) -> FavouriteMenuItem {
        FavouriteMenuItem { opens: true, ..self }
    }

    fn with_icon(self, icon: EntryIcon) -> FavouriteMenuItem {
        FavouriteMenuItem { icon: Some(icon), ..self }
    }
}

impl Window {
    /// A Favourites menu opened, by a right press, the menu key, or the header's caret; one on a row or a category
    /// that is no longer listed is not.
    pub(super) fn on_favourites_menu(&mut self, on: FavouriteOn) -> Vec<Ask> {
        if self.desk.menu.as_ref().is_some_and(|open| matches!(open, Opened::Favourite(menu) if menu.on == on)) {
            if on == FavouriteOn::Header {
                self.desk.menu = None;
            }
            return Vec::new();
        }
        let opened = Opened::Favourite(FavouriteMenu { on, sub: None });
        let before = self.desk.menu.replace(opened);
        if self.favourites_menu().is_none() {
            self.desk.menu = before;
            return Vec::new();
        }
        self.desk.toast = None;
        Vec::new()
    }

    /// The Favourites menu open, as drawn; none where what it is open on is no longer listed.
    pub fn favourites_menu(&self) -> Option<FavouriteMenuView> {
        let Some(Opened::Favourite(menu)) = self.desk.menu.as_ref() else { return None };
        if !self.favourites_shown() {
            return None;
        }
        let view = self.merged_favourites();
        let hidden = self.hide_muted();
        let hide = || FavouriteMenuItem {
            checked: Some(hidden),
            ..action(FavouritePick::HideMuted, Phrase::HideMutedChannels)
        };
        let (title, items, sub) = match &menu.on {
            FavouriteOn::List => (
                self.words().phrase(Phrase::Favourites).into_owned(),
                vec![
                    hide(),
                    action(FavouritePick::AddChannel, Phrase::AddChannel).after_rule(),
                    action(FavouritePick::CreateCategory, Phrase::CreateCategory),
                ],
                None,
            ),
            FavouriteOn::Header => (
                self.words().phrase(Phrase::Favourites).into_owned(),
                vec![
                    action(FavouritePick::AddChannel, Phrase::AddChannel).with_icon(EntryIcon::CreateChannel),
                    action(FavouritePick::CreateCategory, Phrase::CreateCategory).with_icon(EntryIcon::CreateCategory),
                    hide(),
                ],
                None,
            ),
            FavouriteOn::Category(name) => {
                let section = view.sections.iter().find(|section| section.name == *name)?;
                let fold = if section.folded { Phrase::ExpandCategory } else { Phrase::CollapseCategory };
                (
                    name.clone(),
                    vec![
                        action(FavouritePick::AddChannel, Phrase::AddChannel),
                        action(FavouritePick::RenameCategory, Phrase::RenameCategory),
                        action(FavouritePick::Fold, fold).after_rule(),
                        action(FavouritePick::DeleteCategory, Phrase::DeleteCategory).after_rule().danger(),
                    ],
                    None,
                )
            }
            FavouriteOn::Row(id, target) => {
                let (item, within) =
                    view.loose
                        .iter()
                        .map(|item| (item, None))
                        .chain(view.sections.iter().flat_map(|section| {
                            section.rows.iter().map(move |item| (item, Some(section.name.as_str())))
                        }))
                        .find(|(item, _)| item.place == *id && item.target == *target)?;
                let place = self.place(*id)?;
                let moves = self.destinations(*id, within, &view);
                let mut groups: Vec<Vec<FavouriteMenuItem>> = Vec::new();
                if let (Target::Channel(_), true) = (target, place.invites()) {
                    groups.push(vec![action(FavouritePick::Channel(ListPick::Invite), Phrase::InvitePeople)]);
                }
                let mut own = vec![action(FavouritePick::ChangeNickname, Phrase::ChangeNickname)];
                match target {
                    // A link channel is never opened in its server: its address opens, or is copied.
                    Target::Channel(channel) if place.link_channel(channel).is_some() => own.extend([
                        action(FavouritePick::Channel(ListPick::OpenAddress), Phrase::OpenLink),
                        action(FavouritePick::Channel(ListPick::CopyAddress), Phrase::CopyLink),
                    ]),
                    Target::Channel(_) => own.push(action(FavouritePick::OpenInServer, Phrase::OpenInServer)),
                    Target::Conversation(_) => {}
                }
                if !moves.is_empty() {
                    own.push(action(FavouritePick::Open(FavouriteSub::Move), Phrase::MoveTo).opening());
                }
                groups.push(own);
                if let Target::Channel(channel) = target {
                    groups.extend(self.channel_groups(place, channel));
                }
                groups.push(vec![action(FavouritePick::Remove, Phrase::RemoveFromFavourites).danger()]);
                let shown: Vec<FavouriteMenuItem> = groups
                    .into_iter()
                    .enumerate()
                    .flat_map(|(group, items)| {
                        items.into_iter().enumerate().map(move |(at, item)| match (group, at) {
                            (1.., 0) => item.after_rule(),
                            _ => item,
                        })
                    })
                    .collect();
                let sub = menu.sub.and_then(|open| {
                    let from = shown.iter().position(|item| item.pick == FavouritePick::Open(open))?;
                    let listed = match (open, target) {
                        (FavouriteSub::Move, _) => moves
                            .into_iter()
                            .map(|destination| SubItem {
                                said: match &destination {
                                    Some(name) => Sentence::Said(name.clone()),
                                    None => Sentence::Phrase(Phrase::Uncategorized),
                                },
                                pick: FavouritePick::MoveTo(destination),
                                note: None,
                                chosen: None,
                            })
                            .collect(),
                        (FavouriteSub::Mute, Target::Channel(channel)) => self.sub_of(place, channel, ListSub::Mute),
                        (FavouriteSub::Notify, Target::Channel(channel)) => {
                            self.sub_of(place, channel, ListSub::Notify)
                        }
                        (FavouriteSub::Mute | FavouriteSub::Notify, Target::Conversation(_)) => return None,
                    };
                    Some(SubMenu { from, items: listed })
                });
                (item.name.clone(), shown, sub)
            }
        };
        Some(FavouriteMenuView { menu: menu.clone(), title, items, sub })
    }

    /// Whether muted channels are left out of the list: every server that offers the place keeps it so.
    pub fn hide_muted(&self) -> bool {
        let mut kept =
            self.places.iter().filter_map(|place| place.favourites().ready()).map(|held| held.kept.hide_muted);
        kept.clone().next().is_some() && kept.all(|hidden| hidden)
    }

    /// Where a favourite of server `id` in the category `within` can go: the uncategorised ones when it is in a
    /// category, then every other category of the merged list.
    fn destinations(&self, id: PlaceId, within: Option<&str>, view: &FavouritesView<'_>) -> Vec<Option<String>> {
        let _ = id;
        within
            .map(|_| None)
            .into_iter()
            .chain(
                view.sections
                    .iter()
                    .filter(|section| Some(section.name.as_str()) != within)
                    .map(|section| Some(section.name.clone())),
            )
            .collect()
    }

    fn sub_of(&self, place: &Place, channel: &ChannelId, open: ListSub) -> Vec<SubItem<FavouritePick>> {
        menu::sub_items(place, channel, open).into_iter().map(|item| item.map(FavouritePick::Channel)).collect()
    }

    /// A channel favourite's menu groups after its own: the channel's mute and notifications, then what whoever
    /// manages the channels does.
    fn channel_groups(&self, place: &Place, channel: &ChannelId) -> Vec<Vec<FavouriteMenuItem>> {
        let muted = self.times.wall.is_some_and(|now| place.channel_muted_itself(channel, now));
        let mute = if muted {
            action(FavouritePick::Channel(ListPick::Unmute), Phrase::UnmuteChannel)
        } else {
            action(FavouritePick::Open(FavouriteSub::Mute), Phrase::MuteChannel).opening()
        };
        // A link channel holds no messages, so it has no mute; its notification settings stay, as on its own menu.
        let mute = place.link_channel(channel).is_none().then_some(mute);
        let notify = action(FavouritePick::Open(FavouriteSub::Notify), Phrase::NotificationSettings).opening();
        let mut groups = vec![mute.into_iter().chain([notify]).collect()];
        if place.manages_channels() {
            groups.push(vec![
                action(FavouritePick::Channel(ListPick::EditChannel), Phrase::EditChannel),
                action(FavouritePick::Channel(ListPick::RenameChannel), Phrase::RenameChannel),
                action(FavouritePick::Channel(ListPick::DeleteChannel), Phrase::DeleteChannel).danger(),
            ]);
        }
        groups
    }

    /// An item of the open Favourites menu, or of its submenu: what the menu no longer offers does nothing; one
    /// that opens a submenu leaves the menu open.
    pub(super) fn on_favourites_pick(&mut self, pick: FavouritePick, at: Moment) -> Vec<Ask> {
        let Some(open) = self.favourites_menu() else { return Vec::new() };
        let offered =
            open.items.iter().any(|item| item.pick == pick) || open.sub.as_ref().is_some_and(|sub| sub.offers(&pick));
        if !offered {
            return Vec::new();
        }
        if let (FavouritePick::Open(sub), Some(Opened::Favourite(menu))) = (&pick, self.desk.menu.as_mut()) {
            menu.sub = (menu.sub != Some(*sub)).then_some(*sub);
            return Vec::new();
        }
        let on = open.menu.on;
        self.desk.menu = None;
        let row = match &on {
            FavouriteOn::Row(id, target) => Some((*id, target.clone())),
            FavouriteOn::Category(_) | FavouriteOn::List | FavouriteOn::Header => None,
        };
        let category = match &on {
            FavouriteOn::Category(name) => Some(name.clone()),
            FavouriteOn::Row(..) | FavouriteOn::List | FavouriteOn::Header => None,
        };
        match (pick, row, category) {
            (FavouritePick::Channel(pick), Some((id, Target::Channel(channel))), _) => {
                self.channel_pick(id, channel, pick, at)
            }
            (FavouritePick::ChangeNickname, Some((id, target)), _) => self.ask_nickname(id, target),
            (FavouritePick::OpenInServer, Some((id, Target::Channel(channel))), _) => {
                let mut todo = self.on_rail(id, at);
                todo.extend(
                    self.update(
                        Message::At(id, place::Message::Discussion(place::DiscussionMessage::Open(channel))),
                        at,
                    ),
                );
                todo
            }
            (FavouritePick::MoveTo(category), Some((id, target)), _) => {
                self.on_favourite_edit(id, Edit::MoveIn { target, category }, at)
            }
            (FavouritePick::Remove, Some((id, target)), _) => {
                let mut todo = self.on_favourite_edit(id, Edit::Unstar(target), at);
                todo.extend(self.tell(id, Telling::plain(Sentence::Phrase(Phrase::ChannelRemovedFromFavourites))));
                todo
            }
            (FavouritePick::AddChannel, _, category) => self.ask_add_favourites(category),
            (FavouritePick::CreateCategory, _, _) => self.ask_category(None),
            (FavouritePick::HideMuted, _, _) => {
                let hide = !self.hide_muted();
                let offering: Vec<PlaceId> =
                    self.places.iter().filter(|place| place.favourites().ready().is_some()).map(Place::id).collect();
                offering.into_iter().flat_map(|id| self.on_favourite_edit(id, Edit::HideMuted(hide), at)).collect()
            }
            (FavouritePick::RenameCategory, _, Some(name)) => self.ask_category(Some(name)),
            (FavouritePick::Fold, _, Some(name)) => self.on_favourites_fold(&name, at),
            (FavouritePick::DeleteCategory, _, Some(name)) => self.on_favourites_delete_category(&name, at),
            // What does not belong to the menu it came from.
            (
                FavouritePick::Channel(_)
                | FavouritePick::Open(_)
                | FavouritePick::ChangeNickname
                | FavouritePick::OpenInServer
                | FavouritePick::MoveTo(_)
                | FavouritePick::Remove
                | FavouritePick::RenameCategory
                | FavouritePick::Fold
                | FavouritePick::DeleteCategory,
                _,
                _,
            ) => Vec::new(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::favourites::tests::{channel, offering, place_of, read, settle};
    use super::*;
    use crate::harness::Clock;
    use std::time::Instant;

    fn picks(window: &Window) -> Vec<FavouritePick> {
        window.favourites_menu().expect("open").items.into_iter().map(|item| item.pick).collect()
    }

    fn shown(window: &mut Window, clock: &Clock, owls: PlaceId, books: PlaceId) {
        read(window, clock, owls, place_of(&["general"], &[("Games", &["lounge"])]));
        read(window, clock, books, place_of(&[], &[]));
        window.update(Message::Favourites, clock.at());
    }

    #[test]
    fn a_favourites_menu_is_the_channels_own_groups_then_remove_in_the_danger_colour() {
        let clock = Clock(Instant::now());
        let (mut window, owls, books) = offering(&clock);
        shown(&mut window, &clock, owls, books);
        window.update(Message::FavouritesMenu(FavouriteOn::Row(owls, channel("general"))), clock.at());
        assert_eq!(
            picks(&window),
            [
                FavouritePick::ChangeNickname,
                FavouritePick::OpenInServer,
                FavouritePick::Open(FavouriteSub::Move),
                FavouritePick::Open(FavouriteSub::Mute),
                FavouritePick::Open(FavouriteSub::Notify),
                FavouritePick::Remove,
            ]
        );
        let menu = window.favourites_menu().expect("open");
        assert_eq!(menu.title, "general");
        let ruled: Vec<bool> = menu.items.iter().map(|item| item.rule_before).collect();
        assert_eq!(ruled, [false, false, false, true, false, true], "groups: its own, mute and notifications, remove");
        assert!(menu.items.last().is_some_and(|item| item.danger && item.pick == FavouritePick::Remove));
        assert!(
            menu.items
                .iter()
                .find(|item| item.pick == FavouritePick::Open(FavouriteSub::Move))
                .is_some_and(|i| i.opens)
        );
    }

    #[test]
    fn a_link_channels_favourite_opens_and_copies_its_address_in_place_of_open_in_server_and_has_no_mute() {
        let clock = Clock(Instant::now());
        let (mut window, owls, books) = offering(&clock);
        let listed = crate::harness::with_link(crate::harness::channels());
        crate::harness::tell(
            &mut window,
            &clock,
            owls,
            place::Message::Lobby(place::LobbyMessage::Channels(Ok(Box::new(listed)))),
        );
        read(&mut window, &clock, owls, place_of(&[crate::harness::DOCS], &[]));
        read(&mut window, &clock, books, place_of(&[], &[]));
        window.update(Message::Favourites, clock.at());
        window.update(Message::FavouritesMenu(FavouriteOn::Row(owls, channel(crate::harness::DOCS))), clock.at());
        assert_eq!(
            picks(&window),
            [
                FavouritePick::ChangeNickname,
                FavouritePick::Channel(ListPick::OpenAddress),
                FavouritePick::Channel(ListPick::CopyAddress),
                FavouritePick::Open(FavouriteSub::Notify),
                FavouritePick::Remove,
            ]
        );
        window.update(Message::FavouritesPick(FavouritePick::Channel(ListPick::CopyAddress)), clock.at());
        assert_eq!(window.copying(), Some(crate::harness::DOCS_URL));
        window.update(Message::FavouritesMenu(FavouriteOn::Row(owls, channel(crate::harness::DOCS))), clock.at());
        window.update(Message::FavouritesPick(FavouritePick::Channel(ListPick::OpenAddress)), clock.at());
        assert!(
            matches!(window.dialog().map(Dialog::asking), Some(Asking::Link(opening)) if opening.address() == crate::harness::DOCS_URL),
            "its address opens as a press on it does"
        );
    }

    #[test]
    fn move_to_names_uncategorized_when_in_a_category_then_the_others_and_moves_to_the_end_by_name() {
        let clock = Clock(Instant::now());
        let (mut window, owls, books) = offering(&clock);
        shown(&mut window, &clock, owls, books);
        window.update(Message::FavouritesMenu(FavouriteOn::Row(owls, channel("lounge"))), clock.at());
        window.update(Message::FavouritesPick(FavouritePick::Open(FavouriteSub::Move)), clock.at());
        let sub = window.favourites_menu().and_then(|menu| menu.sub).expect("its submenu is open");
        assert_eq!(sub.items.iter().map(|item| item.pick.clone()).collect::<Vec<_>>(), [FavouritePick::MoveTo(None)]);
        assert_eq!(sub.items[0].said, Sentence::Phrase(Phrase::Uncategorized));
        window.update(Message::FavouritesPick(FavouritePick::MoveTo(None)), clock.at());
        settle(&mut window, &clock);
        assert!(window.favourites_menu().is_none(), "choosing closes it");
        let view = window.favourites().expect("shown");
        assert_eq!(view.loose.len(), 2, "lounge is among the uncategorised ones now, last");
        window.update(Message::FavouritesMenu(FavouriteOn::Row(owls, channel("general"))), clock.at());
        window.update(Message::FavouritesPick(FavouritePick::Open(FavouriteSub::Move)), clock.at());
        window.update(Message::FavouritesPick(FavouritePick::MoveTo(Some("Games".into()))), clock.at());
        let view = window.favourites().expect("shown");
        assert_eq!(view.sections[0].rows.len(), 1, "general is in Games, which lounge left");
        assert_eq!(view.loose.len(), 1);
    }

    #[test]
    fn removing_a_favourite_is_at_once_with_no_confirm_and_says_so() {
        let clock = Clock(Instant::now());
        let (mut window, owls, books) = offering(&clock);
        shown(&mut window, &clock, owls, books);
        window.update(Message::FavouritesMenu(FavouriteOn::Row(owls, channel("general"))), clock.at());
        window.update(Message::FavouritesPick(FavouritePick::Remove), clock.at());
        assert!(window.favourites().is_some_and(|view| view.loose.is_empty()));
        assert!(window.dialog().is_none());
        assert_eq!(
            window.toast().map(|toast| toast.said().in_english()).as_deref(),
            Some("Channel removed from favorites")
        );
    }

    #[test]
    fn a_categorys_menu_adds_renames_folds_and_deletes_at_once_and_a_menu_of_what_is_gone_does_not_open() {
        let clock = Clock(Instant::now());
        let (mut window, owls, books) = offering(&clock);
        shown(&mut window, &clock, owls, books);
        window.update(Message::FavouritesMenu(FavouriteOn::Category("Games".into())), clock.at());
        assert_eq!(
            picks(&window),
            [
                FavouritePick::AddChannel,
                FavouritePick::RenameCategory,
                FavouritePick::Fold,
                FavouritePick::DeleteCategory
            ]
        );
        assert!(window.favourites_menu().is_some_and(|menu| menu.items[3].danger && menu.items[2].rule_before));
        window.update(Message::FavouritesPick(FavouritePick::Fold), clock.at());
        settle(&mut window, &clock);
        assert!(window.favourites().is_some_and(|view| view.sections[0].folded));
        window.update(Message::FavouritesMenu(FavouriteOn::Category("Games".into())), clock.at());
        assert_eq!(
            window.favourites_menu().map(|menu| menu.items[2].said.clone()),
            Some(Sentence::Phrase(Phrase::ExpandCategory))
        );
        window.update(Message::FavouritesPick(FavouritePick::DeleteCategory), clock.at());
        settle(&mut window, &clock);
        assert!(window.dialog().is_none(), "no confirm");
        let view = window.favourites().expect("shown");
        assert!(view.sections.is_empty() && view.loose.len() == 2, "its favourites are loose again");
        window.update(Message::FavouritesMenu(FavouriteOn::Category("Games".into())), clock.at());
        assert!(window.favourites_menu().is_none(), "a category no longer there has no menu");
    }

    #[test]
    fn the_lists_menu_and_the_headers_popout_hide_muted_channels_on_every_server_and_the_list_leaves_them_out() {
        let clock = Clock(Instant::now());
        let (mut window, owls, books) = offering(&clock);
        shown(&mut window, &clock, owls, books);
        window.update(Message::FavouritesMenu(FavouriteOn::List), clock.at());
        assert_eq!(
            picks(&window),
            [FavouritePick::HideMuted, FavouritePick::AddChannel, FavouritePick::CreateCategory]
        );
        window.update(Message::FavouritesMenu(FavouriteOn::Header), clock.at());
        assert_eq!(
            picks(&window),
            [FavouritePick::AddChannel, FavouritePick::CreateCategory, FavouritePick::HideMuted]
        );
        assert!(window.favourites_menu().is_some_and(|menu| menu.items[2].checked == Some(false)));
        crate::harness::tell(
            &mut window,
            &clock,
            owls,
            place::Message::Notify(crate::NotifyMessage::Read(Ok(crate::Notifying::default()))),
        );
        window.update(
            Message::At(
                owls,
                place::Message::Notify(crate::NotifyMessage::MuteChannel(
                    crate::harness::channel_id("general"),
                    crate::MuteFor::ALL[0],
                )),
            ),
            clock.at(),
        );
        assert_eq!(window.favourites().map(|view| view.loose.len()), Some(1), "muted, still listed");
        window.update(Message::FavouritesPick(FavouritePick::HideMuted), clock.at());
        settle(&mut window, &clock);
        assert!(window.hide_muted(), "every server keeps it");
        assert!(window.favourites().is_some_and(|view| view.loose.is_empty()), "muted, left out");
        window.update(Message::FavouritesMenu(FavouriteOn::Header), clock.at());
        assert!(window.favourites_menu().is_some_and(|menu| menu.items[2].checked == Some(true)));
        window.update(Message::FavouritesMenu(FavouriteOn::Header), clock.at());
        assert!(window.favourites_menu().is_none(), "the caret again puts the popout away");
    }

    #[test]
    fn the_headers_popout_gives_add_channel_and_create_category_their_icons_and_the_check_none() {
        let clock = Clock(Instant::now());
        let (mut window, owls, books) = offering(&clock);
        shown(&mut window, &clock, owls, books);
        window.update(Message::FavouritesMenu(FavouriteOn::Header), clock.at());
        let icons: Vec<_> = window.favourites_menu().expect("open").items.iter().map(|item| item.icon).collect();
        assert_eq!(icons, [Some(EntryIcon::CreateChannel), Some(EntryIcon::CreateCategory), None]);
        window.update(Message::FavouritesMenu(FavouriteOn::Header), clock.at());
        window.update(Message::FavouritesMenu(FavouriteOn::List), clock.at());
        assert!(window.favourites_menu().expect("open").items.iter().all(|item| item.icon.is_none()));
    }

    #[test]
    fn at_the_mobile_shape_the_headers_menu_is_a_sheet_of_the_popouts_items_and_a_press_on_a_row_offers_a_long_press() {
        use crate::viewport::Input;
        let clock = Clock(Instant::now());
        let (mut window, owls, books) = offering(&clock);
        shown(&mut window, &clock, owls, books);
        let wide = crate::frame::Room { width: 1280.0, height: 800.0 };
        window.set_room(wide);
        assert!(
            !window.favourites().expect("shown").mobile && window.favourites().expect("shown").long_press.is_none()
        );
        window.set_input(Input::Touch);
        let view = window.favourites().expect("shown");
        assert!(view.mobile, "touch keeps the window mobile");
        assert_eq!(view.long_press, window.viewport(wide).long_press(), "the hold, slop and ignored click");
        window.update(Message::FavouritesMenu(FavouriteOn::Header), clock.at());
        assert_eq!(
            picks(&window),
            [FavouritePick::AddChannel, FavouritePick::CreateCategory, FavouritePick::HideMuted],
            "Add channel, Create category and the check Hide muted channels"
        );
        window.update(Message::FavouritesMenu(FavouriteOn::Row(owls, channel("general"))), clock.at());
        assert!(
            picks(&window).contains(&FavouritePick::Remove),
            "the long press opens the row's menu, as a right press does"
        );
        window.update(Message::FavouritesMenu(FavouriteOn::Category("Games".into())), clock.at());
        assert!(picks(&window).contains(&FavouritePick::DeleteCategory), "and a heading's");
    }
}
