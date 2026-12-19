//! Server settings › About, an admin's: the server's release and protocol, which the place holds from its greeting,
//! the operator's notice, posted here in whole, the facts of how it is hosted, and the server's debug report, asked
//! for here.

use crate::client_report::{Download, ReportMessage};
use crate::hosting::{self, HostingForm};
use crate::place::{Place, ServerNotice};
use crate::server_report::{self, ServerReport};
use proto::chatkord_v1::{Feature, NoticeText as Wire, ServerHosting};
use proto::rules::{Grant, NoticeRefused, NoticeText, TextRefused};
use terms::LinkError;
use words::{Phrase, Sentence};

/// The page, open.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ServerAbout {
    pub(crate) report: ServerReport,
    /// The hosting facts.
    pub(crate) hosting: HostingForm,
    /// The operator's notice, posted whole.
    pub(crate) notice: NoticeForm,
}

/// What a person does on the page.
#[derive(Clone, Debug)]
pub enum Message {
    /// Something done with the server's debug report: its Download, and the dialog that lists it.
    Report(ReportMessage),
    /// Something done in the hosting form.
    Hosting(hosting::Message),
    /// Something done in the notice form.
    Notice(NoticeMessage),
}

/// What the page asks: of the server its debug report, and of the system where to save one.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Ask {
    ServerReport,
    SaveReport(Download),
    Hosting(hosting::Ask),
    /// Post this notice whole, or remove the one kept with none.
    SetNotice(Option<Wire>),
}

impl ServerAbout {
    /// The server's debug report: the card's line and button, and the dialog that lists it.
    pub fn report(&self) -> &ServerReport {
        &self.report
    }

    /// The hosting form.
    pub fn hosting(&self) -> &HostingForm {
        &self.hosting
    }

    /// The notice form, for an account on `place` that may post one, on a server that offers it; none hides the
    /// section.
    pub fn notice(&self, place: &Place) -> Option<&NoticeForm> {
        (place.served.offers(Feature::OperatorNotice) && place.grants().holds(Grant::ManageServer))
            .then_some(&self.notice)
    }

    /// The server's answer to asking how it is hosted.
    pub(crate) fn hosting_listed(&mut self, answer: &Result<ServerHosting, LinkError>) {
        self.hosting.loaded(answer);
    }

    /// What leaving the page saves: every hosting field typed and not yet sent, together.
    pub(crate) fn left(&mut self) -> Option<Ask> {
        self.hosting.left().map(Ask::Hosting)
    }

    pub(crate) fn update(&mut self, message: Message) -> Option<Ask> {
        match message {
            Message::Hosting(message) => self.hosting.update(message).map(Ask::Hosting),
            Message::Notice(message) => self.notice.update(message).map(Ask::SetNotice),
            Message::Report(message) => self.report.update(message).map(|asked| match asked {
                server_report::Ask::Report => Ask::ServerReport,
                server_report::Ask::Save(download) => Ask::SaveReport(download),
            }),
        }
    }
}

/// Which field of the notice form.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NoticeField {
    /// What the notice says.
    Message,
    /// The link it may carry.
    Link,
}

/// What a person does in the notice form.
#[derive(Clone, Debug)]
pub enum NoticeMessage {
    /// A field's whole text after an edit; ignored while a posting is asked.
    Typed(NoticeField, String),
    /// "Save notice": the whole notice, as typed, goes.
    Save,
    /// "Remove the notice": the one kept is taken away, at once.
    Remove,
}

/// Why a posting did not go, for the view to word.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum NoticeRefusal {
    /// The link is not an `https://` address within its bound: said under the link field.
    Link,
    /// The message is empty, holds a character it may not, or is over its bound: said under the message field.
    Message(TextRefused),
    /// The times sent do not hold: the end not after the start, or already past.
    Times,
    /// The server would not take it, or did not answer.
    Server(LinkError),
}

/// What the server has of the notice: what it shows.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Posted {
    /// What it says.
    pub message: String,
    /// The link; none for none.
    pub link: Option<String>,
}

/// Where the last posting stands.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
enum Posting {
    /// Nothing is asked and nothing is left to say.
    #[default]
    Quiet,
    /// The whole notice went; the server has not answered.
    Asking,
    /// The last posting was refused.
    Refused(NoticeRefusal),
}

/// The notice form: what is typed, over the notice as the server last told it. The whole notice is sent at once.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct NoticeForm {
    /// The notice as the server last told it; none when there is none.
    saved: Option<Posted>,
    /// What is typed as the message.
    message: String,
    /// What is typed as the link.
    link: String,
    posting: Posting,
}

impl NoticeForm {
    /// What is typed as the message.
    pub fn message(&self) -> &str {
        &self.message
    }

    /// What is typed as the link.
    pub fn link(&self) -> &str {
        &self.link
    }

    /// Whether the server has a notice: the page offers its removal, and words what is typed against it.
    pub fn posted(&self) -> bool {
        self.saved.is_some()
    }

