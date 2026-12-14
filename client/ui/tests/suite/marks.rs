//! What a message's words name: each mark a reader can open is one press that sends what it names, a hidden spoiler
//! is pressed open, and a mark the reader cannot open is drawn as its text alone.

use chat::{Body, Mark, MarkKind};
use i_slint_backend_testing::AccessibleRole;
use proto::rules::Grant;
use screens::harness::{self, ADA};
use screens::{Clicked, DiscussionMessage, PlaceMessage, WindowMessage};
use terms::{ChannelId, MemberId, RoleId};

use crate::common::{SIZE, control, labels, named_in, now, pressed, shown, shows};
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

/// A masked link is its shown text drawn as a link: a press sends its target, and the pointer on it reads the whole
/// address below it behind a warning mark.
#[test]
fn a_masked_link_is_its_text_that_opens_its_address_and_names_it_under_the_pointer() {
    use design::Scheme;
    use ui::headless::{Drawn, Part};
    let text = format!("read [the rules]({LINK}) first");
    let body = marked(&text, &[(LINK, MarkKind::Link)]);
    for scheme in Scheme::ALL {
        let mut drawn = Drawn::new(chatting_with(saying(body.clone()), &READ), scheme, SIZE);
        drawn.settle(now);
        assert!(!labels(&drawn).iter().any(|said| said.contains("games.example")), "the form's rest is left out");
        drawn.matches_part(&Part::control(BUTTON, "the rules"), &named_in("marks-masked-link", scheme));
        crate::common::hover(&drawn, control(&drawn, BUTTON, "the rules").centre);
        ui::headless::wait(crate::common::PAST_TOOLTIP_DELAY);
        slint::platform::update_timers_and_animations();
        drop(drawn.draw());
        assert!(shows(&drawn, AccessibleRole::Text, LINK), "the address: {:?}", labels(&drawn));
        drawn.matches_part(&Part::component("AddressBubble").layered(), &named_in("tip-link-address", scheme));
        let sent = pressed(&drawn, BUTTON, "the rules");
        assert!(matches!(&sent[..], [WindowMessage::Clicked(_, Clicked::Link(link))] if link == LINK), "{sent:?}");
    }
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

/// A time token is the reader's clock in their zone, on its own faint ground, in both schemes.
#[test]
fn a_time_token_is_drawn_as_the_reader_s_clock_on_its_faint_ground() {
    let body = Body::plain("kick-off <t:1618936830:F>, doors at <t:1618936830:t>, **and again <t:1618936830:s>**");
    let mut drawn = shown(chatting_with(saying(body), &READ));
    let said = labels(&drawn).join("\n");
    assert!(said.contains("Tuesday, 20 April 2021 4:40 PM"), "the whole date in the reader's zone: {said}");
    assert!(!said.contains("<t:"), "the token is not shown as written: {said}");
    crate::common::part_both(&mut drawn, &ui::headless::Part::component("MessageList"), "chat-time-token");
}

/// A fenced block that names its language is drawn in the classes' inks of the scheme, the reference in both.
#[test]
fn a_highlighted_block_is_drawn_in_its_scheme_s_inks() {
    let body = Body::plain(
        "```rs\n// the table\nfn roll(sides: u32) -> u32 {\n    let name = \"owl\";\n    sides * 2 + 7\n}\n```\n\
         ```nosuchlanguage\nfn roll(sides: u32) -> u32 {}\n```",
    );
    let mut drawn = shown(chatting_with(saying(body), &READ));
    crate::common::pointer_gone(&mut drawn);
    let part = ui::headless::Part::component("MessageList");
    crate::common::in_each_scheme(&drawn, |drawn, scheme| {
        drawn.shown.show(&drawn.window);
        drawn.matches_part(&part, &format!("chat-code-highlighted-{scheme}"));
    });
}

/// A fenced block's long lines wrap inside its box, a word that will not fit broken anywhere, the reference in both.
#[test]
fn a_code_blocks_long_lines_wrap_inside_its_box() {
    let line = "cargo test --workspace --all-features -- --nocapture --test-threads=1 ".repeat(4);
    let body = Body::plain(format!("```sh\n{line}\n{}\n```", "x".repeat(160)));
    let mut drawn = shown(chatting_with(saying(body), &READ));
    shown_both(&mut drawn, "chat-code-wrapped");
}

/// An `ansi` block's colours, bold and underline in the scheme's inks, every other sequence left out, the reference
/// in both.
#[test]
fn an_ansi_blocks_colours_are_drawn_in_its_scheme_s_inks() {
    let inks: String = (30..38).chain(90..98).map(|code| format!("\u{1b}[{code}m{code} ")).collect();
    let rest = "\u{1b}[0m\n\u{1b}[1mbold\u{1b}[22m \u{1b}[4munderlined\u{1b}[24m \u{1b}[41;97m on red \u{1b}[0m \
                \u{1b}[44m on blue \u{1b}[0m \u{1b}[38;5;196mno extended colour\u{1b}[0m \u{1b}[2Jno clear";
    let body = Body::plain(format!("```ansi\n{inks}{rest}\n```"));
    let mut drawn = shown(chatting_with(saying(body), &READ));
    shown_both(&mut drawn, "chat-code-ansi");
}

/// A code block's copy button shows under the pointer, and once pressed and copied says so with a check, the
/// reference in both; what it copies is the block's text, its sequences left out.
#[test]
fn a_code_blocks_copy_button_shows_under_the_pointer_and_says_copied_once_it_copied() {
    let body = Body::plain("The build says:\n```ansi\n\u{1b}[32mok\u{1b}[0m the build\n```");
    let mut drawn = shown(chatting_with(saying(body), &READ));
    let part = ui::headless::Part::component("MessageList");
    crate::common::pointer_gone(&mut drawn);
    let button = crate::common::control(&drawn, AccessibleRole::Button, "Copy code");
    crate::common::in_each_scheme(&drawn, |drawn, scheme| {
        drawn.shown.show(&drawn.window);
        crate::common::hover(drawn, button.centre);
        drawn.matches_part(&part, &format!("chat-code-copy-hover-{scheme}"));
    });
    let asked = pressed(&drawn, AccessibleRole::Button, "Copy code");
    let copy = asked
        .iter()
        .find(|said| {
            matches!(said, WindowMessage::At(_, PlaceMessage::Discussion(DiscussionMessage::CopyCode { block: 0, .. })))
        })
        .cloned()
        .unwrap_or_else(|| panic!("the press asks for its block: {asked:?}"));
    crate::common::go(&mut drawn, copy);
    assert_eq!(ui::headless::clipped().as_deref(), Some("ok the build"), "the block's text, its sequences left out");
    crate::common::go(&mut drawn, WindowMessage::Copied(Ok(())));
    assert!(crate::common::shows(&drawn, AccessibleRole::Button, "Copied"), "{:?}", labels(&drawn));
    crate::common::in_each_scheme(&drawn, |drawn, scheme| {
        drawn.shown.show(&drawn.window);
        drawn.matches_part(&part, &format!("chat-code-copy-copied-{scheme}"));
    });
}

/// The message list shown again in each scheme, so its bodies take that scheme's inks, the pointer gone, is the
/// reference `{name}-light` and `{name}-dark`.
fn shown_both(drawn: &mut ui::headless::Drawn, name: &str) {
    crate::common::pointer_gone(drawn);
    let part = ui::headless::Part::component("MessageList");
    crate::common::in_each_scheme(drawn, |drawn, scheme| {
        drawn.shown.show(&drawn.window);
        drawn.matches_part(&part, &format!("{name}-{scheme}"));
    });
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

/// One message at place 2 of #general holding `text`, drawn in a window of the canvas's size.
fn block_message(who: &str, text: &str) -> ui::headless::Drawn {
    let clock = harness::Clock(std::time::Instant::now());
    let (mut window, owls) = harness::chatting(&clock);
    harness::standing(&mut window, &clock, owls, &READ);
    harness::people_listed(&mut window, &clock, owls);
    let mut message = harness::said(2, 7, who, "");
    message.body = Some(Body::plain(text));
    harness::tell(&mut window, &clock, owls, harness::told(message));
    let mut drawn = ui::headless::Drawn::new(window, design::Scheme::Dark, slint::PhysicalSize::new(1280, 768));
    crate::common::settle(&mut drawn);
    drawn
}

/// Headings, lists nested and numbered, and subtext, the reference in both schemes.
#[test]
fn headings_lists_and_subtext_are_the_reference() {
    let text = "# Night Owls handbook\nEverything you need for the first meeting.\n## Before you come\n- bring the book, \
                any edition\n- a snack to share\n  - anything but crisps\n- your notes, if you kept any\n## On the night\n\
                1. arrive by 20:00\n2. talk through the ending\n3. vote on the next book\n### Afterwards\nLeave the \
                room as you found it.\n-# last updated by grace";
    let mut drawn = block_message("grace", text);
    crate::common::part_both(&mut drawn, &ui::headless::Part::component("MessageList"), "chat-markdown");
}

/// The five alerts, each its colour, icon and word, the reference in both schemes.
#[test]
fn the_five_alerts_are_the_reference() {
    let text = "> [!NOTE]\n> The room is on the second floor.\n\n> [!TIP]\n> The caf\u{e9} downstairs stays open late.\n\n\
                > [!IMPORTANT]\n> Bring your own copy; the library ones are out.\n\n> [!WARNING]\n> Spoilers for the \
                whole book from here.\n\n> [!CAUTION]\n> The lift is out until Friday.";
    let mut drawn = block_message("mira", text);
    crate::common::part_both(&mut drawn, &ui::headless::Part::component("MessageList"), "chat-alerts");
}

const TABLE: &str = "Next up:\n| Book | Host | Date |\n| :-- | :-: | --: |\n| The Long Night | grace | 9 Jan |\n| A Field Guide to \
                     **Owls** | Bo | 23 Jan |\n| `Owls`, ~~old~~ | mira | 6 Feb |\nSee you there.";

const WIDE: &str = "| Book | Why we chose it | Where we meet | What to bring |\n| --- | --- | --- | --- |\n| The Long Night | \
                    a slow mystery in a house with too many clocks | the second floor, by the window | your notes and \
                    a snack to share |\n| A Field Guide to Owls | every chapter ends with a photograph of the bird | \
                    the cafe downstairs, if the lift is out | the guide itself, any edition |";

/// A table, in both schemes: its header, odd and even rows, the alignment of each column, marks inside its cells.
#[test]
fn a_table_is_the_reference_in_both_schemes() {
    let mut drawn = block_message("grace", TABLE);
    crate::common::part_both(&mut drawn, &ui::headless::Part::component("MessageList"), "chat-table");
}

/// A table wider than the message scrolls across: its left end, then its right end.
#[test]
fn a_table_wider_than_the_message_scrolls_across_to_each_end() {
    use slint::ComponentHandle;
    use slint::platform::WindowEvent;
    let mut drawn = block_message("mira", WIDE);
    crate::common::part_both(&mut drawn, &ui::headless::Part::component("MessageList"), "chat-table-wide-left");
    let list = drawn.found(&ui::headless::Part::component("MessageList"));
    let at = slint::LogicalPosition::new(list.at.x + list.size.width / 2.0, list.at.y + list.size.height - 60.0);
    for _ in 0..3 {
        drawn.shown.component().window().dispatch_event(WindowEvent::PointerScrolled {
            position: at,
            delta_x: -2000.0,
            delta_y: 0.0,
        });
        crate::common::settle(&mut drawn);
    }
    crate::common::part_both(&mut drawn, &ui::headless::Part::component("MessageList"), "chat-table-wide-right");
}
