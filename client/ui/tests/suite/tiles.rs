//! A call's tiles: a name too long for its tile ends in an ellipsis inside it, and no tile changes size for it.

use i_slint_backend_testing::AccessibleRole;
use ui::headless::{self, Drawn};

use crate::common::{Found, shown, stage};
use crate::fixtures::call;

/// Every tile of the call's stage, left to right and top to bottom.
fn tiles(drawn: &Drawn) -> Vec<Found> {
    let area = stage(drawn);
    let mut found: Vec<Found> = crate::common::every(drawn, AccessibleRole::Groupbox)
        .into_iter()
        .filter(|found| {
            found.at.x >= area.at.x
                && found.at.y >= area.at.y
                && found.at.x + found.size.width <= area.at.x + area.size.width + 0.5
                && found.size.height > 100.0
        })
        .collect();
    found.sort_by(|one, other| one.at.y.total_cmp(&other.at.y).then(one.at.x.total_cmp(&other.at.x)));
    found
}

#[test]
fn a_long_name_keeps_its_tile_the_size_of_the_others_and_ends_inside_it() {
    let long = "Bartholomew Maximilian Montgomery-Fitzgerald of the Far Northern Reaches";
    let short = shown(call(&["Ada", "Bo", "Cy"]));
    let drawn = shown(call(&["Ada", "Bo", long]));
    let sizes = |drawn: &Drawn| tiles(drawn).iter().map(|tile| (tile.size.width, tile.size.height)).collect::<Vec<_>>();
    assert_eq!(sizes(&drawn).len(), 3, "a tile each");
    assert_eq!(sizes(&drawn), sizes(&short), "the long name changes no tile's size");
    let tile = tiles(&drawn)
        .into_iter()
        .find(|tile| tile.element.accessible_label().is_some_and(|said| said.starts_with(long)))
        .expect("the long name's tile");
    let name = headless::laid(drawn.shown.component())
        .into_iter()
        .map(|(element, _)| element)
        .filter(|element| {
            headless::is_a(element, "Text") && element.accessible_label().is_some_and(|said| said == long)
        })
        .find(|element| {
            let (at, size) = (element.absolute_position(), element.size());
            at.y >= tile.at.y && at.y + size.height <= tile.at.y + tile.size.height && at.x + size.width > tile.at.x
        })
        .expect("the name over the tile, not the seat's in the pane");
    let (at, size) = (name.absolute_position(), name.size());
    assert!(
        at.x >= tile.at.x && at.x + size.width <= tile.at.x + tile.size.width + 0.5,
        "the name ends inside its tile: {at:?} {size:?} in {:?} {:?}",
        tile.at,
        tile.size
    );
}

/// The window the grids are drawn in.
const GRID_WINDOW: slint::PhysicalSize = slint::PhysicalSize::new(960, 600);

/// `window` drawn in `scheme` at `size`, and its call's stage cut out.
fn stage_of(window: screens::Window, scheme: design::Scheme, size: slint::PhysicalSize) -> ui::refs::Frame {
    let drawn = crate::common::drawn_in(window, scheme, size);
    crate::common::cropped(&drawn, &crate::common::part(&drawn, "CallStage"), 0.0)
}

/// `name` in `scheme` is the reference `frames` make side by side.
fn strip(name: &str, scheme: design::Scheme, frames: &[ui::refs::Frame]) {
    ui::refs::assert(&crate::common::named_in(name, scheme), &crate::common::side_by_side(frames));
}

fn room(window: &mut screens::Window, event: screens::RoomEvent) {
    let id = crate::fixtures::first(window);
    crate::fixtures::tell(window, id, screens::PlaceMessage::Call(screens::CallMessage::Room(event)));
}

fn taking(user: &str, take: screens::Take) -> screens::RoomEvent {
    screens::RoomEvent::Taking { user_id: screens::harness::member(user), track: screens::Track::Microphone, take }
}

