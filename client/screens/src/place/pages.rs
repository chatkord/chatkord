//! The pages: the server's settings, a channel's settings window and the person's own account.

use super::*;
use crate::channel_window::{self, ChannelPage, ChannelWindow};
use crate::draft::Editing;
use crate::settings::OverridePanel;

/// The page open over a server's channels, one at a time, in place of the side pane and the content.
#[derive(Debug)]
pub(crate) enum OpenPage {
    /// The server's settings.
    Settings(Box<ServerSettings>),
    /// The person's own account.
    Account(Box<Account>),
    /// A channel's or category's settings window.
    Channel(Box<ChannelWindow>),
}

/// `T` of the open page, while it is the page open: one way to every page's part, borrowing only the page.
pub(super) fn opened<T: crate::settings::Part>(page: &mut Option<OpenPage>) -> Option<&mut T> {
    T::of(page.as_mut()?)
}

/// The webhooks part of the open page: the server's settings' or a channel's window's.
fn webhooks_of(page: &mut Option<OpenPage>) -> Option<&mut Webhooks> {
    match page.as_mut()? {
        OpenPage::Settings(open) => open.webhooks.as_mut(),
        OpenPage::Channel(open) => open.webhooks_mut(),
        OpenPage::Account(_) => None,
    }
}

/// The invites part of the open page: the server's settings' or a channel's window's.
fn invites_of(page: &mut Option<OpenPage>) -> Option<&mut Loaded<Vec<ListedInvite>>> {
    match page.as_mut()? {
        OpenPage::Settings(open) => Some(&mut open.invites),
        OpenPage::Channel(open) => Some(open.invites_mut()),
        OpenPage::Account(_) => None,
    }
}

impl OpenPage {
    /// The server's settings, while they are the page.
    pub(super) fn settings(&self) -> Option<&ServerSettings> {
        match self {
            OpenPage::Settings(open) => Some(open),
            OpenPage::Account(_) | OpenPage::Channel(_) => None,
        }
    }

    /// The account page, while it is the page.
    fn account(&self) -> Option<&Account> {
        match self {
            OpenPage::Account(open) => Some(open),
            OpenPage::Settings(_) | OpenPage::Channel(_) => None,
        }
    }

    /// The same, to change.
    pub(super) fn account_mut(&mut self) -> Option<&mut Account> {
        match self {
            OpenPage::Account(open) => Some(open),
            OpenPage::Settings(_) | OpenPage::Channel(_) => None,
        }
    }

    /// A channel's window, while it is the page.
    fn channel(&self) -> Option<&ChannelWindow> {
        match self {
            OpenPage::Channel(open) => Some(open),
            OpenPage::Settings(_) | OpenPage::Account(_) => None,
        }
    }

    /// The form the open tab is, if it is one saved through the unsaved-changes bar.
    fn editing(&self) -> Option<&dyn Editing> {
        match self {
            OpenPage::Settings(open) => match open.page {
                Page::Overview => open.overview.as_ref().map(|form| form as &dyn Editing),
                Page::Roles => open.roles.as_ref().map(|form| form as &dyn Editing),
                Page::About | Page::Emoji | Page::Webhooks | Page::Members | Page::Invites | Page::Bans => None,
            },
            OpenPage::Account(open) => (open.page() == AccountPage::Profile).then_some(&**open as &dyn Editing),
            OpenPage::Channel(open) => open.editing(),
        }
    }

    /// The same, to change.
    fn editing_mut(&mut self) -> Option<&mut dyn Editing> {
        match self {
            OpenPage::Settings(open) => match open.page {
                Page::Overview => open.overview.as_mut().map(|form| form as &mut dyn Editing),
                Page::Roles => open.roles.as_mut().map(|form| form as &mut dyn Editing),
                Page::About | Page::Emoji | Page::Webhooks | Page::Members | Page::Invites | Page::Bans => None,
            },
            OpenPage::Account(open) => (open.page() == AccountPage::Profile).then_some(&mut **open as &mut dyn Editing),
            OpenPage::Channel(open) => open.editing_mut(),
        }
    }
}

/// A form saved through the unsaved-changes bar: which one an answer to its edit op is for.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Form {
    /// This account's profile.
    Profile,
    /// The server's overview.
    Server,
    /// The roles, and their order.
    Roles,
    /// A channel's or category's overview.
    Channel(ListKey),
    /// A channel's access overrides.
    Access(ChannelId),
}

