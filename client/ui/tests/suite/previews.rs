//! Link previews: the card under a message is one press, named for the page and its host, that opens the link; the
//! bar over the composer is taken out by its way out while the link is read and once its preview is made.

use std::time::Instant;

use chat::{Body, Card, Mark, MarkKind};
use i_slint_backend_testing::AccessibleRole;
use screens::harness::{self, ADA, Clock};
use screens::{Clicked, DiscussionMessage, PREVIEW_PAUSE, PlaceMessage, PreviewMade, Window, WindowMessage};
use words::{Phrase, Sentence};

use crate::common::{labels, pressed, shown};
use crate::fixtures::WORDS;

const BUTTON: AccessibleRole = AccessibleRole::Button;
const URL: &str = "https://blog.example.invalid/week-12";
const HOST: &str = "blog.example.invalid";
const TITLE: &str = "Game night, week 12: the long campaign begins";
const RULES: &str = "https://games.example.invalid/rules";
const MAPS: &str = "https://maps.example.invalid/pack-2";
const OLD: &str = "https://games.example.invalid/old-rules";

#[test]
fn a_press_on_the_card_opens_the_link() {
    let mut message = harness::said(2, 6, ADA, URL);
    message.preview = Some(Card {
        url: URL.into(),
        host: HOST.into(),
        title: TITLE.into(),
        description: "Five players, one map and far too many snacks.".into(),
        picture: None,
    });
    let drawn = shown(crate::fixtures::chatting_with(message, &[proto::rules::Grant::ChannelRead]));
    let card = WORDS.say(&Sentence::OpenPreview { title: TITLE.into(), host: HOST.into() });
    let sent = pressed(&drawn, BUTTON, &card);
    assert!(matches!(&sent[..], [WindowMessage::Clicked(_, Clicked::Link(link))] if link == URL), "{sent:?}");
}

/// #general with the link typed in its composer and read; `made`, the preview made of it once it is.
fn composing(made: bool) -> Window {
    let mut clock = Clock(Instant::now());
    let (mut window, owls) = harness::chatting(&clock);
    harness::every_switch_on(&mut window, &clock, owls);
    harness::tell(&mut window, &clock, owls, harness::discussion(DiscussionMessage::Draft(format!("this week {URL}"))));
    clock.pass(PREVIEW_PAUSE);
    window.update(WindowMessage::Tick, clock.at());
    if made {
        let made = PreviewMade { url: URL.into(), title: TITLE.into(), description: String::new(), picture: None };
        let told =
            DiscussionMessage::Previewed { compose: harness::general_compose(), link: URL.into(), made: Some(made) };
        harness::tell(&mut window, &clock, owls, harness::discussion(told));
    }
    window
}

#[test]
fn the_bars_way_out_removes_the_preview_while_it_is_read_and_once_it_is_made() {
    for made in [false, true] {
        let drawn = shown(composing(made));
        let bar = if made { format!("{HOST} · {TITLE}") } else { WORDS.say(&Sentence::PreviewWaiting(HOST.into())) };
        assert!(crate::common::shows(&drawn, AccessibleRole::ListItem, &bar), "{made}: {:#?}", labels(&drawn));
        let sent = pressed(&drawn, BUTTON, &WORDS.phrase(Phrase::RemovePreview));
        assert!(
            matches!(&sent[..], [WindowMessage::At(_, PlaceMessage::Discussion(DiscussionMessage::RemovePreview))]),
            "{made}: {sent:?}"
        );
    }
}

/// A picture of the canvas's kind, `width` by `height`: a table over a darker floor.
fn scene(width: u32, height: u32) -> slint::Image {
    let horizon = height * 4 / 5;
    let pixels: Vec<u8> = (0..height)
        .flat_map(|y| {
            let [r, g, b] = if y < horizon { [0x2E, 0x5A, 0x43] } else { [0x5B, 0x3A, 0x24] };
            (0..width).flat_map(move |_| [r, g, b, 0xFF])
        })
        .collect();
    slint::Image::from_rgba8(slint::SharedPixelBuffer::<slint::Rgba8Pixel>::clone_from_slice(&pixels, width, height))
}

