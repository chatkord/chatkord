//! Server settings › Emoji: a card whose picture the host does not hold yet shows its name in the picture's place;
//! Rename, Delete and Upload send theirs, Upload taking no press once the server is full; a field renaming a card
//! takes what is typed, saves by Enter or save and leaves by Escape or cancel, and one opened by an upload saves by
//! Enter.

use std::time::Instant;

use i_slint_backend_testing::AccessibleRole;
use proto::files::FileId;
use proto::rules::{Grant, MAX_EMOJI};
use screens::harness::{self, Clock};
use screens::picture_row::Picked;
use screens::{
    EmojiMessage, EmojiPageMessage, Page, PageMessage, Pick, PlaceMessage, ServerEmoji, ServerMessage, Window,
    WindowMessage,
};
use slint::platform::Key;
use ui::headless::{self, Drawn};
use words::Sentence;

use crate::common::{control, go, key, labels, pressed, said, shown, typed};
use crate::fixtures::WORDS;

const BUTTON: AccessibleRole = AccessibleRole::Button;

fn file(at: u16) -> FileId {
    let mut bytes = [9; FileId::LEN];
    bytes[..2].copy_from_slice(&at.to_be_bytes());
    FileId::from_bytes(bytes)
}

fn own(at: u16, name: &str) -> ServerEmoji {
    ServerEmoji {
        id: chat::EmojiId::parse(&format!("e{at}")).unwrap(),
        name: proto::rules::emoji_name(name).unwrap(),
        file: file(at),
        made_by: None,
    }
}

/// Night Owls's Emoji page open to an account holding Manage emoji, the server holding `emoji`.
fn page(emoji: Vec<ServerEmoji>) -> Window {
    let clock = Clock(Instant::now());
    let (mut window, owls) = harness::holding(&clock, [Grant::ManageEmoji].into_iter().collect());
    for added in emoji {
        harness::tell(&mut window, &clock, owls, PlaceMessage::Emoji(EmojiMessage::Added(added)));
    }
    window.update(WindowMessage::Pick(owls, Pick::Settings), clock.at());
    harness::tell(&mut window, &clock, owls, PlaceMessage::Page(PageMessage::Settings(Page::Emoji)));
    window
}

fn two() -> Vec<ServerEmoji> {
    vec![own(1, "party_owl"), own(2, "gg_star")]
}

fn on_page(sent: &[WindowMessage]) -> Vec<&EmojiPageMessage> {
    sent.iter()
        .filter_map(|message| match message {
            WindowMessage::At(_, PlaceMessage::Page(PageMessage::Emoji(said))) => Some(said),
            _ => None,
        })
        .collect()
}

/// Whether the picture of the card named `name` draws its name in the picture's place: a text of it centred there.
fn named_in_its_picture(drawn: &Drawn, name: &str) -> bool {
    let picture = control(drawn, AccessibleRole::Image, name);
    headless::laid(drawn.shown.component()).into_iter().any(|(element, _)| {
        let (at, size) = (element.absolute_position(), element.size());
        let (x, y) = (at.x + size.width / 2.0, at.y + size.height / 2.0);
        (headless::is_a(&element, "Text") || headless::is_a(&element, "Label"))
            && element.accessible_label().is_some_and(|said| said == name)
            && size.width > 0.0
            && (x - picture.centre.x).abs() < 0.5
            && (y - picture.centre.y).abs() < 0.5
    })
}

#[test]
fn a_card_without_its_picture_shows_its_name() {
    let mut drawn = shown(page(two()));
    assert!(named_in_its_picture(&drawn, ":party_owl:"), "not held yet: its name stands in: {:#?}", labels(&drawn));
    let owls = harness::id(&drawn.window, 0);
    go(&mut drawn, WindowMessage::At(owls, PlaceMessage::Server(ServerMessage::FileReady(file(1)))));
    assert!(!named_in_its_picture(&drawn, ":party_owl:"), "held: the picture shows");
    assert!(named_in_its_picture(&drawn, ":gg_star:"), "the other is still not held");
}

