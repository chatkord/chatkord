//! The rail: Home, a conversation's tile and a server's reached by Tab and pressed by Space, the pill beside each under
//! the pointer or the keyboard, Home's menu asked for by a right press, and the add tile.

use std::time::Instant;

use design::Scheme;
use i_slint_backend_testing::AccessibleRole;
use proto::chatkord_v1 as wire;
use screens::harness::{self, Clock, every_switch_on};
use screens::{PlaceId, Window, WindowMessage};
use slint::platform::{Key, PointerEventButton, WindowEvent};
use slint::{ComponentHandle, LogicalPosition};
use terms::ConversationId;
use ui::headless::{self, Drawn};
use words::{Phrase, Sentence};

use crate::common::{Found, click, control, every, focus_on, hover, key, said, settle, shown, typed};
use crate::components::{drawn_in, pointer_states, row_of};
use crate::fixtures::{WORDS, listed, voices};

/// The pills the rail shows beside its tiles, by their top.
fn pills(drawn: &Drawn) -> Vec<f32> {
    headless::laid(drawn.shown.component())
        .into_iter()
        .filter(|(element, _)| element.id().is_some_and(|id| id == "RailTile::pill"))
        .filter(|(element, _)| element.size().height > 0.0)
        .map(|(element, _)| element.absolute_position().y)
        .collect()
}

/// Whether one of the pills stands beside `tile`.
fn pilled(drawn: &Drawn, tile: &Found) -> bool {
    pills(drawn).iter().any(|top| *top >= tile.at.y && *top < tile.at.y + tile.size.height)
}

/// A point of the window away from the rail and its tiles.
const AWAY: LogicalPosition = LogicalPosition::new(700.0, 400.0);

/// The pointer's right button pressed and let go at `at`.
fn right_click(drawn: &Drawn, at: LogicalPosition) {
    let window = drawn.shown.component().window();
    let button = PointerEventButton::Right;
    window.dispatch_event(WindowEvent::PointerMoved { position: at });
    window.dispatch_event(WindowEvent::PointerPressed { position: at, button });
    window.dispatch_event(WindowEvent::PointerReleased { position: at, button });
}

fn clock() -> Clock {
    Clock(Instant::now())
}

/// Night Owls with Bo's conversation holding two messages unread, which the rail lists under Home.
fn with_unread_conversation() -> (Window, PlaceId) {
    let (mut window, owls) = harness::chatting(&clock());
    every_switch_on(&mut window, &clock(), owls);
    harness::people_listed(&mut window, &clock(), owls);
    let mut told = harness::conversation_wire("c-bo", Some("bo"), true);
    told.last = Some(wire::Preview {
        user_id: Some("bo".to_owned()),
        text: "see you at the table".into(),
        created_at: 1_763_035_200,
    });
    told.standing = Some(wire::TimelineStanding {
        timeline_id: told.timeline_id.clone(),
        read: 1,
        unread: 2,
        mentions: 2,
        followed: false,
    });
    harness::conversation_told(&mut window, &clock(), owls, told);
    (window, owls)
}

/// The tile of the conversation with two mentions.
fn conversation_tile(drawn: &Drawn) -> Found {
    every(drawn, AccessibleRole::ListItem)
        .into_iter()
        .find(|found| {
            found.element.accessible_label().is_some_and(|label| label.ends_with(&WORDS.said(&Sentence::Mentions(2))))
        })
        .unwrap_or_else(|| panic!("the unread conversation has a tile in the rail: {:?}", crate::common::labels(drawn)))
}

#[test]
fn a_server_shows_the_pill_under_the_pointer_and_while_the_keyboard_is_on_it_and_space_opens_it() {
    let mut drawn = shown(listed(voices()));
    let books = drawn.window.places()[1].id();
    let tile = control(&drawn, AccessibleRole::ListItem, "Book club");
    assert!(!pilled(&drawn, &tile), "no pill on a server read and not open: {:?}", pills(&drawn));
    hover(&drawn, tile.centre);
    settle(&mut drawn);
    assert!(pilled(&drawn, &tile), "the pill under the pointer");
    hover(&drawn, AWAY);
    settle(&mut drawn);
    assert!(!pilled(&drawn, &tile), "and none once it leaves");
    for _ in 0..12 {
        if focus_on(&drawn, AccessibleRole::ListItem, "Book club") {
            break;
        }
        key(&drawn, Key::Tab);
    }
    assert!(focus_on(&drawn, AccessibleRole::ListItem, "Book club"), "Tab reaches it");
    settle(&mut drawn);
    assert!(pilled(&drawn, &tile), "the keyboard on it shows the pill the pointer does");
    drop(said(&drawn));
    typed(&drawn, " ");
    let sent = said(&drawn);
    assert!(matches!(&sent[..], [WindowMessage::Rail(id)] if *id == books), "Space opens it: {sent:?}");
}

