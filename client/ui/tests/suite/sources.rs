//! Our own picker of what to share, where the system has none: a tab each of Screens and Applications, a card each
//! with a press that selects it, Share only once one is selected, and cards one or two across in any window.

use std::time::{Duration, Instant};

use i_slint_backend_testing::AccessibleRole;
use screens::harness::{self, Clock, sharer_in_call};
use screens::{
    CallMessage, Chooser, Painting, PlaceMessage, Source, SourceKey, SourceKind, SourcesTab, Window, WindowMessage,
};
use slint::{LogicalPosition, PhysicalSize};
use ui::headless::{self, Drawn};
use words::{Phrase, Sentence};

use crate::common::{Found, click, now, said, settle, shown};
use crate::fixtures::WORDS;

fn screen(n: usize) -> Source {
    Source {
        key: SourceKey(format!("m{n}")),
        kind: SourceKind::Screen,
        title: None,
        size: Some((1920, 1080)),
        icon: None,
        still: Some(Painting(n as u64)),
    }
}

fn app(n: usize, title: &str) -> Source {
    Source {
        key: SourceKey(format!("w{n}")),
        kind: SourceKind::Application,
        title: Some(title.into()),
        size: None,
        icon: Some(Painting(100 + n as u64)),
        still: Some(Painting(200 + n as u64)),
    }
}

fn listed() -> Vec<Source> {
    vec![
        screen(1),
        screen(2),
        app(1, "Plant swap wiki – Browser"),
        app(2, "Recipes for Saturday – Notes, with a title long enough to be cut"),
        app(3, "poster.png – Photo editor"),
        app(4, "Terminal"),
        app(5, "Main menu – Game"),
    ]
}

/// A sharer in a call with our own picker open on `sources`, `selected` selected where one is.
fn picking(sources: Vec<Source>, tab: SourcesTab, selected: Option<&str>) -> Window {
    let clock = Clock(Instant::now());
    let (mut window, place) = sharer_in_call(&clock);
    window.update(WindowMessage::Chooser(Chooser::Own), clock.at());
    let mut tell = |message| harness::tell(&mut window, &clock, place, PlaceMessage::Call(message));
    tell(CallMessage::ToggleShare);
    tell(CallMessage::ChooseScreen);
    tell(CallMessage::Sources(sources));
    tell(CallMessage::SourcesTab(tab));
    if let Some(key) = selected {
        tell(CallMessage::SelectSource(SourceKey(key.into())));
    }
    window
}

fn screen_named(n: usize) -> String {
    WORDS.say(&Sentence::ScreenNumbered(n))
}

/// Every element of the open popups, the picker's dialog: where each shows in the window.
fn in_popup(drawn: &Drawn) -> Vec<Found> {
    headless::laid(drawn.shown.component())
        .into_iter()
        .filter_map(|(element, corner)| {
            let (x, y) = corner?;
            let (place, size) = (element.absolute_position(), element.size());
            let at = LogicalPosition::new(x + place.x, y + place.y);
            let centre = LogicalPosition::new(at.x + size.width / 2.0, at.y + size.height / 2.0);
            (size.width > 0.0 && size.height > 0.0).then_some(Found { element, centre, at, size })
        })
        .collect()
}

/// The one control of `role` named `label` in the picker: the call behind it has its own Share.
fn in_picker(drawn: &Drawn, role: AccessibleRole, label: &str) -> Found {
    let mut found: Vec<Found> = in_popup(drawn)
        .into_iter()
        .filter(|found| {
            found.element.accessible_role() == Some(role)
                && found.element.accessible_label().is_some_and(|own| own == label)
        })
        .collect();
    assert_eq!(found.len(), 1, "one {role:?} named {label:?} in the picker");
    found.remove(0)
}

/// The picker's cards it shows, in its order: its radio buttons that are not its tabs.
fn cards(drawn: &Drawn) -> Vec<Found> {
    let tabs = [WORDS.phrase(Phrase::PickScreens), WORDS.phrase(Phrase::PickApplications)];
    in_popup(drawn)
        .into_iter()
        .filter(|found| found.element.accessible_role() == Some(AccessibleRole::RadioButton))
        .filter(|found| !tabs.iter().any(|tab| found.element.accessible_label().is_some_and(|label| label == **tab)))
        .collect()
}

fn names(cards: &[Found]) -> Vec<String> {
    cards.iter().map(|card| card.element.accessible_label().unwrap_or_default().to_string()).collect()
}

fn call_messages(drawn: &Drawn) -> Vec<CallMessage> {
    said(drawn)
        .into_iter()
        .filter_map(|message| match message {
            WindowMessage::At(_, PlaceMessage::Call(message)) => Some(message),
            _ => None,
        })
        .collect()
}

#[test]
fn every_screen_is_a_card_however_many_there_are_and_the_grid_scrolls_to_them() {
    let mut drawn = shown(picking((1..=6).map(screen).collect(), SourcesTab::Screens, None));
    let first = names(&cards(&drawn));
    let all_six: Vec<String> = (1..=6).map(screen_named).collect();
    assert!(!first.is_empty() && all_six.starts_with(&first), "{first:?}");
    assert!(first.len() < 6, "three rows of screens are taller than the grid's room: {first:?}");
    let grid = cards(&drawn)[0].centre;
    for _ in 0..10 {
        ui::headless::wheeled(drawn.shown.component(), grid, -120.0);
    }
    for _ in 0..40 {
        ui::headless::wait(Duration::from_millis(10));
        drop(drawn.draw());
    }
    settle(&mut drawn);
    let last = names(&cards(&drawn));
    assert_eq!(last.last(), all_six.last(), "the grid scrolls to the last screen: {last:?}");
}

