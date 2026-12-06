//! A member's profile dialog: the card whole, the note this account keeps on them, and its More menu. Typing in the
//! note sends only what was typed; the focus leaving its field sends that, which keeps the note.

use crate::bind::person_card;
use crate::bind::place_held::{phrase, said};
use crate::{AppWindow, Dialogs, ProfileFormView, Send};
use screens::chat::Press;
use screens::{Clicked, DialogMessage, PlaceId, ProfileDialogMessage, Window, WindowMessage};
use slint::{ComponentHandle, SharedString};
use std::cell::RefCell;
use std::rc::Rc;
use words::Phrase;

/// What the open profile holds that its callbacks need.
pub(super) struct Kept {
    /// The card's lists.
    card: person_card::Models,
    /// The server it is open at, and the key its bio is laid out under.
    open: RefCell<Option<(PlaceId, String)>>,
}

impl Kept {
    /// Nothing open.
    pub(super) fn new() -> Kept {
        Kept { card: person_card::Models::new(), open: RefCell::new(None) }
    }
}

/// The title of the dialog while a profile is open: the member's name.
pub(super) fn open(window: &Window) -> Option<SharedString> {
    window.profile_dialog().map(|shown| said(&shown.card.name))
}

/// The dialog's view, with what its callbacks need kept in `kept`.
pub(super) fn view(window: &Window, held: &crate::bind::Held, kept: &Kept) -> ProfileFormView {
    let words = window.words();
    let Some(shown) = window.profile_dialog() else {
        *kept.open.borrow_mut() = None;
        return ProfileFormView::default();
    };
    let Some(place) = window.places().iter().find(|place| place.id() == shown.card.open.place) else {
        return ProfileFormView::default();
    };
    let zoom = held.zoom.get();
    let card = person_card::view(window, place, held, &shown.card, "dialog", &kept.card);
    *kept.open.borrow_mut() = Some((shown.card.open.place, person_card::bio_key("dialog", &shown.card)));
    ProfileFormView {
        card,
        scale: shown.width / design::PROFILE_SCALE_BASE,
        width: shown.width * zoom,
        note: said(&shown.note),
        note_placeholder: phrase(words, Phrase::NotePlaceholder),
        refused: shown.refused.as_ref().map(|sentence| said(words.say(sentence))).unwrap_or_default(),
        more: shown.more,
        more_label: phrase(words, Phrase::MoreActionsProfile),
    }
}

/// The dialog's callbacks.
pub(super) fn wire(ui: &AppWindow, send: &Send, held: &Rc<crate::bind::Held>) {
    let global = ui.global::<Dialogs<'_>>();
    let said_in = |message: ProfileDialogMessage| WindowMessage::Dialog(DialogMessage::Profile(message));
    let sent = send.clone();
    global.on_note_typed(move |text| sent(said_in(ProfileDialogMessage::Typed(text.to_string()))));
    let sent = send.clone();
    global.on_note_blurred(move || sent(said_in(ProfileDialogMessage::Blurred)));
    let sent = send.clone();
    global.on_profile_more(move || sent(said_in(ProfileDialogMessage::More)));
    let sent = send.clone();
    global.on_profile_copy_id(move || sent(said_in(ProfileDialogMessage::CopyUserId)));
    let sent = send.clone();
    global.on_profile_act(move || sent(said_in(ProfileDialogMessage::Foot)));
    let (sent, kept) = (send.clone(), held.clone());
    global.on_profile_bio_linked(move |at| {
        let open = kept.dialogs.borrow().profile.open.borrow().clone();
        let Some((place, key)) = open else { return };
        let Some(press) = usize::try_from(at).ok().and_then(|at| crate::flow::press(&key, at)) else { return };
        let clicked = match press {
            Press::Person(user_id) => Clicked::Mention(user_id),
            Press::Role(role) => Clicked::Role(role),
            Press::Channel(channel) => Clicked::Channel(channel),
            Press::Link(link) => Clicked::Link(link),
            Press::Spoiler(_) => return,
        };
        sent(WindowMessage::Clicked(place, clicked));
    });
}
