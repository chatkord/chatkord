//! The rail's folders as the core decides them: the order the servers are listed in, each folder's tile and its servers
//! under it while it is open, the marks it sums from the servers that answer, and what a drag on the rail changes.

#[cfg(test)]
use super::rail::gap_after;
use super::rail::{FolderTile, RailKey, RailRow, RailSaid, RailTile, RailTip, looks};
use super::*;
use choices::{Arrangement, Edge, Folder, FolderId, Target};
use words::Sentence;

/// A tile of the rail picked up, by the row it is in.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RailDrag {
    /// The row dragged, by its place in the rail.
    pub from: usize,
    /// The row it is dropped on.
    pub onto: usize,
    /// Where on it.
    pub edge: Edge,
}

/// What a row of the rail is to a drag.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RailPart {
    /// A server's tile at the top.
    Top,
    /// A folder's tile or open head.
    Folder,
    /// A server's tile under its open folder's head; `last` where the folder ends.
    Inside {
        /// It is the folder's last.
        last: bool,
    },
    /// The add button, under which a tile goes last.
    Foot,
}

impl RailRow {
    /// What the row is to a drag; none for one that is neither picked up nor dropped on.
    pub fn part(&self) -> Option<RailPart> {
        match self {
            RailRow::Server(..) => Some(RailPart::Top),
            RailRow::Folder(_) => Some(RailPart::Folder),
            RailRow::Inside { leaving: true, .. } => None,
            RailRow::Inside { last, .. } => Some(RailPart::Inside { last: *last }),
            RailRow::Add => Some(RailPart::Foot),
            RailRow::Home(_) | RailRow::Favourites(_) | RailRow::Conversation(_) | RailRow::Divider => None,
        }
    }
}

/// What the row `from` of a rail whose rows are `parts` does dropped on the row `onto`, `at` the share of that row's
/// height from its top: on a tile at the top its top quarter is before it and the rest onto it; among a folder's
/// servers it lands before one, or after the last in its lower half; on the add button it goes after the last tile at
/// the top. A folder lands only before a tile at the top, or last. None where it cannot land, as on itself.
pub fn rail_drop(parts: &[Option<RailPart>], from: usize, onto: usize, at: f32) -> Option<RailDrag> {
    let dragged = (*parts.get(from)?)?;
    if from == onto || matches!(dragged, RailPart::Foot) {
        return None;
    }
    let folder = dragged == RailPart::Folder;
    let drag = match (*parts.get(onto)?)? {
        RailPart::Foot => {
            let last = parts.iter().rposition(|part| matches!(part, Some(RailPart::Top | RailPart::Folder)))?;
            RailDrag { from, onto: last, edge: Edge::After }
        }
        RailPart::Inside { .. } if folder => return None,
        RailPart::Inside { last } => {
            RailDrag { from, onto, edge: if last && at >= 0.5 { Edge::After } else { Edge::Before } }
        }
        RailPart::Top | RailPart::Folder => {
            RailDrag { from, onto, edge: if folder || at < 0.25 { Edge::Before } else { Edge::Onto } }
        }
    };
    (drag.onto != from).then_some(drag)
}

impl Window {
    /// The rail's order over the servers this device keeps now.
    pub fn arranged(&self) -> Arrangement {
        let known: Vec<terms::ServerUrl> = self.places.iter().map(|place| place.server().url.clone()).collect();
        self.voice.rail.over(&known)
    }

    /// The server at `url`, if this device keeps it.
    pub(super) fn place_of(&self, url: &terms::ServerUrl) -> Option<&Place> {
        self.places.iter().find(|place| place.server().url == *url)
    }

    /// A folder's tile, then its servers' under it while it is open.
    pub(super) fn folder_rows(&self, folder: &Folder, rows: &mut Vec<RailRow>, keys: &mut Vec<Option<RailKey>>) {
        let members: Vec<(&Place, RailTile)> = folder
            .servers()
            .iter()
            .filter_map(|url| self.place_of(url))
            .map(|place| (place, self.server_tile(place)))
            .collect();
        keys.push(Some(RailKey::Folder(folder.id)));
        rows.push(RailRow::Folder(self.folder_tile(folder, &members)));
        let leaving = !folder.open && self.desk.folding.iter().any(|(id, _)| *id == folder.id);
        if folder.open || leaving {
            let count = members.len();
            for (at, (place, tile)) in members.into_iter().enumerate() {
                keys.push(Some(RailKey::Server(place.id())));
                let last = at + 1 == count;
                rows.push(RailRow::Inside { place: place.id(), tile, last, colour: folder.colour, leaving });
            }
        }
    }

