//! The two asks that build their op from more than one value: a message sent and a message edited, with the preview of
//! one of its links. Every other ask is made where its answer is read, by `Link::ask`.

use crate::session::Link;
use proto::chatkord_v1::{EditMessage, FileAlt, LinkPreview, Message, SendMessage, SentFile, Span};
use proto::rules::{Alt, Sent};
use terms::{LinkError, MessageId, Nonce, TimelineId};

/// A message to send: its text and what it names, its files, the message it answers and the thread it begins.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Sending<'a> {
    /// The timeline it goes to: for the first reply of a thread, its channel's.
    pub timeline: &'a TimelineId,
    /// The root of the thread it begins, else none; the thread's timeline is the server's to make.
    pub thread_of: Option<&'a MessageId>,
    /// Its text, in the shape the server takes.
    pub body: &'a str,
    /// What its text names, sorted and apart.
    pub spans: &'a [Span],
    /// The files uploaded for it, in the order sent, each with its alt text and cover.
    pub files: &'a [Sent],
    /// The message it answers, and whether it mentions that message's author.
    pub reply: Option<(&'a MessageId, bool)>,
    /// The same for every retry of this send.
    pub nonce: Nonce,
}

impl Link {
    /// Sends a message with the preview of one of its links, answered with it as stored. Only to a server that serves
    /// `LINK_PREVIEWS` (`Link::switched_off`): one with it switched off refuses the message.
    pub async fn send_with_preview(
        &self,
        sending: Sending<'_>,
        preview: Option<LinkPreview>,
    ) -> Result<Message, LinkError> {
        let files = sending.files.iter().map(sent_file).collect();
        self.ask(SendMessage {
            timeline_id: sending.timeline.as_str().to_owned(),
            body: sending.body.into(),
            nonce: sending.nonce.bytes().to_vec(),
            spans: sending.spans.to_vec(),
            files,
            reply_to: sending.reply.map(|(id, _)| id.as_str().to_owned()),
            thread_of: sending.thread_of.map(|root| root.as_str().to_owned()),
            mention_author: sending.reply.is_some_and(|(_, mention)| mention),
            preview: preview.map(Box::new),
            silent: false,
        })
        .await
    }

    /// The same, the message's preview becoming `preview`: none drops the one it had, and its files' alt text becoming
    /// `alts`, whole: a file not named has none. Only to a server that serves `LINK_PREVIEWS`, as `send_with_preview`
    /// says.
    pub async fn edit_with_preview(
        &self,
        message_id: &MessageId,
        body: &str,
        spans: &[Span],
        preview: Option<LinkPreview>,
        alts: &[Alt],
    ) -> Result<Message, LinkError> {
        let edit = EditMessage {
            message_id: message_id.as_str().to_owned(),
            body: body.into(),
            spans: spans.to_vec(),
            preview: preview.map(Box::new),
            alts: alts.iter().map(file_alt).collect(),
        };
        self.ask(edit).await
    }
}

/// A file's alt text of an edit as the wire carries it.
fn file_alt(alt: &Alt) -> FileAlt {
    FileAlt { file_id: alt.file.to_string(), alt: alt.alt.as_ref().map(|text| text.as_str().to_owned()) }
}

/// A file of a send as the wire carries it.
fn sent_file(sent: &Sent) -> SentFile {
    SentFile {
        file: sent.file.as_bytes().to_vec(),
        alt: sent.alt.as_ref().map(|alt| alt.as_str().to_owned()),
        spoiler: sent.cover.spoiler(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use proto::files::FileId;
    use proto::rules::{AltText, Cover};

    #[test]
    fn a_files_alt_text_and_cover_go_out_as_the_wire_carries_them() {
        let file = FileId::from_bytes([7; FileId::LEN]);
        let described = Sent { file, alt: Some(AltText::parse(" two dice ").expect("alt")), cover: Cover::Spoiler };
        let wire = sent_file(&described);
        assert_eq!(
            (wire.file.as_slice(), wire.alt.as_deref(), wire.spoiler),
            (file.as_bytes().as_slice(), Some("two dice"), true)
        );
        let plain = sent_file(&Sent { file, alt: None, cover: Cover::Plain });
        assert_eq!((plain.alt, plain.spoiler), (None, false));
    }

    #[test]
    fn an_edits_alts_name_each_file_by_its_hex_id_and_none_for_none() {
        let (first, second) = (FileId::from_bytes([1; FileId::LEN]), FileId::from_bytes([2; FileId::LEN]));
        let described = Alt { file: first, alt: Some(AltText::parse(" two dice ").expect("alt")) };
        let wire = file_alt(&described);
        assert_eq!(
            (wire.file_id.as_str(), wire.alt.as_deref()),
            ("01010101010101010101010101010101", Some("two dice"))
        );
        let cleared = file_alt(&Alt { file: second, alt: None });
        assert_eq!((cleared.file_id.len(), cleared.alt), (32, None));
    }
}
