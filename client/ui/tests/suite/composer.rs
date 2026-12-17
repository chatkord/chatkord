//! The composer: it keeps the keyboard while a chooser, a reply bar or a dialog comes and goes around it, takes what
//! is typed and reports each edit, and grows with its lines to eight.

use std::time::Instant;

use i_slint_backend_testing::AccessibleRole;
use screens::harness::{self, Clock};
use screens::{DiscussionMessage, PlaceId, PlaceMessage, Window, WindowMessage};
use slint::SharedString;
use slint::platform::Key;
use ui::headless::Drawn;

use crate::common::{Found, chord, click, control, key, labels, now, said, settle, shown, typed};

fn clock() -> Clock {
    Clock(Instant::now())
}

fn chatting() -> (Drawn, PlaceId) {
    let (window, owls) = harness::chatting(&clock());
    (shown(window), owls)
}

fn feed(drawn: &mut Drawn) -> Vec<WindowMessage> {
    let sent = said(drawn);
    for message in &sent {
        let _ = drawn.window.update(message.clone(), now());
    }
    drawn.shown.show(&drawn.window);
    settle(drawn);
    sent
}

fn drafts(sent: &[WindowMessage]) -> Vec<String> {
    sent.iter()
        .filter_map(|message| match message {
            WindowMessage::At(_, PlaceMessage::Discussion(DiscussionMessage::Draft(text))) => Some(text.clone()),
            _ => None,
        })
        .collect()
}

fn discussed(sent: &[WindowMessage], wanted: impl Fn(&DiscussionMessage) -> bool) -> bool {
    sent.iter().any(|message| match message {
        WindowMessage::At(_, PlaceMessage::Discussion(said)) => wanted(said),
        _ => false,
    })
}

fn composer(drawn: &Drawn) -> Found {
    let all = labels(drawn);
    let label = all
        .iter()
        .find_map(|each| each.strip_prefix("TextInput ").filter(|label| label.starts_with("Message")))
        .unwrap_or_else(|| panic!("the composer is not shown: {all:#?}"));
    control(drawn, AccessibleRole::TextInput, label)
}

fn focus_composer(drawn: &Drawn) {
    click(drawn, composer(drawn).centre);
}

fn hello(window: &Window) -> screens::chat::MessageId {
    window.places()[0]
        .discussion()
        .and_then(|open| open.timeline())
        .and_then(|held| held.last())
        .expect("a message")
        .id
        .clone()
}

fn say(drawn: &mut Drawn, owls: PlaceId, message: DiscussionMessage) {
    let _ = drawn.window.update(WindowMessage::At(owls, PlaceMessage::Discussion(message)), now());
    drawn.shown.show(&drawn.window);
    settle(drawn);
}

fn replying() -> (Drawn, PlaceId) {
    let (mut drawn, owls) = chatting();
    let reply = DiscussionMessage::Reply(hello(&drawn.window));
    say(&mut drawn, owls, reply);
    (drawn, owls)
}

#[test]
fn letters_typed_while_a_chooser_opens_and_closes_still_reach_the_field() {
    let (mut drawn, _) = chatting();
    focus_composer(&drawn);
    typed(&drawn, "#");
    assert_eq!(drafts(&feed(&mut drawn)), ["#"], "the composer has the keyboard");
    assert!(drawn.window.places()[0].choosing(&harness::general_compose()).is_some(), "the # opened the chooser");
    typed(&drawn, "g");
    assert_eq!(drafts(&feed(&mut drawn)), ["#g"], "and keeps it once the chooser is open");
    key(&drawn, Key::Escape);
    feed(&mut drawn);
    assert!(drawn.window.places()[0].choosing(&harness::general_compose()).is_none(), "Escape closed the chooser");
    typed(&drawn, "x");
    assert_eq!(drafts(&feed(&mut drawn)), ["#gx"], "and keeps it once the chooser is gone");
}

/// The reply bar is built over the field and taken away again: its coming gives the field the keyboard, and
/// neither its coming nor its going takes the keyboard from it.
#[test]
fn a_reply_gives_the_composer_the_keyboard_and_its_bar_coming_or_going_leaves_it_there() {
    let (mut drawn, owls) = replying();
    typed(&drawn, "b");
    assert_eq!(drafts(&feed(&mut drawn)), ["b"], "typing after Reply reaches the composer");
    say(&mut drawn, owls, DiscussionMessage::CancelReply);
    assert!(drawn.window.places()[0].composing(&harness::general_compose()).is_some_and(|held| held.reply.is_none()));
    typed(&drawn, "c");
    assert_eq!(drafts(&feed(&mut drawn)), ["bc"], "the bar went and the field kept the keyboard");
    let reply = DiscussionMessage::Reply(hello(&drawn.window));
    say(&mut drawn, owls, reply);
    typed(&drawn, "d");
    assert_eq!(drafts(&feed(&mut drawn)), ["bcd"], "the bar came back over a field that had the keyboard");
}