    /// What a folder is called: its own name, else its first three servers' names.
    pub(super) fn folder_name(&self, folder: &Folder) -> String {
        folder.name.clone().unwrap_or_else(|| self.folder_generated_name(folder))
    }

    /// The name a folder of no name of its own is called by: its first three servers' names.
    pub(super) fn folder_generated_name(&self, folder: &Folder) -> String {
        let first: Vec<String> = folder
            .servers()
            .iter()
            .filter_map(|url| self.place_of(url))
            .take(3)
            .map(|place| place.server().shown().to_owned())
            .collect();
        self.speech.words.said(&Sentence::FolderNames(first))
    }

    /// A folder's tile: the servers' mentions summed, an unread or chosen one among them its pill, the most their voice
    /// rooms hold its badge, and the ones that do not answer named on its tooltip and counting for nothing.
    fn folder_tile(&self, folder: &Folder, members: &[(&Place, RailTile)]) -> FolderTile {
        let tiles = || members.iter().map(|(_, tile)| tile);
        let chosen = tiles().any(|tile| tile.rest.pill == Pill::Chosen);
        let mentions: u32 = tiles().filter_map(|tile| tile.mention).map(|mentions| mentions.0).sum();
        let unread = tiles().any(|tile| tile.rest.pill == Pill::Unread || tile.mention.is_some());
        let call = tiles().filter_map(|tile| tile.call).max_by_key(|call| match call {
            CallBadge::Voice => 0,
            CallBadge::Video => 1,
            CallBadge::Share => 2,
        });
        let named = self.folder_name(folder);
        let unreached: Vec<String> = members
            .iter()
            .filter(|(_, tile)| tile.state == TileState::Unavailable)
            .map(|(place, _)| place.server().shown().to_owned())
            .collect();
        let unreached = (!unreached.is_empty()).then(|| self.speech.words.said(&Sentence::FolderUnreached(unreached)));
        let open = folder.open;
        let mention = (!open && mentions > 0).then_some(Mentions(mentions));
        let call = if open { None } else { call };
        let counted_unread = !open && unread;
        let mut said =
            vec![RailSaid::Folder(named.clone()), if open { RailSaid::Expanded } else { RailSaid::Collapsed }];
        if let Some(Mentions(count)) = mention {
            said.push(RailSaid::Mentions(count));
        }
        if counted_unread {
            said.push(RailSaid::Unread);
        }
        if call.is_some() {
            said.push(RailSaid::VoiceActivity);
        }
        let (rest, mut pointed) = looks(chosen && !open, false, counted_unread);
        if open {
            // An open folder's head raises no pill: its servers under it carry theirs.
            pointed.pill = Pill::None;
        }
        let tip_name = if open { self.speech.words.said(&Sentence::FolderCollapse(named.clone())) } else { named };
        FolderTile {
            id: folder.id,
            colour: folder.colour,
            open,
            chosen,
            minis: members.iter().take(4).map(|(place, _)| place.id()).collect(),
            tile: RailTile {
                rest,
                pointed,
                mention,
                call,
                state: TileState::Ready,
                said,
                tip: RailTip {
                    name: tip_name,
                    server: None,
                    muted: None,
                    counts: None,
                    unavailable: false,
                    unreached,
                    calls: Vec::new(),
                },
            },
        }
    }