/// The pages: the server's settings, a channel's window and the account.
#[derive(Clone, Debug)]
pub enum PageMessage {
    /// What the open settings page says of this subject, put away.
    DismissPageNotice(Subject),
    /// The open page's list, which the server did not give, asked for again.
    AskAgain,
    /// A page of the server's settings opened.
    Settings(Page),
    /// The server's settings closed.
    CloseSettings,
    /// The server's answer to an edit saved through the unsaved-changes bar.
    Saved {
        /// The form that asked.
        form: Form,
        /// The server's answer.
        answer: Result<(), LinkError>,
    },
    /// The tab's own list put away: the sidebar is back.
    BackToSettings,
    /// The tab's own list stands in the sidebar's place again.
    ShowOverrides,
    /// Something done on Server settings › Overview.
    Overview(overview::Message),
    /// Something done on Server settings › About.
    About(server_about::Message),
    /// Something done on a Webhooks tab: the server's or a channel's.
    Webhooks(crate::webhooks::Message),
    /// How the server is hosted and which switches are off, or why there is no answer.
    ServerHostingListed(Result<proto::chatkord_v1::ServerHosting, LinkError>),
    /// The server's answer to setting how it is hosted.
    ServerHostingSet(Result<(), LinkError>),
    /// The server's answer to posting or removing the operator's notice.
    NoticeSet(Result<(), LinkError>),
    /// The webhooks, or why there is no list.
    WebhooksListed(Result<Vec<proto::chatkord_v1::Webhook>, LinkError>),
    /// The server's answer to making a webhook or giving one a new secret: it and its secret, shown once.
    WebhookMade(Result<(proto::chatkord_v1::Webhook, Secret), LinkError>),
    /// The server's answer to deleting a webhook.
    WebhookDeleted(Result<(), LinkError>),
    /// The server's answer to its debug report: its text as sent, already read as a report.
    ServerReported(Result<terms::ArrivedReport, terms::ReportError>),
    /// The picture row's picker or upload answered (Overview's, the account page's, or the set-up dialog's): the row
    /// of the page open that is busy takes it.
    Picture(picture_row::Message),
    /// Something done on the account's avatar row.
    Avatar(picture_row::Message),
    /// The server's answer to setting this account's own picture.
    ProfilePictureSet(Result<(), LinkError>),
    /// Something done with the account page's colour picker.
    ProfileColour(crate::colour::Message),
    /// The server's answer to setting this account's colour.
    ProfileColourSet(Result<(), LinkError>),
    /// Something done in the profile form.
    Profile(account::ProfileMessage),
    /// This account's pronouns, about me and banner, or why there is no answer.
    ProfileRead(Result<proto::chatkord_v1::Profile, LinkError>),
    /// One of the account's pages opened (the user panel's cog, the profile card, the list).
    OpenAccount(AccountPage),
    /// The account page closed.
    CloseAccount,
    /// Something done in the password dialog.
    Account(account::Message),
    /// The server's answer to a change of password.
    PasswordChanged(Result<(), LinkError>),
    /// The invites that still work, or why there is no list.
    Invites(Result<Vec<InviteSummary>, LinkError>),
    /// Which date the invites tab shows.
    InviteDates(crate::invite::InviteDates),
    /// The server's answer to making an invite; the window's to read.
    Invited(Result<Invited, LinkError>),
    /// The server's answer to deleting one; the window's to read.
    InviteDeleted(Result<(), LinkError>),
    /// Something done on the members page apart from acting on a member: its lists, its search, a row's menu.
    Members(members::Message),
    /// Something done on the bans page.
    Bans(members::BanMessage),
    /// Every member, page after page, or why there is no list.
    MembersListed(Result<Vec<MemberEntry>, LinkError>),
    /// The server's answer to giving the member named `name` a role or taking it; the window's to read.
    RoleSet {
        /// The name others see the member by, for what the window says of the answer.
        name: String,
        /// The server's answer.
        answer: Result<(), LinkError>,
    },
    /// The server's answer to a kick; the window's to read.
    Kicked(Result<(), LinkError>),
    /// The server's answer to a ban or an unban; the window's to read.
    BanSet(Result<(), LinkError>),
    /// Something done on the roles page.
    Roles(roles::Message),
    /// The server's answer to making a role: every role it now holds; the window's to read.
    RoleCreated(Result<Vec<RoleEntry>, LinkError>),
    /// The server's answer to deleting a role; the window's to read.
    RoleDeleted(Result<(), LinkError>),
    /// The server's answer to a reset: the temporary password to hand over; the window's to read.
    PasswordReset(Result<Secret, LinkError>),
    /// The server's answer to handing ownership on; the window's to read.
    Transferred(Result<(), LinkError>),
    /// The server's answer to making a channel: every channel it now holds; the window's to read.
    ChannelCreated(Result<ChannelsSummary, LinkError>),
    /// The server's answer to renaming a channel; the window's to read.
    ChannelRenamed(Result<(), LinkError>),
    /// The server's answer to deleting a channel; the window's to read.
    ChannelDeleted(Result<(), LinkError>),
    /// A channel's or category's settings window opened, on its Overview.
    OpenChannelSettings(ListKey),
    /// A tab of the open channel's window opened.
    ChannelPage(ChannelPage),
    /// The channel's window closed.
    CloseChannelSettings,
    /// Something done on the channel window's Overview.
    ChannelOverview(channel_window::overview::Message),
    /// Something done on the channel window's Permissions.
    Access(channel_window::access::Message),
    /// The server's answer to making a category: every channel and category it now holds; the window's to read.
    CategoryCreated(Result<ChannelsSummary, LinkError>),
    /// The server's answer to renaming a category; the window's to read.
    CategoryRenamed(Result<(), LinkError>),
    /// The server's answer to deleting a category; the window's to read.
    CategoryDeleted(Result<(), LinkError>),
    /// Something done on the emoji page, or the answer to it; a card's bin is the window's, which asks first.
    Emoji(crate::emoji_settings::Message),
}

/// What `key` names in `listed`: none when nothing listed is it, else its kind (none for a category).
fn named(listed: &ChannelList, key: &ListKey) -> Option<Option<proto::rules::Kind>> {
    match key {
        ListKey::Category(id) => listed.categories.iter().any(|category| category.id == *id).then_some(None),
        ListKey::Channel(id) => match listed.find(id)? {
            ListEntry::Text(_) => Some(Some(proto::rules::Kind::Text)),
            ListEntry::Voice(_) => Some(Some(proto::rules::Kind::Voice)),
            ListEntry::Link(_) => Some(Some(proto::rules::Kind::Link)),
            ListEntry::Category(_) => None,
        },
    }
}

/// A channel's window whose channel or category is no longer listed closes: it has nothing to say of one that is gone.
pub(super) fn close_gone(signed: &mut SignedIn, listed: &ChannelList) {
    let gone = match signed.page.as_mut() {
        Some(OpenPage::Channel(open)) => !open.follow(listed),
        Some(OpenPage::Settings(_) | OpenPage::Account(_)) | None => false,
    };
    if gone {
        signed.page = None;
    }
}

/// The success a saved form says.
fn updated(form: &Form) -> Sentence {
    Sentence::Phrase(match form {
        Form::Profile => Phrase::ProfileUpdated,
        Form::Server => Phrase::ServerUpdated,
        Form::Roles => Phrase::RolesUpdated,
        Form::Channel(_) => Phrase::ChannelUpdated,
        Form::Access(_) => Phrase::ChannelAccessUpdated,
    })
}

impl Place {
    /// The pages of the server's settings this account may open here.
    pub fn pages(&self) -> Vec<Page> {
        Page::offered(self.grants())
    }

    /// The tabs of the open channel's window this account may open.
    pub fn channel_pages(&self) -> Vec<ChannelPage> {
        let Some(window) = self.channel_window() else { return Vec::new() };
        let Some(Lobby::Ready(listed)) = self.lobby() else { return Vec::new() };
        match named(listed, window.key()) {
            Some(_) => channel_window::offered(window.key(), window.kind(), self.grants()),
            None => Vec::new(),
        }
    }

