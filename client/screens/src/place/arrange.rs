//! The channel list's order as a person changes it: the rows the side pane draws (a folded category keeps only what is
//! open), a row dragged or moved by a key read as the move the server takes, shown at once and put back when refused,
//! and a move refused because the list changed asked once more over the list read again.

use super::*;
use crate::order::Moved;
use design::{
    BUTTON_TINY_HEIGHT, FOLDED_CHANNEL_MARGIN_TOP, FOLDED_FACE, FOLDED_FACES, FOLDED_ROW_PAD_Y, LIST_HEADING_ABOVE,
    LIST_ROW_GAP, PANE_RULE_HEIGHT, PANE_SEAT_GAP, RowDensity, SEAT_ROW_HEIGHT, SMALL_TARGET,
};

/// A row of the channel list, as a drag and a menu name it.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum ListKey {
    /// A category's header.
    Category(CategoryId),
    /// A channel, of either kind.
    Channel(ChannelId),
}

impl ListKey {
    /// The key as a view carries it, opaque: the kind of row, then its id.
    pub fn spelled(&self) -> String {
        match self {
            Self::Category(id) => format!("category:{}", id.as_str()),
            Self::Channel(id) => format!("channel:{}", id.as_str()),
        }
    }

    /// The key a view's `spelled` one names; none for any other text.
    pub fn parse(spelled: &str) -> Option<Self> {
        if let Some(id) = spelled.strip_prefix("category:") {
            return CategoryId::parse(id).map(Self::Category);
        }
        ChannelId::parse(spelled.strip_prefix("channel:")?).map(Self::Channel)
    }
}

/// What a channel asks of whoever reads the channel list.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Asks {
    /// Unread messages it is not muted for, and is not the open one.
    pub unread: bool,
    /// The messages that mention the account; a mute does not hide them.
    pub mentions: u32,
    /// It is muted.
    pub muted: bool,
}

/// A voice channel's members against its limit.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct VoiceCount {
    /// How many are in its room.
    pub users: usize,
    /// The most its room holds.
    pub limit: u32,
}

/// How tall a row of the side pane's list draws, and what it asks of whoever reads it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PaneStand {
    /// The row with the room above it and the people listed under it, in logical pixels.
    pub height: f32,
    /// What the channel it lists asks; none for a heading or the threads row.
    pub asks: Option<Asks>,
}

/// A move of the list as the server takes it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ListMove {
    /// A channel into a category (or into none, at the top), just before a channel there or last.
    Channel {
        /// The channel moved.
        id: ChannelId,
        /// The category it goes in; none for the channels in no category.
        category: Option<CategoryId>,
        /// The channel it goes just before; none for last.
        before: Option<ChannelId>,
    },
    /// A category just before another, or last.
    Category {
        /// The category moved.
        id: CategoryId,
        /// The category it goes just before; none for last.
        before: Option<CategoryId>,
    },
}

/// Whether a category shows its channels in the side pane, as this device keeps it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Fold {
    /// Its channels show under it.
    #[default]
    Open,
    /// Only the channel open and the call this account is in show under it.
    Folded,
}

/// The people of a folded category's voice channels, as the faces its row draws.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Faces {
    /// What it stands under: the folded category's heading, with everyone in its voice channels; or the channel this
    /// window's call is in, which the folded category keeps shown, with its own people.
    pub of: ListKey,
    /// The first of them in the seats' order, each once, at most [`FOLDED_FACES`].
    pub people: Vec<Tile>,
    /// How many more there are.
    pub more: u32,
}