    /// What dropping the row `drag.from` on the row `drag.onto` makes of the rail's order; none where it changes nothing
    /// or either is no server or folder.
    pub fn rail_dropped(&self, drag: RailDrag) -> Option<Arrangement> {
        let (rows, _) = self.rail_rows();
        let url_of = |row: &RailRow| match row {
            RailRow::Server(id, _) | RailRow::Inside { place: id, .. } => {
                self.places.iter().find(|place| place.id() == *id).map(|place| place.server().url.clone())
            }
            _ => None,
        };
        let target = |row: &RailRow| match row {
            RailRow::Folder(folder) => Some(Target::Folder(folder.id)),
            other => url_of(other).map(Target::Server),
        };
        let (dragged, onto) = (rows.get(drag.from)?, target(rows.get(drag.onto)?)?);
        let arranged = self.arranged();
        match dragged {
            RailRow::Folder(folder) => arranged.folder_dropped(folder.id, &onto, drag.edge),
            other => arranged.dropped(&url_of(other)?, &onto, drag.edge),
        }
    }

    /// What a tile picked up at row `from` does dropped on row `onto`, as [`rail_drop`] decides it; none where it
    /// would change nothing.
    pub fn rail_drag(&self, from: usize, onto: usize, at: f32) -> Option<RailDrag> {
        let parts: Vec<Option<RailPart>> = self.rail_rows().0.iter().map(RailRow::part).collect();
        rail_drop(&parts, from, onto, at).filter(|drag| self.rail_dropped(*drag).is_some())
    }

    /// A tile held over the rail: the mark of what its drop would do shows, until it is let go or leaves.
    pub(super) fn on_rail_over(&mut self, drag: Option<RailDrag>) -> Vec<Ask> {
        self.desk.rail_over = drag;
        Vec::new()
    }

    /// The rail's order as dropped: kept, and every tile where it now stands.
    pub(super) fn on_rail_dropped(&mut self, drag: RailDrag) -> Vec<Ask> {
        self.desk.rail_over = None;
        match self.rail_dropped(drag) {
            Some(order) => self.keep_arrangement(order),
            None => Vec::new(),
        }
    }

    /// A folder pressed: its servers are listed under it, or put away.
    pub(super) fn on_rail_folder(&mut self, id: FolderId) -> Vec<Ask> {
        match self.arranged().toggled(id) {
            Some(order) => self.keep_arrangement(order),
            None => Vec::new(),
        }
    }

    pub(super) fn keep_arrangement(&mut self, order: Arrangement) -> Vec<Ask> {
        self.voice.rail = order.clone();
        vec![Ask::Keep(Keep::Rail(order))]
    }
}

#[cfg(test)]
pub(super) mod tests {
    use super::*;
    use crate::harness::{Clock, books, id, owls, tell, two_signed_in};
    use std::time::Instant;

    const ROOM: Room = Room { width: 1280.0, height: 800.0 };

    fn server_row(window: &Window, place: PlaceId) -> usize {
        let (rows, _) = window.rail_rows();
        rows.iter()
            .position(|row| match row {
                RailRow::Server(held, _) | RailRow::Inside { place: held, .. } => *held == place,
                _ => false,
            })
            .expect("the server's row")
    }

    pub(in crate::window) fn folder_of(window: &Window) -> FolderTile {
        let rail = window.rail(ROOM);
        rail.rows
            .into_iter()
            .find_map(|row| match row {
                RailRow::Folder(folder) => Some(folder),
                _ => None,
            })
            .expect("a folder")
    }

    /// A window whose two servers sit in one closed folder, the drop that made it applied.
    pub(in crate::window) fn gathered(clock: &Clock) -> (Window, PlaceId, PlaceId) {
        let mut window = two_signed_in(clock);
        let (owls, books) = (id(&window, 0), id(&window, 1));
        let drag = RailDrag { from: server_row(&window, books), onto: server_row(&window, owls), edge: Edge::Onto };
        window.update(Message::RailDrop(drag), clock.at());
        (window, owls, books)
    }

    #[test]
    fn a_server_dropped_on_anothers_middle_is_a_folder_listed_closed_with_both_pictures() {
        let clock = Clock(Instant::now());
        let mut window = two_signed_in(&clock);
        let (owls, books) = (id(&window, 0), id(&window, 1));
        let drag = RailDrag { from: server_row(&window, books), onto: server_row(&window, owls), edge: Edge::Onto };
        let todo = window.update(Message::RailDrop(drag), clock.at());
        assert!(matches!(&todo[..], [Ask::Keep(Keep::Rail(order))] if order.entries().len() == 1), "{todo:?}");
        let folder = folder_of(&window);
        assert_eq!(folder.minis, vec![owls, books]);
        assert!(!folder.open);
        let (rows, _) = window.rail_rows();
        assert!(rows.iter().all(|row| !matches!(row, RailRow::Server(..))), "its servers are not at the top");
    }