    /// Whether "Save notice" would send anything: an empty message has nothing to say, and a posting waits.
    pub fn can_save(&self) -> bool {
        !self.message.trim().is_empty() && self.posting != Posting::Asking
    }

    /// What the link field says under itself: why its text is no link.
    pub fn link_note(&self) -> Option<crate::tell::FieldSaid> {
        match &self.posting {
            Posting::Refused(NoticeRefusal::Link) => Some(crate::tell::FieldSaid {
                tone: crate::tell::FieldTone::Refusal,
                said: Sentence::Phrase(Phrase::NoticeLinkHttps),
            }),
            Posting::Refused(NoticeRefusal::Message(_) | NoticeRefusal::Times | NoticeRefusal::Server(_))
            | Posting::Quiet
            | Posting::Asking => None,
        }
    }

    /// What the message field says under itself: why its text cannot go. An empty one is never sent, as Save waits.
    pub fn message_note(&self) -> Option<crate::tell::FieldSaid> {
        let said = match &self.posting {
            Posting::Refused(NoticeRefusal::Message(TextRefused::TooLong)) => Sentence::NoticeTooLong,
            Posting::Refused(NoticeRefusal::Message(TextRefused::ControlCharacter)) => {
                Sentence::Phrase(Phrase::PlainTextOnly)
            }
            Posting::Refused(
                NoticeRefusal::Message(TextRefused::Empty)
                | NoticeRefusal::Link
                | NoticeRefusal::Times
                | NoticeRefusal::Server(_),
            )
            | Posting::Quiet
            | Posting::Asking => return None,
        };
        Some(crate::tell::FieldSaid { tone: crate::tell::FieldTone::Refusal, said })
    }

    /// The room left in the message, as its counter says it.
    pub fn message_left(&self) -> i64 {
        i64::try_from(proto::rules::MAX_NOTICE_CHARS).unwrap_or(i64::MAX)
            - i64::try_from(self.message.chars().count()).unwrap_or(i64::MAX)
    }

    /// What the notice is now, as the server told it: the page opened anew, or a `NoticeChanged` came. A field that
    /// still holds what it was told follows the server; one the person has typed in keeps its text.
    pub(crate) fn follow(&mut self, notice: Option<&ServerNotice>) {
        let now = notice.map(|notice| Posted { message: notice.message.clone(), link: notice.link.clone() });
        if self.message == self.saved.as_ref().map_or("", |saved| saved.message.as_str()) {
            self.message = now.as_ref().map_or_default(|posted| posted.message.clone());
        }
        if self.link == self.saved.as_ref().and_then(|saved| saved.link.as_deref()).unwrap_or_default() {
            self.link = now.as_ref().map_or_default(|posted| posted.link.clone().unwrap_or_default());
        }
        self.saved = now;
        if self.posting == Posting::Asking {
            self.posting = Posting::Quiet;
        }
    }

    /// What a person does: the whole posting the form asks for, where one is asked.
    pub(crate) fn update(&mut self, message: NoticeMessage) -> Option<Option<Wire>> {
        match message {
            NoticeMessage::Typed(_, _) if self.posting == Posting::Asking => None,
            NoticeMessage::Typed(NoticeField::Message, text) => {
                self.message = text;
                self.posting = Posting::Quiet;
                None
            }
            NoticeMessage::Typed(NoticeField::Link, text) => {
                self.link = text;
                self.posting = Posting::Quiet;
                None
            }
            NoticeMessage::Save if self.posting == Posting::Asking => None,
            NoticeMessage::Save => {
                let typed = Wire {
                    message: self.message.clone(),
                    link: Some(self.link.clone()).filter(|link| !link.trim().is_empty()),
                    ..Wire::default()
                };
                match NoticeText::parse(&typed, 0) {
                    Err(refused) => {
                        self.posting = Posting::Refused(match refused {
                            NoticeRefused::Link => NoticeRefusal::Link,
                            NoticeRefused::Message(refused) => NoticeRefusal::Message(refused),
                            NoticeRefused::EndBeforeStart | NoticeRefused::EndPassed => NoticeRefusal::Times,
                        });
                        None
                    }
                    Ok(text) => {
                        self.posting = Posting::Asking;
                        Some(Some(Wire { message: text.message, link: text.link, ..Wire::default() }))
                    }
                }
            }
            NoticeMessage::Remove if self.saved.is_none() || self.posting == Posting::Asking => None,
            NoticeMessage::Remove => {
                self.posting = Posting::Asking;
                Some(None)
            }
        }
    }

