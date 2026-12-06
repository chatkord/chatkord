//! What the window tells a screen reader of its controls: how news is read out, what is ticked, open or chosen,
//! what a field holds, and what is read only while it shows.

use i_slint_backend_testing::{AccessibleLiveness, AccessibleRole, ElementRoot};
use proto::rules::Grant;
use screens::harness::{self, Clock};
use screens::{CallMessage, Page, PageMessage, PlaceId, PlaceMessage, Subject, Window, WindowMessage};
use std::time::Instant;
use words::{Phrase, Sentence};

use crate::common::{control, hover, labels, now, settle, shown, shows};
use crate::fixtures::{WORDS, call, first, listed, sound, tell, voices};

fn microphone_failed() -> Window {
    let mut window = call(&["Ada Lovelace", "Bo"]);
    let id = first(&window);
    let said = Sentence::Said("The microphone stopped answering.".into());
    tell(&mut window, id, PlaceMessage::Call(CallMessage::Notice(Subject::Microphone, said)));
    window
}

fn microphone_changed() -> Window {
    let mut window = call(&["Ada Lovelace", "Bo"]);
    let id = first(&window);
    let said = Sentence::SoundGone { was: "Headset".into(), now: Some("Desk".into()) };
    tell(&mut window, id, PlaceMessage::Call(CallMessage::Notice(Subject::Microphone, said)));
    window
}

fn owner() -> (Window, PlaceId) {
    let mut window = listed(voices());
    let id = first(&window);
    let grants = Grant::ALL.into_iter().collect();
    tell(
        &mut window,
        id,
        PlaceMessage::Session(screens::SessionMessage::Standing { place: proto::rules::Place::OWNER, grants }),
    );
    let _ = window.update(WindowMessage::Open(id), now());
    (window, id)
}

/// The members page with Bo's roles menu open, Bo holding `roles`.
fn with_roles_menu_holding(roles: &[&str]) -> Window {
    let clock = Clock(Instant::now());
    let (mut window, id) = owner();
    tell(&mut window, id, PlaceMessage::Page(PageMessage::Settings(Page::Members)));
    harness::roles_listed(&mut window, &clock, id);
    let entry = |user: &str, name: &str, roles: &[&str]| proto::chatkord_v1::MemberEntry {
        user_id: user.into(),
        handle: name.into(),
        display_name: name.into(),
        role_ids: roles.iter().map(|role| role.to_string()).collect(),
        place: proto::rules::Place::BOTTOM.wire(),
        grants: Vec::new(),
        colour: None,
        banned: false,
    };
    let members = vec![entry("3", "Bo", roles)];
    tell(&mut window, id, PlaceMessage::Page(PageMessage::MembersListed(Ok(members))));
    let open = screens::MembersMessage::Menu(harness::member("3"), screens::MemberMenu::Roles);
    tell(&mut window, id, PlaceMessage::Page(PageMessage::Members(open)));
    window
}

/// Every element the window has in its tree, whatever its role.
fn everything(drawn: &ui::headless::Drawn) -> Vec<i_slint_backend_testing::ElementHandle> {
    drawn.shown.component().root_element().query_descendants().find_all()
}

#[test]
fn a_failure_is_read_out_at_once_and_other_news_in_its_turn() {
    let failure = WORDS.say(&Sentence::Said("The microphone stopped answering.".into()));
    let drawn = shown(microphone_failed());
    let news = control(&drawn, AccessibleRole::Button, &failure);
    assert_eq!(
        news.element.accessible_live_region(),
        Some(AccessibleLiveness::Assertive),
        "a failure is read out at once"
    );

    let said = WORDS.say(&Sentence::SoundGone { was: "Headset".into(), now: Some("Desk".into()) });
    let drawn = shown(microphone_changed());
    let news = control(&drawn, AccessibleRole::Button, &said);
    assert_eq!(news.element.accessible_live_region(), Some(AccessibleLiveness::Polite), "other news in its turn");
}

