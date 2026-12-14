//! Inviting people to a server: the terms a person picks, the link the server's answer makes (shown once: the server
//! keeps only a digest of its code), and the invites that still work, as the settings list them.

use crate::Asked;
use crate::place;
use crate::place::ops;
use crate::window::{Confirming, Copied, DialogMessage, Next};
use proto::chatkord_v1::{ErrorCode, InviteSummary};
use proto::rules::{
    Colour, Grant, MAX_INVITE_NOTE_CHARS, MAX_INVITE_SECONDS, MAX_INVITE_USES, TextRefused, text_shape,
};
use std::time::{Duration, Instant};
use terms::{ChannelId, ErrorKind, InviteId, Invited, LinkError, MemberId, RoleId, Secret};
use words::{Phrase, Sentence};

/// How long the link's Copy button reads "Copied".
pub(crate) const COPIED_FOR: Duration = Duration::from_secs(3);

/// How long an invite works, as the dialog offers it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Expiry {
    /// Until it is revoked.
    Never,
    /// Thirty minutes.
    Minutes30,
    /// An hour.
    Hour1,
    /// Six hours.
    Hours6,
    /// Twelve hours.
    Hours12,
    /// A day.
    Day1,
    /// A week, the dialog's default.
    #[default]
    Days7,
    /// A number of seconds typed.
    Custom,
}

impl Expiry {
    /// Every choice, in the order the dialog offers them.
    pub const ALL: [Expiry; 8] = [
        Expiry::Never,
        Expiry::Minutes30,
        Expiry::Hour1,
        Expiry::Hours6,
        Expiry::Hours12,
        Expiry::Day1,
        Expiry::Days7,
        Expiry::Custom,
    ];

    /// The seconds a fixed choice lasts; none for Never and for Custom, which says its own.
    pub const fn seconds(self) -> Option<u64> {
        match self {
            Expiry::Minutes30 => Some(30 * 60),
            Expiry::Hour1 => Some(60 * 60),
            Expiry::Hours6 => Some(6 * 60 * 60),
            Expiry::Hours12 => Some(12 * 60 * 60),
            Expiry::Day1 => Some(24 * 60 * 60),
            Expiry::Days7 => Some(7 * 24 * 60 * 60),
            Expiry::Never | Expiry::Custom => None,
        }
    }
}

/// How many people an invite admits, as the dialog offers it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum MostUses {
    /// As many as come, the dialog's default.
    #[default]
    NoLimit,
    /// One person.
    One,
    /// Five people.
    Five,
    /// Ten people.
    Ten,
    /// Twenty-five people.
    TwentyFive,
    /// Fifty people.
    Fifty,
    /// A hundred people.
    Hundred,
    /// A count typed.
    Custom,
}

impl MostUses {
    /// Every choice, in the order the dialog offers them.
    pub const ALL: [MostUses; 8] = [
        MostUses::NoLimit,
        MostUses::One,
        MostUses::Five,
        MostUses::Ten,
        MostUses::TwentyFive,
        MostUses::Fifty,
        MostUses::Hundred,
        MostUses::Custom,
    ];

    /// The count a fixed choice admits; none for No limit and for Custom, which says its own.
    pub const fn count(self) -> Option<u32> {
        match self {
            MostUses::One => Some(1),
            MostUses::Five => Some(5),
            MostUses::Ten => Some(10),
            MostUses::TwentyFive => Some(25),
            MostUses::Fifty => Some(50),
            MostUses::Hundred => Some(100),
            MostUses::NoLimit | MostUses::Custom => None,
        }
    }
}

const _: () = assert!(MAX_INVITE_USES >= 100, "a preset the server would refuse");

/// Why an invite was not made, or its terms cannot be sent.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum InviteProblem {
    /// The custom lifetime is not a whole number of seconds from 0 to what the server allows.
    ExpiryOutOfRange,
    /// The custom count is not a whole number from 0 to what the server allows.
    UsesOutOfRange,
    /// The note is over its bound in characters.
    NoteTooLong,
    /// The note holds a line break or another control character.
    NoteCharacters,
    /// The server keeps as many working invites as it may.
    TooMany,
    /// The server refused: too many asks too soon.
    TooManyTries,
    /// The server does not let this account give the role chosen: it is not below them, or holds a word they lack.
    RoleNotGivable,
    /// The server could not be reached, or did not answer.
    NoAnswer,
}

/// The terms an invite is made with.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct InviteTerms {
    expiry: Expiry,
    custom_seconds: String,
    most: MostUses,
    custom_uses: String,
    role: Option<RoleId>,
    note: String,
}

/// The whole number `typed` writes, digits alone.
fn digits(typed: &str) -> Option<u64> {
    let typed = typed.trim();
    if typed.is_empty() || !typed.bytes().all(|digit| digit.is_ascii_digit()) {
        return None;
    }
    typed.parse().ok()
}

impl InviteTerms {
    /// How long the invite is to work, as chosen.
    pub fn expiry(&self) -> Expiry {
        self.expiry
    }

    /// The custom lifetime as it is typed.
    pub fn custom_seconds(&self) -> &str {
        &self.custom_seconds
    }

    /// How many people the invite is to admit, as chosen.
    pub fn most(&self) -> MostUses {
        self.most
    }

    /// The custom count as it is typed.
    pub fn custom_uses(&self) -> &str {
        &self.custom_uses
    }

    /// The role the invite is to give beside the default one; none for the default role alone.
    pub fn role(&self) -> Option<&RoleId> {
        self.role.as_ref()
    }

    /// The note as it is typed, untrimmed.
    pub fn note_typed(&self) -> &str {
        &self.note
    }

