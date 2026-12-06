//! The door: what each step shows, what the keyboard, the pointer and the clipboard do on it, and that every step fits
//! the least window.

use std::time::Instant;

use design::Scheme;
use i_slint_backend_testing::AccessibleRole;
use proto::chatkord_v1::ErrorCode;
use screens::harness::{books, standing_as};
use screens::{
    Found, Heard, Invite, Message as DoorMessage, PlaceMessage, Refusal, Report, ReportLogs, ReportMessage, Saved,
    Server, SessionMessage, Standing, Window, WindowMessage,
};
use slint::platform::{Key, WindowEvent};
use slint::{ComponentHandle, LogicalPosition, LogicalSize, PhysicalSize};
use terms::{LinkError, Secret, ServerUrl};
use ui::headless::{self, Drawn, Part};
use words::Phrase;

use crate::common::{all, chord, click, control, key, labels, now, said, settle, shown, shows, texts, typed};
use crate::fixtures::{WORDS, tell};

pub(crate) const PASSWORD: &str = "evening games with friends";
const UNTIL: i64 = 1_793_491_200;

pub(crate) fn first_run() -> Window {
    Window::launch(Vec::new(), None, Instant::now()).0
}

pub(crate) fn told(window: &mut Window, messages: impl IntoIterator<Item = DoorMessage>) {
    let id = window.welcome_door().expect("the welcome steps").id();
    for message in messages {
        tell(window, id, PlaceMessage::Session(SessionMessage::Door(message)));
    }
}

fn link() -> String {
    format!("https://books.example.invalid/join#{}", "R".repeat(proto::rules::TOKEN_LEN))
}

pub(crate) fn previewed(invite: Option<Invite>) -> Window {
    let mut window = first_run();
    let text = if invite.is_some() { link() } else { "books.example.invalid".into() };
    let found = Found { server: books(), invite };
    told(&mut window, [DoorMessage::Where(text), DoorMessage::Submit, DoorMessage::Reported(Heard::Found(Ok(found)))]);
    window
}

pub(crate) fn works() -> Option<Invite> {
    Some(Invite::Works { until: Some(UNTIL), owner: false, channel: None })
}

pub(crate) fn creating(name: &str, password: &str, again: &str) -> Window {
    let mut window = previewed(works());
    told(
        &mut window,
        [
            DoorMessage::Submit,
            DoorMessage::Username(name.into()),
            DoorMessage::Password(Secret::new(password.into())),
            DoorMessage::Again(Secret::new(again.into())),
        ],
    );
    window
}

fn refused_to_find(address: &str, failed: LinkError) -> Window {
    let mut window = first_run();
    told(
        &mut window,
        [DoorMessage::Where(address.into()), DoorMessage::Submit, DoorMessage::Reported(Heard::Found(Err(failed)))],
    );
    window
}

pub(crate) fn unvouched() -> Window {
    let pin = proto::pin::KeyPin::parse("b41c9e0733af5d208c6ef1a904732b5ed9c26f18a07b4e9513f6c8d47a20e3b1")
        .expect("a fingerprint");
    refused_to_find("lan.example.invalid", LinkError::Unvouched(pin))
}

fn plain() -> Window {
    let mut window = first_run();
    let url = ServerUrl::parse("ws://127.0.0.1:8443/v1").expect("an address");
    let found = Found { server: Server { url, name: None, colour: None, picture: None }, invite: None };
    told(
        &mut window,
        [
            DoorMessage::Where("127.0.0.1:8443".into()),
            DoorMessage::Submit,
            DoorMessage::Reported(Heard::Found(Ok(found))),
        ],
    );
    window
}

