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

/// What the magnifier is named while the search looks through `scope`'s label.
fn scope_named(label: &str) -> String {
    WORDS.say(&Sentence::SearchScope(label.into()))
}

/// Night Owls with "dice" typed, Home showing Ada's conversation with Bo where `in_conversation`.
fn typed_in(in_conversation: bool) -> (Window, screens::PlaceId) {
    let clock = Clock(Instant::now());
    let (mut window, owls) = harness::chatting(&clock);
    harness::every_switch_on(&mut window, &clock, owls);
    if in_conversation {
        let told = harness::conversation_wire("c-bo", Some("bo"), true);
        harness::conversation_told(&mut window, &clock, owls, told);
        window.update(WindowMessage::Home, clock.at());
        window.update(WindowMessage::HomeOpen(owls, terms::ConversationId::parse("c-bo").unwrap()), clock.at());
    }
    let typed = SearchMessage::Type("dice".into());
    let message = if in_conversation { PlaceMessage::HomeSearch(typed) } else { PlaceMessage::Search(typed) };
    harness::tell(&mut window, &clock, owls, message);
    (window, owls)
}

#[test]
fn a_conversations_field_is_named_for_what_it_searches_not_for_the_server() {
    let field = AccessibleRole::TextInput;
    let (conversation, server) = (shown(typed_in(true).0), shown(typed_in(false).0));
    let said = WORDS.phrase(Phrase::SearchField);
    assert_eq!(all(&conversation, field, &said).len(), 1, "{:#?}", labels(&conversation));
    assert!(all(&conversation, field, "Search Night Owls").is_empty(), "{:#?}", labels(&conversation));
    assert_eq!(all(&server, field, "Search Night Owls").len(), 1, "{:#?}", labels(&server));
}

#[test]
fn the_magnifier_opens_the_scopes_and_each_row_chooses_its_scope() {
    let mut drawn = shown(typed_in(false).0);
    let sent = pressed(&drawn, BUTTON, &scope_named("Current server"));
    assert!(sent.iter().any(|message| matches!(message, WindowMessage::SearchScopeMenu)), "{sent:?}");
    crate::common::go(&mut drawn, WindowMessage::SearchScopeMenu);
    let scopes = ["Current server", "All servers", "All DMs", "Open DMs", "All DMs + servers", "Open DMs + servers"];
    let rows: Vec<String> = crate::common::all_of(&drawn, AccessibleRole::ListItem)
        .iter()
        .map(|row| row.element.accessible_label().unwrap_or_default().to_string())
        .filter(|label| scopes.contains(&label.as_str()))
        .collect();
    assert_eq!(rows, scopes, "the menu's rows in order: {:#?}", labels(&drawn));
    let sent = pressed(&drawn, AccessibleRole::ListItem, "All DMs");
    let chosen = |message: &WindowMessage| matches!(message, WindowMessage::SearchScope(choices::SearchScope::AllDms));
    assert!(sent.iter().any(chosen), "{sent:?}");
    crate::common::go(&mut drawn, WindowMessage::SearchScope(choices::SearchScope::AllDms));
    assert!(
        !all(&drawn, BUTTON, &scope_named("All DMs")).is_empty(),
        "the magnifier names the scope chosen: {:#?}",
        labels(&drawn)
    );
}

#[test]
fn the_scopes_menu_and_the_badge_are_the_reference_in_a_server_and_in_a_conversation_in_both_schemes() {
    let size = slint::PhysicalSize::new(1280, 640);
    for (in_conversation, name) in [(false, "header-scope-menu"), (true, "header-scope-menu-dm")] {
        let mut drawn = crate::common::drawn_in(typed_in(in_conversation).0, design::Scheme::Dark, size);
        crate::common::go(&mut drawn, WindowMessage::SearchScopeMenu);
        crate::common::part_both(&mut drawn, &ui::headless::Part::component("MenuCard").layered(), name);
    }
    let mut drawn = crate::common::drawn_in(typed_in(false).0, design::Scheme::Dark, size);
    crate::common::go(&mut drawn, WindowMessage::SearchScope(choices::SearchScope::AllDmsAndServers));
    crate::common::pointer_gone(&mut drawn);
    let named = scope_named("All DMs + servers");
    let button = ui::headless::Part::control(BUTTON, &named);
    let field = ui::headless::Part::control(AccessibleRole::TextInput, "Search Night Owls");
    crate::common::part_both(&mut drawn, &button.span(field), "header-scope-badge");
}

