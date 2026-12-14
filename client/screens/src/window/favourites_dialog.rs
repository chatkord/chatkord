//! The dialogs of the Favourites place: a favourite's nickname, a category made or renamed, and the channels of a
//! server added to the place or taken from it.

use super::*;
use crate::channels::{ChannelProblem, shape_problem};
use crate::place::{Edit, FavouriteKind, Target};
use proto::rules::{MAX_NAME_CHARS, text_shape};

/// What a name is typed for in the Favourites place.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum FavouriteNamed {
    /// A favourite's own name, which an empty one clears back to the channel's.
    Nickname {
        /// The server that keeps it.
        place: PlaceId,
        /// What was starred.
        target: Target,
        /// The name the row shows now, which the field starts with.
        shown: String,
    },
    /// A category, made on every server that offers the place.
    NewCategory,
    /// A category, renamed on every server that has one of its name.
    Category {
        /// The name it has.
        name: String,
    },
}

/// What a name dialog of the place does once confirmed, for the window to carry out.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum FavouriteDone {
    /// A nickname set, or cleared with none.
    Nickname(PlaceId, Target, Option<String>),
    /// A category made.
    Create(String),
    /// A category renamed.
    Rename {
        /// The name it had.
        from: String,
        /// The name it has now.
        to: String,
    },
}

/// A name being typed in the Favourites place.
#[derive(Debug)]
pub struct FavouriteNaming {
    target: FavouriteNamed,
    draft: String,
}

impl FavouriteNaming {
    fn new(target: FavouriteNamed) -> FavouriteNaming {
        let draft = match &target {
            FavouriteNamed::Nickname { shown, .. } => shown.clone(),
            FavouriteNamed::Category { name } => name.clone(),
            FavouriteNamed::NewCategory => String::new(),
        };
        FavouriteNaming { target, draft }
    }

    /// What the name is for.
    pub fn target(&self) -> &FavouriteNamed {
        &self.target
    }

    /// The dialog's title.
    pub fn title(&self) -> Phrase {
        match self.target {
            FavouriteNamed::Nickname { .. } => Phrase::ChangeNickname,
            FavouriteNamed::NewCategory => Phrase::CreateCategory,
            FavouriteNamed::Category { .. } => Phrase::RenameCategory,
        }
    }

    /// The field's name.
    pub fn label(&self) -> Phrase {
        match self.target {
            FavouriteNamed::Nickname { .. } => Phrase::Nickname,
            FavouriteNamed::NewCategory | FavouriteNamed::Category { .. } => Phrase::CategoryName,
        }
    }

    /// What the empty field shows.
    pub fn placeholder(&self) -> Sentence {
        match &self.target {
            FavouriteNamed::Nickname { .. } => Sentence::Phrase(Phrase::ChannelNicknamePlaceholder),
            FavouriteNamed::NewCategory => Sentence::Phrase(Phrase::CategoryExample),
            FavouriteNamed::Category { name } => Sentence::Said(name.clone()),
        }
    }

    /// The main button's words.
    pub fn action(&self) -> Phrase {
        match self.target {
            FavouriteNamed::NewCategory => Phrase::CreateCategory,
            FavouriteNamed::Nickname { .. } | FavouriteNamed::Category { .. } => Phrase::Save,
        }
    }

    /// The name as it is typed, untrimmed.
    pub fn name(&self) -> &str {
        &self.draft
    }

    /// What is wrong with the name as typed, said under the field.
    pub fn problem(&self) -> Option<ChannelProblem> {
        shape_problem(&self.draft)
    }

    /// Whether the main button does something now: a name in its bounds, or for a nickname none, which clears it.
    pub fn ready(&self) -> bool {
        let clears = matches!(self.target, FavouriteNamed::Nickname { .. }) && self.draft.trim().is_empty();
        clears || text_shape(&self.draft, MAX_NAME_CHARS).is_ok()
    }

    fn done(&self) -> Option<FavouriteDone> {
        if !self.ready() {
            return None;
        }
        let text = self.draft.trim().to_owned();
        Some(match &self.target {
            FavouriteNamed::Nickname { place, target, .. } => {
                FavouriteDone::Nickname(*place, target.clone(), Some(text).filter(|text| !text.is_empty()))
            }
            FavouriteNamed::NewCategory => FavouriteDone::Create(text),
            FavouriteNamed::Category { name } => FavouriteDone::Rename { from: name.clone(), to: text },
        })
    }
}

