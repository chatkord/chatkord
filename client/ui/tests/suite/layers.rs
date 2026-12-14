//! The dialog, the menus and the popovers: layers over a screen that hold the keys, the focus and what a screen reader
//! is told while they are open, and give the focus back when they close.

use design::Scheme;
use i_slint_backend_testing::AccessibleRole;
use screens::{CallMessage, DialogMessage, LobbyMessage, MenuFrom, Pick, PlaceId, PlaceMessage, Window, WindowMessage};
use slint::platform::{Key, PointerEventButton, WindowEvent};
use slint::{ComponentHandle, LogicalPosition};
use ui::headless::{Drawn, Part};
use words::Phrase;

use crate::common::{SIZE, all, click, control, focus_on, key, labels, now, said, settle, shown, shows, typed};
use crate::components::tab_until;
use crate::fixtures::{WORDS, call, channel, first, listed, tell, voices};

fn dialog_over() -> Window {
    let mut window = listed(voices());
    let id = first(&window);
    let _ = window.update(WindowMessage::Pick(id, Pick::SignOut), now());
    window
}

fn is_dialog(message: &WindowMessage) -> bool {
    matches!(message, WindowMessage::Dialog(_))
}

fn show_again(drawn: &mut Drawn) {
    drawn.shown.show(&drawn.window);
    settle(drawn);
    settle(drawn);
}

fn menu_open() -> Drawn {
    let mut window = listed(voices());
    let id = first(&window);
    let _ = window.update(WindowMessage::Menu(id, MenuFrom::Header), now());
    let mut drawn = shown(window);
    settle(&mut drawn);
    drawn
}

fn lounge_pressed(message: &WindowMessage) -> bool {
    matches!(
        message,
        WindowMessage::At(_, PlaceMessage::Lobby(LobbyMessage::Join(channel))) if *channel == screens::harness::channel_id("b")
    )
}

#[test]
fn an_open_dialog_holds_the_focus_inside_it_and_wraps() {
    let drawn = shown(dialog_over());
    key(&drawn, Key::Return);
    let opened = said(&drawn);
    assert!(
        matches!(&opened[..], [WindowMessage::Dialog(DialogMessage::Confirm)]),
        "the dialog has the focus as it opens: {opened:?}"
    );
    let mut seen = Vec::new();
    for _ in 0..16 {
        key(&drawn, Key::Tab);
        key(&drawn, Key::Return);
        seen.extend(said(&drawn));
    }
    assert!(seen.iter().all(is_dialog), "Tab never leaves the dialog: {seen:?}");
    let cancels = seen.iter().filter(|message| matches!(message, WindowMessage::Dialog(DialogMessage::Cancel))).count();
    assert!(cancels >= 4, "round and round inside it: {seen:?}");
    key(&drawn, Key::Backtab);
    key(&drawn, Key::Return);
    assert!(said(&drawn).iter().all(is_dialog), "and backwards");
}

#[test]
fn its_close_button_closes_it() {
    let drawn = shown(dialog_over());
    control(&drawn, AccessibleRole::Button, &WORDS.phrase(Phrase::Close)).element.invoke_accessible_default_action();
    let sent = said(&drawn);
    assert!(matches!(&sent[..], [WindowMessage::Dialog(DialogMessage::Cancel)]), "{sent:?}");
    key(&drawn, Key::Backtab);
    key(&drawn, Key::Return);
    let sent = said(&drawn);
    assert!(
        matches!(&sent[..], [WindowMessage::Dialog(DialogMessage::Cancel)]),
        "the cross is reached last by Shift+Tab: {sent:?}"
    );
}

