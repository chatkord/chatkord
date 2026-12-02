//! The settings: the list of pages and the open page, as `screens::Window` says them. This device's pages (Appearance,
//! Voice and video, Notifications, Startup and window, About), the account's page, and every page of the open server's
//! settings are drawn.

mod about;
pub(super) mod access;
mod account;
mod appearance;
mod channels;
mod emoji;
mod invites;
mod members;
mod notifications;
mod overview;
pub(super) mod reorder;
mod roles;
mod server_about;
mod shared;
mod startup;
mod voice;
mod webhooks;

use super::Held;
use crate::{AppWindow, CalloutView, NavGroup, NavItem, Send, Settings, SettingsPage, SettingsShown, SettingsView};
use screens::frame::{Room, SettingsShown as Shown};
use screens::{
    DevicePage, Page, PageMessage, Place, PlaceId, PlaceMessage, SettingsHeading, SettingsTarget, SettingsTitle,
    Subject, Window, WindowMessage,
};
use slint::{ComponentHandle, ModelRc, SharedString, VecModel};
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use words::{Phrase, Words};

/// What the settings keep between shows: the list's groups and each one's pages with what pressing each sends, the
/// open server, and each page's models.
pub(super) struct Kept {
    nav: Rc<VecModel<NavGroup>>,
    pages: RefCell<Vec<Rc<VecModel<NavItem>>>>,
    acts: RefCell<Vec<Option<WindowMessage>>>,
    close: RefCell<Option<WindowMessage>>,
    /// Whether settings were open at the last show, which is when the picture behind them was taken.
    behind: Cell<bool>,
    /// The server whose page is open.
    place: Cell<Option<PlaceId>>,
    /// What the heading line's action, the one beside it and its Back send.
    action: RefCell<Option<WindowMessage>>,
    also: RefCell<Option<WindowMessage>>,
    back: RefCell<Option<WindowMessage>>,
    notices: Rc<VecModel<CalloutView>>,
    subjects: RefCell<Vec<Subject>>,
    appearance: appearance::Models,
    about: about::Models,
    voice: voice::Models,
    overview: overview::Models,
    roles: roles::Models,
    channels: channels::Models,
    emoji: emoji::Models,
    webhooks: webhooks::Models,
    invites: invites::Models,
    members: members::Models,
    server_about: server_about::Models,
}

impl Kept {
    /// Nothing listed.
    pub(super) fn new() -> Kept {
        Kept {
            nav: Rc::new(VecModel::default()),
            pages: RefCell::new(Vec::new()),
            acts: RefCell::new(Vec::new()),
            close: RefCell::new(None),
            behind: Cell::new(false),
            place: Cell::new(None),
            action: RefCell::new(None),
            also: RefCell::new(None),
            back: RefCell::new(None),
            notices: Rc::new(VecModel::default()),
            subjects: RefCell::new(Vec::new()),
            appearance: appearance::Models::new(),
            about: about::Models::new(),
            voice: voice::Models::new(),
            overview: overview::Models::new(),
            roles: roles::Models::new(),
            channels: channels::Models::new(),
            emoji: emoji::Models::new(),
            webhooks: webhooks::Models::new(),
            invites: invites::Models::new(),
            members: members::Models::new(),
            server_about: server_about::Models::new(),
        }
    }
}

pub(super) use super::said::{phrase, said};
pub(in crate::bind) use shared::{
    colour_picker as shared_colour_picker, pick as shared_pick, picture_row as shared_picture_row,
};

/// What a page of a server's settings is called.
const fn name(page: Page) -> Phrase {
    match page {
        Page::Overview => Phrase::Overview,
        Page::Roles => Phrase::Roles,
        Page::Channels => Phrase::Channels,
        Page::Emoji => Phrase::Emoji,
        Page::Invites => Phrase::Invites,
        Page::Members => Phrase::Members,
        Page::About => Phrase::About,
        Page::Webhooks => Phrase::Webhooks,
    }
}

