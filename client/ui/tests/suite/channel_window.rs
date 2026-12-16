//! A channel's or a category's own settings window: opened from its menu on Overview, the fields its kind has, and
//! the Permissions tab's list and tri-state rows.

use design::Scheme;
use i_slint_backend_testing::AccessibleRole;
use proto::chatkord_v1::{ChannelOverwrite, OverwriteState, channel_overwrite};
use proto::rules::{Grant, Place, VoiceLimit};
use screens::harness::{self, ADMIN_PLACE, default_role_entry, role_entry};
use screens::{
    ChannelList, ChannelPage, ListKey, Named, PageMessage, PeopleMessage, PeoplePage, PlaceId, PlaceMessage,
    TextChannel, Window, WindowMessage,
};
use slint::PhysicalSize;
use terms::CategoryId;
use ui::headless::Drawn;
use words::{Phrase, Text};

use crate::common::{BESIDE_WIDTH, Found, all, control, now, said, settle, shows, texts};
use crate::fixtures::{WORDS, first, listed, tell, voices};

const BUTTON: AccessibleRole = AccessibleRole::Button;
const FIELD: AccessibleRole = AccessibleRole::TextInput;
const ITEM: AccessibleRole = AccessibleRole::ListItem;
const RADIO: AccessibleRole = AccessibleRole::RadioButton;
const SLIDER: AccessibleRole = AccessibleRole::Slider;

const PLANS: &str = "plans";
const BOOTH: &str = "booth";
const CHAT: &str = "chat";
const TOPIC: &str = "Plans for the week";
const BOOTH_LIMIT: u32 = 25;
const EVERYONE_ROLE: &str = "20";
const MODS_ROLE: &str = "21";
const GRACE: &str = "grace";
const EVERYONE: &str = "@everyone";

fn word(phrase: Phrase) -> String {
    WORDS.phrase(phrase).to_string()
}

/// The owner's server listing the text channel Plans with a topic and the voice channel Booth with a limit, both in
/// the category Chat.
fn channels() -> ChannelList {
    let text = TextChannel {
        id: harness::channel_id(PLANS),
        name: PLANS.into(),
        timeline: harness::timeline_id(PLANS),
        revision: 0,
        topic: Some(TOPIC.into()),
    };
    let mut booth = crate::fixtures::channel(BOOTH, "Booth");
    booth.limit = VoiceLimit::of(BOOTH_LIMIT);
    harness::in_chat(ChannelList { text: vec![text], voice: vec![booth], ..ChannelList::default() })
}

fn owner() -> (Window, PlaceId) {
    let mut window = listed(voices());
    let id = first(&window);
    let grants = Grant::ALL.into_iter().collect();
    tell(&mut window, id, PlaceMessage::Session(screens::SessionMessage::Standing { place: Place::OWNER, grants }));
    tell(&mut window, id, PlaceMessage::Lobby(screens::LobbyMessage::Channels(Ok(Box::new(channels())))));
    window.update(WindowMessage::Open(id), now());
    (window, id)
}

fn tall(window: Window) -> Drawn {
    let mut drawn = Drawn::new(window, Scheme::Dark, PhysicalSize::new(BESIDE_WIDTH, 2600));
    settle(&mut drawn);
    drawn
}

/// The window with `key`'s menu open, "Edit" pressed in it as a person does, and what that said given back.
fn edited_from_menu(key: ListKey, item: Phrase) -> Drawn {
    let (mut window, id) = owner();
    window.update(WindowMessage::ListMenu(id, key), now());
    let mut drawn = tall(window);
    crate::common::press(&mut drawn, ITEM, &word(item));
    for message in said(&drawn) {
        drawn.window.update(message, now());
    }
    drawn.shown.show(&drawn.window);
    settle(&mut drawn);
    drawn
}

/// What the window said given back to it, and the result drawn.
fn replay(drawn: &mut Drawn) {
    for message in said(drawn) {
        drawn.window.update(message, now());
    }
    drawn.shown.show(&drawn.window);
    settle(drawn);
}