    /// The server's answer to the posting the form asked for. What the notice is now comes by `NoticeChanged`.
    pub(crate) fn answered(&mut self, answer: &Result<(), LinkError>) {
        match answer {
            Ok(()) => self.posting = Posting::Quiet,
            Err(refused) => self.posting = Posting::Refused(NoticeRefusal::Server(refused.clone())),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use proto::chatkord_v1::ErrorCode;

    fn refusal(form: &NoticeForm) -> bool {
        form.link_note().is_some_and(|note| note.tone == crate::tell::FieldTone::Refusal)
    }

    fn typed(message: &str, link: &str) -> NoticeForm {
        let mut form = NoticeForm::default();
        form.update(NoticeMessage::Typed(NoticeField::Message, message.to_string()));
        form.update(NoticeMessage::Typed(NoticeField::Link, link.to_string()));
        form
    }

    #[test]
    fn saving_a_notice_sends_it_and_removing_it_clears_it() {
        let mut form = typed("Back by 10:15.", "https://example.invalid");
        assert!(form.can_save());
        let asked = form.update(NoticeMessage::Save).expect("a posting is asked");
        let text = asked.expect("the whole notice, not a removal");
        assert_eq!((text.message.as_str(), text.link.as_deref()), ("Back by 10:15.", Some("https://example.invalid")));
        assert_eq!(form.update(NoticeMessage::Save), None, "one posting waits for its answer");
        form.answered(&Ok(()));
        let notice = ServerNotice {
            id: "1".repeat(32),
            message: text.message.clone(),
            link: text.link.clone(),
            starts_at: None,
            ends_at: None,
        };
        form.follow(Some(&notice));
        assert!(form.posted(), "the server's notice stands behind the fields");
        let removed = form.update(NoticeMessage::Remove).expect("removal is asked at once");
        assert_eq!(removed, None, "none removes it");
        form.answered(&Ok(()));
        form.follow(None);
        assert!(!form.posted(), "and it is gone");
        assert_eq!(form.message(), "", "the fields follow the server");
        assert!(!form.can_save(), "nothing is left to say");
    }

    #[test]
    fn a_notice_link_must_be_https() {
        let mut form = typed("Back soon.", "http://example.invalid");
        assert_eq!(form.update(NoticeMessage::Save), None, "nothing goes");
        assert!(refusal(&form), "the refusal says it is no https link");
        form.update(NoticeMessage::Typed(NoticeField::Link, "https://example.invalid".to_string()));
        assert!(form.link_note().is_none(), "the words go with the typed link");
        assert!(form.update(NoticeMessage::Save).is_some_and(|asked| asked.is_some()), "now it goes");
        form.answered(&Ok(()));
        let mut no_link = typed("Back soon.", " ");
        let asked = no_link.update(NoticeMessage::Save).expect("a blank link is no link");
        assert_eq!(asked.expect("the notice").link, None);
        let mut refused = typed("Back soon.", "http://example.invalid");
        refused.answered(&Err(LinkError::Refused(ErrorCode::InvalidRequest)));
        assert!(refused.link_note().is_none(), "the server's own refusal is its words, not the link's");
    }

    #[test]
    fn a_message_past_its_bound_or_with_a_control_character_is_refused_under_its_field() {
        let at_most = "n".repeat(proto::rules::MAX_NOTICE_CHARS);
        assert!(typed(&at_most, "").update(NoticeMessage::Save).is_some(), "the longest goes");
        for (message, said) in [
            (format!("{at_most}n"), Sentence::NoticeTooLong),
            ("Back \u{202E}soon.".to_string(), Sentence::Phrase(Phrase::PlainTextOnly)),
        ] {
            let mut form = typed(&message, "");
            assert_eq!(form.update(NoticeMessage::Save), None, "nothing goes");
            let note = form.message_note().expect("the refusal is said");
            assert_eq!((note.tone, note.said), (crate::tell::FieldTone::Refusal, said));
            assert!(form.link_note().is_none(), "under the message, not the link");
            form.update(NoticeMessage::Typed(NoticeField::Message, "Back soon.".to_string()));
            assert!(form.message_note().is_none(), "the words go with the typed message");
        }
    }

    #[test]
    fn the_notice_section_shows_only_to_an_operator_on_a_server_that_offers_it() {
        let clock = &crate::harness::Clock(std::time::Instant::now());
        let (mut window, owls) = crate::harness::about_open(clock);
        let shown = |window: &crate::Window| {
            let place = window.place(owls).expect("the place");
            let about = place.settings().and_then(crate::ServerSettings::about);
            about.is_some_and(|about| about.notice(place).is_some())
        };
        assert!(!shown(&window), "a server that does not offer the notice has no section");
        crate::harness::offering(&mut window, clock, owls, &[Feature::OperatorNotice]);
        assert!(shown(&window), "one that offers it, to an account holding MANAGE_SERVER");
        let member = [Grant::ManageMembers].into_iter().collect();
        let standing = crate::place::SessionMessage::Standing { place: crate::harness::ADMIN_PLACE, grants: member };
        crate::harness::tell(&mut window, clock, owls, crate::place::Message::Session(standing));
        assert!(!shown(&window), "and none to one without it");
    }
}