#[test]
fn a_press_selects_a_card_and_share_sends_only_once_one_is() {
    let share = WORDS.phrase(Phrase::ShareThis);
    let drawn = shown(picking(listed(), SourcesTab::Screens, None));
    assert_eq!(names(&cards(&drawn)), [screen_named(1), screen_named(2)]);
    assert!(cards(&drawn).iter().all(|card| card.element.accessible_checked() == Some(false)), "none selected");
    let second = cards(&drawn)[1].centre;
    click(&drawn, second);
    let selected = call_messages(&drawn);
    assert!(
        matches!(&selected[..], [CallMessage::SelectSource(key)] if *key == SourceKey("m2".into())),
        "{selected:?}"
    );
    click(&drawn, in_picker(&drawn, AccessibleRole::Button, &share).centre);
    assert!(call_messages(&drawn).is_empty(), "nothing selected: Share sends nothing");
    click(&drawn, in_picker(&drawn, AccessibleRole::RadioButton, &WORDS.phrase(Phrase::PickApplications)).centre);
    let tab = call_messages(&drawn);
    assert!(matches!(&tab[..], [CallMessage::SourcesTab(SourcesTab::Applications)]), "{tab:?}");
    click(&drawn, in_picker(&drawn, AccessibleRole::Button, &WORDS.phrase(Phrase::Cancel)).centre);
    let cancelled = call_messages(&drawn);
    assert!(matches!(&cancelled[..], [CallMessage::CloseOver]), "{cancelled:?}");

    let mut drawn = shown(picking(listed(), SourcesTab::Screens, Some("m1")));
    let chosen = cards(&drawn);
    assert_eq!(chosen[0].element.accessible_checked(), Some(true), "{}", screen_named(1));
    assert_eq!(chosen[1].element.accessible_checked(), Some(false));
    click(&drawn, in_picker(&drawn, AccessibleRole::Button, &share).centre);
    let shared = call_messages(&drawn);
    assert!(matches!(&shared[..], [CallMessage::ShareSource]), "{shared:?}");
    settle(&mut drawn);
}

/// The picker in a window `size` big: two cards across while each keeps its least, else one, and nothing of it past
/// the window's sides.
#[test]
fn the_picker_fits_a_small_window_with_its_cards_one_or_two_across() {
    let least = PhysicalSize::new(design::NARROWEST.0 as u32, design::NARROWEST.1 as u32);
    for (size, across) in [(least, 1), (PhysicalSize::new(480, 360), 2), (crate::common::SIZE, 2)] {
        let window = picking(listed(), SourcesTab::Applications, Some("w2"));
        let mut drawn = Drawn::new(window, design::Scheme::Dark, size);
        drawn.settle(now);
        for found in in_popup(&drawn) {
            assert!(
                found.at.x >= -0.5 && found.at.x + found.size.width <= size.width as f32 + 0.5,
                "{size:?}: {:?} at {:?} {:?} is past the window's side",
                found.element.accessible_label(),
                found.at,
                found.size,
            );
        }
        let shown = cards(&drawn);
        assert!(!shown.is_empty(), "{size:?}: a card shows");
        let first_row = shown.iter().filter(|card| (card.at.y - shown[0].at.y).abs() < 1.0).count();
        assert_eq!(first_row, across, "{size:?}: cards across");
    }
}

/// The canvas's screens: a wide one and one stood on its side.
fn canvas_listed() -> Vec<Source> {
    let mut listed = listed();
    listed[0].size = Some((3840, 2160));
    listed[1].size = Some((1080, 1920));
    listed
}

/// The host's pictures painted flat: an icon in one colour, a still in another, so where each sits is seen.
fn painted(drawn: &Drawn) {
    for each in drawn.shown.painted() {
        let [r, g, b] = match each {
            ui::Painted::Still(Painting(id), _) if (100..200).contains(&id) => [0xFF, 0x8A, 0x5B],
            _ => [0x3A, 0x3F, 0x4A],
        };
        let pixels = [r, g, b, 0xFF].repeat(64);
        let picture = slint::SharedPixelBuffer::<slint::Rgba8Pixel>::clone_from_slice(&pixels, 8, 8);
        drawn.shown.picture(&each, slint::Image::from_rgba8(picture));
    }
}

/// The picker in each tab and with a card selected, then in the least window, is its reference.
#[test]
fn the_picker_in_each_tab_with_a_card_selected_and_in_the_least_window_is_the_reference() {
    let canvas = PhysicalSize::new(1280, 768);
    let least = PhysicalSize::new(design::NARROWEST.0 as u32, design::NARROWEST.1 as u32);
    for (name, tab, selected, size) in [
        ("screens", SourcesTab::Screens, None, canvas),
        ("apps", SourcesTab::Applications, None, canvas),
        ("chosen", SourcesTab::Applications, Some("w2"), canvas),
        ("least", SourcesTab::Applications, Some("w2"), least),
    ] {
        let mut drawn = Drawn::new(picking(canvas_listed(), tab, selected), design::Scheme::Dark, size);
        drawn.settle(now);
        painted(&drawn);
        let panel = ui::headless::Part::component("DialogPanel").layered();
        if name == "least" {
            drawn.matches_part(&panel, "picker-least-dark");
        } else {
            crate::common::part_both(&mut drawn, &panel, &format!("picker-{name}"));
        }
    }
}