    /// A channel's or category's settings window, while it is the page open.
    pub fn channel_window(&self) -> Option<&ChannelWindow> {
        match &self.status {
            Status::Signed(signed) => signed.page.as_ref().and_then(OpenPage::channel),
            Status::Door(_) | Status::Reconnecting(_) => None,
        }
    }

    /// The open tab's form saved through the unsaved-changes bar, when it is one.
    pub(crate) fn editing(&self) -> Option<&dyn Editing> {
        match &self.status {
            Status::Signed(signed) => signed.page.as_ref()?.editing(),
            Status::Door(_) | Status::Reconnecting(_) => None,
        }
    }

    /// The same, to change.
    pub(crate) fn editing_mut(&mut self) -> Option<&mut dyn Editing> {
        match &mut self.status {
            Status::Signed(signed) => signed.page.as_mut()?.editing_mut(),
            Status::Door(_) | Status::Reconnecting(_) => None,
        }
    }

    /// Save pressed on the unsaved-changes bar: the one edit the open form makes, if it has anything to send.
    pub(crate) fn save_unsaved(&mut self) -> Vec<Ask> {
        self.editing_mut().and_then(Editing::save).into_iter().collect()
    }

    /// Reset pressed on the unsaved-changes bar: the open form goes back to what the server last said.
    pub(crate) fn reset_unsaved(&mut self) {
        if let Some(form) = self.editing_mut() {
            form.reset();
        }
    }

    /// Whether this account may make, rename and delete the channels, as listed.
    pub fn manages_channels(&self) -> bool {
        self.grants().holds(Grant::ManageChannel) && matches!(self.lobby(), Some(Lobby::Ready(_)))
    }

    /// Whether this account may invite people to the server's channels: the grant, over a listed server.
    pub fn invites(&self) -> bool {
        self.grants().holds(Grant::InviteMember) && matches!(self.lobby(), Some(Lobby::Ready(_)))
    }

    /// Says `notice` on the open settings page, if one is open.
    pub(crate) fn raise_on_page(&mut self, notice: Notice) {
        if let Status::Signed(signed) = &mut self.status
            && let Some(settings) = opened::<ServerSettings>(&mut signed.page)
        {
            notice::raise(&mut settings.notices, notice);
        }
    }

    /// Whether the settings are open on `page`.
    pub(crate) fn showing(&self, page: Page) -> bool {
        self.settings().is_some_and(|open| open.page == page)
    }

    /// Whether a tab that lists the server's invites is open: the server's Invites or a channel's.
    pub(crate) fn showing_invites(&self) -> bool {
        self.showing(Page::Invites) || self.channel_window().is_some_and(|open| open.page() == ChannelPage::Invites)
    }

    /// The next whole second, while a listed invite on the open tab still counts down to its end at `wall` (seconds
    /// since the epoch).
    pub(crate) fn invites_due(&self, now: Instant, wall: Option<i64>) -> Option<Instant> {
        let wall = wall?;
        let counting = |invites: Vec<&ListedInvite>| invites.into_iter().any(|invite| invite.counting(wall));
        let counts = match (self.settings(), self.channel_window()) {
            (Some(open), _) if open.page() == Page::Invites => match open.invites() {
                Loaded::Ready(listed) => counting(listed.iter().collect()),
                Loaded::Loading | Loaded::Failed(_) => false,
            },
            (_, Some(open)) if open.page() == ChannelPage::Invites => match open.invites() {
                Loaded::Ready(listed) => counting(listed),
                Loaded::Loading | Loaded::Failed(_) => false,
            },
            _ => false,
        };
        counts.then(|| now + Duration::from_secs(1))
    }

    /// The server's settings, while they are open.
    pub fn settings(&self) -> Option<&ServerSettings> {
        match &self.status {
            Status::Signed(signed) => signed.page.as_ref().and_then(OpenPage::settings),
            Status::Door(_) | Status::Reconnecting(_) => None,
        }
    }

    /// The URL a made or regenerated webhook shows, while it is shown: what Copy puts on the clipboard.
    pub(crate) fn webhook_url(&self) -> Option<&Secret> {
        let page = match &self.status {
            Status::Signed(signed) => signed.page.as_ref()?,
            Status::Door(_) | Status::Reconnecting(_) => return None,
        };
        match page {
            OpenPage::Settings(open) => open.webhooks()?.url(),
            OpenPage::Channel(open) => open.webhooks()?.url(),
            OpenPage::Account(_) => None,
        }
    }

