//! Favourites: the starred channels and conversations of every server this device holds, merged into one place, and
//! the one open in Home's seat beside the list. Each server's part loads and fails on its own; nothing waits on a slow
//! one, and a server that cannot be reached is named in one line where its rows would be.

use super::*;
use crate::loaded::Loaded;
use crate::place::{Edit, FavouriteKind, FavouritesMessage, Target};
use words::{Phrase, Sentence};

/// What the Favourites place has to tell a server apart by: its rows' icon and its note.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FavouriteItem<'a> {
    /// The server it is at.
    pub place: PlaceId,
    /// That server's name.
    pub server: &'a str,
    /// What was starred.
    pub target: Target,
    /// Its name, as the row says it.
    pub name: String,
    /// Its kind.
    pub kind: FavouriteKind,
    /// Something in it is unread.
    pub unread: bool,
    /// How many unread messages mention this account.
    pub mentions: u32,
    /// Its channel is muted.
    pub muted: bool,
    /// The account may invite people to its channel: the row's Invite button shows.
    pub invite: bool,
}

/// A category of the merged place: the account's categories of one name on every server, as one.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FavouriteSection<'a> {
    /// Its name.
    pub name: String,
    /// Every server's of this name is folded.
    pub folded: bool,
    /// What is listed in it, each server's after the last's.
    pub rows: Vec<FavouriteItem<'a>>,
}

/// A server whose part of the place cannot be shown now: it cannot be reached, or its part could not be read.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FavouriteFailure<'a> {
    /// The server.
    pub place: PlaceId,
    /// Its name.
    pub server: &'a str,
}

/// The Favourites place as the pane draws it.
#[derive(Clone, Debug, PartialEq)]
pub struct FavouritesView<'a> {
    /// The entries in no category, each server's after the last's in the rail's order.
    pub loose: Vec<FavouriteItem<'a>>,
    /// The categories, in the order they are first met.
    pub sections: Vec<FavouriteSection<'a>>,
    /// Some server's part is still being read.
    pub loading: bool,
    /// The servers whose part cannot be shown now, each named in one line where its rows would be.
    pub failed: Vec<FavouriteFailure<'a>>,
    /// The favourite shown beside the list, if one is.
    pub open: Option<(PlaceId, Target)>,
    /// The window has the mobile shape: the header's menu is a sheet from its dots.
    pub mobile: bool,
    /// The long press that opens a row's or heading's menu, offered to touch only.
    pub long_press: Option<crate::viewport::LongPress>,
}

impl FavouritesView<'_> {
    /// Nothing is listed and nothing is being read: the welcome stands beside an empty list.
    pub fn empty(&self) -> bool {
        self.loose.is_empty() && self.sections.iter().all(|section| section.rows.is_empty()) && !self.loading
    }

    /// The list draws its loading skeleton: no favourite, no category (even one with no channel) and nothing being read.
    pub fn skeleton_shown(&self) -> bool {
        self.loose.is_empty() && self.sections.is_empty() && !self.loading
    }
}

/// Favourites' seat: the favourite open in it, and the last one, which the tile opens again.
#[derive(Clone, Debug, Default)]
pub(super) struct FavouritesSeat {
    /// The favourite shown while the place is; none while it shows its list alone.
    pub(super) open: Option<(PlaceId, Target)>,
    /// The favourite shown last, which survives a visit to a server.
    pub(super) last: Option<(PlaceId, Target)>,
}

impl Window {
    /// Whether the Favourites place is what the pane and the content show.
    pub fn favourites_shown(&self) -> bool {
        self.desk.showing == Some(Showing::Favourites)
    }

    /// Whether Home or Favourites shows: the pane holds a list of every server's, and the content its seat.
    pub fn seat_shown(&self) -> bool {
        self.home_shown() || self.favourites_shown()
    }

    /// Whether a server this device holds offered Favourites when it last greeted: the rail's star tile shows only
    /// then, and stays while that server cannot be reached.
    pub fn favourites_offered(&self) -> bool {
        self.places.iter().any(Place::offers_favourites)
    }

    /// Whether any server holds a starred favourite: the quick switcher offers the place only then.
    pub fn favourites_starred(&self) -> bool {
        self.places
            .iter()
            .any(|place| place.favourites().ready().is_some_and(|held| held.kept.entries().next().is_some()))
    }

