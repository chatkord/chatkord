//! A discussion's header toolbar: which of its buttons stand, and what each says of the state behind it.

use super::{Discussion, Pane};
use crate::place::{Owner, Place, Target};
use terms::ChannelId;

/// The favourite star: what it stars, and whether that is starred now.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ToolbarStar {
    /// What the star sets.
    pub target: Target,
    /// Whether it is starred.
    pub set: bool,
}

/// The bell: whose notify menu it opens, and whether that channel is muted now.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ToolbarBell {
    /// The channel the menu is of.
    pub channel: ChannelId,
    /// Whether the channel is muted now by its own mute, which its menu turns off.
    pub muted: bool,
}

/// A toolbar button that gives its room up to More options as the header narrows, by its place in the order they
/// keep: the first to go is the last of them.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Slot {
    /// The threads button.
    Threads,
    /// The pinned messages button.
    Pins,
    /// The bell.
    Bell,
    /// The members toggle.
    Members,
    /// The favourite star.
    Star,
}

/// The buttons a discussion's header ends with, in order: the bell, threads, pins, the star, the members
/// toggle and the search. A thread's own follow bell and its close are not here.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Toolbar {
    /// The bell, in a server's channel.
    pub bell: Option<ToolbarBell>,
    /// The threads button: the server has threads, and this is a channel.
    pub threads: bool,
    /// The pinned messages button.
    pub pins: bool,
    /// The star, where the server keeps a place for it.
    pub star: Option<ToolbarStar>,
    /// The members toggle.
    pub members: bool,
    /// The search, where the server offers one.
    pub search: bool,
}

impl Toolbar {
    /// The buttons that stand in the header's order and may give their room up, as this toolbar has them.
    pub fn slots(&self) -> Vec<Slot> {
        [
            (Slot::Threads, self.threads),
            (Slot::Pins, self.pins),
            (Slot::Bell, self.bell.is_some()),
            (Slot::Members, self.members),
            (Slot::Star, self.star.is_some()),
        ]
        .into_iter()
        .filter_map(|(slot, there)| there.then_some(slot))
        .collect()
    }

    /// The buttons a phone's header does not hold: only the star, threads and search stand, the rest are in the
    /// channel's details.
    pub fn folded(&self) -> Vec<Slot> {
        self.slots().into_iter().filter(|slot| !matches!(slot, Slot::Star | Slot::Threads)).collect()
    }

    /// The buttons a header `width` wide has no room for, in order: the one at place `i` of [`Toolbar::slots`] stands
    /// from `TOOLBAR_BASE + TOOLBAR_SLOT * i`, so the last goes first.
    pub fn hidden(&self, width: f32) -> Vec<Slot> {
        let room = |place: u8| design::TOOLBAR_BASE + design::TOOLBAR_SLOT * f32::from(place);
        self.slots().into_iter().zip(0u8..).filter(|(_, place)| width < room(*place)).map(|(slot, _)| slot).collect()
    }
}

