//! Settings › Account: the username, the name others see, the picture, the colour and the sign-in section.

use super::shared::{self, colour_picker, picture_row, send_page};
use super::{phrase, said};
use crate::bind::Held;
use crate::bind::place_held::{Colouring, palette, person_avatar};
use crate::{AccountDid, AccountSheet, AccountSheetView, AppWindow, Send};
use screens::picture_row::Message as RowMessage;
use screens::{AccountMessage, NameFieldMessage, PageMessage, Pick, Place, Window, WindowMessage};
use slint::ComponentHandle;
use std::rc::Rc;
use words::{Phrase, Sentence};

/// The page of `place`'s account, open on `open`.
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
        .map(|picker| colour_picker(phrase(words, Phrase::YourColour), slint::SharedString::default(), picker, words));
    AccountSheetView {
        profile_heading: phrase(words, Phrase::ProfileHeading),
        username_label: phrase(words, Phrase::UsernameLabel),
        username: said(username),
        username_aside: phrase(words, Phrase::CantBeChanged),
        name_label: phrase(words, Phrase::NameOthersSee),
        name_aside: phrase(words, Phrase::Optional),
        name: said(open.typed()),
        name_placeholder: said(username),
        name_note: crate::bind::said::note(said_under.as_ref(), words),
        name_invalid: said_under.as_ref().is_some_and(screens::FieldSaid::refuses),
        picture_label: phrase(words, Phrase::ProfilePicture),
        picture: picture_row(open.picture(), avatar, words),
        has_colour: colour.is_some(),
        colour: colour.unwrap_or_default(),
        sign_in_heading: phrase(words, Phrase::SignInHeading),
        password_label: phrase(words, Phrase::PasswordLabel),
        change_password: phrase(words, Phrase::ChangePasswordAction),
        sign_out_label: said(words.say(&Sentence::SignOutOf(server.clone()))),
        sign_out_note: phrase(words, Phrase::OnThisDevice),
        sign_out: phrase(words, Phrase::SignOutAction),
        leave_label: said(words.say(&Sentence::Leave(server))),
        leave: phrase(words, Phrase::LeaveAction),
    }
}

/// The page's callbacks.
pub(super) fn wire(ui: &AppWindow, send: &Send, held: &Rc<Held>) {
    let global = ui.global::<AccountSheet<'_>>();
    let (sent, kept) = (send.clone(), held.clone());
    global.on_did(move |did| match did {
        AccountDid::ChangePassword => send_page(&kept, &sent, PageMessage::Account(AccountMessage::Change)),
        AccountDid::SignOut => {
            if let Some(id) = kept.settings.place.get() {
                sent(WindowMessage::Pick(id, Pick::SignOut));
            }
        }
        AccountDid::Leave => {
            if let Some(id) = kept.settings.place.get() {
                sent(WindowMessage::Pick(id, Pick::Leave));
            }
        }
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
