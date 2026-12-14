//! The roles and the channels of a server put in order: a row dragged to a gap, from its grip or anywhere on it, or Alt
//! and an arrow on the focused row, asks for the move the list lets this account make and for nothing else; a press
//! that hardly moves chooses its row; the list is as tall as its rows, whatever the editor beside it holds.

use design::Scheme;
use i_slint_backend_testing::AccessibleRole;
use proto::rules::{Grant, Place};
use screens::harness::{self, ADMIN_PLACE, role_entry};
use screens::{ListKey, Moved, Page, PageMessage, PlaceMessage, RolesMessage, Window, WindowMessage};
use slint::platform::{Key, PointerEventButton, WindowEvent};
use slint::{ComponentHandle, LogicalPosition, PhysicalSize, SharedString};
use terms::RoleId;
use ui::headless::{Drawn, Part};

use crate::common::{Found, SIZE, chord, control, focus_on, key, said, settle};
use crate::fixtures::{WORDS, first, listed, tell, voices};
use words::Phrase;

const ITEM: AccessibleRole = AccessibleRole::ListItem;
const OWNER: &str = "o";
const ADMIN: &str = "a";
const MODS: &str = "m";
const REGULARS: &str = "r";
const MEMBER: &str = "e";

/// The roles page of a server whose owner orders Owner, Admin, Moderators, Regulars and Member, the default.
fn ordered() -> Drawn {
    ordered_in(Scheme::Dark)
}

/// The same in `scheme`.
fn ordered_in(scheme: Scheme) -> Drawn {
    let mut window: Window = listed(voices());
    let id = first(&window);
    let grants = Grant::ALL.into_iter().collect();
    tell(&mut window, id, PlaceMessage::Session(screens::SessionMessage::Standing { place: Place::OWNER, grants }));
    window.update(WindowMessage::Open(id), crate::common::now());
    tell(&mut window, id, PlaceMessage::Page(PageMessage::Settings(Page::Roles)));
    let below = |by: u32| Place::at(ADMIN_PLACE.position() + by);
    let roles = vec![
        role_entry(OWNER, "Owner", Place::OWNER, &Grant::ALL),
        role_entry(ADMIN, "Admin", ADMIN_PLACE, &[]),
        role_entry(MODS, "Moderators", below(1), &[]),
        role_entry(REGULARS, "Regulars", below(2), &[]),
        harness::default_role_entry(MEMBER, "Member", below(3), &[]),
    ];
    let listed = screens::ServerMessage::RolesListed(Ok(roles));
    tell(&mut window, id, PlaceMessage::Server(listed));
    let mut drawn = Drawn::new(window, scheme, PhysicalSize::new(SIZE.width, 2600));
    settle(&mut drawn);
    drawn
}

/// The row of the role named `name` (its note after it, where it has one).
fn row(drawn: &Drawn, name: &str) -> Found {
    control(drawn, ITEM, name)
}

/// The middle of the grip of `row`, at the row's start.
fn grip(row: &Found) -> LogicalPosition {
    LogicalPosition::new(row.at.x + design::Space::S.px() + design::IconSize::S.px() / 2.0, row.centre.y)
}

/// A point over `row`, in its upper half or its lower.
fn over(row: &Found, lower: bool) -> LogicalPosition {
    let part = if lower { 0.75 } else { 0.25 };
    LogicalPosition::new(row.centre.x, row.at.y + row.size.height * part)
}

/// The pointer pressed at `from`, moved through `to` and let go at the last, with no settling.
fn dragged(drawn: &Drawn, from: LogicalPosition, to: &[LogicalPosition]) {
    let window = drawn.shown.component().window();
    let button = PointerEventButton::Left;
    window.dispatch_event(WindowEvent::PointerMoved { position: from });
    window.dispatch_event(WindowEvent::PointerPressed { position: from, button });
    for position in to {
        window.dispatch_event(WindowEvent::PointerMoved { position: *position });
    }
    let end = to.last().copied().unwrap_or(from);
    window.dispatch_event(WindowEvent::PointerReleased { position: end, button });
}

/// What the roles page was asked: a move, or a role chosen.
#[derive(Debug, PartialEq)]
enum Asked {
    Moved(Moved<RoleId>),
    Chose(RoleId),
}

