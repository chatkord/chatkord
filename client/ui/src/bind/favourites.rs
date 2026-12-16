//! Favourites' pane: the starred channels and conversations of every server this device holds, merged as
//! `screens::Window::favourites` lists them, a channel's under its server's picture; a server whose part cannot be
//! shown is named in one line.

use super::Held;
use super::place_held::{Colouring, face, palette, person_avatar, phrase, said};
use super::said::say;
use crate::picture::Pictures;
use crate::{
    AppWindow, FaceView, FavouriteIcon, FavouriteLine, FavouriteRowView, FavouriteSkeletonView, Favourites,
    FavouritesPaneView, Send,
};
use design::Palette;
use screens::{
    FavouriteDrop, FavouriteKind, FavouriteOn, FavouriteTarget, PlaceId, StatusWord, Window, WindowMessage, With,
};
use slint::{ComponentHandle, ModelRc, VecModel};
use std::rc::Rc;
use words::{Phrase, Sentence};

/// What pressing a row of the list does.
#[derive(Clone)]
enum Press {
    /// Opens a favourite in the place's seat.
    Open(PlaceId, FavouriteTarget),
    /// Folds or unfolds the category of this name.
    Fold(String),
    /// Nothing: a note.
    Nothing,
}

/// What Favourites' pane holds that Slint may not.
pub(super) struct Kept {
    /// What each row of the list does when pressed.
    presses: Vec<Press>,
    /// The rows Slint shows.
    model: Rc<VecModel<FavouriteRowView>>,
}

impl Kept {
    /// Nothing shown.
    pub(super) fn new() -> Kept {
        Kept { presses: Vec::new(), model: Rc::new(VecModel::default()) }
    }
}

fn icon(kind: FavouriteKind) -> FavouriteIcon {
    match kind {
        FavouriteKind::Text => FavouriteIcon::Text,
        FavouriteKind::Voice => FavouriteIcon::Voice,
        FavouriteKind::Link => FavouriteIcon::Link,
        FavouriteKind::Conversation => FavouriteIcon::Conversation,
    }
}

/// Sets Favourites' pane of `window`.
pub(super) fn show(window: &Window, ui: &AppWindow, held: &Held) {
    let global = ui.global::<Favourites<'_>>();
    let mut kept = held.favourites.borrow_mut();
    let Some(favourites) = window.favourites() else {
        kept.presses.clear();
        super::rows(&kept.model, []);
        super::update(&global.get_view(), FavouritesPaneView::default(), |now| global.set_view(now));
        return;
    };
    let words = window.words();
    let palette = palette(held);
    let mut pictures = held.pictures.borrow_mut();
    let mut list = Listing { window, open: favourites.open.as_ref(), palette: &palette, pictures: &mut pictures };
    let mut presses = Vec::new();
    let mut rows = Vec::new();
    for row in &favourites.loose {
        rows.push(list.item(row));
        presses.push(Press::Open(row.place, row.target.clone()));
    }
    for section in &favourites.sections {
        rows.push(heading(section, words));
        presses.push(Press::Fold(section.name.clone()));
        if !section.folded {
            for row in &section.rows {
                rows.push(list.item(row));
                presses.push(Press::Open(row.place, row.target.clone()));
            }
        }
    }
    for failure in &favourites.failed {
        rows.push(note(say(words, &Sentence::FavouritesUnreachable(failure.server.to_owned()))));
        presses.push(Press::Nothing);
    }
    drop(pictures);
    kept.presses = presses;
    super::rows(&kept.model, rows);
    let view = FavouritesPaneView {
        label: phrase(words, Phrase::Favourites),
        heading: phrase(words, Phrase::Favourites),
        list_label: phrase(words, Phrase::Favourites),
        empty: favourites.empty(),
        empty_label: phrase(words, Phrase::FavouritesEmptyLabel),
        skeleton: if favourites.skeleton_shown() { skeleton() } else { ModelRc::default() },
        mobile: favourites.mobile,
        long_press_ms: favourites.long_press.map_or(0, |press| millis(press.hold)),
        long_press_slop: favourites.long_press.map_or(0.0, |press| press.slop),
        long_press_lit_ms: favourites.long_press.map_or(0, |press| millis(press.lit)),
        long_press_ignored_ms: favourites.long_press.map_or(0, |press| millis(press.click_ignored)),
        menu_label: phrase(words, Phrase::OpenFavouritesMenu),
        header_open: window.favourites_menu().is_some_and(|open| open.menu.on == FavouriteOn::Header),
        add_label: phrase(words, Phrase::AddChannel),
        rows: ModelRc::from(kept.model.clone()),
    };
    super::update(&global.get_view(), view, |now| global.set_view(now));
}