impl Confirming for FavouriteNaming {
    fn holds_outside(&self) -> bool {
        *self.draft != *FavouriteNaming::new(self.target.clone()).draft
    }

    fn said(&mut self, said: DialogMessage) -> Next {
        match said {
            DialogMessage::Named(typed) => {
                self.draft = typed;
                Next::Stays
            }
            DialogMessage::Confirm => self.done().map_or(Next::Stays, Next::Favourites),
            DialogMessage::Password(_)
            | DialogMessage::Reveal
            | DialogMessage::AlsoDelete
            | DialogMessage::Cancel
            | DialogMessage::Outside
            | DialogMessage::Invite(_)
            | DialogMessage::CopyTemporary
            | DialogMessage::SetUp(_)
            | DialogMessage::Making(_)
            | DialogMessage::Profile(_)
            | DialogMessage::Attachment(_)
            | DialogMessage::Colour(_)
            | DialogMessage::Remove => Next::Stays,
        }
    }
}

/// The dialog that adds channels to Favourites, or takes them away.
#[derive(Debug)]
pub struct AddingFavourites {
    category: Option<String>,
    query: String,
    server: Option<PlaceId>,
    choosing: bool,
}

/// What a person does in the Add favorite channels dialog.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum AddMessage {
    /// The search field's text.
    Query(String),
    /// The server field pressed: its list opens or shuts.
    Choosing,
    /// The server list closed by a press outside it or Escape.
    CloseChoosing,
    /// A server chosen.
    Server(PlaceId),
    /// "Hide muted channels" ticked or cleared.
    HideMuted,
    /// A channel's Add.
    Add(ChannelId),
    /// A channel's Remove.
    Remove(ChannelId),
}

/// A row of the Add favorite channels dialog's list.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum AddRow {
    /// A category of the chosen server, over its channels.
    Heading(String),
    /// A channel that may be starred.
    Channel {
        /// The channel.
        id: ChannelId,
        /// Its name.
        name: String,
        /// What kind of channel it is.
        kind: FavouriteKind,
        /// It is in Favourites now.
        starred: bool,
    },
}

/// The Add favorite channels dialog as drawn.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AddView {
    /// The servers that offer the place, by their name.
    pub servers: Vec<(PlaceId, String)>,
    /// The chosen one, as its field says it; none while no server offers the place.
    pub chosen: Option<usize>,
    /// The server list is open.
    pub choosing: bool,
    /// The search field's text.
    pub query: String,
    /// "Hide muted channels" is ticked.
    pub hide_muted: bool,
    /// The list: each category over its channels that the search and the muted filter leave.
    pub rows: Vec<AddRow>,
}

impl Window {
    /// The servers that keep a Favourites place now, in the rail's order.
    fn keeping_favourites(&self) -> Vec<&Place> {
        self.places.iter().filter(|place| place.favourites().ready().is_some()).collect()
    }

    /// The nickname dialog opened on a favourite of server `id`.
    pub(super) fn ask_nickname(&mut self, id: PlaceId, target: Target) -> Vec<Ask> {
        let view = self.merged_favourites();
        let shown = view
            .loose
            .iter()
            .chain(view.sections.iter().flat_map(|section| section.rows.iter()))
            .find(|item| item.place == id && item.target == target)
            .map(|item| item.name.clone());
        let Some(shown) = shown else { return Vec::new() };
        let naming = FavouriteNaming::new(FavouriteNamed::Nickname { place: id, target, shown });
        self.desk.dialog = Some(Open::Place(Dialog { place: id, asking: Asking::Favourite(naming), call: None }));
        Vec::new()
    }

    /// The category dialog opened: a new one's name, or the name of `name` renamed.
    pub(super) fn ask_category(&mut self, name: Option<String>) -> Vec<Ask> {
        let Some(first) = self.keeping_favourites().first().map(|place| place.id()) else { return Vec::new() };
        let target = match name {
            Some(name) => FavouriteNamed::Category { name },
            None => FavouriteNamed::NewCategory,
        };
        self.desk.dialog = Some(Open::Place(Dialog {
            place: first,
            asking: Asking::Favourite(FavouriteNaming::new(target)),
            call: None,
        }));
        Vec::new()
    }

