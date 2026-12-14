//! A channel's Permissions tab: who has an override in the channel and what it says of each word, edited as one draft and
//! saved as one `EditChannelAccess`. A state that would leave the asker unable to see the channel is never offered, as
//! the server would refuse it.

use crate::channel_settings::{AddMenu, Context, Look, Mark, Shown};
use crate::draft::{Draft, Editing, Merge};
use crate::loaded::Loaded;
use crate::picker::{Cursor, Move};
use crate::place::{self, Whom, ops};
use crate::roles::{WORD_GROUPS, channel_word_line, grant_words};
use proto::chatkord_v1::{OverwriteEdit, OverwriteState, WordState, overwrite_edit};
use proto::rules::{Grant, Grants, Holds, Kind, Overwrite};
use terms::{ChannelId, LinkError};
use words::{Phrase, Sentence, Text, Words};

/// One word's choice of one target in a channel: none where they inherit.
type Choice = Option<Overwrite>;

/// Where a narrow window is: the list of overrides, or the editor of the one chosen from it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Step {
    /// The overrides.
    #[default]
    List,
    /// The editor of the chosen one.
    Editor,
}

/// Who has an override in a channel and what each says of each word: a word not listed is inherited. Targets are kept in
/// one order, so two sets that say the same are equal.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct AccessSet {
    targets: Vec<(Whom, Vec<(Grant, Overwrite)>)>,
}

/// The place of `grant` among the grant words: the order a target's words are kept in.
fn rank(grant: Grant) -> usize {
    Grant::ALL.iter().position(|one| *one == grant).unwrap_or(usize::MAX)
}

/// How targets are ordered in a set: roles, then members, each by id.
fn order(whom: &Whom) -> (bool, &str) {
    match whom {
        Whom::Role(role) => (false, role.as_str()),
        Whom::Member(member) => (true, member.as_str()),
    }
}

impl AccessSet {
    /// The set `marks` say: a target with a mark is in it.
    pub(crate) fn of(marks: &[Mark]) -> AccessSet {
        let mut set = AccessSet::default();
        for mark in marks {
            set.set(&mark.whom, mark.word, Some(mark.state));
        }
        set
    }

    fn normalise(&mut self) {
        self.targets.sort_by(|(one, _), (other, _)| order(one).cmp(&order(other)));
        for (_, words) in &mut self.targets {
            words.sort_by_key(|(word, _)| rank(*word));
        }
    }

    /// Whether `whom` is in the set, with a choice or none yet.
    pub fn has(&self, whom: &Whom) -> bool {
        self.targets.iter().any(|(target, _)| target == whom)
    }

    /// What `whom` chose for `word`: none where they inherit.
    pub fn state(&self, whom: &Whom, word: Grant) -> Choice {
        let (_, words) = self.targets.iter().find(|(target, _)| target == whom)?;
        words.iter().find(|(held, _)| *held == word).map(|(_, state)| *state)
    }

    fn words(&self, whom: &Whom) -> &[(Grant, Overwrite)] {
        self.targets.iter().find(|(target, _)| target == whom).map_or(&[], |(_, words)| words.as_slice())
    }

    /// `whom` in the set, with no choice yet if they were not in it.
    fn add(&mut self, whom: &Whom) {
        if !self.has(whom) {
            self.targets.push((whom.clone(), Vec::new()));
            self.normalise();
        }
    }

    /// `whom` out of the set: every choice of theirs inherited.
    fn remove(&mut self, whom: &Whom) {
        self.targets.retain(|(target, _)| target != whom);
    }

    /// `whom`'s choice for `word` set to `state`; none inherits it. An inherited word of one not in the set is no
    /// change.
    fn set(&mut self, whom: &Whom, word: Grant, state: Choice) {
        if state.is_some() {
            self.add(whom);
        }
        let Some((_, words)) = self.targets.iter_mut().find(|(target, _)| target == whom) else { return };
        words.retain(|(held, _)| *held != word);
        words.extend(state.map(|state| (word, state)));
        self.normalise();
    }

    /// The marks the set holds, as the lockout rule reads them.
    pub(crate) fn marks(&self) -> Vec<Mark> {
        let marks = self.targets.iter().flat_map(|(whom, words)| {
            words.iter().map(|(word, state)| Mark { whom: whom.clone(), word: *word, state: *state })
        });
        marks.collect()
    }
}

impl Merge for AccessSet {
    fn merge(was: &Self, edited: &Self, now: &Self) -> Self {
        let mut merged = AccessSet::default();
        let whoms = was.targets.iter().chain(&edited.targets).chain(&now.targets).map(|(whom, _)| whom);
        for whom in whoms {
            let removed_here = was.has(whom) && !edited.has(whom);
            if removed_here || merged.has(whom) {
                continue;
            }
            let added_here = edited.has(whom) && !was.has(whom);
            if !(now.has(whom) || added_here || edited.words(whom) != was.words(whom)) {
                continue;
            }
            merged.add(whom);
            for word in Grant::ALL.into_iter().filter(|word| word.in_channel()) {
                let (before, mine, theirs) = (was.state(whom, word), edited.state(whom, word), now.state(whom, word));
                merged.set(whom, word, if mine != before { mine } else { theirs });
            }
        }
        merged
    }
}

