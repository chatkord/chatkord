//! Server settings > Roles: the server's roles in their order, the one chosen, and its name, colour and words, each
//! changed only where the asker's place and words allow, as the server rules it. Every edit, and the order, is one
//! draft saved through the window's bar as one `EditRoles`; a role is made at once and one deleted from its row.

use crate::Asked;
use crate::colour::{self, Picker};
use crate::draft::{Draft, Editing, Merge};
use crate::loaded::Loaded;
use crate::order::Moved;
use crate::place;
use crate::place::ops;
use crate::window::{Confirming, DialogMessage, Next};
use proto::chatkord_v1::{self as wire, ErrorCode, RoleEntry};
use proto::rules::{Colour, Grant, Grants, MAX_NAME_CHARS, Place, TextRefused, text_shape};
use terms::{ErrorKind, LinkError, RoleId};
use words::{Phrase, Text, Words};

/// What a role is in the order.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RoleKind {
    /// The owner role, first: it holds every word and only moves with the server's ownership.
    Owner,
    /// A role made on the server, given and taken.
    Made,
    /// The default role, last: everyone holds it.
    Default,
}

/// A role as the page lists it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ListedRole {
    /// Its id at the server.
    pub id: RoleId,
    /// What it is shown as; two roles may share a name.
    pub name: String,
    /// The colour it is shown in; none for none.
    pub colour: Option<Colour>,
    /// Where it stands in the order.
    pub place: Place,
    /// The words it gives its holders.
    pub grants: Grants,
    /// The owner role, the default one, or one made.
    pub kind: RoleKind,
}

impl ListedRole {
    /// The role `entry` lists; none when it names no id, a server not keeping the protocol.
    pub(crate) fn read(entry: &RoleEntry) -> Option<ListedRole> {
        let kind = match (entry.is_owner, entry.is_default) {
            (true, _) => RoleKind::Owner,
            (false, true) => RoleKind::Default,
            (false, false) => RoleKind::Made,
        };
        Some(ListedRole {
            id: RoleId::parse(&entry.role_id)?,
            name: entry.name.clone(),
            colour: place::wire_colour(entry.colour.as_deref()),
            place: Place::at(entry.position),
            grants: Grants::from_words(&entry.grants),
            kind,
        })
    }

    /// Whether someone at `asker` may change it: never the owner role, and only a role below their place.
    pub fn changeable(&self, asker: Place) -> bool {
        self.kind != RoleKind::Owner && asker.outranks(self.place)
    }

    /// Whether someone at `asker` may move it: a role they may change, never the default one.
    pub fn movable(&self, asker: Place) -> bool {
        self.kind == RoleKind::Made && self.changeable(asker)
    }
}

/// The grant words as a role's page groups them, under each group's heading, in the order shown.
pub const WORD_GROUPS: [(Phrase, &[Grant]); 4] = [
    (
        Phrase::ServerWide,
        &[
            Grant::ManageServer,
            Grant::ManageRoles,
            Grant::ManageChannel,
            Grant::ManageMembers,
            Grant::InviteMember,
            Grant::ManageEmoji,
            Grant::ManageWebhooks,
        ],
    ),
    (Phrase::ChannelAccess, &[Grant::ChannelRead]),
    (
        Phrase::MessagesAndMedia,
        &[
            Grant::SendMessage,
            Grant::ManageMessages,
            Grant::PinMessages,
            Grant::AttachFiles,
            Grant::MentionEveryone,
            Grant::AddReactions,
        ],
    ),
    (
        Phrase::AudioAndVideo,
        &[Grant::StartVoice, Grant::Speak, Grant::ShareScreen, Grant::ShareCamera, Grant::ModerateVoice],
    ),
];

/// A grant word's name on a role's page, and the line under it that says what it lets its holders do.
pub const fn grant_words(grant: Grant) -> (Phrase, Text) {
    match grant {
        Grant::ChannelRead => (Phrase::GrantChannelRead, Text::GrantChannelReadLine),
        Grant::SendMessage => (Phrase::GrantSendMessage, Text::GrantSendMessageLine),
        Grant::AddReactions => (Phrase::GrantAddReactions, Text::GrantAddReactionsLine),
        Grant::AttachFiles => (Phrase::GrantAttachFiles, Text::GrantAttachFilesLine),
        Grant::ManageMessages => (Phrase::GrantManageMessages, Text::GrantManageMessagesLine),
        Grant::PinMessages => (Phrase::GrantPinMessages, Text::GrantPinMessagesLine),
        Grant::MentionEveryone => (Phrase::GrantMentionEveryone, Text::GrantMentionEveryoneLine),
        Grant::Speak => (Phrase::GrantSpeak, Text::GrantSpeakLine),
        Grant::StartVoice => (Phrase::GrantStartVoice, Text::GrantStartVoiceLine),
        Grant::ShareScreen => (Phrase::GrantShareScreen, Text::GrantShareScreenLine),
        Grant::ShareCamera => (Phrase::GrantShareCamera, Text::GrantShareCameraLine),
        Grant::ModerateVoice => (Phrase::GrantModerateVoice, Text::GrantModerateVoiceLine),
        Grant::InviteMember => (Phrase::GrantInviteMember, Text::GrantInviteMemberLine),
        Grant::ManageChannel => (Phrase::GrantManageChannel, Text::GrantManageChannelLine),
        Grant::ManageMembers => (Phrase::GrantManageMembers, Text::GrantManageMembersLine),
        Grant::ManageRoles => (Phrase::GrantManageRoles, Text::GrantManageRolesLine),
        Grant::ManageEmoji => (Phrase::GrantManageEmoji, Text::GrantManageEmojiLine),
        Grant::ManageWebhooks => (Phrase::GrantManageWebhooks, Text::GrantManageWebhooksLine),
        Grant::ManageServer => (Phrase::GrantManageServer, Text::GrantManageServerLine),
    }
}

/// The line under a grant word in a channel's settings; none for a word a channel does not take.
pub(crate) const fn channel_word_line(grant: Grant) -> Option<Text> {
    Some(match grant {
        Grant::ChannelRead => Text::GrantChannelReadChannelLine,
        Grant::SendMessage => Text::GrantSendMessageChannelLine,
        Grant::ManageMessages => Text::GrantManageMessagesChannelLine,
        Grant::PinMessages => Text::GrantPinMessagesChannelLine,
        Grant::AttachFiles => Text::GrantAttachFilesChannelLine,
        Grant::MentionEveryone => Text::GrantMentionEveryoneChannelLine,
        Grant::AddReactions => Text::GrantAddReactionsChannelLine,
        Grant::StartVoice => Text::GrantStartVoiceChannelLine,
        Grant::Speak => Text::GrantSpeakChannelLine,
        Grant::ShareScreen => Text::GrantShareScreenChannelLine,
        Grant::ShareCamera => Text::GrantShareCameraChannelLine,
        Grant::ModerateVoice
        | Grant::InviteMember
        | Grant::ManageChannel
        | Grant::ManageMembers
        | Grant::ManageRoles
        | Grant::ManageEmoji
        | Grant::ManageWebhooks
        | Grant::ManageServer => return None,
    })
}

