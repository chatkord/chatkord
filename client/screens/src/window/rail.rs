//! The rail as the core decides it: its rows in order, how each tile looks at rest and under the pointer, what it counts,
//! what its tooltip and its screen reader say, and where the rail is to scroll. The front end draws these and decides
//! none of them.

use super::new_pill::{self, Placed, Reach, Seen};
use super::*;
use crate::place::{Headcount, Lobby, Status};
use choices::{Entry, FolderId};
use design::{
    RAIL_DIVIDER_HEIGHT, RAIL_DM_GONE, RAIL_FOLDER_OPEN, RAIL_GAP, RAIL_PILL_UNREAD, RAIL_TILE, RAIL_TIP_FACES,
    RAIL_TOP_PAD,
};
use proto::notify::Mute;

/// The rail's rows, and what stands over them.
#[derive(Clone, Debug, PartialEq)]
pub struct RailModel {
    /// From the top: Home, the unread conversations, a divider, each server, and the add button.
    pub rows: Vec<RailRow>,
    /// The mark that says there is an unread row beyond the rail's edge.
    pub new_pill: Option<NewPill>,
    /// Where the rail is to scroll to now, until it reports a scroll: the row just chosen, out of view.
    pub scroll_to: Option<f32>,
    /// The room under the last row: the foot's, and the user panel's over it.
    pub bottom_room: f32,
    /// What dropping the tile held over the rail would do, while one is held.
    pub drop: Option<RailDrag>,
}

/// A row of the rail.
#[derive(Clone, Debug, PartialEq)]
pub enum RailRow {
    /// Home's tile.
    Home(RailTile),
    /// Favourites' star tile, under Home's, while a server offers the place.
    Favourites(RailTile),
    /// A conversation with something unread, under Home's tile.
    Conversation(ConversationTile),
    /// The rule between Home's and the servers'.
    Divider,
    /// A server's tile.
    Server(PlaceId, RailTile),
    /// A folder's tile, or its head while it is open.
    Folder(FolderTile),
    /// A server's tile listed under its open folder's head.
    Inside {
        /// The server.
        place: PlaceId,
        /// Its tile, as it is at the top.
        tile: RailTile,
        /// It is the folder's last, where the folder's ground ends.
        last: bool,
        /// The folder's colour, which its ground takes; none for the theme's.
        colour: Option<proto::rules::Colour>,
        /// Its folder is put away and it shrinks out of the rail.
        leaving: bool,
    },
    /// The add button.
    Add,
}

/// A folder's tile: servers gathered, its marks the sum of theirs.
#[derive(Clone, Debug, PartialEq)]
pub struct FolderTile {
    /// Which folder it is.
    pub id: FolderId,
    /// The colour its person chose; none for the theme's.
    pub colour: Option<proto::rules::Colour>,
    /// Its servers are listed under it.
    pub open: bool,
    /// One of its servers is the one shown.
    pub chosen: bool,
    /// Its look, marks and words; while it is open it holds no marks, as its servers show theirs.
    pub tile: RailTile,
    /// The first four servers, whose pictures its closed tile shows.
    pub minis: Vec<PlaceId>,
}

/// What a tile looks like in each of its two states: the front end only chooses between them, by whether the tile
/// has the pointer or the focus.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TileLook {
    /// Its picture's outline.
    pub shape: TileShape,
    /// The mark at its side.
    pub pill: Pill,
}

/// The outline of a tile's picture.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TileShape {
    /// A circle.
    Round,
    /// A rounded square.
    Squared,
}

/// The mark at a tile's side, which is how tall it stands.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Pill {
    /// None.
    None,
    /// Something is unread: a dot.
    Unread,
    /// The pointer is on it.
    Pointed,
    /// It is the one shown.
    Chosen,
}

/// A count of what mentions the person, as a tile says it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Mentions(pub u32);

impl Mentions {
    /// The count as drawn: its number up to 99, then "99+".
    pub fn shown(self) -> String {
        if self.0 >= 100 { "99+".to_owned() } else { self.0.to_string() }
    }
}

/// What a server's tile says of its voice rooms: the most there is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CallBadge {
    /// Someone is in a voice channel.
    Voice,
    /// Someone has their camera on.
    Video,
    /// Someone shares a screen.
    Share,
}

/// How a tile's server stands.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TileState {
    /// Signed in.
    Ready,
    /// The connection is being made, with nothing yet to show.
    Connecting,
    /// It does not answer, or its key changed.
    Unavailable,
    /// The account is signed out: drawn dimmed.
    SignedOut,
}

/// A tile of Home or of a server.
#[derive(Clone, Debug, PartialEq)]
pub struct RailTile {
    /// How it looks while nothing points at it.
    pub rest: TileLook,
    /// How it looks while the pointer or the focus is on it.
    pub pointed: TileLook,
    /// What mentions the person, in a badge at its corner; none draws none.
    pub mention: Option<Mentions>,
    /// What its server's voice rooms hold, at its other corner.
    pub call: Option<CallBadge>,
    /// How its server stands.
    pub state: TileState,
    /// What a screen reader says after its name, in order.
    pub said: Vec<RailSaid>,
    /// What its tooltip holds.
    pub tip: RailTip,
}

