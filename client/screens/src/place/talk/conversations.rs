//! Conversations between members: the list, who the other member is, and opening one.

use super::*;

/// A message in brief, as a list's row shows it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Brief {
    /// Who wrote it; none when their account is gone.
    pub from: Option<MemberId>,
    /// Its first line as shown, markers left out, from at most [`proto::rules::PREVIEW_CHARS`] characters of its source.
    pub text: String,
    /// When it was sent, in seconds since the epoch.
    pub at: i64,
}

/// The first line of `source` as a list's row shows it: cut as the server cuts a preview, so a message told and one listed
/// read alike, then its markers left out.
fn shown(source: &str) -> String {
    chat::Body::plain(proto::rules::preview_text(source)).shown()
}

impl Brief {
    pub(super) fn read(told: &wire::Preview) -> Brief {
        Brief { from: told.user_id.as_deref().and_then(MemberId::parse), text: shown(&told.text), at: told.created_at }
    }

    /// `message` in brief, none once it is deleted.
    fn of(message: &chat::Message) -> Option<Brief> {
        let body = message.body.as_ref()?;
        let from = match &message.author {
            chat::Author::Member(author) => Some(author.clone()),
            chat::Author::Former(_) | chat::Author::App { .. } => None,
        };
        Some(Brief { from, text: shown(body.text()), at: message.created_at })
    }
}

/// Who the other member of a conversation is.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum With {
    /// A member of the server, by their id.
    Member(MemberId),
    /// Someone who left or was banned; their name as it was known while they were here, if it was.
    Gone {
        /// The name others saw them by.
        name: Option<String>,
    },
}

/// A conversation as the list holds it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Conversation {
    /// Its id at the server.
    pub id: ConversationId,
    /// The timeline of its messages.
    pub timeline: TimelineId,
    /// The other member.
    pub with: With,
    /// Its timeline's revision when it was read.
    pub revision: u64,
    /// Its newest living message in brief; none with none.
    pub last: Option<Brief>,
    /// It takes a message: the other member is still on the server and not banned.
    pub sendable: bool,
}

impl Conversation {
    /// The conversation the wire states, with this account's standing in it; none out of shape (an empty id, or no
    /// member id at all), a server not keeping the protocol.
    fn read(told: &wire::Conversation, me: Option<&MemberId>) -> Option<(Conversation, TimelineStanding)> {
        let id = ConversationId::parse(&told.conversation_id)?;
        let timeline = TimelineId::parse(&told.timeline_id)?;
        let members: Vec<MemberId> = told.user_ids.iter().filter_map(|id| MemberId::parse(id)).collect();
        if members.is_empty() {
            return None;
        }
        let with = match members.into_iter().find(|member| Some(member) != me) {
            Some(other) => With::Member(other),
            None => With::Gone { name: None },
        };
        let standing = told.standing.as_ref().map(TimelineStanding::read).unwrap_or_default();
        let conversation = Conversation {
            id,
            timeline,
            with,
            revision: told.revision,
            last: told.last.as_ref().map(Brief::read),
            sendable: told.sendable,
        };
        Some((conversation, standing))
    }
}

/// A list the content area shows, as far as it was read: its rows first the ones with something unread, then the
/// newest.
pub type Rows<T> = Loaded<Vec<T>>;

/// A conversation as the list's row shows it.
#[derive(Clone, Debug, PartialEq)]
pub struct ConversationRow<'a> {
    /// The conversation.
    pub conversation: &'a Conversation,
    /// The other person's name; none for someone gone whose name was never known ("Former member").
    pub name: Option<String>,
    /// The colour they picked, if any.
    pub colour: Option<proto::rules::Colour>,
    /// Whether they are signed in; none for someone who is gone.
    pub presence: Option<proto::status::Shown>,
    /// What this account has read of it.
    pub standing: TimelineStanding,
    /// The newest message in brief.
    pub preview: Option<PreviewLine<'a>>,
}

