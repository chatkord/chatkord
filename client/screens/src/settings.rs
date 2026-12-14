//! A server's settings in the content area: which pages a person may open, by the grant words their roles hold, and
//! what the open one shows: the server's name and colour, the roles, the server's emoji, the invites that work, the
//! members, the bans or the webhooks.

use crate::door::Server;
use crate::emoji_settings::EmojiSettings;
use crate::invite::{InviteDates, ListedInvite};
use crate::loaded::Loaded;
use crate::members::{BanFinding, Finding, ListedMember};
use crate::notice::{self, Notice};
use crate::overview::Overview;
use crate::place::{OpenPage, Served};
use crate::roles::Roles;
use crate::server_about::ServerAbout;
use crate::settings_catalogue::PageIcon;
use crate::webhooks::Webhooks;
use proto::rules::{Grant, Grants};
use words::Phrase;

/// A page of a server's settings.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Page {
    /// The server's name, colour, picture, banner and switches, and handing it over.
    Overview,
    /// The roles in their order, to make, change, move and delete.
    Roles,
    /// The server's release and protocol, and its debug report.
    About,
    /// The server's own emoji, to upload, rename and delete.
    Emoji,
    /// The webhooks, to make, give a new secret and delete.
    Webhooks,
    /// The members, to manage.
    Members,
    /// The invites that still work.
    Invites,
    /// The accounts banned, to lift.
    Bans,
}

/// A heading of the server's list; the first run of pages has none.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PageGroup {
    /// Emoji.
    Expressions,
    /// Webhooks.
    Integrations,
    /// Members, invites and bans.
    People,
}

/// How wide a settings page stands: a column for a form, the wide measure for a table or a list beside its editor.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Measure {
    /// The device column.
    Column,
    /// As wide as the room, up to the wide measure.
    Wide,
}

/// One page of a server's settings, as the list shows it.
#[derive(Clone, Copy, Debug)]
pub struct ServerPageEntry {
    /// The page.
    pub page: Page,
    /// The heading it stands under; none for the first run.
    pub group: Option<PageGroup>,
    /// Its name in the list.
    pub name: Phrase,
    /// Its icon in the list.
    pub icon: PageIcon,
    /// The grant word that offers it.
    pub needs: Grant,
    /// How wide it stands.
    pub measure: Measure,
}

const fn entry(
    page: Page,
    group: Option<PageGroup>,
    name: Phrase,
    icon: PageIcon,
    needs: Grant,
    measure: Measure,
) -> ServerPageEntry {
    ServerPageEntry { page, group, name, icon, needs, measure }
}

/// Every page of a server's settings, in the order the list shows them.
pub static PAGES: [ServerPageEntry; 8] = [
    entry(Page::Overview, None, Phrase::Overview, PageIcon::Gear, Grant::ManageServer, Measure::Column),
    entry(Page::Roles, None, Phrase::Roles, PageIcon::Shield, Grant::ManageRoles, Measure::Column),
    entry(Page::About, None, Phrase::About, PageIcon::Info, Grant::ManageServer, Measure::Column),
    entry(
        Page::Emoji,
        Some(PageGroup::Expressions),
        Phrase::Emoji,
        PageIcon::Smiley,
        Grant::ManageEmoji,
        Measure::Wide,
    ),
    entry(
        Page::Webhooks,
        Some(PageGroup::Integrations),
        Phrase::Webhooks,
        PageIcon::WebhooksLogo,
        Grant::ManageWebhooks,
        Measure::Wide,
    ),
    entry(Page::Members, Some(PageGroup::People), Phrase::Members, PageIcon::User, Grant::ManageMembers, Measure::Wide),
    entry(
        Page::Invites,
        Some(PageGroup::People),
        Phrase::Invites,
        PageIcon::Ticket,
        Grant::InviteMember,
        Measure::Column,
    ),
    entry(Page::Bans, Some(PageGroup::People), Phrase::Bans, PageIcon::Prohibit, Grant::ManageMembers, Measure::Column),
];

impl Page {
    /// The page's row of the table.
    pub fn entry(self) -> &'static ServerPageEntry {
        // Every page is in the table once: a test holds it.
        PAGES.iter().find(|entry| entry.page == self).unwrap_or(&PAGES[0])
    }

    /// How wide this page stands.
    pub fn measure(self) -> Measure {
        self.entry().measure
    }

    /// The pages someone holding `grants` may open, in the order the list shows them.
    pub(crate) fn offered(grants: Grants) -> Vec<Page> {
        PAGES.iter().filter(|entry| grants.holds(entry.needs)).map(|entry| entry.page).collect()
    }
}

