//! A channel's header: its toolbar in order, what each button sends, the toolbar in each state as the
//! reference, and the channel's topic on its line and opened whole.

use std::time::Instant;

use i_slint_backend_testing::AccessibleRole;
use screens::harness::{self, Clock, every_switch_on, with_favourites};
use screens::{DiscussionMessage, FavouriteTarget, Pane, PlaceId, PlaceMessage, Slot, Window, WindowMessage};
use slint::platform::Key;
use slint::{ComponentHandle as _, PhysicalSize};
use ui::headless::{Drawn, Part};

use crate::common::{control, focus_on, key, part_both, pressed, said, shown};

const BUTTON: AccessibleRole = AccessibleRole::Button;
const FIELD: AccessibleRole = AccessibleRole::TextInput;

/// A header wide enough for every button and the search field at its widest.
const WIDE: PhysicalSize = PhysicalSize::new(1280, 800);

/// A desktop window whose header has room for no search field: its magnifier opens one over the buttons.
const COMPACT: PhysicalSize = PhysicalSize::new(660, 600);

fn clock() -> Clock {
    Clock(Instant::now())
}

/// Ada in #general at a server that offers it all, Favourites read.
fn channel() -> (Window, PlaceId) {
    let (mut window, owls) = harness::chatting(&clock());
    every_switch_on(&mut window, &clock(), owls);
    with_favourites(&mut window, &clock(), owls);
    (window, owls)
}

/// What a toolbar button is named in a wide header where the channel is not starred and the members show.
fn name_of(slot: Slot) -> &'static str {
    match slot {
        Slot::Bell => "Notification settings",
        Slot::Threads => "Threads",
        Slot::Pins => "Pinned messages",
        Slot::Star => "Add to favorites",
        Slot::Members => "Hide members",
    }
}

/// The names of the buttons along the header, left to right, in the content's header.
fn along(drawn: &Drawn) -> Vec<String> {
    let frame = drawn.window.frame(drawn.shown.room());
    let (left, right) = (frame.rail_room() + frame.pane_room(), frame.rail_room() + frame.pane_room() + frame.content);
    let mut found: Vec<_> = crate::common::every(drawn, BUTTON)
        .into_iter()
        .chain(crate::common::every(drawn, FIELD))
        .collect::<Vec<_>>()
        .into_iter()
        .filter(|found| found.at.y + found.size.height <= design::PANE_HEADER_HEIGHT)
        .filter(|found| found.at.x >= left && found.at.x + found.size.width <= right)
        .collect();
    found.sort_by(|a, b| a.at.x.total_cmp(&b.at.x));
    found.iter().map(|found| found.element.accessible_label().unwrap_or_default().to_string()).collect()
}

#[test]
fn the_toolbar_stands_in_order_and_the_search_ends_it() {
    let (window, _) = channel();
    let drawn = shown(window);
    let found = along(&drawn);
    assert_eq!(
        found[..5],
        ["Notification settings", "Threads", "Pinned messages", "Add to favorites", "Hide members"],
        "{found:?}"
    );
    assert_eq!(found.get(5).map(String::as_str), Some("Search scope: Current server"), "the magnifier: {found:?}");
    assert!(found.get(6).is_some_and(|name| name.starts_with("Search")), "the search last: {found:?}");
    assert_eq!(found.len(), 7);
}

#[test]
fn each_button_sends_what_it_stands_for() {
    let (window, owls) = channel();
    let drawn = shown(window);
    let sent = |name: &str| pressed(&drawn, BUTTON, name);
    let tool = |slot| matches!(&sent(name_of(slot))[..], [WindowMessage::Tool(at, Pane::Content, got)] if *at == owls && *got == slot);
    for slot in [Slot::Bell, Slot::Threads, Slot::Pins, Slot::Star, Slot::Members] {
        assert!(tool(slot), "{slot:?}");
    }
    let search =
        format!("Search {}", drawn.window.open().map(|place| place.server().shown().to_string()).unwrap_or_default());
    let field = control(&drawn, FIELD, &search);
    crate::common::click(&drawn, field.centre);
    assert!(focus_on(&drawn, FIELD, &search), "a press on the field focuses it");
}

#[test]
fn the_bell_opens_the_notify_menu_under_it() {
    let (window, _) = channel();
    let mut drawn = shown(window);
    let bell = control(&drawn, BUTTON, "Notification settings");
    for message in pressed(&drawn, BUTTON, "Notification settings") {
        crate::common::go(&mut drawn, message);
    }
    let menu = drawn.window.list_menu().expect("the channel's notify menu");
    assert_eq!(menu.items.len(), 2, "the mute and the level");
    let mute = control(&drawn, AccessibleRole::ListItem, &crate::fixtures::WORDS.phrase(words::Phrase::MuteChannel));
    assert!(mute.at.y >= bell.at.y + bell.size.height, "under the bell: {:?} {:?}", mute.at, bell.at);
}

const EVERY: [Slot; 5] = [Slot::Threads, Slot::Pins, Slot::Bell, Slot::Members, Slot::Star];

/// Ada in #general at a server that offers it all, in a window `width` wide.
fn drawn_at(width: u32) -> (Drawn, PlaceId) {
    let (window, owls) = channel();
    (crate::common::drawn_in(window, design::Scheme::Dark, PhysicalSize::new(width, 600)), owls)
}

#[test]
fn a_narrow_header_gives_its_last_buttons_up_and_more_options_stands_for_them() {
    let mut hid = std::collections::BTreeSet::new();
    for width in (380..=1000).step_by(10) {
        let (drawn, owls) = drawn_at(width);
        let hidden = drawn.window.hidden_tools(owls, Pane::Content);
        let found = along(&drawn);
        for slot in EVERY {
            let name = match slot {
                Slot::Members => found.iter().find(|name| name.ends_with(" members")),
                _ => found.iter().find(|name| name.as_str() == name_of(slot)),
            };
            assert_eq!(name.is_none(), hidden.contains(&slot), "{width}: {slot:?} in {found:?}");
        }
        let more = drawn.window.offers_more(owls, Pane::Content);
        assert_eq!(found.iter().any(|name| name == "More options"), more, "{width}: {found:?}");
        assert!(found.iter().any(|name| name.starts_with("Search")), "{width}: the search stays: {found:?}");
        hid.insert(hidden.len());
    }
    assert!(
        hid.contains(&0) && hid.contains(&1) && hid.iter().any(|count| *count >= 3),
        "the widths cross the places: {hid:?}"
    );
}

