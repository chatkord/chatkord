#![expect(clippy::print_stdout, reason = "an example's output is what it prints")]
#![expect(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    reason = "a developer's tool: a failed step ends the run with its message"
)]
//! Our side of the check of a screen against the design canvas: each screen the table below names, drawn by the
//! software renderer with its words, controls and their boxes, and with `--flows`, where the canvas's clicks lead.

use design::Scheme;
use i_slint_backend_testing::{AccessibleRole, ElementHandle};
use proto::chatkord_v1::{InviteSummary, MemberEntry};
use screens::colour::Message as Picking;
use screens::{
    Channel, DialogMessage, Heard, InviteMessage, Jitter, MemberAction, Message, Moment, Opening, OverviewMessage,
    Page, Person, Pick, PlaceId, PlaceMessage, Report, RoomEvent, Server, Track, Window, WindowMessage,
};
use slint::platform::{Key, PointerEventButton, WindowEvent};
use slint::{LogicalPosition, PhysicalSize, Rgb8Pixel, SharedPixelBuffer, SharedString};
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::time::Instant;
use terms::{Secret, ServerUrl};
use ui::headless;

/// A window's extent in logical pixels, which at scale 1 are its physical ones: the canvas's state frame, below the
/// title bar the OS draws.
#[derive(Clone, Copy)]
struct Size {
    width: u16,
    height: u16,
}

impl Size {
    /// The renderer's whole pixels.
    fn physical(self) -> PhysicalSize {
        PhysicalSize::new(self.width.into(), self.height.into())
    }
}

/// A state of the canvas, as its line of `states.tsv` gives it.
struct State {
    name: String,
    size: Size,
    fixture: String,
}

/// The canvas's states: `state`, `width`, `height` and `fixture` in the tab-separated lines of `file`.
fn canvas_states(file: &Path) -> Vec<State> {
    let text = std::fs::read_to_string(file).expect("the canvas's states.tsv");
    text.lines()
        .map(|line| {
            let mut fields = line.split('\t');
            let mut next = |what: &str| fields.next().unwrap_or_else(|| panic!("{what} missing in {line:?}"));
            let name = next("a state").to_string();
            let width = next("a width").parse().expect("a width in whole pixels");
            let height = next("a height").parse().expect("a height in whole pixels");
            let fixture = next("a fixture").to_string();
            State { name, size: Size { width, height }, fixture }
        })
        .collect()
}

design::listed! {
    /// The scene a state starts from: a window built by the messages a session brings, before the state's own steps.
    #[derive(Clone, Copy, PartialEq, Eq, Debug)]
    enum Fixture {
        /// Signed out and remembering no server: the welcome door.
        Door,
        /// Ada, signed in to Night Owls (host `chat.example.invalid`) and Book club, her account at both, on a Linux
        /// desktop; a member of Night Owls with the default role's words, in the call in Lounge with grace speaking, Bo
        /// muted and mira deafened, reading #general's three messages of 9 December 2026 (grace's, Bo's, mira's);
        /// grace a host, Bo a regular and mira a moderator, all online; Night Owls's emoji and the device's recent
        /// picks listed.
        OwlsLounge,
        /// Ada signed in to both servers as a plain member of Night Owls (the default role's words), not in a call,
        /// with #general open and read through her own last message: the canvas's day of messages (a reply, reactions,
        /// files, a link, formatting), the New line over mira's next; grace, Bo and mira seated in Lounge, the people
        /// as `OwlsLounge`.
        OwlsGeneral,
        /// Night Owls's owner Ada, the scene of `OwlsLounge` with every word held and the standing's toast put away.
        OwlsOwner,
        /// `OwlsLounge` on a machine that remembers a desk microphone it no longer has and the headset's speaker, with
        /// the computer's encoders listed.
        OwlsDevices,
        /// `OwlsLounge` as the build the design's Licenses page states (0.9.0, GPL-3.0-or-later): Night Owls greeted as
        /// 0.9.0 and Book club as 0.8.2, the update check done and found up to date.
        OwlsBuilt,
    }
}

impl Fixture {
    /// The name the canvas's notes give it.
    fn id(self) -> &'static str {
        match self {
            Fixture::Door => "door",
            Fixture::OwlsLounge => "owls.lounge",
            Fixture::OwlsGeneral => "owls.general",
            Fixture::OwlsOwner => "owls.owner",
            Fixture::OwlsDevices => "owls.devices",
            Fixture::OwlsBuilt => "owls.built",
        }
    }

    /// The window of the scene.
    fn window(self) -> Window {
        match self {
            Fixture::Door => welcome(),
            Fixture::OwlsLounge => both(in_lounge_reading),
            Fixture::OwlsGeneral => in_general(),
            Fixture::OwlsOwner => owner(),
            Fixture::OwlsDevices => devices(),
            Fixture::OwlsBuilt => built(),
        }
    }
}

/// A screen the canvas names, reached the way a person reaches it: its fixture, then the steps a person takes.
struct Screen {
    name: &'static str,
    fixture: Fixture,
    then: fn(&mut Window),
    /// What is done to a control once drawn: it needs the drawn window, which a fixture's steps do not have.
    press: Option<Reach>,
}