/// A call with a tile in each state a person's tile shows: heard, muted, deafened, both, sharing, their voice still
/// coming, refused, and this account's own.
fn every_state() -> screens::Window {
    let mut window = call(&["Grace", "Ada", "Bo", "Cy", "Di", "Eve", "Fay", "Gus"]);
    let state = |user: &str, mic_muted, deafened| screens::RoomEvent::State {
        user_id: screens::harness::member(user),
        state: choices::State { mic_muted, deafened },
    };
    room(&mut window, state("bo", true, false));
    room(&mut window, state("cy", false, true));
    room(&mut window, state("gus", true, true));
    for user in ["di", "gus"] {
        room(
            &mut window,
            screens::RoomEvent::Started { user_id: screens::harness::member(user), track: screens::Track::ScreenVideo },
        );
    }
    room(&mut window, taking("eve", screens::Take::Asked));
    let heard = screens::RoomEvent::Levels(vec![(screens::harness::member("grace"), 90)]);
    let id = crate::fixtures::first(&window);
    let later =
        screens::Moment { now: std::time::Instant::now() + design::CONNECTING_AFTER * 2, ..crate::common::now() };
    window
        .update(screens::WindowMessage::At(id, screens::PlaceMessage::Call(screens::CallMessage::Room(heard))), later);
    room(&mut window, taking("fay", screens::Take::Refused));
    window
}

/// The others' voices on their way again after the receiving connection broke.
fn mending() -> screens::Window {
    let mut window = call(&["Grace", "Ada", "Bo"]);
    for user in ["grace", "bo"] {
        room(&mut window, taking(user, screens::Take::Taken));
    }
    room(&mut window, screens::RoomEvent::Lanes { send: screens::Lane::Up, receive: screens::Lane::Mending });
    window
}

#[test]
fn every_tile_state_is_the_reference_in_both_schemes() {
    for scheme in design::Scheme::ALL {
        // The whole stage apart from the two smaller ones, so no frame is padded to another's height.
        strip("tile", scheme, &[stage_of(every_state(), scheme, crate::common::SIZE)]);
        let frames = [stage_of(call(&["Ada"]), scheme, GRID_WINDOW), stage_of(mending(), scheme, GRID_WINDOW)];
        strip("tile-grid", scheme, &frames);
    }
}

/// A call of `count` with this account in it, the second heard and the third muted.
fn crowd(count: usize) -> screens::Window {
    let names: Vec<String> =
        std::iter::once("Ada".to_string()).chain((1..count).map(|n| format!("Guest {n}"))).collect();
    let names: Vec<&str> = names.iter().map(String::as_str).collect();
    let mut window = call(&names);
    if count > 1 {
        room(&mut window, screens::RoomEvent::Levels(vec![(screens::harness::member("guest 1"), 90)]));
    }
    if count > 2 {
        let muted = choices::State { mic_muted: true, deafened: false };
        room(&mut window, screens::RoomEvent::State { user_id: screens::harness::member("guest 2"), state: muted });
    }
    window
}

#[test]
fn the_grid_for_each_count_is_the_reference_and_a_crowd_scrolls_instead_of_shrinking() {
    for scheme in design::Scheme::ALL {
        let frames: Vec<_> =
            [1, 2, 4, 7].into_iter().map(|count| stage_of(crowd(count), scheme, GRID_WINDOW)).collect();
        strip("grid", scheme, &frames);
        let crowded = crate::common::drawn_in(crowd(40), scheme, GRID_WINDOW);
        crowded
            .matches_part(&ui::headless::Part::component("CallStage"), &crate::common::named_in("grid-crowd", scheme));
    }
}

#[test]
fn the_card_about_a_watched_screen_in_each_state_is_the_reference_and_a_software_path_is_flagged() {
    let about = |card: screens::ShareCard| {
        let clock = screens::harness::Clock(std::time::Instant::now());
        let (mut window, place) = screens::harness::watching_bo(&clock);
        let call = |message| screens::PlaceMessage::Call(message);
        screens::harness::tell(
            &mut window,
            &clock,
            place,
            call(screens::CallMessage::Watched(screens::Watched::Card(card))),
        );
        screens::harness::tell(
            &mut window,
            &clock,
            place,
            call(screens::CallMessage::ToggleInfo(screens::harness::member("bo"))),
        );
        window
    };
    let bo = screens::harness::picture_of;
    let software = || screens::ShareCard { decoder: screens::Route::Software, ..bo("bo") };
    for scheme in design::Scheme::ALL {
        let frames: Vec<_> = [
            bo("bo"),
            software(),
            screens::ShareCard { state: screens::ShareState::Reconnecting, ..bo("bo") },
            screens::ShareCard { frame_rate: None, ..software() },
        ]
        .into_iter()
        .map(|card| {
            let drawn = crate::common::drawn_in(about(card), scheme, slint::PhysicalSize::new(1280, 1000));
            crate::common::cropped(&drawn, &crate::common::part(&drawn, "InfoPanel"), 12.0)
        })
        .collect();
        strip("share-card", scheme, &frames);
    }
}
