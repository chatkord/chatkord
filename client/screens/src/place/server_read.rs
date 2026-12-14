//! A whole server marked read: every channel and followed thread at once, in one op. The standings that change come
//! back as the server tells them, so nothing is shown here before they do.

use super::*;

/// What the server says of a whole-server read.
#[derive(Clone, Debug)]
pub enum ReadMessage {
    /// The server's answer to "Mark as read": done, or why not.
    Marked(Result<(), LinkError>),
}

impl Place {
    /// Whether anything here is unread, in a channel muted or not or in a followed thread: what "Mark as read" is
    /// offered for.
    pub fn has_unread(&self) -> bool {
        let Status::Signed(signed) = &self.status else { return false };
        let channels = match &signed.lobby {
            Lobby::Ready(listed) => listed.standings.values().any(|standing| standing.unread > 0),
            _ => false,
        };
        channels || signed.talk.standings.values().any(|standing| standing.followed && standing.unread > 0)
    }

    /// Whether this server can read every channel and thread at once: it offers the op, and an account is signed in.
    pub fn marks_server_read(&self) -> bool {
        self.keeps_view() && self.signed_in()
    }

    /// The ask that marks the whole server read, where it can.
    pub(crate) fn mark_server_read(&self) -> Vec<Ask> {
        if self.marks_server_read() { vec![ops::mark_server_read()] } else { Vec::new() }
    }

    /// The server's answer: a refusal is one line, said in the client's words for the wire's code.
    pub(super) fn on_read(&mut self, message: ReadMessage, told: &mut Option<Told>) -> Vec<Ask> {
        let ReadMessage::Marked(answer) = message;
        if let Err(why) = answer {
            *told = Some(Told::Toast(Telling::of(design::Status::Danger, failure::said(&why))));
        }
        Vec::new()
    }
}

#[cfg(test)]
mod tests {
    use crate::harness::{Clock, chatting, tell, timeline_id};
    use crate::place::{self, TalkMessage, TimelineStanding};
    use std::time::Instant;

    #[test]
    fn a_followed_threads_unread_counts_and_one_not_followed_does_not() {
        let clock = Clock(Instant::now());
        let (mut window, owls) = chatting(&clock);
        assert!(!window.places()[0].has_unread(), "nothing unread");
        let standing = |followed| TimelineStanding { read: 1, unread: 2, followed, ..TimelineStanding::default() };
        let told = |timeline: &str, followed| {
            place::Message::Talk(TalkMessage::Standing {
                timeline: timeline_id(timeline),
                standing: standing(followed),
            })
        };
        tell(&mut window, &clock, owls, told("t-left", false));
        assert!(!window.places()[0].has_unread(), "a thread not followed is not the server's to mark");
        tell(&mut window, &clock, owls, told("t-kept", true));
        assert!(window.places()[0].has_unread(), "a followed thread's reply is");
    }
}
