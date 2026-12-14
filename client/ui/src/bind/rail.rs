//! The rail: Home, the conversations with something unread, every server's picture with its marks, and the add button.
//! `screens` decides each row, how it looks at rest and under the pointer, what it counts and says and where the rail
//! scrolls; this maps those values onto the view.

use super::Held;
use super::new_pill;
use super::place_held::{Colouring, person_avatar, phrase, rgb, said, standing};
use crate::picture::{Painted, Pictures, WITHHELD};
use crate::{
    AppWindow, AvatarView, NewPillView, Rail, RailCall, RailCondition, RailDropMark, RailFolderLook, RailKind,
    RailLookView, RailPill, RailRowView, RailTipRowView, RailTipView, RailView, Send,
};
use choices::{Edge, FolderId};
use design::Palette;
use proto::files::FileId;
use screens::{
    CallBadge, ConversationFrom, Headcount, MenuFrom, MutedUntil, Pill, PlaceId, RailModel, RailPart, RailRow,
    RailSaid, RailTile, TileLook, TileShape, TileState, TipKind, VoiceTip, Window, WindowMessage,
};
use slint::{ComponentHandle, Model, ModelRc, SharedString, VecModel};
use std::collections::HashMap;
use std::rc::Rc;
use terms::ConversationId;
use words::{Phrase, Sentence, Words};

/// What a row of the rail is, which keeps it in Slint as rows come and go around it, and what pressing it does.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
enum Key {
    /// Home's tile.
    Home,
    /// Favourites' tile.
    Favourites,
    /// A conversation's tile.
    Conversation(PlaceId, ConversationId),
    /// The rule under the conversations.
    Divider,
    /// A server's tile, at the top or under its open folder's head.
    Server(PlaceId),
    /// A folder's tile, or its head while it is open.
    Folder(FolderId),
    /// The add button.
    Add,
}

/// The models of one tile's tooltip, kept so that its view compares equal while what it holds does.
struct Tip {
    /// Its rows, one for each kind of voice activity there is.
    rows: Rc<VecModel<RailTipRowView>>,
    /// The faces of each row, in the rows' order.
    faces: Vec<Rc<VecModel<AvatarView>>>,
}

impl Tip {
    fn new() -> Tip {
        Tip { rows: Rc::new(VecModel::default()), faces: Vec::new() }
    }
}

/// What the rail holds that Slint may not: each row's key and its tooltip's models.
pub(super) struct Kept {
    /// The rows in the rail's order.
    keys: Vec<Key>,
    /// The rows the view reads.
    items: Rc<VecModel<RailRowView>>,
    /// What each row is to a drag, in the rail's order.
    parts: Vec<Option<RailPart>>,
    /// The tooltips' models, by their row.
    tips: HashMap<Key, Tip>,
    /// The pictures of each closed folder's first four servers, by its row.
    minis: HashMap<Key, Rc<VecModel<AvatarView>>>,
    /// The row a held tile is over, with what its drop would do there, as last told the window.
    over: Option<(i32, screens::RailDrag)>,
    /// The rail has shown its rows once: a row made after that arrives, one that was there to begin with does not.
    populated: bool,
    /// The last "New" pill shown, whose edge, kind and target it keeps while it leaves.
    pill: NewPillView,
}

impl Kept {
    /// The place in the rail of the tile of conversation `conversation` at `place`, where its menu hangs.
    pub(super) fn tile_of(&self, place: PlaceId, conversation: &ConversationId) -> Option<i32> {
        let at = self.keys.iter().position(|key| *key == Key::Conversation(place, conversation.clone()))?;
        i32::try_from(at).ok()
    }

    /// The place in the rail of folder `folder`'s tile, where its menu hangs.
    pub(super) fn folder_tile(&self, folder: choices::FolderId) -> Option<i32> {
        let at = self.keys.iter().position(|key| *key == Key::Folder(folder))?;
        i32::try_from(at).ok()
    }

