//! Editing and deleting a message.

use super::*;
use crate::place::ops;

pub(super) fn edit_started(open: &mut Discussion, id: MessageId, me: Option<&MemberId>, grants: Grants) -> Vec<Ask> {
    let editable =
        open.timeline().and_then(|timeline| timeline.get(&id)).filter(|message| may_edit(message, me, grants));
    if let Some(draft) = editable.and_then(|message| message.body.as_ref()).map(Draft::of) {
        open.editing = Some(Editing { id, draft, stage: EditStage::Typing });
    }
    Vec::new()
}

pub(super) fn edit_typed(open: &mut Discussion, text: String) -> Vec<Ask> {
    if let Some(editing) = open.editing.as_mut().filter(|editing| editing.stage == EditStage::Typing) {
        editing.draft.edit(text);
    }
    Vec::new()
}

pub(super) fn edit_saved(
    open: &mut Discussion,
    markable: &[(String, ChannelId)],
    previews_served: bool,
) -> ControlFlow<Vec<Ask>, Vec<Ask>> {
    let Some(editing) = open.editing.as_ref().filter(|editing| editing.stage == EditStage::Typing) else {
        return ControlFlow::Break(Vec::new());
    };
    let Ok(body) = editing.draft.send(Carries::Nothing, |name| named(markable, name)) else {
        return ControlFlow::Break(Vec::new());
    };
    let id = editing.id.clone();
    let unchanged = open
        .timeline()
        .and_then(|timeline| timeline.get(&id))
        .is_some_and(|message| message.body.as_ref() == Some(&body));
    open.refused = None;
    if unchanged {
        open.editing = None;
        return ControlFlow::Break(Vec::new());
    }
    if let Some(editing) = open.editing.as_mut() {
        editing.stage = EditStage::Saving;
    }
    let spans = sendable_spans(&body);
    let held = open.timeline().and_then(|timeline| timeline.get(&id));
    let preview = kept_preview(held, &body, &spans).filter(|_| previews_served);
    let alts = held.map(|message| alts_of(message, None)).unwrap_or_default();
    ControlFlow::Continue(vec![Ask::EditMessage {
        message_id: id.clone(),
        body: body.text().to_owned(),
        spans,
        preview,
        alts,
        answer: EditAnswer::Text,
    }])
}

/// `message`'s files' alt text as an edit sends them: whole, as the server takes away what is not named, `file`'s
/// being `alt` where one is given.
fn alts_of(message: &chat::Message, new: Option<&(FileId, Option<proto::rules::AltText>)>) -> Vec<proto::rules::Alt> {
    message
        .attachments
        .iter()
        .map(|file| {
            let alt = match new {
                Some((named, alt)) if *named == file.file => alt.clone(),
                _ => file.alt.clone(),
            };
            proto::rules::Alt { file: file.file, alt }
        })
        .collect()
}

/// Whether the picture `file` of `message` is one whose alt text this account may edit: its own message's.
pub(super) fn alt_editable(
    open: &Discussion,
    message: &MessageId,
    file: FileId,
    me: Option<&MemberId>,
    grants: Grants,
) -> bool {
    open.timeline().and_then(|timeline| timeline.get(message)).is_some_and(|held| {
        may_edit(held, me, grants) && held.attachments.iter().any(|sent| sent.file == file && sent.picture.is_some())
    })
}

impl Place {
    /// The edit that gives `file` of `id`, in the discussion `pane` names, the alt text `alt`: the message goes on as it
    /// is, its other files' alt text too. None where it is no longer there, or holds no such file; the server decides
    /// who may edit it.
    pub(crate) fn alt_edit(
        &self,
        pane: Pane,
        id: &MessageId,
        file: FileId,
        alt: Option<proto::rules::AltText>,
    ) -> Option<Ask> {
        let message = self
            .in_pane(pane)?
            .timeline()?
            .get(id)
            .filter(|message| !message.deleted() && message.attachments.iter().any(|held| held.file == file))?;
        let previews_served = self.served.on(proto::rules::Switch::LinkPreviews);
        let (body, spans, preview) = match message.body.as_ref() {
            Some(body) => {
                let spans = sendable_spans(body);
                let preview = kept_preview(Some(message), body, &spans).filter(|_| previews_served);
                (body.text().to_owned(), spans, preview)
            }
            None => (String::new(), Vec::new(), None),
        };
        Some(Ask::EditMessage {
            message_id: id.clone(),
            body,
            spans,
            preview,
            alts: alts_of(message, Some(&(file, alt))),
            answer: EditAnswer::Alt,
        })
    }

