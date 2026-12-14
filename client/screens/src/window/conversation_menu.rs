//! A conversation's own menu: a list of items in groups, each present only where
//! its owner exists and the conversation allows it.

use super::menu::Opened;
use super::*;
use crate::With;
use crate::place::{Rows, Target, ops};

/// Where a conversation's menu was opened from, which is where it is drawn.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ConversationFrom {
    /// A right press on the conversation's tile in the rail: beside the tile.
    Rail,
    /// A right press, a long press or the menu key on a row of a list: at the press.
    List,
}

/// A conversation's menu, open.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ConversationMenu {
    /// The server the conversation is at.
    pub place: PlaceId,
    /// The conversation it was opened on.
    pub conversation: ConversationId,
    /// Where it was opened.
    pub from: ConversationFrom,
}

/// What an item of a conversation's menu does.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ConversationPick {
    /// Mark as read: the conversation is read at its newest message.
    MarkRead,
    /// Add to favorites or Remove from favorites: the conversation is starred on its server, or its star taken.
    Star,
    /// View profile: the other person's profile opens.
    ViewProfile,
    /// Add note: the other person's profile opens with its Note field focused.
    AddNote,
}

/// An item of a conversation's menu, as it is drawn.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ConversationItem {
    /// What choosing it does.
    pub pick: ConversationPick,
    /// Its words.
    pub said: Phrase,
    /// It closes or leaves the conversation: drawn in the danger colour.
    pub danger: bool,
    /// A rule sets it off from the items above: it starts a group.
    pub rule_before: bool,
}

/// A conversation's menu as drawn: where it is open, its title and its items.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ConversationMenuView {
    /// Where it is open.
    pub menu: ConversationMenu,
    /// The other person's name, "Former member" for someone gone whose name was never known.
    pub title: String,
    /// Its items, in order; never none.
    pub items: Vec<ConversationItem>,
}

/// One item of a group, before the groups are set one under another.
type Grouped = (ConversationPick, Phrase, bool);

impl Window {
    /// The conversation's menu open, as drawn; none where its conversation is no longer listed or offers nothing.
    pub fn conversation_menu(&self) -> Option<ConversationMenuView> {
        let Some(Opened::Conversation(menu)) = self.desk.menu.as_ref() else { return None };
        let place = self.place(menu.place)?;
        let Rows::Ready(rows) = place.conversation_rows() else { return None };
        let row = rows.into_iter().find(|row| row.conversation.id == menu.conversation)?;
        let title = row.name.clone().unwrap_or_else(|| self.words().phrase(Phrase::FormerMember).into_owned());
        let star = place.may_star().then(|| {
            let starred = place.starred(&Target::Conversation(menu.conversation.clone()));
            let said = if starred { Phrase::RemoveFromFavourites } else { Phrase::AddToFavourites };
            (ConversationPick::Star, said, false)
        });
        let profile: Vec<Grouped> = match &row.conversation.with {
            With::Member(user_id) if place.name_of(user_id).is_some() => vec![
                (ConversationPick::ViewProfile, Phrase::ViewProfile, false),
                (ConversationPick::AddNote, Phrase::AddNote, false),
            ],
            With::Member(_) | With::Gone { .. } => Vec::new(),
        };
        let groups: [Vec<Grouped>; 3] = [
            (row.standing.unread > 0)
                .then_some((ConversationPick::MarkRead, Phrase::MarkAsRead, false))
                .into_iter()
                .collect(),
            star.into_iter().collect(),
            profile,
        ];
        let items: Vec<ConversationItem> = groups
            .into_iter()
            .filter(|group| !group.is_empty())
            .enumerate()
            .flat_map(|(group, items)| {
                items.into_iter().enumerate().map(move |(at, (pick, said, danger))| ConversationItem {
                    pick,
                    said,
                    danger,
                    rule_before: group > 0 && at == 0,
                })
            })
            .collect();
        (!items.is_empty()).then(|| ConversationMenuView { menu: menu.clone(), title, items })
    }

    /// A conversation's menu opened, by a right press, a long press or the menu key; one for a conversation that is
    /// not listed, or that offers nothing, is not.
    pub(super) fn open_conversation_menu(
        &mut self,
        id: PlaceId,
        conversation: ConversationId,
        from: ConversationFrom,
    ) -> Vec<Ask> {
        self.desk.menu = Some(Opened::Conversation(ConversationMenu { place: id, conversation, from }));
        self.desk.toast = None;
        self.settle_conversation_menu();
        Vec::new()
    }

