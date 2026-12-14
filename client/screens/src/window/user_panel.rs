//! The user panel over the foot of the rail and the pane: the account, what it says of itself, its mute and deafen, and
//! the call card over it.

use super::*;
use crate::call::CallCard;
use crate::shortcut::{Key, Shortcut};
use crate::status::StatusWord;

/// What the panel says under the account's name: its custom status while one is set, else its status.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PanelLine {
    /// The custom status.
    Custom(CustomLine),
    /// The status word.
    Status(StatusWord),
}

/// The user panel as the front end draws it.
#[derive(Clone, Debug, PartialEq)]
pub struct UserPanelView {
    /// The server the account is at.
    pub place: PlaceId,
    /// The name others see, else its username; the server's name while neither is known.
    pub name: String,
    /// What it says under the name.
    pub line: PanelLine,
    /// The username, where the account is signed in.
    pub username: Option<String>,
    /// The microphone is muted, or the person deafened: as the live call wants, joined or being joined, else as the
    /// next call starts.
    pub muted: bool,
    /// The person is deafened.
    pub deafened: bool,
    /// The keys that mute, shown in the button's tooltip.
    pub mute_keys: &'static [Key],
    /// The keys that deafen.
    pub deafen_keys: &'static [Key],
    /// The keys that open the settings.
    pub settings_keys: &'static [Key],
    /// The call card over the panel's row, while a call is live or being made again.
    pub card: Option<CallCard>,
}

impl Window {
    /// Whether this device's noise suppression is on, which the call card says as Audio processing.
    fn processing_on(&self) -> bool {
        self.voice.processing.suppression != choices::Suppression::Off
    }

    /// The call card of the call held on any server, if there is one.
    pub(super) fn panel_card(&self) -> Option<CallCard> {
        let processing = self.processing_on();
        self.places.iter().find_map(|place| place.call_card(processing))
    }

    /// The server holding a live call, joined or being joined, which the mute and deafen buttons reach, and whether it
    /// is joined.
    fn live_call(&self) -> Option<(PlaceId, &place::Call)> {
        self.places.iter().find_map(|place| place.call().filter(|call| call.live()).map(|call| (place.id(), call)))
    }

    /// How this account hears and is heard: as the live call wants, else as the next call starts.
    pub(super) fn own_state(&self) -> State {
        let next = self.voice.next_call;
        self.live_call().map_or(next, |(_, call)| call.wanted(next))
    }

    /// A shortcut pressed, by its keys, its button or the tray: mute and deafen reach the live call, joined or being
    /// joined, else how the next call starts; settings open; the open channel's link is copied.
    pub(super) fn on_shortcut(&mut self, shortcut: Shortcut, at: Moment) -> Vec<Ask> {
        let now = self.own_state();
        let (next, toggle) = match shortcut {
            Shortcut::Mute => (now.mute_pressed(), place::CallMessage::ToggleMute),
            Shortcut::Deafen => (State { deafened: !now.deafened, ..now }, place::CallMessage::ToggleDeafen),
            Shortcut::Settings => return self.open_settings(at),
            Shortcut::CopyChannelLink => return self.copy_channel_link(),
        };
        match self.live_call().map(|(id, call)| (id, call.joined())) {
            Some((id, true)) => self.at(id, place::Message::Call(toggle), at),
            Some((id, false)) => self.press_joining(id, now, next, at),
            None => self.press_next_call(next),
        }
    }

    /// A press while the call on `id` is being joined: it is asked to start as `next`, with the press's sound.
    fn press_joining(&mut self, id: PlaceId, now: State, next: State, at: Moment) -> Vec<Ask> {
        let Some(place) = self.places.iter_mut().find(|place| place.id() == id) else { return Vec::new() };
        let asked = place.press_joining(now, next);
        let chime = Chime::pressed(now, next).and_then(|chime| self.chime_at(chime, at.now));
        asked.into_iter().map(|asked| Ask::At(id, asked)).chain(chime).collect()
    }