    #[test]
    fn a_press_opens_a_folder_under_its_head_and_a_second_puts_them_away_each_kept() {
        let clock = Clock(Instant::now());
        let (mut window, owls, books) = gathered(&clock);
        let id = folder_of(&window).id;
        let todo = window.update(Message::RailFolder(id), clock.at());
        assert!(matches!(&todo[..], [Ask::Keep(Keep::Rail(order))] if order.folder_of(id).is_some_and(|f| f.open)));
        let (rows, keys) = window.rail_rows();
        let inside: Vec<(PlaceId, bool)> = rows
            .iter()
            .filter_map(|row| match row {
                RailRow::Inside { place, last, .. } => Some((*place, *last)),
                _ => None,
            })
            .collect();
        assert_eq!(inside, [(owls, false), (books, true)], "listed in order, the last ending the ground");
        assert_eq!(keys.len(), rows.len());
        assert!(folder_of(&window).tile.mention.is_none() && folder_of(&window).tile.call.is_none());
        assert_eq!(folder_of(&window).tile.pointed.pill, Pill::None, "an open head raises no pill under the pointer");
        assert_eq!(window.rail(ROOM).rows.len(), 6, "Home, the divider, the head, its two servers, the add button");
        let todo = window.update(Message::RailFolder(id), clock.at());
        let kept =
            |ask: &Ask| matches!(ask, Ask::Keep(Keep::Rail(order)) if order.folder_of(id).is_some_and(|f| !f.open));
        assert!(todo.iter().any(kept), "kept, and the window woken for the servers' closing: {todo:?}");
    }

    #[test]
    fn a_server_dragged_out_leaves_and_the_last_to_leave_takes_the_folder_with_it() {
        let clock = Clock(Instant::now());
        let (mut window, owls, books) = gathered(&clock);
        let id = folder_of(&window).id;
        window.update(Message::RailFolder(id), clock.at());
        let out = RailDrag { from: server_row(&window, owls), onto: folder_row_of(&window), edge: Edge::Before };
        window.update(Message::RailDrop(out), clock.at());
        assert_eq!(folder_of(&window).minis, vec![books], "it left, the folder stays with the other");
        let last = RailDrag { from: server_row(&window, books), onto: server_row(&window, owls), edge: Edge::Before };
        window.update(Message::RailDrop(last), clock.at());
        assert!(window.rail_rows().0.iter().all(|row| !matches!(row, RailRow::Folder(_) | RailRow::Inside { .. })));
        let (rows, _) = window.rail_rows();
        let order: Vec<PlaceId> = rows
            .iter()
            .filter_map(|row| match row {
                RailRow::Server(place, _) => Some(*place),
                _ => None,
            })
            .collect();
        assert_eq!(order, [books, owls], "reordered at the top");
    }

    #[test]
    fn a_server_joined_after_the_order_was_kept_is_listed_first_not_last() {
        let clock = Clock(Instant::now());
        let mut window = two_signed_in(&clock);
        let (owls, books) = (id(&window, 0), id(&window, 1));
        let kept = window.place(owls).expect("a server").server().url.clone();
        window.voice.rail = Arrangement::new([choices::Entry::Server(kept)]);
        let (rows, _) = window.rail_rows();
        let order: Vec<PlaceId> = rows
            .iter()
            .filter_map(|row| match row {
                RailRow::Server(place, _) => Some(*place),
                _ => None,
            })
            .collect();
        assert_eq!(order, [books, owls]);
    }

    #[test]
    fn a_drop_on_a_row_that_is_neither_a_server_nor_a_folder_changes_nothing() {
        let clock = Clock(Instant::now());
        let mut window = two_signed_in(&clock);
        let owls = id(&window, 0);
        let drag = RailDrag { from: server_row(&window, owls), onto: 0, edge: Edge::Onto };
        assert!(window.rail_dropped(drag).is_none(), "Home takes no drop");
        assert!(window.update(Message::RailDrop(drag), clock.at()).is_empty());
        assert_eq!(folder_row_count(&window), 0);
    }