/// The owner's window with the row `name` pressed, as a person chooses a channel.
fn chosen(name: &str) -> Drawn {
    let (window, _) = owner();
    let mut drawn = tall(window);
    crate::common::press(&mut drawn, ITEM, name);
    replay(&mut drawn);
    drawn
}

fn page_of(drawn: &Drawn) -> Option<ChannelPage> {
    drawn.window.open()?.channel_window().map(screens::ChannelWindow::page)
}

fn text_edited() -> Drawn {
    edited_from_menu(ListKey::Channel(harness::channel_id(PLANS)), Phrase::EditChannel)
}

fn value_of(found: &Found) -> String {
    found.element.accessible_value().map(String::from).unwrap_or_default()
}

#[test]
fn a_channels_menu_opens_its_window_on_overview() {
    let drawn = text_edited();
    assert_eq!(page_of(&drawn), Some(ChannelPage::Overview));
    assert!(shows(&drawn, FIELD, &word(Phrase::ChannelName)), "{:?}", crate::common::labels(&drawn));
}

#[test]
fn only_the_chosen_channels_row_shows_its_invite_and_settings_buttons() {
    let drawn = chosen(PLANS);
    assert_eq!(all(&drawn, BUTTON, &word(Phrase::InviteMembers)).len(), 1);
    assert_eq!(all(&drawn, BUTTON, &word(Phrase::ChannelSettings)).len(), 1);
    assert!(!shows(&drawn, BUTTON, &word(Phrase::EditCategory)));
}

#[test]
fn a_rows_settings_button_opens_its_channels_window_on_overview() {
    let mut drawn = chosen(PLANS);
    crate::common::press(&mut drawn, BUTTON, &word(Phrase::ChannelSettings));
    replay(&mut drawn);
    assert_eq!(page_of(&drawn), Some(ChannelPage::Overview));
    assert_eq!(
        drawn.window.open().and_then(screens::Place::channel_window).map(|open| open.name().to_string()).as_deref(),
        Some(PLANS)
    );
}

#[test]
fn a_categorys_gear_shows_under_the_pointer_or_with_its_menu_open_and_opens_its_window() {
    let (mut window, id) = owner();
    window.update(WindowMessage::ListMenu(id, ListKey::Category(CategoryId::parse(CHAT).unwrap())), now());
    assert!(shows(&tall(window), BUTTON, &word(Phrase::EditCategory)));
    let mut drawn = tall(owner().0);
    assert!(!shows(&drawn, BUTTON, &word(Phrase::EditCategory)));
    crate::common::hover(&drawn, control(&drawn, ITEM, "Chat").centre);
    settle(&mut drawn);
    crate::common::press(&mut drawn, BUTTON, &word(Phrase::EditCategory));
    replay(&mut drawn);
    assert_eq!(page_of(&drawn), Some(ChannelPage::Overview));
}

#[test]
fn a_categorys_gear_stays_while_the_pointer_goes_from_its_name_over_its_plus_to_it() {
    let mut drawn = tall(owner().0);
    let gear = word(Phrase::EditCategory);
    crate::common::hover(&drawn, control(&drawn, ITEM, "Chat").centre);
    settle(&mut drawn);
    assert!(shows(&drawn, BUTTON, &gear), "under the name");
    crate::common::hover(&drawn, control(&drawn, BUTTON, "Create a channel in Chat").centre);
    settle(&mut drawn);
    assert!(shows(&drawn, BUTTON, &gear), "over the plus, which lies between the name and the gear");
    crate::common::hover(&drawn, control(&drawn, BUTTON, &gear).centre);
    settle(&mut drawn);
    assert!(shows(&drawn, BUTTON, &gear), "over the gear");
    crate::common::press(&mut drawn, BUTTON, &gear);
    replay(&mut drawn);
    assert_eq!(page_of(&drawn), Some(ChannelPage::Overview));
}

#[test]
fn a_text_channels_overview_shows_its_name_and_topic() {
    let drawn = text_edited();
    assert_eq!(value_of(&control(&drawn, FIELD, &word(Phrase::ChannelName))), PLANS);
    assert_eq!(value_of(&control(&drawn, FIELD, &word(Phrase::Topic))), TOPIC);
    assert!(!shows(&drawn, SLIDER, &word(Phrase::ParticipantLimit)), "a text channel has no limit");
}