    /// The Favourites place as it stands: the part of every server that offers it, merged.
    pub fn favourites(&self) -> Option<FavouritesView<'_>> {
        if !self.favourites_shown() {
            return None;
        }
        Some(self.merged_favourites())
    }

    pub(crate) fn merged_favourites(&self) -> FavouritesView<'_> {
        let former = self.speech.words.said(&Sentence::Phrase(Phrase::FormerMember));
        let mut view = FavouritesView {
            loose: Vec::new(),
            sections: Vec::new(),
            loading: false,
            failed: Vec::new(),
            open: self.desk.favourites.open.clone(),
            mobile: self.mobile(),
            long_press: self.long_press(),
        };
        for place in self.places.iter().filter(|place| place.offers_favourites()) {
            let list = match place.favourite_list(self.times.wall) {
                Loaded::Ready(list) if place.signed_in() => list,
                Loaded::Loading if place.signed_in() => {
                    view.loading = true;
                    continue;
                }
                Loaded::Ready(_) | Loaded::Loading | Loaded::Failed(_) => {
                    view.failed.push(FavouriteFailure { place: place.id(), server: place.server().shown() });
                    continue;
                }
            };
            let item = |row: crate::place::FavouriteRow| {
                let invite = match &row.target {
                    Target::Channel(id) => self
                        .list_buttons(place.id(), &place::ListKey::Channel(id.clone()))
                        .contains(&ListButton::Invite),
                    Target::Conversation(_) => false,
                };
                FavouriteItem {
                    place: place.id(),
                    server: place.server().shown(),
                    name: row.name.unwrap_or_else(|| former.clone()),
                    target: row.target,
                    kind: row.kind,
                    unread: row.unread,
                    mentions: row.mentions,
                    muted: row.muted,
                    invite,
                }
            };
            view.loose.extend(list.loose.into_iter().map(item));
            for group in list.groups {
                let rows = group.rows.into_iter().map(item);
                match view.sections.iter_mut().find(|section| section.name == group.name) {
                    Some(section) => {
                        section.folded &= group.collapsed;
                        section.rows.extend(rows);
                    }
                    None => view.sections.push(FavouriteSection {
                        name: group.name,
                        folded: group.collapsed,
                        rows: rows.collect(),
                    }),
                }
            }
        }
        view
    }

    /// The star tile pressed: the last favourite opens again if it is still listed, else the first listed; with none,
    /// or at the mobile shape, the list alone shows.
    pub(super) fn on_favourites(&mut self) -> Vec<Ask> {
        self.hardware.device = None;
        let mut todo = self.close_shown_pages();
        let mobile = self.layout.shape == crate::viewport::Shape::Mobile;
        self.show_favourites_list();
        if let (Some((place, target)), false) = (self.reachable_favourite(), mobile) {
            todo.extend(self.on_favourites_open(place, target));
        }
        todo
    }

    /// The favourite the star tile opens: the last one opened while it is listed, else the first listed.
    fn reachable_favourite(&self) -> Option<(PlaceId, Target)> {
        let listed = self.merged_favourites();
        let mut every = listed.loose.iter().chain(listed.sections.iter().flat_map(|section| section.rows.iter()));
        let first = every.clone().next().map(|item| (item.place, item.target.clone()));
        let last = self.desk.favourites.last.as_ref();
        let found = last.filter(|(place, target)| every.any(|item| item.place == *place && item.target == *target));
        found.cloned().or(first)
    }

    fn show_favourites_list(&mut self) {
        self.desk.showing = Some(Showing::Favourites);
        self.desk.favourites.open = None;
        self.layout.mobile = MobilePage::Content;
        for place in &mut self.places {
            place.leave_home();
        }
    }

    /// A row of the list pressed: its channel or conversation opens beside the list.
    pub(super) fn on_favourites_press(&mut self, place: PlaceId, target: Target, at: Moment) -> Vec<Ask> {
        // A link channel opens its address and selects nothing: the place beside the list stays as it was.
        if let Target::Channel(channel) = &target
            && self.place(place).and_then(|held| held.link_channel(channel)).is_some()
        {
            self.desk.menu = None;
            return self.open_link_channel(place, channel, at);
        }
        self.on_favourites_open(place, target)
    }

    /// A favourite opens beside the list.
    fn on_favourites_open(&mut self, place: PlaceId, target: Target) -> Vec<Ask> {
        self.desk.menu = None;
        self.desk.toast = None;
        self.hardware.device = None;
        self.layout.drawer = Drawer::Shut;
        self.layout.mobile = MobilePage::Content;
        self.desk.showing = Some(Showing::Favourites);
        self.desk.account = Some(place);
        for other in self.places.iter_mut().filter(|other| other.id() != place) {
            other.leave_home();
        }
        let seated = match self.places.iter_mut().find(|held| held.id() == place) {
            Some(held) => held.seat_favourite(&target).into_iter().map(|ask| Ask::At(place, ask)).collect(),
            None => Vec::new(),
        };
        self.desk.favourites.open = Some((place, target));
        self.desk.favourites.last = self.desk.favourites.open.clone();
        seated
    }

    /// A change to the place of server `id`, which that server keeps.
    pub(super) fn on_favourite_edit(&mut self, id: PlaceId, edit: Edit, at: Moment) -> Vec<Ask> {
        self.desk.menu = None;
        let leaves = match &edit {
            Edit::Unstar(target) => self.desk.favourites.open.take_if(|(open, held)| *open == id && held == target),
            _ => None,
        };
        let todo = self.at(id, place::Message::Favourites(FavouritesMessage::Do(edit)), at);
        if leaves.is_some() {
            if let Some(place) = self.places.iter_mut().find(|place| place.id() == id) {
                place.leave_home();
            }
            self.desk.favourites.last = None;
        }
        todo
    }

    /// A server's category starred, every channel of it into a Favourites category of its name, or all its stars taken
    /// off where every one is starred, and told in a toast.
    pub(super) fn on_star_category(&mut self, id: PlaceId, category: &terms::CategoryId, at: Moment) -> Vec<Ask> {
        let Some(place) = self.place(id) else { return Vec::new() };
        let Some(Lobby::Ready(listed)) = place.lobby() else { return Vec::new() };
        let Some(held) = listed.categories.iter().find(|held| held.id == *category) else { return Vec::new() };
        let targets: Vec<Target> = listed.in_category(category).into_iter().map(Target::Channel).collect();
        if targets.is_empty() {
            return Vec::new();
        }
        let starred = targets.iter().all(|target| place.starred(target));
        let (edit, said) = match starred {
            true => (Edit::UnstarMany(targets), Phrase::RemovedFromFavourites),
            false => (Edit::StarMany { category: held.name.clone(), targets }, Phrase::AddedToFavourites),
        };
        let mut todo = self.on_favourite_edit(id, edit, at);
        todo.extend(self.tell(id, Telling::plain(Sentence::Phrase(said))));
        todo
    }

    /// Star or unstar in a channel's or a conversation's menu: set, and told in a toast.
    pub(super) fn on_star(&mut self, id: PlaceId, target: Target, at: Moment) -> Vec<Ask> {
        let starred = self.place(id).is_some_and(|place| place.starred(&target));
        let (edit, said) = match starred {
            true => (Edit::Unstar(target), Phrase::RemovedFromFavourites),
            false => (Edit::Star(target), Phrase::AddedToFavourites),
        };
        let mut todo = self.on_favourite_edit(id, edit, at);
        todo.extend(self.tell(id, Telling::plain(Sentence::Phrase(said))));
        todo
    }

    /// A category's heading pressed: every server's category of this name folds, or opens.
    pub(super) fn on_favourites_fold(&mut self, name: &str, at: Moment) -> Vec<Ask> {
        let folded = self.merged_favourites().sections.iter().find(|section| section.name == name).map(|s| s.folded);
        let Some(folded) = folded else { return Vec::new() };
        self.each_category(name, |index| Edit::Fold { index, collapsed: !folded }, at)
    }

    /// A category deleted: every server's of this name goes, its entries staying loose.
    pub(super) fn on_favourites_delete_category(&mut self, name: &str, at: Moment) -> Vec<Ask> {
        self.each_category(name, Edit::DeleteCategory, at)
    }

    /// A change to every category named `name`, on each server that has one.
    pub(super) fn each_category(&mut self, name: &str, edit: impl Fn(usize) -> Edit, at: Moment) -> Vec<Ask> {
        self.desk.menu = None;
        let named: Vec<(PlaceId, usize)> = self
            .places
            .iter()
            .filter_map(|place| {
                let held = place.favourites().ready()?;
                Some((place.id(), held.kept.categories.iter().position(|folder| folder.name == name)?))
            })
            .collect();
        named
            .into_iter()
            .flat_map(|(id, index)| self.at(id, place::Message::Favourites(FavouritesMessage::Do(edit(index))), at))
            .collect()
    }
}

