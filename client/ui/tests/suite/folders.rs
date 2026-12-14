//! A rail folder's menu and its settings dialog.

use design::Scheme;
use i_slint_backend_testing::AccessibleRole;
use screens::colour::Message as PickMessage;
use screens::{DialogMessage, FolderPick, Window, WindowMessage};
use slint::{ComponentHandle, Model};
use ui::headless::{Drawn, Part};
use words::{Phrase, Sentence};

use crate::common::{click, control, go, pointer_gone, right_click, said, shown};
use crate::components::drawn_in;
use crate::fixtures::WORDS;
use crate::rail::foldered;

/// The folder of the first two servers, as the rail names it while it is closed.
fn closed_label() -> String {
    let names = WORDS.said(&Sentence::FolderNames(vec!["Night Owls".to_owned(), "Book club".to_owned()]));
    format!("{}, {}", WORDS.said(&Sentence::FolderNamed(names)), WORDS.phrase(Phrase::RailCollapsed))
}

fn folder_id(window: &Window) -> choices::FolderId {
    window
        .arranged()
        .entries()
        .iter()
        .find_map(|entry| match entry {
            choices::Entry::Folder(folder) => Some(folder.id),
            choices::Entry::Server(_) => None,
        })
        .expect("a folder")
}

/// The window with its folder's settings open, its theme the scheme drawn, as the colour's fallback is the scheme's.
fn settings_open(scheme: Scheme) -> Drawn {
    let mut window = foldered(crate::fixtures::launched(2), false);
    let theme = match scheme {
        Scheme::Dark => design::Preference::Dark,
        Scheme::Light => design::Preference::Light,
    };
    window.update(WindowMessage::Look(choices::LookPick::Theme(theme)), crate::common::now());
    let id = folder_id(&window);
    let mut drawn = drawn_in(window, scheme);
    go(&mut drawn, WindowMessage::FolderMenu(id));
    go(&mut drawn, WindowMessage::FolderPick(FolderPick::Settings));
    pointer_gone(&mut drawn);
    drawn
}

fn dialog_part(title: &str) -> Part<'_> {
    Part::control(AccessibleRole::Groupbox, title).layered()
}

#[test]
fn a_right_press_on_a_folder_asks_for_its_menu_which_offers_mark_read_off_while_none_is_unread_then_folder_settings() {
    let window = foldered(crate::fixtures::launched(2), false);
    let id = folder_id(&window);
    let mut drawn = shown(window);
    let tile = control(&drawn, AccessibleRole::ListItem, &closed_label());
    right_click(&drawn, tile.centre);
    let sent = said(&drawn);
    assert!(matches!(&sent[..], [WindowMessage::FolderMenu(asked)] if *asked == id), "{sent:?}");
    go(&mut drawn, WindowMessage::FolderMenu(id));
    let menu = drawn.shown.component().global::<ui::Menus<'_>>().get_home();
    let entries: Vec<(String, bool, bool)> =
        menu.entries.iter().map(|entry| (entry.label.to_string(), entry.disabled, entry.rule_before)).collect();
    assert_eq!(
        entries,
        vec![
            (WORDS.phrase(Phrase::MarkFolderAsRead).into_owned(), true, false),
            (WORDS.phrase(Phrase::FolderSettings).into_owned(), false, true),
        ]
    );
    drawn.shown.component().global::<ui::Menus<'_>>().invoke_home_picked(1);
    let sent = said(&drawn);
    assert!(matches!(&sent[..], [WindowMessage::FolderPick(FolderPick::Settings)]), "{sent:?}");
}

#[test]
fn a_folders_menu_beside_its_tile_is_the_reference() {
    for scheme in Scheme::ALL {
        let window = foldered(crate::fixtures::launched(2), false);
        let id = folder_id(&window);
        let mut drawn = drawn_in(window, scheme);
        go(&mut drawn, WindowMessage::FolderMenu(id));
        pointer_gone(&mut drawn);
        drawn.matches_part(&Part::component("MenuCard").layered(), &format!("folder-menu-{scheme:?}").to_lowercase());
    }
}

#[test]
fn folder_settings_is_the_reference_and_its_buttons_say_what_they_do() {
    let title = WORDS.phrase(Phrase::FolderSettings);
    for scheme in Scheme::ALL {
        let mut drawn = settings_open(scheme);
        drawn.matches_part(&dialog_part(&title), &format!("folder-settings-{scheme:?}").to_lowercase());
        // A light colour picked: the eyedropper on its swatch reads in dark ink.
        for message in [PickMessage::Typed("#F5E7A1".into()), PickMessage::Done] {
            go(&mut drawn, WindowMessage::Dialog(DialogMessage::Colour(message)));
        }
        pointer_gone(&mut drawn);
        drawn.matches_part(&dialog_part(&title), &format!("folder-settings-light-swatch-{scheme:?}").to_lowercase());
    }
    let drawn = settings_open(Scheme::Dark);
    drop(said(&drawn));
    for (button, meant) in [(Phrase::DeleteFolder, "Remove"), (Phrase::Save, "Confirm"), (Phrase::Cancel, "Cancel")] {
        let found = control(&drawn, AccessibleRole::Button, &WORDS.phrase(button));
        click(&drawn, found.centre);
        let sent = said(&drawn);
        assert!(
            matches!(&sent[..], [WindowMessage::Dialog(said)] if format!("{said:?}") == meant),
            "{button:?}: {sent:?}"
        );
    }
}
