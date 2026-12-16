//! The settings: the list of pages and the open page, as `screens::Window` says them. The person's pages (the profile,
//! the account and this device's) are drawn from the settings catalogue, each row by its control; every page of the
//! open server's settings has a page of its own.

pub(super) mod access;
mod account;
mod appearance;
mod bans;
mod channel_access;
mod channel_overview;
mod emoji;
mod invites;
mod licences;
mod members;
mod overrides;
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
    AppWindow, CalloutView, NavGroup, NavIcon, NavItem, ProfileCardView, Send, Settings, SettingsOwner, SettingsPage,
    SettingsShown, SettingsView, TitleMark, TreeItem, UnsavedView,
};
use screens::frame::{Room, SettingsShown as Shown};
use screens::{
    AccountPage, ChannelPage, ChannelWindow, DevicePage, ListKey, Page, PageIcon, PageMessage, Pick, Place, PlaceId,
    PlaceMessage, ProjectLink, Searching, SectionId, SettingsFoot, SettingsHeading, SettingsTarget, SettingsTitle,
    SpyMessage, Subject, TitleKind, UnsavedMessage, Window, WindowMessage,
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
    /// What each project row sends, the sections of the open tree, and what the channel window's danger row sends.
    links: RefCell<Vec<ProjectLink>>,
    tree: RefCell<Vec<SectionId>>,
    foot: RefCell<Option<WindowMessage>>,
    trees: rows::Pool<TreeItem>,
    link_items: Rc<VecModel<NavItem>>,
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
    bans: bans::Models,
    channel_overview: channel_overview::Models,
    channel_access: channel_access::Models,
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
            links: RefCell::new(Vec::new()),
            tree: RefCell::new(Vec::new()),
            foot: RefCell::new(None),
            trees: rows::Pool::new(),
            link_items: Rc::new(VecModel::default()),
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
            bans: bans::Models::new(),
            channel_overview: channel_overview::Models::new(),
            channel_access: channel_access::Models::new(),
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

/// The icon `icon` is in Slint.
pub(in crate::bind) fn nav_icon(icon: PageIcon) -> NavIcon {
    match icon {
        PageIcon::User => NavIcon::User,
        PageIcon::Shield => NavIcon::Shield,
        PageIcon::PaintBrush => NavIcon::PaintBrush,
        PageIcon::Swatches => NavIcon::Swatches,
        PageIcon::Bell => NavIcon::Bell,
        PageIcon::ChatCircle => NavIcon::ChatCircle,
        PageIcon::Microphone => NavIcon::Microphone,
        PageIcon::PersonSimpleCircle => NavIcon::PersonSimpleCircle,
        PageIcon::Translate => NavIcon::Translate,
        PageIcon::Desktop => NavIcon::Desktop,
        PageIcon::Gear => NavIcon::Gear,
        PageIcon::Info => NavIcon::Info,
        PageIcon::Smiley => NavIcon::Smiley,
        PageIcon::WebhooksLogo => NavIcon::WebhooksLogo,
        PageIcon::Ticket => NavIcon::Ticket,
        PageIcon::Prohibit => NavIcon::Prohibit,
        PageIcon::Sparkle => NavIcon::Sparkle,
        PageIcon::ChatCircleDots => NavIcon::ChatCircleDots,
    }
}

/// The page `target` is in Slint, which decides which page's view is drawn.
const fn settings_page(target: SettingsTarget) -> SettingsPage {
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
        SettingsTarget::Server(Page::About) => SettingsPage::ServerAbout,
        SettingsTarget::Server(Page::Emoji) => SettingsPage::Emoji,
        SettingsTarget::Server(Page::Webhooks) => SettingsPage::Webhooks,
        SettingsTarget::Server(Page::Members) => SettingsPage::Members,
        SettingsTarget::Server(Page::Invites) => SettingsPage::Invites,
        SettingsTarget::Server(Page::Bans) => SettingsPage::Bans,
        SettingsTarget::Channel(ChannelPage::Overview) => SettingsPage::ChannelOverview,
        SettingsTarget::Channel(ChannelPage::Permissions) => SettingsPage::ChannelPermissions,
        SettingsTarget::Channel(ChannelPage::Invites) => SettingsPage::ChannelInvites,
        SettingsTarget::Channel(ChannelPage::Webhooks) => SettingsPage::ChannelWebhooks,
    }
}