/// What a favourite's row is drawn from.
struct Listing<'a> {
    window: &'a Window,
    open: Option<&'a (PlaceId, FavouriteTarget)>,
    palette: &'a Palette,
    pictures: &'a mut Pictures,
}

impl Listing<'_> {
    fn item(&mut self, row: &screens::FavouriteItem<'_>) -> FavouriteRowView {
        let chosen = self.open.is_some_and(|(place, target)| *place == row.place && *target == row.target);
        FavouriteRowView {
            line: FavouriteLine::Row,
            icon: icon(row.kind),
            face: self.face(row),
            name: said(&row.name),
            chosen,
            folded: false,
            unread: row.unread,
            mentions: if row.mentions > 0 { said(row.mentions.to_string()) } else { slint::SharedString::default() },
            muted: row.muted,
            can_invite: row.invite,
            invite_label: phrase(self.window.words(), Phrase::InviteMembers),
            said: said(match row.unread {
                true => self
                    .window
                    .words()
                    .say(&Sentence::UnreadCount(format!("{}, {}", row.name, row.server), row.mentions.max(1))),
                false => format!("{}, {}", row.name, row.server),
            }),
        }
    }

    /// A channel's picture is its server's, round; a conversation's the other person's, with their status.
    fn face(&mut self, row: &screens::FavouriteItem<'_>) -> FaceView {
        let place = self.window.places().iter().find(|place| place.id() == row.place);
        let conversation = match &row.target {
            FavouriteTarget::Conversation(id) => id,
            FavouriteTarget::Channel(_) => {
                let avatar = place.map(|place| super::rail::server_face(place, false, self.pictures));
                return face(crate::AvatarView { square: false, ..avatar.unwrap_or_default() }, None);
            }
        };
        let listed = place.and_then(|place| match place.conversation_rows() {
            screens::Loaded::Ready(rows) => rows.into_iter().find(|listed| listed.conversation.id == *conversation),
            screens::Loaded::Loading | screens::Loaded::Failed(_) => None,
        });
        let (colouring, picture, status) = match listed.as_ref().map(|listed| (&listed.conversation.with, listed)) {
            Some((With::Member(user_id), listed)) => (
                Colouring::Called(screens::colour_of(user_id, listed.colour)),
                place.and_then(|place| place.picture_of(user_id)),
                listed.presence.map(StatusWord::of).filter(|status| *status != StatusWord::Offline),
            ),
            Some((With::Gone { .. }, _)) | None => (Colouring::Plain, None, None),
        };
        let member = listed.as_ref().is_some_and(|listed| matches!(listed.conversation.with, With::Member(_)));
        let avatar =
            person_avatar(&row.name, colouring, picture, status.is_none() && member, self.palette, self.pictures);
        face(avatar, status)
    }
}

pub(super) fn millis(span: std::time::Duration) -> i32 {
    i32::try_from(span.as_millis()).unwrap_or(i32::MAX)
}

/// The empty list's loading skeleton, as Slint's.
fn skeleton() -> ModelRc<FavouriteSkeletonView> {
    let categories: Vec<FavouriteSkeletonView> = screens::favourites_skeleton()
        .into_iter()
        .map(|category| FavouriteSkeletonView {
            heading: category.heading,
            rows: ModelRc::new(VecModel::from(category.rows)),
        })
        .collect();
    ModelRc::new(VecModel::from(categories))
}

fn heading(section: &screens::FavouriteSection<'_>, words: &words::Words) -> FavouriteRowView {
    let word = phrase(words, if section.folded { Phrase::ExpandCategory } else { Phrase::CollapseCategory });
    FavouriteRowView {
        line: FavouriteLine::Category,
        name: said(&section.name),
        folded: section.folded,
        said: said(format!("{}, {word}", section.name)),
        ..FavouriteRowView::default()
    }
}

fn note(line: slint::SharedString) -> FavouriteRowView {
    FavouriteRowView { line: FavouriteLine::Note, name: line.clone(), said: line, ..FavouriteRowView::default() }
}

