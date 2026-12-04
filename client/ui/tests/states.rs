//! The window in each state a whole-window reference image holds, drawn on the software renderer.
#![cfg(feature = "testing")]
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    reason = "a test crate: a failed step is the test failing"
)]

mod headless;

use design::Scheme;
use proto::chatkord_v1::CloseReason;
use proto::rules::Grants;
use screens::colour::Message as Picking;
use screens::harness::{self, ADA, ADMIN_ROLE, Clock, MEMBER_ROLE, accepted, books, flow, owls, token};
use screens::{
    Ask, Channel, ChannelAction, DialogMessage, InviteMenu, InviteMessage, MemberAction, MenuFrom, Message, Moment,
    Opening, Page, Person, Pick, PlaceId, PlaceMessage, Report, RoomEvent, Track, Window, WindowMessage,
};
use std::path::PathBuf;
use std::time::{Duration, Instant};
use terms::{Ended, Secret};

/// The window every state is drawn in.
const WINDOW: slint::PhysicalSize = slint::PhysicalSize::new(960, 600);

/// The moment it is now, as the harness's clock shows it.
fn at() -> Moment {
    Clock(Instant::now()).at()
}

fn channel(id: &str, name: &str) -> Channel {
    Channel {
        id: screens::harness::channel_id(id),
        name: name.into(),
        people: Vec::new(),
        timeline: screens::harness::timeline_id(id),
        limit: None,
    }
}

fn voices() -> Vec<Channel> {
    vec![channel("a", "Booth"), channel("b", "Lounge"), channel("c", &"Ω".repeat(80))]
}

/// `message` for the server `id`, now.
fn tell(window: &mut Window, id: PlaceId, message: PlaceMessage) -> Vec<Ask> {
    harness::tell(window, &Clock(Instant::now()), id, message)
}