fn steps() -> Vec<(&'static str, Window)> {
    let mut taken = creating("Ada", PASSWORD, PASSWORD);
    let refused = LinkError::Refused(ErrorCode::AlreadyExists);
    told(&mut taken, [DoorMessage::Submit, DoorMessage::Reported(Heard::Registered(Err(refused)))]);
    let mut wrong = previewed(None);
    let refusal = Refusal { code: ErrorCode::Unauthenticated };
    told(
        &mut wrong,
        [
            DoorMessage::Submit,
            DoorMessage::Username("Ada".into()),
            DoorMessage::Password(Secret::new("not it".into())),
            DoorMessage::Submit,
            DoorMessage::Reported(Heard::Flow(Report::Refused(refusal))),
            DoorMessage::Forgot,
        ],
    );
    let mut working = creating("Ada", PASSWORD, PASSWORD);
    told(&mut working, [DoorMessage::Submit]);
    let mut new_password = previewed(None);
    let standing = Standing { must_change: true, ..standing_as("ada") };
    told(
        &mut new_password,
        [
            DoorMessage::Submit,
            DoorMessage::Username("Ada".into()),
            DoorMessage::Password(Secret::new("river-copper-lamp-42".into())),
            DoorMessage::Submit,
            DoorMessage::Reported(Heard::Flow(Report::Accepted { token: None, named: None, standing })),
        ],
    );
    vec![
        ("add", first_run()),
        ("add-typo", refused_to_find("boks.example.invalid", LinkError::NoSuchHost)),
        ("add-untrusted", refused_to_find("lan.example.invalid", LinkError::Untrusted)),
        ("add-old-encryption", refused_to_find("old.example.invalid", LinkError::OldEncryption)),
        ("preview-trust", unvouched()),
        ("preview-invite", previewed(works())),
        ("preview-owner", previewed(Some(Invite::Works { until: Some(UNTIL), owner: true, channel: None }))),
        ("preview-refused", previewed(Some(Invite::Refused))),
        ("preview-address", previewed(None)),
        ("preview-plain", plain()),
        ("create", creating("Ada", PASSWORD, PASSWORD)),
        ("create-problems", creating("Ada Lovelace", "evening games", "evening game")),
        ("create-taken", taken),
        ("sign-in-wrong", wrong),
        ("working", working),
        ("new-password", new_password),
    ]
}

/// A remembered account opening by itself as the window starts.
pub(crate) fn opening() -> Window {
    Window::launch(vec![screens::Opening::Account(books(), "Ada".into())], None, Instant::now()).0
}

fn at_size(window: Window, size: (f32, f32)) -> Drawn {
    let mut drawn = Drawn::new(window, Scheme::Dark, PhysicalSize::new(size.0 as u32, size.1 as u32));
    settle(&mut drawn);
    drawn
}

/// The wheel turned under the middle of the window until what scrolls there shows its end.
fn to_the_end(drawn: &mut Drawn, size: (f32, f32)) {
    drawn.shown.component().window().dispatch_event(WindowEvent::PointerScrolled {
        position: LogicalPosition::new(size.0 / 2.0, size.1 / 2.0),
        delta_x: 0.0,
        delta_y: -2000.0,
    });
    settle(drawn);
}

fn door_said(said: Vec<WindowMessage>) -> Vec<DoorMessage> {
    said.into_iter()
        .filter_map(|message| match message {
            WindowMessage::At(_, PlaceMessage::Session(SessionMessage::Door(done))) => Some(done),
            _ => None,
        })
        .collect()
}

fn says(drawn: &Drawn, text: &str) -> bool {
    labels(drawn).iter().any(|shown| *shown == format!("Text {text}")) || texts(drawn).iter().any(|shown| shown == text)
}

/// What a screen reader names that stands beyond the sides of a window of `size`.
fn outside(drawn: &Drawn, size: (f32, f32)) -> Vec<String> {
    let window = LogicalSize::new(size.0, size.1);
    headless::laid(drawn.shown.component())
        .into_iter()
        .filter_map(|(element, corner)| {
            let role = element.accessible_role().filter(|role| *role != AccessibleRole::None)?;
            let (place, extent) = (element.absolute_position(), element.size());
            let x = corner.unwrap_or_default().0 + place.x;
            let beyond = x < -0.5 || x + extent.width > window.width + 0.5;
            (extent.width > 0.0 && extent.height > 0.0 && beyond)
                .then(|| format!("{role:?} {}", element.accessible_label().unwrap_or_default()))
        })
        .collect()
}

/// `messages` told to the welcome door the window shows, then shown and settled.
pub(crate) fn go(drawn: &mut Drawn, messages: impl IntoIterator<Item = DoorMessage>) {
    told(&mut drawn.window, messages);
    drawn.shown.show(&drawn.window);
    settle(drawn);
}