#[test]
fn keys_clicks_and_escape_reach_only_the_dialog_while_it_is_open() {
    let drawn = shown(dialog_over());
    typed(&drawn, " ");
    assert!(said(&drawn).is_empty(), "a key before any focus in the dialog's buttons presses nothing");
    key(&drawn, Key::Tab);
    key(&drawn, Key::Return);
    key(&drawn, Key::Tab);
    key(&drawn, Key::Return);
    click(&drawn, LogicalPosition::new(20.0, 20.0));
    let sent = said(&drawn);
    assert!(
        matches!(
            &sent[..],
            [
                WindowMessage::Dialog(DialogMessage::Cancel),
                WindowMessage::Dialog(DialogMessage::Confirm),
                WindowMessage::Dialog(DialogMessage::Outside)
            ]
        ),
        "a click under the dialog is a press outside it, and reaches nothing: {sent:?}"
    );

    let drawn = shown(dialog_over());
    key(&drawn, Key::Escape);
    typed(&drawn, " ");
    key(&drawn, Key::Tab);
    typed(&drawn, " ");
    let sent = said(&drawn);
    assert!(
        matches!(
            &sent[..],
            [WindowMessage::Dialog(DialogMessage::Cancel), WindowMessage::Dialog(DialogMessage::Cancel)]
        ),
        "Escape cancels, and Space went to the dialog's focused button, not the screen: {sent:?}"
    );
}

#[test]
fn closing_returns_the_focus_to_the_control_itself_though_the_screen_changed_under_the_dialog() {
    let mut drawn = shown(listed(voices()));
    assert!(tab_until(&drawn, lounge_pressed), "Lounge's row has the focus");
    let id: PlaceId = first(&drawn.window);
    let _ = drawn.window.update(WindowMessage::Pick(id, Pick::SignOut), now());
    show_again(&mut drawn);
    let mut channels = voices();
    channels.insert(0, channel("z", "Atrium"));
    let more = screens::harness::in_chat(screens::ChannelList { voice: channels, ..screens::ChannelList::default() });
    tell(&mut drawn.window, id, PlaceMessage::Lobby(LobbyMessage::Channels(Ok(Box::new(more)))));
    show_again(&mut drawn);
    let _ = drawn.window.update(WindowMessage::Dialog(DialogMessage::Cancel), now());
    show_again(&mut drawn);
    key(&drawn, Key::Return);
    assert!(said(&drawn).iter().any(lounge_pressed), "Lounge, now the third row, not whichever stands where it stood");
}

#[test]
fn a_screen_reader_hears_the_dialog_by_its_title_and_controls() {
    let drawn = shown(dialog_over());
    let title = WORDS.phrase(Phrase::SignOutTitle);
    assert!(shows(&drawn, AccessibleRole::Groupbox, &title), "{:#?}", labels(&drawn));
    for name in [WORDS.phrase(Phrase::StaySignedIn), WORDS.phrase(Phrase::SignOutAction), WORDS.phrase(Phrase::Close)] {
        assert!(shows(&drawn, AccessibleRole::Button, &name), "{name}");
    }
}

#[test]
fn a_menu_is_reached_by_the_arrow_keys_and_closed_by_escape_or_a_press_outside() {
    // Opened by no key, nothing is highlighted: Enter picks nothing until an arrow reaches a row.
    let drawn = menu_open();
    let (_, entries) = drawn.window.menu().expect("the menu is open");
    let (second, last) = (entries[1].pick, entries[entries.len() - 1].pick);
    key(&drawn, Key::Return);
    assert!(said(&drawn).is_empty(), "no row is highlighted yet");
    key(&drawn, Key::DownArrow);
    key(&drawn, Key::DownArrow);
    let heard = ui::headless::announced(drawn.shown.component());
    assert_eq!(heard.as_deref(), Some(&*WORDS.say(&entries[1].said)), "a screen reader follows the highlighted row");
    key(&drawn, Key::Return);
    let sent = said(&drawn);
    assert!(matches!(&sent[..], [WindowMessage::Pick(_, pick)] if *pick == second), "{sent:?}");

    let drawn = menu_open();
    key(&drawn, Key::UpArrow);
    key(&drawn, Key::Return);
    let sent = said(&drawn);
    assert!(matches!(&sent[..], [WindowMessage::Pick(_, pick)] if *pick == last), "Up starts from the last: {sent:?}");

    let drawn = menu_open();
    for _ in 0..entries.len() {
        key(&drawn, Key::DownArrow);
    }
    key(&drawn, Key::DownArrow);
    key(&drawn, Key::Return);
    let sent = said(&drawn);
    assert!(
        matches!(&sent[..], [WindowMessage::Pick(_, pick)] if *pick == entries[0].pick),
        "wraps inside the menu: {sent:?}"
    );

    let mut drawn = menu_open();
    key(&drawn, Key::Escape);
    settle(&mut drawn);
    assert!(drawn.window.menu().is_none(), "Escape closes it");

    let mut drawn = menu_open();
    click(&drawn, LogicalPosition::new(1200.0, 700.0));
    settle(&mut drawn);
    assert!(drawn.window.menu().is_none(), "a press outside closes it");
}

