//! The parts of a settings form: a search field's ✕ and Escape, and a menu hung from its button.

use design::Scheme;
use i_slint_backend_testing::AccessibleRole;
use screens::harness;
use screens::{MembersMessage, PageMessage, PlaceMessage, Window, WindowMessage};
use slint::PhysicalSize;
use slint::platform::Key;
use ui::headless::Drawn;
use words::{Phrase, Sentence};

use crate::app::members_page;
use crate::common::{SIZE, all, click, control, key, labels, said, settle, shown, shows, typed};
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
