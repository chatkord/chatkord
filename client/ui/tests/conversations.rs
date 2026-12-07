//! The window in each state a whole-window conversation, thread, status or message-size reference holds, drawn on
//! the software renderer at the size those pictures have.
#![cfg(feature = "testing")]
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    reason = "a test crate: a failed step is the test failing"
)]

mod headless;

use choices::LookPick;
use design::{MessageSize, RunGap, Scheme};
use proto::chatkord_v1 as wire;
use proto::status::Choice;
use screens::harness::{self, ADA, Clock, every_switch_on, said};
use screens::{PersonFrom, PlaceId, PlaceMessage, Roll, StatusMessage, TalkMessage, Window, WindowMessage, chat};
use slint::PhysicalSize;
use std::path::PathBuf;
use std::time::Instant;
use terms::ConversationId;

/// The window every reference but the narrow one is drawn in.
const WINDOW: PhysicalSize = PhysicalSize::new(1280, 768);
/// The narrow window, which a thread covers the channel in.
const NARROW: PhysicalSize = PhysicalSize::new(669, 568);

fn clock() -> Clock {
    Clock(Instant::now())
}

fn talk(message: TalkMessage) -> PlaceMessage {
    PlaceMessage::Talk(message)
}

fn tell(window: &mut Window, id: PlaceId, message: PlaceMessage) {
    harness::tell(window, &clock(), id, message);
}

/// Ada in #general at a server that offers it all, its people listed; Bo's message there starts a thread.
fn talkative() -> (Window, PlaceId) {
    let (mut window, owls) = harness::chatting(&clock());
    every_switch_on(&mut window, &clock(), owls);
    harness::people_listed(&mut window, &clock(), owls);
    harness::roles_listed(&mut window, &clock(), owls);
    let mut root = said(2, 6, "bo", "anyone up for a game later?");
    root.thread = Some(chat::ThreadSummary {
        timeline: harness::timeline_id("t-thread"),
        replies: 3,
        last_reply_at: Some(root.created_at + 600),
    });
    tell(&mut window, owls, harness::told(root));
    (window, owls)
}

fn conversation(id: &str, with: Option<&str>, sendable: bool, unread: u32, text: &str) -> wire::Conversation {
    let mut told = harness::conversation_wire(id, with, sendable);
    told.last = Some(wire::Preview { user_id: with.map(str::to_owned), text: text.into(), created_at: 1_763_035_200 });
    told.standing = Some(wire::TimelineStanding {
        timeline_id: told.timeline_id.clone(),
        read: 1,
        unread,
        mentions: unread,
        followed: false,
    });
    told
}

/// Bo's conversation unread, and Cy's, whose other member is gone.
fn with_conversations() -> (Window, PlaceId) {
    let (mut window, owls) = talkative();
    harness::conversation_told(
        &mut window,
        &clock(),
        owls,
        conversation("c-bo", Some("bo"), true, 2, "see you at the table"),
    );
    harness::conversation_told(&mut window, &clock(), owls, conversation("c-cy", None, false, 0, "any time"));
    (window, owls)
}

fn open_conversation(window: &mut Window, owls: PlaceId, id: &str) {
    tell(window, owls, talk(TalkMessage::Show(Roll::Conversations)));
    tell(window, owls, talk(TalkMessage::OpenConversation(ConversationId::parse(id).unwrap())));
}

/// Ada signed in, the day known.
fn with_status() -> (Window, PlaceId) {
    let (mut window, owls) = talkative();
    let today = chat::local(harness::WALL, &chat::TimeZone::UTC).map(|at| at.date()).unwrap();
    window.update(WindowMessage::Today(today), clock().at());
    (window, owls)
}

fn chosen(window: &mut Window, owls: PlaceId, choice: Choice, until: Option<i64>) {
    tell(window, owls, talk(TalkMessage::StatusChosen(proto::status::Chosen { choice, until })));
}

/// The account's own popover, opened from its bar.
fn own_popover(window: &mut Window, owls: PlaceId) {
    let me = window.open().and_then(|place| place.me().cloned()).unwrap();
    window.update(WindowMessage::Person(owls, me, PersonFrom::AccountBar), clock().at());
}