/// What is done to a control once the window is drawn, by its label and which of those so labelled it is in reading
/// order.
#[derive(Clone, Copy)]
enum Reach {
    /// Pressed, so what it opens hangs where a press puts it.
    Press(&'static str, usize),
    /// The pointer rested on it past a tooltip's delay.
    Point(&'static str, usize),
    /// Pressed with the right button, so its menu hangs at the pointer.
    Menu(&'static str, usize),
    /// The right button pressed at a point where no control is, as on the pane's empty list.
    MenuAt(f32, f32),
}

/// Whether the screens and the canvas's states name each other and the same fixtures: what is wrong, if anything.
fn disagreements(states: &[State]) -> Vec<String> {
    let mut problems = Vec::new();
    for (at, screen) in SCREENS.iter().enumerate() {
        if SCREENS[..at].iter().any(|before| before.name == screen.name) {
            problems.push(format!("{}: a screen twice", screen.name));
        }
    }
    for state in states {
        let screen = SCREENS.iter().find(|screen| screen.name == state.name);
        let not_built = NOT_BUILT.iter().any(|(name, _)| *name == state.name);
        match (screen, not_built) {
            (None, false) => {
                problems.push(format!("{}: a canvas state with no screen and no not-built entry", state.name))
            }
            (Some(_), true) => problems.push(format!("{}: both a screen and not built", state.name)),
            (Some(screen), false) if screen.fixture.id() != state.fixture => problems.push(format!(
                "{}: the canvas's fixture is {}, the screen's is {}",
                state.name,
                state.fixture,
                screen.fixture.id()
            )),
            (Some(_), false) | (None, true) => {}
        }
        if !Fixture::ALL.iter().any(|fixture| fixture.id() == state.fixture) {
            problems.push(format!("{}: the canvas's fixture {} is none of ours", state.name, state.fixture));
        }
    }
    let named = |name: &str| states.iter().any(|state| state.name == name);
    let listed = SCREENS.iter().map(|screen| screen.name).chain(NOT_BUILT.iter().map(|(name, _)| *name));
    problems.extend(listed.filter(|name| !named(name)).map(|name| format!("{name}: not a canvas state")));
    problems
}

const SCREENS: &[Screen] = &[
    Screen { name: "welcome", fixture: Fixture::Door, then: |_| {}, press: None },
    Screen { name: "dialog.invite", fixture: Fixture::OwlsOwner, then: invite_made, press: None },
    Screen {
        name: "dialog.invite.copied",
        fixture: Fixture::OwlsOwner,
        then: |window| {
            invite_made(window);
            invite_said(window, InviteMessage::CopyLink);
        },
        press: None,
    },
    Screen { name: "dialog.invite.settings", fixture: Fixture::OwlsOwner, then: invite_options, press: None },
    Screen { name: "settings.account", fixture: Fixture::OwlsLounge, then: account, press: None },
    Screen { name: "settings.voice", fixture: Fixture::OwlsDevices, then: voice_settings, press: None },
    Screen { name: "settings.appearance", fixture: Fixture::OwlsLounge, then: appearance, press: None },
    Screen { name: "settings.notifications", fixture: Fixture::OwlsLounge, then: notifications, press: None },
    Screen {
        name: "settings.server.overview",
        fixture: Fixture::OwlsOwner,
        then: |window| {
            server_overview(window, None);
            pictured(window);
        },
        press: None,
    },
    Screen {
        name: "settings.server.overview.unsaved",
        fixture: Fixture::OwlsOwner,
        then: |window| {
            server_overview(window, Some("Night Owls Lounge"));
            pictured(window);
        },
        press: None,
    },
    Screen { name: "settings.server.transfer", fixture: Fixture::OwlsOwner, then: server_transfer, press: None },
    Screen { name: "settings.server.about.notice", fixture: Fixture::OwlsOwner, then: notice_about, press: None },
    Screen { name: "settings.server.roles", fixture: Fixture::OwlsOwner, then: role_chosen, press: None },
    Screen {
        name: "settings.server.roles.back",
        fixture: Fixture::OwlsOwner,
        then: role_chosen,
        press: Some(Reach::Press("Back to settings", 0)),
    },
    Screen { name: "settings.server.roles.colour", fixture: Fixture::OwlsOwner, then: role_colour, press: None },
    Screen { name: "settings.server.roles.delete", fixture: Fixture::OwlsOwner, then: role_delete, press: None },
    Screen { name: "settings.server.invites", fixture: Fixture::OwlsOwner, then: server_invites, press: None },
    Screen {
        name: "settings.server.bans",
        fixture: Fixture::OwlsOwner,
        then: |window| members_in(window, Page::Bans),
        press: None,
    },
    Screen {
        name: "settings.server.bans.revoke",
        fixture: Fixture::OwlsOwner,
        then: |window| {
            members_in(window, Page::Bans);
            let owls = owls_of(window);
            window.update(WindowMessage::Member(owls, MemberAction::Unban, screens::harness::member(CYD)), moment());
        },
        press: None,
    },
    Screen {
        name: "settings.server.mobile.list",
        fixture: Fixture::OwlsOwner,
        then: |window| {
            members_in(window, Page::Members);
            window.update(WindowMessage::SettingsList, moment());
        },
        press: None,
    },
    Screen { name: "settings.server.mobile.roles", fixture: Fixture::OwlsOwner, then: server_roles, press: None },
    Screen { name: "settings.server.mobile.role", fixture: Fixture::OwlsOwner, then: role_chosen, press: None },
    Screen {
        name: "settings.channel.overview",
        fixture: Fixture::OwlsOwner,
        then: |window| channel_window(window, "general", Tab::Overview),
        press: None,
    },
    Screen {
        name: "settings.channel.overview.voice",
        fixture: Fixture::OwlsOwner,
        then: |window| channel_window(window, "lounge", Tab::Overview),
        press: None,
    },
    Screen {
        name: "settings.category.overview",
        fixture: Fixture::OwlsOwner,
        then: |window| channel_window(window, "hangouts", Tab::Overview),
        press: None,
    },
    Screen {
        name: "settings.channel.permissions",
        fixture: Fixture::OwlsOwner,
        then: |window| channel_window(window, "general", Tab::Permissions),
        press: None,
    },
    Screen {
        name: "settings.channel.permissions.add",
        fixture: Fixture::OwlsOwner,
        then: |window| channel_window(window, "general", Tab::Adding),
        press: None,
    },
    Screen {
        name: "settings.channel.mobile.overrides",
        fixture: Fixture::OwlsOwner,
        then: |window| channel_window(window, "general", Tab::Overrides),
        press: None,
    },
    Screen {
        name: "settings.channel.mobile.override",
        fixture: Fixture::OwlsOwner,
        then: |window| channel_window(window, "general", Tab::Permissions),
        press: None,
    },
    Screen {
        name: "settings.channel.invites",
        fixture: Fixture::OwlsOwner,
        then: |window| channel_window(window, "general", Tab::Invites),
        press: None,
    },
    Screen {
        name: "settings.channel.webhooks",
        fixture: Fixture::OwlsOwner,
        then: |window| channel_window(window, "general", Tab::Webhooks),
        press: None,
    },
    Screen {
        name: "settings.channel.delete",
        fixture: Fixture::OwlsOwner,
        then: |window| channel_window(window, "general", Tab::Deleting),
        press: None,
    },
    Screen { name: "settings.tree", fixture: Fixture::OwlsLounge, then: section_tree, press: None },
    Screen { name: "settings.profile", fixture: Fixture::OwlsLounge, then: profile, press: None },
    Screen { name: "settings.profile.unsaved", fixture: Fixture::OwlsLounge, then: profile_typed, press: None },
    Screen { name: "settings.mobile.profile", fixture: Fixture::OwlsLounge, then: profile, press: None },
    Screen {
        name: "settings.mobile.list",
        fixture: Fixture::OwlsLounge,
        then: |window| {
            profile(window);
            window.update(WindowMessage::SettingsList, moment());
        },
        press: None,
    },
    Screen { name: "settings.mobile.appearance", fixture: Fixture::OwlsLounge, then: appearance, press: None },
    Screen { name: "settings.signout", fixture: Fixture::OwlsLounge, then: account_signing_out, press: None },
    Screen {
        name: "settings.themes",
        fixture: Fixture::OwlsLounge,
        then: |window| device_page(window, screens::DevicePage::Themes),
        press: None,
    },
    Screen {
        name: "settings.chat",
        fixture: Fixture::OwlsLounge,
        then: |window| device_page(window, screens::DevicePage::Chat),
        press: None,
    },
    Screen {
        name: "settings.voice.video",
        fixture: Fixture::OwlsDevices,
        then: voice_video,
        press: Some(Reach::Press("Video", 0)),
    },
    Screen {
        name: "settings.accessibility",
        fixture: Fixture::OwlsLounge,
        then: |window| device_page(window, screens::DevicePage::Accessibility),
        press: None,
    },
    Screen {
        name: "settings.language",
        fixture: Fixture::OwlsLounge,
        then: |window| device_page(window, screens::DevicePage::Language),
        press: None,
    },
    Screen {
        name: "settings.advanced",
        fixture: Fixture::OwlsBuilt,
        then: |window| device_page(window, screens::DevicePage::Advanced),
        press: None,
    },
    Screen {
        name: "settings.search.focused",
        fixture: Fixture::OwlsLounge,
        then: notifications,
        press: Some(Reach::Press("Search settings", 0)),
    },
    Screen {
        name: "settings.search.results",
        fixture: Fixture::OwlsLounge,
        then: |window| settings_searched(window, "sound"),
        press: None,
    },
    Screen {
        name: "settings.search.empty",
        fixture: Fixture::OwlsLounge,
        then: |window| settings_searched(window, "zebra"),
        press: None,
    },
    Screen { name: "settings.step.700x800", fixture: Fixture::OwlsLounge, then: notifications, press: None },
    Screen { name: "settings.step.1280x800", fixture: Fixture::OwlsLounge, then: notifications, press: None },
    Screen { name: "settings.step.1440x900", fixture: Fixture::OwlsLounge, then: notifications, press: None },
    Screen { name: "settings.step.1920x1080", fixture: Fixture::OwlsLounge, then: notifications, press: None },
    Screen { name: "settings.linux", fixture: Fixture::OwlsLounge, then: startup, press: None },
    Screen { name: "settings.licenses", fixture: Fixture::OwlsBuilt, then: licences, press: None },
    Screen { name: "app", fixture: Fixture::OwlsLounge, then: |_| {}, press: None },
    Screen { name: "card.person", fixture: Fixture::OwlsGeneral, then: grace_card, press: None },
    Screen { name: "card.person.nobanner", fixture: Fixture::OwlsGeneral, then: bo_card_bare, press: None },
    Screen { name: "card.person.own", fixture: Fixture::OwlsGeneral, then: own_card, press: None },
    Screen { name: "card.person.noroles", fixture: Fixture::OwlsGeneral, then: sam_card, press: None },
    Screen {
        name: "header.topic",
        fixture: Fixture::OwlsGeneral,
        then: |window| topic(window, SHORT_TOPIC),
        press: None,
    },
    Screen {
        name: "header.topic.long",
        fixture: Fixture::OwlsGeneral,
        then: |window| topic(window, LONG_TOPIC),
        press: None,
    },
    Screen { name: "header.search.typed", fixture: Fixture::OwlsGeneral, then: search_typed, press: None },
    Screen {
        name: "header.search.suggest",
        fixture: Fixture::OwlsGeneral,
        then: search_suggested,
        press: Some(Reach::Press(SEARCH_FIELD, 0)),
    },
    Screen {
        name: "header.search.recent",
        fixture: Fixture::OwlsGeneral,
        then: search_recalled,
        press: Some(Reach::Press(SEARCH_FIELD, 0)),
    },
    Screen { name: "header.search.results", fixture: Fixture::OwlsGeneral, then: search_found, press: None },
    Screen { name: "header.narrow", fixture: Fixture::OwlsGeneral, then: |_| {}, press: None },
    Screen { name: "header.mobile", fixture: Fixture::OwlsGeneral, then: |_| {}, press: None },
    Screen {
        name: "header.more",
        fixture: Fixture::OwlsGeneral,
        then: |_| {},
        press: Some(Reach::Press("More options", 0)),
    },
    Screen { name: "dialog.topic", fixture: Fixture::OwlsGeneral, then: topic_opened, press: None },
    Screen {
        name: "chat.link.masked",
        fixture: Fixture::OwlsGeneral,
        then: rules_masked,
        press: Some(Reach::Point(RULES_SHOWN, 0)),
    },
    Screen { name: "messages.link.bracketed", fixture: Fixture::OwlsGeneral, then: links_bracketed, press: None },
    Screen { name: "chat.reactions", fixture: Fixture::OwlsGeneral, then: reactions_chips, press: None },
    Screen { name: "chat.reactions.mobile", fixture: Fixture::OwlsGeneral, then: reactions_chips, press: None },
    Screen { name: "dialog.link", fixture: Fixture::OwlsGeneral, then: rules_link_pressed, press: None },
    Screen { name: "dialog.profile", fixture: Fixture::OwlsGeneral, then: grace_profile, press: None },
    Screen {
        name: "dialog.profile.note",
        fixture: Fixture::OwlsGeneral,
        then: grace_profile_noted,
        press: Some(Reach::Press("Note", 0)),
    },
    Screen { name: "dialog.profile.more", fixture: Fixture::OwlsGeneral, then: grace_profile_more, press: None },
    Screen { name: "sheet.profile.mobile", fixture: Fixture::OwlsGeneral, then: grace_card, press: None },
    Screen { name: "sheet.note.mobile", fixture: Fixture::OwlsGeneral, then: grace_note_sheet, press: None },
    Screen { name: "sheet.channel.mobile", fixture: Fixture::OwlsGeneral, then: channel_sheet, press: None },
    Screen { name: "sheet.channel.mobile.pins", fixture: Fixture::OwlsGeneral, then: channel_sheet_pins, press: None },
    Screen { name: "sheet.conversation.mobile", fixture: Fixture::OwlsGeneral, then: conversation_sheet, press: None },
    Screen { name: "sheet.search.mobile", fixture: Fixture::OwlsGeneral, then: search_sheet, press: None },
    Screen {
        name: "sheet.search.mobile.results",
        fixture: Fixture::OwlsGeneral,
        then: search_sheet_found,
        press: None,
    },
    Screen {
        name: "dialog.crop.avatar",
        fixture: Fixture::OwlsLounge,
        then: |window| cropping_profile(window, false),
        press: None,
    },
    Screen {
        name: "dialog.crop.banner.profile",
        fixture: Fixture::OwlsLounge,
        then: |window| cropping_profile(window, true),
        press: None,
    },
    Screen {
        name: "dialog.crop.banner.server",
        fixture: Fixture::OwlsOwner,
        then: |window| cropping_server(window, true),
        press: None,
    },
    Screen {
        name: "dialog.crop.mobile",
        fixture: Fixture::OwlsOwner,
        then: |window| cropping_server(window, false),
        press: None,
    },
    Screen { name: "rail.home", fixture: Fixture::OwlsLounge, then: home_opened, press: None },
    Screen { name: "rail.home.unread", fixture: Fixture::OwlsLounge, then: home_unread, press: None },
    Screen { name: "header.search.dm", fixture: Fixture::OwlsLounge, then: home_searched, press: None },
    Screen {
        name: "rail.hover",
        fixture: Fixture::OwlsLounge,
        then: |_| {},
        press: Some(Reach::Point("Night Owls, selected, voice activity", 0)),
    },
    Screen { name: "rail.newpill", fixture: Fixture::OwlsLounge, then: more_servers, press: None },
    Screen { name: "rail.folders", fixture: Fixture::OwlsGeneral, then: |window| clubs(window, false), press: None },
    Screen {
        name: "rail.folders.open",
        fixture: Fixture::OwlsGeneral,
        then: |window| clubs(window, true),
        press: None,
    },
    Screen {
        name: "rail.folders.menu",
        fixture: Fixture::OwlsGeneral,
        then: |window| {
            clubs(window, false);
            window.update(WindowMessage::FolderMenu(clubs_folder(window)), moment());
        },
        press: None,
    },
    Screen {
        name: "rail.folders.settings",
        fixture: Fixture::OwlsGeneral,
        then: |window| {
            clubs(window, false);
            let folder = clubs_folder(window);
            window.update(WindowMessage::FolderMenu(folder), moment());
            window.update(WindowMessage::FolderPick(screens::FolderPick::Settings), moment());
            window.update(WindowMessage::Dialog(screens::DialogMessage::Named("Clubs".into())), moment());
        },
        press: None,
    },
    Screen {
        name: "pane.menu.category",
        fixture: Fixture::OwlsOwner,
        then: |_| {},
        press: Some(Reach::Menu("Hangouts", 0)),
    },
    Screen {
        name: "pane.menu.list",
        fixture: Fixture::OwlsOwner,
        then: keeping_the_view,
        press: Some(Reach::MenuAt(240.0, 560.0)),
    },
    Screen { name: "dialog.duplicate", fixture: Fixture::OwlsOwner, then: duplicate_general, press: None },
    Screen { name: "pane.voice.limits", fixture: Fixture::OwlsGeneral, then: voice_limits, press: None },
    Screen { name: "pane.newpills", fixture: Fixture::OwlsGeneral, then: many_projects, press: None },
    Screen { name: "panel.call", fixture: Fixture::OwlsLounge, then: muted, press: None },
    Screen { name: "panel.connecting", fixture: Fixture::OwlsLounge, then: joining_again, press: None },
    Screen { name: "panel.failed", fixture: Fixture::OwlsGeneral, then: join_failed, press: None },
    Screen { name: "notice", fixture: Fixture::OwlsGeneral, then: notice_shown, press: None },
    Screen { name: "notice.mobile", fixture: Fixture::OwlsGeneral, then: notice_shown, press: None },
    Screen {
        name: "popover.own.status",
        fixture: Fixture::OwlsGeneral,
        then: own_card_unset,
        press: Some(Reach::Press("Online", 0)),
    },
    Screen { name: "dialog.customstatus", fixture: Fixture::OwlsGeneral, then: custom_status_dialog, press: None },
    Screen { name: "mobile.bottombar", fixture: Fixture::OwlsLounge, then: bottom_bar_shown, press: None },
    Screen { name: "mobile.you", fixture: Fixture::OwlsGeneral, then: you_page, press: None },
];

/// Screens of the canvas not built yet, said instead of compared.
const NOT_BUILT: &[(&str, &str)] = &[];

const CHAT: &str = "chat.example.invalid";
const BOOKS: &str = "books.example.invalid";
const GARDEN: &str = "garden.example.invalid";
const ADA: &str = "Ada";
const INTEGRATED_CAMERA: &str = "Integrated Camera";
/// This account's own id, as the server names it in a room.
const ME: &str = "ada";
/// The canvas's invites end on 1 November.
const UNTIL: i64 = 1_793_491_200;

/// A server as the canvas has it: named, coloured as it picked (none is Chatkord's), and serving its identity.
fn server(host: &str, name: &str, colour: Option<&str>) -> Server {
    let url = ServerUrl::parse(&format!("wss://{host}/v1")).unwrap();
    let colour = colour.map(|colour| proto::rules::Colour::parse(colour).unwrap());
    Server { url, name: Some(name.into()), colour, picture: None }
}

fn night_owls() -> Server {
    server(CHAT, "Night Owls", None)
}

fn book_club() -> Server {
    server(BOOKS, "Book club", Some("#E0457B"))
}

fn plant_swap() -> Server {
    server(GARDEN, "Plant swap", Some("#2FA36B"))
}

fn moment() -> Moment {
    Moment { now: Instant::now(), jitter: Jitter::from_bits(1 << 63), nonce: terms::Nonce::new([7; 16]), wall: TODAY }
}

fn at(window: &mut Window, id: PlaceId, message: PlaceMessage) {
    window.update(WindowMessage::At(id, message), moment());
}

fn welcome() -> Window {
    Window::launch(Vec::new(), None, Instant::now()).0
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

/// `listed` with a new server's two categories, Text Channels and Voice Channels, holding the channels of their kind.
fn in_first_categories(mut listed: screens::ChannelList) -> screens::ChannelList {
    let category = |id: &str, name: &str, position| screens::Category {
        id: terms::CategoryId::parse(id).expect("an id"),
        name: name.into(),
        position,
    };
    listed.categories = vec![category("text", "Text Channels", 0), category("voice", "Voice Channels", 1)];
    let text = listed.text.iter().map(|channel| (channel.id.clone(), "text"));
    let voice = listed.voice.iter().map(|channel| (channel.id.clone(), "voice"));
    for (position, (id, category)) in (0..).zip(text.chain(voice).collect::<Vec<_>>()) {
        let category = terms::CategoryId::parse(category).expect("an id");
        listed.placed.insert(id, screens::Placement { category: Some(category), position });
    }
    listed
}

/// The canvas's voice channels of each server.
fn channels_of(server: &Server) -> screens::ChannelList {
    if server.url == book_club().url {
        let text = |name: &str| screens::TextChannel {
            id: screens::harness::channel_id(name),
            name: name.into(),
            timeline: screens::harness::general_timeline(),
            revision: 0,
            topic: None,
        };
        in_first_categories(screens::ChannelList {
            text: vec![text("general"), text("reading-list")],
            voice: vec![channel("reading", "Reading room")],
            ..screens::ChannelList::default()
        })
    } else if server.url == plant_swap().url {
        let text = |id: &str| screens::TextChannel {
            id: screens::harness::channel_id(id),
            name: id.into(),
            timeline: screens::harness::general_timeline(),
            revision: 0,
            topic: None,
        };
        in_first_categories(screens::ChannelList {
            text: vec![text("general"), text("swaps")],
            voice: vec![channel("shed", "Potting shed")],
            ..screens::ChannelList::default()
        })
    } else {
        let text = |id: &str| screens::TextChannel {
            id: screens::harness::channel_id(id),
            name: id.into(),
            timeline: screens::harness::general_timeline(),
            revision: 0,
            topic: None,
        };
        let category = |id: &str, name: &str, position| screens::Category {
            id: terms::CategoryId::parse(id).expect("an id"),
            name: name.into(),
            position,
        };
        let placed = |category: &str, position| screens::Placement {
            category: Some(terms::CategoryId::parse(category).expect("an id")),
            position,
        };
        let placed = [
            ("general", placed("hangouts", 0)),
            ("clips", placed("hangouts", 1)),
            ("ideas", placed("hangouts", 2)),
            ("lounge", placed("hangouts", 3)),
            ("corner", placed("hangouts", 4)),
            ("game-night", placed("projects", 0)),
        ]
        .into_iter()
        .map(|(id, placed)| (screens::harness::channel_id(id), placed))
        .collect();
        screens::ChannelList {
            text: vec![text("general"), text("clips"), text("ideas"), text("game-night")],
            voice: vec![channel("lounge", "Lounge"), channel("corner", "Quiet corner")],
            categories: vec![category("hangouts", "Hangouts", 0), category("projects", "Projects", 1)],
            placed,
            ..screens::ChannelList::default()
        }
    }
}

/// `list` with #staff, the canvas's one private channel, in Projects: the only place it joins the list.
fn with_staff(mut list: screens::ChannelList) -> screens::ChannelList {
    let id = screens::harness::channel_id("staff");
    list.text.push(screens::TextChannel {
        id: id.clone(),
        name: "staff".into(),
        timeline: screens::harness::general_timeline(),
        revision: 0,
        topic: None,
    });
    let category = terms::CategoryId::parse("projects").expect("an id");
    list.placed.insert(id.clone(), screens::Placement { category: Some(category), position: 1 });
    list.private.insert(id);
    list
}

/// The server telling Night Owls's account where it stands and that it holds `grants`, then the list it reads again
/// from there (the owner's holds #staff, whose overwrites bind everyone else) with the same words in each channel.
fn now_holding(window: &mut Window, owls: PlaceId, place: proto::rules::Place, grants: proto::rules::Grants) {
    at(window, owls, PlaceMessage::Session(screens::SessionMessage::Standing { place, grants }));
    let mut listed = channels_of(&night_owls());
    if place == proto::rules::Place::OWNER {
        listed = with_staff(listed);
        at(window, owls, PlaceMessage::Lobby(screens::LobbyMessage::Channels(Ok(Box::new(listed.clone())))));
    }
    let ids = listed.text.into_iter().map(|channel| channel.id).chain(listed.voice.into_iter().map(|c| c.id));
    for channel_id in ids {
        let standing = screens::ChannelStanding { grants, read: 0, unread: 0, mentions: 0 };
        at(window, owls, PlaceMessage::Lobby(screens::LobbyMessage::Standing { channel_id, standing }));
    }
}

fn flow(report: Report) -> PlaceMessage {
    PlaceMessage::Session(screens::SessionMessage::Door(Message::Reported(Heard::Flow(report))))
}

fn token() -> Report {
    Report::TokenLoaded(Some(Secret::new("t".into())))
}

/// Night Owls and Book club remembered with Ada's account, Night Owls signed in and open, on a Linux desktop, as the
/// canvas draws it (Startup and window is a page there); `books` does the rest.
fn both(books: fn(&mut Window)) -> Window {
    both_listing(books, channels_of(&night_owls()))
}

/// Both servers, Night Owls listing `listed`, after `books`.
fn both_listing(books: fn(&mut Window), listed: screens::ChannelList) -> Window {
    remembering(Vec::new(), books, listed)
}

/// Both servers and `more` after them, each signed in, after `books`.
fn with_more(books: fn(&mut Window), more: Vec<Server>) -> Window {
    with_more_listing(books, more, channels_of(&night_owls()))
}

/// Both servers and `more` after them, each signed in, Night Owls listing `listed`, after `books`.
fn with_more_listing(books: fn(&mut Window), more: Vec<Server>, listed: screens::ChannelList) -> Window {
    let mut window = remembering(more.clone(), books, listed);
    for server in more {
        let Some(id) = window.places().iter().find(|place| place.server().url == server.url).map(screens::Place::id)
        else {
            continue;
        };
        at(&mut window, id, flow(token()));
        at(&mut window, id, flow(Report::Accepted { token: None, named: None, standing: ada_standing() }));
        at(&mut window, id, PlaceMessage::Lobby(screens::LobbyMessage::Channels(Ok(Box::new(channels_of(&server))))));
    }
    window
}

/// Night Owls, Book club and `more` remembered with Ada's account, Night Owls listing `listed`, after `books`.
fn remembering(more: Vec<Server>, books: fn(&mut Window), listed: screens::ChannelList) -> Window {
    let mut rows = vec![Opening::Account(night_owls(), ME.into()), Opening::Account(book_club(), ME.into())];
    rows.extend(more.into_iter().map(|server| Opening::Account(server, ME.into())));
    let (window, _) = Window::launch(rows, None, Instant::now());
    // The emoji this device picked lately, as the canvas's picker lists them.
    let owl = screens::chat::ReactionEmoji::Custom(emoji_id("owlwave"));
    let recent = ["👍", "🎲", "😂", "🎉", "❤️"].map(unicode).into_iter().chain([owl]);
    let linux = choices::Remembered {
        startup: Some(choices::Startup::default()),
        emoji: choices::EmojiPicks::new(recent, screens::chat::emoji::SkinTone::Default),
        ..choices::Remembered::default()
    };
    let mut window = window.remembering(linux, std::collections::BTreeMap::new()).built_as(screens::harness::BUILD);
    let system = screens::SystemSaid {
        name: "Fedora Linux 44".into(),
        version: "6.19.0".into(),
        arch: "x86_64".into(),
        os: screens::Os::Linux,
    };
    window.update(WindowMessage::System(system), moment());
    window.update(WindowMessage::TrayShown(choices::Tray::Shown), moment());
    let owls = window.places()[0].id();
    at(&mut window, owls, flow(token()));
    let standing = ada_standing();
    at(&mut window, owls, flow(Report::Accepted { token: None, named: None, standing }));
    at(&mut window, owls, PlaceMessage::Lobby(screens::LobbyMessage::Channels(Ok(Box::new(listed)))));
    serves(&mut window, owls);
    greeted_build(&mut window, owls, "0.9.0");
    emoji_listed(&mut window, owls, server_emoji_list());
    people(&mut window, owls, &[HOSTS_ROLE]);
    books(&mut window);
    window
}

/// The canvas's roles and its people: Ada, grace holding `grace`, Bo a regular and mira a moderator, all online.
fn people(window: &mut Window, owls: PlaceId, grace: &[&str]) {
    at(window, owls, PlaceMessage::Server(screens::ServerMessage::RolesListed(Ok(roles()))));
    // A page is taken while the members are being read, as they are at each sign-in.
    if window.places()[0].directory().person(&screens::harness::member(ME)).is_none() {
        let held: [(&str, &[&str]); 3] = [("grace", &[HOSTS_ROLE]), ("bo", &[REGULARS_ROLE]), ("mira", &[MODS_ROLE])];
        let clock = screens::harness::Clock(Instant::now());
        screens::harness::people_listed_as(window, &clock, owls, proto::status::Shown::Online, &held);
        for who in ["grace", "bo"] {
            let user_id = screens::harness::member(who);
            let roles = held.iter().filter(|(holder, _)| *holder == who).flat_map(|(_, roles)| roles.iter());
            let person = screens::Named {
                name: if who == "bo" { "Bo".into() } else { who.into() },
                colour: None,
                roles: roles.map(|role| screens::harness::role_id(role)).collect(),
                picture: None,
            };
            at(window, owls, PlaceMessage::People(screens::PeopleMessage::Arrived { user_id, person }));
        }
        let arrived = screens::PeopleMessage::Arrived { user_id: screens::harness::member(ME), person: ada() };
        at(window, owls, PlaceMessage::People(arrived));
    }
    let roles = grace.iter().map(|role| screens::harness::role_id(role)).collect();
    let held = screens::PeopleMessage::Roles { user_id: screens::harness::member("grace"), roles };
    at(window, owls, PlaceMessage::People(held));
}

/// Ada as every fixture names her: her picked colour, no roles and no picture.
fn ada() -> screens::Named {
    let colour = proto::rules::Colour::parse(ADA_ACCENT).ok();
    screens::Named { name: ADA.into(), colour, roles: Vec::new(), picture: None }
}

/// Each of `who` named and shown online, as the server tells of members who joined after the listing was read.
fn arrive(window: &mut Window, owls: PlaceId, who: Vec<(&str, screens::Named)>) {
    let mut shown = Vec::with_capacity(who.len());
    for (user_id, person) in who {
        let user_id = screens::harness::member(user_id);
        shown.push((user_id.clone(), proto::status::Shown::Online.into()));
        at(window, owls, PlaceMessage::People(screens::PeopleMessage::Arrived { user_id, person }));
    }
    at(window, owls, PlaceMessage::People(screens::PeopleMessage::Presence { generation: 2, shown }));
}

/// Today on the canvas, 9 December 2026, at its midnight in UTC.
const TODAY: i64 = 1_796_774_400;

fn said(place: u64, author: &str, at: i64, body: &str) -> screens::chat::Message {
    screens::chat::Message {
        id: screens::chat::MessageId::parse(&format!("m{place}")).expect("an id"),
        author: screens::chat::Author::Member(screens::harness::member(author)),
        place,
        revision: place,
        body: Some(screens::chat::Body::plain(body)),
        created_at: at,
        edited_at: None,
        attachments: Vec::new(),
        reply: None,
        mention_author: false,
        reactions: Vec::new(),
        mine: Vec::new(),
        pinned_at: None,
        thread: None,
        preview: None,
    }
}

fn tonight(hour: i64, minute: i64) -> i64 {
    TODAY + hour * 3_600 + minute * 60
}

/// A message whose body carries `marks`, each on the first place its text stands, in the text's order.
fn marked(
    place: u64,
    author: &str,
    at: i64,
    text: &str,
    marks: &[(&str, screens::chat::MarkKind)],
) -> screens::chat::Message {
    let marks = marks
        .iter()
        .map(|(needle, kind)| {
            let at = text.find(needle).expect("in the text");
            let start = text.char_indices().take_while(|(index, _)| *index < at).count();
            screens::chat::Mark { range: start..start + needle.chars().count(), kind: kind.clone() }
        })
        .collect();
    let mut message = said(place, author, at, text);
    message.body = Some(screens::chat::Body::new(text, marks).expect("marks in the text"));
    message
}

fn unicode(emoji: &str) -> screens::chat::ReactionEmoji {
    screens::chat::ReactionEmoji::Unicode(emoji.into())
}

fn custom(name: &str) -> screens::chat::MarkKind {
    screens::chat::MarkKind::CustomEmoji(emoji_id(name))
}

const RULES_LINK: &str = "https://games.example.invalid/rules";

/// Bo's map pack, written `<…>` in the canvas's `messages.link.bracketed`, and Ada's old rules page after it.
const MAPS_LINK: &str = "https://maps.example.invalid/pack-2";
const OLD_LINK: &str = "https://games.example.invalid/old-rules";

/// The canvas's #general: Monday's and yesterday's ends, then tonight's runs, with a pin on each of two days, the
/// reactions on grace's question (this account's the thumb) and mira's reply to Bo.
fn general() -> Vec<screens::chat::Message> {
    use screens::chat::{MarkKind, Reaction, ReactionEmoji, Reply};
    let monday = |hour: i64, minute| tonight(hour - 72, minute);
    let yesterday = |hour: i64, minute| tonight(hour - 24, minute);
    let reaction = |emoji, count| Reaction { emoji, count };
    let mut night =
        said(1, "grace", monday(19, 30), "Game night is **Saturdays at 20:00**. Bring snacks, not spoilers.");
    night.pinned_at = Some(monday(19, 31));
    let mut spare = said(3, "mira", monday(19, 42), "I do, I'll bring it Saturday");
    spare.reactions = vec![reaction(unicode("🙏"), 1)];
    let mut later = said(9, "grace", tonight(21, 2), "anyone up for a game later?");
    later.reactions = vec![
        reaction(unicode("👍"), 3),
        reaction(unicode("🎲"), 1),
        reaction(unicode("😂"), 2),
        reaction(ReactionEmoji::Custom(emoji_id("owlwave")), 2),
    ];
    later.mine = vec![unicode("👍")];
    let rules = format!("rules for the new one: {RULES_LINK}");
    let mut edited = marked(11, "bo", tonight(21, 6), &rules, &[(RULES_LINK, MarkKind::Link)]);
    edited.edited_at = Some(tonight(21, 8));
    edited.pinned_at = Some(tonight(21, 8));
    let mut eating = said(15, "mira", tonight(21, 13), "ten minutes is fine, still eating");
    eating.reply = Some(Reply { id: message_id(10), place: 10 });
    let game_night = MarkKind::Channel(screens::harness::channel_id("game-night"));
    let regulars = MarkKind::Role(screens::harness::role_id(REGULARS_ROLE));
    let ada = MarkKind::Mention(screens::harness::member(ME));
    vec![
        night,
        said(2, "bo", monday(19, 41), "who has the spare controller?"),
        spare,
        said(4, "mira", monday(19, 43), "it needs new batteries though"),
        said(5, "bo", monday(19, 58), "let's try the co-op one next time"),
        said(6, "mira", yesterday(22, 40), "night all, same time tomorrow?"),
        marked(
            7,
            "mira",
            yesterday(22, 41),
            "I'll bring the new map pack, more in #game-night",
            &[("#game-night", game_night)],
        ),
        marked(8, "grace", tonight(20, 58), "who's around tonight? @Regulars", &[("@Regulars", regulars)]),
        later,
        said(10, "bo", tonight(21, 5), "yes! give me ten minutes"),
        edited,
        said(12, ME, tonight(21, 9), "I'm in. Lounge in *five*?"),
        marked(13, ME, tonight(21, 10), "bringing snacks :pizza:", &[(":pizza:", custom("pizza"))]),
        said(14, "mira", tonight(21, 12), "I can hear the game too"),
        eating,
        marked(16, "grace", tonight(21, 14), "@Ada can you open the Lounge?", &[("@Ada", ada)]),
    ]
}

/// What the canvas's default role holds, as a new server's default role does: its channels' words, voice and sharing.
fn member_words() -> proto::rules::Grants {
    use proto::rules::Grant::{
        AddReactions, AttachFiles, ChannelRead, SendMessage, ShareCamera, ShareScreen, StartVoice,
    };
    [ChannelRead, SendMessage, AddReactions, AttachFiles, StartVoice, ShareScreen, ShareCamera].into_iter().collect()
}

/// `Fixture::OwlsGeneral`: #general open, read through Ada's own last message, so the New line stands over mira's next.
fn in_general() -> Window {
    in_general_with(Vec::new())
}

/// `in_general` with `more` servers remembered and signed in after Book club.
fn in_general_with(more: Vec<Server>) -> Window {
    let channel_id = screens::harness::channel_id("general");
    let messages = general();
    let read = 13;
    // The read mark comes in the channel list, as the server sends it, so #general opening first counts it.
    let mut listed = channels_of(&night_owls());
    let unread = messages.iter().filter(|message| message.place > read).count();
    let standing = listed.standings.entry(channel_id.clone()).or_default();
    standing.read = read;
    standing.unread = u32::try_from(unread).expect("a count");
    let mut window = with_more_listing(books_signed_in, more, listed);
    let owls = owls_of(&window);
    window.update(WindowMessage::Zone(screens::chat::TimeZone::UTC), moment());
    window.update(WindowMessage::Today(screens::chat::Date::constant(2026, 12, 9)), moment());
    now_holding(&mut window, owls, proto::rules::Place::BOTTOM, member_words());
    lounge_seated(&mut window, owls);
    at(&mut window, owls, PlaceMessage::Discussion(screens::DiscussionMessage::Open(channel_id)));
    let page = screens::chat::Page { messages, older: false, newer: false, revision: 100 };
    let first =
        screens::DiscussionMessage::Page { timeline: screens::harness::general_timeline(), end: None, page: Ok(page) };
    at(&mut window, owls, PlaceMessage::Discussion(first));
    // Looked at in a focused window, the channel is read: its row in the list is plain again.
    window.update(WindowMessage::Focused, moment());
    window
}

/// The canvas's `chat.reactions` as it ships: grace's question with four chips (one this account's), Bo's fifteen
/// wrapping onto a second line (two of them this account's), and Ada's reply with two, all at rest: a still
/// drawing has no pointer and no key, so the hovers and the focus live in the state board and the suite's
/// `chips_are_the_reference` previews.
fn reactions_chips(window: &mut Window) {
    use screens::chat::ReactionEmoji;
    let owls = owls_of(window);
    let reaction = |emoji, count| screens::chat::Reaction { emoji, count };
    let owlwave = || reaction(ReactionEmoji::Custom(emoji_id("owlwave")), 2);
    let mut grace = said(9, "grace", tonight(20, 58), "anyone up for a game later?");
    grace.reactions =
        vec![reaction(unicode("👍"), 3), reaction(unicode("🎲"), 1), owlwave(), reaction(unicode("😂"), 2)];
    grace.mine = vec![unicode("👍")];
    let mut bo = said(10, "bo", tonight(21, 5), "yes! give me ten minutes, I am still at the shop picking up snacks");
    bo.reactions = vec![
        reaction(unicode("😀"), 1),
        reaction(unicode("😄"), 4),
        owlwave(),
        reaction(unicode("😭"), 1),
        reaction(unicode("🔥"), 1),
        reaction(ReactionEmoji::Custom(emoji_id("pizza")), 12),
        reaction(unicode("🎉"), 3),
        reaction(unicode("👌"), 1),
        reaction(ReactionEmoji::Custom(emoji_id("tomato")), 2),
        reaction(unicode("🎲"), 1),
        reaction(unicode("👀"), 1),
        reaction(ReactionEmoji::Custom(emoji_id("night")), 2),
        reaction(unicode("🦉"), 1),
        reaction(unicode("💤"), 1),
        reaction(unicode("❤️"), 1234),
    ];
    bo.mine = vec![ReactionEmoji::Custom(emoji_id("owlwave")), ReactionEmoji::Custom(emoji_id("night"))];
    let mut ada = said(12, ME, tonight(21, 9), "I'm in. Lounge in five?");
    ada.reactions = vec![reaction(unicode("🦉"), 2), reaction(unicode("👌"), 1)];
    let page = screens::chat::Page { messages: vec![grace, bo, ada], older: false, newer: false, revision: 100 };
    let page =
        screens::DiscussionMessage::Page { timeline: screens::harness::general_timeline(), end: None, page: Ok(page) };
    at(window, owls, PlaceMessage::Discussion(page));
}

/// `Fixture::OwlsOwner`: Night Owls's owner Ada holding every word, the toast that standing brings put away.
fn owner() -> Window {
    let mut window = both(in_lounge_reading);
    let owls = owls_of(&window);
    now_holding(&mut window, owls, proto::rules::Place::OWNER, every_word());
    window.update(WindowMessage::Open(owls), moment());
    window
}

fn message_id(place: u64) -> screens::chat::MessageId {
    screens::chat::MessageId::parse(&format!("m{place}")).expect("an id")
}

/// The `nth` control labelled `label` pressed.
fn pressed_named(drawn: &mut headless::Drawn, size: Size, label: &str, nth: usize) {
    let Some(control) = survey(drawn, size).controls.into_iter().filter(|seen| seen.text == label).nth(nth) else {
        panic!("no control {nth} labelled {label:?} to press");
    };
    let (position, button) = (control.centre(), PointerEventButton::Left);
    let window = drawn.shown.window();
    window.dispatch_event(WindowEvent::PointerMoved { position });
    window.dispatch_event(WindowEvent::PointerPressed { position, button });
    window.dispatch_event(WindowEvent::PointerReleased { position, button });
    settle(drawn);
}

/// The right button pressed and let go at `position`.
fn right_pressed(drawn: &mut headless::Drawn, position: LogicalPosition) {
    let (window, button) = (drawn.shown.window(), PointerEventButton::Right);
    window.dispatch_event(WindowEvent::PointerMoved { position });
    window.dispatch_event(WindowEvent::PointerPressed { position, button });
    window.dispatch_event(WindowEvent::PointerReleased { position, button });
    settle(drawn);
}

/// The pointer rested on the `nth` control labelled `label`, past a tooltip's delay.
fn pointed_named(drawn: &mut headless::Drawn, size: Size, label: &str, nth: usize) {
    let Some(control) = survey(drawn, size).controls.into_iter().filter(|seen| seen.text == label).nth(nth) else {
        panic!("no control {nth} labelled {label:?} to point at");
    };
    drawn.shown.window().dispatch_event(WindowEvent::PointerMoved { position: control.centre() });
    headless::wait(std::time::Duration::from_millis(600));
    settle(drawn);
}

/// A picture of the canvas's as the host holds it: the file and its thumbnail, its shape, and the colours
/// of its table and its floor.
struct Shot {
    file: proto::files::FileId,
    thumbnail: proto::files::FileId,
    width: u32,
    height: u32,
    table: [u8; 3],
    floor: [u8; 3],
}

const fn file_id(byte: u8) -> proto::files::FileId {
    proto::files::FileId::from_bytes([byte; proto::files::FileId::LEN])
}

const fn shot(id: u8, shape: (u32, u32), table: [u8; 3], floor: [u8; 3]) -> Shot {
    Shot { file: file_id(id), thumbnail: file_id(id + 1), width: shape.0, height: shape.1, table, floor }
}

const DICE: Shot = shot(0x10, (1600, 1200), [0x2E, 0x5A, 0x43], [0x5B, 0x3A, 0x24]);
const TABLE: Shot = shot(0x12, (1600, 1200), [0x3B, 0x2F, 0x5C], [0x2A, 0x21, 0x42]);
const CARDS: Shot = shot(0x14, (1200, 1200), [0x7A, 0x2E, 0x3B], [0x4A, 0x1C, 0x24]);
const SNACKS: Shot = shot(0x16, (1200, 1200), [0x1F, 0x4E, 0x6B], [0x6B, 0x4A, 0x2A]);
const BOARD: Shot = shot(0x18, (1024, 768), [0x5B, 0x3A, 0x24], [0x2E, 0x5A, 0x43]);
impl Shot {
    /// The picture decoded, at a quarter of its size: the view scales it either way.
    fn image(&self) -> slint::Image {
        scene(self.width / 4, self.height / 4, self.table, self.floor)
    }
}

/// A picture of the canvas's kind: a table in one colour over a floor in another.
fn scene(width: u32, height: u32, table: [u8; 3], floor: [u8; 3]) -> slint::Image {
    let horizon = height * 4 / 5;
    let mut buffer = SharedPixelBuffer::<Rgb8Pixel>::new(width, height);
    let rows = buffer.make_mut_slice().chunks_mut(usize::try_from(width).expect("a width"));
    for (y, row) in (0..).zip(rows) {
        let [r, g, b] = if y < horizon { table } else { floor };
        row.fill(Rgb8Pixel { r, g, b });
    }
    slint::Image::from_rgb8(buffer)
}

/// A picture of `width` by `height` whose pixel at (x, y), each in its own 0 to 1, is `colour` says.
fn raster(width: u32, height: u32, colour: impl Fn(f32, f32) -> [u8; 3]) -> slint::Image {
    let mut buffer = SharedPixelBuffer::<Rgb8Pixel>::new(width, height);
    let rows = buffer.make_mut_slice().chunks_mut(usize::try_from(width).expect("a width"));
    for (y, row) in (0..).zip(rows) {
        for (x, pixel) in (0..).zip(row) {
            let [r, g, b] = colour((x as f32 + 0.5) / width as f32, (y as f32 + 0.5) / height as f32);
            *pixel = Rgb8Pixel { r, g, b };
        }
    }
    slint::Image::from_rgb8(buffer)
}

/// A profile picture of the canvas's kind: a `sun` over a `wave` on a `ground`, as its 40 by 40 drawing has them.
fn avatar(ground: [u8; 3], sun: [u8; 3], wave: [u8; 3]) -> slint::Image {
    raster(64, 64, |u, v| {
        let (x, y) = (u * 40.0, v * 40.0);
        // The wave's top edge: two quadratic curves, which `M0 40V28Q9 20 19 27T40 25` draws.
        let top = if x <= 19.0 {
            let t = (-18.0 + (324.0 + 4.0 * x).sqrt()) / 2.0;
            28.0 * (1.0 - t).powi(2) + 40.0 * (1.0 - t) * t + 27.0 * t * t
        } else {
            let t = (-20.0 + (400.0 + 4.0 * (x - 19.0)).sqrt()) / 2.0;
            27.0 * (1.0 - t).powi(2) + 68.0 * (1.0 - t) * t + 25.0 * t * t
        };
        if y >= top {
            wave
        } else if (x - 27.0).hypot(y - 14.0) <= 7.0 {
            sun
        } else {
            ground
        }
    })
}

/// The server's banner, which the host holds.
const BANNER: proto::files::FileId = file_id(0x62);

/// A member's profile banner, which the host holds.
const PROFILE_BANNER: proto::files::FileId = file_id(0x63);

/// The picture the canvas draws for a profile banner and for a picked picture: a gradient with two hills and a moon.
fn hills(width: u32, height: u32) -> slint::Image {
    // The drawing's own units are the picture's height; across, its width.
    let aspect = width as f32 / height as f32;
    let inside = |x: f32, y: f32, (x0, x1): (f32, f32), (y0, y1): (f32, f32)| {
        const RADIUS: f32 = 0.45;
        let dx = (x0 + RADIUS - x).max(x - (x1 - RADIUS)).max(0.0);
        let dy = (y0 + RADIUS - y).max(y - (y1 - RADIUS)).max(0.0);
        dx * dx + dy * dy <= RADIUS * RADIUS
    };
    raster(width, height, |u, v| {
        let (x, y) = (u * aspect, v);
        if (x - (0.72 * aspect + 0.08)).hypot(y - 0.24) <= 0.08 {
            [0xF6, 0xBB, 0x09]
        } else if inside(x, y, (-0.10 * aspect, 0.65 * aspect), (0.72, 1.62)) {
            [0x00, 0x84, 0x73]
        } else if inside(x, y, (0.40 * aspect, 1.20 * aspect), (0.58, 1.48)) {
            [0x46, 0x41, 0xD9]
        } else {
            let (top, foot) = ([0xA4_u8, 0x3B, 0xF5], [0x18_u8, 0x6F, 0xEE]);
            #[expect(clippy::cast_possible_truncation, clippy::cast_sign_loss, reason = "clamped to 0..=255 first")]
            let channel = |at: usize| {
                let (from, to) = (f32::from(top[at]), f32::from(foot[at]));
                (from + (to - from) * v).round().clamp(0.0, 255.0) as u8
            };
            std::array::from_fn(channel)
        }
    })
}

/// A screen being shared, as the canvas draws one: window dots over a dark ground, a sun, a block and an arch on a floor.
fn screen_sample(width: u32, height: u32) -> slint::Image {
    raster(width, height, |u, v| {
        let aspect = width as f32 / height as f32;
        let near = |cx: f32, cy: f32, r: f32| ((u - cx) * aspect).hypot(v - cy) <= r;
        if v < 0.07 {
            let dots = [(0.035, [0xFF, 0x5F, 0x57]), (0.065, [0xFE, 0xBC, 0x2E]), (0.095, [0x28, 0xC8, 0x40])];
            return dots
                .iter()
                .find(|(cx, _)| near(*cx, 0.035, 0.02))
                .map_or([0x24, 0x1A, 0x3A], |(_, colour)| *colour);
        }
        if near(0.70, 0.30, 0.12) {
            return [0xFF, 0xC8, 0x57];
        }
        if (0.12..0.32).contains(&u) && (0.5..0.9).contains(&v) {
            return [0x6A, 0x4B, 0xC4];
        }
        if (0.40..0.49).contains(&u) && (0.75..0.9).contains(&v) {
            return [0xFF, 0x8A, 0x5B];
        }
        if v >= 0.72 { [0x1F, 0x7A, 0x6E] } else { [0x2F, 0x22, 0x50] }
    })
}

/// A camera's picture as the canvas draws it: a lighter window on a dark ground, behind a head and shoulders.
fn camera_sample(ground: [u8; 3], figure: [u8; 3]) -> slint::Image {
    raster(640, 360, |u, v| {
        let (x, y) = (u * 160.0, v * 90.0);
        if (x - 80.0).hypot(y - 40.0) <= 15.0
            || (((x - 80.0) / 38.0).powi(2) + ((y - 90.0) / 32.0).powi(2) <= 1.0 && y >= 58.0)
        {
            return figure;
        }
        if (108.0..146.0).contains(&x) && (10.0..38.0).contains(&y) {
            return ground.map(|part| part.saturating_add(14));
        }
        ground
    })
}

/// An application's icon in the picker: a letter's block on its colour.
fn app_icon(at: u64) -> slint::Image {
    let colours = [[0x3B, 0x82, 0xF6], [0xF2, 0xC1, 0x4E], [0xE0, 0x45, 0x7B], [0x2F, 0x2F, 0x38], [0x6A, 0x4B, 0xC4]];
    let ground = colours[usize::try_from(at.saturating_sub(1)).unwrap_or(0) % colours.len()];
    raster(
        64,
        64,
        |u, v| if (0.3..0.7).contains(&u) && (0.28..0.72).contains(&v) { [0xFF, 0xFF, 0xFF] } else { ground },
    )
}

/// The files the host holds decoded: the canvas's pictures, each with its thumbnail, Night Owls's emoji and the
/// people's pictures.
fn held(file: proto::files::FileId) -> Option<slint::Image> {
    let shots = [DICE, TABLE, CARDS, SNACKS, BOARD];
    if let Some(shot) = shots.iter().find(|shot| shot.file == file || shot.thumbnail == file) {
        return Some(shot.image());
    }
    if file == OWL {
        return Some(avatar([0x1F, 0x2B, 0x5C], [0xF6, 0xE7, 0xB8], [0x13, 0x19, 0x3A]));
    }
    if file == BANNER {
        return Some(screen_sample(680, 240));
    }
    if file == PROFILE_BANNER {
        return Some(hills(680, 240));
    }
    (0..).zip(EMOJI).find(|(at, _)| emoji_file(*at) == file).map(|(_, (_, _, colour))| scene(32, 32, colour, colour))
}

/// What the host paints for `painted`, made once and shared by every window that shows it.
fn painting(painted: &ui::Painted) -> slint::Image {
    thread_local! {
        static MADE: std::cell::RefCell<BTreeMap<String, slint::Image>> = const { std::cell::RefCell::new(BTreeMap::new()) };
    }
    MADE.with_borrow_mut(|made| made.entry(format!("{painted:?}")).or_insert_with(|| paint(painted)).clone())
}

/// A file the host holds, else a sample of what it would show: a screen or an application's window, a camera, an
/// icon.
fn paint(painted: &ui::Painted) -> slint::Image {
    if let ui::Painted::Picture { picture, .. } = painted
        && let Some(image) = held(*picture)
    {
        return image;
    }
    match painted {
        ui::Painted::Camera { user_id } => {
            let bo = *user_id == screens::harness::member("bo");
            camera_sample([0x24, 0x1C, 0x38], if bo { [0x1F, 0x7A, 0x6E] } else { [0x6A, 0x4B, 0xC4] })
        }
        ui::Painted::OwnCamera(..) => camera_sample([0x24, 0x1C, 0x38], [0xA5, 0x5B, 0xC8]),
        ui::Painted::Cropping => hills(1200, 900),
        ui::Painted::Still(screens::Painting(at), _) if (100..200).contains(at) => app_icon(*at - 100),
        ui::Painted::Still(screens::Painting(2), _) => screen_sample(360, 640),
        _ => screen_sample(640, 360),
    }
}

/// Night Owls's own emoji on the canvas: each one's name, who added it, and the colour its picture is here.
const EMOJI: [(&str, &str, [u8; 3]); 12] = [
    ("owlwave", "grace", [0x8A, 0x5A, 0x3C]),
    ("owl_sleepy", "grace", [0x6B, 0x5B, 0x95]),
    ("party_owl", "mira", [0x8A, 0x5A, 0x3C]),
    ("gold_die", "bo", [0xF2, 0xC1, 0x4E]),
    ("red_die", "bo", [0xE8, 0x55, 0x3B]),
    ("trophy", "grace", [0xF2, 0xC1, 0x4E]),
    ("tomato", "mira", [0xE8, 0x55, 0x3B]),
    ("owl_heart", "mira", [0xE0, 0x45, 0x7B]),
    ("night", "grace", [0xFF, 0xC8, 0x57]),
    ("gamepad", "bo", [0x8A, 0x44, 0xA8]),
    ("pizza", "bo", [0xFF, 0xC8, 0x57]),
    ("gg_star", "mira", [0xFF, 0xC8, 0x57]),
];

fn emoji_id(name: &str) -> screens::chat::EmojiId {
    screens::chat::EmojiId::parse(name).expect("an id")
}

/// The picture of the emoji at `at` of [`EMOJI`], as the host holds it.
const fn emoji_file(at: u8) -> proto::files::FileId {
    file_id(0x40 + at)
}

fn emoji_named(name: &str, by: &str, file: proto::files::FileId) -> screens::ServerEmoji {
    screens::ServerEmoji {
        id: emoji_id(name),
        name: proto::rules::emoji_name(name).expect("a name"),
        file,
        made_by: Some(screens::harness::member(by)),
    }
}

fn server_emoji_list() -> Vec<screens::ServerEmoji> {
    (0..).zip(EMOJI).map(|(at, (name, by, _))| emoji_named(name, by, emoji_file(at))).collect()
}

/// The server's emoji read, as at each sign-in.
fn emoji_listed(window: &mut Window, owls: PlaceId, emoji: Vec<screens::ServerEmoji>) {
    let files: Vec<_> = emoji.iter().map(|each| each.file).filter(|file| held(*file).is_some()).collect();
    let page = screens::EmojiPage { emoji, next: None };
    at(window, owls, PlaceMessage::Emoji(screens::EmojiMessage::Page(Ok(page))));
    // The host fetches each picture the list names and tells the core once it holds it.
    for file in files {
        at(window, owls, PlaceMessage::Server(screens::ServerMessage::FileReady(file)));
    }
}

/// What the server says of Ada as it lets her in: her picked colour and the name she goes by.
fn ada_standing() -> screens::Standing {
    screens::Standing {
        colour: proto::rules::Colour::parse(ADA_ACCENT).ok(),
        shown: Some(ADA.into()),
        ..screens::harness::standing_as(ME)
    }
}

/// Book club signed in too, as the canvas has it.
fn books_signed_in(window: &mut Window) {
    let id = books(window);
    at(window, id, flow(token()));
    at(window, id, flow(Report::Accepted { token: None, named: None, standing: ada_standing() }));
    let mut listed = channels_of(&book_club());
    let reading = listed.standings.entry(screens::harness::channel_id("reading-list")).or_default();
    (reading.unread, reading.mentions) = (3, 3);
    at(window, id, PlaceMessage::Lobby(screens::LobbyMessage::Channels(Ok(Box::new(listed)))));
    serves(window, id);
    conversation(window, id, "mira", 0);
    let owls = owls_of(window);
    conversation(window, owls, "bo", 0);
    conversation(window, owls, "grace", 3);
}

/// Ada's conversation with `with` on the server `id`, `mentions` of its messages unread, each mentioning her as any
/// message in a conversation does.
fn conversation(window: &mut Window, id: PlaceId, with: &str, mentions: u32) {
    let mut told = screens::harness::conversation_wire(&format!("c-{with}"), Some(with), true);
    told.user_ids = vec![ME.into(), with.into()];
    told.standing = Some(proto::chatkord_v1::TimelineStanding {
        timeline_id: told.timeline_id.clone(),
        read: 1,
        unread: mentions,
        mentions,
        followed: false,
    });
    at(window, id, PlaceMessage::Talk(screens::TalkMessage::Opened(Box::new(told))));
}

fn owls_of(window: &Window) -> PlaceId {
    window.places()[0].id()
}

fn books(window: &Window) -> PlaceId {
    window.places()[1].id()
}

/// Night Owls in a call in Lounge.
fn in_call(window: &mut Window) {
    let owls = window.places()[0].id();
    at(window, owls, PlaceMessage::Lobby(screens::LobbyMessage::Join(screens::harness::channel_id("lounge"))));
    let ada = Person {
        colour: proto::rules::Colour::parse(ADA_ACCENT).ok(),
        ..Person::new(screens::harness::member(ME), ADA)
    };
    let mut members = vec![ada];
    members
        .extend(["grace", "Bo", "mira"].map(|name| Person::new(screens::harness::member(&name.to_lowercase()), name)));
    let streams = members.iter().map(|person| (person.user_id.clone(), Track::Microphone)).collect();
    at(window, owls, PlaceMessage::Call(screens::CallMessage::Room(RoomEvent::Joined { members, streams })));
    at(window, owls, lanes(screens::Lane::Up, screens::Lane::Up));
    // grace is speaking, Bo has muted and mira has deafened, as the canvas has it.
    let state = |user: &str, mic_muted, deafened| {
        PlaceMessage::Call(screens::CallMessage::Room(RoomEvent::State {
            user_id: screens::harness::member(user),
            state: choices::State { mic_muted, deafened },
        }))
    };
    at(window, owls, state("bo", true, false));
    at(window, owls, state("mira", true, true));
    at(window, owls, levels(false));
}

/// Who is heard in Lounge: grace, and this account only when `you` speak, which the canvas shows in `voice.grid` alone.
fn levels(you: bool) -> PlaceMessage {
    let mut heard = vec![(screens::harness::member("grace"), 90)];
    if you {
        heard.push((screens::harness::member(ME), 90));
    }
    PlaceMessage::Call(screens::CallMessage::Room(RoomEvent::Levels(heard)))
}

/// How this account's two lanes of the call are.
fn lanes(send: screens::Lane, receive: screens::Lane) -> PlaceMessage {
    PlaceMessage::Call(screens::CallMessage::Room(RoomEvent::Lanes { send, receive }))
}

/// The canvas's device: H.264 and AV1 on its graphics card.
fn encoders() -> Vec<choices::EncoderOption> {
    [choices::Codec::H264, choices::Codec::Av1]
        .map(|codec| choices::EncoderOption { codec, on: choices::EncodesOn::GraphicsCard })
        .into()
}

/// The devices the canvas names: what the system has built in, and the headset.
const BUILT_IN: &str = "Built-in Audio Analog Stereo";
const HEADSET_MIC: &str = "USB Headset Mono";
const HEADSET_SPEAKER: &str = "USB Headset Analog Stereo";
/// A microphone the canvas's voice settings remember and the computer does not have now.
const DESK_MIC: &str = "USB Desk Microphone";

/// Appearance, on a system whose languages are the canvas's: English, which Match system names.
fn appearance(window: &mut Window) {
    let english: Vec<words::LanguageIdentifier> = "en-US".parse().into_iter().collect();
    window.update(WindowMessage::SystemLanguages(english), moment());
    window.update(WindowMessage::OpenDevice(screens::DevicePage::Appearance), moment());
}

fn notifications(window: &mut Window) {
    window.update(WindowMessage::OpenDevice(screens::DevicePage::Notifications), moment());
}

/// The device page `page`, open.
fn device_page(window: &mut Window, page: screens::DevicePage) {
    window.update(WindowMessage::OpenDevice(page), moment());
}

/// Notifications with `typed` in the settings search.
fn settings_searched(window: &mut Window, typed: &str) {
    notifications(window);
    window.update(WindowMessage::Probed(sound_listed()), moment());
    window.update(WindowMessage::SettingsSearch(screens::SettingsSearchMessage::Typed(typed.into())), moment());
    let applied = Moment { now: moment().now + design::SETTINGS_SEARCH_DEBOUNCE, ..moment() };
    window.update(WindowMessage::Tick, applied);
}

/// Appearance with its sections' tops measured and the second one in view.
fn section_tree(window: &mut Window) {
    appearance(window);
    let target = window.settings_target().expect("a page is open");
    let sections: Vec<_> = window.sections_shown(target).iter().map(|section| section.id).collect();
    let mut top = 0.0_f32;
    for id in sections {
        window.update(WindowMessage::Spy(screens::SpyMessage::Top(id, top)), moment());
        top += 400.0;
    }
    window.update(
        WindowMessage::Spy(screens::SpyMessage::Scrolled { by: 380.0, reach: 2000.0, height: 600.0 }),
        moment(),
    );
}

/// Ada's account page with her display name changed, so the unsaved bar shows.
fn profile_typed(window: &mut Window) {
    profile(window);
    let owls = owls_of(window);
    let typed = screens::ProfileMessage::DisplayName("Ada L.".into());
    at(window, owls, PlaceMessage::Page(screens::PageMessage::Profile(typed)));
}

/// The Linux app page, Chatkord launched at login.
fn startup(window: &mut Window) {
    window.update(WindowMessage::OpenDevice(screens::DevicePage::Desktop), moment());
    window.update(WindowMessage::ToggleAtSignIn, moment());
}

/// `Fixture::OwlsBuilt`: Night Owls and Book club greeted with their releases, the build the design's, found up to date.
fn built() -> Window {
    let mut window = both(in_lounge_reading);
    greeted_builds(&mut window);
    reach(&mut window);
    window
}

/// About Chatkord with the design's notices.
fn licences(window: &mut Window) {
    window.update(WindowMessage::OpenDevice(screens::DevicePage::Licences), moment());
    window.update(WindowMessage::NoticesRead(Some(screens::harness::notices())), moment());
}

/// Each server greeted with its release: Night Owls 0.9.0, Book club 0.8.2.
fn greeted_builds(window: &mut Window) {
    let places: Vec<PlaceId> = window.places().iter().map(screens::Place::id).collect();
    for (place, build) in places.into_iter().zip(["0.9.0", "0.8.2"]) {
        greeted_build(window, place, build);
    }
}

/// `place` greeted with its server's release `build`, speaking the protocol this build does.
fn greeted_build(window: &mut Window, place: PlaceId, build: &str) {
    let build = terms::ServerBuild::read(build).ok().flatten();
    at(window, place, PlaceMessage::Server(screens::ServerMessage::Built(build)));
    let spoke = proto::chatkord_v1::ProtoVersion { major: 1, minor: 0 };
    at(window, place, PlaceMessage::Server(screens::ServerMessage::Spoke(spoke)));
}

/// `window` told its build offers updates, then checked by itself after its first wait and found up to date.
fn reach(window: &mut Window) {
    use screens::{UpdateFound, UpdateMessage};
    let start = std::time::SystemTime::UNIX_EPOCH + std::time::Duration::from_secs(1_800_000_000);
    let checked = start + screens::FIRST_CHECK;
    let told = [
        UpdateMessage::Offered(start),
        UpdateMessage::Clock(checked),
        UpdateMessage::Checked { at: checked, found: UpdateFound::Nothing },
    ];
    for message in told {
        window.update(WindowMessage::Update(message), moment());
    }
}

/// The sound devices as the canvas lists them: the default in use for the microphone, the headset for the speaker.
fn sound_listed() -> screens::ProbeHeard {
    let listed =
        |asked: Option<&str>, label: &str| screens::Listed { asked: asked.map(str::to_string), label: label.into() };
    let sound = screens::Sound {
        microphones: vec![
            listed(None, BUILT_IN),
            listed(Some(HEADSET_MIC), HEADSET_MIC),
            listed(Some(BUILT_IN), BUILT_IN),
        ],
        speakers: vec![
            listed(None, BUILT_IN),
            listed(Some(HEADSET_SPEAKER), HEADSET_SPEAKER),
            listed(Some(BUILT_IN), BUILT_IN),
        ],
        microphone: None,
        speaker: Some(HEADSET_SPEAKER.into()),
    };
    screens::ProbeHeard::Sound(sound)
}

/// Settings › Voice and video as the canvas draws it: the microphone's level at 58.
fn voice_settings(window: &mut Window) {
    window.update(WindowMessage::OpenDevice(screens::DevicePage::VoiceAndVideo), moment());
    window.update(WindowMessage::Probed(sound_listed()), moment());
    window.update(WindowMessage::Probed(screens::ProbeHeard::Loudness(-29)), moment());
}

/// Voice and video with the computer's one camera listed.
fn voice_video(window: &mut Window) {
    voice_settings(window);
    window.update(WindowMessage::Probed(cameras_listed()), moment());
}

/// `Fixture::OwlsDevices`: the default in use for a microphone whose saved choice is unplugged, the headset for the
/// speaker, and the computer's encoders.
fn devices() -> Window {
    let remembered = choices::Remembered {
        startup: Some(choices::Startup::default()),
        microphone: Some(choices::Picked { id: DESK_MIC.into(), label: DESK_MIC.into() }),
        speaker: Some(choices::Picked { id: HEADSET_SPEAKER.into(), label: HEADSET_SPEAKER.into() }),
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
        rail: choices::Arrangement::default(),
    };
    let mut window = both(in_lounge_reading).remembering(remembered, std::collections::BTreeMap::new());
    window.update(WindowMessage::Encoders(encoders()), moment());
    window
}

/// The camera the canvas lists, which captures no faster than the default.
fn cameras_listed() -> screens::ProbeHeard {
    let camera = screens::Listed { asked: Some(INTEGRATED_CAMERA.into()), label: INTEGRATED_CAMERA.into() };
    screens::ProbeHeard::Cameras(Ok(vec![screens::ListedCamera { camera, sixty_at: Vec::new() }]))
}

/// Night Owls open with both signed in and in a call in Lounge, as the canvas's window is.
fn in_lounge(window: &mut Window) {
    books_signed_in(window);
    let owls = window.places()[0].id();
    now_holding(window, owls, proto::rules::Place::BOTTOM, member_words());
    in_call(window);
}

/// In the call in Lounge and reading #general, the canvas's window when nothing else is open, its settings over it
/// too: tonight's three runs.
fn in_lounge_reading(window: &mut Window) {
    in_lounge(window);
    reading_general(window);
}

/// The three messages the canvas's #general holds at its start: grace's, Bo's and mira's.
fn tonight_three() -> Vec<screens::chat::Message> {
    vec![
        said(1, "grace", tonight(21, 2), "anyone up for a game later?"),
        said(2, "bo", tonight(21, 5), "yes! give me ten minutes"),
        said(3, "mira", tonight(21, 12), "I can hear the game too"),
    ]
}

/// #general opened with tonight's three runs.
fn reading_general(window: &mut Window) {
    let owls = window.places()[0].id();
    window.update(WindowMessage::Zone(screens::chat::TimeZone::UTC), moment());
    window.update(WindowMessage::Today(screens::chat::Date::constant(2026, 12, 9)), moment());
    let general = screens::harness::channel_id("general");
    at(window, owls, PlaceMessage::Discussion(screens::DiscussionMessage::Open(general)));
    let page = screens::chat::Page { messages: tonight_three(), older: false, newer: false, revision: 100 };
    let first =
        screens::DiscussionMessage::Page { timeline: screens::harness::general_timeline(), end: None, page: Ok(page) };
    at(window, owls, PlaceMessage::Discussion(first));
}

/// Night Owls's server settings as its owner opens them, over #general.
fn settings_opened(window: &mut Window) {
    let owls = owls_of(window);
    window.update(WindowMessage::Pick(owls, Pick::Page(screens::Page::Overview)), moment());
}

/// Night Owls telling the canvas's notice at once: its words, its status page's link, no times yet (536b).
fn notice_shown(window: &mut Window) {
    let notice = screens::ServerNotice {
        id: "1".repeat(32),
        message: "Planned maintenance on Saturday at 10:00. Expect about 15 minutes of downtime.".into(),
        link: Some("https://status.example.invalid".into()),
        starts_at: None,
        ends_at: None,
    };
    at(window, owls_of(window), PlaceMessage::Server(screens::ServerMessage::Notice(Some(notice))));
}

/// Server settings › About as its owner opens it with a notice already set: the Notice section first, filled in.
fn notice_about(window: &mut Window) {
    let owls = owls_of(window);
    greeted_builds(window);
    let served = screens::Served::read(&[]).offering(&[proto::chatkord_v1::Feature::OperatorNotice]);
    at(window, owls, PlaceMessage::Server(screens::ServerMessage::Serves(served)));
    notice_shown(window);
    window.update(WindowMessage::Pick(owls, Pick::Page(screens::Page::About)), moment());
}

/// What the Hosts role holds, which is every word.
fn every_word() -> proto::rules::Grants {
    proto::rules::Grant::ALL.into_iter().collect()
}

/// The invite dialog on its link, made with the defaults.
fn invite_made(window: &mut Window) {
    let owls = owls_of(window);
    window.update(WindowMessage::Pick(owls, Pick::Invite), moment());
    link_made(window, owls);
}

/// The invite dialog open for its options.
fn invite_options(window: &mut Window) {
    let owls = owls_of(window);
    at(window, owls, PlaceMessage::Server(screens::ServerMessage::RolesListed(Ok(roles()))));
    invite_made(window);
    invite_said(window, InviteMessage::Edit);
}

/// The server's answer to the invite the dialog asked for on opening: the link it shows.
fn link_made(window: &mut Window, owls: PlaceId) {
    let code = Secret::new(format!("Kx7fQ2{}", "a".repeat(proto::rules::TOKEN_LEN - 6)));
    let invited = terms::Invited { code, expires_at: Some(UNTIL) };
    at(window, owls, PlaceMessage::Page(screens::PageMessage::Invited(Ok(invited))));
}

fn invite_said(window: &mut Window, said: InviteMessage) {
    window.update(WindowMessage::Dialog(DialogMessage::Invite(said)), moment());
}

/// The invites the canvas lists: Brook's for a spring meetup, Ada's for the reading group and Cyd's, which ran out.
fn invite_rows() -> Vec<InviteSummary> {
    let row = |id: &str, by: &str, channel: &str, uses, most_uses, expires_at, note: &str, role: Option<&str>| {
        InviteSummary {
            invite_id: id.into(),
            uses,
            most_uses,
            expires_at,
            note: Some(note.into()),
            role_id: role.map(str::to_string),
            channel_id: channel.into(),
            inviter: Some(by.into()),
            ..InviteSummary::default()
        }
    };
    let left = |days: i64, hours: i64, minutes: i64, seconds: i64| {
        Some(TODAY + days * 24 * 3_600 + hours * 3_600 + minutes * 60 + seconds)
    };
    vec![
        row("1", "brook", "general", 3, Some(10), left(6, 23, 59, 12), "Spring meetup", Some(REGULARS_ROLE)),
        row("2", ME, "reading", 1, None, left(0, 11, 42, 5), "For the reading group", Some(GUESTS_ROLE)),
        row("3", CYD, "lounge", 5, Some(5), Some(TODAY - 3_600), "Old link", None),
    ]
}

/// Brook and Cyd, who made invites, known to the directory.
fn inviters_known(window: &mut Window, owls: PlaceId) {
    let named = |name: &str, colour| screens::Named { name: name.into(), colour, roles: Vec::new(), picture: None };
    let cyd = proto::rules::Colour::parse("#A43BF5").ok();
    arrive(window, owls, vec![("brook", named("Brook", None)), (CYD, named("Cyd", cyd))]);
}

/// `list` with #reading, the channel the canvas's invite for the reading group leads to, last in Hangouts.
fn with_reading(mut list: screens::ChannelList) -> screens::ChannelList {
    let id = screens::harness::channel_id("reading");
    list.text.push(screens::TextChannel {
        id: id.clone(),
        name: "reading".into(),
        timeline: screens::harness::general_timeline(),
        revision: 0,
        topic: None,
    });
    let category = terms::CategoryId::parse("hangouts").expect("an id");
    list.placed.insert(id, screens::Placement { category: Some(category), position: 5 });
    list
}

/// Server settings › Invites, as the canvas lists them.
fn server_invites(window: &mut Window) {
    settings_opened(window);
    let owls = owls_of(window);
    at(window, owls, PlaceMessage::Page(screens::PageMessage::Settings(Page::Invites)));
    people(window, owls, &[]);
    inviters_known(window, owls);
    at(
        window,
        owls,
        PlaceMessage::Lobby(screens::LobbyMessage::Channels(Ok(Box::new(with_reading(channels_of(&night_owls())))))),
    );
    let rows = invite_rows();
    at(window, owls, PlaceMessage::Page(screens::PageMessage::Invites(Ok(rows))));
}

/// What the server says of its hosting: the defaults, at its public address.
fn hosting_told() -> proto::chatkord_v1::ServerHosting {
    let hosting = proto::chatkord_v1::Hosting {
        public_address: Some("chat.example.invalid".into()),
        ..proto::rules::Hosting::DEFAULT.to_wire()
    };
    proto::chatkord_v1::ServerHosting { hosting: Some(hosting), switched_off: Vec::new() }
}

/// The two webhooks the canvas lists, or none.
fn webhook_rows(listed: bool) -> Vec<proto::chatkord_v1::Webhook> {
    let hook = |id: &str, name: &str, channel: &str, by: &str, created_at| proto::chatkord_v1::Webhook {
        webhook_id: id.into(),
        channel_id: channel.into(),
        name: name.into(),
        mention_everyone: false,
        made_by: Some(by.into()),
        created_at,
    };
    // 2 November and 28 October, at noon.
    let day = 24 * 3_600;
    if listed {
        vec![
            hook("h1", "Server alerts", "staff", "grace", UNTIL + day + day / 2),
            hook("h2", "Game night reminders", "game-night", "ada", UNTIL - 4 * day + day / 2),
        ]
    } else {
        Vec::new()
    }
}

/// Server settings › Overview as the server's owner, a name typed if given.
fn server_overview(window: &mut Window, typed: Option<&str>) {
    settings_opened(window);
    let owls = owls_of(window);
    greeted_builds(window);
    serves(window, owls);
    if let Some(typed) = typed {
        let typed = OverviewMessage::Name(typed.into());
        at(window, owls, PlaceMessage::Page(screens::PageMessage::Overview(typed)));
    }
}

/// Server settings › Overview with a member picked to take the server over and the ask open.
fn server_transfer(window: &mut Window) {
    server_overview(window, None);
    pictured(window);
    let owls = owls_of(window);
    channel_people(window, owls);
    for message in [screens::TransferMessage::Pick(screens::harness::member("brook")), screens::TransferMessage::Ask] {
        let message = screens::PageMessage::Overview(OverviewMessage::Transfer(message));
        at(window, owls, PlaceMessage::Page(message));
    }
}

/// What a channel's own window shows.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Tab {
    Overview,
    Permissions,
    Adding,
    Overrides,
    Invites,
    Webhooks,
    Deleting,
}

/// The window for the channel or category `id`, open on `tab`, its people and overrides read.
fn channel_window(window: &mut Window, id: &str, tab: Tab) {
    let owls = owls_of(window);
    channel_window_people(window, owls);
    let listed = channels_of(&night_owls());
    let listed = if tab == Tab::Invites { with_reading(listed) } else { listed };
    at(window, owls, PlaceMessage::Lobby(screens::LobbyMessage::Channels(Ok(Box::new(listed)))));
    let key = if id == "hangouts" { category_key(id) } else { channel_key(id) };
    at(window, owls, PlaceMessage::Page(screens::PageMessage::OpenChannelSettings(key.clone())));
    let page = match tab {
        Tab::Overview | Tab::Deleting => screens::ChannelPage::Overview,
        Tab::Permissions | Tab::Adding | Tab::Overrides => screens::ChannelPage::Permissions,
        Tab::Invites => screens::ChannelPage::Invites,
        Tab::Webhooks => screens::ChannelPage::Webhooks,
    };
    at(window, owls, PlaceMessage::Page(screens::PageMessage::ChannelPage(page)));
    if page == screens::ChannelPage::Webhooks {
        at(window, owls, PlaceMessage::Page(screens::PageMessage::WebhooksListed(Ok(webhook_rows(false)))));
    }
    if page == screens::ChannelPage::Invites {
        at(window, owls, PlaceMessage::Page(screens::PageMessage::Invites(Ok(invite_rows()))));
    }
    if page == screens::ChannelPage::Permissions {
        overwrites(window, owls, id, guest_marks());
        let access = |message| at_access(message);
        let guests = screens::Whom::Role(screens::harness::role_id(GUESTS_ROLE));
        at(window, owls, PlaceMessage::Page(access(screens::AccessMessage::Choose(guests))));
        match tab {
            Tab::Adding => at(window, owls, PlaceMessage::Page(access(screens::AccessMessage::AddOpen))),
            Tab::Overrides => at(window, owls, PlaceMessage::Page(access(screens::AccessMessage::Back))),
            _ => {}
        }
    }
    if tab == Tab::Deleting {
        list_pick(window, owls, key, screens::ListPick::DeleteChannel);
    }
}

fn at_access(message: screens::AccessMessage) -> screens::PageMessage {
    screens::PageMessage::Access(message)
}

/// The canvas's roles, and Ada and Brook told online, as members told of after the listing was read are.
fn channel_people(window: &mut Window, owls: PlaceId) {
    at(window, owls, PlaceMessage::Server(screens::ServerMessage::RolesListed(Ok(roles()))));
    let brook = screens::Named { name: "Brook".into(), colour: None, roles: Vec::new(), picture: None };
    arrive(window, owls, vec![(ME, ada()), ("brook", brook)]);
}

/// The server's answer listing the overwrites of the channel `id`.
fn overwrites(window: &mut Window, owls: PlaceId, id: &str, listed: Vec<proto::chatkord_v1::ChannelOverwrite>) {
    let told = screens::ServerMessage::Overwrites { channel: screens::harness::channel_id(id), listed: Ok(listed) };
    at(window, owls, PlaceMessage::Server(told));
}

/// The channel window's people on the canvas, with the canvas's roles: Ada, Cyd, Brook, Sam and Lin.
fn channel_window_people(window: &mut Window, owls: PlaceId) {
    at(window, owls, PlaceMessage::Server(screens::ServerMessage::RolesListed(Ok(roles()))));
    let cyd = proto::rules::Colour::parse("#A43BF5").ok();
    let named = |name: &str, colour| screens::Named { name: name.into(), colour, roles: Vec::new(), picture: None };
    let who = vec![
        (ME, ada()),
        (CYD, named("Cyd", cyd)),
        ("brook", named("Brook", None)),
        ("sam", named("Sam", None)),
        ("lin", named("Lin", None)),
    ];
    arrive(window, owls, who);
    for gone in ["grace", "bo", "mira"] {
        let left = screens::PeopleMessage::Left(screens::harness::member(gone));
        at(window, owls, PlaceMessage::People(left));
    }
}

/// #general's overrides on the canvas: Guests may see it and not send, Hosts may pin, and Cyd may attach files.
fn guest_marks() -> Vec<proto::chatkord_v1::ChannelOverwrite> {
    use proto::chatkord_v1::{ChannelOverwrite, OverwriteState, channel_overwrite::Whom};
    use proto::rules::Grant;
    let mark = |whom, grant: Grant, state: OverwriteState| ChannelOverwrite {
        whom: Some(whom),
        word: grant.word().to_string(),
        state: state.into(),
    };
    vec![
        mark(Whom::RoleId(GUESTS_ROLE.into()), Grant::ChannelRead, OverwriteState::Allow),
        mark(Whom::RoleId(GUESTS_ROLE.into()), Grant::SendMessage, OverwriteState::Deny),
        mark(Whom::RoleId(HOSTS_ROLE.into()), Grant::PinMessages, OverwriteState::Allow),
        mark(Whom::UserId(CYD.into()), Grant::AttachFiles, OverwriteState::Allow),
    ]
}

/// Ada's own colour, the accent her picture, card and banner wear.
const ADA_ACCENT: &str = "#4641D9";

/// Ada's profile page at Night Owls, her profile read: a picture and a banner, she/her, a bio, a moderator since 9
/// January 2026, writing release notes.
fn profile(window: &mut Window) {
    let owls = owls_of(window);
    let ada = screens::Named { roles: vec![screens::harness::role_id(MODS_ROLE)], ..ada() };
    let arrived = screens::PeopleMessage::Arrived { user_id: screens::harness::member(ME), person: ada };
    at(window, owls, PlaceMessage::People(arrived));
    at(window, owls, PlaceMessage::Server(screens::ServerMessage::PictureReady(PROFILE_BANNER)));
    at(window, owls, PlaceMessage::Page(screens::PageMessage::OpenAccount(screens::AccountPage::Profile)));
    let bio = "Runs this server. Ask me anything about the rules.";
    let read = proto::chatkord_v1::Profile {
        pronouns: Some("she/her".into()),
        bio: Some(bio.into()),
        banner: Some(PROFILE_BANNER.to_string()),
        banner_width: 680,
        banner_height: 240,
        member_since: Some(1_767_960_000),
        ..proto::chatkord_v1::Profile::default()
    };
    at(window, owls, PlaceMessage::Page(screens::PageMessage::ProfileRead(Ok(read))));
    custom_status(window, owls, ME, "Writing release notes");
    at(window, owls, PlaceMessage::People(read_profile(ME, Some("she/her"), bio, 1_767_960_000, true)));
}

/// Ada's account page at Night Owls.
fn account(window: &mut Window) {
    let owls = owls_of(window);
    at(window, owls, PlaceMessage::Page(screens::PageMessage::OpenAccount(screens::AccountPage::Account)));
}

/// Ada's account page with Sign out pressed in the settings' list: the dialog over it asks.
fn account_signing_out(window: &mut Window) {
    account(window);
    let owls = owls_of(window);
    window.update(WindowMessage::Pick(owls, Pick::SignOut), moment());
}

const HOSTS_ROLE: &str = "11";
const MODS_ROLE: &str = "13";
const REGULARS_ROLE: &str = "14";
const MEMBER_ROLE: &str = "15";
const GUESTS_ROLE: &str = "18";
const CYD: &str = "cyd";

/// The canvas's roles in their order: Hosts, which is locked on top, Moderators, Regulars, Guests, and `@everyone`,
/// which everyone holds.
fn roles() -> Vec<proto::chatkord_v1::RoleEntry> {
    use proto::rules::Grant::{
        AddReactions, AttachFiles, ChannelRead, InviteMember, ManageMembers, ManageMessages, ModerateVoice,
        SendMessage, ShareCamera, ShareScreen, StartVoice,
    };
    let everyone = [ChannelRead, SendMessage, ShareCamera, ShareScreen, StartVoice];
    let words = |extra: &[proto::rules::Grant]| -> Vec<String> {
        everyone.iter().chain(extra).copied().collect::<proto::rules::Grants>().words()
    };
    let admin_at = screens::harness::ADMIN_PLACE.position();
    let role = |id: &str, name: &str, position: u32, colour: Option<&str>, grants: Vec<String>| {
        proto::chatkord_v1::RoleEntry {
            role_id: id.into(),
            name: name.into(),
            is_owner: id == HOSTS_ROLE,
            is_default: id == MEMBER_ROLE,
            position,
            grants,
            colour: colour.map(str::to_string),
            ..proto::chatkord_v1::RoleEntry::default()
        }
    };
    vec![
        role(HOSTS_ROLE, "Hosts", 0, Some("#E879F9"), every_word().words()),
        role(
            MODS_ROLE,
            "Moderators",
            admin_at,
            Some("#186FEE"),
            words(&[ManageMessages, ModerateVoice, ManageMembers, AddReactions, AttachFiles]),
        ),
        role(REGULARS_ROLE, "Regulars", admin_at + 1, Some("#2DD4BF"), words(&[InviteMember])),
        role(GUESTS_ROLE, "Guests", admin_at + 2, Some("#FB923C"), words(&[])),
        role(MEMBER_ROLE, "@everyone", proto::rules::Place::BOTTOM.position(), None, words(&[])),
    ]
}

/// A member holding `held` besides the default role, placed at the highest of them.
fn member(id: &str, name: &str, held: &[&str], banned: bool) -> MemberEntry {
    let listed = roles();
    let held: Vec<&proto::chatkord_v1::RoleEntry> =
        listed.iter().filter(|role| held.contains(&role.role_id.as_str()) || role.is_default).collect();
    let place = held.iter().map(|role| role.position).min().unwrap_or(proto::rules::Place::BOTTOM.position());
    let grants = held
        .iter()
        .fold(proto::rules::Grants::default(), |all, role| all.union(proto::rules::Grants::from_words(&role.grants)));
    MemberEntry {
        user_id: id.into(),
        handle: name.to_lowercase(),
        display_name: name.into(),
        role_ids: held.iter().map(|role| role.role_id.clone()).collect(),
        place: Some(place),
        grants: grants.words(),
        colour: None,
        banned,
    }
}

/// The members of Night Owls read, as its owner Ada with grace a host, Bo a regular and mira a moderator, `page` of
/// its settings open: on Bans, Cyd, Sam and mira are banned, on Members Cyd alone.
fn members_in(window: &mut Window, page: Page) {
    let owls = owls_of(window);
    at(window, owls, PlaceMessage::Page(screens::PageMessage::Settings(page)));
    let mut rows = vec![
        member(ME, ADA, &[HOSTS_ROLE], false),
        member("grace", "grace", &[HOSTS_ROLE], false),
        member("bo", "Bo", &[REGULARS_ROLE], false),
        member("mira", "mira", &[MODS_ROLE], page == Page::Bans),
        MemberEntry { colour: Some("#A43BF5".into()), ..member(CYD, "Cyd", &[], true) },
    ];
    if page == Page::Bans {
        rows.push(member("sam", "Sam", &[], true));
    }
    // The server lists its members by account id, which is the order the Bans page keeps.
    rows.sort_by(|a, b| a.user_id.cmp(&b.user_id));
    at(window, owls, PlaceMessage::Server(screens::ServerMessage::RolesListed(Ok(roles()))));
    at(window, owls, PlaceMessage::Page(screens::PageMessage::MembersListed(Ok(rows))));
}

/// Server settings › Roles as the server's owner Ada, Moderators chosen, then back to the list.
fn server_roles(window: &mut Window) {
    let owls = owls_of(window);
    at(window, owls, PlaceMessage::Page(screens::PageMessage::Settings(Page::Roles)));
    at(window, owls, PlaceMessage::Server(screens::ServerMessage::RolesListed(Ok(roles()))));
    roles_said(window, screens::RolesMessage::Choose(screens::harness::role_id(MODS_ROLE)));
    roles_said(window, screens::RolesMessage::Back);
}

fn roles_said(window: &mut Window, message: screens::RolesMessage) {
    let owls = window.places()[0].id();
    at(window, owls, PlaceMessage::Page(screens::PageMessage::Roles(message)));
}

/// Moderators chosen from the list.
fn role_chosen(window: &mut Window) {
    server_roles(window);
    roles_said(window, screens::RolesMessage::Choose(screens::harness::role_id(MODS_ROLE)));
}

/// The roles page with Moderators's colour picker open.
fn role_colour(window: &mut Window) {
    server_roles(window);
    roles_said(window, screens::RolesMessage::ColourPicker(Picking::Toggle));
}

/// Delete role pressed under Moderators.
fn role_delete(window: &mut Window) {
    server_roles(window);
    let owls = owls_of(window);
    window.update(WindowMessage::DeleteRole(owls), moment());
}

/// A text, field or control where it shows, in the window's logical pixels.
#[derive(Clone, Debug)]
struct Seen {
    kind: &'static str,
    text: String,
    x: f32,
    y: f32,
    w: f32,
    h: f32,
    /// The colour a `Label` declares, as `#rrggbbaa`, and the opacity it is drawn at; none where the text declares
    /// none to read, so its colour is sampled from the picture.
    ink: Option<(String, f32)>,
}

impl Seen {
    /// `element`'s box, named `kind` and saying `text`.
    fn of(element: &ElementHandle, kind: &'static str, text: &str) -> Seen {
        let (at, size) = (element.absolute_position(), element.size());
        Seen { kind, text: text.trim().to_string(), x: at.x, y: at.y, w: size.width, h: size.height, ink: None }
    }

    fn centre(&self) -> LogicalPosition {
        LogicalPosition::new(self.x + self.w / 2.0, self.y + self.h / 2.0)
    }

    fn holds(&self, other: &Seen) -> bool {
        self.x <= other.x
            && self.y <= other.y
            && other.x + other.w <= self.x + self.w
            && other.y + other.h <= self.y + self.h
    }

    fn meets(&self, other: &Seen) -> bool {
        other.x < self.x + self.w
            && self.x < other.x + other.w
            && other.y < self.y + self.h
            && self.y < other.y + other.h
    }
}

/// Every text, field and control of a window, in the order its elements are laid, where it shows.
struct Survey {
    texts: Vec<Seen>,
    controls: Vec<Seen>,
    /// The boxes of the secret fields met so far: no text of theirs is read.
    secrets: Vec<Seen>,
    /// Where the element being read has its own corner, in the window: a popup's elements stand in its own.
    origin: (f32, f32),
    /// The next text is a section heading's, drawn in capitals though it reads as written.
    capitals: bool,
    /// The box of the heading text just read, which its twin element of the same item shares.
    heading: Option<Seen>,
}

/// The components that lay a modal layer over what is under them, as a dialog does.
const LAYERS: [&str; 8] =
    ["Dialog", "Picker", "Viewer", "StatsPopover", "PersonSheet", "NoteSheet", "ChannelSheet", "SearchSheet"];

/// The cards laid over a page that stays live under them, as the search suggestions: what they cover is not listed.
const COVERS: [&str; 1] = ["SuggestLayer::card"];

/// The popups the canvas lays over a click-catcher, as a menu: a menu, a person's popover, a role's card, an app's
/// About. A popover of a card's picture is not one, and the page under it is listed with it.
const CAUGHT: [&str; 5] = ["PopupMenu", "SheetPopup", "PersonPopup", "RolePopup", "AppPopup"];

/// What kind of control `element` is, as the canvas names them; none for what no one presses or types into. A list
/// item is one only where it is chosen among the others, as a channel row is: a message or a file in a list is not.
fn control(element: &ElementHandle) -> Option<&'static str> {
    match element.accessible_role()? {
        AccessibleRole::TextInput | AccessibleRole::Slider | AccessibleRole::Spinbox => Some("field"),
        AccessibleRole::ListItem => {
            element.accessible_item_selectable().filter(|selectable| *selectable).map(|_| "button")
        }
        AccessibleRole::Button
        | AccessibleRole::Checkbox
        | AccessibleRole::Combobox
        | AccessibleRole::RadioButton
        | AccessibleRole::Switch
        | AccessibleRole::Tab => Some("button"),
        _ => None,
    }
}

impl Survey {
    fn new() -> Survey {
        Survey {
            texts: Vec::new(),
            controls: Vec::new(),
            secrets: Vec::new(),
            origin: (0.0, 0.0),
            capitals: false,
            heading: None,
        }
    }

    /// `element`'s box, named `kind` and saying `text`, in the window's coordinates.
    fn seen(&self, element: &ElementHandle, kind: &'static str, text: &str) -> Seen {
        let mut seen = Seen::of(element, kind, text);
        seen.x += self.origin.0;
        seen.y += self.origin.1;
        seen
    }

    /// Lists `element`, whose popup's corner (or the window's) is at `origin` in the window.
    fn look(&mut self, element: &ElementHandle, origin: (f32, f32)) {
        self.origin = origin;
        if element.computed_opacity() < 0.01 {
            return;
        }
        // A modal layer makes what lies under it inert, so only it and what is laid after it are listed.
        if LAYERS.iter().any(|layer| headless::is_a(element, layer)) {
            self.texts.clear();
            self.controls.clear();
        }
        // A card hung over a live page hides what lies under it, though the page is not inert.
        if COVERS.iter().any(|card| element.id().as_deref() == Some(*card)) {
            let card = self.seen(element, "card", "");
            self.texts.retain(|seen| !card.meets(seen));
            self.controls.retain(|seen| !card.meets(seen));
        }
        if headless::is_a(element, "SectionHeading") {
            self.capitals = true;
        }
        if headless::is_a(element, "SecretField") {
            self.secrets.push(self.seen(element, "secret", ""));
        }
        let role = element.accessible_role();
        let label = element.accessible_label().unwrap_or_default();
        if headless::is_a(element, "Text")
            || headless::is_a(element, "StyledText")
            || role == Some(AccessibleRole::Text)
        {
            let mut seen = self.seen(element, "text", &label);
            seen.ink = ink(element);
            if self.capitals {
                self.capitals = false;
                seen.text = seen.text.to_uppercase();
                self.heading = Some(seen.clone());
            } else if self.heading.as_ref().is_some_and(|heading| same_box(heading, &seen)) {
                seen.text = seen.text.to_uppercase();
            }
            self.text(seen);
        }
        if role == Some(AccessibleRole::TextInput) {
            let seen = self.seen(element, "value", "");
            if !self.secrets.iter().any(|secret| secret.holds(&seen)) {
                let value = element.accessible_value().unwrap_or_default();
                let placeholder = element.accessible_placeholder_text().unwrap_or_default();
                if !value.trim().is_empty() {
                    self.field_text(Seen { text: value.trim().to_string(), ..seen });
                } else if !placeholder.trim().is_empty() {
                    self.field_text(Seen { kind: "placeholder", text: placeholder.trim().to_string(), ..seen });
                }
            }
        }
        if let Some(kind) = control(element) {
            let label = if label.trim().is_empty() && kind == "field" {
                element.accessible_placeholder_text().unwrap_or_default()
            } else {
                label
            };
            if !label.trim().is_empty() {
                let seen = self.seen(element, kind, &label);
                if !self.controls.iter().any(|known| same(known, &seen)) {
                    self.controls.push(seen);
                }
            }
        }
    }

    /// A run of text, once: an element made of a text lays it once, though its debug info names it twice, and a text
    /// made of another's words inside its room (a note, a callout) is read at its ink, not its room.
    fn text(&mut self, seen: Seen) {
        if seen.text.is_empty() || self.texts.iter().any(|known| says_in_field(known, &seen)) {
            return;
        }
        let told = |known: &Seen| {
            known.kind == seen.kind && known.text == seen.text && (known.holds(&seen) || seen.holds(known))
        };
        match self.texts.iter_mut().find(|known| told(known)) {
            Some(known) if known.holds(&seen) => *known = seen,
            Some(_) => {}
            None => self.texts.push(seen),
        }
    }

    /// A field's value or placeholder, from the field that names it: the editor inside it says the same again.
    fn field_text(&mut self, seen: Seen) {
        let told = |known: &Seen| {
            known.kind == seen.kind && known.text == seen.text && (known.holds(&seen) || seen.holds(known))
        };
        self.texts.retain(|known| !says_in_field(&seen, known));
        if !self.texts.iter().any(told) {
            self.texts.push(seen);
        }
    }
}

/// Whether `field` is a field's value or placeholder and `text` its visible text again, inside its box.
fn says_in_field(field: &Seen, text: &Seen) -> bool {
    matches!(field.kind, "value" | "placeholder") && text.kind == "text" && field.text == text.text && field.holds(text)
}

/// The colour `element` declares (`Label`'s `ink`) and the opacity it is drawn at.
fn ink(element: &ElementHandle) -> Option<(String, f32)> {
    Some((element.testable_property_value("ink")?.to_string(), element.computed_opacity()))
}

/// Whether two sightings fill the same box.
fn same_box(a: &Seen, b: &Seen) -> bool {
    (a.x - b.x).abs() < 0.5 && (a.y - b.y).abs() < 0.5 && (a.w - b.w).abs() < 0.5 && (a.h - b.h).abs() < 0.5
}

/// Whether two sightings are one: the same words in the same box.
fn same(a: &Seen, b: &Seen) -> bool {
    a.kind == b.kind
        && a.text == b.text
        && (a.x - b.x).abs() < 0.5
        && (a.y - b.y).abs() < 0.5
        && (a.w - b.w).abs() < 0.5
        && (a.h - b.h).abs() < 0.5
}

/// Lets the window and the model settle, as the host's loop does, and paints every picture the views name.
fn settle(drawn: &mut headless::Drawn) {
    drawn.settle(moment);
    for painted in drawn.shown.painted() {
        drawn.shown.picture(&painted, painting(&painted));
    }
    drawn.settle(moment);
}

/// `screen` drawn in `scheme` at the size of its canvas state, as the canvas draws it.
fn staged(screen: &Screen, size: Size, scheme: Scheme) -> headless::Drawn {
    let mut drawn = headless::Drawn::new(screen.fixture.window(), scheme, size.physical());
    // Settings keep the app as it stood when they opened, so the app is drawn once before the steps open them.
    settle(&mut drawn);
    (screen.then)(&mut drawn.window);
    settle(&mut drawn);
    match screen.press {
        Some(Reach::Press(label, nth)) => pressed_named(&mut drawn, size, label, nth),
        Some(Reach::Point(label, nth)) => pointed_named(&mut drawn, size, label, nth),
        Some(Reach::Menu(label, nth)) => {
            let Some(control) = survey(&drawn, size).controls.into_iter().filter(|seen| seen.text == label).nth(nth)
            else {
                panic!("no control {nth} labelled {label:?} to press with the right button");
            };
            right_pressed(&mut drawn, control.centre());
        }
        Some(Reach::MenuAt(x, y)) => right_pressed(&mut drawn, LogicalPosition::new(x, y)),
        None => {}
    }
    drawn
}

/// Whether `element` of an open popup says the popup is listed alone: a layer's own popup or one the canvas lays
/// over a click-catcher.
fn modal(element: &ElementHandle) -> bool {
    headless::is_a(element, "PopupMenu") || layered(element, &LAYERS) || layered(element, &CAUGHT)
}

/// Whether `element` is one of a component named in `names`.
fn layered(element: &ElementHandle, names: &[&str]) -> bool {
    element
        .id()
        .is_some_and(|id| names.iter().any(|name| id.strip_prefix(name).is_some_and(|rest| rest.starts_with("::"))))
}

/// What the window that shows `drawn` lists now, where it shows or not. A modal popup is listed with the other
/// popups, as what lies under them is inert, and a layer over another hides it too; a popover is listed with the page
/// under it.
fn walk(drawn: &headless::Drawn) -> Survey {
    let laid = headless::laid_in_popups(drawn.shown.component());
    let opened = |test: &dyn Fn(&ElementHandle) -> bool| {
        laid.iter().filter_map(|(element, popup)| popup.filter(|_| test(element))).map(|popup| popup.opened).max()
    };
    let floor = opened(&|element| layered(element, &LAYERS)).or_else(|| opened(&modal).map(|_| 0));
    let mut survey = Survey::new();
    for (element, popup) in
        laid.iter().filter(|(_, popup)| floor.is_none_or(|floor| popup.is_some_and(|popup| popup.opened >= floor)))
    {
        survey.look(element, popup.map_or((0.0, 0.0), |popup| popup.corner));
    }
    survey
}

/// What the window that shows `drawn` lists now: only what shows in it, as the canvas lists it.
fn survey(drawn: &headless::Drawn, size: Size) -> Survey {
    let (width, height) = (f32::from(size.width), f32::from(size.height));
    let mut survey = walk(drawn);
    let inside =
        |seen: &Seen| seen.w > 0.0 && seen.h > 0.0 && seen.y + seen.h > 0.0 && seen.x < width && seen.y < height;
    survey.texts.retain(inside);
    survey.controls.retain(inside);
    survey
}

fn escape(text: &str) -> String {
    let mut out = String::with_capacity(text.len() + 2);
    for c in text.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            c if u32::from(c) < 0x20 => out.push_str(&format!("\\u{:04x}", u32::from(c))),
            c => out.push(c),
        }
    }
    out
}