    /// The channels a webhook may be made in: those listed, which this account sees, of a kind that holds webhooks;
    /// none until they are listed.
    pub fn webhook_channels(&self) -> Option<Vec<crate::webhooks::Postable<'_>>> {
        let Lobby::Ready(listed) = self.lobby()? else { return None };
        let holds = |kind: proto::rules::Kind| kind.holds(proto::rules::Holds::Webhooks);
        let postable = |id, name| crate::webhooks::Postable { id, name };
        let text = listed.text.iter().filter(|_| holds(proto::rules::Kind::Text));
        let voice = listed.voice.iter().filter(|_| holds(proto::rules::Kind::Voice));
        let text = text.map(|channel| postable(&channel.id, channel.name.as_str()));
        Some(text.chain(voice.map(|channel| postable(&channel.id, channel.name.as_str()))).collect())
    }

    /// What turns "May mention everyone" over in the form `making`; none where this account may not let a webhook
    /// mention everyone, so the switch cannot be turned.
    pub fn webhook_everyone_turn(&self, making: &crate::webhooks::Making) -> Option<crate::webhooks::Message> {
        self.may_mention_everyone().then(|| crate::webhooks::Message::MentionEveryone(!making.mention_everyone()))
    }

    fn may_mention_everyone(&self) -> bool {
        self.grants().holds(Grant::MentionEveryone)
    }

    /// The Webhooks page, over the text channels listed and what this account may let a webhook do.
    fn on_webhooks(&mut self, message: crate::webhooks::Message) -> Vec<Ask> {
        let Some(listed) = self.webhook_channels() else { return Vec::new() };
        let channels: Vec<ChannelId> = listed.iter().map(|channel| channel.id.clone()).collect();
        let context =
            crate::webhooks::Context { channels: &channels, may_mention_everyone: self.may_mention_everyone() };
        let Status::Signed(signed) = &mut self.status else { return Vec::new() };
        let open = webhooks_of(&mut signed.page);
        open.and_then(|open| open.update(message, &context)).map(webhook_ask).into_iter().collect()
    }

    /// The webhook's URL went onto the clipboard, or could not.
    pub(crate) fn webhook_copied(&mut self, done: bool) {
        let Status::Signed(signed) = &mut self.status else { return };
        if let Some(open) = webhooks_of(&mut signed.page) {
            open.copied(done);
        }
    }

    /// The server's debug report as About holds it, while About is open.
    pub fn server_report(&self) -> Option<&crate::ServerReport> {
        self.settings().and_then(ServerSettings::about).map(crate::ServerAbout::report)
    }

    /// The name others see of this account, as the server last said, else its username.
    pub fn shown(&self) -> Option<&str> {
        self.standing.as_ref().and_then(|standing| standing.shown.as_deref()).or(self.identity.as_deref())
    }

    /// The account page's picture while its colour is being picked: the pick, or the id's swatch where it stands on none.
    pub fn profile_preview(&self) -> Option<design::PersonColour> {
        let picker = self.account()?.colour()?;
        Some(colour_of(self.me()?, (!picker.is_fallback()).then(|| picker.picked())))
    }

    /// The colour others see this account in: the one it picked, else its id's swatch; none until it signs in.
    pub fn own_colour(&self) -> Option<design::PersonColour> {
        self.standing.as_ref().map(|standing| colour_of(&standing.user_id, standing.colour))
    }

    /// The person's own account page, while it is open.
    pub fn account(&self) -> Option<&Account> {
        match &self.status {
            Status::Signed(signed) => signed.page.as_ref().and_then(OpenPage::account),
            Status::Door(_) | Status::Reconnecting(_) => None,
        }
    }

    /// What this account's profile page asks for when it shows the profile: the pronouns, about me and banner, which
    /// the people list leaves out.
    fn profile_read(&self) -> Option<Ask> {
        self.me().map(ops::get_profile)
    }

    /// The pages: only a signed-in server opens them.
    pub(super) fn on_page(&mut self, message: PageMessage, told: &mut Option<Told>, at: Moment) -> Vec<Ask> {
        let grants = self.grants();
        let asker = self.role_asker();
        let message = match message {
            PageMessage::Access(message) => return self.on_access(message),
            PageMessage::Webhooks(message) => return self.on_webhooks(message),
            PageMessage::Emoji(message) => return self.on_emoji_page(message),
            PageMessage::OpenAccount(page) => {
                let profile = (page == AccountPage::Profile).then(|| self.profile_read()).flatten();
                let Status::Signed(signed) = &mut self.status else { return Vec::new() };
                if let Some(open) = signed.page.as_mut().and_then(OpenPage::account_mut) {
                    open.show(page);
                    return profile.into_iter().collect();
                }
                let mut todo = close_page(signed);
                let opened = match self.standing.as_ref() {
                    Some(standing) => {
                        let colour = Picker::new(standing.colour, unpicked(&standing.user_id));
                        let held = self.directory.person(&standing.user_id).and_then(|person| person.picture);
                        Account::new(&standing.username, standing.shown.as_deref(), Some(colour)).holding(held)
                    }
                    None => Account::unknown(),
                };
                signed.page = Some(OpenPage::Account(Box::new(opened.on(page))));
                todo.extend(profile);
                return todo;
            }
            message => message,
        };
        let Status::Signed(signed) = &mut self.status else { return Vec::new() };
        match message {
            PageMessage::DismissPageNotice(subject) => {
                if let Some(settings) = opened::<ServerSettings>(&mut signed.page) {
                    notice::put_away(&mut settings.notices, subject);
                }
                Vec::new()
            }
            PageMessage::Settings(page) if Page::offered(grants).contains(&page) => {
                // The tab chosen again shows its own list again, and reads nothing.
                if let Some(open) = opened::<ServerSettings>(&mut signed.page)
                    && open.page == page
                    && page == Page::Roles
                {
                    open.overrides = OverridePanel::Shown;
                    return Vec::new();
                }
                let mut todo = close_page(signed);
                let mut open = ServerSettings::new(page, &self.server, &self.served);
                if let Some(roles) = open.roles.as_mut() {
                    roles.follow(&self.roles, &asker);
                }
                if let Some(overview) = open.overview.as_mut() {
                    overview.follow_banner(self.banner);
                }
                if let Some(about) = open.about.as_mut() {
                    about.notice.follow(self.notice.as_ref());
                }
                signed.page = Some(OpenPage::Settings(Box::new(open)));
                todo.extend(match page {
                    // The server's name, colour, picture and banner came with its greeting.
                    Page::Overview => None,
                    // Its hosting facts are asked for.
                    Page::About => Some(ops::get_server_hosting()),
                    Page::Webhooks => Some(ops::list_webhooks()),
                    // The emoji are the place's list, which the server's events keep current.
                    Page::Emoji => None,
                    // The roles are the place's own, read again for the page.
                    Page::Roles => Some(ops::list_roles()),
                    Page::Invites => Some(ops::list_invites()),
                    Page::Members | Page::Bans => Some(Ask::ListMembers),
                });
                todo
            }
            PageMessage::CloseSettings => match signed.page {
                Some(OpenPage::Settings(_)) => close_page(signed),
                Some(OpenPage::Account(_) | OpenPage::Channel(_)) | None => Vec::new(),
            },
            PageMessage::Saved { form, answer } => {
                let taken = answer.is_ok();
                let mut todo = Vec::new();
                match &form {
                    Form::Profile => {
                        if let Some(open) = signed.page.as_mut().and_then(OpenPage::account_mut) {
                            open.saved(taken);
                        }
                    }
                    Form::Server => {
                        if let Some(open) = opened::<Overview>(&mut signed.page) {
                            open.saved(taken);
                            if taken {
                                open.follow(&self.server);
                                open.follow_banner(self.banner);
                            }
                        }
                    }
                    Form::Roles => {
                        if let Some(open) = opened::<Roles>(&mut signed.page) {
                            todo.extend(open.saved(taken));
                        }
                    }
                    Form::Channel(key) => {
                        if let Some(open) = opened::<ChannelWindow>(&mut signed.page).filter(|open| open.key() == key) {
                            open.overview_mut().answered(taken);
                        }
                    }
                    Form::Access(channel) => {
                        let shown = opened::<ChannelWindow>(&mut signed.page).is_some_and(|open| {
                            let mine = open.access_mut().filter(|access| access.channel() == channel);
                            mine.map(|access| access.answered(&answer)).is_some()
                        });
                        // The overrides listed are the server's: read again, where they were read.
                        if taken && signed.overwrites.contains_key(channel) {
                            todo.push(ops::list_overwrites(channel.clone()));
                        }
                        // A change made by the create dialog says nothing more than the dialog did.
                        if !shown {
                            return todo;
                        }
                    }
                }
                *told = Some(Told::Toast(match &answer {
                    Ok(()) => Telling::of(design::Status::Success, updated(&form)),
                    Err(refused) => Telling::of(design::Status::Danger, failure::said(refused)),
                }));
                todo
            }
            PageMessage::BackToSettings => {
                put_overrides(signed, OverridePanel::Dismissed);
                Vec::new()
            }
            PageMessage::ShowOverrides => {
                put_overrides(signed, OverridePanel::Shown);
                Vec::new()
            }
            PageMessage::OpenChannelSettings(key) => {
                let Lobby::Ready(listed) = &signed.lobby else { return Vec::new() };
                let Some(kind) = named(listed, &key) else { return Vec::new() };
                if channel_window::offered(&key, kind, grants).is_empty() {
                    return Vec::new();
                }
                let Some(open) = ChannelWindow::new(key, listed) else { return Vec::new() };
                let todo = close_page(signed);
                signed.page = Some(OpenPage::Channel(Box::new(open)));
                todo
            }
            PageMessage::ChannelPage(page) => {
                let Some(OpenPage::Channel(open)) = signed.page.as_mut() else { return Vec::new() };
                let Lobby::Ready(listed) = &signed.lobby else { return Vec::new() };
                let Some(kind) = named(listed, open.key()) else { return Vec::new() };
                let offered = channel_window::offered(open.key(), kind, grants);
                if page == ChannelPage::Permissions
                    && let ListKey::Channel(channel) = open.key()
                {
                    signed.overwrites.entry(channel.clone()).or_default();
                }
                open.show(page, &offered)
            }
            PageMessage::CloseChannelSettings => match signed.page {
                Some(OpenPage::Channel(_)) => close_page(signed),
                Some(OpenPage::Settings(_) | OpenPage::Account(_)) | None => Vec::new(),
            },
            PageMessage::ChannelOverview(message) => {
                if let Some(open) = opened::<ChannelWindow>(&mut signed.page) {
                    open.overview_mut().update(message);
                }
                Vec::new()
            }
            PageMessage::Picture(message) => {
                if let Some(open) = signed.page.as_mut().and_then(OpenPage::account_mut) {
                    return open.update_picture(message).into_iter().collect();
                }
                let asked = opened::<Overview>(&mut signed.page)
                    .and_then(|open| open.update(overview::Message::Picture(message)));
                asked.map(Into::into).into_iter().collect()
            }
            PageMessage::Avatar(message) => {
                let asked = signed.page.as_mut().and_then(OpenPage::account_mut);
                asked.and_then(|open| open.update_avatar(message)).into_iter().collect()
            }
            PageMessage::Profile(message) => {
                let asked = signed.page.as_mut().and_then(OpenPage::account_mut);
                asked.and_then(|open| open.update_profile(message)).into_iter().collect()
            }
            PageMessage::ProfileRead(answer) => {
                if let Some(open) = signed.page.as_mut().and_then(OpenPage::account_mut) {
                    open.profile_read(answer);
                }
                Vec::new()
            }
            PageMessage::ProfilePictureSet(Err(failed)) => {
                let me = self.standing.as_ref().map(|standing| &standing.user_id);
                let held = me.and_then(|me| self.directory.person(me)).and_then(|person| person.picture);
                if let Some(open) = signed.page.as_mut().and_then(OpenPage::account_mut) {
                    open.picture_not_set(held, failed);
                }
                Vec::new()
            }
            PageMessage::ProfilePictureSet(Ok(())) => Vec::new(),
            PageMessage::Overview(message) => {
                let asked = opened::<Overview>(&mut signed.page).and_then(|open| open.update(message));
                asked.map(Into::into).into_iter().collect()
            }
            PageMessage::WebhooksListed(answer) => {
                if let Some(open) = webhooks_of(&mut signed.page) {
                    open.listed(answer);
                }
                Vec::new()
            }
            PageMessage::WebhookMade(answer) => {
                let host = self.server.host().to_owned();
                let open = webhooks_of(&mut signed.page);
                open.and_then(|open| open.made(answer, &host)).map(webhook_ask).into_iter().collect()
            }
            PageMessage::WebhookDeleted(answer) => {
                let open = webhooks_of(&mut signed.page);
                open.and_then(|open| open.deleted(answer)).map(webhook_ask).into_iter().collect()
            }
            PageMessage::ServerHostingListed(answer) => {
                if let Some(open) = opened::<ServerAbout>(&mut signed.page) {
                    open.hosting_listed(&answer);
                }
                Vec::new()
            }
            PageMessage::ServerHostingSet(answer) => {
                if let Some(open) = opened::<ServerAbout>(&mut signed.page) {
                    open.hosting.answered(&answer);
                }
                Vec::new()
            }
            PageMessage::NoticeSet(answer) => {
                if let Some(open) = opened::<ServerAbout>(&mut signed.page) {
                    open.notice.answered(&answer);
                }
                *told = Some(Told::Toast(match &answer {
                    Ok(()) => Telling::of(design::Status::Success, Sentence::Phrase(Phrase::NoticeSaved)),
                    Err(refused) => Telling::of(design::Status::Danger, failure::said(refused)),
                }));
                Vec::new()
            }
            PageMessage::About(message) => {
                let asked = opened::<ServerAbout>(&mut signed.page).and_then(|open| open.update(message));
                asked.map(about_ask).into_iter().collect()
            }
            PageMessage::ServerReported(answer) => {
                if let Some(open) = opened::<ServerAbout>(&mut signed.page) {
                    open.report.replied(answer, at.wall);
                }
                Vec::new()
            }
            PageMessage::ProfileColour(message) => {
                let asked =
                    signed.page.as_mut().and_then(OpenPage::account_mut).and_then(|open| open.update_colour(message));
                asked.map(ops::edit_profile_colour).into_iter().collect()
            }
            PageMessage::ProfileColourSet(answer) => {
                if let Some(open) = signed.page.as_mut().and_then(OpenPage::account_mut) {
                    open.colour_answered(&answer);
                }
                *told = colour_refused(&answer);
                Vec::new()
            }
            PageMessage::CloseAccount => match signed.page {
                Some(OpenPage::Account(_)) => close_page(signed),
                Some(OpenPage::Settings(_) | OpenPage::Channel(_)) | None => Vec::new(),
            },
            PageMessage::Account(message) => {
                let asked = signed.page.as_mut().and_then(OpenPage::account_mut).and_then(|open| open.update(message));
                asked.map(|(current, new)| ops::change_password(&current, &new)).into_iter().collect()
            }
            PageMessage::PasswordChanged(answer) => {
                if signed.page.as_mut().and_then(OpenPage::account_mut).is_some_and(|open| open.answered(&answer)) {
                    *told = Some(Told::PasswordChanged);
                }
                Vec::new()
            }
            PageMessage::AskAgain => match signed.page.as_mut() {
                Some(OpenPage::Settings(open)) => match open.page {
                    Page::Invites if open.invites.failed() => {
                        open.invites = Loaded::Loading;
                        vec![ops::list_invites()]
                    }
                    Page::Members | Page::Bans if open.members.failed() => {
                        open.members = Loaded::Loading;
                        vec![Ask::ListMembers]
                    }
                    _ => Vec::new(),
                },
                Some(OpenPage::Channel(open)) if open.page() == ChannelPage::Invites => {
                    let invites = open.invites_mut();
                    if invites.failed() {
                        *invites = Loaded::Loading;
                        vec![ops::list_invites()]
                    } else {
                        Vec::new()
                    }
                }
                Some(OpenPage::Channel(_) | OpenPage::Account(_)) | None => Vec::new(),
            },
            PageMessage::Invites(listed) => {
                if let Some(open) = invites_of(&mut signed.page) {
                    *open = match listed {
                        Ok(invites) => Loaded::Ready(invites.into_iter().filter_map(ListedInvite::read).collect()),
                        Err(failed) => Loaded::Failed(failed),
                    };
                }
                Vec::new()
            }
            PageMessage::InviteDates(dates) => {
                match signed.page.as_mut() {
                    Some(OpenPage::Settings(open)) => open.invite_dates = dates,
                    Some(OpenPage::Channel(open)) => open.invite_dates = dates,
                    Some(OpenPage::Account(_)) | None => {}
                }
                Vec::new()
            }
            PageMessage::Members(message) => {
                if let Some(open) = opened::<ServerSettings>(&mut signed.page) {
                    open.finding.update(message);
                }
                Vec::new()
            }
            PageMessage::Bans(message) => {
                if let Some(open) = opened::<ServerSettings>(&mut signed.page) {
                    open.bans.update(message);
                }
                Vec::new()
            }
            PageMessage::Roles(message) => {
                let asked = opened::<Roles>(&mut signed.page).map(|open| open.update(message, &self.roles, &asker));
                asked.into_iter().flatten().collect()
            }
            PageMessage::MembersListed(listed) => {
                let me = self.standing.as_ref().map(|standing| &standing.user_id);
                if let Some(open) = opened::<ServerSettings>(&mut signed.page) {
                    open.members = match listed {
                        Ok(entries) => Loaded::Ready(members::listed(entries, me)),
                        Err(failed) => Loaded::Failed(failed),
                    };
                }
                Vec::new()
            }
            // A page the account may not open stays shut.
            PageMessage::Settings(_) => Vec::new(),
            // The answers the window reads before handing them on.
            PageMessage::Invited(_)
            | PageMessage::InviteDeleted(_)
            | PageMessage::RoleSet { .. }
            | PageMessage::Kicked(_)
            | PageMessage::BanSet(_)
            | PageMessage::RoleCreated(_)
            | PageMessage::RoleDeleted(_)
            | PageMessage::PasswordReset(_)
            | PageMessage::Transferred(_)
            | PageMessage::ChannelCreated(_)
            | PageMessage::ChannelRenamed(_)
            | PageMessage::ChannelDeleted(_)
            | PageMessage::CategoryCreated(_)
            | PageMessage::CategoryRenamed(_)
            | PageMessage::CategoryDeleted(_) => Vec::new(),
            // Read before the place was borrowed.
            PageMessage::Access(_) | PageMessage::Webhooks(_) | PageMessage::Emoji(_) | PageMessage::OpenAccount(_) => {
                Vec::new()
            }
        }
    }

    /// The channel window's Permissions tab, over who asks.
    fn on_access(&mut self, message: channel_window::access::Message) -> Vec<Ask> {
        let held = self.grants();
        let me = self.standing.as_ref().map(|standing| standing.user_id.clone());
        let mine: Vec<RoleId> =
            me.as_ref().and_then(|me| self.directory.person(me)).map(|me| me.roles.clone()).unwrap_or_default();
        let asker =
            crate::channel_settings::Asker { me: me.as_ref(), roles: &mine, place: self.role_place(), base: held };
        let context = crate::channel_settings::Context { roles: &self.roles, directory: &self.directory, asker };
        let Status::Signed(signed) = &mut self.status else { return Vec::new() };
        if let Some(access) = opened::<ChannelWindow>(&mut signed.page).and_then(ChannelWindow::access_mut) {
            access.update(message, &context, held);
        }
        Vec::new()
    }

    /// Who asks, as the permissions tab and the create dialog read it.
    pub(crate) fn asker(&self) -> (Option<&MemberId>, &[RoleId]) {
        let me = self.me();
        let roles = me.and_then(|me| self.directory.person(me)).map_or(&[][..], |me| me.roles.as_slice());
        (me, roles)
    }

    /// What who asks reads for the permissions tab and the create dialog.
    pub(crate) fn context(&self) -> crate::channel_settings::Context<'_> {
        let (me, mine) = self.asker();
        let asker = crate::channel_settings::Asker { me, roles: mine, place: self.role_place(), base: self.grants() };
        crate::channel_settings::Context { roles: &self.roles, directory: &self.directory, asker }
    }

    /// An access of the create dialog `making`, as drawn here: none where it offers none.
    pub fn making_access(
        &self,
        making: &crate::channels::Making,
        access: Access,
    ) -> Option<crate::channel_settings::AccessView> {
        making.access_view(access, &self.context())
    }

    /// What the start of the text channel `id` says under its welcome while it is private; none for one everyone
    /// sees, whose start says only what it is.
    pub fn private_line(&self, id: &ChannelId) -> Option<Sentence> {
        let Status::Signed(signed) = &self.status else { return None };
        let Lobby::Ready(listed) = &signed.lobby else { return None };
        let channel = listed.text.iter().find(|channel| channel.id == *id)?;
        (listed.sight(id) == Sight::Private).then(|| Sentence::PrivateChannelStart(channel.name.clone()))
    }

    /// Whether this account may list a channel's overwrites: it manages the channels and the roles.
    pub(super) fn lists_overwrites(&self) -> bool {
        let held = self.grants();
        held.holds(Grant::ManageChannel) && held.holds(Grant::ManageRoles)
    }

    /// Who asks of the roles page: where their highest role stands, their words, and the roles they hold.
    pub(super) fn role_asker(&self) -> roles::Asker {
        let held = self.me().and_then(|me| self.directory.person(me)).map_or_else(Vec::new, |me| me.roles.clone());
        let default = self.roles.default_role().map(|role| role.id.clone());
        roles::Asker {
            place: self.role_place(),
            grants: self.grants(),
            held: held.into_iter().filter(|role| Some(role) != default.as_ref()).collect(),
        }
    }

    /// The channel window's add menu, while its Permissions tab is adding.
    pub fn channel_add_menu(&self) -> Option<crate::channel_settings::AddMenu> {
        let access = self.channel_window()?.access()?;
        access.add_menu(&self.context())
    }

    /// The channel window's Permissions tab's list of overrides, as drawn; empty while another tab shows.
    pub fn access_rows(&self) -> Vec<crate::channel_window::access::OverrideRow> {
        self.channel_window()
            .and_then(ChannelWindow::access)
            .map_or_else(Vec::new, |access| access.rows(&self.context()))
    }

    /// The channel window's Permissions tab's editor of the chosen override, as drawn.
    pub fn access_editor(&self, words: &words::Words) -> Option<crate::channel_window::access::AccessEditor> {
        self.channel_window()?.access()?.editor(&self.context(), self.grants(), words)
    }

    /// The place's roles in their order, as last read: one list every page and popover reads.
    pub fn role_list(&self) -> &RoleList {
        &self.roles
    }

    /// The roles `user_id` holds that this place knows, highest first, the default one left out: their card's, which
    /// says they hold none where that leaves none.
    pub fn roles_of(&self, user_id: &MemberId) -> Vec<&crate::roles::ListedRole> {
        self.directory.person(user_id).map_or_else(Vec::new, |person| self.roles.held(&person.roles))
    }

    /// The roles a member holds changed: their row on the members page follows at once.
    pub(super) fn held_roles(&mut self, user_id: &MemberId, roles: &[RoleId]) {
        let Status::Signed(signed) = &mut self.status else { return };
        if let Some(Loaded::Ready(members)) = opened::<Loaded<Vec<ListedMember>>>(&mut signed.page) {
            for member in members.iter_mut().filter(|member| &member.user_id == user_id) {
                member.held_now(roles);
            }
        }
    }
}

