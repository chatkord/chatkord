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

impl Discussion {
    /// The pictures the open viewer steps among, in its message's order, its files and the pictures still under
    /// their covers passed; none while no viewer is open.
    fn viewer_pictures(&self) -> Vec<FileId> {
        self.viewed().map_or_else(Vec::new, |(message, _)| {
            message
                .attachments
                .iter()
                .filter(|file| file.picture.is_some() && !self.covered(&message.id, file))
                .map(|file| file.file)
                .collect()
        })
    }

    /// The open viewer has another picture of its message to step to, by its keys and its arrows.
    pub fn viewer_steps(&self) -> bool {
        self.viewer_pictures().len() > 1
    }
}

/// The viewer stepped to the message's previous or next picture, wrapping at either end, so one picture alone stays.
pub(super) fn view_stepped(open: &mut Discussion, step: Step) -> Vec<Ask> {
    let pictures = open.viewer_pictures();
    let at = open.viewed().and_then(|(_, held)| pictures.iter().position(|file| *file == held.file));
    if let (Some(at), Some(viewing)) = (at, open.viewing.as_mut()) {
        let most = pictures.len();
        viewing.file = pictures[match step {
            Step::Previous => (at + most - 1) % most,
            Step::Next => (at + 1) % most,
        }];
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
    use crate::quick::Step;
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

    /// A picture with its thumbnail, under no cover or under one.
    fn picture(byte: u8, cover: Cover) -> chat::Attachment {
        let file = FileId::from_bytes([byte; FileId::LEN]);
        chat::Attachment {
            file,
            name: AttachmentName::parse(&format!("shot-{byte}.png")).unwrap(),
            size: 1000,
            media: MediaType::Picture(PictureType::Png),
            picture: Some(chat::Picture { width: 4, height: 3, thumbnail: Some(file) }),
            alt: None,
            cover,
        }
    }

    /// The file the viewer holds, once a message is told and its first picture opened.
    fn opened(window: &mut crate::window::Window, clock: &Clock, owls: crate::PlaceId, message: chat::Message) {
        let id = message.id.clone();
        let file = message.attachments[0].file;
        crate::harness::tell(window, clock, owls, told(message));
        crate::harness::tell(window, clock, owls, discussion(DiscussionMessage::View { message: id, file }));
    }

    #[test]
    fn the_viewer_steps_to_the_messages_pictures_wrapping_and_past_the_covered_and_the_file() {
        let clock = Clock(Instant::now());
        let (mut window, owls) = chatting(&clock);
        let mut message = said(2, 6, ADA, "the board");
        message.attachments = vec![
            picture(1, Cover::Plain),
            picture(2, Cover::Plain),
            picture(3, Cover::Spoiler),
            chat::Attachment {
                file: FileId::from_bytes([4; FileId::LEN]),
                name: AttachmentName::parse("rules.pdf").unwrap(),
                size: 1000,
                media: MediaType::Bytes,
                picture: None,
                alt: None,
                cover: Cover::Plain,
            },
        ];
        opened(&mut window, &clock, owls, message);
        let held = |window: &crate::window::Window| {
            window.places()[0].discussion().and_then(|open| open.viewed()).map(|(_, file)| file.file)
        };
        let (first, second) = (FileId::from_bytes([1; FileId::LEN]), FileId::from_bytes([2; FileId::LEN]));
        let step = |window: &mut crate::window::Window, step: Step| {
            crate::harness::tell(window, &clock, owls, discussion(DiscussionMessage::StepViewer(step)));
        };
        assert_eq!(held(&window), Some(first), "the first picture is the one opened");
        let steps = window.places()[0].discussion().is_some_and(super::Discussion::viewer_steps);
        assert!(steps, "two pictures to step among");
        step(&mut window, Step::Next);
        assert_eq!(held(&window), Some(second), "one step on goes to the next");
        step(&mut window, Step::Next);
        assert_eq!(held(&window), Some(first), "the end wraps, past the covered picture and the file");
        step(&mut window, Step::Previous);
        assert_eq!(held(&window), Some(second), "and back wraps the same way");
    }

    #[test]
    fn a_viewer_over_one_picture_or_over_none_does_not_step() {
        let clock = Clock(Instant::now());
        let (mut window, owls) = chatting(&clock);
        let mut message = said(2, 6, ADA, "one only");
        message.attachments = vec![picture(1, Cover::Plain)];
        crate::harness::tell(&mut window, &clock, owls, discussion(DiscussionMessage::StepViewer(Step::Next)));
        assert!(window.places()[0].discussion().is_some_and(|open| open.viewed().is_none()), "none open, none steps");
        opened(&mut window, &clock, owls, message);
        let held = window.places()[0].discussion().and_then(|open| open.viewed()).map(|(_, file)| file.file);
        crate::harness::tell(&mut window, &clock, owls, discussion(DiscussionMessage::StepViewer(Step::Previous)));
        assert_eq!(
            window.places()[0].discussion().and_then(|open| open.viewed()).map(|(_, file)| file.file),
            held,
            "one picture does not step"
        );
        assert!(window.places()[0].discussion().is_some_and(|open| !open.viewer_steps()), "nor shows its arrows");
    }
}
