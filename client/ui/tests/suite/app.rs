//! The whole window: what each state shows a screen reader and what pressing it says.

use std::time::{Duration, Instant};

use design::Scheme;
use i_slint_backend_testing::{AccessibleLiveness, AccessibleRole};
use proto::chatkord_v1::CloseReason;
use proto::rules::Grants;
use screens::colour::Message as Picking;
use screens::harness::{self, ADA, ADMIN_ROLE, Clock, MEMBER_ROLE, flow, server, token};
use screens::{
    Ask, ChannelAction, DialogMessage, End, Heard, InviteMenu, InviteMessage, MemberAction, MenuFrom, Message, Moment,
    OverviewMessage, Page, Person, Pick, PlaceAsk, PlaceId, PlaceMessage, Report, RoomEvent, Server, Standing, Track,
    TransferMessage, UpdateFound, UpdateMessage, Window, WindowMessage,
};
use slint::platform::{Key, PointerEventButton, WindowEvent};
use slint::{ComponentHandle, LogicalPosition, PhysicalSize, SharedString};
use terms::{Ended, Secret};
use ui::headless::{self, Drawn, Part, shown_elements};
use words::{Phrase, Sentence};

use crate::common::{
    Found, SIZE, all, all_of, chord, click, control, drawn_in, focus_on, hover, key, labels, named_in, now, press,
    said, settle, shown, shows, texts, typed,
};
use crate::fixtures::{WORDS, call, channel, first, lanes_up, launched, listed, sound, tell, voices};

const BUTTON: AccessibleRole = AccessibleRole::Button;
const ITEM: AccessibleRole = AccessibleRole::ListItem;
const TEXT: AccessibleRole = AccessibleRole::Text;
const DIALOG: AccessibleRole = AccessibleRole::Groupbox;
const SWITCH: AccessibleRole = AccessibleRole::Switch;
const RADIO: AccessibleRole = AccessibleRole::RadioButton;
const FIELD: AccessibleRole = AccessibleRole::TextInput;
const MENU: AccessibleRole = AccessibleRole::List;

/// The least window, as `design` says it.
fn least() -> PhysicalSize {
    PhysicalSize::new(design::NARROWEST.0 as u32, design::NARROWEST.1 as u32)
}

/// The words of `phrase`.
fn word(phrase: Phrase) -> String {
    WORDS.phrase(phrase).to_string()
}

/// Whether `got` is within half a pixel of `wanted`.
fn near(got: f32, wanted: f32) -> bool {
    (got - wanted).abs() < 0.5
}

/// `message` given to the model and the window shown again.
fn go(drawn: &mut Drawn, message: WindowMessage) {
    drop(drawn.window.update(message, now()));
    drawn.shown.show(&drawn.window);
    settle(drawn);
}

/// `message` of the server `id` told to the model and the window shown again.
fn say(drawn: &mut Drawn, id: PlaceId, message: PlaceMessage) {
    tell(&mut drawn.window, id, message);
    drawn.shown.show(&drawn.window);
    settle(drawn);
}

/// Every element under `root` shown in a window of `size`, with its box in that window.
fn laid_in(component: &impl ComponentHandle, size: PhysicalSize) -> Vec<Found> {
    let room = slint::LogicalSize::new(size.width as f32, size.height as f32);
    headless::laid(component)
        .into_iter()
        .filter_map(|(element, corner)| {
            let (place, extent) = (element.absolute_position(), element.size());
            let (x, y) = corner.unwrap_or_default();
            let at = LogicalPosition::new(x + place.x, y + place.y);
            let inside = extent.width > 0.0 && extent.height > 0.0 && at.x < room.width && at.y < room.height;
            inside.then(|| Found {
                element,
                centre: LogicalPosition::new(at.x + extent.width / 2.0, at.y + extent.height / 2.0),
                at,
                size: extent,
            })
        })
        .collect()
}

/// Every element the window shows at `size`, with its box in the window.
fn elements(drawn: &Drawn, size: PhysicalSize) -> Vec<Found> {
    laid_in(drawn.shown.component(), size)
}

/// Every element a watched screen's own window shows at `size`, the window being drawn once first.
fn out_elements(drawn: &Drawn, size: PhysicalSize) -> Vec<Found> {
    drop(drawn.draw_pop_out(size));
    laid_in(drawn.shown.pop_out(), size)
}

/// The tallest element named for `who`: their card, not their row in the side pane.
fn card_of(drawn: &Drawn, who: &str) -> Option<Found> {
    elements(drawn, SIZE)
        .into_iter()
        .filter(|found| found.element.accessible_label().is_some_and(|label| label.starts_with(who)))
        .max_by(|a, b| a.size.height.total_cmp(&b.size.height))
}

/// The pointer moved to the middle of `found`, and the window settled.
fn over(drawn: &mut Drawn, found: &Found) {
    hover(drawn, found.centre);
    settle(drawn);
}

/// What the window said when the pointer pressed the control of `role` named `label`.
fn pressed(drawn: &Drawn, role: AccessibleRole, label: &str) -> Vec<WindowMessage> {
    click(drawn, control(drawn, role, label).centre);
    said(drawn)
}

/// What the window said when the control of `role` named `label` was acted on as the keyboard does.
fn acted(drawn: &Drawn, role: AccessibleRole, label: &str) -> Vec<WindowMessage> {
    control(drawn, role, label).element.invoke_accessible_default_action();
    said(drawn)
}

/// The pointer pressed, moved and let go, with no settling.
fn dragged(drawn: &Drawn, from: LogicalPosition, to: &[LogicalPosition]) {
    let window = drawn.shown.component().window();
    let button = PointerEventButton::Left;
    window.dispatch_event(WindowEvent::PointerMoved { position: from });
    window.dispatch_event(WindowEvent::PointerPressed { position: from, button });
    for position in to {
        window.dispatch_event(WindowEvent::PointerMoved { position: *position });
    }
    let end = to.last().copied().unwrap_or(from);
    window.dispatch_event(WindowEvent::PointerReleased { position: end, button });
}

/// A right press at `at`, with no settling.
fn right_press(drawn: &Drawn, at: LogicalPosition) {
    let window = drawn.shown.component().window();
    let button = PointerEventButton::Right;
    window.dispatch_event(WindowEvent::PointerMoved { position: at });
    window.dispatch_event(WindowEvent::PointerPressed { position: at, button });
    window.dispatch_event(WindowEvent::PointerReleased { position: at, button });
}

/// The wheel turned `y` at `at`, with no settling.
fn wheel(drawn: &Drawn, at: LogicalPosition, y: f32) {
    let window = drawn.shown.component().window();
    window.dispatch_event(WindowEvent::PointerMoved { position: at });
    window.dispatch_event(WindowEvent::PointerScrolled { position: at, delta_x: 0.0, delta_y: y });
}

/// Whether `messages` ask for exactly `wanted` of the first place's call.
fn asks(messages: &[WindowMessage], wanted: &screens::CallMessage) -> bool {
    matches!(messages, [WindowMessage::At(_, PlaceMessage::Call(asked))] if format!("{asked:?}") == format!("{wanted:?}"))
}

/// The buttons of the bar over the card named `who`, under the pointer, left to right.
fn bar_of(drawn: &mut Drawn, who: &str) -> Vec<String> {
    let card = card_of(drawn, who).expect("the card");
    over(drawn, &card);
    let mut bar: Vec<_> = elements(drawn, SIZE)
        .into_iter()
        .filter(|found| found.element.accessible_role() == Some(BUTTON))
        .filter(|found| {
            found.centre.x > card.at.x
                && found.centre.x < card.at.x + card.size.width
                && found.centre.y > card.at.y
                && found.centre.y < card.at.y + card.size.height / 4.0
        })
        .collect();
    bar.sort_by(|a, b| a.at.x.total_cmp(&b.at.x));
    bar.into_iter().filter_map(|found| found.element.accessible_label().map(|label| label.to_string())).collect()
}

/// A window of `size` showing `window`, with its drawer opened when `open`.
fn sized(window: Window, size: PhysicalSize, open: bool) -> Drawn {
    let mut drawn = Drawn::new(window, Scheme::Dark, size);
    settle(&mut drawn);
    if open {
        go(&mut drawn, WindowMessage::ToggleChannels);
    }
    drawn
}

/// Every control with a role a person can reach in `drawn` at `size`, with its box.
fn reachable(drawn: &Drawn, size: PhysicalSize) -> Vec<Found> {
    elements(drawn, size)
        .into_iter()
        .filter(|found| found.element.accessible_role().is_some_and(|role| role != AccessibleRole::None))
        .collect()
}

/// The name of `found`.
fn named(found: &Found) -> String {
    found.element.accessible_label().map(|label| label.to_string()).unwrap_or_default()
}

/// Whether the control of `role` named `label` is on or chosen.
fn checked(drawn: &Drawn, role: AccessibleRole, label: &str) -> Option<bool> {
    control(drawn, role, label).element.accessible_checked()
}

/// Every control a person can reach in `drawn` at `size` lies inside the window.
fn inside(drawn: &Drawn, size: PhysicalSize, at: &str) {
    for found in reachable(drawn, size) {
        let (x, y) = (found.at.x, found.at.y);
        assert!(
            x >= -0.5
                && y >= -0.5
                && x + found.size.width <= size.width as f32 + 0.5
                && y + found.size.height <= size.height as f32 + 0.5,
            "{at}: {} at ({x}, {y}) {:?} is outside the window",
            named(&found),
            found.size
        );
    }
}

#[test]
fn the_rail_names_each_server_and_what_its_marks_say_and_a_press_opens_one() {
    let window = launched(1);
    let books = window.places()[1].id();
    let drawn = shown(window);
    assert!(shows(&drawn, ITEM, "Night Owls, selected"), "{:?}", labels(&drawn));
    assert!(shows(&drawn, ITEM, "Book club"), "a server still connecting says nothing more: {:?}", labels(&drawn));
    let sent = acted(&drawn, ITEM, "Book club");
    assert!(matches!(&sent[..], [WindowMessage::Rail(id)] if *id == books), "{sent:?}");
}

#[test]
fn the_pane_has_a_row_per_channel_and_the_keyboard_joins_one() {
    let mut drawn = shown(listed(voices()));
    for name in ["Booth", "Lounge"] {
        assert!(shows(&drawn, ITEM, name), "{name}: {:?}", labels(&drawn));
    }
    let sent = acted(&drawn, ITEM, "Lounge");
    let todo = given(&mut drawn, sent);
    assert!(
        matches!(&todo[..], [Ask::At(_, PlaceAsk::Join { channel_id, .. })] if channel_id.as_str() == "b"),
        "{todo:?}"
    );
}

#[test]
fn a_failed_list_offers_to_try_again() {
    let mut window = launched(1);
    let id = first(&window);
    let failed = screens::LobbyMessage::Channels(Err(terms::LinkError::Connect));
    tell(&mut window, id, screens::PlaceMessage::Lobby(failed));
    let drawn = shown(window);
    assert!(shows(&drawn, AccessibleRole::Button, &WORDS.phrase(Phrase::TryAgain)));
}

#[test]
fn a_call_has_one_tile_per_person_and_its_controls_mute_deafen_and_leave() {
    let left = |todo: &[Ask]| matches!(todo, [Ask::At(_, PlaceAsk::Leave), Ask::Chime(screens::Chime::Left)]);
    let muted = |todo: &[Ask]| {
        matches!(todo, [Ask::At(_, PlaceAsk::Call(screens::Control::Mute(true))), Ask::Chime(screens::Chime::Muted)])
    };
    let leave = [word(Phrase::LeaveTheCall), word(Phrase::Disconnect)];
    let mute = [word(Phrase::MuteMic), word(Phrase::MuteMicrophone)];
    let deafen = word(Phrase::DeafenYourself);
    let mutes_in = |drawn: &Drawn| mute.iter().flat_map(|label| all(drawn, BUTTON, label)).collect::<Vec<_>>();
    let drawn = shown(call(&["Ada", "Grace"]));
    assert!(shows(&drawn, ITEM, "Ada") && shows(&drawn, ITEM, "Grace"), "a row per person: {:?}", labels(&drawn));
    let leaves_in = |drawn: &Drawn| leave.iter().flat_map(|label| all(drawn, BUTTON, label)).collect::<Vec<_>>();
    let (leaves, mutes) = (leaves_in(&drawn).len(), mutes_in(&drawn).len());
    assert!(!all(&drawn, BUTTON, &deafen).is_empty(), "{:?}", labels(&drawn));
    assert_eq!((leaves, mutes), (2, 2), "the call card and the call bar leave, the user panel and the call bar mute");
    for nth in 0..leaves {
        let mut drawn = shown(call(&["Ada", "Grace"]));
        click(&drawn, leaves_in(&drawn)[nth].centre);
        let sent = said(&drawn);
        let todo = given(&mut drawn, sent);
        assert!(left(&todo), "leave {nth}: {todo:?}");
    }
    for nth in 0..mutes {
        let mut drawn = shown(call(&["Ada", "Grace"]));
        click(&drawn, mutes_in(&drawn)[nth].centre);
        let sent = said(&drawn);
        let todo = given(&mut drawn, sent);
        assert!(muted(&todo), "mute {nth}: {todo:?}");
    }
}

/// `text` pressed and let go with Control and Shift held, the way the window's key handler reads a shortcut.
fn control_shift(drawn: &Drawn, text: &str) {
    let window = drawn.shown.component().window();
    let (control, shift) = (SharedString::from(Key::Control), SharedString::from(Key::Shift));
    window.dispatch_event(WindowEvent::KeyPressed { text: control.clone() });
    window.dispatch_event(WindowEvent::KeyPressed { text: shift.clone() });
    window.dispatch_event(WindowEvent::KeyPressed { text: text.into() });
    window.dispatch_event(WindowEvent::KeyReleased { text: text.into() });
    window.dispatch_event(WindowEvent::KeyReleased { text: shift });
    window.dispatch_event(WindowEvent::KeyReleased { text: control });
}

#[test]
fn ctrl_shift_l_asks_for_the_open_channels_link_whichever_text_the_key_makes() {
    for text in ["l", "L", "\u{c}"] {
        let drawn = shown(call(&["Ada", "Grace"]));
        control_shift(&drawn, text);
        let sent = said(&drawn);
        assert!(
            matches!(&sent[..], [WindowMessage::Shortcut(screens::Shortcut::CopyChannelLink)]),
            "{text:?}: {sent:?}"
        );
    }
}

#[test]
fn ctrl_shift_m_mutes_and_ctrl_shift_d_deafens_the_call_whichever_text_the_key_makes() {
    // The letter, either case, and the control character a Ctrl+letter can arrive as.
    for (text, mutes) in [("m", true), ("M", true), ("\u{d}", true), ("d", false), ("\u{4}", false)] {
        let drawn = shown(call(&["Ada", "Grace"]));
        control_shift(&drawn, text);
        let sent = said(&drawn);
        let right = match &sent[..] {
            [WindowMessage::Shortcut(screens::Shortcut::Mute)] => mutes,
            [WindowMessage::Shortcut(screens::Shortcut::Deafen)] => !mutes,
            _ => false,
        };
        assert!(right, "Ctrl+Shift+{text:?} {}: {sent:?}", if mutes { "mutes" } else { "deafens" });
    }
    let drawn = shown(call(&["Ada", "Grace"]));
    control_shift(&drawn, "k");
    assert!(said(&drawn).is_empty(), "no other key is one of them");
}

/// A call of Ada, Grace and Bo with Grace's card pinned.
fn pinned_call() -> Window {
    let mut window = call(&["Ada", "Grace", "Bo"]);
    let id = first(&window);
    let grace = screens::Pinned::Person(harness::member("grace"));
    tell(&mut window, id, PlaceMessage::Call(screens::CallMessage::Pin(grace)));
    window
}

#[test]
fn a_hidden_strip_gives_its_height_to_the_stage() {
    let mut drawn = shown(pinned_call());
    let before = card_of(&drawn, "Grace").expect("the pinned card");
    let bo = card_of(&drawn, "Bo").expect("Bo in the strip");
    assert!(near(bo.size.height, design::STRIP_TILE.1), "Bo is in the strip");
    let id = first(&drawn.window);
    say(&mut drawn, id, PlaceMessage::Call(screens::CallMessage::ToggleStrip(screens::Stage::Tall)));
    let after = card_of(&drawn, "Grace").expect("the pinned card");
    let grown = after.size.height - before.size.height;
    assert!(near(grown, design::STRIP_TILE.1 + design::Space::M.px()), "the strip's and its gap: {grown}");
    assert!(card_of(&drawn, "Bo").is_some_and(|bo| bo.size.height < design::STRIP_TILE.1), "only Bo's row");
}

#[test]
fn the_strip_toggle_shows_while_the_pointer_is_over_the_stage() {
    let mut drawn = shown(pinned_call());
    let hide = word(Phrase::HideStrip);
    assert!(!shows(&drawn, BUTTON, &hide), "a toggle nobody sees is not read out");
    let stage = card_of(&drawn, "Grace").expect("the pinned card");
    over(&mut drawn, &stage);
    let toggle = control(&drawn, BUTTON, &hide);
    assert!(
        toggle.centre.y > stage.centre.y && (toggle.centre.x - stage.centre.x).abs() < 1.0,
        "bottom centre of the stage"
    );
    press(&mut drawn, BUTTON, &hide);
    hover(&drawn, stage.centre);
    settle(&mut drawn);
    assert!(shows(&drawn, BUTTON, &word(Phrase::ShowStrip)), "pressed, it hides the strip and offers it back");
}

/// A call of Ada and Grace, Grace's screen playing.
fn watching_grace() -> Window {
    let mut window = call(&["Ada", "Grace"]);
    let id = first(&window);
    let started = RoomEvent::Started { user_id: harness::member("grace"), track: Track::ScreenVideo };
    tell(&mut window, id, PlaceMessage::Call(screens::CallMessage::Room(started)));
    let card = grace_card(screens::ShareState::Live);
    tell(&mut window, id, PlaceMessage::Call(screens::CallMessage::Watched(screens::Watched::Card(card))));
    window
}

/// What the share of Grace's screen reports, in `state`.
fn grace_card(state: screens::ShareState) -> screens::ShareCard {
    screens::ShareCard {
        who: harness::member("grace"),
        width: 1920,
        height: 1080,
        frame_rate: Some(60),
        dropped: 0,
        codec: "H.264".into(),
        decoder: screens::Route::Hardware { via: "VA-API".into() },
        refused: 0,
        freezes: (0, Duration::ZERO),
        state,
    }
}

/// Grace's screen over the whole display.
fn grace_full_screen() -> Window {
    let mut window = watching_grace();
    let id = first(&window);
    tell(&mut window, id, PlaceMessage::Call(screens::CallMessage::FullScreen(harness::member("grace"))));
    window
}

/// Grace's screen playing and pinned, with the other server open: it floats.
fn grace_floating() -> Window {
    let mut window = watching_grace();
    let id = first(&window);
    let grace = screens::Pinned::Screen(harness::member("grace"));
    tell(&mut window, id, PlaceMessage::Call(screens::CallMessage::Pin(grace)));
    let other = window.places()[1].id();
    let _ = window.update(WindowMessage::Open(other), crate::common::now());
    window
}

/// Grace's screen in a window of its own.
fn grace_out() -> Window {
    let mut window = watching_grace();
    let id = first(&window);
    let out = screens::CallMessage::PopOut(harness::member("grace"), proto::video::Video::Screen);
    tell(&mut window, id, PlaceMessage::Call(out));
    window
}

/// Grace's screen playing with sound, paused for this viewer alone.
fn grace_paused() -> Window {
    let mut window = watching_grace();
    let id = first(&window);
    let sound = RoomEvent::Started { user_id: harness::member("grace"), track: Track::ScreenAudio };
    tell(&mut window, id, PlaceMessage::Call(screens::CallMessage::Room(sound)));
    let began = screens::Watched::Paused { user_id: harness::member("grace"), video: proto::video::Video::Screen };
    tell(&mut window, id, PlaceMessage::Call(screens::CallMessage::Watched(began)));
    let card = grace_card(screens::ShareState::Paused);
    tell(&mut window, id, PlaceMessage::Call(screens::CallMessage::Watched(screens::Watched::Card(card))));
    window
}

/// Grace's screen pinned on the stage, zoom on when `zoomed`.
fn grace_pinned(zoomed: bool) -> Window {
    let mut window = watching_grace();
    let id = first(&window);
    let grace = screens::Pinned::Screen(harness::member("grace"));
    tell(&mut window, id, PlaceMessage::Call(screens::CallMessage::Pin(grace)));
    if zoomed {
        tell(&mut window, id, PlaceMessage::Call(screens::CallMessage::ToggleZoom(harness::member("grace"))));
    }
    window
}

const STREAM: &str = "Grace's stream";

#[test]
fn a_pinned_screen_floats_away_from_its_call_by_the_bottom_right_with_its_three_controls() {
    let mut drawn = shown(grace_floating());
    let card = card_of(&drawn, STREAM).expect("the floating card");
    let (width, height) = design::FLOAT_CARD;
    let inset = design::FLOAT_INSET;
    assert!(near(card.at.x, SIZE.width as f32 - width - inset) && near(card.at.y, SIZE.height as f32 - height - inset));
    assert!(near(card.size.width, width) && near(card.size.height, height), "{:?}", card.size);
    over(&mut drawn, &card);
    for phrase in [Phrase::GoToCall, Phrase::ResetPosition, Phrase::Close] {
        assert!(shows(&drawn, BUTTON, &word(phrase)), "{phrase:?}: {:?}", labels(&drawn));
    }
    let go = control(&drawn, BUTTON, &word(Phrase::GoToCall));
    assert!(
        go.centre.x > card.at.x
            && go.centre.x < card.at.x + card.size.width
            && go.centre.y > card.at.y
            && go.centre.y < card.at.y + card.size.height,
        "on the card's own bar"
    );
    let nudged = LogicalPosition::new(go.centre.x + 3.0, go.centre.y);
    dragged(&drawn, go.centre, &[nudged]);
    let sent = said(&drawn);
    assert!(
        matches!(&sent[..], [WindowMessage::Float(screens::FloatMessage::GoToCall)]),
        "a press on the bar is the control's, never a drag: {sent:?}"
    );
}

#[test]
fn a_drag_on_the_floating_card_sends_where_its_top_left_goes() {
    let drawn = shown(grace_floating());
    let card = card_of(&drawn, STREAM).expect("the floating card");
    let from = LogicalPosition::new(card.at.x + 40.0, card.at.y + card.size.height - 60.0);
    let to = LogicalPosition::new(from.x - 300.0, from.y - 200.0);
    dragged(&drawn, from, &[to]);
    let sent = said(&drawn);
    let dropped: Vec<(f32, f32)> = sent
        .iter()
        .filter_map(|message| match message {
            WindowMessage::Float(screens::FloatMessage::To(x, y)) => Some((*x, *y)),
            _ => None,
        })
        .collect();
    assert_eq!(dropped, [(card.at.x - 300.0, card.at.y - 200.0)], "{sent:?}");
}

#[test]
fn a_watched_screens_bar_follows_the_models_order_and_each_press_says_its_own() {
    let mut drawn = shown(watching_grace());
    let bar = bar_of(&mut drawn, STREAM);
    let order =
        [Phrase::PauseStream, Phrase::PictureInPicture, Phrase::FullScreen, Phrase::PinScreen, Phrase::AboutPicture]
            .map(word);
    assert_eq!(bar, order, "what is received, how it is viewed, then Pin and About at the corner");
    let sent = pressed(&drawn, BUTTON, &word(Phrase::PictureInPicture));
    let out = screens::CallMessage::PopOut(harness::member("grace"), proto::video::Video::Screen);
    assert!(asks(&sent, &out), "{sent:?}");
    let sent = pressed(&drawn, BUTTON, &word(Phrase::FullScreen));
    assert!(asks(&sent, &screens::CallMessage::FullScreen(harness::member("grace"))), "{sent:?}");
}

#[test]
fn a_paused_screens_bar_holds_resume_in_pauses_place_and_its_card_resumes_it() {
    let mut drawn = shown(grace_paused());
    let bar = bar_of(&mut drawn, STREAM);
    let order = [Phrase::Volume, Phrase::ResumeStream, Phrase::PictureInPicture, Phrase::FullScreen, Phrase::PinScreen]
        .map(word);
    assert_eq!(bar[..order.len()], order, "Resume in the slot of Pause: {bar:?}");
    let card = card_of(&drawn, STREAM).expect("its card");
    let found = elements(&drawn, SIZE);
    let paused = found.iter().find(|found| named(found) == word(Phrase::Paused));
    assert!(
        paused.is_some_and(|at| at.centre.x > card.at.x
            && at.centre.x < card.at.x + card.size.width
            && at.centre.y > card.at.y
            && at.centre.y < card.at.y + card.size.height),
        "Paused on its card: {:?}",
        texts(&drawn)
    );
    let resume = word(Phrase::ResumeStream);
    let middle = all(&drawn, BUTTON, &resume)
        .into_iter()
        .find(|found| found.centre.y > card.at.y + card.size.height / 4.0)
        .expect("the centre Resume");
    click(&drawn, middle.centre);
    let toggle = screens::CallMessage::TogglePause(screens::Pinned::Screen(harness::member("grace")));
    assert!(asks(&said(&drawn), &toggle), "the same as the bar's");
}

#[test]
fn a_screen_paused_before_it_was_watched_shows_the_veil_and_resume_before_any_picture() {
    let mut window = call(&["Ada", "Grace"]);
    let id = first(&window);
    let started = RoomEvent::Started { user_id: harness::member("grace"), track: Track::ScreenVideo };
    tell(&mut window, id, PlaceMessage::Call(screens::CallMessage::Room(started)));
    let began = screens::Watched::Paused { user_id: harness::member("grace"), video: proto::video::Video::Screen };
    tell(&mut window, id, PlaceMessage::Call(screens::CallMessage::Watched(began)));
    let drawn = shown(window);
    let found = texts(&drawn);
    assert!(found.contains(&word(Phrase::Paused)), "the veil: {found:?}");
    assert!(!found.contains(&word(Phrase::ShareWaiting)), "no spinner waits for what only Resume starts: {found:?}");
    let sent = pressed(&drawn, BUTTON, &word(Phrase::ResumeStream));
    let toggle = screens::CallMessage::TogglePause(screens::Pinned::Screen(harness::member("grace")));
    assert!(asks(&sent, &toggle), "{sent:?}");
}

#[test]
fn a_paused_screens_volume_is_dimmed_and_presses_nothing() {
    let mut drawn = shown(grace_paused());
    let card = card_of(&drawn, STREAM).expect("its card");
    over(&mut drawn, &card);
    let volume = control(&drawn, BUTTON, &word(Phrase::Volume));
    click(&drawn, volume.centre);
    let sent = said(&drawn);
    assert!(sent.is_empty(), "nothing until Resume: {sent:?}");
}

#[test]
fn a_screen_in_its_own_window_says_so_on_its_card_whose_bar_brings_it_back() {
    let mut drawn = shown(grace_out());
    let card = card_of(&drawn, STREAM).expect("its card");
    let sentence =
        elements(&drawn, SIZE).into_iter().find(|found| named(found) == "Grace's stream is in its own window");
    assert!(
        sentence.is_some_and(|at| at.centre.x > card.at.x
            && at.centre.x < card.at.x + card.size.width
            && at.centre.y > card.at.y
            && at.centre.y < card.at.y + card.size.height),
        "on its card: {:?}",
        texts(&drawn)
    );
    let bar = bar_of(&mut drawn, STREAM);
    assert_eq!(
        bar,
        [Phrase::ClosePictureInPicture, Phrase::PinScreen, Phrase::AboutPicture].map(word),
        "no full screen, zoom or volume for a picture that is elsewhere"
    );
    let sent = pressed(&drawn, BUTTON, &word(Phrase::ClosePictureInPicture));
    assert!(asks(&sent, &screens::CallMessage::PopIn), "{sent:?}");
}

/// The pointer moved over `at` in a watched screen's own window, with no settling.
fn out_hover(drawn: &Drawn, at: LogicalPosition) {
    drawn.shown.pop_out().window().dispatch_event(WindowEvent::PointerMoved { position: at });
}

/// The pointer pressed and let go on `at` in a watched screen's own window, with no settling.
fn out_click(drawn: &Drawn, at: LogicalPosition) {
    let window = drawn.shown.pop_out().window();
    let button = PointerEventButton::Left;
    window.dispatch_event(WindowEvent::PointerMoved { position: at });
    window.dispatch_event(WindowEvent::PointerPressed { position: at, button });
    window.dispatch_event(WindowEvent::PointerReleased { position: at, button });
}

/// The size of a watched screen's own window.
fn out_size() -> PhysicalSize {
    PhysicalSize::new(design::FLOAT_CARD.0 as u32, design::FLOAT_CARD.1 as u32)
}

/// The names of every control of a watched screen's own window with the pointer in its middle.
fn out_named(drawn: &Drawn) -> Vec<(AccessibleRole, String)> {
    let size = out_size();
    // Shown at its size first, so the pointer lands inside it.
    drop(drawn.draw_pop_out(size));
    out_hover(drawn, LogicalPosition::new(size.width as f32 / 2.0, size.height as f32 / 2.0));
    out_elements(drawn, size)
        .into_iter()
        .filter_map(|found| Some((found.element.accessible_role()?, named(&found))))
        .collect()
}

#[test]
fn a_screens_own_window_shows_its_name_and_close_and_volume_while_it_has_sound() {
    let mut drawn = shown(grace_out());
    let found = out_named(&drawn);
    let has =
        |found: &[(AccessibleRole, String)], role, label: &str| found.iter().any(|(r, l)| *r == role && l == label);
    assert!(has(&found, DIALOG, STREAM), "{found:?}");
    assert!(has(&found, BUTTON, &word(Phrase::Close)), "{found:?}");
    assert!(!has(&found, BUTTON, &word(Phrase::Volume)), "no sound, no volume: {found:?}");
    let id = first(&drawn.window);
    let sound = RoomEvent::Started { user_id: harness::member("grace"), track: Track::ScreenAudio };
    say(&mut drawn, id, PlaceMessage::Call(screens::CallMessage::Room(sound)));
    assert!(has(&out_named(&drawn), BUTTON, &word(Phrase::Volume)), "with sound, Volume");

    let share = screens::CallMessage::ShareSound(harness::member("grace"));
    say(&mut drawn, id, PlaceMessage::Call(share));
    let found = out_named(&drawn);
    assert!(found.iter().any(|(_, label)| label == "Sound from Grace's stream"), "its popover opens there: {found:?}");
    assert!(!labels(&drawn).iter().any(|label| label.contains("Sound from Grace's stream")), "not over the call");
}

#[test]
fn close_in_a_screens_own_window_brings_it_back() {
    let drawn = shown(grace_out());
    let size = out_size();
    let middle = LogicalPosition::new(size.width as f32 / 2.0, size.height as f32 / 2.0);
    // Shown at its size first, so the pointer lands inside it.
    drop(drawn.draw_pop_out(size));
    out_hover(&drawn, middle);
    let close = word(Phrase::Close);
    let found = out_elements(&drawn, size)
        .into_iter()
        .find(|found| found.element.accessible_role() == Some(BUTTON) && named(found) == close)
        .expect("Close");
    assert!(
        found.at.x > size.width as f32 / 2.0 && found.at.y < size.height as f32 / 2.0,
        "at the top right: {:?}",
        found.at
    );
    out_click(&drawn, found.centre);
    let sent = said(&drawn);
    assert!(asks(&sent, &screens::CallMessage::PopIn), "{sent:?}");
}

/// Full screen draws only the picture, its name and the way out at the top right; Escape leaves it, and once its
/// controls are hidden they are not read out until the keyboard brings them back and reaches Leave.
#[test]
fn full_screen_shows_only_the_picture_and_the_way_out_which_escape_and_the_keyboard_take() {
    let drawn = shown(grace_full_screen());
    let leave = word(Phrase::LeaveFullScreen);
    assert!(shows(&drawn, DIALOG, "Grace's stream, full screen"), "{:?}", labels(&drawn));
    assert!(!shows(&drawn, BUTTON, &word(Phrase::LeaveTheCall)), "nothing of the window: {:?}", labels(&drawn));
    let way_out = control(&drawn, BUTTON, &leave);
    assert!(way_out.at.x > SIZE.width as f32 / 2.0 && way_out.at.y < SIZE.height as f32 / 4.0, "at the top right");
    key(&drawn, Key::Escape);
    let sent = said(&drawn);
    assert!(asks(&sent, &screens::CallMessage::LeaveFullScreen), "Escape: {sent:?}");

    let mut window = grace_full_screen();
    let later = Moment { now: Instant::now() + design::FULL_SCREEN_CALM * 2, ..now() };
    window.update(WindowMessage::Tick, later);
    assert!(window.full_screen().is_some_and(|full| !full.controls), "the pointer rested");
    let mut drawn = shown(window);
    assert!(!shows(&drawn, BUTTON, &leave), "a control nobody sees is not read out");
    key(&drawn, Key::Tab);
    settle(&mut drawn);
    assert!(shows(&drawn, BUTTON, &leave), "the keyboard brings it back");
    let way_out = control(&drawn, BUTTON, &leave);
    for _ in 0..8 {
        if focus_in(&drawn, &way_out) {
            break;
        }
        key(&drawn, Key::Tab);
    }
    key(&drawn, Key::Return);
    let sent = said(&drawn);
    assert!(asks(&sent, &screens::CallMessage::LeaveFullScreen), "Tab reaches Leave and Enter leaves: {sent:?}");
}

#[test]
fn a_watched_screens_bar_offers_zoom_only_on_the_stage() {
    let zoom = word(Phrase::ZoomPicture);
    let mut drawn = shown(watching_grace());
    let screen = card_of(&drawn, STREAM).expect("Grace's screen card");
    over(&mut drawn, &screen);
    assert!(!shows(&drawn, BUTTON, &zoom), "a screen in the grid has no zoom");
    let mut drawn = shown(grace_pinned(false));
    let stage = card_of(&drawn, STREAM).expect("the pinned card");
    over(&mut drawn, &stage);
    assert!(shows(&drawn, BUTTON, &zoom), "pinned, it has");
    let mut drawn = shown(grace_pinned(true));
    over(&mut drawn, &stage);
    assert!(shows(&drawn, BUTTON, &word(Phrase::StopZooming)), "on, its button says how to stop");
}

