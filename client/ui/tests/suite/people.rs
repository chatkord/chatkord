//! A member's card, their profile dialog with the note kept on them, and the menu a call card's Volume opens: what the
//! card shows once the profile is read, that the note is kept as its field loses the focus, and that a bio is drawn as
//! a message's words are.

use std::time::Instant;

use i_slint_backend_testing::AccessibleRole;
use proto::chatkord_v1 as wire;
use proto::status::Shown;
use screens::harness::{self, Clock, every_switch_on};
use screens::{
    DialogMessage, NoteSheetMessage, PeopleMessage, PersonCardPick, PersonFrom, PersonMenuPick, PlaceId, PlaceMessage,
    PresenceSeen, ProfileDialogMessage, Window, WindowMessage,
};
use slint::platform::Key;
use slint::{ComponentHandle, LogicalPosition, PhysicalSize};
use ui::headless::{Drawn, Part};
use words::Phrase;

use crate::common::{
    all, all_of, click, control, drawn_in, go, key, pressed, said, settle, shown, shows, texts, typed,
};
use crate::fixtures::WORDS;

const BUTTON: AccessibleRole = AccessibleRole::Button;
const ITEM: AccessibleRole = AccessibleRole::ListItem;
const FIELD: AccessibleRole = AccessibleRole::TextInput;
const SLIDER: AccessibleRole = AccessibleRole::Slider;

/// Days in seconds.
const DAY: i64 = 86_400;
/// A phone's window, as the canvas draws one.
const PHONE: PhysicalSize = PhysicalSize::new(390, 844);

fn clock() -> Clock {
    Clock(Instant::now())
}

/// Ada in #general at a server whose people are listed.
fn populated() -> (Window, PlaceId) {
    let (mut window, owls) = harness::chatting(&clock());
    every_switch_on(&mut window, &clock(), owls);
    harness::people_listed(&mut window, &clock(), owls);
    harness::roles_listed(&mut window, &clock(), owls);
    (window, owls)
}

/// `message` told to the server `owls` and the window shown again.
fn told(drawn: &mut Drawn, owls: PlaceId, message: PeopleMessage) {
    go(drawn, WindowMessage::At(owls, PlaceMessage::People(message)));
}

/// What the server answers to Bo's profile asked: pronouns and a bio, and since when, unless `since` is none.
fn read(since: Option<i64>) -> PeopleMessage {
    written("Plays **loud** games", since)
}

/// Bo's profile with `bio` as written, and since when, unless `since` is none.
fn written(bio: &str, since: Option<i64>) -> PeopleMessage {
    let profile = wire::Profile {
        pronouns: Some("they/them".into()),
        bio: Some(bio.into()),
        member_since: since,
        ..wire::Profile::default()
    };
    PeopleMessage::Profile { user_id: harness::member("bo"), answer: Ok(profile) }
}

/// Bo's card open, with a bio of `lines` short lines read.
fn card_with_lines(lines: usize) -> Drawn {
    let (window, owls) = populated();
    let mut drawn = shown(window);
    go(&mut drawn, WindowMessage::Person(owls, harness::member("bo"), PersonFrom::Members));
    let bio = (1..=lines).map(|line| format!("Line {line}")).collect::<Vec<_>>().join("\n");
    told(&mut drawn, owls, written(&bio, None));
    drawn
}

/// What every text on the window says to a screen reader: a bio's words among them, as a message's are.
fn read_out(drawn: &Drawn) -> Vec<String> {
    all_of(drawn, AccessibleRole::Text)
        .into_iter()
        .filter_map(|found| found.element.accessible_label().map(|text| text.to_string()))
        .collect()
}

/// Bo shown online with the custom status "out for lunch".
fn lunching() -> PeopleMessage {
    let status = wire::CustomStatus { words: Some("out for lunch".into()), emoji: None, until: None };
    let custom = proto::status::Worded::read(&status, harness::WALL).ok();
    PeopleMessage::Presence {
        generation: 10,
        shown: vec![(harness::member("bo"), PresenceSeen { shown: Shown::Online, custom })],
    }
}