/// The colour a role's picker starts from while it has none.
fn uncoloured() -> Colour {
    let edge = design::Palette::new(design::Scheme::Dark).color(design::Role::NoColour).rgb;
    Colour::new(edge.r, edge.g, edge.b)
}

/// Which of the page shows where the list and the chosen role do not fit side by side.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum Step {
    /// The list.
    #[default]
    List,
    /// The chosen role, opened from the list.
    Role,
}

/// Who is editing: where they stand, what they hold and which roles they hold, which decide what a role lets them
/// change.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Asker {
    /// Where their highest role stands.
    pub place: Place,
    /// Every word their roles give them.
    pub grants: Grants,
    /// The roles they hold beside the default one.
    pub held: Vec<RoleId>,
}

impl Default for Asker {
    fn default() -> Self {
        Asker { place: Place::BOTTOM, grants: Grants::NONE, held: Vec::new() }
    }
}

/// One role as it is edited: what the page changes, and what only the server says.
#[derive(Clone, Debug, PartialEq)]
pub struct RoleValues {
    /// Its id at the server.
    pub id: RoleId,
    /// What it is shown as.
    pub name: String,
    /// The colour it is shown in; none for none.
    pub colour: Option<Colour>,
    /// The words it gives its holders.
    pub grants: Grants,
    kind: RoleKind,
    place: Place,
}

impl RoleValues {
    fn of(role: &ListedRole) -> RoleValues {
        RoleValues {
            id: role.id.clone(),
            name: role.name.clone(),
            colour: role.colour,
            grants: role.grants,
            kind: role.kind,
            place: role.place,
        }
    }

    /// Whether someone at `asker` may change it: never the owner role, and only a role below their place.
    fn changeable(&self, asker: Place) -> bool {
        self.kind != RoleKind::Owner && asker.outranks(self.place)
    }

    /// Whether someone at `asker` may move it: a role made that they may change.
    fn movable(&self, asker: Place) -> bool {
        self.kind == RoleKind::Made && self.changeable(asker)
    }
}

/// Every role as edited, in the order shown: what the Roles form saves in one `EditRoles`.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct RoleSet {
    /// The roles, owner's first and the default one last.
    pub roles: Vec<RoleValues>,
}

impl RoleSet {
    /// Every role `list` holds.
    pub(crate) fn of(list: &RoleList) -> RoleSet {
        RoleSet { roles: list.roles().iter().map(RoleValues::of).collect() }
    }

    fn get(&self, id: &RoleId) -> Option<&RoleValues> {
        self.roles.iter().find(|role| &role.id == id)
    }

    /// The ids of the roles the asker may move, in order: the order `EditRoles` sets.
    fn order(&self, asker: Place) -> Vec<&RoleId> {
        self.roles.iter().filter(|role| role.movable(asker)).map(|role| &role.id).collect()
    }
}

impl Merge for RoleSet {
    fn merge(was: &RoleSet, edited: &RoleSet, now: &RoleSet) -> RoleSet {
        let merged = |role: &RoleValues| {
            let (Some(was), Some(edited)) = (was.get(&role.id), edited.get(&role.id)) else { return role.clone() };
            RoleValues {
                id: role.id.clone(),
                name: if edited.name == was.name { role.name.clone() } else { edited.name.clone() },
                colour: if edited.colour == was.colour { role.colour } else { edited.colour },
                grants: if edited.grants == was.grants { role.grants } else { edited.grants },
                kind: role.kind,
                place: role.place,
            }
        };
        let ids = |set: &RoleSet| set.roles.iter().map(|role| role.id.clone()).collect::<Vec<_>>();
        let mut order = if ids(edited) == ids(was) {
            ids(now)
        } else {
            ids(edited).into_iter().filter(|id| now.get(id).is_some()).collect()
        };
        for (at, role) in now.roles.iter().enumerate() {
            if !order.contains(&role.id) {
                order.insert(at.min(order.len()), role.id.clone());
            }
        }
        RoleSet { roles: order.iter().filter_map(|id| now.get(id)).map(merged).collect() }
    }
}

/// What a person does on the page.
#[derive(Clone, Debug)]
pub enum Message {
    /// A role in the list chosen; a narrow page opens it. What was edited for the one chosen before stays.
    Choose(RoleId),
    /// Back to the list from a role opened alone.
    Back,
    /// The chosen role's name, as typed.
    Name(String),
    /// The colour field's text, as typed.
    ColourTyped(String),
    /// Something done in the colour's picker.
    ColourPicker(colour::Message),
    /// A word's switch, to give the chosen role the word or take it.
    Word(Grant, bool),
    /// "Clear permissions": every word of the chosen role the asker may take.
    Clear,
    /// The permission search's text.
    Query(String),
    /// A role dragged, or moved by Alt and an arrow key.
    Move(Moved<RoleId>),
    /// A role deleted from its row's menu, at once.
    Delete(RoleId),
}

/// The server's roles in their order, the owner's first and the default one last, as this place last read them: one
/// list the roles page's draft starts from and every other place that names a role reads.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct RoleList {
    listed: Loaded<Vec<ListedRole>>,
}

impl RoleList {
    /// The roles as last read: loading until a first answer, failed only when no list was ever had.
    pub fn listed(&self) -> &Loaded<Vec<ListedRole>> {
        &self.listed
    }

    /// The roles in their order; none until they are read.
    pub fn roles(&self) -> &[ListedRole] {
        match &self.listed {
            Loaded::Ready(roles) => roles,
            Loaded::Loading | Loaded::Failed(_) => &[],
        }
    }

    /// The role with `id`, as listed.
    pub fn role(&self, id: &RoleId) -> Option<&ListedRole> {
        self.roles().iter().find(|role| role.id == *id)
    }

    /// The default role, last in the order.
    pub fn default_role(&self) -> Option<&ListedRole> {
        self.roles().iter().find(|role| role.kind == RoleKind::Default)
    }

    /// The roles someone at `asker` holding `grants` may give, in the order: under `MANAGE_ROLES`, every role made
    /// below the asker that holds no word they lack; none without it. What the server allows a member's roles and an
    /// invite's role alike.
    pub fn givable(&self, asker: Place, grants: Grants) -> impl Iterator<Item = &ListedRole> {
        let manages = grants.holds(Grant::ManageRoles);
        self.roles().iter().filter(move |role| {
            manages && role.kind == RoleKind::Made && asker.outranks(role.place) && grants.holds_all(role.grants)
        })
    }

    /// The name of the role an invite that names `role` gives beside the default one, the default role's for an invite
    /// naming none; Member where the roles are not read yet.
    pub fn granted_name(&self, role: Option<&RoleId>, words: &Words) -> String {
        let granted = match role {
            Some(id) => self.role(id),
            None => self.default_role(),
        };
        granted.map_or_else(|| words.phrase(Phrase::MemberRole).into_owned(), |role| role.name.clone())
    }