/// What the door heard of one key typed: the edit of the field that has the keyboard.
fn one_key(drawn: &Drawn) -> Vec<DoorMessage> {
    typed(drawn, "b");
    door_said(said(drawn))
}

/// Enter pressed: the door must hear Submit alone, which is then told to it.
fn submit(drawn: &mut Drawn, step: &str) {
    key(drawn, Key::Return);
    let heard = door_said(said(drawn));
    assert!(matches!(heard[..], [DoorMessage::Submit]), "{step}: {heard:?}");
    go(drawn, heard);
}

fn first_letter(heard: &[DoorMessage]) -> bool {
    match heard {
        [DoorMessage::Where(text) | DoorMessage::Username(text)] => text.ends_with('b'),
        [DoorMessage::Password(secret)] => secret.expose() == "b",
        _ => false,
    }
}

#[test]
fn a_server_this_device_cannot_check_says_so_and_offers_no_way_past() {
    let drawn = shown(refused_to_find("lan.example.invalid", LinkError::Untrusted));
    let sentence = WORDS.phrase(Phrase::Untrusted);
    assert!(says(&drawn, &sentence), "{:#?}", labels(&drawn));
    for way_past in [WORDS.phrase(Phrase::TrustServer).to_string(), "Connect anyway".to_string()] {
        assert!(!shows(&drawn, AccessibleRole::Button, &way_past), "{way_past}");
    }
}

#[test]
fn continue_does_nothing_until_something_is_typed_and_says_so_while_it_looks() {
    let mut drawn = shown(first_run());
    let proceed = WORDS.phrase(Phrase::Continue);
    let found = control(&drawn, AccessibleRole::Button, &proceed);
    assert_eq!(found.element.accessible_enabled(), Some(false), "an empty field offers nothing");
    click(&drawn, found.centre);
    assert!(door_said(said(&drawn)).is_empty(), "a press on it says nothing");
    typed(&drawn, "books.example.invalid");
    settle(&mut drawn);
    let found = control(&drawn, AccessibleRole::Button, &proceed);
    assert_eq!(found.element.accessible_enabled(), Some(true));
    click(&drawn, found.centre);
    let pressed = door_said(said(&drawn));
    assert!(matches!(pressed[..], [DoorMessage::Submit]), "{pressed:?}");
    go(&mut drawn, pressed);
    let looking = control(&drawn, AccessibleRole::Button, &proceed);
    assert_eq!(looking.element.accessible_enabled(), Some(false), "the look under way takes no second press");
}

#[test]
fn enter_presses_the_steps_main_button_and_escape_goes_back_one_step() {
    let drawn = shown(previewed(works()));
    key(&drawn, Key::Return);
    let entered = door_said(said(&drawn));
    assert!(matches!(entered[..], [DoorMessage::Submit]), "a step with no field: {entered:?}");
    key(&drawn, Key::Escape);
    let back = door_said(said(&drawn));
    assert!(matches!(back[..], [DoorMessage::Back]), "{back:?}");
    let refused = shown(previewed(Some(Invite::Refused)));
    key(&refused, Key::Return);
    assert!(door_said(said(&refused)).is_empty(), "no Continue to press");
    let first = shown(first_run());
    key(&first, Key::Escape);
    assert!(door_said(said(&first)).is_empty(), "the first step has nothing to go back to");
}

