//! What a call is made of beside its tiles: the controls and their arrows, the seats under a channel, the card of a
//! call that is over, the device menu and the connection's bars, graph and popover.

use std::time::Duration;

use design::{Palette, Role, Scheme, StatusRole};
use i_slint_backend_testing::AccessibleRole;
use proto::chatkord_v1::CloseReason;
use screens::harness::{self, ADA};
use screens::{
    CallMessage, End, Health, KEPT_LOOKS, LobbyMessage, MeasuredOn, Occupant, PersonFrom, PlaceMessage, Quality,
    RolePlace, RoomEvent, RoundTrip, WindowMessage,
};
use slint::platform::{Key, PointerEventButton, WindowEvent};
use slint::{ComponentHandle, LogicalPosition};
use ui::headless::{self, Drawn};
use words::Phrase;

use crate::common::{SIZE, all, click, control, control_in, key, pane, said, shown, shows, stage, typed};
use crate::fixtures::{WORDS, call, first, listed, sound, tell, voices};

fn place_message(said: &WindowMessage) -> Option<&CallMessage> {
    match said {
        WindowMessage::At(_, PlaceMessage::Call(message)) => Some(message),
        _ => None,
    }
}

fn joining() -> screens::Window {
    let mut window = listed(voices());
    let id = first(&window);
    tell(&mut window, id, PlaceMessage::Lobby(LobbyMessage::Join(harness::channel_id("a"))));
    window
}

fn in_booth(names: &[&str]) -> screens::Window {
    let mut window = call(names);
    let id = first(&window);
    tell(&mut window, id, PlaceMessage::Call(CallMessage::Sound(sound())));
    window
}

/// Tab and then `press`, `stops` times, and everything the window said on the way.
fn sweep(drawn: &Drawn, stops: usize, press: impl Fn(&Drawn)) -> Vec<WindowMessage> {
    let mut heard = Vec::new();
    for _ in 0..stops {
        key(drawn, Key::Tab);
        press(drawn);
        heard.extend(said(drawn));
    }
    heard
}

fn spaced(drawn: &Drawn) {
    typed(drawn, " ");
}

fn entered(drawn: &Drawn) {
    key(drawn, Key::Return);
}

fn right_click(drawn: &Drawn, at: LogicalPosition) {
    let window = drawn.shown.component().window();
    let button = PointerEventButton::Right;
    window.dispatch_event(WindowEvent::PointerMoved { position: at });
    window.dispatch_event(WindowEvent::PointerPressed { position: at, button });
    window.dispatch_event(WindowEvent::PointerReleased { position: at, button });
}

fn healthy(quality: Option<Quality>, millis: Option<u64>) -> Health {
    let trip = |millis| RoundTrip { took: Duration::from_millis(millis), on: MeasuredOn::Route };
    Health { round_trip: millis.map(trip), quality, ..Health::default() }
}

fn with_health(health: Health) -> screens::Window {
    let mut window = in_booth(&["Ada", "Bo"]);
    let id = first(&window);
    tell(&mut window, id, PlaceMessage::Call(CallMessage::Health(health)));
    window
}

fn palette() -> Palette {
    Palette::new(Scheme::Dark)
}

/// How many pixels of a box of `drawn` are within `tolerance` of `colour` on each channel.
pub(crate) fn count_near(
    pixels: &[slint::Rgb8Pixel],
    found: &crate::common::Found,
    colour: design::Rgb,
    tolerance: u8,
) -> usize {
    let width = SIZE.width as usize;
    let (x0, y0) = (found.at.x.max(0.0) as usize, found.at.y.max(0.0) as usize);
    let (x1, y1) = (x0 + found.size.width as usize, y0 + found.size.height as usize);
    let mut count = 0;
    for y in y0..y1.min(SIZE.height as usize) {
        for x in x0..x1.min(width) {
            let pixel = pixels[y * width + x];
            if pixel.r.abs_diff(colour.r) <= tolerance
                && pixel.g.abs_diff(colour.g) <= tolerance
                && pixel.b.abs_diff(colour.b) <= tolerance
            {
                count += 1;
            }
        }
    }
    count
}

/// A call being joined by an account granted every word in its channel, whose card offers the camera.
fn joining_granted() -> screens::Window {
    let clock = harness::Clock(std::time::Instant::now());
    let (mut window, owls) = harness::holding(&clock, proto::rules::Grant::ALL.into_iter().collect());
    tell(&mut window, owls, PlaceMessage::Lobby(LobbyMessage::Join(harness::channel_id("lounge"))));
    window
}