    /// The roles of `held` this list knows, the default one left out, highest first.
    pub fn held<'a>(&'a self, held: &[RoleId]) -> Vec<&'a ListedRole> {
        self.roles().iter().filter(|role| role.kind != RoleKind::Default && held.contains(&role.id)).collect()
    }

    /// What a person's row in Members names: [`RoleList::held`], or the default role where it is empty, so nobody
    /// reads as having no role.
    pub fn shown<'a>(&'a self, held: &[RoleId]) -> Vec<&'a ListedRole> {
        let named = self.held(held);
        if named.is_empty() { self.default_role().into_iter().collect() } else { named }
    }

    /// The colour a person holding `held` is named in: the first role in the order that they hold and that has one.
    /// The default role is held by everyone and last, so its colour is where no other role gives one.
    pub fn name_colour(&self, held: &[RoleId]) -> Option<Colour> {
        self.roles()
            .iter()
            .filter(|role| role.kind == RoleKind::Default || held.contains(&role.id))
            .find_map(|role| role.colour)
    }

    /// Whether `held` holds the owner role.
    pub fn owns(&self, held: &[RoleId]) -> bool {
        self.roles().iter().any(|role| role.kind == RoleKind::Owner && held.contains(&role.id))
    }

    /// Where someone holding `held` stands in the order: their highest known role's place, else the bottom.
    pub fn place_of(&self, held: &[RoleId]) -> Place {
        self.held(held).first().map_or(Place::BOTTOM, |role| role.place)
    }

    /// The words someone holding `held` has from their roles, the default one's among them.
    pub fn grants_of(&self, held: &[RoleId]) -> Grants {
        self.roles()
            .iter()
            .filter(|role| role.kind == RoleKind::Default || held.contains(&role.id))
            .fold(Grants::NONE, |grants, role| grants.union(role.grants))
    }

    /// The server's list of roles. A list that could not be read leaves one already had.
    pub(crate) fn read(&mut self, listed: Result<Vec<RoleEntry>, LinkError>) {
        match listed {
            Ok(entries) => {
                self.listed = Loaded::Ready(entries.iter().filter_map(ListedRole::read).collect());
            }
            Err(_) if matches!(self.listed, Loaded::Ready(_)) => {}
            Err(failed) => self.listed = Loaded::Failed(failed),
        }
    }

    /// A role deleted: it leaves the list at once.
    pub(crate) fn deleted(&mut self, role: &RoleId) {
        if let Loaded::Ready(roles) = &mut self.listed {
            roles.retain(|listed| &listed.id != role);
        }
    }
}

/// The page, open: the roles as they are edited, the one chosen and what is typed for it.
#[derive(Clone, Debug, PartialEq)]
pub struct Roles {
    draft: Draft<RoleSet>,
    asker: Asker,
    chosen: Option<RoleId>,
    step: Step,
    query: String,
    picker: Picker,
    colour_typed: String,
    colour_refused: bool,
    name_problem: Option<(RoleId, RoleProblem)>,
}

impl Default for Roles {
    fn default() -> Self {
        Roles {
            draft: Draft::new(RoleSet::default()),
            asker: Asker::default(),
            chosen: None,
            step: Step::List,
            query: String::new(),
            picker: Picker::new(None, uncoloured()),
            colour_typed: String::new(),
            colour_refused: false,
            name_problem: None,
        }
    }
}

/// A row of the roles list.
#[derive(Clone, Debug, PartialEq)]
pub struct RoleRow {
    /// Its id at the server.
    pub id: RoleId,
    /// Its name as edited.
    pub name: String,
    /// Its colour as edited.
    pub colour: Option<Colour>,
    /// Whether the asker may not change it.
    pub locked: bool,
    /// Whether it is the one chosen.
    pub chosen: bool,
    /// Whether the asker may drag it.
    pub movable: bool,
}

/// One permission row of the chosen role's editor.
#[derive(Clone, Debug, PartialEq)]
pub struct WordRowView {
    /// The word.
    pub grant: Grant,
    /// Whether the role holds it, as edited.
    pub on: bool,
    /// Whether its switch works.
    pub enabled: bool,
    /// Why it does not, said under it.
    pub why: Option<Text>,
}

/// A group of permission rows under its heading.
#[derive(Clone, Debug, PartialEq)]
pub struct WordGroupView {
    /// The heading.
    pub heading: Phrase,
    /// The rows the search leaves.
    pub rows: Vec<WordRowView>,
}

/// The chosen role's editor as a view draws it.
#[derive(Clone, Debug)]
pub struct RoleEditorView<'a> {
    /// Which role it is.
    pub role: RoleId,
    /// What it is in the order.
    pub kind: RoleKind,
    /// Its name as edited.
    pub name: &'a str,
    /// What is wrong with the name, after a Save that stopped at it.
    pub name_problem: Option<RoleProblem>,
    /// Its colour as edited.
    pub colour: Option<Colour>,
    /// The colour field's text.
    pub colour_typed: &'a str,
    /// Whether that text reads as no colour.
    pub colour_refused: bool,
    /// The colour popover.
    pub picker: &'a Picker,
    /// Whether the asker may not change the role: its fields and switches are off, and it says why.
    pub locked: bool,
    /// Whether "Delete role" is offered.
    pub deletable: bool,
    /// The permission groups the search leaves.
    pub groups: Vec<WordGroupView>,
    /// Whether a search hides every row.
    pub none_found: bool,
    /// The permission search's text.
    pub query: &'a str,
}

/// The roles in their edited order as a drag or the keys may change it: a role the asker may move goes just above
/// another role below their place or just above the default role, and not where it already is.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct RoleOrder {
    /// Each role, top to bottom.
    roles: Vec<Ordered>,
}

/// A role of the order as the asker may move it.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Ordered {
    id: RoleId,
    /// Whether the asker may move it.
    movable: bool,
    /// Whether the asker may put a role just above it.
    lands: bool,
}

impl RoleOrder {
    fn of(roles: &[RoleValues], asker: Place) -> RoleOrder {
        let roles = roles
            .iter()
            .map(|role| Ordered { id: role.id.clone(), movable: role.movable(asker), lands: role.changeable(asker) })
            .collect();
        RoleOrder { roles }
    }

    /// The places of the role `moved` carries and of the role it goes just above, where the asker may make it.
    fn places(&self, moved: &Moved<RoleId>) -> Option<(usize, usize)> {
        let at = self.roles.iter().position(|role| role.id == moved.key)?;
        let before = self.roles.iter().position(|role| Some(&role.id) == moved.before.as_ref())?;
        let may = self.roles[at].movable && self.roles[before].lands && before != at && before != at + 1;
        may.then_some((at, before))
    }

    /// Whether the asker may make `moved`.
    pub fn may(&self, moved: &Moved<RoleId>) -> bool {
        self.places(moved).is_some()
    }
}

/// The roles page as a view draws it: the page and the place's roles together.
#[derive(Clone, Copy, Debug)]
pub struct RolesView<'a> {
    page: &'a Roles,
    list: &'a RoleList,
}

