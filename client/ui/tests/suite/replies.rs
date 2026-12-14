//! Replies and pins: the reply bar's switch says whether the author is mentioned and it and the bar's close send
//! theirs, a press on a reply's quoted line goes to what it quotes whether or not that is still there, and the pins
//! panel's Jump and Unpin send theirs, Unpin only for who may pin.

use std::time::Instant;

use i_slint_backend_testing::AccessibleRole;
use proto::rules::Grant;
use screens::harness::{self, Clock};
use screens::{DiscussionMessage, PlaceMessage, Window, WindowMessage};
use ui::headless::{Drawn, Part};
use words::Phrase;

use crate::common::{control, control_in, go, pressed, said, shown};
use crate::fixtures::WORDS;

const BUTTON: AccessibleRole = AccessibleRole::Button;
const READ: [Grant; 2] = [Grant::ChannelRead, Grant::SendMessage];
const BO_SAID: &str = "yes! give me ten minutes";

/// `said` by `who` at `place`, answering the message at `answers`.
fn reply(place: u64, who: &str, said: &str, answers: u64) -> chat::Message {
    let mut message = harness::said(place, place + 5, who, said);
    message.reply = Some(chat::Reply { id: harness::message_id(answers), place: answers });
    message
}

/// #general, the people listed, holding `grants`, with `messages` told after Ada's hello.
fn chatting(grants: &[Grant], messages: Vec<chat::Message>) -> Window {
    let clock = Clock(Instant::now());
    let (mut window, owls) = harness::chatting(&clock);
    harness::standing(&mut window, &clock, owls, grants);
    harness::people_listed(&mut window, &clock, owls);
    for message in messages {
        harness::tell(&mut window, &clock, owls, harness::told(message));
    }
    window
}

fn discussed(sent: &[WindowMessage]) -> Vec<&DiscussionMessage> {
    sent.iter()
        .filter_map(|message| match message {
            WindowMessage::At(_, PlaceMessage::Discussion(said)) => Some(said),
            _ => None,
        })
        .collect()
}

fn told(drawn: &mut Drawn, message: DiscussionMessage) {
    let owls = harness::id(&drawn.window, 0);
    go(drawn, WindowMessage::At(owls, PlaceMessage::Discussion(message)));
}

#[test]
fn the_switch_says_whether_the_author_is_mentioned_and_the_bars_controls_send_theirs() {
    let mut drawn = shown(chatting(&READ, Vec::new()));
    told(&mut drawn, DiscussionMessage::Reply(harness::message_id(1)));
    let name = WORDS.phrase(Phrase::MentionAuthor).into_owned();
    let checked = |drawn: &Drawn| control(drawn, AccessibleRole::Switch, &name).element.accessible_checked();
    let first = checked(&drawn);
    let sent = pressed(&drawn, AccessibleRole::Switch, &name);
    assert!(matches!(discussed(&sent)[..], [DiscussionMessage::MentionAuthor]), "{sent:?}");
    told(&mut drawn, DiscussionMessage::MentionAuthor);
    assert_eq!(checked(&drawn), first.map(|on| !on), "the switch follows the setting");
    let sent = pressed(&drawn, BUTTON, &WORDS.phrase(Phrase::CancelReply));
    assert!(matches!(discussed(&sent)[..], [DiscussionMessage::CancelReply]), "{sent:?}");
}