#[cfg(test)]
pub(in crate::window) mod tests {
    use super::*;
    use crate::harness::{Clock, channel_id, ended, id, tell, two_signed_in};
    use crate::place::{Favourite, Folder, Kept, Starred};
    use proto::chatkord_v1 as wire;
    use std::time::Instant;

    pub(in crate::window) fn channel(name: &str) -> Target {
        Target::Channel(channel_id(name))
    }

    pub(in crate::window) fn place_of(loose: &[&str], categories: &[(&str, &[&str])]) -> Starred {
        let entry = |name: &&str| Favourite { target: channel(name), nickname: None };
        Starred {
            kept: Kept {
                loose: loose.iter().map(entry).collect(),
                categories: categories
                    .iter()
                    .map(|(name, entries)| Folder {
                        name: (*name).to_owned(),
                        collapsed: false,
                        entries: entries.iter().map(entry).collect(),
                    })
                    .collect(),
                ..Kept::default()
            },
            version: 3,
        }
    }

    pub(in crate::window) fn offering(clock: &Clock) -> (Window, PlaceId, PlaceId) {
        let mut window = two_signed_in(clock);
        let (owls, books) = (id(&window, 0), id(&window, 1));
        for at in [owls, books] {
            crate::harness::offering(&mut window, clock, at, &[wire::Feature::Favourites]);
        }
        (window, owls, books)
    }

