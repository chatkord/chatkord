//! Home: the conversations of every server this device holds, merged, and the one open in Home's own seat. A server's
//! content and call stay as they were beneath it.

use super::*;
use crate::place::{ConversationRow, Rows, ops};
use choices::Inline;
use std::cmp::Reverse;

/// One conversation in Home's list, with the server it is at.
#[derive(Clone, Debug, PartialEq)]
pub struct HomeRow<'a> {
    /// The server it is at.
    pub place: PlaceId,
    /// That server's name.
    pub server: &'a str,
    /// The conversation as a list's row shows it.
    pub row: ConversationRow<'a>,
}

/// Home's list as the pane draws it.
#[derive(Clone, Debug, PartialEq)]
pub struct HomeView<'a> {
    /// Every signed-in server's conversations: the ones with something unread first, then the newest, a server's own
    /// order breaking a tie.
    pub rows: Vec<HomeRow<'a>>,
    /// Some server's conversations are still being read.
    pub loading: bool,
    /// The servers whose conversations could not be read, each with why: Try again asks for them once more.
    pub failed: Vec<(PlaceId, terms::LinkError)>,
    /// The conversation shown beside the list, if one is.
    pub open: Option<(PlaceId, ConversationId)>,
}

/// What an entry of Home's menu does.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HomePick {
    /// Mark every conversation read, at its newest message.
    MarkAllRead,
    /// Show the unread conversations under Home's tile, or put them away.
    InlineList,
    /// Count the unread conversations on Home's tile while they are put away, or do not.
    CountWhenCollapsed,
    /// Mark every server read, each asked on its own.
    MarkServersRead,
}

/// An entry of Home's menu, as it is drawn.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct HomeEntry {
    /// What choosing it does.
    pub pick: HomePick,
    /// Its words.
    pub said: Phrase,
    /// It cannot be chosen now.
    pub disabled: bool,
    /// Whether it is checked, for an entry that is a switch.
    pub checked: Option<bool>,
}

/// What the servers' conversations make together.
pub(super) struct Merged<'a> {
    pub(super) rows: Vec<HomeRow<'a>>,
    pub(super) loading: bool,
    pub(super) failed: Vec<(PlaceId, terms::LinkError)>,
}

impl Window {
    /// Whether Home is what the pane and the content show.
    pub fn home_shown(&self) -> bool {
        self.desk.showing == Some(Showing::Home)
    }