#[test]
fn the_cards_media_buttons_wait_dim_until_the_call_is_joined_and_say_so() {
    let waiting = WORDS.phrase(Phrase::WaitingForConnection);
    let dimmed = shown(joining_granted());
    let buttons = all(&dimmed, AccessibleRole::Button, &waiting);
    assert!(!buttons.is_empty(), "offered while the call joins: {:?}", crate::common::labels(&dimmed));
    for found in &buttons {
        assert_eq!(found.element.accessible_enabled(), Some(false), "no press before the call has joined");
    }
    let joined = shown(in_booth(&["Ada", "Bo"]));
    assert!(all(&joined, AccessibleRole::Button, &waiting).is_empty(), "no waiting once joined");
}

#[test]
fn a_call_control_is_pressed_by_the_keyboard_and_a_dimmed_one_takes_no_press() {
    let drawn = shown(call(&["Ada", "Bo"]));
    let mute = WORDS.phrase(Phrase::MuteMic);
    let found = control_in(&drawn, &stage(&drawn), AccessibleRole::Button, &mute);
    assert_eq!(found.element.accessible_enabled(), Some(true));
    let heard = sweep(&drawn, 80, spaced);
    assert!(heard.iter().any(|message| matches!(place_message(message), Some(CallMessage::ToggleMute))), "{heard:?}");

    let dimmed = shown(joining());
    let found = control_in(&dimmed, &stage(&dimmed), AccessibleRole::Button, &mute);
    assert_eq!(found.element.accessible_enabled(), Some(false), "no press before the call has joined");
    found.element.invoke_accessible_default_action();
    click(&dimmed, found.centre);
    let heard = sweep(&dimmed, 80, spaced);
    assert!(!heard.iter().any(|message| matches!(place_message(message), Some(CallMessage::ToggleMute))), "{heard:?}");
}

#[test]
fn a_person_listed_under_a_channel_is_the_reference_and_says_where_they_are() {
    let mut window = listed(voices());
    let id = first(&window);
    let me = harness::member(ADA);
    let here = Occupant {
        user_id: me,
        colour: None,
        name: "Ada".into(),
        state: choices::State::default(),
        sharing: false,
        camera: false,
        held: choices::Held::default(),
        listener: false,
        place: RolePlace::BOTTOM,
    };
    let people = vec![here];
    let channel_id = harness::channel_id("a");
    tell(&mut window, id, PlaceMessage::Lobby(LobbyMessage::Occupancy { channel_id, people }));
    let drawn = shown(window);
    let other = format!(", {}", WORDS.phrase(Phrase::OtherDevice));
    let seats: Vec<String> = crate::common::labels(&drawn)
        .into_iter()
        .filter(|shown| shown.starts_with("ListItem ") && shown.ends_with(&other))
        .collect();
    assert_eq!(seats.len(), 1, "{:#?}", crate::common::labels(&drawn));
}

#[test]
fn only_a_seat_with_something_to_do_is_a_control() {
    let drawn = shown(call(&["Ada", "Bo"]));
    let place = drawn.window.open().expect("a server open");
    let bo = place.seats(&crate::fixtures::channel("a", "Booth")).into_iter().find(|tile| tile.name == "Bo");
    let label = bo.expect("Bo's seat").said(drawn.window.words());
    let seat = control_in(&drawn, &pane(&drawn), AccessibleRole::ListItem, &label);
    assert_eq!(seat.element.accessible_enabled(), Some(true), "a seat with a popover to open takes a press");
}

#[test]
fn a_seat_opens_its_persons_popover_on_a_right_click_and_by_the_keyboard() {
    let drawn = shown(call(&["Ada", "Bo"]));
    let place = drawn.window.open().expect("a server open");
    let bo = place.seats(&crate::fixtures::channel("a", "Booth")).into_iter().find(|tile| tile.name == "Bo");
    let label = bo.expect("Bo's seat").said(drawn.window.words());
    let seat = control_in(&drawn, &pane(&drawn), AccessibleRole::ListItem, &label);
    let opens = |heard: &[WindowMessage]| {
        heard.iter().any(|message| matches!(message, WindowMessage::Person(_, who, PersonFrom::Seat) if *who == harness::member("bo")))
    };
    right_click(&drawn, seat.centre);
    assert!(opens(&said(&drawn)), "a right click opens their popover");
    let heard = sweep(&drawn, 80, entered);
    assert!(opens(&heard), "Tab reaches it and Enter opens it: {heard:?}");
}