/// A dialog is a popup: closing it gives the keyboard back to what had it, here the composer.
#[test]
fn a_dialog_over_the_composer_gives_it_the_keyboard_back_as_it_closes() {
    let (mut drawn, owls) = chatting();
    focus_composer(&drawn);
    typed(&drawn, "a");
    feed(&mut drawn);
    let _ = drawn.window.update(WindowMessage::Pick(owls, screens::Pick::SignOut), now());
    drawn.shown.show(&drawn.window);
    settle(&mut drawn);
    assert!(drawn.window.dialog().is_some());
    key(&drawn, Key::Escape);
    feed(&mut drawn);
    assert!(drawn.window.dialog().is_none(), "Escape closed it");
    typed(&drawn, "b");
    let sent = feed(&mut drawn);
    assert_eq!(drafts(&sent), ["ab"], "the composer has the keyboard again: {sent:?}");
}

#[test]
fn a_file_dropped_on_the_window_gives_the_composer_the_keyboard_so_enter_sends() {
    let clock = clock();
    let (mut window, owls) = harness::chatting(&clock);
    harness::standing(
        &mut window,
        &clock,
        owls,
        &[proto::rules::Grant::ChannelRead, proto::rules::Grant::SendMessage, proto::rules::Grant::AttachFiles],
    );
    let greeted = screens::ServerMessage::Greeted {
        identity: terms::ServerIdentity::default(),
        limits: terms::FileLimits { attachment: Some(25_000_000), account: None },
    };
    let _ = window.update(WindowMessage::At(owls, PlaceMessage::Server(greeted)), now());
    let mut drawn = shown(window);
    let _ = drawn.window.update(WindowMessage::FilesHovered(true), now());
    assert!(drawn.window.drop_target().is_some(), "the channel takes the files");
    drawn.shown.show(&drawn.window);
    settle(&mut drawn);
    let dropped = WindowMessage::FilesDropped(vec![std::path::PathBuf::from("match-point.png")]);
    let _ = drawn.window.update(dropped, now());
    drawn.shown.show(&drawn.window);
    settle(&mut drawn);
    key(&drawn, Key::Return);
    let sent = said(&drawn);
    assert!(
        discussed(&sent, |said| matches!(said, DiscussionMessage::Send)),
        "Enter after a drop sends, with no click: {sent:?}"
    );
}

#[test]
fn enter_sends_shift_enter_breaks_the_line_and_each_edit_is_reported() {
    let (mut drawn, _) = chatting();
    focus_composer(&drawn);
    typed(&drawn, "hi");
    feed(&mut drawn);
    typed(&drawn, "!");
    assert_eq!(drafts(&feed(&mut drawn)), ["hi!"]);
    let enter = SharedString::from(Key::Return);
    chord(&drawn, Key::Shift, &enter);
    assert_eq!(drafts(&feed(&mut drawn)), ["hi!\n"], "Shift+Enter is a new line");
    key(&drawn, Key::Return);
    let sent = said(&drawn);
    assert!(discussed(&sent, |said| matches!(said, DiscussionMessage::Send)), "Enter alone sends: {sent:?}");
    key(&drawn, Key::Escape);
    let sent = said(&drawn);
    assert!(discussed(&sent, |said| matches!(said, DiscussionMessage::Escape)), "Escape is the screen's: {sent:?}");
}

#[test]
fn it_grows_with_its_lines_to_eight_then_holds() {
    let (mut drawn, owls) = chatting();
    let line = design::TypeStyle::Message.line_height();
    let mut height = |lines: usize| {
        let text = vec!["a line"; lines].join("\n");
        let draft = DiscussionMessage::Draft(text);
        let _ = drawn.window.update(WindowMessage::At(owls, PlaceMessage::Discussion(draft)), now());
        drawn.shown.show(&drawn.window);
        settle(&mut drawn);
        composer(&drawn).size.height
    };
    let (three, four, five) = (height(3), height(4), height(5));
    assert!((four - three - line).abs() < 0.5 && (five - four - line).abs() < 0.5, "{three} {four} {five}");
    let (eight, nine, twenty) = (height(8), height(9), height(20));
    assert!((nine - eight).abs() < 0.5 && (twenty - eight).abs() < 0.5, "held at eight: {eight} {nine} {twenty}");
}

