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
use screens::{DevicePage, Page, PageMessage, Place, PlaceId, PlaceMessage, Subject, Window, WindowMessage};
use slint::{ComponentHandle, ModelRc, SharedString, VecModel};
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use words::{Phrase, Words};

/// What the settings keep between shows: the list's groups and each one's pages with what pressing each sends, the
/// open server, and each page's models.
pub(super) struct Kept {
    nav: Rc<VecModel<NavGroup>>,
    pages: RefCell<Vec<Rc<VecModel<NavItem>>>>,
    acts: RefCell<Vec<WindowMessage>>,
    close: RefCell<Option<WindowMessage>>,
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

/// Which settings are open.
enum Open {
    Device(DevicePage),
    Account,
    Server(Page),
}

fn open(window: &Window) -> Option<Open> {
    if let Some(page) = window.device() {
        return Some(Open::Device(page));
    }
    let place = window.open()?;
    if place.account().is_some() {
        Some(Open::Account)
    } else {
        place.settings().map(|settings| Open::Server(settings.page()))
    }
}

/// A page of the list, with what pressing it sends.
struct Row {
    item: NavItem,
    act: WindowMessage,
}

impl Row {
    fn page(label: SharedString, current: bool, act: WindowMessage) -> Row {
        Row { item: NavItem { label, current }, act }
    }
}

/// A group of the list's pages under its heading, none where the list's name names it.
struct Group {
    heading: Option<SharedString>,
    rows: Vec<Row>,
}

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

/// The list's name and groups. A server's settings list its own pages under its name; the person's own list the
/// account under the server's name while signed in, then this device's pages.
fn nav(window: &Window, open: &Open, words: &Words) -> (SharedString, Vec<Group>) {
    let signed = window.open().filter(|place| place.signed_in());
    if let (Open::Server(_), Some(place)) = (open, signed) {
        let rows = place
            .pages()
            .into_iter()
            .map(|page| {
                Row::page(
                    phrase(words, name(page)),
                    matches!(open, Open::Server(now) if *now == page),
                    WindowMessage::At(place.id(), PlaceMessage::Page(PageMessage::Settings(page))),
                )
            })
            .collect();
        return (said(place.server().shown()), vec![Group { heading: None, rows }]);
    }
    let mut groups = Vec::new();
    if let Some(place) = signed {
        let account = Row::page(
            phrase(words, Phrase::Account),
            matches!(open, Open::Account),
            WindowMessage::At(place.id(), PlaceMessage::Page(PageMessage::OpenAccount)),
        );
        groups.push(Group { heading: Some(said(place.server().shown())), rows: vec![account] });
    }
    let device = |page: DevicePage, name: Phrase| {
        Row::page(
            phrase(words, name),
            matches!(open, Open::Device(now) if *now == page),
            WindowMessage::OpenDevice(page),
        )
    };
    let mut rows = vec![
        device(DevicePage::Appearance, Phrase::Appearance),
        device(DevicePage::VoiceAndVideo, Phrase::VoiceAndVideo),
        device(DevicePage::Notifications, Phrase::Notifications),
    ];
    if window.startup().is_some() {
        rows.push(device(DevicePage::Startup, Phrase::StartupAndWindow));
    }
    rows.push(device(DevicePage::AboutChatkord, Phrase::About));
    groups.push(Group { heading: Some(phrase(words, Phrase::ThisDevice)), rows });
    (phrase(words, Phrase::SettingsLabel), groups)
}

/// What the page open is named, on its heading line.
fn heading(open: &Open, words: &Words) -> SharedString {
    match open {
        Open::Device(DevicePage::Appearance) => phrase(words, Phrase::Appearance),
        Open::Device(DevicePage::VoiceAndVideo) => phrase(words, Phrase::VoiceAndVideo),
        Open::Device(DevicePage::Notifications) => phrase(words, Phrase::Notifications),
        Open::Device(DevicePage::Startup) => phrase(words, Phrase::StartupAndWindow),
        Open::Device(DevicePage::AboutChatkord) => phrase(words, Phrase::About),
        Open::Account => phrase(words, Phrase::Account),
        Open::Server(page) => phrase(words, name(*page)),
    }
}

/// The message that leaves the settings.
fn leave(window: &Window, open: &Open) -> Option<WindowMessage> {
    match open {
        Open::Device(_) => Some(WindowMessage::CloseDevice),
        Open::Account => {
            let id = window.open()?.id();
            Some(WindowMessage::At(id, PlaceMessage::Page(PageMessage::CloseAccount)))
        }
        Open::Server(_) => {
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

/// Sets the page of the open server's settings into `view` and onto its own global.
fn server_page(
    window: &Window,
    ui: &AppWindow,
    place: &Place,
    page: Page,
    frame: &screens::frame::Frame,
    view: &mut SettingsView,
    held: &Held,
) {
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
            view.page = SettingsPage::Overview;
            if let Some(open) = settings.overview() {
                set!(OverviewSheet, overview::view(window, place, open, &kept.overview, held));
            }
        }
        Page::Roles => {
            view.page = SettingsPage::Roles;
            set!(RolesSheet, roles::view(window, place, frame, &kept.roles));
        }
        Page::Channels => {
            view.page = SettingsPage::Channels;
            set!(ChannelsSheet, channels::view(window, place, frame, &kept.channels, held));
        }
        Page::Emoji => {
            view.page = SettingsPage::Emoji;
            set!(EmojiSheet, emoji::view(window, place, settings, &kept.emoji, held));
        }
        Page::Webhooks => {
            view.page = SettingsPage::Webhooks;
            if let Some(open) = settings.webhooks() {
                set!(WebhooksSheet, webhooks::view(window, place, open, &kept.webhooks, held));
            }
        }
        Page::Invites => {
            view.page = SettingsPage::Invites;
            set!(InvitesSheet, invites::view(window, place, settings, &kept.invites));
        }
        Page::Members => {
            view.page = SettingsPage::Members;
            let beside = frame.search_beside(window.settings_shown(frame));
            set!(MembersSheet, members::view(window, place, settings, beside, &kept.members, held));
        }
        Page::About => {
            view.page = SettingsPage::ServerAbout;
            set!(ServerAboutSheet, server_about::view(window, place, settings, &kept.server_about));
        }
    }
}

/// Sets the settings of `window` in `room`.
pub(super) fn show(window: &Window, ui: &AppWindow, room: Room, held: &Held) {
    let global = ui.global::<Settings<'_>>();
    let words = window.words();
    let kept = &held.settings;
    let Some(open) = open(window) else {
        super::update(&global.get_view(), SettingsView::default(), |now| global.set_view(now));
        return;
    };
    let (title, groups) = nav(window, &open, words);
    let mut acts = Vec::new();
    let mut pages = kept.pages.borrow_mut();
    let mut shown_groups = Vec::with_capacity(groups.len());
    for (at, group) in groups.into_iter().enumerate() {
        if pages.len() <= at {
            pages.push(Rc::new(VecModel::default()));
        }
        let first = i32::try_from(acts.len()).unwrap_or(i32::MAX);
        let (items, sent): (Vec<_>, Vec<_>) = group.rows.into_iter().map(|row| (row.item, row.act)).unzip();
        super::rows(&pages[at], items);
        acts.extend(sent);
        shown_groups.push(NavGroup {
            heading: group.heading.unwrap_or_default(),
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
    kept.place.set(window.open().map(Place::id));
    let mut view = SettingsView {
        shown,
        page: SettingsPage::Appearance,
        title,
        heading: heading(&open, words),
        close: phrase(words, Phrase::Close),
        close_name: phrase(
            words,
            if matches!(open, Open::Server(_)) { Phrase::CloseServerSettings } else { Phrase::CloseSettings },
        ),
        back: phrase(words, Phrase::SettingsBack),
        nav: ModelRc::from(kept.nav.clone()),
        gutter: decided.gutter() * zoom,
        notices: ModelRc::from(kept.notices.clone()),
        ..SettingsView::default()
    };
    let (mut action, mut also, mut back) = (None, None, None);
    let mut notices = Vec::new();
    view.wide = match open {
        Open::Device(page) => page.measure(),
        Open::Account => screens::Measure::Column,
        Open::Server(page) => page.measure(),
    } == screens::Measure::Wide;
    match open {
        Open::Device(DevicePage::Appearance) => {
            view.page = SettingsPage::Appearance;
            view.appearance = appearance::view(window, &frame, &kept.appearance, held, zoom);
        }
        Open::Device(DevicePage::VoiceAndVideo) => {
            view.page = SettingsPage::Voice;
            let sheet = ui.global::<crate::VoiceSheet<'_>>();
            super::update(&sheet.get_view(), voice::view(window, &kept.voice, held), |now| sheet.set_view(now));
        }
        Open::Device(DevicePage::Notifications) => {
            view.page = SettingsPage::Notifications;
            view.notifications = notifications::view(window);
        }
        Open::Device(DevicePage::Startup) => {
            view.page = SettingsPage::Startup;
            if let Some(startup) = window.startup() {
                view.startup = startup::view(startup, words);
            }
        }
        Open::Device(DevicePage::AboutChatkord) => {
            view.page = SettingsPage::About;
            view.about = about::view(window, &kept.about);
        }
        Open::Account => {
            view.page = SettingsPage::Account;
            if let Some((place, open)) = window.open().and_then(|place| place.account().map(|open| (place, open))) {
                let sheet = ui.global::<crate::AccountSheet<'_>>();
                super::update(&sheet.get_view(), account::view(window, place, open, held), |now| sheet.set_view(now));
            }
        }
        Open::Server(page) => {
            if let Some(place) = window.open() {
                server_page(window, ui, place, page, &frame, &mut view, held);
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
        let message = usize::try_from(index).ok().and_then(|at| kept.settings.acts.borrow().get(at).cloned());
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