    /// The server's answer to an edit of a picture's alt text in the discussion `pane` names: the message as it is
    /// now and a toast that says so, or a toast that says why not.
    pub(super) fn alt_answered(
        &mut self,
        pane: Pane,
        changed: Result<Box<chat::Message>, LinkError>,
        told: &mut Option<Told>,
    ) {
        let toast = match changed {
            Ok(message) => {
                if let Some(open) = self.pane_mut(pane) {
                    edit_answered(open, Ok(message));
                }
                crate::tell::Telling::of(design::Status::Success, Sentence::Phrase(Phrase::AltTextUpdated))
            }
            Err(failed) => crate::tell::Telling::of(design::Status::Danger, failure::alt_not_updated(&failed)),
        };
        *told = Some(Told::Toast(toast));
    }
}

pub(super) fn edit_answered(open: &mut Discussion, changed: Result<Box<chat::Message>, LinkError>) -> Vec<Ask> {
    match changed {
        Ok(message) => {
            if open.editing.as_ref().is_some_and(|editing| editing.id == message.id) {
                open.editing = None;
            }
            open.keep_mine(std::slice::from_ref(&message));
            open.pin_told(&message);
            if let History::Ready(read) = &mut open.history
                && read.told(*message)
            {
                open.rows_changed();
            }
        }
        Err(failed) => {
            if let Some(editing) = open.editing.as_mut() {
                editing.stage = EditStage::Typing;
            }
            open.refused = Some(failed);
        }
    }
    Vec::new()
}

pub(super) fn delete_confirmed(
    open: &mut Discussion,
    id: &MessageId,
    me: Option<&MemberId>,
    grants: Grants,
) -> ControlFlow<Vec<Ask>, Vec<Ask>> {
    let deletable =
        open.timeline().and_then(|timeline| timeline.get(id)).is_some_and(|message| may_delete(message, me, grants));
    if !deletable {
        return ControlFlow::Break(Vec::new());
    }
    open.refused = None;
    ControlFlow::Continue(vec![ops::delete_message(id.as_str().to_owned())])
}

#[cfg(test)]
mod tests {
    use crate::harness::{ADA, Clock, chatting, discussion, message_id, said, standing, tell, told};
    use crate::{DialogMessage, WindowMessage, place};
    use proto::rules::Grant;
    use std::time::Instant;

    #[test]
    fn a_confirmed_delete_clears_the_last_refusal_and_one_no_longer_allowed_sends_nothing() {
        let clock = Clock(Instant::now());
        let (mut window, owls) = chatting(&clock);
        tell(&mut window, &clock, owls, told(said(2, 6, "grace", "hi all")));
        standing(&mut window, &clock, owls, &[Grant::ChannelRead, Grant::ManageMessages]);
        let failed = crate::harness::refused(proto::chatkord_v1::ErrorCode::NotAuthorized);
        tell(&mut window, &clock, owls, discussion(place::DiscussionMessage::Changed(Err(failed))));
        assert!(window.places()[0].discussion().is_some_and(|open| open.refused.is_some()));
        tell(&mut window, &clock, owls, discussion(place::DiscussionMessage::Delete(message_id(2))));
        let todo = window.update(WindowMessage::Dialog(DialogMessage::Confirm), clock.at());
        assert!(
            matches!(&todo[..], [crate::Ask::At(_, ask1)] if crate::harness::is(ask1, crate::harness::Op::DeleteMessage)),
            "{todo:?}"
        );
        assert!(
            window.places()[0].discussion().is_some_and(|open| open.refused.is_none()),
            "the refusal before is not this ask's"
        );

        tell(&mut window, &clock, owls, discussion(place::DiscussionMessage::Delete(message_id(2))));
        assert!(window.dialog().is_some());
        standing(&mut window, &clock, owls, &[Grant::ChannelRead]);
        let todo = window.update(WindowMessage::Dialog(DialogMessage::Confirm), clock.at());
        assert!(todo.is_empty(), "the word went while it was asked: {todo:?}");
        assert!(window.dialog().is_none());
    }