/// A row's preview: "You: " in front when this account wrote it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PreviewLine<'a> {
    /// This account wrote it.
    pub mine: bool,
    /// The start of its text.
    pub text: &'a str,
    /// When it was sent, in seconds since the epoch.
    pub at: i64,
}

impl Talk {
    fn conversation(&self, id: &ConversationId) -> Option<&Conversation> {
        match &self.conversations {
            Loaded::Ready(listed) => listed.iter().find(|held| held.id == *id),
            Loaded::Loading | Loaded::Failed(_) => None,
        }
    }

    pub(super) fn conversation_of(&self, timeline: &TimelineId) -> Option<&Conversation> {
        match &self.conversations {
            Loaded::Ready(listed) => listed.iter().find(|held| held.timeline == *timeline),
            Loaded::Loading | Loaded::Failed(_) => None,
        }
    }

    /// The conversation `told` is, put first, or replacing the one held with its id.
    pub(in crate::place) fn keep(&mut self, conversation: Conversation, standing: TimelineStanding) {
        let kept = self.standings.entry(conversation.timeline.clone()).or_default();
        *kept = kept.over(standing);
        let listed = match &mut self.conversations {
            Loaded::Ready(listed) => listed,
            Loaded::Loading | Loaded::Failed(_) => {
                self.conversations = Loaded::Ready(Vec::new());
                match &mut self.conversations {
                    Loaded::Ready(listed) => listed,
                    Loaded::Loading | Loaded::Failed(_) => return,
                }
            }
        };
        match listed.iter_mut().find(|held| held.id == conversation.id) {
            Some(held) => *held = conversation,
            None => listed.insert(0, conversation),
        }
    }
}

impl Place {
    /// The conversation `id`, once listed.
    pub fn conversation(&self, id: &ConversationId) -> Option<&Conversation> {
        match &self.status {
            Status::Signed(signed) => signed.talk.conversation(id),
            Status::Reconnecting(_) | Status::Door(_) => None,
        }
    }

    /// What this account may do in a discussion `owner` owns: a channel's or a thread's words are its channel's; a
    /// conversation gives its members four words, and takes the writing ones once the other member is gone.
    pub fn grants_of(&self, owner: &Owner) -> Grants {
        match owner {
            Owner::Channel(id) | Owner::Thread { channel: id, .. } => self.grants_in(id),
            Owner::Conversation(id) => match self.conversation(id) {
                Some(conversation) if conversation.sendable => CONVERSATION_GRANTS,
                Some(_) => CONVERSATION_GRANTS.without(CONVERSATION_WRITING),
                None => Grants::NONE,
            },
        }
    }

    /// The name others see `with` by, their colour and whether they are signed in.
    fn person_of(&self, with: &With) -> (Option<String>, Option<proto::rules::Colour>, Option<proto::status::Shown>) {
        match with {
            With::Member(id) => {
                let named = self.directory.person(id);
                let name = self.name_of(id).unwrap_or_else(|| id.as_str().to_owned());
                (Some(name), named.and_then(|person| person.colour), Some(self.directory.presence(id)))
            }
            With::Gone { name } => (name.clone(), None, None),
        }
    }

    /// The name of the other member of the conversation `conversation`: as others see them, else a gone member's
    /// last known name; none for someone gone whose name was never known, which the front end says as "Former member".
    pub fn conversation_name(&self, conversation: &Conversation) -> Option<String> {
        self.person_of(&conversation.with).0
    }

