//! The account's Favourites at this server: the channels and conversations it starred into a place of its own, loose or
//! in its own categories, kept at the server and told to the account's devices. A change is shown at once and set
//! whole; a set refused because another device changed the place first is asked once more over the place read again.

use super::*;
use proto::chatkord_v1 as wire;
use proto::rules::{MAX_FAVOURITE_CATEGORIES, MAX_FAVOURITE_ENTRIES, MAX_NAME_CHARS, text_shape};
use std::collections::VecDeque;

/// What can be starred.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum Target {
    /// A channel, of either kind.
    Channel(ChannelId),
    /// A conversation.
    Conversation(ConversationId),
}

/// One starred target, with the name the account gave it in the place.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Favourite {
    /// What was starred.
    pub target: Target,
    /// The account's name for it here; none shows its own.
    pub nickname: Option<String>,
}

/// A category of the place, the account's own.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Folder {
    /// Its name, which may repeat.
    pub name: String,
    /// It is folded on the account's devices.
    pub collapsed: bool,
    /// Its entries in their order.
    pub entries: Vec<Favourite>,
}

/// The place whole, as the server keeps it.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Kept {
    /// The entries in no category, in their order.
    pub loose: Vec<Favourite>,
    /// The categories in their order.
    pub categories: Vec<Folder>,
    /// Entries in a muted channel are left out of the list.
    pub hide_muted: bool,
    /// The place as a whole is muted.
    pub muted: bool,
}

/// The place with the version it was read at, which a set names.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Starred {
    /// The place.
    pub kept: Kept,
    /// Its version at the server.
    pub version: u64,
}

impl Favourite {
    fn read(told: &wire::FavouriteEntry) -> Option<Favourite> {
        let target = match told.target.as_ref()? {
            wire::favourite_entry::Target::ChannelId(id) => Target::Channel(ChannelId::parse(id)?),
            wire::favourite_entry::Target::ConversationId(id) => Target::Conversation(ConversationId::parse(id)?),
        };
        Some(Favourite { target, nickname: told.nickname.clone() })
    }

    fn wire(&self) -> wire::FavouriteEntry {
        let target = match &self.target {
            Target::Channel(id) => wire::favourite_entry::Target::ChannelId(id.as_str().to_owned()),
            Target::Conversation(id) => wire::favourite_entry::Target::ConversationId(id.as_str().to_owned()),
        };
        wire::FavouriteEntry { target: Some(target), nickname: self.nickname.clone() }
    }
}

impl Kept {
    /// The place the wire states; an entry out of shape is a server not keeping the protocol, and is passed over.
    pub fn read(told: &wire::FavouritePlace) -> Kept {
        let entries = |told: &[wire::FavouriteEntry]| told.iter().filter_map(Favourite::read).collect();
        Kept {
            loose: entries(&told.entries),
            categories: told
                .categories
                .iter()
                .map(|category| Folder {
                    name: category.name.clone(),
                    collapsed: category.collapsed,
                    entries: entries(&category.entries),
                })
                .collect(),
            hide_muted: told.hide_muted,
            muted: told.muted,
        }
    }

    /// The place as a set states it.
    pub fn wire(&self) -> wire::FavouritePlace {
        wire::FavouritePlace {
            entries: self.loose.iter().map(Favourite::wire).collect(),
            categories: self
                .categories
                .iter()
                .map(|folder| wire::FavouriteCategory {
                    name: folder.name.clone(),
                    collapsed: folder.collapsed,
                    entries: folder.entries.iter().map(Favourite::wire).collect(),
                })
                .collect(),
            hide_muted: self.hide_muted,
            muted: self.muted,
        }
    }

    /// Every entry, loose first, then each category's.
    pub fn entries(&self) -> impl Iterator<Item = &Favourite> {
        self.loose.iter().chain(self.categories.iter().flat_map(|folder| folder.entries.iter()))
    }

    /// Whether `target` is starred.
    pub fn starred(&self, target: &Target) -> bool {
        self.entries().any(|entry| entry.target == *target)
    }

    fn take(&mut self, target: &Target) -> Option<Favourite> {
        let at = |entries: &[Favourite]| entries.iter().position(|entry| entry.target == *target);
        if let Some(index) = at(&self.loose) {
            return Some(self.loose.remove(index));
        }
        self.categories.iter_mut().find_map(|folder| Some(folder.entries.remove(at(&folder.entries)?)))
    }
}

