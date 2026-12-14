//! Direct messages, threads, the person popover and one's status: the side pane's two rows and the lists they open, a
//! conversation (also one whose other member is gone), a message's thread chip and menu, the thread beside the
//! channel (wide and narrow), the popover's Message, the account's statuses and the rail's unread mark.

use std::time::Instant;

use design::Scheme;
use i_slint_backend_testing::AccessibleRole;
use proto::chatkord_v1 as wire;
use proto::status::Choice;
use screens::harness::{self, ADA, Clock, every_switch_on, said as told_by};
use screens::{
    CustomMessage, DiscussionMessage, PersonCardPick, PersonFrom, PlaceId, PlaceMessage, Roll, StatusMessage,
    TalkMessage, Window, WindowMessage, chat,
};
use slint::platform::{Key, PointerEventButton, WindowEvent};
use slint::{ComponentHandle, LogicalPosition, PhysicalSize};
use terms::{ConversationId, TimelineId};
use ui::headless::{Drawn, Part};

use crate::common::{
    all, click, control, control_in, hover, key, labels, now, part, part_both, parts, said, settle, shows, texts, typed,
};
use ui::headless::Found;

const BUTTON: AccessibleRole = AccessibleRole::Button;
const ITEM: AccessibleRole = AccessibleRole::ListItem;
const LIST: AccessibleRole = AccessibleRole::List;
const TEXT: AccessibleRole = AccessibleRole::Text;
const FIELD: AccessibleRole = AccessibleRole::TextInput;

/// The canvas's window.
const WINDOW: PhysicalSize = PhysicalSize::new(1280, 768);
/// The canvas's narrow window, which a thread covers the channel in.
const NARROW: PhysicalSize = PhysicalSize::new(669, 568);

fn clock() -> Clock {
    Clock(Instant::now())
}

fn talk(message: TalkMessage) -> PlaceMessage {
    PlaceMessage::Talk(message)
}

fn tell(window: &mut Window, id: PlaceId, message: PlaceMessage) {
    drop(harness::tell(window, &clock(), id, message));
}

