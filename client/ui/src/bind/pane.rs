//! The open server's pane: its name, its channel list with the people in its voice channels and the update notice.

use super::Held;
use super::new_pill;
use super::place_held::{Colouring, face, palette, person_avatar, phrase, said};
use crate::{
    AppWindow, AvatarView, NewPillView, Painted, Pane, PaneGlyph, PaneKind, PaneRowView, PaneView, SeatMarkKind,
    SeatMarkView, SeatView, Send, UpdateCardView,
};
use design::Palette;
use screens::{
    ChannelList, DiscussionMessage, Fold, ListButton, ListKey, Lobby, LobbyMessage, Marked, MenuFrom, Moved, PaneRow,
    Panel, PersonFrom, Place, PlaceId, PlaceMessage, RestartOffer, Roll, Sight, TalkMessage, Typers, UpdateMessage,
    UpdateNotice, Window, WindowMessage,
};
use slint::{ComponentHandle, DataTransfer, ModelRc, SharedString, VecModel};
use std::rc::Rc;
use terms::{CategoryId, ChannelId, MemberId};
use words::{Phrase, Sentence};

/// What a row does when it is pressed or asked for its menu, which is also which row it is.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
enum Does {
    /// Nothing: a rule.
    Nothing,
    /// A category folds, or the category's own menu opens.
    Category(CategoryId),
    /// The first category is made.
    MakeCategory,
    /// The faces under a folded category or a channel: nothing, but each is its own row.
    Faces(ListKey),
    /// A text channel opens.
    OpenText(ChannelId),
    /// A voice channel is joined.
    Join(ChannelId),
    /// A link channel's address opens.
    OpenLink(ChannelId),
    /// The list of threads opens.
    Show(Roll),
}

/// What a seat under a voice channel does when it is pressed or asked for its menu: its person's popover opens; the
/// seat of another device takes the seat back.
#[derive(Clone, Debug)]
struct Seat {
    user_id: Option<MemberId>,
    /// The channel whose seat it is, where it is listed under one.
    channel: Option<ChannelId>,
    elsewhere: bool,
}

/// What a row of the list does, what its seats do, and where it stands among the rows that move.
#[derive(Clone, Debug)]
struct Row {
    does: Does,
    /// Those under it: its seats, or the faces of a folded row.
    seats: Vec<Seat>,
    /// Its place among the rows a drag or a key moves; none for a row that never moves.
    at: Option<usize>,
}

/// A row of the list as Slint draws it, with its seats, and what it does.
struct Built {
    view: PaneRowView,
    seats: Vec<SeatView>,
    /// The pictures of a folded row's faces, one for each of `seats`.
    faces: Vec<AvatarView>,
    row: Row,
}

/// The channel list as a drag and the keys put it in order, while this account may move its rows.
struct Order {
    /// The list as the server last gave it.
    list: ChannelList,
    /// The key of each row that moves, top to bottom.
    keys: Vec<ListKey>,
}

impl Order {
    /// The move that puts the row at `from` in the gap `gap` (0 above the first row, the count below the last), unless
    /// that gap is one of its own two.
    fn moved(&self, from: usize, gap: usize) -> Option<Moved<ListKey>> {
        let key = self.keys.get(from)?.clone();
        (gap != from && gap != from + 1).then(|| Moved { key, before: self.keys.get(gap).cloned() })
    }

    /// The move to the gap `gap` of the row `key` carries, where the list takes it.
    fn allowed(&self, key: &ListKey, gap: usize) -> Option<Moved<ListKey>> {
        let from = self.keys.iter().position(|held| held == key)?;
        self.moved(from, gap).filter(|moved| self.list.move_of(moved).is_some())
    }
}

/// What the pane holds that Slint may not.
pub(super) struct Kept {
    /// The open server, while the pane shows one.
    place: Option<PlaceId>,
    /// What each row of the list does.
    rows: Vec<Row>,
    /// The seats each row shows, by its place, kept so a row whose seats are unchanged is not drawn again; a folded row's
    /// people stand in them, and its pictures in `faces`.
    seats: Vec<Rc<VecModel<SeatView>>>,
    faces: Vec<Rc<VecModel<AvatarView>>>,
    /// The list's order, while this account may change it.
    order: Option<Order>,
    /// Whether the server's channel menu may open (a lost connection joins nothing).
    joinable: bool,
    /// The rows the view reads.
    model: Rc<VecModel<PaneRowView>>,
    /// Which row each of `model`'s is, so a row keeps its place in Slint as rows come and go around it.
    keys: Vec<Does>,
    /// The last pills shown at the list's top and foot, whose kind and target they keep while they are away.
    pills: [NewPillView; 2],
}