    /// An empty rail.
    pub(super) fn new() -> Kept {
        Kept {
            keys: Vec::new(),
            items: Rc::new(VecModel::default()),
            parts: Vec::new(),
            tips: HashMap::new(),
            minis: HashMap::new(),
            over: None,
            populated: false,
            pill: new_pill::idle(true),
        }
    }
}

/// How a tile looks in one of its states.
fn look(look: TileLook) -> RailLookView {
    RailLookView {
        squared: look.shape == TileShape::Squared,
        pill: match look.pill {
            Pill::None => RailPill::None,
            Pill::Unread => RailPill::Unread,
            Pill::Pointed => RailPill::Pointed,
            Pill::Chosen => RailPill::Chosen,
        },
    }
}

/// What a screen reader says of a tile: each part the core gives, in its order, joined by commas.
fn said_line(words: &Words, parts_said: &[RailSaid]) -> SharedString {
    let parts: Vec<String> = parts_said
        .iter()
        .map(|part| match part {
            RailSaid::Name(name) => name.clone(),
            RailSaid::Selected => words.phrase(Phrase::RailSelected).into_owned(),
            RailSaid::Mentions(count) => words.say(&Sentence::Mentions(*count)),
            RailSaid::Unread => words.phrase(Phrase::RailUnread).into_owned(),
            RailSaid::Muted => words.phrase(Phrase::RailMuted).into_owned(),
            RailSaid::Unavailable => words.phrase(Phrase::RailUnavailable).into_owned(),
            RailSaid::VoiceActivity => words.phrase(Phrase::RailVoiceActivity).into_owned(),
            RailSaid::Folder(name) => words.say(&Sentence::FolderNamed(name.clone())),
            RailSaid::Expanded => words.phrase(Phrase::RailExpanded).into_owned(),
            RailSaid::Collapsed => words.phrase(Phrase::RailCollapsed).into_owned(),
        })
        .collect();
    said(parts.join(", "))
}

/// A picture the rail shapes itself, so painted square: a file's, else what stands for it.
fn slot(picture: Option<FileId>, faint: bool, pictures: &mut Pictures) -> Option<i32> {
    picture
        .map(|picture| pictures.slot(&Painted::Picture { picture, radius: design::Radius::None, faint }))
        .filter(|slot| *slot != WITHHELD)
}

/// A server's picture, as the tile shapes it.
pub(super) fn server_face(place: &screens::Place, faint: bool, pictures: &mut Pictures) -> AvatarView {
    let name = place.server().shown();
    let slot = slot(place.picture(), faint, pictures);
    let (glyph, letters, letters_share) = standing(screens::Stand::server(name));
    AvatarView {
        name: said(name),
        letters,
        letters_share,
        glyph,
        fill: rgb(place.server().colour()),
        ink: rgb(design::readable_on(place.server().colour())),
        square: true,
        faint: if faint { design::RAIL_DIM } else { 1.0 },
        pictured: slot.is_some(),
        picture: slot.unwrap_or_default(),
    }
}

/// The picture of the other member of a conversation, as the tile shapes it.
fn conversation_face(
    window: &Window,
    place: PlaceId,
    id: &ConversationId,
    name: &str,
    palette: &Palette,
    pictures: &mut Pictures,
) -> AvatarView {
    let held = window.places().iter().find(|held| held.id() == place);
    let with = held.and_then(|held| held.conversation(id)).map(|conversation| &conversation.with);
    let (colouring, picture) = match (held, with) {
        (Some(held), Some(screens::With::Member(user_id))) => (
            Colouring::Called(screens::colour_of(
                user_id,
                held.directory().person(user_id).and_then(|person| person.colour),
            )),
            held.picture_of(user_id),
        ),
        _ => (Colouring::Plain, None),
    };
    let mut face = person_avatar(name, colouring, None, false, palette, pictures);
    let slot = slot(picture, false, pictures);
    face.pictured = slot.is_some();
    face.picture = slot.unwrap_or_default();
    face
}