#[test]
fn more_options_opens_under_its_button_with_the_hidden_buttons_and_each_entry_sends_its_pick() {
    let width = (380..=1000)
        .step_by(10)
        .find(|width| {
            let (drawn, owls) = drawn_at(*width);
            drawn.window.offers_more(owls, Pane::Content) && drawn.window.hidden_tools(owls, Pane::Content).len() >= 3
        })
        .expect("a width that hides three");
    let (mut drawn, owls) = drawn_at(width);
    let hidden = drawn.window.hidden_tools(owls, Pane::Content);
    let more = control(&drawn, BUTTON, "More options");
    for message in pressed(&drawn, BUTTON, "More options") {
        assert!(matches!(message, WindowMessage::MoreMenu(at, Pane::Content) if at == owls), "{message:?}");
        crate::common::go(&mut drawn, message);
    }
    let menu = drawn.window.more_menu().expect("the menu is open");
    assert_eq!(menu.items.iter().map(|item| item.slot).collect::<Vec<_>>(), hidden);
    let first = control(&drawn, AccessibleRole::ListItem, &words_of(menu.items[0].said));
    assert!(first.at.y >= more.at.y + more.size.height, "under the button: {:?} {:?}", first.at, more.at);
    assert!(first.at.x + first.size.width <= more.at.x + more.size.width + 1.0, "its end at the button's end");
    for item in &menu.items {
        let sent = pressed(&drawn, AccessibleRole::ListItem, &words_of(item.said));
        assert!(
            matches!(&sent[..], [WindowMessage::MorePick(at, Pane::Content, slot)] if *at == owls && *slot == item.slot),
            "{item:?}: {sent:?}"
        );
    }
    let kept = drawn.window.hidden_tools(owls, Pane::Content);
    assert_eq!(kept, hidden, "choosing sent only; nothing moved");
}

/// What `phrase` says in the suite's words.
fn words_of(phrase: words::Phrase) -> String {
    crate::fixtures::WORDS.phrase(phrase).into_owned()
}

#[test]
fn a_narrow_header_and_its_more_options_menu_are_the_reference_in_both_schemes() {
    let width = (380..=1000)
        .step_by(10)
        .find(|width| drawn_at(*width).0.window.hidden_tools(drawn_at(*width).1, Pane::Content).len() == 2)
        .expect("a width that hides two");
    let (mut drawn, owls) = drawn_at(width);
    let first = along(&drawn).remove(0);
    part_both(
        &mut drawn,
        &Part::control(BUTTON, &first).span(Part::control(BUTTON, "More options")),
        "header-toolbar-narrow",
    );
    crate::common::go(&mut drawn, WindowMessage::MoreMenu(owls, Pane::Content));
    part_both(&mut drawn, &Part::component("MenuCard").layered(), "header-more-menu");
}

#[test]
fn the_toolbar_is_the_reference_in_each_state_in_both_schemes() {
    let last = |drawn: &Drawn| along(drawn).pop().expect("the search");
    let check = |drawn: &mut Drawn, name: &str| {
        let (first, search) = (along(drawn).remove(0), last(drawn));
        let role = if crate::common::every(drawn, FIELD)
            .iter()
            .any(|found| found.element.accessible_label().as_deref() == Some(search.as_str()))
        {
            FIELD
        } else {
            BUTTON
        };
        part_both(drawn, &Part::control(BUTTON, &first).span(Part::control(role, &search)), name);
    };
    let (window, _) = channel();
    let mut drawn = crate::common::drawn_in(window, design::Scheme::Dark, WIDE);
    check(&mut drawn, "header-toolbar");

    let (mut window, owls) = channel();
    let general = harness::channel_id(harness::GENERAL);
    let read = screens::NotifyMessage::Read(Ok(screens::Notifying::default()));
    harness::tell(&mut window, &clock(), owls, PlaceMessage::Notify(read));
    let key = screens::ListKey::Channel(general.clone());
    window.update(WindowMessage::Star(owls, FavouriteTarget::Channel(general.clone())), clock().at());
    window.update(WindowMessage::ListMenu(owls, key.clone()), clock().at());
    window.update(
        WindowMessage::ListPick(owls, key.clone(), screens::ListPick::Open(screens::ListSub::Mute)),
        clock().at(),
    );
    window
        .update(WindowMessage::ListPick(owls, key, screens::ListPick::MuteFor(screens::MuteFor::ALL[0])), clock().at());
    harness::tell(&mut window, &clock(), owls, PlaceMessage::Discussion(DiscussionMessage::TogglePins));
    let mut drawn = crate::common::drawn_in(window, design::Scheme::Dark, WIDE);
    check(&mut drawn, "header-toolbar-set");

    let (window, _) = channel();
    let mut drawn = crate::common::drawn_in(window, design::Scheme::Dark, COMPACT);
    check(&mut drawn, "header-toolbar-compact");
    let (window, owls) = channel();
    let mut drawn = crate::common::drawn_in(window, design::Scheme::Dark, COMPACT);
    let at = |message| WindowMessage::At(owls, PlaceMessage::Search(message));
    let magnifier = along(&drawn).into_iter().rev().find(|name| name.starts_with("Search")).expect("the search");
    crate::common::click(&drawn, control(&drawn, BUTTON, &magnifier).centre);
    crate::common::go(&mut drawn, at(screens::SearchMessage::Type("from:ada dice".into())));
    check(&mut drawn, "header-toolbar-compact-open");
    let (window, owls) = channel();
    let mut drawn = crate::common::drawn_in(window, design::Scheme::Dark, WIDE);
    crate::common::go(
        &mut drawn,
        WindowMessage::At(owls, PlaceMessage::Search(screens::SearchMessage::Type("dice".into()))),
    );
    check(&mut drawn, "header-toolbar-typed");
}

/// A topic too long for a 1280 wide header.
const LONG_TOPIC: &str = "Plans, games and late-night chat. Game night is every Friday at 21:00; post your picks in the ideas \
                          channel by Thursday, and keep spoilers behind a spoiler tag so nobody's evening is ruined.";