/// A conversation's tile under Home's.
#[derive(Clone, Debug, PartialEq)]
pub struct ConversationTile {
    /// The server it is at.
    pub place: PlaceId,
    /// Its id there.
    pub id: ConversationId,
    /// How it looks and what it says.
    pub tile: RailTile,
    /// A call runs in it: its tile goes first and stays while read. Conversations have no calls yet.
    pub in_call: bool,
    /// It is read and slides out of the rail.
    pub leaving: bool,
    /// Its server is muted.
    pub muted: bool,
}

/// What a screen reader adds after a tile's name.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum RailSaid {
    /// The name.
    Name(String),
    /// It is the one shown.
    Selected,
    /// This many messages mention the person.
    Mentions(u32),
    /// Something is unread.
    Unread,
    /// Its server is muted.
    Muted,
    /// It is temporarily unavailable.
    Unavailable,
    /// There is voice activity.
    VoiceActivity,
    /// It is a folder, by its name.
    Folder(String),
    /// A folder is open.
    Expanded,
    /// A folder is closed.
    Collapsed,
}

/// Until when a server is muted.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MutedUntil {
    /// Until a moment, said against the day it is.
    Until {
        /// The moment, where the person is.
        at: chat::DateTime,
        /// The day it is now, where the person is; none until the host says.
        today: Option<chat::Date>,
    },
    /// Until it is turned off.
    Forever,
}

/// What a tile's tooltip holds.
#[derive(Clone, Debug, PartialEq)]
pub struct RailTip {
    /// Its name.
    pub name: String,
    /// For a conversation, the server it is at.
    pub server: Option<String>,
    /// While its server is muted, until when.
    pub muted: Option<MutedUntil>,
    /// For a server, how many are online and how many it has; none for what holds no members to count.
    pub counts: Option<Headcount>,
    /// It is temporarily unavailable.
    pub unavailable: bool,
    /// For a folder, the line naming the servers in it that do not answer; none while each does.
    pub unreached: Option<String>,
    /// Who is in its voice rooms, a row for each kind there is.
    pub calls: Vec<VoiceTip>,
}

/// A kind of voice activity a tooltip lists.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TipKind {
    /// People in voice channels.
    Voice,
    /// People sharing a screen.
    Share,
}

/// One person among those a tooltip shows, as an avatar.
#[derive(Clone, Debug, PartialEq)]
pub struct TipFace {
    /// Who.
    pub user_id: MemberId,
    /// The name others see.
    pub name: String,
    /// The colour they are shown in.
    pub colour: design::PersonColour,
    /// Their picture's file, if they chose one.
    pub picture: Option<proto::files::FileId>,
}

/// A row of a tooltip: who is in voice channels, or who shares a screen, each person once.
#[derive(Clone, Debug, PartialEq)]
pub struct VoiceTip {
    /// What they do.
    pub kind: TipKind,
    /// The first of them, at most [`RAIL_TIP_FACES`].
    pub faces: Vec<TipFace>,
    /// How many more there are.
    pub more: u32,
}

/// A row the rail may scroll to.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum RailKey {
    /// Home's tile.
    Home,
    /// Favourites' tile.
    Favourites,
    /// A conversation's.
    Conversation(PlaceId, ConversationId),
    /// A server's.
    Server(PlaceId),
    /// A folder's.
    Folder(FolderId),
}

/// A conversation as the rail lists it.
struct Listed {
    place: PlaceId,
    id: ConversationId,
    unread: u32,
    leaving: bool,
    name: String,
    server: String,
    muted: bool,
}

impl Window {
    /// The rail in `room`: Home, the conversations with something unread, the servers, and what stands over them.
    pub fn rail(&self, room: Room) -> RailModel {
        let frame = self.frame(room);
        let bottom_room = frame.foot();
        if self.places.is_empty() {
            return RailModel { rows: Vec::new(), new_pill: None, scroll_to: None, bottom_room, drop: None };
        }
        let (rows, keys) = self.rail_rows();
        let placed = placed(&rows);
        let view = (room.height - frame.bottom.unwrap_or(0.0) - bottom_room).max(0.0);
        let scrolled = self.desk.rail_scrolled;
        let new_pill = rail_pill(&placed, scrolled, view);
        let scroll_to = self.desk.reveal.as_ref().and_then(|wanted| {
            let at = keys.iter().position(|key| key.as_ref() == Some(wanted))?;
            reveal(&placed[at], scrolled, view)
        });
        RailModel { rows, new_pill, scroll_to, bottom_room, drop: self.desk.rail_over }
    }