#[test]
fn the_card_of_a_call_that_is_over_is_the_reference_and_a_move_or_a_removal_offers_the_way_back() {
    let over = |end: PlaceMessage| {
        let mut window = call(&["Ada", "Bo"]);
        let id = first(&window);
        tell(&mut window, id, end);
        shown(window)
    };
    let closed = |reason| PlaceMessage::Call(CallMessage::Room(RoomEvent::Ended(End::Closed(Some(reason)))));
    for (name, ended, again) in [
        ("moved", harness::moved(), true),
        ("taken out", closed(CloseReason::TakenOut), true),
        ("deleted", closed(CloseReason::ChannelDeleted), false),
    ] {
        let drawn = over(ended);
        let place = drawn.window.open().expect("a server open");
        let card = place.call().and_then(|call| call.end_card(place.grants())).expect("the card of a call that ended");
        let back = control(&drawn, AccessibleRole::Button, &WORDS.phrase(Phrase::BackToChannels));
        assert!(
            shows(&drawn, AccessibleRole::Text, &WORDS.say(&card.title)),
            "{name}: {:#?}",
            crate::common::labels(&drawn)
        );
        match card.way_back {
            Some(way) => {
                assert!(again, "{name}");
                let way = control(&drawn, AccessibleRole::Button, &WORDS.phrase(way.phrase()));
                assert!(way.at.x < back.at.x || way.at.y < back.at.y, "{name}: the way back comes first");
                click(&drawn, way.centre);
                let heard = said(&drawn);
                let joined = |message: &WindowMessage| {
                    matches!(message, WindowMessage::At(_, PlaceMessage::Lobby(LobbyMessage::Join(_))))
                };
                assert!(heard.iter().any(joined), "{name}: {heard:?}");
            }
            None => assert!(!again, "{name}: no seat to take back"),
        }
        click(&drawn, back.centre);
        let heard = said(&drawn);
        assert!(
            heard.iter().any(|message| matches!(place_message(message), Some(CallMessage::Leave))),
            "{name}: {heard:?}"
        );
    }
}

#[test]
fn the_arrow_beside_a_control_is_its_own_target_named_for_what_it_opens_and_dimmed_with_the_control() {
    let drawn = shown(call(&["Ada", "Bo"]));
    let arrow = control(&drawn, AccessibleRole::Button, &WORDS.phrase(Phrase::DeviceMenu));
    let mute = control_in(&drawn, &stage(&drawn), AccessibleRole::Button, &WORDS.phrase(Phrase::MuteMic));
    assert_ne!(arrow.centre.x, mute.centre.x, "two targets");
    assert_eq!(arrow.element.accessible_expanded(), Some(false));
    let heard = sweep(&drawn, 80, spaced);
    assert!(heard.iter().any(|message| matches!(place_message(message), Some(CallMessage::Devices))), "{heard:?}");
    click(&drawn, arrow.centre);
    assert!(said(&drawn).iter().any(|message| matches!(place_message(message), Some(CallMessage::Devices))));

    let dimmed = shown(joining());
    for name in [WORDS.phrase(Phrase::MuteMic), WORDS.phrase(Phrase::DeviceMenu)] {
        let part = control_in(&dimmed, &stage(&dimmed), AccessibleRole::Button, &name);
        assert_eq!(part.element.accessible_enabled(), Some(false), "{name} waits for the call to join");
    }
}

#[test]
fn the_device_menu_is_a_menu_whose_rows_are_chosen_by_the_keyboard() {
    let mut window = in_booth(&["Ada", "Bo"]);
    let id = first(&window);
    tell(&mut window, id, PlaceMessage::Call(CallMessage::Devices));
    let drawn = shown(window);
    // Slint has no menu role: a menu is read as a list.
    assert!(shows(&drawn, AccessibleRole::List, &WORDS.phrase(Phrase::DeviceMenu)));
    let place = drawn.window.open().expect("a server open");
    let sound = place.call().and_then(|call| call.sound()).expect("the devices");
    let words = drawn.window.words();
    let rows: Vec<String> = [sound.microphone_options(None, words), sound.speaker_options(None, words)]
        .into_iter()
        .flatten()
        .map(|row| match row.note {
            Some(note) => format!("{} {note}", row.name),
            None => row.name,
        })
        .collect();
    assert_eq!(rows.len(), 6, "three microphones and three speakers, nothing else");
    for row in &rows {
        assert!(!all(&drawn, AccessibleRole::ListItem, row).is_empty(), "{row}: {:#?}", crate::common::labels(&drawn));
    }
    let heard = sweep(&drawn, 80, spaced);
    assert!(heard.iter().any(|message| matches!(message, WindowMessage::PickSpeaker(None))), "{heard:?}");
}