/// The content's header in #general with `topic` told, drawn at `size`.
fn with_topic(topic: Option<&str>, size: PhysicalSize) -> (Drawn, PlaceId) {
    let (mut window, owls) = channel();
    harness::general_topic(&mut window, &clock(), owls, topic, 1);
    (crate::common::drawn_in(window, design::Scheme::Dark, size), owls)
}

#[test]
fn a_channels_topic_follows_its_name_behind_a_bullet_and_a_press_opens_it() {
    let (drawn, owls) = with_topic(Some("Plans, **games** and late-night chat"), WIDE);
    let topic = control(&drawn, BUTTON, "Plans, games and late-night chat");
    let bell = control(&drawn, BUTTON, "Notification settings");
    assert!(topic.at.y + topic.size.height <= design::PANE_HEADER_HEIGHT, "on the header's line");
    assert!(topic.at.x + topic.size.width <= bell.at.x, "before the toolbar");
    assert!(crate::common::texts(&drawn).iter().any(|text| text == "•"), "the bullet before it");
    assert!(
        matches!(&pressed(&drawn, BUTTON, "Plans, games and late-night chat")[..], [WindowMessage::OpenTopic(at)] if *at == owls)
    );

    let (drawn, _) = with_topic(None, WIDE);
    assert!(!crate::common::texts(&drawn).iter().any(|text| text == "•"), "no topic, no bullet");
}

#[test]
fn enter_or_space_on_the_topic_opens_it() {
    for pressed_key in [Key::Return, Key::Space] {
        let (drawn, owls) = with_topic(Some("Plans"), WIDE);
        for _ in 0..80 {
            if focus_on(&drawn, BUTTON, "Plans") {
                break;
            }
            key(&drawn, Key::Tab);
        }
        assert!(focus_on(&drawn, BUTTON, "Plans"), "Tab reaches the topic");
        drop(said(&drawn));
        key(&drawn, pressed_key);
        assert!(matches!(&said(&drawn)[..], [WindowMessage::OpenTopic(at)] if *at == owls), "{pressed_key:?}");
    }
}

#[test]
fn the_topic_is_the_reference_whole_and_cut_and_faded_in_both_schemes() {
    let (mut drawn, _) = with_topic(Some("Game night"), WIDE);
    part_both(&mut drawn, &Part::control(BUTTON, "Game night"), "header-topic");
    let (mut drawn, _) = with_topic(Some(LONG_TOPIC), WIDE);
    let topic = control(&drawn, BUTTON, LONG_TOPIC);
    let bell = control(&drawn, BUTTON, "Notification settings");
    assert!(topic.at.x + topic.size.width <= bell.at.x, "cut before the toolbar");
    part_both(&mut drawn, &Part::control(BUTTON, LONG_TOPIC), "header-topic-cut");
}

#[test]
fn the_topic_opens_whole_in_a_dialog_titled_by_its_channel() {
    let (drawn, owls) = with_topic(Some("Plans, **games**"), WIDE);
    let mut drawn = drawn;
    crate::common::go(&mut drawn, WindowMessage::OpenTopic(owls));
    assert!(crate::common::texts(&drawn).iter().any(|text| text == "#general"), "{:?}", crate::common::texts(&drawn));
    assert!(crate::common::labels(&drawn).iter().any(|label| label.contains("Plans, games")), "the topic whole");
    for message in pressed(&drawn, BUTTON, &crate::fixtures::WORDS.phrase(words::Phrase::Close)) {
        crate::common::go(&mut drawn, message);
    }
    assert!(drawn.window.topic_dialog().is_none(), "its close");
}

#[test]
fn a_compact_header_opens_the_field_over_the_buttons_to_its_left_while_it_is_focused_or_holds_text() {
    let (window, owls) = channel();
    let mut drawn = crate::common::drawn_in(window, design::Scheme::Dark, COMPACT);
    let magnifier = along(&drawn).into_iter().rev().find(|name| name.starts_with("Search")).expect("the search");
    let field = |drawn: &Drawn| {
        crate::common::every(drawn, FIELD)
            .into_iter()
            .filter(|found| found.element.accessible_label().as_deref() == Some(magnifier.as_str()))
            .count()
    };
    assert_eq!(field(&drawn), 0, "the magnifier alone");
    let button = control(&drawn, BUTTON, &magnifier);
    let sent = pressed(&drawn, BUTTON, &magnifier);
    assert!(sent.is_empty(), "the field opens in the header alone: {sent:?}");
    crate::common::settle(&mut drawn);
    let field = control(&drawn, FIELD, &magnifier);
    assert!(focus_on(&drawn, FIELD, &magnifier));
    let frame = drawn.window.frame(drawn.shown.room());
    let room = frame.content;
    assert!((field.size.width - (244.0f32).min(room - 128.0)).abs() < 1.0, "{:?} in {room}", field.size);
    assert!(
        (field.at.x + field.size.width - (button.at.x + button.size.width)).abs() < 1.0,
        "it ends where the button did: {:?} {:?}",
        field.at,
        button.at
    );
    let before = along(&drawn);
    assert!(before.len() >= 2, "{before:?}");
    let typed = WindowMessage::At(owls, PlaceMessage::Search(screens::SearchMessage::Type("dice".into())));
    crate::common::go(&mut drawn, typed);
    let elsewhere = crate::common::every(&drawn, FIELD)
        .into_iter()
        .find(|found| found.element.accessible_label().as_deref() != Some(magnifier.as_str()))
        .expect("the composer");
    crate::common::click(&drawn, elsewhere.centre);
    crate::common::settle(&mut drawn);
    assert!(!focus_on(&drawn, FIELD, &magnifier), "the composer took the focus");
    assert_eq!(crate::common::all(&drawn, FIELD, &magnifier).len(), 1, "holding text, it stays open unfocused");
}

#[test]
fn ctrl_f_where_no_field_is_shown_leaves_no_focus_for_a_field_shown_later() {
    let (window, owls) = channel();
    let mut drawn = crate::common::drawn_in(window, design::Scheme::Dark, COMPACT);
    let magnifier = along(&drawn).into_iter().rev().find(|name| name.starts_with("Search")).expect("the search");
    let page = |message| WindowMessage::At(owls, PlaceMessage::Page(message));
    crate::common::go(&mut drawn, page(screens::PageMessage::OpenAccount(screens::AccountPage::Account)));
    crate::common::chord(&drawn, Key::Control, "f");
    for message in said(&drawn) {
        crate::common::go(&mut drawn, message);
    }
    crate::common::go(&mut drawn, page(screens::PageMessage::CloseAccount));
    assert!(crate::common::all(&drawn, FIELD, &magnifier).is_empty(), "the compact field stays shut");
    assert!(!focus_on(&drawn, FIELD, &magnifier) && !focus_on(&drawn, BUTTON, &magnifier));
}