impl Kept {
    /// An empty pane.
    pub(super) fn new() -> Kept {
        Kept {
            place: None,
            rows: Vec::new(),
            seats: Vec::new(),
            faces: Vec::new(),
            order: None,
            joinable: false,
            model: Rc::new(VecModel::default()),
            keys: Vec::new(),
            pills: [new_pill::idle(true), new_pill::idle(false)],
        }
    }
}

/// How what a channel asks for shows: strong with a dot, faint, a count and a sentence for a screen reader.
struct Asked {
    unread: bool,
    mentions: u32,
    faint: bool,
    heard: Option<Sentence>,
}

/// What `channel` asks of whoever reads the list.
fn asked(place: &Place, channel: &ChannelId, name: &str, voice: bool, now: Option<i64>) -> Asked {
    let asks = place.asks(channel, voice, now);
    let heard = match (asks.muted, asks.mentions, asks.unread) {
        (true, mentions @ 1.., _) => Some(Sentence::ChannelMutedMentions(name.to_owned(), mentions)),
        (false, mentions @ 1.., _) => Some(Sentence::ChannelMentions(name.to_owned(), mentions)),
        (false, 0, true) => Some(Sentence::ChannelUnread(name.to_owned())),
        (_, 0, _) => None,
    };
    Asked { unread: asks.unread, mentions: asks.mentions, faint: asks.muted, heard }
}

/// Who is writing in a channel's timeline, as one sentence; nothing while it is the one open, which says so itself.
fn typing(place: &Place, timeline: &terms::TimelineId, open: bool, window: &Window) -> SharedString {
    if open {
        return SharedString::default();
    }
    let words = window.words();
    place
        .typing(timeline, window.now())
        .map(|typers| match typers {
            Typers::One(name) => words.say(&Sentence::OneTyping(name)),
            Typers::Two(first, second) => words.say(&Sentence::TwoTyping(first, second)),
            Typers::Several => words.phrase(Phrase::SeveralTyping).into_owned(),
        })
        .map(said)
        .unwrap_or_default()
}

/// A row with nothing set but its kind.
fn plain(kind: PaneKind) -> PaneRowView {
    PaneRowView {
        kind,
        name: SharedString::default(),
        label: SharedString::default(),
        tip: SharedString::default(),
        glyph: PaneGlyph::Hash,
        selected: false,
        unread: false,
        joined: false,
        faint: false,
        count: SharedString::default(),
        voice_users: SharedString::default(),
        voice_limit: SharedString::default(),
        folded: false,
        can_create: false,
        create_label: SharedString::default(),
        has_menu: false,
        menu_open: false,
        can_invite: false,
        invite_label: SharedString::default(),
        can_edit: false,
        edit_label: SharedString::default(),
        inset: false,
        movable: false,
        key: SharedString::default(),
        typing: SharedString::default(),
        seats: ModelRc::default(),
        people: ModelRc::default(),
        faces: ModelRc::default(),
        more: SharedString::default(),
    }
}

/// A row that never moves and has no seats.
fn fixed(view: PaneRowView, does: Does) -> Built {
    Built { view, seats: Vec::new(), faces: Vec::new(), row: Row { does, seats: Vec::new(), at: None } }
}

/// The row that opens the list of threads.
fn talk(roll: Roll, name: Phrase, unread: u32, place: &Place, window: &Window) -> (PaneRowView, Does) {
    let words = window.words();
    let mut row = plain(PaneKind::Talk);
    row.name = phrase(words, name);
    row.glyph = match roll {
        Roll::Threads => PaneGlyph::Threads,
    };
    row.selected = place.marked() == Some(Marked::Roll(roll));
    row.unread = unread > 0;
    row.count = if unread > 0 { said(unread.to_string()) } else { SharedString::default() };
    if unread > 0 {
        row.label = said(words.say(&Sentence::UnreadCount(words.phrase(name).into_owned(), unread)));
    }
    (row, Does::Show(roll))
}

