//! A channel's or category's own settings window: the tabs it offers by the grant words held, and what each holds while
//! it is open. A category offers its Overview alone: the wire has no overwrites for one.

pub mod access;
pub mod overview;

use crate::channel_settings::Mark;
use crate::draft::Editing;
use crate::invite::{InviteDates, ListedInvite};
use crate::loaded::Loaded;
use crate::notice::{self, Notice};
use crate::place::{self, ChannelList, ListKey, ops};
use crate::settings::{Measure, OverridePanel};
use crate::settings_catalogue::PageIcon;
use crate::webhooks::Webhooks;
use access::AccessPage;
use overview::{ChannelOverview, OverviewKind};
use proto::rules::{Grant, Grants, Holds, Kind};
use terms::ChannelId;
use words::Phrase;

/// A tab of a channel's settings window.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ChannelPage {
    /// Its name, a text channel's topic and a voice channel's limit.
    Overview,
    /// Who has an override in it, and what each says of each word.
    Permissions,
    /// The invite links made for it.
    Invites,
    /// The webhooks that post into it.
    Webhooks,
}

/// One tab of a channel's window, as the list shows it.
#[derive(Clone, Copy, Debug)]
pub struct ChannelPageEntry {
    /// The tab.
    pub page: ChannelPage,
    /// Its name in the list.
    pub name: Phrase,
    /// Its icon in the list.
    pub icon: PageIcon,
    /// The grant word that offers it.
    pub needs: Grant,
    /// How wide it stands.
    pub measure: Measure,
}

const fn entry(page: ChannelPage, name: Phrase, icon: PageIcon, needs: Grant, measure: Measure) -> ChannelPageEntry {
    ChannelPageEntry { page, name, icon, needs, measure }
}

/// Every tab of a channel's window, in the order the list shows them.
pub static PAGES: [ChannelPageEntry; 4] = [
    entry(ChannelPage::Overview, Phrase::Overview, PageIcon::Gear, Grant::ManageChannel, Measure::Column),
    entry(ChannelPage::Permissions, Phrase::Permissions, PageIcon::Shield, Grant::ManageRoles, Measure::Column),
    entry(ChannelPage::Invites, Phrase::Invites, PageIcon::Ticket, Grant::InviteMember, Measure::Column),
    entry(ChannelPage::Webhooks, Phrase::Webhooks, PageIcon::WebhooksLogo, Grant::ManageWebhooks, Measure::Column),
];

impl ChannelPage {
    /// The tab's row of the table.
    pub fn entry(self) -> &'static ChannelPageEntry {
        // Every tab is in the table once: a test holds it.
        PAGES.iter().find(|entry| entry.page == self).unwrap_or(&PAGES[0])
    }

    /// How wide this tab stands.
    pub fn measure(self) -> Measure {
        self.entry().measure
    }
}

/// The tabs the window of `key`, a channel of `kind` (none for a category), offers someone holding `grants`: a category
/// only Overview; Permissions needs `ManageRoles` alone, as the wire gates it; Webhooks only for a kind that
/// holds them.
pub(crate) fn offered(key: &ListKey, kind: Option<Kind>, grants: Grants) -> Vec<ChannelPage> {
    let tab = |entry: &&ChannelPageEntry| {
        grants.holds(entry.needs)
            && match (key, entry.page) {
                (ListKey::Category(_), ChannelPage::Overview) => true,
                (ListKey::Category(_), ChannelPage::Permissions | ChannelPage::Invites | ChannelPage::Webhooks) => {
                    false
                }
                (ListKey::Channel(_), ChannelPage::Overview | ChannelPage::Invites) => true,
                (ListKey::Channel(_), ChannelPage::Permissions) => true,
                (ListKey::Channel(_), ChannelPage::Webhooks) => kind.is_some_and(|kind| kind.holds(Holds::Webhooks)),
            }
    };
    PAGES.iter().filter(tab).map(|entry| entry.page).collect()
}