#[test]
fn the_card_shows_the_profile_parts_once_read() {
    let (window, owls) = populated();
    let mut drawn = shown(window);
    go(&mut drawn, WindowMessage::Person(owls, harness::member("bo"), PersonFrom::Members));
    let before = texts(&drawn);
    assert!(!before.iter().any(|said| said == "they/them"), "no pronouns before the answer: {before:?}");
    told(&mut drawn, owls, lunching());
    told(&mut drawn, owls, read(Some(harness::WALL - 400 * DAY)));
    let found = texts(&drawn);
    for part in ["they/them", "Member since", "out for lunch", "Roles", "This user has no roles in this server."] {
        assert!(found.iter().any(|said| said == part), "{part:?} on the card: {found:?}");
    }
    assert!(found.iter().any(|said| said.contains("2024")), "the day they joined: {found:?}");
    assert!(shows(&drawn, BUTTON, "Add note"), "the Note action: {:#?}", crate::common::labels(&drawn));
    assert!(shows(&drawn, BUTTON, "Copy user ID"), "the Copy user ID action");
}

#[test]
fn the_card_says_in_voice_over_the_channel_they_are_in_and_its_row_goes_there() {
    let (mut window, owls) = populated();
    let bo = screens::Occupant {
        user_id: harness::member("bo"),
        colour: None,
        name: "Bo".into(),
        state: choices::State::default(),
        sharing: false,
        camera: false,
        held: choices::Held::default(),
        listener: false,
        place: proto::rules::Place::BOTTOM,
    };
    let occupancy = screens::LobbyMessage::Occupancy { channel_id: harness::channel_id("lounge"), people: vec![bo] };
    window.update(WindowMessage::At(owls, PlaceMessage::Lobby(occupancy)), clock().at());
    let mut drawn = shown(window);
    go(&mut drawn, WindowMessage::Person(owls, harness::member("bo"), PersonFrom::Members));
    let found = texts(&drawn);
    assert!(found.iter().any(|said| said == "In voice"), "{found:?}");
    assert!(found.iter().any(|said| said == "Lounge"), "{found:?}");
    let sent = pressed(&drawn, BUTTON, "Open Lounge");
    assert!(
        sent.iter().any(|message| matches!(message, WindowMessage::PersonCardPick(screens::PersonCardPick::Voice))),
        "{sent:?}"
    );
    go(&mut drawn, WindowMessage::Person(owls, harness::member(harness::ADA), PersonFrom::Members));
    assert!(!texts(&drawn).iter().any(|said| said == "In voice"), "Ada is in no channel");
}

#[test]
fn a_bio_is_drawn_as_a_messages_words_are_not_with_its_markers() {
    let (window, owls) = populated();
    let mut drawn = shown(window);
    go(&mut drawn, WindowMessage::Person(owls, harness::member("bo"), PersonFrom::Members));
    told(&mut drawn, owls, read(None));
    let found = read_out(&drawn);
    assert!(found.iter().any(|said| said.contains("loud")), "the bio's words: {found:?}");
    assert!(!found.iter().any(|said| said.contains('*')), "the markers are not drawn: {found:?}");
}

#[test]
fn a_bio_of_five_lines_shows_whole_with_no_way_to_more() {
    let drawn = card_with_lines(5);
    let found = read_out(&drawn);
    assert!(found.iter().any(|said| said.contains("Line 5")), "the fifth line: {found:?}");
    assert!(!shows(&drawn, BUTTON, "View full profile"), "nothing was cut");
}

#[test]
fn a_bio_past_five_lines_is_cut_and_offers_the_full_profile() {
    let drawn = card_with_lines(6);
    assert!(shows(&drawn, BUTTON, "View full profile"), "the sixth line is the profile's");
}

#[test]
fn member_since_is_absent_when_the_server_does_not_say() {
    let (window, owls) = populated();
    let mut drawn = shown(window);
    go(&mut drawn, WindowMessage::Person(owls, harness::member("bo"), PersonFrom::Members));
    told(&mut drawn, owls, read(None));
    let found = texts(&drawn);
    assert!(found.iter().any(|said| said == "they/them"), "the profile was read: {found:?}");
    assert!(!found.iter().any(|said| said == "Member since"), "no date, no heading: {found:?}");
}

#[test]
fn the_note_is_saved_when_the_field_loses_focus() {
    let (window, owls) = populated();
    let mut drawn = shown(window);
    go(&mut drawn, WindowMessage::Profile(owls, harness::member("bo")));
    told(&mut drawn, owls, read(Some(harness::WALL - DAY)));
    let note = control(&drawn, FIELD, "Note");
    click(&drawn, note.centre);
    drop(said(&drawn));
    typed(&drawn, "met at game night");
    let heard = said(&drawn);
    assert!(!heard.is_empty(), "typing was told");
    assert!(
        heard.iter().all(|message| matches!(
            message,
            WindowMessage::Dialog(DialogMessage::Profile(ProfileDialogMessage::Typed(_)))
        )),
        "typing sends only what was typed: {heard:?}"
    );
    key(&drawn, Key::Tab);
    let heard = said(&drawn);
    let blurred = heard
        .iter()
        .filter(|message| {
            matches!(message, WindowMessage::Dialog(DialogMessage::Profile(ProfileDialogMessage::Blurred)))
        })
        .count();
    assert_eq!(blurred, 1, "the focus leaving the field keeps the note, once: {heard:?}");
}