/// The call card's signal glyph in a call whose round trips were `millis`, oldest first, and the window drawn.
fn signal_after(millis: &[u64]) -> (Vec<slint::Rgb8Pixel>, crate::common::Found) {
    let mut window = in_booth(&["Ada", "Bo"]);
    let id = first(&window);
    for each in millis {
        tell(&mut window, id, PlaceMessage::Call(CallMessage::Health(healthy(Some(Quality::Good), Some(*each)))));
    }
    let drawn = shown(window);
    let glyph = crate::common::part(&drawn, "SignalGlyph");
    (drawn.draw(), glyph)
}

#[test]
fn the_cards_signal_is_lit_in_the_colour_of_how_far_the_last_round_trip_strays_and_quiet_before_one() {
    let lit = |status| palette().color(Role::Status(status, StatusRole::Fill)).rgb;
    let statuses = [design::Status::Success, design::Status::Warning, design::Status::Danger];
    let rounds: [&[u64]; 3] = [&[40], &[40, 40, 40, 140], &[40, 40, 40, 400]];
    for (at, millis) in rounds.iter().enumerate() {
        let (pixels, glyph) = signal_after(millis);
        assert!(count_near(&pixels, &glyph, lit(statuses[at]), 24) > 8, "{millis:?}: lit in {:?}", statuses[at]);
        for (other, status) in statuses.iter().enumerate().filter(|(other, _)| *other != at) {
            assert_eq!(count_near(&pixels, &glyph, lit(*status), 8), 0, "{millis:?}: none of {other}'s colour");
        }
    }
    let (pixels, glyph) = signal_after(&[]);
    let quiet = palette().color(Role::Shell(design::ShellRole::TertiaryMuted)).rgb;
    assert!(count_near(&pixels, &glyph, quiet, 24) > 8, "quiet before a round trip is measured");
    for status in statuses {
        assert_eq!(count_near(&pixels, &glyph, lit(status), 8), 0, "nothing lit before a round trip");
    }
}

#[test]
fn the_round_trip_graph_draws_its_line_where_its_samples_put_it() {
    let line = palette().color(Role::Status(Quality::Good.status(), StatusRole::Text)).rgb;
    let drawn_at = |millis: u64| {
        let mut window = in_booth(&["Ada", "Bo"]);
        let id = first(&window);
        for _ in 0..KEPT_LOOKS {
            tell(&mut window, id, PlaceMessage::Call(CallMessage::Health(healthy(Some(Quality::Good), Some(millis)))));
        }
        tell(&mut window, id, PlaceMessage::Call(CallMessage::Stats));
        let drawn = shown(window);
        let graph = headless::laid(drawn.shown.component())
            .into_iter()
            .find(|(element, _)| headless::is_a(element, "LineGraph"))
            .map(|(element, corner)| {
                let (x, y) = corner.unwrap_or_default();
                let place = element.absolute_position();
                (slint::LogicalPosition::new(x + place.x, y + place.y), element.size())
            })
            .expect("the graph");
        (drawn.draw(), graph)
    };
    let distance = |a: [u8; 3], b: [u8; 3]| a.iter().zip(b).map(|(a, b)| u32::from(a.abs_diff(b))).sum::<u32>();
    let at = |pixels: &[slint::Rgb8Pixel], x: usize, y: usize| {
        let pixel = pixels[y * SIZE.width as usize + x];
        [pixel.r, pixel.g, pixel.b]
    };
    let check = |millis: u64, on: &[usize], off: &[usize]| {
        let (pixels, (corner, _)) = drawn_at(millis);
        let (left, top) = (corner.x as usize, corner.y as usize);
        let ground = at(&pixels, left + 3, top + 20);
        let column = (left + 100..left + 160)
            .find(|x| distance(at(&pixels, *x, top + 20), ground) < 8)
            .expect("a column with no minute mark");
        let on_line = |y: usize| {
            let pixel = at(&pixels, column, top + y);
            distance(pixel, [line.r, line.g, line.b]) * 2 < distance(pixel, ground)
        };
        for y in on {
            assert!(on_line(*y), "{millis} ms: the line is at {y}");
        }
        for y in off {
            assert!(!on_line(*y), "{millis} ms: nothing at {y}");
        }
    };
    check(10, &[50], &[47, 54, 20, 57]);
    check(0, &[63], &[20, 57]);
}