    /// The lifetime to send: none for never; an error where a custom one is empty or out of bounds.
    fn lifetime(&self) -> Result<Option<u64>, InviteProblem> {
        if self.expiry != Expiry::Custom {
            return Ok(self.expiry.seconds());
        }
        match digits(&self.custom_seconds) {
            Some(0) => Ok(None),
            Some(seconds) if seconds <= MAX_INVITE_SECONDS => Ok(Some(seconds)),
            Some(_) | None => Err(InviteProblem::ExpiryOutOfRange),
        }
    }

    /// The count to send: none for no limit; an error where a custom one is empty or out of bounds.
    fn limit(&self) -> Result<Option<u32>, InviteProblem> {
        if self.most != MostUses::Custom {
            return Ok(self.most.count());
        }
        match digits(&self.custom_uses).map(u32::try_from) {
            Some(Ok(0)) => Ok(None),
            Some(Ok(count)) if count <= MAX_INVITE_USES => Ok(Some(count)),
            Some(Ok(_) | Err(_)) | None => Err(InviteProblem::UsesOutOfRange),
        }
    }

    /// The note to send: none when nothing is typed, else trimmed and in its bounds.
    fn shaped_note(&self) -> Result<Option<String>, InviteProblem> {
        match text_shape(&self.note, MAX_INVITE_NOTE_CHARS) {
            Ok(note) => Ok(Some(note.to_string())),
            Err(TextRefused::Empty) => Ok(None),
            Err(TextRefused::TooLong) => Err(InviteProblem::NoteTooLong),
            Err(TextRefused::ControlCharacter) => Err(InviteProblem::NoteCharacters),
        }
    }

    /// Seconds the invite lives from now; none for never. What `CreateInvite` carries.
    pub fn lifetime_seconds(&self) -> Option<u64> {
        self.lifetime().ok().flatten()
    }

    /// How many people the invite admits; none for no limit. What `CreateInvite` carries.
    pub fn most_uses(&self) -> Option<u32> {
        self.limit().ok().flatten()
    }

    /// The note to send; none when there is none. What `CreateInvite` carries.
    pub fn note(&self) -> Option<String> {
        self.shaped_note().ok().flatten()
    }

    /// Whether every term can be sent.
    pub fn ready(&self) -> bool {
        self.lifetime().is_ok() && self.limit().is_ok() && self.shaped_note().is_ok()
    }

    /// What is wrong with a term typed, said under it; a custom field still empty only waits.
    pub fn problem(&self) -> Option<InviteProblem> {
        let custom = |chosen: bool, typed: &str, problem| (chosen && !typed.trim().is_empty()).then_some(problem);
        custom(self.expiry == Expiry::Custom, &self.custom_seconds, InviteProblem::ExpiryOutOfRange)
            .filter(|_| self.lifetime().is_err())
            .or_else(|| {
                custom(self.most == MostUses::Custom, &self.custom_uses, InviteProblem::UsesOutOfRange)
                    .filter(|_| self.limit().is_err())
            })
            .or(self.shaped_note().err())
    }

    fn apply(&mut self, message: &InviteMessage) {
        match message {
            InviteMessage::Expiry(expiry) => self.expiry = *expiry,
            InviteMessage::CustomSeconds(typed) => self.custom_seconds.clone_from(typed),
            InviteMessage::MostUses(most) => self.most = *most,
            InviteMessage::CustomUses(typed) => self.custom_uses.clone_from(typed),
            InviteMessage::Role(role) => self.role.clone_from(role),
            InviteMessage::Note(note) => self.note.clone_from(note),
            InviteMessage::Menu(_)
            | InviteMessage::CloseMenu
            | InviteMessage::CopyLink
            | InviteMessage::Edit
            | InviteMessage::Back => {}
        }
    }
}

/// What is done in the invite dialog, beside its main button and Cancel.
#[derive(Clone, Debug)]
pub enum InviteMessage {
    /// How long, picked.
    Expiry(Expiry),
    /// The custom lifetime's whole text after an edit.
    CustomSeconds(String),
    /// How many people, picked.
    MostUses(MostUses),
    /// The custom count's whole text after an edit.
    CustomUses(String),
    /// A select pressed: its menu opens, or closes while it is open.
    Menu(InviteMenu),
    /// A press outside the open menu, or Escape: it closes.
    CloseMenu,
    /// The role the invite gives beside the default one, picked; none for the default role alone.
    Role(Option<RoleId>),
    /// The note as it is typed, whole.
    Note(String),
    /// Copy beside the link.
    CopyLink,
    /// "Edit invite link": the settings view opens.
    Edit,
    /// Cancel in the settings view: back to the link, the edits dropped.
    Back,
}

/// A select of the settings view, whose menu at most one is open at a time.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum InviteMenu {
    /// How long it lives.
    Expiry,
    /// How many people it admits.
    Uses,
    /// The role it gives.
    Role,
}

/// The link an invite made, shown once and copied from here.
#[derive(Debug)]
pub struct Made {
    link: Secret,
}

impl Made {
    /// The join link, with the invite's code in it.
    pub fn link(&self) -> &Secret {
        &self.link
    }
}

/// Which view the invite dialog shows.
#[derive(Debug)]
pub enum Stage {
    /// The invite is being made with the defaults; the link is not there yet.
    Making,
    /// The link, made.
    Link(Made),
    /// The terms, to make another link with.
    Settings,
    /// The first ask was refused.
    Refused(InviteProblem),
}

/// A choice of the Role field.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RoleOption<'a> {
    /// The role it gives beside the default one; none for the default role alone, said as no role.
    pub role: Option<GivenRole<'a>>,
    /// The one taken.
    pub chosen: bool,
}

