//! Settings › Profile: the parts the generic rows leave to it: the name others see, the avatar, the colour, the
//! pronouns, the banner and about me.

use super::shared::{self, colour_picker, named_picture_row, send_page};
use super::{phrase, said};
use crate::bind::Held;
use crate::bind::place_held::{Colouring, palette, person_avatar};
use crate::{AccountDid, AccountSheet, AccountSheetView, AppWindow, NoteTone, NoteView, Send};
use screens::picture_row::{Doing, Message as RowMessage};
use screens::{PageMessage, Place, ProfileField, ProfileMessage, ProfileProblem, Window};
use slint::{ComponentHandle, SharedString};
use std::rc::Rc;
use words::{Phrase, Sentence, Words};

/// What a refusal of `field` says under it, when `problem` is about it.
fn under(problem: Option<ProfileProblem>, field: ProfileField, words: &Words) -> Option<NoteView> {
    let line = match (problem?, field) {
        (ProfileProblem::DisplayNameTooLong, ProfileField::DisplayName)
        | (ProfileProblem::PronounsTooLong, ProfileField::Pronouns) => words.say(&Sentence::TextTooLong),
        (ProfileProblem::AboutMeTooLong, ProfileField::AboutMe) => {
            format!("{} {}", words.phrase(Phrase::AboutMeTooLong), words.text(words::Text::AboutMeTooLongNote))
        }
        (ProfileProblem::Characters(of), _) if of == field => words.phrase(Phrase::PlainTextOnly).into_owned(),
        _ => return None,
    };
    Some(NoteView { tone: NoteTone::Refusal, said: said(line) })
}

/// The profile's parts of `place`'s account, open on `open`.
pub(super) fn view(window: &Window, place: &Place, open: &screens::Account, held: &Held) -> AccountSheetView {
    let words = window.words();
    let username = place.identity().unwrap_or_default();
    let name = place.shown().unwrap_or(username);
    let colouring = place.profile_preview().map_or(Colouring::Plain, Colouring::Called);
    let face = |row: &screens::picture_row::PictureRow| {
        let busy = row.doing() != Doing::Nothing;
        person_avatar(name, colouring, row.held(), busy, &palette(held), &mut held.pictures.borrow_mut())
    };
    let colour = open
        .colour()
        .map(|picker| colour_picker(phrase(words, Phrase::AccentColor), SharedString::default(), picker, words));
    let picture =
        named_picture_row(open.picture(), face(open.picture()), Phrase::ChangeAvatar, Phrase::RemoveAvatar, words);
    let banner =
        named_picture_row(open.banner(), face(open.banner()), Phrase::ChangeBanner, Phrase::RemoveBanner, words);
    let problem = open.problem();
    let name_note = under(problem, ProfileField::DisplayName, words);
    let pronouns_note = under(problem, ProfileField::Pronouns, words);
    let about_note = under(problem, ProfileField::AboutMe, words);
    AccountSheetView {
        name_label: phrase(words, Phrase::DisplayName),
        name: said(open.display_name()),
        name_placeholder: said(username),
        name_invalid: name_note.is_some(),
        name_note: name_note.unwrap_or_default(),
        picture_label: phrase(words, Phrase::Avatar),
        picture,
        has_colour: colour.is_some(),
        colour: colour.unwrap_or_default(),
        pronouns_label: phrase(words, Phrase::Pronouns),
        pronouns: said(open.pronouns()),
        pronouns_invalid: pronouns_note.is_some(),
        pronouns_note: pronouns_note.unwrap_or_default(),
        banner_label: phrase(words, Phrase::BannerLabel),
        banner,
        about_label: phrase(words, Phrase::AboutMe),
        about: said(open.bio()),
        about_placeholder: said(words.text(words::Text::AboutMePlaceholder)),
        about_invalid: about_note.is_some(),
        about_note: about_note
            .unwrap_or_else(|| NoteView { tone: NoteTone::Help, said: phrase(words, Phrase::AboutMeNote) }),
        about_left: said(open.bio_left().to_string()),
    }
}

/// The page's callbacks.
pub(super) fn wire(ui: &AppWindow, send: &Send, held: &Rc<Held>) {
    let global = ui.global::<AccountSheet<'_>>();
    let (sent, kept) = (send.clone(), held.clone());
    global.on_did(move |did| {
        let message = match did {
            AccountDid::PictureChoose => PageMessage::Avatar(RowMessage::Choose),
            AccountDid::PictureRemove => PageMessage::Avatar(RowMessage::Remove),
            AccountDid::BannerChoose => PageMessage::Profile(ProfileMessage::Banner(RowMessage::Choose)),
            AccountDid::BannerRemove => PageMessage::Profile(ProfileMessage::Banner(RowMessage::Remove)),
        };
        send_page(&kept, &sent, message);
    });
    let (sent, kept) = (send.clone(), held.clone());
    global.on_name_edited(move |text| {
        send_page(&kept, &sent, PageMessage::Profile(ProfileMessage::DisplayName(text.to_string())));
    });
    let (sent, kept) = (send.clone(), held.clone());
    global.on_pronouns_edited(move |text| {
        send_page(&kept, &sent, PageMessage::Profile(ProfileMessage::Pronouns(text.to_string())));
    });
    let (sent, kept) = (send.clone(), held.clone());
    global.on_about_edited(move |text| {
        send_page(&kept, &sent, PageMessage::Profile(ProfileMessage::Bio(text.to_string())));
    });
    let (sent, kept) = (send.clone(), held.clone());
    global.on_colour(move |act, x, y, text| {
        send_page(&kept, &sent, PageMessage::ProfileColour(shared::pick(act, x, y, &text)));
    });
}
