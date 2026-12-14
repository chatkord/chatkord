//! What the channel window's Permissions tab and the create dialog share of who may see or write in a channel: one
//! role's or member's choice, the asker's standing that decides which choices are offered, and the switch and who-list
//! the create dialog draws. A choice that would leave the asker unable to see the channel is never offered, as the
//! server would refuse it.

use crate::people::colour_of;
use crate::picker::Cursor;
use crate::place::{Access, Directory, Whom};
use crate::roles::{RoleKind, RoleList};
use proto::rules::{Colour, Grant, Grants, Leaning, Overwrite, Place, resolve};
use terms::{MemberId, RoleId};
use words::{Phrase, Sentence};

/// One role's or member's choice for one word in one channel; a word inherited is no mark.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Mark {
    /// Whose choice it is.
    pub whom: Whom,
    /// The word.
    pub word: Grant,
    /// Allowed or denied.
    pub state: Overwrite,
}

impl Mark {
    /// The mark `told` lists; none for one naming no one, a word this build does not know or no state, a server not
    /// keeping the protocol.
    pub(crate) fn read(told: &proto::chatkord_v1::ChannelOverwrite) -> Option<Mark> {
        use proto::chatkord_v1::channel_overwrite::Whom as Told;
        let whom = match told.whom.as_ref()? {
            Told::RoleId(role) => Whom::Role(RoleId::parse(role)?),
            Told::UserId(user) => Whom::Member(MemberId::parse(user)?),
        };
        let word = Grant::of_word(&told.word)?;
        let state = Overwrite::asked(told.state).ok()??;
        Some(Mark { whom, word, state })
    }
}

/// Who asks: what the lockout rule and the place rule read of this account.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Asker<'a> {
    /// This account's id; none until it signs in.
    pub(crate) me: Option<&'a MemberId>,
    /// The roles it holds, the default one among them, as the members list says.
    pub(crate) roles: &'a [RoleId],
    /// Where it stands in the roles' order.
    pub(crate) place: Place,
    /// The words its roles give it, before any channel's overwrites.
    pub(crate) base: Grants,
}

impl Asker<'_> {
    /// Whether it owns the server, which every word in every channel follows.
    fn owner(&self) -> bool {
        self.place.is_owner()
    }
}

/// What the tab and the create dialog read of the place: its roles, its members and who asks.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Context<'a> {
    pub(crate) roles: &'a RoleList,
    pub(crate) directory: &'a Directory,
    pub(crate) asker: Asker<'a>,
}