    /// Every signed-in server's conversations merged: the ones with something unread first, then the newest, a server's
    /// own order breaking a tie.
    pub(super) fn merged_conversations(&self) -> Merged<'_> {
        let mut rows = Vec::new();
        let mut failed = Vec::new();
        let mut loading = false;
        for (order, place) in self.places.iter().enumerate() {
            if !place.signed_in() || !place.served().on(proto::rules::Switch::Conversations) {
                continue;
            }
            match place.conversation_rows() {
                Rows::Ready(listed) => {
                    let server = place.server().shown();
                    rows.extend(listed.into_iter().map(|row| (order, HomeRow { place: place.id(), server, row })));
                }
                Rows::Loading => loading = true,
                Rows::Failed(why) => failed.push((place.id(), why)),
            }
        }
        rows.sort_by_key(|(order, home)| {
            (home.row.standing.unread == 0, Reverse(home.row.preview.map_or(i64::MIN, |line| line.at)), *order)
        });
        Merged { rows: rows.into_iter().map(|(_, row)| row).collect(), loading, failed }
    }

    /// Home's list and its open conversation while Home is shown.
    pub fn home(&self) -> Option<HomeView<'_>> {
        if !self.home_shown() {
            return None;
        }
        let Merged { rows, loading, failed } = self.merged_conversations();
        Some(HomeView { rows, loading, failed, open: self.desk.home.open.clone() })
    }

    /// How many conversations hold something unread, across every server: Home's badge.
    pub fn unread_conversations(&self) -> u32 {
        self.places.iter().map(Place::unread_conversations).fold(0, u32::saturating_add)
    }

    /// Home's tile pressed: the last conversation opens again; with none, or at the mobile shape, the list alone shows.
    /// The pages over the server shown close, as a server's picture closes them.
    pub(super) fn on_home(&mut self, at: Moment) -> Vec<Ask> {
        self.hardware.device = None;
        let mut todo = self.close_shown_pages();
        let mobile = self.layout.shape == crate::viewport::Shape::Mobile;
        todo.extend(self.show_home_list());
        if let (Some((place, conversation)), false) = (self.desk.home.last.clone(), mobile) {
            todo.extend(self.at(place, place::Message::Talk(place::TalkMessage::OpenConversation(conversation)), at));
        }
        todo
    }

    /// The pages open over the server shown closed, each as it asks.
    pub(super) fn close_shown_pages(&mut self) -> Vec<Ask> {
        let Some(shown) = self.open_id() else { return Vec::new() };
        match self.places.iter_mut().find(|place| place.id() == shown) {
            Some(place) => place.close_pages().into_iter().map(|asked| Ask::At(shown, asked)).collect(),
            None => Vec::new(),
        }
    }

    /// A row of Home's list pressed: its conversation opens beside the list.
    pub(super) fn on_home_open(&mut self, place: PlaceId, conversation: ConversationId, at: Moment) -> Vec<Ask> {
        self.desk.menu = None;
        self.hardware.device = None;
        self.at(place, place::Message::Talk(place::TalkMessage::OpenConversation(conversation)), at)
    }

    /// Home shown with its list alone: every conversation's seat is left, their drafts and scroll kept.
    fn show_home_list(&mut self) -> Vec<Ask> {
        self.desk.showing = Some(Showing::Home);
        self.desk.home.open = None;
        self.layout.mobile = MobilePage::Content;
        for place in &mut self.places {
            place.leave_home();
        }
        self.remember_home()
    }

    /// Home shown with the conversation `conversation` of `place` open in its seat, which stays the last one; every other
    /// server's seat is left, and the account speaks for this server.
    pub(super) fn show_home(&mut self, place: PlaceId, conversation: ConversationId) -> Vec<Ask> {
        self.desk.menu = None;
        self.desk.toast = None;
        self.hardware.device = None;
        self.layout.drawer = Drawer::Shut;
        self.layout.mobile = MobilePage::Content;
        self.desk.showing = Some(Showing::Home);
        self.desk.account = Some(place);
        self.desk.home.open = Some((place, conversation));
        self.desk.home.last = self.desk.home.open.clone();
        for other in self.places.iter_mut().filter(|other| other.id() != place) {
            other.leave_home();
        }
        self.remember_home()
    }

    /// What Home shows, to keep for the next run.
    pub(super) fn remember_home(&self) -> Vec<Ask> {
        let conversation =
            self.desk.home.open.as_ref().and_then(|(place, conversation)| {
                Some((self.place(*place)?.server().url.clone(), conversation.clone()))
            });
        vec![Ask::RememberOpen(LastOpen::Home(conversation))]
    }

    /// A launch at Home seats its conversation once its server lists conversations, and gives it up where the list
    /// holds none such.
    pub(super) fn settle_home(&mut self, at: Moment) -> Vec<Ask> {
        let Some((id, conversation)) = self.desk.home.open.clone() else { return Vec::new() };
        let Some(place) = self.place(id) else {
            self.desk.home.open = None;
            return Vec::new();
        };
        if place.home_discussion().is_some() {
            return Vec::new();
        }
        match place.conversation_rows() {
            Rows::Ready(_) if place.conversation(&conversation).is_some() => {
                self.at(id, place::Message::Talk(place::TalkMessage::OpenConversation(conversation)), at)
            }
            Rows::Ready(_) => {
                self.desk.home.open = None;
                self.desk.home.last = self.desk.home.last.take().filter(|(_, last)| *last != conversation);
                self.remember_home()
            }
            Rows::Loading | Rows::Failed(_) => Vec::new(),
        }
    }

    /// "Try again" on Home's failed list: each server whose conversations failed is asked for them again.
    pub(super) fn on_home_try_again(&mut self, at: Moment) -> Vec<Ask> {
        let failed: Vec<PlaceId> = self.merged_conversations().failed.into_iter().map(|(id, _)| id).collect();
        failed
            .into_iter()
            .flat_map(|id| self.at(id, place::Message::Talk(place::TalkMessage::ListConversationsAgain), at))
            .collect()
    }

    /// Home's menu asked for, from its tile: it opens, or closes while it is open.
    pub(super) fn on_home_menu(&mut self) -> Vec<Ask> {
        self.desk.menu = match self.desk.menu {
            Some(menu::Opened::Home) => None,
            _ => Some(menu::Opened::Home),
        };
        Vec::new()
    }

    /// Home's menu while it is open.
    pub fn home_menu(&self) -> Option<Vec<HomeEntry>> {
        let Some(menu::Opened::Home) = self.desk.menu.as_ref() else { return None };
        let rail = self.voice.look.home;
        let inline = match rail.inline {
            Inline::Shown => Phrase::CollapseInlineDms,
            Inline::Collapsed => Phrase::ShowInlineDms,
        };
        Some(vec![
            HomeEntry {
                pick: HomePick::MarkAllRead,
                said: Phrase::MarkAllDmsRead,
                disabled: self.unread_conversations() == 0,
                checked: None,
            },
            HomeEntry { pick: HomePick::InlineList, said: inline, disabled: false, checked: None },
            HomeEntry {
                pick: HomePick::CountWhenCollapsed,
                said: Phrase::ShowDmCountCollapsed,
                disabled: false,
                checked: Some(rail.count_collapsed),
            },
            HomeEntry {
                pick: HomePick::MarkServersRead,
                said: Phrase::MarkAllServersRead,
                disabled: servers_read::readable(&self.places).is_empty(),
                checked: None,
            },
        ])
    }

    /// An entry of Home's menu: the menu closes, and a choice is kept on this device.
    pub(super) fn on_home_pick(&mut self, pick: HomePick) -> Vec<Ask> {
        if self.home_menu().is_none_or(|entries| entries.iter().any(|entry| entry.pick == pick && entry.disabled)) {
            return Vec::new();
        }
        self.desk.menu = None;
        match pick {
            HomePick::MarkAllRead => self.mark_all_conversations_read(),
            HomePick::MarkServersRead => self.mark_servers_read(servers_read::readable(&self.places)),
            HomePick::InlineList => {
                self.voice.look.home.inline = self.voice.look.home.inline.toggled();
                self.tell_places();
                vec![Ask::Keep(Keep::Look(self.voice.look))]
            }
            HomePick::CountWhenCollapsed => {
                self.voice.look.home.count_collapsed = !self.voice.look.home.count_collapsed;
                self.tell_places();
                vec![Ask::Keep(Keep::Look(self.voice.look))]
            }
        }
    }

    /// Every conversation with something unread marked read at its newest message, at its own server.
    fn mark_all_conversations_read(&self) -> Vec<Ask> {
        let mut todo = Vec::new();
        for place in &self.places {
            if let Rows::Ready(rows) = place.conversation_rows() {
                todo.extend(rows.iter().filter(|row| row.standing.unread > 0).map(|row| {
                    Ask::At(place.id(), ops::mark_read(&row.conversation.timeline, row.conversation.revision))
                }));
            }
        }
        todo
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::harness::{
        Clock, conversation_told, conversation_wire, every_switch_on, flow, id, said, tell, token, two_signed_in,
    };

    /// The server `at` told these conversations: each as `(id, other member, unread, sent)`.
    fn told_conversations(window: &mut Window, clock: &Clock, at: PlaceId, rows: &[(&str, &str, u32, i64)]) {
        every_switch_on(window, clock, at);
        for (id, with, unread, sent) in rows {
            let mut told = conversation_wire(id, Some(with), true);
            told.standing = Some(proto::chatkord_v1::TimelineStanding {
                timeline_id: told.timeline_id.clone(),
                read: 1,
                unread: *unread,
                mentions: *unread,
                followed: false,
            });
            told.last = Some(proto::chatkord_v1::Preview {
                user_id: Some((*with).into()),
                text: "hi".into(),
                created_at: *sent,
            });
            conversation_told(window, clock, at, told);
        }
    }

    fn at_home(window: &mut Window, clock: &Clock) {
        window.update(Message::Home, clock.at());
    }

    #[test]
    fn try_again_on_homes_failed_list_asks_each_failed_server_again() {
        let clock = Clock(Instant::now());
        let mut window = two_signed_in(&clock);
        let (owls, books) = (id(&window, 0), id(&window, 1));
        told_conversations(&mut window, &clock, owls, &[("c-bo", "bo", 0, 50)]);
        every_switch_on(&mut window, &clock, books);
        tell(
            &mut window,
            &clock,
            books,
            place::Message::Talk(place::TalkMessage::Conversations(Err(terms::LinkError::Connect))),
        );
        at_home(&mut window, &clock);
        assert_eq!(window.home().map(|home| home.failed.len()), Some(1));
        let todo = window.update(Message::HomeTryAgain, clock.at());
        assert!(
            matches!(&todo[..], [Ask::At(at, ask)]
                if *at == books && crate::harness::sends(ask, proto::chatkord_v1::ListConversations {})),
            "{todo:?}"
        );
        assert_eq!(window.home().map(|home| home.failed.len()), Some(0));
        assert!(window.update(Message::HomeTryAgain, clock.at()).is_empty(), "nothing failed, nothing asked");
    }

    #[test]
    fn home_merges_every_servers_conversations_unread_first_then_newest_naming_each_server() {
        let clock = Clock(Instant::now());
        let mut window = two_signed_in(&clock);
        let (owls, books) = (id(&window, 0), id(&window, 1));
        told_conversations(&mut window, &clock, owls, &[("c-bo", "bo", 0, 50), ("c-cy", "cy", 2, 10)]);
        told_conversations(&mut window, &clock, books, &[("c-di", "di", 0, 90), ("c-ed", "ed", 1, 5)]);
        assert!(window.home().is_none(), "Home is not shown yet");
        at_home(&mut window, &clock);
        let home = window.home().expect("Home is shown");
        let named: Vec<(&str, &str)> =
            home.rows.iter().map(|row| (row.row.conversation.id.as_str(), row.server)).collect();
        assert_eq!(
            named,
            [("c-cy", "Night Owls"), ("c-ed", "Book club"), ("c-di", "Book club"), ("c-bo", "Night Owls")],
            "unread first, each group newest first, each with its server"
        );
    }

    #[test]
    fn a_conversation_opened_from_home_leaves_its_servers_channel_open() {
        let clock = Clock(Instant::now());
        let mut window = two_signed_in(&clock);
        let owls = id(&window, 0);
        told_conversations(&mut window, &clock, owls, &[("c-bo", "bo", 0, 50)]);
        let channel = window.places()[0].discussion().map(|open| open.owner.clone());
        assert!(channel.is_some(), "a channel is open");
        at_home(&mut window, &clock);
        let conversation = terms::ConversationId::parse("c-bo").unwrap();
        window.update(Message::HomeOpen(owls, conversation.clone()), clock.at());
        assert_eq!(window.places()[0].discussion().map(|open| open.owner.clone()), channel, "the channel stays");
        assert_eq!(window.home().and_then(|home| home.open), Some((owls, conversation)));
        assert!(window.open().is_none(), "Home shows no server");
        assert_eq!(window.account().map(Place::id), Some(owls), "the account speaks for the conversation's server");
    }

    #[test]
    fn homes_click_opens_the_last_conversation() {
        let clock = Clock(Instant::now());
        let mut window = two_signed_in(&clock);
        let (owls, books) = (id(&window, 0), id(&window, 1));
        told_conversations(&mut window, &clock, owls, &[("c-bo", "bo", 0, 50)]);
        at_home(&mut window, &clock);
        assert_eq!(window.home().and_then(|home| home.open), None, "no conversation was open");
        let conversation = terms::ConversationId::parse("c-bo").unwrap();
        window.update(Message::HomeOpen(owls, conversation.clone()), clock.at());
        window.update(Message::Rail(books), clock.at());
        assert!(window.home().is_none(), "a server is shown");
        assert_eq!(window.places()[0].home_discussion().map(|_| ()), None, "its seat was left");
        at_home(&mut window, &clock);
        assert_eq!(window.home().and_then(|home| home.open), Some((owls, conversation)));
        assert!(window.places()[0].home_discussion().is_some(), "and seated again");
    }

    #[test]
    fn the_message_button_opens_the_conversation_in_home() {
        let clock = Clock(Instant::now());
        let mut window = two_signed_in(&clock);
        let owls = id(&window, 0);
        told_conversations(&mut window, &clock, owls, &[("c-bo", "bo", 0, 50)]);
        let todo = window.update(
            Message::At(
                owls,
                place::Message::Talk(place::TalkMessage::OpenConversation(
                    terms::ConversationId::parse("c-bo").unwrap(),
                )),
            ),
            clock.at(),
        );
        assert!(window.home_shown(), "told, the window shows Home: {todo:?}");
        assert!(todo.iter().any(|ask| matches!(ask, Ask::RememberOpen(LastOpen::Home(Some(_))))), "{todo:?}");
    }

    #[test]
    fn a_conversation_shown_at_home_is_marked_read_and_its_servers_channel_is_not() {
        let marks = |todo: &[Ask]| -> Vec<(String, u64)> {
            todo.iter()
                .filter_map(|ask| match ask {
                    Ask::At(_, asked) => match asked.op() {
                        Some(crate::harness::Body::MarkRead(mark)) => Some((mark.timeline_id.clone(), mark.revision)),
                        _ => None,
                    },
                    _ => None,
                })
                .collect()
        };
        let clock = Clock(Instant::now());
        let (mut window, owls) = crate::harness::chatting(&clock);
        told_conversations(&mut window, &clock, owls, &[("c-bo", "bo", 1, 50)]);
        window.update(Message::HomeOpen(owls, terms::ConversationId::parse("c-bo").unwrap()), clock.at());
        let timeline = terms::TimelineId::parse("t-c-bo").unwrap();
        let page =
            crate::chat::Page { messages: vec![said(1, 3, "bo", "hi")], older: false, newer: false, revision: 3 };
        let read = place::DiscussionMessage::Page { timeline, end: None, page: Ok(page) };
        tell(&mut window, &clock, owls, place::Message::Discussion(read));
        let todo = window.update(Message::Focused, clock.at());
        assert_eq!(marks(&todo), [("t-c-bo".to_owned(), 3)], "the conversation, and not #general's unread: {todo:?}");
        assert_eq!(window.seen_by(owls), crate::discussion::Seen::Home);
    }

    #[test]
    fn mark_all_dms_read_marks_each_at_its_newest() {
        let clock = Clock(Instant::now());
        let mut window = two_signed_in(&clock);
        let (owls, books) = (id(&window, 0), id(&window, 1));
        told_conversations(&mut window, &clock, owls, &[("c-bo", "bo", 2, 50), ("c-cy", "cy", 0, 40)]);
        told_conversations(&mut window, &clock, books, &[("c-di", "di", 1, 90)]);
        at_home(&mut window, &clock);
        window.update(Message::HomeMenu, clock.at());
        assert!(window.home_menu().is_some_and(|entries| !entries[0].disabled));
        let todo = window.update(Message::HomePick(HomePick::MarkAllRead), clock.at());
        let marked: Vec<PlaceId> = todo
            .iter()
            .filter_map(|ask| match ask {
                Ask::At(at, asked) if matches!(asked.op(), Some(crate::harness::Body::MarkRead(_))) => Some(*at),
                _ => None,
            })
            .collect();
        assert_eq!(marked, [owls, books], "one at each server that holds an unread conversation");
    }

    #[test]
    fn mark_all_servers_read_is_off_while_none_is_unread_then_asks_each_unread_server_on_its_own() {
        use crate::harness::{Op, channel_id, channels_holding, is, offering};
        use proto::chatkord_v1::Feature;
        let clock = Clock(Instant::now());
        let mut window = two_signed_in(&clock);
        let (owls, books) = (id(&window, 0), id(&window, 1));
        for at in [owls, books] {
            offering(&mut window, &clock, at, &[Feature::ChannelListView]);
        }
        let entry = |window: &Window| {
            let entries = window.home_menu().expect("Home's menu");
            entries.into_iter().find(|entry| entry.pick == HomePick::MarkServersRead).expect("the entry")
        };
        window.update(Message::HomeMenu, clock.at());
        assert!(entry(&window).disabled, "off while no server has anything unread");
        window.update(Message::CloseMenu, clock.at());
        let mut listed = channels_holding(Default::default());
        listed.standings.get_mut(&channel_id("general")).expect("general").unread = 1;
        tell(&mut window, &clock, books, place::Message::Lobby(place::LobbyMessage::Channels(Ok(Box::new(listed)))));
        window.update(Message::HomeMenu, clock.at());
        assert!(!entry(&window).disabled);
        let todo = window.update(Message::HomePick(HomePick::MarkServersRead), clock.at());
        assert!(
            matches!(&todo[..], [Ask::At(at, ask)] if *at == books && is(ask, Op::MarkServerRead)),
            "only the server with something unread: {todo:?}"
        );
        assert!(window.home_menu().is_none(), "the menu closes");
    }

    #[test]
    fn a_servers_tile_no_longer_counts_its_conversations_and_the_launcher_still_does() {
        let clock = Clock(Instant::now());
        let mut window = two_signed_in(&clock);
        let owls = id(&window, 0);
        told_conversations(&mut window, &clock, owls, &[("c-bo", "bo", 3, 50)]);
        window.update(Message::Tick, clock.at());
        assert_eq!(window.place_badge(owls).shown, BadgeShown::Nothing, "the tile counts channels only");
        assert!(window.badge().shown != BadgeShown::Nothing, "the launcher's number counts both");
        assert_eq!(window.unread_conversations(), 1, "Home counts conversations");
    }

    #[test]
    fn a_launch_at_home_opens_the_remembered_conversation_once_it_is_listed() {
        let clock = Clock(Instant::now());
        let rows = vec![
            Opening::Account(crate::harness::owls(), crate::harness::ADA.into()),
            Opening::Account(crate::harness::books(), crate::harness::ADA.into()),
        ];
        let conversation = terms::ConversationId::parse("c-bo").unwrap();
        let last = LastOpen::Home(Some((crate::harness::owls().url, conversation.clone())));
        let (mut window, _) = Window::launch(rows, Some(&last), clock.0);
        let owls = id(&window, 0);
        assert!(window.home_shown(), "launched at Home");
        assert_eq!(window.home().and_then(|home| home.open), Some((owls, conversation.clone())));
        tell(&mut window, &clock, owls, flow(token()));
        tell(&mut window, &clock, owls, flow(crate::harness::accepted(proto::rules::Grants::default())));
        assert!(window.places()[0].home_discussion().is_none(), "not listed yet");
        told_conversations(&mut window, &clock, owls, &[("c-bo", "bo", 0, 50)]);
        assert!(window.places()[0].home_discussion().is_some(), "seated once listed");
    }
}