impl Place {
    /// The roles page, while it is open, over the place's roles.
    pub fn roles(&self) -> Option<crate::roles::RolesView<'_>> {
        let page = self.settings().and_then(ServerSettings::roles)?;
        Some(crate::roles::RolesView::new(page, &self.roles))
    }

    /// The roles a made role was answered with: listed, the new one chosen on the roles page.
    pub(crate) fn roles_created(&mut self, listed: Vec<RoleEntry>) -> Vec<Ask> {
        let asker = self.role_asker();
        let Status::Signed(signed) = &mut self.status else {
            self.roles.read(Ok(listed));
            return Vec::new();
        };
        match opened::<Roles>(&mut signed.page) {
            Some(open) => {
                open.created(&mut self.roles, listed, &asker);
                Vec::new()
            }
            None => {
                self.roles.read(Ok(listed));
                Vec::new()
            }
        }
    }

    /// A role deleted leaves the list at once.
    pub(crate) fn role_deleted(&mut self, role: &RoleId) {
        self.roles.deleted(role);
        let Status::Signed(signed) = &mut self.status else { return };
        if let Some(open) = opened::<Roles>(&mut signed.page) {
            open.deleted(&self.roles, role);
        }
    }

    /// The roles as the server listed them: the place's list, which the roles page follows.
    pub(super) fn roles_read(&mut self, listed: Result<Vec<RoleEntry>, LinkError>) {
        self.roles.read(listed);
        let asker = self.role_asker();
        let Status::Signed(signed) = &mut self.status else { return };
        if let Some(open) = opened::<Roles>(&mut signed.page) {
            open.follow(&self.roles, &asker);
        }
    }

    /// A role given or taken from a member's menu, shown at once until the list is read again.
    pub(crate) fn hold(&mut self, user_id: &MemberId, role: &RoleId, held: bool) {
        let Status::Signed(signed) = &mut self.status else { return };
        if let Some(Loaded::Ready(members)) = opened::<Loaded<Vec<ListedMember>>>(&mut signed.page) {
            for member in members.iter_mut().filter(|member| &member.user_id == user_id) {
                member.hold(role, held);
            }
        }
    }

    /// A member's menu closed, as a dialog opens from it.
    pub(crate) fn close_member_menu(&mut self) {
        if let Status::Signed(signed) = &mut self.status
            && let Some(open) = opened::<ServerSettings>(&mut signed.page)
        {
            open.finding.close_menu();
        }
    }

    /// Every page open over this server's channels or call closed, asking what each asks as it closes.
    pub(crate) fn close_pages(&mut self) -> Vec<Ask> {
        let Status::Signed(signed) = &mut self.status else { return Vec::new() };
        close_page(signed)
    }
}