impl<'a> RolesView<'a> {
    pub(crate) fn new(page: &'a Roles, list: &'a RoleList) -> RolesView<'a> {
        RolesView { page, list }
    }

    /// The roles as the place read them: loading until a first answer.
    pub fn listed(&self) -> &'a Loaded<Vec<ListedRole>> {
        self.list.listed()
    }

    /// The roles in their edited order, the owner's first and the default one last.
    pub fn rows(&self) -> Vec<RoleRow> {
        let page = self.page;
        page.draft
            .edited()
            .roles
            .iter()
            .map(|role| RoleRow {
                id: role.id.clone(),
                name: role.name.clone(),
                colour: role.colour,
                locked: !role.changeable(page.asker.place),
                chosen: page.chosen.as_ref() == Some(&role.id),
                movable: role.movable(page.asker.place),
            })
            .collect()
    }

    /// The role chosen, as edited.
    pub fn chosen(&self) -> Option<&'a RoleValues> {
        self.page.chosen_values()
    }

    /// The chosen role's editor, its permission rows filtered by the search as `words` reads them.
    pub fn editor(&self, words: &Words) -> Option<RoleEditorView<'a>> {
        let page = self.page;
        let role = page.chosen_values()?;
        let locked = !role.changeable(page.asker.place);
        let query = page.query.trim().to_lowercase();
        let groups: Vec<WordGroupView> = WORD_GROUPS
            .iter()
            .filter_map(|(heading, group)| {
                let rows: Vec<WordRowView> = group
                    .iter()
                    .copied()
                    .filter(|grant| {
                        let (label, line) = grant_words(*grant);
                        query.is_empty()
                            || words.phrase(label).to_lowercase().contains(&query)
                            || words.text(line).to_lowercase().contains(&query)
                    })
                    .map(|grant| {
                        let why = page.why(role, grant);
                        WordRowView { grant, on: role.grants.holds(grant), enabled: why.is_none(), why }
                    })
                    .collect();
                (!rows.is_empty()).then_some(WordGroupView { heading: *heading, rows })
            })
            .collect();
        Some(RoleEditorView {
            role: role.id.clone(),
            kind: role.kind,
            name: &role.name,
            name_problem: page.name_problem.as_ref().filter(|(id, _)| *id == role.id).map(|(_, problem)| *problem),
            colour: role.colour,
            colour_typed: &page.colour_typed,
            colour_refused: page.colour_refused,
            picker: &page.picker,
            locked,
            deletable: role.kind == RoleKind::Made && !locked,
            none_found: groups.is_empty() && !query.is_empty(),
            groups,
            query: &page.query,
        })
    }

    /// The default role, last in the order.
    pub fn default_role(&self) -> Option<&'a ListedRole> {
        self.list.default_role()
    }

    /// Whether `moved` is a move the asker may make in the order as edited.
    pub fn may_move(&self, moved: &Moved<RoleId>) -> bool {
        self.order().may(moved)
    }

    /// The order as edited, which a front end keeps to judge a drag or a key by.
    pub fn order(&self) -> RoleOrder {
        RoleOrder::of(&self.page.draft.edited().roles, self.page.asker.place)
    }

    /// The place's roles the page shows, which a front end keeps to judge a drag's gaps by.
    pub fn list(&self) -> &'a RoleList {
        self.list
    }

    /// Where a narrow page is: the list, or the chosen role opened from it.
    pub(crate) fn step(&self) -> Step {
        self.page.step
    }
}

impl Roles {
    fn chosen_values(&self) -> Option<&RoleValues> {
        let chosen = self.chosen.as_ref()?;
        self.draft.edited().get(chosen)
    }

    fn chosen_mut(&mut self) -> Option<&mut RoleValues> {
        let chosen = self.chosen.clone()?;
        self.draft.edit()?.roles.iter_mut().find(|role| role.id == chosen)
    }

    /// Whether the asker would lack `grant` if `role` stopped giving it: it is what they hold it by, and no other
    /// role they hold gives it.
    fn would_remove(&self, role: &RoleValues, grant: Grant) -> bool {
        if self.asker.place.is_owner() {
            return false;
        }
        let holds = |other: &RoleValues| other.kind == RoleKind::Default || self.asker.held.contains(&other.id);
        holds(role)
            && !self
                .draft
                .edited()
                .roles
                .iter()
                .any(|other| other.id != role.id && holds(other) && other.grants.holds(grant))
    }

    /// Why `grant` cannot be switched on `role`, said under it; none when it can.
    fn why(&self, role: &RoleValues, grant: Grant) -> Option<Text> {
        if !role.changeable(self.asker.place) {
            Some(Text::RoleAboveYours)
        } else if !self.asker.grants.holds(grant) {
            Some(Text::GrantNotHeld)
        } else if role.grants.holds(grant) && self.would_remove(role, grant) {
            Some(Text::GrantWouldRemove)
        } else {
            None
        }
    }

    /// The roles as edited once `moved` is made, if the asker may make it, as [`RoleOrder`] rules it.
    fn reordered(&self, moved: &Moved<RoleId>) -> Option<Vec<RoleValues>> {
        let roles = &self.draft.edited().roles;
        let (at, before) = RoleOrder::of(roles, self.asker.place).places(moved)?;
        let mut moved_order = roles.clone();
        let role = moved_order.remove(at);
        moved_order.insert(if before > at { before - 1 } else { before }, role);
        Some(moved_order)
    }

    /// The colour field and picker start from the chosen role's edited colour.
    fn refresh_colour(&mut self) {
        let colour = self.chosen_values().and_then(|role| role.colour);
        self.picker = Picker::new(colour, uncoloured());
        self.colour_typed = colour.map(|colour| colour.to_string()).unwrap_or_default();
        self.colour_refused = false;
    }

    /// The page follows the list as read again, by someone now standing as `asker`: what is edited stays where it was
    /// edited, the rest follows the server, and the role chosen stays while it is listed.
    pub(crate) fn follow(&mut self, list: &RoleList, asker: &Asker) {
        self.asker.clone_from(asker);
        self.draft.follow(RoleSet::of(list));
        let roles = &self.draft.edited().roles;
        let kept = self.chosen.as_ref().is_some_and(|chosen| roles.iter().any(|role| &role.id == chosen));
        let first = roles
            .iter()
            .find(|role| role.changeable(asker.place))
            .or_else(|| roles.iter().find(|role| role.kind == RoleKind::Default))
            .map(|role| role.id.clone());
        let gone = self.name_problem.as_ref().is_some_and(|(id, _)| !roles.iter().any(|role| &role.id == id));
        if !kept {
            self.chosen = first;
            self.refresh_colour();
        } else if !self.picker.is_open() {
            self.refresh_colour();
        }
        if gone {
            self.name_problem = None;
        }
    }

    /// The list the server answered a role made with: the new role is chosen, and what is edited stays.
    pub(crate) fn created(&mut self, list: &mut RoleList, entries: Vec<RoleEntry>, asker: &Asker) {
        let made = entries.iter().filter_map(ListedRole::read).find(|role| list.role(&role.id).is_none());
        list.read(Ok(entries));
        if let Some(made) = made {
            self.chosen = Some(made.id);
            self.step = Step::Role;
        }
        self.follow(list, asker);
        self.refresh_colour();
    }

