//! The dialog that changes the password: the one in force, then the new one typed twice, over the account page. What is
//! typed never reaches Slint: each key comes here and is added to the secret kept for its field.

use crate::bind::said::{note, phrase, said};
use crate::bind::secret;
use crate::{AppWindow, NoteTone, NoteView, PasswordFieldView, PasswordForm, PasswordFormView, SecretView, Send};
use screens::{
    AccountMessage, ChangingPassword, Field, MatchNote, PageMessage, PasswordProblem, Place, PlaceId, PlaceMessage,
    Window, WindowMessage,
};
use slint::{ComponentHandle, SharedString};
use std::rc::Rc;
use terms::Secret;
use words::{Phrase, Sentence, Words};

/// The fields in the order the dialog shows them.
const FIELDS: [Field; 3] = [Field::Current, Field::New, Field::Again];

/// What the dialog holds that Slint may not: each field's secret as typed, and the server it is about.
pub(super) struct Kept {
    secrets: [Secret; 3],
    place: Option<PlaceId>,
}

impl Kept {
    /// Nothing typed.
    pub(super) fn new() -> Kept {
        Kept {
            secrets: [Secret::new(String::new()), Secret::new(String::new()), Secret::new(String::new())],
            place: None,
        }
    }

    /// What the dialog open now holds, for the keys that come before the next show.
    pub(super) fn hold(&mut self, window: &Window) {
        match open(window) {
            Some((place, form)) => {
                self.place = Some(place.id());
                for (secret, field) in self.secrets.iter_mut().zip(FIELDS) {
                    if *secret != *form.field(field) {
                        *secret = form.field(field).clone();
                    }
                }
            }
            None => *self = Kept::new(),
        }
    }
}

/// The open server and its password form, while the dialog is open.
pub(super) fn open(window: &Window) -> Option<(&Place, &ChangingPassword)> {
    let place = window.open()?;
    let form = place.account()?.password()?;
    Some((place, form))
}

fn none() -> NoteView {
    NoteView { tone: NoteTone::None, said: SharedString::default() }
}

fn secret(
    form: &ChangingPassword,
    field: Field,
    name: Phrase,
    chosen: bool,
    invalid: bool,
    words: &Words,
) -> SecretView {
    let placeholder = if chosen { said(words.say(&Sentence::AtLeast)) } else { SharedString::default() };
    secret::view(words, name, placeholder, form.field(field), form.revealed(field), invalid)
}

/// The dialog of `place`, open on `form`.
pub(super) fn view(window: &Window, place: &Place, form: &ChangingPassword) -> PasswordFormView {
    let words = window.words();
    let server = place.server().shown();
    let current_note = form
        .problem()
        .filter(|problem| problem.field() == Some(Field::Current))
        .map(|problem| note(Some(&problem.said(server)), words))
        .unwrap_or_else(none);
    let new_note = if form.same_as_now() {
        note(Some(&screens::same_as_now()), words)
    } else {
        note(form.length_note().map(|line| line.said()).as_ref(), words)
    };
    let again_note = note(form.match_note().map(|line| line.said()).as_ref(), words);
    PasswordFormView {
        line: phrase(words, Phrase::ChangePasswordLine),
        current: PasswordFieldView {
            secret: secret(
                form,
                Field::Current,
                Phrase::CurrentPasswordLabel,
                false,
                matches!(form.problem(), Some(PasswordProblem::Wrong | PasswordProblem::TooManyTries)),
                words,
            ),
            note: current_note,
        },
        fresh: PasswordFieldView {
            secret: secret(form, Field::New, Phrase::NewPasswordLabel, true, form.same_as_now(), words),
            note: new_note,
        },
        again: PasswordFieldView {
            secret: secret(
                form,
                Field::Again,
                Phrase::NewPasswordAgainLabel,
                false,
                form.match_note() == Some(MatchNote::Differs),
                words,
            ),
            note: again_note,
        },
        problem: form
            .problem()
            .filter(|problem| problem.field().is_none())
            .map(|problem| note(Some(&problem.said(server)), words))
            .unwrap_or_else(none),
        cancel: phrase(words, Phrase::Cancel),
        save: phrase(words, Phrase::SavePasswordAction),
        save_enabled: form.ready(),
        asking: form.asking(),
    }
}

/// `message` of the open account's page, sent.
fn tell(held: &crate::bind::Held, send: &Send, message: AccountMessage) {
    if let Some(id) = held.dialogs.borrow().changing.place {
        send(WindowMessage::At(id, PlaceMessage::Page(PageMessage::Account(message))));
    }
}

/// The field at `index` of the dialog's, with its place in [`FIELDS`].
fn field_at(index: i32) -> Option<(usize, Field)> {
    let at = usize::try_from(index).ok()?;
    Some((at, *FIELDS.get(at)?))
}

/// The field at `at` changed to `now`: held at once, for a key before the next show, and sent.
fn changed(held: &crate::bind::Held, send: &Send, at: usize, field: Field, now: Secret) {
    if let Some(slot) = held.dialogs.borrow_mut().changing.secrets.get_mut(at) {
        *slot = now.clone();
    }
    tell(held, send, AccountMessage::Typed(field, now));
}

/// The dialog's callbacks.
pub(super) fn wire(ui: &AppWindow, send: &Send, held: &Rc<crate::bind::Held>) {
    let global = ui.global::<PasswordForm<'_>>();
    let (sent, kept) = (send.clone(), held.clone());
    global.on_typed(move |index, text| {
        let Some((at, field)) = field_at(index) else { return false };
        let now = kept.dialogs.borrow().changing.secrets.get(at).and_then(|before| secret::typed(before, &text));
        let Some(now) = now else { return false };
        changed(&kept, &sent, at, field, now);
        true
    });
    let (sent, kept) = (send.clone(), held.clone());
    global.on_erased(move |index, whole| {
        let Some((at, field)) = field_at(index) else { return };
        let now = kept.dialogs.borrow().changing.secrets.get(at).map(|before| secret::erased(before, whole));
        if let Some(now) = now {
            changed(&kept, &sent, at, field, now);
        }
    });
    let (sent, kept) = (send.clone(), held.clone());
    global.on_reveal(move |index| {
        if let Some((_, field)) = field_at(index) {
            tell(&kept, &sent, AccountMessage::Reveal(field));
        }
    });
    let (sent, kept) = (send.clone(), held.clone());
    global.on_save(move || tell(&kept, &sent, AccountMessage::Save));
    let (sent, kept) = (send.clone(), held.clone());
    global.on_cancel(move || tell(&kept, &sent, AccountMessage::Cancel));
    let (sent, kept) = (send.clone(), held.clone());
    global.on_outside(move || tell(&kept, &sent, AccountMessage::Outside));
}