    /// The conversations as the list shows them: the ones with something unread first, then the newest; none while
    /// they are read.
    pub fn conversation_rows(&self) -> Rows<ConversationRow<'_>> {
        let Status::Signed(signed) = &self.status else { return Rows::Loading };
        let me = self.me();
        match &signed.talk.conversations {
            Loaded::Loading => Rows::Loading,
            Loaded::Failed(failed) => Rows::Failed(failed.clone()),
            Loaded::Ready(listed) => {
                let mut rows: Vec<ConversationRow<'_>> = listed
                    .iter()
                    .map(|conversation| {
                        let (name, colour, presence) = self.person_of(&conversation.with);
                        ConversationRow {
                            conversation,
                            name,
                            colour,
                            presence,
                            standing: signed.talk.standing(&conversation.timeline),
                            preview: conversation.last.as_ref().map(|last| PreviewLine {
                                mine: last.from.is_some() && last.from.as_ref() == me,
                                text: &last.text,
                                at: last.at,
                            }),
                        }
                    })
                    .collect();
                rows.sort_by_key(|row| {
                    (row.standing.unread == 0, std::cmp::Reverse(row.preview.map_or(i64::MIN, |line| line.at)))
                });
                Rows::Ready(rows)
            }
        }
    }

    /// How many of this account's conversations have something unread, for Home's badge.
    pub fn unread_conversations(&self) -> u32 {
        let Status::Signed(signed) = &self.status else { return 0 };
        match &signed.talk.conversations {
            Loaded::Ready(listed) => {
                let unread =
                    listed.iter().filter(|conversation| signed.talk.standing(&conversation.timeline).unread > 0);
                u32::try_from(unread.count()).unwrap_or(u32::MAX)
            }
            Loaded::Loading | Loaded::Failed(_) => 0,
        }
    }

    /// Home's Try again: the conversations are asked for again, as the list stands read.
    pub(super) fn list_conversations_again(&mut self) -> Vec<Ask> {
        let served = self.served.on(proto::rules::Switch::Conversations);
        let Status::Signed(signed) = &mut self.status else { return Vec::new() };
        if !served {
            return Vec::new();
        }
        signed.talk.conversations = Loaded::Loading;
        vec![ops::list_conversations()]
    }

    /// A member left: their conversation, if this account has one, keeps their name and takes no more messages.
    pub(in crate::place) fn talk_member_left(&mut self, user_id: &MemberId) {
        let name = self.name_of(user_id);
        let Status::Signed(signed) = &mut self.status else { return };
        let Loaded::Ready(listed) = &mut signed.talk.conversations else { return };
        for conversation in listed.iter_mut().filter(|conversation| conversation.with == With::Member(user_id.clone()))
        {
            conversation.with = With::Gone { name: name.clone() };
            conversation.sendable = false;
        }
    }

    /// The Message button on a member's popover: their conversation opens, made first when this account has none.
    pub(super) fn message_member(&mut self, user_id: &MemberId, told: &mut Option<Told>) -> Vec<Ask> {
        if !self.served.on(proto::rules::Switch::Conversations) || self.me() == Some(user_id) || !self.signed_in() {
            return Vec::new();
        }
        let held = match &self.status {
            Status::Signed(signed) => match &signed.talk.conversations {
                Loaded::Ready(listed) => listed
                    .iter()
                    .find(|conversation| conversation.with == With::Member(user_id.clone()))
                    .map(|conversation| conversation.id.clone()),
                Loaded::Loading | Loaded::Failed(_) => None,
            },
            Status::Reconnecting(_) | Status::Door(_) => None,
        };
        match held {
            Some(id) => self.open_conversation(&id, told),
            None => vec![ops::open_conversation(user_id)],
        }
    }

    /// The conversation `id` open in Home's seat, which the window is told to show; nothing while it is not listed.
    pub(crate) fn open_conversation(&mut self, id: &ConversationId, told: &mut Option<Told>) -> Vec<Ask> {
        if self.conversation(id).is_none() {
            return Vec::new();
        }
        *told = Some(Told::Conversation(id.clone()));
        self.seat_home(id)
    }

    /// The conversation `id` in Home's seat, in place of the one there, which leaves with its scroll; the server's
    /// content and its call stay as they were. What asks first is returned.
    pub(crate) fn seat_home(&mut self, id: &ConversationId) -> Vec<Ask> {
        let Some(timeline) = self.conversation(id).map(|conversation| conversation.timeline.clone()) else {
            return Vec::new();
        };
        let owner = Owner::Conversation(id.clone());
        let zone = self.zone.clone();
        let Status::Signed(signed) = &mut self.status else { return Vec::new() };
        if signed.home.as_ref().is_some_and(|open| open.owner == owner) {
            return Vec::new();
        }
        let tally = signed.tally(&owner, &timeline);
        let scroll = self.held.get(&Compose::Timeline(timeline.clone())).map(|held| held.scroll.clone());
        let open = Discussion::new(owner, timeline, zone, scroll.unwrap_or_default()).tally(tally);
        let first = open.first_page();
        if let Some(left) = signed.home.replace(open) {
            leave(&mut self.held, left);
        }
        self.reset_home_search();
        first.into_iter().collect()
    }

    /// Home's seat closed, its draft and scroll kept with its timeline.
    pub(crate) fn leave_home(&mut self) {
        let Status::Signed(signed) = &mut self.status else { return };
        if let Some(left) = signed.home.take() {
            leave(&mut self.held, left);
        }
        self.reset_home_search();
    }

    /// A message told in a conversation: its brief is the row's preview.
    pub(crate) fn conversation_told(&mut self, timeline: &TimelineId, message: &chat::Message) {
        let Status::Signed(signed) = &mut self.status else { return };
        let Loaded::Ready(listed) = &mut signed.talk.conversations else { return };
        let Some(conversation) = listed.iter_mut().find(|held| held.timeline == *timeline) else { return };
        if message.revision < conversation.revision {
            return;
        }
        conversation.revision = message.revision;
        if let Some(brief) = Brief::of(message) {
            conversation.last = Some(brief);
        }
    }

    pub(super) fn conversations_listed(&mut self, answer: Result<wire::Conversations, LinkError>) -> Vec<Ask> {
        let me = self.me().cloned();
        let Status::Signed(signed) = &mut self.status else { return Vec::new() };
        match answer {
            Ok(told) => {
                let read: Vec<(Conversation, TimelineStanding)> =
                    told.conversations.iter().filter_map(|c| Conversation::read(c, me.as_ref())).collect();
                for (conversation, standing) in &read {
                    let kept = signed.talk.standings.entry(conversation.timeline.clone()).or_default();
                    *kept = kept.over(*standing);
                }
                // A conversation opened while the list was read stays: it is newer than the list.
                let newer: Vec<Conversation> = match &signed.talk.conversations {
                    Loaded::Ready(held) => held
                        .iter()
                        .filter(|held| !read.iter().any(|(listed, _)| listed.id == held.id))
                        .cloned()
                        .collect(),
                    Loaded::Loading | Loaded::Failed(_) => Vec::new(),
                };
                let listed = newer.into_iter().chain(read.into_iter().map(|(conversation, _)| conversation));
                signed.talk.conversations = Loaded::Ready(listed.collect());
            }
            Err(failed) => signed.talk.conversations = Loaded::Failed(failed),
        }
        Vec::new()
    }

    pub(super) fn conversation_opened(&mut self, told: &wire::Conversation) -> Vec<Ask> {
        let read = Conversation::read(told, self.me());
        if let (Some((conversation, standing)), Status::Signed(signed)) = (read, &mut self.status) {
            signed.talk.keep(conversation, standing);
        }
        Vec::new()
    }

    pub(super) fn conversation_made(
        &mut self,
        answer: Result<Box<wire::Conversation>, LinkError>,
        told: &mut Option<Told>,
    ) -> Vec<Ask> {
        let read = answer.ok().and_then(|told| Conversation::read(&told, self.me()));
        let Some((conversation, standing)) = read else { return Vec::new() };
        let id = conversation.id.clone();
        if let Status::Signed(signed) = &mut self.status {
            signed.talk.keep(conversation, standing);
        }
        self.open_conversation(&id, told)
    }
}

