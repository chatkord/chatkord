//! The rail: Home, a conversation's tile and a server's reached by Tab and pressed by Space, the pill beside each under
//! the pointer or the keyboard, Home's menu asked for by a right press, and the add tile.

use std::time::Instant;

use design::Scheme;
use i_slint_backend_testing::AccessibleRole;
use proto::chatkord_v1 as wire;
use screens::harness::{self, Clock, every_switch_on};
use screens::{Opening, PlaceId, Window, WindowMessage};
use slint::platform::{Key, PointerEventButton, WindowEvent};
use slint::{ComponentHandle, LogicalPosition, Model};
use terms::ConversationId;
use ui::headless::{self, Drawn};
use words::{Phrase, Sentence};

use crate::common::{Found, click, control, every, focus_on, go, hover, key, said, settle, shown, typed};
use crate::components::{drawn_in, pointer_states, row_of};
use crate::fixtures::{WORDS, listed, voices};

/// The pills the rail shows beside its tiles, by their top.
fn pills(drawn: &Drawn) -> Vec<f32> {
    headless::laid(drawn.shown.component())
        .into_iter()
        .filter(|(element, _)| element.id().is_some_and(|id| id == "RailTile::pill"))
        .filter(|(element, _)| element.size().height > 0.0)
        .map(|(element, _)| element.absolute_position().y)
        .collect()
}

/// Whether one of the pills stands beside `tile`.
fn pilled(drawn: &Drawn, tile: &Found) -> bool {
    pills(drawn).iter().any(|top| *top >= tile.at.y && *top < tile.at.y + tile.size.height)
}

/// A point of the window away from the rail and its tiles.
const AWAY: LogicalPosition = LogicalPosition::new(700.0, 400.0);

/// The pointer's right button pressed and let go at `at`.
fn right_click(drawn: &Drawn, at: LogicalPosition) {
    let window = drawn.shown.component().window();
    let button = PointerEventButton::Right;
    window.dispatch_event(WindowEvent::PointerMoved { position: at });
    window.dispatch_event(WindowEvent::PointerPressed { position: at, button });
    window.dispatch_event(WindowEvent::PointerReleased { position: at, button });
}

fn clock() -> Clock {
    Clock(Instant::now())
}

/// Night Owls with Bo's conversation holding two messages unread, which the rail lists under Home.
fn with_unread_conversation() -> (Window, PlaceId) {
    let (mut window, owls) = harness::chatting(&clock());
    every_switch_on(&mut window, &clock(), owls);
    harness::people_listed(&mut window, &clock(), owls);
    let mut told = harness::conversation_wire("c-bo", Some("bo"), true);
    told.last = Some(wire::Preview {
        user_id: Some("bo".to_owned()),
        text: "see you at the table".into(),
        created_at: 1_763_035_200,
    });
    told.standing = Some(wire::TimelineStanding {
        timeline_id: told.timeline_id.clone(),
        read: 1,
        unread: 2,
        mentions: 2,
        followed: false,
    });
    harness::conversation_told(&mut window, &clock(), owls, told);
    (window, owls)
}

/// The tile of the conversation with two mentions.
fn conversation_tile(drawn: &Drawn) -> Found {
    every(drawn, AccessibleRole::ListItem)
        .into_iter()
        .find(|found| {
            found.element.accessible_label().is_some_and(|label| label.ends_with(&WORDS.said(&Sentence::Mentions(2))))
        })
        .unwrap_or_else(|| panic!("the unread conversation has a tile in the rail: {:?}", crate::common::labels(drawn)))
}

