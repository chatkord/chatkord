//! The search's results column once the server answered: each match's and each file's Jump opens what it found, Show more reads
//! on while more follow and is gone once none do, and Try again asks again after a search that failed.

use std::time::Instant;

use chat::{Attachment, Found, Home, Results};
use i_slint_backend_testing::AccessibleRole;
use proto::files::{AttachmentName, FileId, MediaType, PictureType};
use screens::harness::{self, ADA, Clock};
use screens::{PlaceMessage, SearchMessage, Window, WindowMessage};
use words::{Phrase, Sentence};

use crate::common::{all, click, labels, pressed, said, shown};
use crate::fixtures::WORDS;

const BUTTON: AccessibleRole = AccessibleRole::Button;

fn found(place: u64, said: &str, files: Vec<Attachment>) -> Found {
    let mut message = harness::said(place, place, ADA, said);
    let named = files.iter().map(|file| file.file).collect();
    message.attachments = files;
    Found { message, timeline: harness::general_timeline(), home: Home::Timeline, files: named, in_body: true }
}

fn attached(byte: u8, name: &str, picture: bool) -> Attachment {
    Attachment {
        file: FileId::from_bytes([byte; FileId::LEN]),
        name: AttachmentName::parse(name).unwrap(),
        size: 182_000,
        media: if picture { MediaType::Picture(PictureType::Png) } else { MediaType::Bytes },
        picture: None,
        alt: None,
        cover: proto::rules::Cover::Plain,
    }
}

/// Night Owls serving search, "dice" typed and asked, and the server's `page` the answer.
fn searched(page: Result<Results, terms::LinkError>) -> Window {
    let clock = Clock(Instant::now());
    let (mut window, owls) = harness::chatting(&clock);
    harness::every_switch_on(&mut window, &clock, owls);
    let search = |message| PlaceMessage::Search(message);
    harness::tell(&mut window, &clock, owls, search(SearchMessage::Type("dice".into())));
    harness::tell(&mut window, &clock, owls, search(SearchMessage::Run));
    let query = chat::Fields { words: "dice".into(), ..chat::Fields::default() };
    harness::tell(
        &mut window,
        &clock,
        owls,
        search(SearchMessage::Answered { query: Box::new(query), before: None, page }),
    );
    window
}

/// Three matches, two of them carrying a file whose name matched, and more after them.
fn three(older: bool) -> Results {
    Results {
        found: vec![
            found(7, "# Game night\nwho has the **dice** from *last* week? `d20` ~~maybe~~", Vec::new()),
            found(6, "bringing my own dice, the red ones", vec![attached(1, "dice.png", true)]),
            found(5, "the dice odds, all five", vec![attached(2, "dice-odds.pdf", false)]),
        ],
        older,
    }
}

fn searching(sent: &[WindowMessage]) -> Vec<&SearchMessage> {
    sent.iter()
        .filter_map(|message| match message {
            WindowMessage::At(_, PlaceMessage::Search(said)) => Some(said),
            _ => None,
        })
        .collect()
}

#[test]
fn each_jump_opens_what_it_found_and_show_more_reads_on() {
    let drawn = shown(searched(Ok(three(true))));
    let jumps = all(&drawn, BUTTON, &WORDS.phrase(Phrase::Jump));
    assert_eq!(jumps.len(), 3, "one for each message: {:#?}", labels(&drawn));
    click(&drawn, jumps[1].centre);
    let sent = said(&drawn);
    assert!(
        matches!(searching(&sent)[..], [SearchMessage::OpenFound(id)] if *id == harness::message_id(6)),
        "{sent:?}"
    );
    let file = WORDS.say(&Sentence::JumpTo("dice-odds.pdf".into()));
    let sent = pressed(&drawn, BUTTON, &file);
    assert!(
        matches!(searching(&sent)[..], [SearchMessage::OpenFound(id)] if *id == harness::message_id(5)),
        "{sent:?}"
    );
    let sent = pressed(&drawn, BUTTON, &WORDS.phrase(Phrase::ShowMore));
    assert!(matches!(searching(&sent)[..], [SearchMessage::More]), "{sent:?}");
}