impl Place {
    /// The toolbar of `open` drawn in `pane`, where the clock says `wall` (seconds); none of it in a thread or a
    /// call's chat, a bell and a star never in a thread.
    pub fn toolbar(&self, open: &Discussion, pane: Pane, wall: Option<i64>) -> Toolbar {
        if !matches!(pane, Pane::Content | Pane::Home) {
            return Toolbar::default();
        }
        let star = |target: Target| self.may_star().then(|| ToolbarStar { set: self.starred(&target), target });
        let (channel, star) = match &open.owner {
            Owner::Channel(id) => (Some(id), star(Target::Channel(id.clone()))),
            Owner::Conversation(id) => (None, star(Target::Conversation(id.clone()))),
            Owner::Thread { .. } => (None, None),
        };
        Toolbar {
            bell: channel.map(|channel| ToolbarBell {
                muted: wall.is_some_and(|now| self.channel_muted_itself(channel, now)),
                channel: channel.clone(),
            }),
            threads: channel.is_some() && self.offers_threads(),
            pins: channel.is_some(),
            star,
            members: pane == Pane::Content,
            search: matches!(pane, Pane::Content | Pane::Home) && self.search_of(pane).is_some(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::harness::{Clock, channel_id, chatting, tell};
    use crate::window::Message;
    use std::time::Instant;

    fn toolbar_of(window: &crate::Window, pane: Pane) -> Toolbar {
        let place = window.open().expect("a server is open");
        let open = place.discussion().expect("a channel is open");
        place.toolbar(open, pane, window.wall())
    }

    #[test]
    fn a_channels_header_carries_the_bell_pins_members_and_search_and_no_star_until_the_place_is_read() {
        let clock = Clock(Instant::now());
        let (mut window, owls) = chatting(&clock);
        crate::harness::every_switch_on(&mut window, &clock, owls);
        let bar = toolbar_of(&window, Pane::Content);
        assert_eq!(bar.bell, Some(ToolbarBell { channel: channel_id("general"), muted: false }));
        assert!(bar.pins && bar.members && bar.search, "{bar:?}");
        assert_eq!(bar.star, None, "the server has not offered the place");
    }

    #[test]
    fn the_star_says_whether_the_channel_is_starred_and_is_set_by_the_edit() {
        let clock = Clock(Instant::now());
        let (mut window, owls) = chatting(&clock);
        crate::harness::with_favourites(&mut window, &clock, owls);
        let target = Target::Channel(channel_id("general"));
        assert_eq!(toolbar_of(&window, Pane::Content).star, Some(ToolbarStar { target: target.clone(), set: false }));
        window.update(Message::Star(owls, target.clone()), clock.at());
        assert_eq!(toolbar_of(&window, Pane::Content).star, Some(ToolbarStar { target, set: true }));
    }

    #[test]
    fn a_muted_channels_bell_says_so_and_the_threads_button_follows_the_server_offering_threads() {
        let clock = Clock(Instant::now());
        let (mut window, owls) = chatting(&clock);
        let general = channel_id("general");
        let notify = crate::place::Message::Notify(crate::NotifyMessage::Read(Ok(crate::Notifying::default())));
        tell(&mut window, &clock, owls, notify);
        window.update(Message::ListMenu(owls, crate::place::ListKey::Channel(general.clone())), clock.at());
        let span = crate::MuteFor::ALL[0];
        let key = crate::place::ListKey::Channel(general.clone());
        window.update(Message::ListPick(owls, key.clone(), crate::ListPick::Open(crate::ListSub::Mute)), clock.at());
        window.update(Message::ListPick(owls, key, crate::ListPick::MuteFor(span)), clock.at());
        assert_eq!(toolbar_of(&window, Pane::Content).bell, Some(ToolbarBell { channel: general, muted: true }));
        assert!(!toolbar_of(&window, Pane::Content).threads, "the server has not offered threads");
        crate::harness::every_switch_on(&mut window, &clock, owls);
        assert!(toolbar_of(&window, Pane::Content).threads);
    }

    fn whole() -> Toolbar {
        Toolbar {
            bell: Some(ToolbarBell { channel: channel_id("general"), muted: false }),
            threads: true,
            pins: true,
            star: Some(ToolbarStar { target: Target::Channel(channel_id("general")), set: false }),
            members: true,
            search: true,
        }
    }

    #[test]
    fn the_last_button_gives_its_room_up_first_and_each_one_forty_wide_sooner() {
        let bar = whole();
        assert_eq!(bar.slots(), [Slot::Threads, Slot::Pins, Slot::Bell, Slot::Members, Slot::Star]);
        assert_eq!(bar.hidden(520.0), [], "all five stand from 520");
        assert_eq!(bar.hidden(519.0), [Slot::Star]);
        assert_eq!(bar.hidden(479.0), [Slot::Members, Slot::Star]);
        assert_eq!(bar.hidden(439.0), [Slot::Bell, Slot::Members, Slot::Star]);
        assert_eq!(bar.hidden(399.0), [Slot::Pins, Slot::Bell, Slot::Members, Slot::Star]);
        assert_eq!(bar.hidden(359.0), bar.slots(), "none stands under 360");
        assert_eq!(bar.hidden(360.0), [Slot::Pins, Slot::Bell, Slot::Members, Slot::Star]);
    }

    #[test]
    fn a_phones_toolbar_folds_everything_but_the_star_and_threads() {
        assert_eq!(whole().folded(), [Slot::Pins, Slot::Bell, Slot::Members]);
        assert_eq!(Toolbar { threads: false, ..whole() }.folded(), [Slot::Pins, Slot::Bell, Slot::Members]);
    }

    #[test]
    fn a_toolbar_without_a_button_closes_the_place_it_leaves() {
        let bar = Toolbar { threads: false, ..whole() };
        assert_eq!(bar.hidden(480.0), [], "four buttons stand from 480");
        assert_eq!(bar.hidden(479.0), [Slot::Star]);
        assert_eq!(bar.hidden(439.0), [Slot::Members, Slot::Star]);
        let conversation =
            Toolbar { bell: None, threads: false, pins: false, members: false, search: false, ..whole() };
        assert_eq!(conversation.hidden(360.0), []);
        assert_eq!(conversation.hidden(359.0), [Slot::Star]);
    }

    #[test]
    fn a_thread_or_a_calls_chat_has_no_toolbar_of_a_channels() {
        let clock = Clock(Instant::now());
        let (window, _) = chatting(&clock);
        for pane in [Pane::Thread, Pane::CallChat] {
            assert_eq!(toolbar_of(&window, pane), Toolbar::default(), "{pane:?}");
        }
    }
}
