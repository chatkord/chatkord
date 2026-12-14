//! The menu open over the window, one at a time: a server's, where it opens, the items its server can answer now and
//! what each does; a channel's, with its Mute and Notification settings submenus, or a category's; a person's popover;
//! or the Language field's.

use super::*;

/// Where a server's menu was opened from.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MenuFrom {
    /// The pane's header, under the server's name.
    Header,
    /// A right press on the server in the rail.
    Rail,
    /// A right press on the pane's channel list where no row is: what is made there, for whoever manages the
    /// channels.
    Pane,
}

/// A server's menu, open.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Menu {
    /// The server whose menu it is.
    pub place: PlaceId,
    /// Where it was opened, which is where it is drawn.
    pub from: MenuFrom,
}

/// The menu open over the window: opening one closes another.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Opened {
    /// A server's.
    Server(Menu),
    /// The Language field's, on Settings › Appearance.
    Language,
    /// A channel's or a category's, in the side pane or on the channels page.
    List(ListMenu),
    /// A row's, in a settings tab's own list.
    Row(super::row_menu::RowMenu),
    /// A conversation's, from Home's list or the rail.
    Conversation(super::conversation_menu::ConversationMenu),
    /// A person's popover.
    Person(PersonOpen),
    /// A member's menu: their profile, how loud they play here while heard, and their id.
    PersonMenu(PersonOpen),
    /// An app's About.
    App(super::app_about::AppOpen),
    /// Home's: mark every conversation read, how its list shows in the rail.
    Home,
    /// Favourites': a favourite's, a category's, the list's own or the header's.
    Favourite(super::favourites_menu::FavouriteMenu),
    /// A rail folder's.
    Folder(choices::FolderId),
    /// A channel header's More options.
    More(super::more_menu::MoreMenu),
}

/// A channel's or a category's menu, open.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ListMenu {
    /// The server whose list it is.
    pub place: PlaceId,
    /// The row it was opened on.
    pub key: place::ListKey,
    /// The submenu open beside it, if one is.
    pub sub: Option<ListSub>,
    /// It hangs from a channel header's bell: only what sets the channel's notifications.
    pub bell: bool,
}

/// A submenu of a channel's menu.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ListSub {
    /// How long to mute the channel.
    Mute,
    /// The channel's level of notifications.
    Notify,
}

/// What an item of a channel's or a category's menu does.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ListPick {
    /// Invite people: the invite dialog opens for this channel.
    Invite,
    /// Edit channel: its settings window opens.
    EditChannel,
    /// Edit category: its settings window opens.
    EditCategory,
    /// Rename channel: its name is asked.
    RenameChannel,
    /// Delete channel: asked first.
    DeleteChannel,
    /// Create channel: one is made in this category.
    CreateChannel,
    /// Duplicate channel: its name is asked, then one like it is made in the same category.
    Duplicate,
    /// Collapse category, or Expand category: this category folds, or opens.
    Fold,
    /// Collapse all categories, or Expand all categories once every one is folded.
    FoldAll,
    /// Rename category: its name is asked.
    RenameCategory,
    /// Delete category: asked first; its channels and their messages go with it.
    DeleteCategory,
    /// Mute channel ›, or Notification settings ›: its submenu opens beside it, or closes.
    Open(ListSub),
    /// Copy channel link: its link goes on the clipboard.
    CopyLink,
    /// Open link, on a link channel: its address opens.
    OpenAddress,
    /// Copy link, on a link channel: its address goes on the clipboard.
    CopyAddress,
    /// Add to favorites or Remove from favorites: the channel is starred, or its star taken.
    Star,
    /// Unmute channel: its mute is turned off.
    Unmute,
    /// The channel is muted for a while.
    MuteFor(crate::MuteFor),
    /// The channel's level of notifications picked.
    Level(crate::ChannelLevel),
}

/// A button at the end of a channel's or a category's row, shown while the row is pointed at, focused, chosen or its
/// menu open, on the desktop shape only.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ListButton {
    /// Invite members: the invite dialog opens for this channel.
    Invite,
    /// Channel settings, or Edit category: its settings window opens.
    Settings,
}

/// The mark at the end of an item of a channel's or a category's menu.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ListGlyph {
    /// A caret pointing down: what is shut by the item is open now.
    CaretDown,
    /// A caret pointing in: what the item opens is folded now.
    CaretIn,
}

/// An item of a channel's or a category's menu, as it is drawn.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ListItem {
    /// What choosing it does.
    pub pick: ListPick,
    /// Its words.
    pub said: Phrase,
    /// It deletes: drawn in the danger colour.
    pub danger: bool,
    /// A rule sets it off from the items above.
    pub rule_before: bool,
    /// It opens a submenu: drawn with a chevron at its end.
    pub opens: bool,
    /// The mark drawn at its end, if it has one.
    pub glyph: Option<ListGlyph>,
}

/// An item of a channel's submenu, as it is drawn.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SubItem {
    /// What choosing it does.
    pub pick: ListPick,
    /// Its words.
    pub said: Phrase,
    /// What is written beside it: the server's level beside "Use server default".
    pub note: Option<Phrase>,
    /// The one taken, of a submenu of choices; none of a submenu of actions.
    pub chosen: Option<bool>,
}

/// A channel's submenu as drawn: the item of the menu it hangs from, by its place, and its items.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SubMenuView {
    /// The place in the menu's items of the item it hangs from.
    pub from: usize,
    /// Its items, in order.
    pub items: Vec<SubItem>,
}

/// A channel's or a category's menu as drawn: what it is open on, its title and its items.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ListMenuView {
    /// Where it is open.
    pub menu: ListMenu,
    /// Its title: a text channel's name after `#`, a voice channel's or a category's name.
    pub title: String,
    /// Its items, in order.
    pub items: Vec<ListItem>,
    /// The submenu open beside it, if one is.
    pub sub: Option<SubMenuView>,
}

/// What an item of a server's menu does.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Pick {
    /// Invite people: the invite dialog opens.
    Invite,
    /// Server settings: its first page opens.
    Settings,
    /// Sign in, on a server signed out here: it opens on its sign-in.
    SignIn,
    /// Copy the server's address to the clipboard.
    Copy,
    /// Sign out of the server on this device, asked first.
    SignOut,
    /// Remove the server from this device, asked first.
    Remove,
    /// Leave the server, which deletes the account there: asked first, by the password.
    Leave,
    /// Create category: its name is asked.
    CreateCategory,
    /// Create channel, from the list's menu: its kind, name and category are asked.
    CreateChannel,
    /// Hide muted channels: the list leaves muted channels out, or lists them again.
    HideMuted,
    /// Notification settings: the server's dialog opens.
    Notify,
}

/// An item of a server's menu, as it is drawn.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Entry {
    /// What choosing it does.
    pub pick: Pick,
    /// The item's words, naming the server where they do.
    pub said: Sentence,
    /// It removes or leaves something.
    pub danger: bool,
    /// A rule sets it off from the items above.
    pub rule_before: bool,
    /// A check before its words, ticked while it is on; none for an action.
    pub checked: Option<bool>,
}