/// Favourites' own callbacks.
pub(super) fn wire(ui: &AppWindow, send: &Send, held: &Rc<Held>) {
    let global = ui.global::<Favourites<'_>>();
    let (sent, kept) = (send.clone(), held.clone());
    global.on_press(move |index| {
        let pressed = usize::try_from(index).ok().and_then(|at| kept.favourites.borrow().presses.get(at).cloned());
        match pressed {
            Some(Press::Open(place, target)) => sent(WindowMessage::FavouritesOpen(place, target)),
            Some(Press::Fold(name)) => sent(WindowMessage::FavouritesFold(name)),
            Some(Press::Nothing) | None => {}
        }
    });
    let (sent, kept) = (send.clone(), held.clone());
    global.on_invite(move |index| {
        let pressed = usize::try_from(index).ok().and_then(|at| kept.favourites.borrow().presses.get(at).cloned());
        if let Some(Press::Open(place, FavouriteTarget::Channel(channel))) = pressed {
            sent(WindowMessage::ListButton(place, screens::ListKey::Channel(channel), screens::ListButton::Invite));
        }
    });
    let (sent, kept) = (send.clone(), held.clone());
    global.on_menu(move |index| {
        let pressed = usize::try_from(index).ok().and_then(|at| kept.favourites.borrow().presses.get(at).cloned());
        match pressed {
            Some(Press::Open(place, target)) => sent(WindowMessage::FavouritesMenu(FavouriteOn::Row(place, target))),
            Some(Press::Fold(name)) => sent(WindowMessage::FavouritesMenu(FavouriteOn::Category(name))),
            Some(Press::Nothing) | None => {}
        }
    });
    let sent = send.clone();
    global.on_list_menu(move || sent(WindowMessage::FavouritesMenu(FavouriteOn::List)));
    let sent = send.clone();
    global.on_header(move || sent(WindowMessage::FavouritesMenu(FavouriteOn::Header)));
    let (sent, kept) = (send.clone(), held.clone());
    global.on_add(move |index| {
        let pressed = usize::try_from(index).ok().and_then(|at| kept.favourites.borrow().presses.get(at).cloned());
        if let Some(Press::Fold(name)) = pressed {
            sent(WindowMessage::FavouritesAdd(name));
        }
    });
}

/// What a drag of the row at `index` carries: its place in the list.
fn drag_of(held: &Held, index: i32) -> Option<usize> {
    let at = usize::try_from(index).ok()?;
    held.favourites.borrow().presses.get(at).filter(|press| !matches!(press, Press::Nothing)).map(|_| at)
}

/// What dropping the row at `source` just above the row at `index`, or below it where `below`, asks; the window
/// takes only what changes the order, and a drop on another server's row is none.
fn drop_of(held: &Held, source: usize, index: i32, below: bool) -> Option<WindowMessage> {
    let kept = held.favourites.borrow();
    let onto = kept.presses.get(usize::try_from(index).ok()?)?;
    match (kept.presses.get(source)?, onto) {
        (Press::Open(place, target), Press::Open(at, row)) if place == at && target != row => {
            let onto =
                if below { FavouriteDrop::Below(*at, row.clone()) } else { FavouriteDrop::Above(*at, row.clone()) };
            Some(WindowMessage::FavouritesDrop(*place, target.clone(), onto))
        }
        (Press::Open(place, target), Press::Fold(name)) => {
            Some(WindowMessage::FavouritesDrop(*place, target.clone(), FavouriteDrop::Heading(name.clone())))
        }
        (Press::Fold(moved), Press::Fold(name)) if moved != name => {
            let onto =
                if below { FavouriteDrop::BelowHeading(name.clone()) } else { FavouriteDrop::Heading(name.clone()) };
            Some(WindowMessage::FavouritesDropCategory(moved.clone(), onto))
        }
        _ => None,
    }
}

/// Favourites' drag and drop.
pub(super) fn wire_drag(ui: &AppWindow, send: &Send, held: &Rc<Held>) {
    let global = ui.global::<Favourites<'_>>();
    let kept = held.clone();
    global.on_drag_data(move |index| super::settings::reorder::drag_data(drag_of(&kept, index)));
    let kept = held.clone();
    global.on_may_drop(move |data, index, below| {
        data.user_data()
            .and_then(|data| data.downcast::<usize>().ok())
            .is_some_and(|source| drop_of(&kept, *source, index, below).is_some())
    });
    let (sent, kept) = (send.clone(), held.clone());
    global.on_dropped(move |data, index, below| {
        let Some(source) = data.user_data().and_then(|data| data.downcast::<usize>().ok()) else { return };
        if let Some(message) = drop_of(&kept, *source, index, below) {
            sent(message);
        }
    });
}