/// A role an invite may give beside the default one.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GivenRole<'a> {
    /// Its id, sent with the invite.
    pub id: RoleId,
    /// Its name.
    pub name: &'a str,
    /// The colour it is shown in; none for none.
    pub colour: Option<Colour>,
}

impl RoleOption<'_> {
    /// The id the invite sends for this choice; none for no role beside the default one.
    pub fn id(&self) -> Option<RoleId> {
        self.role.as_ref().map(|role| role.id.clone())
    }
}

/// The invite dialog: the link made on opening, and its settings.
#[derive(Debug)]
pub struct Inviting {
    channel: ChannelId,
    terms: InviteTerms,
    editing: InviteTerms,
    stage: Stage,
    before_settings: Option<Stage>,
    asked: Asked<InviteProblem>,
    menu: Option<InviteMenu>,
    copied_until: Option<Instant>,
}

impl Inviting {
    /// The dialog opened for `channel`, and the ask that makes its first link with the defaults.
    pub(crate) fn open(channel: ChannelId) -> (Inviting, place::Ask) {
        let terms = InviteTerms::default();
        let ask = ops::create_invite(&terms, &channel);
        let inviting = Inviting {
            channel,
            editing: terms.clone(),
            terms,
            stage: Stage::Making,
            before_settings: None,
            asked: Asked::Idle,
            menu: None,
            copied_until: None,
        };
        (inviting, ask)
    }

    /// The channel whoever registers with the link lands in.
    pub fn channel(&self) -> &ChannelId {
        &self.channel
    }

    /// The view shown.
    pub fn stage(&self) -> &Stage {
        &self.stage
    }

    /// The terms of the link made, or of the one being made.
    pub fn terms(&self) -> &InviteTerms {
        &self.terms
    }

    /// The terms the settings view edits.
    pub fn editing(&self) -> &InviteTerms {
        &self.editing
    }

    /// The Role field's choices in `place`, no role beside the default one first, then each role its account may
    /// give; none where it may give no role, or the roles are not read yet.
    pub fn role_options<'a>(&self, place: &'a place::Place) -> Option<Vec<RoleOption<'a>>> {
        let (list, grants) = (place.role_list(), place.grants());
        list.default_role().filter(|_| grants.holds(Grant::ManageRoles))?;
        let chosen = self.editing.role.as_ref();
        let first = RoleOption { role: None, chosen: chosen.is_none() };
        let given = list.givable(place.role_place(), grants).map(|role| RoleOption {
            role: Some(GivenRole { id: role.id.clone(), name: &role.name, colour: role.colour }),
            chosen: chosen == Some(&role.id),
        });
        Some(std::iter::once(first).chain(given).collect())
    }

    /// Whether the menu of `select` is the one open.
    pub fn menu_open(&self, select: InviteMenu) -> bool {
        self.menu == Some(select)
    }

    /// What is wrong, said under the fields or the link.
    pub fn problem(&self) -> Option<InviteProblem> {
        match &self.stage {
            Stage::Refused(problem) => Some(*problem),
            Stage::Settings => self.editing.problem().or(self.asked.refused()),
            Stage::Making | Stage::Link(_) => None,
        }
    }

    /// Whether the server is being asked for a link.
    pub fn asking(&self) -> bool {
        matches!(self.stage, Stage::Making) || self.asked.asking()
    }

    /// The link the server's answer made; none until it answered with one.
    pub fn made(&self) -> Option<&Made> {
        match &self.stage {
            Stage::Link(made) => Some(made),
            Stage::Making | Stage::Settings | Stage::Refused(_) => None,
        }
    }

    /// Whether "Create new link" does something now.
    pub fn ready(&self) -> bool {
        matches!(self.stage, Stage::Settings) && !self.asked.asking() && self.editing.ready()
    }

    /// Whether the Copy button reads "Copied" at `now`.
    pub fn copied(&self, now: Instant) -> bool {
        self.copied_until.is_some_and(|until| now < until)
    }

    /// When the Copy button stops reading "Copied", which the place wakes for.
    pub fn due(&self) -> Option<Instant> {
        self.copied_until
    }

    /// The clipboard took, or did not take, the link at `now`.
    pub(crate) fn copy_done(&mut self, done: bool, now: Instant) {
        self.copied_until = done.then_some(now + COPIED_FOR);
    }

    /// A time passed: a "Copied" that ran out goes.
    pub(crate) fn tick(&mut self, now: Instant) {
        if self.copied_until.is_some_and(|until| now >= until) {
            self.copied_until = None;
        }
    }

    /// What the link made lives for, in the largest whole unit: "Your invite link expires in 7 days."
    pub fn expiry_line(&self) -> Sentence {
        let Some(seconds) = self.terms.lifetime_seconds() else {
            return Sentence::Phrase(Phrase::InviteNeverExpires);
        };
        match seconds {
            s if s % 86_400 == 0 => Sentence::InviteExpiresDays(s / 86_400),
            s if s % 3_600 == 0 => Sentence::InviteExpiresHours(s / 3_600),
            s if s % 60 == 0 => Sentence::InviteExpiresMinutes(s / 60),
            s => Sentence::InviteExpiresSeconds(s),
        }
    }

    /// Something typed or being made, which a press outside the dialog must not throw away.
    pub(crate) fn kept(&self) -> bool {
        self.asking() || (matches!(self.stage, Stage::Settings) && !self.editing.note.is_empty())
    }

    /// A choice or the note changed; nothing changes outside the settings view or while the server is asked.
    pub(crate) fn choose(&mut self, message: &InviteMessage) {
        if !matches!(self.stage, Stage::Settings) || self.asked.asking() {
            return;
        }
        match message {
            InviteMessage::Menu(select) => {
                self.menu = (self.menu != Some(*select)).then_some(*select);
                return;
            }
            InviteMessage::CloseMenu => {
                self.menu = None;
                return;
            }
            InviteMessage::Expiry(_) | InviteMessage::MostUses(_) | InviteMessage::Role(_) => self.menu = None,
            InviteMessage::CustomSeconds(_) | InviteMessage::CustomUses(_) | InviteMessage::Note(_) => {}
            InviteMessage::CopyLink | InviteMessage::Edit | InviteMessage::Back => return,
        }
        self.editing.apply(message);
        self.asked.forget();
    }

    /// "Edit invite link": the settings view opens on the terms of the link made.
    fn edit(&mut self) {
        if matches!(self.stage, Stage::Link(_) | Stage::Refused(_)) {
            self.editing = self.terms.clone();
            self.menu = None;
            self.asked = Asked::Idle;
            self.before_settings = Some(std::mem::replace(&mut self.stage, Stage::Settings));
        }
    }

    /// Cancel in the settings view: the link again, with the old terms.
    fn back(&mut self) -> bool {
        if !matches!(self.stage, Stage::Settings) || self.asking() {
            return false;
        }
        self.menu = None;
        self.asked = Asked::Idle;
        self.stage = self.before_settings.take().unwrap_or(Stage::Refused(InviteProblem::NoAnswer));
        true
    }

    /// The server's answer: the link to the server greeted as `host`, or why there is none.
    pub(crate) fn answered(&mut self, answer: Result<Invited, LinkError>, host: &str) -> Next {
        let with_role = self.editing.role.is_some() && matches!(self.stage, Stage::Settings);
        match answer {
            Ok(invited) => {
                let link = Secret::new(proto::envelope::join_link(host, invited.code.expose()));
                if matches!(self.stage, Stage::Settings) {
                    self.terms = self.editing.clone();
                }
                self.asked = Asked::Idle;
                self.copied_until = None;
                self.before_settings = None;
                self.stage = Stage::Link(Made { link });
            }
            Err(refused) => {
                let problem = refusal(&refused, with_role);
                match self.stage {
                    Stage::Making => self.stage = Stage::Refused(problem),
                    Stage::Settings => self.asked.answered(Some(problem)),
                    Stage::Link(_) | Stage::Refused(_) => {}
                }
            }
        }
        Next::Stays
    }
}

