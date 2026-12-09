//! The call card above the user panel: where the call is and how it is going, decided here, drawn by the front end.

use super::*;
use crate::call::quality::{PINGS_KEPT, Signal};
use crate::frame::CardRows;

/// How the call card says the call stands.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CardState {
    /// The call is live and its room has not answered yet.
    Connecting,
    /// Joined.
    InVoice,
    /// The connection dropped and is being made again; the call is joined again once it is back.
    Disconnected,
}

impl CardState {
    /// The status colour the card's state is drawn in.
    pub const fn status(self) -> design::Status {
        match self {
            CardState::InVoice => design::Status::Success,
            CardState::Connecting => design::Status::Warning,
            CardState::Disconnected => design::Status::Danger,
        }
    }

    /// What the card says of it.
    pub const fn phrase(self) -> Phrase {
        match self {
            CardState::InVoice => Phrase::InVoiceChat,
            CardState::Connecting => Phrase::ConnectingDots,
            CardState::Disconnected => Phrase::Disconnected,
        }
    }
}

/// A camera or share button of the call card.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MediaButton {
    /// Offered and not sending.
    Off,
    /// Offered and sending.
    On,
    /// Offered but the call is not joined yet: drawn disabled, its tooltip "Waiting for connection...".
    Waiting,
}

impl MediaButton {
    /// The camera button's tooltip and name.
    pub const fn camera(self) -> Phrase {
        match self {
            MediaButton::Waiting => Phrase::WaitingForConnection,
            MediaButton::On => Phrase::TurnOffCamera,
            MediaButton::Off => Phrase::TurnOnCamera,
        }
    }

    /// The share button's tooltip and name.
    pub const fn share(self) -> Phrase {
        match self {
            MediaButton::Waiting => Phrase::WaitingForConnection,
            MediaButton::On => Phrase::ConfigureOrEndShare,
            MediaButton::Off => Phrase::ShareYourScreen,
        }
    }

    /// The button while the call is joined or not, `sending` being whether it is.
    fn of(joined: bool, sending: bool) -> MediaButton {
        match (joined, sending) {
            (false, _) => MediaButton::Waiting,
            (true, true) => MediaButton::On,
            (true, false) => MediaButton::Off,
        }
    }
}

/// The call card: the call's state and signal, the place it is in, and the controls it offers.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CallCard {
    /// How the call stands.
    pub state: CardState,
    /// How the connection feels; none while connecting or before a round trip was measured, when the glyph is drawn
    /// unlit.
    pub signal: Option<Signal>,
    /// The server's name.
    pub server: String,
    /// The voice channel's name.
    pub channel: String,
    /// Whether the microphone's noise suppression is on.
    pub processing: bool,
    /// The camera button: none where it is not offered.
    pub camera: Option<MediaButton>,
    /// The share button: none where it is not offered.
    pub share: Option<MediaButton>,
}

impl CallCard {
    /// The rows it holds under its state row and place line: the media row where the camera or the share is offered.
    pub fn rows(&self) -> CardRows {
        if self.camera.is_some() || self.share.is_some() { CardRows::Media } else { CardRows::Place }
    }
}

impl Call {
    /// How the connection feels, from the last round trips.
    pub fn signal(&self) -> Option<Signal> {
        Signal::of(&self.round_trips.recent(PINGS_KEPT))
    }
}