    #[test]
    fn a_tiles_top_quarter_is_before_it_its_rest_onto_it_and_the_add_button_last() {
        let clock = Clock(Instant::now());
        let window = two_signed_in(&clock);
        let (owls, books) = (id(&window, 0), id(&window, 1));
        let (at_owls, at_books) = (server_row(&window, owls), server_row(&window, books));
        let add = window.rail_rows().0.len() - 1;
        let edge = |window: &Window, from, onto, at| window.rail_drag(from, onto, at).map(|drag| drag.edge);
        assert_eq!(edge(&window, at_books, at_owls, 0.1), Some(Edge::Before));
        assert_eq!(edge(&window, at_books, at_owls, 0.9), Some(Edge::Onto));
        assert_eq!(edge(&window, at_owls, add, 0.5), Some(Edge::After), "below the last, at the foot");
        assert_eq!(edge(&window, at_books, add, 0.5), None, "already last");
        assert_eq!(edge(&window, at_books, 0, 0.5), None, "Home takes no drop");
        let (mut window, owls, books) = gathered(&clock);
        let id = folder_of(&window).id;
        window.update(Message::RailFolder(id), clock.at());
        let (head, first, last) = (folder_row_of(&window), server_row(&window, owls), server_row(&window, books));
        assert_eq!(edge(&window, last, first, 0.9), Some(Edge::Before), "among its servers, before one");
        assert_eq!(edge(&window, first, last, 0.9), Some(Edge::After), "or after the last");
        assert_eq!(edge(&window, head, first, 0.5), None, "a folder never goes into one");
    }

    fn folder_row_of(window: &Window) -> usize {
        window.rail_rows().0.iter().position(|row| matches!(row, RailRow::Folder(_))).expect("a folder's row")
    }

    fn folder_row_count(window: &Window) -> usize {
        window.rail_rows().0.iter().filter(|row| matches!(row, RailRow::Folder(_))).count()
    }

    #[test]
    fn a_folders_marks_are_its_servers_summed_and_it_says_what_it_holds() {
        let clock = Clock(Instant::now());
        let (mut window, owls, books) = gathered(&clock);
        window.update(Message::Home, clock.at());
        let (a, b) = (window.place_of(&owls_url()).expect("owls"), window.place_of(&books_url()).expect("books"));
        let mut quiet = window.server_tile(a);
        let mut loud = window.server_tile(b);
        quiet.mention = Some(Mentions(3));
        loud.mention = Some(Mentions(2));
        loud.call = Some(CallBadge::Video);
        let folder = Folder::clone(window.arranged().folder_of(folder_of(&window).id).expect("kept"));
        let tile = window.folder_tile(&folder, &[(a, quiet), (b, loud)]);
        assert_eq!(tile.tile.mention, Some(Mentions(5)));
        assert_eq!(tile.tile.call, Some(CallBadge::Video));
        assert_eq!(tile.tile.rest.pill, Pill::Unread);
        let said = &tile.tile.said;
        assert_eq!(said[1], RailSaid::Collapsed);
        assert!(said.contains(&RailSaid::Mentions(5)) && said.contains(&RailSaid::Unread));
        assert!(matches!(&said[0], RailSaid::Folder(name) if name == "Night Owls and Book club"), "{said:?}");
        let _ = (owls, books);
    }

    #[test]
    fn a_server_that_does_not_answer_is_named_on_the_folder_and_the_others_still_count() {
        let mut clock = Clock(Instant::now());
        let (mut window, owls, books) = gathered(&clock);
        silent(&mut window, &mut clock, books);
        let folder = folder_of(&window);
        assert_eq!(folder.minis, vec![owls, books], "its picture stays");
        let unreached = folder.tile.tip.unreached.as_deref().expect("one line");
        assert!(unreached.contains("Book club") && !unreached.contains("Night Owls"), "{unreached}");
        assert_eq!(folder.tile.state, TileState::Ready);
        let kept = window.update(Message::RailFolder(folder.id), clock.at());
        assert!(!kept.is_empty());
        let (rows, _) = window.rail_rows();
        let down = rows.iter().find_map(|row| match row {
            RailRow::Inside { place, tile, .. } if *place == books => Some(tile.state),
            _ => None,
        });
        assert_eq!(down, Some(TileState::Unavailable), "inside, its tile shows its own lost state");
    }