#[test]
fn the_connection_popover_is_a_dialog_named_for_a_screen_reader() {
    let mut window = with_health(healthy(Some(Quality::Good), Some(40)));
    let id = first(&window);
    tell(&mut window, id, PlaceMessage::Call(CallMessage::Stats));
    let drawn = shown(window);
    assert!(
        shows(&drawn, AccessibleRole::Groupbox, &WORDS.phrase(Phrase::StatsTitle)),
        "{:#?}",
        crate::common::labels(&drawn)
    );
}

#[test]
fn the_call_status_is_one_stop_of_the_keyboard_named_by_its_words() {
    let drawn = shown(with_health(healthy(Some(Quality::Good), Some(40))));
    let bars = all(&drawn, AccessibleRole::Button, &WORDS.phrase(Phrase::InVoiceChat));
    assert_eq!(bars.len(), 1);
    let heard = sweep(&drawn, 80, entered);
    assert!(heard.iter().any(|message| matches!(place_message(message), Some(CallMessage::Stats))), "{heard:?}");
}

/// `messages` given to the model of `drawn` and the window shown again, settled.
fn given(drawn: &mut Drawn, messages: Vec<WindowMessage>) {
    for message in messages {
        drop(drawn.window.update(message, crate::common::now()));
    }
    drawn.shown.show(&drawn.window);
    crate::common::settle(drawn);
}

/// Whether the element that has the keyboard lies in `found`'s box.
fn focus_in(drawn: &Drawn, found: &crate::common::Found) -> bool {
    headless::focused(drawn.shown.component()).is_some_and(|element| {
        let at = element.absolute_position();
        at.x >= found.at.x - 0.5
            && at.y >= found.at.y - 0.5
            && at.x < found.at.x + found.size.width
            && at.y < found.at.y + found.size.height
    })
}

/// The device menu the keyboard opened from its arrow gives the keyboard back to the arrow once Escape closes it, so
/// Enter opens it again.
#[test]
fn the_device_menu_gives_the_focus_back_to_its_arrow_when_escape_closes_it() {
    let mut drawn = shown(in_booth(&["Ada", "Bo"]));
    let name = WORDS.phrase(Phrase::DeviceMenu);
    let arrow = control_in(&drawn, &stage(&drawn), AccessibleRole::Button, &name);
    for _ in 0..80 {
        if focus_in(&drawn, &arrow) {
            break;
        }
        key(&drawn, Key::Tab);
    }
    assert!(focus_in(&drawn, &arrow), "Tab reaches the arrow");
    drop(said(&drawn));
    let opens = |heard: &[WindowMessage]| {
        heard.iter().any(|message| matches!(place_message(message), Some(CallMessage::Devices)))
    };
    key(&drawn, Key::Return);
    let heard = said(&drawn);
    assert!(opens(&heard), "{heard:?}");
    given(&mut drawn, heard);
    assert!(shows(&drawn, AccessibleRole::List, &name), "open");
    key(&drawn, Key::Escape);
    let heard = said(&drawn);
    given(&mut drawn, heard);
    assert!(!shows(&drawn, AccessibleRole::List, &name), "closed");
    let arrow = control_in(&drawn, &stage(&drawn), AccessibleRole::Button, &name);
    assert!(focus_in(&drawn, &arrow), "back on the arrow");
    key(&drawn, Key::Return);
    assert!(opens(&said(&drawn)), "Enter opens it again");
}

/// Room for the call's popovers and menus to show whole.
const ROOMY: slint::PhysicalSize = slint::PhysicalSize::new(1280, 1000);

/// `window` drawn in `scheme`, `then` done to it, and the part `part` finds cut out with `margin` round it.
fn cut(
    window: screens::Window,
    scheme: Scheme,
    then: impl FnOnce(&mut Drawn),
    part: impl FnOnce(&Drawn) -> crate::common::Found,
    margin: f32,
) -> ui::refs::Frame {
    let mut drawn = crate::common::drawn_in(window, scheme, ROOMY);
    then(&mut drawn);
    crate::common::settle(&mut drawn);
    let found = part(&drawn);
    crate::common::cropped(&drawn, &found, margin)
}

/// Nothing done to the window before it is cut.
fn still(_: &mut Drawn) {}

/// `name` in `scheme` is the reference `frames` make side by side.
fn strip(name: &str, scheme: Scheme, frames: &[ui::refs::Frame]) {
    ui::refs::assert(&crate::common::named_in(name, scheme), &crate::common::side_by_side(frames));
}

fn bar(drawn: &Drawn) -> crate::common::Found {
    crate::common::part(drawn, "CallBar")
}

fn call_panel(drawn: &Drawn) -> crate::common::Found {
    crate::common::part(drawn, "CallCard")
}

