//! What the front end is to put on the clipboard, and what is said once it went.

use super::*;
use crate::Owner;
use terms::{Leads, Link};

/// What the front end is to put on the clipboard, and for what.
#[derive(Debug)]
pub(super) struct Copying {
    pub(super) place: Option<PlaceId>,
    pub(super) text: Secret,
    pub(super) what: Copied,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Copied {
    /// A server's address: a toast says it went.
    Address,
    /// An invite's link: its Copy button says it went.
    Invite,
    /// A temporary password: its Copy button says it went.
    Temporary,
    /// A webhook's URL: its Copy button says it went.
    Webhook,
    /// A message's text: nothing says it went, as a selection's copy does not.
    Message,
    /// A code block's text, from the discussion in a pane: its copy button says it went.
    Code(place::Pane),
    /// A code block's text, from a topic or a bio: its copy button says it went.
    PassageCode,
    /// The client's version lines, from the settings' footer.
    ClientInfo,
    /// A member's id: a toast says it went.
    UserId,
    /// The account's username, from its own popover: a toast says it went.
    Username,
    /// The open channel's link, from its shortcut: a toast says it went.
    ChannelLink,
    /// A channel's link, from its menu's "Copy channel link": a toast says it went.
    ChannelLinkItem,
    /// A link channel's address, from its menu's "Copy link": a toast says it went.
    LinkAddress,
}

impl Window {
    /// The text the front end is to put on the clipboard, reporting [`Message::Copied`].
    pub fn copying(&self) -> Option<&str> {
        self.desk.copying.as_ref().map(|copying| copying.text.expose())
    }

    /// The front end put the text on the clipboard, or could not: said where the copy was asked.
    pub(super) fn copied(&mut self, written: Result<(), NotCopied>) -> Vec<Ask> {
        let done = written.is_ok();
        let now = self.times.now;
        match self.desk.copying.take() {
            Some(Copying { place: Some(place), what: Copied::Address, .. }) if done => match self.place(place) {
                Some(place) => self.done(place.id(), Sentence::Copied(place.server().shown().to_string())),
                None => Vec::new(),
            },
            Some(Copying { place: Some(place), what: Copied::UserId, .. }) if done => {
                self.done(place, Sentence::Phrase(Phrase::UserIdCopied))
            }
            Some(Copying { place: Some(place), what: Copied::Username | Copied::ChannelLink, .. }) if done => {
                self.done(place, Sentence::Phrase(Phrase::CopiedToClipboard))
            }
            Some(Copying { place: Some(place), what: Copied::LinkAddress, .. }) if done => {
                self.done(place, Sentence::Phrase(Phrase::LinkCopied))
            }
            Some(Copying { place: Some(place), what: Copied::ChannelLinkItem, .. }) if done => {
                self.done(place, Sentence::Phrase(Phrase::ChannelLinkCopied))
            }
            Some(Copying { place: Some(place), what: Copied::Invite, .. }) => {
                if let Some(Dialog { asking: Asking::Invite(inviting), .. }) =
                    self.desk.place_dialog_mut().filter(|dialog| dialog.place == place)
                {
                    inviting.copy_done(done, now);
                }
                Vec::new()
            }
            Some(Copying { place: Some(place), what: Copied::Temporary, .. }) => {
                if let Some(Dialog { asking: Asking::Reset(resetting), .. }) =
                    self.desk.place_dialog_mut().filter(|dialog| dialog.place == place)
                {
                    resetting.copied = done;
                }
                Vec::new()
            }
            Some(Copying { place: Some(place), what: Copied::Code(pane), .. }) => {
                if let Some(open) =
                    self.places.iter_mut().find(|held| held.id() == place).and_then(|held| held.pane_mut(pane))
                {
                    open.code_copy_done(done, now);
                }
                Vec::new()
            }
            Some(Copying { what: Copied::PassageCode, .. }) => {
                self.passage_code_done(done, now);
                Vec::new()
            }
            Some(Copying { place: Some(place), what: Copied::Webhook, .. }) => {
                if let Some(place) = self.places.iter_mut().find(|held| held.id() == place) {
                    place.webhook_copied(done);
                }
                Vec::new()
            }
            Some(
                Copying { place: None, .. }
                | Copying {
                    what:
                        Copied::Address
                        | Copied::Message
                        | Copied::ClientInfo
                        | Copied::UserId
                        | Copied::Username
                        | Copied::ChannelLink
                        | Copied::ChannelLinkItem
                        | Copied::LinkAddress,
                    ..
                },
            )
            | None => Vec::new(),
        }
    }

    /// The link to the channel or conversation open at the server shown goes on the clipboard; nothing where none is
    /// open a thread, which has no link, or an id that cannot be written in a link.
    pub(super) fn copy_channel_link(&mut self) -> Vec<Ask> {
        let link = self.open().and_then(|place| {
            let leads = match &place.discussion()?.owner {
                Owner::Channel(channel) => Leads::Channel(channel.clone()),
                Owner::Conversation(conversation) => Leads::Conversation(conversation.clone()),
                Owner::Thread { .. } => return None,
            };
            Some((place.id(), leads))
        });
        match link {
            Some((id, leads)) => self.copy_link(id, leads, Copied::ChannelLink),
            None => Vec::new(),
        }
    }

    /// The link to `channel` of the server `id` goes on the clipboard, from its menu's "Copy channel link".
    pub(super) fn copy_link_of_channel(&mut self, id: PlaceId, channel: ChannelId) -> Vec<Ask> {
        self.copy_link(id, Leads::Channel(channel), Copied::ChannelLinkItem)
    }

