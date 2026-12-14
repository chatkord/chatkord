//! The Edit attachment dialog: a file of the composer's strip, its name, the alt text that describes it and whether it
//! is shown covered as a spoiler; and Edit alt text, its alt text alone, for a picture already sent.

use crate::bind::said::{phrase, said};
use crate::{AppWindow, AttachmentDid, AttachmentForm, AttachmentFormView, NoteTone, NoteView, Send};
use screens::{Asking, AttachmentEdit, DialogMessage, EditingAttachment, Window, WindowMessage};
use slint::{ComponentHandle, SharedString};
use words::Phrase;

fn editing(window: &Window) -> Option<&EditingAttachment> {
    match window.dialog()?.asking() {
        Asking::Attachment(editing) => Some(editing),
        _ => None,
    }
}

/// The dialog's title, while it is open.
pub(super) fn open(window: &Window) -> Option<SharedString> {
    let title = if editing(window)?.name().is_some() { Phrase::EditAttachment } else { Phrase::EditAltText };
    Some(phrase(window.words(), title))
}

/// The dialog as it is now.
pub(super) fn view(window: &Window) -> AttachmentFormView {
    let Some(editing) = editing(window) else { return AttachmentFormView::default() };
    let words = window.words();
    AttachmentFormView {
        name_label: phrase(words, Phrase::AttachmentFilename),
        name: said(editing.name().unwrap_or_default()),
        alt_only: editing.name().is_none(),
        alt_label: phrase(words, Phrase::AttachmentAlt),
        alt: said(editing.alt()),
        alt_placeholder: phrase(words, Phrase::AttachmentAltHint),
        alt_left: said(editing.left().to_string()),
        spoiler_label: phrase(words, Phrase::AttachmentSpoiler),
        spoiler: editing.spoiler().unwrap_or(false),
        refused: match editing.refused() {
            Some(why) => NoteView { tone: NoteTone::Refusal, said: said(words.say(why)) },
            None => NoteView { tone: NoteTone::None, said: SharedString::default() },
        },
        saving: editing.saving(),
        cancel: phrase(words, Phrase::Cancel),
        save: phrase(words, Phrase::Save),
        save_enabled: editing.ready(),
    }
}

/// Sets the dialog on its own global.
pub(super) fn show(window: &Window, ui: &AppWindow) {
    if editing(window).is_some() {
        let form = ui.global::<AttachmentForm<'_>>();
        crate::bind::update(&form.get_view(), view(window), |now| form.set_view(now));
    }
}

/// The dialog's callbacks.
pub(super) fn wire(ui: &AppWindow, send: &Send) {
    let global = ui.global::<AttachmentForm<'_>>();
    let sent = send.clone();
    global.on_did(move |did| {
        let message = match did {
            AttachmentDid::Confirm => DialogMessage::Confirm,
            AttachmentDid::Cancel => DialogMessage::Cancel,
            AttachmentDid::Spoiler => DialogMessage::Attachment(AttachmentEdit::Spoiler),
        };
        sent(WindowMessage::Dialog(message));
    });
    let sent = send.clone();
    global.on_alt_edited(move |text| {
        sent(WindowMessage::Dialog(DialogMessage::Attachment(AttachmentEdit::Alt(text.to_string()))));
    });
}