/// The pointer over the control of `label` inside what `area` finds, the window settled.
fn over(area: fn(&Drawn) -> crate::common::Found, label: String) -> impl FnOnce(&mut Drawn) {
    move |drawn| {
        let found = control_in(drawn, &area(drawn), AccessibleRole::Button, &label);
        crate::common::hover(drawn, found.centre);
        crate::common::settle(drawn);
    }
}

/// Tab pressed until the keyboard is inside what `area` finds.
fn tabbed_into(area: fn(&Drawn) -> crate::common::Found) -> impl FnOnce(&mut Drawn) {
    move |drawn| {
        for _ in 0..80 {
            key(drawn, Key::Tab);
            crate::common::settle(drawn);
            if focus_in(drawn, &area(drawn)) {
                return;
            }
        }
        panic!("Tab never reached it");
    }
}

/// This account muted and deafened in its call.
fn muted(mut window: screens::Window) -> screens::Window {
    let id = first(&window);
    let state = choices::State { mic_muted: true, deafened: true };
    tell(
        &mut window,
        id,
        PlaceMessage::Call(CallMessage::Room(RoomEvent::State { user_id: harness::member(ADA), state })),
    );
    window
}

/// The microphone failed to open in this account's call.
fn mic_failed(mut window: screens::Window) -> screens::Window {
    let id = first(&window);
    let said = words::Sentence::Said("The microphone stopped answering.".into());
    tell(&mut window, id, PlaceMessage::Call(CallMessage::Notice(screens::Subject::Microphone, said)));
    window
}

/// This account sharing its screen in a call.
pub(crate) fn sharing() -> screens::Window {
    let clock = harness::Clock(std::time::Instant::now());
    let (mut window, place) = harness::sharer_in_call(&clock);
    let say = |window: &mut screens::Window, message| harness::tell(window, &clock, place, PlaceMessage::Call(message));
    say(&mut window, CallMessage::Starting);
    let started = screens::Shared::Started {
        width: 1920,
        height: 1080,
        encoder: screens::Route::Hardware { via: "VA-API".into() },
    };
    say(&mut window, CallMessage::Shared(started));
    window
}

#[test]
fn every_call_control_in_each_state_is_the_reference_in_both_schemes() {
    let mute = WORDS.phrase(Phrase::MuteMic).to_string();
    let leave = WORDS.phrase(Phrase::Disconnect).to_string();
    for scheme in Scheme::ALL {
        let frames = [
            cut(in_booth(&["Ada", "Bo"]), scheme, still, bar, 8.0),
            cut(in_booth(&["Ada", "Bo"]), scheme, over(bar, mute.clone()), bar, 8.0),
            cut(muted(in_booth(&["Ada", "Bo"])), scheme, still, bar, 8.0),
            cut(mic_failed(in_booth(&["Ada", "Bo"])), scheme, still, bar, 8.0),
            cut(sharing(), scheme, still, bar, 8.0),
            cut(joining(), scheme, still, bar, 8.0),
            cut(in_booth(&["Ada", "Bo"]), scheme, tabbed_into(bar), bar, 8.0),
        ];
        strip("call-buttons-bar", scheme, &frames);
        let graded = |quality| with_health(healthy(quality, Some(40)));
        let mut open = graded(Some(Quality::Good));
        let id = first(&open);
        tell(&mut open, id, PlaceMessage::Call(CallMessage::Stats));
        let frames = [
            cut(in_booth(&["Ada", "Bo"]), scheme, still, call_panel, 4.0),
            cut(in_booth(&["Ada", "Bo"]), scheme, over(call_panel, leave.clone()), call_panel, 4.0),
            cut(graded(Some(Quality::Good)), scheme, still, call_panel, 4.0),
            cut(graded(Some(Quality::Fair)), scheme, still, call_panel, 4.0),
            cut(graded(Some(Quality::Poor)), scheme, still, call_panel, 4.0),
            cut(open, scheme, still, call_panel, 4.0),
            cut(in_booth(&["Ada", "Bo"]), scheme, tabbed_into(call_panel), call_panel, 4.0),
        ];
        strip("call-buttons-pane", scheme, &frames);
        // Sharing adds a row, so its card stands in a reference of its own rather than padded beside shorter ones.
        strip("call-buttons-pane-sharing", scheme, &[cut(sharing(), scheme, still, call_panel, 4.0)]);
    }
}

