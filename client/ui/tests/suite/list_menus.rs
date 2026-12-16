//! The channel list's own actions: a category's folds, the list's menu with its check, and the Duplicate channel dialog.

use design::Scheme;
use i_slint_backend_testing::AccessibleRole;
use proto::chatkord_v1::Feature;
use screens::harness::{self, Clock};
use screens::{DialogMessage, ListKey, ListPick, MenuFrom, Pick, PlaceId, PlaceMessage, Window, WindowMessage};
use slint::platform::Key;
use slint::{ComponentHandle, Model};
use std::time::Instant;
use ui::headless::Part;
use words::{Phrase, Sentence};

use crate::common::{go, key, pointer_gone};
use crate::components::drawn_in;
use crate::fixtures::{WORDS, first, listed, tell, voices};

/// The server's owner at a server that keeps the list's view, its three voice channels listed.
fn owner() -> (Window, PlaceId) {
    let mut window = listed(voices());
    let id = first(&window);
    let grants = proto::rules::Grant::ALL.into_iter().collect();
    let standing = screens::SessionMessage::Standing { place: proto::rules::Place::OWNER, grants };
    tell(&mut window, id, PlaceMessage::Session(standing));
    harness::offering(&mut window, &Clock(Instant::now()), id, &[Feature::ChannelListView]);
    window.update(WindowMessage::Open(id), crate::common::now());
    (window, id)
}

fn chat() -> ListKey {
    ListKey::Category(terms::CategoryId::parse("chat").unwrap())
}

/// The labels of the home menu's entries, in order, with whether each is a ticked check.
fn entries(drawn: &ui::headless::Drawn) -> Vec<(String, bool, bool)> {
    let menu = drawn.shown.component().global::<ui::Menus<'_>>().get_sheet();
    menu.items.iter().map(|item| (item.label.to_string(), item.boxed, item.chosen)).collect()
}

#[test]
fn a_categorys_menu_is_the_reference_with_its_folds_first() {
    for scheme in Scheme::ALL {
        let (window, id) = owner();
        let mut drawn = drawn_in(window, scheme);
        go(&mut drawn, WindowMessage::ListMenu(id, chat()));
        pointer_gone(&mut drawn);
        let said: Vec<String> = entries(&drawn).into_iter().map(|(label, ..)| label).collect();
        assert_eq!(
            &said[..2],
            [WORDS.phrase(Phrase::CollapseCategory), WORDS.phrase(Phrase::CollapseAllCategories)],
            "{said:?}"
        );
        drawn.matches_part(&Part::component("MenuCard").layered(), &format!("category-menu-{scheme:?}").to_lowercase());
    }
}

/// [`owner`] at a server that also reads and mutes a category.
fn owner_muting() -> (Window, PlaceId) {
    let (mut window, id) = owner();
    harness::offering(&mut window, &Clock(Instant::now()), id, &[Feature::CategoryRead, Feature::CategoryNotify]);
    let read = screens::NotifyMessage::Read(Ok(screens::Notifying::default()));
    tell(&mut window, id, PlaceMessage::Notify(read));
    (window, id)
}

#[test]
fn a_categorys_menu_is_the_reference_with_mark_as_read_off_and_its_mute_group() {
    for scheme in Scheme::ALL {
        let (window, id) = owner_muting();
        let mut drawn = drawn_in(window, scheme);
        go(&mut drawn, WindowMessage::ListMenu(id, chat()));
        pointer_gone(&mut drawn);
        let said: Vec<String> = entries(&drawn).into_iter().map(|(label, ..)| label).collect();
        assert_eq!(
            &said[..4],
            [
                WORDS.phrase(Phrase::MarkAsRead),
                WORDS.phrase(Phrase::CollapseCategory),
                WORDS.phrase(Phrase::CollapseAllCategories),
                WORDS.phrase(Phrase::MuteCategory),
            ],
            "{said:?}"
        );
        let menu = drawn.shown.component().global::<ui::Menus<'_>>().get_sheet();
        let off: Vec<bool> = menu.items.iter().map(|item| item.disabled).take(2).collect();
        assert_eq!(off, [true, false], "off while nothing in it is unread");
        drawn.matches_part(
            &Part::component("MenuCard").layered(),
            &format!("category-menu-mute-{scheme:?}").to_lowercase(),
        );
    }
}