/// Night Owls and Book club remembered with Ada's account; `signed` of them signed in on their tokens, with their
/// people listed.
fn launched(signed: usize) -> Window {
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

fn first(window: &Window) -> PlaceId {
    window.places()[0].id()
}

fn listed(channels: Vec<Channel>) -> Window {
    let mut window = launched(2);
    let id = first(&window);
    let listed = screens::harness::in_chat(screens::ChannelList { voice: channels, ..screens::ChannelList::default() });
    tell(&mut window, id, PlaceMessage::Lobby(screens::LobbyMessage::Channels(Ok(listed))));
    window
}

/// Both of one's lanes up, as a call under way tells them after the room.
fn lanes_up() -> RoomEvent {
    RoomEvent::Lanes { send: screens::Lane::Up, receive: screens::Lane::Up }
}

/// A call with `names` in it, the first heard.
fn call(names: &[&str]) -> Window {
    let mut window = listed(voices());
    let id = first(&window);
    tell(&mut window, id, PlaceMessage::Lobby(screens::LobbyMessage::Join(screens::harness::channel_id("a"))));
    let ids = |name: &&str| Person::new(screens::harness::member(&name.to_lowercase()), *name);
    tell(
        &mut window,
        id,
        PlaceMessage::Call(screens::CallMessage::Room(RoomEvent::Joined {
            members: names.iter().map(ids).collect(),
            streams: names
                .iter()
                .map(|name| (screens::harness::member(&name.to_lowercase()), Track::Microphone))
                .collect(),
        })),
    );
    tell(&mut window, id, PlaceMessage::Call(screens::CallMessage::Room(lanes_up())));
    tell(
        &mut window,
        id,
        PlaceMessage::Call(screens::CallMessage::Room(RoomEvent::Levels(vec![(
            screens::harness::member(&names[0].to_lowercase()),
            90,
        )]))),
    );
    window
}

/// What a call's device menu lists: a default that follows the built-in device, a headset in use, and the built-in
/// one itself.
fn sound() -> screens::Sound {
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

/// The call with the menu of microphones and speakers open over the call bar.
fn devices_open() -> Window {
    let mut window = call(&["Ada Lovelace", "Grace Hopper", "Μαργαρίτα"]);
    let id = first(&window);
    tell(&mut window, id, PlaceMessage::Call(screens::CallMessage::Sound(sound())));
    tell(&mut window, id, PlaceMessage::Call(screens::CallMessage::Devices));
    window
}

/// The call with the popover of how its connection is open over the call panel, as it looks mid-call on a fair link.
fn connection_open() -> Window {
    let mut window = call(&["Ada Lovelace", "Grace Hopper"]);
    let id = first(&window);
    let flow = |bits_per_second, packets| screens::Flow { bits_per_second, packets };
    let health = screens::Health {
        round_trip: Some(screens::RoundTrip { took: Duration::from_millis(172), on: screens::MeasuredOn::Route }),
        quality: Some(screens::Quality::Fair),
        sending: flow(48_000, 12_408),
        receiving: flow(96_000, 24_117),
        lost: 9,
        up_bytes: 12_400_000,
        down_bytes: 48_100_000,
    };
    tell(&mut window, id, PlaceMessage::Call(screens::CallMessage::Health(health)));
    tell(&mut window, id, PlaceMessage::Call(screens::CallMessage::Stats));
    window
}

/// The channels after the server stopped answering: kept on screen while the connection is made again.
fn lost() -> Window {
    let mut window = listed(voices());
    let id = first(&window);
    tell(
        &mut window,
        id,
        PlaceMessage::Session(screens::SessionMessage::Disconnected(Ended { silent: true, ..Ended::default() })),
    );
    window
}

/// A server that did not answer its first try.
fn down() -> Window {
    let mut window = launched(0);
    let id = first(&window);
    tell(&mut window, id, flow(Report::TokenLoaded(Some(Secret::new("t".into())))));
    tell(&mut window, id, flow(Report::Unreached(terms::LinkError::Timeout)));
    window
}

/// A server whose session an admin ended by resetting the password.
fn signed_out(reason: CloseReason) -> Window {
    let mut window = listed(voices());
    let id = first(&window);
    tell(
        &mut window,
        id,
        PlaceMessage::Session(screens::SessionMessage::Disconnected(Ended {
            reason: Some(reason),
            ..Ended::default()
        })),
    );
    window
}

fn asked(pick: Pick) -> Window {
    let mut window = listed(voices());
    let id = first(&window);
    window.update(WindowMessage::Pick(id, pick), at());
    window
}

/// A call's Voice options open.
fn view_menu() -> Window {
    let mut window = call(&["Ada", "Grace"]);
    let id = first(&window);
    tell(&mut window, id, PlaceMessage::Call(screens::CallMessage::ViewMenu));
    window
}

/// The window's close asked during a call.
fn asked_quit() -> Window {
    let mut window = call(&["Ada", "Grace"]);
    window.update(WindowMessage::CloseAsked, at());
    window
}

/// The states a person meets, each built the way it is reached: by messages.
fn states() -> Vec<Window> {
    let mut joining = listed(voices());
    let id = first(&joining);
    tell(&mut joining, id, PlaceMessage::Lobby(screens::LobbyMessage::Join(screens::harness::channel_id("a"))));
    vec![
        launched(0),
        listed(voices()),
        listed(Vec::new()),
        joining,
        call(&["Ada Lovelace", "Grace Hopper", "Μαργαρίτα"]),
        lost(),
        down(),
        signed_out(CloseReason::PasswordReset),
        signed_out(CloseReason::AccountDeleted),
        menu_open(),
        asked(Pick::SignOut),
        asked(Pick::Remove),
        left_wrong(),
        owner_leaving(),
        adding(None),
        adding(Some("chat.example.invalid")),
        owner_menu(),
        inviting(),
        inviting_settings(),
        invite_made(),
        invites_page(),
        delete_asked(),
        members_page(true),
        members_page(false),
        reset_asked(),
        reset_done(),
        transfer_asked(),
        owner().0,
        channels_pane(),
        channel_asked(None),
        channel_asked(Some(ChannelAction::Rename)),
        channel_asked(Some(ChannelAction::Delete)),
        account_page(),
        password_form(false),
        password_form(true),
        password_wrong(),
        devices_open(),
        connection_open(),
        voice_settings(false),
        voice_settings(true),
        stage_notice(),
        toast_in_call(),
        members_refused(),
        voice_settings_noticed(),
        person_menu_open(),
        held_in_call(),
        taken_out(),
        account_named(None),
        account_named(Some("Countess Ada of the long evenings")),
        profile_refused(),
        appearance_page(),
        overview_page(false, None),
        overview_page(true, None),
        overview_page(false, Some("Night Owls, the late-night gaming and film club for everyone who stays up")),
        in_call_elsewhere(false),
        in_call_elsewhere(true),
        overview_picture(&Stage::Held),
        overview_picture(&Stage::Uploading),
        overview_picture(&Stage::Refused),
        notifications_page(),
        asked_quit(),
        view_menu(),
        startup_page(),
        roles_page(true),
        roles_page(false),
        member_menu_open(screens::MemberMenu::Roles),
        member_menu_open(screens::MemberMenu::More),
        invite_custom("12"),
        invite_custom("101"),
        invite_role_menu(),
        held_own(true),
        held_own(false),
        members_in(Page::Bans, true),
        bans_asked(),
        channel_window(OPENED, screens::ChannelPage::Overview),
        channel_window(OPENED, screens::ChannelPage::Permissions),
        section_tree(),
    ]
}

/// An administrator muted this account for everyone, its own mute `muted`: the microphone on the danger ground, its
/// icon the own mute, and the stage saying what the microphone is once the hold is lifted.
fn held_own(muted: bool) -> Window {
    let mut window = call(&["Ada Lovelace", "Bo"]);
    let id = first(&window);
    let ada = screens::harness::member("ada lovelace");
    let state = choices::State { mic_muted: muted, deafened: false };
    tell(
        &mut window,
        id,
        PlaceMessage::Call(screens::CallMessage::Room(RoomEvent::State { user_id: ada.clone(), state })),
    );
    tell(&mut window, id, PlaceMessage::Call(screens::CallMessage::Room(RoomEvent::Held { user_id: ada, held: true })));
    window
}

/// How far a picture on Overview has gone.
enum Stage {
    Held,
    Uploading,
    Refused,
}

/// Overview at a server whose picture the host has ready (the rail shows it too): held, a new one going up, or one
/// refused as too big.
fn overview_picture(stage: &Stage) -> Window {
    use screens::picture_row::{Message as Row, Picked};
    let owl = proto::files::FileId::from_bytes([7; proto::files::FileId::LEN]);
    let (mut window, id) = owner();
    let identity = terms::ServerIdentity { name: Some("Night Owls".into()), colour: None, picture: Some(owl) };
    tell(
        &mut window,
        id,
        PlaceMessage::Server(screens::ServerMessage::Greeted { identity, limits: terms::FileLimits::default() }),
    );
    tell(&mut window, id, PlaceMessage::Server(screens::ServerMessage::PictureReady(owl)));
    window.update(WindowMessage::Pick(id, Pick::Settings), at());
    if matches!(stage, Stage::Held) {
        return window;
    }
    tell(&mut window, id, PlaceMessage::Page(screens::PageMessage::Picture(Row::Choose)));
    tell(&mut window, id, PlaceMessage::Page(screens::PageMessage::Picture(Row::Picked(Picked::File(vec![0; 16])))));
    if matches!(stage, Stage::Refused) {
        let refusal = proto::files::FileRefusal::TooLarge;
        let big = terms::FileError::Refused { kind: proto::files::FileKind::ServerPicture, refusal };
        tell(&mut window, id, PlaceMessage::Page(screens::PageMessage::Picture(Row::Uploaded(Err(big)))));
    }
    window
}

/// Server settings › Overview at a server that offers its name and colour, as its owner: the picker open, or a name
/// typed.
fn overview_page(picking: bool, typed: Option<&str>) -> Window {
    let (mut window, id) = owner();
    let identity = terms::ServerIdentity { name: Some("Night Owls".into()), colour: None, picture: None };
    tell(
        &mut window,
        id,
        PlaceMessage::Server(screens::ServerMessage::Greeted { identity, limits: terms::FileLimits::default() }),
    );
    window.update(WindowMessage::Pick(id, Pick::Settings), at());
    if let Some(typed) = typed {
        let typed = screens::OverviewMessage::Name(typed.into());
        tell(&mut window, id, PlaceMessage::Page(screens::PageMessage::Overview(typed)));
    }
    if picking {
        tell(
            &mut window,
            id,
            PlaceMessage::Page(screens::PageMessage::Overview(screens::OverviewMessage::Colour(Picking::Toggle))),
        );
    }
    window
}

fn appearance_page() -> Window {
    let mut window = listed(voices());
    window.update(WindowMessage::OpenDevice(screens::DevicePage::Appearance), at());
    window
}

fn notifications_page() -> Window {
    let mut window = listed(voices());
    window.update(WindowMessage::OpenDevice(screens::DevicePage::Notifications), at());
    window
}

/// Settings › Desktop on a system that offers it, as it comes: not at sign-in, so Start in the system tray waits.
fn startup_page() -> Window {
    let remembered =
        choices::Remembered { startup: Some(choices::Startup::default()), ..choices::Remembered::default() };
    let mut window = listed(voices()).remembering(remembered, std::collections::BTreeMap::new());
    window.update(WindowMessage::OpenDevice(screens::DevicePage::Desktop), at());
    window
}

/// An administrator in a call with Bo, a member, who is listed at his rank.
fn moderating() -> Window {
    let mut window = call(&["Ada Lovelace", "Bo"]);
    let id = first(&window);
    let grants = proto::rules::Grant::ALL.into_iter().collect();
    tell(
        &mut window,
        id,
        PlaceMessage::Session(screens::SessionMessage::Standing { place: screens::harness::ADMIN_PLACE, grants }),
    );
    // The words in each channel, as the list read again after the standing carries them.
    for channel in voices() {
        let standing = screens::ChannelStanding { grants, read: 0, unread: 0, mentions: 0 };
        tell(
            &mut window,
            id,
            PlaceMessage::Lobby(screens::LobbyMessage::Standing { channel_id: channel.id, standing }),
        );
    }
    // Becoming an administrator says so in a toast; opening the server puts it away.
    window.update(WindowMessage::Open(id), at());
    let person = |user_id: &str, name: &str, place| screens::Occupant {
        user_id: screens::harness::member(user_id),
        colour: None,
        name: name.into(),
        state: choices::State::default(),
        sharing: false,
        camera: false,
        held: false,
        place,
    };
    let people = vec![
        person("ada lovelace", "Ada Lovelace", screens::harness::ADMIN_PLACE),
        person("bo", "Bo", proto::rules::Place::BOTTOM),
    ];
    tell(
        &mut window,
        id,
        PlaceMessage::Lobby(screens::LobbyMessage::Occupancy { channel_id: screens::harness::channel_id("a"), people }),
    );
    window
}

/// Pressing Bo's tile opens what the administrator may do to him.
fn person_menu_open() -> Window {
    let mut window = moderating();
    let id = first(&window);
    window.update(WindowMessage::Person(id, screens::harness::member("bo"), screens::PersonFrom::Card), at());
    window
}

/// Bo is muted for everyone: Bo's tile says it in words, and the stage says why.
fn held_in_call() -> Window {
    let mut window = moderating();
    let id = first(&window);
    tell(
        &mut window,
        id,
        PlaceMessage::Call(screens::CallMessage::Room(RoomEvent::Started {
            user_id: screens::harness::member("bo"),
            track: Track::Microphone,
        })),
    );
    tell(
        &mut window,
        id,
        PlaceMessage::Call(screens::CallMessage::Room(RoomEvent::Held {
            user_id: screens::harness::member("bo"),
            held: true,
        })),
    );
    window
}

/// An administrator took this account out of the call: it says so and may join again.
fn taken_out() -> Window {
    let mut window = call(&["Ada Lovelace", "Bo"]);
    let id = first(&window);
    let end = screens::End::Closed(Some(proto::chatkord_v1::CloseReason::TakenOut));
    tell(&mut window, id, PlaceMessage::Call(screens::CallMessage::Room(RoomEvent::Ended(end))));
    window
}

/// Book club open while the call is in Booth on Night Owls, then taken out there when `taken`.
fn in_call_elsewhere(taken: bool) -> Window {
    let mut window = call(&["Ada Lovelace", "Bo"]);
    let id = first(&window);
    let books = window.places()[1].id();
    window.update(WindowMessage::Open(books), at());
    if taken {
        let end = screens::End::Closed(Some(proto::chatkord_v1::CloseReason::TakenOut));
        tell(&mut window, id, PlaceMessage::Call(screens::CallMessage::Room(RoomEvent::Ended(end))));
    }
    window
}

/// A call whose microphone fell back to another device: the stage says so under its header, and the tiles are what is
/// left.
fn stage_notice() -> Window {
    let mut window = call(&["Ada Lovelace", "Grace Hopper", "Μαργαρίτα"]);
    let id = first(&window);
    tell(
        &mut window,
        id,
        PlaceMessage::Call(screens::CallMessage::Notice(
            screens::Subject::Microphone,
            words::Sentence::SoundGone { was: "Headset".into(), now: Some("Desk".into()) },
        )),
    );
    window
}

/// A call, and a confirmation said at the foot of the content area, above the call bar.
fn toast_in_call() -> Window {
    let mut window = call(&["Ada Lovelace", "Grace Hopper"]);
    let id = first(&window);
    window.update(WindowMessage::Pick(id, Pick::Copy), at());
    window.update(WindowMessage::Copied(Ok(())), at());
    window
}

/// The members page, where giving the admin role was refused: the page says so above its list.
fn members_refused() -> Window {
    let mut window = members_page(true);
    let id = first(&window);
    let answer = Err(terms::LinkError::Refused(proto::chatkord_v1::ErrorCode::NotAuthorized));
    tell(&mut window, id, PlaceMessage::Page(screens::PageMessage::RoleSet { name: "Bo".into(), answer }));
    window
}

/// Settings › Voice and video, where the engine said the saved headset was not there.
fn voice_settings_noticed() -> Window {
    let mut window = voice_settings(false);
    let said = words::Sentence::SoundGone { was: "Headset".into(), now: Some("Default".into()) };
    window.update(WindowMessage::Probed(screens::ProbeHeard::Notice(screens::Subject::Microphone, said)), at());
    window
}

/// A device a test picked, known by one word for both its id and its name.
fn picked(name: &str) -> choices::Picked {
    choices::Picked { id: name.into(), label: name.into() }
}

/// Settings › Voice and video, as the headset in use (or, with `away`, the default standing in for a saved microphone
/// that is unplugged), with the microphone loud.
fn voice_settings(away: bool) -> Window {
    let remembered = choices::Remembered {
        startup: None,
        microphone: Some(picked(if away { "Studio microphone" } else { "Headset" })),
        speaker: Some(picked("Headset")),
        next_call: choices::State::default(),
        share: choices::ShareQuality::default(),
        look: choices::Look::default(),
        event_sounds: choices::EventSounds::On,
        message_sounds: choices::MessageSounds::On,
        popups: choices::Popups::On,
        processing: choices::VoiceProcessing::default(),
        camera: choices::CameraSettings::default(),
        language: None,
        auto_update: choices::AutoUpdate::On,
        emoji: choices::EmojiPicks::default(),
    };
    let mut window = listed(voices()).remembering(remembered, std::collections::BTreeMap::new());
    window.update(WindowMessage::OpenDevice(screens::DevicePage::VoiceAndVideo), at());
    let mut heard = sound();
    if away {
        heard.microphone = None;
    }
    window.update(WindowMessage::Probed(screens::ProbeHeard::Sound(heard)), at());
    window.update(WindowMessage::Probed(screens::ProbeHeard::Loudness(-29)), at());
    let cameras = ["Built-in camera", "USB camera"]
        .map(|name| screens::ListedCamera {
            camera: screens::Listed { asked: Some(name.into()), label: name.into() },
            sixty_at: Vec::new(),
        })
        .into();
    window.update(WindowMessage::Probed(screens::ProbeHeard::Cameras(Ok(cameras))), at());
    window
}

/// The profile page of a member, opened from the settings list, with any name `typed` not saved yet.
fn account_named(typed: Option<&str>) -> Window {
    let mut window = listed(voices());
    let id = first(&window);
    tell(&mut window, id, PlaceMessage::Page(screens::PageMessage::OpenAccount(screens::AccountPage::Profile)));
    if let Some(typed) = typed {
        tell(
            &mut window,
            id,
            PlaceMessage::Page(screens::PageMessage::Profile(screens::ProfileMessage::DisplayName(typed.into()))),
        );
    }
    window
}

/// The server would not take the name typed.
fn profile_refused() -> Window {
    let mut window = account_named(Some("Countess"));
    let id = first(&window);
    window.update(WindowMessage::Unsaved(screens::UnsavedMessage::Save), at());
    let refused = terms::LinkError::Refused(proto::chatkord_v1::ErrorCode::InvalidRequest);
    let saved = screens::PageMessage::Saved { form: screens::Form::Profile, answer: Err(refused) };
    tell(&mut window, id, PlaceMessage::Page(saved));
    window
}

/// The account page of a member.
fn account_page() -> Window {
    account_named(None)
}

fn typed(window: &mut Window, field: screens::Field, said: &str) {
    let id = first(window);
    let message = screens::AccountMessage::Typed(field, Secret::new(said.into()));
    tell(window, id, PlaceMessage::Page(screens::PageMessage::Account(message)));
}

/// Change password open, empty or filled in ready to save.
fn password_form(filled: bool) -> Window {
    let mut window = account_page();
    let id = first(&window);
    tell(&mut window, id, PlaceMessage::Page(screens::PageMessage::Account(screens::AccountMessage::Change)));
    if filled {
        typed(&mut window, screens::Field::Current, "evening games with friends");
        typed(&mut window, screens::Field::New, "another correct phrase entirely");
        typed(&mut window, screens::Field::Again, "another correct phrase entirely");
    }
    window
}

/// The server said the current password is not the account's.
fn password_wrong() -> Window {
    let mut window = password_form(true);
    let id = first(&window);
    tell(&mut window, id, PlaceMessage::Page(screens::PageMessage::Account(screens::AccountMessage::Save)));
    let wrong = terms::LinkError::Refused(proto::chatkord_v1::ErrorCode::Unauthenticated);
    tell(&mut window, id, PlaceMessage::Page(screens::PageMessage::PasswordChanged(Err(wrong))));
    window
}

/// Who is in a voice room, by their names: the count a page shows is theirs.
fn occupants(names: &[&str]) -> Vec<screens::Occupant> {
    names
        .iter()
        .map(|name| screens::Occupant {
            user_id: screens::harness::member(&name.to_lowercase()),
            colour: None,
            name: (*name).into(),
            state: choices::State::default(),
            sharing: false,
            camera: false,
            held: false,
            place: proto::rules::Place::BOTTOM,
        })
        .collect()
}

/// The owner over the channels, with two people in the Lounge's call.
fn channels_pane() -> Window {
    let (mut window, id) = owner();
    tell(
        &mut window,
        id,
        PlaceMessage::Lobby(screens::LobbyMessage::Occupancy {
            channel_id: screens::harness::channel_id("b"),
            people: occupants(&["Bo", "Cy"]),
        }),
    );
    window
}

/// Create channel with a name typed (`None`), or a button on the Lounge's row.
fn channel_asked(action: Option<ChannelAction>) -> Window {
    let mut window = channels_pane();
    let id = first(&window);
    match action {
        Some(action) => window.update(WindowMessage::Channel(id, action, screens::harness::channel_id("b")), at()),
        None => {
            window.update(WindowMessage::CreateChannel(id), at());
            window.update(WindowMessage::Dialog(DialogMessage::Named("Movie night".into())), at())
        }
    };
    window
}

/// The server's owner, holding every word, its channels listed and the toast that said so put away.
fn owner() -> (Window, PlaceId) {
    let mut window = listed(voices());
    let id = first(&window);
    let grants = proto::rules::Grant::ALL.into_iter().collect();
    tell(
        &mut window,
        id,
        PlaceMessage::Session(screens::SessionMessage::Standing { place: proto::rules::Place::OWNER, grants }),
    );
    window.update(WindowMessage::Open(id), at());
    (window, id)
}

fn owner_menu() -> Window {
    let (mut window, id) = owner();
    window.update(WindowMessage::Menu(id, MenuFrom::Header), at());
    window
}

/// The invite dialog on its link view: the link is made.
fn inviting() -> Window {
    let (mut window, id) = owner();
    window.update(WindowMessage::Pick(id, Pick::Invite), at());
    link_made(&mut window, id);
    window
}

/// The server's answer to the invite the dialog asked for on opening.
fn link_made(window: &mut Window, id: PlaceId) {
    let invited = terms::Invited { code: Secret::new("Kx7fQ2".repeat(7) + "a"), expires_at: Some(1_793_491_200) };
    tell(window, id, PlaceMessage::Page(screens::PageMessage::Invited(Ok(invited))));
}

/// The invite dialog on its settings view, a note typed.
fn inviting_settings() -> Window {
    let mut window = inviting();
    invite_said(&mut window, InviteMessage::Edit);
    invite_said(&mut window, InviteMessage::Note("for Grace".into()));
    window
}

/// The owner inviting at a server whose roles are read, so the dialog offers the role to give.
fn inviting_with_roles() -> Window {
    let (mut window, id) = owner();
    tell(&mut window, id, PlaceMessage::Server(screens::ServerMessage::RolesListed(Ok(harness::server_roles()))));
    window.update(WindowMessage::Pick(id, Pick::Invite), at());
    link_made(&mut window, id);
    invite_said(&mut window, InviteMessage::Edit);
    window
}

fn invite_said(window: &mut Window, said: InviteMessage) {
    window.update(WindowMessage::Dialog(DialogMessage::Invite(said)), at());
}

/// Custom picked among the people an invite admits, `typed` in its field.
fn invite_custom(typed: &str) -> Window {
    let mut window = inviting_with_roles();
    invite_said(&mut window, InviteMessage::MostUses(screens::MostUses::Custom));
    invite_said(&mut window, InviteMessage::CustomUses(typed.into()));
    window
}

/// The Role field open, the default role taken.
fn invite_role_menu() -> Window {
    let mut window = inviting_with_roles();
    invite_said(&mut window, InviteMessage::Menu(InviteMenu::Role));
    window
}

fn invite_made() -> Window {
    let mut window = inviting_settings();
    let id = first(&window);
    window.update(WindowMessage::Dialog(DialogMessage::Confirm), at());
    link_made(&mut window, id);
    window
}

fn invites_page() -> Window {
    let (mut window, id) = owner();
    window.update(WindowMessage::Pick(id, Pick::Settings), at());
    tell(&mut window, id, PlaceMessage::Page(screens::PageMessage::Settings(Page::Invites)));
    let row = |id: &str, uses, most_uses, expires_at, note: Option<&str>| proto::chatkord_v1::InviteSummary {
        invite_id: id.into(),
        uses,
        most_uses,
        expires_at,
        note: note.map(str::to_string),
        ..Default::default()
    };
    tell(
        &mut window,
        id,
        PlaceMessage::Page(screens::PageMessage::Invites(Ok(vec![
            row("1", 2, Some(5), Some(1_793_491_200), Some("for Grace")),
            row("2", 0, None, None, None),
        ]))),
    );
    window
}

fn delete_asked() -> Window {
    let mut window = invites_page();
    let id = first(&window);
    window.update(WindowMessage::DeleteInvite(id, screens::harness::invite_id("1")), at());
    window
}

fn menu_open() -> Window {
    let mut window = listed(voices());
    let id = first(&window);
    window.update(WindowMessage::Menu(id, MenuFrom::Header), at());
    window
}

fn left_wrong() -> Window {
    let mut window = asked(Pick::Leave);
    let id = first(&window);
    window.update(WindowMessage::Dialog(DialogMessage::Password(Secret::new("not it".into()))), at());
    window.update(WindowMessage::Dialog(DialogMessage::Confirm), at());
    let wrong = terms::LinkError::Refused(proto::chatkord_v1::ErrorCode::Unauthenticated);
    tell(&mut window, id, PlaceMessage::Session(screens::SessionMessage::LeaveAnswered(Err(wrong))));
    window
}

fn owner_leaving() -> Window {
    let (mut window, id) = owner();
    window.update(WindowMessage::Pick(id, Pick::Leave), at());
    window
}

fn member(id: &str, name: &str, owner: bool, admin: bool) -> proto::chatkord_v1::MemberEntry {
    let roles = if admin { vec![ADMIN_ROLE.to_string(), MEMBER_ROLE.into()] } else { vec![MEMBER_ROLE.into()] };
    let grants =
        if admin || owner { proto::rules::Grants::from_iter(proto::rules::Grant::ALL).words() } else { Vec::new() };
    proto::chatkord_v1::MemberEntry {
        user_id: id.into(),
        handle: name.into(),
        display_name: name.into(),
        role_ids: roles,
        place: if owner {
            proto::rules::Place::OWNER
        } else if admin {
            screens::harness::ADMIN_PLACE
        } else {
            proto::rules::Place::BOTTOM
        }
        .wire(),
        grants,
        colour: None,
        banned: false,
    }
}

/// The members page, as the server's owner Ada, or as Ada an admin while mira owns it.
fn members_page(owner: bool) -> Window {
    members_in(Page::Members, owner)
}

/// The members read, `page` open.
fn members_in(page: Page, owner: bool) -> Window {
    let mut window = listed(voices());
    let id = first(&window);
    let grants = proto::rules::Grant::ALL.into_iter().collect();
    let place = if owner { proto::rules::Place::OWNER } else { screens::harness::ADMIN_PLACE };
    tell(&mut window, id, PlaceMessage::Session(screens::SessionMessage::Standing { place, grants }));
    window.update(WindowMessage::Open(id), at());
    tell(&mut window, id, PlaceMessage::Page(screens::PageMessage::Settings(page)));
    let members = vec![
        member("ada", ADA, owner, !owner),
        member("2", "grace", false, true),
        proto::chatkord_v1::MemberEntry { banned: page == Page::Bans, ..member("3", "Bo", false, false) },
        member("4", "mira", !owner, false),
    ];
    harness::roles_listed(&mut window, &Clock(Instant::now()), id);
    tell(&mut window, id, PlaceMessage::Page(screens::PageMessage::MembersListed(Ok(members))));
    window
}

/// The roles page, as the server's owner Ada with the admin role chosen, or as Ada an admin, whose own role is locked.
fn roles_page(owner: bool) -> Window {
    let mut window = listed(voices());
    let id = first(&window);
    let grants = proto::rules::Grant::ALL.into_iter().collect();
    let place = if owner { proto::rules::Place::OWNER } else { screens::harness::ADMIN_PLACE };
    tell(&mut window, id, PlaceMessage::Session(screens::SessionMessage::Standing { place, grants }));
    window.update(WindowMessage::Open(id), at());
    tell(&mut window, id, PlaceMessage::Page(screens::PageMessage::Settings(Page::Roles)));
    harness::roles_listed(&mut window, &Clock(Instant::now()), id);
    let admin = screens::RolesMessage::Choose(screens::harness::role_id(ADMIN_ROLE));
    tell(&mut window, id, PlaceMessage::Page(screens::PageMessage::Roles(admin)));
    window
}

/// The members page with a menu open on Bo's row.
fn member_menu_open(menu: screens::MemberMenu) -> Window {
    let mut window = members_page(true);
    let id = first(&window);
    let open = screens::MembersMessage::Menu(screens::harness::member("3"), menu);
    tell(&mut window, id, PlaceMessage::Page(screens::PageMessage::Members(open)));
    window
}

fn reset_asked() -> Window {
    let mut window = members_page(true);
    let id = first(&window);
    window.update(WindowMessage::Member(id, MemberAction::ResetPassword, screens::harness::member("2")), at());
    window
}

fn reset_done() -> Window {
    let mut window = reset_asked();
    let id = first(&window);
    window.update(WindowMessage::Dialog(DialogMessage::Confirm), at());
    tell(
        &mut window,
        id,
        PlaceMessage::Page(screens::PageMessage::PasswordReset(Ok(Secret::new("river-copper-lamp-42".into())))),
    );
    window
}

/// The transfer's confirmation, asked long enough ago that its countdown is over: a count still running would be
/// drawn at whatever second the drawing reached it.
fn transfer_asked() -> Window {
    let (mut window, id) = owner();
    window.update(WindowMessage::Pick(id, Pick::Settings), at());
    let before = Instant::now().checked_sub(Duration::from_secs(60)).unwrap_or_else(Instant::now);
    for message in [screens::TransferMessage::Pick(screens::harness::member("grace")), screens::TransferMessage::Ask] {
        let message = screens::PageMessage::Overview(screens::OverviewMessage::Transfer(message));
        harness::tell(&mut window, &Clock(before), id, PlaceMessage::Page(message));
    }
    window
}

/// The add dialog, with `typed` looked for (a server in the list, so it is found there).
fn adding(typed: Option<&str>) -> Window {
    let mut window = listed(voices());
    window.update(WindowMessage::Add, at());
    if let Some(typed) = typed {
        let id = window.add_dialog().unwrap().id();
        tell(&mut window, id, PlaceMessage::Session(screens::SessionMessage::Door(Message::Where(typed.into()))));
        tell(&mut window, id, PlaceMessage::Session(screens::SessionMessage::Door(Message::Submit)));
    }
    window
}

#[test]
fn every_state_renders() {
    let out = std::env::var_os("STATES_OUT").map(PathBuf::from);
    if let Some(out) = &out {
        std::fs::create_dir_all(out).unwrap();
    }
    for (name, scheme) in [("dark", Scheme::Dark), ("light", Scheme::Light)] {
        for (at, window) in states().into_iter().enumerate() {
            let drawn = headless::Drawn::new(window, scheme, WINDOW);
            // A second frame lets what the first one laid out settle.
            drawn.draw();
            let pixels = drawn.draw();
            assert!(pixels.windows(2).any(|pair| pair[0] != pair[1]), "state {at} is one flat colour");
            if let Some(out) = &out {
                headless::write(&out.join(format!("app-{name}-{at}.png")), &pixels, WINDOW);
            }
        }
    }
}

const OPENED: &str = "b";

/// The channel `id`'s own window on `page`, its overrides read: Moderators barred from reading, Bo let in.
fn channel_window(id: &str, page: screens::ChannelPage) -> Window {
    let (mut window, owls) = owner();
    harness::people_listed(&mut window, &Clock(Instant::now()), owls);
    harness::roles_listed(&mut window, &Clock(Instant::now()), owls);
    let key = screens::ListKey::Channel(screens::harness::channel_id(id));
    tell(&mut window, owls, PlaceMessage::Page(screens::PageMessage::OpenChannelSettings(key)));
    tell(&mut window, owls, PlaceMessage::Page(screens::PageMessage::ChannelPage(page)));
    if page == screens::ChannelPage::Permissions {
        use proto::chatkord_v1::{ChannelOverwrite, OverwriteState, channel_overwrite::Whom};
        let read = proto::rules::Grant::ChannelRead.word().to_string();
        let mark = |whom, state: OverwriteState| ChannelOverwrite {
            whom: Some(whom),
            word: read.clone(),
            state: state.into(),
        };
        let marks = vec![
            mark(Whom::RoleId(harness::MEMBER_ROLE.into()), OverwriteState::Deny),
            mark(Whom::UserId("bo".into()), OverwriteState::Allow),
        ];
        let told = screens::ServerMessage::Overwrites { channel: screens::harness::channel_id(id), listed: Ok(marks) };
        tell(&mut window, owls, PlaceMessage::Server(told));
    }
    window
}

/// Revoke asked of the banned member on the Bans tab.
fn bans_asked() -> Window {
    let mut window = members_in(Page::Bans, true);
    let id = first(&window);
    window.update(WindowMessage::Member(id, MemberAction::Unban, screens::harness::member("2")), at());
    window
}

/// The Appearance page with its sections' tops measured and the second one in view, its tree beneath its row.
fn section_tree() -> Window {
    let mut window = appearance_page();
    let target = window.settings_target().expect("a page is open");
    let sections: Vec<_> = window.sections_shown(target).iter().map(|section| section.id).collect();
    let mut top = 0.0_f32;
    for id in sections {
        window.update(WindowMessage::Spy(screens::SpyMessage::Top(id, top)), at());
        top += 400.0;
    }
    window.update(WindowMessage::Spy(screens::SpyMessage::Scrolled { by: 380.0, reach: 2000.0, height: 600.0 }), at());
    window
}