/// The window with Ada's server's people listed, its header's search field clicked into and `text` typed there as the
/// field says it, the caret at its end.
fn suggesting(text: &str, size: PhysicalSize) -> (Drawn, PlaceId, String) {
    suggesting_after(text, size, &[])
}

/// [`suggesting`] on a device that kept `searches` for the server, latest first.
fn suggesting_after(text: &str, size: PhysicalSize, searches: &[&str]) -> (Drawn, PlaceId, String) {
    let (window, owls) = channel();
    let history = choices::SearchHistory::new(searches.iter().map(|search| (*search).to_owned()));
    let server = window.places()[0].server().url.as_str().to_owned();
    let histories = choices::SearchHistories::new(history, []);
    let mut window = window.searching(std::collections::BTreeMap::from([(server, histories)]));
    harness::people_listed(&mut window, &clock(), owls);
    let mut drawn = crate::common::drawn_in(window, design::Scheme::Dark, size);
    let label = along(&drawn).into_iter().rev().find(|name| name.starts_with("Search")).expect("the search");
    if crate::common::all(&drawn, FIELD, &label).is_empty() {
        crate::common::click(&drawn, control(&drawn, BUTTON, &label).centre);
    } else {
        crate::common::click(&drawn, control(&drawn, FIELD, &label).centre);
    }
    crate::common::settle(&mut drawn);
    assert!(focus_on(&drawn, FIELD, &label), "the field has the focus");
    let at = |message| WindowMessage::At(owls, PlaceMessage::Search(message));
    crate::common::go(&mut drawn, at(screens::SearchMessage::Type(text.into())));
    crate::common::go(&mut drawn, at(screens::SearchMessage::Caret(text.len())));
    (drawn, owls, label)
}

/// What the window said to the model since it was last read, given to it.
fn feed(drawn: &mut Drawn) {
    for message in said(drawn) {
        drop(drawn.window.update(message, crate::common::now()));
    }
    drawn.shown.show(&drawn.window);
    crate::common::settle(drawn);
    drop(said(drawn));
}

#[test]
fn the_suggestions_are_the_reference_in_each_section_in_both_schemes() {
    for (typed, heading, name) in [
        ("", "Search filters", "header-suggest-filters"),
        ("from:", "Users", "header-suggest-users"),
        ("in:", "Channels", "header-suggest-channels"),
        ("before:", "Date options", "header-suggest-dates"),
        ("has:", "Values", "header-suggest-values"),
    ] {
        let (mut drawn, _, label) = suggesting(typed, WIDE);
        let part = Part::control(FIELD, &label).span(Part::control(AccessibleRole::Groupbox, heading));
        part_both(&mut drawn, &part, name);
    }
}

#[test]
fn a_compact_header_hangs_the_suggestions_under_the_opened_field() {
    let (mut drawn, _, label) = suggesting("from:", COMPACT);
    let part = Part::control(FIELD, &label).span(Part::control(AccessibleRole::Groupbox, "Users"));
    part_both(&mut drawn, &part, "header-suggest-compact");
}

#[test]
fn the_suggestions_are_never_a_key_the_server_cannot_search_by_and_follow_the_word_under_the_caret() {
    let (drawn, _, _) = suggesting("mentions:", WIDE);
    for heading in ["Search filters", "Users", "Channels", "Date options", "Values"] {
        assert!(crate::common::all(&drawn, AccessibleRole::Groupbox, heading).is_empty(), "{heading}");
    }
    let (drawn, _, _) = suggesting("fr", WIDE);
    assert_eq!(crate::common::all(&drawn, AccessibleRole::Groupbox, "Search filters").len(), 1);
    let rows = crate::common::all_of(&drawn, AccessibleRole::ListItem);
    assert!(rows.iter().any(|row| row.element.accessible_label().as_deref() == Some("from:, a user")));
}

#[test]
fn the_arrows_walk_enter_takes_and_escape_puts_the_list_away_before_it_clears() {
    let (mut drawn, _, label) = suggesting("fr", WIDE);
    let search = |drawn: &Drawn| screens::Place::search(&drawn.window.places()[0]).cloned().expect("a search");
    let typed = |drawn: &Drawn| search(drawn).typed;
    crate::common::key(&drawn, Key::DownArrow);
    feed(&mut drawn);
    assert_eq!(search(&drawn).reached, Some(0));
    crate::common::key(&drawn, Key::Return);
    feed(&mut drawn);
    assert_eq!(typed(&drawn), "from:", "Enter took the entry the arrows reached");
    assert!(focus_on(&drawn, FIELD, &label), "the focus stays in the field");
    assert_eq!(crate::common::all(&drawn, AccessibleRole::Groupbox, "Users").len(), 1, "the members are offered");
    crate::common::key(&drawn, Key::Escape);
    feed(&mut drawn);
    assert_eq!(typed(&drawn), "from:", "the first Escape puts the list away only");
    assert!(crate::common::all(&drawn, AccessibleRole::Groupbox, "Users").is_empty());
    crate::common::key(&drawn, Key::Escape);
    feed(&mut drawn);
    assert_eq!(typed(&drawn), "", "the next clears the text");
    assert!(focus_on(&drawn, FIELD, &label));
    crate::common::key(&drawn, Key::Escape);
    feed(&mut drawn);
    assert!(focus_on(&drawn, FIELD, &label), "the empty field's list of keys goes first");
    crate::common::key(&drawn, Key::Escape);
    feed(&mut drawn);
    assert!(!focus_on(&drawn, FIELD, &label), "and the one after leaves the field");
}

/// Where the card of suggestions stands from the focused field's bottom left.
fn hung(drawn: &Drawn, label: &str, heading: &str) -> (f32, f32) {
    let field = control(drawn, FIELD, label);
    let card = control(drawn, AccessibleRole::Groupbox, heading);
    (card.at.x - field.at.x, card.at.y - (field.at.y + field.size.height))
}