#[test]
fn a_server_shows_the_pill_under_the_pointer_and_while_the_keyboard_is_on_it_and_space_opens_it() {
    let mut drawn = shown(listed(voices()));
    let books = drawn.window.places()[1].id();
    let tile = control(&drawn, AccessibleRole::ListItem, "Book club");
    assert!(!pilled(&drawn, &tile), "no pill on a server read and not open: {:?}", pills(&drawn));
    hover(&drawn, tile.centre);
    settle(&mut drawn);
    assert!(pilled(&drawn, &tile), "the pill under the pointer");
    hover(&drawn, AWAY);
    settle(&mut drawn);
    assert!(!pilled(&drawn, &tile), "and none once it leaves");
    for _ in 0..12 {
        if focus_on(&drawn, AccessibleRole::ListItem, "Book club") {
            break;
        }
        key(&drawn, Key::Tab);
    }
    assert!(focus_on(&drawn, AccessibleRole::ListItem, "Book club"), "Tab reaches it");
    settle(&mut drawn);
    assert!(pilled(&drawn, &tile), "the keyboard on it shows the pill the pointer does");
    drop(said(&drawn));
    typed(&drawn, " ");
    let sent = said(&drawn);
    assert!(matches!(&sent[..], [WindowMessage::Rail(id)] if *id == books), "Space opens it: {sent:?}");
}

#[test]
fn the_rail_stands_home_then_the_servers_then_the_add_tile_and_the_add_tile_adds_a_server() {
    let drawn = shown(listed(voices()));
    let home = control(&drawn, AccessibleRole::ListItem, &WORDS.phrase(Phrase::DirectMessages));
    let owls = control(&drawn, AccessibleRole::ListItem, "Night Owls, selected");
    let books = control(&drawn, AccessibleRole::ListItem, "Book club");
    let add = control(&drawn, AccessibleRole::Button, &WORDS.phrase(Phrase::AddTitle));
    assert!(
        home.at.y < owls.at.y && owls.at.y < books.at.y && books.at.y < add.at.y,
        "Home, the servers, then add: {:?}",
        [home.at.y, owls.at.y, books.at.y, add.at.y]
    );
    click(&drawn, add.centre);
    let sent = said(&drawn);
    assert!(matches!(&sent[..], [WindowMessage::Add]), "{sent:?}");
}

#[test]
fn home_opens_on_a_press_and_asks_for_its_menu_on_a_right_press_and_the_menu_key() {
    let mut drawn = shown(listed(voices()));
    let home = control(&drawn, AccessibleRole::ListItem, &WORDS.phrase(Phrase::DirectMessages));
    drop(said(&drawn));
    click(&drawn, home.centre);
    let sent = said(&drawn);
    assert!(matches!(&sent[..], [WindowMessage::Home]), "a press opens Home: {sent:?}");
    right_click(&drawn, home.centre);
    let sent = said(&drawn);
    assert!(matches!(&sent[..], [WindowMessage::HomeMenu]), "a right press asks for its menu: {sent:?}");
    for _ in 0..12 {
        if focus_on(&drawn, AccessibleRole::ListItem, &WORDS.phrase(Phrase::DirectMessages)) {
            break;
        }
        key(&drawn, Key::Tab);
    }
    settle(&mut drawn);
    drop(said(&drawn));
    key(&drawn, Key::Menu);
    let sent = said(&drawn);
    assert!(matches!(&sent[..], [WindowMessage::HomeMenu]), "the menu key asks for it too: {sent:?}");
}

#[test]
fn homes_menu_is_the_reference_with_mark_all_servers_read_last_and_off_while_none_is_unread() {
    for scheme in Scheme::ALL {
        let mut drawn = drawn_in(listed(voices()), scheme);
        go(&mut drawn, WindowMessage::HomeMenu);
        crate::common::pointer_gone(&mut drawn);
        let menu = drawn.shown.component().global::<ui::Menus<'_>>().get_home();
        let last = menu.entries.iter().last().expect("its entries");
        assert_eq!((last.label.as_str(), last.disabled), (WORDS.phrase(Phrase::MarkAllServersRead).as_ref(), true));
        let menu = headless::Part::component("MenuCard").layered();
        drawn.matches_part(&menu, &format!("rail-home-menu-{scheme:?}").to_lowercase());
    }
}