    /// The user panel for the account shown; none while no server is added.
    pub fn user_panel(&self) -> Option<UserPanelView> {
        let place = self.account()?;
        let wall = self.times.wall;
        let custom = wall
            .zip(place.me())
            .and_then(|(wall, me)| place.directory().custom(me, wall))
            .map(|worded| CustomLine { words: worded.words().map(str::to_owned), emoji: worded.emoji().cloned() });
        let line = match custom {
            Some(custom) => PanelLine::Custom(custom),
            None => PanelLine::Status(place.account_line(wall)),
        };
        let state = self.own_state();
        Some(UserPanelView {
            place: place.id(),
            name: place.shown().map_or_else(|| place.server().shown().to_string(), str::to_owned),
            line,
            username: place.identity().map(str::to_owned),
            muted: state.mic_muted || state.deafened,
            deafened: state.deafened,
            mute_keys: Shortcut::Mute.keys(),
            deafen_keys: Shortcut::Deafen.keys(),
            settings_keys: Shortcut::Settings.keys(),
            card: self.panel_card(),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::harness::{Clock, ada_in_call, channel_id, id, tell, two_signed_in};
    use std::time::Instant;

    fn reaches(todo: &[Ask]) -> (bool, bool) {
        let call = todo.iter().any(|done| matches!(done, Ask::At(_, place::Ask::Call(place::Control::Mute(_)))));
        let next = todo.iter().any(|done| matches!(done, Ask::NextCall(_)));
        (call, next)
    }

    #[test]
    fn the_buttons_reach_the_live_call_joined_or_being_joined_and_the_next_one_outside_it() {
        let clock = Clock(Instant::now());
        let mut window = two_signed_in(&clock);
        let owls = id(&window, 0);
        let mute = || Message::Shortcut(Shortcut::Mute);
        assert_eq!(reaches(&window.update(mute(), clock.at())), (false, true), "no call: the next one's setting");
        assert!(window.user_panel().is_some_and(|panel| panel.muted), "and the panel shows it");

        let todo =
            tell(&mut window, &clock, owls, place::Message::Lobby(place::LobbyMessage::Join(channel_id("lounge"))));
        assert!(todo.iter().any(|done| matches!(done, Ask::At(_, place::Ask::Join { .. }))), "{todo:?}");
        assert!(window.user_panel().is_some_and(|panel| panel.muted), "the call is joined as the next one starts");
        let todo = window.update(mute(), clock.at());
        assert!(
            todo.iter()
                .any(|done| matches!(done, Ask::At(at, place::Ask::Call(place::Control::Mute(false))) if *at == owls)),
            "a press while joining asks the joining call to start unmuted: {todo:?}"
        );
        assert_eq!(reaches(&todo), (true, false), "the call's, not the next one's");
        assert!(window.user_panel().is_some_and(|panel| !panel.muted), "what is pressed is what is shown");
        assert!(window.next_call().mic_muted, "the next call keeps its own");
        let ticked = |window: &Window, pick| {
            window.tray_menu().items.into_iter().find(|item| item.pick == pick).and_then(|item| item.ticked)
        };
        assert_eq!(ticked(&window, crate::TrayPick::Mute), Some(false), "the tray shows the joining call's");
        let todo = window.update(Message::Shortcut(Shortcut::Deafen), clock.at());
        assert!(
            todo.iter().any(|done| matches!(done, Ask::At(_, place::Ask::Call(place::Control::Deafen(true))))),
            "{todo:?}"
        );
        assert!(window.user_panel().is_some_and(|panel| panel.muted && panel.deafened));
        tell(&mut window, &clock, owls, place::Message::Call(place::CallMessage::CallOver(None)));
        assert_eq!(
            window.next_call(),
            State { mic_muted: false, deafened: true },
            "a call not joined leaves what was pressed"
        );

        let (mut window, _) = ada_in_call(&clock);
        assert_eq!(reaches(&window.update(mute(), clock.at())), (true, false), "the joined call's own");
    }

    #[test]
    fn the_settings_shortcut_opens_settings_on_its_list() {
        let clock = Clock(Instant::now());
        let mut window = two_signed_in(&clock);
        window.update(Message::Shortcut(Shortcut::Settings), clock.at());
        assert!(window.page_shown(), "settings open");
        assert!(window.account().and_then(Place::account).is_some(), "on the signed-in account's own page");
    }
}