/// What pressing the list's `target` sends; while a search is applied, a page opens by the search, which ends it.
fn act(window: &Window, target: SettingsTarget, searching: bool) -> Option<WindowMessage> {
    let account =
        |page| Some(WindowMessage::At(window.account()?.id(), PlaceMessage::Page(PageMessage::OpenAccount(page))));
    if searching && !matches!(target, SettingsTarget::Server(_) | SettingsTarget::Channel(_)) {
        return Some(WindowMessage::SettingsSearch(screens::SettingsSearchMessage::Open(target)));
    }
    match target {
        SettingsTarget::Device(page) => Some(WindowMessage::OpenDevice(page)),
        SettingsTarget::Profile => account(AccountPage::Profile),
        SettingsTarget::Account => account(AccountPage::Account),
        SettingsTarget::Server(page) => {
            Some(WindowMessage::At(window.account()?.id(), PlaceMessage::Page(PageMessage::Settings(page))))
        }
        SettingsTarget::Channel(page) => {
            Some(WindowMessage::At(window.account()?.id(), PlaceMessage::Page(PageMessage::ChannelPage(page))))
        }
    }
}

/// What a page is named, in the list and on its heading line.
fn heading(window: &Window, open: SettingsTarget, words: &Words) -> SharedString {
    match open {
        SettingsTarget::Server(page) => phrase(words, page.entry().name),
        SettingsTarget::Channel(page) => phrase(words, page.entry().name),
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
            let id = window.account()?.id();
            Some(WindowMessage::At(id, PlaceMessage::Page(PageMessage::CloseAccount)))
        }
        SettingsTarget::Server(_) => {
            let id = window.account()?.id();
            Some(WindowMessage::At(id, PlaceMessage::Page(PageMessage::CloseSettings)))
        }
        SettingsTarget::Channel(_) => {
            let id = window.account()?.id();
            Some(WindowMessage::At(id, PlaceMessage::Page(PageMessage::CloseChannelSettings)))
        }
    }
}

/// What a server's page adds to the heading line, and what it says of itself under it.
fn chrome(window: &Window, place: &Place, page: Page, frame: &screens::frame::Frame) -> shared::Chrome {
    let Some(settings) = place.settings() else { return shared::Chrome::default() };
    match page {
        Page::Roles => roles::chrome(window, place, frame),
        Page::Emoji => emoji::chrome(window, place, settings),
        Page::Webhooks => webhooks::chrome(window, place),
        Page::Overview | Page::Invites | Page::Members | Page::About | Page::Bans => shared::Chrome::default(),
    }
}

/// What a tab of a channel's window adds to the heading line.
fn channel_chrome(window: &Window, place: &Place, page: ChannelPage) -> shared::Chrome {
    match page {
        ChannelPage::Webhooks => webhooks::chrome(window, place),
        ChannelPage::Overview | ChannelPage::Invites | ChannelPage::Permissions => shared::Chrome::default(),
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
        Page::Emoji => {
            set!(EmojiSheet, emoji::view(window, place, settings, &kept.emoji, held));
        }
        Page::Webhooks => {
            if let Some(open) = settings.webhooks() {
                set!(WebhooksSheet, webhooks::view(window, place, open, None, &kept.webhooks, held));
            }
        }
        Page::Invites => {
            set!(InvitesSheet, invites::view(window, place, None, &kept.invites, held));
        }
        Page::Bans => {
            set!(BansSheet, bans::view(window, place, settings, &kept.bans, held));
        }
        Page::Members => {
            set!(MembersSheet, members::view(window, place, settings, &kept.members, held));
        }
        Page::About => {
            set!(ServerAboutSheet, server_about::view(window, place, settings, &kept.server_about));
        }
    }
}