/// Sets the buttons at the end of the row of `key` and whether its menu is open, `menu_on` being the row whose is.
fn buttons(row: &mut PaneRowView, window: &Window, place: &Place, key: &ListKey, menu_on: Option<&ListKey>) {
    let words = window.words();
    let shown = window.list_buttons(place.id(), key);
    row.menu_open = menu_on == Some(key);
    row.can_invite = shown.contains(&ListButton::Invite);
    row.invite_label = phrase(words, Phrase::InviteMembers);
    row.can_edit = shown.contains(&ListButton::Settings);
    row.edit_label = phrase(
        words,
        match key {
            ListKey::Channel(_) => Phrase::ChannelSettings,
            ListKey::Category(_) => Phrase::EditCategory,
        },
    );
}

impl Seat {
    /// The seat of `tile`, listed under `channel` where it is under one.
    fn of(tile: &screens::Tile, channel: Option<&ChannelId>) -> Seat {
        Seat { user_id: tile.user_id.clone(), channel: channel.cloned(), elsewhere: tile.elsewhere }
    }
}

/// `person`'s picture, as the list draws it.
fn person_picture(place: &Place, held: &Held, palette: &Palette, person: &screens::Tile) -> AvatarView {
    let picture = person.user_id.as_ref().and_then(|user_id| place.picture_of(user_id));
    person_avatar(
        &person.name,
        Colouring::Called(person.colour),
        picture,
        false,
        palette,
        &mut held.pictures.borrow_mut(),
    )
}

/// Someone listed in a voice channel, or among a folded row's faces, as Slint draws them.
fn seat_view(window: &Window, place: &Place, held: &Held, palette: &Palette, seat: &screens::Tile) -> SeatView {
    let words = window.words();
    let mut said_as = seat.said(words);
    if seat.camera != screens::CameraSeen::Off {
        said_as.push_str(", ");
        said_as.push_str(&words.phrase(Phrase::CameraOn));
    }
    if seat.elsewhere {
        said_as.push_str(", ");
        said_as.push_str(&words.phrase(Phrase::OtherDevice));
    }
    SeatView {
        name: said(&seat.name),
        label: said(said_as),
        face: face(person_picture(place, held, palette, seat), None),
        ringed: seat.ringed(),
        heard: seat.own() || seat.ringed(),
        elsewhere: seat.elsewhere,
        elsewhere_label: phrase(words, Phrase::OtherDevice),
        marks: ModelRc::new(VecModel::from(
            seat.seat_marks().into_iter().map(|mark| mark_view(words, mark)).collect::<Vec<_>>(),
        )),
        who: seat.user_id.as_ref().map(|user_id| said(user_id.as_str())).unwrap_or_default(),
    }
}