#[test]
fn a_menu_check_says_whether_it_is_ticked() {
    let roles = harness::server_roles();
    let admin = roles.iter().find(|role| role.role_id == harness::ADMIN_ROLE).expect("the admin role");
    for held in [false, true] {
        let holding: &[&str] =
            if held { &[harness::MEMBER_ROLE, harness::ADMIN_ROLE] } else { &[harness::MEMBER_ROLE] };
        let drawn = shown(with_roles_menu_holding(holding));
        let row = control(&drawn, AccessibleRole::ListItem, &admin.name);
        assert_eq!(row.element.accessible_checked(), Some(held), "{:#?}", labels(&drawn));
    }
}

/// The arrow beside Mute says whether its menu is open (the app suite reads it); Mute beside it opens nothing.
#[test]
fn a_call_button_with_a_menu_leaves_the_opening_to_its_arrow() {
    let mute = WORDS.phrase(Phrase::MuteMic);
    for open in [false, true] {
        let mut window = call(&["Ada Lovelace", "Bo"]);
        let id = first(&window);
        tell(&mut window, id, PlaceMessage::Call(CallMessage::Sound(sound())));
        if open {
            tell(&mut window, id, PlaceMessage::Call(CallMessage::Devices));
        }
        let drawn = shown(window);
        let own = crate::common::control_in(&drawn, &crate::common::stage(&drawn), AccessibleRole::Button, &mute);
        assert_ne!(own.element.accessible_expandable(), Some(true), "Mute itself opens nothing, open {open}");
    }
}

#[test]
fn a_plain_field_s_value_is_what_it_holds_and_an_empty_one_has_none() {
    let name = WORDS.phrase(Phrase::DisplayName);
    let field = |typed: Option<&str>| {
        let mut window = listed(voices());
        let id = first(&window);
        tell(&mut window, id, PlaceMessage::Page(PageMessage::OpenAccount(screens::AccountPage::Profile)));
        if let Some(typed) = typed {
            let typed = screens::ProfileMessage::DisplayName(typed.into());
            tell(&mut window, id, PlaceMessage::Page(PageMessage::Profile(typed)));
        }
        shown(window)
    };
    let drawn = field(Some("ada"));
    let held = control(&drawn, AccessibleRole::TextInput, &name);
    assert_eq!(held.element.accessible_value().as_deref(), Some("ada"));
    let drawn = field(None);
    let empty = control(&drawn, AccessibleRole::TextInput, &name);
    assert!(
        empty.element.accessible_value().is_none_or(|value| value.is_empty()),
        "{:?}",
        empty.element.accessible_value()
    );
    let hint = empty.element.accessible_placeholder_text().unwrap_or_default();
    // The hint is the username, which its own read-only field holds as its value.
    let username = WORDS.phrase(Phrase::UsernameLabel);
    assert!(
        everything(&drawn)
            .iter()
            .filter(|each| each.accessible_label().as_deref() != Some(&*username))
            .all(|each| hint.is_empty() || each.accessible_value().as_deref() != Some(hint.as_str())),
        "the placeholder read as typed text"
    );
}

/// The preview card in Settings › Profile is the person's own, named as the form's display name field has it now.
#[test]
fn the_profile_preview_follows_the_display_name_as_it_is_typed() {
    let account = |typed: &str| {
        let mut window = listed(voices());
        let id = first(&window);
        tell(&mut window, id, PlaceMessage::Page(PageMessage::OpenAccount(screens::AccountPage::Profile)));
        let typed = screens::ProfileMessage::DisplayName(typed.into());
        tell(&mut window, id, PlaceMessage::Page(PageMessage::Profile(typed)));
        window
    };
    let mut drawn = shown(account("Lady"));
    let preview = control(&drawn, AccessibleRole::Groupbox, "Lady");
    assert!(preview.size.width > 0.0, "the preview card is drawn");
    let id = first(&drawn.window);
    let typed = screens::ProfileMessage::DisplayName("Lady Ada".into());
    tell(&mut drawn.window, id, PlaceMessage::Page(PageMessage::Profile(typed)));
    drawn.shown.show(&drawn.window);
    settle(&mut drawn);
    assert!(shows(&drawn, AccessibleRole::Groupbox, "Lady Ada"), "the card follows the field");
    assert!(!shows(&drawn, AccessibleRole::Groupbox, "Lady"), "and keeps no earlier name");
}

