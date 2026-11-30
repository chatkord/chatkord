//! The window in the call states that show the components whose references are single pictures: the voice tile,
//! the grid, the share card, a watched screen, the connection popover, the share panel and its toast.
#![cfg(feature = "testing")]
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    reason = "a test crate: a failed step is the test failing"
)]

mod headless;

use choices::{Codec, EncoderOption, EncodesOn};
use design::Scheme;
use screens::harness::{self, Clock, sharer_in_call, watching_bo};
use screens::{
    CallMessage, CameraSent, Outgoing, PlaceId, PlaceMessage, RoomEvent, Route, ShareCard, ShareState, Shared, Watched,
    Window, WindowMessage,
};
use slint::PhysicalSize;
use std::path::PathBuf;
use std::time::Instant;

/// The window every state is drawn in.
const WINDOW: PhysicalSize = PhysicalSize::new(1280, 768);

fn clock() -> Clock {
    Clock(Instant::now())
}

fn tell(window: &mut Window, id: PlaceId, message: CallMessage) {
    harness::tell(window, &clock(), id, PlaceMessage::Call(message));
}

/// Bo's screen as the call reports it, `edit` made to its card.
fn watching(edit: impl FnOnce(&mut ShareCard)) -> Window {
    let (mut window, place) = sharer_in_call(&clock());
    let mut card = harness::picture_of("bo");
    edit(&mut card);
    tell(&mut window, place, CallMessage::Watched(Watched::Card(card)));
    window
}

/// Ada's own share at 1080p60, going out.
fn outgoing() -> Outgoing {
    Outgoing {
        codec: "H.264".into(),
        encoder: Route::Hardware { via: "VA-API".into() },
        width: 1920,
        height: 1080,
        scaled_from: None,
        frame_rate: Some(60),
        bits_per_second: 8_000_000,
        frames: 4_210,
        key_frames_made: 2,
        key_frames_asked: 1,
        resent_bytes: 12_400,
        restarts: 1,
        limited: false,
        reduced: None,
    }
}

/// Ada's camera at 720p30, going out.
fn camera() -> Outgoing {
    Outgoing {
        width: 1280,
        height: 720,
        frame_rate: Some(30),
        bits_per_second: 1_500_000,
        frames: 54_210,
        key_frames_made: 1,
        key_frames_asked: 0,
        resent_bytes: 0,
        restarts: 0,
        ..outgoing()
    }
}

/// Ada sharing her own screen, `then` done to the call after it is going out.
fn sharing(then: impl FnOnce(&mut Window, PlaceId)) -> Window {
    let (mut window, place) = sharer_in_call(&clock());
    tell(&mut window, place, CallMessage::Starting);
    let started = Shared::Started { width: 1920, height: 1080, encoder: Route::Hardware { via: "VA-API".into() } };
    tell(&mut window, place, CallMessage::Shared(started));
    tell(&mut window, place, CallMessage::Shared(Shared::Looked(outgoing())));
    then(&mut window, place);
    window
}

/// The call with `count` guests in it, the first heard.
fn crowd(count: usize) -> Window {
    let (mut window, place) = harness::ada_in_call(&clock());
    for at in 1..count {
        let joined = RoomEvent::MemberJoined {
            user_id: harness::member(&format!("guest{at}")),
            name: format!("Guest {}", at + 1),
            colour: None,
        };
        tell(&mut window, place, CallMessage::Room(joined));
    }
    window
}

/// Every reference a state is drawn for.
const NAMES: [&str; 13] = [
    "tile",
    "grid",
    "grid-crowd",
    "share-card",
    "screen-card",
    "screen-card-reconnecting",
    "share-button",
    "picture-info",
    "picture-info-notes",
    "connection-popover-sharing",
    "connection-popover-camera",
    "share-panel",
    "toast-share-again",
];

/// The window in the call state the reference `name` shows.
fn state(name: &str) -> Window {
    match name {
        "tile" | "grid" => harness::moderator_in_call(&clock(), harness::ADMIN_PLACE, Default::default()).0,
        "grid-crowd" => crowd(40),
        "share-card" | "screen-card" => watching_bo(&clock()).0,
        "screen-card-reconnecting" => watching(|card| card.state = ShareState::Reconnecting),
        "share-button" => sharer_in_call(&clock()).0,
        "picture-info" => {
            let (mut window, place) = watching_bo(&clock());
            tell(&mut window, place, CallMessage::ToggleInfo(harness::member("bo")));
            window
        }
        "picture-info-notes" => sharing(|window, place| tell(window, place, CallMessage::ToggleOwnInfo)),
        "connection-popover-sharing" => sharing(|window, place| {
            tell(window, place, CallMessage::Health(screens::Health::default()));
            tell(window, place, CallMessage::Stats);
        }),
        "connection-popover-camera" => {
            let (mut window, place) =
                harness::in_call_offering_a_camera(&clock(), proto::rules::Grants::from_words(&["SHARE_CAMERA"]));
            let started = screens::CameraSent::Started {
                width: 1280,
                height: 720,
                encoder: Route::Hardware { via: "VA-API".into() },
            };
            tell(&mut window, place, CallMessage::Camera(started));
            tell(&mut window, place, CallMessage::Camera(CameraSent::Looked(camera())));
            tell(&mut window, place, CallMessage::Health(screens::Health::default()));
            tell(&mut window, place, CallMessage::Stats);
            window
        }
        "share-panel" => {
            let (mut window, place) = sharer_in_call(&clock());
            let encoders = [Codec::H264, Codec::Av1].map(|codec| EncoderOption { codec, on: EncodesOn::GraphicsCard });
            window.update(WindowMessage::Encoders(encoders.to_vec()), clock().at());
            tell(&mut window, place, CallMessage::ToggleShare);
            window
        }
        "toast-share-again" => {
            let (mut window, place) = sharer_in_call(&clock());
            tell(&mut window, place, CallMessage::Starting);
            tell(&mut window, place, CallMessage::Shared(Shared::Failed(words::Failure::ScreenSilent)));
            window
        }
        other => panic!("no state for {other}"),
    }
}

#[test]
fn every_call_state_renders() {
    let out = std::env::var_os("STATES_OUT").map(PathBuf::from);
    if let Some(out) = &out {
        std::fs::create_dir_all(out).unwrap();
    }
    for (scheme_name, scheme) in [("dark", Scheme::Dark), ("light", Scheme::Light)] {
        for name in NAMES {
            let mut drawn = headless::Drawn::new(state(name), scheme, WINDOW);
            let pixels = drawn.settle(|| clock().at());
            assert!(pixels.windows(2).any(|pair| pair[0] != pair[1]), "{name} is one flat colour");
            if let Some(out) = &out {
                headless::write(&out.join(format!("{name}-window-{scheme_name}.png")), &pixels, WINDOW);
            }
        }
    }
}
