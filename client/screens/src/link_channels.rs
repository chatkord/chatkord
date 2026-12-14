//! Link channels: a row that opens a web address in place of holding messages. Where the server offers them, a
//! channel of that kind is listed, made and edited; it is never open, unread or in a call, and an older server's
//! list, or a kind this client does not know, is read without it.

#[cfg(test)]
mod tests {
    use crate::channels::{Making, MakingMessage};
    use crate::harness::{self, Clock, DOCS, DOCS_URL, channel_id, holding, tell, with_link};
    use crate::place::{self, ListKey, LobbyMessage, Marked, PaneRow, PlaceId};
    use crate::window::{Asking, Dialog, DialogMessage, ListPick, Window};
    use crate::{Ask, WindowMessage};
    use proto::chatkord_v1::{ChannelKind, ChannelSummary, ChannelsSummary, Feature};
    use proto::rules::{Grant, Grants, Kind};
    use std::time::Instant;

    fn summary(channels: Vec<ChannelSummary>) -> ChannelsSummary {
        ChannelsSummary { channels, version: 1, ..Default::default() }
    }

    fn channel(id: &str, kind: i32, url: Option<&str>) -> ChannelSummary {
        ChannelSummary {
            channel_id: id.into(),
            name: id.into(),
            kind,
            timeline_id: format!("t-{id}"),
            url: url.map(str::to_owned),
            ..Default::default()
        }
    }

    fn listed_window(clock: &Clock, grants: Grants) -> (Window, PlaceId) {
        let (mut window, owls) = holding(clock, grants);
        let list = with_link(harness::channels_holding(grants));
        tell(&mut window, clock, owls, place::Message::Lobby(LobbyMessage::Channels(Ok(Box::new(list)))));
        (window, owls)
    }

    fn offering_links(window: &mut Window, clock: &Clock, owls: PlaceId) {
        harness::offering(window, clock, owls, &[Feature::LinkChannels]);
    }

    fn heard(kind: proto::chatkord_v1::event::Kind) -> place::Message {
        place::Message::heard(&proto::chatkord_v1::Event { cursor: Vec::new(), kind: Some(kind) }).expect("read")
    }

    fn manager() -> Grants {
        [Grant::ManageChannel].into_iter().collect()
    }

    fn making(window: &Window) -> &Making {
        match window.dialog().map(Dialog::asking) {
            Some(Asking::MakeChannel(making)) => making,
            other => panic!("not making a channel: {other:?}"),
        }
    }

    #[test]
    fn a_channel_of_a_kind_this_client_does_not_know_is_passed_over() {
        let list = place::listed(&summary(vec![
            channel("general", ChannelKind::Text.into(), None),
            channel("future", 99, Some("https://example.invalid/a")),
            channel("docs", ChannelKind::WebLink.into(), Some(DOCS_URL)),
        ]));
        assert!(list.find(&channel_id("future")).is_none(), "an unknown kind number is left out");
        assert_eq!(list.links.len(), 1);
        assert_eq!(list.links[0].url.as_str(), DOCS_URL);
        assert_eq!(list.text.len(), 1, "the rest of the list is read");
    }

    #[test]
    fn a_link_channel_with_no_address_or_one_it_may_not_open_is_passed_over() {
        let list = place::listed(&summary(vec![
            channel("none", ChannelKind::WebLink.into(), None),
            channel("script", ChannelKind::WebLink.into(), Some("javascript:alert(1)")),
            channel("blank", ChannelKind::WebLink.into(), Some("  ")),
        ]));
        assert!(list.links.is_empty());
    }

    #[test]
    fn a_link_channel_is_a_row_that_is_never_unread_open_or_selected() {
        let clock = Clock(Instant::now());
        let (mut window, owls) = listed_window(&clock, [Grant::ChannelRead].into_iter().collect());
        let place = window.open().expect("the server");
        let rows = place.pane_rows(window.wall());
        assert!(rows.iter().any(|row| matches!(row, PaneRow::Link(link, _) if link.id == channel_id(DOCS))));
        let at = rows.iter().position(|row| matches!(row, PaneRow::Link(..))).expect("its row");
        let stands = place.pane_stands(window.wall());
        let lead = stands.len() - rows.len();
        assert!(stands[lead + at].asks.is_none(), "it asks nothing of a reader: no unread, mention or mute");
        let before = window.open().and_then(|place| place.marked());
        let todo = tell(
            &mut window,
            &clock,
            owls,
            place::Message::Discussion(place::DiscussionMessage::Open(channel_id(DOCS))),
        );
        assert!(todo.is_empty(), "no history is read for it: {todo:?}");
        let place = window.open().expect("the server");
        assert_eq!(place.marked(), before);
        assert_ne!(place.marked(), Some(Marked::Channel(channel_id(DOCS))), "never the selected channel");
        assert!(place.discussion().is_none_or(|open| open.owner.channel() != Some(&channel_id(DOCS))));
        assert!(!place.opens_channel(&channel_id(DOCS)), "a mention of it opens nothing");
    }