#[test]
fn an_unread_conversation_stands_under_home_and_a_press_opens_it_at_home() {
    let (window, owls) = with_unread_conversation();
    let drawn = shown(window);
    let home = control(&drawn, AccessibleRole::ListItem, "1 unread DM");
    let tile = conversation_tile(&drawn);
    let night = control(&drawn, AccessibleRole::ListItem, "Night Owls, selected");
    assert!(home.at.y < tile.at.y && tile.at.y < night.at.y, "under Home and over the servers");
    drop(said(&drawn));
    click(&drawn, tile.centre);
    let sent = said(&drawn);
    let id = ConversationId::parse("c-bo").expect("a conversation id");
    assert!(matches!(&sent[..], [WindowMessage::HomeOpen(place, open)] if *place == owls && *open == id), "{sent:?}");
}

#[test]
fn homes_list_marks_a_conversation_with_something_unread_and_no_other() {
    let (mut window, owls) = with_unread_conversation();
    harness::conversation_told(&mut window, &clock(), owls, harness::conversation_wire("c-grace", Some("grace"), true));
    let mut drawn = shown(window);
    go(&mut drawn, WindowMessage::Home);
    let rows = drawn.shown.component().global::<ui::Home<'_>>().get_view().rows;
    let mut marks: Vec<(String, bool)> = rows.iter().map(|row| (row.name.to_string(), row.unread)).collect();
    marks.sort();
    assert_eq!(marks, [("Bo".to_owned(), true), ("grace".to_owned(), false)], "only Bo's has anything unread");
}

/// Every tile of Home, a conversation or a server the rail shows, cut with the rail around it: 12 across for the pill,
/// and down only the room Home has above it, so every cell is as tall as the others and none is padded.
fn tiles(drawn: &Drawn) -> Vec<ui::refs::Frame> {
    let found: Vec<_> = every(drawn, AccessibleRole::ListItem)
        .into_iter()
        .filter(|found| headless::is_a(&found.element, "RailTile"))
        .collect();
    let down = found.iter().map(|tile| tile.at.y).fold(12.0, f32::min);
    found
        .into_iter()
        .map(|tile| {
            let across = 12.0 - down;
            let grown = Found {
                at: LogicalPosition::new(tile.at.x - across, tile.at.y),
                size: slint::LogicalSize::new(tile.size.width + 2.0 * across, tile.size.height),
                ..tile
            };
            crate::common::cropped(drawn, &grown, down)
        })
        .collect()
}

#[test]
fn a_server_in_each_state_is_the_reference() {
    row_of("rail", |scheme| {
        [listed(voices()), crate::fixtures::launched(0), crate::components::not_answering()]
            .into_iter()
            .flat_map(|window| tiles(&drawn_in(window, scheme)))
            .collect()
    });
}

#[test]
fn home_and_a_conversation_with_its_count_are_the_references() {
    row_of("rail-home", |scheme| {
        let (window, _) = with_unread_conversation();
        tiles(&drawn_in(window, scheme)).into_iter().take(3).collect()
    });
}

#[test]
fn the_add_tile_is_the_reference() {
    let label = WORDS.phrase(Phrase::AddTitle);
    for scheme in Scheme::ALL {
        let drawn = drawn_in(listed(voices()), scheme);
        drawn.matches_part(
            &headless::Part::control(AccessibleRole::Button, &label),
            &format!("rail-add-{scheme:?}").to_lowercase(),
        );
    }
}

#[test]
fn a_server_under_the_pointer_and_the_keyboard_is_the_reference() {
    row_of("rail-hover", |scheme| {
        let drawn = drawn_in(listed(voices()), scheme);
        let mut cells = pointer_states(&drawn, AccessibleRole::ListItem, "Book club", 12.0);
        cells.remove(2);
        cells
    });
}

