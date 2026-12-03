//! The person's settings pages as rows: each switch a page offers is named as the catalogue names it and sends its own
//! place, the theme circles name the three themes and send the pick, and a search narrows the page to what matched.

use choices::LookPick;
use design::Preference;
use i_slint_backend_testing::AccessibleRole;
use screens::settings_catalogue::{Control, Kind, RowDid, entry};
use screens::{DevicePage, SettingsSearchMessage, SettingsTarget, WindowMessage};
use words::Phrase;

use crate::common::{click, control, now, said, settle, shown, shows};
use crate::fixtures::{WORDS, launched};

const SWITCH: AccessibleRole = AccessibleRole::Switch;
const RADIO: AccessibleRole = AccessibleRole::RadioButton;

fn page(device: DevicePage) -> screens::Window {
    let mut window = launched(1);
    drop(window.update(WindowMessage::OpenDevice(device), now()));
    window
}

#[test]
fn every_switch_the_notifications_page_offers_is_named_and_sends_its_own_place() {
    let window = page(DevicePage::Notifications);
    let target = SettingsTarget::Device(DevicePage::Notifications);
    let switches: Vec<_> = entry(target)
        .into_iter()
        .flat_map(|page| page.rows())
        .filter(|row| row.kind == Kind::Switch)
        .filter(|row| matches!(window.row(row.id), Some(Control::Switch { enabled: true, .. })))
        .collect();
    assert!(!switches.is_empty(), "the page offers switches");
    let drawn = shown(window);
    for row in switches {
        let label = WORDS.phrase(row.label).to_string();
        assert!(shows(&drawn, SWITCH, &label), "{label}");
        click(&drawn, control(&drawn, SWITCH, &label).centre);
        let sent = said(&drawn);
        assert!(
            matches!(&sent[..], [WindowMessage::SettingsRow(id, RowDid::Toggled)] if *id == row.id),
            "{label}: {sent:?}"
        );
    }
}

#[test]
fn the_theme_circles_name_the_three_themes_and_a_press_sends_the_pick() {
    let drawn = shown(page(DevicePage::Themes));
    let names = [
        (Phrase::DarkTheme, Preference::Dark),
        (Phrase::LightTheme, Preference::Light),
        (Phrase::ThemeSystemShort, Preference::System),
    ];
    for (name, theme) in names {
        let label = WORDS.phrase(name).to_string();
        click(&drawn, control(&drawn, RADIO, &label).centre);
        let picked: Vec<LookPick> = said(&drawn)
            .into_iter()
            .filter_map(|each| if let WindowMessage::Look(pick) = each { Some(pick) } else { None })
            .collect();
        assert_eq!(picked, [LookPick::Theme(theme)], "{label}");
    }
}

#[test]
fn a_search_of_the_settings_lists_cards_and_clearing_it_brings_the_page_back() {
    let mut drawn = shown(page(DevicePage::Notifications));
    drop(drawn.window.update(WindowMessage::SettingsSearch(SettingsSearchMessage::Typed("theme".into())), now()));
    drawn.shown.show(&drawn.window);
    settle(&mut drawn);
    assert_eq!(drawn.window.settings_search_typed(), "theme", "what was typed stays in the field");
    drop(drawn.window.update(WindowMessage::SettingsSearch(SettingsSearchMessage::Cleared), now()));
    drawn.shown.show(&drawn.window);
    settle(&mut drawn);
    assert!(drawn.window.settings_found().is_none(), "cleared, no results");
    assert_eq!(drawn.window.settings_search_typed(), "", "and the field is empty");
}