    /// Every server answers the set it has in flight with the place as it holds it.
    pub(in crate::window) fn settle(window: &mut Window, clock: &Clock) {
        for at in 0..window.places().len() {
            let id = id(window, at);
            let kept = window.place(id).and_then(|place| place.favourites().ready().cloned());
            if let Some(held) = kept {
                let answer = Starred { kept: held.kept, version: held.version + 1 };
                tell(window, clock, id, place::Message::Favourites(FavouritesMessage::Set(Ok(answer))));
            }
        }
    }

    pub(in crate::window) fn read(window: &mut Window, clock: &Clock, at: PlaceId, held: Starred) {
        tell(window, clock, at, place::Message::Favourites(FavouritesMessage::Read(Ok(held))));
    }

    #[test]
    fn every_servers_part_is_merged_and_one_that_fails_or_is_slow_holds_the_rest_up_not() {
        let clock = Clock(Instant::now());
        let (mut window, owls, books) = offering(&clock);
        window.update(Message::Favourites, clock.at());
        read(&mut window, &clock, owls, place_of(&["general"], &[("Games", &["lounge"])]));
        let view = window.favourites().expect("the place is shown");
        assert!(view.loading, "the other server is still being read");
        assert_eq!(
            view.loose.iter().map(|row| (row.server, row.name.as_str())).collect::<Vec<_>>(),
            [("Night Owls", "general")]
        );
        assert_eq!(view.sections.len(), 1, "what one server read is shown at once");
        tell(
            &mut window,
            &clock,
            books,
            place::Message::Favourites(FavouritesMessage::Read(Err(terms::LinkError::Connect))),
        );
        let view = window.favourites().expect("shown");
        assert!(!view.loading && view.loose.len() == 1);
        assert_eq!(view.failed.iter().map(|one| (one.place, one.server)).collect::<Vec<_>>(), [(books, "Book club")]);
    }

    #[test]
    fn a_server_that_cannot_be_reached_is_one_line_and_the_tile_stays() {
        let clock = Clock(Instant::now());
        let (mut window, owls, books) = offering(&clock);
        read(&mut window, &clock, owls, place_of(&["general"], &[]));
        read(&mut window, &clock, books, place_of(&["general"], &[]));
        window.update(Message::Favourites, clock.at());
        tell(&mut window, &clock, books, ended(proto::chatkord_v1::CloseReason::ServerStopping));
        let view = window.favourites().expect("shown");
        assert_eq!(view.loose.iter().map(|row| row.place).collect::<Vec<_>>(), [owls], "the rest unchanged");
        assert_eq!(view.failed.iter().map(|one| one.place).collect::<Vec<_>>(), [books]);
        tell(&mut window, &clock, owls, ended(proto::chatkord_v1::CloseReason::ServerStopping));
        assert!(window.favourites_offered(), "the tile does not leave with the connection");
    }