impl Window {
    /// The rail is scrolled to `by`, where a menu opened from it is drawn.
    pub(super) fn on_rail_scrolled(&mut self, by: f32) -> Vec<Ask> {
        self.desk.rail_scrolled = by;
        self.rail_arrived();
        Vec::new()
    }

    /// The menu put away.
    pub(super) fn on_close_menu(&mut self) -> Vec<Ask> {
        self.desk.menu = None;
        Vec::new()
    }

    /// How far the rail is scrolled from its start.
    pub fn rail_scrolled(&self) -> f32 {
        self.desk.rail_scrolled
    }

    /// The server's menu open, and its items.
    pub fn menu(&self) -> Option<(Menu, Vec<Entry>)> {
        let Some(Opened::Server(menu)) = self.desk.menu.as_ref() else { return None };
        Some((*menu, entries(self.place(menu.place)?, menu.from)))
    }

    /// The channel's or category's menu open, as drawn; none where its row is no longer listed. Every member mutes a
    /// channel and sets its notifications; editing items, and a category's menu, are for whoever manages the channels.
    pub fn list_menu(&self) -> Option<ListMenuView> {
        let Some(Opened::List(menu)) = self.desk.menu.as_ref() else { return None };
        let place = self.place(menu.place)?;
        let Some(Lobby::Ready(listed)) = place.lobby() else { return None };
        let manages = place.manages_channels();
        let item =
            |pick, said, danger, rule_before, opens| ListItem { pick, said, danger, rule_before, opens, glyph: None };
        let (title, items, sub) = match &menu.key {
            place::ListKey::Channel(id) => {
                let title = match listed.find(id)? {
                    place::ListEntry::Text(channel) => format!("#{}", channel.name),
                    place::ListEntry::Voice(channel) => channel.name.clone(),
                    place::ListEntry::Link(channel) => channel.name.clone(),
                    place::ListEntry::Category(_) => return None,
                };
                let link = matches!(listed.find(id), Some(place::ListEntry::Link(_)));
                let muted = self.times.wall.is_some_and(|now| place.channel_muted(id, now));
                let bell = menu.bell;
                let mute = if muted {
                    item(ListPick::Unmute, Phrase::UnmuteChannel, false, !bell, false)
                } else {
                    item(ListPick::Open(ListSub::Mute), Phrase::MuteChannel, false, !bell, true)
                };
                let star = place.may_star().then(|| {
                    let said = if place.starred(&place::Target::Channel(id.clone())) {
                        Phrase::RemoveFromFavourites
                    } else {
                        Phrase::AddToFavourites
                    };
                    item(ListPick::Star, said, false, false, false)
                });
                let invite =
                    place.invites().then(|| item(ListPick::Invite, Phrase::InvitePeople, false, star.is_some(), false));
                let copy_link =
                    item(ListPick::CopyLink, Phrase::CopyChannelLink, false, invite.is_none() && star.is_some(), false);
                let notify = item(ListPick::Open(ListSub::Notify), Phrase::NotificationSettings, false, false, true);
                let address = [
                    item(ListPick::OpenAddress, Phrase::OpenLink, false, star.is_some() || invite.is_some(), false),
                    item(ListPick::CopyAddress, Phrase::CopyLink, false, false, false),
                ];
                // A link channel holds no messages, so it has no mute; its notification settings stay.
                let mut items: Vec<ListItem> = match (bell, link) {
                    (true, _) => vec![mute, notify],
                    (false, true) => star.into_iter().chain(invite).chain(address).chain([copy_link, notify]).collect(),
                    (false, false) => star.into_iter().chain(invite).chain([copy_link, mute, notify]).collect(),
                };
                if manages && !menu.bell {
                    let duplicate = place
                        .duplicable(id)
                        .map(|_| item(ListPick::Duplicate, Phrase::DuplicateChannel, false, false, false));
                    items.extend(
                        [item(ListPick::EditChannel, Phrase::EditChannel, false, true, false)]
                            .into_iter()
                            .chain(duplicate),
                    );
                    items.extend([
                        item(ListPick::RenameChannel, Phrase::RenameChannel, false, false, false),
                        item(ListPick::DeleteChannel, Phrase::DeleteChannel, true, true, false),
                    ]);
                }
                let sub = menu.sub.and_then(|open| {
                    let from = items.iter().position(|item| item.pick == ListPick::Open(open))?;
                    Some(SubMenuView { from, items: sub_items(place, id, open) })
                });
                (title, items, sub)
            }
            place::ListKey::Category(id) => {
                let category = listed.categories.iter().find(|category| category.id == *id)?;
                let channels = listed.in_category(id);
                let folded = place.folded().contains(id);
                let (fold, fold_all) = (
                    ListItem {
                        glyph: Some(if folded { ListGlyph::CaretIn } else { ListGlyph::CaretDown }),
                        ..item(
                            ListPick::Fold,
                            if folded { Phrase::ExpandCategory } else { Phrase::CollapseCategory },
                            false,
                            false,
                            false,
                        )
                    },
                    ListItem {
                        glyph: Some(if place.all_folded() { ListGlyph::CaretIn } else { ListGlyph::CaretDown }),
                        ..item(
                            ListPick::FoldAll,
                            if place.all_folded() {
                                Phrase::ExpandAllCategories
                            } else {
                                Phrase::CollapseAllCategories
                            },
                            false,
                            false,
                            false,
                        )
                    },
                );
                let star = (place.may_star() && !channels.is_empty()).then(|| {
                    let starred =
                        channels.iter().all(|channel| place.starred(&place::Target::Channel(channel.clone())));
                    let said = if starred { Phrase::RemoveFromFavourites } else { Phrase::AddToFavourites };
                    item(ListPick::Star, said, false, true, false)
                });
                let editing = manages.then(|| {
                    [
                        item(ListPick::EditCategory, Phrase::EditCategory, false, true, false),
                        item(ListPick::CreateChannel, Phrase::CreateChannel, false, false, false),
                        item(ListPick::RenameCategory, Phrase::RenameCategory, false, false, false),
                        item(ListPick::DeleteCategory, Phrase::DeleteCategory, true, true, false),
                    ]
                });
                let items: Vec<ListItem> =
                    [fold, fold_all].into_iter().chain(star).chain(editing.into_iter().flatten()).collect();
                (category.name.clone(), items, None)
            }
        };
        Some(ListMenuView { menu: menu.clone(), title, items, sub })
    }

    /// The buttons the row of `key` in the list of server `id` shows, in order: Invite members on a channel for
    /// whoever may invite, then its settings for whoever manages the channels; none at the mobile shape, which has
    /// no pointer to show them, nor on a server lost to this account, whose rows do nothing.
    pub fn list_buttons(&self, id: PlaceId, key: &place::ListKey) -> Vec<ListButton> {
        let Some(place) = self.place(id) else { return Vec::new() };
        let Some(Lobby::Ready(listed)) = place.lobby() else { return Vec::new() };
        if self.layout.shape == crate::viewport::Shape::Mobile || place.panel() == crate::Panel::Lost {
            return Vec::new();
        }
        let listed_here = match key {
            place::ListKey::Channel(channel) => listed.find(channel).is_some(),
            place::ListKey::Category(category) => listed.categories.iter().any(|listed| listed.id == *category),
        };
        if !listed_here {
            return Vec::new();
        }
        let invite = matches!(key, place::ListKey::Channel(_)) && place.invites();
        let settings = place.manages_channels();
        invite.then_some(ListButton::Invite).into_iter().chain(settings.then_some(ListButton::Settings)).collect()
    }