    /// Every row of the rail, with the key of each that can be scrolled to or dragged.
    pub(super) fn rail_rows(&self) -> (Vec<RailRow>, Vec<Option<RailKey>>) {
        let mut rows = Vec::new();
        let mut keys = Vec::new();
        rows.push(RailRow::Home(self.home_tile()));
        keys.push(Some(RailKey::Home));
        if self.favourites_offered() {
            rows.push(RailRow::Favourites(self.favourites_tile()));
            keys.push(Some(RailKey::Favourites));
        }
        for one in self.rail_conversations() {
            keys.push(Some(RailKey::Conversation(one.place, one.id.clone())));
            rows.push(RailRow::Conversation(self.conversation_tile(one)));
        }
        rows.push(RailRow::Divider);
        keys.push(None);
        for entry in self.arranged().entries() {
            match entry {
                Entry::Server(url) => {
                    if let Some(place) = self.place_of(url) {
                        keys.push(Some(RailKey::Server(place.id())));
                        rows.push(RailRow::Server(place.id(), self.server_tile(place)));
                    }
                }
                Entry::Folder(folder) => self.folder_rows(folder, &mut rows, &mut keys),
            }
        }
        rows.push(RailRow::Add);
        keys.push(None);
        (rows, keys)
    }

    /// Whether the conversation `id` of `place` is the one Home shows.
    fn home_chosen(&self, place: PlaceId, id: &ConversationId) -> bool {
        self.home_shown() && self.desk.home.open.as_ref().is_some_and(|(at, open)| *at == place && open == id)
    }

    /// The conversations the rail lists under Home's tile, in Home's order: those with something unread and those
    /// still sliding out; none while they are put away.
    fn rail_conversations(&self) -> Vec<Listed> {
        if self.voice.look.home.inline == choices::Inline::Collapsed {
            return Vec::new();
        }
        let merged = self.merged_conversations();
        let former = self.speech.words.said(&Sentence::Phrase(Phrase::FormerMember));
        merged
            .rows
            .into_iter()
            .filter_map(|home| {
                let (place, conversation) = (home.place, home.row.conversation);
                let leaving = self.desk.leaving.iter().any(|(at, id, _)| *at == place && *id == conversation.id);
                let unread = home.row.standing.unread;
                (unread > 0 || leaving).then(|| Listed {
                    place,
                    id: conversation.id.clone(),
                    unread,
                    leaving: unread == 0,
                    name: home.row.name.clone().unwrap_or_else(|| former.clone()),
                    server: home.server.to_owned(),
                    muted: self.place(place).is_some_and(|held| self.server_muted(held)),
                })
            })
            .collect()
    }

    /// Whether `place`'s whole server is muted now.
    fn server_muted(&self, place: &Place) -> bool {
        self.times.wall.is_some_and(|wall| place.server_muted(wall))
    }

    /// Home's tile: chosen while Home is shown, a conversation of its open under it or not.
    fn home_tile(&self) -> RailTile {
        let chosen = self.home_shown();
        let rail = self.voice.look.home;
        let unread = self.unread_conversations();
        let counted = rail.inline == choices::Inline::Collapsed && rail.count_collapsed && unread > 0;
        let mention = counted.then_some(Mentions(unread));
        let menu = matches!(self.desk.menu, Some(menu::Opened::Home));
        let name = match unread {
            0 => self.speech.words.said(&Sentence::Phrase(Phrase::DirectMessages)),
            unread => self.speech.words.said(&Sentence::UnreadDms(unread)),
        };
        let mut said = vec![RailSaid::Name(name.clone())];
        if chosen {
            said.push(RailSaid::Selected);
        }
        if let Some(Mentions(count)) = mention {
            said.push(RailSaid::Unread);
            said.push(RailSaid::Mentions(count));
        }
        let (rest, pointed) = looks(chosen, menu, counted);
        RailTile {
            rest,
            pointed,
            mention,
            call: None,
            state: TileState::Ready,
            said,
            tip: RailTip {
                name,
                server: None,
                muted: None,
                counts: None,
                unavailable: false,
                unreached: None,
                calls: Vec::new(),
            },
        }
    }

    /// Favourites' tile: chosen while the place is shown; it has no unread mark or badge.
    fn favourites_tile(&self) -> RailTile {
        let chosen = self.favourites_shown();
        let name = self.speech.words.said(&Sentence::Phrase(Phrase::Favourites));
        let mut said = vec![RailSaid::Name(name.clone())];
        if chosen {
            said.push(RailSaid::Selected);
        }
        let (rest, pointed) = looks(chosen, false, false);
        RailTile {
            rest,
            pointed,
            mention: None,
            call: None,
            state: TileState::Ready,
            said,
            tip: RailTip {
                name,
                server: None,
                muted: None,
                counts: None,
                unavailable: false,
                unreached: None,
                calls: Vec::new(),
            },
        }
    }