/// Sets the tab of the open channel's or category's window onto its own global.
fn channel_page(
    window: &Window,
    ui: &AppWindow,
    place: &Place,
    page: ChannelPage,
    frame: &screens::frame::Frame,
    held: &Held,
) {
    let kept = &held.settings;
    let Some(open) = place.channel_window() else { return };
    let scope = match open.key() {
        ListKey::Channel(id) => Some(id),
        ListKey::Category(_) => None,
    };
    macro_rules! set {
        ($global:ident, $now:expr) => {{
            let global = ui.global::<crate::$global<'_>>();
            let now = $now;
            super::update(&global.get_view(), now, |now| global.set_view(now));
        }};
    }
    match page {
        ChannelPage::Overview => {
            set!(ChannelOverviewSheet, channel_overview::view(window, place, open, &kept.channel_overview, held));
        }
        ChannelPage::Permissions => {
            set!(AccessSheet, channel_access::view(window, place, open, frame, &kept.channel_access, held));
        }
        ChannelPage::Invites => {
            set!(InvitesSheet, invites::view(window, place, scope, &kept.invites, held));
        }
        ChannelPage::Webhooks => {
            if let Some(webhooks) = open.webhooks() {
                set!(WebhooksSheet, webhooks::view(window, place, webhooks, scope, &kept.webhooks, held));
            }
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

/// Puts away the picture behind the settings card once the window's look changed: it shows the window in the look it
/// had, and the live regions are not built to take it again, so the scrim stands over the ground until settings close.
pub(crate) fn look_changed(ui: &AppWindow, held: &Held) {
    if held.settings.behind.get() {
        ui.global::<Settings<'_>>().set_behind(slint::Image::default());
    }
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
        saving: bar.saving,
    }
}

/// The person's own picture, as the profile card and the messages preview show it.
fn own_avatar(window: &Window, held: &Held, profile: &screens::ProfileCard) -> crate::AvatarView {
    let place = window.account();
    let colouring = place
        .and_then(|place| place.profile_preview().or_else(|| place.own_colour()))
        .map_or(crate::bind::place_held::Colouring::Plain, crate::bind::place_held::Colouring::Called);
    let picture = place.and_then(|place| place.me().and_then(|me| place.picture_of(me)));
    crate::bind::place_held::person_avatar(
        &profile.name,
        colouring,
        picture,
        false,
        &crate::bind::place_held::palette(held),
        &mut held.pictures.borrow_mut(),
    )
}

/// The profile card of `list`.
fn card(window: &Window, held: &Held, list: &screens::SettingsList) -> ProfileCardView {
    let words = window.words();
    let Some(profile) = &list.profile else { return ProfileCardView::default() };
    let status = window.account().and_then(|place| window.account_line(place.id()));
    let face = crate::bind::place_held::face(own_avatar(window, held, profile), status);
    ProfileCardView {
        shown: true,
        name: said(&profile.name),
        hint: phrase(words, Phrase::EditYourProfile),
        face,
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
    let (title, owner, mark) = match &list.title {
        SettingsTitle::Server(name) => (said(name), SettingsOwner::Server, TitleMark::None),
        SettingsTitle::Settings => (phrase(words, Phrase::SettingsLabel), SettingsOwner::Own, TitleMark::None),
        SettingsTitle::Channel { kind, name } => (
            said(name),
            SettingsOwner::Channel,
            match kind {
                TitleKind::Text => TitleMark::Text,
                TitleKind::Voice => TitleMark::Voice,
                TitleKind::Link => TitleMark::Link,
                TitleKind::Category => TitleMark::Category,
            },
        ),
    };
    let window_name =
        if owner == SettingsOwner::Server { phrase(words, Phrase::ServerSettings) } else { title.clone() };
    let mut acts = Vec::new();
    kept.tree.borrow_mut().clear();
    let mut pages = kept.pages.borrow_mut();
    let mut shown_groups = Vec::with_capacity(list.groups.len());
    for (at, group) in list.groups.iter().enumerate() {
        if pages.len() <= at {
            pages.push(Rc::new(VecModel::default()));
        }
        let first = i32::try_from(acts.len()).unwrap_or(i32::MAX);
        let mut items = Vec::with_capacity(group.items.len());
        for item in &group.items {
            let tree = item.tree.as_ref();
            let tree_items = kept.trees.at(acts.len());
            let sections: &[screens::SectionItem] = tree.map_or(&[], |tree| tree.sections.as_slice());
            super::rows(
                &tree_items,
                sections
                    .iter()
                    .map(|section| TreeItem { label: phrase(words, section.heading), current: section.current }),
            );
            if tree.is_some_and(|tree| tree.open) {
                *kept.tree.borrow_mut() = sections.iter().map(|section| section.id).collect();
            }
            items.push(NavItem {
                label: phrase(words, item.name),
                current: item.current,
                icon: nav_icon(item.icon),
                external: false,
                tree: ModelRc::from(tree_items),
                tree_open: tree.is_some_and(|tree| tree.open),
                has_tree: tree.is_some(),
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
                    SettingsHeading::Expressions => phrase(words, Phrase::Expressions),
                    SettingsHeading::Integrations => phrase(words, Phrase::Integrations),
                    SettingsHeading::People => phrase(words, Phrase::EmojiGroupPeople),
                })
                .unwrap_or_default(),
            pages: ModelRc::from(pages[at].clone()),
            first,
        });
    }
    drop(pages);
    *kept.acts.borrow_mut() = acts;
    *kept.links.borrow_mut() = list.links.iter().map(|link| link.link).collect();
    super::rows(
        &kept.link_items,
        list.links.iter().map(|link| NavItem {
            label: phrase(words, link.name),
            current: false,
            icon: nav_icon(link.icon),
            external: true,
            tree: ModelRc::default(),
            tree_open: false,
            has_tree: false,
        }),
    );
    *kept.foot.borrow_mut() = list.foot.and_then(|foot| {
        let place = window.account()?;
        let open = place.channel_window()?;
        match (foot, open.key()) {
            (SettingsFoot::DeleteChannel, ListKey::Channel(id)) => {
                Some(WindowMessage::Channel(place.id(), screens::ChannelAction::Delete, id.clone()))
            }
            (SettingsFoot::DeleteCategory, ListKey::Category(id)) => {
                Some(WindowMessage::Category(place.id(), screens::ChannelAction::Delete, id.clone()))
            }
            _ => None,
        }
    });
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
    kept.place.set(window.account().map(Place::id));
    let signed = window.account().filter(|place| place.signed_in()).map(Place::id);
    *kept.profile.borrow_mut() = act(window, SettingsTarget::Profile, searching).filter(|_| list.profile.is_some());
    *kept.sign_out.borrow_mut() = signed.filter(|_| list.sign_out).map(|id| WindowMessage::Pick(id, Pick::SignOut));
    crate::bind::rows(&kept.footer, window.client_info().iter().map(|line| rows::spoken(line, words)));
    kept.rows.restart();
    let mut view = SettingsView {
        shown,
        page: settings_page(open),
        title,
        window_name,
        title_mark: mark,
        owner,
        foot: list.foot.map_or_else(SharedString::default, |foot| {
            phrase(
                words,
                match foot {
                    SettingsFoot::DeleteChannel => Phrase::DeleteChannel,
                    SettingsFoot::DeleteCategory => Phrase::DeleteCategory,
                },
            )
        }),
        links: ModelRc::from(kept.link_items.clone()),
        opens_in_browser: phrase(words, Phrase::OpensInBrowser),
        overrides: overrides::view(list.overrides, words),
        scroll_to: window.settings_scroll().map_or(0.0, |scroll| scroll.offset * zoom),
        scroll_serial: window.settings_scroll().map_or(0, |scroll| i32::try_from(scroll.serial).unwrap_or(i32::MAX)),
        list_scroll: window.settings_list_scroll() * zoom,
        heading: if searching { phrase(words, Phrase::SearchResults) } else { heading(window, open, words) },
        close_name: phrase(words, Phrase::Close),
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
            SettingsTarget::Channel(page) => page.entry().measure,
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
                if let Some((place, open)) =
                    window.account().and_then(|place| place.account().map(|open| (place, open)))
                {
                    let sheet = ui.global::<crate::AccountSheet<'_>>();
                    super::update(&sheet.get_view(), account::view(window, place, open, held), |now| {
                        sheet.set_view(now);
                    });
                }
            }
            SettingsTarget::Device(_)
            | SettingsTarget::Account
            | SettingsTarget::Server(_)
            | SettingsTarget::Channel(_) => {}
        }
        if matches!(open, SettingsTarget::Server(_) | SettingsTarget::Channel(_)) {
            if let Some(place) = window.account() {
                let made = match open {
                    SettingsTarget::Server(page) => {
                        server_page(window, ui, place, page, &frame, held);
                        chrome(window, place, page, &frame)
                    }
                    SettingsTarget::Channel(page) => {
                        channel_page(window, ui, place, page, &frame, held);
                        channel_chrome(window, place, page)
                    }
                    SettingsTarget::Device(_) | SettingsTarget::Profile | SettingsTarget::Account => {
                        shared::Chrome::default()
                    }
                };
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
                notices = place
                    .settings()
                    .map(screens::ServerSettings::notices)
                    .or_else(|| place.channel_window().map(ChannelWindow::notices))
                    .unwrap_or_default();
            }
        } else {
            view.body = rows::body(window, open, &kept.rows, held, &frame);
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
    let (sent, kept) = (send.clone(), held.clone());
    global.on_delete_channel(move || {
        if let Some(message) = kept.settings.foot.borrow().clone() {
            sent(message);
        }
    });
    let (sent, kept) = (send.clone(), held.clone());
    global.on_link(move |index| {
        let link = usize::try_from(index).ok().and_then(|at| kept.settings.links.borrow().get(at).copied());
        if let Some(link) = link {
            sent(WindowMessage::OpenLink(link));
        }
    });
    let (sent, kept) = (send.clone(), held.clone());
    global.on_back_to_settings(move || shared::send_page(&kept, &sent, PageMessage::BackToSettings));
    let (sent, kept) = (send.clone(), held.clone());
    global.on_show_overrides(move || shared::send_page(&kept, &sent, PageMessage::ShowOverrides));
    let sent = send.clone();
    global.on_fold(move || sent(WindowMessage::Spy(SpyMessage::Fold)));
    let (sent, kept) = (send.clone(), held.clone());
    global.on_section(move |index| {
        let id = usize::try_from(index).ok().and_then(|at| kept.settings.tree.borrow().get(at).copied());
        if let Some(id) = id {
            sent(WindowMessage::Spy(SpyMessage::Section(id)));
        }
    });
    let (sent, kept) = (send.clone(), held.clone());
    global.on_section_top(move |index, top| {
        if let Some(id) = rows::section_at(&kept, index) {
            sent(WindowMessage::Spy(SpyMessage::Top(id, top / kept.zoom.get())));
        }
    });
    let (sent, kept) = (send.clone(), held.clone());
    global.on_scrolled(move |by, reach, height| {
        let zoom = kept.zoom.get();
        sent(WindowMessage::Spy(SpyMessage::Scrolled { by: by / zoom, reach: reach / zoom, height: height / zoom }));
    });
    let (sent, kept) = (send.clone(), held.clone());
    global.on_list_scrolled(move |by| sent(WindowMessage::ListScrolled(by / kept.zoom.get())));
    overrides::wire(ui, held, send);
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
    bans::wire(ui, send, held);
    channel_overview::wire(ui, send, held);
    channel_access::wire(ui, send, held);
    emoji::wire(ui, send, held);
    webhooks::wire(ui, send, held);
    invites::wire(ui, send, held);
    members::wire(ui, send, held);
    server_about::wire(ui, send, held);
}
