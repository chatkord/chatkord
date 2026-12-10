//! The windows themselves: the least size each lays out to, which the host's windowing system holds them to, from the
//! design's scale and grown with the zoom; the system's own scale is Slint's and multiplies it.

use std::time::Instant;

use design::{POP_OUT_LEAST, Scheme, WINDOW_LEAST, Zoom};
use i_slint_backend_testing::AccessibleRole;
use screens::harness::{self, ADA, Clock};
use screens::{Opening, Tab, WindowMessage};
use slint::platform::WindowEvent;
use slint::{ComponentHandle, PhysicalSize};
use ui::headless::least;
use words::Phrase;

use crate::common::{drawn_in, go, labels, now, pressed, shown, shows};
use crate::fixtures::{WORDS, launched};

#[test]
fn each_window_has_its_least_from_the_design_and_it_grows_with_the_zoom() {
    let drawn = shown(launched(0));
    assert_eq!(least(drawn.shown.component()), WINDOW_LEAST);
    assert_eq!(least(drawn.shown.pop_out()), POP_OUT_LEAST, "a screen's own window may be smaller");
    let zoom = Zoom::of_percent(200).unwrap();
    drawn.shown.look(ui::theme::Look { scheme: design::Scheme::Dark, zoom, motion: design::MotionPreference::Reduced });
    let grown = |(width, height): (f32, f32)| (width * zoom.factor(), height * zoom.factor());
    assert_eq!(least(drawn.shown.component()), grown(WINDOW_LEAST));
    assert_eq!(least(drawn.shown.pop_out()), grown(POP_OUT_LEAST));
    let window = drawn.shown.component().window();
    window.dispatch_event(WindowEvent::ScaleFactorChanged { scale_factor: 1.6 });
    assert_eq!(least(drawn.shown.component()), grown(WINDOW_LEAST), "a move to another monitor keeps the zoom");
    assert_eq!(drawn.shown.component().global::<ui::Zoom<'_>>().get_factor(), zoom.factor());
}

#[test]
fn the_bottom_bar_shows_on_the_navigation_page() {
    let window = launched(1);
    let owls = window.places()[0].id();
    let mut drawn = drawn_in(window, Scheme::Dark, PhysicalSize::new(390, 844));
    go(&mut drawn, WindowMessage::Rail(owls));
    let [home, voice, you] =
        [Phrase::TabHome, Phrase::TabVoice, Phrase::TabYou].map(|word| WORDS.phrase(word).to_string());
    let tab = AccessibleRole::Tab;
    assert!(shows(&drawn, tab, &home), "{:?}", labels(&drawn));
    assert!(shows(&drawn, tab, &you), "{:?}", labels(&drawn));
    assert!(!shows(&drawn, tab, &voice), "Voice is a tab only while a call is live");
    let sent = pressed(&drawn, tab, &you);
    assert!(matches!(&sent[..], [WindowMessage::Tab(Tab::You)]), "{sent:?}");
}

#[test]
fn homes_list_names_each_conversations_server() {
    let clock = Clock(Instant::now());
    let rows = vec![Opening::Account(harness::owls(), ADA.into()), Opening::Account(harness::books(), ADA.into())];
    let (mut window, _) = screens::Window::launch(rows, None, clock.0);
    let (owls, books) = (window.places()[0].id(), window.places()[1].id());
    for (place, conversation, with) in [(owls, "c-bo", "bo"), (books, "c-mira", "mira")] {
        // Signed in as the account the harness's conversations hold, beside `with`.
        harness::tell(&mut window, &clock, place, harness::flow(harness::token()));
        harness::tell(&mut window, &clock, place, harness::flow(harness::accepted_as(ADA)));
        harness::people_listed(&mut window, &clock, place);
        harness::every_switch_on(&mut window, &clock, place);
        let told = harness::conversation_wire(conversation, Some(with), true);
        harness::conversation_told(&mut window, &clock, place, told);
    }
    drop(window.update(WindowMessage::Home, now()));
    let drawn = shown(window);
    for label in ["Bo, Night Owls", "mira, Book club"] {
        assert!(shows(&drawn, AccessibleRole::ListItem, label), "{label}: {:?}", labels(&drawn));
    }
}

#[test]
fn the_bottom_bars_you_page_shows_the_custom_status_and_the_note_card_of_one_s_own_profile() {
    let mut window = launched(1);
    let owls = window.places()[0].id();
    let worded = proto::status::Worded::kept(Some("Writing release notes".into()), None, None);
    let seen = screens::PresenceSeen { shown: proto::status::Shown::Online, custom: worded };
    let told = screens::PeopleMessage::Presence { generation: 9, shown: vec![(harness::member(ADA), seen)] };
    crate::fixtures::tell(&mut window, owls, screens::PlaceMessage::People(told));
    let mut drawn = drawn_in(window, Scheme::Dark, PhysicalSize::new(390, 844));
    go(&mut drawn, WindowMessage::Tab(Tab::You));
    let found = crate::common::texts(&drawn);
    assert!(found.iter().any(|said| said == "Writing release notes"), "the custom status: {found:?}");
    let note = WORDS.phrase(Phrase::NoteLabel).to_string();
    assert!(found.contains(&note), "the note card of one's own page: {found:?}");
}