    /// A row's button pressed: what the row no longer shows does nothing.
    pub(super) fn list_button(&mut self, id: PlaceId, key: place::ListKey, button: ListButton, at: Moment) -> Vec<Ask> {
        if !self.list_buttons(id, &key).contains(&button) {
            return Vec::new();
        }
        self.desk.menu = None;
        match (key, button) {
            (place::ListKey::Channel(channel), ListButton::Invite) => self.invite_to(id, channel),
            (key, ListButton::Settings) => {
                self.at(id, place::Message::Page(place::PageMessage::OpenChannelSettings(key)), at)
            }
            (place::ListKey::Category(_), ListButton::Invite) => Vec::new(),
        }
    }

    /// A channel's or a category's menu opened, by a right press, its gear or the menu key: a channel's for every
    /// member of a listed server, a category's for whoever manages the channels.
    pub(super) fn open_list_menu(&mut self, id: PlaceId, key: place::ListKey) -> Vec<Ask> {
        let offered = self.place(id).is_some_and(|place| match &key {
            place::ListKey::Channel(_) => matches!(place.lobby(), Some(Lobby::Ready(_))),
            place::ListKey::Category(_) => matches!(place.lobby(), Some(Lobby::Ready(_))),
        });
        if offered {
            self.desk.menu = Some(Opened::List(ListMenu { place: id, key, sub: None, bell: false }));
            self.desk.toast = None;
        }
        Vec::new()
    }

    /// The menu of a channel's notifications opened from its header's bell: the mute and the level, as the row's menu
    /// has them, and none of its other items.
    pub(super) fn open_bell_menu(&mut self, id: PlaceId, channel: ChannelId) -> Vec<Ask> {
        self.open_list_menu(id, place::ListKey::Channel(channel));
        if let Some(Opened::List(open)) = self.desk.menu.as_mut() {
            open.bell = true;
        }
        Vec::new()
    }

    /// An item of a channel's or a category's menu, or of a channel's submenu: what its menu no longer offers does
    /// nothing; one that opens a submenu leaves the menu open.
    pub(super) fn list_pick(&mut self, id: PlaceId, key: place::ListKey, pick: ListPick, at: Moment) -> Vec<Ask> {
        let offered = self.list_menu().is_some_and(|open| {
            open.menu.place == id
                && open.menu.key == key
                && (open.items.iter().any(|item| item.pick == pick)
                    || open.sub.is_some_and(|sub| sub.items.iter().any(|item| item.pick == pick)))
        });
        if let (true, ListPick::Open(sub), Some(Opened::List(open))) = (offered, pick, self.desk.menu.as_mut()) {
            open.sub = (open.sub != Some(sub)).then_some(sub);
            return Vec::new();
        }
        self.desk.menu = None;
        if !offered {
            return Vec::new();
        }
        self.carry_out_list_pick(id, key, pick, at)
    }

    /// What an item of a channel's or a category's menu does once it is known to be offered.
    fn carry_out_list_pick(&mut self, id: PlaceId, key: place::ListKey, pick: ListPick, at: Moment) -> Vec<Ask> {
        let notify = |message| place::Message::Notify(message);
        match (key, pick) {
            (place::ListKey::Channel(channel), ListPick::Unmute) => {
                self.at(id, notify(crate::NotifyMessage::UnmuteChannel(channel)), at)
            }
            (place::ListKey::Channel(channel), ListPick::MuteFor(span)) => {
                self.at(id, notify(crate::NotifyMessage::MuteChannel(channel, span)), at)
            }
            (place::ListKey::Channel(channel), ListPick::Level(level)) => {
                self.at(id, notify(crate::NotifyMessage::ChannelLevel(channel, level)), at)
            }
            (place::ListKey::Channel(channel), ListPick::Invite) => self.invite_to(id, channel),
            (place::ListKey::Channel(channel), ListPick::CopyLink) => self.copy_link_of_channel(id, channel),
            (place::ListKey::Channel(channel), ListPick::OpenAddress) => self.open_link_channel(id, &channel, at),
            (place::ListKey::Channel(channel), ListPick::CopyAddress) => self.copy_link_address(id, &channel),
            (place::ListKey::Channel(channel), ListPick::Star) => self.on_star(id, place::Target::Channel(channel), at),
            (place::ListKey::Category(category), ListPick::Star) => self.on_star_category(id, &category, at),
            (key @ place::ListKey::Channel(_), ListPick::EditChannel)
            | (key @ place::ListKey::Category(_), ListPick::EditCategory) => {
                self.at(id, place::Message::Page(place::PageMessage::OpenChannelSettings(key)), at)
            }
            (place::ListKey::Channel(channel), ListPick::RenameChannel) => {
                self.channel(id, crate::channels::ChannelAction::Rename, &channel)
            }
            (place::ListKey::Channel(channel), ListPick::DeleteChannel) => {
                self.channel(id, crate::channels::ChannelAction::Delete, &channel)
            }
            (place::ListKey::Category(category), ListPick::CreateChannel) => self.create_channel(id, Some(category)),
            (place::ListKey::Category(category), ListPick::Fold) => {
                self.at(id, place::Message::Lobby(place::LobbyMessage::Fold(category)), at)
            }
            (place::ListKey::Category(_), ListPick::FoldAll) => {
                self.at(id, place::Message::Lobby(place::LobbyMessage::FoldAll), at)
            }
            (place::ListKey::Channel(channel), ListPick::Duplicate) => self.duplicate_channel(id, &channel),
            (place::ListKey::Category(category), ListPick::RenameCategory) => {
                self.category(id, crate::channels::ChannelAction::Rename, &category)
            }
            (place::ListKey::Category(category), ListPick::DeleteCategory) => {
                self.category(id, crate::channels::ChannelAction::Delete, &category)
            }
            // A submenu opens above; the rest are the other kind of row's.
            (_, ListPick::Open(_))
            | (
                place::ListKey::Channel(_),
                ListPick::CreateChannel
                | ListPick::RenameCategory
                | ListPick::DeleteCategory
                | ListPick::EditCategory
                | ListPick::Fold
                | ListPick::FoldAll,
            )
            | (
                place::ListKey::Category(_),
                ListPick::Invite
                | ListPick::CopyLink
                | ListPick::OpenAddress
                | ListPick::CopyAddress
                | ListPick::EditChannel
                | ListPick::RenameChannel
                | ListPick::DeleteChannel
                | ListPick::Duplicate
                | ListPick::Unmute
                | ListPick::MuteFor(_)
                | ListPick::Level(_),
            ) => Vec::new(),
        }
    }

    /// An item of a channel's menu done for `channel`, however its menu was opened.
    pub(super) fn channel_pick(&mut self, id: PlaceId, channel: ChannelId, pick: ListPick, at: Moment) -> Vec<Ask> {
        self.carry_out_list_pick(id, place::ListKey::Channel(channel), pick, at)
    }