    #[test]
    fn categories_of_one_name_are_one_and_fold_together_across_servers() {
        let clock = Clock(Instant::now());
        let (mut window, owls, books) = offering(&clock);
        window.update(Message::Favourites, clock.at());
        read(&mut window, &clock, owls, place_of(&[], &[("Games", &["general"])]));
        read(&mut window, &clock, books, place_of(&[], &[("Games", &["lounge"]), ("Work", &[])]));
        let view = window.favourites().expect("shown");
        let sections: Vec<(&str, usize)> = view.sections.iter().map(|s| (s.name.as_str(), s.rows.len())).collect();
        assert_eq!(sections, [("Games", 2), ("Work", 0)], "one Games, each server's rows after the last's");
        let todo = window.update(Message::FavouritesFold("Games".into()), clock.at());
        let folds = todo
            .iter()
            .filter(|ask| matches!(ask, Ask::At(_, ask) if matches!(ask.op(), Some(crate::harness::Body::SetFavourites(set)) if set.place.as_ref().is_some_and(|place| place.categories[0].collapsed))))
            .count();
        assert_eq!(folds, 2, "each server keeps its own: {todo:?}");
        assert!(window.favourites().is_some_and(|view| view.sections[0].folded));
    }

    #[test]
    fn the_star_tile_shows_only_while_a_server_offers_the_place() {
        let clock = Clock(Instant::now());
        let mut window = two_signed_in(&clock);
        let kinds = |window: &Window| {
            window
                .rail(crate::frame::Room { width: 1280.0, height: 800.0 })
                .rows
                .iter()
                .filter(|row| matches!(row, crate::RailRow::Favourites(_)))
                .count()
        };
        assert_eq!(kinds(&window), 0);
        let owls = id(&window, 0);
        crate::harness::offering(&mut window, &clock, owls, &[wire::Feature::Favourites]);
        assert_eq!(kinds(&window), 1);
        window.update(Message::Favourites, clock.at());
        let crate::RailRow::Favourites(tile) =
            &window.rail(crate::frame::Room { width: 1280.0, height: 800.0 }).rows[1]
        else {
            panic!("under Home")
        };
        assert!(tile.said.contains(&crate::RailSaid::Selected) && tile.mention.is_none());
    }

    #[test]
    fn a_channels_menu_is_groups_star_then_copy_link_then_the_notifications() {
        let clock = Clock(Instant::now());
        let (mut window, owls, _) = offering(&clock);
        read(&mut window, &clock, owls, place_of(&[], &[]));
        window.update(Message::ListMenu(owls, place::ListKey::Channel(channel_id("general"))), clock.at());
        let menu = window.list_menu().expect("open");
        let shown: Vec<(ListPick, bool)> = menu.items.iter().map(|item| (item.pick, item.rule_before)).collect();
        let notify = (ListPick::Open(crate::ListSub::Notify), false);
        assert_eq!(
            shown,
            [(ListPick::Star, false), (ListPick::CopyLink, true), (ListPick::Open(crate::ListSub::Mute), true), notify]
        );
    }

    #[test]
    fn a_channels_sheet_at_the_mobile_shape_holds_the_star_too() {
        let clock = Clock(Instant::now());
        let (mut window, owls, _) = offering(&clock);
        read(&mut window, &clock, owls, place_of(&[], &[]));
        window.set_room(crate::frame::Room { width: 1280.0, height: 800.0 });
        window.set_input(crate::viewport::Input::Touch);
        assert!(window.mobile());
        window.update(Message::ListMenu(owls, place::ListKey::Channel(channel_id("general"))), clock.at());
        let menu = window.list_menu().expect("open");
        assert!(menu.items.iter().any(|item| item.pick == ListPick::Star && item.said == Phrase::AddToFavourites));
        window.update(
            Message::ListPick(owls, place::ListKey::Channel(channel_id("general")), ListPick::Star),
            clock.at(),
        );
        assert!(window.favourites_starred());
    }