#[test]
fn the_call_bar_is_the_reference_in_both_schemes() {
    for scheme in Scheme::ALL {
        let mut window = in_booth(&["Ada", "Bo"]);
        let id = first(&window);
        let state = choices::State { mic_muted: true, deafened: false };
        tell(
            &mut window,
            id,
            PlaceMessage::Call(CallMessage::Room(RoomEvent::State { user_id: harness::member(ADA), state })),
        );
        let mut drawn = crate::common::drawn_in(window, scheme, ROOMY);
        crate::common::settle(&mut drawn);
        drawn.matches_part(&ui::headless::Part::component("CallBar"), &crate::common::named_in("call-bar", scheme));
    }
}

#[test]
fn the_seats_under_a_channel_are_the_reference_in_both_schemes() {
    let seats = |drawn: &Drawn| crate::common::union(&crate::common::parts(drawn, "SeatRow"));
    let in_call = || {
        let mut window = call(&["Grace", "Ada", "Bo", "Cy", "Di", "Eve", "Fay", "Gus"]);
        let id = first(&window);
        let state = |user: &str, mic_muted, deafened| {
            let state = choices::State { mic_muted, deafened };
            PlaceMessage::Call(CallMessage::Room(RoomEvent::State { user_id: harness::member(user), state }))
        };
        tell(&mut window, id, state("bo", true, false));
        tell(&mut window, id, state("cy", true, true));
        let shares = RoomEvent::Started { user_id: harness::member("di"), track: screens::Track::ScreenVideo };
        tell(&mut window, id, PlaceMessage::Call(CallMessage::Room(shares)));
        let filmed = RoomEvent::Started { user_id: harness::member("di"), track: screens::Track::Camera };
        tell(&mut window, id, PlaceMessage::Call(CallMessage::Room(filmed)));
        let held =
            RoomEvent::Held { user_id: harness::member("eve"), held: choices::Held { muted: true, deafened: false } };
        tell(&mut window, id, PlaceMessage::Call(CallMessage::Room(held)));
        let deafened =
            RoomEvent::Held { user_id: harness::member("gus"), held: choices::Held { muted: false, deafened: true } };
        tell(&mut window, id, PlaceMessage::Call(CallMessage::Room(deafened)));
        let listens = RoomEvent::Listener { user_id: harness::member("fay"), listener: true };
        tell(&mut window, id, PlaceMessage::Call(CallMessage::Room(listens)));
        window
    };
    let elsewhere = || {
        let mut window = listed(voices());
        let id = first(&window);
        let here = Occupant {
            user_id: harness::member(ADA),
            colour: None,
            name: "Ada".into(),
            state: choices::State::default(),
            sharing: false,
            camera: false,
            held: choices::Held::default(),
            listener: false,
            place: RolePlace::BOTTOM,
        };
        let channel_id = harness::channel_id("a");
        tell(&mut window, id, PlaceMessage::Lobby(LobbyMessage::Occupancy { channel_id, people: vec![here] }));
        window
    };
    for scheme in Scheme::ALL {
        // One reference each, as the two lists are of different heights and a strip would pad the shorter.
        strip("seat-rows", scheme, &[cut(in_call(), scheme, still, seats, 0.0)]);
        strip("seat-rows-elsewhere", scheme, &[cut(elsewhere(), scheme, still, seats, 0.0)]);
    }
}

#[test]
fn the_card_of_a_call_that_is_over_is_the_reference_in_both_schemes() {
    let over = |end: PlaceMessage| {
        let mut window = call(&["Ada", "Bo"]);
        let id = first(&window);
        tell(&mut window, id, end);
        window
    };
    let closed = |reason| PlaceMessage::Call(CallMessage::Room(RoomEvent::Ended(End::Closed(Some(reason)))));
    // The card fills the stage: what it shows is its title down to its way back.
    let card = |drawn: &Drawn| {
        let place = drawn.window.open().expect("a server open");
        let card = place.call().and_then(|call| call.end_card(place.grants())).expect("the card of a call that ended");
        let title = control(drawn, AccessibleRole::Text, &WORDS.say(&card.title));
        let back = control(drawn, AccessibleRole::Button, &WORDS.phrase(Phrase::BackToChannels));
        crate::common::union(&[title, back])
    };
    for scheme in Scheme::ALL {
        let frames = [
            cut(over(harness::moved()), scheme, still, card, 80.0),
            cut(over(closed(CloseReason::TakenOut)), scheme, still, card, 80.0),
            cut(over(closed(CloseReason::ChannelDeleted)), scheme, still, card, 80.0),
        ];
        strip("end-card", scheme, &frames);
    }
}