/// Whether a channel of `kind` lists the group under `heading`: the audio and video words only where a call is held.
fn listed_group(kind: Kind, heading: Phrase) -> bool {
    heading != Phrase::AudioAndVideo || kind.holds(Holds::VoiceRoom)
}

/// The grant words a channel of `kind` lists, in the order listed.
fn listed_words(kind: Kind) -> impl Iterator<Item = Grant> {
    WORD_GROUPS
        .iter()
        .filter(move |(heading, _)| listed_group(kind, *heading))
        .flat_map(|(_, words)| words.iter().copied())
        .filter(|word| word.in_channel())
}

/// The edit of one target to `states`: its whole state in the channel, every word a channel takes named once.
pub(crate) fn overwrite_edit(whom: &Whom, states: &[(Grant, Overwrite)]) -> OverwriteEdit {
    let words = Grant::ALL.into_iter().filter(|word| word.in_channel()).map(|word| {
        let state = states.iter().find(|(held, _)| *held == word).map_or(OverwriteState::Inherit, |(_, s)| s.wire());
        WordState { word: word.word().to_owned(), state: state.into() }
    });
    let whom = match whom {
        Whom::Role(role) => overwrite_edit::Whom::RoleId(role.as_str().to_owned()),
        Whom::Member(member) => overwrite_edit::Whom::UserId(member.as_str().to_owned()),
    };
    OverwriteEdit { whom: Some(whom), words: words.collect() }
}

/// What a person does in the tab.
#[derive(Clone, Debug)]
pub enum Message {
    /// An override chosen in the list; a narrow window opens its editor.
    Choose(Whom),
    /// Back to the list from an editor opened alone.
    Back,
    /// The Add override popout opened, or closed while it is open.
    AddOpen,
    /// The popout's search, as typed.
    AddQuery(String),
    /// A key of the popout's search field moves the active option; the count is the options the popout then offered.
    AddMove(Move, usize),
    /// A role or member picked in the popout: it joins the list with no choice yet, and is chosen.
    Add(Whom),
    /// The popout put away.
    AddClose,
    /// An override removed: every choice of it inherited.
    Remove(Whom),
    /// A word's choice for the chosen target: allowed, denied, or none to inherit.
    Set(Grant, Choice),
    /// Every word of the chosen target set to one choice.
    SetAll(Choice),
    /// The permission search, as typed.
    Query(String),
}

/// What an override in the list is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RowKind {
    /// The default role, last.
    Everyone,
    /// Another role.
    Role,
    /// A member.
    Member,
}

/// One override of the list, as drawn.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OverrideRow {
    /// Who it is.
    pub whom: Whom,
    /// How it is named.
    pub name: Shown,
    /// How it is marked.
    pub look: Look,
    /// What it is.
    pub kind: RowKind,
    /// Whether the asker may not change it: at or above their place.
    pub locked: bool,
    /// Whether its menu offers Remove.
    pub removable: bool,
    /// Whether it is the one the editor shows.
    pub chosen: bool,
}

/// One word of the editor: the chosen target's state and what is offered of it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WordStateView {
    /// The word.
    pub grant: Grant,
    /// Its label.
    pub label: Phrase,
    /// Its line in a channel.
    pub line: Option<Text>,
    /// The chosen target's choice now; none for inherit.
    pub state: Choice,
    /// Whether its buttons answer at all: the target may be changed and the asker holds the word here.
    pub enabled: bool,
    /// Whether Deny, Neutral and Allow are each offered, in that order.
    pub offered: [bool; 3],
    /// Why it is not, or not wholly, offered.
    pub why: Option<Text>,
}

/// A heading of the editor and its words.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AccessGroup {
    /// The heading.
    pub heading: Phrase,
    /// Its words, as the search leaves them.
    pub rows: Vec<WordStateView>,
}

/// The editor of the chosen override, as drawn.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AccessEditor {
    /// Who it edits.
    pub whom: Whom,
    /// Its title: "Edit access for" and the name.
    pub title: Sentence,
    /// What it says under the title.
    pub note: Phrase,
    /// Whether Remove override is offered: not for the default role, nor one the asker may not change.
    pub removable: bool,
    /// Whether the asker may not change this target.
    pub locked: bool,
    /// The words, under their headings.
    pub groups: Vec<AccessGroup>,
    /// The one choice every word the search leaves has, which the set-all row shows; none while they differ.
    pub all: Option<Option<Overwrite>>,
    /// Whether a search hides every word.
    pub none_found: bool,
}