/// A row's menu opens on a right press, and on the focused row by the menu key or Shift+F10; F10 alone is the
/// system's, and a row without the focus opens nothing.
#[test]
fn a_right_press_or_the_menu_key_on_the_focused_row_opens_its_menu() {
    let asked =
        |sent: &[WindowMessage]| sent.iter().filter(|message| matches!(message, WindowMessage::ListMenu(..))).count();
    let drawn = shown(listed(voices()));
    key(&drawn, Key::Menu);
    assert_eq!(asked(&said(&drawn)), 0, "nothing has the focus");
    let row = control(&drawn, AccessibleRole::ListItem, "Lounge");
    let window = drawn.shown.component().window();
    let right = PointerEventButton::Right;
    window.dispatch_event(WindowEvent::PointerMoved { position: row.centre });
    window.dispatch_event(WindowEvent::PointerPressed { position: row.centre, button: right });
    window.dispatch_event(WindowEvent::PointerReleased { position: row.centre, button: right });
    assert_eq!(asked(&said(&drawn)), 1, "a right press");
    assert!(tab_until(&drawn, lounge_pressed), "Lounge's row has the focus");
    key(&drawn, Key::Menu);
    crate::common::chord(&drawn, Key::Shift, &slint::SharedString::from(Key::F10));
    key(&drawn, Key::F10);
    assert_eq!(asked(&said(&drawn)), 2, "the menu key and Shift+F10, not F10 alone");
}

#[test]
fn a_menu_at_a_point_opens_there_and_the_focus_returns_to_the_control_that_had_it() {
    let mut drawn = shown(listed(voices()));
    assert!(tab_until(&drawn, lounge_pressed), "Lounge's row has the focus");
    let row = control(&drawn, AccessibleRole::ListItem, "Lounge");
    key(&drawn, Key::Menu);
    let sent = said(&drawn);
    let Some(message) = sent.into_iter().find(|message| matches!(message, WindowMessage::ListMenu(..))) else {
        panic!("the Menu key on the focused row opens its menu");
    };
    let _ = drawn.window.update(message, now());
    show_again(&mut drawn);
    let open = drawn.window.list_menu().expect("the menu is open");
    let menu = control(&drawn, AccessibleRole::List, &open.title);
    assert!(menu.at.x >= row.at.x - 1.0 && menu.at.y >= row.at.y - 1.0, "{:?} {:?}", menu.at, row.at);
    assert!(menu.size.width > 150.0, "the menu's own width: {:?}", menu.size);
    let _ = drawn.window.update(WindowMessage::CloseMenu, now());
    show_again(&mut drawn);
    key(&drawn, Key::Return);
    assert!(said(&drawn).iter().any(lounge_pressed), "back on the control that had it");
}

#[test]
fn a_context_menu_opens_where_the_pointer_pressed_and_stays_inside_the_screen() {
    // Booth's row pressed with the right button in a window `height` tall: where it pressed, and the menu.
    let opened_at = |height: u32| {
        let mut drawn = Drawn::new(listed(voices()), Scheme::Dark, slint::PhysicalSize::new(SIZE.width, height));
        settle(&mut drawn);
        let at = control(&drawn, AccessibleRole::ListItem, "Booth").centre;
        let window = drawn.shown.component().window();
        let button = PointerEventButton::Right;
        window.dispatch_event(WindowEvent::PointerMoved { position: at });
        window.dispatch_event(WindowEvent::PointerPressed { position: at, button });
        window.dispatch_event(WindowEvent::PointerReleased { position: at, button });
        let heard = said(&drawn);
        let message = heard.iter().find(|message| matches!(message, WindowMessage::ListMenu(..))).cloned();
        let message = message.unwrap_or_else(|| panic!("a right press on a row opens its menu at {at:?}: {heard:?}"));
        let _ = drawn.window.update(message, now());
        show_again(&mut drawn);
        let open = drawn.window.list_menu().expect("the menu is open");
        (at, control(&drawn, AccessibleRole::List, &open.title))
    };
    let (at, there) = opened_at(SIZE.height);
    assert!((there.at.x - at.x).abs() < 2.0 && (there.at.y - at.y).abs() < 2.0, "at the press: {:?} {at:?}", there.at);
    // A window that ends just under the row and the user panel floated over the pane's foot: the menu cannot hang
    // down from the press, and is kept inside.
    let room = screens::frame::Room { width: SIZE.width as f32, height: SIZE.height as f32 };
    let under = listed(voices()).frame(room).foot() + 20.0;
    assert!(under < there.size.height, "the menu is taller than the room under the press: {under} {:?}", there.size);
    let short = (at.y + under) as u32;
    let (_, corner) = opened_at(short);
    assert!(corner.at.y + corner.size.height <= short as f32 + 0.5, "not past the bottom: {:?}", corner.at);
}