/// Whether a tab's own list stands in the sidebar's place (desktop): shown each time the tab opens, put away by Back to
/// settings, brought back by Back to the list or by choosing the tab again.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum OverridePanel {
    /// The list stands in the sidebar's place.
    #[default]
    Shown,
    /// The sidebar is back.
    Dismissed,
}

/// A server's settings, open.
#[derive(Clone, Debug, PartialEq)]
pub struct ServerSettings {
    pub(crate) page: Page,
    /// The server's name and colour, while that page is open.
    pub(crate) overview: Option<Overview>,
    /// The server's release, protocol and debug report, while that page is open.
    pub(crate) about: Option<ServerAbout>,
    /// The roles, while that page is open.
    pub(crate) roles: Option<Roles>,
    /// The emoji page's own state, while that page is open; the emoji themselves are the place's.
    pub(crate) emoji: Option<EmojiSettings>,
    pub(crate) invites: Loaded<Vec<ListedInvite>>,
    /// The webhooks and the dialog the page is in, while that page is open.
    pub(crate) webhooks: Option<Webhooks>,
    pub(crate) members: Loaded<Vec<ListedMember>>,
    /// Which members the members page shows, and the menu open on one.
    pub(crate) finding: Finding,
    /// Which bans the bans page shows.
    pub(crate) bans: BanFinding,
    /// Whether the open tab's own list stands in the sidebar's place.
    pub(crate) overrides: OverridePanel,
    /// The dates the invite dialog's expiry offers: this device's clock, held once.
    pub(crate) invite_dates: InviteDates,
    /// What the page says about an ask made on it that did not go through; a page opened anew has none.
    pub(crate) notices: Vec<Notice>,
}

impl ServerSettings {
    pub(crate) fn new(page: Page, server: &Server, served: &Served) -> ServerSettings {
        let overview = (page == Page::Overview).then(|| Overview::new(server, served));
        let roles = (page == Page::Roles).then(Roles::default);
        ServerSettings {
            page,
            overview,
            about: (page == Page::About).then(ServerAbout::default),
            roles,
            emoji: (page == Page::Emoji).then(EmojiSettings::default),
            invites: Loaded::Loading,
            webhooks: (page == Page::Webhooks).then(Webhooks::default),
            members: Loaded::Loading,
            finding: Finding::default(),
            bans: BanFinding::default(),
            overrides: OverridePanel::Shown,
            invite_dates: InviteDates::default(),
            notices: Vec::new(),
        }
    }

    /// The roles page's own state; the roles themselves are the place's.
    pub(crate) fn roles(&self) -> Option<&Roles> {
        self.roles.as_ref()
    }

    /// Which bans the bans page shows.
    pub fn bans(&self) -> &BanFinding {
        &self.bans
    }

    /// Whether the open tab's own list stands in the sidebar's place.
    pub fn overrides(&self) -> OverridePanel {
        self.overrides
    }

    /// The dates the invite dialog offers.
    pub fn invite_dates(&self) -> &InviteDates {
        &self.invite_dates
    }

    /// The emoji page: what is being uploaded or named, and the last refusal; none unless Emoji is open.
    pub fn emoji(&self) -> Option<&EmojiSettings> {
        self.emoji.as_ref()
    }

    /// Which members the members page shows, what its search holds, and the menu open on a row.
    pub fn finding(&self) -> &Finding {
        &self.finding
    }

    /// The server's name, colour and picture as set here; none unless Overview is open.
    pub fn overview(&self) -> Option<&Overview> {
        self.overview.as_ref()
    }

    /// The webhooks and the dialog the page is in; none unless Webhooks is open.
    pub fn webhooks(&self) -> Option<&Webhooks> {
        self.webhooks.as_ref()
    }

    /// The server's debug report, as About holds it; none unless About is open.
    pub fn about(&self) -> Option<&ServerAbout> {
        self.about.as_ref()
    }

    /// What the page says, as it shows it.
    pub fn notices(&self) -> Vec<Notice> {
        notice::shown(&self.notices)
    }

    /// The page open.
    pub fn page(&self) -> Page {
        self.page
    }

    /// The invites that still work, for the Invites page.
    pub fn invites(&self) -> &Loaded<Vec<ListedInvite>> {
        &self.invites
    }

    /// The members, for the Members page.
    pub fn members(&self) -> &Loaded<Vec<ListedMember>> {
        &self.members
    }
}