/// The icon's page in Slint for `target`.
const fn icon(target: SettingsTarget) -> SettingsPage {
    match target {
        SettingsTarget::Device(DevicePage::Appearance) => SettingsPage::Appearance,
        SettingsTarget::Device(DevicePage::VoiceAndVideo) => SettingsPage::Voice,
        SettingsTarget::Device(DevicePage::Notifications) => SettingsPage::Notifications,
        SettingsTarget::Device(DevicePage::Startup) => SettingsPage::Startup,
        SettingsTarget::Device(DevicePage::AboutChatkord) => SettingsPage::About,
        SettingsTarget::Account => SettingsPage::Account,
        SettingsTarget::Server(Page::Overview) => SettingsPage::Overview,
        SettingsTarget::Server(Page::Roles) => SettingsPage::Roles,
        SettingsTarget::Server(Page::Channels) => SettingsPage::Channels,
        SettingsTarget::Server(Page::Emoji) => SettingsPage::Emoji,
        SettingsTarget::Server(Page::Webhooks) => SettingsPage::Webhooks,
        SettingsTarget::Server(Page::Invites) => SettingsPage::Invites,
        SettingsTarget::Server(Page::Members) => SettingsPage::Members,
        SettingsTarget::Server(Page::About) => SettingsPage::ServerAbout,
    }
}

/// What pressing the list's `target` sends.
fn act(window: &Window, target: SettingsTarget) -> Option<WindowMessage> {
    Some(match target {
        SettingsTarget::Device(page) => WindowMessage::OpenDevice(page),
        SettingsTarget::Account => WindowMessage::At(window.open()?.id(), PlaceMessage::Page(PageMessage::OpenAccount)),
        SettingsTarget::Server(page) => {
            WindowMessage::At(window.open()?.id(), PlaceMessage::Page(PageMessage::Settings(page)))
        }
    })
}

/// The open server's name, which the list is titled or a group headed by.
fn server_name(window: &Window) -> SharedString {
    window.open().map(|place| said(place.server().shown())).unwrap_or_default()
}

/// What the page open is named, on its heading line.
fn heading(open: &SettingsTarget, words: &Words) -> SharedString {
    match open {
        SettingsTarget::Device(DevicePage::Appearance) => phrase(words, Phrase::Appearance),
        SettingsTarget::Device(DevicePage::VoiceAndVideo) => phrase(words, Phrase::VoiceAndVideo),
        SettingsTarget::Device(DevicePage::Notifications) => phrase(words, Phrase::Notifications),
        SettingsTarget::Device(DevicePage::Startup) => phrase(words, Phrase::StartupAndWindow),
        SettingsTarget::Device(DevicePage::AboutChatkord) => phrase(words, Phrase::About),
        SettingsTarget::Account => phrase(words, Phrase::Account),
        SettingsTarget::Server(page) => phrase(words, name(*page)),
    }
}

/// The message that leaves the settings.
fn leave(window: &Window, open: &SettingsTarget) -> Option<WindowMessage> {
    match open {
        SettingsTarget::Device(_) => Some(WindowMessage::CloseDevice),
        SettingsTarget::Account => {
            let id = window.open()?.id();
            Some(WindowMessage::At(id, PlaceMessage::Page(PageMessage::CloseAccount)))
        }
        SettingsTarget::Server(_) => {
            let id = window.open()?.id();
            Some(WindowMessage::At(id, PlaceMessage::Page(PageMessage::CloseSettings)))
        }
    }
}

/// What a server's page adds to the heading line, and what it says of itself under it.
fn chrome(window: &Window, place: &Place, page: Page, frame: &screens::frame::Frame) -> shared::Chrome {
    let Some(settings) = place.settings() else { return shared::Chrome::default() };
    match page {
        Page::Roles => roles::chrome(window, place, frame),
        Page::Channels => channels::chrome(window, place, frame),
        Page::Emoji => emoji::chrome(window, place, settings),
        Page::Invites => invites::chrome(window, place),
        Page::Webhooks => webhooks::chrome(window, place),
        Page::Overview | Page::Members | Page::About => shared::Chrome::default(),
    }
}

/// Sets the page of the open server's settings onto its own global.
fn server_page(window: &Window, ui: &AppWindow, place: &Place, page: Page, frame: &screens::frame::Frame, held: &Held) {
    let kept = &held.settings;
    let Some(settings) = place.settings() else { return };
    macro_rules! set {
        ($global:ident, $now:expr) => {{
            let global = ui.global::<crate::$global<'_>>();
            let now = $now;
            super::update(&global.get_view(), now, |now| global.set_view(now));
        }};
    }
    match page {
        Page::Overview => {
            if let Some(open) = settings.overview() {
                set!(OverviewSheet, overview::view(window, place, open, &kept.overview, held));
            }
        }
        Page::Roles => {
            set!(RolesSheet, roles::view(window, place, frame, &kept.roles));
        }
        Page::Channels => {
            set!(ChannelsSheet, channels::view(window, place, frame, &kept.channels, held));
        }
        Page::Emoji => {
            set!(EmojiSheet, emoji::view(window, place, settings, &kept.emoji, held));
        }
        Page::Webhooks => {
            if let Some(open) = settings.webhooks() {
                set!(WebhooksSheet, webhooks::view(window, place, open, &kept.webhooks, held));
            }
        }
        Page::Invites => {
            set!(InvitesSheet, invites::view(window, place, settings, &kept.invites));
        }
        Page::Members => {
            let beside = frame.search_beside(window.settings_shown(frame));
            set!(MembersSheet, members::view(window, place, settings, beside, &kept.members, held));
        }
        Page::About => {
            set!(ServerAboutSheet, server_about::view(window, place, settings, &kept.server_about));
        }
    }
}