/// The page open over the channels closed. The account's colour picker, still open, and About's hosting fields typed
/// and not yet sent save what they hold as they are left; every other form is saved through the unsaved-changes bar,
/// which refuses a person's own leave first.
pub(crate) fn close_page(signed: &mut SignedIn) -> Vec<Ask> {
    match signed.page.take() {
        Some(OpenPage::Account(mut open)) => open.left_colour().map(ops::edit_profile_colour).into_iter().collect(),
        Some(OpenPage::Settings(mut open)) => {
            open.about.as_mut().and_then(ServerAbout::left).map(about_ask).into_iter().collect()
        }
        Some(OpenPage::Channel(_)) | None => Vec::new(),
    }
}

/// What a refused colour says: it was not saved, and the picker is back on the one that was.
fn colour_refused(answer: &Result<(), LinkError>) -> Option<Told> {
    answer.is_err().then(|| Told::Toast(Telling::of(design::Status::Danger, Sentence::Phrase(Phrase::ColourRefused))))
}

/// The open tab's own list put away or brought back, in the settings or the channel's window.
fn put_overrides(signed: &mut SignedIn, panel: OverridePanel) {
    match signed.page.as_mut() {
        Some(OpenPage::Settings(open)) => open.overrides = panel,
        Some(OpenPage::Channel(open)) => match panel {
            OverridePanel::Shown => open.show_overrides(),
            OverridePanel::Dismissed => open.back_to_settings(),
        },
        Some(OpenPage::Account(_)) | None => {}
    }
}