#[test]
fn while_zoom_is_on_the_wheel_and_a_drag_say_where_the_pointer_is() {
    let mut drawn = shown(grace_pinned(true));
    let stage = card_of(&drawn, STREAM).expect("the pinned card");
    let at = LogicalPosition::new(stage.at.x + 100.0, stage.at.y + 50.0);
    hover(&drawn, at);
    settle(&mut drawn);
    wheel(&drawn, at, 1.0);
    let wheeled = said(&drawn);
    let [WindowMessage::At(_, PlaceMessage::Call(screens::CallMessage::ZoomWheel { notches, at: from, area }))] =
        &wheeled[..]
    else {
        panic!("one wheel step: {wheeled:?}");
    };
    assert_eq!(*notches, 1, "up zooms in");
    assert!(
        (from.0 - 100.0).abs() < 1.0 && (from.1 - 50.0).abs() < 1.0,
        "from the picture's area: {from:?} against {:?}",
        stage.at
    );
    assert!((area.0 - stage.size.width).abs() < 1.0, "{area:?} against {:?}", stage.size);
    // Released past the window's edge: the drag still ends.
    let ways = [LogicalPosition::new(at.x + 30.0, at.y - 10.0), LogicalPosition::new(-5.0, -5.0)];
    dragged(&drawn, at, &ways);
    hover(&drawn, at);
    let dragged = said(&drawn);
    let pans: Vec<(f32, f32)> = dragged
        .iter()
        .filter_map(|message| match message {
            WindowMessage::At(_, PlaceMessage::Call(screens::CallMessage::Pan { by, .. })) => Some(*by),
            _ => None,
        })
        .collect();
    assert_eq!(pans.len(), 2, "two moves while held, none after: {dragged:?}");
    assert!((pans[0].0 - 30.0).abs() < 1.0 && (pans[0].1 + 10.0).abs() < 1.0, "{pans:?}");
}

#[test]
fn without_zoom_the_wheel_is_left_to_what_holds_the_card() {
    let mut drawn = shown(grace_pinned(false));
    let stage = card_of(&drawn, STREAM).expect("the pinned card");
    over(&mut drawn, &stage);
    wheel(&drawn, stage.centre, 1.0);
    let wheeled = said(&drawn);
    assert!(
        !wheeled.iter().any(|message| matches!(
            message,
            WindowMessage::At(_, PlaceMessage::Call(screens::CallMessage::ZoomWheel { .. }))
        )),
        "{wheeled:?}"
    );
}

#[test]
fn the_name_pill_says_the_zoom() {
    let mut drawn = shown(grace_pinned(true));
    let id = first(&drawn.window);
    let shows_text = |drawn: &Drawn, said: &str| texts(drawn).iter().any(|text| text == said);
    assert!(shows_text(&drawn, "100%"), "on, even at the whole picture");
    let wheel = screens::CallMessage::ZoomWheel { notches: 15, at: (0.0, 0.0), area: (800.0, 450.0) };
    say(&mut drawn, id, PlaceMessage::Call(wheel));
    assert!(shows_text(&drawn, "250%"));
    say(&mut drawn, id, PlaceMessage::Call(screens::CallMessage::ToggleZoom(harness::member("grace"))));
    assert!(!shows_text(&drawn, "250%") && !shows_text(&drawn, "100%"), "off, nothing");
}

#[test]
fn a_strip_cards_bar_fits_its_card() {
    let mut window = watching_grace();
    let id = first(&window);
    let sound = RoomEvent::Started { user_id: harness::member("grace"), track: Track::ScreenAudio };
    tell(&mut window, id, PlaceMessage::Call(screens::CallMessage::Room(sound)));
    let ada = screens::Pinned::Person(harness::member(ADA));
    tell(&mut window, id, PlaceMessage::Call(screens::CallMessage::Pin(ada)));
    let mut drawn = shown(window);
    let card = card_of(&drawn, STREAM).expect("Grace's screen in the strip");
    assert!(near(card.size.height, design::STRIP_TILE.1), "in the strip");
    over(&mut drawn, &card);
    let bar: Vec<_> = elements(&drawn, SIZE)
        .into_iter()
        .filter(|found| found.element.accessible_role() == Some(BUTTON))
        .filter(|found| found.size.height < card.size.height / 2.0)
        .filter(|found| {
            found.centre.x > card.at.x
                && found.centre.x < card.at.x + card.size.width
                && found.centre.y > card.at.y
                && found.centre.y < card.at.y + card.size.height / 2.0
        })
        .collect();
    let names: Vec<String> = bar.iter().map(named).collect();
    assert!(names.contains(&word(Phrase::FullScreen)), "its Full screen: {names:?}");
    assert!(names.contains(&word(Phrase::AboutPicture)), "every control, as Sharkord's: {names:?}");
    assert_eq!(bar.len(), 5, "Volume, Picture in picture, Full screen, Pin, About: {names:?}");
    for found in &bar {
        assert!(
            near(found.size.width, found.size.height)
                && found.at.x >= card.at.x
                && found.at.x + found.size.width <= card.at.x + card.size.width + 0.5,
            "{} at {:?}, squeezed or out of {:?}",
            named(found),
            found.at,
            card.size
        );
    }
}

#[test]
fn a_call_that_ended_says_why_and_its_card_goes_back() {
    let mut window = call(&["Ada"]);
    let id = first(&window);
    tell(&mut window, id, PlaceMessage::Call(screens::CallMessage::Room(RoomEvent::Ended(End::Closed(None)))));
    let card = window.places()[0].call().unwrap().end_card(Grants::NONE).unwrap();
    assert_eq!(WORDS.say(&card.body), "The voice channel was closed.");
    let drawn = shown(window);
    assert!(shows(&drawn, BUTTON, &word(Phrase::BackToChannels)), "{:?}", labels(&drawn));
    assert!(!shows(&drawn, BUTTON, &word(Phrase::SwitchHere)), "only a move offers the seat: {:?}", labels(&drawn));
    assert!(texts(&drawn).contains(&"The voice channel was closed.".to_string()), "{:?}", texts(&drawn));
}

/// The channels after the server stopped answering: kept on screen while the connection is made again.
fn lost() -> Window {
    let mut window = listed(voices());
    let id = first(&window);
    let silent = Ended { silent: true, ..Ended::default() };
    tell(&mut window, id, PlaceMessage::Session(screens::SessionMessage::Disconnected(silent)));
    window
}

#[test]
fn a_lost_connection_says_so_and_joins_nothing() {
    let drawn = shown(lost());
    assert!(shows(&drawn, TEXT, "Connection to Night Owls lost. Reconnecting…"), "{:?}", labels(&drawn));
    assert!(shows(&drawn, ITEM, "Booth"), "the list stays: {:?}", labels(&drawn));
    let sent = acted(&drawn, ITEM, "Booth");
    assert!(sent.is_empty(), "no channel can be joined until the connection is back: {sent:?}");
}

/// A server that did not answer its first try.
fn down() -> Window {
    let mut window = launched(0);
    let id = first(&window);
    tell(&mut window, id, flow(Report::TokenLoaded(Some(Secret::new("t".into())))));
    tell(&mut window, id, flow(Report::Unreached(terms::LinkError::Timeout)));
    window
}

#[test]
fn a_server_not_answering_counts_down_and_try_now_tries() {
    let mut drawn = shown(down());
    assert!(shows(&drawn, ITEM, "Night Owls, selected, temporarily unavailable"), "{:?}", labels(&drawn));
    let found = texts(&drawn);
    assert!(found.contains(&"Night Owls isn't answering".to_string()), "{found:?}");
    assert!(
        found.contains(&"You're still signed in. Trying again in 1 second. Your other servers keep working.".into()),
        "{found:?}"
    );
    let sent = pressed(&drawn, BUTTON, &word(Phrase::TryNow));
    assert!(
        matches!(&sent[..], [WindowMessage::At(_, PlaceMessage::Session(screens::SessionMessage::TryNow))]),
        "{sent:?}"
    );
    let todo = given(&mut drawn, sent);
    assert!(!todo.is_empty(), "a try at once");
}

/// A server whose session an admin ended by resetting the password.
fn signed_out(reason: CloseReason) -> Window {
    let mut window = listed(voices());
    let id = first(&window);
    let ended = Ended { reason: Some(reason), ..Ended::default() };
    tell(&mut window, id, PlaceMessage::Session(screens::SessionMessage::Disconnected(ended)));
    window
}

#[test]
fn a_signed_out_server_says_why_and_another_account_clears_the_name() {
    let drawn = shown(signed_out(CloseReason::PasswordReset));
    let found = texts(&drawn);
    assert!(found.contains(&"Sign in to Night Owls".to_string()), "{found:?}");
    assert!(
        found.contains(&"An admin reset your password. Sign in with the temporary password they gave you.".into()),
        "{found:?}"
    );
    let sent = pressed(&drawn, BUTTON, &word(Phrase::NotYou));
    assert!(
        matches!(
            &sent[..],
            [WindowMessage::At(_, PlaceMessage::Session(screens::SessionMessage::Door(Message::OtherAccount)))]
        ),
        "{sent:?}"
    );
}

#[test]
fn a_deleted_account_leaves_only_its_reason() {
    let drawn = shown(signed_out(CloseReason::AccountDeleted));
    assert!(texts(&drawn).contains(&"You're no longer on Night Owls".to_string()), "{:?}", texts(&drawn));
    assert!(!shows(&drawn, BUTTON, &word(Phrase::SignInAction)), "nothing to sign in to");
}

#[test]
fn a_toast_is_said_as_a_status() {
    let mut window = listed(voices());
    let id = first(&window);
    let grants = proto::rules::Grant::ALL.into_iter().collect::<Grants>();
    let standing = screens::SessionMessage::Standing { place: harness::ADMIN_PLACE, grants };
    tell(&mut window, id, PlaceMessage::Session(standing));
    let drawn = shown(window);
    let toast = control(&drawn, BUTTON, "You have a higher role on Night Owls now");
    assert_eq!(toast.element.accessible_live_region(), Some(AccessibleLiveness::Polite));
}

/// A press on the pane's header opens the server's popout under it, a right press its menu, the caret turned while
/// either is open; an item is the model's to carry out.
#[test]
fn the_header_opens_the_popout_on_a_press_and_the_servers_menu_on_a_right_press() {
    let mut drawn = shown(listed(voices()));
    let id = first(&drawn.window);
    let header = control(&drawn, BUTTON, "Night Owls");
    assert_eq!(header.element.accessible_expanded(), Some(false), "the header opens a menu, closed");
    let opened = pressed(&drawn, BUTTON, "Night Owls");
    assert!(matches!(&opened[..], [WindowMessage::Menu(at, MenuFrom::Popout)] if *at == id), "{opened:?}");
    for message in opened {
        go(&mut drawn, message);
    }
    assert_eq!(control(&drawn, BUTTON, "Night Owls").element.accessible_expanded(), Some(true));
    assert!(shows(&drawn, MENU, "Night Owls"), "{:?}", labels(&drawn));
    for item in ["Notification settings", "Leave Night Owls"] {
        assert!(shows(&drawn, ITEM, item), "{item}: {:?}", labels(&drawn));
    }
    assert!(!shows(&drawn, ITEM, "Copy server address"), "what is this device's is the menu's alone");
    let picked = pressed(&drawn, ITEM, "Notification settings");
    assert!(matches!(&picked[..], [WindowMessage::Pick(at, Pick::Notify)] if *at == id), "{picked:?}");
    go(&mut drawn, WindowMessage::CloseMenu);
    right_press(&drawn, control(&drawn, BUTTON, "Night Owls").centre);
    let opened = said(&drawn);
    assert!(matches!(&opened[..], [WindowMessage::Menu(at, MenuFrom::Header)] if *at == id), "{opened:?}");
    for message in opened {
        go(&mut drawn, message);
    }
    assert_eq!(control(&drawn, BUTTON, "Night Owls").element.accessible_expanded(), Some(true));
    for item in [
        "Notification settings",
        "Copy server address",
        "Sign out of Night Owls",
        "Remove from this device",
        "Leave Night Owls",
    ] {
        assert!(shows(&drawn, ITEM, item), "{item}: {:?}", labels(&drawn));
    }
}

fn asked(pick: Pick) -> Window {
    let mut window = listed(voices());
    let id = first(&window);
    window.update(WindowMessage::Pick(id, pick), now());
    window
}

#[test]
fn a_confirmation_is_an_alert_that_escape_cancels_and_a_press_outside_asks_the_model() {
    let drawn = shown(asked(Pick::SignOut));
    assert!(shows(&drawn, DIALOG, &word(Phrase::SignOutTitle)), "{:?}", labels(&drawn));
    assert!(shows(&drawn, BUTTON, &word(Phrase::SignOutAction)), "{:?}", labels(&drawn));
    key(&drawn, Key::Escape);
    let escaped = said(&drawn);
    click(&drawn, LogicalPosition::new(10.0, 590.0));
    let outside = said(&drawn);
    assert!(matches!(&escaped[..], [WindowMessage::Dialog(DialogMessage::Cancel)]), "{escaped:?}");
    assert!(matches!(&outside[..], [WindowMessage::Dialog(DialogMessage::Outside)]), "{outside:?}");
}

/// Voice options and Audio controls hang under their buttons at the bar's end, each panel's right edge on its button's
/// while no column stands beside the call.
#[test]
fn the_calls_panels_hang_with_their_right_edges_on_their_buttons() {
    let opened =
        [(screens::CallMessage::ViewMenu, "Voice options"), (screens::CallMessage::AudioControls, "Audio controls")];
    for (message, name) in opened {
        // Sized first, as the members column's toggle is about the room the window has.
        let mut drawn = shown(call(&["Ada", "Grace"]));
        go(&mut drawn, WindowMessage::ToggleMembers);
        let id = first(&drawn.window);
        say(&mut drawn, id, PlaceMessage::Call(message));
        let button = control(&drawn, BUTTON, name);
        let panel = control(&drawn, DIALOG, name);
        let (end, held) = (panel.at.x + panel.size.width, button.at.x + button.size.width);
        assert!(near(end, held), "{name}: {end} on {held}");
        assert!(panel.at.y >= button.at.y + button.size.height, "{name} under its button");
    }
}

/// A call's Voice options open.
fn view_menu() -> Window {
    let mut window = call(&["Ada", "Grace"]);
    let id = first(&window);
    tell(&mut window, id, PlaceMessage::Call(screens::CallMessage::ViewMenu));
    window
}

#[test]
fn voice_options_open_from_the_call_header_and_send_each_switch() {
    let drawn = shown(call(&["Ada", "Grace"]));
    assert_eq!(control(&drawn, BUTTON, "Voice options").element.accessible_expanded(), Some(false));
    let sent = pressed(&drawn, BUTTON, "Voice options");
    assert!(
        matches!(&sent[..], [WindowMessage::At(_, PlaceMessage::Call(screens::CallMessage::ViewMenu))]),
        "{sent:?}"
    );

    let drawn = shown(view_menu());
    assert!(shows(&drawn, DIALOG, "Voice options"), "{:?}", labels(&drawn));
    let switches: Vec<_> =
        elements(&drawn, SIZE).into_iter().filter(|found| found.element.accessible_role() == Some(SWITCH)).collect();
    let named: Vec<(String, Option<bool>)> =
        switches.iter().map(|found| (named(found), found.element.accessible_checked())).collect();
    assert_eq!(
        named,
        [
            ("Hide people with no picture".to_string(), Some(false)),
            ("Always show voice controls".to_string(), Some(true)),
            ("Hide my own share".to_string(), Some(false)),
        ],
        "Sharkord's order, the bar shown by default"
    );
    for found in &switches {
        click(&drawn, found.centre);
    }
    let picked: Vec<_> = said(&drawn)
        .into_iter()
        .filter_map(
            |each| if let WindowMessage::Look(choices::LookPick::View(pick)) = each { Some(pick) } else { None },
        )
        .collect();
    assert_eq!(picked, [choices::ViewPick::People, choices::ViewPick::Controls, choices::ViewPick::OwnShare]);
}

/// A panel open over the call holds back only the call: its own button, pressed again, says its toggle; the members
/// toggle beside it still takes its press; a press on the call beside the panel, or Escape, closes it.
#[test]
fn a_calls_open_panel_holds_back_only_the_call() {
    use screens::CallMessage::{AudioControls, CloseOver, ViewMenu};
    let toggled = |sent: &[WindowMessage], again: &screens::CallMessage| {
        matches!(sent, [WindowMessage::At(_, PlaceMessage::Call(said))]
            if std::mem::discriminant(said) == std::mem::discriminant(again))
    };
    let hide = word(Phrase::HideMembers);
    for (name, opened, toggle) in
        [("Voice options", view_menu as fn() -> Window, ViewMenu), ("Audio controls", audio_open, AudioControls)]
    {
        let drawn = shown(opened());
        let sent = pressed(&drawn, BUTTON, name);
        assert!(toggled(&sent, &toggle), "{name} pressed again: {sent:?}");

        let drawn = shown(opened());
        let sent = pressed(&drawn, BUTTON, &hide);
        assert!(matches!(&sent[..], [WindowMessage::ToggleMembers]), "{name} open, the members toggle: {sent:?}");

        let drawn = shown(opened());
        let panel = control(&drawn, DIALOG, name);
        click(&drawn, LogicalPosition::new(panel.at.x - 40.0, panel.centre.y));
        let sent = said(&drawn);
        assert!(toggled(&sent, &CloseOver), "{name} open, a press on the call beside it: {sent:?}");

        let drawn = shown(opened());
        key(&drawn, Key::Escape);
        let sent = said(&drawn);
        assert!(toggled(&sent, &CloseOver), "{name} open, Escape: {sent:?}");
    }
}

/// Whether the call bar's Leave, on the stage past the rail and the pane, is offered with the pointer at `at`.
fn leave_offered(drawn: &mut Drawn, at: LogicalPosition) -> bool {
    hover(drawn, at);
    settle(drawn);
    leave_shown(drawn)
}

/// Whether the call bar's Leave, on the stage past the rail and the pane, is offered now.
fn leave_shown(drawn: &Drawn) -> bool {
    let past_the_pane = design::RAIL_WIDTH + design::PANE_WIDTH + 2.0 * design::BORDER_WIDTH;
    all(drawn, BUTTON, &word(Phrase::LeaveTheCall)).iter().any(|found| found.at.x > past_the_pane)
}

#[test]
fn a_call_bar_shown_only_while_wanted_comes_with_the_pointer_over_the_call() {
    let (width, height) = (SIZE.width as f32, SIZE.height as f32);
    let on_the_rail = LogicalPosition::new(20.0, height / 2.0);
    let stage = (design::RAIL_WIDTH + design::PANE_WIDTH + width - design::MEMBERS_WIDTH) / 2.0;
    let on_the_call = LogicalPosition::new(stage, height / 2.0);
    let mut drawn = shown(call(&["Ada", "Grace"]));
    assert!(leave_offered(&mut drawn, on_the_rail), "always shown by default");
    go(&mut drawn, WindowMessage::Look(choices::LookPick::View(choices::ViewPick::Controls)));
    assert!(!leave_offered(&mut drawn, on_the_rail), "gone with the pointer off the call");
    assert!(leave_offered(&mut drawn, on_the_call), "back with the pointer over it");
}

/// The first Tab in a window shows every bar there the pointer otherwise shows, until the pointer next moves; a screen's
/// own window is a window of its own, whose bar its own first Tab shows.
#[test]
fn the_first_tab_in_a_window_shows_its_hidden_bars_until_the_pointer_moves() {
    let on_the_rail = LogicalPosition::new(20.0, SIZE.height as f32 / 2.0);
    let mut drawn = shown(grace_out());
    go(&mut drawn, WindowMessage::Look(choices::LookPick::View(choices::ViewPick::Controls)));
    assert!(!leave_offered(&mut drawn, on_the_rail), "hidden with the pointer off the call");
    key(&drawn, Key::Tab);
    settle(&mut drawn);
    assert!(leave_shown(&drawn), "the first Tab shows it");
    let size = out_size();
    let close = word(Phrase::Close);
    let out_close = |drawn: &Drawn| {
        out_elements(drawn, size)
            .iter()
            .any(|found| found.element.accessible_role() == Some(BUTTON) && named(found) == close)
    };
    assert!(!out_close(&drawn), "the screen's own window walks on its own Tab");
    let along_the_rail = LogicalPosition::new(on_the_rail.x, on_the_rail.y + 40.0);
    assert!(!leave_offered(&mut drawn, along_the_rail), "the pointer moved: hidden again");
    let window = drawn.shown.pop_out().window();
    window.dispatch_event(WindowEvent::KeyPressed { text: Key::Tab.into() });
    window.dispatch_event(WindowEvent::KeyReleased { text: Key::Tab.into() });
    settle(&mut drawn);
    assert!(out_close(&drawn), "its own first Tab shows its bar");
    assert!(!leave_shown(&drawn), "and not the main window's");
}

/// The window's close asked during a call.
fn asked_quit() -> Window {
    let mut window = call(&["Ada", "Grace"]);
    window.update(WindowMessage::CloseAsked, now());
    window
}

#[test]
fn closing_during_a_call_asks_to_quit_naming_the_call() {
    let window = asked_quit();
    let channel = window.dialog().and_then(screens::Dialog::call).expect("the call's channel").to_string();
    let drawn = shown(window);
    assert!(shows(&drawn, DIALOG, "Quit Chatkord?"), "{:?}", labels(&drawn));
    let line = format!("Closing Chatkord leaves the call in {channel}.");
    assert!(texts(&drawn).contains(&line), "{:?}", texts(&drawn));
    let sent = pressed(&drawn, BUTTON, "Quit");
    assert!(matches!(&sent[..], [WindowMessage::Dialog(DialogMessage::Confirm)]), "{sent:?}");
}

#[test]
fn leaving_asks_the_password_and_says_a_wrong_one() {
    let mut window = asked(Pick::Leave);
    let id = first(&window);
    window.update(WindowMessage::Dialog(DialogMessage::Password(Secret::new("not it".into()))), now());
    window.update(WindowMessage::Dialog(DialogMessage::Confirm), now());
    let wrong = terms::LinkError::Refused(proto::chatkord_v1::ErrorCode::Unauthenticated);
    tell(&mut window, id, PlaceMessage::Session(screens::SessionMessage::LeaveAnswered(Err(wrong))));
    let drawn = shown(window);
    assert!(shows(&drawn, FIELD, &word(Phrase::PasswordLabel)), "{:?}", labels(&drawn));
    let found = texts(&drawn);
    assert!(found.contains(&word(Phrase::PasswordDoesntMatch)), "{found:?}");
    let line = "This deletes your account on Night Owls. To come back, you'll need a new invite.";
    assert!(found.contains(&line.to_string()), "{found:?}");
}

#[test]
fn the_add_dialog_shows_the_welcome_steps_with_cancel_and_escape_closes_it() {
    let mut window = listed(voices());
    window.update(WindowMessage::Add, now());
    assert!(window.add_dialog().is_some(), "the dialog is open");
    let drawn = shown(window);
    assert!(shows(&drawn, DIALOG, &word(Phrase::AddTitle)), "{:?}", labels(&drawn));
    assert!(shows(&drawn, BUTTON, &word(Phrase::Cancel)), "{:?}", labels(&drawn));
    assert!(shows(&drawn, BUTTON, &word(Phrase::Close)), "{:?}", labels(&drawn));
    // The first step has no step to go back to: Escape is the dialog's own, which closes it.
    key(&drawn, Key::Escape);
    let sent = said(&drawn);
    assert!(matches!(&sent[..], [WindowMessage::CloseAdd]), "{sent:?}");
}

#[test]
fn copying_writes_the_servers_address_to_the_clipboard() {
    let mut window = listed(voices());
    let id = first(&window);
    window.update(WindowMessage::Pick(id, Pick::Copy), now());
    assert_eq!(window.copying().map(|text| text.to_string()), Some("chat.example.invalid".to_string()));
    let drawn = Drawn::new(window, Scheme::Dark, SIZE);
    drop(drawn.draw());
    let sent = said(&drawn);
    assert!(matches!(&sent[..], [WindowMessage::Copied(Ok(()))]), "the window wrote it and said so: {sent:?}");
}

#[test]
fn a_deleted_accounts_panel_removes_the_server_and_a_new_password_can_be_signed_out_of() {
    let window = signed_out(CloseReason::AccountDeleted);
    let id = first(&window);
    let drawn = shown(window);
    let sent = pressed(&drawn, BUTTON, "Remove Night Owls from this device");
    assert!(matches!(&sent[..], [WindowMessage::Remove(at)] if *at == id), "{sent:?}");
}

/// The names of every element the window shows at `size`, in the order visited.
fn names_at(drawn: &Drawn, size: PhysicalSize) -> Vec<String> {
    elements(drawn, size).iter().map(named).filter(|name| !name.is_empty()).collect()
}

/// Whether some element the window shows at `size` is named `said`.
fn says_at(drawn: &Drawn, size: PhysicalSize, said: &str) -> bool {
    names_at(drawn, size).iter().any(|name| name == said)
}

/// The first element named `label` the window shows at `size`, of any role.
fn named_at(drawn: &Drawn, size: PhysicalSize, label: &str) -> Found {
    elements(drawn, size)
        .into_iter()
        .find(|found| named(found) == label)
        .unwrap_or_else(|| panic!("nothing named {label:?}; shown: {:#?}", names_at(drawn, size)))
}

/// A window tall enough for all of About Chatkord above its notices.
pub(crate) fn tall() -> PhysicalSize {
    PhysicalSize::new(1280, 1400)
}

/// The server's owner, holding every word, its `channels` listed and the toast that said so put away.
fn owned_with(channels: Vec<screens::Channel>) -> (Window, PlaceId) {
    let mut window = listed(channels);
    let id = first(&window);
    let grants = proto::rules::Grant::ALL.into_iter().collect();
    tell(
        &mut window,
        id,
        PlaceMessage::Session(screens::SessionMessage::Standing { place: proto::rules::Place::OWNER, grants }),
    );
    window.update(WindowMessage::Open(id), now());
    (window, id)
}

/// The server's owner, its three voice channels listed.
fn owner() -> (Window, PlaceId) {
    owned_with(voices())
}

/// Server settings › Overview at a server that offers its name and colour, as its owner: the picker open, or a name
/// typed.
fn overview_page(picking: bool, typed: Option<&str>) -> Window {
    let (mut window, id) = owner();
    let identity = terms::ServerIdentity { name: Some("Night Owls".into()), colour: None, picture: None };
    let greeted = screens::ServerMessage::Greeted { identity, limits: terms::FileLimits::default() };
    tell(&mut window, id, PlaceMessage::Server(greeted));
    window.update(WindowMessage::Pick(id, Pick::Page(screens::Page::Overview)), now());
    if let Some(typed) = typed {
        let name = screens::OverviewMessage::Name(typed.into());
        tell(&mut window, id, PlaceMessage::Page(screens::PageMessage::Overview(name)));
    }
    if picking {
        let colour = screens::OverviewMessage::Colour(Picking::Toggle);
        tell(&mut window, id, PlaceMessage::Page(screens::PageMessage::Overview(colour)));
    }
    window
}

#[test]
fn the_colour_picker_sends_the_point_a_drag_is_at_and_names_its_parts() {
    let drawn = shown(overview_page(true, None));
    let slider = AccessibleRole::Slider;
    assert!(shows(&drawn, slider, "Color and brightness"), "{:?}", labels(&drawn));
    assert!(shows(&drawn, slider, "Hue"), "{:?}", labels(&drawn));
    assert!(shows(&drawn, FIELD, "Hex"), "{:?}", labels(&drawn));
    let (area, hue) = (control(&drawn, slider, "Color and brightness"), control(&drawn, slider, "Hue"));
    let most_colour_and_light = LogicalPosition::new(area.at.x + area.size.width - 1.0, area.at.y + 1.0);
    dragged(&drawn, most_colour_and_light, &[]);
    let start = LogicalPosition::new(hue.at.x + 0.5, hue.centre.y);
    let third = LogicalPosition::new(hue.at.x + hue.size.width / 3.0, hue.centre.y);
    let past_the_strip = LogicalPosition::new(hue.at.x + hue.size.width * 2.0, hue.centre.y);
    dragged(&drawn, start, &[third, past_the_strip]);
    let picked: Vec<Picking> = said(&drawn)
        .into_iter()
        .filter_map(|each| match each {
            WindowMessage::At(
                _,
                PlaceMessage::Page(screens::PageMessage::Overview(screens::OverviewMessage::Colour(picking))),
            ) => Some(picking),
            _ => None,
        })
        .collect();
    let near = |got: f64, wanted: f64| (got - wanted).abs() < 0.02;
    assert!(matches!(picked[0], Picking::Area { x, y } if near(x, 1.0) && near(y, 0.0)), "{picked:?}");
    assert!(matches!(picked[1], Picking::Hue(x) if near(x, 0.0)), "{picked:?}");
    assert!(matches!(picked[2], Picking::Hue(x) if near(x, 1.0 / 3.0)), "{picked:?}");
    assert!(matches!(picked[3], Picking::Hue(x) if near(x, 1.0)), "{picked:?}");
}

#[test]
fn the_colour_picker_hangs_its_whole_card_from_the_swatch_inside_the_window() {
    let size = PhysicalSize::new(SIZE.width, 2600);
    let mut drawn = drawn_in(roles_page(true), Scheme::Dark, size);
    let open = word(Phrase::ColourOpen);
    for message in pressed(&drawn, BUTTON, &open) {
        go(&mut drawn, message);
    }
    let (swatch, area) =
        (control(&drawn, BUTTON, &open), control(&drawn, AccessibleRole::Slider, &word(Phrase::ColourArea)));
    let room = screens::frame::Room { width: size.width as f32, height: size.height as f32 };
    let edge = screens::viewport::Viewport::first(room, screens::viewport::Input::Pointer).overlay_edge();
    let left = swatch.at.x.min(room.width - edge - design::COLOUR_POPOVER_WIDTH);
    assert!(near(area.at.x, left + design::COLOUR_POPOVER_PAD), "{:?} from {:?}", area.at, swatch.at);
    assert!(near(area.size.width, design::COLOUR_POPOVER_WIDTH - 2.0 * design::COLOUR_POPOVER_PAD), "{:?}", area.size);
}

fn appearance_page() -> Window {
    let mut window = listed(voices());
    window.update(WindowMessage::OpenDevice(screens::DevicePage::Appearance), now());
    window
}

fn notifications_page() -> Window {
    let mut window = listed(voices());
    window.update(WindowMessage::OpenDevice(screens::DevicePage::Notifications), now());
    window
}

/// Settings › Desktop on a system that offers it, as it comes: not at sign-in, so Start in the system tray
/// waits.
fn startup_page() -> Window {
    let remembered =
        choices::Remembered { startup: Some(choices::Startup::default()), ..choices::Remembered::default() };
    let mut window = listed(voices()).remembering(remembered, std::collections::BTreeMap::new());
    window.update(WindowMessage::OpenDevice(screens::DevicePage::Desktop), now());
    window
}

/// The same page with the tray icon switched off: the switches that need it are off and unusable.
fn startup_page_without_tray_icon() -> Window {
    let mut window = startup_page();
    window.update(WindowMessage::ToggleTrayIcon, now());
    window.update(WindowMessage::TrayShown(choices::Tray::Hidden), now());
    window
}

/// A page opens at its top, whatever the page before it was scrolled to: Desktop after Voice & video scrolled to its
/// end shows its switches.
#[test]
fn a_settings_page_opens_at_its_top_after_a_page_scrolled_down() {
    let size = PhysicalSize::new(1280, 500);
    let mut drawn = sized(startup_page(), size, false);
    go(&mut drawn, WindowMessage::OpenDevice(screens::DevicePage::VoiceAndVideo));
    let at = slint::LogicalPosition::new(size.width as f32 * 0.6, size.height as f32 * 0.7);
    let echo = |drawn: &Drawn| {
        reachable(drawn, size).into_iter().find(|found| named(found) == "Input device").map(|found| found.at.y)
    };
    let before = echo(&drawn).expect("Input device shows at first");
    for _ in 0..40 {
        drawn.shown.component().window().dispatch_event(slint::platform::WindowEvent::PointerMoved { position: at });
        ui::headless::wheeled(drawn.shown.component(), at, -120.0);
        ui::headless::wait(std::time::Duration::from_millis(400));
    }
    settle(&mut drawn);
    assert!(echo(&drawn).is_none_or(|y| y < before - 100.0), "Voice & video scrolled down from {before}");
    go(&mut drawn, WindowMessage::OpenDevice(screens::DevicePage::Desktop));
    let switches: Vec<_> =
        reachable(&drawn, size).into_iter().filter(|found| found.element.accessible_role() == Some(SWITCH)).collect();
    assert!(!switches.is_empty(), "Desktop shows its switches");
    for found in switches {
        assert!(
            found.at.y >= 0.0 && found.at.y + found.size.height <= size.height as f32,
            "{} at {:?}",
            named(&found),
            found.at
        );
    }
}

fn zoom_picks(messages: &[WindowMessage]) -> Vec<choices::ZoomPick> {
    let zoom = |each: &WindowMessage| match each {
        WindowMessage::Look(choices::LookPick::Zoom(step)) => Some(*step),
        _ => None,
    };
    messages.iter().filter_map(zoom).collect()
}

fn account_named(typed: Option<&str>) -> Window {
    let mut window = listed(voices());
    let id = first(&window);
    tell(&mut window, id, PlaceMessage::Page(screens::PageMessage::OpenAccount(screens::AccountPage::Profile)));
    if let Some(typed) = typed {
        let typed = screens::ProfileMessage::DisplayName(typed.into());
        tell(&mut window, id, PlaceMessage::Page(screens::PageMessage::Profile(typed)));
    }
    window
}

#[test]
fn the_zoom_keys_send_their_picks() {
    use choices::ZoomPick::{In, Out, Reset};
    let drawn = shown(appearance_page());
    for keys in ["=", "+", "-", "0"] {
        chord(&drawn, Key::Control, keys);
    }
    let picked = said(&drawn);
    assert_eq!(zoom_picks(&picked), [In, In, Out, Reset], "{picked:?}");
}

/// Whether `messages` hold the name field's typing.
fn typed_into_the_name(messages: &[WindowMessage]) -> bool {
    messages.iter().any(|each| {
        matches!(
            each,
            WindowMessage::At(
                _,
                PlaceMessage::Page(screens::PageMessage::Profile(screens::ProfileMessage::DisplayName(_)))
            )
        )
    })
}

#[test]
fn the_zoom_keys_work_in_a_field_and_type_nothing() {
    let drawn = shown(account_named(None));
    click(&drawn, control(&drawn, FIELD, "Display name").centre);
    drop(said(&drawn));
    chord(&drawn, Key::Control, "-");
    let picked = said(&drawn);
    assert_eq!(zoom_picks(&picked), [choices::ZoomPick::Out], "{picked:?}");
    assert!(!typed_into_the_name(&picked), "nothing is typed: {picked:?}");
}