    #[test]
    fn a_channels_menu_stars_it_and_a_star_taken_says_so() {
        let clock = Clock(Instant::now());
        let (mut window, owls, _) = offering(&clock);
        read(&mut window, &clock, owls, place_of(&[], &[]));
        let key = place::ListKey::Channel(channel_id("general"));
        window.update(Message::ListMenu(owls, key.clone()), clock.at());
        let menu = window.list_menu().expect("open");
        assert!(menu.items.iter().any(|item| item.pick == ListPick::Star && item.said == Phrase::AddToFavourites));
        let todo = window.update(Message::ListPick(owls, key.clone(), ListPick::Star), clock.at());
        assert!(
            todo.iter().any(|ask| matches!(ask, Ask::At(at, ask) if *at == owls && matches!(ask.op(), Some(crate::harness::Body::SetFavourites(set)) if set.version == 3))),
            "{todo:?}"
        );
        assert_eq!(window.toast().map(|toast| toast.said().in_english()).as_deref(), Some("Added to favorites"));
        window.update(Message::ListMenu(owls, key.clone()), clock.at());
        let menu = window.list_menu().expect("open");
        assert!(menu.items.iter().any(|item| item.pick == ListPick::Star && item.said == Phrase::RemoveFromFavourites));
    }

    #[test]
    fn a_servers_category_menu_stars_its_channels_and_takes_the_stars_off_whole() {
        let clock = Clock(Instant::now());
        let (mut window, owls, _) = offering(&clock);
        read(&mut window, &clock, owls, place_of(&["general"], &[]));
        let key = place::ListKey::Category(terms::CategoryId::parse("chat").expect("an id"));
        window.update(Message::ListMenu(owls, key.clone()), clock.at());
        let menu = window.list_menu().expect("open");
        assert!(menu.items.iter().any(|item| item.pick == ListPick::Star && item.said == Phrase::AddToFavourites));
        window.update(Message::ListPick(owls, key.clone(), ListPick::Star), clock.at());
        let held = window.place(owls).and_then(|place| place.favourites().ready().cloned()).expect("kept");
        assert_eq!(held.kept.categories.iter().map(|folder| folder.name.as_str()).collect::<Vec<_>>(), ["Chat"]);
        assert_eq!(held.kept.entries().count(), 2, "the loose star stays, the other follows into Chat");
        settle(&mut window, &clock);
        window.update(Message::ListMenu(owls, key.clone()), clock.at());
        let menu = window.list_menu().expect("open");
        assert!(menu.items.iter().any(|item| item.pick == ListPick::Star && item.said == Phrase::RemoveFromFavourites));
        window.update(Message::ListPick(owls, key, ListPick::Star), clock.at());
        let held = window.place(owls).and_then(|place| place.favourites().ready().cloned()).expect("kept");
        assert_eq!(held.kept.entries().count(), 0);
    }

    #[test]
    fn a_server_without_the_place_offers_no_star() {
        let clock = Clock(Instant::now());
        let mut window = two_signed_in(&clock);
        let owls = id(&window, 0);
        window.update(Message::ListMenu(owls, place::ListKey::Channel(channel_id("general"))), clock.at());
        let menu = window.list_menu().expect("open");
        assert!(menu.items.iter().all(|item| item.pick != ListPick::Star));
    }

    #[test]
    fn a_favourite_opens_in_the_seat_and_a_visit_to_a_server_leaves_it_to_open_again() {
        let clock = Clock(Instant::now());
        let (mut window, owls, books) = offering(&clock);
        read(&mut window, &clock, owls, place_of(&["general"], &[]));
        read(&mut window, &clock, books, place_of(&[], &[]));
        let todo = window.update(Message::FavouritesOpen(owls, channel("general")), clock.at());
        assert!(
            todo.iter().any(|ask| matches!(ask, Ask::At(at, _) if *at == owls)),
            "its first page is asked: {todo:?}"
        );
        assert!(window.places()[0].home_discussion().is_some(), "seated");
        assert_eq!(window.account().map(Place::id), Some(owls));
        window.update(Message::Rail(books), clock.at());
        assert!(window.places()[0].home_discussion().is_none(), "left with the visit");
        window.update(Message::Favourites, clock.at());
        assert_eq!(window.favourites().and_then(|view| view.open), Some((owls, channel("general"))), "opened again");
    }

    #[test]
    fn the_tile_opens_the_first_favourite_listed_and_with_none_the_welcome() {
        let clock = Clock(Instant::now());
        let (mut window, owls, books) = offering(&clock);
        read(&mut window, &clock, owls, place_of(&[], &[]));
        read(&mut window, &clock, books, place_of(&[], &[]));
        window.update(Message::Favourites, clock.at());
        let view = window.favourites().expect("shown");
        assert!(view.open.is_none() && view.empty(), "nothing to open: the welcome");
        read(&mut window, &clock, owls, place_of(&[], &[("Games", &["general"])]));
        window.update(Message::Favourites, clock.at());
        assert_eq!(window.favourites().and_then(|view| view.open), Some((owls, channel("general"))));
    }