    /// A link channel's address goes on the clipboard, from its menu's "Copy link".
    pub(super) fn copy_link_address(&mut self, id: PlaceId, channel: &ChannelId) -> Vec<Ask> {
        let address =
            self.place(id).and_then(|place| place.link_channel(channel)).map(|link| link.url.as_str().to_owned());
        if let Some(address) = address {
            self.desk.copying =
                Some(Copying { place: Some(id), text: Secret::new(address), what: Copied::LinkAddress });
        }
        Vec::new()
    }

    /// The link to `leads` at the server `id` is asked of the front end; nothing where an id cannot be written in a link.
    fn copy_link(&mut self, id: PlaceId, leads: Leads, what: Copied) -> Vec<Ask> {
        let link = self.place(id).and_then(|place| Link::to(&place.server().url, leads, None));
        if let Some(link) = link {
            self.desk.copying = Some(Copying { place: Some(id), text: Secret::new(link.to_string()), what });
        }
        Vec::new()
    }

    /// Copy on a made webhook's dialog: its URL goes on the clipboard.
    pub(super) fn copy_webhook(&mut self, id: PlaceId) -> Vec<Ask> {
        let url = self.place(id).and_then(Place::webhook_url).cloned();
        if let Some(text) = url {
            self.desk.copying = Some(Copying { place: Some(id), text, what: Copied::Webhook });
        }
        Vec::new()
    }

    /// Copy on the selected text of the discussion in `pane`: it goes on the clipboard, and nothing selected copies
    /// nothing.
    pub(super) fn copy_selection(&mut self, id: PlaceId, pane: place::Pane) -> Vec<Ask> {
        let text = self.place(id).and_then(|place| {
            place.in_pane(pane)?.selected_text(&|emoji: &chat::EmojiId| place.emoji_picture(emoji).is_some(), &|time| {
                self.time_said(time)
            })
        });
        if let Some(text) = text {
            self.desk.copying = Some(Copying { place: Some(id), text: Secret::new(text), what: Copied::Message });
        }
        Vec::new()
    }

    /// The copy button of `message`'s `block`th code block in `pane`, in `from`: its text goes on the clipboard, which
    /// the button says once it went.
    pub(super) fn copy_code(
        &mut self,
        id: PlaceId,
        pane: place::Pane,
        (message, from, block): (chat::MessageId, place::CodeIn, usize),
    ) -> Vec<Ask> {
        let text =
            self.place(id).and_then(|place| place.in_pane(pane)).and_then(|open| open.code_text(&message, from, block));
        let open = self.places.iter_mut().find(|held| held.id() == id).and_then(|held| held.pane_mut(pane));
        if let (Some(text), Some(open)) = (text, open) {
            open.copying_code(message, from, block);
            self.desk.copying = Some(Copying { place: Some(id), text: Secret::new(text), what: Copied::Code(pane) });
        }
        Vec::new()
    }

    /// Copy on the menu of a message in `pane`: its text goes on the clipboard and the menu closes.
    pub(super) fn copy_message(
        &mut self,
        id: PlaceId,
        pane: place::Pane,
        message: &chat::MessageId,
        at: Moment,
    ) -> Vec<Ask> {
        self.desk.menu = None;
        let text = self
            .place(id)
            .and_then(|place| place.in_pane(pane))
            .and_then(place::Discussion::timeline)
            .and_then(|timeline| timeline.get(message))
            .and_then(|message| message.body.as_ref().map(|body| body.text().to_owned()));
        if let Some(text) = text {
            self.desk.copying = Some(Copying { place: Some(id), text: Secret::new(text), what: Copied::Message });
        }
        self.at(id, pane.carrying(place::DiscussionMessage::CloseMenu), at)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::harness::{Clock, chatting};
    use crate::shortcut::Shortcut;
    use std::time::Instant;

    #[test]
    fn ctrl_shift_l_copies_the_open_channels_link_and_a_toast_says_it_went() {
        let clock = Clock(Instant::now());
        let (mut window, _) = chatting(&clock);
        let open = window.open().and_then(Place::discussion).and_then(|open| open.owner.channel().cloned());
        let channel = open.expect("a channel is open");
        assert!(window.update(Message::Shortcut(Shortcut::CopyChannelLink), clock.at()).is_empty());
        let link = Link::parse(window.copying().expect("the link is asked for")).expect("it reads back");
        assert_eq!(link.leads, Leads::Channel(channel));
        assert_eq!(link.message, None);
        assert_eq!(window.toast(), None, "nothing is said before it went");
        window.update(Message::Copied(Ok(())), clock.at());
        let said = window.toast().map(|toast| toast.said().in_english());
        assert_eq!((window.copying(), said.as_deref()), (None, Some("Copied to clipboard")));
        window.update(Message::Shortcut(Shortcut::CopyChannelLink), clock.at());
        window.update(Message::Copied(Err(NotCopied)), clock.at());
        assert_eq!(window.copying(), None, "a failed copy says nothing, as the message's does");
    }

    #[test]
    fn ctrl_shift_l_copies_nothing_where_no_channel_is_open() {
        let clock = Clock(Instant::now());
        let (mut window, _) = Window::launch(Vec::new(), None, clock.0);
        window.update(Message::Shortcut(Shortcut::CopyChannelLink), clock.at());
        assert_eq!(window.copying(), None);
    }
}