#[test]
fn an_icon_button_in_each_state_is_the_reference() {
    row_of("icon-button", |scheme| {
        let drawn = drawn_in(listed(voices()), scheme);
        pointer_states(&drawn, AccessibleRole::Button, &WORDS.phrase(Phrase::HideMembers), 12.0)
    });
}

/// The first and last column of the tile's body across `frame`'s middle row, then the first and last column and the
/// first and last row of the letters on it: the pixels lighter than the tile's fill, read at its top middle, where the
/// tile's own edge is darker and the pill beside it is left out.
fn body_and_ink(frame: &ui::refs::Frame) -> ((u32, u32), (u32, u32), (u32, u32)) {
    let (width, height) = (frame.size.width, frame.size.height);
    let at = |x: u32, y: u32| frame.pixels[(y * width + x) as usize];
    let (ground, fill) = (at(0, height / 2), at(width / 2, height / 4));
    let span = |from: u32, to: u32, keep: &dyn Fn(u32) -> bool| {
        let at: Vec<u32> = (from..to).filter(|&at| keep(at)).collect();
        (at.iter().copied().min().unwrap_or(0), at.iter().copied().max().unwrap_or(0))
    };
    let body = span(0, width, &|x| at(x, height / 2) != ground);
    let lit = |x: u32, y: u32| at(x, y).r > fill.r.saturating_add(40);
    let across = span(body.0, body.1 + 1, &|x| (height / 8..height * 7 / 8).any(|y| lit(x, y)));
    let down = span(0, height, &|y| (body.0..=body.1).any(|x| lit(x, y)));
    (body, across, down)
}

#[test]
fn a_servers_widest_letters_step_down_and_stay_inside_the_fit_of_its_tile() {
    let wide = harness::server("wide.example.invalid", "W W W W W W W W W W W W");
    let (mut window, _) = Window::launch(vec![Opening::Account(wide, harness::ADA.into())], None, Instant::now());
    let id = crate::fixtures::first(&window);
    crate::fixtures::tell(&mut window, id, harness::flow(harness::token()));
    crate::fixtures::tell(&mut window, id, harness::flow(harness::accepted(proto::rules::Grants::default())));
    let drawn = drawn_in(window, Scheme::Dark);
    let tile = every(&drawn, AccessibleRole::ListItem)
        .into_iter()
        .rfind(|found| headless::is_a(&found.element, "RailTile"))
        .expect("the server has a tile");
    let ((start, end), (left, right), (top, bottom)) = body_and_ink(&drawn.crop(&tile, 0.0));
    let side = (end - start + 1) as f32;
    let room = side * (1.0 - design::ACRONYM_FIT_SHARE) / 2.0;
    assert!(right > left, "the letters are drawn");
    assert!(
        left as f32 >= start as f32 + room - 1.0 && right as f32 <= end as f32 - room + 1.0,
        "the letters span {left} to {right} of the tile's {start} to {end}, which keeps {room} clear each side"
    );
    // Twelve letters at the smallest size, 10 on a 48 tile, are 7 rows tall at this scale and wider than the tile: the
    // fit has them a third of that or less.
    let tall = bottom - top + 1;
    assert!(tall <= 4, "the letters are {tall} rows tall: not scaled down to fit");
}

/// Night Owls with Bo's unread conversation, the server offering Favourites.
fn with_starring_conversation() -> (Window, PlaceId) {
    let (mut window, owls) = with_unread_conversation();
    harness::with_favourites(&mut window, &clock(), owls);
    (window, owls)
}