    /// An item of a conversation's menu: what the menu no longer offers does nothing.
    pub(super) fn conversation_pick(
        &mut self,
        id: PlaceId,
        conversation: ConversationId,
        pick: ConversationPick,
        at: Moment,
    ) -> Vec<Ask> {
        let open = self.conversation_menu();
        let offered = open.is_some_and(|open| {
            open.menu.place == id
                && open.menu.conversation == conversation
                && open.items.iter().any(|item| item.pick == pick)
        });
        self.desk.menu = None;
        if !offered {
            return Vec::new();
        }
        match pick {
            ConversationPick::MarkRead => {
                let Some(place) = self.place(id) else { return Vec::new() };
                let Some(held) = place.conversation(&conversation) else { return Vec::new() };
                vec![Ask::At(id, ops::mark_read(&held.timeline, held.revision))]
            }
            ConversationPick::Star => self.on_star(id, Target::Conversation(conversation), at),
            ConversationPick::ViewProfile => self.open_profile_of(id, &conversation, ProfileFocus::Dialog),
            ConversationPick::AddNote => self.open_profile_of(id, &conversation, ProfileFocus::Note),
        }
    }

    /// The profile of the person a conversation is with, opened with the focus at `focus`; none for someone gone.
    fn open_profile_of(&mut self, id: PlaceId, conversation: &ConversationId, focus: ProfileFocus) -> Vec<Ask> {
        let with = self.place(id).and_then(|place| match &place.conversation(conversation)?.with {
            With::Member(user_id) => Some(user_id.clone()),
            With::Gone { .. } => None,
        });
        with.map(|user_id| self.open_profile(id, user_id, focus)).unwrap_or_default()
    }

