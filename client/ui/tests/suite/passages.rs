//! Words selected outside the timeline: the topic's dialog and a person's bio, by the pointer and Control+C, and the
//! topic's selection as the reference in both schemes.

use std::time::Instant;

use i_slint_backend_testing::AccessibleRole;
use proto::chatkord_v1 as wire;
use screens::harness::{self, Clock, every_switch_on};
use screens::{Passage, PeopleMessage, PersonFrom, PlaceId, PlaceMessage, WindowMessage};
use slint::platform::{Key, PointerEventButton, WindowEvent};
use slint::{ComponentHandle as _, LogicalPosition, PhysicalSize};
use ui::headless::{Drawn, Found, Part};

use crate::common::{click, every, go, now, part_both, said, settle, shown};

const TEXT: AccessibleRole = AccessibleRole::Text;
const WIDE: PhysicalSize = PhysicalSize::new(1280, 800);

fn clock() -> Clock {
    Clock(Instant::now())
}

/// The model told what the window said, and the window shown again.
fn feed(drawn: &mut Drawn) {
    for message in said(drawn) {
        drop(drawn.window.update(message, now()));
    }
    drawn.shown.show(&drawn.window);
    settle(drawn);
    drop(said(drawn));
}

/// The pointer down at `from`, moved to `to` with the button held, and let go there.
fn dragged(drawn: &mut Drawn, from: LogicalPosition, to: LogicalPosition) {
    let window = drawn.shown.component().window();
    let button = PointerEventButton::Left;
    window.dispatch_event(WindowEvent::PointerMoved { position: from });
    window.dispatch_event(WindowEvent::PointerPressed { position: from, button });
    window.dispatch_event(WindowEvent::PointerMoved { position: to });
    window.dispatch_event(WindowEvent::PointerReleased { position: to, button });
    feed(drawn);
}

/// The first text on the window whose words start with `start`.
fn words(drawn: &Drawn, start: &str) -> Found {
    let texts = every(drawn, TEXT);
    let found =
        texts.into_iter().find(|found| found.element.accessible_label().is_some_and(|said| said.starts_with(start)));
    found.expect("the words")
}

/// Control+C pressed with the body in focus: what the window then puts on the clipboard.
fn copied(drawn: &mut Drawn) -> Option<String> {
    crate::common::chord(drawn, Key::Control, "c");
    let sent = said(drawn);
    assert!(
        sent.iter().any(|message| matches!(message, WindowMessage::Passage(screens::PassageMessage::Copy))),
        "{sent:?}"
    );
    for message in sent {
        drop(drawn.window.update(message, now()));
    }
    let text = drawn.window.copying().map(str::to_owned);
    drawn.shown.show(&drawn.window);
    settle(drawn);
    drop(said(drawn));
    text
}

/// The topic dialog open on `topic`.
fn topic_open(topic: &str) -> (Drawn, Passage) {
    let (mut window, owls) = harness::chatting(&clock());
    every_switch_on(&mut window, &clock(), owls);
    harness::general_topic(&mut window, &clock(), owls, Some(topic), 1);
    let mut drawn = crate::common::drawn_in(window, design::Scheme::Dark, WIDE);
    go(&mut drawn, WindowMessage::OpenTopic(owls));
    let channel = drawn.window.topic_dialog().expect("open").channel.clone();
    (drawn, Passage::Topic(owls, channel))
}

#[test]
fn the_topic_in_its_dialog_is_selected_by_a_drag_and_a_double_press_and_copied_by_control_c() {
    let (mut drawn, topic) = topic_open("Plans for the games tonight");
    let body = words(&drawn, "Plans");
    let y = body.centre.y;
    dragged(&mut drawn, LogicalPosition::new(body.at.x + 1.0, y), LogicalPosition::new(body.at.x + 60.0, y));
    let range = drawn.window.passage_selection(&topic).expect("a stretch is selected");
    assert!(range.start == 0 && range.end >= 4, "from the first letter: {range:?}");
    let text = copied(&mut drawn).expect("the selection is copied");
    assert!("Plans for the games tonight".starts_with(&text) && text.len() >= 4, "{text:?}");

    let at = LogicalPosition::new(body.at.x + 3.0, y);
    click(&drawn, at);
    feed(&mut drawn);
    assert_eq!(drawn.window.passage_selection(&topic), Some(0..5), "the press after the drag's is a second: the word");
    assert_eq!(copied(&mut drawn).as_deref(), Some("Plans"));
    click(&drawn, at);
    feed(&mut drawn);
    assert_eq!(drawn.window.passage_selection(&topic), Some(0..27), "a third: the paragraph");
    assert_eq!(copied(&mut drawn).as_deref(), Some("Plans for the games tonight"));
}