    #[test]
    fn one_s_own_edit_is_saved_and_an_unchanged_one_asks_nothing() {
        let clock = Clock(Instant::now());
        let (mut window, owls) = chatting(&clock);
        tell(&mut window, &clock, owls, told(said(2, 6, ADA, "typo hre")));
        tell(&mut window, &clock, owls, discussion(place::DiscussionMessage::Edit(message_id(2))));
        assert!(tell(&mut window, &clock, owls, discussion(place::DiscussionMessage::SaveEdit)).is_empty());
        assert!(window.places()[0].discussion().is_some_and(|open| open.editing.is_none()), "nothing changed: closed");
        tell(&mut window, &clock, owls, discussion(place::DiscussionMessage::Edit(message_id(2))));
        tell(&mut window, &clock, owls, discussion(place::DiscussionMessage::EditDraft("typo here".into())));
        let todo = tell(&mut window, &clock, owls, discussion(place::DiscussionMessage::SaveEdit));
        assert!(
            matches!(&todo[..], [crate::Ask::At(_, place::Ask::EditMessage { message_id, body, .. })] if message_id.as_str() == "m2" && body == "typo here"),
            "{todo:?}"
        );
    }

    fn picture(file: u8, alt: Option<&str>) -> chat::Attachment {
        let id = proto::files::FileId::from_bytes([file; proto::files::FileId::LEN]);
        chat::Attachment {
            file: id,
            name: proto::files::AttachmentName::parse(&format!("p{file}.png")).unwrap(),
            size: 1000,
            media: proto::files::MediaType::Picture(proto::files::PictureType::Png),
            picture: Some(chat::Picture { width: 4, height: 3, thumbnail: Some(id) }),
            alt: alt.and_then(|alt| proto::rules::AltText::parse(alt).ok()),
            cover: proto::rules::Cover::Plain,
        }
    }

    fn file_id(file: u8) -> proto::files::FileId {
        proto::files::FileId::from_bytes([file; proto::files::FileId::LEN])
    }

    /// Ada's message 2 with two pictures, the first described, and grace's message 3 with one.
    fn with_pictures(clock: &Clock) -> (crate::Window, crate::PlaceId) {
        let (mut window, owls) = chatting(clock);
        let mut mine = said(2, 6, ADA, "the board");
        mine.attachments = vec![picture(1, Some("a board")), picture(2, None)];
        let mut hers = said(3, 7, "grace", "my cat");
        hers.attachments = vec![picture(3, None)];
        tell(&mut window, clock, owls, told(mine));
        tell(&mut window, clock, owls, told(hers));
        (window, owls)
    }

    #[test]
    fn a_sent_pictures_menu_opens_for_its_author_alone_and_the_messages_for_anyone_else() {
        let clock = Clock(Instant::now());
        let (mut window, owls) = with_pictures(&clock);
        let menu = |window: &mut crate::Window, message, file| {
            tell(window, &clock, owls, discussion(place::DiscussionMessage::PictureMenu { message, file }));
            window.places()[0].discussion().and_then(|open| open.menu.clone())
        };
        let picture = |message, file| Some(place::MenuOf::Picture(message_id(message), file_id(file)));
        assert_eq!(menu(&mut window, message_id(2), file_id(2)), picture(2, 2), "its author's");
        let message = |message| Some(place::MenuOf::Message(message_id(message)));
        assert_eq!(menu(&mut window, message_id(3), file_id(3)), message(3), "another's: its message's");
        assert_eq!(menu(&mut window, message_id(2), file_id(9)), message(2), "a file the message does not hold");
        assert_eq!(menu(&mut window, message_id(2), file_id(1)), picture(2, 1));
        tell(&mut window, &clock, owls, discussion(place::DiscussionMessage::Menu(message_id(2))));
        assert_eq!(
            window.places()[0].discussion().and_then(|open| open.menu.clone()),
            Some(place::MenuOf::Message(message_id(2))),
            "the message's replaces it"
        );
        let direct = place::DiscussionMessage::EditAlt { message: message_id(3), file: file_id(3) };
        tell(&mut window, &clock, owls, discussion(direct));
        assert!(window.dialog().is_none(), "nor does the dialog open for another's picture");
    }