#[test]
fn a_control_with_an_arrow_is_the_reference_in_both_schemes() {
    let split = |drawn: &Drawn| {
        let area = bar(drawn);
        let part = |phrase| control_in(drawn, &area, AccessibleRole::Button, &WORDS.phrase(phrase));
        crate::common::union(&[
            part(if drawn_muted(drawn) { Phrase::UnmuteMic } else { Phrase::MuteMic }),
            part(Phrase::DeviceMenu),
        ])
    };
    let mute = WORDS.phrase(Phrase::MuteMic).to_string();
    let to_arrow = |drawn: &mut Drawn| {
        let arrow = control_in(drawn, &bar(drawn), AccessibleRole::Button, &WORDS.phrase(Phrase::DeviceMenu));
        for _ in 0..80 {
            key(drawn, Key::Tab);
            crate::common::settle(drawn);
            if focus_in(drawn, &arrow) {
                return;
            }
        }
        panic!("Tab never reached the arrow");
    };
    for scheme in Scheme::ALL {
        let frames = [
            cut(in_booth(&["Ada", "Bo"]), scheme, still, split, 8.0),
            cut(in_booth(&["Ada", "Bo"]), scheme, over(bar, mute.clone()), split, 8.0),
            cut(muted(in_booth(&["Ada", "Bo"])), scheme, still, split, 8.0),
            cut(joining(), scheme, still, split, 8.0),
            cut(in_booth(&["Ada", "Bo"]), scheme, to_arrow, split, 8.0),
        ];
        strip("call-split", scheme, &frames);
    }
}

/// Whether this account's microphone is muted in `drawn`'s call.
fn drawn_muted(drawn: &Drawn) -> bool {
    shows(drawn, AccessibleRole::Button, &WORDS.phrase(Phrase::UnmuteMic))
}

#[test]
fn the_device_menu_is_the_reference_in_both_schemes() {
    // A real device's name is long: it wraps, and the word "Default" beside it is whole.
    let long = "Built-in Audio Analogue Stereo with a name as long as a driver makes one";
    let menu = |label: &str| {
        let mut window = in_booth(&["Ada", "Bo"]);
        let id = first(&window);
        let mut devices = sound();
        for list in [&mut devices.microphones, &mut devices.speakers] {
            for row in list.iter_mut().filter(|row| row.asked.is_none()) {
                row.label = label.into();
            }
        }
        tell(&mut window, id, PlaceMessage::Call(CallMessage::Sound(devices)));
        tell(&mut window, id, PlaceMessage::Call(CallMessage::Devices));
        window
    };
    let panel = |drawn: &Drawn| crate::common::part(drawn, "DevicesPanel");
    for scheme in Scheme::ALL {
        strip(
            "device-menu",
            scheme,
            &[cut(menu("Laptop"), scheme, still, panel, 8.0), cut(menu(long), scheme, still, panel, 8.0)],
        );
    }
}

#[test]
fn the_connection_popover_is_the_reference_in_both_schemes() {
    let flow = |bits_per_second, packets| screens::Flow { bits_per_second, packets };
    let look = |quality, millis, lost| Health {
        round_trip: Some(RoundTrip { took: Duration::from_millis(millis), on: MeasuredOn::Route }),
        quality: Some(quality),
        sending: flow(48_000, 12_408),
        receiving: flow(96_000, 24_117),
        lost,
        up_bytes: 12_400_000,
        down_bytes: 48_100_000,
    };
    let open = |names: &[&str], health: Health| {
        let mut window = in_booth(names);
        let id = first(&window);
        for _ in 0..KEPT_LOOKS {
            tell(&mut window, id, PlaceMessage::Call(CallMessage::Health(health)));
        }
        tell(&mut window, id, PlaceMessage::Call(CallMessage::Stats));
        window
    };
    let popover = |drawn: &Drawn| crate::common::part(drawn, "StatsPopover");
    for scheme in Scheme::ALL {
        let quiet = Health { sending: flow(0, 0), receiving: flow(0, 0), ..look(Quality::Good, 38, 0) };
        let frames = [
            cut(open(&["Ada", "Bo"], look(Quality::Good, 38, 0)), scheme, still, popover, 8.0),
            cut(open(&["Ada", "Bo"], look(Quality::Fair, 172, 9)), scheme, still, popover, 8.0),
            cut(open(&["Ada", "Bo"], look(Quality::Poor, 268, 126)), scheme, still, popover, 8.0),
            cut(open(&["Ada"], quiet), scheme, still, popover, 8.0),
            cut(open(&["Ada"], Health::default()), scheme, still, popover, 8.0),
        ];
        strip("connection-popover", scheme, &frames);
    }
}