/// A person of a tooltip, as a round picture.
fn tip_face(face: &screens::TipFace, palette: &Palette, pictures: &mut Pictures) -> AvatarView {
    person_avatar(&face.name, Colouring::Called(face.colour), face.picture, false, palette, pictures)
}

/// What a tile's tooltip holds, its models taken from `tip` and updated.
fn tip_view(tile: &RailTile, tip: &mut Tip, words: &Words, palette: &Palette, pictures: &mut Pictures) -> RailTipView {
    let said_of = |sentence: Sentence| said(words.say(&sentence));
    let calls: &[VoiceTip] = &tile.tip.calls;
    tip.faces.truncate(calls.len());
    while tip.faces.len() < calls.len() {
        tip.faces.push(Rc::new(VecModel::default()));
    }
    let rows: Vec<RailTipRowView> = calls
        .iter()
        .zip(&tip.faces)
        .map(|(call, faces)| {
            super::rows(faces, call.faces.iter().map(|face| tip_face(face, palette, pictures)));
            RailTipRowView {
                share: call.kind == TipKind::Share,
                faces: ModelRc::from(faces.clone()),
                more: if call.more > 0 { said_of(Sentence::MoreCount(call.more)) } else { SharedString::default() },
            }
        })
        .collect();
    super::rows(&tip.rows, rows);
    let (online, members) = match tile.tip.counts {
        Some(Headcount::Known { online, members }) => (
            said_of(Sentence::OnlineCount(u32::try_from(online).unwrap_or(u32::MAX))),
            said_of(Sentence::MemberCount(u32::try_from(members).unwrap_or(u32::MAX))),
        ),
        Some(Headcount::Loading) | None => (SharedString::default(), SharedString::default()),
    };
    RailTipView {
        name: said(&tile.tip.name),
        server: said(tile.tip.server.as_deref().unwrap_or_default()),
        muted: match tile.tip.muted {
            Some(MutedUntil::Until { at, today }) => said_of(Sentence::MutedUntil { at, today }),
            Some(MutedUntil::Forever) => phrase(words, Phrase::MutedTip),
            None => SharedString::default(),
        },
        unavailable: if tile.tip.unavailable { phrase(words, Phrase::RailDown) } else { SharedString::default() },
        unreached: said(tile.tip.unreached.as_deref().unwrap_or_default()),
        loading: tile.tip.counts == Some(Headcount::Loading),
        online,
        members,
        rows: ModelRc::from(tip.rows.clone()),
    }
}

/// A tile as the view holds it, round or squared as its two looks say.
fn tile_row(
    kind: RailKind,
    tile: &RailTile,
    avatar: AvatarView,
    place_index: i32,
    tip: RailTipView,
    words: &Words,
) -> RailRowView {
    RailRowView {
        kind,
        avatar,
        said: said_line(words, &tile.said),
        chosen: tile.rest.pill == Pill::Chosen,
        rest: look(tile.rest),
        pointed: look(tile.pointed),
        count: tile.mention.map(|count| said(count.shown())).unwrap_or_default(),
        call: match tile.call {
            None => RailCall::None,
            Some(CallBadge::Voice) => RailCall::Voice,
            Some(CallBadge::Video) => RailCall::Video,
            Some(CallBadge::Share) => RailCall::Share,
        },
        condition: match tile.state {
            TileState::Ready => RailCondition::Ready,
            TileState::Connecting => RailCondition::Connecting,
            TileState::Unavailable => RailCondition::Unavailable,
            TileState::SignedOut => RailCondition::SignedOut,
        },
        muted: false,
        leaving: false,
        arrives: false,
        place_index,
        tip,
        open: false,
        last: false,
        gap: 0.0,
        folder: RailFolderLook::default(),
        minis: ModelRc::default(),
    }
}