fn entry(found: &Seen, name: &str) -> String {
    let ink = found
        .ink
        .as_ref()
        .map(|(ink, opacity)| format!(",\"ink\":\"{ink}\",\"opacity\":{opacity}"))
        .unwrap_or_default();
    format!(
        "{{\"kind\":\"{}\",\"{name}\":\"{}\",\"x\":{},\"y\":{},\"w\":{},\"h\":{}{ink}}}",
        found.kind,
        escape(&found.text),
        found.x.round(),
        found.y.round(),
        found.w.round(),
        found.h.round()
    )
}

fn json(state: &str, scheme: &str, survey: &Survey) -> String {
    let texts: Vec<String> = survey.texts.iter().map(|found| entry(found, "text")).collect();
    let controls: Vec<String> = survey.controls.iter().map(|found| entry(found, "label")).collect();
    format!(
        "{{\"state\":\"{state}\",\"scheme\":\"{scheme}\",\"texts\":[\n{}\n],\"controls\":[\n{}\n]}}\n",
        texts.join(",\n"),
        controls.join(",\n")
    )
}

/// The `from` and `control` of each of the canvas's `{from, control, to}` edges, read without a JSON parser.
fn edges(file: &Path) -> Vec<(String, String)> {
    let text = std::fs::read_to_string(file).unwrap();
    let field = |object: &str, key: &str| -> Option<String> {
        let start = object.find(&format!("\"{key}\": \""))? + key.len() + 5;
        let rest = object.get(start..)?;
        let mut value = String::new();
        let mut chars = rest.chars();
        while let Some(c) = chars.next() {
            match c {
                '"' => return Some(value),
                '\\' => value.push(chars.next()?),
                c => value.push(c),
            }
        }
        None
    };
    text.split('}').filter_map(|object| Some((field(object, "from")?, field(object, "control")?))).collect()
}

