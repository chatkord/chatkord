//! Home's pane: the conversations of every server this device holds, merged as `screens::Window::home` lists them,
//! each naming its server. A failed read is the content's panel, not the list's.

use super::Held;
use super::place_held::{Colouring, face, palette, person_avatar, phrase, said};
use crate::{AppWindow, Home, HomePaneView, HomeRowView, Send};
use screens::{ConversationFrom, PlaceId, StatusWord, Window, WindowMessage, With};
use slint::{ComponentHandle, ModelRc, VecModel};
use std::rc::Rc;
use terms::ConversationId;
use words::{Phrase, Sentence};

/// What Home's pane holds that Slint may not.
pub(super) struct Kept {
    /// The conversation each row of the list opens, and the server it is at.
    rows: Vec<(PlaceId, ConversationId)>,
    /// The rows Slint shows.
    model: Rc<VecModel<HomeRowView>>,
}

impl Kept {
    /// Nothing shown.
    pub(super) fn new() -> Kept {
        Kept { rows: Vec::new(), model: Rc::new(VecModel::default()) }
    }
}

/// Sets Home's pane of `window`.
pub(super) fn show(window: &Window, ui: &AppWindow, held: &Held) {
    let global = ui.global::<Home<'_>>();
    let mut kept = held.home.borrow_mut();
    let Some(home) = window.home() else {
        kept.rows.clear();
        super::rows(&kept.model, []);
        super::update(&global.get_view(), HomePaneView::default(), |now| global.set_view(now));
        return;
    };
    let words = window.words();
    let palette = palette(held);
    let mut opens = Vec::new();
    let mut rows = Vec::new();
    for listed in &home.rows {
        let row = &listed.row;
        let name = row.name.clone().unwrap_or_else(|| words.phrase(Phrase::FormerMember).into_owned());
        let place = window.places().iter().find(|place| place.id() == listed.place);
        let (colouring, picture, status) = match &row.conversation.with {
            With::Member(user_id) => (
                Colouring::Called(screens::colour_of(user_id, row.colour)),
                place.and_then(|place| place.picture_of(user_id)),
                row.presence.map(StatusWord::of).filter(|status| *status != StatusWord::Offline),
            ),
            With::Gone { .. } => (Colouring::Plain, None, None),
        };
        let avatar = person_avatar(
            &name,
            colouring,
            picture,
            status.is_none() && matches!(row.conversation.with, With::Member(_)),
            &palette,
            &mut held.pictures.borrow_mut(),
        );
        let line = format!("{name}, {}", listed.server);
        let unread = row.standing.unread;
        rows.push(HomeRowView {
            face: face(avatar, status),
            name: said(&name),
            server: said(listed.server),
            chosen: home.open.as_ref().is_some_and(|(place, id)| *place == listed.place && *id == row.conversation.id),
            unread: unread > 0,
            said: said(if unread > 0 { words.say(&Sentence::UnreadCount(line, unread)) } else { line }),
        });
        opens.push((listed.place, row.conversation.id.clone()));
    }
    kept.rows = opens;
    super::rows(&kept.model, rows);
    let view = HomePaneView {
        label: phrase(words, Phrase::DirectMessages),
        heading: phrase(words, Phrase::DirectMessages),
        title: phrase(words, Phrase::MessagesHeading),
        list_label: phrase(words, Phrase::DirectMessages),
        rows: ModelRc::from(kept.model.clone()),
        long_press_ms: window.long_press().map_or(0, |press| super::favourites::millis(press.hold)),
        long_press_slop: window.long_press().map_or(0.0, |press| press.slop),
        long_press_lit_ms: window.long_press().map_or(0, |press| super::favourites::millis(press.lit)),
        long_press_ignored_ms: window.long_press().map_or(0, |press| super::favourites::millis(press.click_ignored)),
    };
    super::update(&global.get_view(), view, |now| global.set_view(now));
}

/// Home's own callbacks.
pub(super) fn wire(ui: &AppWindow, send: &Send, held: &Rc<Held>) {
    let global = ui.global::<Home<'_>>();
    let (sent, kept) = (send.clone(), held.clone());
    global.on_open(move |index| {
        let opened = usize::try_from(index).ok().and_then(|at| kept.home.borrow().rows.get(at).cloned());
        if let Some((place, conversation)) = opened {
            sent(WindowMessage::HomeOpen(place, conversation));
        }
    });
    let (sent, kept) = (send.clone(), held.clone());
    global.on_menu(move |index| {
        let asked = usize::try_from(index).ok().and_then(|at| kept.home.borrow().rows.get(at).cloned());
        if let Some((place, conversation)) = asked {
            sent(WindowMessage::ConversationMenu(place, conversation, ConversationFrom::List));
        }
    });
}