/// A row that holds no picture of its own: Home's, the rule's, the add button's.
fn bare(kind: RailKind, said: SharedString) -> RailRowView {
    RailRowView {
        kind,
        avatar: AvatarView { faint: 1.0, ..AvatarView::default() },
        said,
        chosen: false,
        rest: RailLookView { squared: false, pill: RailPill::None },
        pointed: RailLookView { squared: false, pill: RailPill::None },
        count: SharedString::default(),
        call: RailCall::None,
        condition: RailCondition::Ready,
        muted: false,
        leaving: false,
        arrives: false,
        place_index: 0,
        tip: RailTipView::default(),
        open: false,
        last: false,
        gap: 0.0,
        folder: RailFolderLook::default(),
        minis: ModelRc::default(),
    }
}

/// A folder's colours as the view reads them.
fn folder_look(colour: Option<proto::rules::Colour>, palette: &Palette) -> RailFolderLook {
    let accent = colour.map(|colour| {
        let [r, g, b] = colour.rgb();
        design::Rgb::new(r, g, b)
    });
    let look = palette.folder_look(accent);
    RailFolderLook {
        tile: rgb(look.tile),
        hover: rgb(look.hover),
        chosen: rgb(look.chosen),
        open: rgb(look.open),
        mini: rgb(look.mini),
        icon: rgb(look.icon),
        icon_chosen: rgb(look.icon_chosen),
    }
}

/// A server's row, at the top or under its folder's head, with its tooltip's models taken from `tips`.
fn server_row(
    window: &Window,
    id: PlaceId,
    tile: &RailTile,
    tips: &mut HashMap<Key, Tip>,
    kept: &mut Kept,
    palette: &Palette,
    pictures: &mut Pictures,
) -> (Key, RailRowView) {
    let words = window.words();
    let key = Key::Server(id);
    let mut tip = tips.remove(&key).unwrap_or_else(Tip::new);
    let shown = tip_view(tile, &mut tip, words, palette, pictures);
    kept.tips.insert(key.clone(), tip);
    let index = window.places().iter().position(|place| place.id() == id);
    let face = match index.and_then(|at| window.places().get(at)) {
        Some(place) => server_face(place, tile.state == TileState::SignedOut, pictures),
        None => AvatarView { faint: 1.0, ..AvatarView::default() },
    };
    let index = index.and_then(|at| i32::try_from(at).ok()).unwrap_or_default();
    (key, tile_row(RailKind::Server, tile, face, index, shown, words))
}

