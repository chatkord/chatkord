//! The list of settings pages: which pages it offers, how they are grouped and headed, in what order and which is
//! open, decided here so a front end only turns each name into words.

use super::*;
use crate::VoiceProbe;
use crate::channel_window::ChannelPage;
use crate::frame::SettingsShown;
use crate::settings::{OverridePanel, PageGroup};
use crate::settings_catalogue::{CATALOGUE, Group, Needs, PageEntry, PageIcon, SectionEntry, SectionId};

/// A page of settings the window can show.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SettingsTarget {
    /// A page of this device's settings.
    Device(DevicePage),
    /// The open server's profile page.
    Profile,
    /// The open server's account page.
    Account,
    /// A page of the open server's settings.
    Server(Page),
    /// A tab of the open channel's or category's settings window.
    Channel(ChannelPage),
}

/// What kind of subject a channel window is about, as its title's icon says.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TitleKind {
    /// A text channel.
    Text,
    /// A voice channel.
    Voice,
    /// A link channel.
    Link,
    /// A category.
    Category,
}

/// What the list is titled.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SettingsTitle {
    /// The open server's name: its own settings.
    Server(String),
    /// The word for settings: the person's own.
    Settings,
    /// A channel's or a category's window: its kind's icon and its name.
    Channel {
        /// Which kind it is.
        kind: TitleKind,
        /// Its name.
        name: String,
    },
}

/// What a group of the list is headed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SettingsHeading {
    /// The open server's account.
    YourAccount,
    /// This device's pages.
    AppSettings,
    /// A server's emoji.
    Expressions,
    /// A server's webhooks.
    Integrations,
    /// A server's members, invites and bans.
    People,
}

/// A headed section of a page in its page's tree, the one in view marked.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SectionItem {
    /// Which section.
    pub id: SectionId,
    /// Its heading.
    pub heading: Phrase,
    /// Whether it is the one in view.
    pub current: bool,
}

/// The sections of the open person page, under its row in the list.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SectionTree {
    /// Whether it is unfolded: only ever on the current page.
    pub open: bool,
    /// Its sections in order; empty while folded.
    pub sections: Vec<SectionItem>,
}

/// One page of the list.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SettingsItem {
    /// The page it opens.
    pub target: SettingsTarget,
    /// Whether that page is the open one.
    pub current: bool,
    /// What it is named.
    pub name: Phrase,
    /// Its icon.
    pub icon: PageIcon,
    /// Its sections, on the open person page with two or more headed ones, at the desktop shape, while no search is
    /// applied.
    pub tree: Option<SectionTree>,
}

/// A link row at the list's foot: it opens in the browser.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LinkItem {
    /// Which link.
    pub link: ProjectLink,
    /// What it is named.
    pub name: Phrase,
    /// Its icon.
    pub icon: PageIcon,
}

/// An address of the project the list links to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ProjectLink {
    /// This release's notes.
    WhatsNew,
    /// Where a person reports a problem or asks for something.
    Feedback,
}

/// Which list stands in the sidebar's place.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OverrideList {
    /// The roles.
    Roles,
    /// The channel's overrides.
    Access,
}

/// What stands in the sidebar's place while a tab with a list of its own is open.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Overrides {
    /// The list of tabs, plain.
    None,
    /// The tab's own list in the sidebar's place, with Back to settings over it.
    Shown(OverrideList),
    /// The list of tabs, with Back to roles or to overrides above its rows.
    Dismissed(OverrideList),
}

/// The danger row at the foot of a channel window's list.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SettingsFoot {
    /// Delete the channel.
    DeleteChannel,
    /// Delete the category.
    DeleteCategory,
}

/// A run of the list's pages under one heading, none where the list's title names them.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SettingsGroup {
    /// What heads it.
    pub heading: Option<SettingsHeading>,
    /// Its pages, in the order shown.
    pub items: Vec<SettingsItem>,
}

/// The card above the list that opens the profile.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ProfileCard {
    /// The display name, else the username.
    pub name: String,
    /// Whether the profile is the open page.
    pub chosen: bool,
}

