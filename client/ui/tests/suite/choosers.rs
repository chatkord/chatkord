//! The chooser over the composer: a press on a row chooses that row, and while it is open the arrows, Enter and
//! Escape go to it and never reach the field, while letters still do.

use std::time::Instant;

use i_slint_backend_testing::AccessibleRole;
use screens::harness::{self, Clock};
use screens::{DiscussionMessage, PlaceMessage, WindowMessage};
use slint::platform::Key;
use ui::headless::Drawn;

use crate::common::{Found, click, control, every, key, labels, now, said, settle, shown, typed};

/// #general with the people listed, "@" typed in the composer and the chooser it opened shown.
fn choosing() -> Drawn {
    let clock = Clock(Instant::now());
    let (mut window, owls) = harness::chatting(&clock);
    harness::people_listed(&mut window, &clock, owls);
    let mut drawn = shown(window);
    let field = labels(&drawn)
        .into_iter()
        .find_map(|said| {
            said.strip_prefix("TextInput ").filter(|label| label.starts_with("Message")).map(str::to_owned)
        })
        .expect("the composer");
    click(&drawn, control(&drawn, AccessibleRole::TextInput, &field).centre);
    typed(&drawn, "@");
    feed(&mut drawn);
    assert!(drawn.window.places()[0].choosing(&harness::general_compose()).is_some(), "the @ opened the chooser");
    drawn
}

fn feed(drawn: &mut Drawn) -> Vec<WindowMessage> {
    let sent = said(drawn);
    for message in &sent {
        drop(drawn.window.update(message.clone(), now()));
    }
    drawn.shown.show(&drawn.window);
    settle(drawn);
    sent
}

fn discussed(sent: &[WindowMessage]) -> Vec<&DiscussionMessage> {
    sent.iter()
        .filter_map(|message| match message {
            WindowMessage::At(_, PlaceMessage::Discussion(said)) => Some(said),
            _ => None,
        })
        .collect()
}

#[test]
fn a_press_on_a_row_chooses_it() {
    let drawn = choosing();
    let inside = |area: &Found, found: &Found| {
        found.at.x >= area.at.x - 0.5
            && found.at.x + found.size.width <= area.at.x + area.size.width + 0.5
            && found.at.y >= area.at.y - 0.5
            && found.at.y + found.size.height <= area.at.y + area.size.height + 0.5
    };
    let rows = every(&drawn, AccessibleRole::ListItem);
    let chooser = every(&drawn, AccessibleRole::List)
        .into_iter()
        .find(|list| {
            rows.iter().any(|row| inside(list, row) && row.element.accessible_label().is_some_and(|said| said == "Bo"))
        })
        .expect("the chooser lists Bo");
    let offered: Vec<Found> = rows.into_iter().filter(|row| inside(&chooser, row)).collect();
    let at = offered.iter().position(|row| row.element.accessible_label().is_some_and(|said| said == "Bo")).unwrap();
    click(&drawn, offered[at].centre);
    let sent = said(&drawn);
    assert!(matches!(discussed(&sent)[..], [DiscussionMessage::Choose(Some(index))] if *index == at), "{sent:?}");
}

#[test]
fn the_keys_go_to_the_chooser_before_the_field() {
    let drawn = choosing();
    for (pressed, wanted) in [
        (Key::DownArrow, DiscussionMessage::ChooseNext),
        (Key::UpArrow, DiscussionMessage::ChoosePrevious),
        (Key::Return, DiscussionMessage::Choose(None)),
        (Key::Escape, DiscussionMessage::Escape),
    ] {
        key(&drawn, pressed);
        let sent = said(&drawn);
        assert_eq!(discussed(&sent).len(), 1, "{pressed:?} reaches only the chooser: {sent:?}");
        assert_eq!(format!("{:?}", discussed(&sent)[0]), format!("{wanted:?}"), "{pressed:?}");
    }
    typed(&drawn, "b");
    let sent = said(&drawn);
    let reached = discussed(&sent);
    assert!(
        reached.iter().any(|said| matches!(said, DiscussionMessage::Draft(text) if text == "@b")),
        "a letter reaches the field: {sent:?}"
    );
}

/// #general with the people listed, the account holding `grants`, the roles listed where it may mention them, and
/// `text` typed in the composer: the chooser it opened, cut with what is around it.
fn chooser_on(text: &str, grants: &[proto::rules::Grant], scheme: design::Scheme) -> ui::refs::Frame {
    let clock = Clock(Instant::now());
    let (mut window, owls) = harness::chatting(&clock);
    harness::people_listed(&mut window, &clock, owls);
    harness::roles_listed(&mut window, &clock, owls);
    if !grants.is_empty() {
        harness::standing(&mut window, &clock, owls, grants);
    }
    let mut drawn = crate::components::drawn_in(window, scheme);
    let field = labels(&drawn)
        .into_iter()
        .find_map(|said| {
            said.strip_prefix("TextInput ").filter(|label| label.starts_with("Message")).map(str::to_owned)
        })
        .expect("the composer");
    let composer = control(&drawn, AccessibleRole::TextInput, &field);
    click(&drawn, composer.centre);
    typed(&drawn, text);
    feed(&mut drawn);
    slint::ComponentHandle::window(drawn.shown.component()).dispatch_event(slint::platform::WindowEvent::PointerExited);
    let chooser = every(&drawn, AccessibleRole::List)
        .into_iter()
        .filter(|list| list.at.y + list.size.height <= composer.at.y + 1.0 && list.at.x >= composer.at.x - 24.0)
        .min_by(|a, b| (a.size.width * a.size.height).total_cmp(&(b.size.width * b.size.height)))
        .unwrap_or_else(|| panic!("{text}: the chooser: {:#?}", labels(&drawn)));
    crate::common::cropped(&drawn, &chooser, 8.0)
}

#[test]
fn every_chooser_is_the_reference() {
    let admin = proto::rules::Grant::ALL;
    for (name, text, grants) in [
        ("chat-emoji-chooser", "what a night :par", &[][..]),
        ("chat-channels-chooser", "the rules are in #", &[][..]),
        ("chat-mentions-chooser", "@", &admin[..]),
        ("chat-mentions-member-chooser", "@", &[][..]),
    ] {
        crate::components::row_of(name, |scheme| vec![chooser_on(text, grants, scheme)]);
    }
}
