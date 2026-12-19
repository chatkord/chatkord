//! The shared components as the window shows them: what each says to a screen reader and what pressing it sends.

use std::time::{Duration, SystemTime};

use i_slint_backend_testing::{AccessibleRole, ElementRoot};
use proto::rules::Grant;
use screens::harness::{self, ADA};
use screens::{
    CallMessage, LobbyMessage, PageMessage, Percent, PlaceId, PlaceMessage, UpdateFound, UpdateMessage, UpdateNotice,
    Window, WindowMessage,
};
use slint::platform::{Key, PointerEventButton, WindowEvent};
use slint::{ComponentHandle, LogicalPosition};
use ui::headless::{Drawn, Part};
use words::{Phrase, Sentence};

use crate::common::{
    Found, SIZE, act, all, all_of, click, control, control_in, cropped, hover, key, now, part, said, settle, shown,
    shows, typed,
};
use crate::fixtures::{WORDS, call, first, launched, listed, sound, tell, voices};

/// Tab stop by stop, pressing Enter on each, until a message `wanted` comes: the focus is then on the control that
/// sent it. False where no stop sent one.
pub(crate) fn tab_until(drawn: &Drawn, wanted: impl Fn(&WindowMessage) -> bool) -> bool {
    for _ in 0..120 {
        key(drawn, Key::Tab);
        key(drawn, Key::Return);
        if said(drawn).iter().any(&wanted) {
            return true;
        }
    }
    false
}

fn wall(after: Duration) -> SystemTime {
    SystemTime::UNIX_EPOCH + Duration::from_secs(1_800_000_000) + after
}

/// `window` told a newer version was found, then `last`.
fn updated(mut window: Window, last: UpdateMessage) -> Window {
    let found = UpdateFound::Newer("0.9.1".into());
    for message in [
        UpdateMessage::Offered(wall(Duration::ZERO)),
        UpdateMessage::Check,
        UpdateMessage::Checked { at: wall(screens::FIRST_CHECK), found },
        last,
    ] {
        let _ = window.update(WindowMessage::Update(message), now());
    }
    window
}

fn in_voice() -> Window {
    call(&["Ada Lovelace", "Bo"])
}

fn owner() -> (Window, PlaceId) {
    let mut window = listed(voices());
    let id = first(&window);
    let grants = Grant::ALL.into_iter().collect();
    tell(
        &mut window,
        id,
        PlaceMessage::Session(screens::SessionMessage::Standing { place: proto::rules::Place::OWNER, grants }),
    );
    let _ = window.update(WindowMessage::Open(id), now());
    (window, id)
}

fn invites_page() -> Window {
    let row = |id: &str, uses, most_uses, note: Option<&str>| proto::chatkord_v1::InviteSummary {
        invite_id: id.into(),
        uses,
        most_uses,
        expires_at: Some(1_793_491_200),
        note: note.map(str::to_string),
        ..Default::default()
    };
    let listed = vec![row("1", 2, Some(5), Some("for Grace")), row("2", 0, Some(1), None)];
    invites_listing(listed)
}

fn picked(name: &str) -> choices::Picked {
    choices::Picked { id: name.into(), label: name.into() }
}

pub(crate) fn voice_settings() -> Window {
    voice_settings_with(choices::VoiceProcessing::default())
}

/// `window` shown in a window tall enough for the whole of the voice settings.
fn tall(window: Window) -> Drawn {
    let mut drawn = Drawn::new(window, design::Scheme::Dark, slint::PhysicalSize::new(crate::common::SIZE.width, 1400));
    crate::common::settle(&mut drawn);
    drawn
}

/// The voice settings with the noise gate on, so its threshold shows.
fn gated_voice_settings() -> Window {
    voice_settings_with(choices::VoiceProcessing {
        gate: choices::NoiseGate::On,
        ..choices::VoiceProcessing::default()
    })
}

fn voice_settings_with(processing: choices::VoiceProcessing) -> Window {
    let remembered = choices::Remembered {
        startup: None,
        microphone: Some(picked("Headset")),
        speaker: Some(picked("Headset")),
        next_call: choices::State::default(),
        share: choices::ShareQuality::default(),
        look: choices::Look::default(),
        event_sounds: choices::EventSounds::On,
        message_sounds: choices::MessageSounds::On,
        popups: choices::Popups::On,
        processing,
        camera: choices::CameraSettings::default(),
        language: None,
        auto_update: choices::AutoUpdate::On,
        emoji: choices::EmojiPicks::default(),
        rail: choices::Arrangement::default(),
    };
    let mut window = listed(voices()).remembering(remembered, std::collections::BTreeMap::new());
    let _ = window.update(WindowMessage::OpenDevice(screens::DevicePage::VoiceAndVideo), now());
    let _ = window.update(WindowMessage::Probed(screens::ProbeHeard::Sound(sound())), now());
    window
}

fn sign_out_dialog() -> Window {
    let mut window = listed(voices());
    let id = first(&window);
    let _ = window.update(WindowMessage::Pick(id, screens::Pick::SignOut), now());
    window
}

fn radios(drawn: &Drawn) -> Vec<(String, bool)> {
    drawn
        .shown
        .component()
        .root_element()
        .query_descendants()
        .match_accessible_role(AccessibleRole::RadioButton)
        .find_all()
        .into_iter()
        .map(|each| {
            (each.accessible_label().unwrap_or_default().to_string(), each.accessible_checked().unwrap_or(false))
        })
        .collect()
}

#[test]
fn an_avatar_says_its_name() {
    let drawn = shown(call(&["Ada Lovelace", "Grace Hopper", "Μαργαρίτα"]));
    for name in ["Ada Lovelace", "Μαργαρίτα"] {
        assert!(!all(&drawn, AccessibleRole::Image, name).is_empty(), "{name}: {:#?}", crate::common::labels(&drawn));
    }
}

#[test]
fn rows_are_reached_by_tab_in_order_and_pressed_by_space() {
    let drawn = shown(listed(voices()));
    let mut joined = Vec::new();
    for _ in 0..120 {
        if joined.len() == 3 {
            break;
        }
        key(&drawn, Key::Tab);
        typed(&drawn, " ");
        for message in said(&drawn) {
            if let WindowMessage::At(_, PlaceMessage::Lobby(LobbyMessage::Join(channel))) = message {
                joined.push(channel);
            }
        }
    }
    let wanted = ["a", "b", "c"].map(harness::channel_id);
    assert_eq!(joined, wanted, "Booth, Lounge, then the long one, each pressed by Space");
    for name in ["Booth", "Lounge"] {
        assert!(shows(&drawn, AccessibleRole::ListItem, name), "{name}");
    }
}

#[test]
fn a_long_name_keeps_the_row_one_line_tall_and_inside_it() {
    let drawn = shown(listed(voices()));
    let short = control(&drawn, AccessibleRole::ListItem, "Booth");
    let long = control(&drawn, AccessibleRole::ListItem, &"Ω".repeat(80));
    assert_eq!(long.size.height, short.size.height);
    assert_eq!(long.size.width, short.size.width);
    assert!(long.at.x + long.size.width <= short.at.x + short.size.width + 0.5);
}

#[test]
fn a_restart_is_offered_only_when_offered_and_it_is_never_taken_for_the_person() {
    let restart = WORDS.phrase(Phrase::UpdateRestart);
    let states = vec![
        (updated(listed(voices()), UpdateMessage::Progress(Percent::new(64))), false),
        (updated(listed(voices()), UpdateMessage::Placed), true),
        (updated(in_voice(), UpdateMessage::Placed), false),
        (updated(listed(voices()), UpdateMessage::NotPlaced), false),
    ];
    for (window, offered) in states {
        let notice: UpdateNotice = window.update_notice().expect("a notice");
        let drawn = shown(window);
        assert!(shows(&drawn, AccessibleRole::Text, &WORDS.phrase(notice.phrase())), "{notice:?}");
        assert_eq!(shows(&drawn, AccessibleRole::Button, &restart), offered, "{notice:?}");
        key(&drawn, Key::Return);
        typed(&drawn, " ");
        assert!(said(&drawn).is_empty(), "{notice:?}: nothing has the keyboard until a person asks");
        if offered {
            control(&drawn, AccessibleRole::Button, &restart).element.invoke_accessible_default_action();
            let sent = said(&drawn);
            assert!(matches!(&sent[..], [WindowMessage::Update(UpdateMessage::Restart)]), "{sent:?}");
        }
    }
}