    /// A conversation's tile: chosen while it is the one Home shows.
    fn conversation_tile(&self, one: Listed) -> ConversationTile {
        let chosen = self.home_chosen(one.place, &one.id);
        let unread = one.unread > 0;
        let mention = (unread && !one.muted).then_some(Mentions(one.unread));
        let mut said = vec![RailSaid::Name(one.name.clone())];
        if chosen {
            said.push(RailSaid::Selected);
        }
        if let Some(Mentions(count)) = mention {
            said.push(RailSaid::Mentions(count));
        } else if unread {
            said.push(RailSaid::Unread);
        }
        if one.muted {
            said.push(RailSaid::Muted);
        }
        let (rest, pointed) = looks(chosen, false, unread);
        ConversationTile {
            place: one.place,
            id: one.id,
            tile: RailTile {
                rest,
                pointed,
                mention,
                call: None,
                state: TileState::Ready,
                said,
                tip: RailTip {
                    name: one.name,
                    server: Some(one.server),
                    muted: None,
                    counts: None,
                    unavailable: false,
                    unreached: None,
                    calls: Vec::new(),
                },
            },
            in_call: false,
            leaving: one.leaving,
            muted: one.muted,
        }
    }

    /// A server's tile.
    pub(super) fn server_tile(&self, place: &Place) -> RailTile {
        let id = place.id();
        let chosen = self.open_id() == Some(id);
        let menu = matches!(&self.desk.menu, Some(menu::Opened::Server(open)) if open.place == id);
        let state = match place.rail() {
            crate::place::RailState::Online => TileState::Ready,
            crate::place::RailState::Connecting => TileState::Connecting,
            crate::place::RailState::NotAnswering | crate::place::RailState::KeyChanged => TileState::Unavailable,
            crate::place::RailState::SignedOut | crate::place::RailState::NewPassword => TileState::SignedOut,
        };
        let counted = matches!(state, TileState::Ready | TileState::Connecting);
        let badge = self.place_badge(id).shown;
        let unread = counted && badge != BadgeShown::Nothing;
        let mention = match badge {
            BadgeShown::Count(count) if counted => Some(Mentions(count)),
            BadgeShown::Count(_) | BadgeShown::Dot | BadgeShown::Nothing => None,
        };
        let muted = self.times.wall.and_then(|wall| mute_of(place, wall));
        let seated = seats(place);
        let call = call_badge(&seated);
        let name = place.server().shown().to_owned();
        let mut said = vec![RailSaid::Name(name.clone())];
        if chosen {
            said.push(RailSaid::Selected);
        }
        match mention {
            Some(Mentions(count)) => said.push(RailSaid::Mentions(count)),
            None if unread => said.push(RailSaid::Unread),
            None => {}
        }
        if muted.is_some() {
            said.push(RailSaid::Muted);
        }
        if state == TileState::Unavailable {
            said.push(RailSaid::Unavailable);
        }
        if call.is_some() {
            said.push(RailSaid::VoiceActivity);
        }
        let (rest, pointed) = looks(chosen, menu, unread);
        let calls = tip_rows(seated);
        let counts = place.signed_in().then(|| place.directory().headcount());
        RailTile {
            rest,
            pointed,
            mention,
            call,
            state,
            said,
            tip: RailTip {
                name,
                server: None,
                muted: muted.map(|mute| match mute {
                    Mute::Until(at) => match chat::local(at, &self.times.zone) {
                        Some(at) => MutedUntil::Until { at, today: self.times.today },
                        None => MutedUntil::Forever,
                    },
                    Mute::Forever => MutedUntil::Forever,
                }),
                counts,
                unavailable: state == TileState::Unavailable,
                unreached: None,
                calls,
            },
        }
    }

    /// Conversations read since the rail last settled start to slide out; ones that turn unread again stay. What has
    /// left is forgotten once its slide is done.
    pub(super) fn settle_rail(&mut self) {
        let now = self.times.now;
        let current: Vec<(PlaceId, ConversationId)> = self
            .merged_conversations()
            .rows
            .iter()
            .filter(|home| home.row.standing.unread > 0)
            .map(|home| (home.place, home.row.conversation.id.clone()))
            .collect();
        let before = std::mem::take(&mut self.desk.rail_dms);
        let read: Vec<_> = before.into_iter().filter(|one| !current.contains(one)).collect();
        self.desk.leaving.retain(|(place, id, since)| {
            !current.iter().any(|(held, unread)| held == place && unread == id) && now < *since + RAIL_DM_GONE
        });
        for (place, id) in read {
            let known = self.place(place).is_some_and(|held| held.conversation(&id).is_some());
            if known && !self.desk.leaving.iter().any(|(held, left, _)| *held == place && *left == id) {
                self.desk.leaving.push((place, id, now));
            }
        }
        self.desk.rail_dms = current;
        self.settle_folders();
    }