    #[test]
    fn edit_alt_text_counts_against_the_bound_and_waits_for_the_server_sending_every_files_alt_whole() {
        use crate::window::{Asking, AttachmentEdit, DialogMessage, Message};
        let clock = Clock(Instant::now());
        let (mut window, owls) = with_pictures(&clock);
        let open = place::DiscussionMessage::EditAlt { message: message_id(2), file: file_id(1) };
        tell(&mut window, &clock, owls, discussion(open.clone()));
        let editing = |window: &crate::Window| match window.dialog().map(crate::window::Dialog::asking) {
            Some(Asking::Attachment(editing)) => Some((
                editing.name().map(str::to_owned),
                editing.alt().to_owned(),
                editing.spoiler(),
                editing.left(),
                editing.saving(),
                editing.refused().map(words::Sentence::in_english),
            )),
            _ => None,
        };
        assert_eq!(
            editing(&window),
            Some((None, "a board".into(), None, 4096 - 7, false, None)),
            "alt text alone, as it is now"
        );
        let say = |window: &mut crate::Window, said| window.update(Message::Dialog(said), clock.at());
        let most = "b".repeat(proto::rules::MAX_ALT_CHARS);
        say(&mut window, DialogMessage::Attachment(AttachmentEdit::Alt(most.clone())));
        say(&mut window, DialogMessage::Attachment(AttachmentEdit::Alt(format!("{most}b"))));
        assert_eq!(
            editing(&window).map(|(_, alt, _, left, ..)| (alt, left)),
            Some((most.clone(), 0)),
            "refused, never cut"
        );
        say(&mut window, DialogMessage::Attachment(AttachmentEdit::Alt("  two dice \n on felt ".into())));
        let todo = say(&mut window, DialogMessage::Confirm);
        let [crate::Ask::At(_, place::Ask::EditMessage { message_id: sent, body, alts, answer, .. })] = &todo[..]
        else {
            panic!("{todo:?}")
        };
        let alts: Vec<_> =
            alts.iter().map(|alt| (alt.file, alt.alt.as_ref().map(proto::rules::AltText::as_str))).collect();
        assert_eq!(
            (sent.as_str(), body.as_str(), *answer),
            ("m2", "the board", place::EditAnswer::Alt),
            "its text goes on as it is"
        );
        assert_eq!(alts, [(file_id(1), Some("two dice \n on felt")), (file_id(2), None)], "each file, whole");
        assert_eq!(editing(&window).map(|shown| shown.4), Some(true), "it stays open, saving");
        say(&mut window, DialogMessage::Attachment(AttachmentEdit::Alt("changed".into())));
        say(&mut window, DialogMessage::Cancel);
        assert!(say(&mut window, DialogMessage::Confirm).is_empty(), "one Save at a time");
        assert_eq!(editing(&window).map(|shown| shown.1), Some("  two dice \n on felt ".into()), "nothing changes it");
        let gone = crate::harness::refused(proto::chatkord_v1::ErrorCode::NotFound);
        tell(&mut window, &clock, owls, discussion(place::DiscussionMessage::AltChanged(Err(gone))));
        assert_eq!(
            editing(&window).map(|shown| (shown.4, shown.5)),
            Some((false, Some("This message no longer exists.".into()))),
            "a refusal is said in it, which stays open"
        );
        assert!(window.toast().is_none(), "and nowhere else");
        say(&mut window, DialogMessage::Attachment(AttachmentEdit::Alt("   ".into())));
        let todo = say(&mut window, DialogMessage::Confirm);
        let [crate::Ask::At(_, place::Ask::EditMessage { alts, .. })] = &todo[..] else { panic!("{todo:?}") };
        assert_eq!(alts[0].alt, None, "blank takes the alt text away");
        let mut changed = said(2, 6, ADA, "the board");
        changed.revision += 1;
        changed.attachments = vec![picture(1, None), picture(2, None)];
        tell(&mut window, &clock, owls, discussion(place::DiscussionMessage::AltChanged(Ok(Box::new(changed)))));
        assert!(window.dialog().is_none(), "taken, it closes");
        let toast = window.toast().expect("said");
        assert_eq!((toast.said().in_english(), toast.kind()), ("Alt text updated".to_owned(), design::Status::Success));
    }