/// The box round the field: its one line is a hit target of 32, and 13 above and under it make the box 58 tall;
/// at the mobile shape the room is 8 and the box 48, which the frame decides and the composer is given.
#[test]
fn the_composer_box_is_58_and_48_on_mobile() {
    assert!((2.0 * design::COMPOSER_PAD_Y + design::HIT_TARGET - 58.0).abs() < f32::EPSILON, "the desktop box is 58");
    assert!(
        (2.0 * design::COMPOSER_PAD_Y_MOBILE + design::HIT_TARGET - 48.0).abs() < f32::EPSILON,
        "the mobile box is 48"
    );
    let (drawn, _) = chatting();
    assert!(
        (composer(&drawn).size.height - design::HIT_TARGET).abs() < 0.5,
        "an empty field is one line and its room: a hit target"
    );
    let bottom = crate::common::part(&drawn, "Bottom");
    let box_and_room = 2.0 * design::COMPOSER_PAD_Y + design::HIT_TARGET + 2.0 * design::FOOTER_INSET;
    assert!((bottom.size.height - box_and_room).abs() < 0.5, "the box and the room round it: {:?}", bottom.size);
}

/// The composer's box as the canvas draws it: its inset ground, its 8 round and the ring round it, in both schemes.
#[test]
fn the_composer_box_is_the_reference() {
    let (mut drawn, _owls) = chatting();
    crate::common::part_both(&mut drawn, &ui::headless::Part::component("Bottom"), "chat-composer");
}

/// The draft the field holds, as the model keeps it.
fn draft_of(drawn: &Drawn) -> String {
    let place = &drawn.window.places()[0];
    let open = place.discussion().expect("the channel is open");
    place.composing(&open.compose).expect("a composer").draft.text().to_owned()
}

/// The markup keys wrap the field's selection with their markers and take them out again, the selection drawn after.
#[test]
fn the_markup_keys_wrap_the_selection_and_take_it_out_again() {
    let (mut drawn, _owls) = chatting();
    focus_composer(&drawn);
    typed(&drawn, "hello");
    chord(&drawn, Key::Control, "a");
    chord(&drawn, Key::Control, "b");
    let sent = feed(&mut drawn);
    assert!(
        discussed(
            &sent,
            |said| matches!(said, DiscussionMessage::Markup { kind, .. } if *kind == screens::chat::Markup::Bold)
        ),
        "{sent:?}"
    );
    settle(&mut drawn);
    assert_eq!(draft_of(&drawn), "**hello**", "the markers went round the selection");
    chord(&drawn, Key::Control, "b");
    feed(&mut drawn);
    settle(&mut drawn);
    assert_eq!(draft_of(&drawn), "hello", "the markers just outside the selection came out");
    chord(&drawn, Key::Control, "s");
    feed(&mut drawn);
    settle(&mut drawn);
    assert_eq!(draft_of(&drawn), "hello", "without the shift, s is no markup key");
}

/// The selection drawn after a wrap is the words' own over multibyte text, so a second key wraps those words alone.
#[test]
fn the_selection_drawn_after_a_wrap_holds_the_words_over_multibyte_text() {
    let (mut drawn, _owls) = chatting();
    focus_composer(&drawn);
    typed(&drawn, "γειά 👋");
    feed(&mut drawn);
    chord(&drawn, Key::Control, "a");
    chord(&drawn, Key::Control, "b");
    feed(&mut drawn);
    settle(&mut drawn);
    assert_eq!(draft_of(&drawn), "**γειά 👋**");
    chord(&drawn, Key::Control, "u");
    feed(&mut drawn);
    settle(&mut drawn);
    assert_eq!(draft_of(&drawn), "**__γειά 👋__**", "the second key wraps the words the first selection held");
}

/// Ctrl with Tab, which a control character would read as Ctrl+I, wraps nothing.
#[test]
fn ctrl_tab_over_the_selection_wraps_nothing() {
    let (mut drawn, _owls) = chatting();
    focus_composer(&drawn);
    typed(&drawn, "hello");
    feed(&mut drawn);
    chord(&drawn, Key::Control, "a");
    chord(&drawn, Key::Control, &SharedString::from(Key::Tab));
    feed(&mut drawn);
    settle(&mut drawn);
    assert_eq!(draft_of(&drawn), "hello");
}

/// A selection taken backwards stays backwards after a wrap: Shift+Left grows it on the left.
#[test]
fn a_wrap_keeps_the_selection_s_direction() {
    let (mut drawn, _owls) = chatting();
    focus_composer(&drawn);
    typed(&drawn, "hello world");
    for _ in 0..5 {
        chord(&drawn, Key::Shift, &SharedString::from(Key::LeftArrow));
    }
    chord(&drawn, Key::Control, "b");
    feed(&mut drawn);
    settle(&mut drawn);
    assert_eq!(draft_of(&drawn), "hello **world**");
    chord(&drawn, Key::Shift, &SharedString::from(Key::LeftArrow));
    chord(&drawn, Key::Control, "u");
    feed(&mut drawn);
    settle(&mut drawn);
    assert_eq!(draft_of(&drawn), "hello *__*world__**", "the caret stayed at the selection's start");
}