    /// Folders put away since the rail last settled start to shrink their servers out; what has shrunk, or been opened
    /// again, is forgotten.
    fn settle_folders(&mut self) {
        let now = self.times.now;
        let entries = self.arranged();
        let open: Vec<FolderId> = entries
            .entries()
            .iter()
            .filter_map(|entry| match entry {
                Entry::Folder(folder) if folder.open => Some(folder.id),
                _ => None,
            })
            .collect();
        let exists = |id: &FolderId| {
            entries.entries().iter().any(|entry| matches!(entry, Entry::Folder(folder) if folder.id == *id))
        };
        self.desk.folding.retain(|(id, since)| !open.contains(id) && exists(id) && now < *since + RAIL_FOLDER_OPEN);
        for id in std::mem::take(&mut self.desk.rail_open) {
            if exists(&id) && !open.contains(&id) && !self.desk.folding.iter().any(|(held, _)| *held == id) {
                self.desk.folding.push((id, now));
            }
        }
        self.desk.rail_open = open;
    }

    /// The time the next conversation finishes sliding out of the rail.
    pub(super) fn rail_due(&self) -> Option<Instant> {
        let sliding = self.desk.leaving.iter().map(|(.., since)| *since + RAIL_DM_GONE);
        let folding = self.desk.folding.iter().map(|(_, since)| *since + RAIL_FOLDER_OPEN);
        sliding.chain(folding).min()
    }

    /// The rail was scrolled by the person or to a row asked for: no row is waited for any more.
    pub(super) fn rail_arrived(&mut self) {
        self.desk.reveal = None;
    }

    /// The row to bring into view once what is shown changes.
    pub(super) fn reveal_shown(&mut self) {
        self.desk.reveal = match self.desk.showing {
            Some(Showing::Server(id)) => Some(RailKey::Server(id)),
            Some(Showing::Favourites) => Some(RailKey::Favourites),
            Some(Showing::Home) => Some(match &self.desk.home.open {
                Some((place, id)) => RailKey::Conversation(*place, id.clone()),
                None => RailKey::Home,
            }),
            None => None,
        };
    }
}

/// How a tile looks at rest and under the pointer: a chosen tile or one whose menu is open stands squared and an
/// unread one has its dot; the pointer squares any tile and raises its pill.
pub(super) fn looks(chosen: bool, menu: bool, unread: bool) -> (TileLook, TileLook) {
    let rest = TileLook {
        shape: if chosen || menu { TileShape::Squared } else { TileShape::Round },
        pill: match (chosen, unread) {
            (true, _) => Pill::Chosen,
            (false, true) => Pill::Unread,
            (false, false) => Pill::None,
        },
    };
    let pointed = TileLook { shape: TileShape::Squared, pill: if chosen { Pill::Chosen } else { Pill::Pointed } };
    (rest, pointed)
}

/// What `place`'s whole server is muted until, if it is.
pub(super) fn mute_of(place: &Place, wall: i64) -> Option<Mute> {
    place.notify.as_ref().and_then(|notify| notify.server.mute).filter(|mute| mute.holds_at(wall))
}

/// A person in one of a server's voice channels.
struct Seat {
    face: TipFace,
    sharing: bool,
    camera: bool,
}

/// Who is in `place`'s voice channels, in the channels' order, each person once: those the server last said, and those
/// this window's own call there holds, which it knows before the server says.
fn seats(place: &Place) -> Vec<Seat> {
    let Status::Signed(_) = place.status() else { return Vec::new() };
    let mut seats: Vec<Seat> = match place.lobby() {
        Some(Lobby::Ready(listed)) => listed
            .voice
            .iter()
            .flat_map(|channel| channel.people.iter())
            .map(|occupant| Seat {
                face: TipFace {
                    user_id: occupant.user_id.clone(),
                    name: occupant.name.clone(),
                    colour: crate::people::colour_of(&occupant.user_id, occupant.colour),
                    picture: place.picture_of(&occupant.user_id),
                },
                sharing: occupant.sharing,
                camera: occupant.camera,
            })
            .collect(),
        Some(_) | None => Vec::new(),
    };
    let Some(call) = place.call().filter(|call| call.live()) else { return seats };
    for tile in call.tiles() {
        let Some(user_id) = &tile.user_id else { continue };
        if seats.iter().any(|seat| seat.face.user_id == *user_id) {
            continue;
        }
        seats.push(Seat {
            face: TipFace {
                user_id: user_id.clone(),
                name: tile.name.clone(),
                colour: tile.colour,
                picture: place.picture_of(user_id),
            },
            sharing: tile.sharing,
            camera: tile.camera != crate::CameraSeen::Off,
        });
    }
    seats
}

/// What `seats` make of a tile's call badge: a share before a camera before a voice.
fn call_badge(seats: &[Seat]) -> Option<CallBadge> {
    if seats.iter().any(|seat| seat.sharing) {
        Some(CallBadge::Share)
    } else if seats.iter().any(|seat| seat.camera) {
        Some(CallBadge::Video)
    } else if !seats.is_empty() {
        Some(CallBadge::Voice)
    } else {
        None
    }
}