/// Night Owls' #general open with its people listed and two runs, Ada's and Bo's, the second of two messages.
fn chat_rows() -> Window {
    let (mut window, owls) = harness::chatting(&clock());
    harness::people_listed(&mut window, &clock(), owls);
    let messages = vec![
        said(1, 1, ADA, "who's around tonight?"),
        said(2, 2, "bo", "yes! give me ten minutes"),
        said(3, 3, "bo", "and a long one that wraps once the text is large enough to need a second line"),
    ];
    let page = chat::Page { messages, older: false, newer: false, revision: 3 };
    harness::tell(&mut window, &clock(), owls, harness::first_page(page));
    window
}

/// Appearance, opened from Night Owls' channel.
fn appearance() -> Window {
    let (mut window, _) = harness::chatting(&clock());
    window.update(WindowMessage::OpenDevice(screens::DevicePage::Appearance), clock().at());
    window
}

fn picked(window: &mut Window, picks: &[LookPick]) {
    for pick in picks {
        window.update(WindowMessage::Look(*pick), clock().at());
    }
}

fn size(px: u16) -> MessageSize {
    MessageSize::of_px(px).unwrap()
}

fn gap(px: u16) -> RunGap {
    RunGap::of_px(px).unwrap()
}

/// Every reference a state is drawn for.
const NAMES: [&str; 20] = [
    "talk-dm-list",
    "talk-dm-list-empty",
    "talk-thread-list-empty",
    "talk-dm-open",
    "talk-dm-channels",
    "talk-dm-gone",
    "talk-thread-open",
    "talk-thread-narrow",
    "talk-dm-person",
    "talk-account-person",
    "talk-notifications",
    "talk-status-menu",
    "talk-status-pick",
    "talk-status-dnd",
    "talk-status-invisible",
    "talk-members-status",
    "talk-rail-badge",
    "messages-preview-smallest",
    "messages-preview-largest",
    "messages-rows-24",
];

/// One's own card's statuses opened beside it by a press on its status row, the one row on the card that opens a
/// menu, and the window drawn again.
fn statuses_opened(drawn: &mut headless::Drawn) -> Vec<slint::Rgb8Pixel> {
    use i_slint_backend_testing::AccessibleRole;
    use slint::platform::{PointerEventButton, WindowEvent};
    let shown = ui::headless::shown_elements(drawn);
    let wide = design::PERSON_CARD_WIDTH + 2.0 * design::PERSON_CARD_EDGE;
    let card = shown
        .iter()
        .find(|found| {
            found.element.accessible_role() == Some(AccessibleRole::Groupbox) && (found.size.width - wide).abs() < 0.5
        })
        .expect("the card");
    let row = shown
        .iter()
        .find(|found| {
            found.element.accessible_role() == Some(AccessibleRole::ListItem)
                && found.element.accessible_expandable() == Some(true)
                && found.inside(card)
        })
        .expect("its status row");
    let (position, button) = (row.centre, PointerEventButton::Left);
    let window = slint::ComponentHandle::window(drawn.shown.component());
    window.dispatch_event(WindowEvent::PointerMoved { position });
    window.dispatch_event(WindowEvent::PointerPressed { position, button });
    window.dispatch_event(WindowEvent::PointerReleased { position, button });
    drawn.settle(|| clock().at())
}