#[test]
fn the_suggestions_follow_the_field_as_the_window_narrows() {
    let (mut drawn, _, label) = suggesting("from:", WIDE);
    let (wide_at, wide_hung) = (control(&drawn, FIELD, &label).at, hung(&drawn, &label, "Users"));
    drawn.shown.component().window().set_size(PhysicalSize::new(1260, 800));
    crate::common::settle(&mut drawn);
    assert!(focus_on(&drawn, FIELD, &label), "the field keeps the focus");
    assert!(control(&drawn, FIELD, &label).at.x < wide_at.x, "the field moved");
    assert_eq!(hung(&drawn, &label, "Users"), wide_hung, "the card moved with it");
}

#[test]
fn a_field_that_goes_while_it_has_the_focus_takes_its_suggestions_with_it() {
    let (mut drawn, _, label) = suggesting("from:", WIDE);
    assert_eq!(crate::common::all(&drawn, AccessibleRole::Groupbox, "Users").len(), 1);
    drawn.shown.component().window().set_size(COMPACT);
    crate::common::settle(&mut drawn);
    assert!(!focus_on(&drawn, FIELD, &label), "the compact field that took its place has no focus");
    assert!(crate::common::all(&drawn, AccessibleRole::Groupbox, "Users").is_empty(), "and no suggestions");
}

#[test]
fn a_press_on_a_suggestion_takes_it_and_a_value_asks_the_search() {
    let (mut drawn, _, _) = suggesting("dice from:b", WIDE);
    let row = crate::common::all(&drawn, AccessibleRole::ListItem, "Bo")
        .into_iter()
        .find(|found| ui::headless::is_a(&found.element, "SuggestOption"))
        .expect("Bo among the suggestions");
    crate::common::click(&drawn, row.centre);
    feed(&mut drawn);
    let search = screens::Place::search(&drawn.window.places()[0]).cloned().expect("a search");
    assert_eq!((search.typed.as_str(), search.open), ("dice from:Bo ", true));
}

const RECENT: [&str; 2] = ["from:ada game night", "dice"];

#[test]
fn the_recent_searches_are_the_reference_under_the_keys_in_both_schemes() {
    let (mut drawn, _, label) = suggesting_after("", WIDE, &RECENT);
    assert_eq!(crate::common::all(&drawn, AccessibleRole::Groupbox, "Search filters").len(), 1);
    assert!(crate::common::all(&drawn, AccessibleRole::Button, "Clear").len() == 1, "Clear is in the heading");
    let part = Part::control(FIELD, &label).span(Part::control(AccessibleRole::Groupbox, "Search filters"));
    part_both(&mut drawn, &part, "header-suggest-recent");
}

#[test]
fn a_press_on_a_recent_search_puts_it_in_the_field_and_asks_it_and_clear_forgets_them_all() {
    let (mut drawn, _, _) = suggesting_after("", WIDE, &RECENT);
    let row = crate::common::all(&drawn, AccessibleRole::ListItem, "dice")
        .into_iter()
        .find(|found| ui::headless::is_a(&found.element, "SuggestOption"))
        .expect("dice among the recent searches");
    crate::common::click(&drawn, row.centre);
    feed(&mut drawn);
    let search = screens::Place::search(&drawn.window.places()[0]).cloned().expect("a search");
    assert_eq!((search.typed.as_str(), search.open), ("dice", true));

    let (mut drawn, _, _) = suggesting_after("", WIDE, &RECENT);
    let clear = crate::common::all(&drawn, AccessibleRole::Button, "Clear").pop().expect("Clear");
    crate::common::click(&drawn, clear.centre);
    feed(&mut drawn);
    assert!(drawn.window.places()[0].searched().is_empty(), "the device forgot them");
    assert!(crate::common::all(&drawn, AccessibleRole::Button, "Clear").is_empty(), "and the heading went");
    assert_eq!(crate::common::all(&drawn, AccessibleRole::Groupbox, "Search filters").len(), 1, "the keys stay");
}

/// Ada's server with Home showing her conversation with Bo, wide.
fn conversing() -> (Drawn, PlaceId) {
    conversing_in(WIDE)
}

/// The same in a room `size`.
fn conversing_in(size: PhysicalSize) -> (Drawn, PlaceId) {
    let (mut window, owls) = channel();
    let told = harness::conversation_wire("c-bo", Some("bo"), true);
    harness::conversation_told(&mut window, &clock(), owls, told);
    window.update(WindowMessage::Home, clock().at());
    let bo = terms::ConversationId::parse("c-bo").expect("an id");
    window.update(WindowMessage::HomeOpen(owls, bo), clock().at());
    (crate::common::drawn_in(window, design::Scheme::Dark, size), owls)
}

#[test]
fn a_conversations_header_has_the_search_field_and_enter_opens_the_results_column_beside_it() {
    let (mut drawn, owls) = conversing();
    let label = along(&drawn).into_iter().rev().find(|name| name.starts_with("Search")).expect("the search");
    assert_eq!(crate::common::all(&drawn, FIELD, &label).len(), 1, "the field stands in the conversation's header");
    let at = |message| WindowMessage::At(owls, PlaceMessage::HomeSearch(message));
    crate::common::go(&mut drawn, at(screens::SearchMessage::Type("dice".into())));
    crate::common::go(&mut drawn, at(screens::SearchMessage::Run));
    let place = &drawn.window.places()[0];
    let search = place.search_of(Pane::Home).cloned().expect("the conversation's search");
    assert!(search.open, "Enter opens the column");
    assert!(place.search().is_some_and(|server| server.typed.is_empty()), "the server's own field is untouched");
    let screens::SearchStage::Asking(query) = search.stage else { panic!("asked: {:?}", search.stage) };
    let page = chat::Results { found: Vec::new(), older: false };
    let answered = screens::SearchMessage::Answered { query: Box::new(query), before: None, page: Ok(page) };
    crate::common::go(&mut drawn, at(answered));
    crate::common::settle(&mut drawn);
    part_both(&mut drawn, &Part::component("SearchColumn"), "app-search-conversation");
}

/// A phone's room, where the header is the mobile one.
const PHONE: PhysicalSize = PhysicalSize::new(390, 844);