#[test]
fn the_arrows_pass_over_an_item_that_is_off_each_way_and_from_either_end() {
    let picked = |keys: &[Key]| {
        let (window, id) = owner_muting();
        let mut drawn = drawn_in(window, Scheme::Dark);
        go(&mut drawn, WindowMessage::ListMenu(id, chat()));
        pointer_gone(&mut drawn);
        for pressed in keys {
            key(&drawn, *pressed);
        }
        key(&drawn, Key::Return);
        match &crate::common::said(&drawn)[..] {
            [WindowMessage::ListPick(_, _, pick)] => *pick,
            said => panic!("{keys:?} picked {said:?}"),
        }
    };
    assert_eq!(picked(&[Key::DownArrow]), ListPick::Fold, "Mark as read, off, is passed over");
    assert_eq!(picked(&[Key::DownArrow, Key::UpArrow]), ListPick::DeleteCategory, "and Up goes round past it");
    assert_eq!(picked(&[Key::End, Key::Home]), ListPick::Fold, "Home is the first that does something");
}

#[test]
fn a_muted_categorys_menu_is_the_reference_with_unmute_and_how_long_it_stays() {
    for scheme in Scheme::ALL {
        let (mut window, id) = owner_muting();
        let mute =
            screens::NotifyMessage::MuteCategory(terms::CategoryId::parse("chat").unwrap(), screens::MuteFor::Hour);
        tell(&mut window, id, PlaceMessage::Notify(mute));
        let mut drawn = drawn_in(window, scheme);
        go(&mut drawn, WindowMessage::ListMenu(id, chat()));
        pointer_gone(&mut drawn);
        let menu = drawn.shown.component().global::<ui::Menus<'_>>().get_sheet();
        let unmute = menu.items.iter().find(|item| item.label == WORDS.phrase(Phrase::UnmuteCategory)).expect("Unmute");
        assert!(unmute.hint.starts_with("Muted until"), "{}", unmute.hint);
        drawn.matches_part(
            &Part::component("MenuCard").layered(),
            &format!("category-menu-muted-{scheme:?}").to_lowercase(),
        );
    }
}

#[test]
fn the_lists_menu_is_the_reference_with_its_check_ticked_once_chosen() {
    for scheme in Scheme::ALL {
        let (window, id) = owner();
        let mut drawn = drawn_in(window, scheme);
        go(&mut drawn, WindowMessage::Menu(id, MenuFrom::Pane));
        let shown = entries(&drawn);
        assert_eq!(shown[0], (WORDS.phrase(Phrase::HideMutedChannels).into_owned(), true, false), "{shown:?}");
        go(&mut drawn, WindowMessage::Pick(id, Pick::HideMuted));
        go(&mut drawn, WindowMessage::Menu(id, MenuFrom::Pane));
        pointer_gone(&mut drawn);
        let shown = entries(&drawn);
        assert_eq!(shown[0], (WORDS.phrase(Phrase::HideMutedChannels).into_owned(), true, true), "{shown:?}");
        drawn.matches_part(&Part::component("MenuCard").layered(), &format!("list-menu-{scheme:?}").to_lowercase());
    }
}

#[test]
fn the_duplicate_dialog_is_the_reference_with_the_name_it_copies_and_what_the_copy_keeps() {
    let title = WORDS.phrase(Phrase::DuplicateChannel).into_owned();
    for scheme in Scheme::ALL {
        let (window, id) = owner();
        let mut drawn = drawn_in(window, scheme);
        let booth = ListKey::Channel(harness::channel_id("a"));
        go(&mut drawn, WindowMessage::ListMenu(id, booth.clone()));
        go(&mut drawn, WindowMessage::ListPick(id, booth, ListPick::Duplicate));
        pointer_gone(&mut drawn);
        let texts = crate::common::texts(&drawn);
        let note = WORDS.say(&Sentence::DuplicateVoiceNote("Booth".into()));
        assert!(texts.contains(&note), "{texts:?}");
        assert_eq!(
            crate::common::control(&drawn, AccessibleRole::TextInput, &WORDS.phrase(Phrase::ChannelName))
                .element
                .accessible_value()
                .map(String::from)
                .unwrap_or_default(),
            "Booth"
        );
        go(&mut drawn, WindowMessage::Dialog(DialogMessage::Named("Booth 2".into())));
        drawn.matches_part(
            &Part::control(AccessibleRole::Groupbox, &title).layered(),
            &format!("duplicate-dialog-{scheme:?}").to_lowercase(),
        );
    }
}