/// The moves and the choices the window asked for since it was last read.
fn asked(drawn: &Drawn) -> Vec<Asked> {
    said(drawn)
        .into_iter()
        .filter_map(|message| match message {
            WindowMessage::At(_, PlaceMessage::Page(PageMessage::Roles(RolesMessage::Move(moved)))) => {
                Some(Asked::Moved(moved))
            }
            WindowMessage::At(_, PlaceMessage::Page(PageMessage::Roles(RolesMessage::Choose(id)))) => {
                Some(Asked::Chose(id))
            }
            _ => None,
        })
        .collect()
}

fn moved(key: &str, before: Option<&str>) -> Asked {
    Asked::Moved(Moved { key: harness::role_id(key), before: before.map(harness::role_id) })
}

fn chose(key: &str) -> Asked {
    Asked::Chose(harness::role_id(key))
}

/// A role's grip dragged to `to`, held a little past where it was pressed first so the drag begins there.
fn drag_to(drawn: &Drawn, role: &str, to: LogicalPosition) -> Vec<Asked> {
    let from = grip(&row(drawn, role));
    dragged(drawn, from, &[LogicalPosition::new(from.x, from.y + 20.0), to]);
    asked(drawn)
}

#[test]
fn a_grip_dropped_in_a_gap_moves_its_role_before_the_lower_and_a_gap_it_may_not_reach_moves_nothing() {
    let drawn = ordered();
    let (owner, admin, mods) = (row(&drawn, "Owner"), row(&drawn, "Admin"), row(&drawn, "Moderators"));
    let (regulars, member) = (row(&drawn, "Regulars"), row(&drawn, "Member"));
    let list = control(&drawn, AccessibleRole::List, "Roles");
    for each in [&owner, &admin, &mods, &regulars, &member] {
        let inside = each.at.y >= list.at.y && each.at.y + each.size.height <= list.at.y + list.size.height + 0.5;
        assert!(inside, "a row of the one list: {:?} in {:?}", each.at, list.at);
    }
    assert_eq!(
        drag_to(&drawn, "Regulars", over(&admin, false)),
        [moved(REGULARS, Some(ADMIN))],
        "between Owner and Admin"
    );
    assert_eq!(drag_to(&drawn, "Regulars", over(&admin, true)), [moved(REGULARS, Some(MODS))], "before the lower");
    assert_eq!(drag_to(&drawn, "Admin", over(&regulars, true)), [moved(ADMIN, Some(MEMBER))], "just above the default");
    assert_eq!(drag_to(&drawn, "Admin", over(&owner, false)), [], "nothing goes above the owner's role");
    assert_eq!(drag_to(&drawn, "Admin", over(&member, true)), [], "nor below the default role");
    assert_eq!(drag_to(&drawn, "Moderators", over(&mods, true)), [], "its own gap is no move");
    assert_eq!(drag_to(&drawn, "Moderators", over(&regulars, false)), [], "nor the gap under it");
}

#[test]
fn a_role_dragged_by_its_name_moves_as_one_dragged_by_its_grip() {
    let drawn = ordered();
    let target = over(&row(&drawn, "Admin"), false);
    let from = row(&drawn, "Regulars").centre;
    dragged(&drawn, from, &[LogicalPosition::new(from.x, from.y + 20.0), target]);
    assert_eq!(asked(&drawn), [moved(REGULARS, Some(ADMIN))], "the row itself is grabbed, as in iced");
    let at = row(&drawn, "Moderators").centre;
    dragged(&drawn, at, &[LogicalPosition::new(at.x + 2.0, at.y + 3.0)]);
    assert_eq!(asked(&drawn), [chose(MODS)], "and a press on it that hardly moves chooses it");
}

#[test]
fn a_press_on_a_grip_that_hardly_moves_chooses_its_role_and_a_drag_does_not() {
    let drawn = ordered();
    let at = grip(&row(&drawn, "Moderators"));
    dragged(&drawn, at, &[LogicalPosition::new(at.x + 2.0, at.y + 3.0)]);
    assert_eq!(asked(&drawn), [chose(MODS)], "a hand's jitter is still a press");
    dragged(&drawn, at, &[LogicalPosition::new(at.x, at.y + 20.0)]);
    assert_eq!(asked(&drawn), [], "a drag dropped on its own row lets the press go");
}