/// Why a change to the place is not made.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Refused {
    /// The place holds as many entries as it may.
    Full,
    /// It holds as many categories as it may.
    TooManyCategories,
    /// A name is empty or too long.
    Name,
    /// The category asked for is not there.
    NoCategory,
    /// The target asked for is not in the place.
    NotStarred,
}

/// A change a person makes to the place.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Edit {
    /// A target starred into the loose entries, last.
    Star(Target),
    /// A target removed from the place.
    Unstar(Target),
    /// A category added, last.
    CreateCategory(String),
    /// The category at `index` renamed.
    RenameCategory {
        /// Its place in the categories.
        index: usize,
        /// Its new name.
        name: String,
    },
    /// The category at `index` deleted; its entries become loose, in its place.
    DeleteCategory(usize),
    /// The category at `index` folded or opened.
    Fold {
        /// Its place in the categories.
        index: usize,
        /// Folded when true.
        collapsed: bool,
    },
    /// An entry moved to the end of a category, or to the end of the loose entries.
    Move {
        /// The entry.
        target: Target,
        /// The category it goes to; none for loose.
        category: Option<usize>,
    },
    /// An entry moved to the end of the category of this name, made last when this server has none, or to the end of
    /// the loose entries.
    MoveIn {
        /// The entry.
        target: Target,
        /// The category's name; none for loose.
        category: Option<String>,
    },
    /// Every target of a server's category starred into the category of this name, made last when there is none; one
    /// starred already stays where it is.
    StarMany {
        /// The category's name.
        category: String,
        /// The targets.
        targets: Vec<Target>,
    },
    /// Every one of these targets that is starred removed.
    UnstarMany(Vec<Target>),
    /// An entry moved to just before another, in the other's category or loose.
    Before {
        /// The entry.
        target: Target,
        /// The entry it lands before.
        before: Target,
    },
    /// The category at `index` moved to just before the one at `before`, or last.
    MoveCategory {
        /// Its place in the categories.
        index: usize,
        /// The category it lands before, by its place now; none puts it last.
        before: Option<usize>,
    },
    /// Entries in a muted channel left out of the list, or listed again.
    HideMuted(bool),
    /// An entry's own name set, or cleared with none.
    Nickname {
        /// The entry.
        target: Target,
        /// Its name; none or empty clears it.
        nickname: Option<String>,
    },
}