impl Place {
    /// The call card: while the call here is live, or its connection is being made again with the call in it; none
    /// once the call has ended, whose end card is the call page's. `processing` is whether this device's noise
    /// suppression is on.
    pub fn call_card(&self, processing: bool) -> Option<CallCard> {
        let server = self.server.shown().to_string();
        match &self.status {
            Status::Signed(signed) => {
                let call = signed.call.as_ref().filter(|call| call.live())?;
                let joined = call.joined();
                Some(CallCard {
                    state: if joined { CardState::InVoice } else { CardState::Connecting },
                    signal: call.signal(),
                    server,
                    channel: call.channel.name.clone(),
                    processing,
                    camera: (self.can_camera() == CanCamera::Yes)
                        .then(|| MediaButton::of(joined, !matches!(call.own_camera, OwnCamera::Off))),
                    share: (self.can_share() == Can::Yes)
                        .then(|| MediaButton::of(joined, *call.sending() != Sending::No)),
                })
            }
            Status::Reconnecting(again) => Some(CallCard {
                state: CardState::Disconnected,
                signal: None,
                server,
                channel: again.was_in.as_ref()?.name.clone(),
                processing,
                camera: None,
                share: None,
            }),
            Status::Door(_) => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::call::health::{Health, MeasuredOn, RoundTrip};
    use crate::harness::{Clock, ada_in_call, call_says, id, tell, two_signed_in};
    use crate::place;
    use std::time::{Duration, Instant};

    fn card(window: &crate::Window) -> Option<CallCard> {
        window.places()[0].call_card(true)
    }

    #[test]
    fn the_card_says_connecting_in_voice_disconnected() {
        let clock = Clock(Instant::now());
        let mut window = two_signed_in(&clock);
        let owls = id(&window, 0);
        assert_eq!(card(&window), None, "no call, no card");

        tell(
            &mut window,
            &clock,
            owls,
            place::Message::Lobby(place::LobbyMessage::Join(crate::harness::channel_id("lounge"))),
        );
        let joining = card(&window).expect("a call being joined");
        assert_eq!(joining.state, CardState::Connecting);
        assert_eq!((joining.server.as_str(), joining.channel.as_str()), ("Night Owls", "Lounge"));
        assert_eq!((joining.signal, joining.camera, joining.share), (None, None, None), "no grant, no button");

        let (mut window, owls) = ada_in_call(&clock);
        let joined = card(&window).unwrap();
        assert_eq!(joined.state, CardState::InVoice);
        assert!(joined.processing);
        assert_eq!(joined.signal, None, "no round trip measured yet");

        let health = Health {
            round_trip: Some(RoundTrip { took: Duration::from_millis(38), on: MeasuredOn::Route }),
            ..Health::default()
        };
        call_says(&mut window, &clock, owls, place::CallMessage::Health(health));
        assert_eq!(card(&window).unwrap().signal.map(Signal::ping_ms), Some(38));

        let lost = terms::Ended { silent: true, ..terms::Ended::default() };
        tell(&mut window, &clock, owls, place::Message::Session(place::SessionMessage::Disconnected(lost)));
        let dropped = card(&window).expect("the call is held while the connection is made again");
        assert_eq!(dropped.state, CardState::Disconnected);
        assert_eq!(
            (dropped.channel.as_str(), dropped.signal, dropped.camera, dropped.share),
            ("Lounge", None, None, None)
        );
    }

    #[test]
    fn an_ended_call_shows_no_card() {
        let clock = Clock(Instant::now());
        let (mut window, owls) = ada_in_call(&clock);
        tell(&mut window, &clock, owls, crate::harness::moved());
        assert!(window.places()[0].call().is_some(), "the call page keeps its end card");
        assert_eq!(card(&window), None);
    }

    #[test]
    fn the_camera_and_share_buttons_follow_what_the_account_may_do() {
        let clock = Clock(Instant::now());
        let (window, _) = ada_in_call(&clock);
        let plain = card(&window).unwrap();
        assert_eq!((plain.camera, plain.share), (None, None), "no grant, no button");

        let grants = proto::rules::Grants::from_words(&["SHARE_CAMERA"]);
        let (mut window, owls) = crate::harness::in_call_offering_a_camera(&clock, grants);
        assert_eq!(card(&window).unwrap().camera, Some(MediaButton::Off));
        call_says(&mut window, &clock, owls, place::CallMessage::ToggleCamera);
        assert_eq!(card(&window).unwrap().camera, Some(MediaButton::On), "asked for, and the button shows it");
    }

    #[test]
    fn while_connecting_the_offered_buttons_wait_and_the_rest_stay_away() {
        let clock = Clock(Instant::now());
        let grants = proto::rules::Grants::from_words(&["SHARE_CAMERA", "SHARE_SCREEN"]);
        let (window, _) = crate::harness::connecting_holding(&clock, grants);
        let joining = card(&window).expect("a call being joined");
        assert_eq!(joining.state, CardState::Connecting);
        assert_eq!((joining.camera, joining.share), (Some(MediaButton::Waiting), Some(MediaButton::Waiting)));

        let camera = proto::rules::Grants::from_words(&["SHARE_CAMERA"]);
        let (window, _) = crate::harness::connecting_holding(&clock, camera);
        let joining = card(&window).unwrap();
        assert_eq!((joining.camera, joining.share), (Some(MediaButton::Waiting), None), "no grant to share, no button");
    }

    #[test]
    fn audio_processing_is_on_for_a_new_device() {
        assert_ne!(choices::VoiceProcessing::default().suppression, choices::Suppression::Off);
    }
}
