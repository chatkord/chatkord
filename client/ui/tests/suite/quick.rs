//! The quick switcher: Ctrl+K asks for it, its rows are named to a screen reader and pressed or reached by the keys,
//! and its box is the reference in each state.

use std::time::Instant;

use i_slint_backend_testing::AccessibleRole;
use screens::harness::{self, Clock};
use screens::quick::{QuickMessage, Step};
use screens::{Window, WindowMessage};
use slint::PhysicalSize;
use slint::platform::Key;
use ui::headless::{Drawn, Part};

use crate::common::{all, chord, click, control, drawn_in, go, key, right_click, said, settle, shown};

const ROW: AccessibleRole = AccessibleRole::ListItem;
const PHONE: PhysicalSize = PhysicalSize::new(390, 844);

fn clock() -> Clock {
    Clock(Instant::now())
}

/// Night Owls with `typed` in the open switcher's field, and the name of its server.
fn opened(typed: &str) -> (Window, String) {
    let (mut window, owls) = harness::chatting(&clock());
    let server = window
        .places()
        .iter()
        .find(|place| place.id() == owls)
        .map(|place| place.server().shown().to_owned())
        .unwrap_or_default();
    window.update(WindowMessage::Quick(QuickMessage::Open), clock().at());
    if !typed.is_empty() {
        window.update(WindowMessage::Quick(QuickMessage::Type(typed.to_owned())), clock().at());
    }
    (window, server)
}

fn is(message: &WindowMessage, wanted: &QuickMessage) -> bool {
    matches!(message, WindowMessage::Quick(held) if held == wanted)
}

#[test]
fn ctrl_k_asks_for_the_switcher_and_not_for_the_search() {
    let (window, _) = harness::chatting(&clock());
    let drawn = shown(window);
    chord(&drawn, Key::Control, "k");
    let sent = said(&drawn);
    assert!(sent.iter().any(|each| is(each, &QuickMessage::Toggle)), "{sent:?}");
    assert!(sent.iter().all(|each| matches!(each, WindowMessage::Quick(_))), "{sent:?}");
}

#[test]
fn a_typed_name_lists_its_row_with_the_server_and_a_press_picks_it() {
    let (window, server) = opened("lou");
    let mut drawn = shown(window);
    settle(&mut drawn);
    let row = control(&drawn, ROW, &format!("Lounge, {server}"));
    click(&drawn, row.centre);
    let sent = said(&drawn);
    assert!(sent.iter().any(|each| is(each, &QuickMessage::Pick(0))), "{sent:?}");
}

#[test]
fn the_arrow_keys_enter_and_escape_are_the_switchers_while_the_field_holds_the_focus() {
    let (window, _) = opened("lou");
    let mut drawn = shown(window);
    settle(&mut drawn);
    drop(said(&drawn));
    key(&drawn, Key::DownArrow);
    key(&drawn, Key::UpArrow);
    chord(&drawn, Key::Control, "\u{e}");
    key(&drawn, Key::Return);
    key(&drawn, Key::Escape);
    let sent = said(&drawn);
    let wanted = [
        QuickMessage::Move(Step::Next),
        QuickMessage::Move(Step::Previous),
        QuickMessage::Move(Step::Next),
        QuickMessage::Enter,
        QuickMessage::Escape,
    ];
    let heard: Vec<&QuickMessage> =
        sent.iter().filter_map(|each| if let WindowMessage::Quick(held) = each { Some(held) } else { None }).collect();
    assert_eq!(heard, wanted.iter().collect::<Vec<_>>(), "{sent:?}");
}

#[test]
fn nothing_is_drawn_while_it_is_shut() {
    let (window, _) = harness::chatting(&clock());
    let drawn = shown(window);
    assert!(all(&drawn, AccessibleRole::Groupbox, "Quick switcher").is_empty());
}

#[test]
fn the_switcher_is_the_reference_with_a_query_with_none_and_under_a_prefix() {
    let states = [("-query", "lou"), ("-none", "zzzqqq"), ("-servers", "*"), ("-text", "#")];
    for (state, typed) in states {
        let (window, _) = opened(typed);
        let mut drawn = Drawn::new(window, design::Scheme::Dark, slint::PhysicalSize::new(920, 640));
        settle(&mut drawn);
        crate::common::part_both(&mut drawn, &Part::component("QuickLayer"), &format!("app-quick{state}"));
    }
}