#[test]
fn a_search_of_every_server_names_the_one_that_failed_and_the_one_that_cannot_narrow_it() {
    let clock = Clock(Instant::now());
    let beside = vec![harness::books(), harness::server("games.example.invalid", "Game room")];
    let (mut window, owls) = harness::chatting_beside_others(&clock, beside);
    let (books, games) = (harness::id(&window, 1), harness::id(&window, 2));
    harness::every_switch_on(&mut window, &clock, owls);
    harness::people_listed(&mut window, &clock, owls);
    for place in [owls, books] {
        harness::offering(&mut window, &clock, place, &[proto::chatkord_v1::Feature::SearchAmong]);
    }
    window.update(WindowMessage::SearchScope(choices::SearchScope::AllServers), clock.at());
    harness::tell(&mut window, &clock, owls, PlaceMessage::Search(SearchMessage::Type("dice".into())));
    harness::tell(&mut window, &clock, owls, PlaceMessage::Search(SearchMessage::Run));
    let query = chat::Fields { words: "dice".into(), ..chat::Fields::default() };
    let roamed =
        |page| PlaceMessage::Search(SearchMessage::Roamed { query: Box::new(query.clone()), before: None, page });
    let mut found = three(false);
    found.found.truncate(1);
    harness::tell(&mut window, &clock, owls, roamed(Ok(found)));
    harness::tell(&mut window, &clock, books, roamed(Err(terms::LinkError::Timeout)));
    let roamed = window.roamed().expect("a search of many");
    assert_eq!(
        roamed.unnarrowed.iter().map(|place| place.id()).collect::<Vec<_>>(),
        [games],
        "{:?}",
        roamed.unreached.len()
    );
    let size = slint::PhysicalSize::new(1280, 560);
    let mut drawn = ui::headless::Drawn::new(window, design::Scheme::Dark, size);
    crate::common::settle(&mut drawn);
    let texts = crate::common::texts(&drawn);
    let failed = WORDS.say(&Sentence::SearchUnreached("Book club".into()));
    let unnarrowed = WORDS.say(&Sentence::SearchUnnarrowedChannels("Game room".into()));
    assert!(texts.iter().any(|text| *text == format!("{failed}\n{unnarrowed}")), "{texts:#?}");
    crate::common::part_both(&mut drawn, &ui::headless::Part::component("SearchColumn"), "app-search-servers");
}

/// A phone's room, where the search is a sheet.
const PHONE: slint::PhysicalSize = slint::PhysicalSize::new(390, 844);

/// [`asked`] drawn at a phone's size with the search sheet opened.
fn in_the_sheet(typed: &str, page: Option<Result<Results, terms::LinkError>>) -> ui::headless::Drawn {
    let mut drawn = crate::common::drawn_in(asked(typed, page), design::Scheme::Dark, PHONE);
    crate::common::go(&mut drawn, WindowMessage::SearchSheet);
    drawn
}

#[test]
fn a_phones_search_sheet_holds_the_field_its_button_and_the_matches_and_is_the_reference() {
    let mut drawn = in_the_sheet("dice", Some(Ok(three(true))));
    let name = WORDS.phrase(Phrase::SearchAction).into_owned();
    let sheet = crate::common::control(&drawn, AccessibleRole::Groupbox, &name);
    assert_eq!(sheet.at.y, design::NOTE_SHEET_TOP_GAP, "the sheet stands from the foot to under the top");
    let field = crate::common::control_in(&drawn, &sheet, AccessibleRole::TextInput, &name);
    assert_eq!(field.size.height, design::SEARCH_SHEET_FIELD);
    for button in [name.as_str(), "Close"] {
        crate::common::control_in(&drawn, &sheet, BUTTON, button);
    }
    let count = WORDS.say(&Sentence::SearchCount(3));
    crate::common::control_in(&drawn, &sheet, AccessibleRole::Text, &count);
    let jumps = all(&drawn, BUTTON, &WORDS.phrase(Phrase::Jump));
    assert!(jumps.iter().all(|jump| jump.inside(&sheet)) && !jumps.is_empty(), "the matches stand in the sheet");
    let column = ui::headless::shown_elements(&drawn)
        .into_iter()
        .any(|found| ui::headless::is_a(&found.element, "SearchColumn"));
    assert!(!column, "and never in a column");
    crate::common::part_both(&mut drawn, &ui::headless::Part::control(AccessibleRole::Groupbox, &name), "search-sheet");
}

#[test]
fn the_sheets_field_hangs_its_suggestions_inside_the_sheet_and_is_the_reference() {
    let clock = Clock(Instant::now());
    let (mut window, owls) = harness::chatting(&clock);
    harness::every_switch_on(&mut window, &clock, owls);
    let mut drawn = crate::common::drawn_in(window, design::Scheme::Dark, PHONE);
    crate::common::go(&mut drawn, WindowMessage::SearchSheet);
    let name = WORDS.phrase(Phrase::SearchAction).into_owned();
    assert!(crate::common::focus_on(&drawn, AccessibleRole::TextInput, &name), "the field takes the focus");
    let sheet = crate::common::control(&drawn, AccessibleRole::Groupbox, &name);
    let keys = crate::common::control(&drawn, AccessibleRole::Groupbox, "Search filters");
    let field = crate::common::control(&drawn, AccessibleRole::TextInput, &name);
    assert!(keys.inside(&sheet), "over the sheet, not under it: {:?}", keys.at);
    assert!((keys.at.y - (field.at.y + field.size.height) - design::SUGGEST_GAP).abs() < 1.0, "under the field");
    crate::common::part_both(
        &mut drawn,
        &ui::headless::Part::control(AccessibleRole::Groupbox, &name),
        "search-sheet-suggest",
    );
}

#[test]
fn the_sheets_button_asks_the_search_and_a_match_jumped_to_sends_its_message() {
    let drawn = in_the_sheet("dice", Some(Ok(three(true))));
    let name = WORDS.phrase(Phrase::SearchAction).into_owned();
    let sheet = crate::common::control(&drawn, AccessibleRole::Groupbox, &name);
    click(&drawn, crate::common::control_in(&drawn, &sheet, BUTTON, &name).centre);
    let sent = said(&drawn);
    assert!(matches!(searching(&sent)[..], [SearchMessage::Run]), "{sent:?}");
    click(&drawn, all(&drawn, BUTTON, &WORDS.phrase(Phrase::Jump))[0].centre);
    let sent = said(&drawn);
    assert!(matches!(searching(&sent)[..], [SearchMessage::OpenFound(_)]), "{sent:?}");
}
