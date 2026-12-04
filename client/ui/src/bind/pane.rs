//! The open server's pane: its name, its channel list with the people in its voice channels, the update notice and
//! the account strip.

use super::Held;
use super::place_held::{Colouring, face, palette, person_avatar, phrase, said};
use crate::{AppWindow, Pane, PaneGlyph, PaneKind, PaneRowView, PaneView, SeatView, Send, StripView, UpdateCardView};
use screens::{
    CallMessage, ChannelList, DiscussionMessage, Fold, ListButton, ListKey, Lobby, LobbyMessage, Marked, MenuFrom,
    Moved, PaneRow, Panel, PersonFrom, Place, PlaceId, PlaceMessage, RestartOffer, Roll, Sight, TalkMessage,
    UpdateMessage, UpdateNotice, Window, WindowMessage,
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
    /// A text channel opens.
    OpenText(ChannelId),
    /// A voice channel is joined.
    Join(ChannelId),
    /// A list of conversations or threads opens.
    Show(Roll),
}

/// What a seat under a voice channel does when it is pressed or asked for its menu: its person's popover opens; the
/// seat of another device takes the seat back.
#[derive(Clone, Debug)]
struct Seat {
    user_id: Option<MemberId>,
    channel: ChannelId,
    elsewhere: bool,
}

/// What a row of the list does, what its seats do, and where it stands among the rows that move.
#[derive(Clone, Debug)]
struct Row {
    does: Does,
    seats: Vec<Seat>,
    /// Its place among the rows a drag or a key moves; none for a row that never moves.
    at: Option<usize>,
}

/// A row of the list as Slint draws it, with its seats, and what it does.
struct Built {
    view: PaneRowView,
    seats: Vec<SeatView>,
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
    /// The seats each row shows, by its place, kept so a row whose seats are unchanged is not drawn again.
    seats: Vec<Rc<VecModel<SeatView>>>,
    /// The list's order, while this account may change it.
    order: Option<Order>,
    /// Whether the server's channel menu may open (a lost connection joins nothing).
    joinable: bool,
    /// The account's id, for its popover.
    me: Option<MemberId>,
    /// The server whose call the strip's toggles reach, while that call is joined.
    call: Option<PlaceId>,
    /// The rows the view reads.
    model: Rc<VecModel<PaneRowView>>,
    /// Which row each of `model`'s is, so a row keeps its place in Slint as rows come and go around it.
    keys: Vec<Does>,
}