#[test]
fn a_selection_in_the_topic_dialog_is_the_reference_in_both_schemes() {
    let (mut drawn, topic) = topic_open("Plans for the games tonight");
    let body = words(&drawn, "Plans");
    let y = body.centre.y;
    dragged(&mut drawn, LogicalPosition::new(body.at.x + 1.0, y), LogicalPosition::new(body.at.x + 120.0, y));
    assert!(drawn.window.passage_selection(&topic).is_some());
    part_both(&mut drawn, &Part::component("DialogPanel").layered(), "header-topic-selected");
}

/// Bo's bio as written, told to the server.
fn bio_told(drawn: &mut Drawn, owls: PlaceId, bio: &str) {
    let profile = wire::Profile { bio: Some(bio.into()), ..wire::Profile::default() };
    let told = PeopleMessage::Profile { user_id: harness::member("bo"), answer: Ok(profile) };
    go(drawn, WindowMessage::At(owls, PlaceMessage::People(told)));
}

#[test]
fn a_bio_on_the_card_and_in_the_profile_dialog_is_selected_and_copied() {
    let (mut window, owls) = harness::chatting(&clock());
    every_switch_on(&mut window, &clock(), owls);
    harness::people_listed(&mut window, &clock(), owls);
    let mut drawn = shown(window);
    go(&mut drawn, WindowMessage::Person(owls, harness::member("bo"), PersonFrom::Members));
    bio_told(&mut drawn, owls, "Plays **loud** games");
    let bio = Passage::Bio(owls, harness::member("bo"));
    let body = words(&drawn, "Plays");
    let y = body.centre.y;
    dragged(&mut drawn, LogicalPosition::new(body.at.x + 1.0, y), LogicalPosition::new(body.at.x + 30.0, y));
    assert!(drawn.window.passage_selection(&bio).is_some(), "selected on the card");
    let text = copied(&mut drawn).expect("copied");
    assert!("Plays loud games".starts_with(&text) && !text.contains('*'), "{text:?}");

    go(&mut drawn, WindowMessage::Profile(owls, harness::member("bo")));
    let on_the_card = drawn.window.passage_selection(&bio);
    let body = words(&drawn, "Plays");
    let y = body.centre.y;
    dragged(&mut drawn, LogicalPosition::new(body.at.x + 1.0, y), LogicalPosition::new(body.at.x + 90.0, y));
    let in_the_dialog = drawn.window.passage_selection(&bio);
    assert!(in_the_dialog.is_some() && in_the_dialog != on_the_card, "selected in the dialog: {in_the_dialog:?}");
}

/// A highlighted block, so the colours are shown wherever the body is.
const CODE: &str = "Build it:\n```rs\n// all of it\nlet all = make(7);\n```";

/// The copy button of the only code block shown, the pointer over it first as a person's is: what the window is told
/// pressing it, then the clipboard taking what it asked for; the button then says "Copied", as the reference in both.
fn code_copied_in(drawn: &mut Drawn, part: &Part<'_>, passage: &Passage, name: &str) {
    let button = crate::common::control(drawn, AccessibleRole::Button, "Copy code");
    crate::common::hover(drawn, button.centre);
    settle(drawn);
    let asked = crate::common::pressed(drawn, AccessibleRole::Button, "Copy code");
    assert!(
        matches!(&asked[..], [WindowMessage::Passage(screens::PassageMessage::CopyCode { passage: asked, block: 0 })]
            if asked == passage),
        "{asked:?}"
    );
    for message in asked {
        drop(drawn.window.update(message, now()));
    }
    assert_eq!(drawn.window.copying(), Some("// all of it\nlet all = make(7);"));
    go(drawn, WindowMessage::Copied(Ok(())));
    assert!(crate::common::shows(drawn, AccessibleRole::Button, "Copied"), "{:?}", crate::common::labels(drawn));
    part_both(drawn, part, name);
}

#[test]
fn a_code_block_in_the_topic_dialog_has_its_copy_button_which_says_it_copied() {
    let (mut drawn, topic) = topic_open(CODE);
    code_copied_in(&mut drawn, &Part::component("DialogPanel").layered(), &topic, "header-topic-code-copied");
}

#[test]
fn a_code_block_in_a_bio_has_its_copy_button_which_says_it_copied() {
    let (mut window, owls) = harness::chatting(&clock());
    every_switch_on(&mut window, &clock(), owls);
    harness::people_listed(&mut window, &clock(), owls);
    let mut drawn = shown(window);
    go(&mut drawn, WindowMessage::Person(owls, harness::member("bo"), PersonFrom::Members));
    bio_told(&mut drawn, owls, CODE);
    let bio = Passage::Bio(owls, harness::member("bo"));
    code_copied_in(&mut drawn, &Part::component("PersonCard").layered(), &bio, "card-bio-code-copied");
}