impl Edit {
    /// Makes the change in `kept`: whether it changed anything, or why it is not made.
    pub fn apply(&self, kept: &mut Kept) -> Result<bool, Refused> {
        let name = |text: &str| text_shape(text, MAX_NAME_CHARS).map(str::to_owned).map_err(|_| Refused::Name);
        match self {
            Edit::Star(target) => {
                if kept.starred(target) {
                    return Ok(false);
                }
                if kept.entries().count() >= MAX_FAVOURITE_ENTRIES {
                    return Err(Refused::Full);
                }
                kept.loose.push(Favourite { target: target.clone(), nickname: None });
            }
            Edit::Unstar(target) => {
                kept.take(target).ok_or(Refused::NotStarred)?;
            }
            Edit::CreateCategory(text) => {
                let name = name(text)?;
                if kept.categories.len() >= MAX_FAVOURITE_CATEGORIES {
                    return Err(Refused::TooManyCategories);
                }
                kept.categories.push(Folder { name, collapsed: false, entries: Vec::new() });
            }
            Edit::RenameCategory { index, name: text } => {
                let name = name(text)?;
                let folder = kept.categories.get_mut(*index).ok_or(Refused::NoCategory)?;
                if folder.name == name {
                    return Ok(false);
                }
                folder.name = name;
            }
            Edit::DeleteCategory(index) => {
                if *index >= kept.categories.len() {
                    return Err(Refused::NoCategory);
                }
                let folder = kept.categories.remove(*index);
                kept.loose.extend(folder.entries);
            }
            Edit::Fold { index, collapsed } => {
                let folder = kept.categories.get_mut(*index).ok_or(Refused::NoCategory)?;
                if folder.collapsed == *collapsed {
                    return Ok(false);
                }
                folder.collapsed = *collapsed;
            }
            Edit::Move { target, category } => {
                if category.is_some_and(|index| index >= kept.categories.len()) {
                    return Err(Refused::NoCategory);
                }
                let entry = kept.take(target).ok_or(Refused::NotStarred)?;
                match category {
                    Some(index) => kept.categories[*index].entries.push(entry),
                    None => kept.loose.push(entry),
                }
            }
            Edit::MoveIn { target, category } => {
                let wanted = match category.as_deref() {
                    Some(text) => Some(name(text)?),
                    None => None,
                };
                let at =
                    wanted.as_ref().and_then(|wanted| kept.categories.iter().position(|folder| folder.name == *wanted));
                if wanted.is_some() && at.is_none() && kept.categories.len() >= MAX_FAVOURITE_CATEGORIES {
                    return Err(Refused::TooManyCategories);
                }
                let entry = kept.take(target).ok_or(Refused::NotStarred)?;
                match (wanted, at) {
                    (Some(_), Some(index)) => kept.categories[index].entries.push(entry),
                    (Some(name), None) => kept.categories.push(Folder { name, collapsed: false, entries: vec![entry] }),
                    (None, _) => kept.loose.push(entry),
                }
            }
            Edit::StarMany { category, targets } => {
                let wanted = name(category)?;
                let missing: Vec<&Target> = targets.iter().filter(|target| !kept.starred(target)).collect();
                if missing.is_empty() {
                    return Ok(false);
                }
                if kept.entries().count() + missing.len() > MAX_FAVOURITE_ENTRIES {
                    return Err(Refused::Full);
                }
                let at = match kept.categories.iter().position(|folder| folder.name == wanted) {
                    Some(at) => at,
                    None if kept.categories.len() >= MAX_FAVOURITE_CATEGORIES => {
                        return Err(Refused::TooManyCategories);
                    }
                    None => {
                        kept.categories.push(Folder { name: wanted, collapsed: false, entries: Vec::new() });
                        kept.categories.len() - 1
                    }
                };
                let entries = missing.into_iter().map(|target| Favourite { target: target.clone(), nickname: None });
                kept.categories[at].entries.extend(entries.collect::<Vec<_>>());
            }
            Edit::UnstarMany(targets) => {
                let mut changed = false;
                for target in targets {
                    changed |= kept.take(target).is_some();
                }
                return Ok(changed);
            }
            Edit::Before { target, before } => {
                if target == before {
                    return Ok(false);
                }
                if !kept.starred(before) {
                    return Err(Refused::NotStarred);
                }
                let entry = kept.take(target).ok_or(Refused::NotStarred)?;
                let list = if kept.loose.iter().any(|held| held.target == *before) {
                    &mut kept.loose
                } else {
                    let folder = kept
                        .categories
                        .iter_mut()
                        .find(|folder| folder.entries.iter().any(|held| held.target == *before));
                    &mut folder.ok_or(Refused::NotStarred)?.entries
                };
                let at = list.iter().position(|held| held.target == *before).ok_or(Refused::NotStarred)?;
                list.insert(at, entry);
            }
            Edit::MoveCategory { index, before } => {
                let count = kept.categories.len();
                if *index >= count || before.is_some_and(|before| before >= count) {
                    return Err(Refused::NoCategory);
                }
                let to = before.unwrap_or(count);
                if to == *index || to == index + 1 {
                    return Ok(false);
                }
                let folder = kept.categories.remove(*index);
                kept.categories.insert(if to > *index { to - 1 } else { to }, folder);
            }
            Edit::HideMuted(hide) => {
                if kept.hide_muted == *hide {
                    return Ok(false);
                }
                kept.hide_muted = *hide;
            }
            Edit::Nickname { target, nickname } => {
                let nickname = match nickname.as_deref().map(str::trim).filter(|text| !text.is_empty()) {
                    Some(text) => Some(name(text)?),
                    None => None,
                };
                let entry = kept
                    .loose
                    .iter_mut()
                    .chain(kept.categories.iter_mut().flat_map(|folder| folder.entries.iter_mut()))
                    .find(|entry| entry.target == *target)
                    .ok_or(Refused::NotStarred)?;
                if entry.nickname == nickname {
                    return Ok(false);
                }
                entry.nickname = nickname;
            }
        }
        Ok(true)
    }
}