/// Each step is built as the last goes: the field it is typed into takes the keyboard from the step's keys, the
/// first time and every time it comes back, and the app the door gives way to has the window's keys.
#[test]
fn the_keyboard_follows_the_door_from_step_to_step_and_into_the_app() {
    let mut drawn = shown(first_run());
    assert!(first_letter(&one_key(&drawn)), "add, as the window opens");
    go(&mut drawn, [DoorMessage::Where(link())]);
    submit(&mut drawn, "add");
    let found = Found { server: books(), invite: works() };
    go(&mut drawn, [DoorMessage::Reported(Heard::Found(Ok(found)))]);
    submit(&mut drawn, "preview");
    assert!(first_letter(&one_key(&drawn)), "create");
    key(&drawn, Key::Escape);
    let back = door_said(said(&drawn));
    assert!(matches!(back[..], [DoorMessage::Back]), "Escape from a field goes back: {back:?}");
    go(&mut drawn, back);
    submit(&mut drawn, "preview again");
    assert!(first_letter(&one_key(&drawn)), "create again");
    go(
        &mut drawn,
        [
            DoorMessage::Username("Ada".into()),
            DoorMessage::Password(Secret::new(PASSWORD.into())),
            DoorMessage::Again(Secret::new(PASSWORD.into())),
        ],
    );
    submit(&mut drawn, "create");
    let admitted = screens::Admitted { token: None, named: None, standing: standing_as("ada") };
    go(&mut drawn, [DoorMessage::Reported(Heard::Registered(Ok(admitted)))]);
    assert!(drawn.window.welcome_door().is_none(), "the door gave way");
    chord(&drawn, Key::Control, "-");
    let zoomed = said(&drawn);
    let out =
        |each: &WindowMessage| matches!(each, WindowMessage::Look(choices::LookPick::Zoom(choices::ZoomPick::Out)));
    assert!(zoomed.iter().any(out), "the window's keys work in the app: {zoomed:?}");
}

#[test]
fn signing_in_gives_the_name_then_the_new_password_the_keyboard() {
    let mut drawn = shown(previewed(None));
    submit(&mut drawn, "preview");
    assert!(first_letter(&one_key(&drawn)), "sign in");
    go(&mut drawn, [DoorMessage::Username("Ada".into()), DoorMessage::Password(Secret::new(PASSWORD.into()))]);
    submit(&mut drawn, "sign in");
    let standing = Standing { must_change: true, ..standing_as("ada") };
    go(&mut drawn, [DoorMessage::Reported(Heard::Flow(Report::Accepted { token: None, named: None, standing }))]);
    assert!(first_letter(&one_key(&drawn)), "the new password");
}

#[test]
fn the_foot_offers_the_language_and_the_debug_report_beside_the_form_and_under_it() {
    let offer = WORDS.phrase(Phrase::ReportAsk);
    let link = WORDS.phrase(Phrase::ReportAskLink);
    let tall = crate::common::SIZE.height as f32;
    // The least width puts the foot under the form; at the least height too it scrolls, as another test reaches it.
    for size in [(crate::common::SIZE.width as f32, tall), (design::NARROWEST.0, tall)] {
        let drawn = at_size(first_run(), size);
        assert!(says(&drawn, &offer), "{size:?}: {:#?}", labels(&drawn));
        control(&drawn, AccessibleRole::Button, &link).element.invoke_accessible_default_action();
        let pressed = said(&drawn);
        assert!(matches!(pressed[..], [WindowMessage::Report(ReportMessage::Open)]), "{size:?}: {pressed:?}");
        let field = control(&drawn, AccessibleRole::Combobox, &WORDS.phrase(Phrase::LanguageLabel));
        click(&drawn, field.centre);
        let heard = said(&drawn);
        assert!(matches!(heard[..], [WindowMessage::LanguageMenu]), "{size:?}: {heard:?}");
    }
}

#[test]
fn the_foot_says_what_became_of_the_report_in_place_of_the_offer() {
    let now_at = now();
    let read = |at: screens::Moment| {
        let mut window = first_run();
        window.update(WindowMessage::Report(ReportMessage::Open), at);
        window.update(WindowMessage::Report(ReportMessage::Read(ReportLogs::default())), at);
        window.update(WindowMessage::NoticesRead(None), at);
        window
    };
    let mut window = read(now_at);
    window.update(WindowMessage::Report(ReportMessage::Download), now_at);
    let name = "chatkord-client-report-1794912120.txt";
    window.update(WindowMessage::Report(ReportMessage::Saved(Saved::Written(name.into()))), now_at);
    let drawn = shown(window);
    let downloaded = WORDS.say(&words::Sentence::ReportDownloaded(name.into()));
    assert!(says(&drawn, &downloaded), "{:#?}", labels(&drawn));
    assert!(!shows(&drawn, AccessibleRole::Button, &WORDS.phrase(Phrase::ReportAskLink)), "the offer is replaced");
    let drawn = shown(read(screens::Moment { wall: -1, ..now_at }));
    assert!(says(&drawn, &WORDS.phrase(Phrase::ReportNotMade)), "a report with no date: {:#?}", labels(&drawn));
}