#[test]
fn the_rail_stands_home_then_the_servers_then_the_add_tile_and_the_add_tile_adds_a_server() {
    let drawn = shown(listed(voices()));
    let home = control(&drawn, AccessibleRole::ListItem, &WORDS.phrase(Phrase::DirectMessages));
    let owls = control(&drawn, AccessibleRole::ListItem, "Night Owls, selected");
    let books = control(&drawn, AccessibleRole::ListItem, "Book club");
    let add = control(&drawn, AccessibleRole::Button, &WORDS.phrase(Phrase::AddTitle));
    assert!(
        home.at.y < owls.at.y && owls.at.y < books.at.y && books.at.y < add.at.y,
        "Home, the servers, then add: {:?}",
        [home.at.y, owls.at.y, books.at.y, add.at.y]
    );
    click(&drawn, add.centre);
    let sent = said(&drawn);
    assert!(matches!(&sent[..], [WindowMessage::Add]), "{sent:?}");
}

#[test]
fn home_opens_on_a_press_and_asks_for_its_menu_on_a_right_press_and_the_menu_key() {
    let mut drawn = shown(listed(voices()));
    let home = control(&drawn, AccessibleRole::ListItem, &WORDS.phrase(Phrase::DirectMessages));
    drop(said(&drawn));
    click(&drawn, home.centre);
    let sent = said(&drawn);
    assert!(matches!(&sent[..], [WindowMessage::Home]), "a press opens Home: {sent:?}");
    right_click(&drawn, home.centre);
    let sent = said(&drawn);
    assert!(matches!(&sent[..], [WindowMessage::HomeMenu]), "a right press asks for its menu: {sent:?}");
    for _ in 0..12 {
        if focus_on(&drawn, AccessibleRole::ListItem, &WORDS.phrase(Phrase::DirectMessages)) {
            break;
        }
        key(&drawn, Key::Tab);
    }
    settle(&mut drawn);
    drop(said(&drawn));
    key(&drawn, Key::Menu);
    let sent = said(&drawn);
    assert!(matches!(&sent[..], [WindowMessage::HomeMenu]), "the menu key asks for it too: {sent:?}");
}

#[test]
fn an_unread_conversation_stands_under_home_and_a_press_opens_it_at_home() {
    let (window, owls) = with_unread_conversation();
    let drawn = shown(window);
    let home = control(&drawn, AccessibleRole::ListItem, "1 unread DM");
    let tile = conversation_tile(&drawn);
    let night = control(&drawn, AccessibleRole::ListItem, "Night Owls, selected");
    assert!(home.at.y < tile.at.y && tile.at.y < night.at.y, "under Home and over the servers");
    drop(said(&drawn));
    click(&drawn, tile.centre);
    let sent = said(&drawn);
    let id = ConversationId::parse("c-bo").expect("a conversation id");
    assert!(matches!(&sent[..], [WindowMessage::HomeOpen(place, open)] if *place == owls && *open == id), "{sent:?}");
}

/// Every tile of Home, a conversation or a server the rail shows, cut with the rail around it: 12 across for the pill,
/// and down only the room Home has above it, so every cell is as tall as the others and none is padded.
fn tiles(drawn: &Drawn) -> Vec<ui::refs::Frame> {
    let found: Vec<_> = every(drawn, AccessibleRole::ListItem)
        .into_iter()
        .filter(|found| headless::is_a(&found.element, "RailTile"))
        .collect();
    let down = found.iter().map(|tile| tile.at.y).fold(12.0, f32::min);
    found
        .into_iter()
        .map(|tile| {
            let across = 12.0 - down;
            let grown = Found {
                at: LogicalPosition::new(tile.at.x - across, tile.at.y),
                size: slint::LogicalSize::new(tile.size.width + 2.0 * across, tile.size.height),
                ..tile
            };
            crate::common::cropped(drawn, &grown, down)
        })
        .collect()
}

#[test]
fn a_server_in_each_state_is_the_reference() {
    row_of("rail", |scheme| {
        [listed(voices()), crate::fixtures::launched(0), crate::components::not_answering()]
            .into_iter()
            .flat_map(|window| tiles(&drawn_in(window, scheme)))
            .collect()
    });
}

#[test]
fn home_and_a_conversation_with_its_count_are_the_references() {
    row_of("rail-home", |scheme| {
        let (window, _) = with_unread_conversation();
        tiles(&drawn_in(window, scheme)).into_iter().take(3).collect()
    });
}

#[test]
fn the_add_tile_is_the_reference() {
    let label = WORDS.phrase(Phrase::AddTitle);
    for scheme in Scheme::ALL {
        let drawn = drawn_in(listed(voices()), scheme);
        drawn.matches_part(
            &headless::Part::control(AccessibleRole::Button, &label),
            &format!("rail-add-{scheme:?}").to_lowercase(),
        );
    }
}

#[test]
fn a_server_under_the_pointer_and_the_keyboard_is_the_reference() {
    row_of("rail-hover", |scheme| {
        let drawn = drawn_in(listed(voices()), scheme);
        let mut cells = pointer_states(&drawn, AccessibleRole::ListItem, "Book club", 12.0);
        cells.remove(2);
        cells
    });
}

#[test]
fn an_icon_button_in_each_state_is_the_reference() {
    row_of("icon-button", |scheme| {
        let drawn = drawn_in(listed(voices()), scheme);
        pointer_states(&drawn, AccessibleRole::Button, &WORDS.phrase(Phrase::HideMembers), 12.0)
    });
}