/// The rows of the channel list of `place`.
#[expect(clippy::too_many_lines, reason = "every kind of row the list draws, each as the canvas has it")]
fn channel_rows(window: &Window, place: &Place, held: &Held) -> Vec<Built> {
    let words = window.words();
    let wall = window.wall();
    let marked = place.marked();
    let joinable = place.panel() != Panel::Lost;
    let manages = place.manages_channels();
    let palette = palette(held);
    let menu_on = window.list_menu().filter(|open| open.menu.place == place.id()).map(|open| open.menu.key);
    let mut rows = Vec::new();
    if place.offers_threads() {
        let (row, what) = talk(Roll::Threads, Phrase::Threads, place.threads_unread(), place, window);
        rows.push(fixed(row, what));
    }
    let Some(Lobby::Ready(listed)) = place.lobby() else { return rows };
    if !rows.is_empty() {
        rows.push(fixed(plain(PaneKind::Rule), Does::Nothing));
    }
    if listed.categories.is_empty() && manages {
        let mut row = plain(PaneKind::CreateCategory);
        row.name = phrase(words, Phrase::CreateCategory);
        row.label = phrase(words, Phrase::CreateCategory);
        rows.push(fixed(row, Does::MakeCategory));
        return rows;
    }
    let mut inset = false;
    let mut moving = 0;
    for pane_row in place.pane_rows(window.wall()) {
        let at = pane_row.key().is_some().then(|| {
            moving += 1;
            moving - 1
        });
        let mut push = |view: PaneRowView, does: Does, seats: Vec<(SeatView, Seat)>| {
            let (seats, does_seats) = seats.into_iter().unzip();
            rows.push(Built { view, seats, faces: Vec::new(), row: Row { does, seats: does_seats, at } });
        };
        match pane_row {
            PaneRow::Category(category, fold) => {
                let mut row = plain(PaneKind::Category);
                inset = true;
                row.name = said(&category.name);
                row.label = said(&category.name);
                row.folded = fold == Fold::Folded;
                row.can_create = manages;
                row.create_label = said(words.say(&Sentence::CreateChannelIn(category.name.clone())));
                row.has_menu = manages;
                buttons(&mut row, window, place, &ListKey::Category(category.id.clone()), menu_on.as_ref());
                push(row, Does::Category(category.id.clone()), Vec::new());
            }
            PaneRow::Text(channel, sight) => {
                let open = marked == Some(Marked::Channel(channel.id.clone()));
                let asked = asked(place, &channel.id, &channel.name, false, wall);
                let mut row = plain(PaneKind::Text);
                row.name = said(&channel.name);
                row.label = asked.heard.as_ref().map(|heard| said(words.say(heard))).unwrap_or_default();
                row.glyph = if sight == Sight::Private { PaneGlyph::HashLock } else { PaneGlyph::Hash };
                row.selected = open;
                row.unread = asked.unread;
                row.faint = asked.faint;
                row.count = if asked.mentions > 0 { said(asked.mentions.to_string()) } else { SharedString::default() };
                row.has_menu = true;
                row.inset = inset;
                row.typing = typing(place, &channel.timeline, open, window);
                buttons(&mut row, window, place, &ListKey::Channel(channel.id.clone()), menu_on.as_ref());
                push(row, if joinable { Does::OpenText(channel.id.clone()) } else { Does::Nothing }, Vec::new());
            }
            PaneRow::Link(channel, sight) => {
                let mut row = plain(PaneKind::Text);
                row.name = said(&channel.name);
                row.glyph = if sight == Sight::Private { PaneGlyph::LinkLock } else { PaneGlyph::Link };
                row.has_menu = true;
                row.inset = inset;
                buttons(&mut row, window, place, &ListKey::Channel(channel.id.clone()), menu_on.as_ref());
                push(row, Does::OpenLink(channel.id.clone()), Vec::new());
            }
            PaneRow::Voice(channel, sight, fold) => {
                let seats = place.seats(channel);
                let elsewhere = seats.iter().any(|seat| seat.elsewhere);
                let here = place.call().is_some_and(|call| call.live() && call.channel.id == channel.id);
                let asked = asked(place, &channel.id, &channel.name, true, wall);
                let shown = marked == Some(Marked::Channel(channel.id.clone()));
                let tip = if here {
                    words.say(&Sentence::OpenChannel(channel.name.clone()))
                } else if elsewhere {
                    words.phrase(Phrase::SwitchHere).to_string()
                } else {
                    words.say(&Sentence::JoinChannel(channel.name.clone()))
                };
                let mut row = plain(PaneKind::Voice);
                row.name = said(&channel.name);
                row.label = asked.heard.as_ref().map(|heard| said(words.say(heard))).unwrap_or_default();
                row.tip = said(tip);
                row.glyph = if sight == Sight::Private { PaneGlyph::VolumeLock } else { PaneGlyph::Volume };
                row.selected = shown;
                row.joined = here;
                if let Some(count) = place.voice_count(channel) {
                    row.voice_users = said(format!("{:02}", count.users));
                    row.voice_limit = said(format!("{:02}", count.limit));
                }
                row.unread = asked.unread;
                row.faint = asked.faint;
                row.count = if asked.mentions > 0 { said(asked.mentions.to_string()) } else { SharedString::default() };
                row.has_menu = true;
                row.inset = inset;
                row.typing = typing(place, &channel.timeline, shown, window);
                buttons(&mut row, window, place, &ListKey::Channel(channel.id.clone()), menu_on.as_ref());
                let does = if joinable { Does::Join(channel.id.clone()) } else { Does::Nothing };
                let under = if fold == Fold::Open {
                    seats
                        .iter()
                        .map(|seat| (seat_view(window, place, held, &palette, seat), Seat::of(seat, Some(&channel.id))))
                        .collect()
                } else {
                    Vec::new()
                };
                push(row, does, under);
            }
            PaneRow::Faces(faces) => {
                let (mut row, under) = (plain(PaneKind::Faces), faces.of.clone());
                row.inset = matches!(under, ListKey::Channel(_));
                row.label = said(faces.people.iter().map(|person| person.name.as_str()).collect::<Vec<_>>().join(", "));
                if faces.more > 0 {
                    row.more = said(words.say(&Sentence::MoreCount(faces.more)));
                }
                let people: Vec<(SeatView, Seat)> = faces
                    .people
                    .iter()
                    .map(|person| (seat_view(window, place, held, &palette, person), Seat::of(person, None)))
                    .collect();
                let pictures =
                    faces.people.iter().map(|person| person_picture(place, held, &palette, person)).collect();
                rows.push(Built {
                    view: row,
                    seats: people.iter().map(|(view, _)| view.clone()).collect(),
                    faces: pictures,
                    row: Row {
                        does: Does::Faces(under),
                        seats: people.into_iter().map(|(_, seat)| seat).collect(),
                        at,
                    },
                });
            }
        }
    }
    rows
}