#[test]
fn what_an_assistive_tool_sets_in_the_address_is_typed() {
    let mut drawn = shown(first_run());
    let field = control(&drawn, AccessibleRole::TextInput, &WORDS.phrase(Phrase::WhereLabel));
    field.element.set_accessible_value(link());
    let heard = door_said(said(&drawn));
    go(&mut drawn, heard);
    let field = control(&drawn, AccessibleRole::TextInput, &WORDS.phrase(Phrase::WhereLabel));
    assert_eq!(field.element.accessible_value().as_deref(), Some(link().as_str()));
    let proceed = control(&drawn, AccessibleRole::Button, &WORDS.phrase(Phrase::Continue));
    assert_eq!(proceed.element.accessible_enabled(), Some(true), "and it can go on");
}

/// How wide the ink of `address` is in the add step's field, from its first drawn column to its last.
fn address_ink(address: &str) -> u32 {
    let mut drawn = shown(first_run());
    let field = control(&drawn, AccessibleRole::TextInput, &WORDS.phrase(Phrase::WhereLabel));
    field.element.set_accessible_value(address);
    let heard = door_said(said(&drawn));
    go(&mut drawn, heard);
    let field = control(&drawn, AccessibleRole::TextInput, &WORDS.phrase(Phrase::WhereLabel));
    let paste = control(&drawn, AccessibleRole::Button, &WORDS.phrase(Phrase::Paste));
    let pixels = drawn.draw();
    let width = drawn.size().width;
    let at = |x: f32, y: f32| pixels[y as usize * width as usize + x as usize];
    let fill = at(field.at.x + 4.0, field.centre.y);
    let inked: Vec<u32> = (field.at.x as u32 + 4..paste.at.x as u32)
        .filter(|&x| (-6..=6).any(|dy| at(x as f32, field.centre.y + dy as f32) != fill))
        .collect();
    inked.last().zip(inked.first()).map_or(0, |(last, first)| last - first)
}

#[test]
fn an_address_is_set_in_the_monospaced_face() {
    let narrow = address_ink(&"i".repeat(10));
    let wide = address_ink(&format!("i{}i", "W".repeat(8)));
    assert!(narrow > 0, "the address is drawn");
    assert!(narrow.abs_diff(wide) <= 1, "ten letters span the same width whatever they are: {narrow} and {wide}");
}

#[test]
fn paste_reads_the_clipboard_into_the_field() {
    let mut drawn = shown(first_run());
    headless::clip(&link());
    let found = control(&drawn, AccessibleRole::Button, &WORDS.phrase(Phrase::Paste));
    click(&drawn, found.centre);
    let heard = door_said(said(&drawn));
    assert!(matches!(heard[..], [DoorMessage::Paste]), "{heard:?}");
    go(&mut drawn, heard);
    let field = control(&drawn, AccessibleRole::TextInput, &WORDS.phrase(Phrase::WhereLabel));
    assert_eq!(field.element.accessible_value().as_deref(), Some(link().as_str()), "the field holds what was copied");
    let proceed = control(&drawn, AccessibleRole::Button, &WORDS.phrase(Phrase::Continue));
    assert_eq!(proceed.element.accessible_enabled(), Some(true), "and it can go on");
}

#[test]
fn a_form_taller_than_its_window_scrolls_instead_of_being_cut() {
    let size = (800.0, 360.0);
    let mut drawn = at_size(creating("Ada Lovelace", "evening games", "evening game"), size);
    drawn.matches_window("door-short-dark");
    let create = WORDS.phrase(Phrase::CreateAction);
    // What is scrolled out of view is not drawn, so the walk does not list it.
    assert!(!shows(&drawn, AccessibleRole::Button, &create), "the form is taller than the window");
    to_the_end(&mut drawn, size);
    let reached = control(&drawn, AccessibleRole::Button, &create);
    assert!(
        reached.at.y >= 0.0 && reached.at.y + reached.size.height <= size.1,
        "scrolled into view: {:?}",
        reached.at
    );
}