/// A row of the side pane's channel list.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PaneRow<'a> {
    /// A category's header, folded or open; one holding no channel shows only to whoever manages the channels.
    Category(&'a Category, Fold),
    /// A text channel, and who sees it.
    Text(&'a TextChannel, Sight),
    /// A link channel, and who sees it: it opens its address and is never open, unread or muted.
    Link(&'a LinkChannel, Sight),
    /// A voice channel, who sees it, and whether its people are listed under it: not while its category is folded,
    /// which shows them as [`PaneRow::Faces`].
    Voice(&'a Channel, Sight, Fold),
    /// A folded category's people as faces, once there is anyone in its voice channels.
    Faces(Faces),
}

impl PaneRow<'_> {
    /// The row's key, as a drag and a menu name it; none for a row that is never dragged.
    pub fn key(&self) -> Option<ListKey> {
        match self {
            PaneRow::Category(category, _) => Some(ListKey::Category(category.id.clone())),
            PaneRow::Text(channel, _) => Some(ListKey::Channel(channel.id.clone())),
            PaneRow::Voice(channel, ..) => Some(ListKey::Channel(channel.id.clone())),
            PaneRow::Link(channel, _) => Some(ListKey::Channel(channel.id.clone())),
            PaneRow::Faces(_) => None,
        }
    }
}

impl ListEntry<'_> {
    /// The row's key, as a drag and a menu name it.
    pub fn key(&self) -> ListKey {
        match self {
            ListEntry::Category(category) => ListKey::Category(category.id.clone()),
            ListEntry::Text(channel) => ListKey::Channel(channel.id.clone()),
            ListEntry::Voice(channel) => ListKey::Channel(channel.id.clone()),
            ListEntry::Link(channel) => ListKey::Channel(channel.id.clone()),
        }
    }
}

impl ChannelList {
    /// The category the channel `id` is in as listed, none inside when it is in none; none for a channel not listed, or
    /// one whose category the list does not hold.
    pub(crate) fn category_of(&self, id: &ChannelId) -> Option<Option<CategoryId>> {
        self.find(id)?;
        let Some(category) = &self.placed.get(id)?.category else { return Some(None) };
        self.categories.iter().any(|listed| listed.id == *category).then(|| Some(category.clone()))
    }

    /// The channels of one category, or of those in none, in their order: each as [`ChannelList::category_of`] places
    /// it.
    pub(super) fn group(&self, category: &Option<CategoryId>) -> Vec<ChannelId> {
        self.in_order()
            .into_iter()
            .filter_map(|entry| match entry {
                ListEntry::Text(channel) => Some(channel.id.clone()),
                ListEntry::Voice(channel) => Some(channel.id.clone()),
                ListEntry::Link(channel) => Some(channel.id.clone()),
                ListEntry::Category(_) => None,
            })
            .filter(|id| self.category_of(id).as_ref() == Some(category))
            .collect()
    }

    /// What `moved` asks of the server, read against this list; none for a move that changes nothing or may not be
    /// made. A channel dropped before a channel goes into that one's category, just before it; before a category's
    /// header or at the end, last in the group above, so a drop just under a folded or empty header lands in it; above
    /// the first header, first in the first category. A category moves only before another header, or last.
    pub fn move_of(&self, moved: &Moved<ListKey>) -> Option<ListMove> {
        match &moved.key {
            ListKey::Channel(id) => {
                self.category_of(id)?;
                let (category, before) = match &moved.before {
                    Some(ListKey::Channel(before)) if before == id => return None,
                    Some(ListKey::Channel(before)) => (self.category_of(before)?, Some(before.clone())),
                    Some(ListKey::Category(header)) => {
                        let at = self.categories.iter().position(|category| category.id == *header)?;
                        match at.checked_sub(1) {
                            Some(above) => (Some(self.categories[above].id.clone()), None),
                            None if self.group(&None).iter().any(|one| one != id) => (None, None),
                            None => {
                                let first = Some(self.categories[0].id.clone());
                                let top = self.group(&first).into_iter().find(|one| one != id);
                                (first, top)
                            }
                        }
                    }
                    None => (Some(self.categories.last()?.id.clone()), None),
                };
                let group = self.group(&category);
                if let Some(at) = group.iter().position(|one| one == id)
                    && group.get(at + 1) == before.as_ref()
                {
                    return None;
                }
                Some(ListMove::Channel { id: id.clone(), category, before })
            }
            ListKey::Category(id) => {
                let at = self.categories.iter().position(|category| category.id == *id)?;
                let before = match &moved.before {
                    Some(ListKey::Category(before)) if before == id => return None,
                    Some(ListKey::Category(before)) => {
                        self.categories.iter().any(|category| category.id == *before).then(|| before.clone())?;
                        Some(before.clone())
                    }
                    Some(ListKey::Channel(_)) => return None,
                    None => None,
                };
                if self.categories.get(at + 1).map(|next| &next.id) == before.as_ref() {
                    return None;
                }
                Some(ListMove::Category { id: id.clone(), before })
            }
        }
    }

    /// Shows `moved` at once, where the server will place it: the moved row alone takes a position between its new
    /// neighbours' own, so the server's `ChannelMoved` or `CategoryMoved` for it, which names its position alone,
    /// lands among positions the server wrote.
    pub(super) fn show(&mut self, moved: &ListMove) {
        match moved {
            ListMove::Channel { id, category, before } => {
                let group: Vec<i64> = self
                    .group(category)
                    .into_iter()
                    .filter(|one| one != id)
                    .map(|one| self.placed.get(&one).map_or(0, |placed| placed.position))
                    .collect();
                let at = before.as_ref().and_then(|before| self.placed.get(before)).map(|placed| placed.position);
                let position = shown_between(&group, at);
                self.placed.insert(id.clone(), Placement { category: category.clone(), position });
            }
            ListMove::Category { id, before } => {
                let others: Vec<i64> =
                    self.categories.iter().filter(|category| category.id != *id).map(|c| c.position).collect();
                let at = before
                    .as_ref()
                    .and_then(|before| self.categories.iter().find(|category| category.id == *before))
                    .map(|category| category.position);
                let position = shown_between(&others, at);
                if let Some(category) = self.categories.iter_mut().find(|category| category.id == *id) {
                    category.position = position;
                }
            }
        }
        self.arrange();
    }
}

/// A position just before `before` among `order` (ascending), or after the last: the midpoint of its neighbours. Only
/// shown until the server's own number for it arrives, so where no number is left between them it may tie.
fn shown_between(order: &[i64], before: Option<i64>) -> i64 {
    match before {
        Some(upper) => match order.iter().copied().filter(|&one| one < upper).max() {
            Some(lower) => lower.midpoint(upper),
            None => upper.saturating_sub(1),
        },
        None => order.iter().copied().max().map_or(0, |last| last.saturating_add(1)),
    }
}

/// A move shown at once, waiting for the server's answer.
#[derive(Debug)]
pub(super) struct Moving {
    moved: Moved<ListKey>,
    /// The list as it was before the move was shown, put back when the server refuses it.
    unmoved: ChannelList,
    tries: Tries,
}

/// Where a move stands with the server.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Tries {
    /// Asked once.
    First,
    /// Refused as the list changed: the list is read again, and the move tried once more over it.
    Listing,
    /// Asked again over the list read again: a second refusal is said.
    Last,
}

/// What the server is asked for `moved`, made against the list at `version`.
fn ask(moved: ListMove, version: u64) -> Ask {
    match moved {
        ListMove::Channel { id, category, before } => {
            ops::move_channel(&id, category.as_ref(), before.as_ref(), version)
        }
        ListMove::Category { id, before } => ops::move_category(&id, before.as_ref(), version),
    }
}