    /// What a confirmed name dialog does: each server that keeps the place makes the change.
    pub(super) fn favourites_done(&mut self, done: FavouriteDone, at: Moment) -> Vec<Ask> {
        match done {
            FavouriteDone::Nickname(id, target, nickname) => {
                self.on_favourite_edit(id, Edit::Nickname { target, nickname }, at)
            }
            FavouriteDone::Create(name) => {
                let ids: Vec<PlaceId> = self.keeping_favourites().iter().map(|place| place.id()).collect();
                ids.into_iter()
                    .flat_map(|id| self.on_favourite_edit(id, Edit::CreateCategory(name.clone()), at))
                    .collect()
            }
            FavouriteDone::Rename { from, to } => {
                self.each_category(&from, |index| Edit::RenameCategory { index, name: to.clone() }, at)
            }
        }
    }

    /// The Add favorite channels dialog opened, on the first server that keeps the place; `category` is the one it
    /// adds to.
    pub(super) fn ask_add_favourites(&mut self, category: Option<String>) -> Vec<Ask> {
        let Some(first) = self.keeping_favourites().first().map(|place| place.id()) else { return Vec::new() };
        let adding = AddingFavourites { category, query: String::new(), server: Some(first), choosing: false };
        self.desk.dialog =
            Some(Open::Place(Dialog { place: first, asking: Asking::AddFavourites(adding), call: None }));
        Vec::new()
    }

    /// A category heading's plus pressed: the dialog opens on that category, if it is still listed.
    pub(super) fn on_favourites_add(&mut self, name: String) -> Vec<Ask> {
        self.desk.menu = None;
        let listed = self.favourites().is_some_and(|view| view.sections.iter().any(|section| section.name == name));
        if listed { self.ask_add_favourites(Some(name)) } else { Vec::new() }
    }

    /// Something done in the Add favorite channels dialog.
    pub(super) fn on_add_favourites(&mut self, said: AddMessage, at: Moment) -> Vec<Ask> {
        let Some(Dialog { asking: Asking::AddFavourites(adding), .. }) = self.desk.place_dialog_mut() else {
            return Vec::new();
        };
        let (server, category) = (adding.server, adding.category.clone());
        match said {
            AddMessage::Query(text) => adding.query = text,
            AddMessage::Choosing => adding.choosing = !adding.choosing,
            AddMessage::CloseChoosing => adding.choosing = false,
            AddMessage::Server(id) => {
                adding.server = Some(id);
                adding.choosing = false;
            }
            AddMessage::HideMuted => {
                let hide = !self.hide_muted();
                let ids: Vec<PlaceId> = self.keeping_favourites().iter().map(|place| place.id()).collect();
                return ids.into_iter().flat_map(|id| self.on_favourite_edit(id, Edit::HideMuted(hide), at)).collect();
            }
            AddMessage::Add(channel) => {
                let Some(id) = server else { return Vec::new() };
                let target = Target::Channel(channel);
                let mut todo = self.on_favourite_edit(id, Edit::Star(target.clone()), at);
                if category.is_some() {
                    todo.extend(self.on_favourite_edit(id, Edit::MoveIn { target, category }, at));
                }
                return todo;
            }
            AddMessage::Remove(channel) => {
                let Some(id) = server else { return Vec::new() };
                return self.on_favourite_edit(id, Edit::Unstar(Target::Channel(channel)), at);
            }
        }
        Vec::new()
    }

    /// The Add favorite channels dialog, as drawn; none while another or none is open.
    pub fn add_favourites_dialog(&self) -> Option<AddView> {
        let Some(Dialog { asking: Asking::AddFavourites(adding), .. }) = self.desk.place_dialog() else {
            return None;
        };
        let keeping = self.keeping_favourites();
        let servers: Vec<(PlaceId, String)> =
            keeping.iter().map(|place| (place.id(), place.server().shown().to_owned())).collect();
        let chosen = adding.server.and_then(|id| servers.iter().position(|(held, _)| *held == id));
        let query = adding.query.trim().to_lowercase();
        let hide_muted = self.hide_muted();
        let mut rows: Vec<AddRow> = Vec::new();
        let listed = chosen.and_then(|at| keeping.get(at)).and_then(|place| match place.lobby() {
            Some(Lobby::Ready(listed)) => Some((*place, listed)),
            Some(Lobby::Loading | Lobby::Failed(_)) | None => None,
        });
        if let Some((place, listed)) = listed {
            let mut heading: Option<String> = None;
            for entry in listed.in_order() {
                let (id, name, kind) = match entry {
                    place::ListEntry::Category(category) => {
                        heading = Some(category.name.clone());
                        continue;
                    }
                    place::ListEntry::Text(channel) => (&channel.id, &channel.name, FavouriteKind::Text),
                    place::ListEntry::Voice(channel) => (&channel.id, &channel.name, FavouriteKind::Voice),
                    place::ListEntry::Link(channel) => (&channel.id, &channel.name, FavouriteKind::Link),
                };
                let muted = self.times.wall.is_some_and(|now| place.channel_muted(id, now));
                if (hide_muted && muted) || !name.to_lowercase().contains(&query) {
                    continue;
                }
                if let Some(heading) = heading.take() {
                    rows.push(AddRow::Heading(heading));
                }
                rows.push(AddRow::Channel {
                    id: id.clone(),
                    name: name.clone(),
                    kind,
                    starred: place.starred(&Target::Channel(id.clone())),
                });
            }
        }
        Some(AddView { servers, chosen, choosing: adding.choosing, query: adding.query.clone(), hide_muted, rows })
    }
}

