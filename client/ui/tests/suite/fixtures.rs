//! The core windows the suite shows: servers remembered and signed in, a channel list, a call with people in it.

use std::sync::LazyLock;
use std::time::Instant;

use proto::rules::Grants;
use screens::harness::{self, ADA, Clock, accepted, books, flow, owls, token};
use screens::{Ask, Channel, Opening, Person, PlaceId, PlaceMessage, RoomEvent, Track, Window};

/// The window's words, in English.
pub(crate) static WORDS: LazyLock<words::Words> = LazyLock::new(words::Words::english);

/// A channel named `name`, with no one in it.
pub(crate) fn channel(id: &str, name: &str) -> Channel {
    Channel {
        id: harness::channel_id(id),
        name: name.into(),
        people: Vec::new(),
        timeline: harness::timeline_id(id),
        limit: None,
    }
}

/// Three voice channels, the last with a name far longer than its row.
pub(crate) fn voices() -> Vec<Channel> {
    vec![channel("a", "Booth"), channel("b", "Lounge"), channel("c", &"Ω".repeat(80))]
}

/// `message` for the server `id`, now.
pub(crate) fn tell(window: &mut Window, id: PlaceId, message: PlaceMessage) -> Vec<Ask> {
    harness::tell(window, &Clock(Instant::now()), id, message)
}

/// Night Owls and Book club remembered with Ada's account; `signed` of them signed in on their tokens, with their
/// people listed.
pub(crate) fn launched(signed: usize) -> Window {
    let rows = vec![Opening::Account(owls(), ADA.into()), Opening::Account(books(), ADA.into())];
    let (mut window, _) = Window::launch(rows, None, Instant::now());
    for at in 0..signed {
        let id = window.places()[at].id();
        tell(&mut window, id, flow(token()));
        tell(&mut window, id, flow(accepted(Grants::default())));
        harness::people_listed(&mut window, &Clock(Instant::now()), id);
    }
    window
}

/// The first server's id.
pub(crate) fn first(window: &Window) -> PlaceId {
    window.places()[0].id()
}

/// Both servers signed in, the first listing `channels` as its voice channels.
pub(crate) fn listed(channels: Vec<Channel>) -> Window {
    let mut window = launched(2);
    let id = first(&window);
    let listed = harness::in_chat(screens::ChannelList { voice: channels, ..screens::ChannelList::default() });
    tell(&mut window, id, PlaceMessage::Lobby(screens::LobbyMessage::Channels(Ok(listed))));
    window
}

/// Both of one's lanes up, as a call under way tells them after the room.
pub(crate) fn lanes_up() -> RoomEvent {
    RoomEvent::Lanes { send: screens::Lane::Up, receive: screens::Lane::Up }
}

/// A call in Booth with `names` in it, the first heard.
pub(crate) fn call(names: &[&str]) -> Window {
    let mut window = listed(voices());
    let id = first(&window);
    tell(&mut window, id, PlaceMessage::Lobby(screens::LobbyMessage::Join(harness::channel_id("a"))));
    let ids = |name: &&str| Person::new(harness::member(&name.to_lowercase()), *name);
    let members = names.iter().map(ids).collect();
    let streams = names.iter().map(|name| (harness::member(&name.to_lowercase()), Track::Microphone)).collect();
    let joined = RoomEvent::Joined { members, streams };
    tell(&mut window, id, PlaceMessage::Call(screens::CallMessage::Room(joined)));
    tell(&mut window, id, PlaceMessage::Call(screens::CallMessage::Room(lanes_up())));
    let heard = RoomEvent::Levels(vec![(harness::member(&names[0].to_lowercase()), 90)]);
    tell(&mut window, id, PlaceMessage::Call(screens::CallMessage::Room(heard)));
    window
}

/// What a call's device menu lists: a default that follows the built-in device, a headset in use, and the built-in
/// one itself.
pub(crate) fn sound() -> screens::Sound {
    let listed =
        |asked: Option<&str>, label: &str| screens::Listed { asked: asked.map(str::to_string), label: label.into() };
    let both = || vec![listed(None, "Laptop"), listed(Some("Headset"), "Headset"), listed(Some("Laptop"), "Laptop")];
    screens::Sound {
        microphones: both(),
        speakers: both(),
        microphone: Some("Headset".into()),
        speaker: Some("Headset".into()),
    }
}

/// Night Owls with #general open, the account holding `grants` in it, and `message` told there after Ada's hello.
pub(crate) fn chatting_with(message: chat::Message, grants: &[proto::rules::Grant]) -> Window {
    let clock = Clock(Instant::now());
    let (mut window, owls) = harness::chatting(&clock);
    harness::standing(&mut window, &clock, owls, grants);
    harness::tell(&mut window, &clock, owls, harness::told(message));
    window
}