/// Keeps the picture drawn behind the settings card: the window as it stands when settings open, taken before this
/// show changes anything, and dropped when they close. A snapshot that cannot be taken leaves the scrim over the ground.
pub(super) fn behind(window: &Window, ui: &AppWindow, held: &Held) {
    let open = window.settings_target().is_some();
    if open == held.settings.behind.replace(open) {
        return;
    }
    let image = if open {
        ui.window().take_snapshot().map(slint::Image::from_rgba8).unwrap_or_default()
    } else {
        slint::Image::default()
    };
    ui.global::<Settings<'_>>().set_behind(image);
}

/// Sets the settings of `window` in `room`.
pub(super) fn show(window: &Window, ui: &AppWindow, room: Room, held: &Held) {
    let global = ui.global::<Settings<'_>>();
    let words = window.words();
    let kept = &held.settings;
    let (Some(open), Some(list)) = (window.settings_target(), window.settings_list()) else {
        super::update(&global.get_view(), SettingsView::default(), |now| global.set_view(now));
        return;
    };
    let title = match list.title {
        SettingsTitle::Server => server_name(window),
        SettingsTitle::Settings => phrase(words, Phrase::SettingsLabel),
    };
    let mut acts = Vec::new();
    let mut pages = kept.pages.borrow_mut();
    let mut shown_groups = Vec::with_capacity(list.groups.len());
    for (at, group) in list.groups.iter().enumerate() {
        if pages.len() <= at {
            pages.push(Rc::new(VecModel::default()));
        }
        let first = i32::try_from(acts.len()).unwrap_or(i32::MAX);
        let mut items = Vec::with_capacity(group.items.len());
        for item in &group.items {
            items.push(NavItem { label: heading(&item.target, words), current: item.current, page: icon(item.target) });
            acts.push(act(window, item.target));
        }
        super::rows(&pages[at], items);
        shown_groups.push(NavGroup {
            heading: group
                .heading
                .map(|heading| match heading {
                    SettingsHeading::Server => server_name(window),
                    SettingsHeading::ThisDevice => phrase(words, Phrase::ThisDevice),
                })
                .unwrap_or_default(),
            pages: ModelRc::from(pages[at].clone()),
            first,
        });
    }
    drop(pages);
    *kept.acts.borrow_mut() = acts;
    super::rows(&kept.nav, shown_groups);
    *kept.close.borrow_mut() = leave(window, &open);
    let frame = window.frame(room);
    let decided = window.settings_shown(&frame);
    let shown = match decided {
        Shown::Beside => SettingsShown::Beside,
        Shown::List => SettingsShown::List,
        Shown::Page => SettingsShown::Page,
    };
    let zoom = held.zoom.get();
    let card = frame.settings_card();
    kept.place.set(window.open().map(Place::id));
    let mut view = SettingsView {
        shown,
        page: icon(open),
        title,
        heading: heading(&open, words),
        close_name: phrase(
            words,
            if matches!(open, SettingsTarget::Server(_)) { Phrase::CloseServerSettings } else { Phrase::CloseSettings },
        ),
        back: phrase(words, Phrase::SettingsBack),
        nav: ModelRc::from(kept.nav.clone()),
        gutter: decided.gutter(frame.room.width) * zoom,
        card_x: card.x * zoom,
        card_y: card.y * zoom,
        card_width: card.width * zoom,
        card_height: card.height * zoom,
        nav_width: frame.settings_nav(decided).unwrap_or_default() * zoom,
        notices: ModelRc::from(kept.notices.clone()),
        ..SettingsView::default()
    };
    let (mut action, mut also, mut back) = (None, None, None);
    let mut notices = Vec::new();
    view.wide = match open {
        SettingsTarget::Device(page) => page.measure(),
        SettingsTarget::Account => screens::Measure::Column,
        SettingsTarget::Server(page) => page.measure(),
    } == screens::Measure::Wide;
    match open {
        SettingsTarget::Device(DevicePage::Appearance) => {
            view.appearance = appearance::view(window, &frame, &kept.appearance, held, zoom);
        }
        SettingsTarget::Device(DevicePage::VoiceAndVideo) => {
            let sheet = ui.global::<crate::VoiceSheet<'_>>();
            super::update(&sheet.get_view(), voice::view(window, &kept.voice, held), |now| sheet.set_view(now));
        }
        SettingsTarget::Device(DevicePage::Notifications) => {
            view.notifications = notifications::view(window);
        }
        SettingsTarget::Device(DevicePage::Startup) => {
            if let Some(startup) = window.startup() {
                view.startup = startup::view(startup, words);
            }
        }
        SettingsTarget::Device(DevicePage::AboutChatkord) => {
            view.about = about::view(window, &kept.about);
        }
        SettingsTarget::Account => {
            if let Some((place, open)) = window.open().and_then(|place| place.account().map(|open| (place, open))) {
                let sheet = ui.global::<crate::AccountSheet<'_>>();
                super::update(&sheet.get_view(), account::view(window, place, open, held), |now| sheet.set_view(now));
            }
        }
        SettingsTarget::Server(page) => {
            if let Some(place) = window.open() {
                server_page(window, ui, place, page, &frame, held);
                let made = chrome(window, place, page, &frame);
                if let Some(made) = made.action {
                    view.action = made.label;
                    view.action_enabled = made.enabled;
                    action = Some(made.message);
                }
                if let Some(made) = made.also {
                    view.also = made.label;
                    view.also_enabled = made.enabled;
                    also = Some(made.message);
                }
                if let Some((label, message)) = made.back {
                    view.heading_back = label;
                    back = Some(message);
                }
                view.description = made.description;
                view.note = made.note;
                view.note_warns = made.warns;
                notices = place.settings().map(screens::ServerSettings::notices).unwrap_or_default();
            }
        }
    }
    *kept.action.borrow_mut() = action;
    *kept.also.borrow_mut() = also;
    *kept.back.borrow_mut() = back;
    *kept.subjects.borrow_mut() = notices.iter().map(|notice| notice.subject).collect();
    super::rows(&kept.notices, notices.iter().map(|notice| super::said::callout(&notice.callout(), words)));
    super::update(&global.get_view(), view, |now| global.set_view(now));
}

