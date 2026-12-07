//! What the front end is to put on the clipboard, and what is said once it went.

use super::*;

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
    /// The client's version lines, from the settings' footer.
    ClientInfo,
    /// A member's id: a toast says it went.
    UserId,
    /// The account's username, from its own popover: a toast says it went.
    Username,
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
            Some(Copying { place: Some(place), what: Copied::Username, .. }) if done => {
                self.done(place, Sentence::Phrase(Phrase::CopiedToClipboard))
            }
            Some(Copying { place: Some(place), what: Copied::Invite, .. }) => {
                if let Some(Dialog { asking: Asking::Invite(inviting), .. }) =
                    self.desk.dialog.as_mut().filter(|dialog| dialog.place == place)
                {
                    inviting.copy_done(done, now);
                }
                Vec::new()
            }
            Some(Copying { place: Some(place), what: Copied::Temporary, .. }) => {
                if let Some(Dialog { asking: Asking::Reset(resetting), .. }) =
                    self.desk.dialog.as_mut().filter(|dialog| dialog.place == place)
                {
                    resetting.copied = done;
                }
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
                    what: Copied::Address | Copied::Message | Copied::ClientInfo | Copied::UserId | Copied::Username,
                    ..
                },
            )
            | None => Vec::new(),
        }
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
            place.in_pane(pane)?.selected_text(&|emoji: &chat::EmojiId| place.emoji_picture(emoji).is_some())
        });
        if let Some(text) = text {
            self.desk.copying = Some(Copying { place: Some(id), text: Secret::new(text), what: Copied::Message });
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