/// Why the server refused an invite, `with_role` when it gives one.
fn refusal(refused: &LinkError, with_role: bool) -> InviteProblem {
    match refused.kind() {
        // Only the role can be what this account may not hand on, or what is gone.
        ErrorKind::Refused(ErrorCode::NotAuthorized | ErrorCode::NotFound) if with_role => {
            InviteProblem::RoleNotGivable
        }
        // The terms were checked as the server checks them, so a refused shape is the cap on working invites.
        ErrorKind::Refused(ErrorCode::InvalidRequest) => InviteProblem::TooMany,
        ErrorKind::Refused(ErrorCode::RateLimited) => InviteProblem::TooManyTries,
        ErrorKind::Refused(_) | ErrorKind::Lasting | ErrorKind::Unreached => InviteProblem::NoAnswer,
    }
}

/// Which of an invite's two dates the Invites tab shows.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum InviteDates {
    /// When it stops working, the default.
    #[default]
    Expires,
    /// When it was made.
    Created,
}

impl InviteDates {
    /// The other one: the switch "Show creation date instead of expiration date" pressed.
    pub const fn toggled(self) -> InviteDates {
        match self {
            InviteDates::Expires => InviteDates::Created,
            InviteDates::Created => InviteDates::Expires,
        }
    }
}

/// A working invite as the settings list it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ListedInvite {
    /// The invite's id on the server.
    pub id: InviteId,
    /// How many people it has admitted.
    pub uses: u32,
    /// How many people it admits in all; none for no limit.
    pub most_uses: Option<u32>,
    /// When it stops working, in seconds since the epoch; none when it never does.
    pub expires_at: Option<i64>,
    /// When it was made, in seconds since the epoch.
    pub created_at: i64,
    /// The role it gives beside the default one; none for the default role alone.
    pub role: Option<RoleId>,
    /// The note it was made with; none when it has none.
    pub note: Option<String>,
    /// The channel whoever registers with it lands in.
    pub channel: Option<ChannelId>,
    /// Who made it; none once that account is gone.
    pub inviter: Option<MemberId>,
}

impl ListedInvite {
    /// The invite `summary` lists; none when it names no id, a server not keeping the protocol.
    pub(crate) fn read(summary: InviteSummary) -> Option<ListedInvite> {
        Some(ListedInvite {
            id: InviteId::parse(&summary.invite_id)?,
            uses: summary.uses,
            most_uses: summary.most_uses,
            expires_at: summary.expires_at,
            created_at: summary.created_at,
            role: summary.role_id.as_deref().and_then(RoleId::parse),
            note: summary.note,
            channel: ChannelId::parse(&summary.channel_id),
            inviter: summary.inviter.as_deref().and_then(MemberId::parse),
        })
    }

    /// Whole seconds left at `now` (seconds since the epoch) as `Expired`, `Never` or a countdown.
    pub fn expires(&self, now: i64) -> Sentence {
        match self.expires_at {
            None => Sentence::Phrase(Phrase::Never),
            Some(at) if at <= now => Sentence::Phrase(Phrase::Expired),
            Some(at) => {
                let left = u64::try_from(at - now).unwrap_or(0);
                Sentence::Countdown {
                    days: left / 86_400,
                    hours: left % 86_400 / 3_600,
                    minutes: left % 3_600 / 60,
                    seconds: left % 60,
                }
            }
        }
    }

