//! Settings › Profile: the parts the generic rows leave to it, the name others see, the picture and the colour.

use super::shared::{self, colour_picker, picture_row, send_page};
use super::{phrase, said};
use crate::bind::Held;
use crate::bind::place_held::{Colouring, palette, person_avatar};
use crate::{AccountDid, AccountSheet, AccountSheetView, AppWindow, Send};
use screens::picture_row::Message as RowMessage;
use screens::{NameFieldMessage, PageMessage, Place, Window};
use slint::ComponentHandle;
use std::rc::Rc;
use words::Phrase;

/// The profile's parts of `place`'s account, open on `open`.
pub(super) fn view(window: &Window, place: &Place, open: &screens::Account, held: &Held) -> AccountSheetView {
    let words = window.words();
    let server = place.server().shown().to_string();
    let username = place.identity().unwrap_or_default();
    let said_under = open.said(&server);
    let name = place.shown().unwrap_or(username);
    let colouring = place.profile_preview().map_or(Colouring::Plain, Colouring::Called);
    let busy = open.picture().doing() != screens::picture_row::Doing::Nothing;
    let avatar =
        person_avatar(name, colouring, open.picture().held(), busy, &palette(held), &mut held.pictures.borrow_mut());
    let colour = open
        .colour()
        .map(|picker| colour_picker(phrase(words, Phrase::AccentColor), slint::SharedString::default(), picker, words));
    let mut picture = picture_row(open.picture(), avatar, words);
    picture.choose = phrase(words, Phrase::ChangeAvatar);
    if !picture.remove.is_empty() {
        picture.remove = phrase(words, Phrase::RemoveAvatar);
    }
    AccountSheetView {
        name_label: phrase(words, Phrase::DisplayName),
        name: said(open.typed()),
        name_placeholder: said(username),
        name_note: crate::bind::said::note(said_under.as_ref(), words),
        name_invalid: said_under.as_ref().is_some_and(screens::FieldSaid::refuses),
        picture_label: phrase(words, Phrase::Avatar),
        picture,
        has_colour: colour.is_some(),
        colour: colour.unwrap_or_default(),
    }
}

/// The page's callbacks.
pub(super) fn wire(ui: &AppWindow, send: &Send, held: &Rc<Held>) {
    let global = ui.global::<AccountSheet<'_>>();
    let (sent, kept) = (send.clone(), held.clone());
    global.on_did(move |did| match did {
        AccountDid::PictureChoose => send_page(&kept, &sent, PageMessage::Picture(RowMessage::Choose)),
        AccountDid::PictureRemove => send_page(&kept, &sent, PageMessage::Picture(RowMessage::Remove)),
        AccountDid::NameSave => send_page(&kept, &sent, PageMessage::Name(NameFieldMessage::Save)),
    });
    let (sent, kept) = (send.clone(), held.clone());
    global.on_name_edited(move |text| {
        send_page(&kept, &sent, PageMessage::Name(NameFieldMessage::Typed(text.to_string())));
    });
    let (sent, kept) = (send.clone(), held.clone());
    global.on_colour(move |act, x, y, text| {
        send_page(&kept, &sent, PageMessage::ProfileColour(shared::pick(act, x, y, &text)));
    });
}