    /// The conversation's menu goes with its conversation: it is gone, or offers nothing now.
    pub(super) fn settle_conversation_menu(&mut self) {
        if matches!(self.desk.menu, Some(Opened::Conversation(_))) && self.conversation_menu().is_none() {
            self.desk.menu = None;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::harness::{
        Clock, bo_arrives, conversation_told, conversation_wire, every_switch_on, id, member, two_signed_in,
        with_favourites,
    };
    use std::time::Instant;

    const BO: &str = "c-bo";

    fn conv(name: &str) -> ConversationId {
        ConversationId::parse(name).expect("an id")
    }

    /// Ada's conversation `c-bo` with Bo, holding `unread` unread messages, at the first server, which offers
    /// favourites when `favourites`.
    fn with_bo(clock: &Clock, unread: u32, favourites: bool) -> (Window, PlaceId) {
        let mut window = two_signed_in(clock);
        let owls = id(&window, 0);
        every_switch_on(&mut window, clock, owls);
        if favourites {
            with_favourites(&mut window, clock, owls);
        }
        bo_arrives(&mut window, clock, owls);
        let mut told = conversation_wire(BO, Some("bo"), true);
        told.standing = Some(proto::chatkord_v1::TimelineStanding {
            timeline_id: told.timeline_id.clone(),
            read: 1,
            unread,
            mentions: unread,
            followed: false,
        });
        conversation_told(&mut window, clock, owls, told);
        (window, owls)
    }

    fn shown(window: &Window) -> Vec<(ConversationPick, Phrase, bool)> {
        let menu = window.conversation_menu().expect("the menu is open");
        menu.items.iter().map(|item| (item.pick, item.said, item.rule_before)).collect()
    }

    #[test]
    fn an_unread_conversations_menu_is_mark_as_read_then_the_star_then_the_profile_and_the_note_in_three_groups() {
        let clock = Clock(Instant::now());
        let (mut window, owls) = with_bo(&clock, 2, true);
        window.update(Message::ConversationMenu(owls, conv(BO), ConversationFrom::List), clock.at());
        assert_eq!(
            shown(&window),
            [
                (ConversationPick::MarkRead, Phrase::MarkAsRead, false),
                (ConversationPick::Star, Phrase::AddToFavourites, true),
                (ConversationPick::ViewProfile, Phrase::ViewProfile, true),
                (ConversationPick::AddNote, Phrase::AddNote, false),
            ]
        );
        assert_eq!(window.conversation_menu().map(|menu| menu.title).as_deref(), Some("Bo"));
    }

    #[test]
    fn a_read_conversation_has_no_mark_as_read_and_a_server_without_favourites_no_star() {
        let clock = Clock(Instant::now());
        let (mut window, owls) = with_bo(&clock, 0, true);
        window.update(Message::ConversationMenu(owls, conv(BO), ConversationFrom::List), clock.at());
        assert_eq!(
            shown(&window),
            [
                (ConversationPick::Star, Phrase::AddToFavourites, false),
                (ConversationPick::ViewProfile, Phrase::ViewProfile, true),
                (ConversationPick::AddNote, Phrase::AddNote, false),
            ]
        );
        let (mut window, owls) = with_bo(&clock, 0, false);
        window.update(Message::ConversationMenu(owls, conv(BO), ConversationFrom::List), clock.at());
        assert_eq!(
            shown(&window),
            [
                (ConversationPick::ViewProfile, Phrase::ViewProfile, false),
                (ConversationPick::AddNote, Phrase::AddNote, false)
            ]
        );
    }

    #[test]
    fn a_conversation_not_listed_has_no_menu_and_one_with_someone_gone_has_no_profile_to_view() {
        let clock = Clock(Instant::now());
        let (mut window, owls) = with_bo(&clock, 1, true);
        window.update(Message::ConversationMenu(owls, conv("c-nobody"), ConversationFrom::List), clock.at());
        assert_eq!(window.conversation_menu(), None);
        let mut gone = conversation_wire("c-gone", None, false);
        gone.user_ids = vec![crate::harness::ADA.to_owned()];
        conversation_told(&mut window, &clock, owls, gone);
        window.update(Message::ConversationMenu(owls, conv("c-gone"), ConversationFrom::List), clock.at());
        assert_eq!(
            window.conversation_menu().map(|menu| menu.items.iter().map(|item| item.pick).collect::<Vec<_>>()),
            Some(vec![ConversationPick::Star]),
            "someone gone has no profile to view or note to add"
        );
    }

    #[test]
    fn mark_as_read_marks_the_conversation_at_its_newest_and_closes_the_menu() {
        let clock = Clock(Instant::now());
        let (mut window, owls) = with_bo(&clock, 2, true);
        window.update(Message::ConversationMenu(owls, conv(BO), ConversationFrom::List), clock.at());
        let todo = window.update(Message::ConversationPick(owls, conv(BO), ConversationPick::MarkRead), clock.at());
        let marked = todo.iter().any(|ask| {
            matches!(ask, Ask::At(at, ask) if *at == owls
                && matches!(ask.op(), Some(crate::harness::Body::MarkRead(mark)) if mark.timeline_id == "t-c-bo" && mark.revision == 1))
        });
        assert!(marked, "{todo:?}");
        assert_eq!(window.conversation_menu(), None);
    }

    #[test]
    fn the_star_adds_the_conversation_on_its_server_and_says_so_then_takes_it_off_and_says_so() {
        let clock = Clock(Instant::now());
        let (mut window, owls) = with_bo(&clock, 0, true);
        window.update(Message::ConversationMenu(owls, conv(BO), ConversationFrom::List), clock.at());
        let todo = window.update(Message::ConversationPick(owls, conv(BO), ConversationPick::Star), clock.at());
        assert!(
            todo.iter().any(|ask| matches!(ask, Ask::At(at, ask) if *at == owls
                && matches!(ask.op(), Some(crate::harness::Body::SetFavourites(_))))),
            "{todo:?}"
        );
        assert_eq!(window.toast().map(|toast| toast.said().in_english()).as_deref(), Some("Added to favorites"));
        assert!(window.place(owls).is_some_and(|place| place.starred(&Target::Conversation(conv(BO)))));
        crate::window::favourites::tests::settle(&mut window, &clock);
        window.update(Message::ConversationMenu(owls, conv(BO), ConversationFrom::List), clock.at());
        assert_eq!(shown(&window)[0], (ConversationPick::Star, Phrase::RemoveFromFavourites, false));
        window.update(Message::ConversationPick(owls, conv(BO), ConversationPick::Star), clock.at());
        assert_eq!(window.toast().map(|toast| toast.said().in_english()).as_deref(), Some("Removed from favorites"));
    }

    #[test]
    fn view_profile_opens_the_other_persons_profile_and_an_item_no_longer_offered_does_nothing() {
        let clock = Clock(Instant::now());
        let (mut window, owls) = with_bo(&clock, 0, false);
        window.update(Message::ConversationMenu(owls, conv(BO), ConversationFrom::List), clock.at());
        let todo = window.update(Message::ConversationPick(owls, conv(BO), ConversationPick::MarkRead), clock.at());
        assert!(todo.is_empty() && window.dialog().is_none(), "nothing to mark read, so nothing is done: {todo:?}");
        window.update(Message::ConversationMenu(owls, conv(BO), ConversationFrom::List), clock.at());
        window.update(Message::ConversationPick(owls, conv(BO), ConversationPick::ViewProfile), clock.at());
        let opened = window.dialog().map(|dialog| &dialog.asking);
        assert!(matches!(opened, Some(Asking::Profile(profile)) if *profile.user_id() == member("bo")), "{opened:?}");
    }

    #[test]
    fn add_note_opens_the_profile_with_the_note_focused_and_view_profile_with_the_dialog() {
        let clock = Clock(Instant::now());
        let (mut window, owls) = with_bo(&clock, 0, false);
        for (pick, focus) in
            [(ConversationPick::AddNote, ProfileFocus::Note), (ConversationPick::ViewProfile, ProfileFocus::Dialog)]
        {
            window.update(Message::ConversationMenu(owls, conv(BO), ConversationFrom::List), clock.at());
            window.update(Message::ConversationPick(owls, conv(BO), pick), clock.at());
            let shown = window.profile_dialog().expect("the profile is open");
            assert_eq!(shown.focus, focus);
            assert_eq!(shown.card.open.user_id, member("bo"));
            assert_eq!(window.conversation_menu(), None);
            window.update(Message::Dialog(DialogMessage::Cancel), clock.at());
        }
    }
}
