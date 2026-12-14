//! The secret field as the leave dialog shows it: what is typed or pasted reaches the app as a secret, which keys it
//! refuses, that nothing of it reaches the clipboard, and that a screen reader reads it as a password field does.

use i_slint_backend_testing::{AccessibleRole, ElementRoot};
use screens::{DialogMessage, Pick, WindowMessage};
use slint::SharedString;
use slint::platform::Key;
use terms::Secret;
use ui::headless::{self, Drawn};
use words::Phrase;

use crate::common::{act, chord, click, control, key, now, said, settle, shown, shows, typed};
use crate::fixtures::{WORDS, first, listed, voices};

const PASSWORD: &str = "hunter2";

fn field() -> String {
    WORDS.phrase(Phrase::PasswordLabel).into_owned()
}

fn asking() -> Drawn {
    let mut window = listed(voices());
    let id = first(&window);
    let _ = window.update(WindowMessage::Pick(id, Pick::Leave), now());
    shown(window)
}

fn typed_secrets(sent: &[WindowMessage]) -> Vec<Secret> {
    sent.iter()
        .filter_map(|message| match message {
            WindowMessage::Dialog(DialogMessage::Password(secret)) => Some(secret.clone()),
            _ => None,
        })
        .collect()
}

fn typed_and_told(drawn: &mut Drawn, text: &str) {
    typed(drawn, text);
    for message in said(drawn) {
        let _ = drawn.window.update(message, now());
    }
    drawn.shown.show(&drawn.window);
    settle(drawn);
}

fn tree_holds(drawn: &Drawn, secret: &str) -> bool {
    drawn.shown.component().root_element().query_descendants().find_all().into_iter().any(|each| {
        each.accessible_role() != Some(AccessibleRole::None)
            && [each.accessible_value(), each.accessible_label(), each.accessible_description()]
                .into_iter()
                .flatten()
                .any(|said| said.contains(secret))
    })
}

#[test]
fn what_is_typed_reaches_the_app_as_a_secret_and_backspace_takes_it_back() {
    for password in [PASSWORD, "Καλημέρα", "café"] {
        let drawn = asking();
        typed(&drawn, password);
        let sent = said(&drawn);
        let secrets = typed_secrets(&sent);
        assert_eq!(secrets.last(), Some(&Secret::new(password.to_string())), "{password}");
        assert_eq!(secrets.len(), password.chars().count(), "one message per character");
    }
    let mut drawn = asking();
    typed_and_told(&mut drawn, "café");
    key(&drawn, Key::Backspace);
    let backspace = SharedString::from(Key::Backspace);
    chord(&drawn, Key::Control, &backspace);
    let sent = typed_secrets(&said(&drawn));
    assert_eq!(sent.iter().map(Secret::expose).collect::<Vec<_>>(), ["caf", ""], "one character, then all of them");
}

#[test]
fn what_an_assistive_tool_sets_replaces_the_whole_secret() {
    let mut drawn = asking();
    typed_and_told(&mut drawn, "old");
    control(&drawn, AccessibleRole::TextInput, &field()).element.set_accessible_value(PASSWORD);
    let sent = typed_secrets(&said(&drawn));
    let sent: Vec<_> = sent.iter().map(Secret::expose).collect();
    assert_eq!(sent, ["", PASSWORD], "all of it erased, then the whole typed");
}

#[test]
fn the_field_does_not_take_keys_that_are_not_its_own() {
    let drawn = asking();
    key(&drawn, Key::Tab);
    key(&drawn, Key::Escape);
    for letter in ["a", "z"] {
        chord(&drawn, Key::Control, letter);
    }
    assert!(typed_secrets(&said(&drawn)).is_empty(), "Tab, Escape and the control chords type nothing");
}

#[test]
fn a_paste_types_the_clipboards_first_line_after_what_is_typed() {
    let insert = SharedString::from(Key::Insert);
    for paste in [(Key::Control, "v"), (Key::Shift, insert.as_str())] {
        let mut drawn = asking();
        typed_and_told(&mut drawn, "ab");
        headless::clip("cd\nnot this line");
        chord(&drawn, paste.0, paste.1);
        let sent = typed_secrets(&said(&drawn));
        assert_eq!(sent.iter().map(Secret::expose).collect::<Vec<_>>(), ["abcd"], "{paste:?}");
        assert_eq!(headless::clipped().as_deref(), Some("cd\nnot this line"), "the clipboard keeps what it held");
    }
}

/// As Slint's own LineEdit and every browser: a screen reader is told it is a password and is read a dot for each
/// character while it is masked, the text itself only once the person reveals it; never as a value or a name.
#[test]
fn a_screen_reader_reads_a_dot_for_each_character_until_it_is_revealed() {
    let mut drawn = asking();
    typed_and_told(&mut drawn, PASSWORD);
    assert!(drawn.window.dialog().is_some());
    let dots = "\u{25cf}".repeat(PASSWORD.chars().count());
    for (state, eye, read) in
        [("masked", Phrase::ShowPassword, (true, dots.as_str())), ("revealed", Phrase::HidePassword, (false, PASSWORD))]
    {
        assert!(shows(&drawn, AccessibleRole::Button, &WORDS.phrase(eye)), "{state}: the eye says what it does");
        let text = headless::read_text(drawn.shown.component(), &field());
        assert_eq!(text.as_ref().map(|(password, text)| (*password, text.as_str())), Some(read), "{state}");
        assert!(!tree_holds(&drawn, PASSWORD), "{state}: no value, name or description holds the secret");
        act(&mut drawn, AccessibleRole::Button, &WORDS.phrase(eye));
    }
}

#[test]
fn nothing_of_the_secret_reaches_the_clipboard_masked_or_revealed() {
    let mut drawn = asking();
    typed_and_told(&mut drawn, PASSWORD);
    let (insert, delete) = (SharedString::from(Key::Insert), SharedString::from(Key::Delete));
    for (state, eye) in [("masked", Phrase::ShowPassword), ("revealed", Phrase::HidePassword)] {
        for letter in ["a", "c", "x"] {
            chord(&drawn, Key::Control, letter);
        }
        chord(&drawn, Key::Control, &insert);
        chord(&drawn, Key::Shift, &delete);
        let sent = said(&drawn);
        assert!(typed_secrets(&sent).is_empty(), "{state}: Copy and Cut leave the text as it was: {sent:?}");
        assert!(headless::clipped().is_none_or(|held| !held.contains(PASSWORD)), "{state}: nothing of it is copied");
        assert!(drawn.window.dialog().is_some());
        act(&mut drawn, AccessibleRole::Button, &WORDS.phrase(eye));
    }
}

/// The eye is a button inside the field: a press on it shows the secret and leaves the keyboard in the field.
#[test]
fn the_eye_pressed_leaves_the_keyboard_in_the_field() {
    let mut drawn = asking();
    typed_and_told(&mut drawn, "ab");
    let eye = control(&drawn, AccessibleRole::Button, &WORDS.phrase(Phrase::ShowPassword));
    click(&drawn, eye.centre);
    settle(&mut drawn);
    assert!(shows(&drawn, AccessibleRole::Button, &WORDS.phrase(Phrase::HidePassword)), "it is revealed");
    typed(&drawn, "c");
    let sent = typed_secrets(&said(&drawn));
    assert_eq!(sent.iter().map(Secret::expose).collect::<Vec<_>>(), ["abc"], "typed after the eye with no press first");
}
