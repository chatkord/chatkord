//! A person's popover: the roles they hold, as pills that share a line while it holds them and wrap where it does not.

use std::time::Instant;

use design::Scheme;
use i_slint_backend_testing::AccessibleRole;
use proto::rules::Place;
use screens::harness::{self, ADMIN_PLACE, Clock, default_role_entry, role_entry};
use screens::{PersonFrom, PlaceMessage, WindowMessage};
use slint::PhysicalSize;
use ui::headless::Drawn;

use crate::common::{control, settle};
use crate::fixtures::tell;

#[test]
fn role_badges_share_a_line_while_it_holds_them_and_wrap_onto_the_next_where_it_does_not() {
    let clock = Clock(Instant::now());
    let (mut window, owls) = harness::chatting(&clock);
    harness::every_switch_on(&mut window, &clock, owls);
    let below = |by: u32| Place::at(ADMIN_PLACE.position() + by);
    let roles = vec![
        role_entry("o", "Owner", Place::OWNER, &[]),
        role_entry("m", "Moderators", below(1), &[]),
        role_entry("t", "Tournament hosts", below(2), &[]),
        role_entry("c", "Community helpers", below(3), &[]),
        default_role_entry("e", "Member", below(4), &[]),
    ];
    tell(&mut window, owls, PlaceMessage::Server(screens::ServerMessage::RolesListed(Ok(roles))));
    harness::people_listed_as(&mut window, &clock, owls, proto::status::Shown::Online, &[("bo", &["m", "t", "c"])]);
    window.set_room(screens::frame::Room { width: 1280.0, height: 800.0 });
    let _ =
        window.update(WindowMessage::Person(owls, harness::member("bo"), PersonFrom::Members), crate::common::now());
    let mut drawn = Drawn::new(window, Scheme::Dark, PhysicalSize::new(1280, 800));
    settle(&mut drawn);
    let card = control(&drawn, AccessibleRole::Groupbox, "Bo");
    let badge = |name: &str| control(&drawn, AccessibleRole::ListItem, name);
    let (first, second, third) = (badge("Moderators"), badge("Tournament hosts"), badge("Community helpers"));
    for each in [&first, &second, &third] {
        let inside = each.at.x >= card.at.x && each.at.x + each.size.width <= card.at.x + card.size.width + 0.5;
        assert!(inside, "inside the popover: {:?} {:?} in {:?} {:?}", each.at, each.size, card.at, card.size);
    }
    assert!((first.at.y - second.at.y).abs() < 0.5, "two fit on the first line: {:?} {:?}", first.at, second.at);
    assert!(third.at.y >= first.at.y + first.size.height, "the third goes on the next: {:?}", third.at);
}
