//! The settings: the list of pages and the open page, as `screens::Window` says them. The person's pages (the profile,
//! the account and this device's) are drawn from the settings catalogue, each row by its control; every page of the
//! open server's settings has a page of its own.

pub(super) mod access;
mod account;
mod appearance;
mod channels;
mod emoji;
mod invites;
mod licences;
mod members;
mod overview;
pub(super) mod reorder;
mod roles;
mod rows;
mod search;
mod server_about;
mod shared;
mod themes;
mod voice;
mod webhooks;

use super::Held;
use crate::{
    AppWindow, CalloutView, NavGroup, NavItem, ProfileCardView, Send, Settings, SettingsOwner, SettingsPage,
    SettingsShown, SettingsView, UnsavedView,
};
use screens::frame::{Room, SettingsShown as Shown};
use screens::{
    AccountPage, DevicePage, Page, PageMessage, Pick, Place, PlaceId, PlaceMessage, Searching, SettingsHeading,
    SettingsTarget, SettingsTitle, Subject, UnsavedMessage, Window, WindowMessage,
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
    /// What the profile card sends.
    profile: RefCell<Option<WindowMessage>>,
    /// What Sign out sends.
    sign_out: RefCell<Option<WindowMessage>>,
    notices: Rc<VecModel<CalloutView>>,
    subjects: RefCell<Vec<Subject>>,
    footer: Rc<VecModel<SharedString>>,
    rows: rows::Models,
    search: search::Models,
    themes: themes::Models,
    appearance: appearance::Models,
    licences: licences::Models,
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
            profile: RefCell::new(None),
            sign_out: RefCell::new(None),
            notices: Rc::new(VecModel::default()),
            subjects: RefCell::new(Vec::new()),
            footer: Rc::new(VecModel::default()),
            rows: rows::Models::new(),
            search: search::Models::new(),
            themes: themes::Models::new(),
            appearance: appearance::Models::new(),
            licences: licences::Models::new(),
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
        SettingsTarget::Profile => SettingsPage::Profile,
        SettingsTarget::Account => SettingsPage::Account,
        SettingsTarget::Device(DevicePage::Appearance) => SettingsPage::Appearance,
        SettingsTarget::Device(DevicePage::Themes) => SettingsPage::Themes,
        SettingsTarget::Device(DevicePage::Notifications) => SettingsPage::Notifications,
        SettingsTarget::Device(DevicePage::Chat) => SettingsPage::Chat,
        SettingsTarget::Device(DevicePage::VoiceAndVideo) => SettingsPage::Voice,
        SettingsTarget::Device(DevicePage::Accessibility) => SettingsPage::Accessibility,
        SettingsTarget::Device(DevicePage::Language) => SettingsPage::Language,
        SettingsTarget::Device(DevicePage::Desktop) => SettingsPage::Desktop,
        SettingsTarget::Device(DevicePage::Advanced) => SettingsPage::Advanced,
        SettingsTarget::Device(DevicePage::Licences) => SettingsPage::Licences,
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

/// What pressing the list's `target` sends; while a search is applied, a page opens by the search, which ends it.
fn act(window: &Window, target: SettingsTarget, searching: bool) -> Option<WindowMessage> {
    let account =
        |page| Some(WindowMessage::At(window.open()?.id(), PlaceMessage::Page(PageMessage::OpenAccount(page))));
    if searching && !matches!(target, SettingsTarget::Server(_)) {
        return Some(WindowMessage::SettingsSearch(screens::SettingsSearchMessage::Open(target)));
    }
    match target {
        SettingsTarget::Device(page) => Some(WindowMessage::OpenDevice(page)),
        SettingsTarget::Profile => account(AccountPage::Profile),
        SettingsTarget::Account => account(AccountPage::Account),
        SettingsTarget::Server(page) => {
            Some(WindowMessage::At(window.open()?.id(), PlaceMessage::Page(PageMessage::Settings(page))))
        }
    }
}

/// The open server's name, which the list is titled or a group headed by.
fn server_name(window: &Window) -> SharedString {
    window.open().map(|place| said(place.server().shown())).unwrap_or_default()
}

/// What a page is named, in the list and on its heading line.
fn heading(window: &Window, open: SettingsTarget, words: &Words) -> SharedString {
    match open {
        SettingsTarget::Server(page) => phrase(words, name(page)),
        SettingsTarget::Profile | SettingsTarget::Account | SettingsTarget::Device(_) => {
            screens::settings_catalogue::entry(open)
                .map(|page| phrase(words, window.page_name(page)))
                .unwrap_or_default()
        }
    }
}

/// The message that leaves the settings.
fn leave(window: &Window, open: &SettingsTarget) -> Option<WindowMessage> {
    match open {
        SettingsTarget::Device(_) => Some(WindowMessage::CloseDevice),
        SettingsTarget::Profile | SettingsTarget::Account => {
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

/// The unsaved changes bar for `window`, said in its language; `page` while the page is shown alone.
fn unsaved(window: &Window, page: bool) -> UnsavedView {
    let words = window.words();
    let Some(bar) = window.unsaved() else { return UnsavedView::default() };
    UnsavedView {
        shown: true,
        flashing: bar.flashing,
        words: phrase(words, Phrase::UnsavedChanges),
        reset: phrase(words, Phrase::Reset),
        save: phrase(words, if page { Phrase::Save } else { Phrase::SaveChanges }),
    }
}

/// The person's own picture, as the profile card and the messages preview show it.
fn own_avatar(window: &Window, held: &Held, profile: &screens::ProfileCard) -> crate::AvatarView {
    let colouring = window
        .open()
        .and_then(Place::profile_preview)
        .map_or(crate::bind::place_held::Colouring::Plain, crate::bind::place_held::Colouring::Called);
    crate::bind::place_held::person_avatar(
        &profile.name,
        colouring,
        None,
        false,
        &crate::bind::place_held::palette(held),
        &mut held.pictures.borrow_mut(),
    )
}

/// The profile card of `list`.
fn card(window: &Window, held: &Held, list: &screens::SettingsList) -> ProfileCardView {
    let words = window.words();
    let Some(profile) = &list.profile else { return ProfileCardView::default() };
    let avatar = own_avatar(window, held, profile);
    ProfileCardView {
        shown: true,
        name: said(&profile.name),
        hint: phrase(words, Phrase::EditYourProfile),
        avatar,
        chosen: profile.chosen,
    }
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
    let searching = list.searching != Searching::No;
    let (title, owner) = match list.title {
        SettingsTitle::Server => (server_name(window), SettingsOwner::Server),
        SettingsTitle::Settings => (phrase(words, Phrase::SettingsLabel), SettingsOwner::Own),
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
            items.push(NavItem {
                label: heading(window, item.target, words),
                current: item.current,
                page: icon(item.target),
            });
            acts.push(act(window, item.target, searching));
        }
        super::rows(&pages[at], items);
        shown_groups.push(NavGroup {
            heading: group
                .heading
                .map(|heading| match heading {
                    SettingsHeading::YourAccount => phrase(words, Phrase::YourAccount),
                    SettingsHeading::AppSettings => phrase(words, Phrase::AppSettings),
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
    let bar = decided.bar();
    let shown = match decided {
        Shown::Beside => SettingsShown::Beside,
        Shown::List => SettingsShown::List,
        Shown::Page => SettingsShown::Page,
    };
    let zoom = held.zoom.get();
    let card_at = frame.settings_card();
    kept.place.set(window.open().map(Place::id));
    let signed = window.open().filter(|place| place.signed_in()).map(Place::id);
    *kept.profile.borrow_mut() = act(window, SettingsTarget::Profile, searching).filter(|_| list.profile.is_some());
    *kept.sign_out.borrow_mut() = signed.filter(|_| list.sign_out).map(|id| WindowMessage::Pick(id, Pick::SignOut));
    crate::bind::rows(&kept.footer, window.client_info().iter().map(|line| rows::spoken(line, words)));
    kept.rows.restart();
    let mut view = SettingsView {
        shown,
        page: icon(open),
        title,
        owner,
        heading: if searching { phrase(words, Phrase::SearchResults) } else { heading(window, open, words) },
        close_name: phrase(
            words,
            if matches!(open, SettingsTarget::Server(_)) { Phrase::CloseServerSettings } else { Phrase::CloseSettings },
        ),
        go_back: phrase(words, Phrase::GoBack),
        nav: ModelRc::from(kept.nav.clone()),
        search: said(window.settings_search_typed()),
        search_placeholder: phrase(words, Phrase::SearchSettingsPlaceholder),
        search_label: phrase(words, Phrase::SearchSettings),
        search_clear: phrase(words, Phrase::ClearSearch),
        searching,
        none_found: phrase(words, Phrase::NoSettingsFound),
        profile: card(window, held, &list),
        sign_out: if list.sign_out { phrase(words, Phrase::SignOutAction) } else { SharedString::default() },
        footer: ModelRc::from(kept.footer.clone()),
        copy_tip: phrase(words, Phrase::ClickToCopy),
        licences: phrase(words, Phrase::Licences),
        gutter: decided.gutter(frame.view.room.width) * zoom,
        column_most: frame.settings_column(decided) * zoom,
        card_x: card_at.x * zoom,
        card_y: card_at.y * zoom,
        card_width: card_at.width * zoom,
        card_height: card_at.height * zoom,
        card_radius: card_at.radius * zoom,
        nav_width: frame.settings_nav(decided).unwrap_or_default() * zoom,
        bar_height: bar.height * zoom,
        close: bar.close,
        list_back: bar.back == Some(screens::frame::SettingsBack::Leave),
        notices: ModelRc::from(kept.notices.clone()),
        unsaved: unsaved(window, decided == Shown::Page),
        ..SettingsView::default()
    };
    let (mut action, mut also, mut back) = (None, None, None);
    let mut notices = Vec::new();
    view.wide = !searching
        && match open {
            SettingsTarget::Device(_) | SettingsTarget::Profile | SettingsTarget::Account => screens::Measure::Column,
            SettingsTarget::Server(page) => page.measure(),
        } == screens::Measure::Wide;
    if searching {
        view.found = search::view(window, &kept.search, &kept.rows);
    } else {
        match open {
            SettingsTarget::Device(DevicePage::Appearance) => {
                let author =
                    list.profile.as_ref().map(|profile| (profile.name.as_str(), own_avatar(window, held, profile)));
                view.preview = appearance::view(window, &kept.appearance, held, zoom, author);
            }
            SettingsTarget::Device(DevicePage::Themes) => view.themes = themes::view(window, &kept.themes),
            SettingsTarget::Device(DevicePage::VoiceAndVideo) => {
                let sheet = ui.global::<crate::VoiceSheet<'_>>();
                super::update(&sheet.get_view(), voice::view(window, &kept.voice, held), |now| sheet.set_view(now));
            }
            SettingsTarget::Device(DevicePage::Licences) => {
                view.licences_facts = licences::view(window, &kept.licences);
            }
            SettingsTarget::Profile => {
                if let Some((place, open)) = window.open().and_then(|place| place.account().map(|open| (place, open))) {
                    let sheet = ui.global::<crate::AccountSheet<'_>>();
                    super::update(&sheet.get_view(), account::view(window, place, open, held), |now| {
                        sheet.set_view(now);
                    });
                }
            }
            SettingsTarget::Device(_) | SettingsTarget::Account | SettingsTarget::Server(_) => {}
        }
        if let SettingsTarget::Server(page) = open {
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
        } else {
            view.body = rows::body(window, open, &kept.rows);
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
    let (sent, kept) = (send.clone(), held.clone());
    global.on_row_did(move |index, act, value| rows::did(&kept, &sent, index, act, value));
    let (sent, kept) = (send.clone(), held.clone());
    global.on_profile(move || {
        if let Some(message) = kept.settings.profile.borrow().clone() {
            sent(message);
        }
    });
    let (sent, kept) = (send.clone(), held.clone());
    global.on_sign_out(move || {
        if let Some(message) = kept.settings.sign_out.borrow().clone() {
            sent(message);
        }
    });
    let sent = send.clone();
    global.on_copy_info(move || sent(WindowMessage::CopyClientInfo));
    let sent = send.clone();
    global.on_licences(move || sent(WindowMessage::OpenDevice(DevicePage::Licences)));
    let sent = send.clone();
    global.on_unsaved_reset(move || sent(WindowMessage::Unsaved(UnsavedMessage::Reset)));
    let sent = send.clone();
    global.on_unsaved_save(move || sent(WindowMessage::Unsaved(UnsavedMessage::Save)));
    themes::wire(&global, send);
    licences::wire(&global, send);
    search::wire(&global, send, held);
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
