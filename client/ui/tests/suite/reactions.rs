//! Reactions: each chip says its emoji, its count and whether one's own is among them, and a press toggles it; the
//! hover bar's React, Reply and More send theirs; the picker sends a tab's section, a pick and the next tone, and a
//! search lists only its matches, the server's own first.

use std::time::Instant;

use chat::{Reaction, ReactionEmoji};
use i_slint_backend_testing::AccessibleRole;
use proto::files::FileId;
use proto::rules::Grant;
use screens::chat::emoji;
use screens::harness::{self, ADA, Clock};
use screens::{
    DiscussionMessage, EmojiMessage, PickFor, PickerMessage, PickerSection, PlaceMessage, ServerEmoji, Window,
    WindowMessage,
};
use ui::headless::{Drawn, Part};
use words::{Phrase, Sentence};

use crate::common::{Found, all, click, control, control_in, go, hover, labels, pressed, said, settle, shown};
use crate::fixtures::WORDS;

const BUTTON: AccessibleRole = AccessibleRole::Button;
const GRANTS: [Grant; 3] = [Grant::ChannelRead, Grant::SendMessage, Grant::AddReactions];
const THUMBS: &str = "\u{1F44D}";
const DIE: &str = "\u{1F3B2}";
const JOY: &str = "\u{1F602}";

fn own(id: &str, name: &str, byte: u8) -> ServerEmoji {
    ServerEmoji {
        id: chat::EmojiId::parse(id).unwrap(),
        name: proto::rules::emoji_name(name).unwrap(),
        file: FileId::from_bytes([byte; FileId::LEN]),
        made_by: None,
    }
}

/// #general holding the server's :owlwave: and :pizza:, Ada's message at place 2 with 👍 three times, one Ada's,
/// 🎲 once, 😂 and :owlwave: twice.
fn reacted() -> Window {
    let clock = Clock(Instant::now());
    let (mut window, owls) = harness::chatting(&clock);
    harness::standing(&mut window, &clock, owls, &GRANTS);
    for added in [own("e-owlwave", "owlwave", 1), own("e-pizza", "pizza", 2)] {
        harness::tell(&mut window, &clock, owls, PlaceMessage::Emoji(EmojiMessage::Added(added)));
    }
    let thumbs = ReactionEmoji::Unicode(THUMBS.into());
    let owlwave = ReactionEmoji::Custom(chat::EmojiId::parse("e-owlwave").unwrap());
    let mut message = harness::said(2, 6, ADA, "who brings the dice?");
    message.reactions = vec![
        Reaction { emoji: thumbs.clone(), count: 3 },
        Reaction { emoji: ReactionEmoji::Unicode(DIE.into()), count: 1 },
        Reaction { emoji: ReactionEmoji::Unicode(JOY.into()), count: 2 },
        Reaction { emoji: owlwave, count: 2 },
    ];
    harness::tell(&mut window, &clock, owls, harness::told(message));
    let mine = DiscussionMessage::ReactionsOfYours {
        timeline: harness::general_timeline(),
        message: harness::message_id(2),
        revision: 6,
        mine: vec![thumbs],
    };
    harness::tell(&mut window, &clock, owls, harness::discussion(mine));
    window
}

fn discussed(sent: &[WindowMessage]) -> Vec<&DiscussionMessage> {
    sent.iter()
        .filter_map(|message| match message {
            WindowMessage::At(_, PlaceMessage::Discussion(said)) => Some(said),
            _ => None,
        })
        .collect()
}

fn chip(emoji: &str, count: u32, yours: bool) -> String {
    WORDS.say(&Sentence::Reaction { emoji: emoji.into(), count, yours })
}