/// What names a screen: its words and its fields' placeholders, without what was typed into its fields.
fn words(survey: &Survey) -> BTreeSet<String> {
    survey
        .texts
        .iter()
        .filter(|found| found.kind == "text" || found.kind == "placeholder")
        .map(|found| found.text.clone())
        .collect()
}

/// The words of every state, and in how many states each stands: the words every screen shares name none of them.
struct Prints {
    each: BTreeMap<String, BTreeSet<String>>,
    held: BTreeMap<String, usize>,
}

impl Prints {
    fn new(each: BTreeMap<String, BTreeSet<String>>) -> Prints {
        let mut held: BTreeMap<String, usize> = BTreeMap::new();
        for word in each.values().flatten() {
            *held.entry(word.clone()).or_default() += 1;
        }
        Prints { each, held }
    }

    /// How much two screens' words share, each word counting for less the more states hold it.
    fn similarity(&self, a: &BTreeSet<String>, b: &BTreeSet<String>) -> f64 {
        let weight = |word: &String| 1.0 / self.held.get(word).copied().unwrap_or(1).max(1) as f64;
        let both: f64 = a.intersection(b).map(weight).sum();
        let either: f64 = a.union(b).map(weight).sum();
        if either == 0.0 { 1.0 } else { both / either }
    }