#[test]
fn a_right_press_on_a_conversations_tile_or_its_row_at_home_asks_for_its_menu_where_it_was_pressed() {
    let (window, owls) = with_starring_conversation();
    let mut drawn = shown(window);
    let id = ConversationId::parse("c-bo").expect("a conversation id");
    let tile = conversation_tile(&drawn);
    drop(said(&drawn));
    right_click(&drawn, tile.centre);
    let sent = said(&drawn);
    let from = screens::ConversationFrom::Rail;
    assert!(
        matches!(&sent[..], [WindowMessage::ConversationMenu(place, open, at)] if *place == owls && *open == id && *at == from),
        "{sent:?}"
    );
    go(&mut drawn, WindowMessage::CloseMenu);
    go(&mut drawn, WindowMessage::Home);
    let row = every(&drawn, AccessibleRole::ListItem)
        .into_iter()
        .find(|found| headless::is_a(&found.element, "HomeRow"))
        .unwrap_or_else(|| panic!("Home lists the conversation: {:?}", crate::common::labels(&drawn)));
    drop(said(&drawn));
    right_click(&drawn, row.centre);
    let sent = said(&drawn);
    let from = screens::ConversationFrom::List;
    assert!(
        matches!(&sent[..], [WindowMessage::ConversationMenu(place, open, at)] if *place == owls && *open == id && *at == from),
        "{sent:?}"
    );
}

#[test]
fn a_conversations_menu_is_the_reference_beside_its_tile_and_at_a_row_of_homes_list() {
    let id = ConversationId::parse("c-bo").expect("a conversation id");
    for scheme in Scheme::ALL {
        let (window, owls) = with_starring_conversation();
        let mut drawn = drawn_in(window, scheme);
        for (name, from) in [
            ("conversation-menu-rail", screens::ConversationFrom::Rail),
            ("conversation-menu-list", screens::ConversationFrom::List),
        ] {
            if from == screens::ConversationFrom::List {
                go(&mut drawn, WindowMessage::Home);
            }
            go(&mut drawn, WindowMessage::ConversationMenu(owls, id.clone(), from));
            crate::common::pointer_gone(&mut drawn);
            drawn.matches_part(
                &headless::Part::component("MenuCard").layered(),
                &format!("{name}-{scheme:?}").to_lowercase(),
            );
            go(&mut drawn, WindowMessage::CloseMenu);
        }
    }
}

#[test]
fn a_conversations_sheet_at_the_mobile_shape_is_the_reference_with_the_star_and_add_note() {
    let id = ConversationId::parse("c-bo").expect("a conversation id");
    for scheme in Scheme::ALL {
        let (mut window, owls) = with_starring_conversation();
        window.set_input(screens::viewport::Input::Touch);
        let mut drawn = Drawn::new(window, scheme, crate::common::SIZE);
        settle(&mut drawn);
        go(&mut drawn, WindowMessage::Tab(screens::Tab::Home));
        go(&mut drawn, WindowMessage::ConversationMenu(owls, id.clone(), screens::ConversationFrom::List));
        crate::common::pointer_gone(&mut drawn);
        assert!(drawn.window.mobile(), "a touch window has the mobile shape");
        let picks: Vec<_> =
            drawn.window.conversation_menu().expect("open").items.iter().map(|item| item.pick).collect();
        assert!(
            picks.contains(&screens::ConversationPick::Star) && picks.contains(&screens::ConversationPick::AddNote)
        );
        drawn.matches_part(
            &headless::Part::control(AccessibleRole::Groupbox, "Bo").layered(),
            &crate::common::named_in("conversation-sheet", scheme),
        );
    }
}

#[test]
fn add_note_opens_the_profile_with_the_note_field_focused_and_view_profile_does_not() {
    let id = ConversationId::parse("c-bo").expect("a conversation id");
    for (pick, focused) in [(screens::ConversationPick::AddNote, true), (screens::ConversationPick::ViewProfile, false)]
    {
        let (window, owls) = with_starring_conversation();
        let mut drawn = shown(window);
        go(&mut drawn, WindowMessage::ConversationMenu(owls, id.clone(), screens::ConversationFrom::List));
        go(&mut drawn, WindowMessage::ConversationPick(owls, id.clone(), pick));
        settle(&mut drawn);
        assert!(drawn.window.profile_dialog().is_some(), "the profile is open");
        assert_eq!(focus_on(&drawn, AccessibleRole::TextInput, "Note"), focused, "{pick:?}");
    }
}