#[test]
fn ctrl_f_focuses_the_header_s_search_from_a_page_of_the_server() {
    let mut window = listed(voices());
    let id = first(&window);
    tell(&mut window, id, PlaceMessage::Server(screens::ServerMessage::Serves(screens::Served::read(&[]))));
    let mut drawn = shown(window);
    let name =
        named_along_the_top(&drawn, SIZE).into_iter().find(|name| name.starts_with("Search")).expect("the search");
    assert!(!focus_on(&drawn, FIELD, &name));
    chord(&drawn, Key::Control, "f");
    settle(&mut drawn);
    assert!(focus_on(&drawn, FIELD, &name), "{name}");
}

#[test]
fn the_search_ctrl_f_focuses_takes_what_is_typed_next() {
    let mut window = listed(voices());
    let id = first(&window);
    tell(&mut window, id, PlaceMessage::Server(screens::ServerMessage::Serves(screens::Served::read(&[]))));
    let mut drawn = shown(window);
    chord(&drawn, Key::Control, "f");
    settle(&mut drawn);
    typed(&drawn, "d");
    let sent = said(&drawn);
    let searched = sent.iter().any(|each| {
        matches!(each, WindowMessage::At(_, PlaceMessage::Search(screens::SearchMessage::Type(typed))) if typed == "d")
    });
    assert!(searched, "{sent:?}");
    key(&drawn, Key::Return);
    let sent = said(&drawn);
    let ran =
        sent.iter().any(|each| matches!(each, WindowMessage::At(_, PlaceMessage::Search(screens::SearchMessage::Run))));
    assert!(ran, "Enter runs it: {sent:?}");
}

/// The results stand in the members' place, not over the window: the field keeps its keys, and Escape in it clears the
/// search, which closes the column.
#[test]
fn the_results_column_leaves_the_field_its_keys_and_escape_clears_the_search() {
    let mut window = listed(voices());
    let id = first(&window);
    tell(&mut window, id, PlaceMessage::Server(screens::ServerMessage::Serves(screens::Served::read(&[]))));
    let mut drawn = shown(window);
    chord(&drawn, Key::Control, "f");
    settle(&mut drawn);
    typed(&drawn, "d");
    key(&drawn, Key::Return);
    drawn.window.update(WindowMessage::Tick, now());
    for message in said(&drawn) {
        go(&mut drawn, message);
    }
    key(&drawn, Key::Escape);
    let sent = said(&drawn);
    assert!(
        sent.iter()
            .any(|each| matches!(each, WindowMessage::At(_, PlaceMessage::Search(screens::SearchMessage::Clear)))),
        "{sent:?}"
    );
}

/// An administrator in a call with Bo, a member, who is listed at his rank, on a server that offers a deafen.
fn moderating() -> Window {
    moderating_held(choices::Held::default())
}

/// As [`moderating`], with Bo held so for everyone.
fn moderating_held(held: choices::Held) -> Window {
    let mut window = call(&["Ada Lovelace", "Bo"]);
    let id = first(&window);
    let grants = proto::rules::Grant::ALL.into_iter().collect();
    tell(
        &mut window,
        id,
        PlaceMessage::Session(screens::SessionMessage::Standing { place: harness::ADMIN_PLACE, grants }),
    );
    let served = screens::Served::read(&[]).offering(&[proto::chatkord_v1::Feature::ModeratorDeafen]);
    tell(&mut window, id, PlaceMessage::Server(screens::ServerMessage::Serves(served)));
    for channel in voices() {
        let standing = screens::ChannelStanding { grants, read: 0, unread: 0, mentions: 0 };
        let message = screens::LobbyMessage::Standing { channel_id: channel.id, standing };
        tell(&mut window, id, PlaceMessage::Lobby(message));
    }
    window.update(WindowMessage::Open(id), now());
    let person = |user_id: &str, name: &str, place| screens::Occupant {
        user_id: harness::member(user_id),
        colour: None,
        name: name.into(),
        state: choices::State::default(),
        sharing: false,
        camera: false,
        held: choices::Held::default(),
        listener: false,
        place,
    };
    let people = vec![
        person("ada lovelace", "Ada Lovelace", harness::ADMIN_PLACE),
        screens::Occupant { held, ..person("bo", "Bo", proto::rules::Place::BOTTOM) },
    ];
    let occupancy = screens::LobbyMessage::Occupancy { channel_id: harness::channel_id("a"), people };
    tell(&mut window, id, PlaceMessage::Lobby(occupancy));
    window
}

/// Pressing Bo's tile opens what the administrator may do to him.
fn person_menu_open() -> Window {
    let mut window = moderating();
    let id = first(&window);
    window.update(WindowMessage::Person(id, harness::member("bo"), screens::PersonFrom::Card), now());
    window
}

/// Bo's popover while he is muted and deafened for everyone: each offers its undo.
fn person_menu_held() -> Window {
    let mut window = moderating_held(choices::Held { muted: true, deafened: true });
    let id = first(&window);
    window.update(WindowMessage::Person(id, harness::member("bo"), screens::PersonFrom::Card), now());
    window
}

/// Bo is muted for everyone: Bo's tile says it in words, and the stage says why.
fn held_in_call() -> Window {
    let mut window = moderating();
    let id = first(&window);
    let started = RoomEvent::Started { user_id: harness::member("bo"), track: Track::Microphone };
    tell(&mut window, id, PlaceMessage::Call(screens::CallMessage::Room(started)));
    let held = RoomEvent::Held { user_id: harness::member("bo"), held: choices::Held { muted: true, deafened: false } };
    tell(&mut window, id, PlaceMessage::Call(screens::CallMessage::Room(held)));
    window
}

/// An administrator took this account out of the call: it says so and may join again.
fn taken_out() -> Window {
    let mut window = call(&["Ada Lovelace", "Bo"]);
    let id = first(&window);
    let end = End::Closed(Some(CloseReason::TakenOut));
    tell(&mut window, id, PlaceMessage::Call(screens::CallMessage::Room(RoomEvent::Ended(end))));
    window
}

/// Taken out of the call while the Appearance page was open over it: the page says so.
fn taken_out_under_a_page() -> Window {
    let mut window = call(&["Ada Lovelace", "Bo"]);
    let id = first(&window);
    window.update(WindowMessage::OpenDevice(screens::DevicePage::Appearance), now());
    let end = End::Closed(Some(CloseReason::TakenOut));
    tell(&mut window, id, PlaceMessage::Call(screens::CallMessage::Room(RoomEvent::Ended(end))));
    window
}

/// What the toast saying `sentence` sends when pressed.
fn toast_pressed(drawn: &Drawn, sentence: &str) -> Vec<WindowMessage> {
    click(drawn, control(drawn, BUTTON, sentence).centre);
    said(drawn).into_iter().filter(|sent| !matches!(sent, WindowMessage::HoldToast(_))).collect()
}

#[test]
fn a_call_ended_under_a_settings_page_says_so_there() {
    let drawn = shown(taken_out_under_a_page());
    assert!(shows(&drawn, BUTTON, "An admin took you out of Booth."), "{:?}", labels(&drawn));
    assert!(shows(&drawn, TEXT, "Appearance"), "the page stays: {:?}", labels(&drawn));
    let sent = toast_pressed(&drawn, "An admin took you out of Booth.");
    assert!(matches!(&sent[..], [WindowMessage::ToastAct]), "{sent:?}");
    for scheme in Scheme::ALL {
        drawn_in(taken_out_under_a_page(), scheme, REFERENCE).matches_part(
            &Part::control(BUTTON, "An admin took you out of Booth."),
            &named_in("app-call-ended-under-a-page", scheme),
        );
    }
}

/// Book club open while the call is in Booth on Night Owls, then taken out there when `taken`.
fn in_call_elsewhere(taken: bool) -> Window {
    let mut window = call(&["Ada Lovelace", "Bo"]);
    let id = first(&window);
    let books = window.places()[1].id();
    window.update(WindowMessage::Open(books), now());
    if taken {
        let end = End::Closed(Some(CloseReason::TakenOut));
        tell(&mut window, id, PlaceMessage::Call(screens::CallMessage::Room(RoomEvent::Ended(end))));
    }
    window
}

#[test]
fn a_call_on_another_server_is_marked_in_the_rail_and_its_end_is_said_on_the_open_one() {
    let drawn = shown(in_call_elsewhere(false));
    assert!(shows(&drawn, ITEM, "Night Owls, voice activity"), "{:?}", labels(&drawn));
    assert!(shows(&drawn, ITEM, "Book club, selected"), "{:?}", labels(&drawn));
    assert!(
        shows(&drawn, BUTTON, &word(Phrase::Disconnect)),
        "the user panel keeps the call card: {:?}",
        labels(&drawn)
    );
    let owls = first(&drawn.window);
    let mutes_in = |drawn: &Drawn| {
        ["Mute", "Mute microphone"].iter().flat_map(|label| all(drawn, BUTTON, label)).collect::<Vec<_>>()
    };
    let mutes = mutes_in(&drawn).len();
    let mut calls = 0;
    for nth in 0..mutes {
        let mut drawn = shown(in_call_elsewhere(false));
        click(&drawn, mutes_in(&drawn)[nth].centre);
        // The call is asked to mute; it says it is muted only once the call's engine has done it.
        let asked: Vec<Ask> =
            said(&drawn).into_iter().flat_map(|message| drawn.window.update(message, now())).collect();
        let reached = asked
            .iter()
            .any(|ask| matches!(ask, Ask::At(at, PlaceAsk::Call(screens::Control::Mute(true))) if *at == owls));
        calls += usize::from(reached);
    }
    assert_eq!(calls, 1, "mute is the call's, not the next call's");

    let drawn = shown(in_call_elsewhere(true));
    assert!(shows(&drawn, BUTTON, "An admin took you out of Booth on Night Owls."), "{:?}", labels(&drawn));
    assert!(shows(&drawn, ITEM, "Night Owls"), "the mark goes with the call: {:?}", labels(&drawn));
    let sent = toast_pressed(&drawn, "An admin took you out of Booth on Night Owls.");
    assert!(matches!(&sent[..], [WindowMessage::ToastAct]), "{sent:?}");
    for scheme in Scheme::ALL {
        drawn_in(in_call_elsewhere(false), scheme, REFERENCE)
            .matches_part(&rail_and_panel(), &named_in("app-call-elsewhere-mark", scheme));
        drawn_in(in_call_elsewhere(true), scheme, REFERENCE).matches_part(
            &Part::control(BUTTON, "An admin took you out of Booth on Night Owls."),
            &named_in("app-call-ended-elsewhere", scheme),
        );
    }
}

/// A call whose microphone fell back to another device: the stage says so under its header, and the tiles are what is
/// left.
fn stage_notice() -> Window {
    let mut window = call(&["Ada Lovelace", "Grace Hopper", "Μαργαρίτα"]);
    let id = first(&window);
    let said = words::Sentence::SoundGone { was: "Headset".into(), now: Some("Desk".into()) };
    tell(&mut window, id, PlaceMessage::Call(screens::CallMessage::Notice(screens::Subject::Microphone, said)));
    window
}

/// A call, and a confirmation said at the foot of the content area, above the call bar.
fn toast_in_call() -> Window {
    let mut window = call(&["Ada Lovelace", "Grace Hopper"]);
    let id = first(&window);
    window.update(WindowMessage::Pick(id, Pick::Copy), now());
    window.update(WindowMessage::Copied(Ok(())), now());
    window
}

/// The members page, where giving the admin role was refused: the page says so above its list.
fn members_refused() -> Window {
    let mut window = members_page(true);
    let id = first(&window);
    let answer = Err(terms::LinkError::Refused(proto::chatkord_v1::ErrorCode::NotAuthorized));
    tell(&mut window, id, PlaceMessage::Page(screens::PageMessage::RoleSet { name: "Bo".into(), answer }));
    window
}

/// Settings › Voice and video, where the engine said the saved headset was not there.
fn voice_settings_noticed() -> Window {
    let mut window = voice_settings(false);
    let said = words::Sentence::SoundGone { was: "Headset".into(), now: Some("Default".into()) };
    window.update(WindowMessage::Probed(screens::ProbeHeard::Notice(screens::Subject::Microphone, said)), now());
    window
}

/// A device a test picked, known by one word for both its id and its name.
fn picked(name: &str) -> choices::Picked {
    choices::Picked { id: name.into(), label: name.into() }
}

/// Settings › Voice and video, as the headset in use (or, with `away`, the default standing in for a saved microphone
/// that is unplugged), with the microphone loud.
fn voice_settings(away: bool) -> Window {
    let remembered = choices::Remembered {
        startup: None,
        microphone: Some(picked(if away { "Studio microphone" } else { "Headset" })),
        speaker: Some(picked("Headset")),
        next_call: choices::State::default(),
        share: choices::ShareQuality::default(),
        look: choices::Look::default(),
        event_sounds: choices::EventSounds::On,
        message_sounds: choices::MessageSounds::On,
        popups: choices::Popups::On,
        processing: choices::VoiceProcessing::default(),
        camera: choices::CameraSettings::default(),
        language: None,
        auto_update: choices::AutoUpdate::On,
        emoji: choices::EmojiPicks::default(),
        rail: choices::Arrangement::default(),
    };
    let mut window = listed(voices()).remembering(remembered, std::collections::BTreeMap::new());
    window.update(WindowMessage::OpenDevice(screens::DevicePage::VoiceAndVideo), now());
    let mut heard = sound();
    if away {
        heard.microphone = None;
    }
    window.update(WindowMessage::Probed(screens::ProbeHeard::Sound(heard)), now());
    window.update(WindowMessage::Probed(screens::ProbeHeard::Loudness(-29)), now());
    let cameras = ["Built-in camera", "USB camera"]
        .map(|name| screens::ListedCamera {
            camera: screens::Listed { asked: Some(name.into()), label: name.into() },
            sixty_at: Vec::new(),
        })
        .into();
    window.update(WindowMessage::Probed(screens::ProbeHeard::Cameras(Ok(cameras))), now());
    window
}

/// The profile, its colour picker open when `picking`.
fn profile_colour(picking: bool) -> Window {
    let mut window = listed(voices());
    let id = first(&window);
    let greeted = screens::ServerMessage::Greeted {
        identity: terms::ServerIdentity::default(),
        limits: terms::FileLimits::default(),
    };
    tell(&mut window, id, PlaceMessage::Server(greeted));
    tell(&mut window, id, PlaceMessage::Page(screens::PageMessage::OpenAccount(screens::AccountPage::Profile)));
    if picking {
        let toggle = screens::colour::Message::Toggle;
        tell(&mut window, id, PlaceMessage::Page(screens::PageMessage::ProfileColour(toggle)));
        let typed = screens::colour::Message::Typed("#5AA9FF".into());
        tell(&mut window, id, PlaceMessage::Page(screens::PageMessage::ProfileColour(typed)));
    }
    window
}

#[test]
fn the_profile_offers_a_colour_beside_the_picture_in_it() {
    let drawn = shown(profile_colour(false));
    assert!(shows(&drawn, BUTTON, "Accent color"), "{:?}", labels(&drawn));
    let sent = pressed(&drawn, BUTTON, "Accent color");
    assert!(
        matches!(
            &sent[..],
            [WindowMessage::At(
                _,
                PlaceMessage::Page(screens::PageMessage::ProfileColour(screens::colour::Message::Toggle))
            )]
        ),
        "{sent:?}"
    );
    for (picking, name) in [(false, "closed"), (true, "picking")] {
        for scheme in Scheme::ALL {
            drawn_in(profile_colour(picking), scheme, TALL).matches_part(
                &Part::component("AccentColorPart"),
                &named_in(&format!("profile-colour-{name}"), scheme),
            );
        }
    }
}

/// The server would not take the name typed.
fn profile_refused() -> Window {
    let mut window = account_named(Some("Countess"));
    let id = first(&window);
    window.update(WindowMessage::Unsaved(screens::UnsavedMessage::Save), now());
    let refused = terms::LinkError::Refused(proto::chatkord_v1::ErrorCode::InvalidRequest);
    let answer = screens::PageMessage::Saved { form: screens::Form::Profile, answer: Err(refused) };
    tell(&mut window, id, PlaceMessage::Page(answer));
    window
}

/// The account page of a member.
fn account_page() -> Window {
    let mut window = listed(voices());
    let id = first(&window);
    tell(&mut window, id, PlaceMessage::Page(screens::PageMessage::OpenAccount(screens::AccountPage::Account)));
    window
}

fn type_into(window: &mut Window, field: screens::Field, said: &str) {
    let id = first(window);
    let message = screens::AccountMessage::Typed(field, Secret::new(said.into()));
    tell(window, id, PlaceMessage::Page(screens::PageMessage::Account(message)));
}

/// Change password open, empty or filled in ready to save.
fn password_form(filled: bool) -> Window {
    let mut window = account_page();
    let id = first(&window);
    tell(&mut window, id, PlaceMessage::Page(screens::PageMessage::Account(screens::AccountMessage::Change)));
    if filled {
        type_into(&mut window, screens::Field::Current, "evening games with friends");
        type_into(&mut window, screens::Field::New, "another correct phrase entirely");
        type_into(&mut window, screens::Field::Again, "another correct phrase entirely");
    }
    window
}

/// The server said the current password is not the account's.
fn password_wrong() -> Window {
    let mut window = password_form(true);
    let id = first(&window);
    tell(&mut window, id, PlaceMessage::Page(screens::PageMessage::Account(screens::AccountMessage::Save)));
    let wrong = terms::LinkError::Refused(proto::chatkord_v1::ErrorCode::Unauthenticated);
    tell(&mut window, id, PlaceMessage::Page(screens::PageMessage::PasswordChanged(Err(wrong))));
    window
}

#[test]
fn the_account_page_types_the_name_others_see_and_saves_it_from_the_unsaved_bar() {
    let drawn = shown(account_named(None));
    assert!(
        shows(&drawn, TEXT, "Profile"),
        "the profile page, reached by the account's own button: {:?}",
        labels(&drawn)
    );
    assert_eq!(checked(&drawn, RADIO, "Account"), Some(false), "{:?}", labels(&drawn));
    assert!(shows(&drawn, BUTTON, &word(Phrase::Close)), "{:?}", labels(&drawn));
    assert!(!shows(&drawn, BUTTON, &word(Phrase::SaveChanges)), "nothing to save yet: {:?}", labels(&drawn));
    click(&drawn, control(&drawn, FIELD, "Display name").centre);
    typed(&drawn, "Countess");
    let sent = said(&drawn);
    assert!(
        sent.iter().any(|each| matches!(each,
            WindowMessage::At(_, PlaceMessage::Page(screens::PageMessage::Profile(screens::ProfileMessage::DisplayName(typed)))) if typed.ends_with('s'))),
        "{sent:?}"
    );
    let drawn = shown(account_named(Some("Countess")));
    assert!(shows(&drawn, TEXT, &word(Phrase::UnsavedChanges)), "{:?}", labels(&drawn));
    assert!(!shows(&drawn, BUTTON, &word(Phrase::Close)), "no Close while the bar shows: {:?}", labels(&drawn));
    let sent = pressed(&drawn, BUTTON, &word(Phrase::SaveChanges));
    assert!(matches!(&sent[..], [WindowMessage::Unsaved(screens::UnsavedMessage::Save)]), "{sent:?}");
}

/// The window's one cog, if it draws one: the user panel's button named User settings.
fn cog_in(drawn: &Drawn) -> Option<Found> {
    let mut cogs = all(drawn, BUTTON, &word(Phrase::UserSettings));
    assert!(cogs.len() <= 1, "one way into the settings");
    cogs.pop()
}

#[test]
fn the_user_panels_cog_opens_settings() {
    let mut drawn = shown(listed(voices()));
    let cog = cog_in(&drawn).expect("the user panel's cog");
    let room = screens::frame::Room { width: SIZE.width as f32, height: SIZE.height as f32 };
    let panel = drawn.window.frame(room).panel.expect("a user panel over the rail and the pane");
    assert!(
        cog.at.x >= panel.x && cog.at.x + cog.size.width <= panel.x + panel.width,
        "in the user panel over the rail and the pane: {:?} {panel:?}",
        cog.at
    );
    let foot = SIZE.height as f32 - panel.bottom;
    assert!(
        cog.at.y >= foot - panel.height && cog.at.y + cog.size.height <= foot,
        "in the panel floated at the window's foot: {:?} {panel:?}",
        cog.at
    );
    let sent = pressed(&drawn, BUTTON, &word(Phrase::UserSettings));
    assert!(matches!(&sent[..], [WindowMessage::Shortcut(screens::Shortcut::Settings)]), "{sent:?}");
    go(&mut drawn, WindowMessage::Shortcut(screens::Shortcut::Settings));
    assert_eq!(
        drawn.window.open().map(screens::Place::panel),
        Some(screens::Panel::Account),
        "the signed-in server's own page first"
    );

    let mut window = launched(1);
    window.update(WindowMessage::Open(window.places()[1].id()), now());
    window.update(WindowMessage::OpenSettings, now());
    assert_eq!(window.device(), Some(screens::DevicePage::Appearance), "Book club is still connecting");
    let drawn = shown(window);
    assert!(shows(&drawn, TEXT, "Appearance"), "{:?}", labels(&drawn));
    assert!(!shows(&drawn, RADIO, "Profile"), "no account to show: {:?}", labels(&drawn));
    assert!(cog_in(&drawn).is_none(), "the window behind settings is a still picture: no cog to press");
}

#[test]
fn the_user_panels_cog_shows_whatever_the_servers_state_and_opens_this_devices_pages() {
    let drawn = shown(Window::launch(Vec::new(), None, Instant::now()).0);
    assert!(cog_in(&drawn).is_none(), "no server added: no account for the panel to stand for");
    let drawn = shown(launched(0));
    assert!(cog_in(&drawn).is_some(), "no server signed in: the panel stands for the account it remembers");
    let mut window = launched(0);
    window.update(WindowMessage::OpenSettings, now());
    let drawn = shown(window);
    assert!(shows(&drawn, TEXT, "Appearance"), "{:?}", labels(&drawn));
    assert_eq!(checked(&drawn, RADIO, "Appearance"), Some(true), "{:?}", labels(&drawn));
    for page in ["Voice & video", "Notifications", "Advanced"] {
        assert_eq!(checked(&drawn, RADIO, page), Some(false), "{page}: {:?}", labels(&drawn));
    }
    for page in ["Profile", "Account"] {
        assert!(!shows(&drawn, RADIO, page), "no account to show: {:?}", labels(&drawn));
    }
    let drawn = shown(listed(voices()));
    assert!(cog_in(&drawn).is_some(), "a signed-in server: the panel's cog is there");
    let mut connecting = launched(1);
    connecting.update(WindowMessage::Open(connecting.places()[1].id()), now());
    let drawn = shown(connecting);
    assert!(cog_in(&drawn).is_some(), "the server still connecting: the cog is there whatever its state");
}

/// A call that could not be had leaves the user panel's row as it was, with no card over it.
#[test]
fn a_failed_join_leaves_the_user_row_alone() {
    let mut window = call(&["Ada", "Grace"]);
    let id = first(&window);
    let before = shown(call(&["Ada", "Grace"]));
    assert!(shows(&before, BUTTON, &word(Phrase::Disconnect)), "the card while joined: {:?}", labels(&before));
    let unreached = End::Unreached(terms::LinkError::Connect);
    tell(&mut window, id, PlaceMessage::Call(screens::CallMessage::Room(RoomEvent::Ended(unreached))));
    let drawn = shown(window);
    assert!(
        all(&drawn, BUTTON, &word(Phrase::AudioProcessingFocused)).is_empty(),
        "no call card once the call ended: {:?}",
        labels(&drawn)
    );
    assert!(shows(&drawn, BUTTON, &word(Phrase::MuteMicrophone)), "the row stays: {:?}", labels(&drawn));
    assert!(shows(&drawn, BUTTON, &word(Phrase::UserSettings)), "{:?}", labels(&drawn));
}

#[test]
fn the_account_page_names_its_actions_and_its_password_form_saves_only_when_ready() {
    let drawn = shown(account_page());
    assert_eq!(checked(&drawn, RADIO, "Account"), Some(true), "{:?}", labels(&drawn));
    assert_eq!(checked(&drawn, RADIO, "Voice & video"), Some(false), "{:?}", labels(&drawn));
    let close = word(Phrase::Close);
    for said in ["Change password", "Delete account", "Sign out", close.as_str()] {
        assert!(shows(&drawn, BUTTON, said), "{said}: {:?}", labels(&drawn));
    }
    key(&drawn, Key::Escape);
    let closed = said(&drawn);
    assert!(
        matches!(&closed[..], [WindowMessage::At(_, PlaceMessage::Page(screens::PageMessage::CloseAccount))]),
        "{closed:?}"
    );

    let drawn = shown(password_form(false));
    let save = word(Phrase::SavePasswordAction);
    let sent = pressed(&drawn, BUTTON, &save);
    assert!(sent.is_empty(), "nothing typed: Save asks nothing: {sent:?}");
    let drawn = shown(password_form(true));
    let saved = pressed(&drawn, BUTTON, &save);
    assert!(
        matches!(
            &saved[..],
            [WindowMessage::At(_, PlaceMessage::Page(screens::PageMessage::Account(screens::AccountMessage::Save)))]
        ),
        "{saved:?}"
    );
}

#[test]
fn the_password_dialog_says_why_and_closes_on_escape() {
    let drawn = shown(password_wrong());
    assert!(shows(&drawn, DIALOG, "Change password"), "{:?}", labels(&drawn));
    let found = names_at(&drawn, SIZE);
    for line in [
        word(Phrase::ChangePasswordLine),
        "That password doesn't match.".to_string(),
        word(Phrase::LongEnough),
        word(Phrase::Matches),
    ] {
        assert!(found.contains(&line), "{line}: {found:?}");
    }
    key(&drawn, Key::Escape);
    let sent = said(&drawn);
    assert!(
        sent.iter().any(|each| matches!(
            each,
            WindowMessage::At(_, PlaceMessage::Page(screens::PageMessage::Account(screens::AccountMessage::Cancel)))
        )),
        "{sent:?}"
    );
}

/// Who is in a voice room, by their names: the count a page shows is theirs.
fn occupants(names: &[&str]) -> Vec<screens::Occupant> {
    names
        .iter()
        .map(|name| screens::Occupant {
            user_id: harness::member_named(name),
            colour: None,
            name: (*name).into(),
            state: choices::State::default(),
            sharing: false,
            camera: false,
            held: choices::Held::default(),
            listener: false,
            place: proto::rules::Place::BOTTOM,
        })
        .collect()
}

/// The owner of Night Owls, with two people in the Lounge's call.
fn owner_with_calls() -> Window {
    let (mut window, id) = owner();
    let people = occupants(&["Bo", "Cy"]);
    let occupancy = screens::LobbyMessage::Occupancy { channel_id: harness::channel_id("b"), people };
    tell(&mut window, id, PlaceMessage::Lobby(occupancy));
    window
}

/// The owner's pane with two messages unread in #general, three mentions in #news, where someone is writing, and three
/// in the voice channel b's chat.
fn owner_with_unread() -> Window {
    let (mut window, id) = owner();
    let text = ["general", "news"].map(|name| screens::TextChannel {
        id: harness::channel_id(name),
        name: name.into(),
        timeline: harness::timeline_id(name),
        revision: 0,
        topic: None,
    });
    let list = harness::in_chat(screens::ChannelList {
        text: text.to_vec(),
        voice: voices(),
        ..screens::ChannelList::default()
    });
    tell(&mut window, id, PlaceMessage::Lobby(screens::LobbyMessage::Channels(Ok(Box::new(list)))));
    let grants = proto::rules::Grant::ALL.into_iter().collect();
    for (channel, unread, mentions) in [("general", 2, 0), ("news", 3, 3), ("b", 3, 3)] {
        let standing = screens::ChannelStanding { grants, read: 0, unread, mentions };
        let message = screens::LobbyMessage::Standing { channel_id: harness::channel_id(channel), standing };
        tell(&mut window, id, PlaceMessage::Lobby(message));
    }
    let typing = screens::DiscussionMessage::Typing {
        timeline: harness::timeline_id("news"),
        users: vec![harness::member("bo")],
    };
    tell(&mut window, id, PlaceMessage::Discussion(typing));
    window
}

/// The owner's pane with limits on the three voice channels: the Booth empty of five, the Lounge two of eight, and
/// the last, with the long name, four of ninety-nine.
fn owner_with_limits() -> Window {
    let limited =
        |channel: screens::Channel, limit| screens::Channel { limit: proto::rules::VoiceLimit::of(limit), ..channel };
    let [booth, lounge, long] = <[screens::Channel; 3]>::try_from(voices()).expect("three");
    let (mut window, id) = owned_with(vec![limited(booth, 5), limited(lounge, 8), limited(long, 99)]);
    for (channel, names) in [("b", &["Bo", "Cy"][..]), ("c", &["Ada", "Bo", "Cy", "Di"][..])] {
        let occupancy =
            screens::LobbyMessage::Occupancy { channel_id: harness::channel_id(channel), people: occupants(names) };
        tell(&mut window, id, PlaceMessage::Lobby(occupancy));
    }
    window
}

/// The owner's pane over thirty text channels, one unread near the top, one with a mention near the foot and one
/// unread past it, none open.
fn owner_with_many() -> Window {
    let (mut window, id) = owner();
    let text = (1..=30).map(|at| screens::TextChannel {
        id: harness::channel_id(&format!("ch-{at:02}")),
        name: format!("ch-{at:02}"),
        timeline: harness::timeline_id(&format!("ch-{at:02}")),
        revision: 0,
        topic: None,
    });
    let list = harness::in_chat(screens::ChannelList {
        text: text.collect(),
        voice: voices(),
        ..screens::ChannelList::default()
    });
    tell(&mut window, id, PlaceMessage::Lobby(screens::LobbyMessage::Channels(Ok(Box::new(list)))));
    let grants = proto::rules::Grant::ALL.into_iter().collect();
    for (channel, unread, mentions) in [("ch-03", 4, 0), ("ch-27", 2, 0), ("ch-28", 3, 2)] {
        let standing = screens::ChannelStanding { grants, read: 0, unread, mentions };
        let message = screens::LobbyMessage::Standing { channel_id: harness::channel_id(channel), standing };
        tell(&mut window, id, PlaceMessage::Lobby(message));
    }
    window
}

#[test]
fn a_voice_channel_with_a_limit_shows_its_count_in_two_cells_until_its_buttons_take_the_place() {
    let mut drawn = shown(owner_with_limits());
    let counts: Vec<String> = all_of(&drawn, TEXT)
        .into_iter()
        .filter_map(|found| found.element.accessible_label().map(|label| label.to_string()))
        .filter(|label| label.len() == 5 && label.contains('/'))
        .collect();
    assert_eq!(counts, ["00/05", "02/08", "04/99"], "each voice channel's members against its limit");
    let lounge = all(&drawn, TEXT, "02/08").remove(0);
    let (width, height) = (lounge.size.width, lounge.size.height);
    assert_eq!(
        (width, height),
        (design::VOICE_COUNT_USERS + design::VOICE_COUNT_LIMIT + 2.0, design::VOICE_COUNT_HEIGHT),
        "two cells, a clear edge round them"
    );
    let row = control(&drawn, ITEM, "Lounge");
    let end = row.at.x + row.size.width - lounge.at.x - lounge.size.width;
    assert_eq!(
        end,
        design::VOICE_COUNT_END + design::Space::S.px(),
        "the count ends where the row's content does, less its room"
    );
    hover(&drawn, row.centre);
    settle(&mut drawn);
    assert!(!shows(&drawn, TEXT, "02/08"), "under the pointer the row's buttons take its place");
    assert!(shows(&drawn, TEXT, "00/05") && shows(&drawn, TEXT, "04/99"), "the other rows keep theirs");
}

#[test]
fn the_heights_the_core_gives_the_lists_rows_are_the_heights_the_window_draws_them() {
    let drawn = shown(owner_with_limits());
    let stands = drawn.window.open().expect("a server").pane_stands(drawn.window.wall());
    let [heading, booth, lounge, long] = <[_; 4]>::try_from(stands[stands.len() - 4..].to_vec()).expect("four rows");
    let mut found = rows_of(&drawn, &["Chat", "Booth", "Lounge", "\u{3a9}"]);
    found.sort_by(|left, right| left.1.at.y.total_cmp(&right.1.at.y));
    let ys: Vec<f32> = found.iter().map(|(_, row)| row.at.y).collect();
    assert_eq!(ys.len(), 4, "{:?}", labels(&drawn));
    // A row's box starts under the room above it: a heading's 4, a channel's 1.
    let below_heading = heading.height - design::LIST_HEADING_ABOVE + design::LIST_ROW_GAP;
    assert_eq!(ys[1] - ys[0], below_heading, "the heading, then the Booth");
    assert_eq!(ys[2] - ys[1], booth.height, "the Booth with no one under it");
    assert_eq!(ys[3] - ys[2], lounge.height, "the Lounge with two people under it");
    assert!(long.height > lounge.height, "the last with four");
}

#[test]
fn a_voice_channel_without_a_limit_has_no_count() {
    let drawn = shown(owner_with_calls());
    assert!(
        all_of(&drawn, TEXT)
            .iter()
            .all(|found| !found.element.accessible_label().is_some_and(|label| label.contains('/'))),
        "{:?}",
        texts(&drawn)
    );
}

/// The rows of the open pane by their names, as the window shows them, with where each stands.
fn rows_of(drawn: &Drawn, names: &[&str]) -> Vec<(String, Found)> {
    all_of(drawn, ITEM)
        .into_iter()
        .filter_map(|found| {
            let label = found.element.accessible_label()?.to_string();
            let name = names.iter().find(|name| label.starts_with(**name))?;
            Some(((*name).to_string(), found))
        })
        .collect()
}

/// The pane scrolled `by` further, as a person's wheel does, and the window settled.
fn scrolled_pane(drawn: &mut Drawn, by: f32) {
    let list = control(drawn, AccessibleRole::List, &word(Phrase::ChannelsInOrder));
    let window = drawn.shown.component().window();
    window.dispatch_event(WindowEvent::PointerMoved { position: list.centre });
    window.dispatch_event(WindowEvent::PointerScrolled { position: list.centre, delta_x: 0.0, delta_y: -by });
    settle(drawn);
}