/// The card under a message, with the page's picture and without, is the reference in both schemes.
#[test]
fn the_link_preview_card_is_the_reference_with_a_picture_and_without() {
    use proto::files::FileId;
    use screens::ServerMessage;
    let thumbnail = FileId::from_bytes([6; FileId::LEN]);
    for (state, picture) in [("", true), ("-bare", false)] {
        let mut message = harness::said(2, 6, ADA, URL);
        message.preview = Some(Card {
            url: URL.into(),
            host: HOST.into(),
            title: TITLE.into(),
            description: "Five players, one map and far too many snacks. How the first session went, what broke, \
                          and what we are changing before the next one."
                .into(),
            picture: picture.then(|| chat::CardPicture {
                file: FileId::from_bytes([5; FileId::LEN]),
                width: 1600,
                height: 1200,
                thumbnail,
            }),
        });
        let mut drawn = shown(crate::fixtures::chatting_with(message, &[proto::rules::Grant::ChannelRead]));
        let owls = harness::id(&drawn.window, 0);
        crate::common::go(
            &mut drawn,
            WindowMessage::At(owls, PlaceMessage::Server(ServerMessage::FileReady(thumbnail))),
        );
        for painted in drawn.shown.painted() {
            if matches!(painted, ui::Painted::Picture { picture, .. } if picture == thumbnail) {
                drawn.shown.picture(&painted, scene(400, 300));
            }
        }
        let card = WORDS.say(&Sentence::OpenPreview { title: TITLE.into(), host: HOST.into() });
        crate::common::part_both(
            &mut drawn,
            &ui::headless::Part::control(BUTTON, &card),
            &format!("chat-preview{state}"),
        );
    }
}

/// `text` as a body with every address in `addresses` marked a link, as the server tells it.
fn linked(text: String, addresses: &[&str]) -> Body {
    let marks = addresses
        .iter()
        .map(|address| {
            let at = text.split(*address).next().expect("in the text").chars().count();
            Mark { range: at..at + address.chars().count(), kind: MarkKind::Link }
        })
        .collect();
    Body::new(text, marks).expect("marks in the text")
}

/// The canvas's `messages.link.bracketed`: Bo's second link and Ada's written `<…>`, drawn as links without their
/// brackets, Bo's one plain link keeping its card, Ada's earning none, and a bracketed link typed in the draft.
#[test]
fn messages_link_bracketed_is_the_reference_in_both_schemes() {
    use proto::files::FileId;
    use screens::ServerMessage;

    let clock = Clock(Instant::now());
    let (mut window, owls) = harness::chatting(&clock);
    harness::every_switch_on(&mut window, &clock, owls);
    let grace = harness::said(11, 11, "grace", "anything to read before Thursday?");
    let bo_text = format!("rules {RULES} and maps <{MAPS}>");
    let mut bo = harness::said(12, 12, "bo", &bo_text);
    bo.body = Some(linked(bo_text, &[RULES, MAPS]));
    let thumbnail = FileId::from_bytes([7; FileId::LEN]);
    bo.preview = Some(Card {
        url: RULES.into(),
        host: "games.example.invalid".into(),
        title: "House rules for Thursday night".into(),
        description: "Who brings the board, how scoring works when someone leaves early, and the snack rota.".into(),
        picture: Some(chat::CardPicture {
            file: FileId::from_bytes([8; FileId::LEN]),
            width: 1600,
            height: 1200,
            thumbnail,
        }),
    });
    let ada_text = format!("the old page is <{OLD}>, ignore it");
    let mut ada = harness::said(13, 13, ADA, &ada_text);
    ada.body = Some(linked(ada_text.clone(), &[OLD]));
    let page = chat::Page { messages: vec![grace, bo, ada], older: false, newer: false, revision: 13 };
    harness::tell(&mut window, &clock, owls, harness::first_page(page));
    harness::tell(&mut window, &clock, owls, PlaceMessage::Server(ServerMessage::FileReady(thumbnail)));
    harness::tell(&mut window, &clock, owls, harness::discussion(DiscussionMessage::Draft(ada_text)));
    let mut drawn = shown(window);
    for painted in drawn.shown.painted() {
        if matches!(painted, ui::Painted::Picture { picture, .. } if picture == thumbnail) {
            drawn.shown.picture(&painted, scene(400, 300));
        }
    }
    crate::common::part_both(
        &mut drawn,
        &ui::headless::Part::component("MessageList").span(ui::headless::Part::component("Bottom")),
        "messages-link-bracketed",
    );
}

/// The bar over the composer once the preview is made and while the link is read is the reference in both schemes.
#[test]
fn the_bar_over_the_composer_is_the_reference_while_the_link_is_read_and_once_it_is_made() {
    for (state, made) in [("", true), ("-loading", false)] {
        let mut drawn = shown(composing(made));
        let bar = if made { format!("{HOST} · {TITLE}") } else { WORDS.say(&Sentence::PreviewWaiting(HOST.into())) };
        let part = ui::headless::Part::control(AccessibleRole::ListItem, &bar);
        crate::common::part_both(&mut drawn, &part, &format!("chat-compose-preview{state}"));
    }
}