/// A seat's mark as Slint draws it: its kind, whether a moderator's red, its tooltip, and the Live pill's word.
fn mark_view(words: &words::Words, mark: screens::SeatMark) -> SeatMarkView {
    let kind = match mark {
        screens::SeatMark::Camera => SeatMarkKind::Camera,
        screens::SeatMark::Muted { .. } => SeatMarkKind::Muted,
        screens::SeatMark::Deafened { .. } => SeatMarkKind::Deafened,
        screens::SeatMark::Live => SeatMarkKind::Live,
    };
    SeatMarkView {
        kind,
        moderated: mark.moderated(),
        tip: said(words.phrase(mark.tip())),
        word: mark.word().map(|word| said(words.phrase(word))).unwrap_or_default(),
    }
}

/// The order of the list of `place` as a drag and the keys change it, while this account may move a row: whether each
/// row that moves may go somewhere, and the order beside them, reusing `kept`'s list while it is the same.
fn order(place: &Place, now: Option<i64>, kept: Option<Order>) -> (Vec<bool>, Option<Order>) {
    let Some(Lobby::Ready(listed)) = place.lobby().filter(|_| place.manages_channels()) else {
        return (Vec::new(), None);
    };
    let keys: Vec<ListKey> = place.pane_rows(now).iter().filter_map(PaneRow::key).collect();
    let list = match kept {
        Some(kept) if kept.list == *listed => kept.list,
        Some(_) | None => listed.clone(),
    };
    let order = Order { list, keys };
    let count = order.keys.len();
    let movable: Vec<bool> = (0..count)
        .map(|from| (0..=count).filter_map(|gap| order.moved(from, gap)).any(|moved| place.may_move(&moved)))
        .collect();
    let order = movable.iter().any(|movable| *movable).then_some(order);
    (movable, order)
}

/// What the pane says in the list's place while there is no list.
fn quiet(panel: Panel) -> Phrase {
    match panel {
        Panel::NotAnswering { .. } => Phrase::PaneNotAnswering,
        Panel::Connecting => Phrase::PaneConnecting,
        Panel::KeyChanged => Phrase::PaneNotConnected,
        Panel::SignedOut
        | Panel::Deleted
        | Panel::NewPassword
        | Panel::Channels
        | Panel::Discussion
        | Panel::Threads
        | Panel::Call
        | Panel::Settings
        | Panel::Account
        | Panel::Lost => Phrase::PaneSignedOut,
    }
}

/// The update notice at the foot.
fn update(window: &Window) -> UpdateCardView {
    let words = window.words();
    let Some(notice) = window.update_notice() else {
        return UpdateCardView {
            shown: false,
            said: SharedString::default(),
            progress: -1.0,
            restart: SharedString::default(),
            failed: false,
        };
    };
    UpdateCardView {
        shown: true,
        said: phrase(words, notice.phrase()),
        progress: match notice {
            UpdateNotice::Downloading(percent) => f32::from(percent.get()),
            UpdateNotice::Ready(_) | UpdateNotice::Failed => -1.0,
        },
        restart: if notice == UpdateNotice::Ready(RestartOffer::Offered) {
            phrase(words, Phrase::UpdateRestart)
        } else {
            SharedString::default()
        },
        failed: notice == UpdateNotice::Failed,
    }
}

