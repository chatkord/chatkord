//! Every control that opens a layer over the window, or folds one open, says so to a screen reader: expandable, and
//! expanded only while the model holds what it opens open.

use std::time::Instant;

use design::Scheme;
use i_slint_backend_testing::AccessibleRole;
use proto::chatkord_v1::ChannelOverwrite;
use proto::rules::{Grant, Place};
use screens::harness::{self, Clock, GENERAL};
use screens::settings_catalogue::entry;
use screens::{
    Access, ChannelPage, DialogMessage, InviteMessage, ListKey, MakingMessage, PageMessage, Pick, PlaceId,
    PlaceMessage, SettingsSearchMessage, Window, WindowMessage,
};
use slint::PhysicalSize;
use terms::Secret;
use ui::headless::Drawn;
use words::Phrase;

use crate::app::{about_chatkord, members_page, roles_page, tall};
use crate::common::{
    BESIDE_WIDTH, all, click, control, drawn_in, every, go, hover, labels, pressed, said, settle, shown,
};
use crate::fixtures::{WORDS, call, tell};

const BUTTON: AccessibleRole = AccessibleRole::Button;
const ITEM: AccessibleRole = AccessibleRole::ListItem;
const COMBO: AccessibleRole = AccessibleRole::Combobox;

fn word(phrase: Phrase) -> String {
    WORDS.phrase(phrase).to_string()
}

/// The control of `role` named `label`, pressed, and what that said given to the model.
fn opened(drawn: &mut Drawn, role: AccessibleRole, label: &str) {
    for message in pressed(drawn, role, label) {
        go(drawn, message);
    }
}

/// What a screen reader names the one control of `role` the window shows whose name starts with `start`.
fn named_from(drawn: &Drawn, role: AccessibleRole, start: &str) -> String {
    every(drawn, role)
        .into_iter()
        .filter_map(|found| found.element.accessible_label().map(String::from))
        .find(|name| name.starts_with(start))
        .unwrap_or_else(|| panic!("no {role:?} named from {start:?}; shown: {:#?}", labels(drawn)))
}

/// Night Owls as its owner, holding every word, its channels and roles listed and the server open.
fn owner(clock: &Clock) -> (Window, PlaceId) {
    let (mut window, id) = harness::placed_holding(clock, Place::OWNER, Grant::ALL.into_iter().collect());
    harness::roles_listed(&mut window, clock, id);
    window.update(WindowMessage::Open(id), clock.at());
    (window, id)
}

/// A member's More on the members page opens the menu of what may be done to them, and says whether it is open.
#[test]
fn a_menu_button_says_it_opened() {
    let mut drawn = shown(members_page(true));
    let more = |drawn: &Drawn| control(drawn, BUTTON, "More for Bo").element.accessible_expanded();
    assert_eq!(more(&drawn), Some(false), "the menu, shut");
    opened(&mut drawn, BUTTON, "More for Bo");
    assert_eq!(more(&drawn), Some(true), "the menu, open");
}

/// A new channel's Add role or member opens the menu of whom its access lets in, and says whether it is open.
#[test]
fn a_new_channels_add_role_or_member_says_it_opened() {
    let clock = Clock(Instant::now());
    let (mut window, id) = owner(&clock);
    window.update(WindowMessage::CreateChannel(id), clock.at());
    window.update(WindowMessage::Dialog(DialogMessage::Making(MakingMessage::Switch(Access::Private))), clock.at());
    let mut drawn = drawn_in(window, Scheme::Dark, tall());
    let add = word(Phrase::AddRoleOrMember);
    let first = |drawn: &Drawn| {
        let mut found = all(drawn, BUTTON, &add);
        found.sort_by(|a, b| a.at.y.total_cmp(&b.at.y));
        found.into_iter().next().unwrap_or_else(|| panic!("no {add:?}; shown: {:#?}", labels(drawn)))
    };
    assert_eq!(first(&drawn).element.accessible_expanded(), Some(false), "the menu, shut");
    click(&drawn, first(&drawn).centre);
    for message in said(&drawn) {
        go(&mut drawn, message);
    }
    assert_eq!(first(&drawn).element.accessible_expanded(), Some(true), "the menu, open");
}

/// A channel's Permissions tab's Add override opens the popout that adds a role or member, and says whether it is
/// open.
#[test]
fn a_channels_add_override_says_it_opened() {
    let clock = Clock(Instant::now());
    let (mut window, id) = owner(&clock);
    let general = harness::channel_id(GENERAL);
    tell(&mut window, id, PlaceMessage::Page(PageMessage::OpenChannelSettings(ListKey::Channel(general.clone()))));
    tell(&mut window, id, PlaceMessage::Page(PageMessage::ChannelPage(ChannelPage::Permissions)));
    let none: Vec<ChannelOverwrite> = Vec::new();
    let told = screens::ServerMessage::Overwrites { channel: general, listed: Ok(none) };
    tell(&mut window, id, PlaceMessage::Server(told));
    let mut drawn = drawn_in(window, Scheme::Dark, PhysicalSize::new(BESIDE_WIDTH, 2600));
    let add = word(Phrase::AddOverride);
    let state = |drawn: &Drawn| control(drawn, BUTTON, &add).element.accessible_expanded();
    assert_eq!(state(&drawn), Some(false), "the popout, shut");
    opened(&mut drawn, BUTTON, &add);
    assert_eq!(state(&drawn), Some(true), "the popout, open");
}