    /// The day it was made, as "1 November".
    pub fn created(&self) -> Sentence {
        Sentence::Ends(self.created_at)
    }

    /// What the date column shows for `dates` at `now`.
    pub fn date(&self, dates: InviteDates, now: i64) -> Sentence {
        match dates {
            InviteDates::Expires => self.expires(now),
            InviteDates::Created => self.created(),
        }
    }

    /// "3 / 5", or the count alone for an invite with no limit.
    pub fn used(&self) -> Sentence {
        match self.most_uses {
            Some(most) => Sentence::UsesOf(self.uses, most),
            None => Sentence::Said(self.uses.to_string()),
        }
    }

    /// Whether its countdown still runs at `now`, which the place wakes each second for.
    pub fn counting(&self, now: i64) -> bool {
        self.expires_at.is_some_and(|at| at > now)
    }
}

/// The invite dialog: the link made on opening, then its settings.
impl Confirming for Inviting {
    fn holds_outside(&self) -> bool {
        self.kept()
    }

    fn said(&mut self, said: DialogMessage) -> Next {
        match said {
            DialogMessage::Confirm if self.made().is_some() => Next::Closes,
            DialogMessage::Confirm if self.ready() => {
                self.asked.ask();
                Next::Asks(ops::create_invite(&self.editing, &self.channel))
            }
            DialogMessage::Confirm => Next::Stays,
            DialogMessage::Invite(InviteMessage::CopyLink) => match self.made() {
                Some(made) => Next::Copies(made.link().clone(), Copied::Invite),
                None => Next::Stays,
            },
            DialogMessage::Invite(InviteMessage::Edit) => {
                self.edit();
                Next::Stays
            }
            DialogMessage::Invite(InviteMessage::Back) => {
                self.back();
                Next::Stays
            }
            DialogMessage::Invite(chosen) => {
                self.choose(&chosen);
                Next::Stays
            }
            DialogMessage::Password(_)
            | DialogMessage::Reveal
            | DialogMessage::AlsoDelete
            | DialogMessage::Cancel
            | DialogMessage::Outside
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
    use crate::harness::ADA;
    use crate::harness::{self, Clock, sends, tell, wire};
    use crate::place::PlaceId;
    use crate::window::Window;
    use proto::chatkord_v1::ErrorCode;
    use std::time::Instant;

    fn general() -> ChannelId {
        harness::channel_id("general")
    }

    fn code() -> String {
        "c".repeat(proto::rules::TOKEN_LEN)
    }

    fn invited(expires_at: Option<i64>) -> Invited {
        Invited { code: Secret::new(code()), expires_at }
    }

    fn summary(most_uses: Option<u32>, expires_at: Option<i64>) -> InviteSummary {
        InviteSummary {
            invite_id: "i1".into(),
            uses: 3,
            expires_at,
            role_id: None,
            note: None,
            most_uses,
            channel_id: "general".into(),
            inviter: Some(ADA.into()),
            created_at: 1_793_000_000,
        }
    }

    fn made() -> Inviting {
        let (mut inviting, _) = Inviting::open(general());
        inviting.answered(Ok(invited(None)), "chat.example.invalid");
        inviting
    }

    fn settings() -> Inviting {
        let mut inviting = made();
        inviting.said(DialogMessage::Invite(InviteMessage::Edit));
        inviting
    }

    fn choose(inviting: &mut Inviting, message: InviteMessage) {
        inviting.said(DialogMessage::Invite(message));
    }

    #[test]
    fn opening_makes_an_invite_with_the_defaults_in_its_channel() {
        let (inviting, ask) = Inviting::open(general());
        assert!(matches!(inviting.stage(), Stage::Making) && inviting.asking());
        assert!(
            sends(
                &ask,
                wire::CreateInvite {
                    role_id: None,
                    note: None,
                    most_uses: None,
                    lifetime_seconds: Some(604_800),
                    channel_id: "general".into(),
                }
            ),
            "{ask:?}"
        );
        assert_eq!(inviting.channel(), &general());
    }

    #[test]
    fn an_answer_makes_the_link_naming_this_server_and_a_refusal_is_said() {
        let inviting = made();
        let link = inviting.made().expect("made").link().expose().to_string();
        assert_eq!(link, proto::envelope::join_link("chat.example.invalid", &code()));
        let (mut refused, _) = Inviting::open(general());
        refused.answered(Err(harness::refused(ErrorCode::InvalidRequest)), "chat.example.invalid");
        assert_eq!(refused.problem(), Some(InviteProblem::TooMany));
        assert!(!refused.asking() && refused.made().is_none());
        refused.said(DialogMessage::Invite(InviteMessage::Edit));
        assert!(matches!(refused.stage(), Stage::Settings));
    }

    #[test]
    fn never_and_no_limit_send_neither_field() {
        let mut inviting = settings();
        choose(&mut inviting, InviteMessage::Expiry(Expiry::Never));
        choose(&mut inviting, InviteMessage::MostUses(MostUses::NoLimit));
        let Next::Asks(ask) = inviting.said(DialogMessage::Confirm) else { panic!("not asked") };
        assert!(
            sends(
                &ask,
                wire::CreateInvite {
                    role_id: None,
                    note: None,
                    most_uses: None,
                    lifetime_seconds: None,
                    channel_id: "general".into(),
                }
            ),
            "{ask:?}"
        );
        let listed = ListedInvite::read(summary(None, None)).expect("listed");
        assert_eq!((listed.most_uses, listed.expires_at), (None, None));
        assert_eq!(listed.expires(1_793_000_100), Sentence::Phrase(Phrase::Never));
        assert_eq!(listed.used(), Sentence::Said("3".into()));
        let limited = ListedInvite::read(summary(Some(5), None)).expect("listed");
        assert_eq!(limited.used(), Sentence::UsesOf(3, 5));
    }

    #[test]
    fn a_new_link_uses_the_edited_terms_and_leaves_the_old_one_until_it_answers() {
        let mut inviting = settings();
        choose(&mut inviting, InviteMessage::Expiry(Expiry::Hour1));
        choose(&mut inviting, InviteMessage::MostUses(MostUses::Ten));
        choose(&mut inviting, InviteMessage::Note("  for Bo ".into()));
        let Next::Asks(ask) = inviting.said(DialogMessage::Confirm) else { panic!("not asked") };
        assert!(
            sends(
                &ask,
                wire::CreateInvite {
                    role_id: None,
                    note: Some("for Bo".into()),
                    most_uses: Some(10),
                    lifetime_seconds: Some(3_600),
                    channel_id: "general".into(),
                }
            ),
            "{ask:?}"
        );
        assert!(inviting.asking() && matches!(inviting.stage(), Stage::Settings));
        assert_eq!(inviting.terms().lifetime_seconds(), Some(604_800), "the live link's terms until it answers");
        inviting.answered(Ok(invited(None)), "chat.example.invalid");
        assert_eq!(inviting.terms().lifetime_seconds(), Some(3_600));
        assert!(inviting.made().is_some());
        let mut cancelled = settings();
        choose(&mut cancelled, InviteMessage::Expiry(Expiry::Hour1));
        cancelled.said(DialogMessage::Invite(InviteMessage::Back));
        assert!(cancelled.made().is_some(), "Cancel goes back to the link");
        assert_eq!(cancelled.terms().expiry(), Expiry::Days7);
    }

    #[test]
    fn the_expiry_line_says_the_largest_whole_unit() {
        let line = |expiry, custom: &str| {
            let mut inviting = settings();
            choose(&mut inviting, InviteMessage::Expiry(expiry));
            choose(&mut inviting, InviteMessage::CustomSeconds(custom.into()));
            inviting.said(DialogMessage::Confirm);
            inviting.answered(Ok(invited(None)), "chat.example.invalid");
            inviting.expiry_line()
        };
        assert_eq!(line(Expiry::Days7, ""), Sentence::InviteExpiresDays(7));
        assert_eq!(line(Expiry::Hours12, ""), Sentence::InviteExpiresHours(12));
        assert_eq!(line(Expiry::Minutes30, ""), Sentence::InviteExpiresMinutes(30));
        assert_eq!(line(Expiry::Custom, "90"), Sentence::InviteExpiresSeconds(90));
        assert_eq!(line(Expiry::Never, ""), Sentence::Phrase(Phrase::InviteNeverExpires));
        assert_eq!(line(Expiry::Custom, "0"), Sentence::Phrase(Phrase::InviteNeverExpires));
        assert_eq!(line(Expiry::Custom, "45"), Sentence::InviteExpiresSeconds(45));
    }

    #[test]
    fn copied_lasts_3_seconds() {
        let start = Instant::now();
        let mut inviting = made();
        assert!(!inviting.copied(start) && inviting.due().is_none());
        assert!(matches!(
            inviting.said(DialogMessage::Invite(InviteMessage::CopyLink)),
            Next::Copies(_, Copied::Invite)
        ));
        inviting.copy_done(true, start);
        assert!(inviting.copied(start + Duration::from_millis(2_999)));
        assert!(!inviting.copied(start + Duration::from_secs(3)));
        assert_eq!(inviting.due(), Some(start + COPIED_FOR));
        inviting.tick(start + Duration::from_secs(3));
        assert_eq!(inviting.due(), None);
        inviting.copy_done(false, start);
        assert!(!inviting.copied(start));
    }

    #[test]
    fn a_custom_value_out_of_range_keeps_create_disabled() {
        let mut inviting = settings();
        choose(&mut inviting, InviteMessage::Expiry(Expiry::Custom));
        assert!(!inviting.ready() && inviting.problem().is_none(), "empty only waits");
        for (typed, ok) in [("0", true), ("604800", true), ("604801", false), ("-5", false), ("1e3", false)] {
            choose(&mut inviting, InviteMessage::CustomSeconds(typed.into()));
            assert_eq!(inviting.ready(), ok, "{typed}");
            assert_eq!(inviting.problem(), (!ok).then_some(InviteProblem::ExpiryOutOfRange), "{typed}");
        }
        assert!(matches!(inviting.said(DialogMessage::Confirm), Next::Stays), "nothing is asked");
        choose(&mut inviting, InviteMessage::Expiry(Expiry::Days7));
        choose(&mut inviting, InviteMessage::MostUses(MostUses::Custom));
        for (typed, ok) in [("0", true), ("100", true), ("101", false), ("x", false)] {
            choose(&mut inviting, InviteMessage::CustomUses(typed.into()));
            assert_eq!(inviting.ready(), ok, "{typed}");
            assert_eq!(inviting.problem(), (!ok).then_some(InviteProblem::UsesOutOfRange), "{typed}");
        }
        choose(&mut inviting, InviteMessage::CustomUses("100".into()));
        choose(&mut inviting, InviteMessage::Note("n".repeat(MAX_INVITE_NOTE_CHARS + 1)));
        assert_eq!(inviting.problem(), Some(InviteProblem::NoteTooLong));
        choose(&mut inviting, InviteMessage::Note("a\nb".into()));
        assert_eq!(inviting.problem(), Some(InviteProblem::NoteCharacters));
        choose(&mut inviting, InviteMessage::Note(String::new()));
        assert!(inviting.ready());
    }

    #[test]
    fn the_countdown_reads_dd_hh_mm_ss_and_expired_once_past() {
        let now = 1_793_000_000;
        let ends = |left: i64| ListedInvite::read(summary(None, Some(now + left))).expect("listed");
        assert_eq!(
            ends(2 * 86_400 + 3 * 3_600 + 4 * 60 + 5).expires(now),
            Sentence::Countdown { days: 2, hours: 3, minutes: 4, seconds: 5 }
        );
        assert_eq!(ends(1).expires(now), Sentence::Countdown { days: 0, hours: 0, minutes: 0, seconds: 1 });
        assert_eq!(ends(0).expires(now), Sentence::Phrase(Phrase::Expired));
        assert_eq!(ends(-9).expires(now), Sentence::Phrase(Phrase::Expired));
        assert!(ends(1).counting(now) && !ends(0).counting(now));
        let words = words::Words::english();
        let said = |sentence: &Sentence| words::without_isolation(&words.say(sentence));
        assert_eq!(said(&ends(2 * 86_400 + 3 * 3_600 + 4 * 60 + 5).expires(now)), "02:03:04:05");
        let listed = ends(5);
        assert_eq!(listed.date(InviteDates::Created, now), Sentence::Ends(1_793_000_000));
        assert_eq!(InviteDates::default().toggled(), InviteDates::Created);
        assert_eq!(InviteDates::Created.toggled(), InviteDates::Expires);
    }

    #[test]
    fn the_creation_date_toggle_shows_each_invites_creation_date_in_place_of_its_expiry() {
        let clock = Clock(Instant::now());
        let (mut window, owls) = harness::inviter(&clock);
        tell(&mut window, &clock, owls, place::Message::Page(place::PageMessage::Settings(crate::Page::Invites)));
        let listed = vec![
            summary(None, Some(1_793_086_400)),
            InviteSummary { invite_id: "i2".into(), created_at: 1_793_500_000, ..summary(None, None) },
        ];
        tell(&mut window, &clock, owls, place::Message::Page(place::PageMessage::Invites(Ok(listed))));
        let shown = |window: &Window| {
            let settings = window.open().and_then(place::Place::settings).expect("the Invites page");
            let now = 1_793_000_000;
            let dates = *settings.invite_dates();
            let crate::loaded::Loaded::Ready(invites) = settings.invites() else { panic!("not listed") };
            (dates, invites.iter().map(|invite| invite.date(dates, now)).collect::<Vec<_>>())
        };
        let (dates, expiry) = shown(&window);
        assert_eq!(dates, InviteDates::Expires);
        assert!(matches!(expiry[0], Sentence::Countdown { .. }));
        assert_eq!(expiry[1], Sentence::Phrase(Phrase::Never));
        let toggled = place::PageMessage::InviteDates(dates.toggled());
        tell(&mut window, &clock, owls, place::Message::Page(toggled));
        let (dates, created) = shown(&window);
        assert_eq!(dates, InviteDates::Created);
        assert_eq!(created, [Sentence::Ends(1_793_000_000), Sentence::Ends(1_793_500_000)], "each its own creation");
    }

    #[test]
    fn a_failed_invite_list_is_asked_again_by_one_message_and_a_listed_one_is_not() {
        let clock = Clock(Instant::now());
        let (mut window, owls) = harness::inviter(&clock);
        tell(&mut window, &clock, owls, place::Message::Page(place::PageMessage::Settings(crate::Page::Invites)));
        let failed = place::Message::Page(place::PageMessage::Invites(Err(LinkError::Timeout)));
        tell(&mut window, &clock, owls, failed);
        let state = |window: &Window| {
            window.open().and_then(place::Place::settings).expect("the Invites page").invites().clone()
        };
        assert!(state(&window).failed());
        let again = tell(&mut window, &clock, owls, place::Message::Page(place::PageMessage::AskAgain));
        assert_eq!(again.len(), 1, "{again:?}");
        assert_eq!(state(&window), crate::loaded::Loaded::Loading);
        tell(&mut window, &clock, owls, place::Message::Page(place::PageMessage::Invites(Ok(Vec::new()))));
        assert!(tell(&mut window, &clock, owls, place::Message::Page(place::PageMessage::AskAgain)).is_empty());
    }

    #[test]
    fn an_invite_without_an_id_is_not_listed() {
        let mut nameless = summary(None, None);
        nameless.invite_id = String::new();
        assert!(ListedInvite::read(nameless).is_none());
    }

    #[test]
    fn a_refused_role_is_said_in_one_sentence_and_no_role_has_no_such_refusal() {
        let mut inviting = settings();
        choose(&mut inviting, InviteMessage::Role(Some(harness::role_id("14"))));
        let Next::Asks(_) = inviting.said(DialogMessage::Confirm) else { panic!("not asked") };
        for code in [ErrorCode::NotAuthorized, ErrorCode::NotFound] {
            inviting.answered(Err(harness::refused(code)), "chat.example.invalid");
            assert_eq!(inviting.problem(), Some(InviteProblem::RoleNotGivable), "{code:?}");
            assert!(matches!(inviting.said(DialogMessage::Confirm), Next::Asks(_)), "asked again");
        }
        inviting.answered(Err(harness::refused(ErrorCode::NotFound)), "chat.example.invalid");
        choose(&mut inviting, InviteMessage::Role(None));
        let Next::Asks(ask) = inviting.said(DialogMessage::Confirm) else { panic!("not asked") };
        assert!(matches!(ask.op(), Some(harness::Body::CreateInvite(made)) if made.role_id.is_none()));
        inviting.answered(Err(harness::refused(ErrorCode::NotAuthorized)), "chat.example.invalid");
        assert_eq!(inviting.problem(), Some(InviteProblem::NoAnswer), "no role, no refusal of one");
    }

    #[test]
    fn one_select_s_menu_is_open_at_a_time_and_a_choice_or_a_press_outside_closes_it() {
        let mut inviting = settings();
        let open = |inviting: &Inviting| {
            [InviteMenu::Expiry, InviteMenu::Uses, InviteMenu::Role]
                .into_iter()
                .filter(|menu| inviting.menu_open(*menu))
                .collect::<Vec<_>>()
        };
        assert_eq!(open(&inviting), []);
        choose(&mut inviting, InviteMessage::Menu(InviteMenu::Expiry));
        assert_eq!(open(&inviting), [InviteMenu::Expiry]);
        choose(&mut inviting, InviteMessage::Menu(InviteMenu::Uses));
        assert_eq!(open(&inviting), [InviteMenu::Uses], "another select's menu takes its place");
        choose(&mut inviting, InviteMessage::MostUses(MostUses::Five));
        assert_eq!(open(&inviting), [], "a choice closes it");
        choose(&mut inviting, InviteMessage::Menu(InviteMenu::Role));
        choose(&mut inviting, InviteMessage::Menu(InviteMenu::Role));
        assert_eq!(open(&inviting), [], "pressed again, it closes");
        choose(&mut inviting, InviteMessage::Menu(InviteMenu::Expiry));
        choose(&mut inviting, InviteMessage::CloseMenu);
        assert_eq!(open(&inviting), [], "a press outside closes it");
    }

    #[test]
    fn a_typed_note_is_kept_by_a_press_outside() {
        let mut inviting = settings();
        assert!(!inviting.kept());
        choose(&mut inviting, InviteMessage::Note("for Bo".into()));
        assert!(inviting.kept() && inviting.holds_outside());
    }

    /// Roles the invite dialog's asker may be offered: Admin high up, Helpers lower holding one word, Greeters
    /// holding a word only an administrator has, and the default role.
    fn with_roles(clock: &Clock, at: proto::rules::Place, grants: proto::rules::Grants) -> (Window, PlaceId) {
        use crate::harness::{ADMIN_PLACE, default_role_entry, placed_holding, role_entry};
        use proto::rules::{Grant, Place};
        let (mut window, owls_id) = placed_holding(clock, at, grants);
        let roles = vec![
            role_entry("11", "Owner", Place::OWNER, &Grant::ALL),
            role_entry("12", "Admin", ADMIN_PLACE, &Grant::ALL),
            role_entry("14", "Helpers", Place::at(ADMIN_PLACE.position() + 1), &[Grant::StartVoice]),
            role_entry("15", "Greeters", Place::at(ADMIN_PLACE.position() + 2), &[Grant::ManageMembers]),
            default_role_entry("13", "Member", Place::BOTTOM, &[]),
        ];
        tell(&mut window, clock, owls_id, place::Message::Server(place::ServerMessage::RolesListed(Ok(roles))));
        (window, owls_id)
    }

    /// Each choice's role name, none for no role, and whether it is the one taken.
    fn offered(window: &Window, inviting: &Inviting) -> Option<Vec<(Option<String>, bool)>> {
        inviting.role_options(window.open().unwrap()).map(|options| {
            options.into_iter().map(|option| (option.role.map(|role| role.name.to_string()), option.chosen)).collect()
        })
    }

    #[test]
    fn the_role_row_offers_no_role_then_each_role_the_asker_may_give_and_nothing_without_manage_roles() {
        use proto::rules::{Grant, Grants, Place};
        let clock = Clock(Instant::now());
        let names = |offered: Option<Vec<(Option<String>, bool)>>| {
            offered.map(|options| options.into_iter().map(|(name, _)| name).collect::<Vec<_>>())
        };
        let given = |names: &[&str]| {
            Some(std::iter::once(None).chain(names.iter().map(|name| Some((*name).to_string()))).collect::<Vec<_>>())
        };
        let ask = |at: Place, grants: Grants| {
            let (window, _) = with_roles(&clock, at, grants);
            let held = Inviting::open(harness::channel_id("general")).0;
            (names(offered(&window, &held)), offered(&window, &held).map(|options| options[0].1))
        };
        let every: Grants = Grant::ALL.into_iter().collect();
        assert_eq!(ask(Place::OWNER, every).0, given(&["Admin", "Helpers", "Greeters"]), "never the default role");
        assert_eq!(ask(Place::OWNER, every).1, Some(true), "no role is the one taken at first");
        let below = ask(crate::harness::ADMIN_PLACE, every);
        assert_eq!(below.0, given(&["Helpers", "Greeters"]), "Admin is not below them");
        let lacking: Grants = [Grant::InviteMember, Grant::ManageRoles, Grant::StartVoice].into_iter().collect();
        assert_eq!(
            ask(crate::harness::ADMIN_PLACE, lacking).0,
            given(&["Helpers"]),
            "a role holding a word they lack is not theirs to give"
        );
        let plain: Grants = [Grant::InviteMember].into_iter().collect();
        assert_eq!(ask(crate::harness::ADMIN_PLACE, plain).0, None, "someone who may invite but not give roles");
        assert_eq!(ask(Place::OWNER, plain).0, None, "nor the owner's place, without the word");
    }
}