/// The choice every row of `groups` has; none while two differ or there is no row.
fn one_state(groups: &[AccessGroup]) -> Option<Option<Overwrite>> {
    let mut states = groups.iter().flat_map(|group| &group.rows).map(|row| row.state);
    let first = states.next()?;
    states.all(|state| state == first).then_some(first)
}

/// The Permissions tab, open.
#[derive(Clone, Debug, PartialEq)]
pub struct AccessPage {
    channel: ChannelId,
    kind: Kind,
    draft: Draft<AccessSet>,
    /// Whether the channel's overwrites were read: the draft is empty until then.
    read: Loaded<()>,
    chosen: Option<Whom>,
    step: Step,
    query: String,
    adding: Option<String>,
    cursor: Cursor,
}

impl AccessPage {
    /// The tab on `channel` of `kind`, its overwrites asked for and not read yet.
    pub(crate) fn new(channel: ChannelId, kind: Kind) -> AccessPage {
        AccessPage {
            channel,
            kind,
            draft: Draft::new(AccessSet::default()),
            read: Loaded::Loading,
            chosen: None,
            step: Step::List,
            query: String::new(),
            adding: None,
            cursor: Cursor::default(),
        }
    }

    /// The channel it edits.
    pub fn channel(&self) -> &ChannelId {
        &self.channel
    }

    /// The channel's kind.
    pub fn kind(&self) -> Kind {
        self.kind
    }

    /// Whether the overwrites are read, still being read, or could not be.
    pub fn read(&self) -> &Loaded<()> {
        &self.read
    }

    /// Whether a Save is out.
    pub fn saving(&self) -> bool {
        self.draft.saving()
    }

    /// What a narrow window shows: the list, or the chosen override's editor.
    pub fn step(&self) -> Step {
        self.step
    }

    /// The permission search, as typed.
    pub fn query(&self) -> &str {
        &self.query
    }

    /// The Add override popout's search while the popout is open.
    pub fn adding(&self) -> Option<&str> {
        self.adding.as_deref()
    }

    /// The channel's overwrites as the server last said them.
    pub(crate) fn follow(&mut self, marks: &Loaded<Vec<Mark>>) {
        match marks {
            Loaded::Loading => {}
            Loaded::Failed(why) => {
                if !matches!(self.read, Loaded::Ready(())) {
                    self.read = Loaded::Failed(why.clone());
                }
            }
            Loaded::Ready(marks) => {
                let now = AccessSet::of(marks);
                if matches!(self.read, Loaded::Ready(())) {
                    self.draft.follow(now);
                } else {
                    self.draft = Draft::new(now);
                    self.read = Loaded::Ready(());
                }
            }
        }
    }

    /// The answer to the save: taken, the edit is what the server keeps; refused, it stays.
    pub(crate) fn answered(&mut self, answer: &Result<(), LinkError>) {
        self.draft.answered(answer.is_ok());
    }

    /// The default role, which always has its row.
    fn everyone(context: &Context<'_>) -> Option<Whom> {
        context.roles.default_role().map(|role| Whom::Role(role.id.clone()))
    }

    /// The target the editor shows: the one chosen, else the default role.
    fn target(&self, context: &Context<'_>) -> Option<Whom> {
        self.chosen.clone().or_else(|| Self::everyone(context))
    }

    /// Whether `whom` has a row: the default role, or a target.
    fn listed(&self, context: &Context<'_>, whom: &Whom) -> bool {
        Some(whom) == Self::everyone(context).as_ref() || self.draft.edited().has(whom)
    }

    /// Whether the asker may set `whom`'s `word` to `state` on top of `set`: they hold the word here, may change the
    /// target, and are not left unable to see the channel.
    fn offers(context: &Context<'_>, held: Grants, set: &AccessSet, whom: &Whom, word: Grant, state: Choice) -> bool {
        if !word.in_channel() || !held.holds(word) || context.locked(whom) {
            return false;
        }
        let mut after = set.clone();
        after.set(whom, word, state);
        !context.locks_out(&set.marks(), &after.marks())
    }