/// Every row of `model`, each with the key that names it.
fn rows(window: &Window, model: &RailModel, held: &Held, kept: &mut Kept) -> Vec<(Key, RailRowView)> {
    let words = window.words();
    let palette = super::place_held::palette(held);
    let mut pictures = held.pictures.borrow_mut();
    let mut made = Vec::with_capacity(model.rows.len());
    let mut tips = std::mem::take(&mut kept.tips);
    for row in &model.rows {
        let (key, view) = match row {
            RailRow::Home(tile) => {
                let mut tip = tips.remove(&Key::Home).unwrap_or_else(Tip::new);
                let shown = tip_view(tile, &mut tip, words, &palette, &mut pictures);
                kept.tips.insert(Key::Home, tip);
                let plain = AvatarView { faint: 1.0, ..AvatarView::default() };
                (Key::Home, tile_row(RailKind::Home, tile, plain, -1, shown, words))
            }
            RailRow::Favourites(tile) => {
                let mut tip = tips.remove(&Key::Favourites).unwrap_or_else(Tip::new);
                let shown = tip_view(tile, &mut tip, words, &palette, &mut pictures);
                kept.tips.insert(Key::Favourites, tip);
                let plain = AvatarView { faint: 1.0, ..AvatarView::default() };
                (Key::Favourites, tile_row(RailKind::Favourites, tile, plain, -1, shown, words))
            }
            RailRow::Conversation(one) => {
                let key = Key::Conversation(one.place, one.id.clone());
                let mut tip = tips.remove(&key).unwrap_or_else(Tip::new);
                let shown = tip_view(&one.tile, &mut tip, words, &palette, &mut pictures);
                kept.tips.insert(key.clone(), tip);
                let face = conversation_face(window, one.place, &one.id, &one.tile.tip.name, &palette, &mut pictures);
                let mut view = tile_row(RailKind::Conversation, &one.tile, face, -1, shown, words);
                view.muted = one.muted;
                view.leaving = one.leaving;
                // Only a row made after the rail first showed arrives, and it keeps arriving while it stays.
                let shown =
                    kept.keys.iter().position(|kept_key| *kept_key == key).and_then(|at| kept.items.row_data(at));
                view.arrives = shown.map_or(kept.populated, |shown| shown.arrives);
                if one.in_call && view.call == RailCall::None {
                    view.call = RailCall::Voice;
                }
                (key, view)
            }
            RailRow::Divider => (Key::Divider, bare(RailKind::Divider, SharedString::default())),
            RailRow::Server(id, tile) => server_row(window, *id, tile, &mut tips, kept, &palette, &mut pictures),
            RailRow::Inside { place, tile, last, colour, leaving } => {
                let (key, mut view) = server_row(window, *place, tile, &mut tips, kept, &palette, &mut pictures);
                view.kind = RailKind::Inside;
                view.last = *last;
                view.leaving = *leaving;
                view.folder = folder_look(*colour, &palette);
                // A server listed as its folder opens unfolds; one there to begin with stands at once.
                let shown =
                    kept.keys.iter().position(|kept_key| *kept_key == key).and_then(|at| kept.items.row_data(at));
                view.arrives = shown.map_or(kept.populated, |shown| shown.arrives);
                (key, view)
            }
            RailRow::Folder(folder) => {
                let key = Key::Folder(folder.id);
                let mut tip = tips.remove(&key).unwrap_or_else(Tip::new);
                let shown = tip_view(&folder.tile, &mut tip, words, &palette, &mut pictures);
                kept.tips.insert(key.clone(), tip);
                let minis = kept.minis.remove(&key).unwrap_or_default();
                let faces = folder.minis.iter().filter_map(|id| window.places().iter().find(|place| place.id() == *id));
                super::rows(&minis, faces.map(|place| server_face(place, false, &mut pictures)).collect::<Vec<_>>());
                let plain = AvatarView { faint: 1.0, ..AvatarView::default() };
                let mut view = tile_row(RailKind::Folder, &folder.tile, plain, -1, shown, words);
                view.open = folder.open;
                view.chosen = folder.chosen;
                view.folder = folder_look(folder.colour, &palette);
                view.minis = ModelRc::from(minis.clone());
                kept.minis.insert(key.clone(), minis);
                (key, view)
            }
            RailRow::Add => (Key::Add, bare(RailKind::Add, phrase(words, Phrase::AddTitle))),
        };
        made.push((key, RailRowView { gap: row.gap(), ..view }));
    }
    made
}

/// Sets the rail of `window`.
pub(super) fn show(window: &Window, ui: &AppWindow, held: &Held) {
    let words = window.words();
    let room = super::room(ui.window(), held.zoom.get());
    let model = window.rail(room);
    let mut kept = held.placed.rail.borrow_mut();
    let made = rows(window, &model, held, &mut kept);
    kept.parts = model.rows.iter().map(RailRow::part).collect();
    let Kept { keys, items, populated, pill, .. } = &mut *kept;
    super::keyed(items, keys, made);
    let items = items.clone();
    *populated = *populated || !model.rows.is_empty();
    let new_pill = new_pill::drawn(pill, model.new_pill.as_ref());
    let view = RailView {
        rows: ModelRc::from(items),
        add: phrase(words, Phrase::AddTitle),
        landmark: phrase(words, Phrase::ServersSidebar),
        new_word: phrase(words, Phrase::NewPill),
        new_pill,
        bottom_room: model.bottom_room,
        has_reveal: model.scroll_to.is_some(),
        reveal: model.scroll_to.unwrap_or_default(),
        has_drop: model.drop.is_some(),
        drop_row: model.drop.and_then(|drag| i32::try_from(drag.onto).ok()).unwrap_or_default(),
        drop: model.drop.map_or(RailDropMark::None, |drag| mark_of(drag.edge)),
    };
    let global = ui.global::<Rail<'_>>();
    super::update(&global.get_view(), view, |now| global.set_view(now));
}