#[test]
fn a_toast_is_one_button_that_says_its_news_and_does_its_action_or_goes() {
    let mut plain = call(&["Ada Lovelace", "Grace Hopper"]);
    let id = first(&plain);
    let _ = plain.update(WindowMessage::Pick(id, screens::Pick::Copy), now());
    let _ = plain.update(WindowMessage::Copied(Ok(())), now());
    let said_plain = WORDS.say(plain.toast().expect("a toast").said());
    let drawn = shown(plain);
    let pill = control(&drawn, AccessibleRole::Button, &said_plain);
    assert!(
        pill.element.accessible_description().unwrap_or_default().is_empty(),
        "plain news offers nothing but to go"
    );
    pill.element.invoke_accessible_default_action();
    let sent = said(&drawn);
    assert!(matches!(&sent[..], [WindowMessage::ToastAct]), "{sent:?}");

    let mut elsewhere = call(&["Ada Lovelace", "Bo"]);
    let id = first(&elsewhere);
    let books = elsewhere.places()[1].id();
    let _ = elsewhere.update(WindowMessage::Open(books), now());
    let end = screens::End::Closed(Some(proto::chatkord_v1::CloseReason::TakenOut));
    tell(&mut elsewhere, id, PlaceMessage::Call(CallMessage::Room(screens::RoomEvent::Ended(end))));
    let toast = elsewhere.toast().expect("a toast");
    let (said_with, action) = (WORDS.say(toast.said()), WORDS.say(&toast.action().expect("an action").said()));
    let drawn = shown(elsewhere);
    let pill = control(&drawn, AccessibleRole::Button, &said_with);
    assert_eq!(pill.element.accessible_description().as_deref(), Some(action.as_str()), "it says what a press does");
    assert!(shows(&drawn, AccessibleRole::Button, &said_with) && !shows(&drawn, AccessibleRole::Button, &action));
    key(&drawn, Key::Return);
    typed(&drawn, " ");
    assert!(said(&drawn).is_empty(), "it never takes the keyboard itself");
    click(&drawn, pill.centre);
    let sent: Vec<_> = said(&drawn).into_iter().filter(|sent| !matches!(sent, WindowMessage::HoldToast(_))).collect();
    assert!(matches!(&sent[..], [WindowMessage::ToastAct]), "{sent:?}");
}

#[test]
fn a_toast_stands_at_the_windows_top_centre_24_below_its_top() {
    let mut plain = call(&["Ada Lovelace", "Grace Hopper"]);
    let id = first(&plain);
    let _ = plain.update(WindowMessage::Pick(id, screens::Pick::Copy), now());
    let _ = plain.update(WindowMessage::Copied(Ok(())), now());
    let said = WORDS.say(plain.toast().expect("a toast").said());
    let drawn = shown(plain);
    let pill = control(&drawn, AccessibleRole::Button, &said);
    assert_eq!(pill.at.y, design::TOAST_TOP, "1.5rem below the top");
    let window = crate::common::SIZE.width as f32;
    assert!((pill.centre.x - window / 2.0).abs() <= 1.0, "centred in the window: {:?}", pill.centre);
}

#[test]
fn a_lost_connection_is_a_bar_across_the_top_of_the_servers_area() {
    let mut lost = listed(voices());
    let id = first(&lost);
    let ended = terms::Ended { silent: true, ..terms::Ended::default() };
    tell(&mut lost, id, PlaceMessage::Session(screens::SessionMessage::Disconnected(ended)));
    let drawn = shown(lost);
    let bar = crate::common::every(&drawn, AccessibleRole::Text)
        .into_iter()
        .find(|found| found.element.accessible_label().is_some_and(|said| said.starts_with("Connection to")))
        .expect("the bar says the connection is lost");
    assert_eq!(bar.size.height, design::NAG_HEIGHT);
    assert!(bar.at.y < design::NAG_HEIGHT * 3.0, "across the top, not at the foot: {:?}", bar.at);
}

#[test]
fn a_clipboard_writer_writes_once_and_says_how_it_went() {
    let mut window = listed(voices());
    let id = first(&window);
    let _ = window.update(WindowMessage::Pick(id, screens::Pick::Copy), now());
    assert_eq!(window.copying(), Some("chat.example.invalid"));
    let drawn = shown(window);
    assert_eq!(drawn.window.copying(), None, "written once, it said so and the model stopped asking");
    let toast = drawn.window.toast().expect("a toast");
    let server = drawn.window.places()[0].server().shown().to_string();
    assert_eq!(WORDS.say(toast.said()), WORDS.say(&Sentence::Copied(server)));
}

#[test]
fn settings_say_their_pages_in_groups_and_send_what_is_pressed() {
    let mut drawn = shown(invites_page());
    let server = drawn.window.places()[0].server().shown().to_string();
    assert!(
        shows(&drawn, AccessibleRole::Groupbox, &server),
        "its pages are grouped under its name: {:#?}",
        crate::common::labels(&drawn)
    );
    let found = radios(&drawn);
    assert!(found.len() > 2, "{found:?}");
    assert_eq!(found.iter().filter(|(_, chosen)| *chosen).count(), 1, "one page is open: {found:?}");
    assert!(shows(&drawn, AccessibleRole::Text, &WORDS.phrase(Phrase::Invites)));
    let (other, _) = found.iter().find(|(_, chosen)| !chosen).expect("another page").clone();
    act(&mut drawn, AccessibleRole::Button, &WORDS.phrase(Phrase::Close));
    assert!(drawn.window.open().is_some());

    let drawn = shown(invites_page());
    control(&drawn, AccessibleRole::RadioButton, &other).element.invoke_accessible_default_action();
    let sent = said(&drawn);
    assert!(matches!(&sent[..], [WindowMessage::At(_, PlaceMessage::Page(PageMessage::Settings(_)))]), "{sent:?}");
    let revoke = all(&drawn, AccessibleRole::Button, &WORDS.phrase(Phrase::RevokeInvite));
    assert_eq!(revoke.len(), 2, "one for each invite");
    revoke[0].element.invoke_accessible_default_action();
    let sent = said(&drawn);
    assert!(matches!(&sent[..], [WindowMessage::DeleteInvite(..)]), "{sent:?}");
}

#[test]
fn a_settings_section_says_its_heading_and_its_rows_send_what_is_pressed() {
    // Tall enough that the speaker's section, under the microphone's, shows unscrolled.
    let mut drawn =
        Drawn::new(voice_settings(), design::Scheme::Dark, slint::PhysicalSize::new(crate::common::SIZE.width, 1600));
    drawn.settle(crate::common::now);
    let heading = &all(&drawn, AccessibleRole::Text, &WORDS.phrase(Phrase::InputAndOutput))[0];
    let play = control(&drawn, AccessibleRole::Button, &WORDS.phrase(Phrase::PlayTestSound));
    assert!(play.at.y > heading.at.y, "the section's rows are under its heading: {:?} {:?}", heading.at, play.at);
    play.element.invoke_accessible_default_action();
    let sent = said(&drawn);
    assert!(
        matches!(&sent[..], [WindowMessage::SettingsRow(screens::RowId::TestSound, screens::RowDid::Pressed)]),
        "{sent:?}"
    );

    let mut account = listed(voices());
    let id = first(&account);
    tell(&mut account, id, PlaceMessage::Page(PageMessage::OpenAccount(screens::AccountPage::Account)));
    let drawn = shown(account);
    let password = control(&drawn, AccessibleRole::Button, &WORDS.phrase(Phrase::ChangePasswordAction));
    let delete = control(&drawn, AccessibleRole::Button, &WORDS.phrase(Phrase::DeleteAccount));
    assert_eq!(password.size.height, delete.size.height, "rows keep one control height");
}

#[test]
fn a_button_is_as_tall_as_its_size_says_with_or_without_an_icon() {
    let drawn = shown(sign_out_dialog());
    for name in [WORDS.phrase(Phrase::StaySignedIn), WORDS.phrase(Phrase::SignOutAction)] {
        let button = control(&drawn, AccessibleRole::Button, &name);
        assert_eq!(button.size.height, design::BUTTON_HEIGHT, "{name}");
    }
    let drawn = shown(voice_settings());
    let compact = control(&drawn, AccessibleRole::Button, &WORDS.phrase(Phrase::PlayTestSound));
    assert_eq!(compact.size.height, design::NAV_ITEM_HEIGHT);
    let drawn = shown(updated(listed(voices()), UpdateMessage::Placed));
    let small = control(&drawn, AccessibleRole::Button, &WORDS.phrase(Phrase::UpdateRestart));
    assert_eq!(small.size.height, design::BUTTON_TINY_HEIGHT);
}

#[test]
fn a_switch_is_reached_by_tab_said_with_its_state_and_taken_by_space_and_enter() {
    let name = WORDS.phrase(Phrase::EchoCancellation);
    let drawn = shown(voice_settings());
    let switch = control(&drawn, AccessibleRole::Switch, &name);
    assert_eq!(switch.element.accessible_checked(), Some(true));
    let turned = |message: &WindowMessage| {
        matches!(message, WindowMessage::SettingsRow(screens::RowId::EchoCancellation, screens::RowDid::Toggled))
    };
    assert!(tab_until(&drawn, turned), "Tab reaches it and Enter turns it");
    typed(&drawn, " ");
    let again = said(&drawn);
    assert!(again.iter().any(turned), "and Space turns it too: {again:?}");
}

