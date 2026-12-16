//! The Favourites place's menus and dialogs: a favourite's, a category's, the list's own and the header's popout asked
//! for by a right press or the caret and drawn, the nickname, category and Add favorite channels dialogs,
//! and each picture of them.

use std::time::Instant;

use design::Scheme;
use i_slint_backend_testing::AccessibleRole;
use proto::chatkord_v1 as wire;
use proto::rules::Grant;
use screens::harness::{self, Clock};
use screens::{
    AddMessage, DialogMessage, Favourite, FavouriteDrop, FavouriteOn, FavouritePick, FavouriteSub, FavouriteTarget,
    FavouritesMessage, Folder, Kept, PlaceId, PlaceMessage, Starred, Window, WindowMessage,
};
use slint::LogicalPosition;
use slint::platform::{PointerEventButton, WindowEvent};
use ui::headless::{Drawn, Part};
use words::Phrase;

use crate::common::{click, control, every, go, key, said, settle, shown};
use crate::components::drawn_in;
use crate::fixtures::{WORDS, tell};

fn word(phrase: Phrase) -> String {
    WORDS.phrase(phrase).into_owned()
}

fn channel(name: &str) -> FavouriteTarget {
    FavouriteTarget::Channel(harness::channel_id(name))
}

/// Night Owls offering Favourites, with #general loose and Lounge in the category Games, the place shown.
fn offering() -> (Window, PlaceId) {
    let entry = |name: &str| Favourite { target: channel(name), nickname: None };
    offering_kept(Kept {
        loose: vec![entry("general")],
        categories: vec![Folder { name: "Games".into(), collapsed: false, entries: vec![entry("lounge")] }],
        ..Kept::default()
    })
}

fn offering_kept(kept: Kept) -> (Window, PlaceId) {
    let clock = Clock(Instant::now());
    let (mut window, owls) = harness::chatting(&clock);
    harness::offering(&mut window, &clock, owls, &[wire::Feature::Favourites]);
    tell(&mut window, owls, PlaceMessage::Favourites(FavouritesMessage::Read(Ok(Starred { kept, version: 1 }))));
    window.update(WindowMessage::Favourites, crate::common::now());
    (window, owls)
}

fn right_click(drawn: &Drawn, at: LogicalPosition) {
    let window = drawn.shown.window();
    let button = PointerEventButton::Right;
    window.dispatch_event(WindowEvent::PointerMoved { position: at });
    window.dispatch_event(WindowEvent::PointerPressed { position: at, button });
    window.dispatch_event(WindowEvent::PointerReleased { position: at, button });
}

fn menu_message(sent: &[WindowMessage]) -> Option<FavouriteOn> {
    sent.iter().find_map(|message| match message {
        WindowMessage::FavouritesMenu(on) => Some(on.clone()),
        _ => None,
    })
}

#[test]
fn a_right_press_on_a_favourite_a_heading_and_the_list_and_the_caret_ask_for_their_menus() {
    let (window, owls) = offering();
    let drawn = shown(window);
    drop(said(&drawn));
    let row = control(&drawn, AccessibleRole::ListItem, "general, Night Owls");
    right_click(&drawn, row.centre);
    assert_eq!(menu_message(&said(&drawn)), Some(FavouriteOn::Row(owls, channel("general"))), "a favourite's own menu");
    let heading = control(&drawn, AccessibleRole::ListItem, "Games, Collapse category");
    right_click(&drawn, heading.centre);
    assert_eq!(menu_message(&said(&drawn)), Some(FavouriteOn::Category("Games".into())), "a heading's");
    right_click(&drawn, LogicalPosition::new(row.centre.x, 600.0));
    assert_eq!(menu_message(&said(&drawn)), Some(FavouriteOn::List), "the list where no row is");
    click(&drawn, control(&drawn, AccessibleRole::Button, &word(Phrase::OpenFavouritesMenu)).centre);
    assert_eq!(menu_message(&said(&drawn)), Some(FavouriteOn::Header), "the header's caret");
}