/// A tooltip's rows by kind: who is in voice, then who shares a screen, each person once, a sharer only in
/// the second.
fn tip_rows(seats: Vec<Seat>) -> Vec<VoiceTip> {
    let (share, voice): (Vec<Seat>, Vec<Seat>) = seats.into_iter().partition(|seat| seat.sharing);
    [(TipKind::Voice, voice), (TipKind::Share, share)]
        .into_iter()
        .filter(|(_, seats)| !seats.is_empty())
        .map(|(kind, seats)| {
            let more = u32::try_from(seats.len().saturating_sub(RAIL_TIP_FACES)).unwrap_or(u32::MAX);
            VoiceTip { kind, faces: seats.into_iter().take(RAIL_TIP_FACES).map(|seat| seat.face).collect(), more }
        })
        .collect()
}

/// Where each row of the rail stands, from the top of what scrolls.
fn placed(rows: &[RailRow]) -> Vec<Placed> {
    let mut top = RAIL_TOP_PAD;
    rows.iter()
        .map(|row| {
            let height = if matches!(row, RailRow::Divider) { RAIL_DIVIDER_HEIGHT } else { RAIL_TILE };
            let (unread, mention) = match row {
                RailRow::Conversation(one) => (!one.leaving, one.tile.mention.is_some()),
                RailRow::Inside { leaving: true, .. } => (false, false),
                RailRow::Server(_, tile) | RailRow::Inside { tile, .. } => {
                    (tile.rest.pill == Pill::Unread || tile.mention.is_some(), tile.mention.is_some())
                }
                RailRow::Folder(folder) => (
                    folder.tile.rest.pill == Pill::Unread || folder.tile.mention.is_some(),
                    folder.tile.mention.is_some(),
                ),
                RailRow::Home(_) | RailRow::Favourites(_) | RailRow::Divider | RailRow::Add => (false, false),
            };
            let at = Placed { top, height, unread, mention };
            top += height + gap_after(row);
            at
        })
        .collect()
}

/// The room under `row`: a server inside an open folder, short of its last, stands 1 above the next.
pub(super) fn gap_after(row: &RailRow) -> f32 {
    row.gap()
}

impl RailRow {
    /// The room under the row: 1 under a server inside an open folder short of its last, none under the add button,
    /// which ends the rail.
    pub fn gap(&self) -> f32 {
        match self {
            RailRow::Inside { last: false, .. } => design::RAIL_FOLDER_GAP,
            RailRow::Add => 0.0,
            _ => RAIL_GAP,
        }
    }
}

/// The rail's one pill, a mention first, for the farthest unread tile whose unread mark does not show whole.
fn rail_pill(rows: &[Placed], scrolled: f32, view: f32) -> Option<NewPill> {
    let pills = new_pill::pills(rows, scrolled, view, Reach::Farthest, Seen::Mark(RAIL_PILL_UNREAD));
    pills.top.or(pills.bottom)
}