#[test]
fn a_slider_dragged_sends_where_it_is_and_keeps_where_it_is_let_go() {
    let drawn = tall(gated_voice_settings());
    let name = WORDS.phrase(Phrase::GateThreshold);
    let slider = control(&drawn, AccessibleRole::Slider, &name);
    let (left, right, y) = (slider.at.x, slider.at.x + slider.size.width, slider.centre.y);
    let window = drawn.shown.component().window();
    let at = |x: f32| LogicalPosition::new(x, y);
    let button = PointerEventButton::Left;
    window.dispatch_event(WindowEvent::PointerMoved { position: at(left + 1.0) });
    window.dispatch_event(WindowEvent::PointerPressed { position: at(left + 1.0), button });
    window.dispatch_event(WindowEvent::PointerMoved { position: at(left + (right - left) / 4.0) });
    window.dispatch_event(WindowEvent::PointerMoved { position: at(right + 60.0) });
    window.dispatch_event(WindowEvent::PointerReleased { position: at(right + 60.0), button });
    let sent = said(&drawn);
    let slid = |settled: bool| {
        sent.iter()
            .filter_map(|message| match message {
                WindowMessage::SettingsRow(
                    screens::RowId::GateThreshold,
                    screens::RowDid::Slid { value, settled: at },
                ) => (*at == settled).then_some(*value),
                _ => None,
            })
            .collect::<Vec<_>>()
    };
    let tuned = slid(false);
    assert!(tuned.len() >= 2, "each value it passes is sent: {sent:?}");
    assert!(tuned.windows(2).all(|pair| pair[0] <= pair[1]), "{tuned:?}");
    assert_eq!(slid(true).last(), tuned.last(), "past the end is the end, and it is kept");
}

#[test]
fn a_slider_is_reached_by_tab_said_with_its_value_and_stepped_by_the_keys() {
    let drawn = tall(gated_voice_settings());
    let name = WORDS.phrase(Phrase::GateThreshold);
    let slider = control(&drawn, AccessibleRole::Slider, &name);
    assert!(slider.element.accessible_value().is_some_and(|said| !said.is_empty()));
    let (least, most) = (slider.element.accessible_value_minimum(), slider.element.accessible_value_maximum());
    assert!(least < most, "{least:?} {most:?}");
    key(&drawn, Key::RightArrow);
    assert!(said(&drawn).is_empty(), "nothing moves it before it has the focus");
    let stepped = |message: &WindowMessage| {
        matches!(message, WindowMessage::SettingsRow(screens::RowId::GateThreshold, screens::RowDid::Slid { .. }))
    };
    let mut reached = false;
    for _ in 0..120 {
        key(&drawn, Key::Tab);
        key(&drawn, Key::LeftArrow);
        if said(&drawn).iter().any(stepped) {
            reached = true;
            break;
        }
    }
    assert!(reached, "Tab reaches a stop the arrow keys step");
    key(&drawn, Key::Home);
    let home = said(&drawn);
    key(&drawn, Key::End);
    let end = said(&drawn);
    let last = |sent: &[WindowMessage]| {
        sent.iter().rev().find_map(|message| match message {
            WindowMessage::SettingsRow(
                screens::RowId::GateThreshold,
                screens::RowDid::Slid { value, settled: true },
            ) => Some(*value),
            _ => None,
        })
    };
    assert!(last(&home) < last(&end), "Home goes to the least and End to the most, each kept: {home:?} {end:?}");
}

#[test]
fn audio_controls_names_each_sound_and_its_mute_and_each_row_sends_its_own() {
    let mut window = call(&["Ada Lovelace", "Bo", "Grace"]);
    let id = first(&window);
    tell(&mut window, id, PlaceMessage::Call(CallMessage::AudioControls));
    let drawn = shown(window);
    let mute = WORDS.phrase(Phrase::MuteForMe);
    assert!(all(&drawn, AccessibleRole::Button, &mute).len() >= 2, "{:#?}", crate::common::labels(&drawn));
    let (bo, grace) = (control(&drawn, AccessibleRole::Slider, "Bo"), control(&drawn, AccessibleRole::Slider, "Grace"));
    bo.element.invoke_accessible_decrement_action();
    let sent = said(&drawn);
    let member = |name: &str| harness::member(name);
    let moved = |message: &WindowMessage, who: &str| matches!(message, WindowMessage::At(_, PlaceMessage::Call(CallMessage::KeepVolume(user, _, _))) if *user == member(who));
    assert!(sent.iter().any(|message| moved(message, "bo")), "{sent:?}");
    grace.element.invoke_accessible_decrement_action();
    let sent = said(&drawn);
    assert!(sent.iter().any(|message| moved(message, "grace")), "{sent:?}");
    let mutes = all(&drawn, AccessibleRole::Button, &mute);
    mutes[0].element.invoke_accessible_default_action();
    let sent = said(&drawn);
    assert!(matches!(&sent[..], [WindowMessage::At(_, PlaceMessage::Call(CallMessage::MuteForMe(..)))]), "{sent:?}");
}