    /// The state `after` is: the one whose words it shares most, or every one within 0.02 of it as "a or b", as the
    /// canvas names a tie; none below 0.8.
    fn name(&self, after: &BTreeSet<String>) -> Option<String> {
        let mut ranked: Vec<(&String, f64)> =
            self.each.iter().map(|(name, print)| (name, self.similarity(after, print))).collect();
        ranked.sort_by(|a, b| b.1.total_cmp(&a.1));
        let best = ranked.first()?.1;
        if best < 0.8 {
            return None;
        }
        let tied: Vec<&str> =
            ranked.iter().take_while(|(_, score)| best - score < 0.02).map(|(name, _)| name.as_str()).collect();
        Some(tied.join(" or "))
    }
}

/// Answers the loads a page opened by a press waits on, as the states that show them answer: the server's lists and the
/// device's probes, which the walker has no host to give.
fn answer_loads(window: &mut Window) {
    // A window before its first server has no place to ask the server's lists of.
    if let Some(owls) = window.places().first().map(|place| place.id()) {
        for message in [
            screens::PageMessage::Invites(Ok(invite_rows())),
            screens::PageMessage::WebhooksListed(Ok(webhook_rows(true))),
            screens::PageMessage::ServerHostingListed(Ok(hosting_told())),
        ] {
            at(window, owls, PlaceMessage::Page(message));
        }
    }
    window.update(WindowMessage::NoticesRead(Some(screens::harness::notices())), moment());
    for heard in [sound_listed(), screens::ProbeHeard::Loudness(-29), cameras_listed()] {
        window.update(WindowMessage::Probed(heard), moment());
    }
}