#[test]
fn the_channel_lists_pills_show_where_an_unread_channel_is_out_of_view_and_a_press_scrolls_it_in() {
    let mut drawn = drawn_in(owner_with_many(), Scheme::Dark, SIZE);
    let pills = |drawn: &Drawn| all(drawn, BUTTON, &word(Phrase::NewMessages));
    assert_eq!(pills(&drawn).len(), 1, "from the start: only the one below");
    let below = pills(&drawn).remove(0);
    let list = control(&drawn, AccessibleRole::List, &word(Phrase::ChannelsInOrder));
    assert!(below.at.y + below.size.height <= list.at.y + list.size.height, "it hangs inside the list, above its foot");
    assert!(below.at.y > list.at.y + list.size.height / 2.0, "from the foot");
    scrolled_pane(&mut drawn, 200.0);
    assert_eq!(pills(&drawn).len(), 2, "scrolled past the first unread: one above, one below");
    let above = pills(&drawn).into_iter().min_by(|left, right| left.at.y.total_cmp(&right.at.y)).expect("one");
    assert!(above.at.y < list.at.y + list.size.height / 2.0 && above.at.y >= list.at.y, "from the top");
    click(&drawn, above.centre);
    settle(&mut drawn);
    let mut row = rows_of(&drawn, &["ch-03"]);
    assert_eq!(row.len(), 1, "ch-03 is in view");
    let (_, shown) = row.remove(0);
    assert!(shown.at.y >= list.at.y && shown.at.y < list.at.y + design::NEW_PILL_CLEAR + 4.0, "clear of the top by 12");
    assert_eq!(pills(&drawn).len(), 1, "nothing unread above any more");
    let below = pills(&drawn).remove(0);
    click(&drawn, below.centre);
    settle(&mut drawn);
    let seen = rows_of(&drawn, &["ch-28", "ch-27"]);
    assert_eq!(seen.len(), 2, "the mention and the unread past it are in view");
    let left = pills(&drawn);
    assert_eq!(left.len(), 1, "only ch-03, now above, is out of view");
    assert!(left[0].at.y < list.at.y + list.size.height / 2.0, "it hangs from the top");
}

#[test]
fn the_channel_lists_pill_for_a_mention_is_danger_and_the_other_plain_in_both_schemes() {
    let mut drawn = drawn_in(owner_with_many(), Scheme::Dark, REFERENCE);
    scrolled_pane(&mut drawn, 200.0);
    crate::common::part_both(&mut drawn, &side_pane(), "app-pane-new-pills");
}

/// The owner's pane with seven people in the Lounge and one in the Booth, the category Chat folded.
fn folded_with_people() -> Window {
    let (mut window, id) = owner();
    let in_lounge = occupants(&["Bo", "Cy", "Di", "Ed", "Flo", "Gus"]);
    let lounge = screens::LobbyMessage::Occupancy { channel_id: harness::channel_id("b"), people: in_lounge };
    tell(&mut window, id, PlaceMessage::Lobby(lounge));
    let booth =
        screens::LobbyMessage::Occupancy { channel_id: harness::channel_id("a"), people: occupants(&["Cy", "Hal"]) };
    tell(&mut window, id, PlaceMessage::Lobby(booth));
    let chat = terms::CategoryId::parse("chat").expect("an id");
    tell(&mut window, id, PlaceMessage::Lobby(screens::LobbyMessage::Fold(chat)));
    window
}

#[test]
fn a_folded_category_shows_who_is_in_its_voice_channels_as_five_faces_and_the_count_of_the_rest() {
    let mut drawn = drawn_in(folded_with_people(), Scheme::Dark, REFERENCE);
    let faces = all_of(&drawn, ITEM)
        .into_iter()
        .filter(|found| ["Bo", "Cy", "Di", "Ed", "Flo", "Gus", "Hal"].contains(&named(found).as_str()))
        .collect::<Vec<_>>();
    let names: Vec<String> = faces.iter().map(named).collect();
    assert_eq!(
        names,
        ["Cy", "Hal", "Bo", "Di", "Ed"],
        "five, Cy once, the Booth first as listed: {:?}",
        labels(&drawn)
    );
    let side = design::FOLDED_FACE;
    assert!(faces.iter().all(|face| face.size.width == side && face.size.height == side), "28 across");
    let step = faces[1].at.x - faces[0].at.x;
    assert!(
        (step - side * (1.0 - design::FOLDED_FACE_OVERLAP_SHARE)).abs() < 0.01,
        "each over the one before by 35 %: {step}"
    );
    assert!(
        texts(&drawn).contains(&"+2".to_string()),
        "Flo and Gus are the two more with Cy counted once: {:?}",
        texts(&drawn)
    );
    assert!(
        all_of(&drawn, ITEM)
            .iter()
            .all(|found| !named(found).starts_with("Lounge") && !named(found).starts_with("Booth")),
        "the voice channels are not listed under a folded category"
    );
    crate::common::part_both(&mut drawn, &side_pane(), "app-pane-folded-faces");
}

#[test]
fn a_face_of_a_folded_category_is_its_persons_popover_and_names_them_in_its_tooltip() {
    let mut drawn = drawn_in(folded_with_people(), Scheme::Dark, REFERENCE);
    let face = control(&drawn, ITEM, "Di");
    let sent = {
        click(&drawn, face.centre);
        said(&drawn)
    };
    assert!(
        matches!(&sent[..], [WindowMessage::Person(_, who, screens::PersonFrom::Seat)] if *who == harness::member_named("Di")),
        "{sent:?}"
    );
    hover(&drawn, face.centre);
    settle(&mut drawn);
    assert!(texts(&drawn).iter().any(|text| text == "Di"), "the tooltip says the name: {:?}", texts(&drawn));
}

#[test]
fn in_a_call_in_a_folded_category_the_channel_stays_with_its_own_faces_under_it() {
    let mut window = call(&["Ada", "Grace", "Bo"]);
    let id = first(&window);
    let chat = terms::CategoryId::parse("chat").expect("an id");
    tell(&mut window, id, PlaceMessage::Lobby(screens::LobbyMessage::Fold(chat)));
    let mut drawn = drawn_in(window, Scheme::Dark, REFERENCE);
    let shown = labels(&drawn);
    assert!(shown.iter().any(|label| label == "ListItem Booth"), "the joined channel is kept: {shown:?}");
    assert!(!shown.iter().any(|label| label.contains("Lounge")), "the others fold away: {shown:?}");
    let pane = crate::common::pane(&drawn);
    let faces: Vec<String> = all_of(&drawn, ITEM)
        .iter()
        .filter(|found| found.at.x < pane.at.x + pane.size.width)
        .map(named)
        .filter(|name| {
            ["Ada", "Grace", "Bo"].iter().any(|person| name == person || name.starts_with(&format!("{person},")))
        })
        .collect();
    assert_eq!(faces.len(), 3, "its own people as faces: {faces:?}");
    crate::common::part_both(&mut drawn, &side_pane(), "app-pane-folded-in-a-call");
}

#[test]
fn a_channel_someone_writes_in_says_who_on_its_row() {
    let drawn = shown(owner_with_unread());
    let rows: Vec<Found> = all_of(&drawn, ITEM)
        .into_iter()
        .filter(|found| found.element.accessible_label().is_some_and(|label| label.contains("news")))
        .collect();
    let [news] = rows.as_slice() else { panic!("one #news row: {:#?}", labels(&drawn)) };
    let said = news.element.accessible_description().unwrap_or_default();
    assert_eq!(said.as_str(), WORDS.say(&Sentence::OneTyping("Bo".into())), "the row names who is writing");
}

/// The owner's pane under a server's banner.
fn owner_with_banner() -> Window {
    let mut window = owner_with_unread();
    let id = first(&window);
    let banner = screens::ServerMessage::Banner(Some(proto::files::FileId::from_bytes([5; proto::files::FileId::LEN])));
    tell(&mut window, id, PlaceMessage::Server(banner));
    window
}

/// A 16:9 picture that runs from violet to rose, as the host would hand a banner in.
fn banner_picture() -> slint::Image {
    let (width, height) = (320_u32, 180_u32);
    let mut pixels = slint::SharedPixelBuffer::<slint::Rgba8Pixel>::new(width, height);
    for (at, pixel) in pixels.make_mut_slice().iter_mut().enumerate() {
        let (x, y) = (at as u32 % width, at as u32 / width);
        let mix = (x + y) * 255 / (width + height);
        *pixel = slint::Rgba8Pixel { r: (90 + mix * 130 / 255) as u8, g: 70, b: (230 - mix * 120 / 255) as u8, a: 255 };
    }
    slint::Image::from_rgba8(pixels)
}

/// The window drawn with its banner in, the list scrolled by `by` first.
fn bannered(scheme: Scheme, by: f32) -> Drawn {
    let mut drawn = drawn_in(owner_with_banner(), scheme, PhysicalSize::new(960, 371));
    for painted in drawn.shown.painted() {
        drawn.shown.picture(&painted, banner_picture());
    }
    settle(&mut drawn);
    if by != 0.0 {
        wheel(&drawn, control(&drawn, ITEM, "Booth").centre, -by);
        settle(&mut drawn);
    }
    drawn
}

#[test]
fn a_servers_banner_stands_atop_its_list_and_rises_with_it() {
    for scheme in Scheme::ALL {
        for (name, by) in [("app-pane-banner", 0.0), ("app-pane-banner-scrolled", 90.0)] {
            bannered(scheme, by).matches_part(&side_pane(), &named_in(name, scheme));
        }
    }
}

/// A server with no category: its channel list is empty.
fn no_category() -> PlaceMessage {
    PlaceMessage::Lobby(screens::LobbyMessage::Channels(Ok(Box::new(screens::ChannelList::default()))))
}

#[test]
fn a_server_with_no_category_offers_to_make_one_to_whoever_manages_the_channels() {
    let (mut window, id) = owner();
    tell(&mut window, id, no_category());
    let drawn = shown(window);
    assert!(shows(&drawn, BUTTON, "Create category"), "the pane's empty state: {:?}", labels(&drawn));
    let sent = pressed(&drawn, BUTTON, "Create category");
    assert!(matches!(&sent[..], [WindowMessage::CreateCategory(at)] if *at == id), "{sent:?}");

    let mut window = launched(2);
    let id = first(&window);
    tell(&mut window, id, no_category());
    let drawn = shown(window);
    assert!(!shows(&drawn, BUTTON, "Create category"), "not offered to a member: {:?}", labels(&drawn));
}

#[test]
fn a_member_of_a_server_with_no_category_reads_that_there_is_no_channel_yet() {
    let mut window = launched(2);
    let id = first(&window);
    tell(&mut window, id, no_category());
    let drawn = shown(window);
    assert!(names_at(&drawn, SIZE).contains(&word(Phrase::NoChannelsYet)), "the pane's line");
    assert!(!shows(&drawn, BUTTON, "Create category"), "no button for a member: {:?}", labels(&drawn));
}

/// Create channel with a name typed (`None`), or a button on the Lounge's row.
fn channel_asked(action: Option<ChannelAction>) -> Window {
    let mut window = owner_with_calls();
    let id = first(&window);
    match action {
        Some(action) => window.update(WindowMessage::Channel(id, action, harness::channel_id("b")), now()),
        None => {
            window.update(WindowMessage::CreateChannel(id), now());
            window.update(WindowMessage::Dialog(DialogMessage::Named("Movie night".into())), now())
        }
    };
    window
}

#[test]
fn the_panes_rows_open_their_menus_by_a_right_press_for_whoever_manages_channels() {
    // A row shows no button of its own for its menu, to its owner either: a right press opens it, as everywhere.
    let (window, _) = owner();
    let mut drawn = shown(window);
    let row = control(&drawn, ITEM, "Booth").centre;
    hover(&drawn, row);
    settle(&mut drawn);
    assert!(!shows(&drawn, BUTTON, &word(Phrase::EditChannel)), "no gear under the pointer");
    right_press(&drawn, row);
    let sent = said(&drawn);
    assert!(sent.iter().any(|said| matches!(said, WindowMessage::ListMenu(..))), "{sent:?}");
    assert!(!sent.iter().any(|said| matches!(said, WindowMessage::Menu(_, MenuFrom::Pane))), "the row's alone");
    // Where no row is, the right press is the list's own: what is made there.
    let empty = LogicalPosition::new(design::RAIL_WIDTH + design::PANE_WIDTH / 2.0, SIZE.height as f32 - 160.0);
    right_press(&drawn, empty);
    let sent = said(&drawn);
    assert!(matches!(&sent[..], [WindowMessage::Menu(_, MenuFrom::Pane)]), "{sent:?}");
    let drawn = shown(channel_asked(Some(ChannelAction::Delete)));
    let delete = word(Phrase::DeleteChannel);
    assert!(shows(&drawn, DIALOG, &delete), "{:?}", labels(&drawn));
    assert!(texts(&drawn).contains(&WORDS.say(&Sentence::DeleteChannelBody("#Lounge".into()))), "{:?}", texts(&drawn));
    assert!(shows(&drawn, BUTTON, &delete), "{:?}", labels(&drawn));
}

fn owner_menu() -> Window {
    let (mut window, id) = owner();
    window.update(WindowMessage::Menu(id, MenuFrom::Header), now());
    window
}

/// The owner's popout: everything the words held offer, with no leaving.
fn owner_popout() -> Window {
    let (mut window, id) = owner();
    window.update(WindowMessage::Menu(id, MenuFrom::Popout), now());
    window
}

/// The owner's menu at a server that keeps the list's view, with unread channels: Mark as read first, the list's check
/// after the mute.
fn owner_menu_unread() -> Window {
    let mut window = owner_with_unread();
    let id = first(&window);
    harness::offering(&mut window, &Clock(Instant::now()), id, &[proto::chatkord_v1::Feature::ChannelListView]);
    window.update(WindowMessage::Menu(id, MenuFrom::Header), now());
    window
}

/// The owner's menu with the submenu `open` beside it.
fn owner_menu_sub(open: screens::ServerSub) -> Window {
    let mut window = owner_menu();
    let id = first(&window);
    window.update(WindowMessage::Pick(id, Pick::Open(open)), now());
    window
}

/// The owner's menu at a server muted for an hour: Unmute server, and until when.
fn owner_menu_muted() -> Window {
    let (mut window, id) = owner();
    let read = screens::NotifyMessage::Read(Ok(screens::Notifying::default()));
    tell(&mut window, id, PlaceMessage::Notify(read));
    tell(&mut window, id, PlaceMessage::Notify(screens::NotifyMessage::MuteServer(screens::MuteFor::Hour)));
    window.update(WindowMessage::Menu(id, MenuFrom::Header), now());
    window
}

/// The invite dialog on its link view: the link is made.
fn inviting() -> Window {
    let (mut window, id) = owner();
    window.update(WindowMessage::Pick(id, Pick::Invite), now());
    link_made(&mut window, id);
    window
}

/// The server's answer to the invite the dialog asked for on opening.
fn link_made(window: &mut Window, id: PlaceId) {
    let invited = terms::Invited { code: Secret::new("Kx7fQ2".repeat(7) + "a"), expires_at: Some(INVITE_ENDS) };
    tell(window, id, PlaceMessage::Page(screens::PageMessage::Invited(Ok(invited))));
}

/// The invite dialog on its settings view, a note typed.
fn inviting_settings() -> Window {
    let mut window = inviting();
    invite_said(&mut window, InviteMessage::Edit);
    invite_said(&mut window, InviteMessage::Note("for Grace".into()));
    window
}

/// The settings view at a server whose roles are read, so the dialog offers the role to give.
fn inviting_with_roles() -> Window {
    let (mut window, id) = owner();
    tell(&mut window, id, PlaceMessage::Server(screens::ServerMessage::RolesListed(Ok(harness::server_roles()))));
    window.update(WindowMessage::Pick(id, Pick::Invite), now());
    link_made(&mut window, id);
    invite_said(&mut window, InviteMessage::Edit);
    window
}

fn invite_said(window: &mut Window, said: InviteMessage) {
    window.update(WindowMessage::Dialog(DialogMessage::Invite(said)), now());
}

/// Custom picked among the people an invite admits, `typed` in its field.
fn invite_custom(typed: &str) -> Window {
    let mut window = inviting_with_roles();
    invite_said(&mut window, InviteMessage::MostUses(screens::MostUses::Custom));
    invite_said(&mut window, InviteMessage::CustomUses(typed.into()));
    window
}

/// The Role field open, no role chosen.
fn invite_role_menu() -> Window {
    let mut window = inviting_with_roles();
    invite_said(&mut window, InviteMessage::Menu(InviteMenu::Role));
    window
}

/// When the invite the tests make stops working: seconds since the epoch.
const INVITE_ENDS: i64 = 1_793_491_200;

/// The first invite lists a limit and an end, the second neither.
fn invites_page() -> Window {
    let (mut window, id) = owner();
    window.update(WindowMessage::Pick(id, Pick::Page(screens::Page::Overview)), now());
    tell(&mut window, id, PlaceMessage::Page(screens::PageMessage::Settings(Page::Invites)));
    let row = |id: &str, uses, most_uses, expires_at, note: Option<&str>| proto::chatkord_v1::InviteSummary {
        invite_id: id.into(),
        uses,
        most_uses,
        expires_at,
        note: note.map(str::to_string),
        ..Default::default()
    };
    let rows = vec![row("1", 2, Some(5), Some(INVITE_ENDS), Some("for Grace")), row("2", 0, None, None, None)];
    tell(&mut window, id, PlaceMessage::Page(screens::PageMessage::Invites(Ok(rows))));
    window
}

/// The invites page with no invite on it.
fn invites_page_empty() -> Window {
    let (mut window, id) = owner();
    window.update(WindowMessage::Pick(id, Pick::Page(screens::Page::Overview)), now());
    tell(&mut window, id, PlaceMessage::Page(screens::PageMessage::Settings(Page::Invites)));
    tell(&mut window, id, PlaceMessage::Page(screens::PageMessage::Invites(Ok(Vec::new()))));
    window
}

/// The invites page whose list the server did not give.
fn invites_page_failed() -> Window {
    let (mut window, id) = owner();
    window.update(WindowMessage::Pick(id, Pick::Page(screens::Page::Overview)), now());
    tell(&mut window, id, PlaceMessage::Page(screens::PageMessage::Settings(Page::Invites)));
    tell(&mut window, id, PlaceMessage::Page(screens::PageMessage::Invites(Err(terms::LinkError::Timeout))));
    window
}

#[test]
fn a_failed_invite_list_is_a_slate_whose_try_again_asks_for_it_again() {
    let drawn = shown(invites_page_failed());
    let found = texts(&drawn);
    assert!(found.contains(&word(Phrase::InvitesFailed)), "{found:?}");
    let again = control(&drawn, BUTTON, &word(Phrase::TryAgain));
    click(&drawn, again.centre);
    let pressed = said(&drawn);
    assert!(
        pressed.iter().any(|m| matches!(m, WindowMessage::At(_, PlaceMessage::Page(screens::PageMessage::AskAgain)))),
        "{pressed:?}"
    );
}

/// The invites page as a card's revoke is sent: it asks nothing first.
fn invite_revoking() -> Window {
    let mut window = invites_page();
    let id = first(&window);
    window.update(WindowMessage::DeleteInvite(id, harness::invite_id("1")), now());
    window
}

#[test]
fn a_servers_settings_list_offers_no_search_nor_this_builds_lines_as_the_own_list_does() {
    let offers = |drawn: &Drawn| {
        (
            shows(drawn, FIELD, &word(Phrase::SearchSettings)),
            shows(drawn, BUTTON, &word(Phrase::Licences)),
            shows(drawn, BUTTON, &word(Phrase::ClickToCopy)),
        )
    };
    assert_eq!(offers(&shown(appearance_page())), (true, true, true), "the person's own list");
    let drawn = shown(invites_page());
    assert_eq!(offers(&drawn), (false, false, false), "{:?}", labels(&drawn));
}

/// `sent` given to the model and the window shown again: what the window said, as the host would carry it out.
fn given(drawn: &mut Drawn, sent: Vec<WindowMessage>) -> Vec<screens::Ask> {
    let asked = sent.into_iter().flat_map(|message| drawn.window.update(message, now())).collect();
    drawn.shown.show(&drawn.window);
    settle(drawn);
    asked
}

/// The ops `asked` sends to the server, in order.
fn ops(asked: &[screens::Ask]) -> Vec<harness::Body> {
    asked
        .iter()
        .filter_map(|each| match each {
            screens::Ask::At(_, ask) => ask.op().cloned(),
            _ => None,
        })
        .collect()
}

#[test]
fn the_invite_dialog_opens_on_its_link_and_copy_reads_copied() {
    let mut drawn = shown(inviting());
    let link = control(&drawn, FIELD, &word(Phrase::InviteLinkLabel));
    let held = link.element.accessible_value().map(String::from).unwrap_or_default();
    assert!(held.contains(&"Kx7fQ2".repeat(7)), "the link made: {held}");
    for (role, said) in
        [(TEXT, word(Phrase::RecipientsTakenTo)), (BUTTON, word(Phrase::Copy)), (BUTTON, word(Phrase::EditInviteLink))]
    {
        assert!(shows(&drawn, role, &said), "{role:?} {said}: {:?}", labels(&drawn));
    }
    assert!(
        texts(&drawn).contains(&WORDS.say(&Sentence::InviteExpiresDays(7))),
        "what it lives for: {:?}",
        texts(&drawn)
    );
    assert!(!shows(&drawn, BUTTON, &word(Phrase::CreateNewLink)), "no settings yet: {:?}", labels(&drawn));
    press(&mut drawn, BUTTON, &word(Phrase::Copy));
    assert_eq!(headless::clipped().as_deref(), Some(held.as_str()), "the link is on the clipboard");
    assert!(shows(&drawn, BUTTON, &word(Phrase::CopiedShort)), "Copy reads Copied: {:?}", labels(&drawn));
    assert!(!shows(&drawn, BUTTON, &word(Phrase::Copy)), "{:?}", labels(&drawn));
}

#[test]
fn the_invite_dialog_is_titled_with_the_server_and_names_the_channel_it_leads_to() {
    let drawn = shown(inviting());
    let server = drawn.window.places()[0].server().shown().to_string();
    let title = WORDS.say(&Sentence::InviteFriendsTo(server));
    assert!(shows(&drawn, DIALOG, &title), "{title:?}: {:?}", labels(&drawn));
    let found = texts(&drawn);
    let to = word(Phrase::RecipientsTakenTo);
    let at = found.iter().position(|said| *said == to).expect("the line naming where it leads");
    let Some(screens::Lobby::Ready(listed)) = drawn.window.places()[0].lobby() else { panic!("the channels listed") };
    let voice = listed.voice.iter().map(|channel| &channel.name);
    let named = |name: &String| listed.text.iter().map(|channel| &channel.name).chain(voice).any(|own| own == name);
    assert!(found.get(at + 1).is_some_and(named), "one of its channels follows: {found:?}");
}

#[test]
fn the_invite_settings_offer_never_and_no_limit_and_make_a_link_with_neither() {
    let mut drawn = shown(inviting());
    let sent = pressed(&drawn, BUTTON, &word(Phrase::EditInviteLink));
    assert!(matches!(&sent[..], [WindowMessage::Dialog(DialogMessage::Invite(InviteMessage::Edit))]), "{sent:?}");
    given(&mut drawn, sent);
    let (expire, uses) = (word(Phrase::ExpireAfter), word(Phrase::MaxUses));
    let value = |drawn: &Drawn, label: &str| control(drawn, AccessibleRole::Combobox, label).element.accessible_value();
    assert_eq!(value(&drawn, &expire).as_deref(), Some("7 days"), "{:?}", labels(&drawn));
    assert_eq!(value(&drawn, &uses).as_deref(), Some("No limit"), "{:?}", labels(&drawn));
    let mut chosen = Vec::new();
    for (select, choice) in [(&expire, word(Phrase::Never)), (&uses, word(Phrase::NoLimit))] {
        press(&mut drawn, AccessibleRole::Combobox, select);
        assert!(shows(&drawn, ITEM, &choice), "{select} offers {choice}: {:?}", labels(&drawn));
        let sent = pressed(&drawn, ITEM, &choice);
        chosen.extend(sent.iter().cloned());
        given(&mut drawn, sent);
    }
    assert!(
        matches!(
            &chosen[..],
            [
                WindowMessage::Dialog(DialogMessage::Invite(InviteMessage::Expiry(screens::Expiry::Never))),
                WindowMessage::Dialog(DialogMessage::Invite(InviteMessage::MostUses(screens::MostUses::NoLimit)))
            ]
        ),
        "{chosen:?}"
    );
    assert_eq!(value(&drawn, &expire).as_deref(), Some("Never"), "{:?}", labels(&drawn));
    let sent = pressed(&drawn, BUTTON, &word(Phrase::CreateNewLink));
    assert!(matches!(&sent[..], [WindowMessage::Dialog(DialogMessage::Confirm)]), "{sent:?}");
    let asked = ops(&given(&mut drawn, sent));
    let [harness::Body::CreateInvite(made)] = &asked[..] else { panic!("one CreateInvite: {asked:?}") };
    assert_eq!((made.lifetime_seconds, made.most_uses), (None, None), "{made:?}");
}

#[test]
fn the_invite_dialog_offers_a_role_and_a_custom_count_as_the_account_may() {
    let role_field = |drawn: &Drawn| {
        elements(drawn, SIZE).iter().any(|found| {
            found.element.accessible_role() == Some(AccessibleRole::Combobox) && named(found).starts_with("Role")
        })
    };
    let drawn = shown(inviting_with_roles());
    assert!(role_field(&drawn), "the Role field: {:?}", labels(&drawn));
    assert!(!shows(&drawn, FIELD, &word(Phrase::CustomMaxUses)), "no custom field before Custom");
    let mut drawn = shown(inviting_settings());
    assert!(!role_field(&drawn), "no roles read, none offered: {:?}", labels(&drawn));
    let sent = pressed(&drawn, BUTTON, &word(Phrase::Cancel));
    assert!(matches!(&sent[..], [WindowMessage::Dialog(DialogMessage::Invite(InviteMessage::Back))]), "{sent:?}");
    given(&mut drawn, sent);
    assert!(shows(&drawn, BUTTON, &word(Phrase::EditInviteLink)), "Cancel is back to the link: {:?}", labels(&drawn));
    let drawn = shown(invite_custom("12"));
    let custom = control(&drawn, FIELD, &word(Phrase::CustomMaxUses));
    assert_eq!(custom.element.accessible_value().as_deref(), Some("12"), "the count typed");
    let drawn = shown(invite_custom("101"));
    let found = names_at(&drawn, SIZE);
    assert!(
        found.contains(&WORDS.say(&Sentence::CustomMaxUsesNote(proto::rules::MAX_INVITE_USES))),
        "a number past the most is refused: {found:?}"
    );
}

#[test]
fn the_invites_page_lists_each_with_revoke_and_closes() {
    let drawn = shown(invites_page());
    assert_eq!(checked(&drawn, RADIO, "Invites"), Some(true), "{:?}", labels(&drawn));
    let close = word(Phrase::Close);
    for (role, said) in [(AccessibleRole::Table, "Invites"), (BUTTON, close.as_str())] {
        assert!(shows(&drawn, role, said), "{role:?} {said}: {:?}", labels(&drawn));
    }
    assert!(!shows(&drawn, BUTTON, &word(Phrase::CreateInvite)), "an invite is made from its channel");
    assert!(!shows(&drawn, ITEM, "Booth"), "the pane is not drawn");
    let revoke = all(&drawn, BUTTON, &word(Phrase::RevokeInvite));
    assert_eq!(revoke.len(), 2, "one Revoke a row: {:?}", labels(&drawn));
    click(&drawn, revoke[0].centre);
    click(&drawn, control(&drawn, BUTTON, &word(Phrase::Close)).centre);
    let pressed = said(&drawn);
    assert!(
        pressed.iter().any(|m| matches!(m, WindowMessage::DeleteInvite(_, invite) if invite.as_str() == "1")),
        "{pressed:?}"
    );
    assert!(
        pressed
            .iter()
            .any(|m| matches!(m, WindowMessage::At(_, PlaceMessage::Page(screens::PageMessage::CloseSettings)))),
        "{pressed:?}"
    );
}

#[test]
fn a_servers_settings_window_is_named_server_settings_and_an_empty_invite_list_is_headed_no_invite_links() {
    let drawn = shown(invites_page_empty());
    let name = word(Phrase::ServerSettings);
    assert!(shows(&drawn, AccessibleRole::Main, &name), "{name:?}: {:?}", labels(&drawn));
    let found = texts(&drawn);
    for said in [word(Phrase::NoInviteLinks), WORDS.text(words::Text::ServerNoInvites).to_string()] {
        assert!(found.contains(&said), "{said:?}: {found:?}");
    }
}

#[test]
fn a_settings_page_scrolled_to_its_end_keeps_close_in_place() {
    let size = PhysicalSize::new(1280, 400);
    let mut drawn = Drawn::new(voice_settings(true), Scheme::Dark, size);
    settle(&mut drawn);
    let name = word(Phrase::Close);
    let rest = control_at(&drawn, size, &name);
    let before = elements(&drawn, size).into_iter().find(|found| named(found) == "Play a test sound").map(|f| f.at.y);
    let middle = LogicalPosition::new(size.width as f32 / 2.0, size.height as f32 / 2.0);
    for _ in 0..40 {
        wheel(&drawn, middle, -2000.0);
    }
    settle(&mut drawn);
    let after = elements(&drawn, size).into_iter().find(|found| named(found) == "Play a test sound").map(|f| f.at.y);
    assert!(before.unwrap_or_default() - after.unwrap_or(-1000.0) > 100.0, "the page scrolled: {before:?} {after:?}");
    let close = control_at(&drawn, size, &name);
    assert!(near(close.at.x, rest.at.x) && near(close.at.y, rest.at.y), "Close stays: {:?} {:?}", rest.at, close.at);
    click(&drawn, close.centre);
    let pressed = said(&drawn);
    assert!(pressed.iter().any(|m| matches!(m, WindowMessage::CloseDevice)), "{pressed:?}");
}

/// The one button named `label` the window shows at `size`.
fn control_at(drawn: &Drawn, size: PhysicalSize, label: &str) -> Found {
    let mut found: Vec<Found> = elements(drawn, size)
        .into_iter()
        .filter(|found| found.element.accessible_role() == Some(BUTTON) && named(found) == label)
        .collect();
    assert_eq!(found.len(), 1, "one button named {label:?}: {:?}", names_at(drawn, size));
    found.remove(0)
}

fn menu_open() -> Window {
    let mut window = listed(voices());
    let id = first(&window);
    window.update(WindowMessage::Menu(id, MenuFrom::Header), now());
    window
}

/// A member's popout: its notification settings and leaving.
fn popout_open() -> Window {
    let mut window = listed(voices());
    let id = first(&window);
    window.update(WindowMessage::Menu(id, MenuFrom::Popout), now());
    window
}

fn left_wrong() -> Window {
    let mut window = asked(Pick::Leave);
    let id = first(&window);
    window.update(WindowMessage::Dialog(DialogMessage::Password(Secret::new("not it".into()))), now());
    window.update(WindowMessage::Dialog(DialogMessage::Confirm), now());
    let wrong = terms::LinkError::Refused(proto::chatkord_v1::ErrorCode::Unauthenticated);
    tell(&mut window, id, PlaceMessage::Session(screens::SessionMessage::LeaveAnswered(Err(wrong))));
    window
}

fn owner_leaving() -> Window {
    let (mut window, id) = owner();
    window.update(WindowMessage::Pick(id, Pick::Leave), now());
    window
}

fn member(id: &str, name: &str, owner: bool, admin: bool) -> proto::chatkord_v1::MemberEntry {
    let roles = if admin { vec![ADMIN_ROLE.to_string(), MEMBER_ROLE.into()] } else { vec![MEMBER_ROLE.into()] };
    let grants =
        if admin || owner { proto::rules::Grants::from_iter(proto::rules::Grant::ALL).words() } else { Vec::new() };
    proto::chatkord_v1::MemberEntry {
        user_id: id.into(),
        handle: name.into(),
        display_name: name.into(),
        role_ids: roles,
        place: if owner {
            proto::rules::Place::OWNER
        } else if admin {
            harness::ADMIN_PLACE
        } else {
            proto::rules::Place::BOTTOM
        }
        .wire(),
        grants,
        colour: None,
        banned: false,
    }
}

#[test]
fn in_a_narrow_window_a_members_buttons_go_under_the_name() {
    let below = |size: PhysicalSize| {
        let mut drawn = Drawn::new(members_page(true), Scheme::Dark, size);
        settle(&mut drawn);
        let found = elements(&drawn, size);
        let bo = found
            .iter()
            .find(|found| found.element.accessible_role() == Some(AccessibleRole::Image) && named(found) == "Bo")
            .expect("Bo's picture");
        let more = found.iter().find(|found| named(found) == "More for Bo").expect("Bo's More");
        more.at.y >= bo.at.y + bo.size.height
    };
    assert!(!below(PhysicalSize::new(960, 600)), "beside the name at the usual width");
    let narrow = PhysicalSize::new(design::NARROWEST.0 as u32, 600);
    assert!(below(narrow), "under the name when narrow");
    drawn_in(members_page(true), Scheme::Dark, narrow).matches_window("app-members-narrow");
}

/// The members page, as the server's owner Ada, or as Ada an admin while mira owns it.
pub(crate) fn members_page(owner: bool) -> Window {
    let mut window = listed(voices());
    let id = first(&window);
    let grants = proto::rules::Grant::ALL.into_iter().collect();
    let place = if owner { proto::rules::Place::OWNER } else { harness::ADMIN_PLACE };
    tell(&mut window, id, PlaceMessage::Session(screens::SessionMessage::Standing { place, grants }));
    window.update(WindowMessage::Open(id), now());
    tell(&mut window, id, PlaceMessage::Page(screens::PageMessage::Settings(Page::Members)));
    let members = vec![
        member(ADA, ADA, owner, !owner),
        member("2", "grace", false, true),
        member("3", "Bo", false, false),
        member("4", "mira", !owner, false),
    ];
    harness::roles_listed(&mut window, &Clock(Instant::now()), id);
    tell(&mut window, id, PlaceMessage::Page(screens::PageMessage::MembersListed(Ok(members))));
    window
}

/// The roles page, as the server's owner Ada with the admin role chosen, or as Ada an admin, whose own role is locked.
pub(crate) fn roles_page(owner: bool) -> Window {
    let mut window = listed(voices());
    let id = first(&window);
    let grants = proto::rules::Grant::ALL.into_iter().collect();
    let place = if owner { proto::rules::Place::OWNER } else { harness::ADMIN_PLACE };
    tell(&mut window, id, PlaceMessage::Session(screens::SessionMessage::Standing { place, grants }));
    window.update(WindowMessage::Open(id), now());
    tell(&mut window, id, PlaceMessage::Page(screens::PageMessage::Settings(Page::Roles)));
    harness::roles_listed(&mut window, &Clock(Instant::now()), id);
    let admin = screens::RolesMessage::Choose(harness::role_id(ADMIN_ROLE));
    tell(&mut window, id, PlaceMessage::Page(screens::PageMessage::Roles(admin)));
    window
}