    /// A role deleted: the default role is chosen in its place.
    pub(crate) fn deleted(&mut self, list: &RoleList, role: &RoleId) {
        self.draft.follow(RoleSet::of(list));
        if self.chosen.as_ref() == Some(role) {
            self.chosen = list.default_role().map(|default| default.id.clone());
            self.step = Step::List;
            self.refresh_colour();
        }
    }

    /// The server's answer to Save: taken, the roles are read again for what it made of the edit.
    pub(crate) fn saved(&mut self, taken: bool) -> Vec<place::Ask> {
        self.draft.answered(taken);
        if taken { vec![ops::list_roles()] } else { Vec::new() }
    }

    /// What `message` does to the page, by `asker`, and what it asks of the server.
    pub(crate) fn update(&mut self, message: Message, list: &RoleList, asker: &Asker) -> Vec<place::Ask> {
        self.asker.clone_from(asker);
        match message {
            Message::Choose(role) => {
                if self.draft.edited().get(&role).is_none() {
                    return Vec::new();
                }
                self.chosen = Some(role);
                self.step = Step::Role;
                self.refresh_colour();
            }
            Message::Back => self.step = Step::List,
            Message::Query(query) => self.query = query,
            Message::Name(typed) => {
                let Some(role) = self.chosen_values().filter(|role| role.changeable(asker.place)) else {
                    return Vec::new();
                };
                let id = role.id.clone();
                if let Some(role) = self.chosen_mut() {
                    role.name = typed;
                    if self.name_problem.as_ref().is_some_and(|(at, _)| *at == id) {
                        self.name_problem = None;
                    }
                }
            }
            Message::ColourTyped(typed) => {
                if !self.chosen_values().is_some_and(|role| role.changeable(asker.place)) {
                    return Vec::new();
                }
                let read = if typed.trim().is_empty() { Some(None) } else { colour::parse_css(&typed).map(Some) };
                if let Some(colour) = read {
                    let Some(role) = self.chosen_mut() else { return Vec::new() };
                    role.colour = colour;
                    self.picker = Picker::new(colour, uncoloured());
                }
                self.colour_refused = read.is_none();
                self.colour_typed = typed;
            }
            Message::ColourPicker(picked) => {
                if !self.chosen_values().is_some_and(|role| role.changeable(asker.place)) || self.draft.saving() {
                    return Vec::new();
                }
                self.picker.update(picked);
                let colour = self.picker.current();
                if let Some(role) = self.chosen_mut() {
                    role.colour = colour;
                }
                self.colour_typed = colour.map(|colour| colour.to_string()).unwrap_or_default();
                self.colour_refused = false;
            }
            Message::Word(grant, on) => {
                let Some(role) = self.chosen_values() else { return Vec::new() };
                if role.grants.holds(grant) == on || self.why(role, grant).is_some() {
                    return Vec::new();
                }
                if let Some(role) = self.chosen_mut() {
                    role.grants = if on { role.grants.with(grant) } else { role.grants.without(Grants::of(grant)) };
                }
            }
            Message::Clear => {
                let Some(role) = self.chosen_values() else { return Vec::new() };
                let kept = Grant::ALL
                    .into_iter()
                    .filter(|grant| role.grants.holds(*grant) && self.why(role, *grant).is_some())
                    .collect::<Grants>();
                if let Some(role) = self.chosen_mut() {
                    role.grants = kept;
                }
            }
            Message::Move(moved) => {
                let Some(order) = self.reordered(&moved) else { return Vec::new() };
                if let Some(set) = self.draft.edit() {
                    set.roles = order;
                }
            }
            Message::Delete(role) => {
                let deletable =
                    list.role(&role).is_some_and(|role| role.kind == RoleKind::Made && role.changeable(asker.place));
                return if deletable { vec![ops::delete_role(&role)] } else { Vec::new() };
            }
        }
        Vec::new()
    }
}

/// The name a role is sent with, trimmed, or why it cannot be sent.
fn shaped(name: &str) -> Result<String, RoleProblem> {
    match text_shape(name, MAX_NAME_CHARS) {
        Ok(name) => Ok(name.to_string()),
        Err(TextRefused::Empty) => Err(RoleProblem::Empty),
        Err(TextRefused::TooLong) => Err(RoleProblem::TooLong),
        Err(TextRefused::ControlCharacter) => Err(RoleProblem::Characters),
    }
}

impl Editing for Roles {
    fn saving(&self) -> bool {
        self.draft.saving()
    }

    fn unsaved(&self) -> bool {
        self.draft.dirty()
    }

    fn reset(&mut self) {
        self.draft.reset();
        self.name_problem = None;
        self.refresh_colour();
    }

    fn save(&mut self) -> Option<place::Ask> {
        if self.draft.saving() || !self.draft.dirty() {
            return None;
        }
        let saved = self.draft.saved();
        let renamed = |role: &&RoleValues| saved.get(&role.id).is_some_and(|before| before.name != role.name);
        let bad = self
            .draft
            .edited()
            .roles
            .iter()
            .filter(renamed)
            .find_map(|role| shaped(&role.name).err().map(|problem| (role.id.clone(), problem)));
        if let Some((id, problem)) = bad {
            let showing = self.chosen.as_ref() == Some(&id);
            self.name_problem = Some((id.clone(), problem));
            if !showing {
                self.chosen = Some(id);
                self.step = Step::Role;
                self.refresh_colour();
            }
            return None;
        }
        let place = self.asker.place;
        let (saved, edited) = self.draft.ask()?;
        let edits: Vec<wire::RoleEdit> = edited
            .roles
            .iter()
            .filter_map(|role| {
                let before = saved.get(&role.id)?;
                let name = (before.name != role.name).then(|| shaped(&role.name).ok()).flatten();
                let colour = (before.colour != role.colour)
                    .then(|| wire::ColourChange { colour: role.colour.map(|colour| colour.to_string()) });
                let grants = (before.grants != role.grants).then(|| wire::GrantSet { words: role.grants.words() });
                (name.is_some() || colour.is_some() || grants.is_some()).then(|| wire::RoleEdit {
                    role_id: role.id.as_str().to_owned(),
                    name,
                    colour,
                    grants,
                    ..Default::default()
                })
            })
            .collect();
        let order = (edited.order(place) != saved.order(place)).then(|| wire::RoleOrder {
            role_ids: edited.order(place).iter().map(|id| id.as_str().to_owned()).collect(),
        });
        if edits.is_empty() && order.is_none() {
            self.draft.answered(true);
            return None;
        }
        Some(ops::edit_roles(wire::EditRoles { edits, order }))
    }
}

/// Why a role was not deleted or saved, or its name cannot be sent.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RoleProblem {
    /// The name is empty: a role needs one.
    Empty,
    /// The name is over its bound in characters.
    TooLong,
    /// The name holds a line break or another control character.
    Characters,
    /// The server holds as many roles as it may.
    Full,
    /// This account may not change that role (any more).
    NotAllowed,
    /// The server refused: too many asks too soon.
    TooManyTries,
    /// The server could not be reached, or did not answer.
    NoAnswer,
}