/// The settings' own callbacks.
pub(super) fn wire(ui: &AppWindow, send: &Send, held: &Rc<Held>) {
    let global = ui.global::<Settings<'_>>();
    let (sent, kept) = (send.clone(), held.clone());
    global.on_nav(move |index| {
        let message = usize::try_from(index).ok().and_then(|at| kept.settings.acts.borrow().get(at).cloned().flatten());
        if let Some(message) = message {
            sent(message);
        }
    });
    let sent = send.clone();
    global.on_back(move || sent(WindowMessage::SettingsList));
    let (sent, kept) = (send.clone(), held.clone());
    global.on_close(move || {
        if let Some(message) = kept.settings.close.borrow().clone() {
            sent(message);
        }
    });
    let (sent, kept) = (send.clone(), held.clone());
    global.on_action(move || {
        if let Some(message) = kept.settings.action.borrow().clone() {
            sent(message);
        }
    });
    let (sent, kept) = (send.clone(), held.clone());
    global.on_also(move || {
        if let Some(message) = kept.settings.also.borrow().clone() {
            sent(message);
        }
    });
    let (sent, kept) = (send.clone(), held.clone());
    global.on_heading_back(move || {
        if let Some(message) = kept.settings.back.borrow().clone() {
            sent(message);
        }
    });
    let (sent, kept) = (send.clone(), held.clone());
    global.on_notice_dismissed(move |index| {
        let subject = usize::try_from(index).ok().and_then(|at| kept.settings.subjects.borrow().get(at).copied());
        if let Some(subject) = subject {
            shared::send_page(&kept, &sent, PageMessage::DismissPageNotice(subject));
        }
    });
    appearance::wire(&global, send);
    notifications::wire(&global, send);
    startup::wire(&global, send);
    about::wire(&global, send);
    voice::wire(ui, send, held);
    account::wire(ui, send, held);
    overview::wire(ui, send, held);
    roles::wire(ui, send, held);
    channels::wire(ui, send, held);
    emoji::wire(ui, send, held);
    webhooks::wire(ui, send, held);
    invites::wire(ui, send, held);
    members::wire(ui, send, held);
    server_about::wire(ui, send, held);
}