#[test]
fn a_chip_says_its_count_and_whether_ones_own_is_among_them_and_a_press_toggles_it() {
    let drawn = shown(reacted());
    let thumbs = chip(emoji::known(THUMBS).unwrap().name(), 3, true);
    let die = chip(emoji::known(DIE).unwrap().name(), 1, false);
    assert!(!all(&drawn, BUTTON, &chip(":owlwave:", 2, false)).is_empty(), "{:#?}", labels(&drawn));
    for (label, wanted, yours) in [(thumbs, THUMBS, true), (die, DIE, false)] {
        let element = control(&drawn, BUTTON, &label).element;
        assert_eq!(
            (element.accessible_checkable(), element.accessible_checked()),
            (Some(true), Some(yours)),
            "{label}: pressed in while one's own"
        );
        let sent = pressed(&drawn, BUTTON, &label);
        assert!(
            matches!(discussed(&sent)[..], [DiscussionMessage::Reaction(id, ReactionEmoji::Unicode(glyph))] if *id == harness::message_id(2) && glyph == wanted),
            "{label}: {sent:?}"
        );
    }
}

/// The message's row, by what a screen reader says of it.
fn row_said(drawn: &Drawn) -> String {
    labels(drawn)
        .into_iter()
        .find_map(|said| {
            said.strip_prefix("ListItem ").filter(|own| own.contains("who brings the dice?")).map(str::to_owned)
        })
        .expect("the message")
}

fn row(drawn: &Drawn) -> Found {
    control(drawn, AccessibleRole::ListItem, &row_said(drawn))
}

#[test]
fn each_tool_of_the_hover_bar_sends_its_own() {
    let mut drawn = shown(reacted());
    hover(&drawn, row(&drawn).centre);
    settle(&mut drawn);
    // The bar stands over the row's top edge, the one message pointed at, so its tools are the window's only ones.
    let tool = |drawn: &Drawn, phrase: Phrase| pressed(drawn, BUTTON, &WORDS.phrase(phrase));
    let react = tool(&drawn, Phrase::React);
    let opened = PickerMessage::Open(PickFor::Message(harness::message_id(2)));
    assert!(matches!(discussed(&react)[..], [DiscussionMessage::Picker(open)] if *open == opened), "{react:?}");
    let reply = tool(&drawn, Phrase::Reply);
    assert!(
        matches!(discussed(&reply)[..], [DiscussionMessage::Reply(id)] if *id == harness::message_id(2)),
        "{reply:?}"
    );
    let more = tool(&drawn, Phrase::MoreActions);
    assert!(matches!(discussed(&more)[..], [DiscussionMessage::Menu(id)] if *id == harness::message_id(2)), "{more:?}");
}

#[test]
fn the_hover_bar_offers_three_emoji_to_react_with_at_once() {
    let mut drawn = shown(reacted());
    hover(&drawn, row(&drawn).centre);
    settle(&mut drawn);
    for glyph in [THUMBS, "\u{1F44C}", "\u{1F389}"] {
        let name = emoji::known(glyph).unwrap().name().to_owned();
        let sent = pressed(&drawn, BUTTON, &WORDS.say(&Sentence::ReactWith(name)));
        assert!(
            matches!(discussed(&sent)[..], [DiscussionMessage::Reaction(id, ReactionEmoji::Unicode(said))] if *id == harness::message_id(2) && said == glyph),
            "{glyph}: {sent:?}"
        );
    }
    let heart = emoji::known("\u{2764}\u{FE0F}").unwrap().name().to_owned();
    assert!(all(&drawn, BUTTON, &WORDS.say(&Sentence::ReactWith(heart))).is_empty(), "only three");
}

/// The picker open for the message at place 2.
fn picking() -> Drawn {
    let mut drawn = shown(reacted());
    let owls = harness::id(&drawn.window, 0);
    let open = PickerMessage::Open(PickFor::Message(harness::message_id(2)));
    go(&mut drawn, WindowMessage::At(owls, PlaceMessage::Discussion(DiscussionMessage::Picker(open))));
    drawn
}

fn picker_label() -> String {
    WORDS.phrase(Phrase::AddReaction).into_owned()
}

fn picker(drawn: &Drawn) -> Found {
    control(drawn, AccessibleRole::Groupbox, &picker_label())
}