/// A channel's or category's settings window, open.
#[derive(Clone, Debug, PartialEq)]
pub struct ChannelWindow {
    key: ListKey,
    page: ChannelPage,
    overview: ChannelOverview,
    /// Permissions, while that tab is open.
    access: Option<AccessPage>,
    /// Whether the Permissions tab's own list stands in the sidebar's place.
    pub(crate) overrides: OverridePanel,
    /// The invites of the server, while Invites is open; the tab shows the channel's.
    pub(crate) invites: Loaded<Vec<ListedInvite>>,
    pub(crate) invite_dates: InviteDates,
    /// The channel's webhooks and the dialog the tab is in, while Webhooks is open.
    pub(crate) webhooks: Option<Webhooks>,
    /// What the window says about an ask made in it that did not go through; one opened anew has none.
    pub(crate) notices: Vec<Notice>,
}

impl ChannelWindow {
    /// The window of `key`, open on Overview; none for one the list does not hold.
    pub(crate) fn new(key: ListKey, list: &ChannelList) -> Option<ChannelWindow> {
        let overview = ChannelOverview::of(key.clone(), list)?;
        Some(ChannelWindow {
            key,
            page: ChannelPage::Overview,
            overview,
            access: None,
            overrides: OverridePanel::Shown,
            invites: Loaded::Loading,
            invite_dates: InviteDates::default(),
            webhooks: None,
            notices: Vec::new(),
        })
    }

    /// The channel or category it is for.
    pub fn key(&self) -> &ListKey {
        &self.key
    }

    /// The channel's kind; none for a category.
    pub fn kind(&self) -> Option<Kind> {
        self.overview.channel_kind()
    }

    /// What the window is for: a text channel, a voice channel or a category.
    pub fn of(&self) -> OverviewKind {
        self.overview.kind()
    }

    /// The channel's or category's name, as the server last said it: the window's title.
    pub fn name(&self) -> &str {
        self.overview.saved_name()
    }

    /// The tab open.
    pub fn page(&self) -> ChannelPage {
        self.page
    }

    /// The Overview tab.
    pub fn overview(&self) -> &ChannelOverview {
        &self.overview
    }

    /// The Permissions tab; none unless it is open.
    pub fn access(&self) -> Option<&AccessPage> {
        self.access.as_ref()
    }

    /// Whether the Permissions tab's own list stands in the sidebar's place.
    pub fn overrides(&self) -> OverridePanel {
        self.overrides
    }

    /// The invites made for this channel: the server's, those of it; loading or failed as the read was.
    pub fn invites(&self) -> Loaded<Vec<&ListedInvite>> {
        let ChannelWindow { key: ListKey::Channel(channel), invites, .. } = self else { return Loaded::Loading };
        match invites {
            Loaded::Loading => Loaded::Loading,
            Loaded::Failed(why) => Loaded::Failed(why.clone()),
            Loaded::Ready(listed) => {
                Loaded::Ready(listed.iter().filter(|invite| invite.channel.as_ref() == Some(channel)).collect())
            }
        }
    }

    /// The dates the invites list offers.
    pub fn invite_dates(&self) -> &InviteDates {
        &self.invite_dates
    }

    /// The webhooks and the dialog the tab is in; none unless Webhooks is open.
    pub fn webhooks(&self) -> Option<&Webhooks> {
        self.webhooks.as_ref()
    }

    /// What the window says, as it shows it.
    pub fn notices(&self) -> Vec<Notice> {
        notice::shown(&self.notices)
    }

    /// The Webhooks tab, to change.
    pub(crate) fn webhooks_mut(&mut self) -> Option<&mut Webhooks> {
        self.webhooks.as_mut()
    }

    /// The invites read, to change.
    pub(crate) fn invites_mut(&mut self) -> &mut Loaded<Vec<ListedInvite>> {
        &mut self.invites
    }

    /// The Overview tab, to change.
    pub(crate) fn overview_mut(&mut self) -> &mut ChannelOverview {
        &mut self.overview
    }

    /// The Permissions tab, to change.
    pub(crate) fn access_mut(&mut self) -> Option<&mut AccessPage> {
        self.access.as_mut()
    }