#[test]
fn the_volume_menu_of_a_call_card_holds_profile_volume_mute_and_id() {
    let (mut window, owls) =
        harness::moderator_in_call(&clock(), harness::ADMIN_PLACE, proto::rules::Grants::default());
    every_switch_on(&mut window, &clock(), owls);
    let mut drawn = shown(window);
    go(&mut drawn, WindowMessage::PersonMenu(owls, harness::member("bo")));
    let found = crate::common::labels(&drawn);
    assert!(shows(&drawn, SLIDER, "User volume"), "the slider: {found:#?}");
    assert!(shows(&drawn, ITEM, "Profile"), "{found:#?}");
    assert!(shows(&drawn, ITEM, "Copy user ID"), "{found:#?}");
    assert!(!found.iter().any(|said| said.ends_with(" Message")), "no Message in a menu: {found:#?}");
    let mute = control(&drawn, ITEM, "Mute for me");
    assert_eq!(mute.element.accessible_checked(), Some(false), "Mute for me is a box, unticked");
    let sent = pressed(&drawn, ITEM, "Mute for me");
    assert!(
        sent.iter().any(|message| matches!(message, WindowMessage::PersonMenuPick(PersonMenuPick::MuteForMe))),
        "{sent:?}"
    );
    settle(&mut drawn);
}

#[test]
fn a_voice_members_menu_is_the_reference_in_both_schemes() {
    for scheme in design::Scheme::ALL {
        let (mut window, owls) =
            harness::moderator_in_call(&clock(), harness::ADMIN_PLACE, proto::rules::Grants::default());
        every_switch_on(&mut window, &clock(), owls);
        let mut drawn = drawn_in(window, scheme, crate::common::SIZE);
        go(&mut drawn, WindowMessage::PersonMenu(owls, harness::member("bo")));
        let menu = Part::component("MenuCard").layered();
        crate::common::pointer_gone(&mut drawn);
        drawn.matches_part(&menu, &crate::common::named_in("person-menu-voice", scheme));
    }
}

#[test]
fn the_mobile_sheet_stands_the_names_under_the_picture_and_each_card_round_what_it_holds() {
    let (window, owls) = populated();
    let mut drawn = drawn_in(window, design::Scheme::Dark, PHONE);
    go(&mut drawn, WindowMessage::Person(owls, harness::member("bo"), PersonFrom::Members));
    told(&mut drawn, owls, read(Some(harness::WALL - 400 * DAY)));
    let sheet = control(&drawn, AccessibleRole::Groupbox, "Bo");
    let tall = design::PROFILE_SHEET_HEIGHT_SHARE * f32::from(u16::try_from(PHONE.height).expect("a phone's height"));
    assert!((sheet.size.height - tall).abs() < 1.0, "the snap point: {:?}", sheet.size);
    let picture = all(&drawn, AccessibleRole::Image, "Bo")
        .into_iter()
        .filter(|found| found.at.y > sheet.at.y)
        .max_by(|a, b| a.size.width.total_cmp(&b.size.width))
        .expect("the picture on the sheet");
    let name = all(&drawn, AccessibleRole::Text, "Bo")
        .into_iter()
        .find(|found| found.at.y > sheet.at.y && found.at.x < sheet.at.x + sheet.size.width / 2.0)
        .expect("the name on the sheet");
    assert!(name.at.y >= picture.at.y + picture.size.height, "under the picture: {:?} {:?}", name.at, picture.at);
    let more = control(&drawn, BUTTON, &WORDS.phrase(Phrase::MoreActionsProfile));
    assert!(more.at.y >= sheet.at.y + design::PROFILE_SHEET_BANNER, "under the banner: {:?}", more.at);
    let message = control(&drawn, BUTTON, "Message");
    let side = design::PROFILE_SHEET_SIDE;
    assert!(
        (message.size.width - (sheet.size.width - 2.0 * side)).abs() < 1.0,
        "as wide as the sheet: {:?}",
        message.size
    );
    let roles = control(&drawn, AccessibleRole::Text, "This user has no roles in this server.");
    let note = control(&drawn, BUTTON, "Note");
    let between = note.at.y - (roles.at.y + roles.size.height);
    assert!(between >= 2.0 * side - 1.0, "each card holds its own, 16 in and 16 apart: {between}");
}

