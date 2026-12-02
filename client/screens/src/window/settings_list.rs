//! The list of settings pages: which pages it offers, how they are grouped and headed, in what order and which is
//! open, decided here so a front end only turns each name into words.

use super::*;

/// A page of settings the window can show.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SettingsTarget {
    /// A page of this device's settings.
    Device(DevicePage),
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
    /// The open server's name, over the account's page.
    Server,
    /// This device, over its own pages.
    ThisDevice,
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

/// The list of settings pages and where the person is in it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SettingsList {
    /// What it is titled.
    pub title: SettingsTitle,
    /// Its groups, in the order shown.
    pub groups: Vec<SettingsGroup>,
}

impl Window {
    /// The page of settings open now: a page of this device's, the open server's account, or a page of its settings.
    pub fn settings_target(&self) -> Option<SettingsTarget> {
        if let Some(page) = self.device() {
            return Some(SettingsTarget::Device(page));
        }
        let place = self.open()?;
        if place.account().is_some() {
            Some(SettingsTarget::Account)
        } else {
            place.settings().map(|settings| SettingsTarget::Server(settings.page()))
        }
    }

    /// The list of pages beside the open one, none while no settings are open. A server's settings list its own pages
    /// under its name; the person's own list the account under the server's name while signed in, then this device's
    /// pages, Startup and window among them only where the system offers it.
    pub fn settings_list(&self) -> Option<SettingsList> {
        let target = self.settings_target()?;
        let item = |at: SettingsTarget| SettingsItem { target: at, current: at == target };
        let signed = self.open().filter(|place| place.signed_in());
        if let (SettingsTarget::Server(_), Some(place)) = (target, signed) {
            let items = place.pages().into_iter().map(|page| item(SettingsTarget::Server(page))).collect();
            return Some(SettingsList {
                title: SettingsTitle::Server,
                groups: vec![SettingsGroup { heading: None, items }],
            });
        }
        let mut groups = Vec::new();
        if signed.is_some() {
            groups.push(SettingsGroup {
                heading: Some(SettingsHeading::Server),
                items: vec![item(SettingsTarget::Account)],
            });
        }
        let mut pages = vec![DevicePage::Appearance, DevicePage::VoiceAndVideo, DevicePage::Notifications];
        if self.startup().is_some() {
            pages.push(DevicePage::Startup);
        }
        pages.push(DevicePage::AboutChatkord);
        let items = pages.into_iter().map(|page| item(SettingsTarget::Device(page))).collect();
        groups.push(SettingsGroup { heading: Some(SettingsHeading::ThisDevice), items });
        Some(SettingsList { title: SettingsTitle::Settings, groups })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::harness::{Clock, id, tell, two_signed_in};
    use std::time::Instant;

    fn device_pages(list: &SettingsList) -> Vec<DevicePage> {
        let last = list.groups.last().map(|group| group.items.as_slice()).unwrap_or_default();
        last.iter()
            .filter_map(|item| match item.target {
                SettingsTarget::Device(page) => Some(page),
                SettingsTarget::Account | SettingsTarget::Server(_) => None,
            })
            .collect()
    }

    #[test]
    fn the_signed_in_personal_list_has_the_account_under_the_server_then_this_devices_pages() {
        let clock = Clock(Instant::now());
        let mut window = two_signed_in(&clock);
        let owls = id(&window, 0);
        tell(&mut window, &clock, owls, place::Message::Page(place::PageMessage::OpenAccount));
        let list = window.settings_list().expect("settings are open");
        assert_eq!(list.title, SettingsTitle::Settings);
        let headings: Vec<_> = list.groups.iter().map(|group| group.heading).collect();
        assert_eq!(headings, [Some(SettingsHeading::Server), Some(SettingsHeading::ThisDevice)]);
        assert_eq!(list.groups[0].items, [SettingsItem { target: SettingsTarget::Account, current: true }]);
        assert_eq!(
            device_pages(&list),
            [DevicePage::Appearance, DevicePage::VoiceAndVideo, DevicePage::Notifications, DevicePage::AboutChatkord]
        );
    }

    #[test]
    fn the_signed_out_personal_list_has_no_account_group() {
        let clock = Clock(Instant::now());
        let rows = vec![door::Opening::Account(crate::harness::owls(), crate::harness::ADA.into())];
        let (mut window, _) = Window::launch(rows, None, clock.0);
        window.update(Message::OpenDevice(DevicePage::Notifications), clock.at());
        let list = window.settings_list().expect("settings are open");
        assert_eq!(list.groups.len(), 1);
        assert_eq!(list.groups[0].heading, Some(SettingsHeading::ThisDevice));
        assert!(list.groups[0].items.iter().all(|item| matches!(item.target, SettingsTarget::Device(_))));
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
    fn startup_and_window_is_listed_only_where_the_system_offers_it() {
        let clock = Clock(Instant::now());
        let window = two_signed_in(&clock);
        let rows = vec![door::Opening::Account(crate::harness::owls(), crate::harness::ADA.into())];
        let (mut bare, _) = Window::launch(rows, None, clock.0);
        bare.update(Message::OpenDevice(DevicePage::Appearance), clock.at());
        assert!(window.startup().is_none());
        assert!(!device_pages(&bare.settings_list().expect("open")).contains(&DevicePage::Startup));
        let remembered = Remembered { startup: Some(choices::Startup::default()), ..Remembered::default() };
        let mut offering = bare.remembering(remembered, std::collections::BTreeMap::new());
        offering.update(Message::OpenDevice(DevicePage::Appearance), clock.at());
        let pages = device_pages(&offering.settings_list().expect("open"));
        assert_eq!(pages[3], DevicePage::Startup, "between Notifications and About");
        assert_eq!(pages.len(), 5);
    }

    #[test]
    fn exactly_the_open_page_is_current() {
        let clock = Clock(Instant::now());
        let rows = vec![door::Opening::Account(crate::harness::owls(), crate::harness::ADA.into())];
        let (mut window, _) = Window::launch(rows, None, clock.0);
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
        assert_eq!(window.settings_target(), Some(SettingsTarget::Device(DevicePage::VoiceAndVideo)));
    }
}