    /// Opens `tab`, if the window `offered` it, and asks for what it reads: nothing for Overview, the overwrites for
    /// Permissions, the invites for Invites, the webhooks for Webhooks. Choosing Permissions again puts its list back
    /// in the sidebar's place without reading it again.
    pub(crate) fn show(&mut self, tab: ChannelPage, offered: &[ChannelPage]) -> Vec<place::Ask> {
        if !offered.contains(&tab) {
            return Vec::new();
        }
        if tab == self.page {
            if tab == ChannelPage::Permissions {
                self.overrides = OverridePanel::Shown;
            }
            return Vec::new();
        }
        self.page = tab;
        self.access = None;
        self.webhooks = None;
        let ListKey::Channel(channel) = &self.key else { return Vec::new() };
        match tab {
            ChannelPage::Overview => Vec::new(),
            ChannelPage::Permissions => {
                let Some(kind) = self.overview.channel_kind() else { return Vec::new() };
                self.overrides = OverridePanel::Shown;
                self.access = Some(AccessPage::new(channel.clone(), kind));
                vec![ops::list_overwrites(channel.clone())]
            }
            ChannelPage::Invites => {
                self.invites = Loaded::Loading;
                vec![ops::list_invites()]
            }
            ChannelPage::Webhooks => {
                self.webhooks = Some(Webhooks::scoped(channel.clone()));
                vec![ops::list_webhooks()]
            }
        }
    }

    /// The list of channels changed: the fields not edited here follow it. False once the channel or category is no
    /// longer listed, which closes the window.
    pub(crate) fn follow(&mut self, list: &ChannelList) -> bool {
        let Some((_, values)) = overview::listed(&self.key, list) else { return false };
        self.overview.follow(values);
        true
    }

    /// The overwrites of `channel` as the server last said them.
    pub(crate) fn overwrites(&mut self, channel: &ChannelId, marks: &Loaded<Vec<Mark>>) {
        if let Some(open) = self.access.as_mut().filter(|open| open.channel() == channel) {
            open.follow(marks);
        }
    }

    /// Back to the sidebar's own list: the Permissions list is put away.
    pub(crate) fn back_to_settings(&mut self) {
        self.overrides = OverridePanel::Dismissed;
    }

    /// The Permissions list stands in the sidebar's place again.
    pub(crate) fn show_overrides(&mut self) {
        self.overrides = OverridePanel::Shown;
    }

    /// The form of the open tab, if it has one.
    pub(crate) fn editing(&self) -> Option<&dyn Editing> {
        match self.page {
            ChannelPage::Overview => Some(&self.overview),
            ChannelPage::Permissions => self.access.as_ref().map(|access| access as &dyn Editing),
            ChannelPage::Invites | ChannelPage::Webhooks => None,
        }
    }