fn picked(sent: &[WindowMessage]) -> Option<&PickerMessage> {
    match discussed(sent)[..] {
        [DiscussionMessage::Picker(said)] => Some(said),
        _ => None,
    }
}

#[test]
fn the_picker_sends_a_section_a_pick_and_the_next_tone() {
    let drawn = picking();
    let area = picker(&drawn);
    let tab = |label: &str| {
        let sent = crate::common::pressed(&drawn, AccessibleRole::RadioButton, label);
        picked(&sent).cloned()
    };
    let smileys = WORDS.phrase(Phrase::EmojiGroupSmileys).into_owned();
    assert_eq!(tab(&smileys), Some(PickerMessage::Section(PickerSection::Group(emoji::Group::SmileysAndEmotion))));
    assert_eq!(tab("Night Owls"), Some(PickerMessage::Section(PickerSection::Server)));
    let pick = |label: &str| {
        click(&drawn, control_in(&drawn, &area, BUTTON, label).centre);
        picked(&said(&drawn)).cloned()
    };
    let owlwave = ReactionEmoji::Custom(chat::EmojiId::parse("e-owlwave").unwrap());
    assert_eq!(pick(":owlwave:"), Some(PickerMessage::Pick(owlwave)));
    let grinning = emoji::known("\u{1F600}").unwrap();
    let name = WORDS.say(&Sentence::EmojiName(grinning.name().to_owned()));
    assert_eq!(pick(&name), Some(PickerMessage::Pick(ReactionEmoji::Unicode("\u{1F600}".into()))));
    click(&drawn, control_in(&drawn, &area, BUTTON, &WORDS.phrase(Phrase::SkinTone)).centre);
    let toned = said(&drawn);
    assert_eq!(drawn.window.emoji_picks().tone, emoji::SkinTone::Default);
    assert!(matches!(&toned[..], [WindowMessage::EmojiTone(emoji::SkinTone::Light)]), "the next tone: {toned:?}");
}

#[test]
fn a_search_lists_only_its_matches_the_servers_own_first() {
    let mut drawn = picking();
    let owls = harness::id(&drawn.window, 0);
    let query = |drawn: &mut Drawn, typed: &str| {
        let message = DiscussionMessage::Picker(PickerMessage::Query(typed.into()));
        go(drawn, WindowMessage::At(owls, PlaceMessage::Discussion(message)));
    };
    query(&mut drawn, "piz");
    let area = picker(&drawn);
    let cells: Vec<String> = crate::common::every(&drawn, BUTTON)
        .into_iter()
        .filter(|found| found.at.y >= area.at.y && found.at.y + found.size.height <= area.at.y + area.size.height)
        .filter_map(|found| found.element.accessible_label().map(|said| said.to_string()))
        .collect();
    let pizza = WORDS.say(&Sentence::EmojiName(emoji::known("\u{1F355}").unwrap().name().to_owned()));
    let (server, unicode) =
        (cells.iter().position(|said| said == ":pizza:"), cells.iter().position(|said| *said == pizza));
    assert!(server.is_some() && unicode.is_some() && server < unicode, "{cells:?}");
    assert!(!cells.iter().any(|said| said == ":owlwave:"), "{cells:?}");
    query(&mut drawn, "zzzzzz");
    assert!(
        crate::common::texts(&drawn).contains(&WORDS.phrase(Phrase::NoEmojiMatch).into_owned()),
        "nothing matches, and it says so"
    );
}

/// The message's chips and the tools over it while the pointer is on it, as the reference in both schemes.
#[test]
fn the_chips_and_the_tools_are_the_reference() {
    let mut drawn = shown(reacted());
    hover(&drawn, row(&drawn).centre);
    settle(&mut drawn);
    crate::common::in_each_scheme(&drawn, |drawn, scheme| {
        drawn.matches_part(
            &Part::control(AccessibleRole::ListItem, &row_said(drawn)),
            &format!("chat-reactions-chips-{scheme}"),
        );
    });
}

