//! Link previews: the card under a message is one press, named for the page and its host, that opens the link; the
//! bar over the composer is taken out by its way out while the link is read and once its preview is made.

use std::time::Instant;

use chat::Card;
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
        crate::common::pointer_gone(&mut drawn);
        crate::common::in_each_scheme(&drawn, |drawn, scheme| {
            let found = crate::common::control(drawn, BUTTON, &card);
            let frame = crate::common::cropped(drawn, &found, design::Space::S.px());
            ui::refs::assert(&format!("chat-preview{state}-{scheme}"), &frame);
        });
    }
}

/// The bar over the composer once the preview is made and while the link is read is the reference in both schemes.
#[test]
fn the_bar_over_the_composer_is_the_reference_while_the_link_is_read_and_once_it_is_made() {
    for (state, made) in [("", true), ("-loading", false)] {
        let mut drawn = shown(composing(made));
        let bar = if made { format!("{HOST} · {TITLE}") } else { WORDS.say(&Sentence::PreviewWaiting(HOST.into())) };
        crate::common::pointer_gone(&mut drawn);
        crate::common::in_each_scheme(&drawn, |drawn, scheme| {
            let found = crate::common::control(drawn, AccessibleRole::ListItem, &bar);
            let frame = crate::common::cropped(drawn, &found, design::Space::S.px());
            ui::refs::assert(&format!("chat-compose-preview{state}-{scheme}"), &frame);
        });
    }
}
