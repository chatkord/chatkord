//! The Add favorite channels dialog: a server's channels under their categories, each with the button that adds it to
//! Favourites or takes it away.

use crate::bind::said::{phrase, said};
use crate::{AddFavouriteRowView, AddFavouritesForm, AddFavouritesFormView, AppWindow, ChannelGlyph, MenuChoice, Send};
use screens::{AddMessage, AddRow, PlaceId, Window, WindowMessage};
use slint::{ComponentHandle, ModelRc, SharedString, VecModel};
use std::cell::RefCell;
use std::rc::Rc;
use terms::ChannelId;
use words::Phrase;

/// What the dialog keeps between shows: its lists' models and what each row's button asks for.
pub(super) struct Kept {
    servers: Rc<VecModel<MenuChoice>>,
    server_ids: RefCell<Vec<PlaceId>>,
    rows: Rc<VecModel<AddFavouriteRowView>>,
    channels: RefCell<Vec<Option<(ChannelId, bool)>>>,
}

impl Kept {
    pub(super) fn new() -> Kept {
        Kept {
            servers: Rc::new(VecModel::default()),
            server_ids: RefCell::new(Vec::new()),
            rows: Rc::new(VecModel::default()),
            channels: RefCell::new(Vec::new()),
        }
    }
}

/// The dialog's title, while it is open.
pub(super) fn open(window: &Window) -> Option<SharedString> {
    window.add_favourites_dialog()?;
    Some(phrase(window.words(), Phrase::AddFavouriteChannelsTitle))
}

/// The dialog as it is now.
pub(super) fn view(window: &Window, kept: &Kept) -> AddFavouritesFormView {
    let words = window.words();
    let Some(shown) = window.add_favourites_dialog() else { return AddFavouritesFormView::default() };
    let unknown = phrase(words, Phrase::UnknownServer);
    crate::bind::rows(
        &kept.servers,
        shown.servers.iter().enumerate().map(|(at, (_, name))| MenuChoice {
            label: if name.is_empty() { unknown.clone() } else { said(name) },
            chosen: shown.chosen == Some(at),
            ..MenuChoice::default()
        }),
    );
    *kept.server_ids.borrow_mut() = shown.servers.iter().map(|(id, _)| *id).collect();
    *kept.channels.borrow_mut() = shown
        .rows
        .iter()
        .map(|row| match row {
            AddRow::Heading(_) => None,
            AddRow::Channel { id, starred, .. } => Some((id.clone(), *starred)),
        })
        .collect();
    crate::bind::rows(
        &kept.rows,
        shown.rows.iter().map(|row| match row {
            AddRow::Heading(name) => {
                AddFavouriteRowView { heading: true, text: said(name), glyph: ChannelGlyph::Text, starred: false }
            }
            AddRow::Channel { name, kind, starred, .. } => AddFavouriteRowView {
                heading: false,
                text: said(name),
                glyph: crate::bind::channel_glyph::of_favourite(*kind),
                starred: *starred,
            },
        }),
    );
    let server_shown = match shown.chosen.and_then(|at| shown.servers.get(at)) {
        Some((_, name)) if !name.is_empty() => said(name),
        Some(_) => unknown,
        None => phrase(words, Phrase::ChooseAServer),
    };
    AddFavouritesFormView {
        search_label: phrase(words, Phrase::SearchChannels),
        search: said(&shown.query),
        server_label: phrase(words, Phrase::SelectAServer),
        server_shown,
        servers: ModelRc::from(kept.servers.clone()),
        choosing: shown.choosing,
        has_server: shown.chosen.is_some(),
        hide_label: phrase(words, Phrase::HideMutedChannels),
        hide: shown.hide_muted,
        rows: ModelRc::from(kept.rows.clone()),
        empty: phrase(words, Phrase::NoChannelsAvailable),
        add_label: phrase(words, Phrase::Add),
        remove_label: phrase(words, Phrase::Remove),
        clear_label: phrase(words, Phrase::Close),
    }
}

/// The dialog's callbacks.
pub(super) fn wire(ui: &AppWindow, send: &Send, held: &Rc<crate::bind::Held>) {
    let global = ui.global::<AddFavouritesForm<'_>>();
    let said_in = |message: AddMessage| WindowMessage::AddFavourites(message);
    let sent = send.clone();
    global.on_typed(move |text| sent(said_in(AddMessage::Query(text.to_string()))));
    let sent = send.clone();
    global.on_choosing(move || sent(said_in(AddMessage::Choosing)));
    let sent = send.clone();
    global.on_close_choosing(move || sent(said_in(AddMessage::CloseChoosing)));
    let (sent, kept) = (send.clone(), held.clone());
    global.on_chose(move |index| {
        let id = usize::try_from(index)
            .ok()
            .and_then(|at| kept.dialogs.borrow().favourites.server_ids.borrow().get(at).copied());
        if let Some(id) = id {
            sent(said_in(AddMessage::Server(id)));
        }
    });
    let sent = send.clone();
    global.on_hide(move || sent(said_in(AddMessage::HideMuted)));
    let (sent, kept) = (send.clone(), held.clone());
    global.on_toggled(move |index| {
        let channel = usize::try_from(index)
            .ok()
            .and_then(|at| kept.dialogs.borrow().favourites.channels.borrow().get(at).cloned().flatten());
        match channel {
            Some((id, true)) => sent(said_in(AddMessage::Remove(id))),
            Some((id, false)) => sent(said_in(AddMessage::Add(id))),
            None => {}
        }
    });
    let sent = send.clone();
    global.on_close(move || sent(WindowMessage::Dialog(screens::DialogMessage::Cancel)));
}