impl Kept {
    /// An empty pane.
    pub(super) fn new() -> Kept {
        Kept {
            place: None,
            rows: Vec::new(),
            seats: Vec::new(),
            order: None,
            joinable: false,
            me: None,
            call: None,
            model: Rc::new(VecModel::default()),
            keys: Vec::new(),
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
fn asked(place: &Place, channel: &ChannelId, name: &str, open: bool, now: Option<i64>) -> Asked {
    let standing = place.channel_standing(channel).unwrap_or_default();
    let muted = now.is_some_and(|now| place.channel_muted(channel, now));
    let unread = standing.unread > 0 && !muted && !open;
    let heard = match (muted, standing.mentions, unread) {
        (true, mentions @ 1.., _) => Some(Sentence::ChannelMutedMentions(name.to_owned(), mentions)),
        (false, mentions @ 1.., _) => Some(Sentence::ChannelMentions(name.to_owned(), mentions)),
        (false, 0, true) => Some(Sentence::ChannelUnread(name.to_owned())),
        (_, 0, _) => None,
    };
    Asked { unread, mentions: standing.mentions, faint: muted, heard }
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
        spaced: false,
        seats: ModelRc::default(),
    }
}

/// A row that never moves and has no seats.
fn fixed(view: PaneRowView, does: Does) -> Built {
    Built { view, seats: Vec::new(), row: Row { does, seats: Vec::new(), at: None } }
}

/// The row that opens a list of conversations or threads.
fn talk(roll: Roll, name: Phrase, unread: u32, place: &Place, window: &Window) -> (PaneRowView, Does) {
    let words = window.words();
    let mut row = plain(PaneKind::Talk);
    row.name = phrase(words, name);
    row.glyph = match roll {
        Roll::Conversations => PaneGlyph::Conversations,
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
    if place.offers_conversations() {
        let (row, what) =
            talk(Roll::Conversations, Phrase::DirectMessages, place.conversations_unread(), place, window);
        rows.push(fixed(row, what));
    }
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
    for (at, pane_row) in place.pane_rows().into_iter().enumerate() {
        let mut push = |view: PaneRowView, does: Does, seats: Vec<(SeatView, Seat)>| {
            let (seats, does_seats) = seats.into_iter().unzip();
            rows.push(Built { view, seats, row: Row { does, seats: does_seats, at: Some(at) } });
        };
        match pane_row {
            PaneRow::Category(category, fold) => {
                let mut row = plain(PaneKind::Category);
                row.spaced = inset;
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
                let asked = asked(place, &channel.id, &channel.name, open, wall);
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
                buttons(&mut row, window, place, &ListKey::Channel(channel.id.clone()), menu_on.as_ref());
                push(row, if joinable { Does::OpenText(channel.id.clone()) } else { Does::Nothing }, Vec::new());
            }
            PaneRow::Voice(channel, sight) => {
                let seats = place.seats(channel);
                let elsewhere = seats.iter().any(|seat| seat.elsewhere);
                let here = place.call().is_some_and(|call| call.live() && call.channel.id == channel.id);
                let open = place.call_chat().is_some_and(|open| open.owner.channel() == Some(&channel.id));
                let asked = asked(place, &channel.id, &channel.name, open, wall);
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
                row.unread = asked.unread;
                row.faint = asked.faint;
                row.count = if asked.mentions > 0 { said(asked.mentions.to_string()) } else { SharedString::default() };
                row.has_menu = true;
                row.inset = inset;
                buttons(&mut row, window, place, &ListKey::Channel(channel.id.clone()), menu_on.as_ref());
                let does = if joinable { Does::Join(channel.id.clone()) } else { Does::Nothing };
                let mut under = Vec::new();
                for seat in seats {
                    let mut said_as = seat.said(words);
                    if seat.camera != screens::CameraSeen::Off {
                        said_as.push_str(", ");
                        said_as.push_str(&words.phrase(Phrase::CameraOn));
                    }
                    if seat.elsewhere {
                        said_as.push_str(", ");
                        said_as.push_str(&words.phrase(Phrase::OtherDevice));
                    }
                    let picture = seat.user_id.as_ref().and_then(|user_id| place.picture_of(user_id));
                    let avatar = person_avatar(
                        &seat.name,
                        Colouring::Called(seat.colour),
                        picture,
                        false,
                        &palette,
                        &mut held.pictures.borrow_mut(),
                    );
                    let view = SeatView {
                        name: said(&seat.name),
                        label: said(said_as),
                        face: face(avatar, None),
                        ringed: seat.ringed(),
                        heard: seat.own() || seat.ringed(),
                        elsewhere: seat.elsewhere,
                        elsewhere_label: phrase(words, Phrase::OtherDevice),
                        camera: seat.camera != screens::CameraSeen::Off,
                        sharing: seat.sharing,
                        muted: seat.muted,
                        deafened: seat.deafened,
                        who: seat.user_id.as_ref().map(|user_id| said(user_id.as_str())).unwrap_or_default(),
                    };
                    let does =
                        Seat { user_id: seat.user_id.clone(), channel: channel.id.clone(), elsewhere: seat.elsewhere };
                    under.push((view, does));
                }
                push(row, does, under);
            }
        }
    }
    rows
}

/// The order of the list of `place` as a drag and the keys change it, while this account may move a row: whether each
/// row that moves may go somewhere, and the order beside them, reusing `kept`'s list while it is the same.
fn order(place: &Place, kept: Option<Order>) -> (Vec<bool>, Option<Order>) {
    let Some(Lobby::Ready(listed)) = place.lobby().filter(|_| place.manages_channels()) else {
        return (Vec::new(), None);
    };
    let keys: Vec<ListKey> = place.pane_rows().iter().map(PaneRow::key).collect();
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
        | Panel::Conversations
        | Panel::Call
        | Panel::Settings
        | Panel::Account
        | Panel::Lost => Phrase::PaneSignedOut,
    }
}

/// The account strip: the signed-in account, and the toggles of the call it is in or the next one's.
fn strip(window: &Window, place: &Place, held: &Held) -> (StripView, Option<PlaceId>) {
    let words = window.words();
    let name = place.shown().unwrap_or_default();
    let line = window.account_line(place.id());
    let colouring = place.own_colour().map_or(Colouring::Plain, Colouring::Called);
    let picture = place.me().and_then(|me| place.picture_of(me));
    let avatar = person_avatar(name, colouring, picture, false, &palette(held), &mut held.pictures.borrow_mut());
    let calling = window.places().iter().find(|place| place.calling()).unwrap_or(place);
    let live = calling.call().filter(|call| call.live());
    let state = live.map_or_else(|| window.next_call(), |call| call.state());
    let muted = state.mic_muted || state.deafened;
    let status = line.map(|line| words.phrase(line.phrase()));
    let strip = StripView {
        face: face(avatar, line),
        name: said(name),
        label: said(status.as_ref().map_or_else(|| name.to_string(), |status| format!("{name}, {status}"))),
        status: status.map(said).unwrap_or_default(),
        can_open: place.me().is_some(),
        muted,
        mute_label: phrase(words, if muted { Phrase::UnmuteMic } else { Phrase::MuteMic }),
        deafened: state.deafened,
        deafen_label: phrase(words, if state.deafened { Phrase::UndeafenSelf } else { Phrase::DeafenSelf }),
    };
    (strip, live.filter(|call| call.joined()).map(|_| calling.id()))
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
                    | Panel::Conversations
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
            let (strip, call) = strip(window, place, held);
            let (movable, order) = order(place, kept.order.take());
            kept.order = order;
            kept.place = Some(place.id());
            kept.joinable = place.panel() != Panel::Lost;
            kept.me = place.me().cloned();
            kept.call = call;
            while kept.seats.len() < built.len() {
                kept.seats.push(Rc::new(VecModel::default()));
            }
            let mut views = Vec::with_capacity(built.len());
            kept.rows.clear();
            for (index, Built { mut view, seats, row }) in built.into_iter().enumerate() {
                view.movable = row.at.and_then(|at| movable.get(at).copied()).unwrap_or(false);
                if view.movable {
                    let key = row.at.and_then(|at| kept.order.as_ref()?.keys.get(at));
                    view.key = key.map(|key| said(key.spelled())).unwrap_or_default();
                }
                if let Some(model) = kept.seats.get(index).filter(|_| !seats.is_empty()) {
                    super::rows(model, seats);
                    view.seats = ModelRc::from(model.clone());
                }
                views.push((row.does.clone(), view));
                kept.rows.push(row);
            }
            let Kept { model, keys, .. } = &mut *kept;
            super::keyed(model, keys, views);
            PaneView {
                name: said(place.server().shown()),
                header_open: window
                    .menu()
                    .is_some_and(|(menu, _)| menu.place == place.id() && menu.from == MenuFrom::Header),
                rows: ModelRc::from(kept.model.clone()),
                list_label: phrase(words, Phrase::ChannelsInOrder),
                note,
                failure,
                retry,
                empty,
                strip,
                update: update(window),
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
            Does::Show(roll) => sent(at(PlaceMessage::Talk(TalkMessage::Show(roll)))),
        }
    });
    let (sent, kept) = (send.clone(), held.clone());
    global.on_seat_pressed(move |index, seat| {
        let Some((id, seat)) = seat_at(&kept, index, seat) else { return };
        let joinable = kept.placed.pane.borrow().joinable;
        match seat {
            Seat { channel, elsewhere: true, .. } if joinable => {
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
            Does::OpenText(channel) | Does::Join(channel) => {
                sent(WindowMessage::ListMenu(id, ListKey::Channel(channel)))
            }
            Does::Nothing | Does::MakeCategory | Does::Show(_) => {}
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
        if let Some((id, Does::OpenText(channel) | Does::Join(channel))) = row_at(&kept, index) {
            sent(WindowMessage::ListButton(id, ListKey::Channel(channel), ListButton::Invite));
        }
    });
    let (sent, kept) = (send.clone(), held.clone());
    global.on_edit(move |index| {
        let key = match row_at(&kept, index) {
            Some((id, Does::Category(category))) => (id, ListKey::Category(category)),
            Some((id, Does::OpenText(channel) | Does::Join(channel))) => (id, ListKey::Channel(channel)),
            Some((_, Does::Nothing | Does::MakeCategory | Does::Show(_))) | None => return,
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
    let (sent, kept) = (send.clone(), held.clone());
    global.on_account(move || {
        let pane = kept.placed.pane.borrow();
        if let (Some(id), Some(me)) = (pane.place, pane.me.clone()) {
            sent(WindowMessage::Person(id, me, PersonFrom::AccountBar));
        }
    });
    let (sent, kept) = (send.clone(), held.clone());
    global.on_mute(move || match kept.placed.pane.borrow().call {
        Some(id) => sent(WindowMessage::At(id, PlaceMessage::Call(CallMessage::ToggleMute))),
        None => sent(WindowMessage::NextMute),
    });
    let (sent, kept) = (send.clone(), held.clone());
    global.on_deafen(move || match kept.placed.pane.borrow().call {
        Some(id) => sent(WindowMessage::At(id, PlaceMessage::Call(CallMessage::ToggleDeafen))),
        None => sent(WindowMessage::NextDeafen),
    });
    let sent = send.clone();
    global.on_restart(move || sent(WindowMessage::Update(UpdateMessage::Restart)));
}