#[test]
fn a_heading_shows_its_plus_under_the_pointer_and_it_opens_the_add_dialog_on_that_category() {
    let (window, _) = offering();
    let mut drawn = shown(window);
    let heading = control(&drawn, AccessibleRole::ListItem, "Games, Collapse category");
    assert!(
        crate::common::all(&drawn, AccessibleRole::Button, &word(Phrase::AddChannel)).is_empty(),
        "none while the pointer is elsewhere"
    );
    crate::common::hover(&drawn, heading.centre);
    settle(&mut drawn);
    click(&drawn, control(&drawn, AccessibleRole::Button, &word(Phrase::AddChannel)).centre);
    assert!(
        said(&drawn).iter().any(|message| matches!(message, WindowMessage::FavouritesAdd(name) if name == "Games"))
    );
}

#[test]
fn a_favourites_menu_names_its_items_and_a_press_on_one_says_what_it_does() {
    let (window, owls) = offering();
    let mut drawn = shown(window);
    go(&mut drawn, WindowMessage::FavouritesMenu(FavouriteOn::Row(owls, channel("general"))));
    let menu = control(&drawn, AccessibleRole::List, "general");
    for phrase in [
        Phrase::ChangeNickname,
        Phrase::OpenInServer,
        Phrase::MoveTo,
        Phrase::MuteChannel,
        Phrase::NotificationSettings,
        Phrase::RemoveFromFavourites,
    ] {
        let item = control(&drawn, AccessibleRole::ListItem, &word(phrase));
        assert!(item.inside(&menu), "{phrase:?} is in the menu");
    }
    click(&drawn, control(&drawn, AccessibleRole::ListItem, &word(Phrase::RemoveFromFavourites)).centre);
    let sent = said(&drawn);
    assert!(
        sent.iter().any(|message| matches!(message, WindowMessage::FavouritesPick(FavouritePick::Remove))),
        "{sent:?}"
    );
}

#[test]
fn move_to_opens_its_submenu_beside_the_menu_naming_the_categories_it_can_go_to() {
    let (window, owls) = offering();
    let mut drawn = shown(window);
    go(&mut drawn, WindowMessage::FavouritesMenu(FavouriteOn::Row(owls, channel("general"))));
    go(&mut drawn, WindowMessage::FavouritesPick(FavouritePick::Open(FavouriteSub::Move)));
    let games = control(&drawn, AccessibleRole::ListItem, "Games");
    let moves = control(&drawn, AccessibleRole::ListItem, &word(Phrase::MoveTo));
    assert!(games.at.x > moves.at.x + moves.size.width - 1.0, "beside it, not over it");
    click(&drawn, games.centre);
    let sent = said(&drawn);
    assert!(
        sent.iter().any(|message| matches!(message, WindowMessage::FavouritesPick(FavouritePick::MoveTo(Some(name))) if name == "Games")),
        "{sent:?}"
    );
}

#[test]
fn hide_muted_channels_is_a_check_in_the_lists_menu_and_in_the_headers_popout() {
    let (window, _) = offering();
    let mut drawn = shown(window);
    for on in [FavouriteOn::List, FavouriteOn::Header] {
        go(&mut drawn, WindowMessage::FavouritesMenu(on));
        let hide = control(&drawn, AccessibleRole::ListItem, &word(Phrase::HideMutedChannels));
        click(&drawn, hide.centre);
        let sent = said(&drawn);
        assert!(
            sent.iter().any(|message| matches!(message, WindowMessage::FavouritesPick(FavouritePick::HideMuted))),
            "{sent:?}"
        );
        go(&mut drawn, WindowMessage::CloseMenu);
    }
}

#[test]
fn the_headers_popout_is_the_server_headers_popout_wider_than_the_lists_menu() {
    let (window, _) = offering();
    let mut drawn = shown(window);
    let room = design::HEADER_POPOUT_WIDTH - 2.0 * design::HEADER_POPOUT_INSET;
    let width = |drawn: &Drawn| control(drawn, AccessibleRole::ListItem, &word(Phrase::AddChannel)).size.width;
    go(&mut drawn, WindowMessage::FavouritesMenu(FavouriteOn::Header));
    assert!(width(&drawn) >= room - 1.0, "the popout's rows fill its least width");
    go(&mut drawn, WindowMessage::CloseMenu);
    go(&mut drawn, WindowMessage::FavouritesMenu(FavouriteOn::List));
    assert!(width(&drawn) < room - 1.0, "the list's own menu stays narrower");
}