/// Twenty emoji on one message: the row of chips wraps, and its second line stands four below the first.
fn crowded() -> Window {
    let clock = Clock(Instant::now());
    let (mut window, owls) = harness::chatting(&clock);
    harness::standing(&mut window, &clock, owls, &GRANTS);
    let mut message = harness::said(2, 6, ADA, "every emoji at once");
    message.reactions = [
        "\u{1F600}",
        "\u{1F601}",
        "\u{1F602}",
        "\u{1F603}",
        "\u{1F604}",
        "\u{1F605}",
        "\u{1F606}",
        "\u{1F609}",
        "\u{1F60A}",
        "\u{1F60B}",
        "\u{1F60E}",
        "\u{1F60D}",
        "\u{1F618}",
        "\u{1F917}",
        "\u{1F914}",
        "\u{1F610}",
        "\u{1F60F}",
        "\u{1F612}",
    ]
    .into_iter()
    .map(|glyph| Reaction { emoji: ReactionEmoji::Unicode(glyph.into()), count: 1 })
    .collect();
    harness::tell(&mut window, &clock, owls, harness::told(message));
    window
}

#[test]
fn many_chips_wrap_onto_a_second_line_four_apart() {
    let drawn = shown(crowded());
    let glyphs = [
        "\u{1F600}",
        "\u{1F601}",
        "\u{1F602}",
        "\u{1F603}",
        "\u{1F604}",
        "\u{1F605}",
        "\u{1F606}",
        "\u{1F609}",
        "\u{1F60A}",
        "\u{1F60B}",
        "\u{1F60E}",
        "\u{1F60D}",
        "\u{1F618}",
        "\u{1F917}",
        "\u{1F914}",
        "\u{1F610}",
        "\u{1F60F}",
        "\u{1F612}",
    ];
    let chips: Vec<Found> = glyphs
        .iter()
        .map(|glyph| control(&drawn, BUTTON, &chip(emoji::known(glyph).unwrap().name(), 1, false)))
        .collect();
    let first = &chips[0];
    let below: Vec<&Found> = chips.iter().filter(|chip| chip.at.y > first.at.y + 1.0).collect();
    assert!(!below.is_empty(), "eighteen chips do not fit one line: they wrapped");
    assert_eq!(below[0].at.x, first.at.x, "the second line begins where the first does");
    for chip in &below {
        assert_eq!(
            chip.at.y - first.at.y,
            30.0 + 4.0,
            "a chip's height, four below: the same four stands between chips on a line"
        );
    }
    let said = labels(&drawn)
        .into_iter()
        .find(|shown| shown.starts_with("ListItem ") && shown.contains("every emoji at once"))
        .and_then(|shown| shown.strip_prefix("ListItem ").map(str::to_owned))
        .expect("the message");
    crate::common::in_each_scheme(&drawn, |drawn, scheme| {
        drawn.matches_part(&Part::control(AccessibleRole::ListItem, &said), &format!("chat-reactions-wrap-{scheme}"));
    });
}

#[test]
fn the_add_button_after_the_chips_shows_without_the_pointer_and_opens_the_picker() {
    let drawn = shown(reacted());
    // The pointer is on nothing: the row says on its own that another emoji may join.
    let add = WORDS.phrase(Phrase::AddReaction);
    let button = control(&drawn, BUTTON, &add);
    assert_eq!((button.size.width, button.size.height), (32.0, 30.0));
    let last = control(&drawn, BUTTON, &chip(":owlwave:", 2, false));
    assert_eq!(button.at.x, last.at.x + last.size.width + 4.0, "four after the last chip");
    assert_eq!(button.at.y, last.at.y, "on the last chip's line");
    let sent = pressed(&drawn, BUTTON, &add);
    let opened = PickerMessage::Open(PickFor::Message(harness::message_id(2)));
    assert!(matches!(discussed(&sent)[..], [DiscussionMessage::Picker(open)] if *open == opened), "{sent:?}");
}

