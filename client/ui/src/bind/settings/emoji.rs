//! Server settings › Emoji: how many the server holds of the most, Upload emoji, and a table row for each.

use super::shared::{Action, Chrome, send_page};
use super::{phrase, said};
use crate::bind::Held;
use crate::bind::place_held::{Colouring, palette, person_avatar};
use crate::picture::Painted;
use crate::{AppWindow, EmojiCardView, EmojiSheet, EmojiSheetView, Send};
use chat::EmojiId;
use screens::{
    EmojiDoing, EmojiNamed, EmojiPageMessage, EmojiSettings, PageMessage, Place, ServerSettings, Window, WindowMessage,
};
use slint::{ComponentHandle, ModelRc, SharedString, VecModel};
use std::cell::RefCell;
use std::rc::Rc;
use words::{Phrase, Sentence};

/// The page's list and what Rename and Delete on each row ask for.
pub(super) struct Models {
    heads: Rc<VecModel<SharedString>>,
    cards: Rc<VecModel<EmojiCardView>>,
    ids: RefCell<Vec<Option<EmojiId>>>,
}

impl Models {
    pub(super) fn new() -> Models {
        Models {
            heads: Rc::new(VecModel::default()),
            cards: Rc::new(VecModel::default()),
            ids: RefCell::new(Vec::new()),
        }
    }
}

/// The most emoji a server holds, as a count.
fn most() -> u32 {
    u32::try_from(proto::rules::MAX_EMOJI).unwrap_or(u32::MAX)
}

/// What the heading line adds on the emoji page: how many of the most, and Upload emoji.
pub(super) fn chrome(window: &Window, place: &Place, settings: &ServerSettings) -> Chrome {
    let words = window.words();
    let held = u32::try_from(place.emoji().all().len()).unwrap_or(u32::MAX);
    let full = held >= most();
    let idle = settings.emoji().is_none_or(|page| page.doing() == EmojiDoing::Nothing);
    let upload =
        WindowMessage::At(place.id(), screens::PlaceMessage::Page(PageMessage::Emoji(EmojiPageMessage::Upload)));
    let mut action = Action::of(phrase(words, Phrase::UploadEmoji), upload);
    action.enabled = idle && !full;
    Chrome {
        action: Some(action),
        description: said(words.say(&Sentence::EmojiNote(place.server().shown().to_string()))),
        note: said(words.say(&Sentence::Used { used: held, of: most() })),
        warns: full,
        ..Chrome::default()
    }
}