#[test]
fn rename_delete_and_upload_send_theirs_and_upload_is_off_when_the_server_is_full() {
    let drawn = shown(page(two()));
    let rename = pressed(&drawn, BUTTON, &WORDS.say(&Sentence::RenameEmoji("party_owl".into())));
    assert!(matches!(on_page(&rename)[..], [EmojiPageMessage::Rename(id)] if id.as_str() == "e1"), "{rename:?}");
    let delete = pressed(&drawn, BUTTON, &WORDS.say(&Sentence::DeleteEmoji("gg_star".into())));
    assert!(matches!(on_page(&delete)[..], [EmojiPageMessage::Delete(id)] if id.as_str() == "e2"), "{delete:?}");
    let upload = WORDS.phrase(words::Phrase::UploadEmoji).into_owned();
    let sent = pressed(&drawn, BUTTON, &upload);
    assert!(matches!(on_page(&sent)[..], [EmojiPageMessage::Upload]), "{sent:?}");
    let most = u16::try_from(MAX_EMOJI).unwrap();
    let full = shown(page((1..=most).map(|at| own(at, &format!("owl_{at}"))).collect()));
    assert_eq!(control(&full, BUTTON, &upload).element.accessible_enabled(), Some(false), "full: off");
    assert!(on_page(&pressed(&full, BUTTON, &upload)).is_empty(), "and takes no press");
}

/// The Emoji page with :party_owl:'s name field open.
fn renaming() -> Drawn {
    let mut drawn = shown(page(two()));
    let owls = harness::id(&drawn.window, 0);
    let rename = EmojiPageMessage::Rename(chat::EmojiId::parse("e1").unwrap());
    go(&mut drawn, WindowMessage::At(owls, PlaceMessage::Page(PageMessage::Emoji(rename))));
    drawn
}

#[test]
fn the_renamed_card_types_saves_and_cancels() {
    let drawn = renaming();
    typed(&drawn, "_wave");
    let sent = said(&drawn);
    assert!(
        on_page(&sent)
            .iter()
            .any(|said| matches!(said, EmojiPageMessage::Draft(name) if name.starts_with("party_owl"))),
        "the field took the keyboard as it opened: {sent:?}"
    );
    key(&drawn, Key::Return);
    assert!(matches!(on_page(&said(&drawn))[..], [EmojiPageMessage::Save]));
    key(&drawn, Key::Escape);
    let escaped = said(&drawn);
    assert!(matches!(on_page(&escaped)[..], [EmojiPageMessage::Cancel]), "{escaped:?}");
    let save = pressed(&drawn, BUTTON, &WORDS.phrase(words::Phrase::EditSave));
    assert!(matches!(on_page(&save)[..], [EmojiPageMessage::Save]), "{save:?}");
    let cancel = pressed(&drawn, BUTTON, &WORDS.phrase(words::Phrase::EditCancel));
    assert!(matches!(on_page(&cancel)[..], [EmojiPageMessage::Cancel]), "{cancel:?}");
}

/// Upload pressed and the picture up, the new emoji's name field opens and takes the keyboard by itself: Enter saves
/// the name and never presses Upload again.
#[test]
fn enter_in_a_name_field_that_opened_after_upload_saves_it() {
    let mut drawn = shown(page(two()));
    let owls = harness::id(&drawn.window, 0);
    let upload = pressed(&drawn, BUTTON, &WORDS.phrase(words::Phrase::UploadEmoji));
    let at = |message| WindowMessage::At(owls, PlaceMessage::Page(PageMessage::Emoji(message)));
    for message in upload {
        go(&mut drawn, message);
    }
    go(&mut drawn, at(EmojiPageMessage::Picked(Picked::File(vec![1, 2, 3]))));
    go(&mut drawn, at(EmojiPageMessage::Uploaded(Ok(file(7)))));
    key(&drawn, Key::Return);
    let entered = said(&drawn);
    assert!(matches!(on_page(&entered)[..], [EmojiPageMessage::Save]), "the field's Enter, not Upload's: {entered:?}");
}

