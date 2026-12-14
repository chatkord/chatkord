//! Keyboard focus and the button: what Space, Enter and a click do on the buttons of a dialog, what a button that
//! cannot act now does, and which field has the keyboard each time a dialog opens.

use i_slint_backend_testing::AccessibleRole;
use screens::{DialogMessage, Pick, Window, WindowMessage};
use slint::platform::Key;
use terms::Secret;
use ui::headless::Drawn;
use words::{Phrase, Sentence};

use crate::common::{click, control, focus_on, key, labels, now, said, settle, shown, shows, typed};
use crate::fixtures::{WORDS, first, listed, tell, voices};

fn sign_out() -> Window {
    let mut window = listed(voices());
    let id = first(&window);
    let _ = window.update(WindowMessage::Pick(id, Pick::SignOut), now());
    window
}

fn leaving() -> Window {
    let mut window = listed(voices());
    let id = first(&window);
    let _ = window.update(WindowMessage::Pick(id, Pick::Leave), now());
    window
}

/// Leaving, its password typed and Leave pressed: the server is being asked.
fn leaving_asked() -> Window {
    let mut window = leaving();
    let typed = DialogMessage::Password(terms::Secret::new("hunter2".into()));
    let _ = window.update(WindowMessage::Dialog(typed), now());
    let _ = window.update(WindowMessage::Dialog(DialogMessage::Confirm), now());
    window
}

fn leave_label(window: &Window) -> String {
    WORDS.say(&Sentence::Leave(window.places()[0].server().shown().to_string()))
}

fn is(message: &WindowMessage, wanted: &DialogMessage) -> bool {
    matches!((message, wanted), (WindowMessage::Dialog(DialogMessage::Cancel), DialogMessage::Cancel))
        || matches!((message, wanted), (WindowMessage::Dialog(DialogMessage::Confirm), DialogMessage::Confirm))
}

/// The model told what the window said, and the window shown again.
fn feed(drawn: &mut Drawn) -> Vec<WindowMessage> {
    let sent = said(drawn);
    for message in &sent {
        let _ = drawn.window.update(message.clone(), now());
    }
    drawn.shown.show(&drawn.window);
    settle(drawn);
    sent
}

fn picked(drawn: &mut Drawn, pick: Pick) {
    let id = first(&drawn.window);
    let _ = drawn.window.update(WindowMessage::Pick(id, pick), now());
    drawn.shown.show(&drawn.window);
    settle(drawn);
}

#[test]
fn space_and_enter_press_only_the_focused_button_and_a_click_presses_its_own() {
    let drawn = shown(sign_out());
    assert!(
        shows(&drawn, AccessibleRole::Button, &WORDS.phrase(Phrase::Close)),
        "the ✕ is named: {:#?}",
        labels(&drawn)
    );
    typed(&drawn, " ");
    assert!(said(&drawn).is_empty(), "a key sent while no button has the focus presses nothing");
    key(&drawn, Key::Tab);
    typed(&drawn, " ");
    key(&drawn, Key::Return);
    key(&drawn, Key::Tab);
    key(&drawn, Key::Return);
    let sent = said(&drawn);
    assert_eq!(sent.len(), 3, "{sent:?}");
    assert!(is(&sent[0], &DialogMessage::Cancel) && is(&sent[1], &DialogMessage::Cancel), "{sent:?}");
    assert!(is(&sent[2], &DialogMessage::Confirm), "{sent:?}");
    let drawn = shown(sign_out());
    let cancel = control(&drawn, AccessibleRole::Button, &WORDS.phrase(Phrase::StaySignedIn));
    click(&drawn, cancel.centre);
    let sent = said(&drawn);
    assert!(matches!(&sent[..], [WindowMessage::Dialog(DialogMessage::Cancel)]), "a click presses it once: {sent:?}");
}

#[test]
fn a_button_that_cannot_act_now_is_skipped_never_pressed_and_says_so() {
    let drawn = shown(leaving_asked());
    let leave = leave_label(&drawn.window);
    let button = control(&drawn, AccessibleRole::Button, &leave);
    assert_eq!(button.element.accessible_enabled(), Some(false), "nothing to send again while the server is asked");
    click(&drawn, button.centre);
    assert!(said(&drawn).is_empty(), "a click on a disabled button sends nothing");
    for _ in 0..16 {
        key(&drawn, Key::Tab);
        key(&drawn, Key::Return);
    }
    assert!(
        !said(&drawn).iter().any(|message| is(message, &DialogMessage::Confirm)),
        "Tab passes over it, so Enter never presses it"
    );
    let mut drawn = shown(leaving());
    typed(&drawn, "hunter2");
    feed(&mut drawn);
    let leave = leave_label(&drawn.window);
    let button = control(&drawn, AccessibleRole::Button, &leave);
    assert_eq!(button.element.accessible_enabled(), Some(true));
    click(&drawn, button.centre);
    let sent = feed(&mut drawn);
    assert!(sent.iter().any(|message| is(message, &DialogMessage::Confirm)), "{sent:?}");
    let button = control(&drawn, AccessibleRole::Button, &leave);
    assert_eq!(button.element.accessible_enabled(), Some(false), "its action is already under way");
    click(&drawn, button.centre);
    key(&drawn, Key::Return);
    let sent = said(&drawn);
    assert!(!sent.iter().any(|message| is(message, &DialogMessage::Confirm)), "{sent:?}");
}