#[test]
fn the_mobile_sheets_note_card_opens_a_sheet_to_write_the_note_in_and_save_it() {
    let (window, owls) = populated();
    let mut drawn = drawn_in(window, design::Scheme::Dark, PHONE);
    go(&mut drawn, WindowMessage::Person(owls, harness::member("bo"), PersonFrom::Members));
    told(&mut drawn, owls, read(Some(harness::WALL - 400 * DAY)));
    assert!(!shows(&drawn, BUTTON, "Save"), "no note sheet before the card is pressed");
    let sent = pressed(&drawn, BUTTON, "Note");
    assert!(matches!(&sent[..], [WindowMessage::PersonCardPick(PersonCardPick::Note)]), "{sent:?}");
    for message in sent {
        go(&mut drawn, message);
    }
    let label = WORDS.phrase(Phrase::NotePrivateLabel).to_string();
    assert!(texts(&drawn).contains(&WORDS.phrase(Phrase::NoteTapToAdd).to_string()), "{:?}", texts(&drawn));
    assert!(shows(&drawn, BUTTON, "Save") && shows(&drawn, BUTTON, "Go back"), "Back and Save: {:?}", texts(&drawn));
    assert!(texts(&drawn).contains(&WORDS.phrase(Phrase::EditNote).to_string()), "titled Edit note");
    click(&drawn, control(&drawn, FIELD, &label).centre);
    drop(said(&drawn));
    typed(&drawn, "met at game night");
    let heard = said(&drawn);
    assert!(
        !heard.is_empty()
            && heard.iter().all(|message| matches!(message, WindowMessage::NoteSheet(NoteSheetMessage::Typed(_)))),
        "typing sends only what was typed: {heard:?}"
    );
    for message in heard {
        go(&mut drawn, message);
    }
    crate::common::part_both(&mut drawn, &Part::component("NoteSheet"), "people-note-sheet");
    let sent = pressed(&drawn, BUTTON, "Save");
    assert!(matches!(&sent[..], [WindowMessage::NoteSheet(NoteSheetMessage::Save)]), "{sent:?}");
    let sent = pressed(&drawn, BUTTON, "Go back");
    assert!(matches!(&sent[..], [WindowMessage::NoteSheet(NoteSheetMessage::Back)]), "{sent:?}");
    key(&drawn, Key::Escape);
    let sent = said(&drawn);
    assert!(matches!(&sent[..], [WindowMessage::NoteSheet(NoteSheetMessage::Back)]), "Escape is Back: {sent:?}");
}

#[test]
fn the_profile_dialog_keeps_ten_by_thirteen_with_the_bio_bare() {
    let (window, owls) = populated();
    let mut drawn = shown(window);
    go(&mut drawn, WindowMessage::Profile(owls, harness::member("bo")));
    told(&mut drawn, owls, read(Some(harness::WALL - 400 * DAY)));
    let panel = control(&drawn, AccessibleRole::Groupbox, "Bo");
    let tall = panel.size.width * design::PROFILE_HEIGHT_SHARE;
    assert!((panel.size.height - tall).abs() < 1.0, "the shape: {:?}", panel.size);
    let found = read_out(&drawn);
    assert!(found.iter().any(|said| said.contains("loud")), "the bio: {found:?}");
    assert!(!texts(&drawn).iter().any(|said| said == "About me"), "no heading over it");
}

/// Bo's profile dialog open, his profile read.
fn profile_open() -> (Drawn, PlaceId) {
    let (window, owls) = populated();
    let mut drawn = shown(window);
    go(&mut drawn, WindowMessage::Profile(owls, harness::member("bo")));
    told(&mut drawn, owls, read(Some(harness::WALL - DAY)));
    (drawn, owls)
}

#[test]
fn escape_closes_the_profile_dialog() {
    let (mut drawn, _) = profile_open();
    assert!(drawn.window.profile_dialog().is_some(), "the dialog is open");
    key(&drawn, Key::Escape);
    let sent = said(&drawn);
    assert!(matches!(&sent[..], [WindowMessage::Dialog(DialogMessage::Cancel)]), "{sent:?}");
    for message in sent {
        go(&mut drawn, message);
    }
    assert!(drawn.window.profile_dialog().is_none(), "Escape closed it");
}