/// The canvas's twelve, added by grace, mira and Bo.
const CANVAS: [(&str, &str); 12] = [
    ("owlwave", "grace"),
    ("owl_sleepy", "grace"),
    ("party_owl", "mira"),
    ("gold_die", "bo"),
    ("red_die", "bo"),
    ("trophy", "grace"),
    ("tomato", "mira"),
    ("owl_heart", "mira"),
    ("night", "grace"),
    ("gamepad", "bo"),
    ("pizza", "bo"),
    ("gg_star", "mira"),
];

/// The canvas's twelve, and to `count` more named to list after them.
fn canvas(count: usize) -> Vec<ServerEmoji> {
    let named = |at: usize, name: &str, by: &str| ServerEmoji {
        made_by: Some(harness::member(by)),
        ..own(u16::try_from(at + 1).unwrap(), name)
    };
    let more = (CANVAS.len()..count).map(|at| named(at, &format!("zz_{at:03}"), "grace"));
    CANVAS.iter().enumerate().map(|(at, (name, by))| named(at, name, by)).chain(more).collect()
}

/// Every picture the page shows held and painted flat, a colour of its own each.
fn pictured(drawn: &mut Drawn) {
    let owls = harness::id(&drawn.window, 0);
    let held: Vec<FileId> = (1..=12).map(file).collect();
    for each in &held {
        go(drawn, WindowMessage::At(owls, PlaceMessage::Server(ServerMessage::FileReady(*each))));
    }
    for painted in drawn.shown.painted() {
        let at = match painted {
            ui::Painted::Picture { picture, .. } => held.iter().position(|each| *each == picture),
            _ => None,
        };
        if let Some(at) = at {
            let step = u8::try_from(at).unwrap();
            let pixels = [step.wrapping_mul(40), 200 - step * 10, 90, 255].repeat(64);
            let image = slint::SharedPixelBuffer::<slint::Rgba8Pixel>::clone_from_slice(&pixels, 8, 8);
            drawn.shown.picture(&painted, slint::Image::from_rgba8(image));
        }
    }
}

#[test]
fn the_page_is_the_reference_listed_renamed_refused_and_full() {
    let at = |message| PlaceMessage::Page(PageMessage::Emoji(message));
    let owlwave = || chat::EmojiId::parse("e1").unwrap();
    let states: [(&str, usize, Vec<EmojiPageMessage>); 4] = [
        ("", 12, Vec::new()),
        ("-rename", 12, vec![EmojiPageMessage::Rename(owlwave()), EmojiPageMessage::Draft("owl_wave".into())]),
        (
            "-refused",
            12,
            vec![
                EmojiPageMessage::Rename(owlwave()),
                EmojiPageMessage::Draft("owl wave!".into()),
                EmojiPageMessage::Save,
            ],
        ),
        ("-full", MAX_EMOJI, Vec::new()),
    ];
    for (state, count, then) in states {
        let mut window = page(canvas(count));
        let owls = harness::id(&window, 0);
        harness::people_listed(&mut window, &Clock(Instant::now()), owls);
        for message in then {
            drop(harness::tell(&mut window, &Clock(Instant::now()), owls, at(message)));
        }
        let mut drawn = Drawn::new(window, design::Scheme::Dark, slint::PhysicalSize::new(1280, 768));
        crate::common::settle(&mut drawn);
        pictured(&mut drawn);
        crate::common::in_each_scheme(&drawn, |drawn, scheme| {
            let page = crate::common::stage(drawn);
            ui::refs::assert(&format!("server-emoji{state}-{scheme}"), &crate::common::cropped(drawn, &page, 0.0));
        });
    }
}
