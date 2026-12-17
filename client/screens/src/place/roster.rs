//! The members column: every member's line, those online first, each with their picture only in and around the
//! column's view, so a server of thousands fetches and holds a screenful of pictures. Every line's height is a token's,
//! so where each stands is arithmetic.

use super::*;
use design::{AvatarSize, RowDensity, Space, TypeStyle};
use proto::status::Shown;

/// The room above the column's first line.
pub const ROSTER_TOP: f32 = Space::Xs.px();
/// The room below its last line.
pub const ROSTER_BOTTOM: f32 = Space::L.px();
/// The room either side of its lines.
pub const ROSTER_SIDE: f32 = Space::S.px();
/// The room between two lines, and between a line and a space standing for others: none, each line holding its own.
pub const ROSTER_SPACING: f32 = 0.0;
/// The room above a group's heading's words.
pub const ROSTER_HEADING_ABOVE: f32 = Space::M.px();
/// The room below them.
pub const ROSTER_HEADING_BELOW: f32 = Space::Xs.px();
/// A group's heading, as tall as its words in [`TypeStyle::MemberHeading`] and the room round them.
pub const ROSTER_HEADING: f32 = ROSTER_HEADING_ABOVE + TypeStyle::MemberHeading.line_height() + ROSTER_HEADING_BELOW;
/// A member's line, which holds their [`ROSTER_BUTTON`] centred.
pub const ROSTER_ROW: f32 = RowDensity::Roomy.px();
/// A member's row within their line, which the pointer's hover and their open popover fill: their picture with the
/// room above and below it.
pub const ROSTER_BUTTON: f32 = AvatarSize::M.px() + 2.0 * Space::Xs.px();

/// The viewport's height until the column says it: tall, so the first screen is whole on any monitor.
const FIRST_VIEWPORT: f32 = 2400.0;

/// Pixels above and below the view whose members' pictures are shown, so a scroll finds them there.
const PICTURED_AROUND: f32 = 600.0;

/// What a heading takes of the column, with the room under it.
const HEADING_PITCH: f32 = ROSTER_HEADING + ROSTER_SPACING;
/// What a member's row takes of the column, with the room under it.
const ROW_PITCH: f32 = ROSTER_ROW + ROSTER_SPACING;

/// The column's two groups, in the order it shows them.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RosterGroup {
    /// Shown online, away or not to be disturbed.
    Online,
    /// Shown offline: signed in nowhere, or invisible.
    Offline,
}

/// A member as the members column lists them.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RosterRow<'a> {
    /// Their id at the server.
    pub user_id: &'a MemberId,
    /// The name others see.
    pub name: &'a str,
    /// The colour they are shown in: the one they picked, else their id's.
    pub colour: design::PersonColour,
    /// How they are shown, as the server last told it.
    pub presence: Shown,
    /// The picture they chose, which the view asks the host for, their initials until it holds it; none for one who
    /// chose none, or whose line is far from the view.
    pub picture: Option<proto::files::FileId>,
    /// The colour their name is set in: the highest role they hold that has one, the default role's else.
    pub role_colour: Option<proto::rules::Colour>,
    /// They hold the owner role, which the column marks with a crown.
    pub owner: bool,
    /// Their row is drawn faint: they are shown offline and are not the account itself.
    pub faint: bool,
}

/// One line of the column.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RosterLine<'a> {
    /// A group's heading, [`ROSTER_HEADING`] tall, with how many members the group holds.
    Heading(RosterGroup, usize),
    /// A member's row, [`ROSTER_ROW`] tall.
    Member(RosterRow<'a>),
}

/// The lines of the members column: who is online, then who is not, each by name, a heading over each group that
/// has anyone.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Roster<'a> {
    /// Every line, in order.
    pub lines: Vec<RosterLine<'a>>,
}

/// Where the members column is scrolled, as it last said.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct RosterScroll {
    /// How far its top is scrolled past, in pixels.
    offset: f32,
    /// How tall it shows.
    viewport: f32,
}

impl Default for RosterScroll {
    fn default() -> RosterScroll {
        RosterScroll { offset: 0.0, viewport: FIRST_VIEWPORT }
    }
}

/// What the members column says of itself.
#[derive(Clone, Copy, Debug)]
pub enum RosterMessage {
    /// It was scrolled or resized.
    Scrolled {
        /// How far its top is scrolled past, in pixels.
        offset: f32,
        /// How tall it shows.
        viewport: f32,
    },
}