    #[test]
    fn pressing_a_link_channel_asks_before_leaving_and_opens_its_address_once_confirmed() {
        let clock = Clock(Instant::now());
        let (mut window, owls) = listed_window(&clock, [Grant::ChannelRead].into_iter().collect());
        let todo = window.update(WindowMessage::OpenLinkChannel(owls, channel_id(DOCS)), clock.at());
        assert!(todo.is_empty(), "nothing opens before the answer: {todo:?}");
        assert!(
            matches!(window.dialog().map(Dialog::asking), Some(Asking::Link(opening)) if opening.address() == DOCS_URL)
        );
        let todo = window.update(WindowMessage::Dialog(DialogMessage::Confirm), clock.at());
        assert!(
            todo.iter().any(|ask| matches!(ask, Ask::At(_, place::Ask::OpenLink(link)) if link == DOCS_URL)),
            "the address opens in the browser through the one effect: {todo:?}"
        );
        let none = window.update(WindowMessage::OpenLinkChannel(owls, channel_id("general")), clock.at());
        assert!(none.is_empty(), "a channel that is not a link channel opens nothing");
    }

    #[test]
    fn a_link_channels_menu_opens_and_copies_its_address_and_has_no_mute() {
        let clock = Clock(Instant::now());
        let (mut window, owls) = listed_window(&clock, [Grant::ChannelRead].into_iter().collect());
        let key = ListKey::Channel(channel_id(DOCS));
        window.update(WindowMessage::ListMenu(owls, key.clone()), clock.at());
        let menu = window.list_menu().expect("its menu");
        let picks: Vec<ListPick> = menu.items.iter().map(|item| item.pick).collect();
        assert!(picks.contains(&ListPick::OpenAddress) && picks.contains(&ListPick::CopyAddress));
        assert!(!picks.contains(&ListPick::Open(crate::window::ListSub::Mute)), "it has no mute");
        assert!(picks.contains(&ListPick::Open(crate::window::ListSub::Notify)), "its notification settings stay");
        window.update(WindowMessage::ListPick(owls, key.clone(), ListPick::CopyAddress), clock.at());
        assert_eq!(window.copying(), Some(DOCS_URL));
        window.update(WindowMessage::Copied(Ok(())), clock.at());
        assert_eq!(window.toast().map(|toast| toast.said().in_english()).as_deref(), Some("Link copied to clipboard"));
        window.update(WindowMessage::ListMenu(owls, ListKey::Channel(channel_id("general"))), clock.at());
        let text = window.list_menu().expect("a text channel's menu");
        assert!(text.items.iter().all(|item| !matches!(item.pick, ListPick::OpenAddress | ListPick::CopyAddress)));
        window.update(WindowMessage::ListMenu(owls, key.clone()), clock.at());
        window.update(WindowMessage::ListPick(owls, key, ListPick::OpenAddress), clock.at());
        assert!(matches!(window.dialog().map(Dialog::asking), Some(Asking::Link(_))), "Open link asks as a press does");
    }

    #[test]
    fn the_create_dialog_offers_a_link_only_where_the_server_offers_link_channels() {
        let clock = Clock(Instant::now());
        let (mut window, owls) = listed_window(&clock, manager());
        window.update(WindowMessage::CreateChannelIn(owls, terms::CategoryId::parse("chat").unwrap()), clock.at());
        assert_eq!(making(&window).kinds(), [Kind::Text, Kind::Voice], "an older server offers no link");
        window.update(WindowMessage::Dialog(DialogMessage::Making(MakingMessage::Kind(Kind::Link))), clock.at());
        assert_eq!(making(&window).kind(), Kind::Text, "a link is not taken where it is not offered");
        window.update(WindowMessage::Dialog(DialogMessage::Cancel), clock.at());
        offering_links(&mut window, &clock, owls);
        window.update(WindowMessage::CreateChannelIn(owls, terms::CategoryId::parse("chat").unwrap()), clock.at());
        assert_eq!(making(&window).kinds(), [Kind::Text, Kind::Voice, Kind::Link]);
    }

