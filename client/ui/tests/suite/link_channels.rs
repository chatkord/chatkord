//! Link channels in the window: the row and its glyph, a press that opens its address and chooses nothing, its menu,
//! the create dialog's Link with its address field, and its window's Overview; each picture in both schemes.

use std::time::Instant;

use i_slint_backend_testing::AccessibleRole;
use proto::chatkord_v1::Feature;
use proto::rules::{Grant, Kind, Place};
use screens::harness::{self, Clock, DOCS};
use screens::{DialogMessage, ListKey, MakingMessage, PageMessage, PlaceId, PlaceMessage, Window, WindowMessage};
use terms::CategoryId;
use ui::headless::Part;

use crate::common::{now, part_both, pressed, shown};
use crate::fixtures::{first, listed, tell, voices};

const ITEM: AccessibleRole = AccessibleRole::ListItem;

/// The server's owner, its list holding the link channel docs beside #general and the Lounge, at a server that offers
/// link channels.
fn owner() -> (Window, PlaceId) {
    let mut window = listed(voices());
    let id = first(&window);
    let grants = Grant::ALL.into_iter().collect();
    tell(&mut window, id, PlaceMessage::Session(screens::SessionMessage::Standing { place: Place::OWNER, grants }));
    let list = harness::with_link(harness::channels());
    tell(&mut window, id, PlaceMessage::Lobby(screens::LobbyMessage::Channels(Ok(Box::new(list)))));
    harness::offering(&mut window, &Clock(Instant::now()), id, &[Feature::LinkChannels]);
    window.update(WindowMessage::Open(id), now());
    (window, id)
}

fn docs() -> ListKey {
    ListKey::Channel(harness::channel_id(DOCS))
}

/// The create dialog in the category Chat, Link chosen, a name typed and an address it may not open.
fn creating() -> Window {
    let (mut window, id) = owner();
    let chat = CategoryId::parse("chat").expect("an id");
    window.update(WindowMessage::CreateChannelIn(id, chat), now());
    for message in [
        DialogMessage::Making(MakingMessage::Kind(Kind::Link)),
        DialogMessage::Named("docs".into()),
        DialogMessage::Making(MakingMessage::Url("example.invalid/docs".into())),
    ] {
        window.update(WindowMessage::Dialog(message), now());
    }
    window
}

#[test]
fn pressing_a_link_channels_row_opens_its_address_and_chooses_nothing() {
    let (window, id) = owner();
    let drawn = shown(window);
    let said = pressed(&drawn, ITEM, DOCS);
    assert!(
        said.iter().any(|message| matches!(message, WindowMessage::OpenLinkChannel(at, channel) if *at == id && *channel == harness::channel_id(DOCS))),
        "{said:?}"
    );
    assert!(
        !said.iter().any(|message| matches!(message, WindowMessage::At(_, PlaceMessage::Discussion(_)))),
        "no discussion opens: {said:?}"
    );
}

#[test]
fn a_link_channel_is_drawn_as_its_references_in_both_schemes() {
    let pane = Part::control(AccessibleRole::Navigation, "Night Owls").span(Part::component("UserPanelRegion"));
    part_both(&mut shown(owner().0), &pane, "link-pane");

    let (mut window, id) = owner();
    window.update(WindowMessage::ListMenu(id, docs()), now());
    part_both(&mut shown(window), &Part::component("MenuCard").layered(), "link-menu");

    part_both(&mut shown(creating()), &Part::component("DialogPanel").layered(), "link-create");

    let (mut window, id) = owner();
    tell(&mut window, id, PlaceMessage::Page(PageMessage::OpenChannelSettings(docs())));
    part_both(&mut shown(window), &Part::component("SettingsContent"), "link-overview");
}
