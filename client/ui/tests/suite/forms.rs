//! The parts of a settings form: a search field's ✕ and Escape, a menu hung from its button, the access card's ✕s
//! and add button, and a word's three verdicts.

use std::time::Instant;

use design::Scheme;
use i_slint_backend_testing::AccessibleRole;
use proto::chatkord_v1::{ChannelOverwrite, OverwriteState, channel_overwrite};
use proto::rules::{Grant, Grants};
use screens::channel_settings::Message as Channels;
use screens::harness::{self, ADMIN_PLACE, Clock, GENERAL, default_role_entry, member, role_entry};
use screens::{Access, MembersMessage, Page, PageMessage, PlaceId, PlaceMessage, Whom, Window, WindowMessage};
use slint::PhysicalSize;
use slint::platform::Key;
use ui::headless::Drawn;
use words::{Phrase, Sentence};

use crate::app::members_page;
use crate::common::{SIZE, all, click, control, control_in, key, labels, said, settle, shown, shows, typed};
use crate::fixtures::{WORDS, first, tell};

const BUTTON: AccessibleRole = AccessibleRole::Button;

/// The members page with `typed` in its search.
fn searching(typed: &str) -> Window {
    let mut window = members_page(true);
    let id = first(&window);
    tell(&mut window, id, PlaceMessage::Page(PageMessage::Members(MembersMessage::Search(typed.into()))));
    window
}

/// The members page's asks of its search since it was last read.
fn searched(drawn: &Drawn) -> Vec<String> {
    said(drawn)
        .into_iter()
        .map(|message| match message {
            WindowMessage::At(_, PlaceMessage::Page(PageMessage::Members(MembersMessage::Search(typed)))) => {
                format!("typed {typed}")
            }
            WindowMessage::At(_, PlaceMessage::Page(PageMessage::Members(MembersMessage::ClearSearch))) => {
                "cleared".into()
            }
            other => format!("{other:?}"),
        })
        .collect()
}

#[test]
fn a_search_field_sends_what_is_typed_and_its_clear_and_escape_clear_it_only_while_it_holds_text() {
    let (field, clear) = (WORDS.phrase(Phrase::SearchMembers), WORDS.phrase(Phrase::ClearSearch));
    let drawn = shown(members_page(true));
    assert!(!shows(&drawn, BUTTON, &clear), "no ✕ while empty: {:?}", labels(&drawn));
    click(&drawn, control(&drawn, AccessibleRole::TextInput, &field).centre);
    typed(&drawn, "g");
    assert_eq!(searched(&drawn), ["typed g"]);
    key(&drawn, Key::Escape);
    let sent = searched(&drawn);
    assert!(
        !sent.is_empty() && !sent.contains(&"cleared".to_string()),
        "an empty field leaves Escape to the page: {sent:?}"
    );

    let drawn = shown(searching("gr"));
    click(&drawn, control(&drawn, BUTTON, &clear).centre);
    assert_eq!(searched(&drawn), ["cleared"], "the ✕ clears it");
    key(&drawn, Key::Escape);
    let sent = searched(&drawn);
    assert!(!sent.contains(&"cleared".to_string()), "Escape is the field's only while it has the keyboard: {sent:?}");
    click(&drawn, control(&drawn, AccessibleRole::TextInput, &field).centre);
    key(&drawn, Key::Escape);
    assert_eq!(searched(&drawn), ["cleared"], "Escape in the field clears it and is taken");
}

/// The members page in a window `height` tall with Bo's Roles menu open: opened by a press on his Roles button, or
/// open in the model as the page is built. Bo's button, and the menu.
fn roles_menu(height: u32, pressed: bool) -> (Drawn, crate::common::Found, crate::common::Found) {
    let open = MembersMessage::Menu(harness::member("3"), screens::MemberMenu::Roles);
    let bo = |message: &WindowMessage| matches!(message, WindowMessage::At(_, PlaceMessage::Page(PageMessage::Members(MembersMessage::Menu(who, _)))) if *who == harness::member("3"));
    let mut window = members_page(true);
    if !pressed {
        let id = first(&window);
        tell(&mut window, id, PlaceMessage::Page(PageMessage::Members(open.clone())));
    }
    let size = PhysicalSize::new(SIZE.width, height);
    // Bo's button is the one whose press asks for his menu, in a window of the same size.
    let probe = Drawn::new(members_page(true), Scheme::Dark, size);
    let trigger = all(&probe, BUTTON, &WORDS.phrase(Phrase::Roles))
        .into_iter()
        .find(|button| {
            click(&probe, button.centre);
            said(&probe).iter().any(bo)
        })
        .expect("Bo's Roles button");
    let mut drawn = Drawn::new(window, Scheme::Dark, size);
    settle(&mut drawn);
    if pressed {
        click(&drawn, trigger.centre);
        assert!(said(&drawn).iter().any(bo), "a press on it asks for his menu");
        let id = first(&drawn.window);
        tell(&mut drawn.window, id, PlaceMessage::Page(PageMessage::Members(open)));
        drawn.shown.show(&drawn.window);
        settle(&mut drawn);
    }
    let menu = control(&drawn, AccessibleRole::List, &WORDS.say(&Sentence::RolesFor("Bo".into())));
    (drawn, trigger, menu)
}