/// `window` with its first server dropped onto its second's middle, which makes a folder of the two, opened where
/// `open`.
pub(crate) fn foldered(mut window: Window, open: bool) -> Window {
    let room = screens::frame::Room { width: 1280.0, height: 800.0 };
    let servers: Vec<usize> = window
        .rail(room)
        .rows
        .iter()
        .enumerate()
        .filter_map(|(at, row)| matches!(row, screens::RailRow::Server(..)).then_some(at))
        .collect();
    let drag = window.rail_drag(servers[1], servers[0], 0.9).expect("a drop onto the middle makes a folder");
    window.update(WindowMessage::RailDrop(drag), crate::common::now());
    if open {
        let id = window.arranged().entries().iter().find_map(|entry| match entry {
            choices::Entry::Folder(folder) => Some(folder.id),
            choices::Entry::Server(_) => None,
        });
        window.update(WindowMessage::RailFolder(id.expect("the folder made")), crate::common::now());
    }
    window
}

/// The rail's top, `height` down from its start.
fn rail_part(drawn: &Drawn, height: f32) -> ui::refs::Frame {
    let region = ui::headless::shown_elements(drawn)
        .into_iter()
        .find(|found| headless::is_a(&found.element, "RailRegion"))
        .expect("the rail");
    let top = Found { size: slint::LogicalSize::new(region.size.width, height), ..region };
    crate::common::cropped(drawn, &top, 0.0)
}

/// The rail's top, down to under its servers.
fn rail_top(drawn: &Drawn) -> ui::refs::Frame {
    rail_part(drawn, 300.0)
}

/// The rows of `window`'s rail that are servers at the top, then the rows inside a folder, then its folder, in order.
fn rail_places(window: &Window) -> (Vec<usize>, Vec<usize>, Option<usize>) {
    let rows = window.rail(screens::frame::Room { width: 1280.0, height: 800.0 }).rows;
    let of = |kind: fn(&screens::RailRow) -> bool| (0..rows.len()).filter(|at| kind(&rows[*at])).collect::<Vec<_>>();
    let folder = of(|row| matches!(row, screens::RailRow::Folder(_))).first().copied();
    (
        of(|row| matches!(row, screens::RailRow::Server(..))),
        of(|row| matches!(row, screens::RailRow::Inside { .. })),
        folder,
    )
}

#[test]
fn a_folder_closed_pointed_chosen_open_and_with_a_server_that_does_not_answer_is_the_reference() {
    row_of("rail-folder", |scheme| {
        let at_home = || {
            let mut window = foldered(crate::fixtures::launched(2), false);
            window.update(WindowMessage::Home, crate::common::now());
            window
        };
        let rest = drawn_in(at_home(), scheme);
        let mut pointed = drawn_in(at_home(), scheme);
        let collapsed = WORDS.phrase(Phrase::RailCollapsed);
        let tile = every(&pointed, AccessibleRole::ListItem)
            .into_iter()
            .find(|found| found.element.accessible_label().is_some_and(|label| label.ends_with(&*collapsed)))
            .expect("the folder's tile");
        hover(&pointed, tile.centre);
        settle(&mut pointed);
        let mut cells = vec![rail_top(&rest), rail_top(&pointed)];
        drop((rest, pointed));
        for (window, open) in [
            (crate::fixtures::launched(2), false),
            (listed(voices()), true),
            (crate::components::not_answering(), true),
        ] {
            cells.push(rail_top(&drawn_in(foldered(window, open), scheme)));
        }
        cells
    });
}