/// The sets this place has sent and not had answered, and what waits behind them.
#[derive(Clone, Debug, Default)]
pub(crate) struct Setting {
    /// The change in flight, which a refusal because the place changed asks again over the place read again.
    inflight: Option<Edit>,
    /// The change to make once the place is read again.
    retry: Option<Edit>,
    /// Changes made while another was in flight, in order.
    queue: VecDeque<Edit>,
}

/// What the account's Favourites are, and what a person does with them.
#[derive(Clone, Debug)]
pub enum FavouritesMessage {
    /// The place, read, or why not.
    Read(Result<Starred, LinkError>),
    /// The place as the server tells it now, whole.
    Changed(Starred),
    /// The server's answer to a set: the place as kept.
    Set(Result<Starred, LinkError>),
    /// A change a person made.
    Do(Edit),
}

/// A starred target as the place shows it, named from what the server lists now.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FavouriteRow {
    /// What it is.
    pub target: Target,
    /// Its name: the account's own for it, else the channel's or the other person's; "Former member" is the window's.
    pub name: Option<String>,
    /// The account named it.
    pub nicknamed: bool,
    /// Its kind, for the picture's badge.
    pub kind: FavouriteKind,
    /// Something in it is unread.
    pub unread: bool,
    /// How many unread messages mention this account.
    pub mentions: u32,
    /// Its channel is muted; a conversation never is.
    pub muted: bool,
}

/// What a favourite is, for its badge.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FavouriteKind {
    /// A text channel.
    Text,
    /// A voice channel.
    Voice,
    /// A link channel: it opens its address and holds nothing to be unread.
    Link,
    /// A conversation.
    Conversation,
}

/// A category of the place as the list shows it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FavouriteGroup {
    /// Its place among the place's categories.
    pub index: usize,
    /// Its name.
    pub name: String,
    /// It is folded.
    pub collapsed: bool,
    /// Its entries that are listed now.
    pub rows: Vec<FavouriteRow>,
}

/// The place as the list shows it: what is listed now, in the place's order.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct FavouriteList {
    /// The entries in no category.
    pub loose: Vec<FavouriteRow>,
    /// The categories, each with what is listed of its entries.
    pub groups: Vec<FavouriteGroup>,
}

impl Place {
    /// Whether this server offers the Favourites place, as its greeting said.
    pub fn offers_favourites(&self) -> bool {
        self.served.offers(wire::Feature::Favourites)
    }

    /// What this server says of the account's place: read, or why not.
    pub fn favourites(&self) -> &Loaded<Starred> {
        &self.favourites
    }

    /// Whether `target` is starred here.
    pub fn starred(&self, target: &Target) -> bool {
        self.favourites.ready().is_some_and(|held| held.kept.starred(target))
    }

    /// What the account may star here now: the place is read and the server offers it.
    pub fn may_star(&self) -> bool {
        self.offers_favourites() && self.favourites.ready().is_some()
    }

    /// The ask that reads the place, where the server offers it.
    pub(super) fn read_favourites(&self) -> Option<Ask> {
        self.offers_favourites().then(ops::get_favourites)
    }