/// Ada's message with 👍 three times and 🎲 twice, as told at `revision`, with `dice` of 🎲.
fn diced(revision: u64, thumbs: bool, dice: u32) -> PlaceMessage {
    let mut message = harness::said(2, revision, ADA, "who brings the dice?");
    let thumbs = thumbs.then_some(Reaction { emoji: ReactionEmoji::Unicode(THUMBS.into()), count: 3 });
    let dice = Reaction { emoji: ReactionEmoji::Unicode(DIE.into()), count: dice };
    message.reactions = thumbs.into_iter().chain([dice]).collect();
    harness::told(message)
}

#[test]
fn a_chip_slides_its_own_count_however_the_chips_before_it_went() {
    let clock = Clock(Instant::now());
    let (mut window, owls) = harness::chatting(&clock);
    harness::standing(&mut window, &clock, owls, &GRANTS);
    harness::tell(&mut window, &clock, owls, diced(6, true, 2));
    let mut drawn = shown(window);
    drawn.shown.look(ui::theme::Look {
        scheme: design::Scheme::Dark,
        zoom: design::Zoom::DEFAULT,
        motion: design::MotionPreference::Full,
    });
    ui::headless::wait(std::time::Duration::from_secs(1));
    settle(&mut drawn);
    assert!(drawn.rests(), "nothing moves while nothing changes");
    // 👍 went as one more joined 🎲, which now counts the three 👍 did: 🎲's own chip slides from its two.
    go(&mut drawn, WindowMessage::At(owls, diced(7, false, 3)));
    // Its new count stands off and unseen a beat, then slides.
    ui::headless::wait(std::time::Duration::from_millis(10));
    settle(&mut drawn);
    assert!(!drawn.rests(), "🎲's count slides in");
    ui::headless::wait(std::time::Duration::from_secs(1));
    settle(&mut drawn);
    assert!(drawn.rests(), "and settles");
}

/// The picker on its Recent tab after six picks, on the server's own tab, and with nothing matching what is typed.
#[test]
fn the_picker_is_the_reference_on_recent_on_the_servers_own_and_with_no_match() {
    let mut drawn = shown(reacted());
    let owls = harness::id(&drawn.window, 0);
    let picker_says = |drawn: &mut Drawn, message| {
        go(drawn, WindowMessage::At(owls, PlaceMessage::Discussion(DiscussionMessage::Picker(message))));
    };
    let open = || PickerMessage::Open(PickFor::Message(harness::message_id(2)));
    let owlwave = ReactionEmoji::Custom(chat::EmojiId::parse("e-owlwave").unwrap());
    let latest_last =
        ["\u{2764}\u{FE0F}", "\u{1F389}", JOY, DIE, THUMBS].map(|glyph| ReactionEmoji::Unicode(glyph.into()));
    for picked in std::iter::once(owlwave).chain(latest_last) {
        picker_says(&mut drawn, open());
        picker_says(&mut drawn, PickerMessage::Pick(picked));
    }
    picker_says(&mut drawn, open());
    crate::common::pointer_gone(&mut drawn);
    let each = |state: &'static str| {
        move |drawn: &Drawn, scheme: &str| {
            let label = picker_label();
            drawn.matches_part(
                &Part::control(AccessibleRole::Groupbox, &label).layered(),
                &format!("{state}-picker-{scheme}"),
            );
        }
    };
    crate::common::in_each_scheme(&drawn, each("chat-reactions"));
    picker_says(&mut drawn, PickerMessage::Section(PickerSection::Server));
    crate::common::in_each_scheme(&drawn, each("chat-reactions-custom"));
    picker_says(&mut drawn, PickerMessage::Query("zzzzzz".into()));
    let label = picker_label();
    drawn.matches_part(&Part::control(AccessibleRole::Groupbox, &label).layered(), "chat-reactions-picker-none-dark");
}