#[cfg(test)]
mod tests {
    use crate::harness::sends;
    use crate::harness::{Clock, conversation_told, conversation_wire, discussion, member, said, tell, timeline_id};
    use crate::place;
    use crate::place::talk::tests::{asks, talk, talkative};
    use crate::place::{Owner, Panel, TalkMessage};
    use crate::window::{Message, PersonFrom};
    use proto::chatkord_v1 as wire;
    use proto::rules::Grant;
    use std::time::Instant;

    #[test]
    fn message_on_a_popover_opens_the_conversation_made_first_and_then_it_just_opens() {
        let clock = Clock(Instant::now());
        let (mut window, owls) = talkative(&clock);
        window.update(Message::Person(owls, member("bo"), PersonFrom::Members), clock.at());
        assert!(
            window.person().is_some_and(|card| card.foot == Some(crate::CardFoot::Message)),
            "offered on someone else's popover"
        );
        let todo = window.update(Message::PersonCardPick(crate::PersonCardPick::Foot), clock.at());
        assert!(
            matches!(&asks(&todo)[..], [ask] if sends(ask, wire::OpenConversation { user_id: "bo".into() })),
            "{todo:?}"
        );
        assert!(window.person().is_none(), "the popover is done with");
        let made = Box::new(conversation_wire("c-bo", Some("bo"), true));
        let todo = tell(&mut window, &clock, owls, talk(TalkMessage::Made(Ok(made))));
        assert!(
            matches!(&asks(&todo)[..], [ask] if matches!(ask.op(), Some(crate::harness::Body::History(read)) if read.timeline_id == timeline_id("t-c-bo").as_str())),
            "its first page: {todo:?}"
        );
        let place = &window.places()[0];
        let open = place.home_discussion().expect("the conversation is open at Home");
        assert!(matches!(&open.owner, Owner::Conversation(id) if id.as_str() == "c-bo"));
        assert_eq!(place.panel(), Panel::Discussion);
        assert!(
            place.discussion().is_some_and(|channel| matches!(channel.owner, Owner::Channel(_))),
            "the channel stays"
        );
        assert!(place.may_send(place::Pane::Home), "a conversation gives its members four words");
        assert!(place.composer_gone(open).is_none());
        let again = tell(&mut window, &clock, owls, talk(TalkMessage::Message(member("bo"))));
        assert!(asks(&again).is_empty(), "the one that exists is already open: {again:?}");
        let tell_yourself = tell(&mut window, &clock, owls, talk(TalkMessage::Message(member("Ada"))));
        assert!(asks(&tell_yourself).is_empty(), "no conversation with oneself");
    }

