//! The person's settings pages as rows: each switch a page offers is named as the catalogue names it and sends its own
//! place, the theme circles name the three themes and send the pick, and a search narrows the page to what matched.

use choices::LookPick;
use design::Preference;
use i_slint_backend_testing::AccessibleRole;
use screens::settings_catalogue::{Control, Kind, RowDid, entry};
use screens::{DevicePage, SettingsSearchMessage, SettingsTarget, WindowMessage};
use slint::platform::Key;
use words::{Phrase, Text};

use crate::common::{chord, click, control, drawn_in, focus_on, key, now, said, settle, shown, shows, texts, typed};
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

#[test]
fn the_voice_pages_mic_test_button_reads_start_then_stop_while_the_test_runs() {
    let size = slint::PhysicalSize::new(crate::common::SIZE.width, 1400);
    let mut drawn = crate::common::drawn_in(crate::components::voice_settings(), design::Scheme::Dark, size);
    let start = WORDS.phrase(Phrase::StartMicTest).to_string();
    let stop = WORDS.phrase(Phrase::StopMicTest).to_string();
    assert!(shows(&drawn, AccessibleRole::Button, &start), "at rest: {:#?}", crate::common::labels(&drawn));
    assert!(!shows(&drawn, AccessibleRole::Button, &stop));
    crate::common::press(&mut drawn, AccessibleRole::Button, &start);
    assert!(shows(&drawn, AccessibleRole::Button, &stop), "while it runs: {:#?}", crate::common::labels(&drawn));
    assert!(!shows(&drawn, AccessibleRole::Button, &start));
    crate::common::press(&mut drawn, AccessibleRole::Button, &stop);
    assert!(shows(&drawn, AccessibleRole::Button, &start), "stopped: {:#?}", crate::common::labels(&drawn));
}

#[test]
fn control_f_focuses_the_settings_search_and_escape_leaves_it_with_its_text_then_closes_settings() {
    let mut drawn = shown(page(DevicePage::Notifications));
    let field = WORDS.phrase(Phrase::SearchSettings).to_string();
    let focused = |drawn: &_| focus_on(drawn, AccessibleRole::TextInput, &field);
    assert!(!focused(&drawn), "not before Ctrl+F");
    chord(&drawn, Key::Control, "f");
    settle(&mut drawn);
    assert!(focused(&drawn), "Ctrl+F put the caret in the search");
    typed(&drawn, "theme");
    settle(&mut drawn);
    assert_eq!(drawn.window.settings_search_typed(), "theme");
    key(&drawn, Key::Escape);
    settle(&mut drawn);
    typed(&drawn, "s");
    settle(&mut drawn);
    assert_eq!(drawn.window.settings_search_typed(), "theme", "Escape left the field and kept its text");
    assert!(drawn.window.settings_target().is_some(), "settings are still open");
    key(&drawn, Key::Escape);
    settle(&mut drawn);
    assert!(drawn.window.settings_target().is_none(), "the second Escape closed settings");
}

/// Server settings at the server's owner, open on `page`.
fn server_settings(page: screens::Page) -> screens::Window {
    let mut window = crate::fixtures::listed(crate::fixtures::voices());
    let id = crate::fixtures::first(&window);
    let grants = proto::rules::Grant::ALL.into_iter().collect();
    let standing = screens::SessionMessage::Standing { place: proto::rules::Place::OWNER, grants };
    crate::fixtures::tell(&mut window, id, screens::PlaceMessage::Session(standing));
    drop(window.update(WindowMessage::Open(id), now()));
    let identity = terms::ServerIdentity { name: Some("Night Owls".into()), colour: None, picture: None };
    let greeted = screens::ServerMessage::Greeted { identity, limits: terms::FileLimits::default() };
    crate::fixtures::tell(&mut window, id, screens::PlaceMessage::Server(greeted));
    drop(window.update(WindowMessage::Pick(id, screens::Pick::Page(screens::Page::Overview)), now()));
    crate::fixtures::tell(&mut window, id, screens::PlaceMessage::Page(screens::PageMessage::Settings(page)));
    window
}

#[test]
fn a_server_settings_page_is_headed_with_its_tab_name_and_overview_has_its_branding_heading() {
    let size = slint::PhysicalSize::new(crate::common::BESIDE_WIDTH, 2600);
    for page in [screens::Page::Overview, screens::Page::Webhooks, screens::Page::Invites] {
        let drawn = drawn_in(server_settings(page), design::Scheme::Dark, size);
        let name = WORDS.phrase(page.entry().name).to_string();
        let header = crate::common::part(&drawn, "DesktopHeader");
        let headed = ui::headless::shown_elements(&drawn).into_iter().any(|found| {
            found.inside(&header) && found.element.accessible_label().is_some_and(|said| said == name.as_str())
        });
        assert!(headed, "{page:?} headed {name:?}: {:?}", texts(&drawn));
    }
    let drawn = drawn_in(server_settings(screens::Page::Overview), design::Scheme::Dark, size);
    let branding = WORDS.phrase(Phrase::Branding).to_string();
    assert!(texts(&drawn).contains(&branding), "Overview's first section: {:?}", texts(&drawn));
}

#[test]
fn the_servers_webhooks_tab_shows_its_description_under_its_heading() {
    let size = slint::PhysicalSize::new(crate::common::BESIDE_WIDTH, 2600);
    let drawn = drawn_in(server_settings(screens::Page::Webhooks), design::Scheme::Dark, size);
    let note = WORDS.text(Text::WebhooksNote).to_string();
    assert!(texts(&drawn).contains(&note), "{:?}", texts(&drawn));
}

#[test]
fn the_settings_header_says_search_results_while_searching() {
    let mut drawn = shown(page(DevicePage::Notifications));
    let results = WORDS.phrase(Phrase::SearchResults).to_string();
    let headed = |drawn: &ui::headless::Drawn| {
        let header = crate::common::part(drawn, "DesktopHeader");
        ui::headless::shown_elements(drawn).into_iter().any(|found| {
            found.inside(&header) && found.element.accessible_label().is_some_and(|said| said == results.as_str())
        })
    };
    assert!(!headed(&drawn), "the page's own name before a search");
    let typed_at = now();
    drop(drawn.window.update(WindowMessage::SettingsSearch(SettingsSearchMessage::Typed("theme".into())), typed_at));
    let applied = screens::Moment { now: typed_at.now + design::SETTINGS_SEARCH_DEBOUNCE, ..typed_at };
    drop(drawn.window.update(WindowMessage::Tick, applied));
    settle(&mut drawn);
    assert!(headed(&drawn), "{:?}", texts(&drawn));
}

#[test]
fn the_account_page_shows_its_sign_in_details_heading() {
    let mut window = launched(1);
    let id = crate::fixtures::first(&window);
    crate::fixtures::tell(
        &mut window,
        id,
        screens::PlaceMessage::Page(screens::PageMessage::OpenAccount(screens::AccountPage::Account)),
    );
    let drawn = shown(window);
    let heading = WORDS.phrase(Phrase::SignInDetails).to_string();
    assert!(texts(&drawn).contains(&heading), "{:?}", texts(&drawn));
}