/// The roles page on its list, the role chosen put back: where the list and the role do not fit side by side, the list.
fn roles_list_page() -> Window {
    let mut window = roles_page(true);
    let id = first(&window);
    tell(&mut window, id, PlaceMessage::Page(screens::PageMessage::Roles(screens::RolesMessage::Back)));
    window
}

/// The members page with a menu open on Bo's row.
fn member_menu_open(menu: screens::MemberMenu) -> Window {
    let mut window = members_page(true);
    let id = first(&window);
    let open = screens::MembersMessage::Menu(harness::member("3"), menu);
    tell(&mut window, id, PlaceMessage::Page(screens::PageMessage::Members(open)));
    window
}

fn reset_asked() -> Window {
    let mut window = members_page(true);
    let id = first(&window);
    window.update(WindowMessage::Member(id, MemberAction::ResetPassword, harness::member("2")), now());
    window
}

fn reset_done() -> Window {
    let mut window = reset_asked();
    let id = first(&window);
    window.update(WindowMessage::Dialog(DialogMessage::Confirm), now());
    let reset = screens::PageMessage::PasswordReset(Ok(Secret::new("river-copper-lamp-42".into())));
    tell(&mut window, id, PlaceMessage::Page(reset));
    window
}

/// Overview's transfer to Grace confirmed by its owner, asked at `asked`.
fn transfer_asked_at(asked: &Clock) -> Window {
    let (mut window, id) = owner();
    harness::people_listed(&mut window, &Clock(Instant::now()), id);
    window.update(WindowMessage::Pick(id, Pick::Page(screens::Page::Overview)), now());
    for message in [TransferMessage::Pick(harness::member("grace")), TransferMessage::Ask] {
        let message = screens::PageMessage::Overview(OverviewMessage::Transfer(message));
        harness::tell(&mut window, asked, id, PlaceMessage::Page(message));
    }
    window
}

/// The transfer asked long enough ago that its countdown is over whenever it is drawn.
fn transfer_asked() -> Window {
    let past = Duration::from_secs(60);
    transfer_asked_at(&Clock(Instant::now().checked_sub(past).expect("the clock has run a minute")))
}

#[test]
fn the_transfer_confirm_counts_down_from_ten_in_both_schemes() {
    for scheme in Scheme::ALL {
        let asked = Clock(Instant::now());
        let mut drawn = Drawn::new(transfer_asked_at(&asked), scheme, REFERENCE);
        drawn.settle(|| asked.at());
        assert!(
            texts(&drawn).iter().any(|text| text == "Transfer ownership (10)"),
            "the confirm counts from ten while time stands"
        );
        drawn.matches_part(&panel(), &named_in("app-transfer-counting", scheme));
    }
}

#[test]
fn a_link_leaving_the_app_asks_in_a_warning_with_its_whole_address_in_both_schemes() {
    const ADDRESS: &str = "https://example.invalid/some/long/path?with=a&query=string#and-a-fragment-that-wraps";
    for scheme in Scheme::ALL {
        let (mut window, id) = owner();
        window.update(WindowMessage::Clicked(id, screens::Clicked::Link(ADDRESS.to_owned())), now());
        let mut drawn = Drawn::new(window, scheme, REFERENCE);
        drawn.settle(now);
        let said = texts(&drawn);
        for line in [
            "External link warning",
            "You are about to leave Chatkord",
            "External links can be dangerous. Be careful.",
            "Destination URL:",
            ADDRESS,
        ] {
            assert!(said.iter().any(|text| text == line), "{line}: {said:?}");
        }
        assert!(shows(&drawn, BUTTON, "Visit site") && shows(&drawn, BUTTON, "Cancel"), "{:?}", labels(&drawn));
        drawn.matches_part(&panel(), &named_in("app-link-warning", scheme));
        let sent = pressed(&drawn, BUTTON, "Visit site");
        assert!(
            sent.iter().any(|message| matches!(message, WindowMessage::Dialog(DialogMessage::Confirm))),
            "{sent:?}"
        );
    }
}

#[test]
fn the_transfer_warning_sets_the_name_and_irreversible_in_runs_and_reads_whole() {
    let mut drawn = Drawn::new(transfer_asked(), Scheme::Light, REFERENCE);
    drawn.settle(now);
    let body = "You are about to transfer ownership of this server to grace. This action is irreversible and you \
                will lose all owner privileges.";
    let warning: Vec<_> = shown_elements(&drawn)
        .into_iter()
        .filter(|found| headless::is_a(&found.element, "StyledText"))
        .filter_map(|found| found.element.accessible_label())
        .collect();
    assert_eq!(warning, [body], "{:?}", texts(&drawn));
}

#[test]
fn the_members_page_offers_each_row_its_menus_and_their_entries_reach_the_model() {
    use screens::{MemberMenu, MembersMessage};
    let drawn = shown(members_page(true));
    assert_eq!(checked(&drawn, RADIO, "Members"), Some(true), "{:?}", labels(&drawn));
    assert_eq!(checked(&drawn, RADIO, "Bans"), Some(false), "{:?}", labels(&drawn));
    for (role, said) in [
        (FIELD, "Search members"),
        (AccessibleRole::Table, "Members"),
        (BUTTON, "Roles"),
        (BUTTON, "More for Bo"),
        (BUTTON, "More for grace"),
    ] {
        assert!(shows(&drawn, role, said), "{role:?} {said}: {:?}", labels(&drawn));
    }
    let opened = |menu: MemberMenu, who: &str| {
        let mut window = members_page(true);
        let id = first(&window);
        let message = MembersMessage::Menu(harness::member(who), menu);
        tell(&mut window, id, PlaceMessage::Page(screens::PageMessage::Members(message)));
        window
    };
    let drawn = shown(opened(MemberMenu::Roles, "3"));
    assert!(shows(&drawn, ITEM, "Admin"), "{:?}", labels(&drawn));
    let sent = pressed(&drawn, ITEM, "Admin");
    let admin = || (harness::role_id(ADMIN_ROLE), "Admin".to_string());
    assert!(
        sent.iter().any(|m| matches!(m, WindowMessage::Member(_, MemberAction::GiveRole(role, name), user)
            if (role.clone(), name.clone()) == admin() && user.as_str() == "3")),
        "a press ticks the role: {sent:?}"
    );
    let drawn = shown(opened(MemberMenu::More, "2"));
    for said in ["Reset password", "Kick grace", "Ban grace"] {
        assert!(shows(&drawn, ITEM, said), "{said}: {:?}", labels(&drawn));
    }
    let drawn = shown(members_page(false));
    let rows: Vec<String> = elements(&drawn, SIZE)
        .iter()
        .filter(|found| found.element.accessible_role() == Some(BUTTON))
        .map(named)
        .filter(|name| name.starts_with("More for") || name == "Roles")
        .collect();
    assert_eq!(rows, ["More for Bo"], "an admin acts only on Bo, below them, and gives no role at their own place");
}

#[test]
fn the_roles_page_lists_the_order_and_the_chosen_role_s_editor_reaches_the_model() {
    // Tall enough for the whole editor: what a page scrolls out of sight is not read until it is scrolled to.
    let mut drawn = Drawn::new(roles_page(true), Scheme::Dark, PhysicalSize::new(crate::common::BESIDE_WIDTH, 2600));
    settle(&mut drawn);
    for (role, said) in [
        (MENU, "Roles"),
        (ITEM, "Owner"),
        (ITEM, "Admin"),
        (ITEM, "Member"),
        (BUTTON, "Create role"),
        (FIELD, "Role name"),
        (BUTTON, "Delete role"),
    ] {
        assert!(shows(&drawn, role, said), "{role:?} {said}: {:?}", labels(&drawn));
    }
    assert_eq!(checked(&drawn, SWITCH, "Manage roles"), Some(true), "{:?}", labels(&drawn));
    for found in [
        control(&drawn, ITEM, "Member"),
        control(&drawn, SWITCH, "Manage roles"),
        control(&drawn, BUTTON, "Create role"),
        control(&drawn, BUTTON, "Delete role"),
    ] {
        click(&drawn, found.centre);
    }
    let sent = said(&drawn);
    let role = |message: &WindowMessage, wanted: fn(&screens::RolesMessage) -> bool| matches!(message, WindowMessage::At(_, PlaceMessage::Page(screens::PageMessage::Roles(said))) if wanted(said));
    assert!(sent.iter().any(|m| role(m, |said| matches!(said, screens::RolesMessage::Choose(_)))), "{sent:?}");
    assert!(sent.iter().any(|m| role(m, |said| matches!(said, screens::RolesMessage::Word(_, false)))), "{sent:?}");
    assert!(sent.iter().any(|m| matches!(m, WindowMessage::CreateRole(_))), "{sent:?}");
    assert!(sent.iter().any(|m| matches!(m, WindowMessage::DeleteRole(_))), "{sent:?}");

    let drawn = shown(roles_page(false));
    assert!(!shows(&drawn, FIELD, "Role name"), "{:?}", labels(&drawn));
    assert!(!shows(&drawn, BUTTON, "Delete role"), "{:?}", labels(&drawn));
    let mut window = roles_page(true);
    let id = first(&window);
    let member = screens::RolesMessage::Choose(harness::role_id(MEMBER_ROLE));
    tell(&mut window, id, PlaceMessage::Page(screens::PageMessage::Roles(member)));
    let drawn = shown(window);
    assert!(shows(&drawn, FIELD, "Role name"), "the default role is renamed: {:?}", labels(&drawn));
    assert!(!shows(&drawn, BUTTON, "Delete role"), "and never deleted: {:?}", labels(&drawn));
    let size = PhysicalSize::new(screens::viewport::MOBILE_BELOW as u32 - 1, 600);
    let mut narrow = Drawn::new(roles_page(true), Scheme::Dark, size);
    settle(&mut narrow);
    let found = names_at(&narrow, size);
    assert!(found.contains(&"Roles".to_string()), "a role opened alone goes back to the list: {found:?}");
    assert!(!shows(&narrow, MENU, "Roles"), "and the list is not beside it: {:?}", labels(&narrow));
}

#[test]
fn a_reset_shows_the_temporary_password_once_with_copy_and_done() {
    let drawn = shown(reset_done());
    assert!(shows(&drawn, BUTTON, "Copy") && shows(&drawn, BUTTON, "Done"), "{:?}", labels(&drawn));
    assert!(!shows(&drawn, BUTTON, "Cancel"), "{:?}", labels(&drawn));
    let sent = pressed(&drawn, BUTTON, "Copy");
    assert!(sent.iter().any(|m| matches!(m, WindowMessage::Dialog(DialogMessage::CopyTemporary))), "{sent:?}");
    let sent = pressed(&drawn, BUTTON, "Done");
    assert!(sent.iter().any(|m| matches!(m, WindowMessage::Dialog(DialogMessage::Confirm))), "{sent:?}");
}

#[test]
fn an_owner_leaving_is_offered_to_choose_a_new_owner() {
    let drawn = shown(owner_leaving());
    assert!(shows(&drawn, BUTTON, "Choose a new owner"), "{:?}", labels(&drawn));
    let sent = pressed(&drawn, BUTTON, "Choose a new owner");
    assert!(sent.iter().any(|m| matches!(m, WindowMessage::Dialog(DialogMessage::Confirm))), "{sent:?}");
}

/// The add dialog, with `typed` looked for (a server in the list, so it is found there).
fn adding(typed: Option<&str>) -> Window {
    let mut window = listed(voices());
    window.update(WindowMessage::Add, now());
    if let Some(typed) = typed {
        let id = window.add_dialog().unwrap().id();
        let door = |message| PlaceMessage::Session(screens::SessionMessage::Door(message));
        tell(&mut window, id, door(Message::Where(typed.into())));
        tell(&mut window, id, door(Message::Submit));
    }
    window
}

#[test]
fn a_name_that_does_not_fit_stays_inside_the_pane() {
    let past_the_pane = design::RAIL_WIDTH + design::PANE_WIDTH + 2.0 * design::BORDER_WIDTH;
    for name in ["x".repeat(300), "Α".repeat(120), "e\u{301}".repeat(100)] {
        let drawn = shown(listed(vec![channel("a", &name)]));
        for found in elements(&drawn, SIZE).iter().filter(|found| named(found) == name) {
            let end = found.at.x + found.size.width;
            assert!(end <= past_the_pane + 0.5, "{name:?} runs to {end}, past the pane at {past_the_pane}");
        }
    }
}

#[test]
fn the_voice_settings_say_their_devices_and_send_what_is_done() {
    let size = tall();
    let select = |drawn: &Drawn, label: &str| {
        elements(drawn, size)
            .into_iter()
            .find(|found| found.element.accessible_role() == Some(AccessibleRole::Combobox) && named(found) == label)
            .unwrap_or_else(|| panic!("no select {label}: {:?}", names_at(drawn, size)))
    };
    let shows = |drawn: &Drawn, label: &str| select(drawn, label).element.accessible_value().map(String::from);
    // The control of that name and role, not a title that names it.
    let press = |drawn: &Drawn, role: AccessibleRole, label: &str| {
        let control = elements(drawn, size)
            .into_iter()
            .find(|found| found.element.accessible_role() == Some(role) && named(found) == label)
            .unwrap_or_else(|| panic!("no {role:?} {label}: {:?}", names_at(drawn, size)));
        click(drawn, control.centre);
        said(drawn)
    };

    let mut drawn = Drawn::new(voice_settings(false), Scheme::Dark, size);
    settle(&mut drawn);
    assert_eq!(checked_at(&drawn, size, "Voice & video"), Some(true));
    assert_eq!(checked_at(&drawn, size, "Account"), Some(false));
    assert_eq!(shows(&drawn, "Input device").as_deref(), Some("Headset"), "the headset, in use");
    assert_eq!(shows(&drawn, "Output device").as_deref(), Some("Headset"));
    let sent = press(&drawn, BUTTON, "Play a test sound");
    assert!(
        matches!(&sent[..], [WindowMessage::SettingsRow(screens::RowId::TestSound, screens::RowDid::Pressed)]),
        "{sent:?}"
    );
    let sent = press(&drawn, AccessibleRole::Combobox, "Input device");
    assert!(
        matches!(&sent[..], [WindowMessage::SettingsRow(screens::RowId::InputDevice, screens::RowDid::Opened)]),
        "{sent:?}"
    );
    let sent = press(&drawn, SWITCH, "Automatic gain control");
    assert!(
        matches!(&sent[..], [WindowMessage::SettingsRow(screens::RowId::AutomaticGain, screens::RowDid::Toggled)]),
        "{sent:?}"
    );
    assert!(!names_at(&drawn, size).iter().any(|name| name.contains("Join calls muted")), "no Join calls muted switch");

    // A saved microphone unplugged: the default stands in, and the select says so.
    let mut drawn = Drawn::new(voice_settings(true), Scheme::Dark, size);
    settle(&mut drawn);
    assert_eq!(shows(&drawn, "Input device").as_deref(), Some("Default"), "{:?}", names_at(&drawn, size));

    click(
        &drawn,
        elements(&drawn, size)
            .into_iter()
            .find(|found| found.element.accessible_role() == Some(RADIO) && named(found) == "Account")
            .expect("the Account page in the list")
            .centre,
    );
    key(&drawn, Key::Escape);
    let nav = said(&drawn);
    assert!(
        matches!(&nav[0], WindowMessage::At(_, PlaceMessage::Page(screens::PageMessage::OpenAccount(_)))),
        "{nav:?}"
    );
    assert!(matches!(nav.last(), Some(WindowMessage::CloseDevice)), "{nav:?}");
}

/// Whether the radio named `label` at `size` is chosen.
fn checked_at(drawn: &Drawn, size: PhysicalSize, label: &str) -> Option<bool> {
    elements(drawn, size)
        .into_iter()
        .find(|found| found.element.accessible_role() == Some(RADIO) && named(found) == label)
        .and_then(|found| found.element.accessible_checked())
}

#[test]
fn the_voice_settings_without_a_probe_offer_no_test_sound_and_say_why() {
    let mut window = listed(voices());
    window.update(WindowMessage::OpenDevice(screens::DevicePage::VoiceAndVideo), now());
    // Tall enough that the mic test, at the page's foot, shows unscrolled.
    let size = tall();
    let mut drawn = Drawn::new(window, Scheme::Dark, size);
    settle(&mut drawn);
    let offered = all(&drawn, BUTTON, "Play a test sound");
    if let Some(found) = offered.first() {
        click(&drawn, found.centre);
        assert!(said(&drawn).is_empty(), "nothing to play a sound on yet");
    }
    go(&mut drawn, WindowMessage::Probed(screens::ProbeHeard::Failed(words::Failure::VoiceEngine)));
    let found = names_at(&drawn, size);
    assert!(found.contains(&"Your voice could not be set up on this device.".to_string()), "{found:?}");
}

#[test]
fn an_opened_channel_takes_what_is_typed_next_in_its_composer() {
    let clock = Clock(Instant::now());
    let (window, _) = harness::chatting(&clock);
    let drawn = shown(window);
    typed(&drawn, "h");
    let sent = said(&drawn);
    let drafted = sent.iter().any(|each| {
        matches!(each, WindowMessage::At(_, PlaceMessage::Discussion(screens::DiscussionMessage::Draft(text))) if text == "h")
    });
    assert!(drafted, "{sent:?}");
}

/// Ada in Lounge on a server that serves the search, #general not yet shown over it.
fn in_lounge_with_search() -> (Window, PlaceId) {
    let clock = Clock(Instant::now());
    let (mut window, id) = harness::chatting(&clock);
    harness::every_switch_on(&mut window, &clock, id);
    harness::in_call(&mut window, &clock, id);
    (window, id)
}

/// The buttons that fill the content's header, as `(name, box)` left to right: the header over the content, where the
/// frame puts it at this size.
fn along_the_top(drawn: &Drawn, size: PhysicalSize) -> Vec<Found> {
    let frame = drawn.window.frame(drawn.shown.room());
    let (left, right) = (frame.rail_room() + frame.pane_room(), frame.rail_room() + frame.pane_room() + frame.content);
    let mut found: Vec<Found> = elements(drawn, size)
        .into_iter()
        .filter(|found| matches!(found.element.accessible_role(), Some(BUTTON | AccessibleRole::TextInput)))
        .filter(|found| found.at.y + found.size.height <= design::PANE_HEADER_HEIGHT)
        .filter(|found| found.at.x >= left && found.at.x + found.size.width <= right)
        .collect();
    found.sort_by(|a, b| a.at.x.total_cmp(&b.at.x));
    found
}

/// What fills the content's header, by name.
fn named_along_the_top(drawn: &Drawn, size: PhysicalSize) -> Vec<String> {
    along_the_top(drawn, size).iter().map(named).collect()
}

#[test]
fn the_calls_header_ends_with_its_controls_while_the_shown_call_is_ones_own_and_the_members_toggle_always() {
    let (chat, hide) = (word(Phrase::ShowCallChat), word(Phrase::HideMembers));
    let calls = ["Voice options", "Audio controls", chat.as_str(), hide.as_str()];
    let drawn = shown(call(&["Ada", "Grace"]));
    assert_eq!(named_along_the_top(&drawn, SIZE), calls, "no search served: no field");
    let last = along_the_top(&drawn, SIZE).pop().expect("the members toggle");
    let frame = drawn.window.frame(drawn.shown.room());
    let right = frame.rail_room() + frame.pane_room() + frame.content;
    let end = right - (last.at.x + last.size.width);
    assert!(near(end, design::Space::L.px()), "the header's end: {end}");

    let (window, id) = in_lounge_with_search();
    let mut drawn = shown(window);
    let found = named_along_the_top(&drawn, SIZE);
    let search = |said: &String| said.starts_with("Search");
    assert!(found[..2].iter().all(search), "the field and its magnifier first: {found:?}");
    assert_eq!(found[2..], calls);
    let general = harness::channel_id(harness::GENERAL);
    say(&mut drawn, id, PlaceMessage::Discussion(screens::DiscussionMessage::Open(general)));
    let found = named_along_the_top(&drawn, SIZE);
    let (bell, threads, pins) =
        (word(Phrase::NotificationSettings), word(Phrase::Threads), word(Phrase::PinnedMessages));
    assert_eq!(
        found[..found.len() - 2],
        [bell.as_str(), threads.as_str(), pins.as_str(), hide.as_str()],
        "a text channel shown while the call goes on: in order, no call controls: {found:?}"
    );
    assert!(found[found.len() - 2..].iter().all(search), "the search and its magnifier end it: {found:?}");
}

#[test]
fn a_folded_header_holds_the_same_buttons_with_the_search_as_its_magnifier() {
    let folded = PhysicalSize::new(360, 326);
    let (chat, show) = (word(Phrase::ShowCallChat), word(Phrase::ShowMembers));
    let (channels, threads) = (word(Phrase::ShowChannelsButton), word(Phrase::Threads));
    let (window, id) = in_lounge_with_search();
    let mut drawn = sized(window, folded, false);
    let searching = |found: &[String], at: usize| found.get(at).is_some_and(|said| said.starts_with("Search"));
    let found = named_along_the_top(&drawn, folded);
    assert!(searching(&found, 1), "{found:?}");
    assert_eq!(
        [&found[..1], &found[2..]].concat(),
        [channels.as_str(), "Voice options", "Audio controls", chat.as_str(), show.as_str()],
        "the call: Channels, then the search, then the controls"
    );
    let at_the_edges = |drawn: &Drawn, what: &str| {
        let along = along_the_top(drawn, folded);
        let (first, last) = (along.first().expect("Channels"), along.last().expect("the last button"));
        let right = folded.width as f32 - (last.at.x + last.size.width);
        assert!(
            near(first.at.x, design::ROW_INSET) && near(right, design::Space::L.px()),
            "{what}: its buttons at the edges"
        );
    };
    at_the_edges(&drawn, "the call");
    let general = harness::channel_id(harness::GENERAL);
    say(&mut drawn, id, PlaceMessage::Discussion(screens::DiscussionMessage::Open(general)));
    let found = named_along_the_top(&drawn, folded);
    assert!(searching(&found, 3), "{found:?}");
    assert_eq!(
        [&found[..3], &found[4..]].concat(),
        [word(Phrase::Back).as_str(), "Open channel details for general", threads.as_str()],
        "a text channel: Back, the title, threads, the search; the pins, bell and members are in its sheet"
    );
    at_the_edges(&drawn, "a text channel");
    say(&mut drawn, id, PlaceMessage::Talk(screens::TalkMessage::Show(screens::Roll::Threads)));
    let found = named_along_the_top(&drawn, folded);
    assert!(searching(&found, 1), "{found:?}");
    assert_eq!([&found[..1], &found[2..]].concat(), [channels.as_str(), show.as_str()]);
    at_the_edges(&drawn, "a list");
}

#[test]
fn folded_the_members_column_opens_under_the_header_which_stays_the_screens() {
    let folded = PhysicalSize::new(360, 326);
    let header = design::PANE_HEADER_HEIGHT_MOBILE;
    let (window, id) = in_lounge_with_search();
    let mut drawn = sized(window, folded, false);
    let general = harness::channel_id(harness::GENERAL);
    say(&mut drawn, id, PlaceMessage::Discussion(screens::DiscussionMessage::Open(general)));
    let more = word(Phrase::MoreOptions);
    assert!(
        !along_the_top(&drawn, folded).iter().any(|found| named(found) == more),
        "no More options: the channel sheet holds the members"
    );
    go(&mut drawn, WindowMessage::ToggleMembers);
    let room = drawn.shown.room();
    assert!(
        matches!(drawn.window.frame(room).members, Some(screens::frame::MembersColumn::Over(_))),
        "over the content"
    );
    let members = word(Phrase::Members);
    let column =
        elements(&drawn, folded).into_iter().find(|found| named(found) == members).expect("the members column");
    assert!(
        near(column.at.y, header) && near(column.at.y + column.size.height, folded.height as f32),
        "under the header: {:?} {:?}",
        column.at,
        column.size
    );
    let sent_at = |drawn: &Drawn, at: LogicalPosition| -> Vec<WindowMessage> {
        click(drawn, at);
        // The channel's own reports as it is first drawn are not the press's.
        said(drawn)
            .into_iter()
            .filter(|said| !matches!(said, WindowMessage::At(_, PlaceMessage::Discussion(_))))
            .collect()
    };
    drop(said(&drawn));
    let pressed = sent_at(&drawn, LogicalPosition::new(folded.width as f32 / 3.0, header / 2.0));
    assert!(
        matches!(&pressed[..], [WindowMessage::Details(_, screens::Pane::Content)]),
        "the header's title opens the details: {pressed:?}"
    );
    let pressed = sent_at(&drawn, LogicalPosition::new(2.0, 120.0));
    assert!(matches!(&pressed[..], [WindowMessage::CloseMembers]), "the scrim: {pressed:?}");
}

#[test]
fn the_frame_folds_by_room_and_keeps_every_control_inside_the_window() {
    use screens::frame::DOCKS_FROM;
    use screens::viewport::MOBILE_BELOW;
    let has = |drawn: &Drawn, size: PhysicalSize, said: &str| names_at(drawn, size).iter().any(|name| name == said);
    let splitter = word(Phrase::PaneWidth);
    let channels_button = word(Phrase::ShowChannelsButton);
    let sizes = [
        PhysicalSize::new(design::NARROWEST.0 as u32, design::NARROWEST.1 as u32),
        PhysicalSize::new(MOBILE_BELOW as u32 - 1, 400),
        PhysicalSize::new(MOBILE_BELOW as u32, 400),
        PhysicalSize::new(DOCKS_FROM as u32 - 1, 600),
        PhysicalSize::new(DOCKS_FROM as u32, 600),
        PhysicalSize::new(1280, 800),
        PhysicalSize::new(2560, 1440),
    ];
    for size in sizes {
        let docked = size.width as f32 >= DOCKS_FROM;
        for (kind, make) in [("listed", (|| listed(voices())) as fn() -> Window), ("call", || call(&["Ada", "Grace"]))]
        {
            for open in [false, true] {
                let drawn = sized(make(), size, open);
                let at = format!("{kind} at {size:?}, drawer asked {open}");
                inside(&drawn, size, &at);
                for found in reachable(&drawn, size) {
                    if found.element.accessible_role() == Some(BUTTON) {
                        assert!(
                            found.size.width.min(found.size.height) >= design::SMALL_TARGET,
                            "{at}: {} at {:?} is under a target",
                            named(&found),
                            found.size
                        );
                    }
                }
                assert_eq!(has(&drawn, size, &splitter), docked, "{at}: the splitter only while docked");
                let pane_shown = docked || open;
                // The pane's row, not the folded call header, which names the call's channel too.
                let booth = reachable(&drawn, size)
                    .iter()
                    .any(|found| found.element.accessible_role() == Some(ITEM) && named(found) == "Booth");
                assert_eq!(booth, pane_shown, "{at}: the channels");
                let rail_shown = size.width as f32 >= MOBILE_BELOW || open;
                assert_eq!(has(&drawn, size, "Add a server"), rail_shown, "{at}: the rail");
                // Under the open drawer the header's button is still drawn, and Slint reads all it draws.
                assert_eq!(has(&drawn, size, &channels_button), !docked, "{at}: what opens the channels");
            }
        }
    }
}

#[test]
fn a_voice_channels_row_says_its_chat_is_unread_and_how_many_call_this_account() {
    let said_of = |unread: u32, mentions: u32| {
        let mut window = listed(voices());
        let id = first(&window);
        let standing = screens::ChannelStanding { grants: Grants::default(), read: 0, unread, mentions };
        let lounge = harness::channel_id("b");
        tell(&mut window, id, PlaceMessage::Lobby(screens::LobbyMessage::Standing { channel_id: lounge, standing }));
        names_at(&shown(window), SIZE)
    };
    let has = |found: &[String], said: &str| found.iter().any(|each| each == said);
    let unread = WORDS.say(&words::Sentence::ChannelUnread("Lounge".into()));
    let called = WORDS.say(&words::Sentence::ChannelMentions("Lounge".into(), 2));
    assert!(!has(&said_of(0, 0), &unread), "nothing unread, nothing said");
    assert!(has(&said_of(3, 0), &unread), "{:?}", said_of(3, 0));
    assert!(has(&said_of(3, 2), &called), "{:?}", said_of(3, 2));
}

#[test]
fn a_text_channel_in_a_folded_window_keeps_the_way_to_the_channels() {
    use screens::frame::DOCKS_FROM;
    let button = word(Phrase::ShowChannelsButton);
    for (size, folded) in [(PhysicalSize::new(DOCKS_FROM as u32 - 1, 600), true), (PhysicalSize::new(1280, 800), false)]
    {
        let (window, _) = harness::chatting(&Clock(Instant::now()));
        let drawn = sized(window, size, false);
        assert_eq!(says_at(&drawn, size, &button), folded, "at {size:?}");
    }
}

#[test]
fn the_splitter_drags_steps_and_resets_the_pane() {
    use screens::frame::PanePick;
    let mut drawn = shown(listed(voices()));
    let splitter = word(Phrase::PaneWidth);
    let slider = AccessibleRole::Slider;
    let grip = control(&drawn, slider, &splitter);
    let from = grip.centre;
    let wanted = design::RAIL_WIDTH + design::BORDER_WIDTH + design::PANE_WIDTH + design::BORDER_WIDTH / 2.0;
    assert!(near(from.x, wanted), "the grip stands on the pane's edge: {} against {wanted}", from.x);
    let to = LogicalPosition::new(from.x + 60.0, from.y);
    dragged(&drawn, from, &[to]);
    let dragged = said(&drawn);
    assert!(
        matches!(
            &dragged[..],
            [WindowMessage::Pane(PanePick::To(width)), WindowMessage::Pane(PanePick::Let)]
                if near(*width, design::PANE_WIDTH + 60.0)
        ),
        "{dragged:?}"
    );
    settle(&mut drawn);
    let grip = control(&drawn, slider, &splitter);
    click(&drawn, grip.centre);
    click(&drawn, grip.centre);
    let twice = said(&drawn);
    assert!(twice.iter().any(|each| matches!(each, WindowMessage::Pane(PanePick::Reset))), "{twice:?}");
    let grip = control(&drawn, slider, &splitter);
    grip.element.invoke_accessible_increment_action();
    grip.element.invoke_accessible_decrement_action();
    let keyed = said(&drawn);
    assert!(
        matches!(&keyed[..], [WindowMessage::Pane(PanePick::Wider), WindowMessage::Pane(PanePick::Narrower)]),
        "the splitter steps: {keyed:?}"
    );
}

/// The drawer a desktop window too narrow to dock the pane opens; at the mobile shape the pane is a page of its own,
/// with no scrim.
#[test]
fn escape_and_the_scrim_put_the_drawer_away() {
    let size = PhysicalSize::new(screens::viewport::MOBILE_BELOW as u32, 400);
    let make = || sized(listed(voices()), size, true);
    let drawn = make();
    key(&drawn, Key::Escape);
    let escaped = said(&drawn);
    assert!(matches!(&escaped[..], [WindowMessage::CloseChannels]), "{escaped:?}");
    let drawn = make();
    click(&drawn, LogicalPosition::new(size.width as f32 - 4.0, size.height as f32 / 2.0));
    let pressed = said(&drawn);
    assert!(matches!(&pressed[..], [WindowMessage::CloseChannels]), "{pressed:?}");
    let drawn = make();
    click(&drawn, named_at(&drawn, size, "Booth").centre);
    let joined = said(&drawn);
    assert!(
        joined
            .iter()
            .any(|each| matches!(each, WindowMessage::At(_, PlaceMessage::Lobby(screens::LobbyMessage::Join(_))))),
        "{joined:?}"
    );
}

#[test]
fn ones_own_camera_card_opens_its_popover_from_its_info_button() {
    let mut window = call(&["Ada", "Grace"]);
    let id = first(&window);
    let mut say = |message| tell(&mut window, id, PlaceMessage::Call(message));
    let started = screens::CameraSent::Started { width: 1280, height: 720, encoder: screens::Route::Software };
    say(screens::CallMessage::Camera(started));
    let on = RoomEvent::Started { user_id: harness::member(ADA), track: Track::Camera };
    say(screens::CallMessage::Room(on));
    let looked = screens::Outgoing {
        codec: "H.264".into(),
        encoder: screens::Route::Software,
        width: 1280,
        height: 720,
        scaled_from: None,
        frame_rate: Some(30),
        bits_per_second: 1_500_000,
        frames: 300,
        key_frames_made: 1,
        key_frames_asked: 0,
        resent_bytes: 0,
        restarts: 0,
        limited: false,
        reduced: None,
    };
    say(screens::CallMessage::Camera(screens::CameraSent::Looked(looked)));
    let mut drawn = shown(window);
    let title = word(Phrase::StatsYourCamera);
    assert!(!texts(&drawn).contains(&title), "shut, no popover");
    let card = card_of(&drawn, "Ada").expect("one's own card");
    over(&mut drawn, &card);
    let sent = pressed(&drawn, BUTTON, &word(Phrase::AboutPicture));
    assert!(asks(&sent, &screens::CallMessage::ToggleOwnCameraInfo), "{sent:?}");
    say_to(&mut drawn, id, screens::CallMessage::ToggleOwnCameraInfo);
    assert!(names_at(&drawn, SIZE).contains(&title), "the popover names the camera: {:?}", names_at(&drawn, SIZE));
}

/// `message` of the call at `id` told to the model and the window shown again.
fn say_to(drawn: &mut Drawn, id: PlaceId, message: screens::CallMessage) {
    say(drawn, id, PlaceMessage::Call(message));
}