#[test]
fn enter_takes_a_danger_confirm_once_its_button_can_act() {
    let mut drawn = shown(leaving());
    typed(&drawn, "hunter2");
    feed(&mut drawn);
    key(&drawn, Key::Return);
    let sent = feed(&mut drawn);
    assert!(sent.iter().any(|message| is(message, &DialogMessage::Confirm)), "Enter leaves: {sent:?}");
}

/// A dialog is a popup shown a turn after it is built, and its field takes the focus a turn after that: what is typed
/// as soon as it shows goes into the field, not its first button, each time it opens over a window already shown.
#[test]
fn a_dialog_that_opens_over_the_window_gives_its_field_the_keyboard_each_time() {
    let mut drawn = shown(listed(voices()));
    for time in ["first", "again"] {
        picked(&mut drawn, Pick::Leave);
        typed(&drawn, "a");
        let sent = said(&drawn);
        assert!(
            matches!(&sent[..], [WindowMessage::Dialog(DialogMessage::Password(held))] if *held == Secret::new("a".into())),
            "{time}: typed with no press first: {sent:?}"
        );
        key(&drawn, Key::Escape);
        let closed = feed(&mut drawn);
        assert!(matches!(&closed[..], [WindowMessage::Dialog(DialogMessage::Cancel)]), "{time}: {closed:?}");
        assert!(drawn.window.dialog().is_none(), "{time}: closed");
    }
    let id = first(&drawn.window);
    let grants = proto::rules::Grant::ALL.into_iter().collect();
    let standing = screens::SessionMessage::Standing { place: proto::rules::Place::OWNER, grants };
    tell(&mut drawn.window, id, screens::PlaceMessage::Session(standing));
    let _ = drawn.window.update(WindowMessage::Open(id), now());
    let _ = drawn.window.update(WindowMessage::CreateChannel(id), now());
    drawn.shown.show(&drawn.window);
    settle(&mut drawn);
    typed(&drawn, "a");
    let sent = said(&drawn);
    assert!(
        matches!(&sent[..], [WindowMessage::Dialog(DialogMessage::Named(text))] if text == "a"),
        "typed into the name, not the first choice over it: {sent:?}"
    );
}

/// A press gives a button no focus: Tab after a click goes on from where the keyboard was, not from what was clicked.
#[test]
fn tab_to_stay_signed_in_click_sign_out_tab_the_focus_moved_on_from_stay_signed_in() {
    let drawn = shown(sign_out());
    key(&drawn, Key::Tab);
    let stay = WORDS.phrase(Phrase::StaySignedIn);
    assert!(focus_on(&drawn, AccessibleRole::Button, &stay), "Tab reaches Stay signed in first");
    let sign_out = WORDS.phrase(Phrase::SignOutAction);
    let confirm = control(&drawn, AccessibleRole::Button, &sign_out);
    click(&drawn, confirm.centre);
    let sent = said(&drawn);
    assert!(matches!(&sent[..], [message] if is(message, &DialogMessage::Confirm)), "the click pressed it: {sent:?}");
    assert!(!focus_on(&drawn, AccessibleRole::Button, &sign_out), "and gave it no focus");
    key(&drawn, Key::Tab);
    assert!(
        focus_on(&drawn, AccessibleRole::Button, &sign_out),
        "Tab went on from Stay signed in to the button after it"
    );
}

/// The field a dialog gives the keyboard takes it once, as the dialog opens: the dialog shown again as the model
/// answers what is typed leaves the keyboard where Tab took it.
#[test]
fn a_field_shown_to_be_typed_in_takes_the_focus_once() {
    let mut drawn = shown(listed(voices()));
    let id = first(&drawn.window);
    let grants = proto::rules::Grant::ALL.into_iter().collect();
    let standing = screens::SessionMessage::Standing { place: proto::rules::Place::OWNER, grants };
    tell(&mut drawn.window, id, screens::PlaceMessage::Session(standing));
    let _ = drawn.window.update(WindowMessage::Open(id), now());
    let _ = drawn.window.update(WindowMessage::CreateChannel(id), now());
    drawn.shown.show(&drawn.window);
    settle(&mut drawn);
    typed(&drawn, "a");
    let sent = feed(&mut drawn);
    assert!(matches!(&sent[..], [WindowMessage::Dialog(DialogMessage::Named(text))] if text == "a"), "{sent:?}");
    key(&drawn, Key::Tab);
    for _ in 0..3 {
        drawn.shown.show(&drawn.window);
        settle(&mut drawn);
    }
    typed(&drawn, "b");
    let sent = said(&drawn);
    assert!(!sent.iter().any(|message| matches!(message, WindowMessage::Dialog(DialogMessage::Named(_)))), "{sent:?}");
}