#[test]
fn a_popover_rises_from_its_left_and_bottom_edges_and_stays_inside_the_window() {
    let mut window = call(&["Ada Lovelace", "Grace Hopper"]);
    let id = first(&window);
    tell(&mut window, id, PlaceMessage::Call(CallMessage::Stats));
    let drawn = shown(window);
    let popover = control(&drawn, AccessibleRole::Groupbox, &WORDS.phrase(Phrase::StatsTitle));
    let (width, height) = (SIZE.width as f32, SIZE.height as f32);
    assert!(popover.at.x >= 0.0 && popover.at.y >= 0.0, "{:?}", popover.at);
    assert!(popover.at.x + popover.size.width <= width + 0.5, "not past the right edge: {:?}", popover.at);
    assert!(popover.at.y + popover.size.height <= height + 0.5, "nor the bottom: {:?}", popover.at);
}

#[test]
fn a_menu_is_read_over_the_screen_opened_by_the_keyboard_on_its_first_item_and_gives_the_focus_back_to_its_trigger() {
    let opens = |message: &WindowMessage| matches!(message, WindowMessage::Menu(_, MenuFrom::Header));
    // Opened by the keyboard its first item is highlighted, so Enter picks it; opened by the pointer none is. A press
    // leaves no focus on the trigger, so only the keyboard's comes back to it.
    for keyboard in [true, false] {
        let mut drawn = shown(listed(voices()));
        let title = drawn.window.places()[0].server().shown().to_string();
        if keyboard {
            assert!(tab_until(&drawn, opens), "the server's name has the focus");
        } else {
            click(&drawn, control(&drawn, AccessibleRole::Button, &title).centre);
            assert!(said(&drawn).iter().any(opens), "a press on the server's name opens it");
        }
        let id = first(&drawn.window);
        let _ = drawn.window.update(WindowMessage::Menu(id, MenuFrom::Header), now());
        show_again(&mut drawn);
        let (_, entries) = drawn.window.menu().expect("the menu is open");
        assert!(shows(&drawn, AccessibleRole::List, &title), "{:#?}", labels(&drawn));
        for entry in &entries {
            assert!(shows(&drawn, AccessibleRole::ListItem, &WORDS.say(&entry.said)), "{:?}", entry.said);
        }
        assert!(shows(&drawn, AccessibleRole::ListItem, "Booth"), "the screen is still read under it");
        key(&drawn, Key::Return);
        let sent = said(&drawn);
        if keyboard {
            assert!(
                matches!(&sent[..], [WindowMessage::Pick(_, pick)] if *pick == entries[0].pick),
                "its first item is highlighted: {sent:?}"
            );
        } else {
            assert!(sent.is_empty(), "opened by a press, none is: {sent:?}");
        }
        let _ = drawn.window.update(WindowMessage::CloseMenu, now());
        show_again(&mut drawn);
        if keyboard {
            key(&drawn, Key::Return);
            assert!(said(&drawn).iter().any(opens), "back on the trigger");
        }
    }
}