#[test]
fn a_hung_menu_is_its_own_width_its_end_at_its_buttons_and_flips_over_it_near_the_windows_foot() {
    let end = |found: &crate::common::Found| found.at.x + found.size.width;
    for pressed in [true, false] {
        let (_, trigger, menu) = roles_menu(SIZE.height, pressed);
        let (at, size) = ((menu.at, menu.size), (trigger.at, trigger.size));
        assert!((menu.size.width - design::MENU_LEAST).abs() < 0.5, "pressed {pressed}: its own width: {at:?}");
        assert!(
            (end(&menu) - end(&trigger)).abs() < 0.5,
            "pressed {pressed}: its end at the button's: {at:?} {size:?}"
        );
        let under = menu.at.y - (trigger.at.y + trigger.size.height);
        assert!((under - design::Space::Xs.px()).abs() < 0.5, "pressed {pressed}: just under it: {at:?} {size:?}");
        let short = (trigger.at.y + trigger.size.height + menu.size.height / 2.0) as u32;
        let (_, trigger, menu) = roles_menu(short, pressed);
        let (at, size) = ((menu.at, menu.size), (trigger.at, trigger.size));
        let over = trigger.at.y - (menu.at.y + menu.size.height);
        assert!(
            (over - design::Space::Xs.px()).abs() < 0.5,
            "pressed {pressed}: just over it near the foot: {at:?} {size:?}"
        );
    }
}

const MODS: &str = "3";
const MEMBER: &str = "4";

fn mark(whom: channel_overwrite::Whom, word: Grant) -> ChannelOverwrite {
    let state = if matches!(whom, channel_overwrite::Whom::RoleId(ref role) if role == MEMBER) {
        OverwriteState::Deny
    } else {
        OverwriteState::Allow
    };
    ChannelOverwrite { whom: Some(whom), word: word.word().into(), state: state.into() }
}

/// Ada, an admin, on Channels with #general chosen: hidden from everyone, let into Moderators, grace and Ada.
fn private_channel() -> (Window, PlaceId) {
    let clock = Clock(Instant::now());
    let words = Grants::from_words(&["MANAGE_CHANNEL", "MANAGE_ROLES", "CHANNEL_READ", "SEND_MESSAGE"]);
    let (mut window, owls) = harness::placed_holding(&clock, ADMIN_PLACE, words);
    let roles = vec![
        role_entry("1", "Owner", proto::rules::Place::OWNER, &[]),
        role_entry("2", "Admin", ADMIN_PLACE, &[]),
        role_entry(MODS, "Moderators", proto::rules::Place::at(ADMIN_PLACE.position() + 1), &[]),
        default_role_entry(MEMBER, "Member", proto::rules::Place::at(ADMIN_PLACE.position() + 2), &[]),
    ];
    tell(&mut window, owls, PlaceMessage::Server(screens::ServerMessage::RolesListed(Ok(roles))));
    let person = |id: &str, roles: &[&str]| {
        let roles = roles.iter().map(|role| harness::role_id(role)).collect();
        let named = screens::Named { name: id.into(), colour: None, roles, picture: None };
        (member(id), named, proto::status::Shown::Online)
    };
    let entries = vec![person("ada", &["2", MEMBER]), person("grace", &[MODS, MEMBER]), person("bo", &[MEMBER])];
    let page = screens::PeoplePage { entries, next: None, presence: 1 };
    tell(&mut window, owls, PlaceMessage::People(screens::PeopleMessage::Page(Ok(page))));
    tell(&mut window, owls, PlaceMessage::Page(PageMessage::Settings(Page::Channels)));
    let marks = vec![
        mark(channel_overwrite::Whom::RoleId(MEMBER.into()), Grant::ChannelRead),
        mark(channel_overwrite::Whom::RoleId(MODS.into()), Grant::ChannelRead),
        mark(channel_overwrite::Whom::UserId("ada".into()), Grant::ChannelRead),
        mark(channel_overwrite::Whom::UserId("grace".into()), Grant::ChannelRead),
    ];
    let told = screens::ServerMessage::Overwrites { channel: harness::channel_id(GENERAL), listed: Ok(marks) };
    tell(&mut window, owls, PlaceMessage::Server(told));
    (window, owls)
}

/// What the channels page asked since it was last read.
fn channel_asks(drawn: &Drawn) -> Vec<Channels> {
    said(drawn)
        .into_iter()
        .filter_map(|message| match message {
            WindowMessage::At(_, PlaceMessage::Page(PageMessage::Channels(asked))) => Some(asked),
            _ => None,
        })
        .collect()
}

/// A window tall enough for the whole of the chosen channel: what a page scrolls out of sight is not read.
fn tall(window: Window) -> Drawn {
    let mut drawn = Drawn::new(window, Scheme::Dark, PhysicalSize::new(crate::common::BESIDE_WIDTH, 2600));
    settle(&mut drawn);
    drawn
}