#[test]
fn alt_and_an_arrow_move_the_focused_role_one_place_where_it_may_go_and_nothing_else() {
    let drawn = ordered();
    let alt = |drawn: &Drawn, arrow: Key| chord(drawn, Key::Alt, &SharedString::from(arrow));
    let focus = |drawn: &Drawn, name: &str| {
        for _ in 0..80 {
            if focus_on(drawn, ITEM, name) {
                return;
            }
            key(drawn, Key::Tab);
        }
        panic!("Tab reaches {name}");
    };
    focus(&drawn, "Moderators");
    alt(&drawn, Key::UpArrow);
    assert_eq!(asked(&drawn), [moved(MODS, Some(ADMIN))], "up one place");
    alt(&drawn, Key::DownArrow);
    assert_eq!(asked(&drawn), [moved(MODS, Some(MEMBER))], "down one place is before the role after next");
    key(&drawn, Key::DownArrow);
    assert_eq!(asked(&drawn), [], "an arrow alone is no move");
    focus(&drawn, "Admin");
    alt(&drawn, Key::UpArrow);
    assert_eq!(asked(&drawn), [], "a role this account orders goes no higher than under the owner's");
    focus(&drawn, "Regulars");
    alt(&drawn, Key::DownArrow);
    assert_eq!(asked(&drawn), [], "nor lower than over the default role");
    focus(&drawn, "Member");
    alt(&drawn, Key::DownArrow);
    assert_eq!(asked(&drawn), [], "the last row goes no lower");
}

/// The server whose owner orders its channels, open at its settings `page`, or at the list beside the stage.
fn owned(page: Option<Page>) -> Drawn {
    let mut window: Window = listed(voices());
    let id = first(&window);
    let grants = Grant::ALL.into_iter().collect();
    tell(&mut window, id, PlaceMessage::Session(screens::SessionMessage::Standing { place: Place::OWNER, grants }));
    window.update(WindowMessage::Open(id), crate::common::now());
    if let Some(page) = page {
        tell(&mut window, id, PlaceMessage::Page(PageMessage::Settings(page)));
    }
    let mut drawn = Drawn::new(window, Scheme::Dark, PhysicalSize::new(SIZE.width, 2600));
    settle(&mut drawn);
    drawn
}

#[test]
fn a_role_dragged_after_a_reorder_moves_the_role_dragged() {
    let mut drawn = ordered();
    let from = grip(&row(&drawn, "Regulars"));
    dragged(&drawn, from, &[LogicalPosition::new(from.x, from.y + 20.0), over(&row(&drawn, "Admin"), false)]);
    let told = said(&drawn);
    for message in told {
        drawn.window.update(message, crate::common::now());
    }
    drawn.shown.show(&drawn.window);
    settle(&mut drawn);
    assert_eq!(
        drag_to(&drawn, "Admin", over(&row(&drawn, "Regulars"), false)),
        [moved(ADMIN, Some(REGULARS))],
        "Admin stands where Moderators did, and is the role moved"
    );
}

#[test]
fn a_role_held_over_a_gap_is_the_reference() {
    for scheme in Scheme::ALL {
        let drawn = ordered_in(scheme);
        let from = grip(&row(&drawn, "Regulars"));
        let window = drawn.shown.component().window();
        window.dispatch_event(WindowEvent::PointerMoved { position: from });
        window.dispatch_event(WindowEvent::PointerPressed { position: from, button: PointerEventButton::Left });
        for position in [LogicalPosition::new(from.x, from.y + 20.0), over(&row(&drawn, "Admin"), true)] {
            window.dispatch_event(WindowEvent::PointerMoved { position });
        }
        let rows = Part::control(ITEM, "Owner").span(Part::control(ITEM, "Member"));
        drawn.matches_part(&rows, &format!("reorder-dragging-{scheme:?}").to_lowercase());
    }
}

/// The moves of channels and categories among what the window said.
fn lobby_moves(said: &[WindowMessage]) -> Vec<Moved<ListKey>> {
    said.iter()
        .filter_map(|message| match message {
            WindowMessage::At(_, PlaceMessage::Lobby(screens::LobbyMessage::Move(moved))) => Some(moved.clone()),
            _ => None,
        })
        .collect()
}