#[cfg(test)]
mod tests {
    use super::super::favourites::tests::{channel, offering, place_of, read, settle};
    use super::*;
    use crate::harness::Clock;
    use std::time::Instant;

    fn open(window: &mut Window, clock: &Clock, owls: PlaceId, books: PlaceId) {
        read(window, clock, owls, place_of(&["general"], &[("Games", &[])]));
        read(window, clock, books, place_of(&[], &[("Games", &[])]));
        window.update(Message::Favourites, clock.at());
    }

    fn type_and_confirm(window: &mut Window, clock: &Clock, text: &str) {
        window.update(Message::Dialog(DialogMessage::Named(text.into())), clock.at());
        window.update(Message::Dialog(DialogMessage::Confirm), clock.at());
        settle(window, clock);
    }

    #[test]
    fn the_nickname_dialog_starts_at_the_name_shown_sets_a_nickname_and_an_empty_one_clears_it() {
        let clock = Clock(Instant::now());
        let (mut window, owls, books) = offering(&clock);
        open(&mut window, &clock, owls, books);
        let on = FavouriteOn::Row(owls, channel("general"));
        window.update(Message::FavouritesMenu(on.clone()), clock.at());
        window.update(Message::FavouritesPick(FavouritePick::ChangeNickname), clock.at());
        let Some(Asking::Favourite(naming)) = window.dialog().map(Dialog::asking) else { panic!("asked") };
        assert_eq!((naming.title(), naming.name()), (Phrase::ChangeNickname, "general"));
        type_and_confirm(&mut window, &clock, "  Chat  ");
        assert!(window.dialog().is_none());
        assert_eq!(window.favourites().map(|view| view.loose[0].name.clone()).as_deref(), Some("Chat"));
        window.update(Message::FavouritesMenu(on), clock.at());
        window.update(Message::FavouritesPick(FavouritePick::ChangeNickname), clock.at());
        type_and_confirm(&mut window, &clock, "");
        assert_eq!(window.favourites().map(|view| view.loose[0].name.clone()).as_deref(), Some("general"));
        window.update(Message::FavouritesMenu(FavouriteOn::Row(owls, channel("general"))), clock.at());
        window.update(Message::FavouritesPick(FavouritePick::ChangeNickname), clock.at());
        type_and_confirm(&mut window, &clock, &"n".repeat(MAX_NAME_CHARS + 1));
        assert!(window.dialog().is_some(), "a name too long is refused where it is typed");
    }