/// The rail's own callbacks.
pub(super) fn wire(ui: &AppWindow, send: &Send, held: &Rc<Held>) {
    let global = ui.global::<Rail<'_>>();
    let (sent, kept) = (send.clone(), held.clone());
    global.on_open(move |index| {
        let message = match key_at(&kept, index) {
            Some(Key::Home) => WindowMessage::Home,
            Some(Key::Favourites) => WindowMessage::Favourites,
            Some(Key::Conversation(place, id)) => WindowMessage::HomeOpen(place, id),
            Some(Key::Server(place)) => WindowMessage::Rail(place),
            Some(Key::Folder(id)) => WindowMessage::RailFolder(id),
            Some(Key::Add) => WindowMessage::Add,
            Some(Key::Divider) | None => return,
        };
        sent(message);
    });
    let (sent, kept) = (send.clone(), held.clone());
    global.on_menu(move |index| {
        let message = match key_at(&kept, index) {
            Some(Key::Home) => WindowMessage::HomeMenu,
            Some(Key::Server(place)) => WindowMessage::Menu(place, MenuFrom::Rail),
            Some(Key::Conversation(place, id)) => WindowMessage::ConversationMenu(place, id, ConversationFrom::Rail),
            Some(Key::Folder(id)) => WindowMessage::FolderMenu(id),
            Some(Key::Favourites | Key::Divider | Key::Add) | None => return,
        };
        sent(message);
    });
    let sent = send.clone();
    global.on_scrolled(move |by| sent(WindowMessage::RailScrolled(by)));
    let kept = held.clone();
    global.on_drag_data(move |index| super::settings::reorder::drag_data(key_at(&kept, index)));
    let kept = held.clone();
    let sent = send.clone();
    global.on_over(move |data, index, at| {
        let drag = drag_of(&kept, &data, index, at);
        let now = drag.map(|drag| (index, drag));
        let changed = std::mem::replace(&mut kept.placed.rail.borrow_mut().over, now) != now;
        if changed {
            sent(WindowMessage::RailOver(drag));
        }
        drag.map_or(RailDropMark::None, |drag| mark_of(drag.edge))
    });
    let (sent, kept) = (send.clone(), held.clone());
    global.on_left(move |index| {
        let mut rail = kept.placed.rail.borrow_mut();
        if rail.over.is_some_and(|(over, _)| over == index) {
            rail.over = None;
            sent(WindowMessage::RailOver(None));
        }
    });
    let (sent, kept) = (send.clone(), held.clone());
    global.on_dropped(move |data, index, at| {
        kept.placed.rail.borrow_mut().over = None;
        if let Some(drag) = drag_of(&kept, &data, index, at) {
            sent(WindowMessage::RailDrop(drag));
        }
    });
}

/// The mark a drop landing at `edge` shows.
fn mark_of(edge: Edge) -> RailDropMark {
    match edge {
        Edge::Before => RailDropMark::Before,
        Edge::After => RailDropMark::After,
        Edge::Onto => RailDropMark::Onto,
    }
}

/// What dropping what `data` carries on the row at `index`, `at` the share of its height from its top, does; none where
/// it cannot land. A drag carries its row's key, not its place, as rows come and go above it while it is held.
fn drag_of(held: &Held, data: &slint::DataTransfer, index: i32, at: f32) -> Option<screens::RailDrag> {
    let dragged = data.user_data()?.downcast::<Key>().ok()?;
    let kept = held.placed.rail.borrow();
    let from = kept.keys.iter().position(|key| *key == *dragged)?;
    let onto = usize::try_from(index).ok()?;
    screens::rail_drop(&kept.parts, from, onto, at)
}

/// The key of the row at `index`.
fn key_at(held: &Held, index: i32) -> Option<Key> {
    let at = usize::try_from(index).ok()?;
    held.placed.rail.borrow().keys.get(at).cloned()
}