#[test]
fn the_nickname_and_category_dialogs_take_a_name_and_confirm_it() {
    let (window, owls) = offering();
    let mut drawn = shown(window);
    go(&mut drawn, WindowMessage::FavouritesMenu(FavouriteOn::Row(owls, channel("general"))));
    go(&mut drawn, WindowMessage::FavouritesPick(FavouritePick::ChangeNickname));
    let dialog = control(&drawn, AccessibleRole::Groupbox, &word(Phrase::ChangeNickname));
    assert!(
        crate::common::all(&drawn, AccessibleRole::Button, &word(Phrase::Save)).iter().all(|save| save.inside(&dialog)),
        "its Save is inside it"
    );
    click(&drawn, control(&drawn, AccessibleRole::Button, &word(Phrase::Save)).centre);
    assert!(said(&drawn).iter().any(|message| matches!(message, WindowMessage::Dialog(DialogMessage::Confirm))));
    go(&mut drawn, WindowMessage::Dialog(DialogMessage::Cancel));
    go(&mut drawn, WindowMessage::FavouritesMenu(FavouriteOn::List));
    go(&mut drawn, WindowMessage::FavouritesPick(FavouritePick::CreateCategory));
    control(&drawn, AccessibleRole::Groupbox, &word(Phrase::CreateCategory));
    assert!(every(&drawn, AccessibleRole::Button).iter().any(|button| {
        button.element.accessible_label().is_some_and(|label| label == word(Phrase::CreateCategory).as_str())
    }));
}

#[test]
fn the_add_dialog_lists_channels_with_add_or_remove_and_says_what_each_press_does() {
    let (window, _) = offering();
    let mut drawn = shown(window);
    go(&mut drawn, WindowMessage::FavouritesAdd("Games".into()));
    let dialog = control(&drawn, AccessibleRole::Groupbox, &word(Phrase::AddFavouriteChannelsTitle));
    let add = crate::common::all(&drawn, AccessibleRole::Button, &word(Phrase::Add));
    let remove = crate::common::all(&drawn, AccessibleRole::Button, &word(Phrase::Remove));
    assert_eq!((add.len(), remove.len()), (0, 2), "both channels are starred already");
    assert!(remove.iter().all(|button| button.inside(&dialog)));
    click(&drawn, remove[0].centre);
    let sent = said(&drawn);
    assert!(
        sent.iter().any(|message| matches!(message, WindowMessage::AddFavourites(AddMessage::Remove(_)))),
        "{sent:?}"
    );
    key(&drawn, slint::platform::Key::Escape);
    let sent = said(&drawn);
    assert!(sent.iter().any(|message| matches!(message, WindowMessage::Dialog(DialogMessage::Cancel))), "{sent:?}");
}

fn menu_reference(name: &str, open: impl Fn(PlaceId) -> Vec<WindowMessage>, part: impl Fn() -> Part<'static>) {
    for scheme in Scheme::ALL {
        let (window, owls) = offering();
        let mut drawn = drawn_in(window, scheme);
        for message in open(owls) {
            go(&mut drawn, message);
        }
        crate::common::pointer_gone(&mut drawn);
        drawn.matches_part(&part(), &format!("{name}-{scheme:?}").to_lowercase());
    }
}

#[test]
fn a_favourites_menu_in_each_form_is_the_reference() {
    menu_reference(
        "favourites-menu-row",
        |owls| vec![WindowMessage::FavouritesMenu(FavouriteOn::Row(owls, channel("general")))],
        || Part::component("MenuCard").layered(),
    );
    menu_reference(
        "favourites-menu-move",
        |owls| {
            vec![
                WindowMessage::FavouritesMenu(FavouriteOn::Row(owls, channel("general"))),
                WindowMessage::FavouritesPick(FavouritePick::Open(FavouriteSub::Move)),
            ]
        },
        || Part::component("Submenu").layered(),
    );
    menu_reference(
        "favourites-menu-category",
        |_| vec![WindowMessage::FavouritesMenu(FavouriteOn::Category("Games".into()))],
        || Part::component("MenuCard").layered(),
    );
    menu_reference(
        "favourites-menu-list",
        |_| vec![WindowMessage::FavouritesMenu(FavouriteOn::List)],
        || Part::component("MenuCard").layered(),
    );
    menu_reference(
        "favourites-menu-header",
        |_| vec![WindowMessage::FavouritesMenu(FavouriteOn::Header)],
        || Part::component("MenuCard").layered(),
    );
}