/// Ada in #general, Bo's message the last; `message` told to the model and the window shown again.
fn chatting_told(drawn: &mut ui::headless::Drawn, message: PlaceMessage) {
    let id = first(&drawn.window);
    tell(&mut drawn.window, id, message);
    drawn.shown.show(&drawn.window);
    settle(drawn);
}

#[test]
fn a_messages_tools_are_in_the_tree_only_while_they_show() {
    let (reply, more) = (WORDS.phrase(Phrase::Reply), WORDS.phrase(Phrase::MoreActions));
    let tools = |drawn: &ui::headless::Drawn| {
        (shows(drawn, AccessibleRole::Button, &reply), shows(drawn, AccessibleRole::Button, &more))
    };
    let (window, _) = harness::chatting(&Clock(Instant::now()));
    let mut drawn = shown(window);
    assert_eq!(tools(&drawn), (false, false), "nothing pointed at, nothing to read: {:#?}", labels(&drawn));
    let said = labels(&drawn)
        .into_iter()
        .find_map(|said| said.strip_prefix("ListItem ").filter(|own| own.ends_with(", hello")).map(str::to_string));
    let hello = control(&drawn, AccessibleRole::ListItem, &said.expect("the message"));
    hover(&drawn, hello.centre);
    settle(&mut drawn);
    assert_eq!(tools(&drawn), (true, true), "the pointer over it: {:#?}", labels(&drawn));
    let field = labels(&drawn)
        .into_iter()
        .find_map(|said| said.strip_prefix("TextInput ").map(str::to_string))
        .expect("the composer");
    hover(&drawn, control(&drawn, AccessibleRole::TextInput, &field).centre);
    settle(&mut drawn);
    assert_eq!(tools(&drawn), (false, false), "gone with the pointer");
    let id = drawn.window.places()[0]
        .discussion()
        .and_then(|open| open.timeline())
        .and_then(|held| held.last())
        .expect("a message")
        .id
        .clone();
    chatting_told(&mut drawn, PlaceMessage::Discussion(screens::DiscussionMessage::Menu(id)));
    assert_eq!(tools(&drawn), (true, true), "held while its menu is open");
}

#[test]
fn a_side_pane_row_says_whether_it_is_the_one_shown_as_the_model_moves() {
    let (direct, threads) = (WORDS.phrase(Phrase::DirectMessages), WORDS.phrase(Phrase::Threads));
    let (mut window, owls) = harness::chatting(&Clock(Instant::now()));
    harness::every_switch_on(&mut window, &Clock(Instant::now()), owls);
    let mut drawn = shown(window);
    let selected = |drawn: &ui::headless::Drawn, label: &str| {
        control(drawn, AccessibleRole::ListItem, label).element.accessible_item_selected()
    };
    assert_eq!((selected(&drawn, "general"), selected(&drawn, &direct)), (Some(true), Some(false)), "the channel open");
    for (roll, on, off) in
        [(screens::Roll::Conversations, &direct, &threads), (screens::Roll::Threads, &threads, &direct)]
    {
        chatting_told(&mut drawn, PlaceMessage::Talk(screens::TalkMessage::Show(roll)));
        assert_eq!(selected(&drawn, on), Some(true), "{roll:?}");
        assert_eq!((selected(&drawn, off), selected(&drawn, "general")), (Some(false), Some(false)), "{roll:?}");
    }
}