    #[test]
    fn a_favourite_row_carries_what_is_unread_who_mentions_and_whether_its_channel_is_muted() {
        let clock = Clock(Instant::now());
        let (mut window, owls, books) = offering(&clock);
        read(&mut window, &clock, owls, place_of(&["general", "lounge"], &[]));
        read(&mut window, &clock, books, place_of(&[], &[]));
        let mut listed = match window.place(owls).and_then(crate::Place::lobby) {
            Some(crate::Lobby::Ready(listed)) => listed.clone(),
            _ => panic!("channels listed"),
        };
        let held = listed.standings.entry(channel_id("general")).or_default();
        held.unread = 3;
        held.mentions = 2;
        tell(&mut window, &clock, owls, place::Message::Lobby(place::LobbyMessage::Channels(Ok(Box::new(listed)))));
        window.update(Message::Favourites, clock.at());
        let view = window.favourites().expect("shown");
        let general = view.loose.iter().find(|row| row.name == "general").expect("listed");
        assert!(general.unread && general.mentions == 2 && !general.muted);
        let lounge = view.loose.iter().find(|row| row.name == "Lounge").expect("listed");
        assert!(!lounge.unread && lounge.mentions == 0);
    }

    #[test]
    fn the_quick_switcher_offers_the_place_only_while_something_is_starred_and_finds_it_by_its_short_names() {
        let clock = Clock(Instant::now());
        let (mut window, owls, books) = offering(&clock);
        read(&mut window, &clock, owls, place_of(&[], &[]));
        read(&mut window, &clock, books, place_of(&[], &[]));
        let found = |window: &mut Window, text: &str| {
            window.update(Message::Quick(crate::quick::QuickMessage::Open), clock.at());
            window.update(Message::Quick(crate::quick::QuickMessage::Type(text.to_owned())), clock.at());
            let titles: Vec<String> =
                window.quick().map(|view| view.rows().map(|row| row.title.clone()).collect()).unwrap_or_default();
            window.update(Message::Quick(crate::quick::QuickMessage::Close), clock.at());
            titles
        };
        assert!(!found(&mut window, "Favorites").contains(&"Favorites".to_owned()), "nothing is starred");
        read(&mut window, &clock, owls, place_of(&["general"], &[]));
        for text in ["Favorites", "Fav", "Starred"] {
            assert!(found(&mut window, text).contains(&"Favorites".to_owned()), "{text}");
        }
        window.update(Message::Quick(crate::quick::QuickMessage::Open), clock.at());
        window.update(Message::Quick(crate::quick::QuickMessage::Type("Fav".to_owned())), clock.at());
        let index =
            window.quick().and_then(|view| view.rows().position(|row| row.title == "Favorites")).expect("listed");
        window.update(Message::Quick(crate::quick::QuickMessage::Pick(index)), clock.at());
        assert!(window.favourites_shown());
    }

    #[test]
    fn a_category_with_no_channel_keeps_the_skeleton_off_while_the_welcome_stands() {
        let clock = Clock(Instant::now());
        let (mut window, owls, books) = offering(&clock);
        read(&mut window, &clock, owls, place_of(&[], &[("Games", &[])]));
        read(&mut window, &clock, books, place_of(&[], &[]));
        window.update(Message::Favourites, clock.at());
        let view = window.favourites().expect("shown");
        assert!(view.empty(), "the welcome stands");
        assert!(!view.skeleton_shown(), "a category is listed below: no skeleton");
    }

    #[test]
    fn a_favourite_whose_channel_is_gone_is_left_out_of_the_list() {
        let clock = Clock(Instant::now());
        let (mut window, owls, books) = offering(&clock);
        read(&mut window, &clock, owls, place_of(&["general", "vanished"], &[]));
        read(&mut window, &clock, books, place_of(&[], &[]));
        window.update(Message::Favourites, clock.at());
        let view = window.favourites().expect("shown");
        assert_eq!(view.loose.len(), 1, "the one the server no longer lists is skipped");
        assert!(!view.empty());
    }
}