/// What About asks, as the host carries it out.
fn about_ask(ask: server_about::Ask) -> Ask {
    match ask {
        server_about::Ask::ServerReport => Ask::GetServerReport,
        server_about::Ask::SaveReport(download) => Ask::SaveReport(download),
        server_about::Ask::Hosting(crate::hosting::Ask::Get) => ops::get_server_hosting(),
        server_about::Ask::Hosting(crate::hosting::Ask::Set(hosting)) => ops::set_server_hosting(hosting),
        server_about::Ask::SetNotice(notice) => ops::set_notice(notice),
    }
}

/// What Webhooks asks, as the host carries it out.
fn webhook_ask(ask: crate::webhooks::Ask) -> Ask {
    match ask {
        crate::webhooks::Ask::List => ops::list_webhooks(),
        crate::webhooks::Ask::Create { channel, name, mention_everyone } => {
            ops::create_webhook(&channel, name, mention_everyone)
        }
        crate::webhooks::Ask::Regenerate(id) => ops::regenerate_webhook(&id),
        crate::webhooks::Ask::Delete(id) => ops::delete_webhook(&id),
    }
}

#[cfg(test)]
mod tests {
    use crate::harness::{Clock, every_switch_on, holding, tell};
    use crate::place::{self, Form, PageMessage};
    use crate::server_about::Message as About;
    use crate::settings::Page;
    use crate::webhooks::{Message as Said, Stage};
    use proto::rules::Grant;
    use std::time::Instant;