    #[test]
    fn a_link_channel_is_made_with_its_kind_and_trimmed_address_and_no_access() {
        let clock = Clock(Instant::now());
        let (mut window, owls) =
            listed_window(&clock, [Grant::ManageChannel, Grant::ManageRoles].into_iter().collect());
        offering_links(&mut window, &clock, owls);
        window.update(WindowMessage::CreateChannelIn(owls, terms::CategoryId::parse("chat").unwrap()), clock.at());
        let say = |window: &mut Window, message| window.update(WindowMessage::Dialog(message), clock.at());
        say(&mut window, DialogMessage::Making(MakingMessage::Kind(Kind::Link)));
        say(&mut window, DialogMessage::Named("Docs".into()));
        assert!(!making(&window).ready(), "a link channel needs its address");
        assert!(!making(&window).offers_access(), "no Private switch for a link channel");
        say(&mut window, DialogMessage::Making(MakingMessage::Url("not a web address".into())));
        assert!(!making(&window).ready());
        assert!(making(&window).url_problem().is_some(), "said under the field");
        say(&mut window, DialogMessage::Making(MakingMessage::Url("  https://example.invalid/docs  ".into())));
        assert!(making(&window).ready() && making(&window).url_problem().is_none());
        let todo = say(&mut window, DialogMessage::Confirm);
        let made = todo
            .iter()
            .find_map(|ask| match ask {
                Ask::At(_, ask) => match ask.op() {
                    Some(harness::Body::ChannelCreate(made)) => Some(made.clone()),
                    _ => None,
                },
                _ => None,
            })
            .expect("one ChannelCreate");
        assert_eq!(made.kind, i32::from(ChannelKind::WebLink));
        assert_eq!(made.url.as_deref(), Some(DOCS_URL));
        assert!(made.access.is_none() && made.role_id.is_none());
    }

    #[test]
    fn a_text_channel_is_made_without_an_address() {
        let clock = Clock(Instant::now());
        let (mut window, owls) = listed_window(&clock, manager());
        offering_links(&mut window, &clock, owls);
        window.update(WindowMessage::CreateChannelIn(owls, terms::CategoryId::parse("chat").unwrap()), clock.at());
        window.update(WindowMessage::Dialog(DialogMessage::Making(MakingMessage::Url(DOCS_URL.into()))), clock.at());
        window.update(WindowMessage::Dialog(DialogMessage::Named("talk".into())), clock.at());
        let todo = window.update(WindowMessage::Dialog(DialogMessage::Confirm), clock.at());
        let url = todo.iter().find_map(|ask| match ask {
            Ask::At(_, ask) => match ask.op() {
                Some(harness::Body::ChannelCreate(made)) => Some(made.url.clone()),
                _ => None,
            },
            _ => None,
        });
        assert_eq!(url, Some(None), "an address typed and then a text channel chosen is not sent");
    }

    #[test]
    fn a_link_channel_told_added_and_changed_is_listed_and_its_address_follows() {
        let clock = Clock(Instant::now());
        let (mut window, owls) = listed_window(&clock, [Grant::ChannelRead].into_iter().collect());
        let added = proto::chatkord_v1::ChannelAdded {
            channel: Some(channel("wiki", ChannelKind::WebLink.into(), Some("https://example.invalid/wiki"))),
            version: 5,
        };
        tell(&mut window, &clock, owls, heard(proto::chatkord_v1::event::Kind::ChannelAdded(added)));
        let changed = proto::chatkord_v1::ChannelChanged {
            channel_id: "wiki".into(),
            name: "wiki".into(),
            url: Some("https://example.invalid/new".into()),
            version: 6,
            ..Default::default()
        };
        tell(&mut window, &clock, owls, heard(proto::chatkord_v1::event::Kind::ChannelChanged(changed)));
        let place = window.open().expect("the server");
        let held = place.link_channel(&channel_id("wiki")).expect("listed");
        assert_eq!(held.url.as_str(), "https://example.invalid/new");
    }