/// Where `control` leads from `screen`: the screen of the table whose words the result shares most.
fn follow(screen: &Screen, size: Size, control: &str, before: &Survey, prints: &Prints) -> String {
    let position = match control.strip_prefix("key ") {
        Some(_) => None,
        // At the control's own centre, as the canvas clicks it.
        None => match before.controls.iter().find(|found| found.text == control) {
            Some(found) => Some(found.centre()),
            None => return "missing".into(),
        },
    };
    let mut drawn = staged(screen, size, Scheme::Dark);
    {
        let window = drawn.shown.window();
        if let Some(position) = position {
            let button = PointerEventButton::Left;
            window.dispatch_event(WindowEvent::PointerMoved { position });
            window.dispatch_event(WindowEvent::PointerPressed { position, button });
            window.dispatch_event(WindowEvent::PointerReleased { position, button });
        } else {
            let text: SharedString = if control == "key Escape" { Key::Escape.into() } else { Key::Return.into() };
            window.dispatch_event(WindowEvent::KeyPressed { text: text.clone() });
            window.dispatch_event(WindowEvent::KeyReleased { text });
        }
    }
    settle(&mut drawn);
    answer_loads(&mut drawn.window);
    drawn.shown.show(&drawn.window);
    settle(&mut drawn);
    let after = words(&survey(&drawn, size));
    match prints.name(&after) {
        Some(name) => name,
        // An unnamed screen by all its words, so the canvas's heading for it can be found among them.
        None => format!("? {}", after.into_iter().collect::<Vec<_>>().join(" | ")),
    }
}