impl Place {
    /// The side pane's rows, in the list's order: each category and its own channels, as of `now` (seconds since the
    /// epoch, which a mute is measured by). A channel shows when it is open, in the call this account is in, or
    /// speaks: it has unread messages or a mention, a muted one only a mention. A folded category keeps only those;
    /// with "Hide muted channels" a muted channel shows only so. A category holding no channel this account sees shows
    /// only to whoever manages the channels.
    pub fn pane_rows(&self, now: Option<i64>) -> Vec<PaneRow<'_>> {
        let Some(Lobby::Ready(listed)) = self.lobby() else { return Vec::new() };
        let manages = self.manages_channels();
        let open = self.discussion().and_then(|open| match &open.owner {
            Owner::Channel(id) => Some(id),
            Owner::Conversation(_) | Owner::Thread { .. } => None,
        });
        let call = self.live_call().map(|channel| &channel.id);
        let hide_muted = self.view.kept.hide_muted;
        let kept = |id: &ChannelId, voice: Option<&Channel>| {
            Some(id) == open
                || Some(id) == call
                || voice.is_some_and(|channel| self.elsewhere(channel))
                || self.speaks(id, now)
        };
        let muted = |id: &ChannelId| hide_muted && now.is_some_and(|now| self.channel_muted(id, now));
        let entries = listed.in_order();
        let mut rows = Vec::with_capacity(entries.len());
        let mut fold = Fold::Open;
        for (at, entry) in entries.iter().enumerate() {
            match *entry {
                ListEntry::Category(category) => {
                    fold = if self.view.kept.folded.contains(&category.id) { Fold::Folded } else { Fold::Open };
                    let empty = !matches!(
                        entries.get(at + 1),
                        Some(ListEntry::Text(_) | ListEntry::Voice(_) | ListEntry::Link(_))
                    );
                    if !empty || manages {
                        rows.push(PaneRow::Category(category, fold));
                    }
                    if fold == Fold::Folded {
                        let rooms: Vec<&Channel> = entries[at + 1..]
                            .iter()
                            .map_while(|entry| match entry {
                                ListEntry::Category(_) => None,
                                ListEntry::Text(_) | ListEntry::Link(_) => Some(None),
                                ListEntry::Voice(channel) => Some(Some(*channel)),
                            })
                            .flatten()
                            .collect();
                        if !rooms.iter().any(|room| Some(&room.id) == call) {
                            rows.extend(self.faces(&rooms, ListKey::Category(category.id.clone())).map(PaneRow::Faces));
                        }
                    }
                }
                ListEntry::Text(channel) if (fold == Fold::Open && !muted(&channel.id)) || kept(&channel.id, None) => {
                    rows.push(PaneRow::Text(channel, listed.sight(&channel.id)));
                }
                ListEntry::Voice(channel)
                    if (fold == Fold::Open && !muted(&channel.id)) || kept(&channel.id, Some(channel)) =>
                {
                    rows.push(PaneRow::Voice(channel, listed.sight(&channel.id), fold));
                    if fold == Fold::Folded && Some(&channel.id) == call {
                        rows.extend(self.faces(&[channel], ListKey::Channel(channel.id.clone())).map(PaneRow::Faces));
                    }
                }
                ListEntry::Link(channel) if fold == Fold::Open => {
                    rows.push(PaneRow::Link(channel, listed.sight(&channel.id)));
                }
                ListEntry::Text(_) | ListEntry::Voice(_) | ListEntry::Link(_) => {}
            }
        }
        rows
    }

    /// The people in `rooms`, in the rooms' order and each room's seats' order, each once, as the row of faces a folded
    /// category shows; none while nobody is there.
    fn faces(&self, rooms: &[&Channel], of: ListKey) -> Option<Faces> {
        let mut people: Vec<Tile> = Vec::new();
        for tile in rooms.iter().flat_map(|room| self.seats(room)) {
            if tile.user_id.is_none() || !people.iter().any(|seen| seen.user_id == tile.user_id) {
                people.push(tile);
            }
        }
        if people.is_empty() {
            return None;
        }
        let more = u32::try_from(people.len().saturating_sub(FOLDED_FACES)).unwrap_or(u32::MAX);
        people.truncate(FOLDED_FACES);
        Some(Faces { of, people, more })
    }

    /// What `channel` asks of whoever reads the list at `now`, its voice room's chat open standing for a voice
    /// channel's.
    pub fn asks(&self, channel: &ChannelId, voice: bool, now: Option<i64>) -> Asks {
        let standing = self.channel_standing(channel).unwrap_or_default();
        let muted = now.is_some_and(|now| self.channel_muted(channel, now));
        let reading = if voice {
            self.call_chat().is_some_and(|open| open.owner.channel() == Some(channel))
        } else {
            self.marked() == Some(Marked::Channel(channel.clone()))
        };
        Asks { unread: standing.unread > 0 && !muted && !reading, mentions: standing.mentions, muted }
    }

    /// Whether `channel` asks for a look at `now`: a mention, or unread messages it is not muted for.
    fn speaks(&self, channel: &ChannelId, now: Option<i64>) -> bool {
        let standing = self.channel_standing(channel).unwrap_or_default();
        let muted = now.is_some_and(|now| self.channel_muted(channel, now));
        standing.mentions > 0 || (standing.unread > 0 && !muted)
    }

    /// A voice channel's count against its limit as the list shows it: who is listed under it and the most it holds;
    /// none for a channel without a limit.
    pub fn voice_count(&self, channel: &Channel) -> Option<VoiceCount> {
        let limit = channel.limit?;
        Some(VoiceCount { users: self.seats(channel).len(), limit: limit.get() })
    }

    /// How tall each row of the side pane's list draws, in the order the pane lists them (the threads row and its
    /// rule, then `pane_rows`), with what each asks of the reader.
    pub fn pane_stands(&self, now: Option<i64>) -> Vec<PaneStand> {
        let row = LIST_ROW_GAP + RowDensity::Standard.px();
        let plain = |height| PaneStand { height, asks: None };
        let plus = if self.manages_channels() { BUTTON_TINY_HEIGHT } else { 0.0 };
        let mut stands = Vec::new();
        if self.offers_threads() {
            stands.push(plain(row));
        }
        let Some(Lobby::Ready(listed)) = self.lobby() else { return stands };
        if !stands.is_empty() {
            stands.push(plain(LIST_ROW_GAP + PANE_RULE_HEIGHT));
        }
        if listed.categories.is_empty() && self.manages_channels() {
            stands.push(plain(LIST_ROW_GAP + SMALL_TARGET));
            return stands;
        }
        for pane_row in self.pane_rows(now) {
            stands.push(match pane_row {
                // The plus that makes a channel in it stands taller than the heading's own row.
                PaneRow::Category(..) => plain(LIST_HEADING_ABOVE + SMALL_TARGET.max(plus)),
                PaneRow::Text(channel, _) => PaneStand { height: row, asks: Some(self.asks(&channel.id, false, now)) },
                PaneRow::Link(..) => plain(row),
                PaneRow::Faces(Faces { of: ListKey::Category(_), .. }) => plain(FOLDED_ROW_PAD_Y * 2.0 + FOLDED_FACE),
                PaneRow::Faces(Faces { of: ListKey::Channel(_), .. }) => {
                    plain(FOLDED_CHANNEL_MARGIN_TOP + FOLDED_ROW_PAD_Y * 2.0 + FOLDED_FACE)
                }
                PaneRow::Voice(channel, _, fold) => {
                    let seats = if fold == Fold::Open { self.seats(channel).len() as f32 } else { 0.0 };
                    let height = row + seats * (PANE_SEAT_GAP + SEAT_ROW_HEIGHT);
                    PaneStand { height, asks: Some(self.asks(&channel.id, true, now)) }
                }
            });
        }
        stands
    }

    /// Whether `moved` may be made here now: by whoever manages the channels, a move that changes something, while no
    /// other awaits the server.
    pub fn may_move(&self, moved: &Moved<ListKey>) -> bool {
        let Status::Signed(signed) = &self.status else { return false };
        let Lobby::Ready(listed) = &signed.lobby else { return false };
        self.manages_channels() && signed.moving.is_none() && listed.move_of(moved).is_some()
    }
}

/// A row dragged, or moved by a key: shown at once and asked, one at a time.
pub(super) fn moved(signed: &mut SignedIn, manages: bool, moved: Moved<ListKey>) -> Vec<Ask> {
    if !manages || signed.moving.is_some() {
        return Vec::new();
    }
    let Lobby::Ready(listed) = &mut signed.lobby else { return Vec::new() };
    let Some(asked) = listed.move_of(&moved) else { return Vec::new() };
    let unmoved = listed.clone();
    listed.show(&asked);
    let version = unmoved.version;
    signed.moving = Some(Moving { moved, unmoved, tries: Tries::First });
    vec![ask(asked, version)]
}