impl Context<'_> {
    /// The channel's overwrites `marks` as the asker meets them, one layer each.
    fn leaning(&self, marks: &[Mark]) -> Leaning {
        let default = self.roles.default_role().map(|role| Whom::Role(role.id.clone()));
        let me = self.asker.me.map(|me| Whom::Member(me.clone()));
        let mut leaning = Leaning::default();
        for mark in marks {
            let layer = if Some(&mark.whom) == default.as_ref() {
                &mut leaning.default
            } else if Some(&mark.whom) == me.as_ref() {
                &mut leaning.member
            } else if matches!(&mark.whom, Whom::Role(role) if self.asker.roles.contains(role)) {
                &mut leaning.roles
            } else {
                continue;
            };
            *layer = layer.with(mark.word, mark.state);
        }
        leaning
    }

    /// Whether the asker sees the channel under `marks`.
    fn sees(&self, marks: &[Mark]) -> bool {
        resolve(self.asker.owner(), self.asker.base, self.leaning(marks)).holds(Grant::ChannelRead)
    }

    /// Whether changing `now` to `after` would leave the asker, not the owner, unable to see the channel: the server
    /// refuses such a change.
    pub(crate) fn locks_out(&self, now: &[Mark], after: &[Mark]) -> bool {
        !self.asker.owner() && self.sees(now) && !self.sees(after)
    }

    /// Where a member stands in the roles' order, by the roles the members list says they hold.
    fn place_of(&self, user_id: &MemberId) -> Place {
        self.directory.person(user_id).map_or(Place::BOTTOM, |person| self.roles.place_of(&person.roles))
    }

    /// Whether the asker may not change `whom`'s choices: a role at or above its place, or a member there, other than
    /// itself; the default role never is.
    pub(crate) fn locked(&self, whom: &Whom) -> bool {
        match whom {
            Whom::Role(role) => self.roles.role(role).is_some_and(|role| match role.kind {
                RoleKind::Default => false,
                RoleKind::Owner | RoleKind::Made => !self.asker.place.outranks(role.place),
            }),
            Whom::Member(member) => Some(member) != self.asker.me && !self.asker.place.outranks(self.place_of(member)),
        }
    }

    /// How `whom` is named and shown: "You" for the asker.
    pub(crate) fn shown(&self, whom: &Whom) -> (Shown, Look) {
        match whom {
            Whom::Role(role) => {
                let role = self.roles.role(role);
                let name = role.map_or_else(String::new, |role| role.name.clone());
                (Shown::Name(name), Look::Role(role.and_then(|role| role.colour)))
            }
            Whom::Member(member) => {
                let person = self.directory.person(member);
                let look = Look::Person(
                    colour_of(member, person.and_then(|person| person.colour)),
                    person.and_then(|person| person.picture),
                );
                if Some(member) == self.asker.me {
                    (Shown::You, look)
                } else {
                    (Shown::Name(person.map_or_else(|| member.as_str().to_owned(), |person| person.name.clone())), look)
                }
            }
        }
    }

    /// The roles and members the asker may add to a list that does not hold them yet (`listed` says which it holds):
    /// the roles made below its place, in their order, then the members below it whose name holds `query`, by name.
    pub(crate) fn add_menu(&self, listed: impl Fn(&Whom) -> bool, query: &str) -> AddMenu {
        let place = self.asker.place;
        let roles: Vec<Offer> = self
            .roles
            .roles()
            .iter()
            .filter(|role| role.kind == RoleKind::Made && place.outranks(role.place))
            .map(|role| Whom::Role(role.id.clone()))
            .filter(|whom| !listed(whom))
            .map(|whom| self.offer(whom))
            .collect();
        let query = query.trim().to_lowercase();
        let mut members: Vec<Offer> = self
            .directory
            .people()
            .filter(|(user_id, person)| {
                Some(*user_id) != self.asker.me
                    && place.outranks(self.roles.place_of(&person.roles))
                    && (query.is_empty() || person.name.to_lowercase().contains(&query))
            })
            .map(|(user_id, _)| Whom::Member(user_id.clone()))
            .filter(|whom| !listed(whom))
            .map(|whom| self.offer(whom))
            .collect();
        members.sort_by_cached_key(|offer| match &offer.name {
            Shown::Name(name) => name.to_lowercase(),
            Shown::You => String::new(),
        });
        let said =
            if query.is_empty() { Sentence::Phrase(Phrase::EveryMemberListed) } else { Sentence::NoOneMatches(query) };
        let none = members.is_empty().then_some(said);
        AddMenu { roles, members, none, active: None }
    }

    fn offer(&self, whom: Whom) -> Offer {
        let (name, look) = self.shown(&whom);
        Offer { whom, name, look }
    }
}

/// How a role or member is named in a list.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Shown {
    /// This account: "You".
    You,
    /// By the name the server gave the role, or the member's name others see.
    Name(String),
}

/// How a role or member is marked beside its name.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Look {
    /// A role's colour dot; none for a role with no colour.
    Role(Option<Colour>),
    /// A member's avatar: their picture where they chose one, else their initials in their colour.
    Person(design::PersonColour, Option<proto::files::FileId>),
}

/// A role or member the add menu offers.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Offer {
    /// Who it adds.
    pub whom: Whom,
    /// How it is named.
    pub name: Shown,
    /// How it is marked.
    pub look: Look,
}

/// The menu that adds a role or a member to a list.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AddMenu {
    /// The roles it offers, in their order.
    pub roles: Vec<Offer>,
    /// The members it offers, by name, as the search finds them.
    pub members: Vec<Offer>,
    /// What it says in place of members when it offers none.
    pub none: Option<Sentence>,
    /// The option the keys have reached, counting the roles and then the members; none while it offers nothing.
    pub active: Option<usize>,
}

impl AddMenu {
    /// How many options it offers.
    #[must_use]
    pub fn rows(&self) -> usize {
        self.roles.len() + self.members.len()
    }

    /// The option at `index`, counting the roles and then the members.
    #[must_use]
    pub fn offer(&self, index: usize) -> Option<&Offer> {
        self.roles.iter().chain(&self.members).nth(index)
    }

    /// The menu with the option `cursor` is at active.
    #[must_use]
    pub(crate) fn at(mut self, cursor: Cursor) -> AddMenu {
        self.active = cursor.active(self.rows());
        self
    }
}

/// Whether a row of a who-list may be taken off it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Removal {
    /// Its × takes it off.
    Offered,
    /// It stays: this account in the create dialog, which the server lets in with the channel.
    Fixed,
    /// It stays: taking it off would leave this account unable to see the channel (said by
    /// [`Phrase::WouldNotSee`]).
    LocksOut,
}

/// A role or member let in by an access.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Listed {
    /// Who it is.
    pub whom: Whom,
    /// How it is named.
    pub name: Shown,
    /// How it is marked.
    pub look: Look,
    /// Whether it may be taken off.
    pub removal: Removal,
}