/// The row named `name` dragged from its middle to the upper half of the row named `onto`, then what the window said
/// given to the model, which shows the move at once, the server's answer taking it, and the window shown again.
fn dragged_above(drawn: &mut Drawn, name: &str, onto: &str) -> Vec<Moved<ListKey>> {
    let from = row(drawn, name).centre;
    let target = over(&row(drawn, onto), false);
    dragged(drawn, from, &[LogicalPosition::new(from.x, from.y + 20.0), target]);
    let told = said(drawn);
    for message in told.iter().cloned() {
        let place = match &message {
            WindowMessage::At(place, PlaceMessage::Lobby(screens::LobbyMessage::Move(_))) => Some(*place),
            _ => None,
        };
        drawn.window.update(message, crate::common::now());
        if let Some(place) = place {
            let taken = PlaceMessage::Lobby(screens::LobbyMessage::Moved(Ok(())));
            drawn.window.update(WindowMessage::At(place, taken), crate::common::now());
        }
    }
    drawn.shown.show(&drawn.window);
    settle(drawn);
    lobby_moves(&told)
}

/// Lounge dragged above Booth, then Booth, which stands where Lounge did, above Lounge: each drag moves the row
/// dragged, not the one that stood at its place before.
fn each_drag_after_a_reorder_moves_the_row_it_took(mut drawn: Drawn) {
    let (booth, lounge) = (ListKey::Channel(harness::channel_id("a")), ListKey::Channel(harness::channel_id("b")));
    assert_eq!(
        dragged_above(&mut drawn, "Lounge", "Booth"),
        [Moved { key: lounge.clone(), before: Some(booth.clone()) }],
        "the first drag"
    );
    assert_eq!(
        dragged_above(&mut drawn, "Booth", "Lounge"),
        [Moved { key: booth, before: Some(lounge) }],
        "the row now where Lounge stood before"
    );
}

#[test]
fn a_channel_of_the_pane_dragged_after_a_reorder_moves_the_channel_dragged() {
    each_drag_after_a_reorder_moves_the_row_it_took(owned(None));
}

/// The bottom of `list`, and of the lowest row it holds.
fn ends(drawn: &Drawn, list: &Found) -> (f32, f32) {
    let inside = |one: &Found| one.at.y >= list.at.y && one.at.x >= list.at.x && one.at.x < list.at.x + list.size.width;
    let last = crate::common::all_of(drawn, ITEM)
        .iter()
        .filter(|one| inside(one))
        .map(|one| one.at.y + one.size.height)
        .fold(0.0_f32, f32::max);
    (list.at.y + list.size.height, last)
}

#[test]
fn the_roles_list_is_as_tall_as_its_rows_beside_a_tall_editor() {
    let roles = ordered();
    let list = control(&roles, AccessibleRole::List, &WORDS.phrase(Phrase::Roles));
    let (bottom, last) = ends(&roles, &list);
    let under = design::Space::S.px() + 1.0;
    assert!(bottom - last <= under, "the list ends its padding under its last row ({last}), not at {bottom}");
}

fn right_pressed(drawn: &Drawn, at: LogicalPosition) {
    let window = drawn.shown.component().window();
    let button = PointerEventButton::Right;
    window.dispatch_event(WindowEvent::PointerMoved { position: at });
    window.dispatch_event(WindowEvent::PointerPressed { position: at, button });
    window.dispatch_event(WindowEvent::PointerReleased { position: at, button });
}

#[test]
fn a_right_press_on_a_role_row_opens_a_menu_with_delete_role() {
    let mut roles = ordered();
    let at = row(&roles, "Regulars").centre;
    right_pressed(&roles, at);
    let asked = said(&roles);
    let Some(message) = asked.into_iter().find(|message| matches!(message, WindowMessage::RowMenu(..))) else {
        panic!("a right press on a role row asks for its menu");
    };
    let _ = roles.window.update(message, crate::common::now());
    roles.shown.show(&roles.window);
    settle(&mut roles);
    settle(&mut roles);
    assert!(roles.window.row_menu().is_some(), "the model holds its menu");
    let delete = WORDS.phrase(Phrase::DeleteRole).to_string();
    assert!(
        crate::common::labels(&roles).iter().any(|shown| shown.ends_with(&delete)),
        "{:#?}",
        crate::common::labels(&roles)
    );
}