#[test]
fn the_dialogs_of_the_place_are_the_references() {
    for scheme in Scheme::ALL {
        let opens: [(&str, Vec<WindowMessage>, Phrase); 4] = [
            (
                "favourites-nickname",
                vec![WindowMessage::FavouritesPick(FavouritePick::ChangeNickname)],
                Phrase::ChangeNickname,
            ),
            (
                "favourites-create-category",
                vec![WindowMessage::FavouritesPick(FavouritePick::CreateCategory)],
                Phrase::CreateCategory,
            ),
            (
                "favourites-rename-category",
                vec![WindowMessage::FavouritesPick(FavouritePick::RenameCategory)],
                Phrase::RenameCategory,
            ),
            ("favourites-add", vec![WindowMessage::FavouritesAdd("Games".into())], Phrase::AddFavouriteChannelsTitle),
        ];
        for (name, messages, title) in opens {
            let (window, owls) = offering();
            let mut drawn = drawn_in(window, scheme);
            let menu = match name {
                "favourites-nickname" => WindowMessage::FavouritesMenu(FavouriteOn::Row(owls, channel("general"))),
                "favourites-rename-category" => WindowMessage::FavouritesMenu(FavouriteOn::Category("Games".into())),
                _ => WindowMessage::FavouritesMenu(FavouriteOn::List),
            };
            if name != "favourites-add" {
                go(&mut drawn, menu);
            }
            for message in messages {
                go(&mut drawn, message);
            }
            crate::common::pointer_gone(&mut drawn);
            drawn.matches_part(
                &Part::control(AccessibleRole::Groupbox, &word(title)).layered(),
                &format!("{name}-{scheme:?}").to_lowercase(),
            );
        }
    }
}

#[test]
fn the_headers_caret_is_the_reference_closed_and_open() {
    for scheme in Scheme::ALL {
        for (open, name) in [(false, "favourites-header-shut"), (true, "favourites-header-open")] {
            let (window, _) = offering();
            let mut drawn = drawn_in(window, scheme);
            if open {
                go(&mut drawn, WindowMessage::FavouritesMenu(FavouriteOn::Header));
            }
            crate::common::pointer_gone(&mut drawn);
            let label = word(Phrase::OpenFavouritesMenu);
            drawn.matches_part(
                &Part::control(AccessibleRole::Button, &label),
                &format!("{name}-{scheme:?}").to_lowercase(),
            );
        }
    }
}

/// The list with one state drawn on the row of #general: what the favourite shows unread, mentioning, muted, with
/// its Invite button under the pointer, or chosen.
fn state_of(state: &str, scheme: Scheme) -> Drawn {
    let (mut window, owls) = offering();
    let standing = |window: &mut Window, unread: u32, mentions: u32| {
        let Some(screens::Lobby::Ready(listed)) = window.places().iter().find_map(|place| place.lobby().cloned())
        else {
            panic!("channels listed")
        };
        let mut listed = listed;
        let held = listed.standings.get_mut(&harness::channel_id("general")).expect("a standing");
        (held.unread, held.mentions) = (unread, mentions);
        tell(window, owls, PlaceMessage::Lobby(screens::LobbyMessage::Channels(Ok(Box::new(listed)))));
    };
    match state {
        "unread" => standing(&mut window, 3, 0),
        "mention" => standing(&mut window, 3, 2),
        "invite" => {
            let grants = [Grant::ChannelRead, Grant::SendMessage, Grant::InviteMember].into_iter().collect();
            let standing = screens::SessionMessage::Standing { place: proto::rules::Place::BOTTOM, grants };
            tell(&mut window, owls, PlaceMessage::Session(standing));
        }
        "muted" => {
            let mut held = screens::Notifying::default();
            let mute =
                proto::notify::ChannelSettings { mute: Some(proto::notify::Mute::Forever), ..Default::default() };
            held.channels.insert(harness::channel_id("general"), mute);
            tell(&mut window, owls, PlaceMessage::Notify(screens::NotifyMessage::Read(Ok(held))));
        }
        "chosen" => {
            window.update(WindowMessage::FavouritesOpen(owls, channel("general")), crate::common::now());
        }
        _ => {}
    }
    let mut drawn = drawn_in(window, scheme);
    if state == "invite" {
        let row = control(&drawn, AccessibleRole::ListItem, "general, Night Owls");
        crate::common::hover(&drawn, row.centre);
        settle(&mut drawn);
    }
    drawn
}