/// What the list says of a search.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Searching {
    /// No search is applied.
    No,
    /// The pages shown are those the search found.
    Found,
    /// The search found no page.
    NoneFound,
}

/// The list of settings pages and where the person is in it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SettingsList {
    /// What it is titled.
    pub title: SettingsTitle,
    /// Its groups, in the order shown.
    pub groups: Vec<SettingsGroup>,
    /// The project's links, empty unless a person's list in a build that knows its repository.
    pub links: Vec<LinkItem>,
    /// The profile card, while signed in.
    pub profile: Option<ProfileCard>,
    /// Whether signing out is offered.
    pub sign_out: bool,
    /// How a search narrows the list.
    pub searching: Searching,
    /// What stands in the sidebar's place: none unless at the desktop shape.
    pub overrides: Overrides,
    /// A channel window's danger row, none while a tab's own list is shown.
    pub foot: Option<SettingsFoot>,
}

impl Window {
    /// The page of settings open now: a page of this device's, one of the open server's account, a page of its
    /// settings, or a tab of a channel's window.
    pub fn settings_target(&self) -> Option<SettingsTarget> {
        if let Some(page) = self.device() {
            return Some(SettingsTarget::Device(page));
        }
        let place = self.account()?;
        if let Some(account) = place.account() {
            Some(account.page().target())
        } else if let Some(window) = place.channel_window() {
            Some(SettingsTarget::Channel(window.page()))
        } else {
            place.settings().map(|settings| SettingsTarget::Server(settings.page()))
        }
    }

    /// Whether what `needs` asks of the window holds.
    pub(crate) fn offers(&self, needs: Needs) -> bool {
        match needs {
            Needs::Always => true,
            Needs::SignedIn => self.account().is_some_and(Place::signed_in),
            Needs::Startup => self.startup().is_some(),
            Needs::Updates => self.update_card().automatic.is_some(),
            Needs::Beside => self.settings_beside(),
            Needs::Room => self.voice_probe().and_then(VoiceProbe::room).is_some(),
        }
    }

    /// Whether settings stand beside their list, as at the desktop shape; true until the host tells a room.
    fn settings_beside(&self) -> bool {
        self.layout.room.is_none_or(|room| self.settings_shown(&self.frame(room)) == SettingsShown::Beside)
    }