/// What a panic said, for a state that could not be built.
fn panicked(panic: &(dyn std::any::Any + Send)) -> String {
    panic
        .downcast_ref::<String>()
        .cloned()
        .or_else(|| panic.downcast_ref::<&str>().map(|said| (*said).to_string()))
        .unwrap_or_default()
}

fn main() -> ExitCode {
    // The interpreter reads at run time what the compiled build takes at its build: debug info and `@testable`.
    #[cfg(feature = "live")]
    for (name, value) in [("SLINT_EMIT_DEBUG_INFO", "1"), ("SLINT_ENABLE_EXPERIMENTAL_FEATURES", "testable")] {
        // SAFETY: the first statement of `main`, before any thread is spawned or the environment is read.
        unsafe { std::env::set_var(name, value) };
    }
    let args: Vec<String> = std::env::args().skip(1).collect();
    let flag = |name: &str| args.iter().position(|arg| arg == name).and_then(|at| args.get(at + 1)).cloned();
    let (Some(out), Some(canvas)) = (args.first().filter(|out| !out.starts_with("--")), flag("--canvas")) else {
        println!("usage: design OUT --canvas CANVAS_OUT [--states a,b] [--flows FILE] [--live]");
        return ExitCode::from(2);
    };
    let live = args.iter().any(|arg| arg == "--live");
    if live && cfg!(not(feature = "live")) {
        println!("--live redraws only in a build with `--features live`.");
        return ExitCode::from(2);
    }
    let out = PathBuf::from(out);
    let states = canvas_states(&Path::new(&canvas).join("states.tsv"));
    let problems = disagreements(&states);
    if !problems.is_empty() {
        for problem in &problems {
            println!("{problem}");
        }
        return ExitCode::FAILURE;
    }
    let sizes: BTreeMap<&str, Size> = states.iter().map(|state| (state.name.as_str(), state.size)).collect();
    let chosen: Option<Vec<String>> = flag("--states").map(|list| list.split(',').map(str::to_string).collect());
    // `settings.*` names every state whose name starts `settings.`.
    let takes = |each: &str, name: &str| each.strip_suffix('*').map_or(each == name, |start| name.starts_with(start));
    let wanted = |name: &str| chosen.as_ref().is_none_or(|list| list.iter().any(|each| takes(each, name)));
    let unknown: Vec<&String> =
        chosen.iter().flatten().filter(|each| !SCREENS.iter().any(|s| takes(each, s.name))).collect();
    if !unknown.is_empty() {
        println!("--states names no state: {unknown:?}");
        return ExitCode::from(2);
    }
    std::fs::create_dir_all(&out).unwrap();
    let render = || {
        let mut failed: Vec<(&'static str, String)> = Vec::new();
        for (scheme, word) in [(Scheme::Dark, "dark"), (Scheme::Light, "light")] {
            for screen in SCREENS.iter().filter(|screen| wanted(screen.name)) {
                if failed.iter().any(|(name, _)| *name == screen.name) {
                    continue;
                }
                let size = sizes[screen.name];
                let drawn = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                    let drawn = staged(screen, size, scheme);
                    (drawn.draw(), survey(&drawn, size))
                }));
                let (pixels, found) = match drawn {
                    Ok(drawn) => drawn,
                    Err(panic) => {
                        failed.push((screen.name, panicked(panic.as_ref())));
                        continue;
                    }
                };
                headless::write(&out.join(format!("{}-{word}.png", screen.name)), &pixels, size.physical());
                std::fs::write(out.join(format!("{}-{word}.json", screen.name)), json(screen.name, word, &found))
                    .unwrap();
                println!("{} {word}: {} texts, {} controls", screen.name, found.texts.len(), found.controls.len());
            }
        }
        failed
    };
    let failed = render();
    #[cfg(feature = "live")]
    if live {
        let slint = Path::new(ui::SLINT_DIR);
        println!("watching {}", slint.display());
        let redraw = || {
            let started = Instant::now();
            for (state, why) in render() {
                println!("{state} failed to build: {why}");
            }
            println!("redrawn in {:.2}s", started.elapsed().as_secs_f64());
        };
        if let Err(error) = ui::live::watch(slint, redraw) {
            println!("The .slint files could not be watched: {error}.");
            return ExitCode::FAILURE;
        }
    }
    let failed = failed.iter().map(|(state, why)| (*state, format!("failed to build: {why}")));
    let not_built: Vec<String> = NOT_BUILT
        .iter()
        .map(|(state, phase)| (*state, (*phase).to_string()))
        .chain(failed)
        .map(|(state, phase)| format!("{{\"state\":\"{}\",\"phase\":\"{}\"}}", escape(state), escape(&phase)))
        .collect();
    std::fs::write(out.join("not-built.json"), format!("[{}]\n", not_built.join(",\n"))).unwrap();
    let Some(file) = flag("--flows") else { return ExitCode::SUCCESS };
    let surveys: BTreeMap<&str, Survey> = SCREENS
        .iter()
        .filter_map(|screen| {
            let size = sizes[screen.name];
            let found = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                survey(&staged(screen, size, Scheme::Dark), size)
            }));
            Some((screen.name, found.ok()?))
        })
        .collect();
    let prints = Prints::new(surveys.iter().map(|(name, found)| ((*name).to_string(), words(found))).collect());
    let edges = edges(Path::new(&file));
    let mut lines = Vec::new();
    for (at, (from, control)) in edges.iter().enumerate() {
        let Some(screen) = SCREENS.iter().find(|screen| screen.name == from) else { continue };
        let Some(before) = surveys.get(screen.name) else { continue };
        let size = sizes[screen.name];
        let to =
            std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| follow(screen, size, control, before, &prints)))
                .unwrap_or_else(|panic| format!("? failed: {}", panicked(panic.as_ref())));
        println!("flow {}/{}: {from} › {control} → {to}", at + 1, edges.len());
        lines.push(format!(
            "{{\"from\":\"{}\",\"control\":\"{}\",\"to\":\"{}\"}}",
            escape(from),
            escape(control),
            escape(&to)
        ));
    }
    std::fs::write(out.join("flows.json"), format!("[\n{}\n]\n", lines.join(",\n"))).unwrap();
    ExitCode::SUCCESS
}

/// The picture the host holds for Night Owls.
const OWL: proto::files::FileId = proto::files::FileId::from_bytes([7; proto::files::FileId::LEN]);

/// `window` with Night Owls's picture said and held by the host.
fn pictured(window: &mut Window) {
    let owls = owls_of(window);
    let colour = proto::rules::Colour::parse("#4641D9").ok();
    let identity = terms::ServerIdentity { name: Some("Night Owls".into()), colour, picture: Some(OWL) };
    let offers = screens::Offers { served: screens::Served::read(&[]), limits: window.places()[0].file_limits() };
    let changed = screens::ServerMessage::ServerChanged { identity, offers, banner: Some(BANNER) };
    at(window, owls, PlaceMessage::Server(changed));
    at(window, owls, PlaceMessage::Server(screens::ServerMessage::PictureReady(OWL)));
    at(window, owls, PlaceMessage::Server(screens::ServerMessage::PictureReady(BANNER)));
}

fn channel_key(id: &str) -> screens::ListKey {
    screens::ListKey::Channel(screens::harness::channel_id(id))
}

fn category_key(id: &str) -> screens::ListKey {
    screens::ListKey::Category(terms::CategoryId::parse(id).expect("an id"))
}

fn list_menu(window: &mut Window, owls: PlaceId, key: screens::ListKey) {
    window.update(WindowMessage::ListMenu(owls, key), moment());
}

/// Night Owls offering to keep the list's view, so the list's menu holds its check.
fn keeping_the_view(window: &mut Window) {
    let owls = owls_of(window);
    let clock = screens::harness::Clock(Instant::now());
    screens::harness::offering(window, &clock, owls, &[proto::chatkord_v1::Feature::ChannelListView]);
}

/// Duplicate channel picked in #general's menu: the dialog holds its name.
fn duplicate_general(window: &mut Window) {
    let owls = owls_of(window);
    list_pick(window, owls, channel_key("general"), screens::ListPick::Duplicate);
}

/// `pick` chosen in the menu of the row `key`.
fn list_pick(window: &mut Window, owls: PlaceId, key: screens::ListKey, pick: screens::ListPick) {
    list_menu(window, owls, key.clone());
    window.update(WindowMessage::ListPick(owls, key, pick), moment());
}

/// A profile as the server answers it for `who`: pronouns where given, a bio, the day they joined (seconds since the
/// epoch) and the host's banner where `banner` says.
fn read_profile(who: &str, pronouns: Option<&str>, bio: &str, since: i64, banner: bool) -> screens::PeopleMessage {
    let profile = proto::chatkord_v1::Profile {
        pronouns: pronouns.map(Into::into),
        bio: Some(bio.into()),
        banner: banner.then(|| PROFILE_BANNER.to_string()),
        banner_width: if banner { 680 } else { 0 },
        banner_height: if banner { 240 } else { 0 },
        member_since: Some(since),
        ..proto::chatkord_v1::Profile::default()
    };
    screens::PeopleMessage::Profile { user_id: screens::harness::member(who), answer: Ok(profile) }
}

/// `who` online with `words` for a custom status, as everyone is shown them.
fn custom_status(window: &mut Window, owls: PlaceId, who: &str, words: &str) {
    let status = proto::chatkord_v1::CustomStatus { words: Some(words.into()), emoji: None, until: None };
    let custom = proto::status::Worded::read(&status, screens::harness::WALL).ok();
    let seen = screens::PresenceSeen { shown: proto::status::Shown::Online, custom };
    let told = screens::PeopleMessage::Presence { generation: 7, shown: vec![(screens::harness::member(who), seen)] };
    at(window, owls, PlaceMessage::People(told));
}

/// grace's bio, as the canvas gives it: longer than a card shows.
const GRACE_BIO: &str = "Night owl, amateur astronomer and keeper of this server's star charts. Ask me about the next \
    meteor shower, the darkest skies within an hour's drive, or how to keep a telescope's mirror clean. Weekends are \
    for long exposures, cold fingers and far too much tea, and I post the best frames in #clips.";

/// grace holding Hosts and out stargazing.
fn grace_out(window: &mut Window, owls: PlaceId) {
    people(window, owls, &[HOSTS_ROLE]);
    custom_status(window, owls, "grace", "Out stargazing until late");
}

/// grace's profile as read: she/her, her bio, a member since 14 March 2026.
fn grace_read(window: &mut Window, owls: PlaceId) {
    at(window, owls, PlaceMessage::People(read_profile("grace", Some("she/her"), GRACE_BIO, 1_773_489_600, true)));
}

/// #general's topic, short enough for its header.
const SHORT_TOPIC: &str = "Game night on Fridays";
/// One its header cuts and fades.
const LONG_TOPIC: &str = "Plans, games and late-night chat. Game night is every Friday at 21:00; post your picks in \
                          #ideas by Thursday, and keep spoilers in #clips behind a spoiler tag.";

/// #general's topic told as `text`.
fn topic(window: &mut Window, text: &str) {
    let owls = owls_of(window);
    screens::harness::general_topic(window, &screens::harness::Clock(Instant::now()), owls, Some(text), 1_000);
}

/// Words and a filter typed in the header's search field.
fn search_typed(window: &mut Window) {
    let owls = owls_of(window);
    window.update(
        WindowMessage::At(owls, PlaceMessage::Search(screens::SearchMessage::Type(SEARCH_TYPED.into()))),
        moment(),
    );
}

/// The header's search field, as a screen reader names it at the server of these states.
const SEARCH_FIELD: &str = "Search Night Owls";

/// "from:" typed in the header's search field, whose focus a press puts there: the members are offered.
fn search_suggested(window: &mut Window) {
    let owls = owls_of(window);
    let say = |window: &mut Window, message| {
        window.update(WindowMessage::At(owls, PlaceMessage::Search(message)), moment());
    };
    say(window, screens::SearchMessage::Type("from:".into()));
    say(window, screens::SearchMessage::Caret(5));
}

/// The device's two latest searches kept, the field empty: the keys are offered with the searches under them.
fn search_recalled(window: &mut Window) {
    let owls = owls_of(window);
    let say = |window: &mut Window, message| {
        window.update(WindowMessage::At(owls, PlaceMessage::Search(message)), moment());
    };
    for typed in ["from:ada game night", "dice"] {
        say(window, screens::SearchMessage::Type(typed.into()));
        say(window, screens::SearchMessage::Run);
        say(window, screens::SearchMessage::Close);
    }
    say(window, screens::SearchMessage::Clear);
}

/// What the results column's state asks: a word two of #general's plain messages hold.
const SEARCH_FOUND: &str = "time";

/// [`SEARCH_FOUND`] asked from the header's field and answered: its results stand in the members column's place.
fn search_found(window: &mut Window) {
    use screens::chat::{Fields, Found, Home, Results};
    let owls = owls_of(window);
    let say = |window: &mut Window, message| {
        window.update(WindowMessage::At(owls, PlaceMessage::Search(message)), moment());
    };
    say(window, screens::SearchMessage::Type(SEARCH_FOUND.into()));
    say(window, screens::SearchMessage::Run);
    let found = general()
        .into_iter()
        .rev()
        .filter(|message| matches!(message.place, 5 | 6))
        .map(|message| Found {
            message,
            timeline: screens::harness::general_timeline(),
            home: Home::Timeline,
            files: Vec::new(),
            in_body: true,
        })
        .collect();
    let query = Fields { words: SEARCH_FOUND.into(), ..Fields::default() };
    let page = Ok(Results { found, older: false });
    say(window, screens::SearchMessage::Answered { query: Box::new(query), before: None, page });
}

/// A phone's round search pressed: the search sheet, its field focused and its keys offered under it.
fn search_sheet(window: &mut Window) {
    window.update(WindowMessage::SearchSheet, moment());
}

/// The same sheet with [`SEARCH_FOUND`] asked in it and answered: "2 results" and the matches under its button.
fn search_sheet_found(window: &mut Window) {
    search_sheet(window);
    search_found(window);
}

/// What the header's search field holds in its states: a filter, short enough for the field at its medium width.
const SEARCH_TYPED: &str = "from:ada";

/// #general's long topic opened whole from its header.
fn topic_opened(window: &mut Window) {
    topic(window, LONG_TOPIC);
    let owls = owls_of(window);
    window.update(WindowMessage::OpenTopic(owls), moment());
}

/// The words Bo's masked rules link shows.
const RULES_SHOWN: &str = "on the site";

/// Bo's rules link in #general written masked, as the server tells it again: its words in the link's place.
fn rules_masked(window: &mut Window) {
    let owls = owls_of(window);
    let mut message = general().into_iter().find(|message| message.place == 11).expect("Bo's rules");
    let text = format!("rules for the new one are [{RULES_SHOWN}]({RULES_LINK})");
    message.body = marked(11, "bo", 0, &text, &[(RULES_LINK, screens::chat::MarkKind::Link)]).body;
    message.revision = 101;
    let timeline = screens::harness::general_timeline();
    at(
        window,
        owls,
        PlaceMessage::Discussion(screens::DiscussionMessage::Told { timeline, message: Box::new(message) }),
    );
}

/// Bo's masked rules link pressed: the warning before it leaves the app.
fn rules_link_pressed(window: &mut Window) {
    rules_masked(window);
    let owls = owls_of(window);
    window.update(WindowMessage::Clicked(owls, screens::Clicked::Link(RULES_LINK.into())), moment());
}

/// Bo's and Ada's links written `<https://…>`: drawn as links without their brackets, Bo's one plain link keeping
/// its card, Ada's earning none, and the draft below holding a bracketed link the composer previews nothing for.
fn links_bracketed(window: &mut Window) {
    let owls = owls_of(window);
    let grace = said(11, "grace", tonight(21, 2), "anything to read before Thursday?");
    let mut bo = marked(
        12,
        "bo",
        tonight(21, 5),
        &format!("rules {RULES_LINK} and maps <{MAPS_LINK}>"),
        &[(RULES_LINK, screens::chat::MarkKind::Link), (MAPS_LINK, screens::chat::MarkKind::Link)],
    );
    bo.preview = Some(screens::chat::Card {
        url: RULES_LINK.into(),
        host: "games.example.invalid".into(),
        title: "House rules for Thursday night".into(),
        description: "Who brings the board, how scoring works when someone leaves early, and the snack rota.".into(),
        picture: Some(screens::chat::CardPicture {
            file: DICE.file,
            width: 1600,
            height: 1200,
            thumbnail: DICE.thumbnail,
        }),
    });
    let draft = format!("the old page is <{OLD_LINK}>, ignore it");
    let ada = marked(13, ME, tonight(21, 7), &draft, &[(OLD_LINK, screens::chat::MarkKind::Link)]);
    let page = screens::chat::Page { messages: vec![grace, bo, ada], older: false, newer: false, revision: 100 };
    at(
        window,
        owls,
        PlaceMessage::Discussion(screens::DiscussionMessage::Page {
            timeline: screens::harness::general_timeline(),
            end: None,
            page: Ok(page),
        }),
    );
    at(window, owls, PlaceMessage::Server(screens::ServerMessage::FileReady(DICE.thumbnail)));
    at(window, owls, PlaceMessage::Discussion(screens::DiscussionMessage::Draft(draft)));
}

/// grace's card opened from the members column, her profile read.
fn grace_card(window: &mut Window) {
    let owls = owls_of(window);
    grace_out(window, owls);
    window
        .update(WindowMessage::Person(owls, screens::harness::member("grace"), screens::PersonFrom::Members), moment());
    grace_read(window, owls);
}

