//! The rail: a server's tile reached by Tab and pressed by Space, the short bar beside it under the pointer or the
//! keyboard, and the add tile and the gear, which fill under the pointer with no bar beside them.

use design::{Blend, Palette, Role, Scheme, Surface};
use i_slint_backend_testing::AccessibleRole;
use screens::WindowMessage;
use slint::LogicalPosition;
use slint::platform::Key;
use ui::headless::{self, Drawn, Part};
use words::Phrase;

use crate::call::count_near;
use crate::common::{Found, control, focus_on, hover, key, said, settle, shown, typed};
use crate::components::{drawn_in, pointer_states, row_of};
use crate::fixtures::{WORDS, listed, voices};

/// The short bars the rail shows beside its servers, by their top.
fn bars(drawn: &Drawn) -> Vec<f32> {
    headless::laid(drawn.shown.component())
        .into_iter()
        .filter(|(element, _)| element.id().is_some_and(|id| id == "RailTile::bar"))
        .filter(|(element, _)| element.size().height > 0.0)
        .map(|(element, _)| element.absolute_position().y)
        .collect()
}

/// Whether one of the bars stands beside `tile`.
fn barred(drawn: &Drawn, tile: &Found) -> bool {
    bars(drawn).iter().any(|top| *top >= tile.at.y && *top < tile.at.y + tile.size.height)
}

/// A point of the window away from the rail and its tiles.
const AWAY: LogicalPosition = LogicalPosition::new(700.0, 400.0);

#[test]
fn a_server_shows_the_short_bar_under_the_pointer_and_while_the_keyboard_is_on_it_and_space_opens_it() {
    let mut drawn = shown(listed(voices()));
    let books = drawn.window.places()[1].id();
    let tile = control(&drawn, AccessibleRole::ListItem, "Book club");
    assert!(!barred(&drawn, &tile), "no bar on a server not open: {:?}", bars(&drawn));
    hover(&drawn, tile.centre);
    settle(&mut drawn);
    assert!(barred(&drawn, &tile), "the short bar under the pointer");
    hover(&drawn, AWAY);
    settle(&mut drawn);
    assert!(!barred(&drawn, &tile), "and none once it leaves");
    for _ in 0..12 {
        if focus_on(&drawn, AccessibleRole::ListItem, "Book club") {
            break;
        }
        key(&drawn, Key::Tab);
    }
    assert!(focus_on(&drawn, AccessibleRole::ListItem, "Book club"), "Tab reaches it");
    settle(&mut drawn);
    assert!(barred(&drawn, &tile), "the keyboard on it shows the bar the pointer does");
    drop(said(&drawn));
    typed(&drawn, " ");
    let sent = said(&drawn);
    assert!(matches!(&sent[..], [WindowMessage::Rail(id)] if *id == books), "Space opens it: {sent:?}");
}

#[test]
fn the_add_tile_and_the_gear_fill_under_the_pointer_with_no_bar_beside_them_and_the_add_tile_adds_a_server() {
    let hovered = {
        let palette = Palette::new(Scheme::Dark);
        palette
            .color(Role::Surface(Surface::Hover))
            .over(palette.color(Role::Surface(Surface::Chrome)).rgb, Blend::Gamma)
    };
    for name in [Phrase::AddTitle, Phrase::SettingsLabel] {
        let label = WORDS.phrase(name).to_string();
        let mut drawn = shown(listed(voices()));
        let face = control(&drawn, AccessibleRole::Button, &label);
        // Inside the face, clear of its glyph and of the add tile's dashed edge.
        let inside = Found {
            element: face.element.clone(),
            centre: face.centre,
            at: LogicalPosition::new(face.at.x + 3.0, face.centre.y - 3.0),
            size: slint::LogicalSize::new(6.0, 6.0),
        };
        let filled = |drawn: &Drawn| count_near(&drawn.draw(), &inside, hovered, 2);
        let before = bars(&drawn).len();
        assert_eq!(filled(&drawn), 0, "{label}: quiet at rest");
        hover(&drawn, face.centre);
        settle(&mut drawn);
        assert!(filled(&drawn) > 30, "{label}: filled under the pointer");
        assert_eq!(bars(&drawn).len(), before, "{label}: no bar beside it");
    }
    let drawn = shown(listed(voices()));
    let add = control(&drawn, AccessibleRole::Button, &WORDS.phrase(Phrase::AddTitle));
    crate::common::click(&drawn, add.centre);
    let sent = said(&drawn);
    assert!(matches!(&sent[..], [WindowMessage::Add]), "{sent:?}");
}

/// Every server's tile the rail shows, cut with the rail around it.
fn tiles(drawn: &Drawn) -> Vec<ui::refs::Frame> {
    crate::common::every(drawn, AccessibleRole::ListItem)
        .iter()
        .filter(|found| headless::is_a(&found.element, "RailTile"))
        .map(|found| crate::common::cropped(drawn, found, 12.0))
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
fn the_add_tile_and_the_gear_are_the_references() {
    let (add, gear) = (WORDS.phrase(Phrase::AddTitle), WORDS.phrase(Phrase::SettingsLabel));
    for (name, label) in [("rail-add", add), ("rail-gear-idle", gear)] {
        for scheme in design::Scheme::ALL {
            let drawn = drawn_in(listed(voices()), scheme);
            drawn.matches_part(
                &Part::control(AccessibleRole::Button, &label),
                &format!("{name}-{scheme:?}").to_lowercase(),
            );
        }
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