/// A role's colour swatch opens the colour picker, and says whether it is open.
#[test]
fn a_colour_fields_swatch_says_it_opened() {
    let mut drawn = drawn_in(roles_page(true), Scheme::Dark, PhysicalSize::new(BESIDE_WIDTH, 2600));
    let colour = word(Phrase::ColourOpen);
    let swatch = |drawn: &Drawn| control(drawn, BUTTON, &colour).element.accessible_expanded();
    assert_eq!(swatch(&drawn), Some(false), "the picker, shut");
    opened(&mut drawn, BUTTON, &colour);
    assert_eq!(swatch(&drawn), Some(true), "the picker, open");
}

/// A project's row of the licences folds its notice open, and says whether it is open.
#[test]
fn a_licence_notices_row_says_it_opened() {
    let mut drawn = drawn_in(about_chatkord(true, None), Scheme::Dark, tall());
    let notices = harness::notices();
    let group = &notices.groups()[0];
    let label = format!("{}, {}, {}", group.name(), group.what(), group.licence());
    let row = |drawn: &Drawn| control(drawn, ITEM, &label).element.accessible_expanded();
    assert_eq!(row(&drawn), Some(false), "the notice, shut");
    opened(&mut drawn, ITEM, &label);
    assert_eq!(row(&drawn), Some(true), "the notice, open");
}

/// A card of the settings search's results folds what it found on its page open, and says whether it is open.
#[test]
fn a_settings_search_card_says_it_opened() {
    let clock = Clock(Instant::now());
    let mut window = crate::fixtures::launched(1);
    window.update(WindowMessage::OpenDevice(screens::DevicePage::Notifications), clock.at());
    window.update(WindowMessage::SettingsSearch(SettingsSearchMessage::Typed("theme".into())), clock.at());
    let settled = screens::Moment { now: clock.0 + design::SETTINGS_SEARCH_DEBOUNCE, ..clock.at() };
    window.update(WindowMessage::Tick, settled);
    let mut drawn = shown(window);
    let found = drawn.window.settings_found().expect("the search found something");
    let target = found.pages[0].target;
    let page = entry(target).map(|page| drawn.window.page_name(page)).expect("a page of the catalogue");
    go(&mut drawn, WindowMessage::SettingsSearch(SettingsSearchMessage::Card(target)));
    let name = named_from(&drawn, BUTTON, &format!("{}, ", WORDS.phrase(page)));
    let card = |drawn: &Drawn| control(drawn, BUTTON, &name).element.accessible_expanded();
    assert_eq!(card(&drawn), Some(false), "the card, folded");
    opened(&mut drawn, BUTTON, &name);
    assert_eq!(card(&drawn), Some(true), "the card, open");
}

/// A message's More actions in its hover bar opens the message's menu, and says whether it is open.
#[test]
fn a_messages_more_actions_says_it_opened() {
    let mut drawn = shown(harness::chatting(&Clock(Instant::now())).0);
    let hello = every(&drawn, ITEM)
        .into_iter()
        .find(|found| found.element.accessible_label().is_some_and(|said| said.ends_with(", hello")))
        .unwrap_or_else(|| panic!("no message saying hello; shown: {:#?}", labels(&drawn)));
    hover(&drawn, hello.centre);
    settle(&mut drawn);
    let more = word(Phrase::MoreActions);
    let state = |drawn: &Drawn| control(drawn, BUTTON, &more).element.accessible_expanded();
    assert_eq!(state(&drawn), Some(false), "the menu, shut");
    opened(&mut drawn, BUTTON, &more);
    assert_eq!(state(&drawn), Some(true), "the menu, open");
}

/// The call header's Voice options and Audio controls open their panels over the call, and say whether they are open.
#[test]
fn the_headers_call_controls_say_they_opened() {
    for name in [word(Phrase::VoiceOptions), word(Phrase::AudioControls)] {
        let mut drawn = shown(call(&["Ada", "Grace"]));
        let state = |drawn: &Drawn| control(drawn, BUTTON, &name).element.accessible_expanded();
        assert_eq!(state(&drawn), Some(false), "{name}, shut");
        opened(&mut drawn, BUTTON, &name);
        assert_eq!(state(&drawn), Some(true), "{name}, open");
    }
}

/// The invite settings' Expire after opens its list of choices, and says whether it is open.
#[test]
fn a_select_says_it_opened() {
    let clock = Clock(Instant::now());
    let (mut window, id) = harness::inviter(&clock);
    window.update(WindowMessage::Pick(id, Pick::Invite), clock.at());
    let invited = terms::Invited { code: Secret::new("Kx7fQ2".repeat(7) + "a"), expires_at: None };
    tell(&mut window, id, PlaceMessage::Page(PageMessage::Invited(Ok(invited))));
    window.update(WindowMessage::Dialog(DialogMessage::Invite(InviteMessage::Edit)), clock.at());
    let mut drawn = shown(window);
    let expire = word(Phrase::ExpireAfter);
    let state = |drawn: &Drawn| control(drawn, COMBO, &expire).element.accessible_expanded();
    assert_eq!(state(&drawn), Some(false), "the choices, shut");
    opened(&mut drawn, COMBO, &expire);
    assert_eq!(state(&drawn), Some(true), "the choices, open");
}