/// Ada in #general at a server that offers it all, its people listed; Bo's message there starts a thread.
fn talkative() -> (Window, PlaceId) {
    let (mut window, owls) = harness::chatting(&clock());
    every_switch_on(&mut window, &clock(), owls);
    harness::people_listed(&mut window, &clock(), owls);
    harness::roles_listed(&mut window, &clock(), owls);
    let mut root = told_by(2, 6, "bo", "anyone up for a game later?");
    root.thread = Some(chat::ThreadSummary {
        timeline: harness::timeline_id("t-thread"),
        replies: 3,
        last_reply_at: Some(root.created_at + 600),
    });
    tell(&mut window, owls, harness::told(root));
    window.set_room(screens::frame::Room { width: WINDOW.width as f32, height: WINDOW.height as f32 });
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

/// Opens the thread on bo's message, as "Reply in thread" does where the message has one.
fn start_thread(window: &mut Window, owls: PlaceId) {
    tell(window, owls, talk(TalkMessage::StartThread(harness::message_id(2))));
}

/// The thread on bo's message open beside #general.
fn with_thread() -> (Window, PlaceId) {
    let (mut window, owls) = talkative();
    start_thread(&mut window, owls);
    (window, owls)
}

/// `window` shown at `size`, settled.
fn drawn(window: Window, size: PhysicalSize) -> Drawn {
    let mut drawn = Drawn::new(window, Scheme::Dark, size);
    settle(&mut drawn);
    drop(said(&drawn));
    drawn
}

/// `message` of the server `id` told to the model and the window shown again.
fn say(drawn: &mut Drawn, id: PlaceId, message: PlaceMessage) {
    tell(&mut drawn.window, id, message);
    drawn.shown.show(&drawn.window);
    settle(drawn);
    drop(said(drawn));
}

/// `message` given to the model and the window shown again.
fn go(drawn: &mut Drawn, message: WindowMessage) {
    drop(drawn.window.update(message, now()));
    drawn.shown.show(&drawn.window);
    settle(drawn);
    drop(said(drawn));
}

/// What the window said, given to the model, and the window shown again.
fn feed(drawn: &mut Drawn) -> Vec<WindowMessage> {
    let sent = said(drawn);
    for message in &sent {
        drop(drawn.window.update(message.clone(), now()));
    }
    drawn.shown.show(&drawn.window);
    settle(drawn);
    sent
}

/// What the window said when the pointer pressed the control of `role` named `label`.
fn pressed(drawn: &Drawn, role: AccessibleRole, label: &str) -> Vec<WindowMessage> {
    click(drawn, control(drawn, role, label).centre);
    said(drawn)
}

/// Whether `messages` hold `wanted` for the open server's talk.
fn sent(messages: &[WindowMessage], wanted: &TalkMessage) -> bool {
    messages.iter().any(|message| {
        matches!(message, WindowMessage::At(_, PlaceMessage::Talk(done)) if format!("{done:?}") == format!("{wanted:?}"))
    })
}

/// The drafts the channel's composer, and the thread's, reported.
fn drafts(said: &[WindowMessage]) -> (Vec<String>, Vec<String>) {
    let (mut channel, mut thread) = (Vec::new(), Vec::new());
    for message in said {
        match message {
            WindowMessage::At(_, PlaceMessage::Discussion(DiscussionMessage::Draft(text))) => {
                channel.push(text.clone())
            }
            WindowMessage::At(_, PlaceMessage::Thread(DiscussionMessage::Draft(text))) => thread.push(text.clone()),
            _ => {}
        }
    }
    (channel, thread)
}

/// The label of the one control of `role` whose label starts with `start`.
fn starting(drawn: &Drawn, role: AccessibleRole, start: &str) -> String {
    let found: Vec<String> = labels(drawn)
        .into_iter()
        .filter_map(|each| each.strip_prefix(&format!("{role:?} ")).map(str::to_string))
        .filter(|label| label.starts_with(start))
        .collect();
    assert_eq!(found.len(), 1, "one {role:?} starting {start:?}: {:#?}", labels(drawn));
    found[0].clone()
}

fn word(phrase: words::Phrase) -> String {
    crate::fixtures::WORDS.phrase(phrase).to_string()
}

/// The account's own popover, opened from its bar.
fn own_popover(drawn: &mut Drawn, owls: PlaceId) {
    let me = drawn.window.open().and_then(|place| place.me().cloned()).expect("signed in");
    go(drawn, WindowMessage::Person(owls, me, PersonFrom::AccountBar));
}

/// The group named for Ada `wide` across: her card's popover, or the statuses beside it.
fn ada_group(drawn: &Drawn, wide: f32) -> Option<Found> {
    all(drawn, AccessibleRole::Groupbox, "Ada").into_iter().find(|found| (found.size.width - wide).abs() < 0.5)
}

/// One's own card's popover.
fn own_card(drawn: &Drawn) -> Found {
    ada_group(drawn, design::PERSON_POPOUT_WIDTH).unwrap_or_else(|| panic!("the card: {:#?}", labels(drawn)))
}

/// One's own card's status row, the one row on it that opens a menu.
fn status_row(drawn: &Drawn) -> Found {
    let card = own_card(drawn);
    crate::common::all_of(drawn, ITEM)
        .into_iter()
        .find(|row| row.inside(&card) && row.element.accessible_expandable() == Some(true))
        .unwrap_or_else(|| panic!("the status row: {:#?}", labels(drawn)))
}

/// The statuses beside one's own card, opened by its status row.
fn statuses(drawn: &mut Drawn) -> Found {
    click(drawn, status_row(drawn).centre);
    settle(drawn);
    ada_group(drawn, design::STATUS_MENU_WIDTH).unwrap_or_else(|| panic!("the statuses: {:#?}", labels(drawn)))
}

/// The server telling the account it chose `choice` until `until`.
fn chosen(drawn: &mut Drawn, owls: PlaceId, choice: Choice, until: Option<i64>) {
    say(drawn, owls, talk(TalkMessage::StatusChosen(proto::status::Chosen { choice, until })));
}

/// Ada signed in, the day known.
fn with_status() -> (Drawn, PlaceId) {
    let (mut window, owls) = talkative();
    let today = chat::local(harness::WALL, &chat::TimeZone::UTC).map(|at| at.date()).expect("a day");
    drop(window.update(WindowMessage::Today(today), now()));
    (drawn(window, WINDOW), owls)
}

#[test]
fn the_side_pane_offers_threads_which_open_their_list() {
    let (window, _) = talkative();
    let drawn = drawn(window, WINDOW);
    let rows = labels(&drawn);
    assert!(rows.iter().any(|said| said == "ListItem Threads"), "{rows:#?}");
    let pressing = pressed(&drawn, ITEM, "Threads");
    assert!(sent(&pressing, &TalkMessage::Show(Roll::Threads)), "{pressing:?}");
    let drawn = self::drawn(harness::chatting(&clock()).0, WINDOW);
    assert!(!shows(&drawn, ITEM, "Threads"), "a server without them");
}

#[test]
fn a_list_with_no_rows_says_so() {
    let (window, owls) = talkative();
    let mut drawn = drawn(window, WINDOW);
    say(&mut drawn, owls, talk(TalkMessage::Followed(Ok(wire::FollowedThreads::default()))));
    say(&mut drawn, owls, talk(TalkMessage::Show(Roll::Threads)));
    let main = labels(&drawn);
    let members = format!("List {}", word(words::Phrase::Members));
    let content = main.iter().skip_while(|said| !said.starts_with("Main")).take_while(|said| **said != members);
    let rows = content.filter(|said| said.starts_with("ListItem"));
    assert_eq!(rows.count(), 0, "{main:#?}");
    let panel = screens::Slate::without(Roll::Threads);
    let said = crate::fixtures::WORDS.say(&panel.title.expect("a title"));
    assert!(texts(&drawn).contains(&said.to_string()), "it says {said:?}: {:#?}", texts(&drawn));
    part_both(&mut drawn, &Part::component("PlaceContent"), "talk-thread-list-empty");
}

/// Home showing the conversation `id`, as a row of its list or the rail's tile opens it.
fn at_home(drawn: &mut Drawn, owls: PlaceId, id: &str) {
    go(drawn, WindowMessage::HomeOpen(owls, ConversationId::parse(id).unwrap()));
}

#[test]
fn a_conversation_at_home_has_no_way_back_and_no_pins_and_one_whose_member_is_gone_has_no_composer_and_says_so() {
    let (window, owls) = with_conversations();
    let mut drawn = drawn(window, WINDOW);
    at_home(&mut drawn, owls, "c-bo");
    assert!(!shows(&drawn, BUTTON, &word(words::Phrase::PinnedMessages)));
    assert!(shows(&drawn, FIELD, "Message @Bo"), "{:#?}", labels(&drawn));
    assert!(
        !labels(&drawn).iter().any(|said| said.starts_with("Button Back")),
        "a conversation is no list's row, so it has no way back: {:#?}",
        labels(&drawn)
    );
    part_both(&mut drawn, &Part::component("PlaceContent"), "talk-dm-open");
    at_home(&mut drawn, owls, "c-cy");
    let fields = labels(&drawn).into_iter().filter(|said| said.starts_with("TextInput") && !said.contains("Search"));
    assert_eq!(fields.count(), 0, "no composer, the header's search apart: {:#?}", labels(&drawn));
    assert!(shows(&drawn, TEXT, "Former member is no longer on this server."), "{:#?}", labels(&drawn));
    part_both(&mut drawn, &Part::component("PlaceContent"), "talk-dm-gone");
}

/// A `#` typed in a conversation offers the channels the writer sees.
#[test]
fn a_conversation_offers_the_channels_the_writer_sees() {
    let (window, owls) = with_conversations();
    let mut drawn = drawn(window, WINDOW);
    at_home(&mut drawn, owls, "c-bo");
    let before = all(&drawn, ITEM, "general").len();
    say(&mut drawn, owls, PlaceMessage::Home(DiscussionMessage::Draft("the rules are in #".into())));
    assert_eq!(all(&drawn, ITEM, "general").len(), before + 1, "the chooser offers it: {:#?}", labels(&drawn));
    part_both(&mut drawn, &Part::component("Chooser").layered(), "talk-dm-channels");
}

#[test]
fn a_message_with_a_thread_shows_its_chip_which_opens_it_and_its_menu_offers_a_reply_in_thread() {
    let (window, owls) = talkative();
    let mut drawn = drawn(window, WINDOW);
    let chip = starting(&drawn, BUTTON, "3 replies");
    let pressing = pressed(&drawn, BUTTON, &chip);
    assert!(sent(&pressing, &TalkMessage::OpenThread(harness::message_id(2))), "{pressing:?}");
    say(&mut drawn, owls, PlaceMessage::Discussion(DiscussionMessage::Menu(harness::message_id(2))));
    let pressing = pressed(&drawn, ITEM, &word(words::Phrase::ReplyInThread));
    assert!(sent(&pressing, &TalkMessage::StartThread(harness::message_id(2))), "{pressing:?}");

    let mut root = told_by(2, 9, "bo", "anyone up for a game later?");
    root.thread =
        Some(chat::ThreadSummary { timeline: harness::timeline_id("t-thread"), replies: 0, last_reply_at: None });
    say(&mut drawn, owls, harness::told(root));
    let chips = labels(&drawn).into_iter().filter(|said| said.starts_with("Button") && said.contains(" repl")).count();
    assert_eq!(chips, 0, "nothing to open, so nothing to press: {:#?}", labels(&drawn));
}

#[test]
fn a_right_press_on_a_messages_words_asks_for_its_menu() {
    let (window, _) = talkative();
    let drawn = drawn(window, WINDOW);
    let words = all(&drawn, AccessibleRole::Text, "anyone up for a game later?").into_iter().next().expect("its words");
    let position = LogicalPosition::new(words.at.x + 4.0, words.at.y + words.size.height / 2.0);
    let (window, button) = (drawn.shown.component().window(), PointerEventButton::Right);
    window.dispatch_event(WindowEvent::PointerMoved { position });
    window.dispatch_event(WindowEvent::PointerPressed { position, button });
    window.dispatch_event(WindowEvent::PointerReleased { position, button });
    let asked = said(&drawn);
    let menu = |message: &WindowMessage| matches!(message, WindowMessage::At(_, PlaceMessage::Discussion(DiscussionMessage::Menu(id))) if *id == harness::message_id(2));
    assert!(asked.iter().any(menu), "{asked:?}");
}

#[test]
fn one_composer_holds_the_keyboard_as_a_thread_opens_beside_the_channel_and_a_reply_begins_there() {
    let (window, owls) = talkative();
    let mut drawn = drawn(window, WINDOW);
    typed(&drawn, "a");
    assert_eq!(drafts(&feed(&mut drawn)), (vec!["a".into()], vec![]), "the channel's composer has it first");
    start_thread(&mut drawn.window, owls);
    drawn.shown.show(&drawn.window);
    settle(&mut drawn);
    typed(&drawn, "b");
    let typing = drafts(&feed(&mut drawn));
    assert_eq!(typing, (vec![], vec!["b".into()]), "the thread opened took the keyboard, and the channel's let it go");
    say(&mut drawn, owls, PlaceMessage::Discussion(DiscussionMessage::Reply(harness::message_id(2))));
    typed(&drawn, "c");
    let typing = drafts(&feed(&mut drawn));
    assert_eq!(typing, (vec!["ac".into()], vec![]), "the reply begun took it back, and the thread's let it go");
}

#[test]
fn a_space_typed_in_a_thread_begun_from_the_menu_reaches_the_thread_and_not_the_menu_left_behind() {
    let (window, owls) = talkative();
    let mut drawn = drawn(window, WINDOW);
    say(&mut drawn, owls, PlaceMessage::Discussion(DiscussionMessage::Menu(harness::message_id(2))));
    let pressing = pressed(&drawn, ITEM, &word(words::Phrase::ReplyInThread));
    assert!(sent(&pressing, &TalkMessage::StartThread(harness::message_id(2))), "{pressing:?}");
    for message in pressing {
        drop(drawn.window.update(message, now()));
    }
    drawn.shown.show(&drawn.window);
    settle(&mut drawn);
    hover(&drawn, LogicalPosition::new(640.0, 300.0));
    typed(&drawn, "why x");
    let typing = feed(&mut drawn);
    let replied = typing
        .iter()
        .any(|message| matches!(message, WindowMessage::At(_, PlaceMessage::Discussion(DiscussionMessage::Reply(_)))));
    assert!(!replied, "the space pressed the menu's Reply: {typing:?}");
    let thread = ["w", "wh", "why", "why ", "why x"].map(String::from).to_vec();
    assert_eq!(drafts(&typing), (vec![], thread));
}

#[test]
fn a_thread_open_beside_the_channel_has_its_bell_and_its_close_and_a_composer_of_its_own() {
    let (window, _) = with_thread();
    let mut drawn = drawn(window, WINDOW);
    part_both(&mut drawn, &Part::component("PlaceContent"), "talk-thread-open");
    assert!(shows(&drawn, FIELD, &word(words::Phrase::ReplyInThread)), "{:#?}", labels(&drawn));
    assert!(shows(&drawn, FIELD, "Message #general"), "the channel's too");
    let timeline = TimelineId::parse("t-thread").unwrap();
    let pressing = pressed(&drawn, BUTTON, &word(words::Phrase::FollowThread));
    assert!(
        sent(&pressing, &TalkMessage::Follow { timeline, follow: true }),
        "one who opens a thread follows it only once they reply or ask: {pressing:?}"
    );
    let pressing = pressed(&drawn, BUTTON, &word(words::Phrase::CloseThread));
    assert!(sent(&pressing, &TalkMessage::CloseThread), "{pressing:?}");
}

#[test]
fn a_thread_covers_the_channel_where_there_is_no_room_for_both_and_its_back_arrow_closes_it() {
    let (window, _) = with_thread();
    let mut drawn = drawn(window, NARROW);
    part_both(&mut drawn, &Part::component("PlaceContent"), "talk-thread-narrow");
    assert!(!shows(&drawn, BUTTON, &word(words::Phrase::CloseThread)), "a back arrow stands where the close does");
    assert!(!shows(&drawn, FIELD, "Message #general"), "the channel is covered: {:#?}", labels(&drawn));
    let pressing = pressed(&drawn, BUTTON, &word(words::Phrase::Back));
    assert!(sent(&pressing, &TalkMessage::CloseThread), "{pressing:?}");
}

#[test]
fn the_members_column_goes_while_a_thread_leaves_the_channel_less_than_its_least() {
    let members = word(words::Phrase::Members);
    let (mut window, _) = with_thread();
    window.set_room(screens::frame::Room { width: 1480.0, height: WINDOW.height as f32 });
    let wide = drawn(window, PhysicalSize::new(1480, WINDOW.height));
    assert!(shows(&wide, LIST, &members), "room for the channel, the thread and the members: {:#?}", labels(&wide));
    let (window, _) = with_thread();
    let drawn = drawn(window, WINDOW);
    assert!(!shows(&drawn, LIST, &members), "{:#?}", labels(&drawn));
    assert!(shows(&drawn, BUTTON, &word(words::Phrase::ShowMembers)), "the toggle says the column is away");
}

#[test]
fn the_popover_of_a_member_offers_message_and_no_volume_and_stands_beside_their_row() {
    let (window, owls) = talkative();
    let mut drawn = drawn(window, WINDOW);
    let row =
        all(&drawn, ITEM, "Bo").into_iter().max_by(|a, b| a.at.x.total_cmp(&b.at.x)).expect("Bo's row in the column");
    go(&mut drawn, WindowMessage::Person(owls, harness::member("bo"), PersonFrom::Members));
    part_both(&mut drawn, &Part::component("PersonCard").layered(), "talk-dm-person");
    let message = word(words::Phrase::Message);
    let pressing = pressed(&drawn, BUTTON, &message);
    let foot = WindowMessage::PersonCardPick(PersonCardPick::Foot);
    assert!(pressing.iter().any(|said| format!("{said:?}") == format!("{foot:?}")), "{pressing:?}");
    assert!(!labels(&drawn).iter().any(|said| said.ends_with(" Volume")), "{:#?}", labels(&drawn));
    let card = control(&drawn, AccessibleRole::Groupbox, "Bo");
    assert!((card.at.y - row.at.y).abs() < 1.0, "level with the row's top: {:?} {:?}", card.at, row.at);
    let gap = row.at.x - (card.at.x + card.size.width);
    assert!((gap - design::Space::Xl.px()).abs() < 1.0, "clear of the column, left of the row: {gap}");
}

#[test]
fn a_members_popover_open_as_the_window_is_built_stands_beside_their_row() {
    let (mut window, owls) = talkative();
    drop(window.update(WindowMessage::Person(owls, harness::member("bo"), PersonFrom::Members), now()));
    let drawn = drawn(window, WINDOW);
    let row =
        all(&drawn, ITEM, "Bo").into_iter().max_by(|a, b| a.at.x.total_cmp(&b.at.x)).expect("Bo's row in the column");
    let card = control(&drawn, AccessibleRole::Groupbox, "Bo");
    assert!((card.at.y - row.at.y).abs() < 1.0, "level with the row's top: {:?} {:?}", card.at, row.at);
    let gap = row.at.x - (card.at.x + card.size.width);
    assert!((gap - design::Space::Xl.px()).abs() < 1.0, "clear of the column, left of the row: {gap}");
}

#[test]
fn the_popover_of_a_seat_stands_a_gap_right_of_it_level_with_its_top() {
    let mut drawn = drawn(crate::fixtures::call(&["Ada Lovelace", "Bo"]), WINDOW);
    let owls = crate::fixtures::first(&drawn.window);
    let pane = crate::common::pane(&drawn);
    let seat = crate::common::control_in(&drawn, &pane, ITEM, "Bo");
    go(&mut drawn, WindowMessage::Person(owls, harness::member("bo"), PersonFrom::Seat));
    // Bo's call card is a group named for him too; the popover is the one a person's card wide.
    let mut cards = all(&drawn, AccessibleRole::Groupbox, "Bo");
    let wide = design::PERSON_POPOUT_WIDTH;
    cards.retain(|card| (card.size.width - wide).abs() < 0.5);
    assert_eq!(cards.len(), 1, "the popover: {:#?}", labels(&drawn));
    let card = cards.remove(0);
    assert!((card.at.y - seat.at.y).abs() < 1.0, "level with the seat's top: {:?} {:?}", card.at, seat.at);
    let gap = card.at.x - (seat.at.x + seat.size.width);
    assert!((gap - design::Space::S.px()).abs() < 1.0, "a gap right of the seat: {gap} {:?} {:?}", card.at, seat.at);
}

#[test]
fn the_account_bar_opens_ones_own_popover_above_it_with_no_message_and_no_volume() {
    let (window, owls) = talkative();
    let mut drawn = drawn(window, WINDOW);
    let me = drawn.window.open().and_then(|place| place.me().cloned()).expect("signed in");
    let bar = "Open user menu for Ada";
    let pressing = pressed(&drawn, BUTTON, bar);
    let opened: Vec<_> = pressing.iter().filter(|said| matches!(said, WindowMessage::Person(..))).collect();
    assert!(
        matches!(&opened[..], [WindowMessage::Person(_, who, PersonFrom::AccountBar)] if *who == me),
        "the bar opens one's own: {pressing:?}"
    );
    own_popover(&mut drawn, owls);
    part_both(&mut drawn, &Part::component("PersonCard").layered(), "talk-account-person");
    let found = labels(&drawn);
    assert!(!found.iter().any(|said| said.ends_with(" Message") || said.ends_with(" Volume")), "{found:#?}");
    let bar = control(&drawn, BUTTON, bar);
    let card = control(&drawn, AccessibleRole::Groupbox, "Ada");
    assert!(
        (bar.at.y - (card.at.y + card.size.height) - design::Space::M.px()).abs() < 1.0,
        "a margin above the panel's person: {:?} {:?} {:?}",
        card.at,
        card.size,
        bar.at
    );
    assert!((card.at.x - bar.at.x).abs() < 1.0, "level with the bar's button: {:?} {:?}", card.at, bar.at);
}

#[test]
fn the_notifications_page_switches_desktop_notifications() {
    let (mut drawn, _) = with_status();
    go(&mut drawn, WindowMessage::OpenDevice(screens::DevicePage::Notifications));
    part_both(&mut drawn, &Part::component("SettingsContent"), "talk-notifications");
    let popups = word(words::Phrase::EnableDesktopNotifications);
    assert_eq!(control(&drawn, AccessibleRole::Switch, &popups).element.accessible_checked(), Some(true));
    let pressing = pressed(&drawn, AccessibleRole::Switch, &popups);
    assert!(
        matches!(
            &pressing[..],
            [WindowMessage::SettingsRow(screens::RowId::DesktopNotifications, screens::RowDid::Toggled)]
        ),
        "{pressing:?}"
    );
}

#[test]
fn the_account_popover_lists_the_statuses_and_a_pick_opens_its_durations() {
    let (mut drawn, owls) = with_status();
    own_popover(&mut drawn, owls);
    let menu = statuses(&mut drawn);
    part_both(&mut drawn, &Part::component("Popover").layered(), "talk-status-menu");
    for (name, chosen) in [("Online", true), ("Idle", false), ("Do not disturb", false), ("Invisible", false)] {
        let radio = control_in(&drawn, &menu, ITEM, name);
        assert_eq!(radio.element.accessible_checked(), Some(chosen), "{name}");
    }
    let pressing = pressed(&drawn, ITEM, "Do not disturb");
    let picked =
        |message: &WindowMessage| matches!(message, WindowMessage::Status(StatusMessage::Pick(Choice::DoNotDisturb)));
    assert!(pressing.iter().any(picked), "{pressing:?}");
    go(&mut drawn, WindowMessage::Status(StatusMessage::Pick(Choice::DoNotDisturb)));
    part_both(&mut drawn, &Part::component("Popover").layered(), "talk-status-pick-menu");
    part_both(&mut drawn, &Part::component("Submenu").layered(), "talk-status-pick");
    let pressing = pressed(&drawn, ITEM, &crate::fixtures::WORDS.phrase(words::Phrase::StatusForEightHours));
    let eight_hours = |message: &WindowMessage| {
        matches!(message, WindowMessage::Status(StatusMessage::For(screens::StatusFor::Hours8)))
    };
    assert!(pressing.iter().any(eight_hours), "{pressing:?}");
}

/// The status row opens the statuses beside the card, a gap to its right level with the row, and the card stays
/// open under them: Slint closes a popup's siblings as another opens.
#[test]
fn the_own_cards_status_row_opens_the_statuses_beside_it_and_the_card_stays_open() {
    let (mut drawn, owls) = with_status();
    own_popover(&mut drawn, owls);
    let row = status_row(&drawn);
    assert_eq!(row.element.accessible_label().as_deref(), Some("Online"), "it says the status held");
    assert_eq!(row.element.accessible_expanded(), Some(false));
    let menu = statuses(&mut drawn);
    assert_eq!(status_row(&drawn).element.accessible_expanded(), Some(true), "it says the statuses are open");
    let card = own_card(&drawn);
    let gap = menu.at.x - (card.at.x + card.size.width);
    assert!((gap - design::STATUS_MENU_AWAY).abs() < 1.0, "a gap right of the card: {:?} {:?}", menu.at, card.at);
    // Level with the row, or, where the row is too near the window's foot, as low as the window lets a popup stand.
    let foot = WINDOW.height as f32 - (menu.at.y + menu.size.height);
    let level = (menu.at.y - row.at.y).abs() < 1.0;
    assert!(level || (menu.at.y < row.at.y && foot < 24.0), "level with the row: {:?} {:?}", menu.at, row.at);
    assert!(shows(&drawn, BUTTON, "Edit profile"), "the card's button still shows: {:#?}", labels(&drawn));
    key(&drawn, Key::Escape);
    settle(&mut drawn);
    assert!(ada_group(&drawn, design::STATUS_MENU_WIDTH).is_none(), "Escape closes the statuses");
    drop(own_card(&drawn));
}

/// One's own popover's action group holds the status row alone, 42 high: Copy user ID waits for the
/// developer mode that brings it, so no dead control shows.
#[test]
fn the_own_popovers_action_group_is_the_status_row_alone_42_high() {
    let (mut drawn, owls) = with_status();
    own_popover(&mut drawn, owls);
    let found = labels(&drawn);
    assert!(!found.iter().any(|said| said.contains("Copy user ID")), "no Copy user ID on one's own: {found:#?}");
    let row = status_row(&drawn);
    let height = design::OWN_CARD_ACTION_ICON + 2.0 * design::OWN_CARD_ACTION_PAD_Y;
    assert_eq!(row.size.height, height);
    assert!((row.size.height - 42.0).abs() < 0.5, "{:?}", row.size);
}

/// One's own popover over the account bar is the user-area popover: the account's username under its name, no
/// Member since and no Roles, and its name presses nothing.
#[test]
fn the_own_popover_says_the_username_and_lists_no_roles_and_its_name_presses_nothing() {
    let (mut drawn, owls) = with_status();
    own_popover(&mut drawn, owls);
    let username = drawn.window.open().and_then(|place| place.identity().map(str::to_owned)).expect("an identity");
    let found = texts(&drawn);
    assert!(found.contains(&username), "the username {username:?}: {found:?}");
    for part in ["Roles", "Member since"] {
        assert!(!found.iter().any(|said| said == part), "no {part:?} on one's own popover: {found:?}");
    }
    let card = own_card(&drawn);
    let named: Vec<Found> = all(&drawn, BUTTON, "Ada").into_iter().filter(|found| found.inside(&card)).collect();
    let picture = |found: &Found| (found.size.width - design::PERSON_CARD_PICTURE).abs() < 0.5;
    assert!(
        named.len() == 1 && picture(&named[0]),
        "only the picture is a button, not the name: {:#?}",
        labels(&drawn)
    );
}

/// One's own popover's Copy username, beside the username puts the username on
/// the clipboard, and a toast says it went.
#[test]
fn the_own_popovers_copy_username_copies_it_and_a_toast_says_so() {
    let (mut drawn, owls) = with_status();
    own_popover(&mut drawn, owls);
    let username = drawn.window.open().and_then(|place| place.identity().map(str::to_owned)).expect("an identity");
    let copy = word(words::Phrase::CopyUsername);
    drop(control_in(&drawn, &own_card(&drawn), BUTTON, &copy));
    let pressing = pressed(&drawn, BUTTON, &copy);
    let copies =
        |message: &WindowMessage| matches!(message, WindowMessage::PersonCardPick(PersonCardPick::CopyUsername));
    assert!(pressing.iter().any(copies), "{pressing:?}");
    for message in pressing {
        go(&mut drawn, message);
    }
    assert_eq!(ui::headless::clipped().as_deref(), Some(username.as_str()), "the username is on the clipboard");
    let toast = drawn.window.toast().map(|toast| crate::fixtures::WORDS.say(toast.said()));
    assert_eq!(toast, Some(word(words::Phrase::CopiedToClipboard)));
    drop(own_card(&drawn));
}

/// The statuses keep the keys as a menu does: their arrows walk them, and the durations listed under the one being
/// chosen come next, before the statuses under it.
#[test]
fn the_account_popovers_arrows_walk_its_statuses_and_the_durations_under_the_one_being_chosen() {
    let (mut drawn, owls) = with_status();
    own_popover(&mut drawn, owls);
    drop(statuses(&mut drawn));
    key(&drawn, Key::Return);
    assert!(said(&drawn).is_empty(), "opened by no key, no row is highlighted");
    for _ in 0..3 {
        key(&drawn, Key::DownArrow);
    }
    let heard = ui::headless::announced(drawn.shown.component());
    let busy = crate::fixtures::WORDS.phrase(screens::StatusWord::DoNotDisturb.phrase());
    assert_eq!(heard.as_deref(), Some(&*busy), "a screen reader follows the highlighted row");
    key(&drawn, Key::Return);
    let sent = said(&drawn);
    assert!(
        sent.iter().any(|message| matches!(message, WindowMessage::Status(StatusMessage::Pick(Choice::DoNotDisturb)))),
        "{sent:?}"
    );
    go(&mut drawn, WindowMessage::Status(StatusMessage::Pick(Choice::DoNotDisturb)));
    key(&drawn, Key::DownArrow);
    key(&drawn, Key::Return);
    let sent = said(&drawn);
    assert!(
        sent.iter().any(|message| matches!(message, WindowMessage::Status(StatusMessage::For(_)))),
        "the first duration under it: {sent:?}"
    );
    key(&drawn, Key::UpArrow);
    key(&drawn, Key::UpArrow);
    key(&drawn, Key::Return);
    let sent = said(&drawn);
    assert!(
        sent.iter().any(|message| matches!(message, WindowMessage::Status(StatusMessage::Pick(Choice::Away)))),
        "back over it: {sent:?}"
    );
}

#[test]
fn the_account_bar_says_the_status_and_the_menu_marks_its_end_and_follows_a_new_one() {
    let (mut drawn, owls) = with_status();
    chosen(&mut drawn, owls, Choice::DoNotDisturb, Some(harness::WALL + 86_400));
    let row = part(&drawn, "UserRow");
    drop(control_in(&drawn, &row, TEXT, "Do not disturb"));
    part_both(&mut drawn, &Part::component("UserRow"), "talk-status-dnd");
    own_popover(&mut drawn, owls);
    let menu = statuses(&mut drawn);
    let marked = control_in(&drawn, &menu, ITEM, "Do not disturb Until tomorrow 12:00 PM");
    assert_eq!(marked.element.accessible_checked(), Some(true), "the chosen one with its end");
    chosen(&mut drawn, owls, Choice::Invisible, None);
    let menu = ada_group(&drawn, design::STATUS_MENU_WIDTH).expect("the statuses stay open");
    assert_eq!(
        control_in(&drawn, &menu, ITEM, "Invisible").element.accessible_checked(),
        Some(true),
        "the open menu follows the model"
    );
    assert_eq!(control_in(&drawn, &menu, ITEM, "Do not disturb").element.accessible_checked(), Some(false));
    part_both(&mut drawn, &Part::component("PersonCard").layered(), "talk-status-invisible");
}

#[test]
fn the_rail_says_what_is_unread_on_a_server() {
    let (window, owls) = talkative();
    let mut drawn = drawn(window, WINDOW);
    let name = starting(&drawn, ITEM, "Night Owls");
    assert_eq!(name, "Night Owls, selected", "nothing unread yet");
    harness::conversation_told(&mut drawn.window, &clock(), owls, conversation("c-bo", Some("bo"), true, 3, "hi"));
    drawn.shown.show(&drawn.window);
    settle(&mut drawn);
    // A conversation is Home's, not its server's: the server's tile counts its channels alone.
    assert!(shows(&drawn, ITEM, "Night Owls, selected"), "{:#?}", labels(&drawn));
    assert!(shows(&drawn, ITEM, "1 unread DM"), "{:#?}", labels(&drawn));
    say(&mut drawn, owls, harness::told(told_by(5, 12, "bo", "hello")));
    part_both(&mut drawn, &Part::component("RailRegion"), "talk-rail-badge");
}

#[test]
fn the_members_column_marks_each_status_by_its_dot() {
    let (mut drawn, owls) = with_status();
    let shown = vec![
        (harness::member("grace"), proto::status::Shown::Away.into()),
        (harness::member("bo"), proto::status::Shown::DoNotDisturb.into()),
    ];
    say(&mut drawn, owls, PlaceMessage::People(screens::PeopleMessage::Presence { generation: 2, shown }));
    part_both(&mut drawn, &Part::component("MembersColumn"), "talk-members-status");
}

/// A server of thousands: the column builds the rows round its view, a scroll brings others, and the model is told
/// where it is, which pictures it shows.
#[test]
fn the_members_column_of_thousands_builds_only_the_rows_round_its_view_and_follows_a_scroll() {
    const MEMBERS: u64 = 5_000;
    let (mut window, owls) = harness::chatting(&clock());
    every_switch_on(&mut window, &clock(), owls);
    window.set_room(screens::frame::Room { width: WINDOW.width as f32, height: WINDOW.height as f32 });
    let entries = (0..MEMBERS)
        .map(|at| {
            let id = format!("m{at:04}");
            let named = screens::Named { name: id.clone(), colour: None, roles: Vec::new(), picture: None };
            (harness::member(&id), named, proto::status::Shown::Online.into())
        })
        .collect();
    let page = screens::PeoplePage { entries, next: None, presence: 1 };
    tell(&mut window, owls, PlaceMessage::People(screens::PeopleMessage::Page(Ok(page))));
    let mut drawn = drawn(window, WINDOW);
    let rows = |drawn: &Drawn| -> Vec<String> {
        labels(drawn).into_iter().filter_map(|said| said.strip_prefix("ListItem m").map(str::to_string)).collect()
    };
    let first = rows(&drawn);
    assert!(first.contains(&"0000".to_string()) && first.len() < 100, "{first:?}");
    let column = control(&drawn, LIST, &word(words::Phrase::Members));
    let at = column.centre;
    let window = drawn.shown.component().window();
    window.dispatch_event(WindowEvent::PointerMoved { position: at });
    for _ in 0..20 {
        window.dispatch_event(WindowEvent::PointerScrolled { position: at, delta_x: 0.0, delta_y: -600.0 });
    }
    let scrolled = feed(&mut drawn);
    assert!(scrolled.iter().any(|said| matches!(said, WindowMessage::At(_, PlaceMessage::Roster(_)))), "{scrolled:?}");
    let later = rows(&drawn);
    assert!(!later.contains(&"0000".to_string()) && !later.is_empty() && later.len() < 100, "{later:?}");
}

/// Where each message of the open channel's list shows, by its place, top to bottom.
fn shown_at(drawn: &Drawn) -> Vec<(u64, f32)> {
    let mut shown: Vec<(u64, f32)> = all_of(drawn, ITEM)
        .into_iter()
        .filter_map(|(label, y)| Some((label.split("line ").nth(1)?.get(..4)?.parse().ok()?, y)))
        .collect();
    shown.sort_by(|one, other| one.1.total_cmp(&other.1));
    shown
}

/// A frame of a 60 Hz host.
const FRAME: std::time::Duration = std::time::Duration::from_micros(16_667);

/// The open list's bounds, top and bottom, in the window.
fn list_bounds(drawn: &Drawn) -> (f32, f32) {
    let list =
        i_slint_backend_testing::ElementHandle::find_by_element_type_name(drawn.shown.component(), "MessageList")
            .next()
            .unwrap();
    (list.absolute_position().y, list.absolute_position().y + list.size().height)
}

/// Wheels the open list `steps` times by `delta`, the window drawn and the model told what it said frame by frame
/// as the host's loop does while the wheel's animation runs, and checks at every frame that each message still shown
/// moved the way the wheel went, never back; the places shown at the end.
fn wheeled(drawn: &mut Drawn, steps: usize, delta: f32) -> Vec<(u64, f32)> {
    wheeled_late(drawn, steps, delta, 0)
}

/// [`wheeled`], the model hearing what the window said `lag` frames after it was said, one message a turn, as a host
/// whose loop hands the window's words on a later turn does.
fn wheeled_late(drawn: &mut Drawn, steps: usize, delta: f32, lag: usize) -> Vec<(u64, f32)> {
    wheeled_while(drawn, steps, delta, lag, |_, _| {})
}

/// [`wheeled_late`], `meanwhile` run on the third frame of each step, as the server tells something mid-scroll.
fn wheeled_while(
    drawn: &mut Drawn,
    steps: usize,
    delta: f32,
    lag: usize,
    mut meanwhile: impl FnMut(&mut Drawn, usize),
) -> Vec<(u64, f32)> {
    let mut late: std::collections::VecDeque<Vec<WindowMessage>> = std::iter::repeat_with(Vec::new).take(lag).collect();
    let (top, bottom) = list_bounds(drawn);
    let at = LogicalPosition::new(400.0, (top + bottom) / 2.0);
    let mut before = shown_at(drawn);
    for step in 0..steps {
        drawn.shown.component().window().dispatch_event(WindowEvent::PointerMoved { position: at });
        ui::headless::wheeled(drawn.shown.component(), at, delta);
        for frame in 0..200 {
            ui::headless::wait(FRAME);
            if frame == 2 {
                meanwhile(drawn, step);
            }
            drop(drawn.draw());
            let seen = shown_at(drawn);
            for (place, y) in &seen {
                if let Some((_, was)) = before.iter().find(|(one, _)| one == place) {
                    let moved = y - was;
                    assert!(
                        moved * delta.signum() >= -0.5,
                        "step {step}, frame {frame}: message {place} moved {moved} against a wheel of {delta}"
                    );
                }
            }
            before = seen;
            late.push_back(said(drawn));
            let told = late.pop_front().unwrap_or_default();
            // The wheel's own animation runs on for a while after the notch: every frame of it is checked.
            if late.iter().all(Vec::is_empty)
                && told.is_empty()
                && FRAME * frame > std::time::Duration::from_millis(250)
            {
                break;
            }
            for message in told {
                drop(drawn.window.update(message, now()));
                drawn.shown.show(&drawn.window);
            }
        }
    }
    before
}

/// A host hands the window's words to the model a turn or more after they were said: a list wheeled up from its end
/// while the model still holds it there goes only the way the wheel goes.
#[test]
fn a_list_wheeled_while_the_model_is_a_turn_behind_goes_only_the_way_the_wheel_goes() {
    for lag in 1..=3 {
        let (mut drawn, _) = channel_of(400, mixed_body);
        let up = wheeled_late(&mut drawn, 12, 60.0, lag);
        assert!(up.iter().all(|(place, _)| *place < 400), "{lag} frames behind, twelve notches leave the end: {up:?}");
        let down = wheeled_late(&mut drawn, 30, -60.0, lag);
        assert_eq!(down.last().map(|(place, _)| *place), Some(400), "{lag} frames behind, back down: {down:?}");
    }
}

/// A message of a long channel: some one line, some three, some wrapped over several.
fn long_body(place: u64) -> String {
    match place % 5 {
        0 => format!("line {place:04} {}", "and on ".repeat(60)),
        3 => format!("line {place:04}\nsecond\nthird"),
        _ => format!("line {place:04}"),
    }
}

/// #general holding its first `count` messages, all there is, shown.
fn long_channel(count: u64) -> (Drawn, PlaceId) {
    channel_of(count, long_body)
}

/// A message of a channel of mixed rows: most a line or two, one in eight as tall as a link's preview card.
fn mixed_body(place: u64) -> String {
    if place.is_multiple_of(8) {
        format!(
            "line {place:04}{}",
            "
more"
                .repeat(28)
        )
    } else {
        format!("line {place:04}")
    }
}

/// #general holding its first `count` messages, each said as `body` says, all there is, shown.
fn channel_of(count: u64, body: fn(u64) -> String) -> (Drawn, PlaceId) {
    let (mut window, owls) = harness::chatting(&clock());
    window.set_room(screens::frame::Room { width: WINDOW.width as f32, height: WINDOW.height as f32 });
    tell(&mut window, owls, harness::discussion(DiscussionMessage::JumpToPresent));
    let messages = (1..=count).map(|place| told_by(place, place, ADA, &body(place))).collect();
    let page = chat::Page { messages, older: false, newer: false, revision: count };
    tell(&mut window, owls, harness::first_page(page));
    (drawn(window, WINDOW), owls)
}

/// Messages arriving while the list is wheeled away from its end leave every row in view going the wheel's way, and
/// the list where the wheel took it, not back at its end.
#[test]
fn messages_arriving_mid_scroll_leave_the_rows_in_view_to_the_wheel() {
    let (mut drawn, owls) = channel_of(400, mixed_body);
    let up = wheeled_while(&mut drawn, 12, 60.0, 2, |drawn, step| {
        let place = 401 + step as u64;
        tell(&mut drawn.window, owls, harness::told(told_by(place, place, ADA, &mixed_body(place))));
        drawn.shown.show(&drawn.window);
    });
    assert!(up.iter().all(|(place, _)| *place < 400), "twelve notches leave the end as twelve arrive: {up:?}");
}

/// A list wheeled and left alone comes to rest: the window stops drawing and says nothing more, on a monitor of any
/// scale, so a host's loop sleeps.
#[test]
fn a_list_left_alone_after_a_scroll_comes_to_rest_at_every_scale() {
    for scale in [1.0, 1.25, 1.5, 1.75] {
        let (mut window, owls) = harness::chatting(&clock());
        window.set_room(screens::frame::Room { width: WINDOW.width as f32, height: WINDOW.height as f32 });
        tell(&mut window, owls, harness::discussion(DiscussionMessage::JumpToPresent));
        let messages = (1..=400).map(|place| told_by(place, place, ADA, &mixed_body(place))).collect();
        tell(
            &mut window,
            owls,
            harness::first_page(chat::Page { messages, older: false, newer: false, revision: 400 }),
        );
        let mut drawn = Drawn::scaled(window, Scheme::Dark, WINDOW, scale);
        settle(&mut drawn);
        drop(said(&drawn));
        let at_end = shown_at(&drawn);
        let up = wheeled_late(&mut drawn, 6, 60.0, 2);
        assert!(up.last().map(|last| last.1) > at_end.last().map(|last| last.1 + 300.0), "at {scale}: {up:?}");
        let down = wheeled_late(&mut drawn, 3, -60.0, 2);
        let mut frames = 0;
        while !drawn.rests() {
            frames += 1;
            assert!(frames < 30, "at {scale}, the window is still at work {frames} frames after the wheel stopped");
            ui::headless::wait(FRAME);
            for message in said(&drawn) {
                drop(drawn.window.update(message, now()));
                drawn.shown.show(&drawn.window);
            }
        }
        assert_eq!(shown_at(&drawn), down, "at {scale}, at rest the rows stand where the wheel left them");
    }
}

/// A long channel of rows of many heights: the wheel moves it only the way the wheel goes, up and back down, and at
/// its end it stays there as messages arrive.
#[test]
fn a_long_channel_moves_only_the_way_the_wheel_goes_and_keeps_to_its_end_as_messages_arrive() {
    let (mut drawn, owls) = long_channel(200);
    let (_, bottom) = list_bounds(&drawn);
    let newest = |drawn: &Drawn| shown_at(drawn).last().map(|(place, _)| *place);
    assert_eq!(newest(&drawn), Some(200), "it opens at its end: {:?}", shown_at(&drawn));
    let up = wheeled(&mut drawn, 30, 60.0);
    assert!(up.iter().all(|(place, _)| *place < 190), "thirty notches up leave the end: {up:?}");
    let down = wheeled(&mut drawn, 60, -60.0);
    assert_eq!(down.last().map(|(place, _)| *place), Some(200), "and back down reach it: {down:?}");
    for place in 201..=205 {
        say(&mut drawn, owls, harness::told(told_by(place, place, ADA, &long_body(place))));
        let shown = shown_at(&drawn);
        assert_eq!(newest(&drawn), Some(place), "the end follows what arrives: {shown:?}");
        let last = control_where(&drawn, place);
        assert!(last <= bottom + 0.5, "message {place} ends at {last}, the list at {bottom}");
    }
}

/// A channel shorter than its list stands on its newest end, its beginning right above its first message.
#[test]
fn a_short_channel_stands_on_its_newest_end_under_its_beginning() {
    let (drawn, _) = long_channel(2);
    let (top, bottom) = list_bounds(&drawn);
    let last = control_where(&drawn, 2);
    assert!((bottom - last).abs() < 40.0, "the newest message ends at {last}, the list at {bottom}");
    let shown = shown_at(&drawn);
    let welcome = all_of(&drawn, TEXT).into_iter().find(|(label, _)| label.starts_with("Welcome to"));
    let Some((_, welcome)) = welcome else { panic!("the beginning shows: {:#?}", labels(&drawn)) };
    assert!(
        welcome > top + 100.0 && welcome < shown[0].1,
        "the beginning at {welcome}, over {shown:?}, the list from {top}"
    );
}

/// A jump to a message far up the list puts it in view, and the list no longer follows its end.
#[test]
fn a_jump_puts_the_message_in_view_and_the_end_is_no_longer_followed() {
    let (mut drawn, owls) = long_channel(200);
    let (top, bottom) = list_bounds(&drawn);
    go(&mut drawn, WindowMessage::At(owls, harness::discussion(DiscussionMessage::Jump(20))));
    let at = shown_at(&drawn).into_iter().find(|(place, _)| *place == 20);
    assert!(at.is_some_and(|(_, y)| y >= top - 0.5 && y < bottom), "message 20 at {at:?} in {top}..{bottom}");
    say(&mut drawn, owls, harness::told(told_by(201, 201, ADA, "line 0201")));
    assert!(shown_at(&drawn).iter().any(|(place, _)| *place == 20), "a message arriving leaves the list where it was");
}

/// A channel read from its newest end, scrolled up while its older page is read: the page comes in above, the line
/// saying it is read goes, and the messages in view stay where they were.
#[test]
fn an_older_page_read_above_leaves_the_messages_in_view_where_they_were() {
    let (mut window, owls) = harness::chatting(&clock());
    window.set_room(screens::frame::Room { width: WINDOW.width as f32, height: WINDOW.height as f32 });
    tell(&mut window, owls, harness::discussion(DiscussionMessage::JumpToPresent));
    let page = |places: std::ops::RangeInclusive<u64>, older| chat::Page {
        messages: places.map(|place| told_by(place, place, ADA, &long_body(place))).collect(),
        older,
        newer: false,
        revision: 400,
    };
    tell(&mut window, owls, harness::first_page(page(371..=400, true)));
    let mut drawn = drawn(window, WINDOW);
    let reading = |drawn: &Drawn| drawn.window.places()[0].discussion().is_some_and(screens::Discussion::reading_older);
    assert!(reading(&drawn), "a page of thirty asks for the one before it at once");
    let before = wheeled(&mut drawn, 3, 60.0);
    let held = drawn.window.places()[0].discussion().map(|open| open.scroll().clone());
    assert!(matches!(held, Some(chat::Scroll::At { .. })), "three notches leave the end: {held:?}");
    let older = DiscussionMessage::Page {
        timeline: harness::general_timeline(),
        end: Some(chat::End::Older),
        page: Ok(page(271..=370, false)),
    };
    say(&mut drawn, owls, harness::discussion(older));
    assert!(!reading(&drawn), "the page is read");
    let after = shown_at(&drawn);
    for (place, was) in &before {
        let now = after.iter().find(|(one, _)| one == place).map(|(_, y)| *y);
        assert!(now.is_some_and(|y| (y - was).abs() < 0.5), "message {place} was at {was}, is at {now:?}: {after:?}");
    }
}

/// A word selected in a message stays selected when the message is scrolled out of view, its row let go, and back.
#[test]
fn a_selection_outlives_its_row_scrolled_away_and_back() {
    let (mut drawn, _) = long_channel(200);
    let body = control(&drawn, TEXT, "line 0199");
    let at = LogicalPosition::new(body.at.x + 8.0, body.centre.y);
    click(&drawn, at);
    click(&drawn, at);
    drop(feed(&mut drawn));
    let selected = |drawn: &Drawn| {
        drawn.window.places()[0]
            .discussion()
            .and_then(|open| open.selection_in(&chat::RowKey::Message(199), &|_| false, &|_| None))
    };
    assert!(selected(&drawn).is_some(), "a double press selects the word");
    let (top, bottom) = list_bounds(&drawn);
    let middle = LogicalPosition::new(400.0, (top + bottom) / 2.0);
    let wheel = |drawn: &mut Drawn, delta_y: f32| {
        for _ in 0..20 {
            let window = drawn.shown.component().window();
            window.dispatch_event(WindowEvent::PointerMoved { position: middle });
            window.dispatch_event(WindowEvent::PointerScrolled { position: middle, delta_x: 0.0, delta_y });
            drop(feed(drawn));
        }
    };
    wheel(&mut drawn, 300.0);
    assert!(!shown_at(&drawn).iter().any(|(place, _)| *place == 199), "scrolled away: {:?}", shown_at(&drawn));
    wheel(&mut drawn, -300.0);
    assert!(shows(&drawn, TEXT, "line 0199"), "back in view");
    assert!(selected(&drawn).is_some(), "and still selected");
}

/// The height of the open list's scroll thumb, which is as tall as the share of the list in view.
fn thumb(drawn: &Drawn) -> f32 {
    let (top, bottom) = list_bounds(drawn);
    i_slint_backend_testing::ElementHandle::find_by_element_id(drawn.shown.component(), "ScrollThumb::thumb")
        .map(|thumb| (thumb.absolute_position().y, thumb.size().height))
        .find(|(y, height)| *height > 0.0 && *y >= top - 0.5 && *y < bottom)
        .map_or(0.0, |(_, height)| height)
}

/// A channel of short rows and rows as tall as a link's preview, wheeled up from its end: every row stays where the
/// wheel puts it, the thumb keeps its size but for what a row measured for the first time tells of the rest, and a
/// notch builds only the rows that come near the view.
#[test]
fn a_channel_of_mixed_rows_scrolls_with_a_steady_thumb_building_only_what_comes_near() {
    let (mut drawn, _) = channel_of(400, mixed_body);
    let first = thumb(&drawn);
    assert!(first > 0.0, "a list of 400 rows has a thumb");
    let before = drawn.shown.rows_made();
    let mut sizes = vec![first];
    for _ in 0..60 {
        wheeled(&mut drawn, 1, 60.0);
        sizes.push(thumb(&drawn));
    }
    let built = drawn.shown.rows_made() - before;
    let shown = shown_at(&drawn);
    assert!(shown.iter().all(|(place, _)| *place < 380), "sixty notches leave the end: {shown:?}");
    let steps: Vec<f32> = sizes.windows(2).map(|pair| (pair[1] - pair[0]).abs() / pair[0]).collect();
    let most = steps.iter().copied().fold(0.0, f32::max);
    let whole = (sizes.iter().copied().fold(0.0, f32::max) - sizes.iter().copied().fold(f32::MAX, f32::min)) / first;
    assert!(most <= 0.05, "a notch changed the thumb by {:.1} %: {sizes:?}", most * 100.0);
    assert!(whole <= 0.15, "the thumb changed by {:.1} % in all: {sizes:?}", whole * 100.0);
    assert!(built < 120, "sixty notches built {built} rows");
}

/// A scroll builds no row again but those coming near the view or going from it, whose pictures come or go.
#[test]
fn a_scroll_builds_only_the_rows_whose_pictures_come_or_go() {
    let (mut drawn, _) = long_channel(400);
    let (top, bottom) = list_bounds(&drawn);
    let middle = LogicalPosition::new(400.0, (top + bottom) / 2.0);
    let before = drawn.shown.rows_made();
    for _ in 0..5 {
        let window = drawn.shown.component().window();
        window.dispatch_event(WindowEvent::PointerMoved { position: middle });
        window.dispatch_event(WindowEvent::PointerScrolled { position: middle, delta_x: 0.0, delta_y: 120.0 });
        drop(feed(&mut drawn));
    }
    let built = drawn.shown.rows_made() - before;
    assert!(built < 100, "five notches built {built} rows of 400 and more");
}

/// A scroll down a long members column builds only the lines whose pictures come or go, never the whole column.
#[test]
fn a_scroll_of_the_members_builds_only_the_lines_whose_pictures_come_or_go() {
    let (mut window, owls) = harness::chatting(&clock());
    let entries = (0..2_000u64)
        .map(|at| {
            let id = format!("m{at:04}");
            let mut bytes = [0u8; proto::files::FileId::LEN];
            bytes[..8].copy_from_slice(&(at + 1).to_le_bytes());
            let picture = Some(proto::files::FileId::from_bytes(bytes));
            let named = screens::Named { name: id.clone(), colour: None, roles: Vec::new(), picture };
            (harness::member(&id), named, proto::status::Shown::Online.into())
        })
        .collect();
    let page = screens::PeoplePage { entries, next: None, presence: 1 };
    tell(&mut window, owls, PlaceMessage::People(screens::PeopleMessage::Page(Ok(page))));
    let mut drawn = Drawn::new(window, Scheme::Dark, WINDOW);
    settle(&mut drawn);
    let before = drawn.shown.rows_made();
    for step in 1..=5u8 {
        let scrolled = screens::RosterMessage::Scrolled { offset: 400.0 * f32::from(step), viewport: 600.0 };
        drop(drawn.window.update(WindowMessage::At(owls, PlaceMessage::Roster(scrolled)), now()));
        drawn.shown.show(&drawn.window);
    }
    let built = drawn.shown.rows_made() - before;
    assert!(built < 200, "five scrolls built {built} member lines of 2,000 and more");
}

/// Every element of `role` the window shows, by its label and its top.
fn all_of(drawn: &Drawn, role: AccessibleRole) -> Vec<(String, f32)> {
    ui::headless::laid(drawn.shown.component())
        .into_iter()
        .filter(|(element, _)| element.accessible_role() == Some(role))
        .filter(|(element, _)| element.size().height > 0.0)
        .map(|(element, _)| (element.accessible_label().unwrap_or_default().to_string(), element.absolute_position().y))
        .collect()
}

/// The bottom of the row of the message at `place`.
fn control_where(drawn: &Drawn, place: u64) -> f32 {
    ui::headless::laid(drawn.shown.component())
        .into_iter()
        .map(|(element, _)| element)
        .find(|element| {
            element.accessible_role() == Some(ITEM)
                && element.accessible_label().is_some_and(|label| label.contains(&format!("line {place:04}")))
        })
        .map(|element| element.absolute_position().y + element.size().height)
        .unwrap_or(f32::INFINITY)
}

/// The rows the content's list holds, as Rust said them: those built, then the one after the last.
fn content_rows(drawn: &Drawn) -> Vec<ui::MessageRowView> {
    use slint::Model;
    let rows = drawn.shown.component().global::<ui::Chat<'_>>().get_content().list.rows;
    (0..rows.row_count()).filter_map(|at| rows.row_data(at)).filter(|row| row.kind != ui::TimelineRow::Foot).collect()
}

/// The colour the one text named `label` inside `area` declares.
fn ink_of(drawn: &Drawn, area: &Found, label: &str) -> slint::Color {
    let named: Vec<Found> = parts(drawn, "Text")
        .into_iter()
        .filter(|found| found.inside(area) && found.element.accessible_label().is_some_and(|said| said == label))
        .collect();
    let [name] = named.as_slice() else { panic!("one {label:?} in the area: {}", named.len()) };
    let ink = name.element.testable_property_value("ink");
    let hex = ink.as_deref().and_then(|said| said.strip_prefix('#')).filter(|hex| hex.len() == 8);
    let Some(rgba) = hex.and_then(|hex| u32::from_str_radix(hex, 16).ok()) else {
        panic!("{label:?} declares no colour: {ink:?}")
    };
    let [red, green, blue, alpha] = rgba.to_be_bytes();
    slint::Color::from_argb_u8(alpha, red, green, blue)
}

fn rgb_of(colour: slint::Color) -> design::Rgb {
    design::Rgb::new(colour.red(), colour.green(), colour.blue())
}

/// Night Owls' #general, Ada the owner and Bo holding Admin, whose colour is `colour`; Bo has written there.
fn coloured_by_role(colour: &str) -> (Window, PlaceId) {
    let (mut window, owls) = harness::chatting(&clock());
    harness::people_listed_as(
        &mut window,
        &clock(),
        owls,
        proto::status::Shown::Online,
        &[(harness::ADA, &[harness::OWNER_ROLE]), ("bo", &[harness::ADMIN_ROLE])],
    );
    let mut roles = harness::server_roles();
    roles[1].colour = Some(colour.to_owned());
    tell(&mut window, owls, PlaceMessage::Server(screens::ServerMessage::RolesListed(Ok(roles))));
    tell(&mut window, owls, harness::told(told_by(2, 6, "bo", "hi")));
    (window, owls)
}

#[test]
fn an_authors_name_wears_its_role_colour_made_readable() {
    let picked = design::Rgb::hex(0x20_2020);
    let (window, _) = coloured_by_role("#202020");
    let drawn = drawn(window, WINDOW);
    let palette = design::Palette::new(Scheme::Dark);
    let made = palette.mark(picked).text;
    assert_ne!(made, picked, "too dark to read on the ground as it stands");
    let list = part(&drawn, "MessageList");
    assert_eq!(rgb_of(ink_of(&drawn, &list, "Bo")), made, "the name is set in the role's colour, made readable");
    let primary = palette.color(design::Role::Content(design::Content::Primary)).rgb;
    assert_eq!(rgb_of(ink_of(&drawn, &list, harness::ADA)), primary, "Ada holds no role with a colour: plain");
}

#[test]
fn a_conversations_author_is_plain() {
    let (window, owls) = coloured_by_role("#e0a030");
    let mut drawn = drawn(window, WINDOW);
    harness::conversation_told(&mut drawn.window, &clock(), owls, conversation("c-bo", Some("bo"), true, 0, "hi"));
    at_home(&mut drawn, owls, "c-bo");
    let page = chat::Page { messages: vec![told_by(1, 1, "bo", "hello")], older: false, newer: false, revision: 1 };
    let told = screens::DiscussionMessage::Page { timeline: harness::timeline_id("t-c-bo"), end: None, page: Ok(page) };
    say(&mut drawn, owls, PlaceMessage::Home(told));
    // The conversation's start names Bo too: the author is the name on the message's row.
    let message = control(&drawn, ITEM, &starting(&drawn, ITEM, "Bo, "));
    let primary = design::Palette::new(Scheme::Dark).color(design::Role::Content(design::Content::Primary)).rgb;
    assert_eq!(rgb_of(ink_of(&drawn, &message, "Bo")), primary, "a conversation has no roles, so no colour");
}

#[test]
fn the_owners_row_has_a_crown_saying_server_owner() {
    use slint::Model;
    let (window, _) = coloured_by_role("#e0a030");
    let drawn = drawn(window, WINDOW);
    let lines = drawn.shown.component().global::<ui::Members<'_>>().get_view().lines;
    let line = |name: &str| {
        (0..lines.row_count()).filter_map(|at| lines.row_data(at)).find(|line| line.text == name).expect(name)
    };
    let (ada, bo) = (line(harness::ADA), line("Bo"));
    assert!(ada.owner && ada.crown_tip.as_str() == word(words::Phrase::ServerOwner), "the owner's crown");
    assert!(!bo.owner && bo.crown_tip.is_empty(), "an admin has none");
}

#[test]
fn the_edited_mark_has_its_date_in_a_tooltip() {
    let (mut window, owls) = harness::chatting(&clock());
    let mut edited = told_by(2, 6, "bo", "fixed it");
    edited.edited_at = Some(harness::WALL + 3_600);
    tell(&mut window, owls, harness::told(edited));
    let drawn = drawn(window, WINDOW);
    let open = drawn.window.open().and_then(|place| place.discussion()).expect("a channel");
    let at = chat::local(harness::WALL + 3_600, open.zone()).expect("a time");
    let said = crate::fixtures::WORDS.say(&words::Sentence::EditedAt(at)).to_string();
    let tips: Vec<String> = content_rows(&drawn).iter().map(|row| row.edited_tip.to_string()).collect();
    assert_eq!(tips.iter().filter(|tip| !tip.is_empty()).collect::<Vec<_>>(), [&said], "only the edited one: {tips:?}");
    assert!(said.contains("2025"), "the whole date and the time: {said}");
}

#[test]
fn the_new_line_merges_into_the_day_line() {
    let clock = clock();
    let (mut window, owls) = harness::chatting_read(&clock, 1, 2);
    let next_day = told_by(2, 6, "bo", "morning");
    let next_day = chat::Message { created_at: next_day.created_at + 24 * 3_600, ..next_day };
    tell(&mut window, owls, harness::told(next_day.clone()));
    tell(&mut window, owls, harness::told(chat::Message { place: 3, id: harness::message_id(3), ..next_day }));
    let drawn = drawn(window, WINDOW);
    let rows = content_rows(&drawn);
    let shape: Vec<_> = rows.iter().map(|row| (row.kind, !row.new_mark.is_empty())).collect();
    assert_eq!(
        shape,
        [
            (ui::TimelineRow::Day, false),
            (ui::TimelineRow::Message, false),
            (ui::TimelineRow::Day, true),
            (ui::TimelineRow::Message, false),
            (ui::TimelineRow::Message, false),
        ],
        "the day the unread begin on carries the New mark and its message draws none of its own"
    );
    let days: Vec<String> =
        rows.iter().filter(|row| row.kind == ui::TimelineRow::Day).map(|row| row.day.to_string()).collect();
    assert!(
        days.iter().all(|day| !day.contains("Today") && day.contains("2025")),
        "the whole date, never Today: {days:?}"
    );
}

/// The date over the New line is the danger fill, the fill its rules are drawn in, not the lighter text red.
#[test]
fn the_date_over_the_new_line_is_in_the_danger_fill() {
    let clock = clock();
    let (mut window, owls) = harness::chatting_read(&clock, 1, 2);
    let next_day = told_by(2, 6, "bo", "morning");
    tell(&mut window, owls, harness::told(chat::Message { created_at: next_day.created_at + 24 * 3_600, ..next_day }));
    let drawn = drawn(window, WINDOW);
    let rows = content_rows(&drawn);
    let unread = rows.iter().find(|row| row.kind == ui::TimelineRow::Day && !row.new_mark.is_empty()).expect("New");
    let list = part(&drawn, "MessageList");
    let danger = design::Palette::new(Scheme::Dark)
        .color(design::Role::Status(design::Status::Danger, design::StatusRole::Fill));
    assert_eq!(rgb_of(ink_of(&drawn, &list, &unread.day)), danger.rgb);
}

#[test]
fn the_new_line_stands_alone_between_two_messages_of_a_day() {
    let clock = clock();
    let (mut window, owls) = harness::chatting_read(&clock, 1, 2);
    tell(&mut window, owls, harness::told(told_by(2, 6, "bo", "hi")));
    tell(&mut window, owls, harness::told(told_by(3, 7, "bo", "there")));
    let drawn = drawn(window, WINDOW);
    let shape: Vec<_> = content_rows(&drawn).iter().map(|row| (row.kind, !row.new_mark.is_empty())).collect();
    assert_eq!(
        shape,
        [
            (ui::TimelineRow::Day, false),
            (ui::TimelineRow::Message, false),
            (ui::TimelineRow::Message, true),
            (ui::TimelineRow::Message, false),
        ],
        "the first unread message draws the New line above itself, under no day line"
    );
}

/// The custom status dialog's "Clear after" is a dropdown: its field says the choice, a press opens its menu,
/// a choice closes it, and "Update my status" stands inside a 768 high window.
#[test]
fn the_own_custom_status_dialogs_clear_after_is_a_dropdown_and_its_button_stands_in_the_window() {
    let (mut drawn, owls) = with_status();
    own_popover(&mut drawn, owls);
    go(&mut drawn, WindowMessage::PersonCardPick(PersonCardPick::CustomStatus));
    let after = word(words::Phrase::ClearAfter);
    let field = control(&drawn, AccessibleRole::Combobox, &after);
    assert_eq!(field.element.accessible_expanded(), Some(false));
    let save = control(&drawn, BUTTON, &word(words::Phrase::UpdateMyStatus));
    assert!(save.at.y + save.size.height <= WINDOW.height as f32, "inside the window: {:?} {:?}", save.at, save.size);
    click(&drawn, field.centre);
    let sent = feed(&mut drawn);
    assert!(sent.iter().any(|message| matches!(message, WindowMessage::CustomStatus(CustomMessage::ClearAfterMenu))));
    assert_eq!(control(&drawn, AccessibleRole::Combobox, &after).element.accessible_expanded(), Some(true));
    let hour = word(words::Phrase::After1Hour);
    let choice = crate::common::all_of(&drawn, ITEM)
        .into_iter()
        .find(|item| item.element.accessible_label().is_some_and(|label| label.starts_with(&*hour)))
        .unwrap_or_else(|| panic!("the hour's choice: {:#?}", labels(&drawn)));
    click(&drawn, choice.centre);
    let sent = feed(&mut drawn);
    let hour_chosen = WindowMessage::CustomStatus(CustomMessage::ClearAfter(screens::ClearAfter::Hour1));
    assert!(sent.iter().any(|message| format!("{message:?}") == format!("{hour_chosen:?}")), "{sent:?}");
    let field = control(&drawn, AccessibleRole::Combobox, &after);
    assert_eq!(field.element.accessible_expanded(), Some(false), "a choice closes the menu");
    assert!(field.element.accessible_value().is_some_and(|said| said.starts_with(&*hour)), "it says the choice");
}