#[test]
fn every_step_fits_the_least_window_and_the_first_one_on_windows_with_its_foot() {
    let first_on_windows = (548.0, 437.0);
    let (tagline, language) = (WORDS.phrase(Phrase::Tagline), WORDS.phrase(Phrase::LanguageLabel));
    let link = WORDS.phrase(Phrase::ReportAskLink);
    for size in [design::NARROWEST, first_on_windows] {
        for (name, window) in steps() {
            let mut drawn = at_size(window, size);
            assert!(!says(&drawn, &tagline), "{name} at {size:?}: the side is drawn");
            for end in [false, true] {
                let beyond = outside(&drawn, size);
                assert!(beyond.is_empty(), "{name} at {size:?}, scrolled {end}: beyond the window: {beyond:?}");
                // The foot is under the form there, reached by scrolling: what is scrolled out of view is not listed.
                to_the_end(&mut drawn, size);
            }
            assert!(shows(&drawn, AccessibleRole::Combobox, &language), "{name} at {size:?}: the Language field");
            assert!(shows(&drawn, AccessibleRole::Button, &link), "{name} at {size:?}: the report link");
        }
    }
    at_size(previewed(works()), design::NARROWEST).matches_window("door-preview-narrow-dark");
}

#[test]
fn a_self_signed_server_shows_its_fingerprint_and_is_trusted_only_by_its_button() {
    let drawn = shown(unvouched());
    let heard: Vec<String> = labels(&drawn).into_iter().chain(texts(&drawn)).collect();
    let named = |text: &str| heard.iter().any(|shown| shown.contains(text));
    let wanted = [
        "lan.example.invalid".to_string(),
        WORDS.phrase(Phrase::SelfSigned).to_string(),
        WORDS.phrase(Phrase::SignInThere).to_string(),
        "B41C 9E07 33AF 5D20".to_string(),
        "13F6 C8D4 7A20 E3B1".to_string(),
        WORDS.phrase(Phrase::Fingerprint).to_string(),
    ];
    for text in &wanted {
        assert!(named(text), "{text}: {heard:#?}");
    }
    let warning = all(&drawn, AccessibleRole::Text, &WORDS.phrase(Phrase::SelfSigned));
    let body = warning.first().and_then(|found| found.element.accessible_description());
    assert_eq!(
        body.as_deref(),
        Some(WORDS.text(words::Text::SelfSignedBody).as_ref()),
        "the warning says what it means"
    );
    key(&drawn, Key::Return);
    assert!(door_said(said(&drawn)).is_empty(), "Enter trusts nothing");
    let trust = control(&drawn, AccessibleRole::Button, &WORDS.phrase(Phrase::TrustServer));
    click(&drawn, trust.centre);
    let trusted = door_said(said(&drawn));
    assert!(matches!(trusted[..], [DoorMessage::Trust]), "{trusted:?}");
}

/// The canvas's door window.
const DOOR_WINDOW: PhysicalSize = PhysicalSize::new(1280, 768);

#[test]
fn every_step_is_the_reference_in_both_schemes() {
    for scheme in Scheme::ALL {
        for (name, window) in steps().into_iter().chain([("opening", opening())]) {
            let mut drawn = Drawn::new(window, scheme, DOOR_WINDOW);
            settle(&mut drawn);
            let reference = format!("door-{name}-{}", word(scheme));
            match name {
                "sign-in-wrong" => drawn.matches_window(&reference),
                "opening" => drawn.matches_part(&Part::component("CentreCard"), &reference),
                _ => drawn.matches_part(&Part::component("DoorSteps"), &reference),
            }
        }
    }
}

#[test]
fn the_door_with_its_language_menu_open_is_the_reference_in_both_schemes() {
    for scheme in Scheme::ALL {
        let mut window = first_run();
        window.update(WindowMessage::LanguageMenu, now());
        let mut drawn = Drawn::new(window, scheme, DOOR_WINDOW);
        settle(&mut drawn);
        drawn.matches_part(&Part::component("MenuCard"), &format!("door-language-open-{}", word(scheme)));
    }
}

fn word(scheme: Scheme) -> &'static str {
    match scheme {
        Scheme::Dark => "dark",
        Scheme::Light => "light",
    }
}