    #[test]
    fn arriving_lands_on_the_first_text_channel_never_on_a_link_channel() {
        let clock = Clock(Instant::now());
        let mut list = with_link(harness::channels());
        let first = place::Placement { category: list.placed[&channel_id(DOCS)].category.clone(), position: -1 };
        list.placed.insert(channel_id(DOCS), first);
        list.arrange();
        assert!(
            matches!(list.in_order().get(1), Some(place::ListEntry::Link(_))),
            "the link channel leads the list, as a link channel an invite named would"
        );
        let (window, _) = harness::arriving(&clock, list);
        let open = window.open().expect("the server");
        assert_eq!(open.discussion().and_then(|open| open.owner.channel()), Some(&channel_id(harness::GENERAL)));
        let only = harness::in_chat(place::ChannelList::default());
        let mut alone = with_link(only);
        alone.text.clear();
        let (window, _) = harness::arriving(&clock, alone);
        assert!(window.open().expect("the server").discussion().is_none(), "with no text channel nothing opens");
    }

    #[test]
    fn a_link_channels_window_edits_its_address_and_sends_only_what_changed() {
        let clock = Clock(Instant::now());
        let (mut window, owls) = listed_window(&clock, manager());
        let key = ListKey::Channel(channel_id(DOCS));
        tell(&mut window, &clock, owls, place::Message::Page(place::PageMessage::OpenChannelSettings(key)));
        let overview = |window: &Window| window.open().unwrap().channel_window().map(|open| open.overview().clone());
        let shown = overview(&window).expect("its window");
        assert_eq!(shown.kind(), crate::channel_window::overview::OverviewKind::Link);
        assert_eq!(shown.url(), DOCS_URL);
        let typed = |window: &mut Window, text: &str| {
            let message = crate::channel_window::overview::Message::Url(text.into());
            tell(window, &clock, owls, place::Message::Page(place::PageMessage::ChannelOverview(message)));
        };
        let save = |window: &mut Window| window.update(WindowMessage::Unsaved(crate::UnsavedMessage::Save), clock.at());
        let edit = |todo: &[Ask]| {
            todo.iter().find_map(|ask| match ask {
                Ask::At(_, ask) => match ask.op() {
                    Some(harness::Body::EditChannel(edit)) => Some(edit.clone()),
                    _ => None,
                },
                _ => None,
            })
        };
        typed(&mut window, "javascript:alert(1)");
        assert!(edit(&save(&mut window)).is_none(), "an address it may not open is not sent");
        assert!(overview(&window).and_then(|shown| shown.problem()).is_some());
        typed(&mut window, " https://example.invalid/other ");
        let sent = edit(&save(&mut window)).expect("one EditChannel");
        assert_eq!(sent.url.as_deref(), Some("https://example.invalid/other"));
        assert!(sent.name.is_none() && sent.topic.is_none() && sent.limit.is_none());
    }

    #[test]
    fn the_quick_switcher_leaves_a_link_channel_out() {
        let clock = Clock(Instant::now());
        let (mut window, _) = listed_window(&clock, [Grant::ChannelRead].into_iter().collect());
        window.update(WindowMessage::Quick(crate::quick::QuickMessage::Open), clock.at());
        window.update(WindowMessage::Quick(crate::quick::QuickMessage::Type("doc".into())), clock.at());
        let titles: Vec<String> =
            window.quick().map(|view| view.rows().map(|row| row.title.clone()).collect()).unwrap_or_default();
        assert!(titles.iter().all(|title| title != DOCS), "it holds nothing to switch to: {titles:?}");
        window.update(WindowMessage::Quick(crate::quick::QuickMessage::Type("gen".into())), clock.at());
        let found = window.quick().is_some_and(|view| view.rows().any(|row| row.title == harness::GENERAL));
        assert!(found, "the text channel beside it is listed");
    }

    #[test]
    fn a_favourite_link_channel_opens_its_address_and_leaves_the_place_as_it_was() {
        let clock = Clock(Instant::now());
        let (mut window, owls) = listed_window(&clock, [Grant::ChannelRead].into_iter().collect());
        let todo = window
            .update(WindowMessage::FavouritesOpen(owls, crate::FavouriteTarget::Channel(channel_id(DOCS))), clock.at());
        assert!(todo.is_empty());
        assert!(
            matches!(window.dialog().map(Dialog::asking), Some(Asking::Link(opening)) if opening.address() == DOCS_URL)
        );
        assert!(window.merged_favourites().open.is_none(), "nothing is seated beside the list");
    }
}