#[test]
fn a_favourites_row_unread_mentioned_muted_with_invite_and_chosen_is_the_reference() {
    for scheme in Scheme::ALL {
        for state in ["unread", "mention", "muted", "invite", "chosen"] {
            let mut drawn = state_of(state, scheme);
            if state != "invite" {
                crate::common::pointer_gone(&mut drawn);
            }
            // The Invite button and the chosen badge are small: only the row's own crop proves them.
            let list = word(Phrase::Favourites);
            let part = match state {
                "invite" | "chosen" => Part::control(AccessibleRole::ListItem, "general, Night Owls"),
                _ => Part::control(AccessibleRole::List, &list),
            };
            drawn.matches_part(&part, &format!("favourites-row-{state}-{scheme:?}").to_lowercase());
        }
    }
}

#[test]
fn a_row_says_what_is_unread_and_a_mention_is_counted() {
    let drawn = state_of("mention", Scheme::Dark);
    assert!(
        crate::common::labels(&drawn).iter().any(|label| label.contains("general") && label.contains("2")),
        "{:?}",
        crate::common::labels(&drawn)
    );
}

/// The pointer pressed at `from`, moved through `to` and let go at the last.
fn dragged(drawn: &Drawn, from: LogicalPosition, to: &[LogicalPosition]) {
    let window = drawn.shown.window();
    let button = PointerEventButton::Left;
    window.dispatch_event(WindowEvent::PointerMoved { position: from });
    window.dispatch_event(WindowEvent::PointerPressed { position: from, button });
    for position in to {
        window.dispatch_event(WindowEvent::PointerMoved { position: *position });
    }
    let end = to.last().copied().unwrap_or(from);
    window.dispatch_event(WindowEvent::PointerReleased { position: end, button });
}

#[test]
fn a_favourite_dragged_onto_a_heading_and_a_category_dragged_onto_another_say_where_they_drop() {
    let entry = |name: &str| Favourite { target: channel(name), nickname: None };
    let folder = |name: &str, entries| Folder { name: name.into(), collapsed: false, entries };
    let (window, owls) = offering_kept(Kept {
        loose: vec![entry("general")],
        categories: vec![folder("Games", vec![entry("lounge")]), folder("Music", Vec::new())],
        ..Kept::default()
    });
    let mut drawn = shown(window);
    settle(&mut drawn);
    drop(said(&drawn));
    let row = control(&drawn, AccessibleRole::ListItem, "general, Night Owls");
    let games = control(&drawn, AccessibleRole::ListItem, "Games, Collapse category");
    let music = control(&drawn, AccessibleRole::ListItem, "Music, Collapse category");
    let upper =
        |found: &crate::common::Found| LogicalPosition::new(found.centre.x, found.at.y + found.size.height * 0.25);
    let nudge = |found: &crate::common::Found| LogicalPosition::new(found.centre.x, found.centre.y + 12.0);
    dragged(&drawn, row.centre, &[nudge(&row), upper(&games)]);
    let dropped = said(&drawn);
    assert!(
        dropped.iter().any(|message| matches!(message,
            WindowMessage::FavouritesDrop(at, target, FavouriteDrop::Heading(name))
                if *at == owls && *target == channel("general") && name == "Games")),
        "{dropped:?}"
    );
    dragged(&drawn, music.centre, &[nudge(&music), upper(&games)]);
    let dropped = said(&drawn);
    assert!(
        dropped.iter().any(|message| matches!(message,
            WindowMessage::FavouritesDropCategory(moved, FavouriteDrop::Heading(name))
                if moved == "Music" && name == "Games")),
        "{dropped:?}"
    );
}

/// Night Owls' list on a touch device, shown and settled.
fn touched() -> (Drawn, PlaceId) {
    let (mut window, owls) = offering();
    window.set_input(screens::viewport::Input::Touch);
    let mut drawn = Drawn::new(window, Scheme::Dark, crate::common::SIZE);
    settle(&mut drawn);
    go(&mut drawn, WindowMessage::Tab(screens::Tab::Home));
    drop(said(&drawn));
    (drawn, owls)
}

fn finger(drawn: &Drawn, event: WindowEvent) {
    drawn.shown.window().dispatch_event(event);
}

fn down(drawn: &Drawn, at: LogicalPosition) {
    finger(drawn, WindowEvent::PointerMoved { position: at });
    finger(drawn, WindowEvent::PointerPressed { position: at, button: PointerEventButton::Left });
}

