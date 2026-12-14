//! A link to a channel, a conversation or a message of a server, made and read back: the one owner of its form.

use crate::address::ServerUrl;
use crate::id::{ChannelId, ConversationId};
use std::fmt;

/// Where a link leads inside a server.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Leads {
    /// A text channel.
    Channel(ChannelId),
    /// A conversation.
    Conversation(ConversationId),
}

/// A link to a place in a server, as `https://host/channels/{channel}[/{place}]` or
/// `https://host/channels/@me/{conversation}[/{place}]`, where `place` is the message's place in its timeline.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Link {
    /// Whether the link says `https`, else `http`.
    pub encrypted: bool,
    /// The server's host, with its port where it has one, in lower case.
    pub host: String,
    /// The channel or conversation.
    pub leads: Leads,
    /// The message the link points at, by its place in the timeline.
    pub message: Option<u64>,
}

/// How long a pasted link may be.
const MOST_BYTES: usize = 512;

impl Link {
    /// The link to `leads` (and `message` in it) on the server at `url`, as that server's own address says its scheme
    /// and host. None where reading it back would not give the same link: an id with a `/`, `?`, `#` or a space, or `@me`,
    /// or a link too long.
    pub fn to(url: &ServerUrl, leads: Leads, message: Option<u64>) -> Option<Link> {
        let made = Link { encrypted: url.encrypted(), host: url.authority().to_ascii_lowercase(), leads, message };
        (Link::parse(&made.to_string()).as_ref() == Some(&made)).then_some(made)
    }

    /// The link `text` is, with a scheme of `http` or `https`; none for any other text.
    pub fn parse(text: &str) -> Option<Link> {
        let text = text.trim();
        if text.len() > MOST_BYTES || text.chars().any(char::is_whitespace) {
            return None;
        }
        let scheme = [8, 7].into_iter().find(|&at| {
            text.get(..at).is_some_and(|head| head.eq_ignore_ascii_case(if at == 8 { "https://" } else { "http://" }))
        })?;
        let rest = text.get(scheme..)?.split(['?', '#']).next()?;
        let segments: Vec<&str> = rest.trim_end_matches('/').split('/').collect();
        let [host, channels, ids @ ..] = segments.as_slice() else { return None };
        if host.is_empty() || host.contains('@') || *channels != "channels" {
            return None;
        }
        let (leads, message) = match ids {
            ["@me", conversation, message @ ..] => (Leads::Conversation(ConversationId::parse(conversation)?), message),
            [channel, message @ ..] if *channel != "@me" => (Leads::Channel(ChannelId::parse(channel)?), message),
            _ => return None,
        };
        let message = match message {
            [] => None,
            [place] => Some(place.parse().ok()?),
            _ => return None,
        };
        Some(Link { encrypted: scheme == 8, host: host.to_ascii_lowercase(), leads, message })
    }
}

impl fmt::Display for Link {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}://{}/channels/", if self.encrypted { "https" } else { "http" }, self.host)?;
        match &self.leads {
            Leads::Channel(channel) => f.write_str(channel.as_str())?,
            Leads::Conversation(conversation) => write!(f, "@me/{}", conversation.as_str())?,
        }
        match self.message {
            Some(place) => write!(f, "/{place}"),
            None => Ok(()),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_link_to_a_channel_or_a_message_in_it_is_read() {
        let channel = Link::parse("https://owls.example.invalid/channels/General").unwrap();
        assert_eq!((channel.encrypted, channel.host.as_str()), (true, "owls.example.invalid"));
        assert_eq!(channel.leads, Leads::Channel(ChannelId::parse("General").unwrap()));
        assert_eq!(channel.message, None);
        let message = Link::parse(" http://Owls.example.invalid:8443/channels/c1/42/ ").unwrap();
        assert_eq!((message.host.as_str(), message.message), ("owls.example.invalid:8443", Some(42)));
    }

    #[test]
    fn a_made_link_reads_back_as_the_link_made_and_one_that_would_not_is_not_made() {
        let secure = ServerUrl::parse("wss://Owls.example.invalid:8443/v1").unwrap();
        let channel = Leads::Channel(ChannelId::parse("c1").unwrap());
        let link = Link::to(&secure, channel.clone(), None).unwrap();
        assert_eq!(link.to_string(), "https://owls.example.invalid:8443/channels/c1");
        assert_eq!(Link::parse(&link.to_string()), Some(link));
        let plain = ServerUrl::parse("ws://localhost:9000/v1").unwrap();
        let made = Link::to(&plain, Leads::Conversation(ConversationId::parse("d7").unwrap()), Some(9)).unwrap();
        assert_eq!(made.to_string(), "http://localhost:9000/channels/@me/d7/9");
        assert_eq!(Link::parse(&made.to_string()), Some(made));
        for id in ["a/b", "a?b", "a#b", "a b", "@me"] {
            assert_eq!(Link::to(&secure, Leads::Channel(ChannelId::parse(id).unwrap()), None), None, "{id}");
        }
    }

    #[test]
    fn a_conversations_link_is_at_me() {
        let link = Link::parse("https://owls.example.invalid/channels/@me/d7/9").unwrap();
        assert_eq!(link.leads, Leads::Conversation(ConversationId::parse("d7").unwrap()));
        assert_eq!(link.message, Some(9));
    }

    #[test]
    fn anything_else_is_no_link_to_a_place() {
        for text in [
            "owls.example.invalid/channels/c1",
            "ftp://owls.example.invalid/channels/c1",
            "https://owls.example.invalid/join/c1",
            "https://owls.example.invalid/channels",
            "https://owls.example.invalid/channels/c1/x",
            "https://owls.example.invalid/channels/c1/4/5",
            "https://owls.example.invalid/channels/@me",
            "https://us@owls.example.invalid/channels/c1",
            "https://owls.example.invalid/channels/c1 and words",
            "general",
            "",
        ] {
            assert_eq!(Link::parse(text), None, "{text}");
        }
    }
}