    /// An item of a server's menu: the server opens, then the item does its work. An item its menu no longer offers
    /// (the server's state changed under it) does nothing.
    pub(super) fn pick(&mut self, id: PlaceId, pick: Pick, at: Moment) -> Vec<Ask> {
        self.desk.menu = None;
        let Some(place) = self.place(id) else { return Vec::new() };
        let offered = |from| entries(place, from).iter().any(|entry| entry.pick == pick);
        if !(offered(MenuFrom::Header) || offered(MenuFrom::Pane)) {
            return Vec::new();
        }
        let owner = place.role_place().is_owner();
        let call = place.live_call().map(|channel| channel.name.clone());
        let host = place.server().host().to_string();
        let first_page = place.pages().first().copied();
        let channel = invite_channel(place);
        let mut todo = if self.open_id() == Some(id) { Vec::new() } else { self.update(Message::Open(id), at) };
        let asking = match pick {
            Pick::SignIn => return todo,
            Pick::Copy => {
                self.desk.copying = Some(Copying { place: Some(id), text: Secret::new(host), what: Copied::Address });
                return todo;
            }
            Pick::Settings => {
                if let Some(page) = first_page {
                    todo.extend(self.at(id, place::Message::Page(place::PageMessage::Settings(page)), at));
                }
                return todo;
            }
            Pick::Invite => {
                // The first arrival's note offers it too, and goes once it is taken.
                todo.extend(self.at(id, place::Message::Lobby(place::LobbyMessage::Dismiss), at));
                let Some(channel) = channel else { return todo };
                todo.extend(self.invite_to(id, channel));
                return todo;
            }
            Pick::SignOut => Asking::SignOut,
            Pick::Remove => Asking::Remove,
            Pick::Leave if owner => Asking::OwnerLeaves,
            Pick::Leave => Asking::Leave(Leaving::default()),
            Pick::CreateCategory => {
                todo.extend(self.create_category(id));
                return todo;
            }
            Pick::Notify => {
                todo.extend(self.at(id, place::Message::Notify(crate::NotifyMessage::OpenDialog), at));
                return todo;
            }
            Pick::CreateChannel => {
                todo.extend(self.create_channel(id, None));
                return todo;
            }
            Pick::HideMuted => {
                let hide = !self.place(id).is_some_and(Place::hides_muted);
                todo.extend(self.at(id, place::Message::Lobby(place::LobbyMessage::HideMuted(hide)), at));
                return todo;
            }
        };
        self.desk.dialog = Some(Open::Place(Dialog { place: id, asking, call }));
        todo.extend(self.wake());
        todo
    }

    /// `id`'s menu opened from `from`, if the window holds it.
    pub(super) fn open_menu(&mut self, id: PlaceId, from: MenuFrom) -> Vec<Ask> {
        if self.place(id).is_some_and(|place| !entries(place, from).is_empty()) {
            self.desk.menu = Some(Opened::Server(Menu { place: id, from }));
            self.desk.toast = None;
        }
        Vec::new()
    }
}

/// The channel the server menu's "Invite people" makes an invite for: the text channel open, else the first text
/// channel listed, else the first voice channel; none while none is listed.
pub(super) fn invite_channel(place: &Place) -> Option<ChannelId> {
    let Some(Lobby::Ready(listed)) = place.lobby() else { return None };
    let open = place
        .discussion()
        .and_then(|open| open.owner.channel())
        .filter(|open| listed.text.iter().any(|held| held.id == **open));
    open.cloned()
        .or_else(|| listed.text.first().map(|held| held.id.clone()))
        .or_else(|| listed.voice.first().map(|held| held.id.clone()))
}

impl Window {
    /// The invite dialog opened for `channel` of server `id`, and the ask that makes its first link at once.
    pub(super) fn invite_to(&mut self, id: PlaceId, channel: ChannelId) -> Vec<Ask> {
        let call = self.place(id).and_then(|place| place.live_call().map(|channel| channel.name.clone()));
        let allowed = self.place(id).is_some_and(|place| {
            place.invites() && matches!(place.lobby(), Some(Lobby::Ready(listed)) if listed.find(&channel).is_some())
        });
        if !allowed {
            return Vec::new();
        }
        let (inviting, ask) = Inviting::open(channel);
        self.desk.dialog = Some(Open::Place(Dialog { place: id, asking: Asking::Invite(inviting), call }));
        vec![Ask::At(id, ask)]
    }
}

/// A channel's submenu: the durations of a mute, or its levels with the server's beside "Use server default".
pub(super) fn sub_items(place: &Place, channel: &ChannelId, open: ListSub) -> Vec<SubItem> {
    match open {
        ListSub::Mute => crate::MuteFor::ALL
            .into_iter()
            .map(|span| SubItem { pick: ListPick::MuteFor(span), said: span.phrase(), note: None, chosen: None })
            .collect(),
        ListSub::Notify => {
            let notifying = place.notifying().cloned().unwrap_or_default();
            let own = notifying.channel(channel).level;
            let default = SubItem {
                pick: ListPick::Level(crate::ChannelLevel::ServerDefault),
                said: Phrase::UseServerDefault,
                note: Some(crate::level_phrase(notifying.server.level)),
                chosen: Some(own.is_none()),
            };
            std::iter::once(default)
                .chain(proto::notify::Level::ALL.into_iter().map(|level| SubItem {
                    pick: ListPick::Level(crate::ChannelLevel::Own(level)),
                    said: crate::level_phrase(level),
                    note: None,
                    chosen: Some(own == Some(level)),
                }))
                .collect()
        }
    }
}