/// A line of the column, by what it shows.
#[derive(Clone, Copy)]
enum Line<'a> {
    Heading(RosterGroup, usize),
    Member(&'a MemberId),
}

/// The column's lines, as the sizes of its groups say them: a heading over each group with anyone, then its rows.
struct Lines<'a> {
    groups: [(RosterGroup, &'a [MemberId]); 2],
}

impl<'a> Lines<'a> {
    fn shown(&self) -> impl Iterator<Item = (RosterGroup, &'a [MemberId])> + '_ {
        self.groups.iter().copied().filter(|(_, members)| !members.is_empty())
    }

    fn count(&self) -> usize {
        self.shown().map(|(_, members)| 1 + members.len()).sum()
    }

    /// The line at `y` from the top of the first, with the room under it; past the last, the count.
    fn at(&self, y: f32) -> usize {
        let (mut top, mut line) = (0.0, 0);
        for (_, members) in self.shown() {
            if y < top + HEADING_PITCH {
                return line;
            }
            top += HEADING_PITCH;
            line += 1;
            let rows = members.len() as f32 * ROW_PITCH;
            if y < top + rows {
                #[expect(
                    clippy::cast_possible_truncation,
                    clippy::cast_sign_loss,
                    reason = "a row of the group, past its top"
                )]
                let row = ((y - top) / ROW_PITCH) as usize;
                return line + row.min(members.len().saturating_sub(1));
            }
            top += rows;
            line += members.len();
        }
        line
    }

    /// Line `line`, past the last none.
    fn line(&self, line: usize) -> Option<Line<'a>> {
        let mut left = line;
        for (group, members) in self.shown() {
            if left == 0 {
                return Some(Line::Heading(group, members.len()));
            }
            left -= 1;
            if let Some(member) = members.get(left) {
                return Some(Line::Member(member));
            }
            left -= members.len();
        }
        None
    }

    /// The lines `first..end` in and around the view at `scroll`, whose pictures show.
    fn pictured(&self, scroll: RosterScroll) -> std::ops::Range<usize> {
        let count = self.count();
        let top = scroll.offset - ROSTER_TOP;
        let first = self.at(top - PICTURED_AROUND).min(count);
        let end = (self.at(top + scroll.viewport + PICTURED_AROUND) + 1).clamp(first, count);
        first..end
    }
}