    /// The same, to change.
    pub(crate) fn editing_mut(&mut self) -> Option<&mut dyn Editing> {
        match self.page {
            ChannelPage::Overview => Some(&mut self.overview),
            ChannelPage::Permissions => self.access.as_mut().map(|access| access as &mut dyn Editing),
            ChannelPage::Invites | ChannelPage::Webhooks => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::harness::{Clock, GENERAL, channel_id, holding, tell};
    use crate::place::LobbyMessage;
    use crate::{PlaceId, Window};
    use proto::chatkord_v1::{CategorySummary, ChannelKind, ChannelSummary, ChannelsSummary};
    use std::time::Instant;

    fn held(words: &[Grant]) -> Grants {
        words.iter().copied().collect()
    }

    fn chat() -> terms::CategoryId {
        terms::CategoryId::parse("chat").unwrap()
    }

    fn manager(clock: &Clock) -> (Window, PlaceId) {
        holding(clock, held(&[Grant::ManageChannel]))
    }

    #[test]
    fn a_category_offers_overview_alone() {
        let every = Grants::every();
        assert_eq!(offered(&ListKey::Category(chat()), None, every), [ChannelPage::Overview]);
        assert!(offered(&ListKey::Category(chat()), None, held(&[Grant::ManageRoles, Grant::InviteMember])).is_empty());
    }

    #[test]
    fn a_channel_offers_its_pages_by_the_words_held() {
        let text = ListKey::Channel(channel_id(GENERAL));
        let tabs = |kind, words: &[Grant]| offered(&text, Some(kind), held(words));
        assert!(tabs(Kind::Text, &[]).is_empty());
        assert_eq!(tabs(Kind::Text, &[Grant::ManageChannel]), [ChannelPage::Overview]);
        assert_eq!(
            tabs(Kind::Text, &[Grant::ManageRoles]),
            [ChannelPage::Permissions],
            "Manage roles alone gates the overwrites"
        );
        assert_eq!(
            tabs(Kind::Text, &[Grant::ManageChannel, Grant::ManageRoles]),
            [ChannelPage::Overview, ChannelPage::Permissions]
        );
        assert_eq!(tabs(Kind::Text, &[Grant::InviteMember]), [ChannelPage::Invites]);
        assert_eq!(tabs(Kind::Text, &[Grant::ManageWebhooks]), [ChannelPage::Webhooks]);
        assert_eq!(
            tabs(Kind::Voice, &[Grant::ManageChannel, Grant::ManageRoles, Grant::InviteMember, Grant::ManageWebhooks]),
            [ChannelPage::Overview, ChannelPage::Permissions, ChannelPage::Invites, ChannelPage::Webhooks],
            "a voice channel holds webhooks since protocol 1.4"
        );
        assert_eq!(
            tabs(Kind::Text, &Grant::ALL),
            [ChannelPage::Overview, ChannelPage::Permissions, ChannelPage::Invites, ChannelPage::Webhooks]
        );
    }

    #[test]
    fn every_channel_tab_is_in_the_table_once() {
        for tab in [ChannelPage::Overview, ChannelPage::Permissions, ChannelPage::Invites, ChannelPage::Webhooks] {
            assert_eq!(PAGES.iter().filter(|entry| entry.page == tab).count(), 1);
            assert_eq!(tab.entry().page, tab);
        }
    }

    #[test]
    fn edit_channel_opens_the_channels_window_on_overview() {
        let clock = Clock(Instant::now());
        let (mut window, owls) = manager(&clock);
        let key = ListKey::Channel(channel_id(GENERAL));
        let todo =
            tell(&mut window, &clock, owls, place::Message::Page(place::PageMessage::OpenChannelSettings(key.clone())));
        assert!(todo.is_empty(), "Overview reads nothing: the list holds its fields: {todo:?}");
        let open = window.open().unwrap().channel_window().expect("the window is open");
        assert_eq!((open.key(), open.page(), open.name()), (&key, ChannelPage::Overview, GENERAL));
        let tabs = window.open().unwrap().channel_pages();
        assert_eq!(tabs, [ChannelPage::Overview]);
    }

    #[test]
    fn a_window_whose_channel_is_deleted_closes() {
        let clock = Clock(Instant::now());
        let (mut window, owls) = manager(&clock);
        let key = ListKey::Channel(channel_id(GENERAL));
        tell(&mut window, &clock, owls, place::Message::Page(place::PageMessage::OpenChannelSettings(key)));
        let other = ChannelSummary {
            channel_id: "lounge".into(),
            name: "Lounge".into(),
            kind: ChannelKind::Voice.into(),
            timeline_id: "t-lounge".into(),
            category_id: Some("chat".into()),
            ..Default::default()
        };
        let categories = vec![CategorySummary { category_id: "chat".into(), name: "Chat".into(), position: 0 }];
        let left = ChannelsSummary { channels: vec![other], version: 1, categories, ..Default::default() };
        let listed = place::listed(&left);
        tell(&mut window, &clock, owls, place::Message::Lobby(LobbyMessage::Channels(Ok(Box::new(listed)))));
        assert!(window.open().unwrap().channel_window().is_none(), "its channel left the list");
    }

    #[test]
    fn the_old_channels_page_is_gone() {
        assert_eq!(crate::settings::PAGES.len(), 8);
        let every = Grants::every();
        assert!(
            crate::settings::Page::offered(every).iter().all(|page| page.entry().name != Phrase::Channels),
            "no server page is named Channels"
        );
    }
}