/// The server's answer to a move: kept, or put back; a move refused because the list changed is asked once more over
/// the list read again, and a second refusal is said.
pub(crate) fn answered(signed: &mut SignedIn, answer: Result<(), LinkError>, told: &mut Option<Told>) -> Vec<Ask> {
    let Some(moving) = signed.moving.take() else { return Vec::new() };
    let Err(refused) = answer else { return Vec::new() };
    let again = matches!(refused, LinkError::Refused(proto::chatkord_v1::ErrorCode::ListChanged));
    let mut unmoved = moving.unmoved.clone();
    signed.recent.over(&mut unmoved, &signed.rooms);
    if let Lobby::Ready(listed) = &mut signed.lobby {
        *listed = unmoved;
    }
    if again && moving.tries == Tries::First {
        signed.moving = Some(Moving { tries: Tries::Listing, ..moving });
        return vec![ops::list_channels()];
    }
    let said = if again { Sentence::Phrase(Phrase::MoveRefused) } else { failure::said(&refused) };
    *told = Some(Told::Toast(Telling::of(design::Status::Danger, said)));
    Vec::new()
}

/// The list read again after a move was refused as the list changed: the move is asked once more over it, or said
/// refused where it no longer stands.
pub(super) fn retried(signed: &mut SignedIn, told: &mut Option<Told>) -> Vec<Ask> {
    let Some(moving) = signed.moving.take_if(|moving| moving.tries == Tries::Listing) else { return Vec::new() };
    let Lobby::Ready(listed) = &mut signed.lobby else { return Vec::new() };
    let Some(asked) = listed.move_of(&moving.moved) else {
        *told = Some(Told::Toast(Telling::of(design::Status::Danger, Sentence::Phrase(Phrase::MoveRefused))));
        return Vec::new();
    };
    let unmoved = listed.clone();
    listed.show(&asked);
    let version = unmoved.version;
    signed.moving = Some(Moving { moved: moving.moved, unmoved, tries: Tries::Last });
    vec![ask(asked, version)]
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::harness::{Clock, channel_id, holding, refused, tell};
    use crate::harness::{sends, wire};
    use crate::window::Window;
    use crate::window::{Edge, EdgePills};
    use design::PANE_LIST_PAD;
    use proto::chatkord_v1::{CategorySummary, ChannelKind, ChannelSummary, ChannelsSummary};
    use proto::rules::Grants;
    use std::time::Instant;

    fn category_id(id: &str) -> CategoryId {
        CategoryId::parse(id).unwrap()
    }

    #[test]
    fn a_key_spelled_for_a_view_parses_back_to_itself_and_nothing_else_does() {
        let keys = [ListKey::Category(category_id("chat")), ListKey::Channel(channel_id("chat"))];
        for key in keys.clone() {
            assert_eq!(ListKey::parse(&key.spelled()), Some(key));
        }
        assert_ne!(keys[0].spelled(), keys[1].spelled(), "a category and a channel of one id differ");
        assert_eq!(ListKey::parse("chat"), None);
        assert_eq!(ListKey::parse("channel:"), None);
    }

    /// The canvas's list: Chat with #general; Hangouts with #clips and Lounge; Projects with #game-night and #staff;
    /// and Archive, holding none.
    fn summary(version: u64) -> ChannelsSummary {
        let channel = |id: &str, kind: ChannelKind, category: &str, position| ChannelSummary {
            channel_id: id.into(),
            name: id.into(),
            kind: kind.into(),
            position,
            timeline_id: format!("t-{id}"),
            category_id: Some(category.to_string()),
            ..Default::default()
        };
        let category =
            |id: &str, name: &str, position| CategorySummary { category_id: id.into(), name: name.into(), position };
        ChannelsSummary {
            channels: vec![
                channel("general", ChannelKind::Text, "chat", 0),
                channel("clips", ChannelKind::Text, "hangouts", 0),
                channel("lounge", ChannelKind::Voice, "hangouts", 1),
                channel("game-night", ChannelKind::Text, "projects", 0),
                channel("staff", ChannelKind::Text, "projects", 1),
            ],
            version,
            standings: Vec::new(),
            categories: vec![
                category("chat", "Chat", 0),
                category("hangouts", "Hangouts", 1),
                category("projects", "Projects", 2),
                category("archive", "Archive", 3),
            ],
        }
    }

    fn channel(key: &str) -> ListKey {
        ListKey::Channel(channel_id(key))
    }

    fn header(key: &str) -> ListKey {
        ListKey::Category(category_id(key))
    }

    fn moved(key: ListKey, before: Option<ListKey>) -> Moved<ListKey> {
        Moved { key, before }
    }

    fn into(id: &str, category: &str, before: Option<&str>) -> Option<ListMove> {
        Some(ListMove::Channel {
            id: channel_id(id),
            category: Some(category_id(category)),
            before: before.map(channel_id),
        })
    }

    #[test]
    fn a_categorys_channels_are_those_its_channels_are_placed_in_moved_or_not_and_none_whose_category_is_gone() {
        let mut list = listed(&summary(7));
        let rooms = std::collections::HashMap::new();
        let placed = Placement { category: Some(category_id("projects")), position: 5 };
        assert!(list.apply(ChannelChange::Moved { id: channel_id("general"), placed }, 8, &rooms));
        let lost = Placement { category: Some(category_id("gone")), position: 0 };
        list.placed.insert(channel_id("staff"), lost);
        for category in ["chat", "hangouts", "projects", "archive"] {
            let inside: Vec<ChannelId> = list.in_category(&category_id(category));
            let placed: Vec<ChannelId> = ["general", "clips", "lounge", "game-night", "staff"]
                .map(channel_id)
                .into_iter()
                .filter(|id| list.category_of(id) == Some(Some(category_id(category))))
                .collect();
            assert_eq!(inside.len(), placed.len(), "{category}: {inside:?}");
            assert!(placed.iter().all(|id| inside.contains(id)), "{category}: {inside:?} against {placed:?}");
        }
        assert_eq!(list.in_category(&category_id("projects")), [channel_id("game-night"), channel_id("general")]);
    }

    #[test]
    fn a_channel_dropped_before_a_channel_joins_it_and_before_a_header_ends_the_group_above() {
        let list = listed(&summary(7));
        let of = |key, before| list.move_of(&moved(key, before));
        assert_eq!(of(channel("general"), Some(channel("lounge"))), into("general", "hangouts", Some("lounge")));
        assert_eq!(of(channel("staff"), Some(header("projects"))), into("staff", "hangouts", None));
        assert_eq!(of(channel("clips"), Some(header("hangouts"))), into("clips", "chat", None));
        assert_eq!(of(channel("clips"), Some(header("archive"))), into("clips", "projects", None));
        assert_eq!(of(channel("clips"), None), into("clips", "archive", None), "just under an empty header");
        assert_eq!(of(channel("clips"), Some(channel("lounge"))), None, "where it already is");
        assert_eq!(of(channel("staff"), Some(header("archive"))), None, "already last in its group");
        assert_eq!(of(channel("clips"), Some(channel("clips"))), None);
        assert_eq!(of(channel("nowhere"), None), None, "a channel not listed");
    }

    #[test]
    fn a_channel_dropped_above_the_first_header_lands_at_the_top_of_the_first_category() {
        let list = listed(&summary(7));
        let of = |key, before| list.move_of(&moved(key, before));
        assert_eq!(of(channel("clips"), Some(header("chat"))), into("clips", "chat", Some("general")));
        assert_eq!(of(channel("general"), Some(header("chat"))), None, "already first there");
        let mut bare = summary(7);
        bare.categories.clear();
        let bare = listed(&bare);
        assert_eq!(bare.move_of(&moved(channel("clips"), None)), None, "with no category there is no drop target");
    }

    #[test]
    fn a_category_moves_only_before_another_header_or_last() {
        let list = listed(&summary(7));
        let of = |key, before| list.move_of(&moved(key, before));
        let category = |id: &str, before: Option<&str>| {
            Some(ListMove::Category { id: category_id(id), before: before.map(category_id) })
        };
        assert_eq!(of(header("projects"), Some(header("hangouts"))), category("projects", Some("hangouts")));
        assert_eq!(of(header("hangouts"), None), category("hangouts", None));
        assert_eq!(of(header("hangouts"), Some(header("projects"))), None, "where it already is");
        assert_eq!(of(header("archive"), None), None, "already last");
        assert_eq!(of(header("hangouts"), Some(channel("game-night"))), None, "never among channels");
        let mut shown = list.clone();
        shown.show(&ListMove::Category { id: category_id("archive"), before: Some(category_id("hangouts")) });
        let names: Vec<&str> = shown.categories.iter().map(|category| category.name.as_str()).collect();
        assert_eq!(names, ["Chat", "Archive", "Hangouts", "Projects"]);
    }

    /// The server spaces positions and tells a moved row's own alone: the window that moved it keeps it where it was
    /// dropped once that arrives.
    #[test]
    fn a_move_shown_at_once_stays_where_it_was_dropped_once_the_server_tells_its_position() {
        let mut spaced = summary(7);
        for channel in &mut spaced.channels {
            channel.position = (channel.position + 1) * 1000;
        }
        for category in &mut spaced.categories {
            category.position *= 1000;
        }
        let mut list = listed(&spaced);
        let rooms = std::collections::HashMap::new();
        list.show(&ListMove::Channel {
            id: channel_id("general"),
            category: Some(category_id("projects")),
            before: Some(channel_id("staff")),
        });
        let placed = Placement { category: Some(category_id("projects")), position: 1500 };
        assert!(list.apply(ChannelChange::Moved { id: channel_id("general"), placed }, 8, &rooms));
        list.show(&ListMove::Category { id: category_id("archive"), before: Some(category_id("projects")) });
        assert!(list.apply(ChannelChange::CategoryMoved { id: category_id("archive"), position: 1500 }, 9, &rooms));
        let names: Vec<String> = list
            .in_order()
            .into_iter()
            .map(|entry| match entry {
                ListEntry::Category(category) => category.name.to_uppercase(),
                ListEntry::Text(channel) => channel.name.clone(),
                ListEntry::Voice(channel) => channel.name.clone(),
                ListEntry::Link(channel) => channel.name.clone(),
            })
            .collect();
        assert_eq!(
            names,
            ["CHAT", "HANGOUTS", "clips", "lounge", "ARCHIVE", "PROJECTS", "game-night", "general", "staff"]
        );
    }

    fn order(window: &Window) -> Vec<String> {
        let Some(Lobby::Ready(listed)) = window.open().unwrap().lobby() else { panic!("listed") };
        listed
            .in_order()
            .into_iter()
            .map(|entry| match entry {
                ListEntry::Category(category) => category.name.to_uppercase(),
                ListEntry::Text(channel) => channel.name.clone(),
                ListEntry::Voice(channel) => channel.name.clone(),
                ListEntry::Link(channel) => channel.name.clone(),
            })
            .collect()
    }

    fn manager(clock: &Clock) -> (Window, PlaceId) {
        let (mut window, owls) = holding(clock, Grants::from_words(&["MANAGE_CHANNEL"]));
        let listed = Message::Lobby(LobbyMessage::Channels(Ok(Box::new(listed(&summary(7))))));
        tell(&mut window, clock, owls, listed);
        (window, owls)
    }

    const LISTED: [&str; 9] =
        ["CHAT", "general", "HANGOUTS", "clips", "lounge", "PROJECTS", "game-night", "staff", "ARCHIVE"];

    #[test]
    fn a_move_refused_as_the_list_changed_is_listed_again_and_tried_once_more_then_said() {
        let clock = Clock(Instant::now());
        let (mut window, owls) = manager(&clock);
        let drag = Message::Lobby(LobbyMessage::Move(moved(channel("staff"), Some(channel("clips")))));
        let todo = tell(&mut window, &clock, owls, drag.clone());
        assert!(
            matches!(&todo[..], [crate::Ask::At(_, ask)]
            if sends(
                ask,
                wire::ChannelMove {
                    channel_id: "staff".into(),
                    category_id: Some("hangouts".into()),
                    before: Some("clips".into()),
                    version: 7
                }
            )),
            "{todo:?}"
        );
        assert_eq!(
            order(&window),
            ["CHAT", "general", "HANGOUTS", "staff", "clips", "lounge", "PROJECTS", "game-night", "ARCHIVE"],
            "shown at once"
        );
        assert!(!window.open().unwrap().may_move(&moved(channel("general"), None)), "one move at a time");
        assert!(tell(&mut window, &clock, owls, drag).is_empty());
        let changed = Message::Lobby(LobbyMessage::Moved(Err(refused(proto::chatkord_v1::ErrorCode::ListChanged))));
        let todo = tell(&mut window, &clock, owls, changed.clone());
        assert!(
            matches!(&todo[..], [crate::Ask::At(_, ask1)] if crate::harness::is(ask1, crate::harness::Op::ChannelsList)),
            "{todo:?}"
        );
        assert_eq!(order(&window), LISTED, "put back while the list is read again");
        let todo =
            tell(&mut window, &clock, owls, Message::Lobby(LobbyMessage::Channels(Ok(Box::new(listed(&summary(9)))))));
        assert!(
            matches!(&todo[..], [crate::Ask::At(_, ask)] if matches!(ask.op(), Some(crate::harness::Body::ChannelMove(moved)) if moved.version == 9)),
            "tried once more over the list read again: {todo:?}"
        );
        assert_eq!(order(&window)[3], "staff");
        let todo = tell(&mut window, &clock, owls, changed);
        assert!(todo.iter().all(|done| matches!(done, crate::Ask::WakeAt(_))), "{todo:?}");
        assert_eq!(order(&window), LISTED, "put back");
        assert_eq!(
            window.toast().map(|toast| toast.said().in_english()).as_deref(),
            Some("The channel list changed. Try the move again.")
        );
        let todo = tell(
            &mut window,
            &clock,
            owls,
            Message::Lobby(LobbyMessage::Move(moved(header("archive"), Some(header("hangouts"))))),
        );
        assert!(
            matches!(&todo[..], [crate::Ask::At(_, ask1)] if crate::harness::is(ask1, crate::harness::Op::CategoryMove)),
            "free to move again: {todo:?}"
        );
        tell(&mut window, &clock, owls, Message::Lobby(LobbyMessage::Moved(Ok(()))));
        assert_eq!(order(&window)[2], "ARCHIVE", "kept as shown");
    }

    #[test]
    fn a_folded_category_keeps_only_the_channel_open_and_a_category_with_none_shows_to_whoever_manages_them() {
        let clock = Clock(Instant::now());
        let (mut window, owls) = manager(&clock);
        let todo = tell(&mut window, &clock, owls, Message::Lobby(LobbyMessage::Fold(category_id("projects"))));
        assert!(todo.is_empty(), "this server keeps no view, so the fold stands for the run: {todo:?}");
        let staff = DiscussionMessage::Open(channel_id("staff"));
        window.update(crate::WindowMessage::At(owls, Message::Discussion(staff)), clock.at());
        let rows = |window: &Window| -> Vec<String> {
            window
                .open()
                .unwrap()
                .pane_rows(window.wall())
                .iter()
                .map(|row| match row {
                    PaneRow::Category(category, Fold::Folded) => format!("{} ▸", category.name),
                    PaneRow::Category(category, Fold::Open) => format!("{} ▾", category.name),
                    PaneRow::Text(channel, _) => channel.name.clone(),
                    PaneRow::Voice(channel, ..) => channel.name.clone(),
                    PaneRow::Link(channel, _) => format!("{} ↗", channel.name),
                    PaneRow::Faces(_) => "faces".to_string(),
                })
                .collect()
        };
        assert_eq!(
            rows(&window),
            ["Chat ▾", "general", "Hangouts ▾", "clips", "lounge", "Projects ▸", "staff", "Archive ▾"],
            "the channel open stays under its folded category"
        );
        tell(&mut window, &clock, owls, Message::Lobby(LobbyMessage::Fold(category_id("projects"))));
        let (mut member, owls) = holding(&clock, Grants::default());
        tell(&mut member, &clock, owls, Message::Lobby(LobbyMessage::Channels(Ok(Box::new(listed(&summary(7)))))));
        assert!(!rows(&member).contains(&"Archive ▾".to_string()), "an empty category is the managers'");
    }

    #[test]
    fn an_unread_channel_stays_under_a_folded_category_and_a_muted_one_only_with_a_mention_or_never_while_hidden() {
        use proto::chatkord_v1::{ChannelStanding, Event, event};
        let clock = Clock(Instant::now());
        let (mut window, owls) = manager(&clock);
        let standing = |window: &mut Window, id: &str, unread, mentions| {
            let told = ChannelStanding { channel_id: id.into(), grants: Vec::new(), read: 1, unread, mentions };
            let kind = Some(event::Kind::ChannelStanding(told));
            tell(window, &clock, owls, Message::heard(&Event { cursor: Vec::new(), kind }).expect("read"));
        };
        let names = |window: &Window| -> Vec<String> {
            let place = window.open().unwrap();
            place
                .pane_rows(window.wall())
                .iter()
                .filter_map(|row| match row {
                    PaneRow::Text(channel, _) => Some(channel.name.clone()),
                    PaneRow::Voice(channel, ..) => Some(channel.name.clone()),
                    PaneRow::Category(..) | PaneRow::Faces(_) | PaneRow::Link(..) => None,
                })
                .collect()
        };
        tell(&mut window, &clock, owls, Message::Lobby(LobbyMessage::Fold(category_id("projects"))));
        assert_eq!(names(&window), ["general", "clips", "lounge"], "folded, nothing speaks");
        standing(&mut window, "staff", 2, 0);
        assert_eq!(names(&window), ["general", "clips", "lounge", "staff"], "an unread one stays");
        tell(&mut window, &clock, owls, Message::Notify(crate::NotifyMessage::Read(Ok(crate::Notifying::default()))));
        let mute = crate::NotifyMessage::MuteChannel(channel_id("staff"), crate::MuteFor::ALL[0]);
        tell(&mut window, &clock, owls, Message::Notify(mute));
        assert_eq!(names(&window), ["general", "clips", "lounge"], "muted, it does not speak");
        standing(&mut window, "staff", 2, 1);
        assert_eq!(names(&window), ["general", "clips", "lounge", "staff"], "a mention still counts");
        standing(&mut window, "staff", 0, 0);
        let hidden = crate::ListView { hide_muted: true, ..crate::ListView::default() };
        tell(&mut window, &clock, owls, Message::View(crate::ViewMessage::Changed(hidden)));
        assert_eq!(names(&window), ["general", "clips", "lounge", "game-night"], "hidden while muted");
        let open = DiscussionMessage::Open(channel_id("staff"));
        window.update(crate::WindowMessage::At(owls, Message::Discussion(open)), clock.at());
        assert_eq!(names(&window), ["general", "clips", "lounge", "game-night", "staff"], "but not while open");
    }

    fn occupant(user_id: &str) -> Occupant {
        Occupant {
            user_id: crate::harness::member(user_id),
            colour: None,
            name: user_id.into(),
            state: choices::State::default(),
            sharing: false,
            camera: false,
            held: choices::Held::default(),
            listener: false,
            place: proto::rules::Place::BOTTOM,
        }
    }

    fn occupied(window: &mut Window, clock: &Clock, owls: PlaceId, people: &[&str]) {
        let people = people.iter().map(|user| occupant(user)).collect();
        let occupancy = LobbyMessage::Occupancy { channel_id: channel_id("lounge"), people };
        tell(window, clock, owls, Message::Lobby(occupancy));
    }

    fn lounge(window: &Window) -> Channel {
        let Some(Lobby::Ready(listed)) = window.open().unwrap().lobby() else { panic!("listed") };
        listed.voice.iter().find(|channel| channel.name == "lounge").expect("the lounge").clone()
    }

    #[test]
    fn a_voice_channel_with_a_limit_counts_who_is_listed_under_it_and_one_without_has_no_count() {
        let clock = Clock(Instant::now());
        let (mut window, owls) = manager(&clock);
        occupied(&mut window, &clock, owls, &["grace", "bo"]);
        assert_eq!(window.open().unwrap().voice_count(&lounge(&window)), None, "no limit, no count");
        let mut limited = summary(8);
        limited.channels[2].member_limit = Some(5);
        tell(&mut window, &clock, owls, Message::Lobby(LobbyMessage::Channels(Ok(Box::new(listed(&limited))))));
        occupied(&mut window, &clock, owls, &["grace", "bo"]);
        assert_eq!(
            window.open().unwrap().voice_count(&lounge(&window)),
            Some(VoiceCount { users: 2, limit: 5 }),
            "two of five"
        );
        occupied(&mut window, &clock, owls, &["grace", "bo", "mira", "ada", "kim"]);
        assert_eq!(window.open().unwrap().voice_count(&lounge(&window)), Some(VoiceCount { users: 5, limit: 5 }));
        let mut beyond = summary(9);
        beyond.channels[2].member_limit = Some(proto::rules::MAX_VOICE_LIMIT + 1);
        tell(&mut window, &clock, owls, Message::Lobby(LobbyMessage::Channels(Ok(Box::new(listed(&beyond))))));
        assert_eq!(window.open().unwrap().voice_count(&lounge(&window)), None, "a limit the wire cannot hold is none");
    }

    #[test]
    fn the_list_rows_stand_as_tall_as_they_draw_with_a_voice_channels_people_under_it_and_say_what_they_ask() {
        use proto::chatkord_v1::{ChannelStanding, Event, event};
        let clock = Clock(Instant::now());
        let (mut window, owls) = manager(&clock);
        occupied(&mut window, &clock, owls, &["grace", "bo"]);
        let standing = |window: &mut Window, id: &str, unread, mentions| {
            let told = ChannelStanding { channel_id: id.into(), grants: Vec::new(), read: 1, unread, mentions };
            let kind = Some(event::Kind::ChannelStanding(told));
            tell(window, &clock, owls, Message::heard(&Event { cursor: Vec::new(), kind }).expect("read"));
        };
        standing(&mut window, "clips", 2, 0);
        standing(&mut window, "lounge", 0, 1);
        let place = window.open().unwrap();
        let stands = place.pane_stands(window.wall());
        let pane: Vec<_> =
            place.pane_rows(window.wall()).iter().map(|row| matches!(row, PaneRow::Category(..))).collect();
        assert_eq!(stands.len(), pane.len() + usize::from(place.offers_threads()) * 2, "a stand for each row");
        let heights: Vec<f32> = stands.iter().map(|stand| stand.height).collect();
        let (heading, row, seat) = (LIST_HEADING_ABOVE + BUTTON_TINY_HEIGHT, LIST_ROW_GAP + 32.0, PANE_SEAT_GAP + 26.0);
        let lead = if place.offers_threads() { vec![row, LIST_ROW_GAP + PANE_RULE_HEIGHT] } else { Vec::new() };
        let ours = [heading, row, heading, row, row + 2.0 * seat, heading, row, row, heading];
        assert_eq!(heights, [lead, ours.to_vec()].concat());
        let asking: Vec<_> =
            stands.iter().filter_map(|stand| stand.asks).filter(|asks| asks.unread || asks.mentions > 0).collect();
        assert_eq!(
            asking,
            [Asks { unread: true, mentions: 0, muted: false }, Asks { unread: false, mentions: 1, muted: false }],
            "the unread text channel, then the voice channel with a mention"
        );
        let (mut member, owls) = holding(&clock, Grants::default());
        tell(&mut member, &clock, owls, Message::Lobby(LobbyMessage::Channels(Ok(Box::new(listed(&summary(7)))))));
        let place = member.open().unwrap();
        let (rows, stands) = (place.pane_rows(member.wall()), place.pane_stands(member.wall()));
        let lead = stands.len() - rows.len();
        let headings: Vec<f32> = rows
            .iter()
            .zip(&stands[lead..])
            .filter(|(row, _)| matches!(row, PaneRow::Category(..)))
            .map(|(_, stand)| stand.height)
            .collect();
        assert_eq!(headings, [LIST_HEADING_ABOVE + SMALL_TARGET; 3], "no plus to make a channel, no taller heading");
    }

    #[test]
    fn the_pills_name_at_each_edge_a_mention_then_the_nearest_unread_channel_out_of_view() {
        use proto::chatkord_v1::{ChannelStanding, Event, event};
        let clock = Clock(Instant::now());
        let (mut window, owls) = manager(&clock);
        occupied(&mut window, &clock, owls, &["grace", "bo"]);
        let standing = |window: &mut Window, id: &str, unread, mentions| {
            let told = ChannelStanding { channel_id: id.into(), grants: Vec::new(), read: 1, unread, mentions };
            let kind = Some(event::Kind::ChannelStanding(told));
            tell(window, &clock, owls, Message::heard(&Event { cursor: Vec::new(), kind }).expect("read"));
        };
        for (id, unread, mentions) in [("clips", 1, 1), ("lounge", 2, 0), ("staff", 1, 0)] {
            standing(&mut window, id, unread, mentions);
        }
        let heights: Vec<f32> = window.open().unwrap().pane_stands(window.wall()).iter().map(|s| s.height).collect();
        let named: Vec<String> = window
            .open()
            .unwrap()
            .pane_rows(window.wall())
            .iter()
            .map(|row| match row {
                PaneRow::Category(category, _) => category.name.clone(),
                PaneRow::Text(channel, _) => channel.name.clone(),
                PaneRow::Faces(_) => String::from("faces"),
                PaneRow::Voice(channel, ..) => channel.name.clone(),
                PaneRow::Link(channel, _) => channel.name.clone(),
            })
            .collect();
        let lead = heights.len() - named.len();
        let row_of = |name: &str| lead + named.iter().position(|row| row == name).expect("listed");
        // A banner of 100 stands above the first row.
        let top_of = |row: usize| 100.0 + PANE_LIST_PAD + heights[..row].iter().sum::<f32>();
        let view = 20.0;
        let see = |window: &mut Window, shown: &str| {
            let scrolled = top_of(row_of(shown)) + 4.0;
            window.update(crate::WindowMessage::PaneScrolled { scrolled, lead: 100.0, view }, clock.at());
            window.pane_pills(window.open().unwrap())
        };
        assert_eq!(
            window.pane_pills(window.open().unwrap()),
            EdgePills::default(),
            "nothing until the list says its view"
        );
        let seen = see(&mut window, "game-night");
        let (above, below) = (seen.top.expect("one above"), seen.bottom.expect("one below"));
        assert_eq!(
            (above.edge, above.row, above.mention),
            (Edge::Top, row_of("clips"), true),
            "a mention beats a nearer unread"
        );
        assert_eq!((below.edge, below.row, below.mention), (Edge::Bottom, row_of("staff"), false));
        assert_eq!(above.scroll_to, top_of(row_of("clips")) - design::NEW_PILL_CLEAR);
        let foot = top_of(row_of("staff")) + heights[row_of("staff")];
        assert_eq!(below.scroll_to, foot + design::NEW_PILL_CLEAR - view);
        standing(&mut window, "clips", 1, 0);
        assert_eq!(see(&mut window, "game-night").top.map(|pill| pill.row), Some(row_of("lounge")), "then the nearest");
        standing(&mut window, "staff", 1, 1);
        let seen = see(&mut window, "clips");
        assert_eq!(
            seen.bottom.map(|pill| (pill.row, pill.mention)),
            Some((row_of("staff"), true)),
            "past a nearer lounge"
        );
        assert_eq!(seen.top, None, "nothing above the first rows");
        window.update(crate::WindowMessage::PaneScrolled { scrolled: 0.0, lead: 100.0, view: 4000.0 }, clock.at());
        assert_eq!(window.pane_pills(window.open().unwrap()), EdgePills::default(), "the whole list in view");
    }
    /// The canvas's list with a second voice channel, Booth, after the Lounge in Hangouts.
    fn with_booth() -> ChannelsSummary {
        let mut list = summary(8);
        let lounge = list.channels[2].clone();
        list.channels.push(ChannelSummary {
            channel_id: "booth".into(),
            name: "booth".into(),
            timeline_id: "t-booth".into(),
            position: 2,
            ..lounge
        });
        list
    }

    fn people_in(window: &mut Window, clock: &Clock, owls: PlaceId, room: &str, people: &[&str]) {
        let people = people.iter().map(|user| occupant(user)).collect();
        let occupancy = LobbyMessage::Occupancy { channel_id: channel_id(room), people };
        tell(window, clock, owls, Message::Lobby(occupancy));
    }

    /// The faces a folded Hangouts shows: where in the rows they stand, who, and how many more.
    fn faces_of(window: &Window) -> Vec<(usize, ListKey, Vec<String>, u32)> {
        window
            .open()
            .unwrap()
            .pane_rows(window.wall())
            .iter()
            .enumerate()
            .filter_map(|(at, row)| match row {
                PaneRow::Faces(faces) => Some((
                    at,
                    faces.of.clone(),
                    faces.people.iter().map(|person| person.name.clone()).collect(),
                    faces.more,
                )),
                PaneRow::Category(..) | PaneRow::Text(..) | PaneRow::Voice(..) | PaneRow::Link(..) => None,
            })
            .collect()
    }

    fn fold(window: &mut Window, clock: &Clock, owls: PlaceId, category: &str) {
        tell(window, clock, owls, Message::Lobby(LobbyMessage::Fold(category_id(category))));
    }

    #[test]
    fn a_folded_category_shows_nobody_while_nobody_is_in_its_voice_channels_and_an_open_one_never_shows_faces() {
        let clock = Clock(Instant::now());
        let (mut window, owls) = manager(&clock);
        fold(&mut window, &clock, owls, "hangouts");
        assert_eq!(faces_of(&window), [], "folded, nobody there");
        fold(&mut window, &clock, owls, "hangouts");
        occupied(&mut window, &clock, owls, &["grace"]);
        assert_eq!(faces_of(&window), [], "open: the seats show under the channel instead");
    }

    #[test]
    fn a_folded_category_shows_everyone_in_its_voice_channels_once_each_in_the_seats_order_right_under_its_heading() {
        let clock = Clock(Instant::now());
        let (mut window, owls) = manager(&clock);
        tell(&mut window, &clock, owls, Message::Lobby(LobbyMessage::Channels(Ok(Box::new(listed(&with_booth()))))));
        people_in(&mut window, &clock, owls, "lounge", &["grace", "bo"]);
        people_in(&mut window, &clock, owls, "booth", &["bo", "mira"]);
        fold(&mut window, &clock, owls, "hangouts");
        let rows = window.open().unwrap().pane_rows(window.wall());
        let heading =
            rows.iter().position(|row| matches!(row, PaneRow::Category(c, _) if c.name == "Hangouts")).unwrap();
        assert_eq!(
            faces_of(&window),
            [(heading + 1, header("hangouts"), vec!["grace".into(), "bo".into(), "mira".into()], 0)],
            "the lounge's two, then the booth's one more: bo once"
        );
        assert!(
            rows.iter().all(|row| !matches!(row, PaneRow::Voice(..))),
            "neither voice channel is kept shown: {rows:?}"
        );
    }

    #[test]
    fn a_folded_category_shows_five_faces_and_counts_the_rest() {
        let clock = Clock(Instant::now());
        let (mut window, owls) = manager(&clock);
        occupied(&mut window, &clock, owls, &["a1", "a2", "a3", "a4", "a5"]);
        fold(&mut window, &clock, owls, "hangouts");
        assert_eq!(faces_of(&window)[0].2.len(), 5);
        assert_eq!(faces_of(&window)[0].3, 0, "five fit");
        occupied(&mut window, &clock, owls, &["a1", "a2", "a3", "a4", "a5", "a6", "a7"]);
        let [(_, _, shown, more)] = &faces_of(&window)[..] else { panic!("one row") };
        assert_eq!((shown.as_slice(), *more), (["a1", "a2", "a3", "a4", "a5"].map(String::from).as_slice(), 2));
    }

    #[test]
    fn in_a_call_there_the_channel_stays_with_its_own_faces_and_the_categorys_own_row_is_not_drawn() {
        let clock = Clock(Instant::now());
        let (mut window, owls) = manager(&clock);
        tell(&mut window, &clock, owls, Message::Lobby(LobbyMessage::Channels(Ok(Box::new(listed(&with_booth()))))));
        people_in(&mut window, &clock, owls, "lounge", &["grace", "bo"]);
        people_in(&mut window, &clock, owls, "booth", &["mira"]);
        fold(&mut window, &clock, owls, "hangouts");
        tell(&mut window, &clock, owls, Message::Lobby(LobbyMessage::Join(channel_id("lounge"))));
        let rows = window.open().unwrap().pane_rows(window.wall());
        let lounge = rows.iter().position(|row| matches!(row, PaneRow::Voice(c, ..) if c.name == "lounge")).unwrap();
        assert!(matches!(rows[lounge], PaneRow::Voice(_, _, Fold::Folded)), "no seats are listed under it");
        let [(at, of, people, more)] = &faces_of(&window)[..] else { panic!("one row: {rows:?}") };
        assert_eq!((*at, of, *more), (lounge + 1, &channel("lounge"), 0));
        assert_eq!(people, &["grace".to_string(), "bo".to_string()], "its own people, not the booth's");
        let stands = window.open().unwrap().pane_stands(window.wall());
        let lead = stands.len() - rows.len();
        assert_eq!(
            stands[lead + lounge + 1].height,
            design::FOLDED_CHANNEL_MARGIN_TOP + 2.0 * design::FOLDED_ROW_PAD_Y + design::FOLDED_FACE,
            "the channel's row stands in a little"
        );
        let heading =
            rows.iter().position(|row| matches!(row, PaneRow::Category(c, _) if c.name == "Hangouts")).unwrap();
        assert_eq!(
            stands[lead + heading].height,
            LIST_HEADING_ABOVE + SMALL_TARGET.max(BUTTON_TINY_HEIGHT),
            "the heading is as before"
        );
    }
}