#[test]
fn a_calls_header_names_the_channel_docked_or_folded_without_a_count() {
    use screens::frame::DOCKS_FROM;
    let header = |size: PhysicalSize| {
        let mut window = listed(voices());
        let id = first(&window);
        let join = screens::LobbyMessage::Join(harness::channel_id("c"));
        tell(&mut window, id, PlaceMessage::Lobby(join));
        let joined = RoomEvent::Joined {
            members: vec![Person::new(harness::member(ADA), ADA), Person::new(harness::member("bo"), "Bo")],
            streams: vec![(harness::member(ADA), Track::Microphone), (harness::member("bo"), Track::Microphone)],
        };
        tell(&mut window, id, PlaceMessage::Call(screens::CallMessage::Room(joined)));
        tell(&mut window, id, PlaceMessage::Call(screens::CallMessage::Room(lanes_up())));
        let drawn = sized(window, size, false);
        // Read while the window lives: an element outlives its window only as an empty handle.
        elements(&drawn, size).iter().map(|found| (named(found), found.at.x)).collect::<Vec<_>>()
    };
    let docked = PhysicalSize::new(DOCKS_FROM as u32, 600);
    let found = header(docked);
    let past_the_pane = design::RAIL_WIDTH + design::PANE_LEAST + 2.0 * design::BORDER_WIDTH;
    assert!(!found.iter().any(|(name, _)| name == "2 people"), "no count");
    assert!(
        found.iter().any(|(name, x)| name.starts_with("ΩΩΩ") && *x >= past_the_pane),
        "docked, the name over the stage"
    );
    let folded = header(PhysicalSize::new(480, 360));
    assert!(!folded.iter().any(|(name, _)| name == "2 people"), "folded, no count");
    assert!(folded.iter().any(|(name, _)| name.starts_with("ΩΩΩ")), "folded, the name");
}

#[test]
fn settings_fold_their_list_in_a_narrow_window_and_keep_every_control_inside_it() {
    use screens::viewport::{DESKTOP_FROM, MOBILE_BELOW};
    let back = word(Phrase::GoBack);
    // Each page, and a page its list always offers: the app's list, or the server's. Beside the roles page the roles
    // stand in the list's place, with the way back to it.
    let back_to_list = word(Phrase::BackToSettings);
    let pages: [(Made, &str); 7] = [
        (("account", account_page), "Appearance"),
        (("appearance", appearance_page), "Appearance"),
        (("voice", || voice_settings(true)), "Appearance"),
        (("overview", || overview_page(false, None)), "Overview"),
        (("invites", invites_page), "Overview"),
        (("members", || members_page(true)), "Overview"),
        (("roles", roles_list_page), "Overview"),
    ];
    let sizes = [
        least(),
        // A phone's width, tall enough that every row of a long page is laid out in view.
        PhysicalSize::new(least().width, 2400),
        PhysicalSize::new(MOBILE_BELOW as u32 - 1, 400),
        PhysicalSize::new(DESKTOP_FROM as u32 - 1, 500),
        PhysicalSize::new(DESKTOP_FROM as u32, 500),
        PhysicalSize::new(1280, 800),
    ];
    for ((name, make), listed) in pages {
        for size in sizes {
            for list in [false, true] {
                let mut drawn = sized(make(), size, false);
                if list {
                    go(&mut drawn, WindowMessage::SettingsList);
                }
                let at_size = format!("{name} at {size:?}, list asked {list}");
                for found in reachable(&drawn, size) {
                    assert!(
                        found.at.x >= -0.5 && found.at.x + found.size.width <= size.width as f32 + 0.5,
                        "{at_size}: {:?} {} at {:?} {:?} is outside the window",
                        found.element.accessible_role(),
                        named(&found),
                        found.at,
                        found.size
                    );
                    if found.element.accessible_role() == Some(BUTTON) {
                        assert!(
                            found.size.width.min(found.size.height) >= design::SMALL_TARGET,
                            "{at_size}: {} at {:?} is under a target",
                            named(&found),
                            found.size
                        );
                    }
                }
                let frame = drawn.window.frame(drawn.shown.room());
                let beside = drawn.window.settings_shown(&frame) == screens::frame::SettingsShown::Beside;
                // The phone settings: Back on a page goes to the list, Back on the list leaves them.
                assert_eq!(says_at(&drawn, size, &back), !beside, "{at_size}: Back wherever the list is not beside");
                let stands_in = name == "roles" && beside;
                let has_list = reachable(&drawn, size).iter().any(|found| match found.element.accessible_role() {
                    Some(RADIO) => named(found) == listed,
                    Some(BUTTON) => stands_in && named(found) == back_to_list,
                    _ => false,
                });
                assert_eq!(has_list, beside || list, "{at_size}: the list");
                let close = word(Phrase::Close);
                assert_eq!(says_at(&drawn, size, &close) && beside, beside, "{at_size}: Close beside the list");
                if !beside && !list {
                    assert!(!says_at(&drawn, size, &close), "{at_size}: a page shown alone has Back, never Close");
                }
            }
        }
    }
    let drawn = sized(account_page(), least(), false);
    click(&drawn, named_at(&drawn, least(), &back).centre);
    let pressed = said(&drawn);
    assert!(matches!(&pressed[..], [WindowMessage::SettingsList]), "{pressed:?}");
}

/// The mobile list of settings pages, scrolled, is as it was left when a page is left for it.
#[test]
fn the_settings_list_comes_back_scrolled_as_it_was_left() {
    let phone = PhysicalSize::new(390, 360);
    let mut drawn = sized(account_page(), phone, false);
    go(&mut drawn, WindowMessage::SettingsList);
    let appearance = word(Phrase::Appearance);
    let top = control(&drawn, RADIO, &appearance).at.y;
    wheel(&drawn, LogicalPosition::new(195.0, 200.0), -120.0);
    settle(&mut drawn);
    let scrolled = control(&drawn, RADIO, &appearance).at.y;
    assert!(scrolled < top - 50.0, "the list scrolled: {top} to {scrolled}");
    assert!(drawn.window.settings_list_scroll() > 50.0, "the model holds it");
    press(&mut drawn, RADIO, &appearance);
    assert!(!shows(&drawn, TEXT, &word(Phrase::SignOutAction)), "the page is open");
    go(&mut drawn, WindowMessage::SettingsList);
    assert!(near(control(&drawn, RADIO, &appearance).at.y, scrolled), "back where it was left");
}

/// The mobile settings fade out the list and the page for 150 ms, and swap at once when motion is reduced.
#[test]
fn the_settings_list_and_a_page_fade_over_the_content_time_unless_motion_is_reduced() {
    for (motion, fades) in [(design::MotionPreference::Full, true), (design::MotionPreference::Reduced, false)] {
        let mut drawn = sized(account_page(), PhysicalSize::new(390, 800), false);
        drawn.shown.look(ui::theme::Look { scheme: Scheme::Dark, zoom: design::Zoom::DEFAULT, motion });
        go(&mut drawn, WindowMessage::SettingsList);
        headless::wait(design::SETTINGS_CONTENT_FADE * 2);
        settle(&mut drawn);
        let list = word(Phrase::SignOutAction);
        assert!(texts(&drawn).contains(&list), "{motion:?}: the list is drawn");
        press(&mut drawn, RADIO, &word(Phrase::Appearance));
        assert_eq!(texts(&drawn).contains(&list), fades, "{motion:?}: the list stays while it fades out");
        headless::wait(design::SETTINGS_HEADER_FADE);
        settle(&mut drawn);
        assert_eq!(texts(&drawn).contains(&list), fades, "{motion:?}: the content takes longer than the header");
        headless::wait(design::SETTINGS_CONTENT_FADE);
        settle(&mut drawn);
        assert!(!texts(&drawn).contains(&list), "{motion:?}: the page is in");
    }
}

/// A window dragged narrow turns to the phone's settings and keeps them until it is desktop wide again.
#[test]
fn settings_keep_the_phone_shape_until_the_window_is_desktop_wide_again() {
    use screens::frame::SettingsShown;
    use screens::viewport::{DESKTOP_FROM, MOBILE_BELOW};
    let mut drawn = sized(appearance_page(), PhysicalSize::new(1280, 800), false);
    let shape = |drawn: &Drawn| drawn.window.settings_shown(&drawn.window.frame(drawn.shown.room()));
    assert_eq!(shape(&drawn), SettingsShown::Beside);
    for (width, beside) in
        [(MOBILE_BELOW as u32 - 1, false), (DESKTOP_FROM as u32 - 1, false), (DESKTOP_FROM as u32, true)]
    {
        drawn.shown.component().window().set_size(PhysicalSize::new(width, 800));
        settle(&mut drawn);
        assert_eq!(shape(&drawn) == SettingsShown::Beside, beside, "{width} wide");
    }
}

/// A call with its audio controls open.
fn audio_open() -> Window {
    let mut window = call(&["Ada", "Grace", "Bo"]);
    let id = first(&window);
    tell(&mut window, id, PlaceMessage::Call(screens::CallMessage::AudioControls));
    window
}

/// The call with the menu of microphones and speakers open over the call bar.
fn devices_open() -> Window {
    let mut window = call(&["Ada Lovelace", "Grace Hopper", "Μαργαρίτα"]);
    let id = first(&window);
    tell(&mut window, id, PlaceMessage::Call(screens::CallMessage::Sound(sound())));
    tell(&mut window, id, PlaceMessage::Call(screens::CallMessage::Devices));
    window
}

/// The call with the popover of how its connection is open over the call panel, as it looks mid-call on a fair link.
fn connection_open() -> Window {
    let mut window = call(&["Ada Lovelace", "Grace Hopper"]);
    let id = first(&window);
    let flow = |bits_per_second, packets| screens::Flow { bits_per_second, packets };
    let health = screens::Health {
        round_trip: Some(screens::RoundTrip { took: Duration::from_millis(172), on: screens::MeasuredOn::Route }),
        quality: Some(screens::Quality::Fair),
        sending: flow(48_000, 12_408),
        receiving: flow(96_000, 24_117),
        lost: 9,
        up_bytes: 12_400_000,
        down_bytes: 48_100_000,
    };
    tell(&mut window, id, PlaceMessage::Call(screens::CallMessage::Health(health)));
    tell(&mut window, id, PlaceMessage::Call(screens::CallMessage::Stats));
    window
}

/// A server's owner just arrived at it from an owner's invite: the set-up dialog asks for a name and a colour, with
/// the colour's picker open when `picking`.
fn setting_up(picking: bool) -> Window {
    let (mut window, _) = Window::launch(Vec::new(), None, Instant::now());
    let adding = window.welcome_door().unwrap().id();
    let code = "Ow9kP2".to_string() + &"a".repeat(proto::rules::TOKEN_LEN - 6);
    let door = |message| PlaceMessage::Session(screens::SessionMessage::Door(message));
    tell(&mut window, adding, door(Message::Where(format!("https://chat.example.invalid/join#{code}"))));
    tell(&mut window, adding, door(Message::Submit));
    let server = Server { ..server("chat.example.invalid", "Night Owls") };
    let found =
        screens::Found { server, invite: Some(screens::Invite::Works { until: Some(0), owner: true, channel: None }) };
    tell(&mut window, adding, door(Message::Reported(Heard::Found(Ok(found)))));
    tell(&mut window, adding, door(Message::Submit));
    tell(&mut window, adding, door(Message::Username(ADA.into())));
    let password = || Secret::new("evening games with friends".into());
    tell(&mut window, adding, door(Message::Password(password())));
    tell(&mut window, adding, door(Message::Again(password())));
    tell(&mut window, adding, door(Message::Submit));
    let standing = Standing {
        place: proto::rules::Place::OWNER,
        grants: proto::rules::Grant::ALL.into_iter().collect(),
        ..harness::standing_as(ADA)
    };
    let admitted = screens::Admitted { token: None, named: None, standing };
    tell(&mut window, adding, door(Message::Reported(Heard::Registered(Ok(admitted)))));
    if picking {
        let toggle = screens::SetUpMessage::Colour(Picking::Toggle);
        window.update(WindowMessage::Dialog(DialogMessage::SetUp(toggle)), now());
    }
    window
}

/// A state named for its reference, the part of the window it shows (none: the whole window) and what builds the
/// window of its fixture, the way the state is reached: by messages.
type State = (&'static str, Option<Part<'static>>, fn() -> Window);

/// The panel of the one dialog open: the card alone, the scrim and the window behind it left out (the scrim has its own
/// reference, `dialog`).
fn panel() -> Part<'static> {
    Part::component("DialogPanel").layered()
}

/// The side pane of the open server, Night Owls, with the user panel floated over its foot.
fn side_pane() -> Part<'static> {
    Part::control(AccessibleRole::Navigation, "Night Owls").span(Part::component("UserPanelRegion"))
}

/// The rail, with the user panel floated over its foot and the pane's.
fn rail_and_panel() -> Part<'static> {
    Part::component("RailRegion").span(Part::component("UserPanelRegion"))
}

/// A menu and the submenu open beside it.
fn menu_and_sub() -> Part<'static> {
    Part::component("MenuCard").span(Part::component("Submenu")).layered()
}

/// A person's popover with an administrator's rows, from the card to its last row.
fn person_popover() -> Part<'static> {
    Part::component("PersonCard").span(Part::control(ITEM, "Take out of voice")).layered()
}

/// A window of a fixture, for each state the person meets, each cut to the region it proves; the whole window is
/// the smoke of the lobby, a call, a server signed out of, the members page and the account page. Built when asked,
/// so a state timed by the clock (a toast) is drawn as it was made.
fn states() -> Vec<State> {
    vec![
        ("no-servers", Some(Part::component("StatusSlate")), || launched(0)),
        ("lobby", None, || listed(voices())),
        ("lobby-empty", Some(side_pane()), || listed(Vec::new())),
        ("joining", Some(Part::component("CallContent")), joining),
        ("call", None, || call(&["Ada Lovelace", "Grace Hopper", "Μαργαρίτα"])),
        ("lost", Some(Part::component("PlaceContent")), lost),
        ("down", Some(Part::component("PlaceContent")), down),
        ("signed-out-reset", None, || signed_out(CloseReason::PasswordReset)),
        ("signed-out-deleted", Some(Part::component("DoorSteps")), || signed_out(CloseReason::AccountDeleted)),
        ("menu-open", Some(Part::component("MenuCard").layered()), menu_open),
        ("header-popout", Some(Part::component("MenuCard").layered()), popout_open),
        ("asked-sign-out", Some(panel()), || asked(Pick::SignOut)),
        ("asked-remove", Some(panel()), || asked(Pick::Remove)),
        ("left-wrong", Some(panel()), left_wrong),
        ("owner-leaving", Some(panel()), owner_leaving),
        ("adding", Some(panel()), || adding(None)),
        ("adding-typed", Some(panel()), || adding(Some("chat.example.invalid"))),
        ("owner-menu", Some(Part::component("MenuCard").layered()), owner_menu),
        ("owner-popout", Some(Part::component("MenuCard").layered()), owner_popout),
        ("owner-menu-unread", Some(Part::component("MenuCard").layered()), owner_menu_unread),
        ("owner-menu-settings", Some(menu_and_sub()), || owner_menu_sub(screens::ServerSub::Settings)),
        ("owner-menu-mute", Some(menu_and_sub()), || owner_menu_sub(screens::ServerSub::Mute)),
        ("owner-menu-muted", Some(Part::component("MenuCard").layered()), owner_menu_muted),
        ("inviting", Some(panel()), inviting),
        ("inviting-settings", Some(panel()), inviting_settings),
        ("invites-page", Some(Part::component("SettingsContent")), invites_page),
        ("invites-page-empty", Some(Part::component("SettingsContent")), invites_page_empty),
        ("invites-page-failed", Some(Part::component("SettingsContent")), invites_page_failed),
        ("invite-revoking", Some(Part::component("SettingsContent")), invite_revoking),
        ("members-page-owner", None, || members_page(true)),
        ("members-page-admin", Some(Part::component("SettingsContent")), || members_page(false)),
        ("reset-asked", Some(panel()), reset_asked),
        ("reset-done", Some(panel()), reset_done),
        ("transfer-asked", Some(panel()), transfer_asked),
        ("pane-owner", Some(side_pane()), || owner().0),
        ("pane-owner-calls", Some(side_pane()), owner_with_calls),
        ("pane-owner-unread", Some(side_pane()), owner_with_unread),
        ("pane-owner-limits", Some(side_pane()), owner_with_limits),
        ("channel-create", Some(panel()), || channel_asked(None)),
        ("channel-rename", Some(panel()), || channel_asked(Some(ChannelAction::Rename))),
        ("channel-delete", Some(panel()), || channel_asked(Some(ChannelAction::Delete))),
        ("account-page", None, account_page),
        ("password-form", Some(panel()), || password_form(false)),
        ("password-form-filled", Some(panel()), || password_form(true)),
        ("password-wrong", Some(panel()), password_wrong),
        ("devices-open", Some(Part::component("DevicesPanel").layered()), devices_open),
        ("connection-open", Some(Part::component("StatsPopover").layered()), connection_open),
        ("voice-settings", Some(Part::component("SettingsContent")), || voice_settings(false)),
        ("voice-settings-away", Some(Part::component("SettingsContent")), || voice_settings(true)),
        ("stage-notice", Some(Part::component("CallContent")), stage_notice),
        ("toast-in-call", Some(Part::component("CallContent")), toast_in_call),
        ("members-refused", Some(Part::component("SettingsContent")), members_refused),
        ("voice-settings-noticed", Some(Part::component("SettingsContent")), voice_settings_noticed),
        ("person-menu-open", Some(person_popover()), person_menu_open),
        ("person-menu-held", Some(person_popover()), person_menu_held),
        ("held-in-call", Some(Part::component("CallStage")), held_in_call),
        ("taken-out", Some(Part::component("EndCard")), taken_out),
        ("account-named", Some(Part::component("SettingsContent")), || account_named(None)),
        ("account-named-long", Some(Part::component("SettingsContent")), || {
            account_named(Some("Countess Ada of the long evenings"))
        }),
        ("profile-refused", Some(Part::component("SettingsContent")), profile_refused),
        ("appearance-page", Some(Part::component("SettingsContent")), appearance_page),
        ("overview-page", Some(Part::component("SettingsContent")), || overview_page(false, None)),
        ("overview-picking", Some(Part::component("SettingsContent")), || overview_page(true, None)),
        ("overview-long-name", Some(Part::component("SettingsContent")), || {
            overview_page(false, Some("Night Owls, the late-night gaming and film club for everyone who stays up"))
        }),
        ("in-call-elsewhere", Some(rail_and_panel()), || in_call_elsewhere(false)),
        ("in-call-elsewhere-ended", Some(rail_and_panel()), || in_call_elsewhere(true)),
        ("overview-picture-held", Some(Part::component("SettingsContent")), || overview_picture(&Stage::Held)),
        ("overview-picture-uploading", Some(Part::component("SettingsContent")), || {
            overview_picture(&Stage::Uploading)
        }),
        ("overview-picture-refused", Some(Part::component("SettingsContent")), || overview_picture(&Stage::Refused)),
        ("notifications-page", Some(Part::component("SettingsContent")), notifications_page),
        ("asked-quit", Some(panel()), asked_quit),
        ("view-menu", Some(Part::control(DIALOG, "Voice options").layered()), view_menu),
        ("startup-page", Some(Part::component("SettingsContent")), startup_page),
        ("startup-page-no-tray-icon", Some(Part::component("SettingsContent")), startup_page_without_tray_icon),
        ("roles-page-owner", Some(Part::component("SettingsContent")), || roles_page(true)),
        ("roles-page-admin", Some(Part::component("SettingsContent")), || roles_page(false)),
        ("member-menu-roles", Some(Part::component("MenuCard").layered()), || {
            member_menu_open(screens::MemberMenu::Roles)
        }),
        ("member-menu-more", Some(Part::component("MenuCard").layered()), || {
            member_menu_open(screens::MemberMenu::More)
        }),
        ("invite-custom", Some(panel()), || invite_custom("12")),
        ("invite-custom-over", Some(panel()), || invite_custom("101")),
        ("invite-role-menu", Some(Part::component("MenuCard").layered()), invite_role_menu),
        ("held-own-muted", Some(Part::component("CallContent")), || held_own(true)),
        ("held-own", Some(Part::component("CallContent")), || held_own(false)),
        ("invite-made", Some(panel()), invite_made),
        ("bans-page", Some(Part::component("SettingsContent")), bans_page),
        ("bans-page-empty", Some(Part::component("SettingsContent")), bans_page_empty),
        ("bans-asked", Some(panel()), bans_asked),
        ("channel-overview", Some(Part::component("SettingsContent")), || channel_page(screens::ChannelPage::Overview)),
        ("channel-permissions", Some(Part::component("SettingsContent")), || {
            channel_page(screens::ChannelPage::Permissions)
        }),
        ("section-tree", Some(Part::component("SettingsContent")), section_tree_open),
    ]
}

/// The invite dialog's link made from its settings.
fn invite_made() -> Window {
    let mut window = inviting_settings();
    let id = first(&window);
    window.update(WindowMessage::Dialog(DialogMessage::Confirm), now());
    link_made(&mut window, id);
    window
}

/// Revoke asked of the banned member on the Bans tab.
fn bans_asked() -> Window {
    let mut window = bans_page();
    let id = first(&window);
    window.update(WindowMessage::Member(id, MemberAction::Unban, harness::member("3")), now());
    window
}

/// The Lounge's own window on `page`, its overrides read: members barred from reading it, Bo let in.
fn channel_page(page: screens::ChannelPage) -> Window {
    use proto::chatkord_v1::{ChannelOverwrite, OverwriteState, channel_overwrite::Whom};
    let (mut window, id) = owner();
    harness::people_listed(&mut window, &Clock(Instant::now()), id);
    harness::roles_listed(&mut window, &Clock(Instant::now()), id);
    let key = screens::ListKey::Channel(harness::channel_id("b"));
    tell(&mut window, id, PlaceMessage::Page(screens::PageMessage::OpenChannelSettings(key)));
    tell(&mut window, id, PlaceMessage::Page(screens::PageMessage::ChannelPage(page)));
    if page == screens::ChannelPage::Permissions {
        let read = proto::rules::Grant::ChannelRead.word().to_string();
        let mark = |whom, state: OverwriteState| ChannelOverwrite {
            whom: Some(whom),
            word: read.clone(),
            state: state.into(),
        };
        let marks = vec![
            mark(Whom::RoleId(MEMBER_ROLE.into()), OverwriteState::Deny),
            mark(Whom::UserId("bo".into()), OverwriteState::Allow),
        ];
        let told = screens::ServerMessage::Overwrites { channel: harness::channel_id("b"), listed: Ok(marks) };
        tell(&mut window, id, PlaceMessage::Server(told));
    }
    window
}

/// The Appearance page with its sections' tops measured and the second one in view, its tree beneath its row.
fn section_tree_open() -> Window {
    let mut window = appearance_page();
    let target = window.settings_target().expect("a page is open");
    let sections: Vec<_> = window.sections_shown(target).iter().map(|section| section.id).collect();
    let mut top = 0.0_f32;
    for id in sections {
        window.update(WindowMessage::Spy(screens::SpyMessage::Top(id, top)), now());
        top += 400.0;
    }
    window.update(WindowMessage::Spy(screens::SpyMessage::Scrolled { by: 380.0, reach: 2000.0, height: 600.0 }), now());
    window
}

/// The lobby with a join to the first voice channel asked.
fn joining() -> Window {
    let mut window = listed(voices());
    let id = first(&window);
    tell(&mut window, id, PlaceMessage::Lobby(screens::LobbyMessage::Join(harness::channel_id("a"))));
    window
}

/// An administrator muted this account for everyone, its own mute `muted`: the microphone on the danger ground, its
/// icon the own mute, and the stage saying what the microphone is once the hold is lifted.
fn held_own(muted: bool) -> Window {
    let mut window = call(&["Ada Lovelace", "Bo"]);
    let id = first(&window);
    let ada = harness::member("ada lovelace");
    let state = choices::State { mic_muted: muted, deafened: false };
    tell(
        &mut window,
        id,
        PlaceMessage::Call(screens::CallMessage::Room(RoomEvent::State { user_id: ada.clone(), state })),
    );
    tell(
        &mut window,
        id,
        PlaceMessage::Call(screens::CallMessage::Room(RoomEvent::Held {
            user_id: ada,
            held: choices::Held { muted: true, deafened: false },
        })),
    );
    window
}

/// How far a picture on Overview has gone.
enum Stage {
    Held,
    Uploading,
    Refused,
}

/// Overview at a server whose picture the host has ready (the rail shows it too): held, a new one going up, or one
/// refused as too big.
fn overview_picture(stage: &Stage) -> Window {
    use screens::picture_row::{Message as Row, Picked};
    let owl = proto::files::FileId::from_bytes([7; proto::files::FileId::LEN]);
    let (mut window, id) = owner();
    let identity = terms::ServerIdentity { name: Some("Night Owls".into()), colour: None, picture: Some(owl) };
    let greeted = screens::ServerMessage::Greeted { identity, limits: terms::FileLimits::default() };
    tell(&mut window, id, PlaceMessage::Server(greeted));
    tell(&mut window, id, PlaceMessage::Server(screens::ServerMessage::PictureReady(owl)));
    window.update(WindowMessage::Pick(id, Pick::Page(screens::Page::Overview)), now());
    if matches!(stage, Stage::Held) {
        return window;
    }
    let page = |row| PlaceMessage::Page(screens::PageMessage::Picture(row));
    tell(&mut window, id, page(Row::Choose));
    tell(&mut window, id, page(Row::Picked(Picked::File(vec![0; 16]))));
    if matches!(stage, Stage::Refused) {
        let refusal = proto::files::FileRefusal::TooLarge;
        let big = terms::FileError::Refused { kind: proto::files::FileKind::ServerPicture, refusal };
        tell(&mut window, id, page(Row::Uploaded(Err(big))));
    }
    window
}

/// The window iced's references were drawn at.
const REFERENCE: PhysicalSize = PhysicalSize::new(960, 600);

/// A window tall enough to show a part of the profile page below [`REFERENCE`]'s fold, its picker open.
const TALL: PhysicalSize = PhysicalSize::new(960, 1100);

#[test]
fn each_screen_is_the_reference_in_both_schemes() {
    let mut failed = Vec::new();
    for scheme in Scheme::ALL {
        for (name, part, make) in states() {
            let drawn = drawn_in(make(), scheme, REFERENCE);
            let reference = named_in(&format!("app-{name}"), scheme);
            let held = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| match part {
                Some(part) => drawn.matches_part(&part, &reference),
                None => drawn.matches_window(&reference),
            }));
            if held.is_err() {
                failed.push(reference);
            }
        }
    }
    assert!(failed.is_empty(), "not their references: {failed:?}");
}

#[test]
fn every_screen_fits_the_least_window_and_keeps_its_targets() {
    use std::collections::BTreeMap;
    let side = |drawn: &Drawn, size: PhysicalSize| -> BTreeMap<String, f32> {
        let mut sides = BTreeMap::new();
        for found in reachable(drawn, size) {
            if found.element.accessible_role() == Some(BUTTON) {
                let least_side: &mut f32 = sides.entry(named(&found)).or_insert(f32::MAX);
                *least_side = least_side.min(found.size.width.min(found.size.height));
            }
        }
        sides
    };
    let wide = PhysicalSize::new(1280, 1600);
    let at_wide: Vec<_> = states().into_iter().map(|(_, _, make)| side(&sized(make(), wide, false), wide)).collect();
    for size in [least(), PhysicalSize::new(480, 360), PhysicalSize::new(640, 400)] {
        let tall = PhysicalSize::new(size.width, 1600);
        for (at, (_, _, make)) in states().into_iter().enumerate() {
            let drawn = sized(make(), size, false);
            for found in reachable(&drawn, size) {
                assert!(
                    found.at.x >= -0.5 && found.at.x + found.size.width <= size.width as f32 + 0.5,
                    "state {at} at {size:?}: {} at {:?} is past the window's side",
                    named(&found),
                    found.at
                );
            }
            for (said, narrow) in side(&sized(make(), tall, false), tall) {
                let roomy = at_wide[at].get(&said).copied().unwrap_or(design::SMALL_TARGET);
                assert!(
                    narrow >= design::SMALL_TARGET.min(roomy) - 0.5,
                    "state {at} at {size:?}: {said} is {narrow} px across, {roomy} in a wide window"
                );
            }
        }
    }
}

/// A window named for what it shows, and what makes it.
type Made = (&'static str, fn() -> Window);

#[test]
fn what_opens_over_the_window_stays_inside_it() {
    let opened: [Made; 6] = [
        ("audio controls", audio_open),
        ("device menu", devices_open),
        ("connection", connection_open),
        ("person menu", person_menu_open),
        ("invite dialog", inviting),
        ("add dialog", || adding(None)),
    ];
    for size in [least(), PhysicalSize::new(480, 360)] {
        for (name, make) in opened {
            let drawn = sized(make(), size, false);
            let found = reachable(&drawn, size);
            for each in &found {
                assert!(
                    each.at.x >= -0.5 && each.at.x + each.size.width <= size.width as f32 + 0.5,
                    "{name} at {size:?}: {} at {:?} runs past the window",
                    named(each),
                    each.at
                );
            }
            // A control in a dialog keeps inside the dialog's box. Cards are boxes too, under what opens over them: a
            // control is in the last box laid before it that its middle is in, the one drawn over the rest.
            let boxed = |each: &Found| each.element.accessible_role() == Some(DIALOG);
            for (at, each) in found.iter().enumerate().filter(|(_, each)| !boxed(each)) {
                let inside = |dialog: &&Found| {
                    each.centre.x > dialog.at.x
                        && each.centre.x < dialog.at.x + dialog.size.width
                        && each.centre.y > dialog.at.y
                        && each.centre.y < dialog.at.y + dialog.size.height
                };
                if let Some(dialog) = found[..at].iter().rev().filter(|dialog| boxed(dialog)).find(inside) {
                    assert!(
                        each.at.x >= dialog.at.x - 0.5
                            && each.at.x + each.size.width <= dialog.at.x + dialog.size.width + 0.5,
                        "{name} at {size:?}: {} at {:?} runs past {}",
                        named(each),
                        each.at,
                        named(dialog)
                    );
                }
            }
        }
    }
}

#[test]
fn the_set_up_dialog_takes_what_is_typed_first_as_the_server_s_name() {
    let drawn = shown(setting_up(false));
    typed(&drawn, "N");
    let sent = said(&drawn);
    let named = sent.iter().any(|each| {
        matches!(each, WindowMessage::Dialog(DialogMessage::SetUp(screens::SetUpMessage::Name(typed))) if typed.ends_with('N'))
    });
    assert!(named, "{sent:?}");
}

#[test]
fn the_set_up_dialog_with_its_picker_open_scrolls_in_a_short_window() {
    for size in [PhysicalSize::new(742, 691), least()] {
        let mut drawn = sized(setting_up(true), size, false);
        // What is scrolled out of view is not listed, so the picker at the dialog's end is scrolled to.
        wheel(&drawn, LogicalPosition::new(size.width as f32 / 2.0, size.height as f32 / 2.0), -2000.0);
        settle(&mut drawn);
        // The dialog's popup takes every press and keeps Tab, so what its scrim covers is out of reach.
        let found: Vec<Found> = headless::laid(drawn.shown.component())
            .into_iter()
            .filter_map(|(element, corner)| {
                let (x, y) = corner?;
                let (place, extent) = (element.absolute_position(), element.size());
                let at = LogicalPosition::new(x + place.x, y + place.y);
                let role = element.accessible_role().filter(|role| *role != AccessibleRole::None);
                (role.is_some() && extent.width > 0.0 && extent.height > 0.0).then(|| Found {
                    element,
                    centre: LogicalPosition::new(at.x + extent.width / 2.0, at.y + extent.height / 2.0),
                    at,
                    size: extent,
                })
            })
            .collect();
        let dialog =
            found.iter().find(|each| each.element.accessible_role() == Some(DIALOG)).expect("the set-up dialog");
        assert!(
            dialog.at.y >= 0.0 && dialog.at.y + dialog.size.height <= size.height as f32 + 0.5,
            "{size:?}: {:?} {:?}",
            dialog.at,
            dialog.size
        );
        let hex = found
            .iter()
            .find(|each| each.element.accessible_role() == Some(FIELD) && named(each) == "Hex")
            .unwrap_or_else(|| panic!("{size:?}: the Hex field in {:?}", found.iter().map(named).collect::<Vec<_>>()));
        assert!(near(hex.size.height, design::FIELD_HEIGHT), "{size:?}: Hex is whole at {:?}", hex.size);
        for each in found.iter().filter(|each| each.element.accessible_role() != Some(DIALOG)) {
            assert!(
                each.at.x >= dialog.at.x - 0.5 && each.at.x + each.size.width <= dialog.at.x + dialog.size.width + 0.5,
                "{size:?}: {:?} {} at {:?} {:?} runs past the dialog",
                each.element.accessible_role(),
                named(each),
                each.at,
                each.size
            );
        }
    }
}

/// Book club, opened, presented another key than the one this device trusts for it as it signed in again by itself.
fn key_changed() -> Window {
    let mut window = launched(1);
    let id = window.places()[1].id();
    tell(&mut window, id, flow(token()));
    let key = |kept: &str| proto::pin::KeyPin::parse(kept).unwrap();
    let changed = terms::LinkError::KeyChanged {
        trusted: key("b41c9e0733af5d208c6ef1a904732b5ed9c26f18a07b4e9513f6c8d47a20e3b1"),
        presented: key("7e05d2a891c43b6f0a9d5e21c7f084b32f6c9b17e4d806a5c3e9718b5d0fa264"),
    };
    tell(&mut window, id, flow(Report::Unreached(changed)));
    window.update(WindowMessage::Open(id), now());
    window
}

#[test]
fn a_changed_key_shows_both_fingerprints_and_offers_remove_or_trust() {
    let window = key_changed();
    let books = window.places()[1].id();
    let drawn = shown(window);
    let found = names_at(&drawn, SIZE);
    for said in [
        "The identity of Book club has changed",
        "Previous fingerprint",
        "B41C 9E07 33AF 5D20",
        "New fingerprint",
        "7E05 D2A8 91C4 3B6F",
        "Not connected.",
        "Not connected",
    ] {
        assert!(found.iter().any(|name| name.contains(said)), "{said}: {found:?}");
    }
    assert!(shows(&drawn, ITEM, "Book club, selected, temporarily unavailable"), "{:?}", labels(&drawn));
    click(&drawn, control(&drawn, BUTTON, "Remove from this device").centre);
    click(&drawn, control(&drawn, BUTTON, "Trust the new certificate").centre);
    let sent = said(&drawn);
    assert!(
        matches!(&sent[..], [
            WindowMessage::Remove(removed),
            WindowMessage::At(trusted, PlaceMessage::Session(screens::SessionMessage::TrustNewKey)),
        ] if *removed == books && *trusted == books),
        "{sent:?}"
    );
}

/// How far an update gets in a test.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Reached {
    Unchecked,
    Checking,
    UpToDate,
    Downloading,
    Ready,
    CheckFailed,
    DownloadFailed,
}

/// The wall clock a test's updates are told.
fn wall() -> std::time::SystemTime {
    std::time::SystemTime::UNIX_EPOCH + Duration::from_secs(1_800_000_000)
}