/// The window in the state the reference `name` holds, and the size it is drawn at.
fn state(name: &str) -> (Window, PhysicalSize) {
    let both = |window| (window, WINDOW);
    match name {
        "talk-dm-list" => {
            let (mut window, owls) = with_conversations();
            tell(&mut window, owls, talk(TalkMessage::Show(Roll::Conversations)));
            both(window)
        }
        "talk-dm-list-empty" | "talk-thread-list-empty" => {
            let (mut window, owls) = talkative();
            tell(&mut window, owls, talk(TalkMessage::Conversations(Ok(wire::Conversations::default()))));
            tell(&mut window, owls, talk(TalkMessage::Followed(Ok(wire::FollowedThreads::default()))));
            tell(&mut window, owls, talk(TalkMessage::Show(Roll::Conversations)));
            if name == "talk-thread-list-empty" {
                tell(&mut window, owls, talk(TalkMessage::Show(Roll::Threads)));
            }
            both(window)
        }
        "talk-dm-open" | "talk-dm-channels" => {
            let (mut window, owls) = with_conversations();
            open_conversation(&mut window, owls, "c-bo");
            if name == "talk-dm-channels" {
                let typed = screens::DiscussionMessage::Draft("the rules are in #".into());
                tell(&mut window, owls, PlaceMessage::Discussion(typed));
            }
            both(window)
        }
        "talk-dm-gone" => {
            let (mut window, owls) = with_conversations();
            open_conversation(&mut window, owls, "c-cy");
            both(window)
        }
        "talk-thread-open" | "talk-thread-narrow" => {
            let (mut window, owls) = talkative();
            tell(&mut window, owls, talk(TalkMessage::StartThread(harness::message_id(2))));
            (window, if name == "talk-thread-narrow" { NARROW } else { WINDOW })
        }
        "talk-dm-person" => {
            let (mut window, owls) = talkative();
            window.update(WindowMessage::Person(owls, harness::member("bo"), PersonFrom::Members), clock().at());
            both(window)
        }
        "talk-account-person" => {
            let (mut window, owls) = talkative();
            own_popover(&mut window, owls);
            both(window)
        }
        "talk-notifications" => {
            let (mut window, _) = with_status();
            window.update(WindowMessage::OpenDevice(screens::DevicePage::Notifications), clock().at());
            both(window)
        }
        "talk-status-menu" | "talk-status-pick" => {
            let (mut window, owls) = with_status();
            own_popover(&mut window, owls);
            if name == "talk-status-pick" {
                window.update(WindowMessage::Status(StatusMessage::Pick(Choice::DoNotDisturb)), clock().at());
            }
            both(window)
        }
        "talk-status-dnd" | "talk-status-invisible" => {
            let (mut window, owls) = with_status();
            chosen(&mut window, owls, Choice::DoNotDisturb, Some(harness::WALL + 86_400));
            if name == "talk-status-invisible" {
                chosen(&mut window, owls, Choice::Invisible, None);
                own_popover(&mut window, owls);
                own_popover(&mut window, owls);
            }
            both(window)
        }
        "talk-members-status" => {
            let (mut window, owls) = with_status();
            let shown = vec![
                (harness::member("grace"), proto::status::Shown::Away.into()),
                (harness::member("bo"), proto::status::Shown::DoNotDisturb.into()),
            ];
            tell(&mut window, owls, PlaceMessage::People(screens::PeopleMessage::Presence { generation: 2, shown }));
            both(window)
        }
        "talk-rail-badge" => {
            let (mut window, owls) = talkative();
            window.update(WindowMessage::Open(window.places()[0].id()), clock().at());
            harness::conversation_told(&mut window, &clock(), owls, conversation("c-bo", Some("bo"), true, 3, "hi"));
            tell(&mut window, owls, harness::told(said(5, 12, "bo", "hello")));
            both(window)
        }
        "messages-preview-smallest" => {
            let mut window = appearance();
            picked(&mut window, &[LookPick::MessageSize(size(12)), LookPick::RunGap(gap(0))]);
            both(window)
        }
        "messages-preview-largest" => {
            let mut window = appearance();
            picked(&mut window, &[LookPick::MessageSize(size(24)), LookPick::RunGap(gap(24))]);
            both(window)
        }
        "messages-rows-24" => {
            let mut window = chat_rows();
            picked(&mut window, &[LookPick::MessageSize(size(24))]);
            both(window)
        }
        other => panic!("no state for {other}"),
    }
}

#[test]
fn every_conversation_state_renders() {
    let out = std::env::var_os("STATES_OUT").map(PathBuf::from);
    if let Some(out) = &out {
        std::fs::create_dir_all(out).unwrap();
    }
    for (scheme_name, scheme) in [("dark", Scheme::Dark), ("light", Scheme::Light)] {
        for name in NAMES {
            let (window, size) = state(name);
            let mut drawn = headless::Drawn::new(window, scheme, size);
            let mut pixels = drawn.settle(|| clock().at());
            if matches!(name, "talk-status-menu" | "talk-status-pick") {
                pixels = statuses_opened(&mut drawn);
            }
            assert!(pixels.windows(2).any(|pair| pair[0] != pair[1]), "{name} is one flat colour");
            if let Some(out) = &out {
                headless::write(&out.join(format!("{name}-{scheme_name}.png")), &pixels, size);
            }
        }
    }
}