#[test]
fn a_voice_channels_overview_shows_its_user_limit_and_no_topic() {
    let drawn = edited_from_menu(ListKey::Channel(harness::channel_id(BOOTH)), Phrase::EditChannel);
    let limit = control(&drawn, SLIDER, &word(Phrase::ParticipantLimit));
    assert!(value_of(&limit).contains(&BOOTH_LIMIT.to_string()), "{}", value_of(&limit));
    assert!(!shows(&drawn, FIELD, &word(Phrase::Topic)), "a voice channel has no topic");
}

#[test]
fn a_categorys_overview_shows_only_its_name() {
    let key = ListKey::Category(CategoryId::parse(CHAT).unwrap());
    let drawn = edited_from_menu(key, Phrase::EditCategory);
    assert_eq!(value_of(&control(&drawn, FIELD, &word(Phrase::CategoryName))), "Chat");
    assert!(!shows(&drawn, FIELD, &word(Phrase::Topic)));
    assert!(!shows(&drawn, SLIDER, &word(Phrase::ParticipantLimit)));
    assert!(!shows(&drawn, FIELD, &word(Phrase::ChannelName)));
}

fn mark(whom: channel_overwrite::Whom, word: Grant, state: OverwriteState) -> ChannelOverwrite {
    ChannelOverwrite { whom: Some(whom), word: word.word().into(), state: state.into() }
}

/// Plans' Permissions tab with `@everyone` hiding it, Moderators barred from sending, and grace let in.
fn permissions() -> Drawn {
    let (mut window, id) = owner();
    let below = |by: u32| Place::at(ADMIN_PLACE.position() + by);
    let roles = vec![
        role_entry("19", "Owner", Place::OWNER, &Grant::ALL),
        role_entry(MODS_ROLE, "Moderators", below(1), &[]),
        default_role_entry(EVERYONE_ROLE, EVERYONE, below(2), &[]),
    ];
    tell(&mut window, id, PlaceMessage::Server(screens::ServerMessage::RolesListed(Ok(roles))));
    let named = Named { name: GRACE.into(), colour: None, roles: Vec::new(), picture: None };
    let page = PeoplePage {
        entries: vec![(harness::member(GRACE), named, proto::status::Shown::Online.into())],
        next: None,
        presence: 1,
    };
    tell(&mut window, id, PlaceMessage::People(PeopleMessage::Page(Ok(page))));
    let key = ListKey::Channel(harness::channel_id(PLANS));
    tell(&mut window, id, PlaceMessage::Page(PageMessage::OpenChannelSettings(key)));
    tell(&mut window, id, PlaceMessage::Page(PageMessage::ChannelPage(ChannelPage::Permissions)));
    let marks = vec![
        mark(channel_overwrite::Whom::RoleId(EVERYONE_ROLE.into()), Grant::ChannelRead, OverwriteState::Deny),
        mark(channel_overwrite::Whom::RoleId(MODS_ROLE.into()), Grant::SendMessage, OverwriteState::Deny),
        mark(channel_overwrite::Whom::UserId(GRACE.into()), Grant::ChannelRead, OverwriteState::Allow),
    ];
    let told = screens::ServerMessage::Overwrites { channel: harness::channel_id(PLANS), listed: Ok(marks) };
    tell(&mut window, id, PlaceMessage::Server(told));
    tall(window)
}

#[test]
fn the_permissions_tab_lists_roles_then_members_and_everyone_last() {
    let drawn = permissions();
    let at = |name: &str| control(&drawn, ITEM, name).at.y;
    let (mods, grace, everyone) = (at("Moderators"), at(GRACE), at(EVERYONE));
    assert!(mods < grace && grace < everyone, "{mods} {grace} {everyone}");
}