    /// What `message` does, by someone in `context` holding `held` in this channel.
    pub(crate) fn update(&mut self, message: Message, context: &Context<'_>, held: Grants) {
        match message {
            Message::Choose(whom) => {
                if self.listed(context, &whom) {
                    self.chosen = Some(whom);
                    self.step = Step::Editor;
                    self.query.clear();
                }
            }
            Message::Back => self.step = Step::List,
            Message::AddOpen => {
                self.adding = if self.adding.is_some() { None } else { Some(String::new()) };
                self.cursor = Cursor::default();
            }
            Message::AddQuery(query) => {
                if self.adding.is_some() {
                    self.adding = Some(query);
                    self.cursor = Cursor::default();
                }
            }
            Message::AddMove(key, rows) => {
                if self.adding.is_some() {
                    self.cursor = self.cursor.moved(key, rows);
                }
            }
            Message::AddClose => self.adding = None,
            Message::Add(whom) => {
                if context.locked(&whom) {
                    return;
                }
                let Some(edit) = self.draft.edit() else { return };
                edit.add(&whom);
                self.chosen = Some(whom);
                self.step = Step::Editor;
                self.adding = None;
                self.query.clear();
            }
            Message::Remove(whom) => self.remove(&whom, context, held),
            Message::Set(word, state) => {
                let Some(whom) = self.target(context) else { return };
                if !Self::offers(context, held, self.draft.edited(), &whom, word, state) {
                    return;
                }
                if let Some(edit) = self.draft.edit() {
                    edit.set(&whom, word, state);
                }
            }
            Message::SetAll(state) => {
                let Some(whom) = self.target(context) else { return };
                let mut set = self.draft.edited().clone();
                for word in listed_words(self.kind) {
                    if set.state(&whom, word) != state && Self::offers(context, held, &set, &whom, word, state) {
                        set.set(&whom, word, state);
                    }
                }
                if let Some(edit) = self.draft.edit() {
                    *edit = set;
                }
            }
            Message::Query(query) => self.query = query,
        }
    }

    fn remove(&mut self, whom: &Whom, context: &Context<'_>, held: Grants) {
        if Some(whom) == Self::everyone(context).as_ref() || context.locked(whom) {
            return;
        }
        let set = self.draft.edited();
        if set.words(whom).iter().any(|(word, _)| !held.holds(*word)) {
            return;
        }
        let mut after = set.clone();
        after.remove(whom);
        if context.locks_out(&set.marks(), &after.marks()) {
            return;
        }
        let Some(edit) = self.draft.edit() else { return };
        *edit = after;
        if self.chosen.as_ref() == Some(whom) {
            self.chosen = None;
            self.step = Step::List;
        }
    }

    /// The list of overrides as drawn: the roles in their order, then the members by name, the default role last.
    pub(crate) fn rows(&self, context: &Context<'_>) -> Vec<OverrideRow> {
        let set = self.draft.edited();
        let everyone = Self::everyone(context);
        let chosen = self.target(context);
        let roles = context.roles.roles().iter().map(|role| Whom::Role(role.id.clone()));
        let roles = roles.filter(|whom| Some(whom) != everyone.as_ref() && set.has(whom));
        let mut members: Vec<Whom> = set.targets.iter().map(|(whom, _)| whom.clone()).collect();
        members.retain(|whom| matches!(whom, Whom::Member(_)));
        members.sort_by_cached_key(|whom| match context.shown(whom).0 {
            Shown::Name(name) => name.to_lowercase(),
            Shown::You => String::new(),
        });
        roles
            .chain(members)
            .chain(everyone.iter().cloned())
            .map(|whom| {
                let (name, look) = context.shown(&whom);
                let kind = match &whom {
                    _ if Some(&whom) == everyone.as_ref() => RowKind::Everyone,
                    Whom::Role(_) => RowKind::Role,
                    Whom::Member(_) => RowKind::Member,
                };
                let locked = context.locked(&whom);
                OverrideRow {
                    chosen: Some(&whom) == chosen.as_ref(),
                    removable: kind != RowKind::Everyone && !locked,
                    whom,
                    name,
                    look,
                    kind,
                    locked,
                }
            })
            .collect()
    }

    /// The editor of the chosen override as drawn, its words as the search leaves them.
    pub(crate) fn editor(&self, context: &Context<'_>, held: Grants, words: &Words) -> Option<AccessEditor> {
        let whom = self.target(context)?;
        let set = self.draft.edited();
        let locked = context.locked(&whom);
        let everyone = Self::everyone(context);
        let name = match (context.shown(&whom).0, &whom) {
            (Shown::Name(name), _) => name,
            (Shown::You, Whom::Member(member)) => context
                .directory
                .person(member)
                .map_or_else(|| member.as_str().to_owned(), |person| person.name.clone()),
            (Shown::You, Whom::Role(role)) => role.as_str().to_owned(),
        };
        let note = match &whom {
            _ if Some(&whom) == everyone.as_ref() => Phrase::AccessBaseNote,
            Whom::Role(_) => Phrase::AccessRoleNote,
            Whom::Member(_) => Phrase::AccessMemberNote,
        };
        let query = self.query.trim().to_lowercase();
        let mut groups = Vec::new();
        for (heading, group) in WORD_GROUPS.iter().filter(|(heading, _)| listed_group(self.kind, *heading)) {
            let rows: Vec<WordStateView> = group
                .iter()
                .copied()
                .filter(|word| word.in_channel())
                .map(|word| {
                    let here = [Some(Overwrite::Deny), None, Some(Overwrite::Allow)];
                    let offered = here.map(|state| Self::offers(context, held, set, &whom, word, state));
                    let why = if locked {
                        Some(Text::RoleAboveYours)
                    } else if !held.holds(word) {
                        Some(Text::GrantNotHeld)
                    } else if offered.contains(&false) {
                        Some(Text::GrantWouldRemove)
                    } else {
                        None
                    };
                    WordStateView {
                        grant: word,
                        label: grant_words(word).0,
                        line: channel_word_line(word),
                        state: set.state(&whom, word),
                        enabled: !locked && held.holds(word),
                        offered,
                        why,
                    }
                })
                .filter(|row| {
                    query.is_empty()
                        || words.phrase(row.label).to_lowercase().contains(&query)
                        || row.line.is_some_and(|line| words.text(line).to_lowercase().contains(&query))
                })
                .collect();
            if !rows.is_empty() {
                groups.push(AccessGroup { heading: *heading, rows });
            }
        }
        Some(AccessEditor {
            title: Sentence::EditAccessFor(name),
            note,
            removable: Some(&whom) != everyone.as_ref() && !locked,
            locked,
            none_found: groups.is_empty(),
            all: one_state(&groups),
            groups,
            whom,
        })
    }

