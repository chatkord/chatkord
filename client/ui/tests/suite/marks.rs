//! What a message's words name: each mark a reader can open is one press that sends what it names, a hidden spoiler
//! is pressed open, and a mark the reader cannot open is drawn as its text alone.

use chat::{Body, Mark, MarkKind};
use i_slint_backend_testing::AccessibleRole;
use proto::rules::Grant;
use screens::harness::{self, ADA};
use screens::{Clicked, DiscussionMessage, PlaceMessage, WindowMessage};
use terms::{ChannelId, MemberId, RoleId};

use crate::common::{labels, pressed, shown};
use crate::fixtures::{WORDS, chatting_with};

const BUTTON: AccessibleRole = AccessibleRole::Button;
const GRACE: &str = "grace";
const REGULARS: &str = "regulars";
const LINK: &str = "https://games.example.invalid/rules";
const READ: [Grant; 2] = [Grant::ChannelRead, Grant::SendMessage];

/// The marks of `text` where each `(written, kind)` first stands in it.
fn marked(text: &str, marks: &[(&str, MarkKind)]) -> Body {
    let marks = marks
        .iter()
        .map(|(written, kind)| {
            let from = text.split(written).next().unwrap().chars().count();
            Mark { range: from..from + written.chars().count(), kind: kind.clone() }
        })
        .collect();
    Body::new(text, marks).unwrap()
}

/// Ada's message at place 2 of #general holding `body`.
fn saying(body: Body) -> chat::Message {
    let mut message = harness::said(2, 6, ADA, "");
    message.body = Some(body);
    message
}

#[test]
fn a_press_on_a_mark_sends_what_it_names_and_one_on_a_hidden_spoiler_shows_it() {
    let text = format!("@grace #general @Regulars {LINK} @everyone ||the owl did it||");
    let body = marked(
        &text,
        &[
            ("@grace", MarkKind::Mention(MemberId::parse(GRACE).unwrap())),
            ("#general", MarkKind::Channel(harness::channel_id("general"))),
            ("@Regulars", MarkKind::Role(RoleId::parse(REGULARS).unwrap())),
            (LINK, MarkKind::Link),
            ("@everyone", MarkKind::Everyone),
        ],
    );
    let drawn = shown(chatting_with(saying(body), &READ));
    let clicked = |label: &str| match &pressed(&drawn, BUTTON, label)[..] {
        [WindowMessage::Clicked(_, clicked)] => clicked.clone(),
        other => panic!("{label}: {other:?}"),
    };
    assert_eq!(clicked("@grace"), Clicked::Mention(MemberId::parse(GRACE).unwrap()));
    assert_eq!(clicked("#general"), Clicked::Channel(harness::channel_id("general")));
    assert_eq!(clicked("@Regulars"), Clicked::Role(RoleId::parse(REGULARS).unwrap()));
    assert_eq!(clicked(LINK), Clicked::Link(LINK.to_owned()));
    assert!(
        !labels(&drawn).iter().any(|said| said.ends_with("@everyone") && said.starts_with("Button")),
        "everyone names no one to open"
    );
    let hidden = WORDS.phrase(words::Phrase::SpoilerHidden).into_owned();
    let sent = pressed(&drawn, BUTTON, &hidden);
    assert!(
        matches!(&sent[..], [WindowMessage::At(_, PlaceMessage::Discussion(DiscussionMessage::Reveal(..)))]),
        "{sent:?}"
    );
}

/// A channel the reader cannot open and a link the window cannot open are drawn as the plain words are, and are no
/// press.
#[test]
fn a_channel_mark_the_reader_cannot_open_and_a_link_the_window_cannot_open_are_their_text_alone() {
    let text = "#staff-room chatkord://games.example.invalid/join/code";
    let body = marked(
        text,
        &[
            ("#staff-room", MarkKind::Channel(ChannelId::parse("staff-room").unwrap())),
            ("chatkord://games.example.invalid/join/code", MarkKind::Link),
        ],
    );
    let marks = shown(chatting_with(saying(body), &READ));
    let plain = shown(chatting_with(saying(Body::plain(text)), &READ));
    let buttons =
        |drawn: &ui::headless::Drawn| labels(drawn).into_iter().filter(|said| said.starts_with("Button ")).count();
    assert_eq!(buttons(&marks), buttons(&plain), "no press: {:#?}", labels(&marks));
    assert!(marks.draw() == plain.draw(), "no ground, no underline and no link colour");
}

/// The picture of the server's :owl:.
fn owl_file() -> proto::files::FileId {
    proto::files::FileId::from_bytes([5; proto::files::FileId::LEN])
}