fn problem(refused: &LinkError) -> RoleProblem {
    match refused.kind() {
        ErrorKind::Refused(ErrorCode::NotAuthorized) => RoleProblem::NotAllowed,
        ErrorKind::Refused(ErrorCode::RateLimited) => RoleProblem::TooManyTries,
        ErrorKind::Refused(_) | ErrorKind::Lasting | ErrorKind::Unreached => RoleProblem::NoAnswer,
    }
}

/// Deleting one role: asked first.
#[derive(Debug)]
pub struct DeletingRole {
    pub(crate) id: RoleId,
    name: String,
    asked: Asked<RoleProblem>,
}

impl DeletingRole {
    pub(crate) fn new(id: RoleId, name: String) -> DeletingRole {
        DeletingRole { id, name, asked: Asked::Idle }
    }

    /// The role's name as the list shows it.
    pub fn name(&self) -> &str {
        &self.name
    }

    /// Whether the server is being asked to delete it.
    pub fn asking(&self) -> bool {
        self.asked.asking()
    }

    /// Why the last delete was refused; none before one was.
    pub fn problem(&self) -> Option<RoleProblem> {
        self.asked.refused()
    }

    /// The server's answer: gone (now, or already), the dialog closing, or why not.
    pub(crate) fn answered(&mut self, answer: &Result<(), LinkError>) -> Next {
        match answer {
            Ok(()) | Err(LinkError::Refused(ErrorCode::NotFound)) => Next::Closes,
            Err(refused) => {
                self.asked.answered(Some(problem(refused)));
                Next::Stays
            }
        }
    }
}

/// Deleting a role is asked once at a time.
impl Confirming for DeletingRole {
    fn holds_outside(&self) -> bool {
        self.asking()
    }