#[test]
fn a_phones_header_is_a_64_box_with_the_title_as_one_button_and_40_round_buttons_and_is_the_reference() {
    let (window, owls) = channel();
    let mut drawn = crate::common::drawn_in(window, design::Scheme::Dark, PHONE);
    let title = control(&drawn, BUTTON, "Open channel details for general");
    assert!(
        title.at.y >= 0.0 && title.at.y + title.size.height <= design::PANE_HEADER_HEIGHT_MOBILE,
        "{:?} {:?}",
        title.at,
        title.size
    );
    let names = along(&drawn);
    for name in ["Add to favorites", "Threads"] {
        assert!(names.iter().any(|found| found == name), "{name}: {names:?}");
        let button = control(&drawn, BUTTON, name);
        assert_eq!((button.size.width, button.size.height), (design::ROUND_TOOL, design::ROUND_TOOL), "{name}");
        assert!((button.centre.y - design::PANE_HEADER_HEIGHT_MOBILE / 2.0).abs() < 1.0, "{name}: centred in the box");
    }
    let search = names.iter().find(|name| name.starts_with("Search")).expect("the search");
    assert_eq!(search, "Search", "a phone's search is named for what it does");
    assert_eq!(control(&drawn, BUTTON, search).size.width, design::ROUND_TOOL, "the search is a round button too");
    let back = control(&drawn, BUTTON, "Back");
    assert!(back.at.x < title.at.x, "Back leads the header in place of the channels' button");
    for gone in
        ["Notification settings", "Pinned messages", "Hide members", "Show members", "More options", "Show channels"]
    {
        assert!(!names.iter().any(|found| found == gone), "{gone} is in the details, not the header");
    }
    let part = Part::control(BUTTON, "Open channel details for general").span(Part::control(BUTTON, search));
    part_both(&mut drawn, &part, "header-mobile");
    drop(said(&drawn));
    crate::common::click(&drawn, title.centre);
    let sent = said(&drawn);
    assert!(
        sent.iter().any(|said| matches!(said, WindowMessage::Details(id, Pane::Content) if *id == owls)),
        "{sent:?}"
    );
    let x = |name: &str| control(&drawn, BUTTON, name).at.x;
    assert!(
        x("Add to favorites") < x("Threads") && x("Threads") < x(search),
        "the star, threads, the search: {names:?}"
    );
}

#[test]
fn a_phones_title_opens_the_channel_sheet_with_its_quick_actions_tabs_and_pins_and_it_is_the_reference() {
    let (mut window, owls) = channel();
    harness::people_listed(&mut window, &clock(), owls);
    let topic = "Say hello, share what you are building, and keep each thread on its subject so the channel stays easy to \
                 read for everyone who joins later in the week.";
    harness::general_topic(&mut window, &clock(), owls, Some(topic), 2);
    let mut drawn = crate::common::drawn_in(window, design::Scheme::Dark, PHONE);
    crate::common::go(&mut drawn, WindowMessage::Details(owls, Pane::Content));
    let sheet = control(&drawn, AccessibleRole::Groupbox, "Open channel details for general");
    assert_eq!(sheet.at.y, design::NOTE_SHEET_TOP_GAP, "the sheet stands from the foot to under the top");
    for name in ["Close", "Mute", "Search", "More"] {
        crate::common::control_in(&drawn, &sheet, BUTTON, name);
    }
    control(&drawn, AccessibleRole::Text, "Text channel");
    let tabs = control(&drawn, AccessibleRole::TabList, "Channel details sections");
    assert!(tabs.size.height > 0.0, "{:?}", tabs.size);
    let members = control(&drawn, AccessibleRole::Tab, "Members");
    assert_eq!(members.element.accessible_checked(), Some(true), "the members are the tab first chosen");
    part_both(
        &mut drawn,
        &Part::control(AccessibleRole::Groupbox, "Open channel details for general"),
        "header-mobile-sheet",
    );
    let pins = control(&drawn, AccessibleRole::Tab, "Pins");
    drop(said(&drawn));
    crate::common::click(&drawn, pins.centre);
    let sent = said(&drawn);
    let pins = screens::DetailsMessage::Tab(screens::DetailsTab::Pins);
    assert!(sent.iter().any(|said| matches!(said, WindowMessage::DetailsAct(chosen) if *chosen == pins)), "{sent:?}");
    crate::common::go(&mut drawn, WindowMessage::DetailsAct(pins));
    let mut pinned = harness::said(2, 7, "bo", "the board game night moved to Friday");
    pinned.pinned_at = Some(1_763_035_200);
    let page = chat::Page { messages: vec![pinned], older: false, newer: false, revision: 8 };
    let told = DiscussionMessage::Pins { timeline: harness::general_timeline(), page: Ok(page) };
    crate::common::go(&mut drawn, WindowMessage::At(owls, PlaceMessage::Discussion(told)));
    assert_eq!(control(&drawn, AccessibleRole::Tab, "Pins").element.accessible_checked(), Some(true));
    part_both(
        &mut drawn,
        &Part::control(AccessibleRole::Groupbox, "Open channel details for general"),
        "header-mobile-sheet-pins",
    );
}

#[test]
fn escape_or_the_close_puts_the_channel_sheet_away_and_the_focus_returns_to_the_title() {
    let (window, owls) = channel();
    let mut drawn = crate::common::drawn_in(window, design::Scheme::Dark, PHONE);
    let opens = |said: &WindowMessage| matches!(said, WindowMessage::Details(id, Pane::Content) if *id == owls);
    assert!(crate::components::tab_until(&drawn, opens), "the title takes the focus and Enter opens the sheet");
    for by_escape in [true, false] {
        crate::common::go(&mut drawn, WindowMessage::Details(owls, Pane::Content));
        let sheet = control(&drawn, AccessibleRole::Groupbox, "Open channel details for general");
        if by_escape {
            key(&drawn, Key::Escape);
        } else {
            crate::common::click(&drawn, crate::common::control_in(&drawn, &sheet, BUTTON, "Close").centre);
        }
        let sent = said(&drawn);
        assert!(sent.iter().any(|said| matches!(said, WindowMessage::CloseMenu)), "escape {by_escape}: {sent:?}");
        crate::common::go(&mut drawn, WindowMessage::CloseMenu);
        assert_eq!(drawn.window.details(), None);
        key(&drawn, Key::Return);
        assert!(said(&drawn).iter().any(opens), "escape {by_escape}: the focus is back on the title");
    }
}