#[test]
fn at_the_mobile_shape_it_is_a_sheet_over_the_window_with_a_clear_button_rows_of_32_and_no_footer() {
    let (window, server) = opened("lou");
    let drawn = drawn_in(window, design::Scheme::Dark, PHONE);
    let layer = control(&drawn, AccessibleRole::Groupbox, "Quick switcher");
    assert_eq!((layer.size.width, layer.size.height), (390.0, 844.0), "the sheet is the window's whole size");
    assert!(all(&drawn, AccessibleRole::Text, "Start searches with").is_empty(), "no footer");
    control(&drawn, AccessibleRole::Button, "Clear search input");
    let row = control(&drawn, ROW, &format!("Lounge, {server}"));
    assert_eq!(row.size.width, 390.0 - 2.0 * design::QUICK_SHEET_SIDE, "12 in from each side");
    assert_eq!(row.size.height, 43.0, "4 round a name of 18 over a line of 16, 1 apart");
}

#[test]
fn at_the_mobile_shape_the_field_is_not_focused_and_a_press_on_a_row_opens_it() {
    let (window, server) = opened("lou");
    let mut drawn = drawn_in(window, design::Scheme::Dark, PHONE);
    settle(&mut drawn);
    drop(said(&drawn));
    let row = control(&drawn, ROW, &format!("Lounge, {server}"));
    click(&drawn, row.centre);
    let sent = said(&drawn);
    assert!(sent.iter().any(|each| is(each, &QuickMessage::Pick(0))), "{sent:?}");
}

#[test]
fn homes_header_at_the_mobile_shape_has_the_round_opener_of_32() {
    let (window, _) = harness::chatting(&clock());
    let mut drawn = drawn_in(window, design::Scheme::Dark, PHONE);
    go(&mut drawn, WindowMessage::Home);
    let opener = control(&drawn, AccessibleRole::Button, "Open quick switcher");
    assert_eq!((opener.size.width, opener.size.height), (32.0, 32.0));
    drop(said(&drawn));
    click(&drawn, opener.centre);
    let sent = said(&drawn);
    assert!(sent.iter().any(|each| is(each, &QuickMessage::Open)), "{sent:?}");
}

#[test]
fn the_mobile_sheet_is_the_reference_with_a_prefix_a_query_and_none() {
    let states = [("-servers", "*"), ("-query", "lou"), ("-none", "zzzqqq")];
    for (state, typed) in states {
        let (window, _) = opened(typed);
        let mut drawn = Drawn::new(window, design::Scheme::Dark, PHONE);
        settle(&mut drawn);
        crate::common::part_both(&mut drawn, &Part::component("QuickLayer"), &format!("app-quick-sheet{state}"));
    }
}

#[test]
fn a_right_press_on_a_row_asks_for_that_rows_menu() {
    let (window, server) = opened("lou");
    let mut drawn = shown(window);
    settle(&mut drawn);
    let row = control(&drawn, ROW, &format!("Lounge, {server}"));
    right_click(&drawn, row.centre);
    let sent = said(&drawn);
    assert!(sent.iter().any(|each| is(each, &QuickMessage::Menu(0))), "{sent:?}");
    assert!(!sent.iter().any(|each| is(each, &QuickMessage::Pick(0))), "a right press opens nothing: {sent:?}");
}

#[test]
fn a_rows_menu_hangs_at_the_press_over_the_switcher_in_each_scheme() {
    for (state, typed) in [("channel", "lou"), ("server", "*")] {
        for scheme in design::Scheme::ALL {
            let (window, server) = opened(typed);
            let mut drawn = drawn_in(window, scheme, slint::PhysicalSize::new(920, 640));
            let label = if state == "channel" { format!("Lounge, {server}") } else { server };
            let at = control(&drawn, ROW, &label).centre;
            right_click(&drawn, at);
            settle(&mut drawn);
            drop(said(&drawn));
            let part = Part::component("QuickLayer").span(Part::component("MenuCard").layered());
            crate::common::pointer_gone(&mut drawn);
            drawn.matches_part(&part, &format!("app-quick-menu-{state}-{scheme:?}").to_lowercase());
        }
    }
}