/// Sets the pane of `window`.
pub(super) fn show(window: &Window, ui: &AppWindow, held: &Held) {
    let words = window.words();
    let mut kept = held.placed.pane.borrow_mut();
    let view = match window.open() {
        None => {
            kept.place = None;
            kept.rows.clear();
            kept.order = None;
            let Kept { model, keys, .. } = &mut *kept;
            super::keyed(model, keys, std::iter::empty());
            PaneView { rows: ModelRc::from(kept.model.clone()), ..PaneView::default() }
        }
        Some(place) => {
            let lobby_shown = matches!(
                place.panel(),
                Panel::Channels
                    | Panel::Discussion
                    | Panel::Threads
                    | Panel::Call
                    | Panel::Settings
                    | Panel::Account
                    | Panel::Lost
            ) && place.lobby().is_some();
            let mut built = Vec::new();
            let (mut note, mut failure, mut retry, mut empty) =
                (SharedString::default(), SharedString::default(), SharedString::default(), SharedString::default());
            if lobby_shown {
                match place.lobby() {
                    Some(Lobby::Failed(failed)) => {
                        failure = said(words.say(&words::failure::said(failed)));
                        retry = phrase(words, Phrase::TryAgain);
                    }
                    Some(Lobby::Ready(listed)) => {
                        built = channel_rows(window, place, held);
                        if built.is_empty() && !(listed.categories.is_empty() && place.manages_channels()) {
                            empty = phrase(words, Phrase::NoChannelsYet);
                        }
                    }
                    Some(Lobby::Loading) | None => {}
                }
            } else {
                note = phrase(words, quiet(place.panel()));
            }
            let (movable, order) = order(place, window.wall(), kept.order.take());
            kept.order = order;
            kept.place = Some(place.id());
            kept.joinable = place.panel() != Panel::Lost;
            while kept.seats.len() < built.len() {
                kept.seats.push(Rc::new(VecModel::default()));
                kept.faces.push(Rc::new(VecModel::default()));
            }
            let mut views = Vec::with_capacity(built.len());
            kept.rows.clear();
            for (index, Built { mut view, seats, faces, row }) in built.into_iter().enumerate() {
                view.movable = row.at.and_then(|at| movable.get(at).copied()).unwrap_or(false);
                if view.movable {
                    let key = row.at.and_then(|at| kept.order.as_ref()?.keys.get(at));
                    view.key = key.map(|key| said(key.spelled())).unwrap_or_default();
                }
                if let Some(model) = kept.seats.get(index).filter(|_| !seats.is_empty()) {
                    super::rows(model, seats);
                    if view.kind == PaneKind::Faces {
                        view.people = ModelRc::from(model.clone());
                    } else {
                        view.seats = ModelRc::from(model.clone());
                    }
                }
                if let Some(model) = kept.faces.get(index).filter(|_| !faces.is_empty()) {
                    super::rows(model, faces);
                    view.faces = ModelRc::from(model.clone());
                }
                views.push((row.does.clone(), view));
                kept.rows.push(row);
            }
            let Kept { model, keys, .. } = &mut *kept;
            super::keyed(model, keys, views);
            let banner = place.banner().map(|picture| {
                let faint = false;
                held.pictures.borrow_mut().slot(&Painted::Picture { picture, radius: design::Radius::None, faint })
            });
            let pills = window.pane_pills(place);
            let top_pill = new_pill::drawn(&mut kept.pills[0], pills.top.as_ref());
            let bottom_pill = new_pill::drawn(&mut kept.pills[1], pills.bottom.as_ref());
            PaneView {
                name: said(place.server().shown()),
                bannered: banner.is_some(),
                banner: banner.unwrap_or_default(),
                header_open: window.menu().is_some_and(|(menu, _)| {
                    menu.place == place.id() && matches!(menu.from, MenuFrom::Header | MenuFrom::Popout)
                }),
                rows: ModelRc::from(kept.model.clone()),
                list_label: phrase(words, Phrase::ChannelsInOrder),
                note,
                failure,
                retry,
                empty,
                update: update(window),
                new_word: phrase(words, Phrase::NewMessages),
                top_pill,
                bottom_pill,
            }
        }
    };
    let global = ui.global::<Pane<'_>>();
    super::update(&global.get_view(), view, |now| global.set_view(now));
}