#[test]
fn a_listed_row_is_taken_off_by_its_x_but_never_one_that_would_lock_this_account_out_which_says_why() {
    let drawn = tall(private_channel().0);
    let remove = |name: &str| WORDS.say(&Sentence::RemoveTarget(name.into()));
    let you = control(&drawn, BUTTON, &remove(&WORDS.phrase(Phrase::YouListed)));
    assert_eq!(you.element.accessible_enabled(), Some(false), "{:?}", labels(&drawn));
    assert_eq!(you.element.accessible_description().as_deref(), Some(&*WORDS.phrase(Phrase::WouldNotSee)), "and why");
    click(&drawn, you.centre);
    assert!(channel_asks(&drawn).is_empty(), "Ada's row stays");
    click(&drawn, control(&drawn, BUTTON, &remove("grace")).centre);
    let asked = channel_asks(&drawn);
    let grace = Whom::Member(member("grace"));
    assert!(matches!(&asked[..], [Channels::Remove(Access::Private, whom)] if *whom == grace), "{asked:?}");
    let add = all(&drawn, BUTTON, &WORDS.phrase(Phrase::AddRoleOrMember));
    click(&drawn, add.first().expect("the private card's add button").centre);
    let asked = channel_asks(&drawn);
    let private = screens::channel_settings::Adding::Access(Access::Private);
    assert!(matches!(&asked[..], [Channels::Adding(adding)] if *adding == private), "{asked:?}");
}

#[test]
fn a_verdict_not_offered_sends_nothing_and_the_chosen_one_is_said_chosen() {
    let (mut window, owls) = private_channel();
    tell(&mut window, owls, PlaceMessage::Page(PageMessage::Channels(Channels::Advanced)));
    tell(&mut window, owls, PlaceMessage::Page(PageMessage::Channels(Channels::Target(Whom::Member(member("ada"))))));
    let drawn = tall(window);
    let see = WORDS.phrase(screens::grant_words(Grant::ChannelRead).0);
    let group = control(&drawn, AccessibleRole::Groupbox, &see);
    let verdict = |name: Phrase| control_in(&drawn, &group, AccessibleRole::RadioButton, &WORDS.phrase(name));
    assert_eq!(verdict(Phrase::Allow).element.accessible_checked(), Some(true), "Ada is let in");
    for name in [Phrase::Deny, Phrase::Inherit] {
        let found = verdict(name);
        assert_eq!(found.element.accessible_checked(), Some(false), "{name:?}");
        assert_eq!(found.element.accessible_enabled(), Some(false), "{name:?} would lock her out");
        click(&drawn, found.centre);
        assert!(channel_asks(&drawn).is_empty(), "{name:?} sends nothing");
    }
    let send = WORDS.phrase(screens::grant_words(Grant::SendMessage).0);
    let group = control(&drawn, AccessibleRole::Groupbox, &send);
    click(&drawn, control_in(&drawn, &group, AccessibleRole::RadioButton, &WORDS.phrase(Phrase::Deny)).centre);
    let asked = channel_asks(&drawn);
    assert!(
        matches!(&asked[..], [Channels::Set(Grant::SendMessage, Some(proto::rules::Overwrite::Deny))]),
        "a verdict offered is sent: {asked:?}"
    );
}

#[test]
fn a_search_field_empty_holding_text_and_with_the_keyboard_is_the_reference() {
    crate::components::column_of("search-field", |scheme| {
        let field = WORDS.phrase(Phrase::SearchMembers).to_string();
        let cut =
            |drawn: &Drawn| crate::common::cropped(drawn, &control(drawn, AccessibleRole::TextInput, &field), 8.0);
        let empty = cut(&crate::components::drawn_in(members_page(true), scheme));
        let drawn = crate::components::drawn_in(searching("gr"), scheme);
        let holding = cut(&drawn);
        click(&drawn, control(&drawn, AccessibleRole::TextInput, &field).centre);
        slint::ComponentHandle::window(drawn.shown.component())
            .dispatch_event(slint::platform::WindowEvent::PointerExited);
        vec![empty, holding, cut(&drawn)]
    });
}

/// A field the keyboard is not in draws no caret, though the model set its text: only its start, where the text and
/// a caret would be, is compared, so a caret's few pixels are past the tolerance.
#[test]
fn a_field_without_the_focus_draws_no_caret() {
    let field = WORDS.phrase(Phrase::SearchMembers).to_string();
    let drawn = crate::components::drawn_in(searching("gr"), Scheme::Dark);
    let whole = crate::common::cropped(&drawn, &control(&drawn, AccessibleRole::TextInput, &field), 0.0);
    let width = whole.size.width.min(96);
    let pixels =
        whole.pixels.chunks(whole.size.width as usize).flat_map(|row| row[..width as usize].to_vec()).collect();
    let start = ui::refs::Frame { size: PhysicalSize::new(width, whole.size.height), pixels };
    ui::refs::assert("field-at-rest-dark", &start);
}