    /// The sections of the page `target` the window shows: a section is shown when one of its rows is offered.
    pub fn sections_shown(&self, target: SettingsTarget) -> Vec<&'static SectionEntry> {
        let Some(page) = crate::settings_catalogue::entry(target) else { return Vec::new() };
        page.sections.iter().filter(|section| section.rows().any(|row| self.row(row.id).is_some())).collect()
    }

    /// The tree of `target`'s headed sections: unfolded while it is the open page, none while fewer than two are
    /// headed, off the desktop shape, or while a search is applied.
    pub fn section_tree(&self, target: SettingsTarget) -> Option<SectionTree> {
        if !self.settings_beside() || self.settings_found().is_some() {
            return None;
        }
        let headed: Vec<(SectionId, Phrase)> = self
            .sections_shown(target)
            .into_iter()
            .filter_map(|section| section.heading.map(|heading| (section.id, heading)))
            .collect();
        if headed.len() < 2 {
            return None;
        }
        let folded = self.layout.spy.reads(Some(target)) && self.layout.spy.folded();
        let open = self.settings_target() == Some(target) && !folded;
        let in_view = self.current_section();
        let sections = if open {
            // Headless content above the first heading belongs to the first heading's mark.
            let in_view = in_view
                .filter(|id| headed.iter().any(|(headed, _)| headed == id))
                .or_else(|| headed.first().map(|(id, _)| *id));
            headed.into_iter().map(|(id, heading)| SectionItem { id, heading, current: Some(id) == in_view }).collect()
        } else {
            Vec::new()
        };
        Some(SectionTree { open, sections })
    }

    /// The links of the project at the list's foot: both or neither, as the build knows its repository.
    fn project_links(&self) -> Vec<LinkItem> {
        if self.project.is_none() {
            return Vec::new();
        }
        vec![
            LinkItem { link: ProjectLink::WhatsNew, name: Phrase::WhatsNew, icon: PageIcon::Sparkle },
            LinkItem { link: ProjectLink::Feedback, name: Phrase::SubmitFeedback, icon: PageIcon::ChatCircleDots },
        ]
    }

    /// What the open tab's own list does at the desktop shape: stand in the sidebar's place, be put away, or none.
    fn overrides(&self) -> Overrides {
        if !self.settings_beside() {
            return Overrides::None;
        }
        let Some(place) = self.account() else { return Overrides::None };
        let (list, panel) = match (place.settings(), place.channel_window()) {
            (Some(open), _) if open.page() == Page::Roles => (OverrideList::Roles, open.overrides()),
            (_, Some(open)) if open.page() == ChannelPage::Permissions => (OverrideList::Access, open.overrides()),
            _ => return Overrides::None,
        };
        match panel {
            OverridePanel::Shown => Overrides::Shown(list),
            OverridePanel::Dismissed => Overrides::Dismissed(list),
        }
    }

    /// The list of pages beside the open one, none while no settings are open. A server's settings list its own pages
    /// under its name and a channel's window its tabs under the channel's; the person's own list the account while
    /// signed in, then this device's pages, the desktop's only where the system offers it; a search keeps only the
    /// pages it found.
    pub fn settings_list(&self) -> Option<SettingsList> {
        let target = self.settings_target()?;
        let signed = self.account().filter(|place| place.signed_in());
        let overrides = self.overrides();
        if let (SettingsTarget::Server(_), Some(place)) = (target, signed) {
            return Some(self.server_list(place, target, overrides));
        }
        if let (SettingsTarget::Channel(_), Some(place)) = (target, signed) {
            return self.channel_list(place, target, overrides);
        }
        let item = |page: &PageEntry| SettingsItem {
            target: page.target,
            current: page.target == target,
            name: self.page_name(page),
            icon: page.icon,
            tree: self.section_tree(page.target),
        };
        let found = self.settings_found();
        let kept =
            |at: SettingsTarget| found.as_ref().is_none_or(|found| found.pages.iter().any(|page| page.target == at));
        let mut groups = Vec::new();
        for group in [Group::YourAccount, Group::AppSettings] {
            let items: Vec<_> = CATALOGUE
                .iter()
                .filter(|page| page.group == Some(group) && self.offers(page.needs) && kept(page.target))
                .map(item)
                .collect();
            if items.is_empty() {
                continue;
            }
            let heading = match group {
                Group::YourAccount => SettingsHeading::YourAccount,
                Group::AppSettings => SettingsHeading::AppSettings,
            };
            groups.push(SettingsGroup { heading: Some(heading), items });
        }
        let profile = signed.map(|place| ProfileCard {
            name: place
                .standing()
                .and_then(|standing| standing.shown.clone())
                .or_else(|| place.identity().map(str::to_string))
                .unwrap_or_default(),
            chosen: target == SettingsTarget::Profile,
        });
        let searching = match &found {
            None => Searching::No,
            Some(found) if found.pages.is_empty() => Searching::NoneFound,
            Some(_) => Searching::Found,
        };
        Some(SettingsList {
            title: SettingsTitle::Settings,
            groups,
            links: self.project_links(),
            sign_out: signed.is_some() && searching != Searching::NoneFound,
            profile,
            searching,
            overrides: Overrides::None,
            foot: None,
        })
    }

    /// The open server's pages under its name, grouped by the table's headings.
    fn server_list(&self, place: &Place, target: SettingsTarget, overrides: Overrides) -> SettingsList {
        let mut groups: Vec<SettingsGroup> = Vec::new();
        for page in place.pages() {
            let entry = page.entry();
            let heading = entry.group.map(|group| match group {
                PageGroup::Expressions => SettingsHeading::Expressions,
                PageGroup::Integrations => SettingsHeading::Integrations,
                PageGroup::People => SettingsHeading::People,
            });
            let item = SettingsItem {
                target: SettingsTarget::Server(page),
                current: SettingsTarget::Server(page) == target,
                name: entry.name,
                icon: entry.icon,
                tree: None,
            };
            match groups.last_mut().filter(|group| group.heading == heading) {
                Some(group) => group.items.push(item),
                None => groups.push(SettingsGroup { heading, items: vec![item] }),
            }
        }
        SettingsList {
            title: SettingsTitle::Server(place.server().shown().to_string()),
            groups,
            links: Vec::new(),
            profile: None,
            sign_out: false,
            searching: Searching::No,
            overrides,
            foot: None,
        }
    }

    /// The tabs of the open channel's or category's window, under its kind's icon and name.
    fn channel_list(&self, place: &Place, target: SettingsTarget, overrides: Overrides) -> Option<SettingsList> {
        let open = place.channel_window()?;
        let kind = match (open.key(), open.kind()) {
            (place::ListKey::Category(_), _) | (_, None) => TitleKind::Category,
            (place::ListKey::Channel(_), Some(Kind::Text)) => TitleKind::Text,
            (place::ListKey::Channel(_), Some(Kind::Voice)) => TitleKind::Voice,
            (place::ListKey::Channel(_), Some(Kind::Link)) => TitleKind::Link,
        };
        let items = place
            .channel_pages()
            .into_iter()
            .map(|page| {
                let entry = page.entry();
                SettingsItem {
                    target: SettingsTarget::Channel(page),
                    current: SettingsTarget::Channel(page) == target,
                    name: entry.name,
                    icon: entry.icon,
                    tree: None,
                }
            })
            .collect();
        let foot = match kind {
            TitleKind::Category => SettingsFoot::DeleteCategory,
            TitleKind::Text | TitleKind::Voice | TitleKind::Link => SettingsFoot::DeleteChannel,
        };
        Some(SettingsList {
            title: SettingsTitle::Channel { kind, name: open.name().to_string() },
            groups: vec![SettingsGroup { heading: None, items }],
            links: Vec::new(),
            profile: None,
            sign_out: false,
            searching: Searching::No,
            overrides,
            foot: (!matches!(overrides, Overrides::Shown(_))).then_some(foot),
        })
    }

    /// The window with `project` as the repository its build was made from, as a test builds one.
    #[must_use]
    pub fn with_project(mut self, project: Option<channel::Repository>) -> Window {
        self.project = project;
        self
    }

    /// A link row pressed: the address it names is asked of the host, none without a repository.
    pub(super) fn open_link(&mut self, link: ProjectLink) -> Vec<Ask> {
        let Some(project) = self.project else { return Vec::new() };
        let address = match link {
            ProjectLink::WhatsNew => project.release_notes(terms::BUILD),
            ProjectLink::Feedback => project.issues(),
        };
        vec![Ask::OpenLink(address)]
    }

    /// The host could not open the link it was asked to.
    pub(super) fn link_not_opened(&mut self) -> Vec<Ask> {
        self.tell_window(Telling::of(design::Status::Danger, Sentence::Phrase(Phrase::LinkNotOpened)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::AccountPage;
    use crate::harness::{Clock, id, tell, two_signed_in};
    use std::time::{Duration, Instant};

    fn targets(list: &SettingsList, group: usize) -> Vec<SettingsTarget> {
        list.groups[group].items.iter().map(|item| item.target).collect()
    }

    fn startup() -> Remembered {
        Remembered { startup: Some(choices::Startup::default()), ..Remembered::default() }
    }

    #[test]
    fn signed_in_the_list_is_your_account_then_app_settings_in_order() {
        let clock = Clock(Instant::now());
        let mut window = two_signed_in(&clock).remembering(startup(), std::collections::BTreeMap::new());
        let owls = id(&window, 0);
        tell(&mut window, &clock, owls, place::Message::Page(place::PageMessage::OpenAccount(AccountPage::Account)));
        let list = window.settings_list().expect("settings are open");
        assert_eq!(list.title, SettingsTitle::Settings);
        assert_eq!(list.groups[0].heading, Some(SettingsHeading::YourAccount));
        assert_eq!(targets(&list, 0), [SettingsTarget::Account]);
        assert_eq!(list.groups[1].heading, Some(SettingsHeading::AppSettings));
        let device = |page| SettingsTarget::Device(page);
        assert_eq!(
            targets(&list, 1),
            [
                device(DevicePage::Appearance),
                device(DevicePage::Themes),
                device(DevicePage::Notifications),
                device(DevicePage::Chat),
                device(DevicePage::VoiceAndVideo),
                device(DevicePage::Accessibility),
                device(DevicePage::Language),
                device(DevicePage::Desktop),
                device(DevicePage::Advanced),
            ]
        );
        assert!(list.profile.is_some() && list.sign_out);
    }

    #[test]
    fn the_mobile_list_has_no_profile_row_and_none_of_the_folded_pages_only_the_card() {
        let clock = Clock(Instant::now());
        let mut window = two_signed_in(&clock).remembering(startup(), std::collections::BTreeMap::new());
        window.set_room(Room { width: 480.0, height: 800.0 });
        let owls = id(&window, 0);
        tell(&mut window, &clock, owls, place::Message::Page(place::PageMessage::OpenAccount(AccountPage::Account)));
        let list = window.settings_list().expect("settings are open");
        let listed: Vec<SettingsTarget> =
            list.groups.iter().flat_map(|group| group.items.iter()).map(|item| item.target).collect();
        assert!(!listed.contains(&SettingsTarget::Profile), "no Profile row: the card opens it");
        assert!(list.profile.is_some(), "the card stands in its place");
        let device = |page| SettingsTarget::Device(page);
        let expected = [
            SettingsTarget::Account,
            device(DevicePage::Appearance),
            device(DevicePage::Themes),
            device(DevicePage::Notifications),
            device(DevicePage::Chat),
            device(DevicePage::VoiceAndVideo),
            device(DevicePage::Accessibility),
            device(DevicePage::Language),
            device(DevicePage::Desktop),
            device(DevicePage::Advanced),
        ];
        assert_eq!(listed, expected, "no Keybinds, Authorized apps, Blocked users or Devices row");
    }

    #[test]
    fn signed_out_the_list_holds_app_settings_alone() {
        let clock = Clock(Instant::now());
        let rows = vec![door::Opening::Account(crate::harness::owls(), crate::harness::ADA.into())];
        let (mut window, _) = Window::launch(rows, None, clock.0);
        window.update(Message::OpenDevice(DevicePage::Notifications), clock.at());
        let list = window.settings_list().expect("settings are open");
        assert_eq!(list.groups.len(), 1);
        assert_eq!(list.groups[0].heading, Some(SettingsHeading::AppSettings));
        assert!(list.profile.is_none() && !list.sign_out);
    }

    #[test]
    fn a_servers_settings_list_its_pages_under_its_name_the_first_group_with_no_heading() {
        let clock = Clock(Instant::now());
        let (window, owls) = crate::harness::overview_open(&clock);
        let list = window.settings_list().expect("settings are open");
        assert!(matches!(list.title, SettingsTitle::Server(_)));
        assert_eq!(list.groups[0].heading, None);
        let offered: Vec<_> = window.place(owls).map(Place::pages).unwrap_or_default();
        let listed: Vec<_> = list.groups.iter().flat_map(|group| &group.items).map(|item| item.target).collect();
        assert_eq!(listed, offered.iter().map(|page| SettingsTarget::Server(*page)).collect::<Vec<_>>());
        assert!(!offered.is_empty());
    }

    #[test]
    fn the_desktop_page_is_listed_only_where_the_system_offers_startup() {
        let clock = Clock(Instant::now());
        let rows = vec![door::Opening::Account(crate::harness::owls(), crate::harness::ADA.into())];
        let (mut bare, _) = Window::launch(rows, None, clock.0);
        bare.update(Message::OpenDevice(DevicePage::Appearance), clock.at());
        let desktop = SettingsTarget::Device(DevicePage::Desktop);
        assert!(!targets(&bare.settings_list().expect("open"), 0).contains(&desktop));
        let mut offering = bare.remembering(startup(), std::collections::BTreeMap::new());
        offering.update(Message::OpenDevice(DevicePage::Appearance), clock.at());
        assert!(targets(&offering.settings_list().expect("open"), 0).contains(&desktop));
    }

    #[test]
    fn exactly_the_open_page_is_current_and_the_card_is_chosen_on_profile() {
        let clock = Clock(Instant::now());
        let mut window = two_signed_in(&clock);
        let owls = id(&window, 0);
        window.update(Message::OpenDevice(DevicePage::VoiceAndVideo), clock.at());
        let list = window.settings_list().expect("open");
        let current: Vec<_> = list
            .groups
            .iter()
            .flat_map(|group| &group.items)
            .filter(|item| item.current)
            .map(|item| item.target)
            .collect();
        assert_eq!(current, [SettingsTarget::Device(DevicePage::VoiceAndVideo)]);
        assert_eq!(list.profile.map(|card| card.chosen), Some(false));
        tell(&mut window, &clock, owls, place::Message::Page(place::PageMessage::OpenAccount(AccountPage::Profile)));
        let list = window.settings_list().expect("open");
        assert_eq!(list.profile.map(|card| card.chosen), Some(true));
        assert_eq!(window.settings_target(), Some(SettingsTarget::Profile));
    }

    const WIDE: Room = Room { width: 1280.0, height: 800.0 };

    const NARROW: Room = Room { width: 480.0, height: 800.0 };

    fn appearance(clock: &Clock) -> Window {
        let mut window = two_signed_in(clock);
        window.set_room(WIDE);
        window.update(Message::OpenDevice(DevicePage::Appearance), clock.at());
        window
    }

    fn tree_of(window: &Window, page: DevicePage) -> Option<SectionTree> {
        let list = window.settings_list().expect("settings are open");
        let at = SettingsTarget::Device(page);
        list.groups
            .iter()
            .flat_map(|group| &group.items)
            .find(|item| item.target == at)
            .and_then(|item| item.tree.clone())
    }

    #[test]
    fn only_the_open_page_with_two_headed_sections_unfolds_and_pressing_it_again_folds_it() {
        let clock = Clock(Instant::now());
        let mut window = appearance(&clock);
        let open = tree_of(&window, DevicePage::Appearance).expect("Appearance has several headed sections");
        assert!(open.open && open.sections.len() >= 2);
        assert_eq!(open.sections.iter().filter(|section| section.current).count(), 1, "one is in view");
        assert!(open.sections[0].current, "the first, before the page is measured");
        let other = tree_of(&window, DevicePage::Notifications).expect("another page with sections has a folded tree");
        assert!(!other.open && other.sections.is_empty());
        assert!(tree_of(&window, DevicePage::Language).is_none(), "one headed section is no tree");
        window.update(Message::Spy(SpyMessage::Fold), clock.at());
        let folded = tree_of(&window, DevicePage::Appearance).expect("still a tree");
        assert!(!folded.open && folded.sections.is_empty());
        window.update(Message::Spy(SpyMessage::Fold), clock.at());
        assert!(tree_of(&window, DevicePage::Appearance).expect("a tree").open);
    }

    #[test]
    fn a_section_pressed_in_the_tree_becomes_the_one_in_view_and_asks_a_scroll() {
        let clock = Clock(Instant::now());
        let mut window = appearance(&clock);
        let sections = tree_of(&window, DevicePage::Appearance).expect("a tree").sections;
        for (at, section) in sections.iter().enumerate() {
            let top = at as f32 * 400.0;
            window.update(Message::Spy(SpyMessage::Top(section.id, top)), clock.at());
        }
        window.update(Message::Spy(SpyMessage::Scrolled { by: 0.0, reach: 2000.0, height: 600.0 }), clock.at());
        let second = sections[1].id;
        window.update(Message::Spy(SpyMessage::Section(second)), clock.at());
        assert_eq!(window.current_section(), Some(second));
        assert_eq!(window.settings_scroll().map(|scroll| (scroll.offset, scroll.serial)), Some((376.0, 1)));
        let tree = tree_of(&window, DevicePage::Appearance).expect("a tree");
        assert_eq!(tree.sections.iter().find(|section| section.current).map(|section| section.id), Some(second));
        window.update(Message::OpenDevice(DevicePage::Notifications), clock.at());
        assert_eq!(window.current_section(), None, "another page measures its own");
    }

    #[test]
    fn content_above_the_first_heading_leaves_the_first_headed_section_marked() {
        let clock = Clock(Instant::now());
        let mut window = appearance(&clock);
        let target = window.settings_target().expect("a page is open");
        let measured: Vec<_> = window.sections_shown(target).iter().map(|section| section.id).collect();
        for (at, id) in measured.iter().enumerate() {
            window.update(Message::Spy(SpyMessage::Top(*id, at as f32 * 400.0)), clock.at());
        }
        window.update(Message::Spy(SpyMessage::Scrolled { by: 0.0, reach: 2000.0, height: 600.0 }), clock.at());
        let tree = tree_of(&window, DevicePage::Appearance).expect("a tree");
        assert!(tree.sections[0].current, "the first heading's mark, whatever stands above it: {tree:?}");
    }

    #[test]
    fn no_tree_on_mobile_or_while_searching() {
        let clock = Clock(Instant::now());
        let mut window = appearance(&clock);
        assert!(tree_of(&window, DevicePage::Appearance).is_some());
        window.set_room(NARROW);
        assert!(tree_of(&window, DevicePage::Appearance).is_none(), "the mobile list has no tree");
        window.set_room(WIDE);
        window.update(Message::SettingsSearch(SearchMessage::Typed("sounds".into())), clock.at());
        window.update(Message::Tick, Clock(clock.0 + Duration::from_millis(400)).at());
        assert!(window.settings_found().is_some());
        assert!(tree_of(&window, DevicePage::Appearance).is_none(), "a search shows its own cards");
    }

    #[test]
    fn a_section_shows_exactly_when_one_of_its_rows_is_offered() {
        let clock = Clock(Instant::now());
        let window = appearance(&clock);
        let target = SettingsTarget::Device(DevicePage::Appearance);
        let shown = window.sections_shown(target);
        let page = crate::settings_catalogue::entry(target).expect("a catalogue page");
        let offered: Vec<_> = page
            .sections
            .iter()
            .filter(|section| section.rows().any(|row| window.row(row.id).is_some()))
            .map(|section| section.id)
            .collect();
        assert_eq!(shown.iter().map(|section| section.id).collect::<Vec<_>>(), offered);
        assert!(!shown.is_empty());
    }

    #[test]
    fn the_project_rows_show_only_in_a_build_that_knows_its_repository() {
        let clock = Clock(Instant::now());
        let bare = appearance(&clock).with_project(None);
        assert!(bare.settings_list().expect("open").links.is_empty());
        let project = channel::Repository::parse("https://example.invalid/o/r");
        let window = appearance(&clock).with_project(project);
        let links = window.settings_list().expect("open").links;
        let named: Vec<_> = links.iter().map(|link| (link.link, link.name, link.icon)).collect();
        assert_eq!(
            named,
            [
                (ProjectLink::WhatsNew, Phrase::WhatsNew, PageIcon::Sparkle),
                (ProjectLink::Feedback, Phrase::SubmitFeedback, PageIcon::ChatCircleDots),
            ]
        );
    }

    #[test]
    fn whats_new_opens_this_releases_notes_and_feedback_the_issues() {
        let clock = Clock(Instant::now());
        let project = channel::Repository::parse("https://example.invalid/o/r").expect("an address");
        let mut window = appearance(&clock).with_project(Some(project));
        let asked = |todo: Vec<Ask>| {
            todo.into_iter().find_map(|ask| if let Ask::OpenLink(link) = ask { Some(link) } else { None })
        };
        let notes = window.update(Message::OpenLink(ProjectLink::WhatsNew), clock.at());
        assert_eq!(asked(notes), Some(project.release_notes(terms::BUILD)));
        let issues = window.update(Message::OpenLink(ProjectLink::Feedback), clock.at());
        assert_eq!(asked(issues), Some(project.issues()));
        let mut none = appearance(&clock).with_project(None);
        assert!(
            none.update(Message::OpenLink(ProjectLink::Feedback), clock.at())
                .iter()
                .all(|ask| !matches!(ask, Ask::OpenLink(_)))
        );
    }

    #[test]
    fn a_link_not_opened_is_said_in_a_toast() {
        let clock = Clock(Instant::now());
        let mut window = appearance(&clock);
        window.update(Message::LinkNotOpened, clock.at());
        let toast = window.toast().expect("a toast");
        assert_eq!(toast.place, None);
        assert_eq!(toast.telling.said, Sentence::Phrase(Phrase::LinkNotOpened));
    }

    #[test]
    fn a_servers_pages_are_grouped_under_the_tables_headings_and_the_roles_panel_follows_the_tab() {
        let clock = Clock(Instant::now());
        let (mut window, owls) = crate::harness::placed_holding(
            &clock,
            crate::harness::ADMIN_PLACE,
            proto::rules::Grants::from_words(&["MANAGE_SERVER", "MANAGE_ROLES", "MANAGE_EMOJI", "MANAGE_MEMBERS"]),
        );
        window.set_room(WIDE);
        tell(&mut window, &clock, owls, place::Message::Page(place::PageMessage::Settings(Page::Roles)));
        let list = window.settings_list().expect("open");
        let headings: Vec<_> = list.groups.iter().map(|group| group.heading).collect();
        assert_eq!(headings[0], None);
        assert!(headings.contains(&Some(SettingsHeading::Expressions)));
        assert!(headings.contains(&Some(SettingsHeading::People)));
        assert_eq!(list.overrides, Overrides::Shown(OverrideList::Roles));
        tell(&mut window, &clock, owls, place::Message::Page(place::PageMessage::BackToSettings));
        assert_eq!(window.settings_list().expect("open").overrides, Overrides::Dismissed(OverrideList::Roles));
        tell(&mut window, &clock, owls, place::Message::Page(place::PageMessage::Settings(Page::About)));
        assert_eq!(window.settings_list().expect("open").overrides, Overrides::None);
        window.set_room(NARROW);
        tell(&mut window, &clock, owls, place::Message::Page(place::PageMessage::Settings(Page::Roles)));
        assert_eq!(
            window.settings_list().expect("open").overrides,
            Overrides::None,
            "mobile has no sidebar to stand in"
        );
    }

    #[test]
    fn a_channels_window_lists_its_tabs_under_its_name_with_a_delete_row() {
        let clock = Clock(Instant::now());
        let (mut window, owls) = crate::harness::placed_holding(
            &clock,
            crate::harness::ADMIN_PLACE,
            proto::rules::Grants::from_words(&["MANAGE_CHANNEL", "MANAGE_ROLES", "INVITE_MEMBER"]),
        );
        window.set_room(WIDE);
        let general = place::ListKey::Channel(crate::harness::channel_id(crate::harness::GENERAL));
        tell(&mut window, &clock, owls, place::Message::Page(place::PageMessage::OpenChannelSettings(general)));
        assert_eq!(window.settings_target(), Some(SettingsTarget::Channel(ChannelPage::Overview)));
        let list = window.settings_list().expect("open");
        assert_eq!(list.title, SettingsTitle::Channel { kind: TitleKind::Text, name: "general".into() });
        assert_eq!(list.foot, Some(SettingsFoot::DeleteChannel));
        let tabs: Vec<_> = list.groups[0].items.iter().map(|item| item.target).collect();
        assert!(tabs.starts_with(&[
            SettingsTarget::Channel(ChannelPage::Overview),
            SettingsTarget::Channel(ChannelPage::Permissions)
        ]));
        tell(
            &mut window,
            &clock,
            owls,
            place::Message::Page(place::PageMessage::ChannelPage(ChannelPage::Permissions)),
        );
        let shown = window.settings_list().expect("open");
        assert_eq!(shown.overrides, Overrides::Shown(OverrideList::Access));
        assert_eq!(shown.foot, None, "the delete row waits while the overrides are in its place");
    }
}