/// The channel sheet open on a phone `size`, its channel holding members and `topic`.
fn sheet_with(size: PhysicalSize, topic: &str) -> (Drawn, PlaceId) {
    let (mut window, owls) = channel();
    harness::people_listed(&mut window, &clock(), owls);
    harness::general_topic(&mut window, &clock(), owls, Some(topic), 2);
    let mut drawn = crate::common::drawn_in(window, design::Scheme::Dark, size);
    crate::common::go(&mut drawn, WindowMessage::Details(owls, Pane::Content));
    (drawn, owls)
}

/// The channel sheet open on a phone `size`, its channel holding members and a topic cut to its folded lines.
fn sheet_open(size: PhysicalSize) -> (Drawn, PlaceId) {
    sheet_with(size, LONG_TOPIC)
}

#[test]
fn the_topics_fold_shows_only_where_the_folded_topic_is_cut() {
    let expand = crate::fixtures::WORDS.phrase(words::Phrase::ExpandChannelTopic).to_string();
    for (topic, cut) in [("Say hello and share what you are building.", false), (LONG_TOPIC, true)] {
        let (drawn, _) = sheet_with(PHONE, topic);
        control(&drawn, BUTTON, topic);
        let folds = crate::common::all(&drawn, BUTTON, &expand);
        assert_eq!(folds.len(), usize::from(cut), "cut {cut}: the fold shows only over words it hides");
    }
}

fn announced(drawn: &Drawn) -> String {
    ui::headless::announced(drawn.shown.component()).map(|name| name.to_string()).unwrap_or_default()
}

#[test]
fn tab_walks_the_channel_sheet_in_order_and_enter_space_and_the_arrows_work_its_controls() {
    let (mut drawn, owls) = sheet_open(PHONE);
    let words = |phrase| crate::fixtures::WORDS.phrase(phrase);
    let topic = LONG_TOPIC.to_string();
    let order = [
        "Close".to_string(),
        topic,
        words(words::Phrase::ExpandChannelTopic).to_string(),
        "Mute".into(),
        "Search".into(),
    ]
    .into_iter()
    .chain(["More", "Members", "Pins"].map(String::from));
    let mut walked = Vec::new();
    for _ in order.clone() {
        key(&drawn, Key::Tab);
        walked.push(announced(&drawn));
    }
    assert_eq!(walked, order.collect::<Vec<_>>(), "the focus starts in the sheet and walks it top to bottom");
    let act = |said: &[WindowMessage], wanted: screens::DetailsMessage| {
        said.iter().any(|said| matches!(said, WindowMessage::DetailsAct(act) if *act == wanted))
    };
    drop(said(&drawn));
    key(&drawn, Key::LeftArrow);
    let members = screens::DetailsMessage::Tab(screens::DetailsTab::Members);
    assert!(act(&said(&drawn), members), "Left from Pins goes to Members");
    crate::common::go(&mut drawn, WindowMessage::DetailsAct(members));
    assert_eq!(announced(&drawn), "Members", "the focus follows the tab chosen");
    key(&drawn, Key::RightArrow);
    let pins = screens::DetailsMessage::Tab(screens::DetailsTab::Pins);
    assert!(act(&said(&drawn), pins), "Right from Members goes to Pins");
    crate::common::go(&mut drawn, WindowMessage::DetailsAct(pins));
    assert_eq!(announced(&drawn), "Pins");
    for _ in 0..3 {
        key(&drawn, Key::Backtab);
    }
    assert_eq!(announced(&drawn), "Search");
    key(&drawn, Key::Backtab);
    assert_eq!(announced(&drawn), "Mute");
    key(&drawn, Key::Return);
    assert!(act(&said(&drawn), screens::DetailsMessage::Bell), "Enter presses a quick action");
    crate::common::go(&mut drawn, WindowMessage::CloseMenu);
    crate::common::go(&mut drawn, WindowMessage::Details(owls, Pane::Content));
    for _ in 0..3 {
        key(&drawn, Key::Tab);
    }
    key(&drawn, Key::Space);
    assert!(act(&said(&drawn), screens::DetailsMessage::Fold), "Space presses the topic's fold");
}

#[test]
fn the_whole_channel_sheet_scrolls_as_one_its_close_and_tabs_with_it() {
    let (mut drawn, _) = sheet_open(PhysicalSize::new(390, 520));
    let sheet = control(&drawn, AccessibleRole::Groupbox, "Open channel details for general");
    let close = |drawn: &Drawn| crate::common::control_in(drawn, &sheet, BUTTON, "Close").at.y;
    let before = (close(&drawn), control(&drawn, AccessibleRole::Tab, "Members").at.y);
    let window = drawn.shown.component().window();
    let at = slint::LogicalPosition::new(sheet.centre.x, sheet.at.y + sheet.size.height - 40.0);
    window.dispatch_event(slint::platform::WindowEvent::PointerMoved { position: at });
    window.dispatch_event(slint::platform::WindowEvent::PointerScrolled { position: at, delta_x: 0.0, delta_y: -24.0 });
    crate::common::settle(&mut drawn);
    let after = (close(&drawn), control(&drawn, AccessibleRole::Tab, "Members").at.y);
    assert!(after.0 < before.0, "the close scrolls with the sheet: {before:?} {after:?}");
    assert!((before.0 - after.0 - (before.1 - after.1)).abs() < 0.5, "the head and the tabs move as one");
}

#[test]
fn a_phones_conversation_title_is_one_button_of_the_persons_picture_and_name_that_opens_its_sheet() {
    let (mut drawn, owls) = conversing_in(PHONE);
    let header: Vec<String> = crate::common::every(&drawn, BUTTON)
        .into_iter()
        .filter(|found| found.at.y + found.size.height <= design::PANE_HEADER_HEIGHT_MOBILE)
        .map(|found| found.element.accessible_label().unwrap_or_default().to_string())
        .collect();
    assert!(
        !header.iter().any(|name| name.starts_with("Search") || name == "More options"),
        "a phone's conversation has no search or More options: {header:?}"
    );
    let title = control(&drawn, BUTTON, "Open direct message details for bo");
    assert!(title.at.y + title.size.height <= design::PANE_HEADER_HEIGHT_MOBILE, "the header's: {:?}", title.at);
    assert!(title.size.height >= 32.0, "the picture is 32: {:?}", title.size);
    drop(said(&drawn));
    crate::common::click(&drawn, title.centre);
    let sent = said(&drawn);
    assert!(sent.iter().any(|said| matches!(said, WindowMessage::Details(id, Pane::Home) if *id == owls)), "{sent:?}");
    part_both(&mut drawn, &Part::control(BUTTON, "Open direct message details for bo"), "header-mobile-conversation");
}