    /// The place as the list shows it: an entry the server no longer lists, or one the account cannot reach, is left
    /// out, and everything waits while what names the entries is read. Nothing where the server offers none.
    pub fn favourite_list(&self, now: Option<i64>) -> Loaded<FavouriteList> {
        if !self.offers_favourites() {
            return Loaded::Ready(FavouriteList::default());
        }
        let held = match &self.favourites {
            Loaded::Ready(held) => held,
            Loaded::Loading => return Loaded::Loading,
            Loaded::Failed(why) => return Loaded::Failed(why.clone()),
        };
        let channels = match self.lobby() {
            Some(Lobby::Ready(listed)) => Some(listed),
            Some(_) | None => None,
        };
        let conversations = match self.conversation_rows() {
            Loaded::Ready(rows) => Some(rows),
            Loaded::Loading | Loaded::Failed(_) => None,
        };
        let conversations_served = self.served.on(proto::rules::Switch::Conversations);
        let row = |entry: &Favourite| -> Option<FavouriteRow> {
            let (own, kind, standing) = match &entry.target {
                Target::Channel(id) => {
                    let listed = channels?;
                    let standing = listed.standings.get(id).map(|held| (held.unread, held.mentions));
                    match listed.find(id)? {
                        ListEntry::Text(channel) => (Some(channel.name.clone()), FavouriteKind::Text, standing),
                        ListEntry::Voice(channel) => (Some(channel.name.clone()), FavouriteKind::Voice, standing),
                        ListEntry::Link(channel) => (Some(channel.name.clone()), FavouriteKind::Link, None),
                        ListEntry::Category(_) => return None,
                    }
                }
                Target::Conversation(id) => {
                    if !conversations_served {
                        return None;
                    }
                    let row = conversations.as_ref()?.iter().find(|row| row.conversation.id == *id)?;
                    (row.name.clone(), FavouriteKind::Conversation, Some((row.standing.unread, row.standing.mentions)))
                }
            };
            let muted = match (&entry.target, now) {
                (Target::Channel(id), Some(now)) => self.channel_muted(id, now),
                (Target::Channel(_) | Target::Conversation(_), _) => false,
            };
            if muted && held.kept.hide_muted {
                return None;
            }
            let nicknamed = entry.nickname.is_some();
            let (unread, mentions) = standing.unwrap_or_default();
            Some(FavouriteRow {
                target: entry.target.clone(),
                name: entry.nickname.clone().or(own),
                nicknamed,
                kind,
                unread: unread > 0,
                mentions,
                muted,
            })
        };
        let listed = |entries: &[Favourite]| entries.iter().filter_map(row).collect::<Vec<_>>();
        if channels.is_none() {
            return Loaded::Loading;
        }
        Loaded::Ready(FavouriteList {
            loose: listed(&held.kept.loose),
            groups: held
                .kept
                .categories
                .iter()
                .enumerate()
                .map(|(index, folder)| FavouriteGroup {
                    index,
                    name: folder.name.clone(),
                    collapsed: folder.collapsed,
                    rows: listed(&folder.entries),
                })
                .collect(),
        })
    }

    /// The account's place: read, told, or changed by the person.
    pub(super) fn on_favourites(&mut self, message: FavouritesMessage) -> Vec<Ask> {
        match message {
            FavouritesMessage::Read(read) => {
                let retry = self.setting.retry.take();
                self.favourites = read.into();
                match (retry, self.favourites.ready()) {
                    (Some(edit), Some(_)) => self.make(edit),
                    (_, _) => Vec::new(),
                }
            }
            FavouritesMessage::Changed(held) => {
                self.favourites = Loaded::Ready(held);
                Vec::new()
            }
            FavouritesMessage::Set(answer) => {
                let Some(inflight) = self.setting.inflight.take() else { return Vec::new() };
                match answer {
                    Ok(held) => {
                        self.favourites = Loaded::Ready(held);
                        match self.setting.queue.pop_front() {
                            Some(next) => self.make(next),
                            None => Vec::new(),
                        }
                    }
                    Err(LinkError::Refused(proto::chatkord_v1::ErrorCode::ListChanged)) => {
                        // Another device changed the place first: read it again, merge this change over it, once.
                        self.setting.retry = Some(inflight);
                        vec![ops::get_favourites()]
                    }
                    Err(_) => {
                        // Put back by reading what the server keeps; what was queued behind it goes with it.
                        self.setting.queue.clear();
                        vec![ops::get_favourites()]
                    }
                }
            }
            FavouritesMessage::Do(edit) => {
                if self.setting.inflight.is_some() || self.setting.retry.is_some() {
                    self.setting.queue.push_back(edit);
                    return Vec::new();
                }
                self.make(edit)
            }
        }
    }

    /// `target` in Home's seat, in place of what was there, which leaves with its scroll; nothing while it is not
    /// listed. What asks first is returned.
    pub(crate) fn seat_favourite(&mut self, target: &Target) -> Vec<Ask> {
        let channel = match target {
            Target::Conversation(id) => return self.seat_home(id),
            Target::Channel(id) => id,
        };
        let zone = self.zone.clone();
        let Status::Signed(signed) = &mut self.status else { return Vec::new() };
        let owner = Owner::Channel(channel.clone());
        if signed.home.as_ref().is_some_and(|open| open.owner == owner) {
            return Vec::new();
        }
        let Some((open, first)) = crate::discussion::reading(signed, &self.held, channel, zone) else {
            return Vec::new();
        };
        if let Some(left) = signed.home.replace(open) {
            leave(&mut self.held, left);
        }
        self.reset_home_search();
        vec![first]
    }