#[test]
fn a_layer_taller_than_the_window_scrolls_inside_it() {
    let least = slint::PhysicalSize::new(design::NARROWEST.0 as u32, design::NARROWEST.1 as u32);
    let window = listed(voices());
    let id = first(&window);
    let mut drawn = Drawn::new(window, design::Scheme::Dark, least);
    drawn.settle(now);
    // The least window folds the pane into a drawer, where the server's name opens its menu.
    let _ = drawn.window.update(WindowMessage::ToggleChannels, now());
    let _ = drawn.window.update(WindowMessage::Menu(id, MenuFrom::Header), now());
    show_again(&mut drawn);
    let title = drawn.window.places()[0].server().shown().to_string();
    let menu = all(&drawn, AccessibleRole::List, &title);
    let menu = menu.first().unwrap_or_else(|| panic!("{:#?}", labels(&drawn)));
    assert!(menu.size.height <= least.height as f32, "inside the window: {:?}", menu.size);
}

#[test]
fn a_fields_menu_hangs_under_it_or_over_it_held_to_the_room_the_window_has() {
    let language = WORDS.phrase(Phrase::InterfaceLanguageSelect);
    let mut window = listed(voices());
    let _ = window.update(WindowMessage::OpenDevice(screens::DevicePage::Language), now());
    let _ = window.update(WindowMessage::LanguageMenu, now());
    let mut drawn = shown(window);
    settle(&mut drawn);
    let field = control(&drawn, AccessibleRole::Combobox, &language);
    let menu = control(&drawn, AccessibleRole::List, &language);
    let (width, height) = (SIZE.width as f32, SIZE.height as f32);
    let under = menu.at.y >= field.at.y + field.size.height - 1.0;
    let over = menu.at.y + menu.size.height <= field.at.y + 1.0;
    assert!(under || over, "{:?} {:?}", field.at, menu.at);
    assert!(menu.at.x >= 0.0 && menu.at.y >= 0.0, "{:?}", menu.at);
    assert!(
        menu.at.x + menu.size.width <= width + 0.5 && menu.at.y + menu.size.height <= height + 0.5,
        "{:?}",
        menu.at
    );
}

/// A field's menu opened from the keyboard starts on a choice, so Enter takes it at once: Down on the first, Up on
/// the last.
#[test]
fn a_fields_menu_opened_by_the_keyboard_starts_on_its_first_choice_or_by_up_on_its_last() {
    let language = WORDS.phrase(Phrase::InterfaceLanguageSelect);
    // The system's language first, then each the catalogue has.
    let last = words::Language::all().count();
    for (opener, wanted) in [(Key::DownArrow, 0), (Key::UpArrow, last)] {
        let mut window = listed(voices());
        let _ = window.update(WindowMessage::OpenDevice(screens::DevicePage::Language), now());
        let mut drawn = shown(window);
        settle(&mut drawn);
        for _ in 0..60 {
            if focus_on(&drawn, AccessibleRole::Combobox, &language) {
                break;
            }
            key(&drawn, Key::Tab);
        }
        assert!(focus_on(&drawn, AccessibleRole::Combobox, &language), "Tab reaches the field");
        key(&drawn, opener);
        let sent = said(&drawn);
        assert!(
            matches!(
                &sent[..],
                [WindowMessage::SettingsRow(screens::RowId::InterfaceLanguage, screens::RowDid::Opened)]
            ),
            "{sent:?}"
        );
        let opened = WindowMessage::SettingsRow(screens::RowId::InterfaceLanguage, screens::RowDid::Opened);
        let _ = drawn.window.update(opened, now());
        show_again(&mut drawn);
        key(&drawn, Key::Return);
        let sent = said(&drawn);
        assert!(
            matches!(&sent[..], [WindowMessage::SettingsRow(screens::RowId::InterfaceLanguage, screens::RowDid::Chose(at))] if *at == wanted),
            "{opener:?}: {sent:?}"
        );
    }
}