    #[test]
    fn a_conversation_offers_the_channels_the_account_sees_as_marks() {
        let clock = Clock(Instant::now());
        let (mut window, owls) = talkative(&clock);
        conversation_told(&mut window, &clock, owls, conversation_wire("c-bo", Some("bo"), true));
        let id = terms::ConversationId::parse("c-bo").unwrap();
        tell(&mut window, &clock, owls, talk(TalkMessage::OpenConversation(id)));
        let compose = place::Compose::Timeline(timeline_id("t-c-bo"));
        let channels = |window: &mut crate::window::Window| {
            let draft = place::DiscussionMessage::Draft("see #gen".into());
            tell(window, &clock, owls, place::Message::Home(draft));
            window.places()[0].choosing(&compose).map(|choosing| {
                choosing
                    .choices
                    .iter()
                    .filter_map(|choice| match choice {
                        place::Choice::Channel { name, category, .. } => Some((name.clone(), category.clone())),
                        _ => None,
                    })
                    .collect::<Vec<_>>()
            })
        };
        assert_eq!(channels(&mut window), Some(vec![("general".to_owned(), Some("Chat".to_owned()))]));
    }

    #[test]
    fn a_conversation_with_someone_gone_is_read_but_not_written() {
        let clock = Clock(Instant::now());
        let (mut window, owls) = talkative(&clock);
        conversation_told(&mut window, &clock, owls, conversation_wire("c-gone", None, false));
        let todo =
            tell(&mut window, &clock, owls, talk(TalkMessage::Conversations(Ok(wire::Conversations::default()))));
        assert!(asks(&todo).is_empty());
        let id = terms::ConversationId::parse("c-gone").unwrap();
        tell(&mut window, &clock, owls, talk(TalkMessage::OpenConversation(id)));
        let place = &window.places()[0];
        let open = place.home_discussion().expect("open");
        let gone = place.composer_gone(open).expect("the line stands in place of the composer");
        assert_eq!(gone.name, None, "their name was never known: the front end says it as a former member");
        assert!(!place.may_send(place::Pane::Home));
        assert!(!place.may_attach(place::Pane::Home));
        assert!(!place.may_react(place::Pane::Home));
        assert!(place.grants_of(&open.owner).holds(Grant::ChannelRead), "still read");
    }