    #[test]
    fn the_webhook_form_offers_the_channels_listed_and_the_everyone_switch_to_whoever_may_turn_it() {
        let clock = Clock(Instant::now());
        for (held, turns) in
            [(&[Grant::ManageWebhooks][..], false), (&[Grant::ManageWebhooks, Grant::MentionEveryone], true)]
        {
            let (mut window, owls) = holding(&clock, held.iter().copied().collect());
            every_switch_on(&mut window, &clock, owls);
            tell(&mut window, &clock, owls, place::Message::Page(PageMessage::Settings(Page::Webhooks)));
            tell(&mut window, &clock, owls, place::Message::Page(PageMessage::Webhooks(Said::Make)));
            let place = &window.places()[0];
            let names: Vec<&str> =
                place.webhook_channels().unwrap_or_default().iter().map(|channel| channel.name).collect();
            assert_eq!(names, ["general", "Lounge"], "a voice channel holds webhooks since protocol 1.4");
            let Some(Stage::Making(making)) =
                place.settings().and_then(|open| open.webhooks()).map(|open| open.stage())
            else {
                panic!("the form is open")
            };
            let turn = place.webhook_everyone_turn(making);
            assert_eq!(turn.is_some(), turns, "{held:?}");
            assert!(turn.is_none_or(|said| matches!(said, Said::MentionEveryone(true))), "turned on from off");
        }
    }

    #[test]
    fn a_hosting_field_typed_on_about_and_not_sent_is_saved_as_the_settings_close() {
        use crate::harness::{sends, wire};
        use crate::hosting::{Field, Message as Hosting};
        use proto::rules::HostingField;
        let clock = Clock(Instant::now());
        let (mut window, owls) = holding(&clock, [Grant::ManageServer].into_iter().collect());
        tell(&mut window, &clock, owls, place::Message::Page(PageMessage::Settings(Page::About)));
        let facts = proto::rules::Hosting::DEFAULT.to_wire();
        let read = wire::ServerHosting { hosting: Some(facts.clone()), switched_off: Vec::new() };
        tell(&mut window, &clock, owls, place::Message::Page(PageMessage::ServerHostingListed(Ok(read))));
        let typed = Hosting::Typed(Field::Number(HostingField::AttachmentMax), "99".into());
        let asked = tell(&mut window, &clock, owls, place::Message::Page(PageMessage::About(About::Hosting(typed))));
        assert!(asked.is_empty(), "typing sends nothing: {asked:?}");
        let asked = tell(&mut window, &clock, owls, place::Message::Page(PageMessage::CloseSettings));
        let set = wire::SetServerHosting { hosting: Some(wire::Hosting { attachment_max_mib: 99, ..facts }) };
        assert!(matches!(&asked[..], [crate::Ask::At(_, one)] if sends(one, set.clone())), "{asked:?}");
    }

    #[test]
    fn a_saved_form_tells_what_the_server_answered() {
        let clock = Clock(Instant::now());
        let (mut window, owls) = holding(&clock, proto::rules::Grants::default());
        let saved = |answer| place::Message::Page(PageMessage::Saved { form: Form::Server, answer });
        tell(&mut window, &clock, owls, saved(Ok(())));
        let toast = window.toast().expect("a toast");
        assert_eq!(toast.kind(), design::Status::Success);
        assert_eq!(toast.said(), &words::Sentence::Phrase(words::Phrase::ServerUpdated));
        tell(&mut window, &clock, owls, saved(Err(terms::LinkError::Malformed)));
        assert_eq!(
            window.toast().expect("a toast").kind(),
            design::Status::Danger,
            "a refusal keeps the edit and says so"
        );
    }
}