/// A switch of who sees a channel or writes in it, and who it lets in.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AccessView {
    /// Private or Read-only.
    pub access: Access,
    /// The switch.
    pub on: Switch,
    /// Who it lets in, in order: this account first where listed, then the roles in their order, then the members.
    pub listed: Vec<Listed>,
    /// The add menu, while it is open.
    pub adding: Option<AddMenu>,
}

/// A switch's state.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Switch {
    /// Off.
    #[default]
    Off,
    /// On.
    On,
}

impl Switch {
    /// The other one.
    #[must_use]
    pub const fn toggled(self) -> Switch {
        match self {
            Switch::Off => Switch::On,
            Switch::On => Switch::Off,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::harness::ADA;
    use crate::harness::{ADMIN_PLACE, Clock, default_role_entry, member, placed_holding, role_entry, role_id, tell};
    use crate::picker::Move;
    use crate::place::{self, Named, PeopleMessage, PeoplePage};
    use crate::{PlaceId, WindowMessage};
    use std::time::Instant;

    const OWNER: &str = "1";
    const ADMIN: &str = "2";
    const MODS: &str = "3";
    const MEMBER: &str = "4";

    /// Ada, an admin (not the owner) managing the channels and roles; grace holds Moderators, Bo only the default role.
    fn signed_in(clock: &Clock) -> (crate::Window, PlaceId) {
        let words = Grants::from_words(&["MANAGE_CHANNEL", "MANAGE_ROLES", "CHANNEL_READ", "SEND_MESSAGE"]);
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
        (window, owls)
    }

    #[test]
    fn the_create_dialog_lists_this_account_first_and_fixed() {
        let clock = Clock(Instant::now());
        let (mut window, owls) = signed_in(&clock);
        window.update(WindowMessage::CreateChannel(owls), clock.at());
        let making = |message| WindowMessage::Dialog(crate::DialogMessage::Making(message));
        window.update(making(crate::MakingMessage::Switch(Access::Private)), clock.at());
        window.update(making(crate::MakingMessage::Allow(Access::Private, Whom::Role(role_id(MODS)))), clock.at());
        window.update(making(crate::MakingMessage::Adding(Access::Private)), clock.at());
        let Some(crate::Asking::MakeChannel(making)) = window.dialog().map(crate::Dialog::asking) else {
            panic!("not making")
        };
        let view = window.open().unwrap().making_access(making, Access::Private).expect("offered");
        let rows: Vec<(Shown, Removal)> = view.listed.iter().map(|row| (row.name.clone(), row.removal)).collect();
        assert_eq!(rows, [(Shown::You, Removal::Fixed), (Shown::Name("Moderators".into()), Removal::Offered)]);
        let menu = view.adding.expect("the add menu");
        let offered: Vec<Shown> = menu.roles.iter().chain(&menu.members).map(|offer| offer.name.clone()).collect();
        assert_eq!(
            offered,
            [Shown::Name("bo".into()), Shown::Name("grace".into())],
            "no role left below Ada that is not listed; the members below her, by name"
        );
        assert!(window.open().unwrap().making_access(making, Access::ReadOnly).is_some(), "a text channel's");
    }

    #[test]
    fn the_create_dialogs_add_menu_opens_on_its_first_option_and_moves_by_the_keys() {
        let clock = Clock(Instant::now());
        let (mut window, owls) = signed_in(&clock);
        window.update(WindowMessage::CreateChannel(owls), clock.at());
        let making = |message| WindowMessage::Dialog(crate::DialogMessage::Making(message));
        window.update(making(crate::MakingMessage::Switch(Access::Private)), clock.at());
        window.update(making(crate::MakingMessage::Adding(Access::Private)), clock.at());
        let active = |window: &crate::Window| {
            let Some(crate::Asking::MakeChannel(making)) = window.dialog().map(crate::Dialog::asking) else {
                panic!("not making")
            };
            let view = window.open().unwrap().making_access(making, Access::Private).expect("offered");
            let menu = view.adding.expect("the add menu");
            (menu.active, menu.rows())
        };
        let (first, rows) = active(&window);
        assert_eq!((first, rows >= 2), (Some(0), true));
        window.update(making(crate::MakingMessage::Move(Move::PageNext, rows)), clock.at());
        assert_eq!(active(&window).0, Some(0), "a page past the last option wraps to the first");
        window.update(making(crate::MakingMessage::Move(Move::Previous, rows)), clock.at());
        assert_eq!(active(&window).0, Some(rows - 1));
        window.update(making(crate::MakingMessage::Query("g".into())), clock.at());
        assert_eq!(active(&window).0, Some(0), "a new search starts on the first again");
    }
}