/// `window` told its build offers updates, then as far as `reached` by the messages the host and a person send.
fn update_reached(window: &mut Window, reached: Reached) {
    let mut tell = |message| drop(window.update(WindowMessage::Update(message), now()));
    tell(UpdateMessage::Offered(wall()));
    if reached == Reached::Unchecked {
        return;
    }
    tell(UpdateMessage::Check);
    let found = match reached {
        Reached::Checking => return,
        Reached::UpToDate => UpdateFound::Nothing,
        Reached::CheckFailed => UpdateFound::Failed,
        Reached::Unchecked | Reached::Downloading | Reached::Ready | Reached::DownloadFailed => {
            UpdateFound::Newer("0.9.1".into())
        }
    };
    tell(UpdateMessage::Checked { at: wall(), found });
    match reached {
        Reached::Downloading => tell(UpdateMessage::Progress(screens::Percent::new(64))),
        Reached::Ready => tell(UpdateMessage::Placed),
        Reached::DownloadFailed => tell(UpdateMessage::NotPlaced),
        Reached::Unchecked | Reached::Checking | Reached::UpToDate | Reached::CheckFailed => {}
    }
}

/// Settings › Licenses with the design's notices read, or none in a build without a package; `open` is the group
/// folded open, if one is. A package offers updates and was found up to date; a build without one offers none.
pub(crate) fn about_chatkord(packaged: bool, open: Option<usize>) -> Window {
    let mut window = listed(voices()).built_as(harness::BUILD);
    if packaged {
        update_reached(&mut window, Reached::UpToDate);
    }
    window.update(WindowMessage::OpenDevice(screens::DevicePage::Licences), now());
    window.update(WindowMessage::NoticesRead(packaged.then(harness::notices)), now());
    if let Some(group) = open {
        window.update(WindowMessage::ToggleNotice(group), now());
    }
    window
}

/// Settings › Advanced with the update as far as `reached`, in a call or not.
pub(crate) fn about_updates(reached: Reached, in_voice: bool) -> Window {
    let mut window = if in_voice { call(&["Ada", "Bo"]) } else { listed(voices()) }.built_as(harness::BUILD);
    update_reached(&mut window, reached);
    window.update(WindowMessage::OpenDevice(screens::DevicePage::Advanced), now());
    window
}

/// Settings › Advanced in a package, which offers updates and was found up to date, or in a build without one.
fn advanced_page(packaged: bool) -> Window {
    let mut window = listed(voices()).built_as(harness::BUILD);
    if packaged {
        update_reached(&mut window, Reached::UpToDate);
    }
    window.update(WindowMessage::OpenDevice(screens::DevicePage::Advanced), now());
    window
}

/// Each of the window's servers told to have greeted with its release.
fn greeted_with(drawn: &mut Drawn, builds: &[&str]) {
    let places: Vec<PlaceId> = drawn.window.places().iter().map(screens::Place::id).collect();
    for (id, build) in places.into_iter().zip(builds) {
        let build = terms::ServerBuild::read(build).ok().flatten();
        tell(&mut drawn.window, id, PlaceMessage::Server(screens::ServerMessage::Built(build)));
    }
    drawn.shown.show(&drawn.window);
    settle(drawn);
}

#[test]
fn the_list_s_foot_names_the_open_servers_release_beside_the_clients_own() {
    let size = tall();
    let mut drawn = Drawn::new(about_chatkord(true, None), Scheme::Dark, size);
    settle(&mut drawn);
    assert!(shows_text_at(&drawn, size, "Client"), "{:?}", names_at(&drawn, size));
    assert!(!says_at(&drawn, size, "Night Owls 0.9.0"), "no server named a release: {:?}", names_at(&drawn, size));
    greeted_with(&mut drawn, &["0.9.0", "0.8.2"]);
    // Under the list, beside the client's own build: the settings are the open server's.
    assert!(says_at(&drawn, size, "Night Owls 0.9.0"), "{:?}", names_at(&drawn, size));
    assert!(!says_at(&drawn, size, "Book club 0.8.2"), "another server's: {:?}", names_at(&drawn, size));
}

/// Whether a heading or line of text named `said` shows at `size`.
fn shows_text_at(drawn: &Drawn, size: PhysicalSize, said: &str) -> bool {
    elements(drawn, size).iter().any(|found| found.element.accessible_role() == Some(TEXT) && named(found) == said)
}

#[test]
fn about_shows_the_servers_release_and_protocol_in_the_card_the_clients_about_draws() {
    let size = tall();
    let (mut window, id) = owner();
    window.update(WindowMessage::Pick(id, Pick::Page(screens::Page::Overview)), now());
    let mut drawn = Drawn::new(window, Scheme::Dark, size);
    settle(&mut drawn);
    assert!(!says_at(&drawn, size, "Version"), "Overview holds no release");
    say(&mut drawn, id, PlaceMessage::Page(screens::PageMessage::Settings(screens::Page::About)));
    assert!(!says_at(&drawn, size, "Version"), "no release greeted, no row");
    assert!(!says_at(&drawn, size, "Protocol"), "no protocol greeted, no row");
    let build = terms::ServerBuild::read("0.9.0").ok().flatten();
    say(&mut drawn, id, PlaceMessage::Server(screens::ServerMessage::Built(build)));
    let spoke = proto::chatkord_v1::ProtoVersion { major: 1, minor: 0 };
    say(&mut drawn, id, PlaceMessage::Server(screens::ServerMessage::Spoke(spoke)));
    for shown in ["Version", "0.9.0", "Protocol", "1.0"] {
        assert!(says_at(&drawn, size, shown), "{shown}: {:?}", names_at(&drawn, size));
    }
    assert!(says_at(&drawn, size, "About"), "the server's card: {:?}", names_at(&drawn, size));

    let mut clients = Drawn::new(about_chatkord(true, None), Scheme::Dark, size);
    settle(&mut clients);
    for shown in ["Version", "Protocol", "License", "Source"] {
        assert!(says_at(&clients, size, shown), "the client's {shown}");
    }
    let this = screens::protocol_said(harness::BUILD.protocol);
    assert!(says_at(&clients, size, this.as_str()), "the client's own protocol {this}");
}

/// How far the debug report has got in a picture.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Reported {
    /// The dialog lists the report.
    Shown,
    /// The file was saved: the dialog is gone and the page says so.
    Saved,
}

/// The file name the canvas says the report was saved as.
const SAVED_AS: &str = "chatkord-client-report-1794912120.txt";

/// `window` with the client's debug report asked for, as far as `reached`.
fn reported(mut window: Window, reached: Reported) -> Window {
    window.update(WindowMessage::Machine(harness::machine()), now());
    window.update(WindowMessage::Report(screens::ReportMessage::Open), now());
    // The host answers both reads the report asks: the log, and the notices it states its source from.
    window.update(WindowMessage::Report(screens::ReportMessage::Read(screens::ReportLogs::default())), now());
    window.update(WindowMessage::NoticesRead(Some(harness::notices())), now());
    if reached == Reported::Saved {
        window.update(WindowMessage::Report(screens::ReportMessage::Download), now());
        let saved = screens::Saved::Written(SAVED_AS.into());
        window.update(WindowMessage::Report(screens::ReportMessage::Saved(saved)), now());
    }
    window
}

#[test]
fn the_debug_report_row_opens_a_dialog_whose_download_saves_and_whose_page_then_names_the_file() {
    let size = tall();
    let make = |window: Window| {
        let mut drawn = Drawn::new(window, Scheme::Dark, size);
        settle(&mut drawn);
        drawn
    };
    let drawn = make(advanced_page(true));
    assert!(shows_text_at(&drawn, size, "Debug report"), "{:?}", names_at(&drawn, size));
    assert!(shows_text_at(&drawn, size, "Contains no names, addresses or messages."), "{:?}", names_at(&drawn, size));
    click(&drawn, control_at(&drawn, size, "Download").centre);
    let sent = said(&drawn);
    assert!(
        matches!(&sent[..], [WindowMessage::SettingsRow(screens::RowId::DebugReport, screens::RowDid::Pressed)]),
        "{sent:?}"
    );

    let window = reported(advanced_page(true), Reported::Shown);
    let text = window.report_shown().map(|report| report.text().to_string()).unwrap_or_default();
    let drawn = make(window);
    assert!(
        elements(&drawn, size)
            .iter()
            .any(|found| found.element.accessible_role() == Some(DIALOG) && named(found) == "Client debug report"),
        "{:?}",
        names_at(&drawn, size)
    );
    assert!(
        says_at(
            &drawn,
            size,
            "The file contains only what is listed below; a long log is listed by its newest lines. It is not sent anywhere."
        ),
        "{:?}",
        names_at(&drawn, size)
    );
    assert!(text.contains("Chatkord debug report: client"), "the report lists what it holds");
    assert!(elements(&drawn, size).iter().any(|found| named(found) == "Cancel"), "{:?}", names_at(&drawn, size));

    let drawn = make(reported(advanced_page(true), Reported::Saved));
    assert!(
        !elements(&drawn, size)
            .iter()
            .any(|found| found.element.accessible_role() == Some(DIALOG) && named(found) == "Client debug report"),
        "saved, the dialog is gone"
    );
    assert!(shows_text_at(&drawn, size, &format!("Downloaded as {SAVED_AS}.")), "{:?}", names_at(&drawn, size));
}

/// How far the server's debug report has got on About.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum ServerReached {
    /// The server offers it: the card and its Download.
    Offered,
    /// Download was pressed and the server has not answered.
    Busy,
    /// The server answered: the dialog lists the report.
    Shown,
    /// The file was saved: the dialog is gone and the card names it.
    Saved,
    /// The server refused for pace: the card says so as an alert.
    Refused,
}

/// The file name the canvas says the server's report was saved as.
const SERVER_SAVED_AS: &str = "chatkord-server-report-1794912180.txt";

/// Server settings at a server of release 0.9.0 speaking protocol 1.0 that offers its report, as its owner, on
/// Overview.
fn server_settings() -> (Window, PlaceId) {
    let (mut window, id) = owner();
    let identity = terms::ServerIdentity { name: Some("Night Owls".into()), colour: None, picture: None };
    let greeted = screens::ServerMessage::Greeted { identity, limits: terms::FileLimits::default() };
    tell(&mut window, id, PlaceMessage::Server(greeted));
    let build = terms::ServerBuild::read("0.9.0").ok().flatten();
    tell(&mut window, id, PlaceMessage::Server(screens::ServerMessage::Built(build)));
    let spoke = proto::chatkord_v1::ProtoVersion { major: 1, minor: 0 };
    tell(&mut window, id, PlaceMessage::Server(screens::ServerMessage::Spoke(spoke)));
    harness::every_switch_on(&mut window, &Clock(Instant::now()), id);
    harness::offering(&mut window, &Clock(Instant::now()), id, &[proto::chatkord_v1::Feature::OperatorNotice]);
    window.update(WindowMessage::Pick(id, Pick::Page(screens::Page::Overview)), now());
    (window, id)
}

/// Server settings › About, the report asked for as far as `reached`.
fn server_about(reached: ServerReached) -> Window {
    let (mut window, id) = server_settings();
    tell(&mut window, id, PlaceMessage::Page(screens::PageMessage::Settings(screens::Page::About)));
    let report = |window: &mut Window, message| {
        let message = screens::ServerAboutMessage::Report(message);
        tell(window, id, PlaceMessage::Page(screens::PageMessage::About(message)))
    };
    if reached == ServerReached::Offered {
        return window;
    }
    report(&mut window, screens::ReportMessage::Open);
    let answer = match reached {
        ServerReached::Busy => None,
        ServerReached::Refused => {
            Some(Err(terms::ReportError::Reach(terms::LinkError::Refused(proto::chatkord_v1::ErrorCode::RateLimited))))
        }
        ServerReached::Shown | ServerReached::Saved | ServerReached::Offered => {
            Some(terms::ArrivedReport::read(harness::SERVER_REPORT, screens::LISTED_LOG_LINES))
        }
    };
    if let Some(answer) = answer {
        tell(&mut window, id, PlaceMessage::Page(screens::PageMessage::ServerReported(answer)));
    }
    if reached == ServerReached::Saved {
        report(&mut window, screens::ReportMessage::Download);
        report(&mut window, screens::ReportMessage::Saved(screens::Saved::Written(SERVER_SAVED_AS.into())));
    }
    window
}

#[test]
fn about_offers_the_servers_report_asks_for_it_and_lists_what_it_answers_in_the_one_dialog() {
    let size = tall();
    let make = |reached| {
        let mut drawn = Drawn::new(server_about(reached), Scheme::Dark, size);
        settle(&mut drawn);
        drawn
    };
    let has_button = |drawn: &Drawn, label: &str| {
        elements(drawn, size)
            .iter()
            .any(|found| found.element.accessible_role() == Some(BUTTON) && named(found) == label)
    };
    let drawn = make(ServerReached::Offered);
    assert!(
        shows_text_at(&drawn, size, "Contains no member data, messages, addresses or keys."),
        "{:?}",
        names_at(&drawn, size)
    );
    click(&drawn, control_at(&drawn, size, "Download").centre);
    let sent = said(&drawn);
    let asked = |message: &WindowMessage| {
        matches!(
            message,
            WindowMessage::At(
                _,
                PlaceMessage::Page(screens::PageMessage::About(screens::ServerAboutMessage::Report(
                    screens::ReportMessage::Open
                )))
            )
        )
    };
    assert!(matches!(&sent[..], [message] if asked(message)), "{sent:?}");

    let drawn = make(ServerReached::Busy);
    assert!(shows_text_at(&drawn, size, "Preparing…"), "{:?}", names_at(&drawn, size));
    let busy = elements(&drawn, size)
        .into_iter()
        .find(|found| found.element.accessible_role() == Some(BUTTON) && named(found) == "Download");
    assert_eq!(
        busy.and_then(|found| found.element.accessible_enabled()),
        Some(false),
        "the button takes no press while preparing"
    );

    let drawn = make(ServerReached::Shown);
    let dialog = drawn.window.report_dialog().expect("the answer opens the dialog");
    assert_eq!((dialog.side, &*dialog.shown.text()), (screens::ReportSide::Server, harness::SERVER_REPORT));
    assert!(
        elements(&drawn, size)
            .iter()
            .any(|found| found.element.accessible_role() == Some(DIALOG) && named(found) == "Server debug report"),
        "{:?}",
        names_at(&drawn, size)
    );
    assert!(has_button(&drawn, "Cancel"), "{:?}", names_at(&drawn, size));

    let drawn = make(ServerReached::Saved);
    assert!(drawn.window.report_dialog().is_none(), "saved, the dialog is gone");
    assert!(shows_text_at(&drawn, size, &format!("Downloaded as {SERVER_SAVED_AS}.")), "{:?}", names_at(&drawn, size));

    let drawn = make(ServerReached::Refused);
    assert!(shows_text_at(&drawn, size, "Too many requests. Try again shortly."), "{:?}", names_at(&drawn, size));
    assert!(has_button(&drawn, "Download"), "the button is back");
}

/// Server settings › About at a server telling the operator's notice `message`, open on the page.
fn about_with_notice(message: &str) -> (Window, PlaceId) {
    let (mut window, id) = server_settings();
    let notice = screens::ServerNotice {
        id: "1".repeat(32),
        message: message.into(),
        link: None,
        starts_at: None,
        ends_at: None,
    };
    tell(&mut window, id, PlaceMessage::Server(screens::ServerMessage::Notice(Some(notice))));
    tell(&mut window, id, PlaceMessage::Page(screens::PageMessage::Settings(screens::Page::About)));
    (window, id)
}

#[test]
fn the_operators_notice_section_shows_the_notice_and_sends_what_the_operator_asks() {
    let size = tall();
    let drawn = {
        let (window, _) = about_with_notice("Back by 10:15.");
        let mut drawn = Drawn::new(window, Scheme::Dark, size);
        settle(&mut drawn);
        drawn
    };
    assert!(shows_text_at(&drawn, size, &word(Phrase::NoticeSection)), "{:?}", names_at(&drawn, size));
    assert!(
        says_at(&drawn, size, &word(Phrase::NoticeMessage)) && says_at(&drawn, size, &word(Phrase::NoticeLink)),
        "the two fields: {:?}",
        names_at(&drawn, size)
    );
    let save = control_at(&drawn, size, &word(Phrase::NoticeSave));
    assert_eq!(save.element.accessible_enabled(), Some(true), "what is typed stands ready to post");
    let remove = control_at(&drawn, size, &word(Phrase::NoticeRemove));
    click(&drawn, save.centre);
    let posted = |message: &WindowMessage| {
        matches!(
            message,
            WindowMessage::At(
                _,
                PlaceMessage::Page(screens::PageMessage::About(screens::ServerAboutMessage::Notice(_)))
            )
        )
    };
    assert!(said(&drawn).iter().any(posted), "Save notice posts the whole notice: {:?}", said(&drawn));
    let drawn = {
        let (window, _) = about_with_notice("Back by 10:15.");
        let mut drawn = Drawn::new(window, Scheme::Dark, size);
        settle(&mut drawn);
        drawn
    };
    click(&drawn, control_at(&drawn, size, &word(Phrase::NoticeRemove)).centre);
    assert!(said(&drawn).iter().any(posted), "Remove asks to clear it: {:?}", said(&drawn));
    let _ = remove;
    for scheme in design::Scheme::ALL {
        let (window, _) = about_with_notice("Back by 10:15.");
        let mut drawn = Drawn::new(window, scheme, size);
        settle(&mut drawn);
        drawn.matches_part(&Part::component("ServerAboutPage"), &crate::common::named_in("settings-notice", scheme));
    }
}

#[test]
fn the_notice_section_is_the_operators_own() {
    let size = tall();
    let mut window = listed(voices());
    let id = first(&window);
    harness::offering(&mut window, &Clock(Instant::now()), id, &[proto::chatkord_v1::Feature::OperatorNotice]);
    let notice = screens::ServerNotice {
        id: "1".repeat(32),
        message: "Back by 10:15.".into(),
        link: None,
        starts_at: None,
        ends_at: None,
    };
    tell(&mut window, id, PlaceMessage::Server(screens::ServerMessage::Notice(Some(notice))));
    tell(&mut window, id, PlaceMessage::Page(screens::PageMessage::Settings(screens::Page::About)));
    let mut drawn = Drawn::new(window, Scheme::Dark, size);
    settle(&mut drawn);
    assert!(
        shows_text_at(&drawn, size, "Back by 10:15."),
        "the notice itself everyone sees: {:?}",
        names_at(&drawn, size)
    );
    assert!(
        !shows_text_at(&drawn, size, &word(Phrase::NoticeSave)),
        "no posting for one who does not run the server: {:?}",
        names_at(&drawn, size)
    );
}

#[test]
fn advanced_says_where_the_update_stands_and_offers_its_one_button() {
    let size = tall();
    let check = word(Phrase::CheckForUpdates);
    let restart = word(Phrase::UpdateRestart);
    let automatic = word(Phrase::DisableAutomaticUpdates);
    let desktop = word(Phrase::AdvancedDesktop);
    for (reached, in_voice, line, button) in [
        (Reached::Unchecked, false, "Chatkord has not checked for updates yet.", Some(&check)),
        (Reached::Checking, false, "Checking for updates…", None),
        (Reached::UpToDate, false, "Chatkord is up to date.", Some(&check)),
        (Reached::Downloading, false, "Downloading the new version.", None),
        (Reached::Ready, false, "Version 0.9.1 is ready. Restart to use it.", Some(&restart)),
        (Reached::Ready, true, "Version 0.9.1 is ready. It waits until you leave the call.", None),
        (Reached::CheckFailed, false, "Couldn't check for updates. Try again later.", Some(&check)),
        (Reached::DownloadFailed, false, "Couldn't check for updates. Try again later.", Some(&check)),
    ] {
        let mut drawn = Drawn::new(about_updates(reached, in_voice), Scheme::Dark, size);
        settle(&mut drawn);
        assert!(shows_text_at(&drawn, size, &desktop), "{:?}", names_at(&drawn, size));
        assert!(shows_text_at(&drawn, size, line), "{reached:?}: {:?}", names_at(&drawn, size));
        // Offered: there and pressable; the row keeps its button, held, while there is nothing to press.
        let buttons: Vec<String> = elements(&drawn, size)
            .iter()
            .filter(|found| found.element.accessible_role() == Some(BUTTON))
            .filter(|found| found.element.accessible_enabled() != Some(false))
            .map(named)
            .collect();
        for offered in [&check, &restart] {
            assert_eq!(
                buttons.contains(offered),
                button == Some(offered),
                "{reached:?} in_voice={in_voice}: {offered}"
            );
        }
        if let Some(button) = button {
            click(&drawn, control_at(&drawn, size, button).centre);
            let sent = said(&drawn);
            assert!(
                matches!(
                    &sent[..],
                    [WindowMessage::SettingsRow(screens::RowId::CheckForUpdates, screens::RowDid::Pressed)]
                ),
                "{reached:?}: {sent:?}"
            );
        }
        let switch = elements(&drawn, size)
            .into_iter()
            .find(|found| found.element.accessible_role() == Some(SWITCH) && named(found) == automatic)
            .expect("the switch that turns automatic updates off");
        assert_eq!(switch.element.accessible_checked(), Some(false), "{reached:?}: updates are automatic");
        click(&drawn, switch.centre);
        let sent = said(&drawn);
        assert!(
            matches!(
                &sent[..],
                [WindowMessage::SettingsRow(screens::RowId::DisableAutoUpdates, screens::RowDid::Toggled)]
            ),
            "{reached:?}: {sent:?}"
        );
    }
    let mut drawn = Drawn::new(advanced_page(false), Scheme::Dark, size);
    settle(&mut drawn);
    assert!(shows_text_at(&drawn, size, "Updates come with the installed package."), "{:?}", names_at(&drawn, size));
    assert!(
        !elements(&drawn, size)
            .iter()
            .any(|found| found.element.accessible_role() == Some(SWITCH) && named(found) == automatic),
        "no switch where nothing updates"
    );
    if says_at(&drawn, size, &check) {
        click(&drawn, control_at(&drawn, size, &check).centre);
        assert_eq!(said(&drawn).len(), 0, "nothing to check");
    }
}

#[test]
fn the_side_pane_notices_a_new_version_and_its_restart_is_never_offered_in_a_call() {
    let notice = |reached, in_voice| {
        let mut window = if in_voice { call(&["Ada", "Bo"]) } else { listed(voices()) };
        update_reached(&mut window, reached);
        window
    };
    let restart = word(Phrase::UpdateRestart);
    let every = [Phrase::UpdateDownloading, Phrase::UpdateReady, Phrase::UpdateWaitsForCall, Phrase::UpdateFailed];
    for (reached, in_voice, said) in [
        (Reached::Unchecked, false, None),
        (Reached::UpToDate, false, None),
        (Reached::CheckFailed, false, None),
        (Reached::Downloading, false, Some(Phrase::UpdateDownloading)),
        (Reached::Ready, false, Some(Phrase::UpdateReady)),
        (Reached::Ready, true, Some(Phrase::UpdateWaitsForCall)),
        (Reached::DownloadFailed, false, Some(Phrase::UpdateFailed)),
    ] {
        let mut drawn = shown(notice(reached, in_voice));
        let found = names_at(&drawn, SIZE);
        let says: Vec<Phrase> = every.into_iter().filter(|phrase| found.contains(&word(*phrase))).collect();
        assert_eq!(says, said.into_iter().collect::<Vec<_>>(), "{reached:?} in_voice={in_voice}");
        let offered = reached == Reached::Ready && !in_voice;
        assert_eq!(shows(&drawn, BUTTON, &restart), offered, "{reached:?} in_voice={in_voice}");
        if offered {
            let sent = pressed(&drawn, BUTTON, &restart);
            assert!(matches!(&sent[..], [WindowMessage::Update(UpdateMessage::Restart)]), "{sent:?}");
            let todo = given(&mut drawn, sent);
            assert!(matches!(&todo[..], [Ask::Update(screens::UpdateAsk::Restart)]), "{todo:?}");
        }
    }
}

#[test]
fn about_chatkord_says_this_build_and_folds_a_group_open_on_a_press() {
    let size = tall();
    let mut window = listed(voices());
    window.update(WindowMessage::OpenDevice(screens::DevicePage::Licences), now());
    window.update(WindowMessage::NoticesRead(Some(harness::notices())), now());
    let mut drawn = Drawn::new(window, Scheme::Dark, size);
    settle(&mut drawn);
    assert!(shows_text_at(&drawn, size, "Licenses"), "{:?}", names_at(&drawn, size));
    assert!(shows_text_at(&drawn, size, "Built with"), "{:?}", names_at(&drawn, size));
    assert!(
        says_at(&drawn, size, "FFmpeg, Decodes and encodes video, GPL-2.0-or-later"),
        "{:?}",
        names_at(&drawn, size)
    );
    let this = screens::Build::THIS;
    assert_eq!(this.version, terms::BUILD);
    assert_eq!(this.licence, "GPL-3.0-or-later", "the client's manifest names its licence");
    for said in ["0.9.0", this.licence, "tag v0.9.0"] {
        assert!(says_at(&drawn, size, said), "the package's {said} is shown");
    }
    let group = elements(&drawn, size).into_iter().find(|found| named(found).starts_with("x264")).expect("the group");
    click(&drawn, group.centre);
    let pressed = said(&drawn);
    assert!(pressed.iter().any(|m| matches!(m, WindowMessage::ToggleNotice(1))), "{pressed:?}");
    let mut drawn = Drawn::new(about_chatkord(false, None), Scheme::Dark, size);
    settle(&mut drawn);
    assert!(says_at(&drawn, size, "The notices come with the installed package."));
    assert!(says_at(&drawn, size, "a local build"), "a build with no package names no tag");
}

/// The device menu's arrow and the connection bars each say whether what they open is open, and the device menu is
/// read over the call.
#[test]
fn a_call_control_that_opens_something_says_whether_it_is_open() {
    let devices = word(Phrase::DeviceMenu);
    let connection = word(Phrase::InVoiceChat);
    let drawn = shown(call(&["Ada Lovelace", "Grace Hopper"]));
    for name in [&devices, &connection] {
        assert_eq!(control(&drawn, BUTTON, name).element.accessible_expanded(), Some(false), "{name} closed");
    }
    let drawn = shown(devices_open());
    assert_eq!(control(&drawn, BUTTON, &devices).element.accessible_expanded(), Some(true));
    assert!(shows(&drawn, MENU, &devices), "the menu is read over the call: {:?}", labels(&drawn));
    let drawn = shown(connection_open());
    assert_eq!(control(&drawn, BUTTON, &connection).element.accessible_expanded(), Some(true));
}

/// The popover about Grace's picture, as a screen reader finds it: the group named for her stream that is not
/// `card`, which is named the same.
fn about_popover(drawn: &Drawn, card: &Found) -> Found {
    let mut named: Vec<Found> = all(drawn, DIALOG, STREAM).into_iter().filter(|found| found.at != card.at).collect();
    assert_eq!(named.len(), 1, "the popover beside her card");
    named.remove(0)
}

/// The popover about a picture hangs in from its card's end, whole inside the window; on a strip card shorter than
/// itself it rises clear of the bar, and Escape or a press outside it closes it.
#[test]
fn the_popover_about_a_picture_hangs_from_its_card_whole_and_closes_from_outside() {
    let mut drawn = shown(watching_grace());
    let id = first(&drawn.window);
    let grace = harness::member("grace");
    let card = card_of(&drawn, STREAM).expect("its card");
    say(&mut drawn, id, PlaceMessage::Call(screens::CallMessage::ToggleInfo(grace.clone())));
    let popover = about_popover(&drawn, &card);
    let room = crate::common::stage(&drawn);
    assert!(near(popover.size.width, design::INFO_PANEL_WIDTH), "{:?}", popover.size);
    let end = popover.at.x + popover.size.width;
    let held = popover.at.x - room.at.x;
    assert!(
        near(end, card.at.x + card.size.width - design::ABOUT_END_INSET) || near(held, design::Space::L.px()),
        "its end in from the card's, or held at the stage's edge: {:?} {:?} on {:?}",
        popover.at,
        popover.size,
        card.at
    );
    inside(&drawn, SIZE, "the popover about a picture");
    key(&drawn, Key::Escape);
    assert!(asks(&said(&drawn), &screens::CallMessage::CloseOver), "Escape closes it");
    let outside = LogicalPosition::new(popover.at.x - 10.0, popover.centre.y);
    click(&drawn, outside);
    let sent = said(&drawn);
    assert!(asks(&sent, &screens::CallMessage::CloseOver), "a press outside closes it: {sent:?}");

    let ada = screens::Pinned::Person(harness::member(ADA));
    go(&mut drawn, WindowMessage::At(id, PlaceMessage::Call(screens::CallMessage::CloseOver)));
    say(&mut drawn, id, PlaceMessage::Call(screens::CallMessage::Pin(ada)));
    let card = card_of(&drawn, STREAM).expect("its card in the strip");
    assert!(near(card.size.height, design::STRIP_TILE.1), "in the strip: {:?}", card.size);
    say(&mut drawn, id, PlaceMessage::Call(screens::CallMessage::ToggleInfo(grace)));
    let popover = about_popover(&drawn, &card);
    assert!(popover.size.height > card.size.height, "not cut to its card: {:?} over {:?}", popover.size, card.size);
    inside(&drawn, SIZE, "the popover about a strip card's picture");
}

/// Whether the element that has the keyboard lies in `found`'s box, both in the main window.
fn focus_in(drawn: &Drawn, found: &Found) -> bool {
    headless::focused(drawn.shown.component()).is_some_and(|element| {
        let at = element.absolute_position();
        at.x >= found.at.x - 0.5
            && at.y >= found.at.y - 0.5
            && at.x < found.at.x + found.size.width
            && at.y < found.at.y + found.size.height
    })
}

/// A right click on a server in the rail asks for its menu; opened while another server had the keyboard it takes
/// the keys, and gives the focus back to that server once it is closed.
#[test]
fn a_rail_menu_takes_the_focus_and_gives_it_back_to_the_server_that_had_it() {
    let asking = shown(listed(voices()));
    right_press(&asking, control(&asking, ITEM, "Night Owls, selected").centre);
    let sent = said(&asking);
    assert!(
        matches!(&sent[..], [WindowMessage::Menu(at, MenuFrom::Rail)] if *at == first(&asking.window)),
        "a right click asks for it: {sent:?}"
    );
    let mut drawn = shown(listed(voices()));
    let (owls, books) = (first(&drawn.window), drawn.window.places()[1].id());
    let tile = control(&drawn, ITEM, "Book club");
    for _ in 0..12 {
        if focus_in(&drawn, &tile) {
            break;
        }
        key(&drawn, Key::Tab);
    }
    assert!(focus_in(&drawn, &tile), "Tab reaches Book club in the rail");
    drop(said(&drawn));
    go(&mut drawn, WindowMessage::Menu(owls, MenuFrom::Rail));
    assert!(shows(&drawn, MENU, "Night Owls"), "{:?}", labels(&drawn));
    key(&drawn, Key::Return);
    assert!(said(&drawn).is_empty(), "opened by no key of its own, no item is highlighted");
    key(&drawn, Key::DownArrow);
    key(&drawn, Key::Return);
    let picked = said(&drawn);
    assert!(
        matches!(&picked[..], [WindowMessage::Pick(at, Pick::Notify)] if *at == owls),
        "the menu holds the keys: {picked:?}"
    );
    key(&drawn, Key::Escape);
    for message in said(&drawn) {
        go(&mut drawn, message);
    }
    assert!(!shows(&drawn, MENU, "Night Owls"), "closed: {:?}", labels(&drawn));
    assert!(focus_in(&drawn, &control(&drawn, ITEM, "Book club")), "back on the server that had it");
    key(&drawn, Key::Return);
    let opened = said(&drawn);
    assert!(opened.iter().any(|message| matches!(message, WindowMessage::Rail(at) if *at == books)), "{opened:?}");
}

/// Twenty servers remembered, none signed in.
fn crowded() -> Window {
    let rows = (0..20)
        .map(|n| {
            screens::Opening::Account(server(&format!("s{n}.example.invalid"), &format!("Server {n}")), ADA.into())
        })
        .collect();
    Window::launch(rows, None, Instant::now()).0
}

/// A rail of more servers than fit scrolls under the wheel, and a server's menu then opens beside its picture where
/// the scroll has put it.
#[test]
fn a_rail_menu_follows_the_rail_s_scroll() {
    let menu_beside = |scroll: bool| {
        let mut drawn = shown(crowded());
        let before = control(&drawn, ITEM, "Server 5").at.y;
        if scroll {
            wheel(&drawn, control(&drawn, ITEM, "Server 0, selected").centre, -120.0);
            settle(&mut drawn);
        }
        let tile = control(&drawn, ITEM, "Server 5");
        let sixth = drawn.window.places()[5].id();
        go(&mut drawn, WindowMessage::Menu(sixth, MenuFrom::Rail));
        let menu = control(&drawn, MENU, "Server 5");
        (before - tile.at.y, menu.at.y - tile.at.y, menu.at.x >= tile.at.x + tile.size.width)
    };
    let (unmoved, beside, right) = menu_beside(false);
    assert!(near(unmoved, 0.0) && right, "{unmoved} {right}");
    let (scrolled, after, right) = menu_beside(true);
    assert!(scrolled > 0.0, "the wheel scrolled the rail: {scrolled}");
    assert!(near(after, beside) && right, "beside its picture where the scroll put it: {after} for {beside}");
}

/// On a stage too short to keep a pinned card its least over the strip, the strip is put away by itself; asked for
/// there, it is shown at that height only, and the tall stage keeps its own choice.
#[test]
fn a_short_stage_puts_the_strip_away_and_keeps_each_heights_choice() {
    let tall = PhysicalSize::new(1280, (screens::Stage::STRIP_FROM + design::PANE_HEADER_HEIGHT) as u32);
    let short = PhysicalSize::new(1280, tall.height - 1);
    let in_strip = |drawn: &Drawn, size: PhysicalSize| {
        reachable(drawn, size)
            .iter()
            .any(|found| named(found).starts_with("Bo") && near(found.size.height, design::STRIP_TILE.1))
    };
    assert!(in_strip(&sized(pinned_call(), tall, false), tall), "the strip under the pinned card");
    assert!(!in_strip(&sized(pinned_call(), short, false), short), "put away by itself");
    let toggled = || {
        let mut window = pinned_call();
        let id = first(&window);
        tell(&mut window, id, PlaceMessage::Call(screens::CallMessage::ToggleStrip(screens::Stage::Short)));
        tell(&mut window, id, PlaceMessage::Call(screens::CallMessage::ToggleStrip(screens::Stage::Tall)));
        window
    };
    assert!(in_strip(&sized(toggled(), short, false), short), "shown while short");
    assert!(!in_strip(&sized(toggled(), tall, false), tall), "put away while tall");
}