    #[test]
    fn a_member_who_leaves_takes_their_conversation_s_composer_with_them_and_leaves_their_name() {
        let clock = Clock(Instant::now());
        let (mut window, owls) = talkative(&clock);
        conversation_told(&mut window, &clock, owls, conversation_wire("c-bo", Some("bo"), true));
        let id = terms::ConversationId::parse("c-bo").unwrap();
        tell(&mut window, &clock, owls, talk(TalkMessage::OpenConversation(id)));
        assert!(window.places()[0].may_send(place::Pane::Home));
        assert_eq!(
            window.places()[0].home_discussion().and_then(|open| open.from),
            None,
            "Home has no list to go back to"
        );
        tell(&mut window, &clock, owls, place::Message::People(place::PeopleMessage::Left(member("bo"))));
        let place = &window.places()[0];
        let gone = place.composer_gone(place.home_discussion().unwrap()).expect("no composer now");
        assert_eq!(gone.name.as_deref(), Some("Bo"), "the name it was known by");
        let open = place.home_discussion().unwrap();
        let bo = chat::Author::Member(member("bo"));
        assert_eq!(place.author(open, &bo).name.as_deref(), Some("Bo"), "and their messages keep it");
    }

    #[test]
    fn a_conversations_authors_have_no_role_colour() {
        let clock = Clock(Instant::now());
        let (mut window, owls) = talkative(&clock);
        let mut roles = crate::harness::server_roles();
        roles[2].colour = Some("#3d7fd6".into());
        tell(&mut window, &clock, owls, place::Message::Server(place::ServerMessage::RolesListed(Ok(roles))));
        conversation_told(&mut window, &clock, owls, conversation_wire("c-bo", Some("bo"), true));
        let id = terms::ConversationId::parse("c-bo").unwrap();
        tell(&mut window, &clock, owls, talk(TalkMessage::OpenConversation(id)));
        let place = &window.places()[0];
        let bo = chat::Author::Member(member("bo"));
        let in_channel = place.author(place.discussion().unwrap(), &bo);
        let at_home = place.author(place.home_discussion().unwrap(), &bo);
        assert_eq!(in_channel.role_colour, Some(proto::rules::Colour::new(0x3D, 0x7F, 0xD6)), "the default role's");
        assert_eq!(at_home.role_colour, None, "a conversation has no roles");
        assert_eq!((at_home.name.as_deref(), at_home.colour), (Some("Bo"), in_channel.colour), "all else the same");
    }