#[test]
fn a_tip_in_a_bar_the_pointer_shows_goes_with_the_bar_and_does_not_come_back_by_itself() {
    let clock = screens::harness::Clock(std::time::Instant::now());
    let mut drawn = shown(screens::harness::watching_bo(&clock).0);
    let volume = WORDS.phrase(Phrase::Volume);
    let bo = {
        let place = drawn.window.open().expect("a server open");
        let tile = place.call().and_then(|call| call.tiles().iter().find(|tile| tile.name == "Bo")).expect("Bo");
        tile.said(drawn.window.words())
    };
    let tip = |drawn: &Drawn| {
        slint::platform::update_timers_and_animations();
        drop(drawn.draw());
        shows(drawn, AccessibleRole::Text, &volume)
    };
    let card = control(&drawn, AccessibleRole::Groupbox, &bo);
    crate::common::hover(&drawn, card.centre);
    settle(&mut drawn);
    let tool = control(&drawn, AccessibleRole::Button, &volume);
    crate::common::hover(&drawn, tool.centre);
    ui::headless::wait(crate::common::PAST_TOOLTIP_DELAY);
    assert!(tip(&drawn), "the tool's tip shows: {:#?}", labels(&drawn));
    crate::common::hover(&drawn, LogicalPosition::new(4.0, SIZE.height as f32 - 4.0));
    settle(&mut drawn);
    assert!(!shows(&drawn, AccessibleRole::Button, &volume), "the bar went with the pointer");
    assert!(!tip(&drawn), "and its tip with it");
    crate::common::hover(&drawn, card.centre);
    settle(&mut drawn);
    ui::headless::wait(crate::common::PAST_TOOLTIP_DELAY);
    assert!(!tip(&drawn), "back over the card but not its tool, the tip stays away");
}

/// An overlay opened while the composer holds the focus takes it, so Escape closes the overlay and leaves the reply
/// being written.
#[test]
fn escape_closes_the_pins_opened_from_a_channel_being_written_in() {
    let clock = screens::harness::Clock(std::time::Instant::now());
    let (window, owls) = screens::harness::chatting(&clock);
    let mut drawn = shown(window);
    let pins = PlaceMessage::Discussion(screens::DiscussionMessage::TogglePins);
    let _ = drawn.window.update(WindowMessage::At(owls, pins), clock.at());
    show_again(&mut drawn);
    key(&drawn, Key::Escape);
    let sent = said(&drawn);
    let closed = |message: &WindowMessage| {
        matches!(message, WindowMessage::At(_, PlaceMessage::Discussion(screens::DiscussionMessage::TogglePins)))
    };
    assert!(sent.iter().any(closed), "{sent:?}");
}

/// The one whole-window reference of a dialog: what it proves is the scrim over the screen behind.
#[test]
fn a_dialog_over_its_screen_is_the_reference() {
    for scheme in design::Scheme::ALL {
        let drawn = crate::components::drawn_at(dialog_over(), scheme, slint::PhysicalSize::new(640, 480));
        drawn.matches_window(&format!("dialog-{scheme:?}").to_lowercase());
    }
}

#[test]
fn an_open_menu_is_the_reference() {
    for scheme in design::Scheme::ALL {
        let mut window = listed(voices());
        let id = first(&window);
        let _ = window.update(WindowMessage::Menu(id, MenuFrom::Header), now());
        let drawn = crate::components::drawn_in(window, scheme);
        let menu = Part::control(AccessibleRole::Button, "Night Owls").span(Part::component("MenuCard"));
        drawn.matches_part(&menu, &format!("menu-{scheme:?}").to_lowercase());
    }
}

/// A layer's picture is cut to its own bounds and keeps no place, so the window behind it (here its width and height,
/// which move the shell, the dialog or menu being centred or anchored in it) redraws nothing.
#[test]
fn a_layers_frame_does_not_change_with_the_window_behind_it() {
    let sizes = [slint::PhysicalSize::new(1000, 700), slint::PhysicalSize::new(1280, 800)];
    for scheme in design::Scheme::ALL {
        let frames = |make: &dyn Fn() -> Window, part: &Part<'_>| {
            sizes.map(|size| crate::common::drawn_in(make(), scheme, size).frame_of(part))
        };
        let menu = || {
            let mut window = listed(voices());
            let id = first(&window);
            let _ = window.update(WindowMessage::Menu(id, MenuFrom::Header), now());
            window
        };
        for (what, [small, large]) in [
            ("dialog", frames(&dialog_over, &Part::component("DialogPanel").layered())),
            ("menu", frames(&menu, &Part::component("MenuCard").layered())),
        ] {
            assert_eq!(small.at, None, "{what}");
            let same = ui::refs::compare(&small, &large).is_some_and(|difference| difference.within_tolerance());
            assert!(
                same,
                "the {what}'s frame differs with the window behind it in {scheme:?}: {:?}",
                ui::refs::compare(&small, &large)
            );
        }
    }
}