/// A seat's popover stands beside the seat pressed, level with it, though a card was pressed before.
#[test]
fn a_seats_popover_stands_beside_the_seat_though_a_card_was_pressed_before() {
    let mut drawn = shown(call(&["Ada", "Grace"]));
    let card = card_of(&drawn, "Grace").expect("Grace's card");
    click(&drawn, card.centre);
    for message in said(&drawn) {
        go(&mut drawn, message);
    }
    let place = drawn.window.open().expect("a server open");
    let grace = place.seats(&channel("a", "Booth")).into_iter().find(|seat| seat.name == "Grace");
    let label = grace.expect("Grace's seat").said(drawn.window.words());
    let seat = crate::common::control_in(&drawn, &crate::common::pane(&drawn), ITEM, &label);
    click(&drawn, seat.centre);
    for message in said(&drawn) {
        go(&mut drawn, message);
    }
    assert!(
        drawn.window.person().is_some_and(|card| card.open.from == screens::PersonFrom::Seat),
        "the seat opened it"
    );
    // The popover names her as the server lists her, which is not how the call does.
    let popover: Vec<Found> = elements(&drawn, SIZE)
        .into_iter()
        .filter(|found| found.element.accessible_role() == Some(DIALOG) && found.at != card.at)
        .filter(|found| named(found).to_lowercase().starts_with("grace"))
        .collect();
    let [popover] = &popover[..] else { panic!("one popover: {:?}", labels(&drawn)) };
    assert!(popover.at.x >= seat.at.x + seat.size.width, "to the right of the seat {:?}: {:?}", seat.at, popover.at);
    assert!((popover.at.y - seat.at.y).abs() < seat.size.height, "level with the seat {:?}: {:?}", seat.at, popover.at);
}

/// The voice page's camera card with its test refused, at a height that shows it whole, and a call's side pane with
/// Grace's camera on, its mark before her other marks.
#[test]
fn the_camera_card_and_the_list_s_camera_mark_are_the_reference_in_both_schemes() {
    let refused = || {
        let mut settings = voice_settings(false);
        settings.update(WindowMessage::TestCamera, now());
        let refused = screens::ProbeHeard::CameraTest(Err(words::Failure::CameraGone));
        settings.update(WindowMessage::Probed(refused), now());
        settings
    };
    let marked = || {
        let mut window = call(&["Ada", "Grace"]);
        let id = first(&window);
        let started = RoomEvent::Started { user_id: harness::member("grace"), track: Track::Camera };
        tell(&mut window, id, PlaceMessage::Call(screens::CallMessage::Room(started)));
        window
    };
    for scheme in Scheme::ALL {
        drawn_in(refused(), scheme, PhysicalSize::new(1280, 2100))
            .matches_part(&Part::component("CameraTestPart"), &named_in("camera-card", scheme));
        drawn_in(marked(), scheme, REFERENCE).matches_part(&side_pane(), &named_in("camera-mark", scheme));
    }
}

/// The folded frame at the least window, with its drawer shut and open.
#[test]
fn the_folded_frame_is_the_reference_in_both_schemes() {
    for scheme in Scheme::ALL {
        for open in [false, true] {
            let kinds: [NamedState; 2] = [("listed", || listed(voices())), ("call", || call(&["Ada", "Grace"]))];
            for (kind, make) in kinds {
                let mut drawn = Drawn::new(make(), scheme, least());
                settle(&mut drawn);
                if open {
                    go(&mut drawn, WindowMessage::ToggleChannels);
                }
                let shut = if open { "drawer" } else { "folded" };
                drawn.matches_window(&named_in(&format!("frame-{kind}-{shut}"), scheme));
            }
        }
    }
}

#[test]
fn a_changed_key_is_the_reference_in_both_schemes() {
    for scheme in Scheme::ALL {
        drawn_in(key_changed(), scheme, REFERENCE)
            .matches_part(&Part::component("DoorPanel"), &named_in("app-keychanged", scheme));
    }
}

/// A state named for its reference, and how to make it.
type NamedState = (&'static str, fn() -> Window);

#[test]
fn licenses_closed_open_and_without_a_package_and_advanced_with_an_update_ready_are_the_references() {
    let states: [NamedState; 4] = [
        ("licences-closed", || about_chatkord(true, None)),
        ("licences-open", || about_chatkord(true, Some(0))),
        ("licences-absent", || about_chatkord(false, None)),
        ("advanced-update-ready", || about_updates(Reached::Ready, false)),
    ];
    for scheme in Scheme::ALL {
        for (name, make) in states {
            drawn_in(make(), scheme, REFERENCE)
                .matches_part(&Part::component("SettingsContent"), &named_in(&format!("app-{name}"), scheme));
        }
    }
}

/// Book club signed out, its door open, and the gear pressed there: Licenses, over Night Owls' call meanwhile.
fn door_licences() -> Window {
    let mut window = launched(1);
    let id = window.places()[1].id();
    tell(&mut window, id, flow(token()));
    tell(&mut window, id, flow(Report::Expired(None)));
    window.update(WindowMessage::Open(id), now());
    window.update(WindowMessage::OpenDevice(screens::DevicePage::Licences), now());
    window.update(WindowMessage::NoticesRead(None), now());
    window
}

/// A reference's name, the component its picture crops to, and the window it draws.
type PartState = (&'static str, &'static str, fn() -> Window);

#[test]
fn the_client_debug_report_is_the_reference_shown_and_saved_on_advanced_and_from_the_door_in_both_schemes() {
    let states: [PartState; 3] = [
        ("advanced-report-shown", "DialogPanel", || reported(advanced_page(true), Reported::Shown)),
        ("advanced-report-saved", "SettingsContent", || reported(advanced_page(true), Reported::Saved)),
        ("door-report", "DialogPanel", || reported(door_licences(), Reported::Shown)),
    ];
    for scheme in Scheme::ALL {
        for (name, part, make) in states {
            drawn_in(make(), scheme, REFERENCE)
                .matches_part(&Part::component(part), &named_in(&format!("app-{name}"), scheme));
        }
    }
}

#[test]
fn the_servers_debug_report_is_the_reference_offered_busy_shown_saved_and_refused_in_both_schemes() {
    for scheme in Scheme::ALL {
        for (name, reached) in [
            ("about", ServerReached::Offered),
            ("about-report-busy", ServerReached::Busy),
            ("about-report", ServerReached::Shown),
            ("about-report-saved", ServerReached::Saved),
            ("about-report-refused", ServerReached::Refused),
        ] {
            drawn_in(server_about(reached), scheme, REFERENCE)
                .matches_part(&Part::component("SettingsContent"), &named_in(&format!("app-server-{name}"), scheme));
        }
        drawn_in(server_settings().0, scheme, REFERENCE)
            .matches_part(&Part::component("SettingsContent"), &named_in("app-server-overview", scheme));
    }
}

#[test]
fn the_side_panes_update_notice_is_the_reference_in_both_schemes() {
    for scheme in Scheme::ALL {
        let mut window = listed(voices());
        update_reached(&mut window, Reached::Ready);
        drawn_in(window, scheme, REFERENCE)
            .matches_part(&Part::component("UpdateCard"), &named_in("app-update", scheme));
    }
}

/// The Bans tab of an owner, Bo banned and grace not.
fn bans_page() -> Window {
    let mut window = listed(voices());
    let id = first(&window);
    tell(
        &mut window,
        id,
        PlaceMessage::Session(screens::SessionMessage::Standing {
            place: proto::rules::Place::OWNER,
            grants: proto::rules::Grant::ALL.into_iter().collect(),
        }),
    );
    window.update(WindowMessage::Open(id), now());
    tell(&mut window, id, PlaceMessage::Page(screens::PageMessage::Settings(Page::Bans)));
    let banned = proto::chatkord_v1::MemberEntry { banned: true, ..member("3", "Bo", false, false) };
    let members = vec![member(ADA, ADA, true, false), member("2", "grace", false, false), banned];
    tell(&mut window, id, PlaceMessage::Page(screens::PageMessage::MembersListed(Ok(members))));
    window
}

/// The Bans tab with no one banned.
fn bans_page_empty() -> Window {
    let mut window = listed(voices());
    let id = first(&window);
    tell(
        &mut window,
        id,
        PlaceMessage::Session(screens::SessionMessage::Standing {
            place: proto::rules::Place::OWNER,
            grants: proto::rules::Grant::ALL.into_iter().collect(),
        }),
    );
    window.update(WindowMessage::Open(id), now());
    tell(&mut window, id, PlaceMessage::Page(screens::PageMessage::Settings(Page::Bans)));
    let members = vec![member(ADA, ADA, true, false), member("2", "grace", false, false)];
    tell(&mut window, id, PlaceMessage::Page(screens::PageMessage::MembersListed(Ok(members))));
    window
}

#[test]
fn the_bans_tab_lists_the_banned_and_revoke_asks_first() {
    let mut drawn = shown(bans_page());
    assert_eq!(checked(&drawn, RADIO, "Bans"), Some(true), "{:?}", labels(&drawn));
    let more = word(Phrase::MoreOptions);
    assert_eq!(all(&drawn, BUTTON, &more).len(), 1, "only Bo is banned: {:?}", labels(&drawn));
    press(&mut drawn, BUTTON, &more);
    let sent = pressed(&drawn, AccessibleRole::ListItem, &word(Phrase::RevokeBan));
    assert!(matches!(&sent[..], [WindowMessage::Member(_, MemberAction::Unban, _)]), "{sent:?}");
    let asked = given(&mut drawn, sent);
    assert!(ops(&asked).is_empty(), "nothing is sent before the answer: {asked:?}");
    let body = WORDS.say(&Sentence::RevokeBanBody("Bo".into()));
    assert!(texts(&drawn).contains(&body), "the dialog asks: {:?}", texts(&drawn));
    let empty = pressed(&drawn, BUTTON, &word(Phrase::RevokeBan));
    let asked = given(&mut drawn, empty);
    assert!(ops(&asked).is_empty(), "nothing typed sends nothing: {asked:?}");
    assert!(texts(&drawn).contains(&word(Phrase::PasswordDoesntMatch)), "{:?}", texts(&drawn));
    let typed = WindowMessage::Dialog(DialogMessage::Password(Secret::new("hunter2".into())));
    given(&mut drawn, vec![typed]);
    let sent = pressed(&drawn, BUTTON, &word(Phrase::RevokeBan));
    assert!(sent.iter().any(|m| matches!(m, WindowMessage::Dialog(DialogMessage::Confirm))), "{sent:?}");
}

#[test]
fn a_role_name_edit_shows_the_unsaved_bar_and_reset_or_save_ends_it() {
    let rename = |window: &mut Window| {
        let id = first(window);
        let name = screens::RolesMessage::Name("Wardens".into());
        tell(window, id, PlaceMessage::Page(screens::PageMessage::Roles(name)));
    };
    let mut window = roles_page(true);
    rename(&mut window);
    assert!(window.unsaved().is_some());
    let mut drawn = shown(window);
    assert!(shows(&drawn, TEXT, &word(Phrase::UnsavedChanges)), "{:?}", labels(&drawn));
    let sent = pressed(&drawn, BUTTON, &word(Phrase::Reset));
    assert!(matches!(&sent[..], [WindowMessage::Unsaved(screens::UnsavedMessage::Reset)]), "{sent:?}");
    given(&mut drawn, sent);
    assert!(!shows(&drawn, TEXT, &word(Phrase::UnsavedChanges)), "{:?}", labels(&drawn));
    assert!(drawn.window.unsaved().is_none());
    let mut window = roles_page(true);
    rename(&mut window);
    let mut drawn = shown(window);
    let sent = pressed(&drawn, BUTTON, &word(Phrase::SaveChanges));
    let asked = ops(&given(&mut drawn, sent));
    let [harness::Body::EditRoles(edit)] = &asked[..] else { panic!("one EditRoles: {asked:?}") };
    assert_eq!(edit.edits.len(), 1, "{edit:?}");
    assert_eq!(edit.edits[0].name.as_deref(), Some("Wardens"), "{edit:?}");
}

#[test]
fn the_server_overview_saves_one_edit_server() {
    let mut drawn = shown(overview_page(false, Some("Harbour")));
    assert!(shows(&drawn, TEXT, &word(Phrase::UnsavedChanges)), "{:?}", labels(&drawn));
    let sent = pressed(&drawn, BUTTON, &word(Phrase::SaveChanges));
    let asked = ops(&given(&mut drawn, sent));
    let [harness::Body::EditServer(edit)] = &asked[..] else { panic!("one EditServer: {asked:?}") };
    let name = edit.name.as_ref().and_then(|change| change.text.as_deref());
    assert_eq!(name, Some("Harbour"), "{edit:?}");
}

#[test]
fn the_profile_saves_pronouns_and_about_me_in_one_edit_profile() {
    let mut window = account_named(None);
    let id = first(&window);
    for edit in [
        screens::ProfileMessage::Pronouns("she/her".into()),
        screens::ProfileMessage::Bio("Keeps the lights on".into()),
    ] {
        tell(&mut window, id, PlaceMessage::Page(screens::PageMessage::Profile(edit)));
    }
    let mut drawn = shown(window);
    for label in [word(Phrase::Pronouns), word(Phrase::AboutMe)] {
        assert!(shows(&drawn, FIELD, &label), "{label}: {:?}", labels(&drawn));
    }
    let sent = pressed(&drawn, BUTTON, &word(Phrase::SaveChanges));
    let asked = ops(&given(&mut drawn, sent));
    let [harness::Body::EditProfile(edit)] = &asked[..] else { panic!("one EditProfile: {asked:?}") };
    let text = |change: &Option<proto::chatkord_v1::TextChange>| change.as_ref().and_then(|c| c.text.clone());
    assert_eq!(text(&edit.pronouns).as_deref(), Some("she/her"), "{edit:?}");
    assert_eq!(text(&edit.bio).as_deref(), Some("Keeps the lights on"), "{edit:?}");
    assert!(edit.display_name.is_none(), "{edit:?}");
}

#[test]
fn the_invites_tab_words_an_invite_with_no_limit_and_no_expiry() {
    let drawn = shown(invites_page());
    let found = texts(&drawn);
    for said in [WORDS.phrase(Phrase::Never).into_owned(), "0".into(), "2 / 5".into()] {
        assert!(found.contains(&said), "{said}: {found:?}");
    }
    assert!(!found.iter().any(|text| text.contains("0 / ")), "no zero of no limit: {found:?}");
}

#[test]
fn the_settings_list_shows_the_open_pages_sections_and_marks_the_one_in_view() {
    let mut window = appearance_page();
    let target = window.settings_target().expect("a page is open");
    let sections: Vec<_> = window.sections_shown(target).iter().map(|section| section.id).collect();
    assert!(sections.len() >= 2, "{sections:?}");
    let mut top = 0.0_f32;
    for id in &sections {
        window.update(WindowMessage::Spy(screens::SpyMessage::Top(*id, top)), now());
        top += 400.0;
    }
    window.update(WindowMessage::Spy(screens::SpyMessage::Scrolled { by: 380.0, reach: 2000.0, height: 600.0 }), now());
    let tree = window.section_tree(target).expect("the open page unfolds its sections");
    let drawn = shown(window);
    let marked: Vec<_> = tree.sections.iter().filter(|section| section.current).collect();
    assert_eq!(marked.len(), 1, "one in view: {tree:?}");
    assert_eq!(marked[0].id, sections[1], "the second is in view: {tree:?}");
    for section in &tree.sections {
        assert!(shows(&drawn, BUTTON, &word(section.heading)), "{:?}: {:?}", section.heading, labels(&drawn));
    }
}

/// What the window said, given to the model and the window shown again, until it says no more.
fn feed(drawn: &mut Drawn) {
    for _ in 0..4 {
        let sent = said(drawn);
        if sent.is_empty() {
            return;
        }
        for message in sent {
            drop(drawn.window.update(message, now()));
        }
        drawn.shown.show(&drawn.window);
        settle(drawn);
    }
}

/// A section pressed in the open page's tree scrolls the page to it every time, not only the first: Voice & video's
/// last section, then its first, then its last again.
#[test]
fn a_section_pressed_in_the_tree_scrolls_the_page_there_every_time() {
    let size = PhysicalSize::new(1280, 500);
    let mut drawn = sized(startup_page(), size, false);
    go(&mut drawn, WindowMessage::OpenDevice(screens::DevicePage::VoiceAndVideo));
    feed(&mut drawn);
    let target = drawn.window.settings_target().expect("a page is open");
    let tree = drawn.window.section_tree(target).expect("the page unfolds its sections");
    let (first, last) = (tree.sections[0].heading, tree.sections[tree.sections.len() - 1].heading);
    let (first, last) = (word(first), word(last));
    let heading_at = |drawn: &Drawn, name: &str| {
        reachable(drawn, size)
            .into_iter()
            .find(|found| named(found) == name && found.element.accessible_role() != Some(BUTTON))
            .map(|found| found.at.y)
    };
    let mut y = Vec::new();
    for name in [&last, &first, &last] {
        for message in pressed(&drawn, BUTTON, name) {
            drop(drawn.window.update(message, now()));
        }
        drawn.shown.show(&drawn.window);
        settle(&mut drawn);
        feed(&mut drawn);
        ui::headless::wait(std::time::Duration::from_millis(600));
        settle(&mut drawn);
        y.push((name.clone(), heading_at(&drawn, name)));
    }
    let top = |at: Option<f32>| at.is_some_and(|y| y < 200.0);
    assert!(top(y[0].1), "the last section is at the top after the first press: {y:?}");
    assert!(top(y[1].1), "the first section is at the top after the second press: {y:?}");
    assert!(top(y[2].1), "the last section is at the top after the third press: {y:?}");
}

/// A theme picked with settings open recolours what stands behind them at once: the still picture of the window in
/// the look it had is put away, and the scrim stands over the ground in the new one.
#[test]
fn a_look_changed_with_settings_open_puts_the_picture_behind_them_away() {
    let mut drawn = sized(listed(voices()), PhysicalSize::new(1280, 720), false);
    go(&mut drawn, WindowMessage::OpenDevice(screens::DevicePage::Appearance));
    let behind = |drawn: &Drawn| drawn.shown.component().global::<ui::Settings<'_>>().get_behind().size();
    assert!(behind(&drawn).width > 0, "settings open over a picture of the window");
    drawn.shown.look(ui::theme::Look {
        scheme: Scheme::Light,
        zoom: design::Zoom::DEFAULT,
        motion: design::MotionPreference::Reduced,
    });
    settle(&mut drawn);
    assert_eq!(behind(&drawn).width, 0, "the picture in the old look is put away");
    go(&mut drawn, WindowMessage::OpenDevice(screens::DevicePage::Themes));
    assert_eq!(behind(&drawn).width, 0, "and not taken again while settings stay open");
}

/// A section pressed in the tree glides there over the tree mark's slide, the pressed one marked all the way through the
/// sections it passes; where less movement is asked for it is there at once.
#[test]
fn a_section_pressed_in_the_tree_glides_there_unless_motion_is_reduced() {
    let size = PhysicalSize::new(1280, 500);
    for motion in [design::MotionPreference::Full, design::MotionPreference::Reduced] {
        let mut drawn = sized(startup_page(), size, false);
        drawn.shown.look(ui::theme::Look { scheme: Scheme::Dark, zoom: design::Zoom::DEFAULT, motion });
        go(&mut drawn, WindowMessage::OpenDevice(screens::DevicePage::VoiceAndVideo));
        feed(&mut drawn);
        ui::headless::wait(design::SECTION_TREE_OPEN * 2);
        settle(&mut drawn);
        let target = drawn.window.settings_target().expect("a page is open");
        let tree = drawn.window.section_tree(target).expect("the page unfolds its sections");
        let last = tree.sections[tree.sections.len() - 1].id;
        let name = word(tree.sections[tree.sections.len() - 1].heading);
        let heading_at = |drawn: &Drawn| {
            reachable(drawn, size)
                .into_iter()
                .find(|found| named(found) == name && found.element.accessible_role() != Some(BUTTON))
                .map(|found| found.at.y)
        };
        for message in pressed(&drawn, BUTTON, &name) {
            drop(drawn.window.update(message, now()));
        }
        drawn.shown.show(&drawn.window);
        settle(&mut drawn);
        let mut marked = Vec::new();
        let mut steps = Vec::new();
        for _ in 0..6 {
            ui::headless::wait(design::SECTION_MARK_SLIDE / 5);
            settle(&mut drawn);
            feed(&mut drawn);
            marked.push(drawn.window.current_section());
            steps.push(heading_at(&drawn));
        }
        let top = |at: Option<f32>| at.is_some_and(|y| y < 200.0);
        assert!(top(steps[steps.len() - 1]), "{motion:?}: the section is at the top in the end: {steps:?}");
        assert!(marked.iter().all(|at| *at == Some(last)), "{motion:?}: the pressed one marked throughout: {marked:?}");
        let glided = steps.iter().any(|at| !top(*at));
        assert_eq!(glided, motion == design::MotionPreference::Full, "{motion:?}: on the way at first: {steps:?}");
    }
}

/// A wheel turned over a settings page that keeps the same section in view draws nothing again: the page's scroll is
/// told to the window every frame, and only a section changing hands is a change of what is drawn.
#[test]
fn a_settings_page_scrolled_within_a_section_draws_nothing_again() {
    let size = PhysicalSize::new(1280, 500);
    let mut drawn = sized(startup_page(), size, false);
    go(&mut drawn, WindowMessage::OpenDevice(screens::DevicePage::VoiceAndVideo));
    feed(&mut drawn);
    let at = slint::LogicalPosition::new(size.width as f32 * 0.6, size.height as f32 * 0.7);
    drawn.shown.component().window().dispatch_event(slint::platform::WindowEvent::PointerMoved { position: at });
    let mut seen = None;
    let _ = drawn.window.moved_since(&mut seen);
    let (mut told, mut moves, mut sections) = (0, 0, std::collections::BTreeSet::new());
    for _ in 0..12 {
        ui::headless::wheeled(drawn.shown.component(), at, -20.0);
        ui::headless::wait(std::time::Duration::from_millis(60));
        let sent = said(&drawn);
        told += sent.len();
        for message in sent {
            drop(drawn.window.update(message, now()));
        }
        moves += usize::from(drawn.window.moved_since(&mut seen));
        sections.insert(drawn.window.current_section());
    }
    assert!(told > 0, "the page's scroll was told");
    assert!(moves <= sections.len(), "drawn again {moves} times for {} sections in view", sections.len());
}

/// The header's search is a field a screen reader names for the server, with its placeholder and what is typed; the
/// compact header's magnifier says whether the field it opens is open.
#[test]
fn the_search_field_says_what_it_is_and_the_magnifier_whether_it_opened() {
    let (window, id) = in_lounge_with_search();
    let mut drawn = shown(window);
    let name =
        named_along_the_top(&drawn, SIZE).into_iter().find(|name| name.starts_with("Search")).expect("the search");
    let field = control(&drawn, FIELD, &name).element;
    let placeholder = word(Phrase::SearchField);
    assert_eq!(field.accessible_placeholder_text().as_deref(), Some(placeholder.as_str()));
    go(&mut drawn, WindowMessage::At(id, PlaceMessage::Search(screens::SearchMessage::Type("dice".into()))));
    assert_eq!(control(&drawn, FIELD, &name).element.accessible_value().as_deref(), Some("dice"));
    let (window, _) = in_lounge_with_search();
    let mut drawn = drawn_in(window, Scheme::Dark, PhysicalSize::new(520, 600));
    // A phone's round search is named for what it does and opens the search sheet, saying it opened.
    let name = word(Phrase::SearchAction);
    let magnifier = control(&drawn, BUTTON, &name).element;
    assert_eq!((magnifier.accessible_expandable(), magnifier.accessible_expanded()), (Some(true), Some(false)));
    for message in pressed(&drawn, BUTTON, &name) {
        go(&mut drawn, message);
    }
    settle(&mut drawn);
    assert!(drawn.window.search_sheet().is_some(), "the sheet opens");
    let opened = crate::common::all(&drawn, BUTTON, &name).into_iter().any(|found| {
        found.element.accessible_expandable() == Some(true) && found.element.accessible_expanded() == Some(true)
    });
    assert!(opened, "the round search says what it opened is open");
    key(&drawn, Key::Escape);
    for message in said(&drawn) {
        go(&mut drawn, message);
    }
    key(&drawn, Key::Escape);
    for message in said(&drawn) {
        go(&mut drawn, message);
    }
    settle(&mut drawn);
    assert_eq!(drawn.window.search_sheet(), None, "Escape puts the sheet away");
    assert_eq!(control(&drawn, BUTTON, &name).element.accessible_expanded(), Some(false));
}

/// The share control of the call's bar opens the panel that picks a screen, and says whether it is open.
#[test]
fn the_share_control_says_whether_its_panel_is_open() {
    let (window, id) = harness::sharer_in_call(&Clock(Instant::now()));
    let mut drawn = shown(window);
    let share = word(Phrase::ShareScreen);
    let state = |drawn: &Drawn| {
        let bar = crate::common::part(drawn, "CallBar");
        crate::common::control_in(drawn, &bar, BUTTON, &share).element.accessible_expanded()
    };
    assert_eq!(state(&drawn), Some(false), "the share control, shut");
    say(&mut drawn, id, PlaceMessage::Call(screens::CallMessage::ToggleShare));
    assert_eq!(state(&drawn), Some(true), "the share control, open");
}

/// A call card's Volume tool opens the member's menu, says whether it is open, and its bar stays while it is.
#[test]
fn a_cards_volume_tool_says_whether_the_members_menu_is_open() {
    let mut drawn = shown(call(&["Ada", "Bo"]));
    let id = first(&drawn.window);
    let volume = word(Phrase::Volume);
    let card = card_of(&drawn, "Bo").expect("Bo's card");
    over(&mut drawn, &card);
    assert_eq!(control(&drawn, BUTTON, &volume).element.accessible_expanded(), Some(false), "the tool, shut");
    go(&mut drawn, WindowMessage::PersonMenu(id, harness::member("bo")));
    assert_eq!(
        control(&drawn, BUTTON, &volume).element.accessible_expanded(),
        Some(true),
        "the tool, open, its bar kept"
    );
}

/// An author's name and picture in a message open their card, and say whether it is open.
#[test]
fn an_authors_name_and_picture_say_whether_their_card_is_open() {
    let clock = Clock(Instant::now());
    let (mut window, id) = harness::chatting(&clock);
    harness::people_listed(&mut window, &clock, id);
    tell(&mut window, id, harness::told(harness::said(2, 6, "bo", "anyone up for a game later?")));
    tell(&mut window, id, harness::told(harness::said(3, 7, "cy", "after lunch")));
    tell(&mut window, id, harness::told(harness::said(4, 8, "bo", "deal")));
    let mut drawn = shown(window);
    let marks = |drawn: &Drawn| -> Vec<Option<bool>> {
        let list = crate::common::part(drawn, "MessageList");
        let inside = |found: &Found| {
            found.centre.x > list.at.x
                && found.centre.x < list.at.x + list.size.width
                && found.centre.y > list.at.y
                && found.centre.y < list.at.y + list.size.height
        };
        all(drawn, BUTTON, "Bo").into_iter().filter(inside).map(|found| found.element.accessible_expanded()).collect()
    };
    assert_eq!(marks(&drawn), [Some(false); 4], "both runs' pictures and names, shut");
    let from = screens::PersonFrom::Author(harness::message_id(4));
    go(&mut drawn, WindowMessage::Person(id, harness::member("bo"), from));
    assert_eq!(
        marks(&drawn),
        [Some(false), Some(false), Some(true), Some(true)],
        "only the run whose name was pressed says its card is open"
    );
}

/// A seat under a voice channel opens the person's popover, and says whether it is open.
#[test]
fn a_seat_says_it_opened() {
    let mut drawn = shown(call(&["Ada", "Grace"]));
    let place = drawn.window.open().expect("a server open");
    let grace = place.seats(&channel("a", "Booth")).into_iter().find(|seat| seat.name == "Grace");
    let label = grace.expect("Grace's seat").said(drawn.window.words());
    let seat = |drawn: &Drawn| crate::common::control_in(drawn, &crate::common::pane(drawn), ITEM, &label);
    assert_eq!(seat(&drawn).element.accessible_expanded(), Some(false), "the seat, shut");
    click(&drawn, seat(&drawn).centre);
    for message in said(&drawn) {
        go(&mut drawn, message);
    }
    assert_eq!(seat(&drawn).element.accessible_expanded(), Some(true), "the seat, open");
}

/// A row of the members column opens its person's popover, and says whether it is open.
#[test]
fn a_member_row_says_it_opened() {
    let clock = Clock(Instant::now());
    let (mut window, id) = harness::chatting(&clock);
    harness::people_listed(&mut window, &clock, id);
    let mut drawn = shown(window);
    let row = |drawn: &Drawn| {
        all(drawn, ITEM, "Bo").into_iter().max_by(|a, b| a.at.x.total_cmp(&b.at.x)).expect("Bo's row in the column")
    };
    assert_eq!(row(&drawn).element.accessible_expanded(), Some(false), "the row, shut");
    click(&drawn, row(&drawn).centre);
    for message in said(&drawn) {
        go(&mut drawn, message);
    }
    assert_eq!(row(&drawn).element.accessible_expanded(), Some(true), "the row, open");
}

/// The members column: 264 wide, four of room over its first line, a heading 32 tall with its words twelve down, and
/// each member a line 44 tall holding their row 40 tall at its middle, the offline one among them.
#[test]
fn the_members_column_is_drawn_as_the_canvas_has_it() {
    let clock = Clock(Instant::now());
    let (mut window, id) = harness::chatting(&clock);
    harness::people_listed(&mut window, &clock, id);
    let drawn = shown(window);
    let column = control(&drawn, AccessibleRole::Groupbox, &word(Phrase::Members));
    assert!((column.size.width - 264.0).abs() < 1.0, "the column 264 wide: {:?}", column.size);
    let list = control(&drawn, MENU, &word(Phrase::Members));
    let rows = ["Ada", "Bo", "grace", "mira"].map(|name| control(&drawn, ITEM, name));
    for row in &rows {
        assert!((row.size.height - 40.0).abs() < 1.0, "a row 40 tall: {:?}", row.size);
    }
    let heading = control(&drawn, TEXT, &WORDS.say(&Sentence::MembersOnline(3)));
    assert!(
        (heading.at.y - list.at.y - 16.0).abs() < 1.0,
        "the heading's words 4 + 12 down: {:?} {:?}",
        list.at,
        heading.at
    );
    let first = rows[0].at.y - list.at.y;
    assert!((first - 38.0).abs() < 1.0, "the first row 4 + 32 + 2 down: {first}");
    for pair in rows[..3].windows(2) {
        let pitch = pair[1].at.y - pair[0].at.y;
        assert!((pitch - 44.0).abs() < 1.0, "the rows 44 apart: {pitch}");
    }
    let offline = rows[3].at.y - rows[2].at.y;
    assert!((offline - 76.0).abs() < 1.0, "the offline heading's 32 between two lines' 44: {offline}");
}

/// The faintest thing drawn in `row`'s box.
fn faintest(drawn: &Drawn, row: &Found) -> f32 {
    shown_elements(drawn)
        .iter()
        .filter(|found| found.inside(row))
        .map(|found| found.element.computed_opacity())
        .filter(|opacity| *opacity > 0.0)
        .fold(1.0, f32::min)
}

/// An offline member's row is drawn at 0.3 as a whole, its picture no fainter, and whole while the pointer is on it or
/// its popover is open; an online member's row is whole.
#[test]
fn an_offline_members_row_is_dimmed_once_and_whole_while_pointed_at_or_open() {
    let clock = Clock(Instant::now());
    let (mut window, id) = harness::chatting(&clock);
    harness::people_listed(&mut window, &clock, id);
    let mut drawn = shown(window);
    let row = |drawn: &Drawn, name: &str| control(drawn, ITEM, name);
    assert!((faintest(&drawn, &row(&drawn, "Bo")) - 1.0).abs() < 0.01, "an online row, whole");
    let mira = row(&drawn, "mira");
    assert!((faintest(&drawn, &mira) - 0.3).abs() < 0.01, "the offline row at 0.3: {}", faintest(&drawn, &mira));
    hover(&drawn, mira.centre);
    settle(&mut drawn);
    assert!((faintest(&drawn, &row(&drawn, "mira")) - 1.0).abs() < 0.01, "whole under the pointer");
    crate::common::pointer_gone(&mut drawn);
    assert!((faintest(&drawn, &row(&drawn, "mira")) - 0.3).abs() < 0.01, "faint again once it leaves");
    go(&mut drawn, WindowMessage::Person(id, harness::member("mira"), screens::PersonFrom::Members));
    crate::common::pointer_gone(&mut drawn);
    let open = row(&drawn, "mira");
    assert_eq!(open.element.accessible_expanded(), Some(true), "its popover open");
    assert!((faintest(&drawn, &open) - 1.0).abs() < 0.01, "whole while its popover is open");
}

/// The channel header's Pins opens the pinned messages, and says whether they are open.
#[test]
fn pins_say_they_opened() {
    let clock = Clock(Instant::now());
    let mut drawn = shown(harness::chatting(&clock).0);
    let pins = |drawn: &Drawn| control(drawn, BUTTON, "Pinned messages").element.accessible_expanded();
    assert_eq!(pins(&drawn), Some(false), "the pins, shut");
    for message in pressed(&drawn, BUTTON, "Pinned messages") {
        go(&mut drawn, message);
    }
    assert_eq!(pins(&drawn), Some(true), "the pins, open");
}

/// The profile's More actions opens its menu, and says whether it is open.
#[test]
fn a_profiles_more_actions_says_it_opened() {
    let clock = Clock(Instant::now());
    let (mut window, id) = harness::chatting(&clock);
    harness::people_listed(&mut window, &clock, id);
    let mut drawn = shown(window);
    go(&mut drawn, WindowMessage::Profile(id, harness::member("bo")));
    let more = |drawn: &Drawn| control(drawn, BUTTON, "More actions").element.accessible_expanded();
    assert_eq!(more(&drawn), Some(false), "the menu, shut");
    for message in pressed(&drawn, BUTTON, "More actions") {
        go(&mut drawn, message);
    }
    assert_eq!(more(&drawn), Some(true), "the menu, open");
}