    #[test]
    fn edit_alt_text_on_a_message_gone_says_so_and_asks_nothing() {
        use crate::window::{Asking, DialogMessage, Message};
        let clock = Clock(Instant::now());
        let (mut window, owls) = with_pictures(&clock);
        tell(
            &mut window,
            &clock,
            owls,
            discussion(place::DiscussionMessage::EditAlt { message: message_id(2), file: file_id(2) }),
        );
        let mut gone = said(2, 6, ADA, "the board");
        gone.attachments.clear();
        gone.revision += 1;
        tell(&mut window, &clock, owls, discussion(place::DiscussionMessage::Changed(Ok(Box::new(gone)))));
        let todo = window.update(Message::Dialog(DialogMessage::Confirm), clock.at());
        assert!(todo.is_empty(), "{todo:?}");
        let refused = match window.dialog().map(crate::window::Dialog::asking) {
            Some(Asking::Attachment(editing)) => editing.refused().map(words::Sentence::in_english),
            _ => None,
        };
        assert_eq!(refused.as_deref(), Some("This message no longer exists."));
    }

    #[test]
    fn a_text_edit_sends_the_alt_text_of_the_files_it_goes_on_with() {
        let clock = Clock(Instant::now());
        let (mut window, owls) = with_pictures(&clock);
        tell(&mut window, &clock, owls, discussion(place::DiscussionMessage::Edit(message_id(2))));
        tell(&mut window, &clock, owls, discussion(place::DiscussionMessage::EditDraft("the board, at dusk".into())));
        let todo = tell(&mut window, &clock, owls, discussion(place::DiscussionMessage::SaveEdit));
        let [crate::Ask::At(_, place::Ask::EditMessage { alts, answer, .. })] = &todo[..] else { panic!("{todo:?}") };
        let alts: Vec<_> =
            alts.iter().map(|alt| (alt.file, alt.alt.as_ref().map(proto::rules::AltText::as_str))).collect();
        assert_eq!((alts, *answer), (vec![(file_id(1), Some("a board")), (file_id(2), None)], place::EditAnswer::Text));
    }

    #[test]
    fn an_alt_edits_answer_with_no_dialog_waiting_is_a_toast_and_the_message_as_it_is_now() {
        let clock = Clock(Instant::now());
        let (mut window, owls) = with_pictures(&clock);
        let mut changed = said(2, 6, ADA, "the board");
        changed.revision += 1;
        changed.attachments = vec![picture(1, Some("two dice")), picture(2, None)];
        tell(&mut window, &clock, owls, discussion(place::DiscussionMessage::AltChanged(Ok(Box::new(changed)))));
        let toast = window.toast().expect("said");
        assert_eq!((toast.said().in_english(), toast.kind()), ("Alt text updated".to_owned(), design::Status::Success));
        let alt = window.places()[0].discussion().and_then(|open| {
            let held = open.timeline()?.get(&message_id(2))?;
            held.attachments[0].alt.as_ref().map(|alt| alt.as_str().to_owned())
        });
        assert_eq!(alt.as_deref(), Some("two dice"), "the picture shows it");
        let gone = crate::harness::refused(proto::chatkord_v1::ErrorCode::NotFound);
        tell(&mut window, &clock, owls, discussion(place::DiscussionMessage::AltChanged(Err(gone))));
        let toast = window.toast().expect("said");
        assert_eq!(
            (toast.said().in_english(), toast.kind()),
            ("This message no longer exists.".to_owned(), design::Status::Danger)
        );
        let other = crate::harness::refused(proto::chatkord_v1::ErrorCode::Internal);
        tell(&mut window, &clock, owls, discussion(place::DiscussionMessage::AltChanged(Err(other))));
        assert_eq!(
            window.toast().map(|toast| toast.said().in_english()).as_deref(),
            Some("Couldn't update the alt text. Please try again.")
        );
    }
}