impl Place {
    /// The column's lines: every member known, those online first.
    fn lines(&self) -> Lines<'_> {
        let (online, offline) = self.directory.groups();
        Lines { groups: [(RosterGroup::Online, online), (RosterGroup::Offline, offline)] }
    }

    /// The members column: every member known, shown online (online, away or not to be disturbed) then offline, each
    /// in the order the directory keeps them by name, with their picture while their line is in or near the view.
    /// The status is the server's fact: someone in a voice room shows in that room, and an invisible one stays offline
    /// here.
    pub fn roster(&self) -> Roster<'_> {
        let lines = self.lines();
        let pictured = lines.pictured(self.roster_scroll);
        let built = (0..lines.count()).filter_map(|line| match lines.line(line)? {
            Line::Heading(group, members) => Some(RosterLine::Heading(group, members)),
            Line::Member(user_id) => {
                let row = self.roster_row(user_id)?;
                Some(RosterLine::Member(if pictured.contains(&line) {
                    row
                } else {
                    RosterRow { picture: None, ..row }
                }))
            }
        });
        Roster { lines: built.collect() }
    }

    /// The member the conversation `open` shows is with; none for a channel's or a thread's, or someone gone.
    pub fn conversation_member(&self, open: &Discussion) -> Option<&MemberId> {
        let Owner::Conversation(id) = &open.owner else { return None };
        match &self.conversation(id)?.with {
            With::Member(user_id) => Some(user_id),
            With::Gone { .. } => None,
        }
    }

    /// The people of the conversation `open` shows, as the members column lists them: the other member and the
    /// account, online then offline, each group in the column's order and under its heading; one the directory does
    /// not know is not listed.
    pub fn conversation_roster(&self, open: &Discussion) -> Roster<'_> {
        let people = [self.conversation_member(open), self.me()];
        let listed = |user_id: &&MemberId| people.contains(&Some(*user_id));
        let (online, offline) = self.directory.groups();
        let mut lines = Vec::new();
        for (group, members) in [(RosterGroup::Online, online), (RosterGroup::Offline, offline)] {
            let rows: Vec<RosterRow<'_>> =
                members.iter().filter(listed).filter_map(|user_id| self.roster_row(user_id)).collect();
            if !rows.is_empty() {
                lines.push(RosterLine::Heading(group, rows.len()));
                lines.extend(rows.into_iter().map(RosterLine::Member));
            }
        }
        Roster { lines }
    }

    /// `user_id`'s row of the column, while the directory knows them.
    fn roster_row<'a>(&'a self, user_id: &'a MemberId) -> Option<RosterRow<'a>> {
        let named = self.directory.person(user_id)?;
        let presence = self.directory.presence(user_id);
        Some(RosterRow {
            user_id,
            name: &named.name,
            colour: colour_of(user_id, named.colour),
            presence,
            picture: self.picture_of(user_id),
            role_colour: self.role_list().name_colour(&named.roles),
            owner: self.role_list().owns(&named.roles),
            faint: presence == Shown::Offline && self.me() != Some(user_id),
        })
    }

    /// Whether `user_id` holds the owner role.
    pub fn owns(&self, user_id: &MemberId) -> bool {
        self.directory.person(user_id).is_some_and(|named| self.role_list().owns(&named.roles))
    }

    /// What the members column says of itself.
    pub(super) fn on_roster(&mut self, message: RosterMessage) -> Vec<Ask> {
        match message {
            RosterMessage::Scrolled { offset, viewport } => {
                self.roster_scroll = RosterScroll { offset: offset.max(0.0), viewport: viewport.max(0.0) };
                Vec::new()
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::harness::ADA;
    use crate::harness::{Clock, member, tell};
    use crate::place;
    use proto::files::FileId;
    use std::time::Instant;

    const MEMBERS: usize = 5_000;
    const ONLINE: usize = 2_000;

    fn picture(at: usize) -> FileId {
        let mut bytes = [0u8; FileId::LEN];
        bytes[..8].copy_from_slice(&(at as u64 + 1).to_le_bytes());
        FileId::from_bytes(bytes)
    }

    fn crowd() -> PeoplePage {
        let entries = (0..MEMBERS)
            .map(|at| {
                let id = format!("m{at:04}");
                let named = Named { name: id.clone(), colour: None, roles: Vec::new(), picture: Some(picture(at)) };
                (member(&id), named, (if at < ONLINE { Shown::Online } else { Shown::Offline }).into())
            })
            .collect();
        PeoplePage { entries, next: None, presence: 1 }
    }

    fn members(roster: &Roster<'_>) -> Vec<String> {
        roster
            .lines
            .iter()
            .filter_map(|line| match line {
                RosterLine::Member(row) => Some(row.name.to_owned()),
                RosterLine::Heading(..) => None,
            })
            .collect()
    }

    fn scrolled(offset: f32) -> place::Message {
        place::Message::Roster(RosterMessage::Scrolled { offset, viewport: 800.0 })
    }

    fn pictured(roster: &Roster<'_>) -> Vec<String> {
        roster
            .lines
            .iter()
            .filter_map(|line| match line {
                RosterLine::Member(row) if row.picture.is_some() => Some(row.name.to_owned()),
                RosterLine::Member(_) | RosterLine::Heading(..) => None,
            })
            .collect()
    }

    #[test]
    fn a_roster_of_thousands_lists_everyone_and_pictures_only_those_round_the_view() {
        let clock = Clock(Instant::now());
        let (mut window, owls) = crate::harness::holding(&clock, proto::rules::Grants::default());
        tell(&mut window, &clock, owls, place::Message::People(PeopleMessage::Page(Ok(crowd()))));
        let roster = window.open().unwrap().roster();
        assert_eq!(members(&roster).len(), MEMBERS, "every member has a line");
        let end = ROSTER_TOP + 2.0 * HEADING_PITCH + MEMBERS as f32 * ROW_PITCH + ROSTER_BOTTOM - 800.0;
        for offset in [0.0, 30_000.0, 88_000.0, end] {
            tell(&mut window, &clock, owls, scrolled(offset));
            let roster = window.open().unwrap().roster();
            let rows = (800.0 + 2.0 * PICTURED_AROUND) / ROW_PITCH;
            let shown = pictured(&roster).len() as f32;
            assert!(shown > 0.0 && shown < rows + 3.0, "at {offset}: {shown} pictures");
        }
    }

    #[test]
    fn the_owner_is_who_holds_the_owner_role() {
        let clock = Clock(Instant::now());
        let (mut window, owls) = crate::harness::holding(&clock, proto::rules::Grants::default());
        crate::harness::roles_listed(&mut window, &clock, owls);
        let named = |roles: Vec<terms::RoleId>| Named { name: "n".into(), colour: None, roles, picture: None };
        let entries = vec![
            (member(ADA), named(vec![crate::harness::role_id(crate::harness::OWNER_ROLE)]), Shown::Online.into()),
            (member("bo"), named(vec![crate::harness::role_id(crate::harness::ADMIN_ROLE)]), Shown::Online.into()),
        ];
        let page = PeoplePage { entries, next: None, presence: 1 };
        tell(&mut window, &clock, owls, place::Message::People(PeopleMessage::Page(Ok(page))));
        let place = window.open().unwrap();
        assert!(place.owns(&member(ADA)) && !place.owns(&member("bo")) && !place.owns(&member("nobody")));
        let owners: Vec<_> = place
            .roster()
            .lines
            .iter()
            .filter_map(|line| match line {
                RosterLine::Member(row) => Some((row.user_id.as_str().to_owned(), row.owner)),
                RosterLine::Heading(..) => None,
            })
            .collect();
        assert_eq!(owners, [(ADA.to_owned(), true), ("bo".to_owned(), false)]);
    }

    #[test]
    fn an_offline_members_row_is_faint_but_the_accounts_own_never() {
        let clock = Clock(Instant::now());
        let (mut window, owls) = crate::harness::holding(&clock, proto::rules::Grants::default());
        let me = window.open().unwrap().me().cloned().unwrap();
        let named = |name: &str| Named { name: name.into(), colour: None, roles: Vec::new(), picture: None };
        let entries = vec![
            (me.clone(), named("me"), Shown::Offline.into()),
            (member("bo"), named("bo"), Shown::Online.into()),
            (member("mira"), named("mira"), Shown::Offline.into()),
            (member("zed"), named("zed"), Shown::Away.into()),
        ];
        let page = PeoplePage { entries, next: None, presence: 1 };
        tell(&mut window, &clock, owls, place::Message::People(PeopleMessage::Page(Ok(page))));
        let faint: Vec<_> = window
            .open()
            .unwrap()
            .roster()
            .lines
            .iter()
            .filter_map(|line| match line {
                RosterLine::Member(row) => Some((row.name.to_owned(), row.faint)),
                RosterLine::Heading(..) => None,
            })
            .collect();
        let want =
            [("bo", false), ("zed", false), ("me", false), ("mira", true)].map(|(name, faint)| (name.into(), faint));
        assert_eq!(faint, want, "only another offline member is faint, the account offline among them");
    }

    #[test]
    fn the_pictures_are_those_at_the_offset_under_their_heading() {
        let clock = Clock(Instant::now());
        let (mut window, owls) = crate::harness::holding(&clock, proto::rules::Grants::default());
        tell(&mut window, &clock, owls, place::Message::People(PeopleMessage::Page(Ok(crowd()))));
        let top = ROSTER_TOP + HEADING_PITCH + 1_000.0 * ROW_PITCH;
        tell(&mut window, &clock, owls, scrolled(top));
        let roster = window.open().unwrap().roster();
        let names = pictured(&roster);
        assert!(names.contains(&"m1000".to_owned()) && names.contains(&"m1010".to_owned()), "{names:?}");
        assert!(!names.contains(&"m0900".to_owned()) && !names.contains(&"m1100".to_owned()), "{names:?}");
        let offline = ROSTER_TOP + 2.0 * HEADING_PITCH + ONLINE as f32 * ROW_PITCH;
        assert_eq!(
            roster.lines.get(ONLINE + 1),
            Some(&RosterLine::Heading(RosterGroup::Offline, MEMBERS - ONLINE)),
            "the offline heading after the online group"
        );
        tell(&mut window, &clock, owls, scrolled(offline - 200.0));
        let names = pictured(&window.open().unwrap().roster());
        assert!(names.contains(&format!("m{ONLINE:04}")), "the first offline member near the view: {names:?}");
    }
}