    /// The Add override popout as drawn, while it is open: the roles, then the members, not yet in the list and
    /// matching its search.
    pub(crate) fn add_menu(&self, context: &Context<'_>) -> Option<AddMenu> {
        let query = self.adding.as_deref()?;
        let mut menu = context.add_menu(|whom| self.listed(context, whom), query);
        let query = query.trim().to_lowercase();
        menu.roles.retain(|offer| match &offer.name {
            Shown::Name(name) => query.is_empty() || name.to_lowercase().contains(&query),
            Shown::You => false,
        });
        menu.none = (menu.roles.is_empty() && menu.members.is_empty()).then_some(Sentence::Phrase(Phrase::NoMatches));
        Some(menu.at(self.cursor))
    }
}

impl Editing for AccessPage {
    fn saving(&self) -> bool {
        self.draft.saving()
    }

    fn unsaved(&self) -> bool {
        self.draft.dirty()
    }

    fn reset(&mut self) {
        self.draft.reset();
    }

    fn save(&mut self) -> Option<place::Ask> {
        if !self.draft.dirty() || self.draft.saving() {
            return None;
        }
        let (saved, edited) = (self.draft.saved(), self.draft.edited());
        let removed = saved.targets.iter().filter(|(whom, _)| !edited.has(whom));
        let changed = edited.targets.iter().filter(|(whom, words)| saved.words(whom) != words.as_slice());
        let edits: Vec<OverwriteEdit> = changed
            .chain(removed)
            .map(|(whom, words)| {
                let states: &[(Grant, Overwrite)] = if edited.has(whom) { words } else { &[] };
                overwrite_edit(whom, states)
            })
            .collect();
        self.draft.ask()?;
        if edits.is_empty() {
            self.draft.answered(true);
            return None;
        }
        Some(ops::edit_channel_access(self.channel.clone(), edits))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::channel_window::ChannelPage;
    use crate::harness::ADA;
    use crate::harness::{
        ADMIN_PLACE, Clock, GENERAL, channel_id, default_role_entry, member, placed_holding, role_entry, role_id, tell,
    };
    use crate::place::{ListKey, Named, PeopleMessage, PeoplePage};
    use crate::{Ask, PlaceId, Window, WindowMessage};
    use proto::rules::Place;
    use std::time::Instant;

    const OWNER: &str = "1";
    const ADMIN: &str = "2";
    const MODS: &str = "3";
    const MEMBER: &str = "4";

    fn everyone() -> Whom {
        Whom::Role(role_id(MEMBER))
    }

    fn mods() -> Whom {
        Whom::Role(role_id(MODS))
    }

    fn grace() -> Whom {
        Whom::Member(member("grace"))
    }

    fn mark(whom: &Whom, word: Grant, state: Overwrite) -> Mark {
        Mark { whom: whom.clone(), word, state }
    }

    fn wire_mark(mark: &Mark) -> proto::chatkord_v1::ChannelOverwrite {
        use proto::chatkord_v1::channel_overwrite::Whom as Told;
        let whom = match &mark.whom {
            Whom::Role(role) => Told::RoleId(role.as_str().to_owned()),
            Whom::Member(member) => Told::UserId(member.as_str().to_owned()),
        };
        proto::chatkord_v1::ChannelOverwrite {
            whom: Some(whom),
            word: mark.word.word().to_owned(),
            state: mark.state.wire().into(),
        }
    }

    /// Ada, an admin (not the owner) managing the channels and roles, with the Permissions tab of #general open and its
    /// overwrites read as `marks`; grace holds Moderators, Bo only the default role.
    fn open(clock: &Clock, marks: &[Mark]) -> (Window, PlaceId) {
        open_holding(
            clock,
            marks,
            Grants::from_words(&["MANAGE_CHANNEL", "MANAGE_ROLES", "CHANNEL_READ", "SEND_MESSAGE"]),
        )
    }

    /// As [`open`], Ada holding `words`.
    fn open_holding(clock: &Clock, marks: &[Mark], words: Grants) -> (Window, PlaceId) {
        let (mut window, owls) = placed_holding(clock, ADMIN_PLACE, words);
        let roles = vec![
            role_entry(OWNER, "Owner", Place::OWNER, &[]),
            role_entry(ADMIN, "Admin", ADMIN_PLACE, &[]),
            role_entry(MODS, "Moderators", Place::at(ADMIN_PLACE.position() + 1), &[]),
            default_role_entry(MEMBER, "Member", Place::at(ADMIN_PLACE.position() + 2), &[]),
        ];
        tell(&mut window, clock, owls, place::Message::Server(place::ServerMessage::RolesListed(Ok(roles))));
        let person = |id: &str, roles: &[&str]| {
            let named = Named {
                name: id.into(),
                colour: None,
                roles: roles.iter().map(|role| role_id(role)).collect(),
                picture: None,
            };
            (member(id), named, proto::status::Shown::Online.into())
        };
        let entries = vec![person(ADA, &[ADMIN, MEMBER]), person("grace", &[MODS, MEMBER]), person("bo", &[MEMBER])];
        let page = PeoplePage { entries, next: None, presence: 1 };
        tell(&mut window, clock, owls, place::Message::People(PeopleMessage::Page(Ok(page))));
        let key = ListKey::Channel(channel_id(GENERAL));
        tell(&mut window, clock, owls, place::Message::Page(place::PageMessage::OpenChannelSettings(key)));
        tell(&mut window, clock, owls, place::Message::Page(place::PageMessage::ChannelPage(ChannelPage::Permissions)));
        let listed = marks.iter().map(wire_mark).collect();
        let told = place::ServerMessage::Overwrites { channel: channel_id(GENERAL), listed: Ok(listed) };
        tell(&mut window, clock, owls, place::Message::Server(told));
        (window, owls)
    }

    fn said(window: &mut Window, clock: &Clock, owls: PlaceId, message: Message) -> Vec<Ask> {
        tell(window, clock, owls, place::Message::Page(place::PageMessage::Access(message)))
    }

    fn save(window: &mut Window, clock: &Clock) -> Vec<Ask> {
        window.update(WindowMessage::Unsaved(crate::UnsavedMessage::Save), clock.at())
    }

    fn page(window: &Window) -> &AccessPage {
        window.open().unwrap().channel_window().and_then(|open| open.access()).expect("the Permissions tab")
    }

    /// One target's edit as sent: who, and each word's state (`None` inherits).
    type Edited = (Whom, Vec<(Grant, Option<Overwrite>)>);

    fn edits(todo: &[Ask]) -> Vec<Edited> {
        let mut found = Vec::new();
        let asked = todo.iter().filter_map(|done| match done {
            Ask::At(_, ask) => match ask.op() {
                Some(crate::harness::Body::EditChannelAccess(edit)) => Some(edit),
                _ => None,
            },
            _ => None,
        });
        for edit in asked {
            assert_eq!(edit.channel_id, GENERAL);
            for one in &edit.edits {
                let whom = match one.whom.clone() {
                    Some(overwrite_edit::Whom::RoleId(role)) => Whom::Role(role_id(&role)),
                    Some(overwrite_edit::Whom::UserId(user)) => Whom::Member(member(&user)),
                    None => panic!("an edit of no one"),
                };
                let words = one
                    .words
                    .iter()
                    .map(|word| {
                        (Grant::of_word(&word.word).expect("a word"), Overwrite::asked(word.state).expect("a state"))
                    })
                    .collect();
                found.push((whom, words));
            }
        }
        found
    }

    fn in_channel_words() -> usize {
        Grant::ALL.into_iter().filter(|word| word.in_channel()).count()
    }

    #[test]
    fn a_target_set_to_deny_is_one_edit_with_every_channel_word() {
        let clock = Clock(Instant::now());
        let (mut window, owls) = open(&clock, &[]);
        said(&mut window, &clock, owls, Message::Choose(everyone()));
        said(&mut window, &clock, owls, Message::Set(Grant::SendMessage, Some(Overwrite::Deny)));
        let todo = save(&mut window, &clock);
        let sent = edits(&todo);
        assert_eq!(sent.len(), 1, "{todo:?}");
        assert_eq!(sent[0].0, everyone());
        assert_eq!(sent[0].1.len(), in_channel_words(), "every word of the channel is named");
        for (word, state) in &sent[0].1 {
            assert_eq!(*state, (*word == Grant::SendMessage).then_some(Overwrite::Deny), "{word:?}");
        }
        assert!(page(&window).saving(), "one Save at a time");
    }

    #[test]
    fn a_removed_override_sends_every_word_inherit() {
        let clock = Clock(Instant::now());
        let marks = vec![
            mark(&mods(), Grant::SendMessage, Overwrite::Deny),
            mark(&mods(), Grant::ChannelRead, Overwrite::Allow),
        ];
        let (mut window, owls) = open(&clock, &marks);
        said(&mut window, &clock, owls, Message::Remove(mods()));
        let sent = edits(&save(&mut window, &clock));
        assert_eq!(sent.len(), 1);
        assert_eq!(sent[0].0, mods());
        assert!(sent[0].1.iter().all(|(_, state)| state.is_none()), "{:?}", sent[0].1);
        assert_eq!(sent[0].1.len(), in_channel_words());
    }

    #[test]
    fn a_state_that_would_lock_the_asker_out_is_not_offered() {
        let clock = Clock(Instant::now());
        let ada = Whom::Member(member(ADA));
        let marks = vec![
            mark(&everyone(), Grant::ChannelRead, Overwrite::Deny),
            mark(&ada, Grant::ChannelRead, Overwrite::Allow),
        ];
        let (mut window, owls) = open(&clock, &marks);
        said(&mut window, &clock, owls, Message::Choose(ada.clone()));
        said(&mut window, &clock, owls, Message::Set(Grant::ChannelRead, Some(Overwrite::Deny)));
        said(&mut window, &clock, owls, Message::Set(Grant::ChannelRead, None));
        said(&mut window, &clock, owls, Message::Remove(ada));
        assert!(!page(&window).draft.dirty(), "Ada sees it only through her own allow: nothing that hides it is made");
        said(&mut window, &clock, owls, Message::Choose(everyone()));
        said(&mut window, &clock, owls, Message::Set(Grant::ChannelRead, None));
        assert!(page(&window).draft.dirty(), "what leaves her seeing it is");
    }

    #[test]
    fn the_set_all_row_shows_the_choice_every_shown_word_has_and_none_while_they_differ() {
        let clock = Clock(Instant::now());
        let (mut window, owls) = open(&clock, &[mark(&everyone(), Grant::ChannelRead, Overwrite::Deny)]);
        said(&mut window, &clock, owls, Message::Choose(everyone()));
        let all = |window: &Window| window.open().unwrap().access_editor(window.words()).expect("an editor").all;
        assert_eq!(all(&window), None, "one word denied, the rest inherited");
        said(&mut window, &clock, owls, Message::Query("see this channel".into()));
        assert_eq!(all(&window), Some(Some(Overwrite::Deny)), "the search leaves only the denied word");
        said(&mut window, &clock, owls, Message::Query(String::new()));
        said(&mut window, &clock, owls, Message::SetAll(None));
        assert_eq!(all(&window), Some(None), "every word inherited");
    }

    #[test]
    fn a_search_hides_the_words_that_do_not_match_and_says_none_found_for_none() {
        let clock = Clock(Instant::now());
        let (mut window, owls) = open(&clock, &[]);
        said(&mut window, &clock, owls, Message::Choose(everyone()));
        let editor = |window: &Window| window.open().unwrap().access_editor(window.words()).expect("an editor");
        let shown = |window: &Window| editor(window).groups.iter().map(|group| group.rows.len()).sum::<usize>();
        let all = shown(&window);
        assert_eq!(all, listed_words(Kind::Text).count(), "every word a text channel lists");
        assert!(!editor(&window).none_found);
        said(&mut window, &clock, owls, Message::Query("see this channel".into()));
        assert!((1..all).contains(&shown(&window)), "only the words that match stay");
        assert!(!editor(&window).none_found);
        said(&mut window, &clock, owls, Message::Query("zzz".into()));
        assert_eq!((shown(&window), editor(&window).none_found), (0, true));
        assert_eq!(window.words().phrase(Phrase::NoPermissionsFound), "No permissions found");
    }

    #[test]
    fn a_text_channel_lists_no_audio_and_video_words_and_a_voice_channel_lists_every_one() {
        let clock = Clock(Instant::now());
        let listed = [mark(&mods(), Grant::SendMessage, Overwrite::Allow)];
        let (mut window, owls) = open_holding(&clock, &listed, Grant::ALL.into_iter().collect());
        said(&mut window, &clock, owls, Message::Choose(mods()));
        let editor = window.open().unwrap().access_editor(window.words()).expect("an editor");
        assert!(editor.groups.iter().all(|group| group.heading != Phrase::AudioAndVideo), "{:?}", editor.groups);
        let voice: Vec<Grant> = listed_words(Kind::Voice).collect();
        assert_eq!(voice.len(), in_channel_words());
        let text: Vec<Grant> = listed_words(Kind::Text).collect();
        assert!(!text.is_empty() && text.iter().all(|word| voice.contains(word)));
        assert!(!text.contains(&Grant::Speak) && !text.contains(&Grant::StartVoice));
        said(&mut window, &clock, owls, Message::SetAll(Some(Overwrite::Deny)));
        let sent = edits(&save(&mut window, &clock));
        assert_eq!(sent.len(), 1, "{sent:?}");
        for (word, state) in &sent[0].1 {
            assert_eq!(*state, text.contains(word).then_some(Overwrite::Deny), "{word:?}: only the words listed");
        }
    }

    #[test]
    fn the_list_draws_roles_then_members_and_the_default_role_last() {
        let clock = Clock(Instant::now());
        let marks = vec![
            mark(&everyone(), Grant::SendMessage, Overwrite::Deny),
            mark(&grace(), Grant::SendMessage, Overwrite::Allow),
            mark(&mods(), Grant::SendMessage, Overwrite::Allow),
        ];
        let (window, _) = open(&clock, &marks);
        let kinds: Vec<RowKind> = window.open().unwrap().access_rows().iter().map(|row| row.kind).collect();
        assert_eq!(kinds, [RowKind::Role, RowKind::Member, RowKind::Everyone]);
    }

    #[test]
    fn add_override_offers_roles_then_members_not_yet_listed() {
        let clock = Clock(Instant::now());
        let marks = vec![mark(&grace(), Grant::SendMessage, Overwrite::Allow)];
        let (mut window, owls) = open(&clock, &marks);
        said(&mut window, &clock, owls, Message::AddOpen);
        let menu = window.open().unwrap().channel_add_menu().expect("the popout is open");
        let roles: Vec<Shown> = menu.roles.iter().map(|offer| offer.name.clone()).collect();
        let members: Vec<Shown> = menu.members.iter().map(|offer| offer.name.clone()).collect();
        assert_eq!(roles, [Shown::Name("Moderators".into())]);
        assert_eq!(members, [Shown::Name("bo".into())], "grace is listed already, and Ada is the asker");
        said(&mut window, &clock, owls, Message::AddQuery("zzz".into()));
        let menu = window.open().unwrap().channel_add_menu().expect("still open");
        assert_eq!(menu.none.map(|none| none.in_english()).as_deref(), Some("No matches"));
    }

    #[test]
    fn the_popout_opens_on_its_first_option_and_its_keys_move_the_active_one_which_a_new_search_resets() {
        let clock = Clock(Instant::now());
        let (mut window, owls) = open(&clock, &[]);
        said(&mut window, &clock, owls, Message::AddOpen);
        let menu = |window: &crate::Window| window.open().unwrap().channel_add_menu().expect("the popout is open");
        let first = menu(&window);
        assert_eq!(first.active, Some(0));
        assert_eq!(first.offer(0).map(|offer| offer.whom.clone()), Some(mods()), "Enter picks the first role");
        let rows = first.rows();
        assert!(rows >= 2, "a role and a member");
        said(&mut window, &clock, owls, Message::AddMove(Move::Last, rows));
        let last = menu(&window);
        assert_eq!(last.active, Some(rows - 1));
        assert!(last.offer(rows - 1).is_some_and(|offer| matches!(offer.whom, Whom::Member(_))));
        said(&mut window, &clock, owls, Message::AddMove(Move::Next, rows));
        assert_eq!(menu(&window).active, Some(0), "the arrows wrap");
        said(&mut window, &clock, owls, Message::AddMove(Move::Last, rows));
        said(&mut window, &clock, owls, Message::AddQuery("bo".into()));
        assert_eq!(menu(&window).active, Some(0), "a new search starts on the first again");
        said(&mut window, &clock, owls, Message::AddQuery("zzz".into()));
        assert_eq!(menu(&window).active, None, "nothing is active where nothing is offered");
    }

    #[test]
    fn a_change_elsewhere_reaches_the_words_not_edited_here() {
        let mut was = AccessSet::default();
        was.set(&mods(), Grant::SendMessage, Some(Overwrite::Deny));
        let mut edited = was.clone();
        edited.set(&mods(), Grant::AddReactions, Some(Overwrite::Allow));
        let mut now = was.clone();
        now.set(&mods(), Grant::SendMessage, None);
        now.set(&mods(), Grant::AttachFiles, Some(Overwrite::Deny));
        let merged = AccessSet::merge(&was, &edited, &now);
        assert_eq!(merged.state(&mods(), Grant::AddReactions), Some(Overwrite::Allow), "edited here");
        assert_eq!(merged.state(&mods(), Grant::SendMessage), None, "taken from the server");
        assert_eq!(merged.state(&mods(), Grant::AttachFiles), Some(Overwrite::Deny), "taken from the server");
    }

    #[test]
    fn two_sets_that_say_the_same_are_equal_whatever_order_they_were_made_in() {
        let (mut one, mut other) = (AccessSet::default(), AccessSet::default());
        one.set(&mods(), Grant::SendMessage, Some(Overwrite::Deny));
        one.set(&grace(), Grant::AddReactions, Some(Overwrite::Allow));
        other.set(&grace(), Grant::AddReactions, Some(Overwrite::Allow));
        other.set(&mods(), Grant::SendMessage, Some(Overwrite::Deny));
        assert_eq!(one, other);
    }
}