    /// `edit` made over the place held, shown at once and set whole.
    fn make(&mut self, edit: Edit) -> Vec<Ask> {
        let Some(held) = self.favourites.ready_mut() else { return Vec::new() };
        match edit.apply(&mut held.kept) {
            Ok(true) => {
                let (place, version) = (held.kept.wire(), held.version);
                self.setting.inflight = Some(edit);
                vec![ops::set_favourites(place, version)]
            }
            Ok(false) | Err(_) => match self.setting.queue.pop_front() {
                Some(next) => self.make(next),
                None => Vec::new(),
            },
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::harness::{self, Clock, tell};
    use std::time::Instant;

    fn general() -> Target {
        Target::Channel(harness::channel_id("general"))
    }

    fn lounge() -> Target {
        Target::Channel(harness::channel_id("lounge"))
    }

    fn kept(loose: &[Target]) -> Kept {
        Kept {
            loose: loose.iter().map(|target| Favourite { target: target.clone(), nickname: None }).collect(),
            ..Kept::default()
        }
    }

    #[test]
    fn a_star_goes_last_among_the_loose_ones_and_twice_is_once() {
        let mut place = kept(&[general()]);
        assert_eq!(Edit::Star(lounge()).apply(&mut place), Ok(true));
        assert_eq!(place.entries().map(|entry| entry.target.clone()).collect::<Vec<_>>(), [general(), lounge()]);
        assert_eq!(Edit::Star(lounge()).apply(&mut place), Ok(false));
        assert_eq!(Edit::Unstar(general()).apply(&mut place), Ok(true));
        assert_eq!(Edit::Unstar(general()).apply(&mut place), Err(Refused::NotStarred));
    }

    #[test]
    fn a_place_holds_at_most_its_count_of_entries_and_categories() {
        let mut full = kept(&[]);
        full.categories.push(Folder { name: "c".into(), collapsed: false, entries: Vec::new() });
        for number in 0..MAX_FAVOURITE_ENTRIES {
            full.loose.push(Favourite {
                target: Target::Channel(ChannelId::parse(&format!("c{number}")).expect("an id")),
                nickname: None,
            });
        }
        assert_eq!(Edit::Star(general()).apply(&mut full), Err(Refused::Full));
        let mut many = kept(&[]);
        for number in 0..MAX_FAVOURITE_CATEGORIES {
            assert_eq!(Edit::CreateCategory(format!("c{number}")).apply(&mut many), Ok(true));
        }
        assert_eq!(Edit::CreateCategory("one more".into()).apply(&mut many), Err(Refused::TooManyCategories));
        assert_eq!(Edit::CreateCategory("   ".into()).apply(&mut kept(&[])), Err(Refused::Name));
        let long = "n".repeat(MAX_NAME_CHARS + 1);
        assert_eq!(Edit::CreateCategory(long).apply(&mut kept(&[])), Err(Refused::Name));
    }

    #[test]
    fn a_category_deleted_hands_its_entries_back_loose_and_a_move_goes_to_the_end() {
        let mut place = kept(&[general()]);
        Edit::CreateCategory("Games".into()).apply(&mut place).expect("made");
        assert_eq!(Edit::Move { target: general(), category: Some(0) }.apply(&mut place), Ok(true));
        assert!(place.loose.is_empty() && place.categories[0].entries.len() == 1);
        assert_eq!(Edit::Move { target: general(), category: Some(3) }.apply(&mut place), Err(Refused::NoCategory));
        assert_eq!(Edit::DeleteCategory(0).apply(&mut place), Ok(true));
        assert_eq!(place.loose.len(), 1, "back among the loose ones");
        assert_eq!(Edit::Nickname { target: general(), nickname: Some("  gen ".into()) }.apply(&mut place), Ok(true));
        assert_eq!(place.loose[0].nickname.as_deref(), Some("gen"));
        assert_eq!(Edit::Nickname { target: general(), nickname: Some(String::new()) }.apply(&mut place), Ok(true));
        assert_eq!(place.loose[0].nickname, None, "an empty one clears it");
    }

    #[test]
    fn a_move_by_name_makes_the_category_when_this_server_has_none_and_hide_muted_is_one_flag() {
        let mut place = kept(&[general(), lounge()]);
        assert_eq!(Edit::MoveIn { target: general(), category: Some("Games".into()) }.apply(&mut place), Ok(true));
        assert_eq!(place.categories.len(), 1, "made last, holding it");
        assert_eq!(Edit::MoveIn { target: lounge(), category: Some("Games".into()) }.apply(&mut place), Ok(true));
        assert_eq!(place.categories[0].entries.len(), 2, "the next goes to the end of the same one");
        assert_eq!(Edit::MoveIn { target: lounge(), category: None }.apply(&mut place), Ok(true));
        assert_eq!(place.loose.len(), 1);
        assert_eq!(Edit::MoveIn { target: lounge(), category: Some(" ".into()) }.apply(&mut place), Err(Refused::Name));
        assert_eq!(Edit::HideMuted(true).apply(&mut place), Ok(true));
        assert_eq!(Edit::HideMuted(true).apply(&mut place), Ok(false));
        assert!(place.hide_muted);
    }

    #[test]
    fn an_entry_dropped_before_another_takes_its_list_and_a_category_moves_before_another() {
        let mut place = kept(&[general(), lounge()]);
        Edit::CreateCategory("Games".into()).apply(&mut place).expect("made");
        Edit::CreateCategory("Work".into()).apply(&mut place).expect("made");
        assert_eq!(Edit::Before { target: lounge(), before: general() }.apply(&mut place), Ok(true));
        assert_eq!(place.loose.iter().map(|entry| entry.target.clone()).collect::<Vec<_>>(), [lounge(), general()]);
        assert_eq!(Edit::Move { target: general(), category: Some(0) }.apply(&mut place), Ok(true));
        assert_eq!(Edit::Before { target: lounge(), before: general() }.apply(&mut place), Ok(true));
        assert!(place.loose.is_empty(), "it went into the other's category");
        assert_eq!(place.categories[0].entries[0].target, lounge());
        assert_eq!(Edit::Before { target: lounge(), before: lounge() }.apply(&mut place), Ok(false));
        assert_eq!(Edit::MoveCategory { index: 1, before: Some(0) }.apply(&mut place), Ok(true));
        assert_eq!(place.categories[0].name, "Work");
        assert_eq!(Edit::MoveCategory { index: 0, before: None }.apply(&mut place), Ok(true));
        assert_eq!(place.categories[1].name, "Work", "moved last");
        assert_eq!(Edit::MoveCategory { index: 1, before: None }.apply(&mut place), Ok(false));
        assert_eq!(Edit::MoveCategory { index: 5, before: None }.apply(&mut place), Err(Refused::NoCategory));
    }

    #[test]
    fn a_servers_category_starred_goes_into_a_category_of_its_name_and_its_star_is_taken_off_whole() {
        let mut place = kept(&[general()]);
        let both = vec![general(), lounge()];
        let star = Edit::StarMany { category: "Games".into(), targets: both.clone() };
        assert_eq!(star.apply(&mut place), Ok(true));
        assert_eq!(place.loose.len(), 1, "one starred already stays where it is");
        assert_eq!(place.categories[0].entries.len(), 1);
        assert_eq!(star.apply(&mut place), Ok(false), "twice is once");
        assert_eq!(Edit::UnstarMany(both.clone()).apply(&mut place), Ok(true));
        assert_eq!(place.entries().count(), 0);
        assert_eq!(Edit::UnstarMany(both).apply(&mut place), Ok(false));
        let blank = Edit::StarMany { category: " ".into(), targets: vec![general()] };
        assert_eq!(blank.apply(&mut place), Err(Refused::Name));
    }

    #[test]
    fn the_wire_place_is_read_whole_and_one_out_of_shape_is_passed_over() {
        let told = wire::FavouritePlace {
            entries: vec![
                wire::FavouriteEntry {
                    target: Some(wire::favourite_entry::Target::ChannelId("general".into())),
                    nickname: Some("g".into()),
                },
                wire::FavouriteEntry { target: None, nickname: None },
            ],
            categories: vec![wire::FavouriteCategory {
                name: "Games".into(),
                collapsed: true,
                entries: vec![wire::FavouriteEntry {
                    target: Some(wire::favourite_entry::Target::ConversationId("dm".into())),
                    nickname: None,
                }],
            }],
            hide_muted: true,
            muted: false,
        };
        let read = Kept::read(&told);
        assert_eq!(read.loose.len(), 1, "the one with no target is passed over");
        assert!(read.categories[0].collapsed && read.hide_muted);
        assert_eq!(Kept::read(&read.wire()), read, "what is read is what is set");
    }

    fn offering() -> (crate::Window, PlaceId, Clock) {
        let clock = Clock(Instant::now());
        let (mut window, id) = harness::chatting(&clock);
        crate::harness::offering(&mut window, &clock, id, &[wire::Feature::Favourites]);
        (window, id, clock)
    }

    fn sets(todo: &[crate::Ask]) -> Vec<(u64, usize)> {
        todo.iter()
            .filter_map(|ask| match ask {
                crate::Ask::At(_, ask) => match ask.op() {
                    Some(crate::harness::Body::SetFavourites(set)) => {
                        Some((set.version, set.place.as_ref().map_or(0, |place| place.entries.len())))
                    }
                    _ => None,
                },
                _ => None,
            })
            .collect()
    }

    #[test]
    fn a_star_is_shown_at_once_and_set_whole_at_the_version_read() {
        let (mut window, id, clock) = offering();
        tell(&mut window, &clock, id, Message::Favourites(FavouritesMessage::Read(Ok(Starred::default()))));
        let todo = tell(&mut window, &clock, id, Message::Favourites(FavouritesMessage::Do(Edit::Star(general()))));
        assert_eq!(sets(&todo), [(0, 1)], "{todo:?}");
        let place = window.place(id).expect("the place");
        assert!(place.starred(&general()), "shown before the server answers");
        let kept = Starred { kept: kept(&[general()]), version: 1 };
        tell(&mut window, &clock, id, Message::Favourites(FavouritesMessage::Set(Ok(kept.clone()))));
        assert_eq!(window.place(id).and_then(|place| place.favourites().ready().cloned()), Some(kept));
    }

    #[test]
    fn a_set_refused_because_the_place_changed_reads_it_again_merges_and_asks_once_more() {
        let (mut window, id, clock) = offering();
        tell(&mut window, &clock, id, Message::Favourites(FavouritesMessage::Read(Ok(Starred::default()))));
        tell(&mut window, &clock, id, Message::Favourites(FavouritesMessage::Do(Edit::Star(general()))));
        let refused = Err(LinkError::Refused(proto::chatkord_v1::ErrorCode::ListChanged));
        let todo = tell(&mut window, &clock, id, Message::Favourites(FavouritesMessage::Set(refused)));
        assert!(
            matches!(&todo[..], [crate::Ask::At(_, ask)] if matches!(ask.op(), Some(crate::harness::Body::GetFavourites(_)))),
            "read again: {todo:?}"
        );
        let other = Starred { kept: kept(&[lounge()]), version: 4 };
        let todo = tell(&mut window, &clock, id, Message::Favourites(FavouritesMessage::Read(Ok(other))));
        assert_eq!(sets(&todo), [(4, 2)], "the other device's star kept, this one added, at the new version");
        let refused = Err(LinkError::Refused(proto::chatkord_v1::ErrorCode::ListChanged));
        let todo = tell(&mut window, &clock, id, Message::Favourites(FavouritesMessage::Set(refused)));
        assert_eq!(todo.len(), 1, "read again once more, not set blindly: {todo:?}");
    }

    #[test]
    fn a_server_that_does_not_offer_the_place_is_never_asked_for_it() {
        let clock = Clock(Instant::now());
        let (window, id) = harness::chatting(&clock);
        let place = window.place(id).expect("the place");
        assert!(!place.offers_favourites() && place.read_favourites().is_none());
        assert_eq!(place.favourite_list(None), Loaded::Ready(FavouriteList::default()));
    }
}