    fn said(&mut self, said: DialogMessage) -> Next {
        match said {
            DialogMessage::Confirm if !self.asking() => {
                self.asked.ask();
                Next::Asks(ops::delete_role(&self.id))
            }
            DialogMessage::Confirm
            | DialogMessage::Password(_)
            | DialogMessage::Reveal
            | DialogMessage::AlsoDelete
            | DialogMessage::Cancel
            | DialogMessage::Outside
            | DialogMessage::Invite(_)
            | DialogMessage::CopyTemporary
            | DialogMessage::Named(_)
            | DialogMessage::SetUp(_)
            | DialogMessage::Making(_)
            | DialogMessage::Profile(_)
            | DialogMessage::Attachment(_)
            | DialogMessage::Colour(_)
            | DialogMessage::Remove => Next::Stays,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::harness::{ADMIN_PLACE, default_role_entry, refused, role_entry, role_id, sends, wire as proto_wire};

    const OWNER: &str = "11";
    const ADMIN: &str = "12";
    const MODS: &str = "13";
    const REGULARS: &str = "14";
    const MEMBER: &str = "15";
    const ADMIN_AT: u32 = ADMIN_PLACE.position();

    /// The canvas's order: Owner, Admin, Moderators, Regulars, and Member last, which everyone holds.
    fn entries() -> Vec<RoleEntry> {
        vec![
            role_entry(OWNER, "Owner", Place::OWNER, &Grant::ALL),
            role_entry(ADMIN, "Admin", Place::at(ADMIN_AT), &Grant::ALL),
            role_entry(MODS, "Moderators", Place::at(ADMIN_AT + 1), &[Grant::ManageMessages, Grant::ManageMembers]),
            role_entry(REGULARS, "Regulars", Place::at(ADMIN_AT + 2), &[Grant::InviteMember]),
            default_role_entry(MEMBER, "Member", Place::at(ADMIN_AT + 3), &[Grant::ChannelRead, Grant::StartVoice]),
        ]
    }

    fn owner() -> Asker {
        Asker { place: Place::OWNER, grants: Grants::every(), held: vec![role_id(OWNER)] }
    }

    fn admin() -> Asker {
        Asker { place: Place::at(ADMIN_AT), grants: Grants::every(), held: vec![role_id(ADMIN)] }
    }

    /// The page open on the roles as read, by `asker`.
    fn listed(asker: &Asker) -> (Roles, RoleList) {
        let mut list = RoleList::default();
        list.read(Ok(entries()));
        let mut roles = Roles::default();
        roles.follow(&list, asker);
        (roles, list)
    }

    fn moved(key: &str, before: Option<&str>) -> Moved<RoleId> {
        Moved { key: role_id(key), before: before.map(role_id) }
    }

    fn names(roles: &Roles, list: &RoleList) -> Vec<String> {
        RolesView::new(roles, list).rows().into_iter().map(|row| row.name).collect()
    }

    fn row(roles: &Roles, list: &RoleList, id: &str) -> RoleRow {
        RolesView::new(roles, list).rows().into_iter().find(|row| row.id == role_id(id)).expect("listed")
    }

    #[test]
    fn a_person_holding_no_other_role_is_shown_with_the_default_one() {
        let (_, list) = listed(&owner());
        let names = |held: &[RoleId]| list.shown(held).iter().map(|role| role.name.clone()).collect::<Vec<_>>();
        assert_eq!(names(&[]), ["Member"], "no role held shows the default one");
        assert_eq!(names(&[role_id(MODS), role_id(ADMIN)]), ["Admin", "Moderators"], "others hide it");
        assert!(list.held(&[]).is_empty(), "the default one is still not a held role");
    }

    #[test]
    fn every_word_is_in_one_group() {
        let grouped: Vec<Grant> = WORD_GROUPS.iter().flat_map(|(_, words)| words.iter().copied()).collect();
        assert_eq!(grouped.len(), Grant::ALL.len());
        assert!(Grant::ALL.iter().all(|grant| grouped.iter().filter(|one| *one == grant).count() == 1));
        assert!(Grant::ALL.iter().all(|grant| channel_word_line(*grant).is_some() == grant.in_channel()));
    }

    #[test]
    fn a_role_edited_then_reset_is_unchanged() {
        let (mut roles, list) = listed(&owner());
        roles.update(Message::Choose(role_id(MODS)), &list, &owner());
        roles.update(Message::Name("Wardens".into()), &list, &owner());
        roles.update(Message::Word(Grant::PinMessages, true), &list, &owner());
        roles.update(Message::Move(moved(MODS, Some(REGULARS))), &list, &owner());
        assert!(roles.unsaved());
        roles.reset();
        assert!(!roles.unsaved());
        assert_eq!(names(&roles, &list), ["Owner", "Admin", "Moderators", "Regulars", "Member"]);
    }

    #[test]
    fn names_colours_words_and_order_are_one_edit_roles() {
        let (mut roles, list) = listed(&owner());
        assert!(roles.save().is_none(), "nothing edited, nothing sent");
        roles.update(Message::Choose(role_id(MODS)), &list, &owner());
        roles.update(Message::Name("  Wardens ".into()), &list, &owner());
        roles.update(Message::ColourTyped("rebeccapurple".into()), &list, &owner());
        roles.update(Message::Word(Grant::PinMessages, true), &list, &owner());
        roles.update(Message::Move(moved(MODS, Some(MEMBER))), &list, &owner());
        let ask = roles.save().expect("asked");
        let colour = Colour::new(0x66, 0x33, 0x99).to_string();
        let edit = proto_wire::EditRoles {
            edits: vec![proto_wire::RoleEdit {
                role_id: MODS.into(),
                name: Some("Wardens".into()),
                colour: Some(proto_wire::ColourChange { colour: Some(colour) }),
                grants: Some(proto_wire::GrantSet {
                    words: [Grant::PinMessages, Grant::ManageMessages, Grant::ManageMembers]
                        .into_iter()
                        .collect::<Grants>()
                        .words(),
                }),
                ..Default::default()
            }],
            order: Some(proto_wire::RoleOrder { role_ids: vec![ADMIN.into(), REGULARS.into(), MODS.into()] }),
        };
        assert!(sends(&ask, edit), "{ask:?}");
        assert!(roles.save().is_none(), "one save at a time");
        let again = roles.saved(false);
        assert!(again.is_empty() && roles.unsaved(), "a refused save keeps the edit");
        assert!(roles.save().is_some());
        let todo = roles.saved(true);
        assert_eq!(todo.len(), 1, "the roles are read again");
        assert!(!roles.unsaved());
        let _ = refused;
    }

    #[test]
    fn a_role_order_is_sent_only_when_it_changed() {
        let (mut roles, list) = listed(&owner());
        roles.update(Message::Choose(role_id(REGULARS)), &list, &owner());
        roles.update(Message::Word(Grant::StartVoice, true), &list, &owner());
        let ask = roles.save().expect("asked");
        assert!(matches!(ask.op(), Some(crate::harness::Body::EditRoles(edit)) if edit.order.is_none()), "{ask:?}");
    }

    #[test]
    fn a_role_moves_only_among_the_roles_below_the_asker_and_never_past_the_default_one() {
        let (roles, list) = listed(&admin());
        let view = RolesView::new(&roles, &list);
        let may = |key, before| view.may_move(&moved(key, before));
        assert!(may(MODS, Some(MEMBER)), "just above the default role");
        assert!(may(REGULARS, Some(MODS)));
        assert!(!may(MODS, Some(MODS)) && !may(MODS, Some(REGULARS)), "where it already is");
        assert!(!may(MODS, Some(ADMIN)), "not into the asker's place or above");
        assert!(!may(MODS, None) && !may(ADMIN, Some(MEMBER)) && !may(MEMBER, Some(MODS)));
        let (roles, list) = listed(&owner());
        assert!(RolesView::new(&roles, &list).may_move(&moved(MODS, Some(ADMIN))), "the owner may put it above Admin");
        assert!(!RolesView::new(&roles, &list).may_move(&moved(OWNER, Some(MODS))), "never the owner role");
    }

    #[test]
    fn a_word_the_asker_lacks_cannot_be_turned_on() {
        let few = Asker {
            place: Place::at(ADMIN_AT),
            grants: [Grant::ManageRoles, Grant::ChannelRead].into_iter().collect(),
            held: vec![role_id(ADMIN)],
        };
        let (mut roles, list) = listed(&few);
        roles.update(Message::Choose(role_id(REGULARS)), &list, &few);
        roles.update(Message::Word(Grant::ManageServer, true), &list, &few);
        assert!(!roles.unsaved(), "not given");
        let words = Words::english();
        let editor = RolesView::new(&roles, &list).editor(&words).expect("editor");
        let server = editor.groups.iter().flat_map(|group| &group.rows).find(|r| r.grant == Grant::ManageServer);
        assert_eq!(server.map(|r| (r.enabled, r.why)), Some((false, Some(Text::GrantNotHeld))));
        roles.update(Message::Word(Grant::ChannelRead, true), &list, &few);
        assert!(roles.unsaved(), "one it holds is given");
    }

    #[test]
    fn a_word_that_would_leave_the_asker_without_it_cannot_be_turned_off() {
        let mut entries = entries();
        entries[1].grants = [Grant::ManageRoles].map(|grant| grant.word().to_string()).to_vec();
        let mut list = RoleList::default();
        list.read(Ok(entries));
        let asker = Asker {
            place: Place::at(ADMIN_AT),
            grants: [
                Grant::ManageRoles,
                Grant::ManageMessages,
                Grant::ManageMembers,
                Grant::ChannelRead,
                Grant::StartVoice,
            ]
            .into_iter()
            .collect(),
            held: vec![role_id(ADMIN), role_id(MODS)],
        };
        let mut roles = Roles::default();
        roles.follow(&list, &asker);
        roles.update(Message::Choose(role_id(MODS)), &list, &asker);
        roles.update(Message::Word(Grant::ManageMessages, false), &list, &asker);
        assert!(!roles.unsaved(), "their only source of it");
        let words = Words::english();
        let editor = RolesView::new(&roles, &list).editor(&words).expect("editor");
        let row = editor.groups.iter().flat_map(|group| &group.rows).find(|r| r.grant == Grant::ManageMessages);
        assert_eq!(row.map(|r| r.why), Some(Some(Text::GrantWouldRemove)));
        roles.update(Message::Choose(role_id(REGULARS)), &list, &asker);
        roles.update(Message::Word(Grant::ManageMessages, true), &list, &asker);
        assert!(roles.unsaved(), "a role they do not hold changes freely");
        let (mut as_owner, list) = listed(&owner());
        as_owner.update(Message::Choose(role_id(ADMIN)), &list, &owner());
        as_owner.update(Message::Word(Grant::ManageRoles, false), &list, &owner());
        assert!(as_owner.unsaved(), "the owner holds every word wherever it is");
    }

    #[test]
    fn a_name_takes_its_highest_coloured_role_then_the_default_roles_colour() {
        let mut coloured = entries();
        coloured[2].colour = Some("#3d7fd6".into());
        coloured[3].colour = Some("#d6a03d".into());
        let mut list = RoleList::default();
        list.read(Ok(coloured));
        let (blue, gold) = (Colour::new(0x3D, 0x7F, 0xD6), Colour::new(0xD6, 0xA0, 0x3D));
        assert_eq!(list.name_colour(&[role_id(REGULARS), role_id(MODS)]), Some(blue), "the higher role wins");
        assert_eq!(list.name_colour(&[role_id(REGULARS)]), Some(gold), "a lower one when no higher is held");
        assert_eq!(list.name_colour(&[role_id(ADMIN)]), None, "a held role with no colour gives none");
        assert_eq!(list.name_colour(&[]), None, "and nothing held falls to the default role, which has none here");
        let mut tinted = entries();
        tinted[4].colour = Some("#808080".into());
        tinted[3].colour = Some("#d6a03d".into());
        list.read(Ok(tinted));
        assert_eq!(list.name_colour(&[role_id(REGULARS)]), Some(gold), "a held role before the default");
        assert_eq!(list.name_colour(&[role_id(ADMIN)]), Some(Colour::new(0x80, 0x80, 0x80)), "else the default role's");
        assert_eq!(list.name_colour(&[]), Some(Colour::new(0x80, 0x80, 0x80)), "which everyone holds");
    }

    #[test]
    fn the_owner_role_is_told_from_the_others_by_its_kind() {
        let (_, list) = listed(&owner());
        assert!(list.owns(&[role_id(OWNER)]));
        assert!(!list.owns(&[role_id(ADMIN), role_id(MEMBER)]));
        assert!(!list.owns(&[]));
    }

    #[test]
    fn a_blank_role_name_stops_save() {
        let (mut roles, list) = listed(&owner());
        roles.update(Message::Choose(role_id(REGULARS)), &list, &owner());
        roles.update(Message::Name("  ".into()), &list, &owner());
        roles.update(Message::Choose(role_id(MODS)), &list, &owner());
        assert!(roles.save().is_none(), "nothing sent");
        let words = Words::english();
        let editor = RolesView::new(&roles, &list).editor(&words).expect("editor");
        assert_eq!(
            (editor.role, editor.name_problem),
            (role_id(REGULARS), Some(RoleProblem::Empty)),
            "the bad one is chosen"
        );
        assert!(!roles.draft.saving());
        roles.update(Message::Name("n".repeat(MAX_NAME_CHARS + 1)), &list, &owner());
        assert!(roles.save().is_none());
        roles.update(Message::Name("Regulars".into()), &list, &owner());
        assert!(!roles.unsaved(), "back to what it was");
    }

    #[test]
    fn a_new_role_is_chosen_and_kept_through_a_dirty_draft() {
        let (mut roles, mut list) = listed(&owner());
        roles.update(Message::Choose(role_id(MODS)), &list, &owner());
        roles.update(Message::Name("Wardens".into()), &list, &owner());
        let mut made = entries();
        made.insert(4, role_entry("16", "New role", Place::at(ADMIN_AT + 3), &[]));
        made[5].position = ADMIN_AT + 4;
        roles.created(&mut list, made, &owner());
        assert_eq!(roles.chosen_values().map(|role| role.name.as_str()), Some("New role"));
        assert_eq!(names(&roles, &list), ["Owner", "Admin", "Wardens", "Regulars", "New role", "Member"]);
        assert!(roles.unsaved(), "the rename stays");
        roles.update(Message::Choose(role_id(MODS)), &list, &owner());
        assert!(roles.chosen_values().is_some_and(|role| role.name == "Wardens"));
    }

    #[test]
    fn a_list_read_again_follows_what_nobody_edits_here_and_a_deleted_role_chooses_the_default() {
        let (mut roles, mut list) = listed(&owner());
        roles.update(Message::Choose(role_id(MODS)), &list, &owner());
        roles.update(Message::Name("Wardens".into()), &list, &owner());
        let mut changed = entries();
        changed[2].name = "Elsewhere".into();
        changed[3].name = "Others".into();
        list.read(Ok(changed));
        roles.follow(&list, &owner());
        assert_eq!(names(&roles, &list), ["Owner", "Admin", "Wardens", "Others", "Member"]);
        list.deleted(&role_id(MODS));
        roles.deleted(&list, &role_id(MODS));
        assert_eq!(roles.chosen_values().map(|role| role.name.as_str()), Some("Member"));
        assert_eq!(names(&roles, &list), ["Owner", "Admin", "Others", "Member"]);
    }

    #[test]
    fn the_permission_search_hides_groups_with_no_match() {
        let (mut roles, list) = listed(&owner());
        roles.update(Message::Choose(role_id(MODS)), &list, &owner());
        let words = Words::english();
        let groups = |roles: &Roles| {
            let editor = RolesView::new(roles, &list).editor(&words).expect("editor");
            (editor.groups.iter().map(|group| group.heading).collect::<Vec<_>>(), editor.none_found)
        };
        assert_eq!(groups(&roles).0.len(), 4);
        roles.update(Message::Query(" PIN ".into()), &list, &owner());
        assert_eq!(groups(&roles), (vec![Phrase::MessagesAndMedia], false));
        roles.update(Message::Query("zzz".into()), &list, &owner());
        assert_eq!(groups(&roles), (vec![], true));
    }

    #[test]
    fn clear_permissions_takes_every_word_the_asker_may_take() {
        let few = Asker {
            place: Place::at(ADMIN_AT),
            grants: [Grant::ManageRoles, Grant::ManageMembers].into_iter().collect(),
            held: vec![role_id(ADMIN)],
        };
        let (mut roles, list) = listed(&few);
        roles.update(Message::Choose(role_id(MODS)), &list, &few);
        roles.update(Message::Clear, &list, &few);
        let kept = roles.chosen_values().map(|role| role.grants);
        assert_eq!(kept, Some(Grants::of(Grant::ManageMessages)), "the word they lack stays");
    }

    #[test]
    fn a_colour_typed_is_read_as_css_and_one_that_is_not_says_so_and_leaves_the_draft() {
        let (mut roles, list) = listed(&owner());
        roles.update(Message::Choose(role_id(MODS)), &list, &owner());
        roles.update(Message::ColourTyped("#3d7fd6".into()), &list, &owner());
        assert_eq!(roles.chosen_values().and_then(|role| role.colour), Some(Colour::new(0x3D, 0x7F, 0xD6)));
        roles.update(Message::ColourTyped("not a colour".into()), &list, &owner());
        assert!(roles.colour_refused);
        assert_eq!(roles.chosen_values().and_then(|role| role.colour), Some(Colour::new(0x3D, 0x7F, 0xD6)));
        roles.update(Message::ColourTyped(String::new()), &list, &owner());
        assert!(!roles.colour_refused && roles.chosen_values().is_some_and(|role| role.colour.is_none()));
    }

    #[test]
    fn a_role_is_deleted_from_its_row_at_once_and_never_the_default_or_a_locked_one() {
        let (mut roles, list) = listed(&admin());
        let todo = roles.update(Message::Delete(role_id(REGULARS)), &list, &admin());
        assert!(
            matches!(&todo[..], [ask] if sends(ask, proto_wire::DeleteRole { role_id: REGULARS.into() })),
            "{todo:?}"
        );
        for locked in [MEMBER, ADMIN, OWNER] {
            assert!(roles.update(Message::Delete(role_id(locked)), &list, &admin()).is_empty(), "{locked}");
        }
        assert!(row(&roles, &list, ADMIN).locked && !row(&roles, &list, MODS).locked);
    }

    #[test]
    fn a_deleting_role_asks_once_and_a_role_already_gone_closes_it() {
        let mut deleting = DeletingRole::new(role_id(MODS), "Moderators".into());
        assert!(matches!(deleting.said(DialogMessage::Confirm), Next::Asks(_)) && deleting.asking());
        assert!(matches!(deleting.said(DialogMessage::Confirm), Next::Stays), "once at a time");
        assert!(matches!(deleting.answered(&Err(refused(ErrorCode::NotFound))), Next::Closes));
        let mut again = DeletingRole::new(role_id(MODS), "Moderators".into());
        again.said(DialogMessage::Confirm);
        assert!(matches!(again.answered(&Err(refused(ErrorCode::NotAuthorized))), Next::Stays));
        assert_eq!(again.problem(), Some(RoleProblem::NotAllowed));
    }
}