fn up(drawn: &Drawn, at: LogicalPosition) {
    finger(drawn, WindowEvent::PointerReleased { position: at, button: PointerEventButton::Left });
}

fn opened(sent: &[WindowMessage]) -> bool {
    sent.iter().any(|message| matches!(message, WindowMessage::FavouritesOpen(..)))
}

#[test]
fn a_row_lights_as_pressed_only_after_the_lit_delay() {
    let (drawn, _) = touched();
    let row = control(&drawn, AccessibleRole::ListItem, "Lounge, Night Owls");
    finger(&drawn, WindowEvent::PointerMoved { position: row.centre });
    let hovered = drawn.draw();
    down(&drawn, row.centre);
    ui::headless::wait(design::LONG_PRESS_LIT / 2);
    assert!(drawn.draw() == hovered, "not yet lit half way to the delay: it keeps its hover look");
    ui::headless::wait(design::LONG_PRESS_LIT);
    assert!(drawn.draw() != hovered, "lit once the delay has passed");
    up(&drawn, row.centre);
}

#[test]
fn a_finger_held_past_the_hold_opens_the_rows_menu_and_its_release_is_no_click_for_the_ignored_span() {
    let (drawn, owls) = touched();
    let row = control(&drawn, AccessibleRole::ListItem, "general, Night Owls");
    let moved = LogicalPosition::new(row.centre.x + design::LONG_PRESS_SLOP / 2.0, row.centre.y);
    down(&drawn, row.centre);
    finger(&drawn, WindowEvent::PointerMoved { position: moved });
    ui::headless::wait(design::LONG_PRESS_HOLD - std::time::Duration::from_millis(1));
    drawn.draw();
    assert!(menu_message(&said(&drawn)).is_none(), "not before the hold");
    ui::headless::wait(std::time::Duration::from_millis(2));
    drawn.draw();
    assert_eq!(menu_message(&said(&drawn)), Some(FavouriteOn::Row(owls, channel("general"))), "past it, the menu");
    up(&drawn, moved);
    assert!(!opened(&said(&drawn)), "the click after a long press is ignored");
    ui::headless::wait(design::LONG_PRESS_CLICK_IGNORED);
    drawn.draw();
    click(&drawn, row.centre);
    assert!(opened(&said(&drawn)), "and heeded once the span has passed");
}

#[test]
fn a_finger_moved_past_the_slop_is_no_long_press() {
    let (drawn, _) = touched();
    let row = control(&drawn, AccessibleRole::ListItem, "general, Night Owls");
    let away = LogicalPosition::new(row.centre.x + design::LONG_PRESS_SLOP + 2.0, row.centre.y);
    down(&drawn, row.centre);
    finger(&drawn, WindowEvent::PointerMoved { position: away });
    ui::headless::wait(design::LONG_PRESS_HOLD * 2);
    drawn.draw();
    up(&drawn, away);
    assert!(menu_message(&said(&drawn)).is_none(), "the press was let go");
}

/// Night Owls' Favourites on a touch device in `scheme`, the navigation page shown, `kept` the list.
fn touched_in(kept: Kept, scheme: Scheme) -> (Drawn, PlaceId) {
    let (mut window, owls) = offering_kept(kept);
    window.set_input(screens::viewport::Input::Touch);
    let mut drawn = Drawn::new(window, scheme, crate::common::SIZE);
    settle(&mut drawn);
    go(&mut drawn, WindowMessage::Tab(screens::Tab::Home));
    (drawn, owls)
}

/// The bottom sheet open over `drawn` holds at least `least` items, the last one inside its bounds, not cut off.
fn holds_every_item(drawn: &Drawn, least: usize) {
    let laid: Vec<_> = ui::headless::laid(drawn.shown.component()).into_iter().map(|(element, _)| element).collect();
    let foot = f64::from(crate::common::SIZE.height);
    let bounds = |element: &i_slint_backend_testing::ElementHandle| {
        let (at, size) = (element.absolute_position(), element.size());
        (at.y, at.y + size.height)
    };
    let (top, bottom) = laid
        .iter()
        .filter(|element| element.accessible_role() == Some(AccessibleRole::Groupbox))
        .map(bounds)
        .find(|(top, bottom)| *top > 0.0 && (f64::from(*bottom) - foot).abs() < 1.0)
        .unwrap_or_else(|| panic!("no sheet stands on the window's foot"));
    let items: Vec<_> = laid
        .iter()
        .filter(|element| element.accessible_role() == Some(AccessibleRole::ListItem))
        .filter(|element| element.size().height > 0.0)
        .map(bounds)
        .filter(|(at, _)| *at >= top)
        .collect();
    assert!(items.len() >= least, "the sheet holds {} items, not at least {least}", items.len());
    for (at, end) in items {
        assert!(end <= bottom + 0.5, "an item at {at}..{end} runs past the sheet's foot at {bottom}");
    }
}