#[test]
fn a_conversations_sheet_holds_the_person_more_and_the_two_of_them_and_is_the_reference() {
    let (mut window, owls) = channel();
    harness::people_listed(&mut window, &clock(), owls);
    let told = harness::conversation_wire("c-bo", Some("bo"), true);
    harness::conversation_told(&mut window, &clock(), owls, told);
    window.update(WindowMessage::Home, clock().at());
    let bo = terms::ConversationId::parse("c-bo").expect("an id");
    window.update(WindowMessage::HomeOpen(owls, bo), clock().at());
    let mut drawn = crate::common::drawn_in(window, design::Scheme::Dark, PHONE);
    let opens = |said: &WindowMessage| matches!(said, WindowMessage::Details(id, Pane::Home) if *id == owls);
    assert!(crate::components::tab_until(&drawn, opens), "the title takes the focus and Enter opens the sheet");
    crate::common::go(&mut drawn, WindowMessage::Details(owls, Pane::Home));
    let sheet = control(&drawn, AccessibleRole::Groupbox, "Open direct message details for Bo");
    for name in ["Close", "Search", "More"] {
        crate::common::control_in(&drawn, &sheet, BUTTON, name);
    }
    for name in ["Mute", "Unmute"] {
        assert!(crate::common::all(&drawn, BUTTON, name).is_empty(), "a phone's conversation has no {name} yet");
    }
    assert!(crate::common::all(&drawn, AccessibleRole::Text, "Text channel").is_empty(), "no channel's kind");
    let members = control(&drawn, AccessibleRole::Tab, "Members");
    assert_eq!(members.element.accessible_checked(), Some(true), "the people are the tab first chosen");
    let me = control(&drawn, AccessibleRole::ListItem, "Ada (you)");
    let other = control(&drawn, AccessibleRole::ListItem, "Bo");
    assert!(me.at.y < other.at.y, "the column's order: {:?} {:?}", me.at, other.at);
    assert_eq!(me.size.height, design::SHEET_PERSON_ROW, "{:?}", me.size);
    part_both(
        &mut drawn,
        &Part::control(AccessibleRole::Groupbox, "Open direct message details for Bo"),
        "header-mobile-dm-sheet",
    );
    drop(said(&drawn));
    crate::common::click(&drawn, other.centre);
    let sent = said(&drawn);
    let bo = harness::member("bo");
    assert!(
        sent.iter().any(|said| matches!(said, WindowMessage::Person(id, who, _) if *id == owls && *who == bo)),
        "a person pressed opens their profile: {sent:?}"
    );
    key(&drawn, Key::Escape);
    assert!(said(&drawn).iter().any(|said| matches!(said, WindowMessage::CloseMenu)), "Escape closes it");
}

#[test]
fn a_phones_call_header_searches_by_its_round_button_and_the_sheet_as_a_channels_does() {
    let (mut window, owls) = channel();
    harness::in_call(&mut window, &clock(), owls);
    let drawn = crate::common::drawn_in(window, design::Scheme::Dark, PHONE);
    let in_header = |found: &crate::common::Found| found.at.y + found.size.height <= design::PANE_HEADER_HEIGHT_MOBILE;
    let named =
        |found: &crate::common::Found| found.element.accessible_label().unwrap_or_default().starts_with("Search");
    let fields: Vec<_> = crate::common::every(&drawn, FIELD).into_iter().filter(|found| named(found)).collect();
    assert!(fields.is_empty(), "no field of its own at a phone: {:?}", fields.len());
    let round = crate::common::every(&drawn, BUTTON).into_iter().find(|found| in_header(found) && named(found));
    let round = round.expect("the call header's round search");
    assert!(round.size.width >= design::ROUND_TOOL - 0.5, "a phone's 40 round button: {:?}", round.size);
    drop(said(&drawn));
    crate::common::click(&drawn, round.centre);
    let sent = said(&drawn);
    assert!(sent.iter().any(|said| matches!(said, WindowMessage::SearchSheet)), "it opens the sheet: {sent:?}");
}

#[test]
fn a_phones_round_search_or_ctrl_f_opens_the_search_sheet_and_escape_or_its_close_give_the_focus_back() {
    let (window, _) = channel();
    let mut drawn = crate::common::drawn_in(window, design::Scheme::Dark, PHONE);
    let opens = |said: &WindowMessage| matches!(said, WindowMessage::SearchSheet);
    let name = words_of(words::Phrase::SearchAction);
    assert!(crate::components::tab_until(&drawn, opens), "the round search takes the focus and Enter opens the sheet");
    crate::common::chord(&drawn, Key::Control, "f");
    assert!(said(&drawn).iter().any(opens), "Ctrl+F opens it too");
    for by_escape in [true, false] {
        crate::common::go(&mut drawn, WindowMessage::SearchSheet);
        let sheet = control(&drawn, AccessibleRole::Groupbox, &name);
        let round = crate::common::all(&drawn, BUTTON, &name).into_iter().find(|found| !found.inside(&sheet));
        let round = round.expect("the header's round search");
        assert_eq!(round.element.accessible_expanded(), Some(true), "it says what it opened is open");
        assert!(focus_on(&drawn, FIELD, &name), "the sheet's field takes the focus");
        if by_escape {
            key(&drawn, Key::Escape);
            for message in said(&drawn) {
                crate::common::go(&mut drawn, message);
            }
            assert!(drawn.window.search_sheet().is_some(), "the first Escape puts the field's suggestions away");
            key(&drawn, Key::Escape);
        } else {
            crate::common::click(&drawn, crate::common::control_in(&drawn, &sheet, BUTTON, "Close").centre);
        }
        let sent = said(&drawn);
        assert!(
            sent.iter().any(|said| matches!(said, WindowMessage::CloseSearchSheet)),
            "escape {by_escape}: {sent:?}"
        );
        crate::common::go(&mut drawn, WindowMessage::CloseSearchSheet);
        assert_eq!(drawn.window.search_sheet(), None);
        assert!(crate::common::all(&drawn, AccessibleRole::Groupbox, &name).is_empty());
        key(&drawn, Key::Return);
        assert!(said(&drawn).iter().any(opens), "escape {by_escape}: the focus is back on the round search");
    }
}
