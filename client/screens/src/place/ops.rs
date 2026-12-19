//! What a place asks of its server, op by op: each the op as the schema has it, built from the screen's own values, and
//! the message its answer becomes. The one place a screen's value becomes a wire value and a reply a screen's.

use super::effects::{Asked, done};
use super::*;
use proto::chatkord_v1 as wire;
use proto::chatkord_v1::history;

/// An op asked as `Ask`, its answer becoming `answer`'s message.
fn op<A, M>(op: A, answer: impl FnOnce(Result<A::Reply, LinkError>) -> M + Send + 'static) -> Ask
where
    A: proto::ops::Ask,
    M: Into<Message>,
{
    Ask::Op(Asked::new(op, answer))
}

/// The server's channels, as the list shows them.
pub(crate) fn list_channels() -> Ask {
    op(wire::ChannelsList {}, |listed| LobbyMessage::Channels(listed.map(|summary| Box::new(crate::listed(&summary)))))
}

/// The roles, in their order.
pub(crate) fn list_roles() -> Ask {
    op(wire::ListRoles {}, |listed| ServerMessage::RolesListed(listed.map(|roles| roles.entries)))
}

/// A channel's overwrites.
pub(crate) fn list_overwrites(channel: ChannelId) -> Ask {
    let ask = wire::ListChannelOverwrites { channel_id: channel.as_str().to_owned() };
    op(ask, move |listed| ServerMessage::Overwrites { channel, listed: listed.map(|read| read.entries) })
}

/// A page of the members every member sees, after `after`.
pub(crate) fn list_people(after: Option<crate::Cursor>) -> Ask {
    op(wire::ListPeople { after: after.map(crate::Cursor::into_wire) }, |page| {
        PeopleMessage::Page(page.map(|people| PeoplePage::from(&people)))
    })
}

/// A page of the server's emoji, after `after`.
pub(crate) fn list_emoji(after: Option<crate::Cursor>) -> Ask {
    op(wire::ListEmoji { after: after.map(crate::Cursor::into_wire) }, |page| {
        EmojiMessage::Page(page.map(|page| EmojiPage::from(&page)))
    })
}

/// How much the server and each channel alert this account.
pub(crate) fn get_notify() -> Ask {
    op(wire::GetNotify {}, |read| NotifyMessage::Read(read.map(|read| Notifying::read(&read))))
}

/// Sets the account's settings for the server, whole.
pub(crate) fn set_server_notify(settings: proto::notify::ServerSettings) -> Ask {
    op(wire::SetServerNotify { settings: Some(settings.wire()) }, |answer| NotifyMessage::Set(done(answer)))
}

/// Sets the account's settings for `channel`, whole.
pub(crate) fn set_channel_notify(channel: &ChannelId, settings: proto::notify::ChannelSettings) -> Ask {
    let settings = Some(settings.wire(channel.as_str().to_owned()));
    op(wire::SetChannelNotify { settings }, |answer| NotifyMessage::Set(done(answer)))
}

/// Sets the account's settings for `category`, whole.
pub(crate) fn set_category_notify(category: &CategoryId, settings: proto::notify::CategorySettings) -> Ask {
    let settings = Some(settings.wire(category.as_str().to_owned()));
    op(wire::SetCategoryNotify { settings }, |answer| NotifyMessage::Set(done(answer)))
}

/// The account's Favourites here.
pub(crate) fn get_favourites() -> Ask {
    op(wire::GetFavourites {}, |read| FavouritesMessage::Read(read.and_then(held_of)))
}

/// Sets the account's Favourites here, whole, at `version` as this device read it.
pub(crate) fn set_favourites(place: wire::FavouritePlace, version: u64) -> Ask {
    op(wire::SetFavourites { place: Some(place), version }, |answer| FavouritesMessage::Set(answer.and_then(held_of)))
}

/// The place a reply states, as this device holds it; one with no place is a server not keeping the protocol.
fn held_of(told: wire::Favourites) -> Result<Starred, LinkError> {
    let place = told.place.ok_or(LinkError::Malformed)?;
    Ok(Starred { kept: Kept::read(&place), version: told.version })
}

/// How the account keeps the channel list here.
pub(crate) fn get_view() -> Ask {
    op(wire::GetChannelListView {}, |read| ViewMessage::Read(read.map(|told| ListView::read(&told))))
}

/// Changes how the account keeps the channel list here: folds the categories `fold`, opens those in `unfold`, and sets
/// whether muted channels are hidden where `hide_muted` says; the rest stays as the server has it.
pub(crate) fn set_view(fold: &[CategoryId], unfold: &[CategoryId], hide_muted: Option<bool>) -> Ask {
    let ids = |categories: &[CategoryId]| categories.iter().map(|id| id.as_str().to_owned()).collect();
    op(wire::SetChannelListView { fold: ids(fold), unfold: ids(unfold), hide_muted }, |answer| {
        ViewMessage::Set(answer.map(|told| ListView::read(&told)))
    })
}

/// Marks every channel and followed thread of the server read.
pub(crate) fn mark_server_read() -> Ask {
    op(wire::MarkServerRead {}, |answer| ReadMessage::Marked(done(answer)))
}

/// Marks every channel of `category` read.
pub(crate) fn mark_category_read(category: &CategoryId) -> Ask {
    op(wire::MarkCategoryRead { category_id: category.as_str().to_owned() }, |answer| ReadMessage::Marked(done(answer)))
}

/// This account's conversations.
pub(crate) fn list_conversations() -> Ask {
    op(wire::ListConversations {}, TalkMessage::Conversations)
}

/// The threads this account follows.
pub(crate) fn list_followed() -> Ask {
    op(wire::ListFollowed {}, TalkMessage::Followed)
}

/// The conversation with `member`, made first when there is none.
pub(crate) fn open_conversation(member: &MemberId) -> Ask {
    op(wire::OpenConversation { user_id: member.as_str().to_owned() }, |made| TalkMessage::Made(made.map(Box::new)))
}

/// Follows a thread, or stops following it.
pub(crate) fn follow_thread(timeline: TimelineId, follow: bool) -> Ask {
    let ask = wire::FollowThread { timeline_id: timeline.as_str().to_owned(), follow };
    op(ask, move |answer| TalkMessage::FollowAnswered { timeline, follow, answer: done(answer) })
}

/// Chooses how the account is shown.
pub(crate) fn set_status(chosen: proto::status::Chosen) -> Ask {
    let ask = wire::SetStatus { choice: chosen.choice.to_wire() as i32, until: chosen.until };
    op(ask, |answer| TalkMessage::StatusSet(done(answer)))
}

/// Sets the account's custom status to `status`, else clears it.
pub(crate) fn set_custom_status(status: Option<&proto::status::Worded>) -> Ask {
    let status = status.map(proto::status::Worded::to_wire);
    op(wire::SetCustomStatus { status }, |answer| TalkMessage::StatusSet(done(answer)))
}

/// A page of a timeline's history at `anchor`, as many as the server gives at once; `end` is the end it extends.
pub(crate) fn history(timeline: TimelineId, anchor: terms::Anchor, end: Option<chat::End>) -> Ask {
    let anchor = match anchor {
        terms::Anchor::Newest => None,
        terms::Anchor::Before(place) => Some(history::Anchor::Before(place)),
        terms::Anchor::After(place) => Some(history::Anchor::After(place)),
        terms::Anchor::Around(place) => Some(history::Anchor::Around(place)),
    };
    let ask = wire::History { timeline_id: timeline.as_str().to_owned(), anchor, limit: 0 };
    op(ask, move |page| {
        let page = page.map(|page| chat::Page::from(&page));
        Message::Discussion(DiscussionMessage::Page { timeline, end, page })
    })
}

/// The message at `place` in `timeline`, if kept, in a page of at most one: what a reply quotes.
pub(crate) fn quoted(timeline: TimelineId, place: u64) -> Ask {
    let anchor = Some(history::Anchor::Around(place));
    let ask = wire::History { timeline_id: timeline.as_str().to_owned(), anchor, limit: 1 };
    op(ask, move |page| {
        let page = page.map(|page| chat::Page::from(&page));
        Message::Discussion(DiscussionMessage::Quoted { timeline, place, page })
    })
}

/// Every message of `timeline` changed after the revision `since`, or a word to read it again.
pub(crate) fn catch_up(timeline: TimelineId, since: u64) -> Ask {
    let ask = wire::CatchUp { timeline_id: timeline.as_str().to_owned(), since };
    op(ask, move |changes| {
        let changes = changes.map(|changes| Caught::from(&changes));
        Message::Discussion(DiscussionMessage::CaughtUp { timeline, changes })
    })
}

/// Deletes a message, answered with its tombstone.
pub(crate) fn delete_message(message_id: String) -> Ask {
    op(wire::DeleteMessage { message_id }, |changed| {
        let changed = changed.and_then(|message| read_message(&message));
        Message::Discussion(DiscussionMessage::Changed(changed.map(Box::new)))
    })
}

/// A message the server answered with, read at the edge: one out of shape is a server not keeping the protocol.
pub fn read_message(message: &wire::Message) -> Result<chat::Message, LinkError> {
    chat::Message::try_from(message).map_err(|_| LinkError::Malformed)
}

/// Reacts to a message with an emoji, else takes the reaction back.
pub(crate) fn react(message_id: &chat::MessageId, emoji: &chat::ReactionEmoji, add: bool) -> Ask {
    let (message_id, emoji) = (message_id.as_str().to_owned(), Some(emoji.wire()));
    let answered = |answer| Message::Discussion(DiscussionMessage::Reacted(done(answer)));
    if add {
        op(wire::React { message_id, emoji }, answered)
    } else {
        op(wire::Unreact { message_id, emoji }, answered)
    }
}

/// Pins a message, else unpins it.
pub(crate) fn pin(message_id: &chat::MessageId, pinned: bool) -> Ask {
    let message_id = message_id.as_str().to_owned();
    let answered = |answer| Message::Discussion(DiscussionMessage::Pinned(done(answer)));
    if pinned { op(wire::Pin { message_id }, answered) } else { op(wire::Unpin { message_id }, answered) }
}

/// A page of a timeline's pinned messages, before the pin time `before`.
pub(crate) fn list_pins(timeline: TimelineId, before: Option<wire::PinsBefore>) -> Ask {
    let ask = wire::ListPins { timeline_id: timeline.as_str().to_owned(), before };
    op(ask, move |page| {
        let page = page.map(|page| chat::Page::from(&page));
        Message::Discussion(DiscussionMessage::Pins { timeline, page })
    })
}

/// The page of `fields` after the match `before`, looking `among` what the server holds; none where the server would
/// refuse it. Only a server that offers `SearchAmong` is asked for one kind alone ([`Place::searches_among`]).
fn page_of(
    fields: &chat::Fields,
    before: Option<&chat::MessageId>,
    among: choices::SearchAmong,
) -> Option<wire::Search> {
    let among = match among {
        choices::SearchAmong::Channels => Some(wire::SearchAmong::AmongChannels),
        choices::SearchAmong::Conversations => Some(wire::SearchAmong::AmongConversations),
        choices::SearchAmong::Everything => None,
    };
    let ask = wire::Search {
        before: before.map(|message| wire::SearchBefore { message_id: message.as_str().to_owned() }),
        among: among.map(Into::into),
        ..ask(fields)?
    };
    proto::rules::SearchAsk::parse(&ask).ok().map(|_| ask)
}

/// What `fields` ask of the server, none when the server would refuse it as out of shape or the wire cannot say it:
/// several channels.
pub(crate) fn ask(fields: &chat::Fields) -> Option<wire::Search> {
    let timeline_id = match fields.timelines.as_slice() {
        [] => None,
        [timeline] => Some(timeline.as_str().to_owned()),
        [_, _, ..] => return None,
    };
    let has = |holding: &proto::rules::Holding| match holding {
        proto::rules::Holding::Picture => wire::Has::Picture,
        proto::rules::Holding::File => wire::Has::File,
        proto::rules::Holding::Link => wire::Has::Link,
    };
    let ask = wire::Search {
        query: fields.words.clone(),
        timeline_id,
        author_ids: fields.author_ids.iter().map(|member| member.as_str().to_owned()).collect(),
        has: fields.has.iter().map(|holding| i32::from(has(holding))).collect(),
        sent_after: fields.sent_after,
        sent_before: fields.sent_before,
        pinned: fields.pinned,
        before: None,
        among: None,
    };
    proto::rules::SearchAsk::parse(&ask).ok().map(|_| ask)
}

/// A page of the messages this account reads that `fields` ask for, after the match `before`.
pub(crate) fn search(
    fields: chat::Fields,
    before: Option<chat::MessageId>,
    pane: Pane,
    within: choices::SearchAmong,
) -> Option<Ask> {
    let ask = page_of(&fields, before.as_ref(), within)?;
    Some(op(ask, move |page| {
        let page = page.map(|page| chat::Results::from(&page));
        let answered = SearchMessage::Answered { query: Box::new(fields), before, page };
        match pane {
            Pane::Home => Message::HomeSearch(answered),
            Pane::Content | Pane::CallChat | Pane::Thread => Message::Search(answered),
        }
    }))
}

/// A page of the messages this account reads at this server that `fields` ask for, as one part of a search of many
/// servers the window gathers.
pub(crate) fn roam(fields: chat::Fields, before: Option<chat::MessageId>, within: choices::SearchAmong) -> Option<Ask> {
    let ask = page_of(&fields, before.as_ref(), within)?;
    Some(op(ask, move |page| {
        let page = page.map(|page| chat::Results::from(&page));
        Message::Search(SearchMessage::Roamed { query: Box::new(fields), before, page })
    }))
}

/// Marks `timeline` read through `revision`; a mark only rises, and the server tells the standing it makes.
pub(crate) fn mark_read(timeline: &TimelineId, revision: u64) -> Ask {
    let ask = wire::MarkRead { timeline_id: timeline.as_str().to_owned(), revision };
    Ask::Op(Asked::unheard(ask, |answer| match answer {
        Err(LinkError::Offline) | Ok(_) => {}
        Err(why) => report::note!(warn, "a read mark was not made", why = why),
    }))
}

/// Adds an emoji named `name` with the picture uploaded as `file`; the list learns it from the event every member is told.
pub(crate) fn add_emoji(name: &proto::rules::EmojiName, file: FileId) -> Ask {
    let ask = wire::AddEmoji { name: name.as_str().to_owned(), file_id: file.to_string() };
    op(ask, |answer| PageMessage::Emoji(crate::emoji_settings::Message::Added(done(answer))))
}

/// Renames an emoji.
pub(crate) fn rename_emoji(emoji: &chat::EmojiId, name: &proto::rules::EmojiName) -> Ask {
    let ask = wire::RenameEmoji { emoji_id: emoji.as_str().to_owned(), name: name.as_str().to_owned() };
    op(ask, |answer| PageMessage::Emoji(crate::emoji_settings::Message::Renamed(done(answer))))
}

/// Deletes an emoji, and its reactions with it.
pub(crate) fn delete_emoji(emoji: &chat::EmojiId) -> Ask {
    let ask = wire::DeleteEmoji { emoji_id: emoji.as_str().to_owned() };
    op(ask, |answer| PageMessage::Emoji(crate::emoji_settings::Message::Deleted(done(answer))))
}

/// Deletes this account, proved by the password in force, taking its messages too when `delete_messages`.
pub(crate) fn leave_server(password: &Secret, delete_messages: bool) -> Ask {
    let ask = wire::LeaveServer { current: password.expose().to_string(), delete_messages };
    op(ask, |answer| SessionMessage::LeaveAnswered(done(answer)))
}

/// Makes an invite to `channel` as `terms` say; the answer is the link, shown once.
pub(crate) fn create_invite(terms: &crate::invite::InviteTerms, channel: &ChannelId) -> Ask {
    let ask = wire::CreateInvite {
        role_id: terms.role().map(|role| role.as_str().to_owned()),
        note: terms.note(),
        most_uses: terms.most_uses(),
        lifetime_seconds: terms.lifetime_seconds(),
        channel_id: channel.as_str().to_owned(),
    };
    op(ask, |made| {
        PageMessage::Invited(made.map(|made| Invited { code: Secret::new(made.code), expires_at: made.expires_at }))
    })
}

/// The invites that still admit someone.
pub(crate) fn list_invites() -> Ask {
    op(wire::ListInvites {}, |listed| PageMessage::Invites(listed.map(|invites| invites.entries)))
}

/// Stops an invite.
pub(crate) fn delete_invite(invite: &InviteId) -> Ask {
    op(wire::RevokeInvite { invite_id: invite.as_str().to_owned() }, |answer| PageMessage::InviteDeleted(done(answer)))
}

/// Changes the password, proved by the one in force.
pub(crate) fn change_password(current: &Secret, new: &Secret) -> Ask {
    let ask = wire::ChangePassword { password: new.expose().to_string(), current: current.expose().to_string() };
    op(ask, |answer| PageMessage::PasswordChanged(done(answer)))
}

/// Edits this account's profile in one write; what the server answers reaches the form saving it.
pub(crate) fn edit_profile(edit: wire::EditProfile) -> Ask {
    op(edit, |answer| PageMessage::Saved { form: Form::Profile, answer: done(answer) })
}

/// Sets the picture others see this account with, or with none takes it off: shown at once, apart from the form.
pub(crate) fn edit_profile_picture(picture: Option<FileId>) -> Ask {
    let picture = Some(wire::FileChange { file_id: picture.map(|picture| picture.to_string()) });
    op(wire::EditProfile { picture, ..Default::default() }, |answer| PageMessage::ProfilePictureSet(done(answer)))
}

/// Sets the colour others see this account in, or with none takes it off: shown at once, apart from the form.
pub(crate) fn edit_profile_colour(colour: Option<proto::rules::Colour>) -> Ask {
    let colour = Some(wire::ColourChange { colour: colour.map(|colour| colour.to_string()) });
    op(wire::EditProfile { colour, ..Default::default() }, |answer| PageMessage::ProfileColourSet(done(answer)))
}

/// What a member's profile holds beyond what the people list says.
pub(crate) fn get_profile(member: &MemberId) -> Ask {
    op(wire::GetProfile { user_id: member.as_str().to_owned() }, PageMessage::ProfileRead)
}

/// A member's profile, for their card.
pub(crate) fn profile_of(member: &MemberId) -> Ask {
    let user_id = member.clone();
    op(wire::GetProfile { user_id: member.as_str().to_owned() }, move |answer| PeopleMessage::Profile {
        user_id,
        answer,
    })
}

/// This account's private note on a member set, or cleared with none.
pub(crate) fn set_note(member: &MemberId, note: Option<String>) -> Ask {
    let user_id = member.clone();
    op(wire::SetNote { user_id: member.as_str().to_owned(), note }, move |answer| PeopleMessage::NoteSet {
        user_id,
        answer: answer.map(drop),
    })
}

/// Edits the server in one write; what the server answers reaches the form saving it.
pub(crate) fn edit_server(edit: wire::EditServer) -> Ask {
    op(edit, |answer| PageMessage::Saved { form: Form::Server, answer: done(answer) })
}

/// The server's hosting facts and the switches an administrator has set off.
pub(crate) fn get_server_hosting() -> Ask {
    op(wire::GetServerHosting {}, PageMessage::ServerHostingListed)
}

/// Sets the server's hosting facts whole.
pub(crate) fn set_server_hosting(hosting: wire::Hosting) -> Ask {
    op(wire::SetServerHosting { hosting: Some(hosting) }, |answer| PageMessage::ServerHostingSet(done(answer)))
}

/// Sets the operator's notice whole, or removes it with none; the server tells every session at once.
pub(crate) fn set_notice(notice: Option<wire::NoticeText>) -> Ask {
    op(wire::SetNotice { notice }, |answer| PageMessage::NoticeSet(done(answer)))
}

/// Every webhook of the server, without its secret.
pub(crate) fn list_webhooks() -> Ask {
    op(wire::ListWebhooks {}, |listed| PageMessage::WebhooksListed(listed.map(|listed| listed.webhooks)))
}

/// A webhook made, with the secret that is shown this once.
fn webhook_made(made: Result<wire::WebhookMade, LinkError>) -> PageMessage {
    let made = made.and_then(|made| {
        let token = Secret::new(made.token);
        made.webhook.map(|webhook| (webhook, token)).ok_or(LinkError::Malformed)
    });
    PageMessage::WebhookMade(made)
}

/// Makes a webhook in `channel`.
pub(crate) fn create_webhook(channel: &ChannelId, name: String, mention_everyone: bool) -> Ask {
    let ask = wire::CreateWebhook { channel_id: channel.as_str().to_owned(), name, mention_everyone };
    op(ask, webhook_made)
}

/// Gives a webhook a new secret, which stops the old one at once.
pub(crate) fn regenerate_webhook(webhook: &crate::webhooks::WebhookId) -> Ask {
    op(wire::RegenerateWebhook { webhook_id: webhook.as_str().to_owned() }, webhook_made)
}

/// Deletes a webhook: its URL stops working, and the posts it made stay.
pub(crate) fn delete_webhook(webhook: &crate::webhooks::WebhookId) -> Ask {
    op(wire::DeleteWebhook { webhook_id: webhook.as_str().to_owned() }, |answer| {
        PageMessage::WebhookDeleted(done(answer))
    })
}

/// Gives the member `user_id` the role `role`, or takes it; `name` is what the answer says of the member.
pub(crate) fn set_role(user_id: &MemberId, role: &RoleId, name: String, held: bool) -> Ask {
    let ask = wire::SetRole { user_id: user_id.as_str().to_owned(), role_id: role.as_str().to_owned(), held };
    op(ask, move |answer| PageMessage::RoleSet { name, answer: done(answer) })
}

/// Gives the member `user_id` a temporary password, answered once to hand over.
pub(crate) fn reset_password(user_id: &MemberId) -> Ask {
    op(wire::ResetPassword { user_id: user_id.as_str().to_owned() }, |reset| {
        PageMessage::PasswordReset(reset.map(|reset| Secret::new(reset.temporary_password)))
    })
}

/// Hands ownership of the server to `user_id`, proved by the password in force.
pub(crate) fn transfer_ownership(user_id: &MemberId, password: &Secret) -> Ask {
    let ask = wire::TransferOwnership { user_id: user_id.as_str().to_owned(), current: password.expose().to_string() };
    op(ask, |answer| PageMessage::Transferred(done(answer)))
}

/// Signs `user_id` out of every session they hold.
pub(crate) fn kick(user_id: &MemberId) -> Ask {
    op(wire::Kick { user_id: user_id.as_str().to_owned() }, |answer| PageMessage::Kicked(done(answer)))
}

/// Bans `user_id`, or unbans them, proved by the password in force.
pub(crate) fn set_banned(user_id: &MemberId, banned: bool, password: &Secret) -> Ask {
    let ask = wire::SetBanned { user_id: user_id.as_str().to_owned(), banned, current: password.expose().to_string() };
    op(ask, |answer| PageMessage::BanSet(done(answer)))
}

/// Mutes or deafens `user_id` in voice for everyone, or lifts that, or takes them out of the room they are in.
pub(crate) fn moderate(user_id: MemberId, act: Moderation) -> Ask {
    let target = user_id.as_str().to_owned();
    let told = move |answer| ServerMessage::Moderated { user_id, act, answer: done(answer) };
    match act {
        Moderation::Mute(muted) => op(wire::VoiceMuteMember { user_id: target, muted }, told),
        Moderation::Deafen(deafened) => op(wire::VoiceDeafenMember { user_id: target, deafened }, told),
        Moderation::TakeOut => op(wire::VoiceTakeOut { user_id: target }, told),
    }
}

/// Makes a role named `name`, holding no word, just above the default role.
pub(crate) fn create_role(name: String) -> Ask {
    let ask = wire::CreateRole { name, colour: None };
    op(ask, |made| PageMessage::RoleCreated(made.map(|roles| roles.entries)))
}

/// Edits the roles, and their order, in one write; what the server answers reaches the form saving them.
pub(crate) fn edit_roles(edit: wire::EditRoles) -> Ask {
    op(edit, |answer| PageMessage::Saved { form: Form::Roles, answer: done(answer) })
}

/// Deletes a role; its holders lose it.
pub(crate) fn delete_role(role: &RoleId) -> Ask {
    op(wire::DeleteRole { role_id: role.as_str().to_owned() }, |answer| PageMessage::RoleDeleted(done(answer)))
}

/// Makes a channel of `kind`, last in `category`, seen or written in as `access` says from its start and allowed to
/// `role` too; a link channel opens `url`.
pub(crate) fn create_channel(
    kind: ChannelKind,
    name: String,
    category: &CategoryId,
    access: Option<Access>,
    role: Option<&RoleId>,
    url: Option<&proto::rules::ChannelUrl>,
) -> Ask {
    let ask = wire::ChannelCreate {
        kind: kind.into(),
        name,
        category_id: category.as_str().to_owned(),
        access: access.map(|access| access.wire().into()),
        role_id: role.map(|role| role.as_str().to_owned()),
        url: url.map(|url| url.as_str().to_owned()),
    };
    op(ask, PageMessage::ChannelCreated)
}

/// Sets what each target in `edits` may do in `channel`, whole, in one write; what the server answers reaches the
/// form saving them, or the dialog that made the channel.
pub(crate) fn edit_channel_access(channel: ChannelId, edits: Vec<wire::OverwriteEdit>) -> Ask {
    let ask = wire::EditChannelAccess { channel_id: channel.as_str().to_owned(), edits };
    op(ask, move |answer| PageMessage::Saved { form: Form::Access(channel), answer: done(answer) })
}

/// Makes a category named `name`, last in the order.
pub(crate) fn create_category(name: String) -> Ask {
    op(wire::CategoryCreate { name }, PageMessage::CategoryCreated)
}

/// Renames a category.
pub(crate) fn rename_category(category: &CategoryId, name: String) -> Ask {
    let edit = wire::EditChannel { name: Some(name), ..Default::default() };
    edit_named(&ListKey::Category(category.clone()), edit, PageMessage::CategoryRenamed)
}

/// Deletes a category, keeping its channels: they move to the top of the list, in no category.
pub(crate) fn delete_category(category: &CategoryId) -> Ask {
    op(wire::CategoryDelete { category_id: category.as_str().to_owned() }, |answer| {
        PageMessage::CategoryDeleted(done(answer))
    })
}

/// Moves a channel into `category` (none: out of every category, to the top), just before the channel `before` there,
/// or last; `version` is the list's as read.
pub(crate) fn move_channel(
    id: &ChannelId,
    category: Option<&CategoryId>,
    before: Option<&ChannelId>,
    version: u64,
) -> Ask {
    let ask = wire::ChannelMove {
        channel_id: id.as_str().to_owned(),
        category_id: category.map(|category| category.as_str().to_owned()),
        before: before.map(|channel| channel.as_str().to_owned()),
        version,
    };
    op(ask, |answer| LobbyMessage::Moved(done(answer)))
}

/// Moves a category just before the category `before`, or last; `version` is the list's as read.
pub(crate) fn move_category(id: &CategoryId, before: Option<&CategoryId>, version: u64) -> Ask {
    let ask = wire::CategoryMove {
        category_id: id.as_str().to_owned(),
        before: before.map(|category| category.as_str().to_owned()),
        version,
    };
    op(ask, |answer| LobbyMessage::Moved(done(answer)))
}

/// Renames a channel.
pub(crate) fn rename_channel(channel: &ChannelId, name: String) -> Ask {
    let edit = wire::EditChannel { name: Some(name), ..Default::default() };
    edit_named(&ListKey::Channel(channel.clone()), edit, PageMessage::ChannelRenamed)
}

/// `edit` of the channel or category `key` names, its answer becoming the message `answer` makes of it.
fn edit_named(key: &ListKey, mut edit: wire::EditChannel, answer: fn(Result<(), LinkError>) -> PageMessage) -> Ask {
    edit.which = Some(which(key));
    op(edit, move |reply| answer(done(reply)))
}

/// What an edit of a channel or category names.
fn which(key: &ListKey) -> wire::edit_channel::Which {
    match key {
        ListKey::Channel(id) => wire::edit_channel::Which::ChannelId(id.as_str().to_owned()),
        ListKey::Category(id) => wire::edit_channel::Which::CategoryId(id.as_str().to_owned()),
    }
}

/// Edits a channel or category in one write; what the server answers reaches the window saving it.
pub(crate) fn edit_channel(key: ListKey, mut edit: wire::EditChannel) -> Ask {
    edit.which = Some(which(&key));
    op(edit, move |answer| PageMessage::Saved { form: Form::Channel(key), answer: done(answer) })
}

/// Deletes a channel; everyone in its voice room is taken out.
pub(crate) fn delete_channel(channel: &ChannelId) -> Ask {
    op(wire::ChannelDelete { channel_id: channel.as_str().to_owned() }, |answer| {
        PageMessage::ChannelDeleted(done(answer))
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::harness::wire as proto_wire;
    use proto::chatkord_v1::wire_message::Body;

    fn answered(ask: Ask, reply: Result<Body, LinkError>) -> Option<Message> {
        match ask {
            Ask::Op(asked) => asked.answered(reply),
            other => panic!("not one op: {other:?}"),
        }
    }

    #[test]
    fn a_search_in_one_channel_asks_its_timeline_and_one_in_several_is_not_asked() {
        let timeline = |name: &str| terms::TimelineId::parse(name).unwrap();
        let one =
            chat::Fields { words: "dice".into(), timelines: vec![timeline("general")], ..chat::Fields::default() };
        assert_eq!(ask(&one).and_then(|search| search.timeline_id).as_deref(), Some("general"));
        let several = chat::Fields { timelines: vec![timeline("general"), timeline("random")], ..one };
        assert_eq!(ask(&several), None, "the wire holds one timeline");
    }

    #[test]
    fn an_answer_reaches_the_message_its_op_feeds_with_what_the_ask_carried() {
        let ask = edit_channel_access(ChannelId::parse("c1").unwrap(), Vec::new());
        assert!(matches!(ask.op(), Some(Body::EditChannelAccess(edit)) if edit.channel_id == "c1"));
        let told = answered(ask, Ok(Body::Ok(proto_wire::Ok {})));
        assert!(matches!(
            told,
            Some(Message::Page(PageMessage::Saved { form: Form::Access(channel), answer: Ok(()) })) if channel.as_str() == "c1"
        ));
    }

    #[test]
    fn a_rename_is_one_edit_of_the_name_alone_answered_as_a_rename() {
        let ask = rename_category(&CategoryId::parse("k1").unwrap(), "Chat".into());
        assert!(matches!(
            ask.op(),
            Some(Body::EditChannel(edit))
                if edit.name.as_deref() == Some("Chat")
                    && edit.topic.is_none()
                    && edit.limit.is_none()
                    && matches!(&edit.which, Some(proto_wire::edit_channel::Which::CategoryId(id)) if id == "k1")
        ));
        let told = answered(ask, Ok(Body::Ok(proto_wire::Ok {})));
        assert!(matches!(told, Some(Message::Page(PageMessage::CategoryRenamed(Ok(()))))));
    }

    #[test]
    fn a_refusal_is_the_answer_and_a_reply_of_another_op_is_malformed() {
        let refused = LinkError::Refused(proto_wire::ErrorCode::NotAuthorized);
        let told = answered(kick(&MemberId::parse("bo").unwrap()), Err(refused.clone()));
        assert!(matches!(told, Some(Message::Page(PageMessage::Kicked(Err(why)))) if why == refused));
        let told = answered(kick(&MemberId::parse("bo").unwrap()), Ok(Body::Roles(proto_wire::Roles::default())));
        assert!(matches!(told, Some(Message::Page(PageMessage::Kicked(Err(LinkError::Malformed))))));
    }

    #[test]
    fn a_webhook_made_with_no_webhook_in_it_is_malformed_and_one_with_it_keeps_its_secret() {
        let ask = || create_webhook(&ChannelId::parse("c1").unwrap(), "Build".into(), false);
        let made = |webhook| Ok(Body::WebhookMade(proto_wire::WebhookMade { webhook, token: "secret".into() }));
        let told = answered(ask(), made(None));
        assert!(matches!(told, Some(Message::Page(PageMessage::WebhookMade(Err(LinkError::Malformed))))));
        let told = answered(ask(), made(Some(proto_wire::Webhook::default())));
        assert!(
            matches!(told, Some(Message::Page(PageMessage::WebhookMade(Ok((_, token))))) if token.expose() == "secret")
        );
    }

    #[test]
    fn a_read_mark_tells_the_window_nothing_whatever_the_answer() {
        let ask = || mark_read(&TimelineId::parse("t1").unwrap(), 5);
        assert!(answered(ask(), Ok(Body::Ok(proto_wire::Ok {}))).is_none());
        assert!(answered(ask(), Err(LinkError::Timeout)).is_none());
    }
}