/// The three cells of the row `at` of the editor, top to bottom (the set-all row first): whether each is on.
fn row_cells(drawn: &Drawn, at: usize) -> Vec<(String, bool)> {
    let cells = |label: Phrase| -> Vec<Found> {
        let mut found = all(drawn, RADIO, &word(label));
        found.sort_by(|a, b| a.at.y.total_cmp(&b.at.y));
        found
    };
    [Phrase::Deny, Phrase::Inherit, Phrase::Allow]
        .into_iter()
        .map(|label| {
            let cell = cells(label).into_iter().nth(at).expect("a cell of the row");
            (word(label), cell.element.accessible_checked().unwrap_or(false))
        })
        .collect()
}

#[test]
fn each_words_cells_are_grouped_under_its_name_for_a_screen_reader() {
    let drawn = permissions();
    let group = control(&drawn, AccessibleRole::Groupbox, &word(Phrase::GrantChannelRead));
    let cells: Vec<String> = group
        .element
        .query_descendants()
        .match_accessible_role(RADIO)
        .find_all()
        .iter()
        .filter_map(|cell| cell.accessible_label().map(String::from))
        .collect();
    assert_eq!(cells, [word(Phrase::Deny), word(Phrase::Inherit), word(Phrase::Allow)]);
}

#[test]
fn a_words_tri_state_row_has_the_stored_choice_on() {
    let drawn = permissions();
    assert_eq!(
        row_cells(&drawn, 1),
        [(word(Phrase::Deny), true), (word(Phrase::Inherit), false), (word(Phrase::Allow), false)],
        "@everyone's View channel is denied"
    );
    assert_eq!(
        row_cells(&drawn, 0),
        [(word(Phrase::Deny), false), (word(Phrase::Inherit), false), (word(Phrase::Allow), false)],
        "the set-all row has none on while the words differ"
    );
}

#[test]
fn a_channel_with_no_invites_says_so_and_offers_create_invite() {
    let (mut window, id) = owner();
    let key = ListKey::Channel(harness::channel_id(PLANS));
    tell(&mut window, id, PlaceMessage::Page(PageMessage::OpenChannelSettings(key)));
    tell(&mut window, id, PlaceMessage::Page(PageMessage::ChannelPage(ChannelPage::Invites)));
    tell(&mut window, id, PlaceMessage::Page(PageMessage::Invites(Ok(Vec::new()))));
    let drawn = tall(window);
    let found = texts(&drawn);
    for said in [word(Phrase::NoInviteLinks), WORDS.text(Text::ChannelNoInvites).to_string()] {
        assert!(found.contains(&said), "{said:?}: {found:?}");
    }
    assert!(shows(&drawn, BUTTON, &word(Phrase::CreateInvite)), "{:#?}", crate::common::labels(&drawn));
}

#[test]
fn a_channel_with_no_webhooks_says_so_under_its_heading_and_create_webhook_makes_one() {
    let (mut window, id) = owner();
    let key = ListKey::Channel(harness::channel_id(PLANS));
    tell(&mut window, id, PlaceMessage::Page(PageMessage::OpenChannelSettings(key)));
    tell(&mut window, id, PlaceMessage::Page(PageMessage::ChannelPage(ChannelPage::Webhooks)));
    tell(&mut window, id, PlaceMessage::Page(PageMessage::WebhooksListed(Ok(Vec::new()))));
    let drawn = tall(window);
    let found = texts(&drawn);
    for said in [
        word(Phrase::NoWebhooks),
        WORDS.text(Text::ChannelWebhooksNote).to_string(),
        WORDS.text(Text::ChannelNoWebhooks).to_string(),
    ] {
        assert!(found.contains(&said), "{said:?}: {found:?}");
    }
    let create = word(Phrase::CreateWebhook);
    let both = all(&drawn, BUTTON, &create);
    assert_eq!(both.len(), 2, "under the heading and in the empty list");
    for each in both {
        crate::common::click(&drawn, each.centre);
        let sent = crate::common::said(&drawn);
        assert!(
            matches!(
                &sent[..],
                [WindowMessage::At(_, PlaceMessage::Page(PageMessage::Webhooks(screens::webhooks::Message::Make)))]
            ),
            "{sent:?}"
        );
    }
}