#[test]
fn a_panel_with_no_older_matches_has_no_show_more() {
    let drawn = shown(searched(Ok(three(false))));
    assert_eq!(all(&drawn, BUTTON, &WORDS.phrase(Phrase::Jump)).len(), 3, "{:#?}", labels(&drawn));
    assert!(all(&drawn, BUTTON, &WORDS.phrase(Phrase::ShowMore)).is_empty(), "{:#?}", labels(&drawn));
}

#[test]
fn the_column_is_titled_by_what_the_search_did_and_its_close_puts_it_away() {
    let drawn = shown(searched(Ok(three(true))));
    let title = WORDS.say(&Sentence::SearchCount(3));
    assert!(!all(&drawn, AccessibleRole::Groupbox, &title).is_empty(), "{:#?}", labels(&drawn));
    let sent = pressed(&drawn, BUTTON, &WORDS.phrase(Phrase::Close));
    assert!(matches!(searching(&sent)[..], [SearchMessage::Close]), "{sent:?}");
    let failed = shown(searched(Err(terms::LinkError::Timeout)));
    assert!(!all(&failed, AccessibleRole::Groupbox, &WORDS.phrase(Phrase::SearchResults)).is_empty());
}

#[test]
fn try_again_asks_again_after_a_search_that_failed() {
    let drawn = shown(searched(Err(terms::LinkError::Timeout)));
    let sent = pressed(&drawn, BUTTON, &WORDS.phrase(Phrase::TryAgain));
    assert!(matches!(searching(&sent)[..], [SearchMessage::Retry]), "{sent:?}");
}

/// Night Owls serving search with the results column open, `typed` typed and asked (emptied again after a search
/// where it is empty), and `page` the server's answer where one came.
fn asked(typed: &str, page: Option<Result<Results, terms::LinkError>>) -> Window {
    let clock = Clock(Instant::now());
    let (mut window, owls) = harness::chatting(&clock);
    harness::every_switch_on(&mut window, &clock, owls);
    harness::people_listed(&mut window, &clock, owls);
    let today = chat::local(harness::WALL, &chat::TimeZone::UTC).map(|at| at.date()).unwrap();
    window.update(WindowMessage::Today(today), clock.at());
    let search = |message| PlaceMessage::Search(message);
    if typed.is_empty() {
        for message in [SearchMessage::Type("?".into()), SearchMessage::Run, SearchMessage::Type(String::new())] {
            harness::tell(&mut window, &clock, owls, search(message));
        }
    } else {
        harness::tell(&mut window, &clock, owls, search(SearchMessage::Type(typed.into())));
        harness::tell(&mut window, &clock, owls, search(SearchMessage::Run));
    }
    if let Some(page) = page {
        let query = chat::Fields { words: typed.into(), ..chat::Fields::default() };
        harness::tell(
            &mut window,
            &clock,
            owls,
            search(SearchMessage::Answered { query: Box::new(query), before: None, page }),
        );
    }
    window
}

/// A search state's name suffix, what was searched, its answer and its window size.
type SearchState = (&'static str, &'static str, Option<Result<Results, terms::LinkError>>, (u32, u32));

#[test]
fn the_results_column_is_the_reference_with_matches_before_a_search_with_none_failed_and_waiting() {
    let nothing = || Some(Ok(Results { found: Vec::new(), older: false }));
    let states: [SearchState; 7] = [
        ("", "dice", Some(Ok(three(true))), (920, 560)),
        ("-docked", "dice", Some(Ok(three(true))), (1280, 560)),
        ("-narrow", "dice", Some(Ok(three(true))), (420, 700)),
        ("-start", "", None, (600, 420)),
        ("-empty", "xyzzy", nothing(), (600, 420)),
        ("-failed", "dice", Some(Err(terms::LinkError::Timeout)), (600, 420)),
        ("-waiting", "dice", None, (600, 420)),
    ];
    for (state, typed, page, (width, height)) in states {
        let size = slint::PhysicalSize::new(width, height);
        let mut drawn = ui::headless::Drawn::new(asked(typed, page), design::Scheme::Dark, size);
        crate::common::settle(&mut drawn);
        crate::common::part_both(
            &mut drawn,
            &ui::headless::Part::component("SearchColumn"),
            &format!("app-search{state}"),
        );
    }
}