    #[test]
    fn a_category_is_made_on_every_server_that_keeps_the_place_and_renamed_on_each_that_has_it() {
        let clock = Clock(Instant::now());
        let (mut window, owls, books) = offering(&clock);
        open(&mut window, &clock, owls, books);
        window.update(Message::FavouritesMenu(FavouriteOn::List), clock.at());
        window.update(Message::FavouritesPick(FavouritePick::CreateCategory), clock.at());
        let Some(Asking::Favourite(naming)) = window.dialog().map(Dialog::asking) else { panic!("asked") };
        assert_eq!(
            (naming.title(), naming.label(), naming.action()),
            (Phrase::CreateCategory, Phrase::CategoryName, Phrase::CreateCategory)
        );
        type_and_confirm(&mut window, &clock, "");
        assert!(window.dialog().is_some(), "it needs a name");
        type_and_confirm(&mut window, &clock, "Projects");
        assert!(window.dialog().is_none());
        let names = |window: &Window| {
            window.favourites().map(|view| view.sections.into_iter().map(|s| s.name).collect::<Vec<_>>())
        };
        assert_eq!(names(&window), Some(vec!["Games".to_owned(), "Projects".to_owned()]), "added last, once");
        assert_eq!(
            window.place(books).and_then(|p| p.favourites().ready().map(|held| held.kept.categories.len())),
            Some(2)
        );
        window.update(Message::FavouritesMenu(FavouriteOn::Category("Games".into())), clock.at());
        window.update(Message::FavouritesPick(FavouritePick::RenameCategory), clock.at());
        let Some(Asking::Favourite(naming)) = window.dialog().map(Dialog::asking) else { panic!("asked") };
        assert_eq!((naming.title(), naming.name()), (Phrase::RenameCategory, "Games"));
        type_and_confirm(&mut window, &clock, "Play");
        assert_eq!(names(&window), Some(vec!["Play".to_owned(), "Projects".to_owned()]));
    }

    #[test]
    fn the_add_dialog_lists_a_servers_channels_under_its_categories_and_adds_to_the_one_it_came_from() {
        let clock = Clock(Instant::now());
        let (mut window, owls, books) = offering(&clock);
        open(&mut window, &clock, owls, books);
        window.update(Message::FavouritesMenu(FavouriteOn::Category("Games".into())), clock.at());
        window.update(Message::FavouritesPick(FavouritePick::AddChannel), clock.at());
        let view = window.add_favourites_dialog().expect("open");
        assert_eq!(view.servers.iter().map(|(_, name)| name.as_str()).collect::<Vec<_>>(), ["Night Owls", "Book club"]);
        assert_eq!(view.chosen, Some(0), "the first server is chosen");
        let general = crate::harness::channel_id("general");
        let lounge = crate::harness::channel_id("lounge");
        assert!(matches!(&view.rows[..], [
            AddRow::Heading(chat),
            AddRow::Channel { id: first, starred: true, kind: FavouriteKind::Text, .. },
            AddRow::Channel { id: second, starred: false, kind: FavouriteKind::Voice, .. },
        ] if chat == "Chat" && *first == general && *second == lounge));
        window.update(Message::AddFavourites(AddMessage::Query("LOU".into())), clock.at());
        assert_eq!(window.add_favourites_dialog().map(|view| view.rows.len()), Some(2), "the heading and Lounge");
        window.update(Message::AddFavourites(AddMessage::Add(lounge.clone())), clock.at());
        settle(&mut window, &clock);
        settle(&mut window, &clock);
        let kept = window.place(owls).and_then(|p| p.favourites().ready().map(|held| held.kept.clone())).expect("kept");
        assert_eq!(kept.categories[0].entries.len(), 1, "added to Games, the category it came from");
        window.update(Message::AddFavourites(AddMessage::Remove(general)), clock.at());
        settle(&mut window, &clock);
        assert!(window.favourites().is_some_and(|view| view.loose.is_empty()));
        window.update(Message::AddFavourites(AddMessage::Choosing), clock.at());
        window.update(Message::AddFavourites(AddMessage::Server(books)), clock.at());
        let view = window.add_favourites_dialog().expect("open");
        assert!(!view.choosing && view.chosen == Some(1), "the other server's channels");
        window.update(Message::Dialog(DialogMessage::Cancel), clock.at());
        assert!(window.add_favourites_dialog().is_none());
    }

    #[test]
    fn the_add_dialog_leaves_out_muted_channels_while_they_are_hidden() {
        let clock = Clock(Instant::now());
        let (mut window, owls, books) = offering(&clock);
        open(&mut window, &clock, owls, books);
        window.update(Message::FavouritesMenu(FavouriteOn::Header), clock.at());
        window.update(Message::FavouritesPick(FavouritePick::AddChannel), clock.at());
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
                    crate::harness::channel_id("lounge"),
                    crate::MuteFor::ALL[0],
                )),
            ),
            clock.at(),
        );
        assert_eq!(window.add_favourites_dialog().map(|view| view.rows.len()), Some(3));
        window.update(Message::AddFavourites(AddMessage::HideMuted), clock.at());
        settle(&mut window, &clock);
        let view = window.add_favourites_dialog().expect("open");
        assert!(view.hide_muted && view.rows.len() == 2, "Lounge is left out: {:?}", view.rows);
    }
}