/// What one page of the settings, or the channel's window, holds while it is open, reached the same way for every page.
pub(crate) trait Part {
    /// The part in `page`, while it holds it.
    fn of(page: &mut OpenPage) -> Option<&mut Self>;
}

/// The settings' part `get` reads, while the settings are the page open.
fn in_settings<T>(page: &mut OpenPage, get: impl FnOnce(&mut ServerSettings) -> Option<&mut T>) -> Option<&mut T> {
    match page {
        OpenPage::Settings(open) => get(open),
        OpenPage::Account(_) | OpenPage::Channel(_) => None,
    }
}

impl Part for ServerSettings {
    fn of(page: &mut OpenPage) -> Option<&mut Self> {
        match page {
            OpenPage::Settings(open) => Some(open),
            OpenPage::Account(_) | OpenPage::Channel(_) => None,
        }
    }
}

impl Part for Overview {
    fn of(page: &mut OpenPage) -> Option<&mut Self> {
        in_settings(page, |settings| settings.overview.as_mut())
    }
}

impl Part for ServerAbout {
    fn of(page: &mut OpenPage) -> Option<&mut Self> {
        in_settings(page, |settings| settings.about.as_mut())
    }
}

impl Part for Roles {
    fn of(page: &mut OpenPage) -> Option<&mut Self> {
        in_settings(page, |settings| settings.roles.as_mut())
    }
}

impl Part for EmojiSettings {
    fn of(page: &mut OpenPage) -> Option<&mut Self> {
        in_settings(page, |settings| settings.emoji.as_mut())
    }
}

impl Part for Webhooks {
    fn of(page: &mut OpenPage) -> Option<&mut Self> {
        match page {
            OpenPage::Settings(open) => open.webhooks.as_mut(),
            OpenPage::Channel(open) => open.webhooks_mut(),
            OpenPage::Account(_) => None,
        }
    }
}

impl Part for Loaded<Vec<ListedInvite>> {
    fn of(page: &mut OpenPage) -> Option<&mut Self> {
        match page {
            OpenPage::Settings(open) => Some(&mut open.invites),
            OpenPage::Channel(open) => Some(open.invites_mut()),
            OpenPage::Account(_) => None,
        }
    }
}

impl Part for Loaded<Vec<ListedMember>> {
    fn of(page: &mut OpenPage) -> Option<&mut Self> {
        in_settings(page, |settings| Some(&mut settings.members))
    }
}

impl Part for crate::account::Account {
    fn of(page: &mut OpenPage) -> Option<&mut Self> {
        match page {
            OpenPage::Account(open) => Some(open),
            OpenPage::Settings(_) | OpenPage::Channel(_) => None,
        }
    }
}

impl Part for crate::channel_window::ChannelWindow {
    fn of(page: &mut OpenPage) -> Option<&mut Self> {
        match page {
            OpenPage::Channel(open) => Some(open),
            OpenPage::Settings(_) | OpenPage::Account(_) => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_page_is_offered_to_whoever_holds_its_word_in_the_order_the_nav_shows() {
        let offered = |grants: &[Grant]| Page::offered(grants.iter().copied().collect());
        assert_eq!(offered(&[]), []);
        assert_eq!(offered(&[Grant::InviteMember]), [Page::Invites]);
        assert_eq!(offered(&[Grant::ManageServer]), [Page::Overview, Page::About]);
        assert_eq!(offered(&[Grant::ManageWebhooks]), [Page::Webhooks]);
        assert_eq!(offered(&[Grant::ManageMembers]), [Page::Members, Page::Bans]);
        assert_eq!(offered(&[Grant::ManageRoles]), [Page::Roles]);
        assert_eq!(offered(&[Grant::ManageEmoji]), [Page::Emoji]);
        let every: Grants = Grant::ALL.into_iter().collect();
        let all = [
            Page::Overview,
            Page::Roles,
            Page::About,
            Page::Emoji,
            Page::Webhooks,
            Page::Members,
            Page::Invites,
            Page::Bans,
        ];
        assert_eq!(Page::offered(every), all);
    }

    #[test]
    fn every_page_is_in_the_table_once() {
        for page in [
            Page::Overview,
            Page::Roles,
            Page::About,
            Page::Emoji,
            Page::Webhooks,
            Page::Members,
            Page::Invites,
            Page::Bans,
        ] {
            assert_eq!(PAGES.iter().filter(|entry| entry.page == page).count(), 1);
            assert_eq!(page.entry().page, page);
        }
    }
}