    #[test]
    fn a_conversation_opened_leaves_the_servers_channel_in_its_seat_and_takes_the_home_seat() {
        let clock = Clock(Instant::now());
        let (mut window, owls) = talkative(&clock);
        conversation_told(&mut window, &clock, owls, conversation_wire("c-bo", Some("bo"), true));
        let before = window.places()[0].discussion().map(|open| open.owner.clone());
        assert!(matches!(before, Some(Owner::Channel(_))), "a channel is open");
        let id = terms::ConversationId::parse("c-bo").unwrap();
        let todo = tell(&mut window, &clock, owls, talk(TalkMessage::OpenConversation(id)));
        assert!(
            matches!(&asks(&todo)[..], [ask] if matches!(ask.op(), Some(crate::harness::Body::History(read)) if read.timeline_id == timeline_id("t-c-bo").as_str())),
            "its first page: {todo:?}"
        );
        let place = &window.places()[0];
        assert_eq!(place.discussion().map(|open| open.owner.clone()), before, "the server's content is untouched");
        assert_eq!(place.roll(), None);
        assert!(matches!(place.home_discussion().map(|open| &open.owner), Some(Owner::Conversation(_))));
    }

    #[test]
    fn the_conversations_unread_are_counted_by_conversation_not_by_message() {
        let clock = Clock(Instant::now());
        let (mut window, owls) = talkative(&clock);
        for (id, with, unread) in [("c-bo", "bo", 3), ("c-cy", "cy", 1), ("c-di", "di", 0)] {
            let mut told = conversation_wire(id, Some(with), true);
            told.standing = Some(wire::TimelineStanding {
                timeline_id: told.timeline_id.clone(),
                read: 1,
                unread,
                mentions: unread,
                followed: false,
            });
            conversation_told(&mut window, &clock, owls, told);
        }
        assert_eq!(window.places()[0].unread_conversations(), 2, "two conversations hold something unread");
    }

    #[test]
    fn the_list_is_asked_for_again_on_try_again() {
        let clock = Clock(Instant::now());
        let (mut window, owls) = talkative(&clock);
        tell(&mut window, &clock, owls, talk(TalkMessage::Conversations(Err(terms::LinkError::Connect))));
        assert!(matches!(window.places()[0].conversation_rows(), place::Rows::Failed(_)));
        let todo = tell(&mut window, &clock, owls, talk(TalkMessage::ListConversationsAgain));
        assert!(matches!(&asks(&todo)[..], [ask] if sends(ask, wire::ListConversations {})), "{todo:?}");
        assert!(matches!(window.places()[0].conversation_rows(), place::Rows::Loading));
    }

    #[test]
    fn a_listed_preview_is_its_first_line_shown_as_a_told_one_is() {
        let told = wire::Preview { user_id: Some("bo".into()), text: "# **hi** `x`\nmore".into(), created_at: 1 };
        assert_eq!(super::Brief::read(&told).text, "hi x");
    }

    #[test]
    fn a_message_told_in_a_conversation_is_its_rows_preview_and_a_first_message_is_found() {
        let clock = Clock(Instant::now());
        let (mut window, owls) = talkative(&clock);
        conversation_told(&mut window, &clock, owls, conversation_wire("c-bo", Some("bo"), true));
        let direct = place::DiscussionMessage::Told {
            timeline: timeline_id("t-c-bo"),
            message: Box::new(said(2, 2, "bo", "**psst** over here")),
        };
        tell(&mut window, &clock, owls, discussion(direct));
        let place::Rows::Ready(rows) = window.places()[0].conversation_rows() else { panic!("listed") };
        assert_eq!(rows[0].preview.map(|line| (line.mine, line.text)), Some((false, "psst over here")));
        let mine = place::DiscussionMessage::Told {
            timeline: timeline_id("t-c-bo"),
            message: Box::new(said(3, 3, "Ada", "ok")),
        };
        tell(&mut window, &clock, owls, discussion(mine));
        let place::Rows::Ready(rows) = window.places()[0].conversation_rows() else { panic!("listed") };
        assert_eq!(rows[0].preview.map(|line| (line.mine, line.text)), Some((true, "ok")));
    }
}