/// The place and what the row at `index` does.
fn row_at(held: &Held, index: i32) -> Option<(PlaceId, Does)> {
    let kept = held.placed.pane.borrow();
    let at = usize::try_from(index).ok()?;
    Some((kept.place?, kept.rows.get(at)?.does.clone()))
}

/// The place and what the seat `seat` under the row at `index` does.
fn seat_at(held: &Held, index: i32, seat: i32) -> Option<(PlaceId, Seat)> {
    let kept = held.placed.pane.borrow();
    let (at, seat) = (usize::try_from(index).ok()?, usize::try_from(seat).ok()?);
    Some((kept.place?, kept.rows.get(at)?.seats.get(seat)?.clone()))
}

/// The row a drag carries.
fn carried(data: &DataTransfer) -> Option<Rc<ListKey>> {
    data.user_data()?.downcast::<ListKey>().ok()
}

/// The place and the move of the row `key` into the gap above the row at `index`, or below it where `below`, where
/// the list takes it.
fn drop_at(held: &Held, key: &ListKey, index: i32, below: bool) -> Option<(PlaceId, Moved<ListKey>)> {
    let kept = held.placed.pane.borrow();
    let at = kept.rows.get(usize::try_from(index).ok()?)?.at?;
    let moved = kept.order.as_ref()?.allowed(key, at + usize::from(below))?;
    Some((kept.place?, moved))
}

/// The place and the move one place up, or down where `down`, of the row at `index`, where the list takes it.
fn step_at(held: &Held, index: i32, down: bool) -> Option<(PlaceId, Moved<ListKey>)> {
    let kept = held.placed.pane.borrow();
    let at = kept.rows.get(usize::try_from(index).ok()?)?.at?;
    let order = kept.order.as_ref()?;
    let gap = if down { Some(at + 2).filter(|gap| *gap <= order.keys.len()) } else { at.checked_sub(1) }?;
    let moved = order.allowed(order.keys.get(at)?, gap)?;
    Some((kept.place?, moved))
}