/// A press on the quoted line goes to the message it quotes, and so does a reader's press, live or deleted.
#[test]
fn a_press_on_the_quoted_line_jumps() {
    let mut gone = harness::said(4, 9, "grace", "");
    gone.body = None;
    let messages = vec![
        harness::said(2, 7, "bo", BO_SAID),
        reply(3, "grace", "on my way", 2),
        gone,
        reply(5, "bo", "what did grace say?", 4),
    ];
    let drawn = shown(chatting(&READ, messages));
    let live = format!("Bo: {BO_SAID}");
    let deleted = WORDS.phrase(Phrase::OriginalDeleted).into_owned();
    for (label, place) in [(live.as_str(), 2), (deleted.as_str(), 4)] {
        let sent = pressed(&drawn, BUTTON, label);
        assert!(matches!(discussed(&sent)[..], [DiscussionMessage::Jump(at)] if *at == place), "{label}: {sent:?}");
        control(&drawn, BUTTON, label).element.invoke_accessible_default_action();
        let read = said(&drawn);
        assert!(matches!(discussed(&read)[..], [DiscussionMessage::Jump(at)] if *at == place), "{label}: {read:?}");
    }
}

/// #general's pins panel open over Bo's and grace's pinned messages, the account holding `grants`.
fn pins(grants: &[Grant]) -> Drawn {
    pinned_panel(grants, true)
}

/// #general's pins panel open, the account holding `grants`, over Bo's and grace's pinned messages if `any`.
fn pinned_panel(grants: &[Grant], any: bool) -> Drawn {
    pinned_saying(grants, any, BO_SAID)
}

/// The same, Bo's pinned message saying `bo_said`.
fn pinned_saying(grants: &[Grant], any: bool, bo_said: &str) -> Drawn {
    let pinned = |place: u64, who: &str, said: &str| {
        let mut message = harness::said(place, place + 5, who, said);
        message.pinned_at = Some(1_763_035_200);
        message
    };
    let (first, second) = (pinned(2, "bo", bo_said), pinned(3, "grace", "bring the dice"));
    let mut drawn = shown(chatting(grants, vec![first.clone(), second.clone()]));
    told(&mut drawn, DiscussionMessage::TogglePins);
    let messages = if any { vec![second, first] } else { Vec::new() };
    let page = chat::Page { messages, older: false, newer: false, revision: 8 };
    told(&mut drawn, DiscussionMessage::Pins { timeline: harness::general_timeline(), page: Ok(page) });
    drawn
}

#[test]
fn jump_and_unpin_send_theirs_and_unpin_is_only_for_who_may_pin() {
    let drawn = pins(&[Grant::ChannelRead, Grant::SendMessage, Grant::PinMessages]);
    let card = |who: &str, said: &str| control(&drawn, AccessibleRole::ListItem, &format!("{who}. {said}"));
    let (unpin, jump) = (WORDS.phrase(Phrase::Unpin).into_owned(), WORDS.phrase(Phrase::Jump).into_owned());
    crate::common::click(&drawn, control_in(&drawn, &card("Bo", BO_SAID), BUTTON, &unpin).centre);
    let sent = said(&drawn);
    assert!(
        matches!(discussed(&sent)[..], [DiscussionMessage::Unpin(id)] if *id == harness::message_id(2)),
        "{sent:?}"
    );
    crate::common::click(&drawn, control_in(&drawn, &card("grace", "bring the dice"), BUTTON, &jump).centre);
    let sent = said(&drawn);
    assert!(matches!(discussed(&sent)[..], [DiscussionMessage::Jump(3)]), "{sent:?}");
    let member = pins(&READ);
    assert!(crate::common::all(&member, BUTTON, &jump).len() == 2, "{:#?}", crate::common::labels(&member));
    assert!(crate::common::all(&member, BUTTON, &unpin).is_empty(), "who may not pin has no Unpin");
}