/// Grace's mobile sheet with its Note card pressed: the note's sheet over it, empty. The card lies past the phone's
/// foot, so it is pressed by what a press sends.
fn grace_note_sheet(window: &mut Window) {
    grace_card(window);
    window.update(WindowMessage::PersonCardPick(screens::PersonCardPick::Note), moment());
}

/// The words #general's topic says in its channel sheet.
const SHEET_TOPIC: &str = "Say hello, share what you are building, and keep each thread on its subject so the channel \
                           stays easy to read for everyone who joins later in the week.";

/// #general's sheet on a phone, its title pressed: the channel's mark, topic, quick actions and its members.
fn channel_sheet(window: &mut Window) {
    topic(window, SHEET_TOPIC);
    let owls = owls_of(window);
    window.update(WindowMessage::Details(owls, screens::Pane::Content), moment());
}

/// Bo's conversation on a phone, its title pressed: Bo's picture, name and status, More, and the two of them listed.
fn conversation_sheet(window: &mut Window) {
    home_conversation(window, "bo", &["see you Saturday?"], true);
    let owls = owls_of(window);
    window.update(WindowMessage::Details(owls, screens::Pane::Home), moment());
}

/// The same sheet on its Pins tab, Bo's board game night pinned.
fn channel_sheet_pins(window: &mut Window) {
    channel_sheet(window);
    let owls = owls_of(window);
    let pins = screens::DetailsMessage::Tab(screens::DetailsTab::Pins);
    window.update(WindowMessage::DetailsAct(pins), moment());
    let mut pinned = screens::harness::said(2, 7, "bo", "the board game night moved to Friday");
    pinned.pinned_at = Some(1_763_035_200);
    let page = screens::chat::Page { messages: vec![pinned], older: false, newer: false, revision: 8 };
    let told = screens::DiscussionMessage::Pins { timeline: screens::harness::general_timeline(), page: Ok(page) };
    at(window, owls, PlaceMessage::Discussion(told));
}

/// Bo's card, with no banner: the header is his colour; they/them, a member since 2 June 2026.
fn bo_card_bare(window: &mut Window) {
    let owls = owls_of(window);
    people(window, owls, &[HOSTS_ROLE]);
    window.update(WindowMessage::Person(owls, screens::harness::member("bo"), screens::PersonFrom::Members), moment());
    let bio = "Board games every Friday. Bring snacks.";
    at(window, owls, PlaceMessage::People(read_profile("bo", Some("they/them"), bio, 1_780_401_600, false)));
}

/// Ada's own card, opened from her account bar: a moderator writing release notes, a member since 9 January 2026.
fn own_card(window: &mut Window) {
    let owls = owls_of(window);
    custom_status(window, owls, ME, "Writing release notes");
    own_card_unset(window);
}

/// Ada's own card as `own_card` opens it, with no custom status held.
fn own_card_unset(window: &mut Window) {
    let owls = owls_of(window);
    people(window, owls, &[HOSTS_ROLE]);
    let held = screens::PeopleMessage::Roles {
        user_id: screens::harness::member(ME),
        roles: vec![screens::harness::role_id(MODS_ROLE)],
    };
    at(window, owls, PlaceMessage::People(held));
    window.update(WindowMessage::Person(owls, screens::harness::member(ME), screens::PersonFrom::AccountBar), moment());
    let bio = "Runs this server. Ask me anything about the rules.";
    at(window, owls, PlaceMessage::People(read_profile(ME, Some("she/her"), bio, 1_767_960_000, true)));
}

/// Ada's microphone muted from her panel.
fn muted(window: &mut Window) {
    let owls = owls_of(window);
    at(window, owls, PlaceMessage::Call(screens::CallMessage::ToggleMute));
}

/// Ada left Lounge and joined it again, its room not answered yet.
fn joining_again(window: &mut Window) {
    let owls = owls_of(window);
    at(window, owls, PlaceMessage::Call(screens::CallMessage::Leave));
    at(window, owls, PlaceMessage::Call(screens::CallMessage::CallOver(None)));
    at(window, owls, PlaceMessage::Lobby(screens::LobbyMessage::Join(screens::harness::channel_id("lounge"))));
}

/// Lounge joined from #general and never reached.
fn join_failed(window: &mut Window) {
    let owls = owls_of(window);
    at(window, owls, PlaceMessage::Lobby(screens::LobbyMessage::Join(screens::harness::channel_id("lounge"))));
    let unreached = screens::End::Unreached(terms::LinkError::Timeout);
    at(window, owls, PlaceMessage::Call(screens::CallMessage::CallOver(Some(unreached))));
}

/// Seven servers more remembered after Book club, each signed in, the last holding a mention: more than the rail shows.
fn more_servers(window: &mut Window) {
    let more = [
        ("chess.example.invalid", "Chess Club"),
        ("film.example.invalid", "Film Night"),
        ("rust.example.invalid", "Rust Users"),
        ("pixel.example.invalid", "Pixel Workshop"),
        ("allotment.example.invalid", "Garden Allotment"),
        ("quiz.example.invalid", "Quiz Zone"),
        ("lantern.example.invalid", "Lantern Hall"),
    ];
    let servers: Vec<Server> = more.iter().map(|(host, name)| server(host, name, None)).collect();
    *window = with_more(in_lounge_reading, servers);
    let last = window.places().last().map(screens::Place::id).expect("the servers added");
    let mut listed = channels_of(&book_club());
    let general = listed.standings.entry(screens::harness::channel_id("general")).or_default();
    (general.unread, general.mentions) = (1, 1);
    at(window, last, PlaceMessage::Lobby(screens::LobbyMessage::Channels(Ok(Box::new(listed)))));
}

/// Book club (3 mentions), Chess club and Film club (2) gathered in one folder under Night Owls, `open` or folded.
fn clubs(window: &mut Window, open: bool) {
    let more = [("chess.example.invalid", "Chess club"), ("film.example.invalid", "Film club")];
    let servers: Vec<Server> = more.iter().map(|(host, name)| server(host, name, None)).collect();
    *window = in_general_with(servers.clone());
    let film = window.places().last().map(screens::Place::id).expect("the servers added");
    let mut listed = channels_of(&servers[1]);
    listed.standings.entry(screens::harness::channel_id("general")).or_default().mentions = 2;
    at(window, film, PlaceMessage::Lobby(screens::LobbyMessage::Channels(Ok(Box::new(listed)))));
    let room = screens::frame::Room { width: 1280.0, height: 768.0 };
    let servers = |window: &Window| -> Vec<usize> {
        let rows = window.rail(room).rows;
        (0..rows.len()).filter(|at| matches!(rows[*at], screens::RailRow::Server(..))).collect()
    };
    let at_top = servers(window);
    let drag = window.rail_drag(at_top[2], at_top[1], 0.9).expect("Chess club onto Book club makes a folder");
    window.update(WindowMessage::RailDrop(drag), moment());
    let rows = window.rail(room).rows;
    let folder = rows.iter().position(|row| matches!(row, screens::RailRow::Folder(_))).expect("the folder");
    let film = servers(window)[1];
    let drag = window.rail_drag(film, folder, 0.9).expect("Film club onto the folder joins it");
    window.update(WindowMessage::RailDrop(drag), moment());
    if open {
        window.update(WindowMessage::RailFolder(clubs_folder(window)), moment());
    }
}

/// The folder `clubs` made.
fn clubs_folder(window: &Window) -> choices::FolderId {
    window
        .arranged()
        .entries()
        .iter()
        .find_map(|entry| match entry {
            choices::Entry::Folder(folder) => Some(folder.id),
            choices::Entry::Server(_) => None,
        })
        .expect("the folder")
}

/// Night Owls's list told again with Lounge holding eight at most and Quiet corner five: each counts its people
/// against it, Lounge its four and the empty corner none.
fn voice_limits(window: &mut Window) {
    let owls = owls_of(window);
    let mut listed = channels_of(&night_owls());
    for (channel, limit) in listed.voice.iter_mut().zip([8, 5]) {
        channel.limit = proto::rules::VoiceLimit::of(limit);
    }
    listed_again(window, owls, listed);
}

/// Night Owls's list told again with twelve more channels in Projects, past the list's foot, the last unread: the
/// list hangs its "New messages" pill over its foot.
fn many_projects(window: &mut Window) {
    let owls = owls_of(window);
    let mut listed = channels_of(&night_owls());
    let projects = terms::CategoryId::parse("projects").expect("an id");
    for at_place in 1..=12 {
        let id = screens::harness::channel_id(&format!("project-{at_place:02}"));
        listed.text.push(screens::TextChannel {
            id: id.clone(),
            name: format!("project-{at_place:02}"),
            timeline: screens::harness::general_timeline(),
            revision: 0,
            topic: None,
        });
        let placement = screens::Placement { category: Some(projects.clone()), position: at_place };
        listed.placed.insert(id, placement);
    }
    listed.standings.entry(screens::harness::channel_id("project-12")).or_default().unread = 2;
    listed_again(window, owls, listed);
}

/// `listed` told as Night Owls's list, each channel holding the member's words as `now_holding` gives them.
fn listed_again(window: &mut Window, owls: PlaceId, mut listed: screens::ChannelList) {
    let grants = member_words();
    let ids: Vec<_> =
        listed.text.iter().map(|channel| channel.id.clone()).chain(listed.voice.iter().map(|c| c.id.clone())).collect();
    for channel_id in ids {
        listed.standings.entry(channel_id).or_default().grants = grants;
    }
    at(window, owls, PlaceMessage::Lobby(screens::LobbyMessage::Channels(Ok(Box::new(listed)))));
}

/// Home pressed on the rail with grace's conversation open: her three unread messages under the New line, which is
/// kept after the server has told them read, so her row reads as read.
fn home_opened(window: &mut Window) {
    let lines = ["did you see the clip I posted?", "the one from Saturday", "you're in it, look at the end"];
    home_conversation(window, "grace", &lines, true);
    let slid = Moment { now: moment().now + design::RAIL_DM_GONE, ..moment() };
    window.update(WindowMessage::Tick, slid);
}

/// [`home_opened`] with a word asked from the conversation's own search field and nothing found: the results column
/// stands beside the conversation.
fn home_searched(window: &mut Window) {
    home_opened(window);
    let owls = owls_of(window);
    let say = |window: &mut Window, message| {
        window.update(WindowMessage::At(owls, PlaceMessage::HomeSearch(message)), moment());
    };
    say(window, screens::SearchMessage::Type(HOME_SEARCHED.into()));
    say(window, screens::SearchMessage::Run);
    let asked =
        window.places().iter().find(|place| place.id() == owls).and_then(|place| place.search_of(screens::Pane::Home));
    let Some(screens::SearchStage::Asking(query)) = asked.map(|search| search.stage.clone()) else {
        panic!("the conversation's search asked: {asked:?}");
    };
    let page = Ok(screens::chat::Results { found: Vec::new(), older: false });
    say(window, screens::SearchMessage::Answered { query: Box::new(query), before: None, page });
}

/// What [`home_searched`] asks: a word grace's conversation does not hold.
const HOME_SEARCHED: &str = "dice";

/// Home pressed on the rail with Bo's conversation open: grace's three messages are still unread and her row says so.
fn home_unread(window: &mut Window) {
    home_conversation(window, "bo", &["see you Saturday?"], false);
}

/// Home's conversation with `with` opened, its `lines` the last of it after one already read; `told_read` for the
/// server telling them read as the conversation opens.
fn home_conversation(window: &mut Window, with: &str, lines: &[&str], told_read: bool) {
    let owls = owls_of(window);
    window.update(WindowMessage::Zone(screens::chat::TimeZone::UTC), moment());
    window.update(WindowMessage::Today(screens::chat::Date::constant(2026, 12, 9)), moment());
    window.update(WindowMessage::Home, moment());
    let conversation = terms::ConversationId::parse(&format!("c-{with}")).expect("a conversation id");
    window.update(WindowMessage::HomeOpen(owls, conversation), moment());
    let timeline = screens::harness::timeline_id(&format!("t-c-{with}"));
    let places = 2_u64..;
    let messages: Vec<_> = lines
        .iter()
        .zip(places)
        .map(|(line, place)| said(place, with, tonight(21, 20) + 60 * place.cast_signed(), line))
        .collect();
    let last = 1 + u64::try_from(messages.len()).unwrap_or(0);
    let page = screens::chat::Page { messages, older: false, newer: false, revision: 200 };
    let told = screens::DiscussionMessage::Page { timeline: timeline.clone(), end: None, page: Ok(page) };
    at(window, owls, PlaceMessage::Discussion(told));
    if told_read {
        let standing = screens::TimelineStanding { read: last, ..Default::default() };
        at(window, owls, PlaceMessage::Talk(screens::TalkMessage::Standing { timeline, standing }));
    }
}

/// One's own card's "Set a custom status" with no status held: the dialog over #general, the draft typed.
fn custom_status_dialog(window: &mut Window) {
    own_card_unset(window);
    window.update(WindowMessage::PersonCardPick(screens::PersonCardPick::CustomStatus), moment());
    let typed = screens::CustomMessage::Typed("Writing release notes".into());
    window.update(WindowMessage::CustomStatus(typed), moment());
}

/// The mobile window with no channel open: the navigation page's channel list over the content, the bottom bar under it.
fn bottom_bar_shown(window: &mut Window) {
    window.update(WindowMessage::Tab(screens::Tab::Home), moment());
}

/// The mobile bottom bar's You: one's own page, with the custom status and the bio of `own_card`.
fn you_page(window: &mut Window) {
    let owls = owls_of(window);
    custom_status(window, owls, ME, "Writing release notes");
    let bio = "Runs this server. Ask me anything about the rules.";
    at(window, owls, PlaceMessage::People(read_profile(ME, Some("she/her"), bio, 1_767_960_000, true)));
    window.update(WindowMessage::Tab(screens::Tab::You), moment());
}

/// Sam, offline and holding no role but the default one, opened from the members column: a member since 21 September
/// 2026.
fn sam_card(window: &mut Window) {
    let owls = owls_of(window);
    people(window, owls, &[HOSTS_ROLE]);
    let sam = screens::harness::member("sam");
    let person = screens::Named { name: "Sam".into(), colour: None, roles: Vec::new(), picture: None };
    at(window, owls, PlaceMessage::People(screens::PeopleMessage::Arrived { user_id: sam.clone(), person }));
    window.update(WindowMessage::Person(owls, sam, screens::PersonFrom::Members), moment());
    at(window, owls, PlaceMessage::People(read_profile("sam", None, "Mostly reading along.", 1_789_992_000, false)));
}

/// grace's profile dialog, her profile read.
fn grace_profile(window: &mut Window) {
    let owls = owls_of(window);
    grace_out(window, owls);
    window.update(WindowMessage::Profile(owls, screens::harness::member("grace")), moment());
    grace_read(window, owls);
}

/// grace's profile dialog with a note typed in its field.
fn grace_profile_noted(window: &mut Window) {
    grace_profile(window);
    let typed = screens::ProfileDialogMessage::Typed("Met at the spring star party.".into());
    window.update(WindowMessage::Dialog(screens::DialogMessage::Profile(typed)), moment());
}

/// grace's profile dialog with its More menu open.
fn grace_profile_more(window: &mut Window) {
    grace_profile(window);
    let more = screens::DialogMessage::Profile(screens::ProfileDialogMessage::More);
    window.update(WindowMessage::Dialog(more), moment());
}

/// A picture picked and read at 1200 by 900 (a banner at 1920 by 1080) on the account's profile page, for its avatar or its banner.
fn cropping_profile(window: &mut Window, banner: bool) {
    use screens::picture_row::{Message as Row, Picked};
    profile(window);
    let owls = owls_of(window);
    let choose = if banner {
        screens::PageMessage::Profile(screens::ProfileMessage::Banner(Row::Choose))
    } else {
        screens::PageMessage::Avatar(Row::Choose)
    };
    at(window, owls, PlaceMessage::Page(choose));
    at(window, owls, PlaceMessage::Page(screens::PageMessage::Picture(Row::Picked(Picked::File(vec![0; 16])))));
    at(
        window,
        owls,
        PlaceMessage::Page(screens::PageMessage::Picture(Row::Read(Ok(if banner {
            (1920, 1080)
        } else {
            (1200, 900)
        })))),
    );
}

/// A picture picked for the server's banner on Overview, read at 1920 by 1080 so it may go uncropped, or for its icon
/// at 1200 by 900.
fn cropping_server(window: &mut Window, banner: bool) {
    use screens::picture_row::{Message as Row, Picked};
    server_overview(window, None);
    let owls = owls_of(window);
    let which = if banner { OverviewMessage::Banner(Row::Choose) } else { OverviewMessage::Picture(Row::Choose) };
    at(window, owls, PlaceMessage::Page(screens::PageMessage::Overview(which)));
    at(window, owls, PlaceMessage::Page(screens::PageMessage::Picture(Row::Picked(Picked::File(vec![0; 16])))));
    at(
        window,
        owls,
        PlaceMessage::Page(screens::PageMessage::Picture(Row::Read(Ok(if banner {
            (1920, 1080)
        } else {
            (1200, 900)
        })))),
    );
}

/// The people in a voice channel this account is not in, each at the bottom of the roles' order.
fn occupants_placed(names: &[&str]) -> Vec<screens::Occupant> {
    names
        .iter()
        .map(|name| screens::Occupant {
            user_id: screens::harness::member(&name.to_lowercase()),
            colour: None,
            name: (*name).into(),
            state: choices::State::default(),
            sharing: false,
            camera: false,
            held: choices::Held::default(),
            listener: false,
            place: proto::rules::Place::BOTTOM,
        })
        .collect()
}

/// Who is in Lounge while this account is not: grace, Bo muted and mira muted and deafened, as the canvas lists them.
/// The core holds no speaking for a room one is not in, so grace's ring is the one thing missing.
fn lounge_people() -> Vec<screens::Occupant> {
    let mut seated = occupants_placed(&["grace", "Bo", "mira"]);
    seated[1].state = choices::State { mic_muted: true, deafened: false };
    seated[2].state = choices::State { mic_muted: true, deafened: true };
    seated
}

/// Lounge listed with [`lounge_people`].
fn lounge_seated(window: &mut Window, owls: PlaceId) {
    let lounge = screens::harness::channel_id("lounge");
    let told = screens::LobbyMessage::Occupancy { channel_id: lounge, people: lounge_people() };
    at(window, owls, PlaceMessage::Lobby(told));
}

/// The server greeting with every switch on.
fn serves(window: &mut Window, owls: PlaceId) {
    let served = screens::Served::read(&[]);
    at(window, owls, PlaceMessage::Server(screens::ServerMessage::Serves(served)));
}