/// The pane's own callbacks.
pub(super) fn wire(ui: &AppWindow, send: &Send, held: &Rc<Held>) {
    let global = ui.global::<Pane<'_>>();
    let (sent, kept) = (send.clone(), held.clone());
    global.on_header(move || {
        if let Some(id) = kept.placed.pane.borrow().place {
            sent(WindowMessage::Menu(id, MenuFrom::Popout));
        }
    });
    let (sent, kept) = (send.clone(), held.clone());
    global.on_header_menu(move || {
        if let Some(id) = kept.placed.pane.borrow().place {
            sent(WindowMessage::Menu(id, MenuFrom::Header));
        }
    });
    let (sent, kept) = (send.clone(), held.clone());
    global.on_pressed(move |index| {
        let Some((id, does)) = row_at(&kept, index) else { return };
        let at = |message: PlaceMessage| WindowMessage::At(id, message);
        match does {
            Does::Nothing => {}
            Does::Category(category) => sent(at(PlaceMessage::Lobby(LobbyMessage::Fold(category)))),
            Does::MakeCategory => sent(WindowMessage::CreateCategory(id)),
            Does::OpenText(channel) => sent(at(PlaceMessage::Discussion(DiscussionMessage::Open(channel)))),
            Does::Join(channel) => sent(at(PlaceMessage::Lobby(LobbyMessage::Join(channel)))),
            Does::OpenLink(channel) => sent(WindowMessage::OpenLinkChannel(id, channel)),
            Does::Show(roll) => sent(at(PlaceMessage::Talk(TalkMessage::Show(roll)))),
            Does::Faces(_) => {}
        }
    });
    let (sent, kept) = (send.clone(), held.clone());
    global.on_seat_pressed(move |index, seat| {
        let Some((id, seat)) = seat_at(&kept, index, seat) else { return };
        let joinable = kept.placed.pane.borrow().joinable;
        match seat {
            Seat { channel: Some(channel), elsewhere: true, .. } if joinable => {
                sent(WindowMessage::At(id, PlaceMessage::Lobby(LobbyMessage::Join(channel))));
            }
            Seat { user_id: Some(user_id), .. } => sent(WindowMessage::Person(id, user_id, PersonFrom::Seat)),
            Seat { user_id: None, .. } => {}
        }
    });
    let (sent, kept) = (send.clone(), held.clone());
    global.on_seat_menu(move |index, seat| {
        if let Some((id, Seat { user_id: Some(user_id), .. })) = seat_at(&kept, index, seat) {
            sent(WindowMessage::Person(id, user_id, PersonFrom::Seat));
        }
    });
    global.on_drag_data(|key| super::settings::reorder::drag_data(ListKey::parse(&key)));
    let kept = held.clone();
    global.on_may_drop(move |data, index, below| {
        carried(&data).is_some_and(|key| drop_at(&kept, &key, index, below).is_some())
    });
    let (sent, kept) = (send.clone(), held.clone());
    global.on_dropped(move |data, index, below| {
        let Some(key) = carried(&data) else { return };
        if let Some((id, moved)) = drop_at(&kept, &key, index, below) {
            sent(WindowMessage::At(id, PlaceMessage::Lobby(LobbyMessage::Move(moved))));
        }
    });
    let (sent, kept) = (send.clone(), held.clone());
    global.on_step(move |index, down| {
        if let Some((id, moved)) = step_at(&kept, index, down) {
            sent(WindowMessage::At(id, PlaceMessage::Lobby(LobbyMessage::Move(moved))));
        }
    });
    let (sent, kept) = (send.clone(), held.clone());
    global.on_menu(move |index| {
        let Some((id, does)) = row_at(&kept, index) else { return };
        match does {
            Does::Category(category) => sent(WindowMessage::ListMenu(id, ListKey::Category(category))),
            Does::OpenText(channel) | Does::Join(channel) | Does::OpenLink(channel) => {
                sent(WindowMessage::ListMenu(id, ListKey::Channel(channel)))
            }
            Does::Nothing | Does::MakeCategory | Does::Show(_) | Does::Faces(_) => {}
        }
    });
    let (sent, kept) = (send.clone(), held.clone());
    global.on_create_in(move |index| {
        if let Some((id, Does::Category(category))) = row_at(&kept, index) {
            sent(WindowMessage::CreateChannelIn(id, category));
        }
    });
    let (sent, kept) = (send.clone(), held.clone());
    global.on_invite(move |index| {
        if let Some((id, Does::OpenText(channel) | Does::Join(channel) | Does::OpenLink(channel))) =
            row_at(&kept, index)
        {
            sent(WindowMessage::ListButton(id, ListKey::Channel(channel), ListButton::Invite));
        }
    });
    let (sent, kept) = (send.clone(), held.clone());
    global.on_edit(move |index| {
        let key = match row_at(&kept, index) {
            Some((id, Does::Category(category))) => (id, ListKey::Category(category)),
            Some((id, Does::OpenText(channel) | Does::Join(channel) | Does::OpenLink(channel))) => {
                (id, ListKey::Channel(channel))
            }
            Some((_, Does::Nothing | Does::MakeCategory | Does::Show(_) | Does::Faces(_))) | None => return,
        };
        sent(WindowMessage::ListButton(key.0, key.1, ListButton::Settings));
    });
    let (sent, kept) = (send.clone(), held.clone());
    global.on_list_menu(move || {
        if let Some(id) = kept.placed.pane.borrow().place {
            sent(WindowMessage::Menu(id, MenuFrom::Pane));
        }
    });
    let (sent, kept) = (send.clone(), held.clone());
    global.on_retry(move || {
        if let Some(id) = kept.placed.pane.borrow().place {
            sent(WindowMessage::At(id, PlaceMessage::Lobby(LobbyMessage::Retry)));
        }
    });
    let sent = send.clone();
    global.on_restart(move || sent(WindowMessage::Update(UpdateMessage::Restart)));
    let sent = send.clone();
    global.on_scrolled(move |scrolled, lead, view| sent(WindowMessage::PaneScrolled { scrolled, lead, view }));
}
