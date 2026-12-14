//! The picture viewer, a file saved and what a link did.

use super::*;

pub(super) fn view_opened(open: &mut Discussion, message: MessageId, file: FileId) -> Vec<Ask> {
    let held = open.timeline().and_then(|timeline| timeline.get(&message));
    let Some(sent) =
        held.and_then(|held| held.attachments.iter().find(|sent| sent.file == file && sent.picture.is_some()))
    else {
        return Vec::new();
    };
    // A press on a covered picture lifts the cover and opens nothing.
    if open.covered(&message, sent) {
        open.uncovered.insert((message, file));
    } else {
        open.viewing = Some(Viewing { message, file });
    }
    Vec::new()
}

pub(super) fn file_saved(open: &mut Discussion, saved: Result<SaveAnswer, terms::FileError>) -> Vec<Ask> {
    open.notice = match saved {
        Ok(SaveAnswer::Saved | SaveAnswer::Dismissed) => None,
        Ok(SaveAnswer::NoDialog) => Some(Sentence::Phrase(Phrase::NoSaveDialog)),
        Err(failed) => Some(failure::file(&failed)),
    };
    Vec::new()
}

#[cfg(test)]
mod tests {
    use crate::harness::{ADA, Clock, chatting, discussion, said, told};
    use crate::place::DiscussionMessage;
    use proto::files::{AttachmentName, FileId, MediaType, PictureType};
    use proto::rules::Cover;
    use std::time::Instant;

    #[test]
    fn a_press_on_a_covered_picture_uncovers_it_for_this_viewer_and_the_next_opens_it() {
        let clock = Clock(Instant::now());
        let (mut window, owls) = chatting(&clock);
        let file = FileId::from_bytes([3; FileId::LEN]);
        let mut message = said(2, 6, ADA, "no peeking");
        message.attachments = vec![chat::Attachment {
            file,
            name: AttachmentName::parse("ending.png").unwrap(),
            size: 1000,
            media: MediaType::Picture(PictureType::Png),
            picture: Some(chat::Picture { width: 4, height: 3, thumbnail: Some(file) }),
            alt: None,
            cover: Cover::Spoiler,
        }];
        let todo = crate::harness::tell(&mut window, &clock, owls, told(message.clone()));
        let fetches = |todo: &[crate::Ask]| {
            todo.iter().filter(|ask| matches!(ask, crate::Ask::At(_, crate::place::Ask::FetchFile { .. }))).count()
        };
        assert_eq!(fetches(&todo), 0, "a covered picture is not loaded");
        let covered = |window: &crate::window::Window| {
            let open = window.places()[0].discussion().expect("open");
            open.covered(&message.id, &message.attachments[0])
        };
        assert!(covered(&window), "covered at first");
        let press = DiscussionMessage::View { message: message.id.clone(), file };
        let todo = crate::harness::tell(&mut window, &clock, owls, discussion(press.clone()));
        assert!(!covered(&window), "the press lifted the cover");
        assert_eq!(fetches(&todo), 1, "and its picture is loaded now");
        assert!(window.places()[0].discussion().is_some_and(|open| open.viewed().is_none()), "and opened nothing");
        crate::harness::tell(&mut window, &clock, owls, discussion(press));
        assert!(window.places()[0].discussion().is_some_and(|open| open.viewed().is_some()), "the next press opens it");
    }
}