/// The canvas's chat.format in #general, every style and every kind of mark one message each, the server's :owl:
/// among them, its picture held and painted where `owl_held`, with Regulars a role of its own colour.
fn every_style(owl_held: bool) -> ui::headless::Drawn {
    use screens::{EmojiMessage, ServerEmoji, ServerMessage};
    let clock = harness::Clock(std::time::Instant::now());
    let (mut window, owls) = harness::chatting(&clock);
    harness::standing(&mut window, &clock, owls, &READ);
    harness::people_listed(&mut window, &clock, owls);
    let mut roles = harness::server_roles();
    let mut regulars = harness::role_entry(REGULARS, "Regulars", proto::rules::Place::at(7), &[]);
    regulars.colour = Some("#E2A6FF".into());
    roles.push(regulars);
    harness::tell(&mut window, &clock, owls, PlaceMessage::Server(ServerMessage::RolesListed(Ok(roles))));
    let owl = chat::EmojiId::parse("e-owl").unwrap();
    let file = owl_file();
    let added = ServerEmoji { id: owl.clone(), name: proto::rules::emoji_name("owl").unwrap(), file, made_by: None };
    harness::tell(&mut window, &clock, owls, PlaceMessage::Emoji(EmojiMessage::Added(added)));
    let everyone = "@everyone the game moves to #general this week, @Regulars you host";
    let linked = format!("@grace full rules: {LINK}");
    let bodies = [
        (
            "grace",
            Body::plain(
                "**Saturday, 20:00 sharp.** *Bring snacks*, __no spoilers__, and it's ~~19:30~~ 20:00 now. Roll with \
             `/roll 2d6`.",
            ),
        ),
        ("bo", Body::plain("house rules, so nobody argues:\n```\ndoubles roll again\nthree doubles: skip a turn\n```")),
        (
            "mira",
            marked(
                "> doubles roll again\nthat one always starts a fight :owl:",
                &[(":owl:", MarkKind::CustomEmoji(owl))],
            ),
        ),
        (
            "grace",
            marked(
                everyone,
                &[
                    ("@everyone", MarkKind::Everyone),
                    ("#general", MarkKind::Channel(harness::channel_id("general"))),
                    ("@Regulars", MarkKind::Role(RoleId::parse(REGULARS).unwrap())),
                ],
            ),
        ),
        ("bo", marked("@here the twist is ||the owl did it||", &[("@here", MarkKind::Here)])),
        (
            "mira",
            marked(&linked, &[("@grace", MarkKind::Mention(MemberId::parse(GRACE).unwrap())), (LINK, MarkKind::Link)]),
        ),
    ];
    for (place, (who, body)) in (2..).zip(bodies) {
        let mut message = harness::said(place, place + 5, who, "");
        message.body = Some(body);
        harness::tell(&mut window, &clock, owls, harness::told(message));
    }
    if owl_held {
        harness::tell(&mut window, &clock, owls, PlaceMessage::Server(ServerMessage::FileReady(file)));
    }
    let mut drawn = ui::headless::Drawn::new(window, design::Scheme::Dark, slint::PhysicalSize::new(1280, 768));
    crate::common::settle(&mut drawn);
    assert_eq!(paint_owl(&mut drawn), owl_held, "the picture is named only where it is held");
    drawn
}

/// The :owl:'s picture painted wherever the view names it; whether it names it.
fn paint_owl(drawn: &mut ui::headless::Drawn) -> bool {
    let mut named = false;
    for painted in drawn.shown.painted() {
        if matches!(painted, ui::Painted::Picture { picture, .. } if picture == owl_file()) {
            let pixels: Vec<u8> = (0..16 * 16)
                .flat_map(|at| {
                    let (x, y) = (at % 16, at / 16);
                    if (5..8).contains(&x) && (5..8).contains(&y) {
                        [0x22, 0x1A, 0x26, 0xFF]
                    } else {
                        [0xC2, 0x6A, 0x2E, 0xFF]
                    }
                })
                .collect();
            let image = slint::SharedPixelBuffer::<slint::Rgba8Pixel>::clone_from_slice(&pixels, 16, 16);
            drawn.shown.picture(&painted, slint::Image::from_rgba8(image));
            named = true;
        }
    }
    named
}

/// Every style and mark with the spoiler hidden, then shown, each the reference in both schemes.
#[test]
fn every_style_and_mark_is_the_reference_with_the_spoiler_hidden_and_shown() {
    let mut drawn = every_style(true);
    crate::common::part_both(&mut drawn, &ui::headless::Part::component("PlaceContent"), "chat-format");
    let hidden = WORDS.phrase(words::Phrase::SpoilerHidden).into_owned();
    let revealed = pressed(&drawn, BUTTON, &hidden);
    for message in revealed {
        drop(drawn.window.update(message, crate::common::now()));
    }
    drawn.shown.show(&drawn.window);
    crate::common::part_both(&mut drawn, &ui::headless::Part::component("MessageList"), "chat-format-spoiler");
}

/// A server emoji whose picture the host does not hold yet stands as its `:name:` in its line, and is its picture once
/// the host holds it.
#[test]
fn a_server_emoji_is_its_name_until_its_picture_is_held() {
    use screens::{PlaceMessage, ServerMessage};
    let mut drawn = every_style(false);
    crate::common::part_both(&mut drawn, &ui::headless::Part::component("MessageList"), "chat-format-emoji-name");
    let owls = drawn.window.places()[0].id();
    let ready = WindowMessage::At(owls, PlaceMessage::Server(ServerMessage::FileReady(owl_file())));
    drop(drawn.window.update(ready, crate::common::now()));
    drawn.shown.show(&drawn.window);
    crate::common::settle(&mut drawn);
    assert!(paint_owl(&mut drawn), "its row is drawn again with the picture");
    crate::common::part_both(&mut drawn, &ui::headless::Part::component("PlaceContent"), "chat-format");
}