#[test]
fn the_spinner_holds_still_when_the_system_asks_for_less_motion() {
    // The software renderer draws no rotation, so a frame cannot show the turn: what is checked is that the windows
    // are told the motion the system asks for, which the spinner's turn reads.
    let drawn = shown(launched(0));
    assert!(
        crate::common::labels(&drawn).iter().any(|each| each.starts_with("ProgressIndicator")),
        "{:#?}",
        crate::common::labels(&drawn)
    );
    for motion in [design::MotionPreference::Full, design::MotionPreference::Reduced] {
        drawn.shown.look(ui::theme::Look { scheme: design::Scheme::Dark, zoom: design::Zoom::DEFAULT, motion });
        let reduced = motion == design::MotionPreference::Reduced;
        assert_eq!(drawn.shown.component().global::<ui::Motion<'_>>().get_reduced(), reduced, "{motion:?}");
        assert_eq!(
            drawn.shown.pop_out().global::<ui::Motion<'_>>().get_reduced(),
            reduced,
            "a screen's own window too"
        );
    }
}

#[test]
fn a_scrolled_settings_page_keeps_its_heading_line_in_place() {
    // Short enough that the invites' table overflows the page under its heading line.
    let mut drawn = ui::headless::Drawn::new(invites_page(), design::Scheme::Dark, slint::PhysicalSize::new(1280, 240));
    settle(&mut drawn);
    let close = WORDS.phrase(Phrase::Close);
    let heading = WORDS.phrase(Phrase::Invites);
    let place = |drawn: &Drawn| {
        // The heading line's title is the topmost of the two: the page's own heading scrolls with it.
        let titles = all(drawn, AccessibleRole::Text, &heading);
        let title = titles.iter().map(|found| found.at).min_by(|a, b| a.y.total_cmp(&b.y)).expect("the title");
        let close = control(drawn, AccessibleRole::Button, &close).at;
        let table = control(drawn, AccessibleRole::Table, &heading).at;
        (title, close, table)
    };
    let before = place(&drawn);
    drawn.shown.component().window().dispatch_event(WindowEvent::PointerScrolled {
        position: LogicalPosition::new(900.0, 200.0),
        delta_x: 0.0,
        delta_y: -120.0,
    });
    settle(&mut drawn);
    let after = place(&drawn);
    assert!(after.2.y < before.2.y, "the page scrolled: {:?} then {:?}", before.2, after.2);
    assert_eq!((before.0, before.1), (after.0, after.1), "the heading line and Close stay");
}

/// Every element of `role` the window shows inside `area`'s box, by name.
fn inside(drawn: &Drawn, area: &crate::common::Found, role: AccessibleRole) -> Vec<String> {
    let (top, bottom) = (area.at.y - 0.5, area.at.y + area.size.height + 0.5);
    let (left, right) = (area.at.x - 0.5, area.at.x + area.size.width + 0.5);
    ui::headless::laid(drawn.shown.component())
        .into_iter()
        .filter(|(element, _)| element.accessible_role() == Some(role))
        .filter_map(|(element, corner)| {
            let (x, y) = corner.unwrap_or_default();
            let (at, size) = (element.absolute_position(), element.size());
            let (x, y) = (x + at.x, y + at.y);
            let within =
                size.width > 0.0 && x >= left && y >= top && x + size.width <= right && y + size.height <= bottom;
            within.then(|| element.accessible_label().unwrap_or_default().to_string())
        })
        .collect()
}

#[test]
fn a_switch_and_a_slider_say_what_the_model_holds_until_the_model_takes_a_press() {
    let mut drawn = tall(gated_voice_settings());
    let (echo, gate) = (WORDS.phrase(Phrase::EchoCancellation), WORDS.phrase(Phrase::GateThreshold));
    let on = |drawn: &Drawn| control(drawn, AccessibleRole::Switch, &echo).element.accessible_checked();
    let level = |drawn: &Drawn| control(drawn, AccessibleRole::Slider, &gate).element.accessible_value();
    let (was_on, was_at) = (on(&drawn), level(&drawn));
    assert_eq!(was_on, Some(true));
    control(&drawn, AccessibleRole::Switch, &echo).element.invoke_accessible_default_action();
    control(&drawn, AccessibleRole::Slider, &gate).element.invoke_accessible_increment_action();
    drop(drawn.draw());
    assert_eq!(
        (on(&drawn), level(&drawn)),
        (was_on, was_at.clone()),
        "a press only asks: they say what the model holds"
    );
    settle(&mut drawn);
    assert_eq!(on(&drawn), Some(false), "and the model's new state once it takes it");
    assert_ne!(level(&drawn), was_at);
    control(&drawn, AccessibleRole::Switch, &echo).element.invoke_accessible_default_action();
    settle(&mut drawn);
    assert_eq!(on(&drawn), Some(true), "each time, not only the first");
}

#[test]
fn each_notice_a_person_may_put_away_has_its_own_cross_and_offers_nothing_else() {
    let mut window = voice_settings();
    let sentences = [
        Sentence::SoundGone { was: "Headset".into(), now: Some("Default".into()) },
        Sentence::Said("The speaker would not play.".into()),
    ];
    for (subject, said) in [screens::Subject::Microphone, screens::Subject::Speaker].into_iter().zip(&sentences) {
        let _ = window.update(WindowMessage::Probed(screens::ProbeHeard::Notice(subject, said.clone())), now());
    }
    let mut drawn = tall(window);
    let [first_said, second_said] = sentences.map(|said| WORDS.say(&said));
    let dismiss = WORDS.phrase(Phrase::Dismiss);
    for said in [&first_said, &second_said] {
        let notice = control(&drawn, AccessibleRole::Text, said);
        assert_eq!(inside(&drawn, &notice, AccessibleRole::Button), [dismiss.to_string()], "{said}");
    }
    let notice = control(&drawn, AccessibleRole::Text, &first_said);
    crate::common::control_in(&drawn, &notice, AccessibleRole::Button, &dismiss)
        .element
        .invoke_accessible_default_action();
    settle(&mut drawn);
    assert!(!shows(&drawn, AccessibleRole::Text, &first_said), "the one put away goes");
    let notice = control(&drawn, AccessibleRole::Text, &second_said);
    crate::common::control_in(&drawn, &notice, AccessibleRole::Button, &dismiss)
        .element
        .invoke_accessible_default_action();
    settle(&mut drawn);
    assert!(!shows(&drawn, AccessibleRole::Text, &second_said), "and the cross left in its place puts away its own");
    assert!(!shows(&drawn, AccessibleRole::Button, &dismiss), "no cross is left behind");
}

#[test]
fn a_cross_taken_by_the_keyboard_leaves_the_keyboard_a_way_on() {
    let mut window = voice_settings();
    let said = Sentence::SoundGone { was: "Headset".into(), now: Some("Default".into()) };
    let _ =
        window.update(WindowMessage::Probed(screens::ProbeHeard::Notice(screens::Subject::Microphone, said)), now());
    let mut drawn = tall(window);
    let dismiss = WORDS.phrase(Phrase::Dismiss);
    let on_cross = |drawn: &Drawn| crate::common::focus_on(drawn, AccessibleRole::Button, &dismiss);
    let mut reached = false;
    for _ in 0..120 {
        key(&drawn, Key::Tab);
        if on_cross(&drawn) {
            reached = true;
            break;
        }
    }
    assert!(reached, "Tab reaches the cross");
    key(&drawn, Key::Return);
    settle(&mut drawn);
    assert!(!shows(&drawn, AccessibleRole::Button, &dismiss), "Enter put it away");
    key(&drawn, Key::Tab);
    let next = ui::headless::focused(drawn.shown.component());
    assert!(next.is_some(), "Tab still moves through the page after its control went");
}

#[test]
fn a_tooltip_names_its_control_at_once_and_goes_when_the_pointer_leaves() {
    let drawn = shown(listed(voices()));
    let name = WORDS.phrase(Phrase::HideMembers);
    let tip = |drawn: &Drawn| {
        slint::platform::update_timers_and_animations();
        drop(drawn.draw());
        shows(drawn, AccessibleRole::Text, &name)
    };
    assert!(!tip(&drawn), "no tip at rest");
    let button = control(&drawn, AccessibleRole::Button, &name);
    hover(&drawn, button.centre);
    assert!(tip(&drawn), "its name shows with no delay: {:#?}", crate::common::labels(&drawn));
    hover(&drawn, LogicalPosition::new(600.0, 500.0));
    assert!(!tip(&drawn), "and goes with the pointer");
}

#[test]
fn a_buttons_tooltip_goes_once_it_is_pressed_and_shows_again_only_after_the_pointer_left() {
    let drawn = shown(listed(voices()));
    let name = WORDS.phrase(Phrase::HideMembers);
    let tip = |drawn: &Drawn| {
        slint::platform::update_timers_and_animations();
        drop(drawn.draw());
        shows(drawn, AccessibleRole::Text, &name)
    };
    let button = control(&drawn, AccessibleRole::Button, &name);
    hover(&drawn, button.centre);
    assert!(tip(&drawn), "its name shows under the pointer");
    click(&drawn, button.centre);
    assert!(!tip(&drawn), "pressed, it goes: what the press opens lies over it");
    hover(&drawn, LogicalPosition::new(button.centre.x + 1.0, button.centre.y));
    assert!(!tip(&drawn), "and stays away while the pointer stays");
    hover(&drawn, LogicalPosition::new(600.0, 500.0));
    hover(&drawn, button.centre);
    assert!(tip(&drawn), "the pointer left and came back: it shows again");
}

#[test]
fn audio_controls_alone_say_no_one_else_is_there_and_with_others_say_only_their_sounds() {
    let empty = WORDS.phrase(Phrase::AudioControlsEmpty);
    let opened = |names: &[&str]| {
        let mut window = call(names);
        let id = first(&window);
        tell(&mut window, id, PlaceMessage::Call(CallMessage::AudioControls));
        shown(window)
    };
    // "Ada" is this account, alone in the call.
    let alone = opened(&["Ada"]);
    assert!(shows(&alone, AccessibleRole::Text, &empty), "{:#?}", crate::common::labels(&alone));
    assert!(!shows(&alone, AccessibleRole::Button, &WORDS.phrase(Phrase::MuteForMe)), "and nothing to mute");
    let with_bo = opened(&["Ada", "Bo"]);
    assert!(shows(&with_bo, AccessibleRole::Slider, "Bo"));
    assert!(!shows(&with_bo, AccessibleRole::Text, &empty), "a screen reader is not told no one is there");
}

#[test]
fn tab_rings_a_control_and_a_click_does_not() {
    let ring = design::Palette::new(design::Scheme::Dark).color(design::Role::Focus).rgb;
    let name = WORDS.phrase(Phrase::HideMembers);
    let ringed = |drawn: &Drawn| {
        let button = control(drawn, AccessibleRole::Button, &name);
        let (frame, width) = (drawn.draw(), crate::common::SIZE.width as usize);
        let reach = design::FOCUS_RING.ceil() as usize;
        let (x0, y0) = ((button.at.x as usize).saturating_sub(reach), (button.at.y as usize).saturating_sub(reach));
        let (x1, y1) = (
            button.at.x as usize + button.size.width as usize + reach,
            button.at.y as usize + button.size.height as usize + reach,
        );
        (y0..y1)
            .flat_map(|y| (x0..x1).map(move |x| y * width + x))
            .filter(|at| {
                let pixel = frame[*at];
                pixel.r.abs_diff(ring.r) <= 8 && pixel.g.abs_diff(ring.g) <= 8 && pixel.b.abs_diff(ring.b) <= 8
            })
            .count()
    };
    let drawn = shown(listed(voices()));
    crate::common::click(&drawn, control(&drawn, AccessibleRole::Button, &name).centre);
    assert!(!said(&drawn).is_empty(), "the click pressed it");
    assert_eq!(ringed(&drawn), 0, "a click leaves no ring");
    let drawn = shown(listed(voices()));
    let mut reached = false;
    for _ in 0..120 {
        key(&drawn, Key::Tab);
        if crate::common::focus_on(&drawn, AccessibleRole::Button, &name) {
            reached = true;
            break;
        }
    }
    assert!(reached, "Tab reaches it");
    assert!(ringed(&drawn) > 0, "and rings it");
}

/// `window` drawn in `scheme` at `size`, settled.
pub(crate) fn drawn_at(window: Window, scheme: design::Scheme, size: slint::PhysicalSize) -> Drawn {
    let mut drawn = Drawn::new(window, scheme, size);
    settle(&mut drawn);
    drawn
}

/// `window` drawn in `scheme` at the suite's size, settled.
pub(crate) fn drawn_in(window: Window, scheme: design::Scheme) -> Drawn {
    drawn_at(window, scheme, crate::common::SIZE)
}

/// The reference `{name}-{scheme}` of each scheme is that scheme's `cells`, side by side.
pub(crate) fn row_of(name: &str, cells: impl Fn(design::Scheme) -> Vec<ui::refs::Frame>) {
    for scheme in design::Scheme::ALL {
        ui::refs::assert(&format!("{name}-{scheme:?}").to_lowercase(), &crate::common::side_by_side(&cells(scheme)));
    }
}

/// The reference `{name}-{scheme}` of each scheme is that scheme's `cells`, one under the other.
pub(crate) fn column_of(name: &str, cells: impl Fn(design::Scheme) -> Vec<ui::refs::Frame>) {
    for scheme in design::Scheme::ALL {
        ui::refs::assert(&format!("{name}-{scheme:?}").to_lowercase(), &crate::common::stacked(&cells(scheme)));
    }
}

/// The nearest element around `found` that is, or inherits, the component `name`, with its box in the window.
pub(crate) fn within(drawn: &Drawn, found: &Found, name: &str) -> Found {
    ui::headless::shown_elements(drawn)
        .into_iter()
        .filter(|around| ui::headless::is_a(&around.element, name) && found.inside(around))
        .min_by(|a, b| (a.size.width * a.size.height).total_cmp(&(b.size.width * b.size.height)))
        .unwrap_or_else(|| panic!("no {name} around {:?}", found.element.accessible_label()))
}

/// The pointer moved to `at` and pressed there, held down.
pub(crate) fn pressing(drawn: &Drawn, at: LogicalPosition) {
    let window = drawn.shown.component().window();
    window.dispatch_event(WindowEvent::PointerMoved { position: at });
    window.dispatch_event(WindowEvent::PointerPressed { position: at, button: PointerEventButton::Left });
}

/// The pointer let go where it is pressed, and moved off the window.
pub(crate) fn let_go(drawn: &Drawn, at: LogicalPosition) {
    let window = drawn.shown.component().window();
    window.dispatch_event(WindowEvent::PointerReleased { position: at, button: PointerEventButton::Left });
    window.dispatch_event(WindowEvent::PointerExited);
}

/// Tab pressed until the keyboard is on the control of `role` named `label`.
pub(crate) fn tab_to(drawn: &Drawn, role: AccessibleRole, label: &str) {
    // At least one Tab: a control focused as its screen showed has no ring until the keyboard comes to it.
    for _ in 0..80 {
        key(drawn, Key::Tab);
        // A popup's elements are placed in their popup, which `focus_on` does not add: the name heard settles it there.
        let heard = ui::headless::announced(drawn.shown.component()).is_some_and(|said| said == label);
        if crate::common::focus_on(drawn, role, label) || heard {
            return;
        }
    }
    panic!("Tab never reaches {role:?} {label:?}");
}

/// The control of `role` named `label` idle, under the pointer, pressed and reached by Tab, each cut with `margin`.
pub(crate) fn pointer_states(drawn: &Drawn, role: AccessibleRole, label: &str, margin: f32) -> Vec<ui::refs::Frame> {
    let found = control(drawn, role, label);
    let idle = cropped(drawn, &found, margin);
    hover(drawn, found.centre);
    let hovered = cropped(drawn, &found, margin);
    pressing(drawn, found.centre);
    let pressed = cropped(drawn, &found, margin);
    let_go(drawn, LogicalPosition::new(-10.0, -10.0));
    drop(said(drawn));
    tab_to(drawn, role, label);
    let tabbed = cropped(drawn, &control(drawn, role, label), margin);
    vec![idle, hovered, pressed, tabbed]
}

/// The servers `names` remembered with Ada's account and signed in, the first open.
fn servers_named(names: &[&str]) -> Window {
    let rows = names
        .iter()
        .enumerate()
        .map(|(n, name)| screens::Opening::Account(harness::server(&format!("s{n}.example.invalid"), name), ADA.into()))
        .collect();
    let (mut window, _) = Window::launch(rows, None, std::time::Instant::now());
    for at in 0..names.len() {
        let id = window.places()[at].id();
        tell(&mut window, id, harness::flow(harness::token()));
        tell(&mut window, id, harness::flow(harness::accepted(proto::rules::Grants::default())));
    }
    window
}

#[test]
fn a_servers_letters_in_each_script_are_the_references() {
    let scripts = [("latin", "Ada Lovelace"), ("greek", "Ελένη Παπά"), ("accent", "e\u{301}lan vital")];
    let names = scripts.map(|(_, name)| name);
    for (script, name) in scripts {
        row_of(&format!("server-letters-{script}"), |scheme| {
            let drawn = drawn_in(servers_named(&names), scheme);
            let tile = all_of(&drawn, AccessibleRole::ListItem)
                .into_iter()
                .find(|tile| tile.element.accessible_label().is_some_and(|said| said.starts_with(name)))
                .unwrap_or_else(|| panic!("{name}'s tile: {:#?}", crate::common::labels(&drawn)));
            vec![cropped(&drawn, &tile, 4.0)]
        });
    }
}

/// #general with Ada's own card open from her bar, grace away, Bo not to be disturbed and mira offline.
fn statuses() -> Window {
    let clock = harness::Clock(std::time::Instant::now());
    let (mut window, owls) = harness::chatting(&clock);
    harness::people_listed_as(&mut window, &clock, owls, proto::status::Shown::Offline, &[]);
    let shown = vec![
        (harness::member("grace"), proto::status::Shown::Away.into()),
        (harness::member("bo"), proto::status::Shown::DoNotDisturb.into()),
    ];
    harness::tell(
        &mut window,
        &clock,
        owls,
        PlaceMessage::People(screens::PeopleMessage::Presence { generation: 6, shown }),
    );
    let me = window.open().and_then(|place| place.me().cloned()).expect("signed in");
    let _ = window.update(WindowMessage::Person(owls, me, screens::PersonFrom::AccountBar), now());
    window
}

#[test]
fn every_status_dot_is_the_reference() {
    // The statuses as they stand, and the members' faces, each in a reference of cells as tall as one another.
    let drawn_open = |scheme| {
        let mut drawn = drawn_in(statuses(), scheme);
        let card = control(&drawn, AccessibleRole::Groupbox, "Ada");
        let row = all_of(&drawn, AccessibleRole::ListItem)
            .into_iter()
            .find(|row| row.inside(&card) && row.element.accessible_expandable() == Some(true))
            .expect("the card's status row");
        click(&drawn, row.centre);
        settle(&mut drawn);
        drawn
    };
    row_of("status-dots", |scheme| {
        let drawn = drawn_open(scheme);
        let menu = all(&drawn, AccessibleRole::Groupbox, "Ada")
            .into_iter()
            .find(|found| (found.size.width - design::STATUS_MENU_WIDTH).abs() < 0.5)
            .expect("the statuses beside the card");
        for word in ["Online", "Idle", "Do not disturb", "Invisible"] {
            control_in(&drawn, &menu, AccessibleRole::ListItem, word);
        }
        vec![cropped(&drawn, &menu, 0.0)]
    });
    row_of("status-dots-members", |scheme| {
        let drawn = drawn_open(scheme);
        let members = control(&drawn, AccessibleRole::List, "Members");
        ["Ada", "Bo", "grace", "mira"]
            .iter()
            .map(|name| cropped(&drawn, &control_in(&drawn, &members, AccessibleRole::Image, name), 4.0))
            .collect()
    });
}

#[test]
fn a_row_in_each_state_is_the_reference() {
    row_of("row", |scheme| {
        let clock = harness::Clock(std::time::Instant::now());
        let drawn = drawn_in(harness::chatting(&clock).0, scheme);
        let cell = |label: &str| cropped(&drawn, &control(&drawn, AccessibleRole::ListItem, label), 2.0);
        let (idle, current) = (cell("Lounge"), cell("general"));
        hover(&drawn, control(&drawn, AccessibleRole::ListItem, "Lounge").centre);
        let hovered = cell("Lounge");
        pressing(&drawn, control(&drawn, AccessibleRole::ListItem, "Lounge").centre);
        let pressed = cell("Lounge");
        let_go(&drawn, LogicalPosition::new(-10.0, -10.0));
        hover(&drawn, control(&drawn, AccessibleRole::ListItem, "general").centre);
        let current_hovered = cell("general");
        vec![idle, hovered, pressed, current, current_hovered]
    });
}

#[test]
fn the_tooltip_is_the_reference() {
    let drawn = drawn_in(listed(voices()), design::Scheme::Dark);
    let button = control(&drawn, AccessibleRole::Button, &WORDS.phrase(Phrase::HideMembers));
    hover(&drawn, button.centre);
    ui::headless::wait(crate::common::PAST_TOOLTIP_DELAY);
    // Slint's tooltip shows in a popup its testing backend does not walk, so the box is the room beside the button.
    let right = button.at.x + button.size.width + 8.0;
    let at = slint::LogicalPosition::new(right - 220.0, button.at.y - 8.0);
    let tip = ui::headless::Found { at, size: slint::LogicalSize::new(220.0, 90.0), ..button };
    ui::refs::assert("tooltip-dark", &cropped(&drawn, &tip, 0.0));
}

#[test]
fn every_update_notice_is_the_reference() {
    row_of("update-notice", |scheme| {
        vec![
            updated(listed(voices()), UpdateMessage::Progress(Percent::new(64))),
            updated(listed(voices()), UpdateMessage::Placed),
            updated(in_voice(), UpdateMessage::Placed),
            updated(listed(voices()), UpdateMessage::NotPlaced),
        ]
        .into_iter()
        .map(|window| {
            let notice = window.update_notice().expect("a notice");
            let drawn = drawn_in(window, scheme);
            let said = control(&drawn, AccessibleRole::Text, &WORDS.phrase(notice.phrase()));
            cropped(&drawn, &within(&drawn, &said, "UpdateCard"), 4.0)
        })
        .collect()
    });
}

#[test]
fn every_toast_is_the_reference() {
    column_of("toast", |scheme| {
        let mut plain = call(&["Ada Lovelace", "Grace Hopper"]);
        let id = first(&plain);
        let _ = plain.update(WindowMessage::Pick(id, screens::Pick::Copy), now());
        let _ = plain.update(WindowMessage::Copied(Ok(())), now());
        let mut elsewhere = call(&["Ada Lovelace", "Bo"]);
        let id = first(&elsewhere);
        let books = elsewhere.places()[1].id();
        let _ = elsewhere.update(WindowMessage::Open(books), now());
        let end = screens::End::Closed(Some(proto::chatkord_v1::CloseReason::TakenOut));
        tell(&mut elsewhere, id, PlaceMessage::Call(CallMessage::Room(screens::RoomEvent::Ended(end))));
        [plain, elsewhere]
            .into_iter()
            .map(|window| {
                let toast = WORDS.say(window.toast().expect("a toast").said());
                let drawn = drawn_in(window, scheme);
                let pill = control(&drawn, AccessibleRole::Button, &toast);
                cropped(&drawn, &pill, 14.0)
            })
            .collect()
    });
}

#[test]
fn every_state_line_is_the_reference() {
    column_of("state-line", |scheme| {
        let mut lost = listed(voices());
        let id = first(&lost);
        let ended = terms::Ended { silent: true, ..terms::Ended::default() };
        tell(&mut lost, id, PlaceMessage::Session(screens::SessionMessage::Disconnected(ended)));
        let mut held = in_voice();
        let me = held.open().and_then(|place| place.me().cloned()).expect("signed in");
        tell(
            &mut held,
            id,
            PlaceMessage::Call(CallMessage::Room(screens::RoomEvent::Held {
                user_id: me,
                held: choices::Held { muted: true, deafened: false },
            })),
        );
        [(lost, "Connection to"), (held, "An admin")]
            .into_iter()
            .map(|(window, start)| {
                let drawn = drawn_in(window, scheme);
                let line = crate::common::every(&drawn, AccessibleRole::Text)
                    .into_iter()
                    .find(|found| found.element.accessible_label().is_some_and(|said| said.starts_with(start)))
                    .unwrap_or_else(|| panic!("{start}: {:#?}", crate::common::labels(&drawn)));
                cropped(&drawn, &line, 0.0)
            })
            .collect()
    });
}

#[test]
fn every_callout_is_the_reference() {
    column_of("callout", |scheme| {
        let mut forgot = crate::door::previewed(None);
        crate::door::told(
            &mut forgot,
            [
                screens::Message::Submit,
                screens::Message::Username("Ada".into()),
                screens::Message::Password(terms::Secret::new("not it".into())),
                screens::Message::Submit,
                screens::Message::Reported(screens::Heard::Flow(screens::Report::Refused(screens::Refusal {
                    code: proto::chatkord_v1::ErrorCode::Unauthenticated,
                }))),
                screens::Message::Forgot,
            ],
        );
        [(crate::door::unvouched(), WORDS.phrase(Phrase::SelfSigned).to_string()), (forgot, String::new())]
            .into_iter()
            .map(|(window, text)| {
                let drawn = drawn_in(window, scheme);
                let said = if text.is_empty() {
                    crate::common::every(&drawn, AccessibleRole::Text)
                        .into_iter()
                        .find(|found| {
                            found.element.accessible_label().is_some_and(|said| said.starts_with("Only the owner"))
                        })
                        .unwrap_or_else(|| {
                            panic!("the forgotten password's callout: {:#?}", crate::common::labels(&drawn))
                        })
                } else {
                    control(&drawn, AccessibleRole::Text, &text)
                };
                cropped(&drawn, &within(&drawn, &said, "Callout"), 4.0)
            })
            .collect()
    });
}

#[test]
fn a_fields_refusal_and_its_help_are_the_reference() {
    column_of("field-message", |scheme| {
        let mut wrong = crate::door::previewed(None);
        crate::door::told(
            &mut wrong,
            [
                screens::Message::Submit,
                screens::Message::Username("Ada".into()),
                screens::Message::Password(terms::Secret::new("not it".into())),
                screens::Message::Submit,
                screens::Message::Reported(screens::Heard::Flow(screens::Report::Refused(screens::Refusal {
                    code: proto::chatkord_v1::ErrorCode::Unauthenticated,
                }))),
            ],
        );
        let drawn = drawn_in(wrong, scheme);
        let refused = crate::common::every(&drawn, AccessibleRole::Text)
            .into_iter()
            .find(|found| found.element.accessible_label().is_some_and(|said| said.starts_with("That username")))
            .unwrap_or_else(|| panic!("the refusal: {:#?}", crate::common::labels(&drawn)));
        let refusal = cropped(&drawn, &refused, 6.0);
        let drawn = drawn_in(crate::door::creating("Ada", "evening games", "evening games"), scheme);
        let help = crate::common::every(&drawn, AccessibleRole::Text)
            .into_iter()
            .find(|found| found.element.accessible_label().is_some_and(|said| said.ends_with("to go")))
            .unwrap_or_else(|| panic!("the help: {:#?}", crate::common::labels(&drawn)));
        let help = cropped(&drawn, &help, 6.0);
        vec![refusal, help]
    });
}

/// Night Owls in a call, Book club opened and its sign-in not reached for eleven seconds.
pub(crate) fn not_answering() -> Window {
    let mut window = launched(1);
    let books = window.places()[1].id();
    let _ = window.update(WindowMessage::Open(books), now());
    tell(&mut window, books, harness::flow(harness::token()));
    let later = screens::Moment { now: std::time::Instant::now() + Duration::from_secs(11), ..now() };
    let lost = harness::flow(screens::Report::Unreached(terms::LinkError::Timeout));
    let _ = window.update(WindowMessage::At(books, lost), later);
    window
}

/// #general's search for "dice" not answered.
fn search_failed() -> Window {
    let clock = harness::Clock(std::time::Instant::now());
    let (mut window, owls) = harness::chatting(&clock);
    harness::every_switch_on(&mut window, &clock, owls);
    tell(&mut window, owls, PlaceMessage::Search(screens::SearchMessage::Type("dice".into())));
    tell(&mut window, owls, PlaceMessage::Search(screens::SearchMessage::Run));
    let query = chat::Fields { words: "dice".into(), ..chat::Fields::default() };
    let page = Err(terms::LinkError::Timeout);
    tell(
        &mut window,
        owls,
        PlaceMessage::Search(screens::SearchMessage::Answered { query: Box::new(query), before: None, page }),
    );
    window
}

#[test]
fn a_status_slate_is_an_icon_a_title_a_line_and_its_buttons() {
    row_of("status-slate", |scheme| {
        [
            (crate::door::opening(), "Connecting to Book club"),
            (not_answering(), "Book club isn"),
            (search_failed(), "Search didn"),
        ]
        .into_iter()
        .map(|(window, title)| {
            let drawn = drawn_in(window, scheme);
            let said = crate::common::every(&drawn, AccessibleRole::Text)
                .into_iter()
                .find(|found| found.element.accessible_label().is_some_and(|said| said.starts_with(title)))
                .unwrap_or_else(|| panic!("{title}: {:#?}", crate::common::labels(&drawn)));
            cropped(&drawn, &within(&drawn, &said, "StatusSlate"), 0.0)
        })
        .chain(std::iter::once(folded_lost(scheme)))
        .collect()
    });
}

/// Night Owls lost in a window too narrow for its channels beside the content: its panel offers to show them.
fn folded_lost(scheme: design::Scheme) -> ui::refs::Frame {
    let clock = harness::Clock(std::time::Instant::now());
    let (mut window, owls) = harness::chatting(&clock);
    let ended = terms::Ended { silent: true, ..terms::Ended::default() };
    tell(&mut window, owls, PlaceMessage::Session(screens::SessionMessage::Disconnected(ended)));
    let drawn = drawn_at(window, scheme, slint::PhysicalSize::new(560, 600));
    let offer = control(&drawn, AccessibleRole::Button, &WORDS.phrase(Phrase::ShowChannels));
    cropped(&drawn, &within(&drawn, &offer, "StatusSlate"), 0.0)
}

/// The new channel's dialog: its track of choices, the kind of channel.
fn make_channel_dialog() -> Window {
    let (mut window, id) = owner();
    let _ = window.update(WindowMessage::CreateChannel(id), now());
    window
}

#[test]
fn a_choice_in_each_state_is_the_reference() {
    row_of("choice", |scheme| {
        let label = WORDS.phrase(Phrase::KindOfChannel);
        let drawn = drawn_in(make_channel_dialog(), scheme);
        let group = control(&drawn, AccessibleRole::Groupbox, &label);
        let track = |drawn: &Drawn| cropped(drawn, &group, 4.0);
        let inside = |found: &Found| {
            found.centre.x > group.at.x
                && found.centre.x < group.at.x + group.size.width
                && found.centre.y > group.at.y
                && found.centre.y < group.at.y + group.size.height
        };
        let other = all_of(&drawn, AccessibleRole::RadioButton)
            .into_iter()
            .find(|found| inside(found) && found.element.accessible_checked() == Some(false))
            .expect("a choice not chosen");
        let idle = track(&drawn);
        hover(&drawn, other.centre);
        let hovered = track(&drawn);
        pressing(&drawn, other.centre);
        vec![idle, hovered, track(&drawn)]
    });
}

/// `window` in `scheme`, tall enough for the whole of the voice settings.
fn tall_in(window: Window, scheme: design::Scheme) -> Drawn {
    drawn_at(window, scheme, slint::PhysicalSize::new(crate::common::SIZE.width, 1400))
}

/// The invites page listing `listed`.
fn invites_listing(listed: Vec<proto::chatkord_v1::InviteSummary>) -> Window {
    let (mut window, id) = owner();
    let _ = window.update(WindowMessage::Pick(id, screens::Pick::Page(screens::Page::Overview)), now());
    tell(&mut window, id, PlaceMessage::Page(PageMessage::Settings(screens::Page::Invites)));
    tell(&mut window, id, PlaceMessage::Page(PageMessage::Invites(Ok(listed))));
    window
}

#[test]
fn a_settings_page_with_rows_and_without_is_the_reference() {
    row_of("settings", |scheme| {
        [invites_page(), invites_listing(Vec::new())]
            .into_iter()
            .map(|window| {
                let drawn = drawn_at(window, scheme, slint::PhysicalSize::new(960, 480));
                cropped(&drawn, &crate::common::stage(&drawn), 0.0)
            })
            .collect()
    });
}

#[test]
fn the_settings_groups_are_the_reference() {
    for scheme in design::Scheme::ALL {
        let drawn = tall_in(voice_settings(), scheme);
        let part = Part::control(AccessibleRole::Groupbox, "Your account")
            .span(Part::control(AccessibleRole::Groupbox, "App settings"));
        drawn.matches_part(&part, &format!("settings-groups-{scheme:?}").to_lowercase());
    }
}

/// A switch's row: its words before it and the switch, `switch` the switch.
fn switch_row(drawn: &Drawn, switch: &Found) -> ui::refs::Frame {
    cropped(drawn, &within(drawn, switch, "SettingsRow"), 4.0)
}

#[test]
fn a_switch_off_and_on_is_the_reference() {
    row_of("switch", |scheme| {
        let echo = |echo| {
            let drawn = tall_in(
                voice_settings_with(choices::VoiceProcessing { echo, ..choices::VoiceProcessing::default() }),
                scheme,
            );
            switch_row(&drawn, &control(&drawn, AccessibleRole::Switch, "Echo cancellation"))
        };
        vec![echo(choices::EchoCancellation::Off), echo(choices::EchoCancellation::On)]
    });
}

#[test]
fn a_slider_at_each_end_and_between_is_the_reference() {
    row_of("slider", |scheme| {
        [-20, -4, 20]
            .into_iter()
            .map(|db| {
                let drawn = tall_in(
                    voice_settings_with(choices::VoiceProcessing {
                        automatic_gain: choices::AutomaticGain::Off,
                        volume: choices::InputGain::new(db).expect("a gain"),
                        ..choices::VoiceProcessing::default()
                    }),
                    scheme,
                );
                let slider = control(&drawn, AccessibleRole::Slider, &WORDS.phrase(Phrase::InputVolume));
                cropped(&drawn, &within(&drawn, &slider, "SettingsRow"), 4.0)
            })
            .collect()
    });
}

#[test]
fn a_level_bar_at_each_end_and_between_is_the_reference() {
    row_of("level-bar", |scheme| {
        [-90, -30, 0]
            .into_iter()
            .map(|db| {
                let mut window = voice_settings();
                let _ = window.update(WindowMessage::Probed(screens::ProbeHeard::Loudness(db)), now());
                let drawn = tall_in(window, scheme);
                let test = control(&drawn, AccessibleRole::Button, "Start mic test");
                cropped(&drawn, &within(&drawn, &test, "MicTestPart"), 4.0)
            })
            .collect()
    });
}

#[test]
fn audio_controls_with_others_and_alone_are_the_reference() {
    // With others and alone apart: the two are of different heights, and a row would pad the shorter.
    let open = |names: &[&str], scheme| {
        let mut window = call(names);
        let id = first(&window);
        tell(&mut window, id, PlaceMessage::Call(CallMessage::AudioControls));
        let drawn = drawn_in(window, scheme);
        let heading = control(&drawn, AccessibleRole::Text, &WORDS.phrase(Phrase::AudioControls));
        cropped(&drawn, &within(&drawn, &heading, "Popover"), 8.0)
    };
    row_of("audio-controls", |scheme| vec![open(&["Ada Lovelace", "Bo", "Grace"], scheme)]);
    row_of("audio-controls-alone", |scheme| vec![open(&["Ada"], scheme)]);
}

/// #general with `body` said in it by Bo.
fn saying(body: &str) -> Window {
    let clock = harness::Clock(std::time::Instant::now());
    let (mut window, owls) = harness::chatting(&clock);
    harness::people_listed(&mut window, &clock, owls);
    harness::tell(&mut window, &clock, owls, harness::told(harness::said(2, 6, "bo", body)));
    window
}

#[test]
fn text_in_two_scripts_and_emoji_are_the_references() {
    for (name, body) in [("text", "Σύνδεση στον διακομιστή. Sign in, Aa 123"), ("emoji", "Καλημέρα 🙂👍🏽🥰 ok")]
    {
        for scheme in design::Scheme::ALL {
            let drawn = drawn_in(saying(body), scheme);
            drawn
                .matches_part(&Part::control(AccessibleRole::Text, body), &format!("{name}-{scheme:?}").to_lowercase());
        }
    }
}

#[test]
fn buttons_in_each_state_are_the_references() {
    let button = AccessibleRole::Button;
    row_of("button-primary", |scheme| {
        let proceed = WORDS.phrase(Phrase::Continue).to_string();
        let mut drawn = drawn_in(crate::door::first_run(), scheme);
        let disabled = cropped(&drawn, &control(&drawn, button, &proceed), 8.0);
        crate::door::go(&mut drawn, [screens::Message::Where("books.example.invalid".into())]);
        let mut cells = pointer_states(&drawn, button, &proceed, 8.0);
        let tabbed = cells.pop().expect("four states");
        crate::door::go(&mut drawn, [screens::Message::Submit]);
        let loading = cropped(&drawn, &control(&drawn, button, &proceed), 8.0);
        cells.extend([disabled, loading, tabbed]);
        cells
    });
    row_of("button-secondary", |scheme| {
        let drawn = drawn_in(crate::door::previewed(crate::door::works()), scheme);
        pointer_states(&drawn, button, &WORDS.phrase(Phrase::Back), 8.0)
    });
    row_of("button-danger", |scheme| {
        let mut window = listed(voices());
        let id = first(&window);
        let _ = window.update(WindowMessage::Pick(id, screens::Pick::Remove), now());
        let drawn = drawn_in(window, scheme);
        pointer_states(&drawn, button, &WORDS.say(&Sentence::RemoveAction("Night Owls".into())), 8.0)
    });
    row_of("button-ghost", |scheme| {
        let clock = harness::Clock(std::time::Instant::now());
        let drawn = drawn_in(harness::chatting(&clock).0, scheme);
        pointer_states(&drawn, button, "Pinned messages", 8.0)
    });
    row_of("button-link", |scheme| {
        let drawn = drawn_in(crate::door::first_run(), scheme);
        pointer_states(&drawn, button, &WORDS.phrase(Phrase::ReportAskLink), 8.0)
    });
}

/// The field named `label`, cut with room for its ring.
fn field(drawn: &Drawn, label: &str) -> ui::refs::Frame {
    cropped(drawn, &control(drawn, AccessibleRole::TextInput, label), 8.0)
}

/// The door's sign-in at Book club, with nothing typed.
fn signing_in() -> Window {
    let mut window = crate::door::previewed(None);
    crate::door::told(&mut window, [screens::Message::Submit]);
    window
}

#[test]
fn a_plain_field_in_each_state_is_the_reference() {
    row_of("input-plain", |scheme| {
        let label = WORDS.phrase(Phrase::WhereLabel).to_string();
        let mut drawn = drawn_in(crate::door::first_run(), scheme);
        let focused = field(&drawn, &label);
        key(&drawn, Key::Tab);
        let idle = field(&drawn, &label);
        hover(&drawn, control(&drawn, AccessibleRole::TextInput, &label).centre);
        let hovered = field(&drawn, &label);
        drawn.shown.component().window().dispatch_event(WindowEvent::PointerExited);
        crate::door::go(&mut drawn, [screens::Message::Where("Ada Lovelace".into())]);
        let filled = field(&drawn, &label);
        crate::door::go(&mut drawn, [screens::Message::Submit]);
        let looking = field(&drawn, &label);
        let refused = field(
            &drawn_in(crate::door::creating("Ada Lovelace", "evening games", "evening game"), scheme),
            "Username",
        );
        vec![idle, hovered, filled, focused, refused, looking]
    });
}

#[test]
fn a_secret_field_in_each_state_is_the_reference() {
    row_of("input-secret", |scheme| {
        let mut new_password = signing_in();
        let standing = screens::Standing { must_change: true, ..harness::standing_as(ADA) };
        crate::door::told(
            &mut new_password,
            [
                screens::Message::Username("Ada".into()),
                screens::Message::Password(terms::Secret::new("river-copper-lamp-42".into())),
                screens::Message::Submit,
                screens::Message::Reported(screens::Heard::Flow(screens::Report::Accepted {
                    token: None,
                    named: None,
                    standing,
                })),
            ],
        );
        let drawn = drawn_in(new_password, scheme);
        let (focused, idle) = (field(&drawn, "New password"), field(&drawn, "New password again"));
        let drawn = drawn_in(crate::door::creating("Ada", crate::door::PASSWORD, crate::door::PASSWORD), scheme);
        let filled = field(&drawn, "Password");
        let password = control(&drawn, AccessibleRole::TextInput, "Password");
        let eye = crate::common::every(&drawn, AccessibleRole::Button)
            .into_iter()
            .find(|found| (found.centre.y - password.centre.y).abs() < 4.0 && found.at.x > password.at.x)
            .unwrap_or_else(|| panic!("the field's eye: {:#?}", crate::common::labels(&drawn)));
        crate::common::click(&drawn, eye.centre);
        let mut drawn = drawn;
        settle(&mut drawn);
        let shown_text = cropped(&drawn, &password, 8.0);
        let refused = field(
            &drawn_in(crate::door::creating("Ada Lovelace", "evening games", "evening game"), scheme),
            "Password again",
        );
        vec![idle, filled, shown_text, focused, refused]
    });
}

#[test]
fn a_field_an_input_method_composes_in_is_the_reference() {
    row_of("input-composing", |scheme| {
        let drawn = drawn_in(signing_in(), scheme);
        typed(&drawn, "Ada ");
        drop(said(&drawn));
        ui::headless::composing(drawn.shown.component(), "lovelace", None);
        let composing = field(&drawn, "Username");
        ui::headless::composing(drawn.shown.component(), "lovelace", Some(0..4));
        vec![composing, field(&drawn, "Username")]
    });
}

/// #general with `name` dropped on the composer and on its way up.
fn attaching(name: &str) -> Window {
    let clock = harness::Clock(std::time::Instant::now());
    let (mut window, owls) = harness::chatting(&clock);
    harness::standing(&mut window, &clock, owls, &Grant::ALL);
    let dropped = screens::DiscussionMessage::Dropped(vec![std::path::PathBuf::from(name)]);
    harness::tell(&mut window, &clock, owls, harness::discussion(dropped));
    window
}

/// The viewer opened, as a press on a picture opens it, on #general with Ada's picture, `scheme`.
fn viewing_picture(scheme: design::Scheme) -> Drawn {
    let clock = harness::Clock(std::time::Instant::now());
    let (mut window, owls) = harness::chatting(&clock);
    let file = |byte| proto::files::FileId::from_bytes([byte; proto::files::FileId::LEN]);
    let mut message = harness::said(2, 6, harness::ADA, "the board");
    message.attachments = vec![chat::Attachment {
        file: file(1),
        name: proto::files::AttachmentName::parse("board.jpg").expect("a name"),
        size: 1000,
        media: proto::files::MediaType::Picture(proto::files::PictureType::Jpeg),
        picture: Some(chat::Picture { width: 800, height: 600, thumbnail: Some(file(2)) }),
        alt: None,
        cover: proto::rules::Cover::Plain,
    }];
    harness::tell(&mut window, &clock, owls, harness::told(message.clone()));
    let mut drawn = drawn_in(window, scheme);
    let view = screens::DiscussionMessage::View { message: message.id.clone(), file: file(1) };
    crate::common::go(&mut drawn, WindowMessage::At(owls, PlaceMessage::Discussion(view)));
    drawn
}

#[test]
fn buttons_on_a_tile_a_picture_and_the_scrim_are_the_references() {
    let button = AccessibleRole::Button;
    row_of("button-quiet", |scheme| {
        let drawn = drawn_in(attaching("map-pack.zip"), scheme);
        // A tile's buttons show while the pointer is on the tile.
        hover(&drawn, control(&drawn, AccessibleRole::ListItem, "map-pack.zip").centre);
        pointer_states(&drawn, button, "Cancel upload", 8.0)
    });
    row_of("button-onpicture", |scheme| {
        let mut window = crate::call::sharing();
        let id = first(&window);
        tell(&mut window, id, PlaceMessage::Call(CallMessage::Shared(screens::Shared::Unshown)));
        let drawn = drawn_in(window, scheme);
        // The bars' own Stop sharing are round controls; the card's is the button on its picture.
        let stop = || {
            all(&drawn, button, &WORDS.phrase(Phrase::StopSharing))
                .into_iter()
                .find(|found| ui::headless::is_a(&found.element, "Button"))
                .unwrap_or_else(|| panic!("the card's Stop sharing: {:#?}", crate::common::labels(&drawn)))
        };
        let found = stop();
        let idle = cropped(&drawn, &found, 8.0);
        hover(&drawn, found.centre);
        let hovered = cropped(&drawn, &found, 8.0);
        pressing(&drawn, found.centre);
        let pressed = cropped(&drawn, &found, 8.0);
        let_go(&drawn, LogicalPosition::new(-10.0, -10.0));
        drop(said(&drawn));
        let on_it = || {
            ui::headless::focused(drawn.shown.component()).is_some_and(|focus| {
                let at = focus.absolute_position();
                at.x >= found.at.x - 0.5
                    && at.x < found.at.x + found.size.width
                    && at.y >= found.at.y - 0.5
                    && at.y < found.at.y + found.size.height
            })
        };
        for _ in 0..80 {
            key(&drawn, Key::Tab);
            if on_it() {
                break;
            }
        }
        assert!(on_it(), "Tab reaches the card's Stop sharing");
        vec![idle, hovered, pressed, cropped(&drawn, &found, 8.0)]
    });
    row_of("button-onscrim", |scheme| {
        let close = WORDS.phrase(Phrase::Close).to_string();
        let drawn = viewing_picture(scheme);
        let found = control(&drawn, button, &close);
        let idle = cropped(&drawn, &found, 8.0);
        hover(&drawn, found.centre);
        let hovered = cropped(&drawn, &found, 8.0);
        pressing(&drawn, found.centre);
        let pressed = cropped(&drawn, &found, 8.0);
        // Let go anywhere, the press would close the viewer: the keyboard's turn is on a viewer of its own.
        let drawn = viewing_picture(scheme);
        tab_to(&drawn, button, &close);
        vec![idle, hovered, pressed, cropped(&drawn, &found, 8.0)]
    });
}

/// The first server telling an operator's notice of `message`, its link `link`; a device clock none, so it shows now.
fn noticed(message: &str, link: Option<&str>) -> Window {
    let mut window = listed(voices());
    let notice = screens::ServerNotice {
        id: "1".repeat(32),
        message: message.into(),
        link: link.map(str::to_string),
        starts_at: None,
        ends_at: None,
    };
    let id = first(&window);
    tell(&mut window, id, PlaceMessage::Server(screens::ServerMessage::Notice(Some(notice))));
    window
}

/// The phone's shape, drawn and settled.
fn phone(window: Window, scheme: design::Scheme) -> Drawn {
    drawn_at(window, scheme, slint::PhysicalSize::new(390, 844))
}

#[test]
fn an_operators_notice_is_a_blue_bar_with_its_words_and_a_cross() {
    let message = "Maintenance tonight from 22:00.";
    let drawn = shown(noticed(message, None));
    let bar = part(&drawn, "NoticeBar");
    assert_eq!(bar.element.accessible_role(), Some(AccessibleRole::Text));
    assert_eq!(bar.element.accessible_label().as_deref(), Some(message), "it says the notice itself");
    assert!(!shows(&drawn, AccessibleRole::Button, &WORDS.phrase(Phrase::LearnMore)), "no link, no button");
    let cross = control_in(&drawn, &bar, AccessibleRole::Button, &WORDS.phrase(Phrase::Close));
    assert!(cross.size.width >= 28.0 && cross.size.height >= 28.0, "a cross with a target of its own");
    click(&drawn, cross.centre);
    let closed = |message: &WindowMessage| {
        matches!(message, WindowMessage::At(_, PlaceMessage::Notice(screens::NoticeMessage::Close)))
    };
    assert!(said(&drawn).iter().any(closed), "the cross puts the notice away on this device");
    for scheme in design::Scheme::ALL {
        drawn_at(noticed(message, None), scheme, SIZE)
            .matches_part(&Part::component("NoticeBar"), &format!("notice-bar-{scheme:?}").to_lowercase());
        phone(noticed(message, None), scheme)
            .matches_part(&Part::component("NoticeBar"), &format!("notice-bar-mobile-{scheme:?}").to_lowercase());
    }
}

#[test]
fn a_notice_with_a_link_offers_learn_more() {
    let message = "Back by 10:15.";
    let drawn = shown(noticed(message, Some("https://example.invalid")));
    let bar = part(&drawn, "NoticeBar");
    let more = control_in(&drawn, &bar, AccessibleRole::Button, &WORDS.phrase(Phrase::LearnMore));
    click(&drawn, more.centre);
    let opened = |message: &WindowMessage| {
        let WindowMessage::Clicked(_, screens::Clicked::Link(link)) = message else { return false };
        link == "https://example.invalid"
    };
    assert!(said(&drawn).iter().any(opened), "Learn more goes through the window's warning about leaving");
    for scheme in design::Scheme::ALL {
        drawn_at(noticed(message, Some("https://example.invalid")), scheme, SIZE)
            .matches_part(&Part::component("NoticeBar"), &format!("notice-bar-link-{scheme:?}").to_lowercase());
        let drawn = phone(noticed(message, Some("https://example.invalid")), scheme);
        let dismiss = WORDS.phrase(Phrase::Dismiss);
        assert!(
            crate::common::shows(&drawn, AccessibleRole::Button, &dismiss),
            "the phone's bar says its Dismiss where the desktop keeps a cross"
        );
        drawn.matches_part(&Part::component("NoticeBar"), &format!("notice-bar-mobile-link-{scheme:?}").to_lowercase());
    }
}