/// The page of `place`, open on `settings`.
pub(super) fn view(
    window: &Window,
    place: &Place,
    settings: &ServerSettings,
    models: &Models,
    held: &Held,
) -> EmojiSheetView {
    let words = window.words();
    let server = place.server().shown().to_string();
    let page = settings.emoji();
    let list = place.emoji().all();
    let naming = page.and_then(EmojiSettings::naming);
    let colours = palette(held);
    let former = || words.phrase(Phrase::FormerMember).into_owned();
    let slot = |file| {
        held.pictures.borrow_mut().slot(&Painted::Picture { picture: file, radius: design::Radius::None, faint: false })
    };
    let editing = |named: &EmojiNamed| naming.is_some_and(|naming| naming.named() == named);
    let rule = if naming.is_some_and(screens::EmojiNaming::misshapen) {
        phrase(words, Phrase::EmojiNameRule)
    } else {
        SharedString::default()
    };
    let draft = naming.map(|naming| naming.draft()).unwrap_or_default();
    let mut cards = Vec::new();
    let mut ids = Vec::new();
    if let Some((naming, EmojiNamed::New(new))) = naming.map(|naming| (naming, naming.named())) {
        let me = place.me();
        let by = person_avatar(
            place.shown().unwrap_or(server.as_str()),
            Colouring::Called(me.map_or(design::PersonColour::Swatch(design::Swatch::ALL[0]), |me| {
                place.own_colour().unwrap_or_else(|| screens::colour_of(me, None))
            })),
            me.and_then(|me| place.picture_of(me)),
            false,
            &colours,
            &mut held.pictures.borrow_mut(),
        );
        cards.push(EmojiCardView {
            name: said(format!(":{}:", naming.draft())),
            pictured: place.file_ready(new),
            picture: slot(*new),
            by,
            added: said(place.shown().map_or_else(former, str::to_string)),
            editing: true,
            draft: said(naming.draft()),
            edit_label: phrase(words, Phrase::NameEmoji),
            rule: rule.clone(),
            ..EmojiCardView::default()
        });
        ids.push(None);
    }
    for emoji in list {
        let who = emoji.made_by.as_ref();
        let name = who.and_then(|user_id| place.name_of(user_id)).unwrap_or_else(former);
        let colour = who.map_or(design::PersonColour::Swatch(design::Swatch::ALL[0]), |user_id| {
            screens::colour_of(user_id, place.directory().person(user_id).and_then(|person| person.colour))
        });
        let by = person_avatar(
            &name,
            Colouring::Called(colour),
            who.and_then(|user_id| place.picture_of(user_id)),
            false,
            &colours,
            &mut held.pictures.borrow_mut(),
        );
        let is_editing = editing(&EmojiNamed::Kept(emoji.id.clone()));
        let shown = emoji.name.as_str();
        cards.push(EmojiCardView {
            name: said(format!(":{shown}:")),
            pictured: place.file_ready(&emoji.file),
            picture: slot(emoji.file),
            by,
            added: said(name),
            rename: said(words.say(&Sentence::RenameEmoji(shown.to_string()))),
            delete: said(words.say(&Sentence::DeleteEmoji(shown.to_string()))),
            editing: is_editing,
            draft: if is_editing { said(draft) } else { SharedString::default() },
            edit_label: said(words.say(&Sentence::RenameEmoji(shown.to_string()))),
            rule: if is_editing { rule.clone() } else { SharedString::default() },
        });
        ids.push(Some(emoji.id.clone()));
    }
    crate::bind::rows(&models.cards, cards);
    *models.ids.borrow_mut() = ids;
    let full = list.len() >= usize::try_from(most()).unwrap_or(usize::MAX);
    let callout = |said_in: Sentence, status: design::Status, dismissable: bool| {
        let callout = screens::Callout::new(said_in).of(status);
        crate::bind::said::callout(&if dismissable { callout.dismissable() } else { callout }, words)
    };
    crate::bind::rows(&models.heads, [Phrase::Emoji, Phrase::EmojiAddedByHead].map(|head| phrase(words, head)));
    EmojiSheetView {
        full: if full {
            callout(Sentence::EmojiFull(server), design::Status::Warning, false)
        } else {
            crate::CalloutView::default()
        },
        refused: page
            .and_then(EmojiSettings::refused)
            .map(|why| callout(why.clone(), design::Status::Danger, true))
            .unwrap_or_default(),
        list_label: phrase(words, Phrase::Emoji),
        heads: ModelRc::from(models.heads.clone()),
        cards: ModelRc::from(models.cards.clone()),
        none: phrase(words, Phrase::NoEmoji),
        hint_escape: phrase(words, Phrase::EditEscape),
        hint_cancel: phrase(words, Phrase::EditCancel),
        hint_enter: phrase(words, Phrase::EditEnter),
        hint_save: phrase(words, Phrase::EditSave),
    }
}

/// The emoji of the card at `index`, if it is one the server holds.
fn emoji_at(held: &Held, index: i32) -> Option<EmojiId> {
    usize::try_from(index).ok().and_then(|at| held.settings.emoji.ids.borrow().get(at).cloned().flatten())
}

/// The page's callbacks.
pub(super) fn wire(ui: &AppWindow, send: &Send, held: &Rc<Held>) {
    let global = ui.global::<EmojiSheet<'_>>();
    let (sent, kept) = (send.clone(), held.clone());
    global.on_rename(move |index| {
        if let Some(id) = emoji_at(&kept, index) {
            send_page(&kept, &sent, PageMessage::Emoji(EmojiPageMessage::Rename(id)));
        }
    });
    let (sent, kept) = (send.clone(), held.clone());
    global.on_delete(move |index| {
        if let Some(id) = emoji_at(&kept, index) {
            send_page(&kept, &sent, PageMessage::Emoji(EmojiPageMessage::Delete(id)));
        }
    });
    let (sent, kept) = (send.clone(), held.clone());
    global.on_draft(move |text| send_page(&kept, &sent, PageMessage::Emoji(EmojiPageMessage::Draft(text.to_string()))));
    let (sent, kept) = (send.clone(), held.clone());
    global.on_save(move || send_page(&kept, &sent, PageMessage::Emoji(EmojiPageMessage::Save)));
    let (sent, kept) = (send.clone(), held.clone());
    global.on_cancel(move || send_page(&kept, &sent, PageMessage::Emoji(EmojiPageMessage::Cancel)));
    let (sent, kept) = (send.clone(), held.clone());
    global.on_dismissed(move || send_page(&kept, &sent, PageMessage::Emoji(EmojiPageMessage::Dismiss)));
}