/// The items of a server's menu opened from `from`, by what the server can answer now: sign out and leave need it to
/// answer. From the pane's list, what is made there, and nothing for who does not manage the channels.
fn entries(place: &Place, from: MenuFrom) -> Vec<Entry> {
    let name = place.server().shown().to_string();
    let entry = |pick, said: Sentence, danger, rule_before| Entry { pick, said, danger, rule_before, checked: None };
    if from == MenuFrom::Pane {
        if place.panel() == Panel::Lost {
            return Vec::new();
        }
        let hide = place.keeps_view().then(|| Entry {
            checked: Some(place.hides_muted()),
            ..entry(Pick::HideMuted, Sentence::Phrase(Phrase::HideMutedChannels), false, false)
        });
        let manages = place.manages_channels();
        let make = [(Pick::CreateChannel, Phrase::CreateChannel), (Pick::CreateCategory, Phrase::CreateCategory)]
            .into_iter()
            .filter(|_| manages);
        let invite = (place.grants().holds(proto::rules::Grant::InviteMember) && invite_channel(place).is_some())
            .then_some((Pick::Invite, Phrase::InvitePeople));
        let mut items: Vec<Entry> = hide.into_iter().collect();
        for group in [make.collect::<Vec<_>>(), invite.into_iter().collect()] {
            let ruled = !items.is_empty();
            items.extend(
                group
                    .into_iter()
                    .enumerate()
                    .map(|(at, (pick, said))| entry(pick, Sentence::Phrase(said), false, ruled && at == 0)),
            );
        }
        return items;
    }
    let copy = entry(Pick::Copy, Sentence::Phrase(Phrase::CopyAddress), false, false);
    let grants = place.grants();
    let invite = (grants.holds(proto::rules::Grant::InviteMember) && invite_channel(place).is_some())
        .then(|| entry(Pick::Invite, Sentence::Phrase(Phrase::InvitePeople), false, false));
    let settings = (!place.pages().is_empty())
        .then(|| entry(Pick::Settings, Sentence::Phrase(Phrase::ServerSettings), false, false));
    let notify = entry(Pick::Notify, Sentence::Phrase(Phrase::NotificationSettings), false, false);
    match place.panel() {
        Panel::Channels | Panel::Discussion | Panel::Threads | Panel::Call | Panel::Settings | Panel::Account => {
            [invite, settings]
                .into_iter()
                .flatten()
                .chain([
                    notify,
                    copy,
                    entry(Pick::SignOut, Sentence::SignOutOf(name.clone()), false, true),
                    entry(Pick::Remove, Sentence::Phrase(Phrase::RemoveHere), false, false),
                    entry(Pick::Leave, Sentence::Leave(name), true, true),
                ])
                .collect()
        }
        Panel::Connecting | Panel::Lost | Panel::NotAnswering { .. } | Panel::Deleted | Panel::KeyChanged => {
            vec![copy, entry(Pick::Remove, Sentence::Phrase(Phrase::RemoveHere), false, true)]
        }
        Panel::SignedOut | Panel::NewPassword => vec![
            entry(Pick::SignIn, Sentence::Phrase(Phrase::SignInAction), false, false),
            copy,
            entry(Pick::Remove, Sentence::Phrase(Phrase::RemoveHere), false, true),
        ],
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::door::Heard;
    use crate::harness::{
        ADA, Clock, accepted, books, ended, flow, holding, id, in_call, inviter, owls, standing_as, tell, token,
        two_signed_in,
    };
    use crate::sign_in::{Report, Standing};
    use proto::chatkord_v1::CloseReason;
    use proto::rules::{Grant, Grants};
    use terms::{Ended, Secret};

    fn picks(window: &Window) -> Vec<Pick> {
        window.menu().unwrap().1.into_iter().map(|entry| entry.pick).collect()
    }

    #[test]
    fn a_servers_menu_offers_what_the_server_can_answer_now() {
        let clock = Clock(Instant::now());
        let mut window = two_signed_in(&clock);
        let (owls_id, books_id) = (id(&window, 0), id(&window, 1));
        tell(
            &mut window,
            &clock,
            books_id,
            place::Message::Session(place::SessionMessage::Standing {
                place: proto::rules::Place::BOTTOM,
                grants: Grants::default(),
            }),
        );
        window.desk.toast = Some(Toast::new(Some(owls_id), Telling::plain(Sentence::Said("news".into())), clock.0));
        window.update(Message::Menu(owls_id, MenuFrom::Header), clock.at());
        assert_eq!(
            window.toast().map(|toast| toast.said().in_english()).as_deref(),
            None,
            "a menu puts the toast away"
        );
        let (menu, entries) = window.menu().unwrap();
        assert_eq!(menu, Menu { place: owls_id, from: MenuFrom::Header });
        let said: Vec<(String, bool, bool)> =
            entries.iter().map(|entry| (entry.said.in_english(), entry.danger, entry.rule_before)).collect();
        assert_eq!(
            said.iter().map(|(said, danger, rule)| (said.as_str(), *danger, *rule)).collect::<Vec<_>>(),
            [
                ("Notification settings", false, false),
                ("Copy server address", false, false),
                ("Sign out of Night Owls", false, true),
                ("Remove from this device", false, false),
                ("Leave Night Owls", true, true),
            ]
        );
        tell(
            &mut window,
            &clock,
            owls_id,
            place::Message::Session(place::SessionMessage::Disconnected(Ended { silent: true, ..Ended::default() })),
        );
        assert_eq!(picks(&window), [Pick::Copy, Pick::Remove], "lost: sign out and leave need an answer");
        tell(&mut window, &clock, books_id, ended(CloseReason::PasswordReset));
        window.update(Message::Menu(books_id, MenuFrom::Rail), clock.at());
        assert_eq!(picks(&window), [Pick::SignIn, Pick::Copy, Pick::Remove]);
        tell(
            &mut window,
            &clock,
            books_id,
            place::Message::Session(place::SessionMessage::Door(door::Message::Reported(Heard::Flow(token())))),
        );
        let (mut deleted, _) = Window::launch(vec![Opening::Account(owls(), ADA.into())], None, clock.0);
        let gone = id(&deleted, 0);
        tell(&mut deleted, &clock, gone, flow(token()));
        tell(&mut deleted, &clock, gone, flow(accepted(Grants::default())));
        tell(&mut deleted, &clock, gone, ended(CloseReason::AccountDeleted));
        deleted.update(Message::Menu(gone, MenuFrom::Rail), clock.at());
        assert_eq!(picks(&deleted), [Pick::Copy, Pick::Remove], "a deleted account has nothing to sign in to");
        window.update(Message::CloseMenu, clock.at());
        assert!(window.menu().is_none());
    }

    #[test]
    fn an_item_on_another_servers_menu_opens_that_server_and_one_no_longer_offered_does_nothing() {
        let clock = Clock(Instant::now());
        let mut window = two_signed_in(&clock);
        let (owls_id, books_id) = (id(&window, 0), id(&window, 1));
        window.update(Message::Menu(books_id, MenuFrom::Rail), clock.at());
        let todo = window.update(Message::Pick(books_id, Pick::SignOut), clock.at());
        assert!(matches!(&todo[..], [Ask::RememberOpen(url)] if *url == LastOpen::Server(books().url)), "{todo:?}");
        assert_eq!(window.open().unwrap().id(), books_id);
        assert!(window.menu().is_none());
        assert!(matches!(window.dialog().map(Dialog::asking), Some(Asking::SignOut)));
        window.update(Message::Dialog(DialogMessage::Cancel), clock.at());
        assert!(window.dialog().is_none());
        tell(
            &mut window,
            &clock,
            owls_id,
            place::Message::Session(place::SessionMessage::Disconnected(Ended { silent: true, ..Ended::default() })),
        );
        assert!(window.update(Message::Pick(owls_id, Pick::Leave), clock.at()).is_empty());
        assert!(window.dialog().is_none(), "Leave is not offered while the connection is lost");
    }

    #[test]
    fn signing_out_asks_first_ends_the_call_here_and_says_why_on_the_panel() {
        let clock = Clock(Instant::now());
        let mut window = two_signed_in(&clock);
        let owls_id = id(&window, 0);
        in_call(&mut window, &clock, owls_id);
        window.update(Message::Pick(owls_id, Pick::SignOut), clock.at());
        assert_eq!(window.dialog().unwrap().call(), Some("Lounge"), "the dialog says the call ends too");
        let todo = window.update(Message::Dialog(DialogMessage::Confirm), clock.at());
        assert!(
            matches!(&todo[..], [Ask::At(at, place::Ask::EndAccount { identity: Some(identity), sign_out: true, row: place::Row::SignedOut, .. })] if *at == owls_id && identity == ADA),
            "{todo:?}"
        );
        let place = &window.places()[0];
        assert_eq!((place.panel(), place.call().is_none()), (Panel::SignedOut, true));
        assert_eq!(place.door().unwrap().why().unwrap().in_english(), "You signed out of Night Owls on this device.");
        assert_eq!(place.door().unwrap().username(), ADA);
        // The server closes the socket that asked; that is no reason to connect again.
        assert!(tell(&mut window, &clock, owls_id, ended(CloseReason::ClientShutdown)).is_empty());
        assert_eq!(window.places()[0].panel(), Panel::SignedOut);
    }

    #[test]
    fn a_temporary_password_can_be_signed_out_of_instead() {
        let clock = Clock(Instant::now());
        let (mut window, _) = Window::launch(vec![Opening::Server(books())], None, clock.0);
        let books_id = id(&window, 0);
        let door = |message| place::Message::Session(place::SessionMessage::Door(message));
        tell(&mut window, &clock, books_id, door(door::Message::Username(ADA.into())));
        tell(&mut window, &clock, books_id, door(door::Message::Password(Secret::new("river-copper-lamp-42".into()))));
        tell(&mut window, &clock, books_id, door(door::Message::Submit));
        let temporary = Standing { must_change: true, ..standing_as(ADA) };
        tell(&mut window, &clock, books_id, flow(Report::Accepted { token: None, named: None, standing: temporary }));
        assert_eq!(window.places()[0].panel(), Panel::NewPassword);
        let todo = tell(&mut window, &clock, books_id, place::Message::Session(place::SessionMessage::SignOutInstead));
        assert!(
            matches!(
                &todo[..],
                [Ask::At(_, place::Ask::EndAccount { sign_out: true, row: place::Row::SignedOut, .. })]
            ),
            "{todo:?}"
        );
        assert_eq!(window.places()[0].panel(), Panel::SignedOut);
    }

    #[test]
    fn copying_the_address_is_toasted_once_it_took() {
        let clock = Clock(Instant::now());
        let mut window = two_signed_in(&clock);
        let owls_id = id(&window, 0);
        window.update(Message::Pick(owls_id, Pick::Copy), clock.at());
        assert_eq!(window.copying(), Some("chat.example.invalid"));
        window.update(Message::Copied(Ok(())), clock.at());
        assert_eq!(
            (window.copying(), window.toast().map(|toast| toast.said().in_english()).as_deref()),
            (None, Some("Address of Night Owls copied"))
        );
        window.update(Message::Pick(owls_id, Pick::Copy), clock.at());
        window.update(Message::Copied(Err(super::NotCopied)), clock.at());
        assert_eq!(window.copying(), None);
    }

    #[test]
    fn inviting_and_the_settings_are_offered_by_the_words_held_in_the_order_drawn() {
        let clock = Clock(Instant::now());
        let (mut member, owls_id) = holding(&clock, Grants::default());
        member.update(Message::Menu(owls_id, MenuFrom::Header), clock.at());
        assert_eq!(picks(&member), [Pick::Notify, Pick::Copy, Pick::SignOut, Pick::Remove, Pick::Leave]);
        for (grants, creates) in
            [([Grant::InviteMember].into_iter().collect(), false), (Grant::ALL.into_iter().collect::<Grants>(), true)]
        {
            let (mut window, owls_id) = holding(&clock, grants);
            window.update(Message::Menu(owls_id, MenuFrom::Header), clock.at());
            let said: Vec<(String, bool)> = window
                .menu()
                .unwrap()
                .1
                .into_iter()
                .map(|entry| (entry.said.in_english(), entry.rule_before))
                .collect();
            assert_eq!(
                said,
                [
                    ("Invite people".to_string(), false),
                    ("Server settings".into(), false),
                    ("Notification settings".into(), false),
                    ("Copy server address".into(), false),
                    ("Sign out of Night Owls".into(), true),
                    ("Remove from this device".into(), false),
                    ("Leave Night Owls".into(), true),
                ],
                "nothing made here: that is the list's own menu, and the settings'"
            );
            // The list's menu, a right press where no row is: what is made there, for Manage channels alone.
            window.update(Message::CloseMenu, clock.at());
            window.update(Message::Menu(owls_id, MenuFrom::Pane), clock.at());
            let made: Vec<Pick> =
                window.menu().map(|(_, entries)| entries.iter().map(|entry| entry.pick).collect()).unwrap_or_default();
            let expected: &[Pick] =
                if creates { &[Pick::CreateChannel, Pick::CreateCategory, Pick::Invite] } else { &[Pick::Invite] };
            assert_eq!(made, expected, "what is made, then who may invite; the check waits for a server keeping it");
            if creates {
                window.update(Message::Pick(owls_id, Pick::CreateCategory), clock.at());
                assert!(matches!(window.dialog().map(Dialog::asking), Some(Asking::Name(_))), "its name is asked");
            }
        }
    }

    #[test]
    fn a_word_taken_closes_the_settings_and_the_menu_no_longer_offers_them() {
        let clock = Clock(Instant::now());
        let (mut window, owls_id) = inviter(&clock);
        let todo = window.update(Message::Pick(owls_id, Pick::Settings), clock.at());
        assert!(
            matches!(&todo[..], [Ask::At(_, ask1)] if crate::harness::is(ask1, crate::harness::Op::ListInvites)),
            "{todo:?}"
        );
        assert_eq!(window.open().unwrap().settings().map(crate::ServerSettings::page), Some(Page::Invites));
        tell(
            &mut window,
            &clock,
            owls_id,
            place::Message::Session(place::SessionMessage::Standing {
                place: proto::rules::Place::BOTTOM,
                grants: Grants::default(),
            }),
        );
        assert_eq!(window.open().unwrap().panel(), Panel::Discussion);
        window.update(Message::Menu(owls_id, MenuFrom::Header), clock.at());
        assert!(!picks(&window).contains(&Pick::Settings) && !picks(&window).contains(&Pick::Invite));
        tell(&mut window, &clock, owls_id, place::Message::Page(place::PageMessage::CloseSettings));
    }

    #[test]
    fn the_invite_pick_opens_the_dialog_for_the_open_text_channel_and_asks_for_its_link_at_once() {
        use crate::harness::{Op, is};
        let clock = Clock(Instant::now());
        let (mut window, owls_id) = inviter(&clock);
        window.update(Message::Menu(owls_id, MenuFrom::Header), clock.at());
        assert!(picks(&window).contains(&Pick::Invite));
        let todo = window.update(Message::Pick(owls_id, Pick::Invite), clock.at());
        assert!(matches!(&todo[..], [Ask::At(at, ask)] if *at == owls_id && is(ask, Op::CreateInvite)), "{todo:?}");
        assert!(matches!(window.dialog().map(Dialog::asking), Some(Asking::Invite(_))));
    }

    #[test]
    fn no_invite_is_offered_while_no_channel_is_listed() {
        let clock = Clock(Instant::now());
        let (mut window, _) = Window::launch(
            vec![crate::door::Opening::Account(crate::harness::owls(), crate::harness::ADA.into())],
            None,
            clock.0,
        );
        let owls_id = crate::harness::id(&window, 0);
        tell(&mut window, &clock, owls_id, crate::harness::flow(crate::harness::token()));
        let grants: Grants = [Grant::InviteMember].into_iter().collect();
        tell(&mut window, &clock, owls_id, crate::harness::flow(crate::harness::accepted(grants)));
        window.update(Message::Menu(owls_id, MenuFrom::Header), clock.at());
        assert!(!picks(&window).contains(&Pick::Invite));
        window.update(Message::Pick(owls_id, Pick::Invite), clock.at());
        assert!(window.dialog().is_none(), "a pick no longer offered does nothing");
    }

    #[test]
    fn a_channels_menu_invites_first_and_edit_channel_opens_its_window() {
        use crate::harness::{GENERAL, channel_id};
        let clock = Clock(Instant::now());
        let grants: Grants = [Grant::InviteMember, Grant::ManageChannel].into_iter().collect();
        let (mut window, owls_id) = holding(&clock, grants);
        let general = place::ListKey::Channel(channel_id(GENERAL));
        window.update(Message::ListMenu(owls_id, general.clone()), clock.at());
        let first = window.list_menu().and_then(|menu| menu.items.first().map(|item| item.pick));
        assert_eq!(first, Some(ListPick::Invite));
        let todo = window.update(Message::ListPick(owls_id, general.clone(), ListPick::Invite), clock.at());
        assert!(matches!(&todo[..], [Ask::At(..)]));
        assert!(matches!(window.dialog().map(Dialog::asking), Some(Asking::Invite(_))));
        window.update(Message::Dialog(DialogMessage::Cancel), clock.at());
        window.update(Message::ListMenu(owls_id, general.clone()), clock.at());
        window.update(Message::ListPick(owls_id, general, ListPick::EditChannel), clock.at());
        let opened = window.open().and_then(Place::channel_window).map(|open| open.name().to_string());
        assert_eq!(opened.as_deref(), Some("general"));
    }

    #[test]
    fn a_channels_menu_copies_its_link_after_invite_people_and_a_toast_says_it_went() {
        use crate::harness::{GENERAL, channel_id};
        let clock = Clock(Instant::now());
        let (mut window, owls_id) = holding(&clock, Grants::default());
        let general = place::ListKey::Channel(channel_id(GENERAL));
        window.update(Message::ListMenu(owls_id, general.clone()), clock.at());
        let menu = window.list_menu().expect("the menu");
        let copy = menu.items.iter().position(|item| item.pick == ListPick::CopyLink).expect("offered to every member");
        assert_eq!(menu.items[copy].said, Phrase::CopyChannelLink);
        assert!(!menu.items[copy].rule_before && !menu.items[copy].danger);
        window.update(Message::ListPick(owls_id, general.clone(), ListPick::CopyLink), clock.at());
        let link = terms::Link::parse(window.copying().expect("the link is asked for")).expect("it reads back");
        assert_eq!(link.leads, terms::Leads::Channel(channel_id(GENERAL)));
        assert_eq!(window.toast(), None, "nothing is said before it went");
        window.update(Message::Copied(Ok(())), clock.at());
        let said = window.toast().map(|toast| toast.said().in_english());
        assert_eq!(said.as_deref(), Some("Channel link copied"));
        window.update(Message::ListMenu(owls_id, general.clone()), clock.at());
        window.update(Message::ListPick(owls_id, general, ListPick::CopyLink), clock.at());
        window.update(Message::Copied(Err(NotCopied)), clock.at());
        assert_eq!(window.copying(), None, "a failed copy says nothing");
    }

    #[test]
    fn a_channels_menu_puts_copy_link_right_after_invite_people_and_not_in_the_bells_or_a_categorys() {
        use crate::harness::{GENERAL, channel_id};
        let clock = Clock(Instant::now());
        let grants: Grants = [Grant::InviteMember].into_iter().collect();
        let (mut window, owls_id) = holding(&clock, grants);
        let general = place::ListKey::Channel(channel_id(GENERAL));
        window.update(Message::ListMenu(owls_id, general), clock.at());
        let picks: Vec<ListPick> = window.list_menu().expect("the menu").items.iter().map(|item| item.pick).collect();
        assert_eq!(&picks[..2], [ListPick::Invite, ListPick::CopyLink]);
        window.update(Message::CloseMenu, clock.at());
        window.update(Message::BellMenu(owls_id, channel_id(GENERAL)), clock.at());
        let bell = window.list_menu().expect("the bell's menu");
        assert!(bell.items.iter().all(|item| item.pick != ListPick::CopyLink));
        let chat = place::ListKey::Category(terms::CategoryId::parse("chat").unwrap());
        window.update(Message::ListMenu(owls_id, chat.clone()), clock.at());
        window.update(Message::ListPick(owls_id, chat, ListPick::CopyLink), clock.at());
        assert_eq!(window.copying(), None);
    }

    #[test]
    fn a_categorys_menu_folds_then_edits_it_and_opens_its_window_on_overview() {
        let clock = Clock(Instant::now());
        let grants: Grants = [Grant::ManageChannel].into_iter().collect();
        let (mut window, owls_id) = holding(&clock, grants);
        let chat = place::ListKey::Category(terms::CategoryId::parse("chat").unwrap());
        window.update(Message::ListMenu(owls_id, chat.clone()), clock.at());
        let picks: Vec<ListPick> = window.list_menu().unwrap().items.iter().map(|item| item.pick).collect();
        assert_eq!(
            picks,
            [
                ListPick::Fold,
                ListPick::FoldAll,
                ListPick::EditCategory,
                ListPick::CreateChannel,
                ListPick::RenameCategory,
                ListPick::DeleteCategory
            ],
            "folds first, then what edits it"
        );
        window.update(Message::ListPick(owls_id, chat, ListPick::EditCategory), clock.at());
        assert_eq!(window.settings_target(), Some(SettingsTarget::Channel(crate::ChannelPage::Overview)));
        assert_eq!(
            window.open().and_then(Place::channel_window).map(|open| open.name().to_string()).as_deref(),
            Some("Chat")
        );
    }

    #[test]
    fn a_rows_buttons_invite_and_open_its_settings_on_the_desktop_shape_only() {
        use crate::harness::{GENERAL, channel_id};
        let clock = Clock(Instant::now());
        let grants: Grants = [Grant::InviteMember, Grant::ManageChannel].into_iter().collect();
        let (mut window, owls_id) = holding(&clock, grants);
        let general = place::ListKey::Channel(channel_id(GENERAL));
        let chat = place::ListKey::Category(terms::CategoryId::parse("chat").unwrap());
        assert_eq!(window.list_buttons(owls_id, &general), [ListButton::Invite, ListButton::Settings]);
        assert_eq!(window.list_buttons(owls_id, &chat), [ListButton::Settings]);
        window.update(Message::ListButton(owls_id, general.clone(), ListButton::Invite), clock.at());
        assert!(matches!(window.dialog().map(Dialog::asking), Some(Asking::Invite(_))));
        window.update(Message::Dialog(DialogMessage::Cancel), clock.at());
        window.update(Message::ListButton(owls_id, chat, ListButton::Settings), clock.at());
        assert_eq!(
            window.open().and_then(Place::channel_window).map(|open| open.name().to_string()).as_deref(),
            Some("Chat")
        );
        window.set_room(crate::frame::Room { width: 390.0, height: 844.0 });
        assert!(window.list_buttons(owls_id, &general).is_empty());
    }

    #[test]
    fn a_row_shows_only_the_buttons_its_grants_allow_and_a_hidden_one_does_nothing() {
        use crate::harness::{GENERAL, channel_id};
        let clock = Clock(Instant::now());
        let grants: Grants = [Grant::InviteMember].into_iter().collect();
        let (mut window, owls_id) = holding(&clock, grants);
        let general = place::ListKey::Channel(channel_id(GENERAL));
        assert_eq!(window.list_buttons(owls_id, &general), [ListButton::Invite]);
        window.update(Message::ListButton(owls_id, general, ListButton::Settings), clock.at());
        assert!(window.open().and_then(Place::channel_window).is_none());
        let chat = place::ListKey::Category(terms::CategoryId::parse("chat").unwrap());
        assert!(window.list_buttons(owls_id, &chat).is_empty());
    }

    #[test]
    fn a_headers_bell_opens_only_the_notify_items_and_a_pick_sets_the_level() {
        use crate::harness::{GENERAL, channel_id};
        let clock = Clock(Instant::now());
        let grants: Grants = [Grant::InviteMember, Grant::ManageChannel].into_iter().collect();
        let (mut window, owls_id) = holding(&clock, grants);
        let general = place::ListKey::Channel(channel_id(GENERAL));
        window.update(Message::BellMenu(owls_id, channel_id(GENERAL)), clock.at());
        let open = window.list_menu().expect("the bell's menu");
        let said: Vec<Phrase> = open.items.iter().map(|item| item.said).collect();
        assert_eq!(said, [Phrase::MuteChannel, Phrase::NotificationSettings], "no invite, star or editing");
        window.update(Message::ListMenu(owls_id, general), clock.at());
        let open = window.list_menu().expect("the row's menu");
        assert!(open.items.len() > 2, "the row's own menu keeps them: {:?}", open.items);
    }

    #[test]
    fn a_categorys_menu_folds_it_or_opens_it_and_every_category_at_once_with_a_caret_each() {
        use proto::chatkord_v1::Feature;
        let clock = Clock(Instant::now());
        let (mut window, owls_id) = holding(&clock, Grants::default());
        crate::harness::offering(&mut window, &clock, owls_id, &[Feature::ChannelListView]);
        let chat_id = terms::CategoryId::parse("chat").unwrap();
        let chat = place::ListKey::Category(chat_id.clone());
        let said = |window: &Window| -> Vec<(String, Option<ListGlyph>)> {
            window
                .list_menu()
                .expect("a category's menu opens for every member")
                .items
                .iter()
                .map(|item| (item.said.in_english(), item.glyph))
                .collect()
        };
        window.update(Message::ListMenu(owls_id, chat.clone()), clock.at());
        assert_eq!(
            said(&window),
            [
                ("Collapse category".to_string(), Some(ListGlyph::CaretDown)),
                ("Collapse all categories".to_string(), Some(ListGlyph::CaretDown)),
            ]
        );
        let todo = window.update(Message::ListPick(owls_id, chat.clone(), ListPick::Fold), clock.at());
        assert!(window.menu().is_none() && window.list_menu().is_none(), "the menu closes");
        assert!(window.place(owls_id).unwrap().folded().contains(&chat_id), "{todo:?}");
        window.update(Message::ListMenu(owls_id, chat.clone()), clock.at());
        assert_eq!(
            said(&window),
            [
                ("Expand category".to_string(), Some(ListGlyph::CaretIn)),
                ("Expand all categories".to_string(), Some(ListGlyph::CaretIn)),
            ],
            "the only category folded is every category folded"
        );
        window.update(Message::ListPick(owls_id, chat.clone(), ListPick::FoldAll), clock.at());
        assert!(window.place(owls_id).unwrap().folded().is_empty(), "Expand all opens it");
        window.update(Message::ListMenu(owls_id, chat.clone()), clock.at());
        window.update(Message::ListPick(owls_id, chat, ListPick::FoldAll), clock.at());
        assert!(window.place(owls_id).unwrap().folded().contains(&chat_id), "Collapse all folds it");
    }

    #[test]
    fn the_lists_menu_checks_hide_muted_channels_where_the_server_keeps_it_then_what_is_made_then_invite() {
        use proto::chatkord_v1::Feature;
        let clock = Clock(Instant::now());
        let (mut window, owls_id) = holding(&clock, Grant::ALL.into_iter().collect::<Grants>());
        window.update(Message::Menu(owls_id, MenuFrom::Pane), clock.at());
        assert_eq!(
            picks(&window),
            [Pick::CreateChannel, Pick::CreateCategory, Pick::Invite],
            "a server that keeps no view has no check"
        );
        window.update(Message::CloseMenu, clock.at());
        crate::harness::offering(&mut window, &clock, owls_id, &[Feature::ChannelListView]);
        window.update(Message::Menu(owls_id, MenuFrom::Pane), clock.at());
        let shown: Vec<(Pick, bool, Option<bool>)> =
            window.menu().unwrap().1.iter().map(|entry| (entry.pick, entry.rule_before, entry.checked)).collect();
        assert_eq!(
            shown,
            [
                (Pick::HideMuted, false, Some(false)),
                (Pick::CreateChannel, true, None),
                (Pick::CreateCategory, false, None),
                (Pick::Invite, true, None),
            ]
        );
        window.update(Message::Pick(owls_id, Pick::HideMuted), clock.at());
        assert!(window.place(owls_id).unwrap().hides_muted(), "the check is on at once");
        window.update(Message::Menu(owls_id, MenuFrom::Pane), clock.at());
        assert_eq!(window.menu().unwrap().1[0].checked, Some(true));
        window.update(Message::Pick(owls_id, Pick::HideMuted), clock.at());
        assert!(!window.place(owls_id).unwrap().hides_muted(), "and off again");
    }

    #[test]
    fn a_member_with_nothing_to_make_or_invite_gets_only_the_check_and_create_channel_asks_for_one() {
        use proto::chatkord_v1::Feature;
        let clock = Clock(Instant::now());
        let (mut window, owls_id) = holding(&clock, Grants::default());
        window.update(Message::Menu(owls_id, MenuFrom::Pane), clock.at());
        assert!(window.menu().is_none(), "no empty menu opens");
        crate::harness::offering(&mut window, &clock, owls_id, &[Feature::ChannelListView]);
        window.update(Message::Menu(owls_id, MenuFrom::Pane), clock.at());
        assert_eq!(picks(&window), [Pick::HideMuted]);
        let (mut manager, owls_id) = holding(&clock, [Grant::ManageChannel].into_iter().collect::<Grants>());
        manager.update(Message::Menu(owls_id, MenuFrom::Pane), clock.at());
        manager.update(Message::Pick(owls_id, Pick::CreateChannel), clock.at());
        assert!(
            matches!(manager.dialog().map(Dialog::asking), Some(Asking::MakeChannel(_))),
            "its kind and name are asked"
        );
    }
}