/// Where the rail scrolls to to bring `row` to the nearest edge, none while it is in view whole.
fn reveal(row: &Placed, scrolled: f32, view: f32) -> Option<f32> {
    if row.top < scrolled {
        Some(row.top.max(0.0))
    } else if row.top + row.height > scrolled + view {
        Some((row.top + row.height - view).max(0.0))
    } else {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::harness::ADA;
    use crate::harness::{
        Clock, channel_id, channels, conversation_told, conversation_wire, every_switch_on, id, tell, two_signed_in,
    };

    const ROOM: Room = Room { width: 1280.0, height: 800.0 };

    fn unread_conversation(window: &mut Window, clock: &Clock, at: PlaceId, name: &str, unread: u32, sent: i64) {
        let mut told = conversation_wire(&format!("c-{name}"), Some(name), true);
        told.standing = Some(proto::chatkord_v1::TimelineStanding {
            timeline_id: told.timeline_id.clone(),
            read: 1,
            unread,
            mentions: unread,
            followed: false,
        });
        told.last =
            Some(proto::chatkord_v1::Preview { user_id: Some(name.into()), text: "hi".into(), created_at: sent });
        conversation_told(window, clock, at, told);
    }

    fn kinds(model: &RailModel) -> Vec<&'static str> {
        model
            .rows
            .iter()
            .map(|row| match row {
                RailRow::Home(_) => "home",
                RailRow::Favourites(_) => "favourites",
                RailRow::Conversation(_) => "dm",
                RailRow::Divider => "divider",
                RailRow::Server(..) => "server",
                RailRow::Folder(_) => "folder",
                RailRow::Inside { .. } => "inside",
                RailRow::Add => "add",
            })
            .collect()
    }

    #[test]
    fn the_rail_is_home_conversations_divider_servers_add() {
        let clock = Clock(Instant::now());
        let mut window = two_signed_in(&clock);
        let owls = id(&window, 0);
        every_switch_on(&mut window, &clock, owls);
        unread_conversation(&mut window, &clock, owls, "bo", 2, 10);
        unread_conversation(&mut window, &clock, owls, "cy", 0, 20);
        window.update(Message::Tick, clock.at());
        assert_eq!(
            kinds(&window.rail(ROOM)),
            ["home", "dm", "divider", "server", "server", "add"],
            "read ones are not listed"
        );
        window.update(Message::HomeMenu, clock.at());
        window.update(Message::HomePick(HomePick::InlineList), clock.at());
        assert_eq!(kinds(&window.rail(ROOM)), ["home", "divider", "server", "server", "add"], "collapsed: Home alone");
        let RailRow::Home(home) = &window.rail(ROOM).rows[0] else { panic!("Home first") };
        assert_eq!(home.mention, Some(Mentions(1)), "its count stands in for the rows while they are put away");
    }

    #[test]
    fn home_stays_chosen_while_a_conversation_under_it_is_open() {
        let clock = Clock(Instant::now());
        let mut window = two_signed_in(&clock);
        let owls = id(&window, 0);
        every_switch_on(&mut window, &clock, owls);
        unread_conversation(&mut window, &clock, owls, "bo", 2, 10);
        window.update(Message::HomeOpen(owls, ConversationId::parse("c-bo").unwrap()), clock.at());
        let rail = window.rail(ROOM);
        let chosen = |said: &[RailSaid]| said.contains(&RailSaid::Selected);
        let RailRow::Home(home) = &rail.rows[0] else { panic!("Home first") };
        assert!(chosen(&home.said), "Home is chosen on any of its pages: {:?}", home.said);
        let RailRow::Conversation(bo) = &rail.rows[1] else { panic!("the conversation under Home") };
        assert!(chosen(&bo.tile.said), "and so is the conversation open: {:?}", bo.tile.said);
    }

    #[test]
    fn a_read_conversation_leaves_after_its_slide() {
        let mut clock = Clock(Instant::now());
        let mut window = two_signed_in(&clock);
        let owls = id(&window, 0);
        every_switch_on(&mut window, &clock, owls);
        unread_conversation(&mut window, &clock, owls, "bo", 2, 10);
        window.update(Message::Tick, clock.at());
        assert_eq!(kinds(&window.rail(ROOM)).iter().filter(|kind| **kind == "dm").count(), 1);
        unread_conversation(&mut window, &clock, owls, "bo", 0, 10);
        window.update(Message::Tick, clock.at());
        let leaving = |window: &Window| {
            window.rail(ROOM).rows.iter().find_map(|row| match row {
                RailRow::Conversation(one) => Some(one.leaving),
                _ => None,
            })
        };
        assert_eq!(leaving(&window), Some(true), "read: it slides out");
        assert!(window.rail_due().is_some(), "and the window wakes for the end of the slide");
        clock.pass(RAIL_DM_GONE);
        window.update(Message::Tick, clock.at());
        assert_eq!(leaving(&window), None, "gone once its slide is done");
    }

    #[test]
    fn a_tiles_look_at_rest_and_under_the_pointer() {
        let (rest, pointed) = looks(false, false, false);
        assert_eq!((rest.shape, rest.pill), (TileShape::Round, Pill::None));
        assert_eq!((pointed.shape, pointed.pill), (TileShape::Squared, Pill::Pointed));
        let (rest, _) = looks(false, false, true);
        assert_eq!(rest.pill, Pill::Unread);
        let (rest, pointed) = looks(true, false, true);
        assert_eq!((rest.shape, rest.pill, pointed.pill), (TileShape::Squared, Pill::Chosen, Pill::Chosen));
        let (rest, _) = looks(false, true, false);
        assert_eq!(rest.shape, TileShape::Squared, "its menu is open");
    }

    #[test]
    fn a_mention_count_reads_99_plus_from_100() {
        assert_eq!(Mentions(1).shown(), "1");
        assert_eq!(Mentions(99).shown(), "99");
        assert_eq!(Mentions(100).shown(), "99+");
    }

    #[test]
    fn the_new_pill_names_the_farthest_unread_row_out_of_view_and_the_farthest_mention_wins_its_edge() {
        let row = |top: f32, unread: bool, mention: bool| Placed { top, height: 48.0, unread, mention };
        // A row is out of view above once its unread mark is: at 170 the first three are.
        let rows = [
            row(4.0, true, false),
            row(58.0, true, true),
            row(112.0, true, true),
            row(500.0, false, false),
            row(700.0, true, true),
            row(754.0, true, true),
            row(808.0, true, false),
        ];
        let seen = rail_pill(&rows, 170.0, 400.0).expect("a pill");
        assert_eq!(
            (seen.edge, seen.row, seen.mention),
            (Edge::Top, 1, true),
            "the farthest mention above wins its edge"
        );
        assert_eq!(seen.scroll_to, 58.0 - design::NEW_PILL_CLEAR);
        let below = rail_pill(&rows, 0.0, 400.0).expect("a pill");
        assert_eq!(
            (below.edge, below.row, below.mention),
            (Edge::Bottom, 5, true),
            "nothing above: the farthest mention below"
        );
        assert_eq!(rail_pill(&rows, 0.0, 900.0), None, "everything is in view");
        let plain = [row(4.0, true, false), row(58.0, true, false), row(112.0, true, false)];
        assert_eq!(rail_pill(&plain, 170.0, 400.0).map(|pill| pill.row), Some(0), "the farthest unread row above");
        assert_eq!(rail_pill(&plain, 0.0, 50.0).map(|pill| pill.row), Some(2), "the farthest unread row below");
        assert_eq!(
            rail_pill(&plain, 0.0, 120.0).map(|pill| pill.row),
            Some(2),
            "a row whose mark the rail's edge cuts is out of it"
        );
    }

    #[test]
    fn a_tile_is_in_view_while_its_unread_mark_shows_whole() {
        // A tile 48 high, its unread mark 8 high in its middle: 20 to 28 down it.
        let tile = |top: f32| Placed { top, height: 48.0, unread: true, mention: false };
        let below = [tile(4.0), tile(58.0)];
        assert_eq!(rail_pill(&below, 0.0, 86.0), None, "the edge cuts the tile under its mark");
        assert_eq!(rail_pill(&below, 0.0, 85.0).map(|pill| (pill.edge, pill.row)), Some((Edge::Bottom, 1)));
        let above = [tile(4.0), tile(58.0)];
        assert_eq!(rail_pill(&above, 24.0, 400.0), None, "the edge cuts the tile over its mark");
        assert_eq!(rail_pill(&above, 25.0, 400.0).map(|pill| (pill.edge, pill.row)), Some((Edge::Top, 0)));
    }

    #[test]
    fn a_tile_behind_the_user_panel_is_out_of_view() {
        let clock = Clock(Instant::now());
        let mut window = two_signed_in(&clock);
        let books = id(&window, 1);
        let mut listed = channels();
        let general = listed.standings.entry(channel_id("general")).or_default();
        (general.unread, general.mentions) = (2, 0);
        tell(&mut window, &clock, books, place::Message::Lobby(place::LobbyMessage::Channels(Ok(Box::new(listed)))));
        // The room the rail ends in above the user panel: its last server's unread mark lies behind the panel's top.
        let room = Room { width: 1280.0, height: 216.0 };
        window.set_room(room);
        let rail = window.rail(room);
        // 8 under the last tile, the panel's 58 row and the 7 under it: the view is 143, the second server's tile at
        // 120 and its mark at 140 to 148.
        assert_eq!(rail.bottom_room, 73.0, "the foot keeps the pad and the user panel with the room under it");
        let last =
            rail.rows.iter().rposition(|row| matches!(row, RailRow::Server(..))).expect("the second server's tile");
        let pill = rail.new_pill.expect("the bottom pill names the tile behind the panel");
        assert_eq!((pill.edge, pill.row), (Edge::Bottom, last), "the tile behind the panel is out of view");
    }

    #[test]
    fn the_headcount_loads_until_the_directory_is_read() {
        let clock = Clock(Instant::now());
        let mut window = two_signed_in(&clock);
        let owls = id(&window, 0);
        let counts = |window: &Window| {
            window.rail(ROOM).rows.iter().find_map(|row| match row {
                RailRow::Server(at, tile) if *at == owls => tile.tip.counts,
                _ => None,
            })
        };
        assert_eq!(counts(&window), Some(Headcount::Loading), "the members are being read");
        crate::harness::people_listed(&mut window, &clock, owls);
        assert_eq!(
            counts(&window),
            Some(Headcount::Known { online: 3, members: 4 }),
            "Ada, grace and Bo online; mira not"
        );
    }

    fn seat(name: &str, sharing: bool, camera: bool) -> Seat {
        let user_id = crate::harness::member(name);
        Seat {
            face: TipFace {
                colour: crate::people::colour_of(&user_id, None),
                user_id,
                name: name.to_owned(),
                picture: None,
            },
            sharing,
            camera,
        }
    }

    #[test]
    fn the_call_badge_is_share_before_camera_before_voice() {
        assert_eq!(call_badge(&[]), None);
        assert_eq!(call_badge(&[seat(ADA, false, false)]), Some(CallBadge::Voice));
        assert_eq!(call_badge(&[seat(ADA, false, false), seat("bo", false, true)]), Some(CallBadge::Video));
        assert_eq!(call_badge(&[seat(ADA, false, true), seat("bo", true, false)]), Some(CallBadge::Share));
    }

    #[test]
    fn the_tooltip_has_a_voice_row_then_a_share_row_with_each_person_once() {
        let seats = vec![
            seat(ADA, false, false),
            seat("bo", true, true),
            seat("cy", false, true),
            seat("di", false, false),
            seat("ed", false, false),
        ];
        let rows = tip_rows(seats);
        fn named(tip: &VoiceTip) -> Vec<&str> {
            tip.faces.iter().map(|face| face.name.as_str()).collect()
        }
        assert_eq!(rows.len(), 2);
        assert_eq!((rows[0].kind, named(&rows[0]), rows[0].more), (TipKind::Voice, vec![ADA, "cy", "di"], 1));
        assert_eq!(
            (rows[1].kind, named(&rows[1]), rows[1].more),
            (TipKind::Share, vec!["bo"], 0),
            "a sharer only here"
        );
        assert!(tip_rows(Vec::new()).is_empty());
    }
}