/// The title of the bottom sheet a touch opened, which stands on the window's foot.
fn sheet_title(drawn: &Drawn) -> String {
    let foot = f64::from(crate::common::SIZE.height);
    ui::headless::laid(drawn.shown.component())
        .into_iter()
        .map(|(element, _)| element)
        .find(|element| {
            let (at, size) = (element.absolute_position(), element.size());
            element.accessible_role() == Some(AccessibleRole::Groupbox)
                && at.y > 0.0
                && (f64::from(at.y + size.height) - foot).abs() < 1.0
        })
        .and_then(|element| element.accessible_label())
        .map_or_else(|| panic!("no sheet stands on the window's foot"), |label| label.to_string())
}

#[test]
fn the_empty_list_skeleton_the_mobile_list_and_its_sheets_are_the_reference() {
    let entry = |name: &str| Favourite { target: channel(name), nickname: None };
    let kept = || Kept {
        loose: vec![entry("general")],
        categories: vec![Folder { name: "Games".into(), collapsed: false, entries: vec![entry("lounge")] }],
        ..Kept::default()
    };
    for scheme in Scheme::ALL {
        let label = word(Phrase::Favourites);
        let part = Part::control(AccessibleRole::Navigation, &label);
        let (mut empty, _) = touched_in(Kept::default(), scheme);
        crate::common::pointer_gone(&mut empty);
        empty.matches_part(&part, &crate::common::named_in("favourites-skeleton", scheme));
        let (mut list, _) = touched_in(kept(), scheme);
        crate::common::pointer_gone(&mut list);
        list.matches_part(&part, &crate::common::named_in("favourites-mobile-list", scheme));
        go(&mut list, WindowMessage::FavouritesMenu(FavouriteOn::Header));
        crate::common::pointer_gone(&mut list);
        holds_every_item(&list, 3);
        list.matches_part(
            &Part::control(AccessibleRole::Groupbox, &sheet_title(&list)).layered(),
            &crate::common::named_in("favourites-header-sheet", scheme),
        );
        let (mut sheet, owls) = touched_in(kept(), scheme);
        go(&mut sheet, WindowMessage::ListMenu(owls, screens::ListKey::Channel(harness::channel_id("general"))));
        crate::common::pointer_gone(&mut sheet);
        holds_every_item(&sheet, 3);
        sheet.matches_part(
            &Part::control(AccessibleRole::Groupbox, &sheet_title(&sheet)).layered(),
            &crate::common::named_in("favourites-channel-sheet", scheme),
        );
    }
}

#[test]
fn a_check_item_of_a_phones_sheet_draws_its_box() {
    let (mut drawn, _) = touched_in(Kept::default(), Scheme::Light);
    go(&mut drawn, WindowMessage::FavouritesMenu(FavouriteOn::Header));
    let boxes = ui::headless::laid(drawn.shown.component())
        .into_iter()
        .filter(|(element, _)| element.type_name().is_some_and(|name| name == "CheckBox"))
        .count();
    assert_eq!(boxes, 1, "Hide muted channels draws the shared box");
}

/// The one whole-window reference of a bottom sheet: what it proves is the scrim over the screen behind, which its
/// cut references leave out.
#[test]
fn a_sheet_over_its_screen_is_the_reference() {
    for scheme in Scheme::ALL {
        let (mut window, _) = offering();
        window.set_input(screens::viewport::Input::Touch);
        let mut drawn = Drawn::new(window, scheme, slint::PhysicalSize::new(640, 480));
        settle(&mut drawn);
        go(&mut drawn, WindowMessage::Tab(screens::Tab::Home));
        go(&mut drawn, WindowMessage::FavouritesMenu(FavouriteOn::Header));
        crate::common::pointer_gone(&mut drawn);
        drawn.matches_window(&crate::common::named_in("sheet", scheme));
    }
}