/// The reply bar over the composer, with the author mentioned and not, is the reference in both schemes.
#[test]
fn the_reply_bar_is_the_reference_with_the_mention_on_and_off() {
    let mut drawn = shown(chatting(&READ, Vec::new()));
    told(&mut drawn, DiscussionMessage::Reply(harness::message_id(1)));
    let mention = WORDS.phrase(Phrase::MentionAuthor).into_owned();
    let cancel = WORDS.phrase(Phrase::CancelReply).into_owned();
    let bar = Part::control(AccessibleRole::Switch, &mention)
        .span(Part::control(BUTTON, &cancel))
        .span(Part::control(AccessibleRole::TextInput, "Message #general"));
    let on = control(&drawn, AccessibleRole::Switch, &mention).element.accessible_checked();
    let (first, second) = if on == Some(false) {
        ("chat-reply-mention-off", "chat-reply")
    } else {
        ("chat-reply", "chat-reply-mention-off")
    };
    crate::common::part_both(&mut drawn, &bar, first);
    told(&mut drawn, DiscussionMessage::MentionAuthor);
    crate::common::part_both(&mut drawn, &bar, second);
}

/// The quoted line over a reply, live and with its original deleted, is the reference in both schemes.
#[test]
fn the_quoted_line_is_the_reference_live_and_deleted() {
    let mut gone = harness::said(4, 9, "grace", "");
    gone.body = None;
    let messages = vec![
        harness::said(2, 7, "bo", BO_SAID),
        reply(3, "grace", "on my way", 2),
        gone,
        reply(5, "bo", "what did grace say?", 4),
    ];
    let mut drawn = shown(chatting(&READ, messages));
    let live = format!("Bo: {BO_SAID}");
    let deleted = WORDS.phrase(Phrase::OriginalDeleted).into_owned();
    crate::common::part_both(&mut drawn, &Part::control(BUTTON, &live), "chat-reply-quoted");
    crate::common::part_both(&mut drawn, &Part::control(BUTTON, &deleted), "chat-reply-deleted");
}

/// The pins panel with Unpin, without it, and with nothing pinned is the reference in both schemes.
#[test]
fn the_pins_panel_is_the_reference_with_unpin_without_it_and_empty() {
    let title = WORDS.phrase(Phrase::PinnedMessages).into_owned();
    let panel = Part::control(AccessibleRole::Groupbox, &title);
    let pinner = [Grant::ChannelRead, Grant::SendMessage, Grant::PinMessages];
    crate::common::part_both(&mut pinned_panel(&pinner, true), &panel, "chat-pins");
    crate::common::part_both(&mut pinned_panel(&READ, true), &panel, "chat-pins-member");
    crate::common::part_both(&mut pinned_panel(&READ, false), &panel, "chat-pins-empty");
}

/// A pinned message's code block has its copy button, which asks for its pin's text and says "Copied" once it went,
/// the reference in both schemes; the same message in the timeline does not say it.
#[test]
fn a_pinned_messages_code_block_has_its_copy_button_which_says_it_copied() {
    let mut drawn = pinned_saying(&READ, true, "run:\n```sh\nmake all\n```");
    let title = WORDS.phrase(Phrase::PinnedMessages).into_owned();
    let panel = Part::control(AccessibleRole::Groupbox, &title);
    assert_eq!(crate::common::all(&drawn, BUTTON, "Copy code").len(), 2, "one in the timeline, one in the pins");
    let pinned = control_in(&drawn, &control(&drawn, AccessibleRole::Groupbox, &title), BUTTON, "Copy code").centre;
    drop(said(&drawn));
    crate::common::hover(&drawn, pinned);
    crate::common::settle(&mut drawn);
    crate::common::click(&drawn, pinned);
    let asked = said(&drawn);
    assert!(
        matches!(
            &asked[..],
            [WindowMessage::At(
                _,
                PlaceMessage::Discussion(DiscussionMessage::CopyCode { block: 0, from: screens::CodeIn::Pins, .. })
            )]
        ),
        "{asked:?}"
    );
    for message in asked {
        drop(drawn.window.update(message, crate::common::now()));
    }
    assert_eq!(drawn.window.copying(), Some("make all"));
    go(&mut drawn, WindowMessage::Copied(Ok(())));
    assert_eq!(crate::common::all(&drawn, BUTTON, "Copied").len(), 1, "the pin's alone says it");
    crate::common::part_both(&mut drawn, &panel, "chat-pins-code-copied");
}
