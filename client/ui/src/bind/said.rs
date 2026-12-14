//! What every screen's binding says the same way: words as Slint strings, a colour, the boxes and lines under a field,
//! and the Language field's choices and what choosing one sends.

use crate::{CalloutView, MenuChoice, NoteTone, NoteView, Tone};
use screens::{Callout, FieldSaid, FieldTone, LanguageSaid, Window, WindowMessage};
use slint::{SharedString, VecModel};
use std::rc::Rc;
use words::{Language, Phrase, Sentence, Words};

/// `text` as a Slint string.
pub(super) fn said(text: impl AsRef<str>) -> SharedString {
    text.as_ref().into()
}

/// What `phrase` says.
pub(super) fn phrase(words: &Words, phrase: Phrase) -> SharedString {
    said(words.phrase(phrase))
}

/// What `sentence` says.
pub(super) fn say(words: &Words, sentence: &Sentence) -> SharedString {
    said(words.say(sentence))
}

pub(super) use crate::theme::rgb;

/// A line under a field.
pub(super) fn note(said: Option<&FieldSaid>, words: &Words) -> NoteView {
    match said {
        None => NoteView { tone: NoteTone::None, said: SharedString::default() },
        Some(line) => NoteView {
            tone: match line.tone {
                FieldTone::Refusal => NoteTone::Refusal,
                FieldTone::Help => NoteTone::Help,
                FieldTone::Met => NoteTone::Met,
                FieldTone::Unmet => NoteTone::Unmet,
            },
            said: say(words, &line.said),
        },
    }
}

/// A box.
pub(super) fn callout(shown: &Callout, words: &Words) -> CalloutView {
    CalloutView {
        shown: true,
        tone: tone(shown.kind),
        title: shown.title.as_ref().map(|title| say(words, title)).unwrap_or_default(),
        said: say(words, &shown.said),
        urgent: urgent(shown.kind),
        action: shown.action.as_ref().map(|action| say(words, &action.said())).unwrap_or_default(),
        dismissable: shown.dismissable,
        dismiss: phrase(words, Phrase::Dismiss),
    }
}

/// Whether news of `kind` is read out at once, as the core tells a failure; plain news waits its turn.
pub(super) fn urgent(kind: Option<design::Status>) -> bool {
    kind.map(design::SemanticRole::telling).and_then(design::SemanticRole::live) == Some(design::Live::Assertive)
}

/// How a box or a line of a status is coloured: plain where it has none.
pub(super) fn tone(kind: Option<design::Status>) -> Tone {
    match kind {
        None => Tone::Plain,
        Some(design::Status::Success) => Tone::Success,
        Some(design::Status::Warning) => Tone::Warning,
        Some(design::Status::Danger) => Tone::Danger,
        Some(design::Status::Info) => Tone::Info,
    }
}

/// The Language field's choices set into `languages`, and what the field shows as chosen.
pub(super) fn language_choices(window: &Window, languages: &Rc<VecModel<MenuChoice>>) -> SharedString {
    let words = window.words();
    let chosen = window.chosen_language();
    let system = window.system_language().name();
    let matching = MenuChoice {
        label: phrase(words, Phrase::LanguageSystem),
        note: said(system),
        chosen: chosen.is_none(),
        danger: false,
        ..MenuChoice::default()
    };
    let carried = Language::all().map(|language| MenuChoice {
        label: said(language.name()),
        note: SharedString::default(),
        chosen: chosen == Some(language),
        danger: false,
        ..MenuChoice::default()
    });
    super::rows(languages, std::iter::once(matching).chain(carried));
    match chosen {
        Some(language) => said(language.name()),
        None => say(words, &Sentence::MatchingSystem(system.to_string())),
    }
}

/// What choosing the language at `index` of the field's choices sends.
pub(super) fn language_chose(index: i32) -> Option<WindowMessage> {
    let chosen = match usize::try_from(index) {
        Ok(0) => Some(None),
        Ok(at) => Language::all().nth(at - 1).map(Some),
        Err(_) => None,
    };
    chosen.map(|chosen| LanguageSaid::Choose(chosen).into())
}