#[test]
fn a_folder_says_its_name_and_a_press_opens_it_under_its_head() {
    let mut drawn = shown(foldered(crate::fixtures::launched(2), false));
    let names = WORDS.said(&Sentence::FolderNames(vec!["Night Owls".to_owned(), "Book club".to_owned()]));
    let folder = WORDS.said(&Sentence::FolderNamed(names));
    let label = format!("{folder}, {}", WORDS.phrase(Phrase::RailCollapsed));
    let tile = control(&drawn, AccessibleRole::ListItem, &label);
    click(&drawn, tile.centre);
    let sent = said(&drawn);
    assert!(matches!(&sent[..], [WindowMessage::RailFolder(_)]), "a press opens or closes it: {sent:?}");
    for message in sent {
        go(&mut drawn, message);
    }
    let open = format!("{folder}, {}", WORDS.phrase(Phrase::RailExpanded));
    assert!(control(&drawn, AccessibleRole::ListItem, &open).size.width > 0.0);
    assert!(control(&drawn, AccessibleRole::ListItem, "Book club").at.y > tile.at.y, "its servers under its head");
}

/// Night Owls, Book club and Chess club remembered and signed in.
fn three_launched() -> Window {
    let chess = harness::server("chess.example.invalid", "Chess club");
    let rows = vec![
        Opening::Account(harness::owls(), harness::ADA.into()),
        Opening::Account(harness::books(), harness::ADA.into()),
        Opening::Account(chess, harness::ADA.into()),
    ];
    let (mut window, _) = Window::launch(rows, None, Instant::now());
    for at in 0..3 {
        let id = window.places()[at].id();
        crate::fixtures::tell(&mut window, id, harness::flow(harness::token()));
        crate::fixtures::tell(&mut window, id, harness::flow(harness::accepted(proto::rules::Grants::default())));
    }
    window
}

/// `window` with a tile held over the rail, `from` the row it was picked up at, over row `onto` at `at` of its height:
/// the window is told as the app tells it.
fn held(mut window: Window, from: usize, onto: usize, at: f32) -> Window {
    let drag = window.rail_drag(from, onto, at).expect("the drop lands");
    window.update(WindowMessage::RailOver(Some(drag)), crate::common::now());
    window
}

#[test]
fn a_tile_held_over_the_rail_shows_its_drop_before_a_tile_onto_it_or_after_a_folders_last_as_the_reference() {
    row_of("rail-drop-marks", |scheme| {
        let three = three_launched;
        let (tops, ..) = rail_places(&three());
        let before = held(three(), tops[2], tops[1], 0.1);
        let onto = held(three(), tops[2], tops[1], 0.9);
        let mut gathered = foldered(three(), true);
        let (tops, inside, _) = rail_places(&gathered);
        gathered = held(gathered, tops[0], inside[1], 0.9);
        [before, onto, gathered].into_iter().map(|window| rail_part(&drawn_in(window, scheme), 400.0)).collect()
    });
}

#[test]
fn a_held_tile_tells_the_window_where_its_drop_lands_once_and_is_taken_back_as_it_leaves() {
    let (tops, ..) = rail_places(&three_launched());
    let mut drawn = shown(three_launched());
    let rail = drawn.shown.component().global::<ui::Rail<'_>>();
    let carried = rail.invoke_drag_data(i32::try_from(tops[2]).expect("a row"));
    let onto = i32::try_from(tops[1]).expect("a row");
    assert_eq!(rail.invoke_over(carried.clone(), onto, 0.9), ui::RailDropMark::Onto);
    let sent = said(&drawn);
    assert!(matches!(&sent[..], [WindowMessage::RailOver(Some(drag))] if drag.onto == tops[1]), "{sent:?}");
    rail.invoke_over(carried.clone(), onto, 0.95);
    assert!(said(&drawn).is_empty(), "the same landing is told once");
    assert_eq!(rail.invoke_over(carried, onto, 0.1), ui::RailDropMark::Before);
    assert_eq!(said(&drawn).len(), 1, "a new landing is told");
    rail.invoke_left(onto);
    assert!(matches!(&said(&drawn)[..], [WindowMessage::RailOver(None)]), "leaving takes the mark back");
    go(&mut drawn, WindowMessage::RailOver(None));
}