    #[test]
    fn a_servers_row_inside_an_open_folder_stands_one_above_the_next_and_its_last_six() {
        let clock = Clock(Instant::now());
        let (mut window, ..) = gathered(&clock);
        let id = folder_of(&window).id;
        window.update(Message::RailFolder(id), clock.at());
        let (rows, _) = window.rail_rows();
        let gaps: Vec<f32> = rows.iter().filter(|row| matches!(row, RailRow::Inside { .. })).map(gap_after).collect();
        assert_eq!(gaps, [design::RAIL_FOLDER_GAP, design::RAIL_GAP]);
    }

    #[test]
    fn a_folder_put_away_keeps_its_servers_leaving_for_the_opening_time_and_reopened_keeps_them() {
        let mut clock = Clock(Instant::now());
        let (mut window, owls, books) = gathered(&clock);
        let id = folder_of(&window).id;
        let inside = |window: &Window| -> Vec<(PlaceId, bool)> {
            window
                .rail_rows()
                .0
                .iter()
                .filter_map(|row| match row {
                    RailRow::Inside { place, leaving, .. } => Some((*place, *leaving)),
                    _ => None,
                })
                .collect()
        };
        window.update(Message::RailFolder(id), clock.at());
        assert_eq!(inside(&window), [(owls, false), (books, false)]);
        window.update(Message::RailFolder(id), clock.at());
        assert_eq!(inside(&window), [(owls, true), (books, true)], "put away: they shrink out");
        assert!(window.rail_due().is_some(), "and the window wakes for the end");
        let rows = window.rail_rows().0;
        assert!(
            rows.iter().all(|row| row.part().is_none() || !matches!(row, RailRow::Inside { .. })),
            "none is dropped on"
        );
        clock.pass(design::RAIL_FOLDER_OPEN);
        window.update(Message::Tick, clock.at());
        assert_eq!(inside(&window), [], "gone once the closing is done");
        assert!(window.rail_due().is_none());
        window.update(Message::RailFolder(id), clock.at());
        window.update(Message::RailFolder(id), clock.at());
        window.update(Message::RailFolder(id), clock.at());
        assert_eq!(inside(&window), [(owls, false), (books, false)], "opened again: they stand");
    }

    #[test]
    fn a_tile_held_over_the_rail_has_its_mark_until_it_is_let_go_or_leaves() {
        let clock = Clock(Instant::now());
        let mut window = two_signed_in(&clock);
        let (owls, books) = (id(&window, 0), id(&window, 1));
        let drag = RailDrag { from: server_row(&window, books), onto: server_row(&window, owls), edge: Edge::Onto };
        assert_eq!(window.rail(ROOM).drop, None);
        window.update(Message::RailOver(Some(drag)), clock.at());
        assert_eq!(window.rail(ROOM).drop, Some(drag), "the mark shows where a drop would land");
        window.update(Message::RailOver(None), clock.at());
        assert_eq!(window.rail(ROOM).drop, None, "gone as it leaves");
        window.update(Message::RailOver(Some(drag)), clock.at());
        window.update(Message::RailDrop(drag), clock.at());
        assert_eq!(window.rail(ROOM).drop, None, "and as it is dropped");
    }

    /// `place`'s connection lost and its long try failed: it does not answer.
    fn silent(window: &mut Window, clock: &mut Clock, place: PlaceId) {
        use crate::place::SessionMessage;
        let lost = terms::Ended { silent: true, ..terms::Ended::default() };
        tell(window, clock, place, crate::place::Message::Session(SessionMessage::Disconnected(lost)));
        tell(window, clock, place, crate::place::Message::Session(SessionMessage::Reconnect(1)));
        clock.pass(design::CONNECTING_AFTER);
        window.update(Message::Tick, clock.at());
        tell(window, clock, place, crate::harness::flow(crate::sign_in::Report::Unreached(terms::LinkError::Timeout)));
    }

    fn owls_url() -> terms::ServerUrl {
        owls().url
    }

    fn books_url() -> terms::ServerUrl {
        books().url
    }
}
