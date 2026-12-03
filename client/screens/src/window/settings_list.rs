//! The list of settings pages: which pages it offers, how they are grouped and headed, in what order and which is
//! open, decided here so a front end only turns each name into words.

use super::*;
use crate::VoiceProbe;
use crate::settings_catalogue::{CATALOGUE, Group, Needs};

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
}

/// What the list is titled.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SettingsTitle {
    /// The open server's name: its own settings.
    Server,
    /// The word for settings: the person's own.
    Settings,
}

/// What a group of the list is headed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SettingsHeading {
    /// The open server's account.
    YourAccount,
    /// This device's pages.
    AppSettings,
}

/// One page of the list.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SettingsItem {
    /// The page it opens.
    pub target: SettingsTarget,
    /// Whether that page is the open one.
    pub current: bool,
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
    /// The profile card, while signed in.
    pub profile: Option<ProfileCard>,
    /// Whether signing out is offered.
    pub sign_out: bool,
    /// How a search narrows the list.
    pub searching: Searching,
}

impl Window {
    /// The page of settings open now: a page of this device's, one of the open server's account, or a page of its
    /// settings.
    pub fn settings_target(&self) -> Option<SettingsTarget> {
        if let Some(page) = self.device() {
            return Some(SettingsTarget::Device(page));
        }
        let place = self.open()?;
        if let Some(account) = place.account() {
            Some(account.page().target())
        } else {
            place.settings().map(|settings| SettingsTarget::Server(settings.page()))
        }
    }

    /// Whether what `needs` asks of the window holds.
    pub(crate) fn offers(&self, needs: Needs) -> bool {
        match needs {
            Needs::Always => true,
            Needs::SignedIn => self.open().is_some_and(Place::signed_in),
            Needs::Startup => self.startup().is_some(),
            Needs::Updates => self.update_card().automatic.is_some(),
            Needs::Room => self.voice_probe().and_then(VoiceProbe::room).is_some(),
        }
    }

    /// The list of pages beside the open one, none while no settings are open. A server's settings list its own pages
    /// under its name; the person's own list the account while signed in, then this device's pages, the desktop's only
    /// where the system offers it; a search keeps only the pages it found.
    pub fn settings_list(&self) -> Option<SettingsList> {
        let target = self.settings_target()?;
        let item = |at: SettingsTarget| SettingsItem { target: at, current: at == target };
        let signed = self.open().filter(|place| place.signed_in());
        if let (SettingsTarget::Server(_), Some(place)) = (target, signed) {
            let items = place.pages().into_iter().map(|page| item(SettingsTarget::Server(page))).collect();
            return Some(SettingsList {
                title: SettingsTitle::Server,
                groups: vec![SettingsGroup { heading: None, items }],
                profile: None,
                sign_out: false,
                searching: Searching::No,
            });
        }
        let found = self.settings_found();
        let kept =
            |at: SettingsTarget| found.as_ref().is_none_or(|found| found.pages.iter().any(|page| page.target == at));
        let mut groups = Vec::new();
        for group in [Group::YourAccount, Group::AppSettings] {
            let items: Vec<_> = CATALOGUE
                .iter()
                .filter(|page| page.group == Some(group) && self.offers(page.needs) && kept(page.target))
                .map(|page| item(page.target))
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
        Some(SettingsList { title: SettingsTitle::Settings, groups, sign_out: signed.is_some(), profile, searching })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::AccountPage;
    use crate::harness::{Clock, id, tell, two_signed_in};
    use std::time::Instant;

    fn targets(list: &SettingsList, group: usize) -> Vec<SettingsTarget> {
        list.groups[group].items.iter().map(|item| item.target).collect()
    }

    fn startup() -> Remembered {
        Remembered { startup: Some(choices::Startup::default()), ..Remembered::default() }
    }

    #[test]
    fn signed_in_the_list_is_your_account_then_app_settings_in_fluxers_order() {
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
    fn a_servers_settings_list_its_pages_under_its_name_with_no_heading() {
        let clock = Clock(Instant::now());
        let (window, owls) = crate::harness::overview_open(&clock);
        let list = window.settings_list().expect("settings are open");
        assert_eq!(list.title, SettingsTitle::Server);
        assert_eq!(list.groups.len(), 1);
        assert_eq!(list.groups[0].heading, None);
        let offered: Vec<_> = window.place(owls).map(Place::pages).unwrap_or_default();
        let listed: Vec<_> = list.groups[0].items.iter().map(|item| item.target).collect();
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
}