#[test]
fn a_press_on_the_scrim_closes_the_profile_dialog() {
    let (mut drawn, _) = profile_open();
    click(&drawn, LogicalPosition::new(5.0, 5.0));
    let sent = said(&drawn);
    assert!(matches!(&sent[..], [WindowMessage::Dialog(DialogMessage::Outside)]), "{sent:?}");
    for message in sent {
        go(&mut drawn, message);
    }
    assert!(drawn.window.profile_dialog().is_none(), "the press closed it");
}

#[test]
fn the_notes_placeholder_shows_at_rest_and_goes_while_the_field_is_focused() {
    let (mut drawn, _) = profile_open();
    let placeholder = WORDS.phrase(Phrase::NotePlaceholder).to_string();
    assert!(texts(&drawn).contains(&placeholder), "at rest: {:?}", texts(&drawn));
    click(&drawn, control(&drawn, FIELD, "Note").centre);
    settle(&mut drawn);
    assert!(!texts(&drawn).contains(&placeholder), "while focused: {:?}", texts(&drawn));
    key(&drawn, Key::Tab);
    settle(&mut drawn);
    assert!(texts(&drawn).contains(&placeholder), "after the focus left: {:?}", texts(&drawn));
}

/// The volume the slider asked for in `sent`, the last of them.
fn volume_asked(sent: &[WindowMessage]) -> Option<u16> {
    sent.iter().rev().find_map(|message| match message {
        WindowMessage::At(_, PlaceMessage::Call(screens::CallMessage::Volume(_, _, percent))) => Some(*percent),
        _ => None,
    })
}

/// `pressed` typed, what the window said given to the model, and the volume it asked for.
fn slid_by(drawn: &mut Drawn, pressed: Key) -> Option<u16> {
    key(drawn, pressed);
    let sent = said(drawn);
    let asked = volume_asked(&sent);
    for message in sent {
        go(drawn, message);
    }
    asked
}

#[test]
fn the_member_menus_volume_slider_steps_by_one_and_ten_and_goes_to_its_ends() {
    let (mut window, owls) =
        harness::moderator_in_call(&clock(), harness::ADMIN_PLACE, proto::rules::Grants::default());
    every_switch_on(&mut window, &clock(), owls);
    let mut drawn = shown(window);
    go(&mut drawn, WindowMessage::PersonMenu(owls, harness::member("bo")));
    let mut reached = false;
    for _ in 0..12 {
        key(&drawn, Key::Tab);
        if slid_by(&mut drawn, Key::Home) == Some(0) {
            reached = true;
            break;
        }
    }
    assert!(reached, "Tab reaches the slider, which Home takes to the least");
    let steps = [
        (Key::RightArrow, 1),
        (Key::PageUp, 11),
        (Key::LeftArrow, 10),
        (Key::PageDown, 0),
        (Key::End, 200),
        (Key::LeftArrow, 199),
        (Key::PageDown, 189),
    ];
    for (pressed, wanted) in steps {
        assert_eq!(slid_by(&mut drawn, pressed), Some(wanted), "{pressed:?}");
    }
}

/// A person with no picture shows the user glyph on their colour, never their letters; a server shows its first letter.
#[test]
fn a_person_without_a_picture_shows_the_glyph() {
    use slint::Model;
    let (mut window, owls) = populated();
    let page = screens::chat::Page {
        messages: vec![harness::said(2, 2, "bo", "hi")],
        older: false,
        newer: false,
        revision: 2,
    };
    drop(harness::tell(&mut window, &clock(), owls, harness::first_page(page)));
    let drawn = shown(window);
    let rows = drawn.shown.component().global::<ui::Chat<'_>>().get_content().list.rows;
    let faces: Vec<_> = (0..rows.row_count())
        .filter_map(|at| rows.row_data(at))
        .filter(|row| row.kind == ui::TimelineRow::Message && row.starts_run)
        .map(|row| row.face.avatar)
        .collect();
    assert!(!faces.is_empty(), "a run starts");
    for face in &faces {
        assert!(face.glyph && face.letters.is_empty() && !face.pictured, "the glyph alone: {face:?}");
    }
    let rail = drawn.window.open().map(|place| screens::Stand::server(place.server().shown())).expect("a server");
    assert_eq!(rail, screens::Stand::Letter("NO".into()), "a server stands for each word's first letter");
}
