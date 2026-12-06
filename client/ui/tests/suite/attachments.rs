//! A message's files and the composer's strip: each picture opens the viewer, each file's Save, each strip tile's way
//! out and the paperclip send theirs, and the viewer saves and closes by its buttons, Escape or a press beside the
//! picture.

use std::time::Instant;

use chat::{Attachment, Picture};
use i_slint_backend_testing::AccessibleRole;
use proto::files::{AttachmentName, FileId, FileKind, FileRefusal, MediaType, PictureType};
use proto::rules::Grant;
use screens::harness::{self, ADA, Clock};
use screens::{DiscussionMessage, PlaceAsk, PlaceMessage, ServerMessage, Upload, Uploaded, Window, WindowMessage};
use slint::platform::Key;
use ui::headless::{Drawn, Part};
use words::{Phrase, Sentence};

use crate::common::{click, control, control_in, go, key, pressed, said, shown};
use crate::fixtures::WORDS;

const BUTTON: AccessibleRole = AccessibleRole::Button;
const GRANTS: [Grant; 3] = [Grant::ChannelRead, Grant::SendMessage, Grant::AttachFiles];

const fn file(byte: u8) -> FileId {
    FileId::from_bytes([byte; FileId::LEN])
}

/// `name`, a picture with its thumbnail where it has one.
fn attached(file: FileId, name: &str, thumbnail: Option<FileId>) -> Attachment {
    Attachment {
        file,
        name: AttachmentName::parse(name).unwrap(),
        size: 2_400_000,
        media: if thumbnail.is_some() { MediaType::Picture(PictureType::Png) } else { MediaType::Bytes },
        picture: thumbnail.map(|thumbnail| Picture { width: 800, height: 600, thumbnail: Some(thumbnail) }),
    }
}

/// Ada's message in #general with two pictures and a file, the account allowed to attach.
fn with_files() -> (Window, Clock) {
    let clock = Clock(Instant::now());
    let mut message = harness::said(2, 6, ADA, "the board");
    message.attachments = vec![
        attached(file(1), "dice.png", Some(file(11))),
        attached(file(2), "saturday.png", Some(file(12))),
        attached(file(3), "rules.pdf", None),
    ];
    let window = crate::fixtures::chatting_with(message, &GRANTS);
    (window, clock)
}

/// The upload a drop of `name` on #general asked.
fn dropped(window: &mut Window, clock: &Clock, name: &str) -> Upload {
    let owls = harness::id(window, 0);
    let todo = harness::tell(
        window,
        clock,
        owls,
        harness::discussion(DiscussionMessage::Dropped(vec![std::path::PathBuf::from(name)])),
    );
    let [screens::Ask::At(_, PlaceAsk::Upload { upload, .. })] = &todo[..] else { panic!("{todo:?}") };
    *upload
}

fn uploaded(window: &mut Window, clock: &Clock, upload: Upload, said: Result<Uploaded, terms::FileError>) {
    let owls = harness::id(window, 0);
    let told = DiscussionMessage::Upload { compose: harness::general_compose(), upload, said };
    harness::tell(window, clock, owls, harness::discussion(told));
}

fn discussed(sent: &[WindowMessage]) -> Vec<&DiscussionMessage> {
    sent.iter()
        .filter_map(|message| match message {
            WindowMessage::At(_, PlaceMessage::Discussion(said)) => Some(said),
            _ => None,
        })
        .collect()
}

#[test]
fn every_press_on_the_files_sends_what_it_names() {
    let (mut window, clock) = with_files();
    let sending = dropped(&mut window, &clock, "board.png");
    let kept = dropped(&mut window, &clock, "map.png");
    uploaded(&mut window, &clock, kept, Ok(Uploaded::Kept(file(9))));
    let drawn = shown(window);
    let viewed = |label: &str| match discussed(&pressed(&drawn, BUTTON, label))[..] {
        [DiscussionMessage::View { file, .. }] => *file,
        ref other => panic!("{label}: {other:?}"),
    };
    assert_eq!((viewed("dice.png"), viewed("saturday.png")), (file(1), file(2)), "each picture opens its own");
    let saved = pressed(&drawn, BUTTON, &WORDS.phrase(Phrase::Save));
    assert!(
        matches!(discussed(&saved)[..], [DiscussionMessage::Save { file: saved, .. }] if *saved == file(3)),
        "{saved:?}"
    );
    assert_eq!(removed(&drawn, &WORDS.phrase(Phrase::CancelUpload)), sending, "a file still sending is cancelled");
    assert_eq!(removed(&drawn, &remove("map.png")), kept, "one the server kept is removed");
    let attach = pressed(&drawn, BUTTON, &WORDS.phrase(Phrase::AttachFile));
    assert!(matches!(discussed(&attach)[..], [DiscussionMessage::Attach]), "{attach:?}");
}

#[test]
fn a_refused_file_is_removed_by_its_way_out() {
    let (mut window, clock) = with_files();
    let refused = dropped(&mut window, &clock, "all-photos.zip");
    let too_big = terms::FileError::Refused { kind: FileKind::Attachment, refusal: FileRefusal::TooLarge };
    uploaded(&mut window, &clock, refused, Err(too_big));
    let drawn = shown(window);
    assert_eq!(removed(&drawn, &remove("all-photos.zip")), refused);
}

/// What Remove or Cancel on a tile of the strip is named for `name`.
fn remove(name: &str) -> String {
    WORDS.say(&Sentence::RemoveFile(name.to_owned()))
}

/// The upload the strip's button named `label` takes out.
fn removed(drawn: &Drawn, label: &str) -> Upload {
    match discussed(&pressed(drawn, BUTTON, label))[..] {
        [DiscussionMessage::RemoveFile(upload)] => *upload,
        ref other => panic!("{label}: {other:?}"),
    }
}

/// #general with dice.png, sent alone, opened in the viewer once the channel shows.
fn viewing() -> Drawn {
    let mut message = harness::said(2, 6, ADA, "the board");
    message.attachments = vec![attached(file(1), "dice.png", Some(file(11)))];
    let mut drawn = shown(crate::fixtures::chatting_with(message, &GRANTS));
    let owls = harness::id(&drawn.window, 0);
    let view = DiscussionMessage::View { message: harness::message_id(2), file: file(1) };
    go(&mut drawn, WindowMessage::At(owls, PlaceMessage::Discussion(view)));
    drawn
}

#[test]
fn the_viewer_saves_and_closes_by_its_buttons_and_escape() {
    let drawn = viewing();
    let viewer = control(&drawn, AccessibleRole::Groupbox, "dice.png");
    let in_viewer = |label: &str| control_in(&drawn, &viewer, BUTTON, label).centre;
    click(&drawn, in_viewer(&WORDS.phrase(Phrase::Save)));
    let saved = said(&drawn);
    assert!(
        matches!(discussed(&saved)[..], [DiscussionMessage::Save { file: saved, .. }] if *saved == file(1)),
        "{saved:?}"
    );
    click(&drawn, in_viewer(&WORDS.phrase(Phrase::Close)));
    let closed = said(&drawn);
    assert!(discussed(&closed).iter().any(|said| matches!(said, DiscussionMessage::CloseViewer)), "{closed:?}");
    let drawn = viewing();
    key(&drawn, Key::Escape);
    let escaped = said(&drawn);
    assert!(discussed(&escaped).iter().any(|said| matches!(said, DiscussionMessage::CloseViewer)), "{escaped:?}");
}

/// A press on the picture is the picture's; one on the scrim beside it closes the viewer, as in every chat app.
#[test]
fn a_press_beside_the_viewers_picture_closes_it_and_one_on_it_does_not() {
    let drawn = viewing();
    let viewer = control(&drawn, AccessibleRole::Groupbox, "dice.png");
    let middle = slint::LogicalPosition::new(viewer.centre.x, viewer.at.y + viewer.size.height * 0.4);
    click(&drawn, middle);
    let on = said(&drawn);
    assert!(discussed(&on).is_empty(), "on the picture: {on:?}");
    // Inside the scrim's padding, which the picture never reaches.
    click(&drawn, slint::LogicalPosition::new(viewer.at.x + 8.0, viewer.at.y + 8.0));
    let closed = said(&drawn);
    assert!(
        discussed(&closed).iter().any(|said| matches!(said, DiscussionMessage::CloseViewer)),
        "beside it: {closed:?}"
    );
}

/// A picture of the canvas's kind: a table in one colour over a floor in another.
struct Shot {
    name: &'static str,
    file: FileId,
    thumbnail: FileId,
    shape: (u32, u32),
    table: [u8; 3],
    floor: [u8; 3],
}

const DICE: Shot = Shot {
    name: "dice.png",
    file: file(0x10),
    thumbnail: file(0x11),
    shape: (1600, 1200),
    table: [0x2E, 0x5A, 0x43],
    floor: [0x5B, 0x3A, 0x24],
};
const TABLE: Shot = Shot {
    name: "table.png",
    file: file(0x12),
    thumbnail: file(0x13),
    shape: (1600, 1200),
    table: [0x3B, 0x2F, 0x5C],
    floor: [0x2A, 0x21, 0x42],
};
const CARDS: Shot = Shot {
    name: "cards.png",
    file: file(0x14),
    thumbnail: file(0x15),
    shape: (1200, 1200),
    table: [0x7A, 0x2E, 0x3B],
    floor: [0x4A, 0x1C, 0x24],
};
const SNACKS: Shot = Shot {
    name: "snacks.png",
    file: file(0x16),
    thumbnail: file(0x17),
    shape: (1200, 1200),
    table: [0x1F, 0x4E, 0x6B],
    floor: [0x6B, 0x4A, 0x2A],
};
const SHOTS: [Shot; 4] = [DICE, TABLE, CARDS, SNACKS];
const BOARD: Shot = Shot {
    name: "board.png",
    file: file(0x18),
    thumbnail: file(0x19),
    shape: (1024, 768),
    table: [0x5B, 0x3A, 0x24],
    floor: [0x2E, 0x5A, 0x43],
};

impl Shot {
    fn attachment(&self) -> Attachment {
        let (width, height) = self.shape;
        Attachment {
            file: self.file,
            name: AttachmentName::parse(self.name).unwrap(),
            size: 2_400_000,
            media: MediaType::Picture(PictureType::Png),
            picture: Some(Picture { width, height, thumbnail: Some(self.thumbnail) }),
        }
    }

    /// The picture decoded, at a quarter of its size.
    fn image(&self) -> slint::Image {
        let (width, height) = (self.shape.0 / 4, self.shape.1 / 4);
        let horizon = height * 4 / 5;
        let pixels: Vec<u8> = (0..height)
            .flat_map(|y| {
                let [r, g, b] = if y < horizon { self.table } else { self.floor };
                (0..width).flat_map(move |_| [r, g, b, 0xFF])
            })
            .collect();
        let buffer = slint::SharedPixelBuffer::<slint::Rgba8Pixel>::clone_from_slice(&pixels, width, height);
        slint::Image::from_rgba8(buffer)
    }
}

/// The canvas's chat.files: a picture sent alone, three sent together and a file to save, the server's limits told,
/// in a window `size` big.
fn canvas_files(then: impl FnOnce(&mut Window, &Clock), size: slint::PhysicalSize) -> Drawn {
    let clock = Clock(Instant::now());
    let (mut window, owls) = harness::chatting(&clock);
    harness::standing(&mut window, &clock, owls, &GRANTS);
    harness::people_listed(&mut window, &clock, owls);
    let mut alone = harness::said(2, 7, "bo", "");
    alone.attachments = vec![DICE.attachment()];
    let mut photos = harness::said(3, 8, "mira", "photos from Saturday");
    photos.attachments = vec![TABLE.attachment(), CARDS.attachment(), SNACKS.attachment()];
    let mut printable = harness::said(4, 9, "grace", "and the rules, printable");
    printable.attachments = vec![attached(file(0x1A), "rules-v2.pdf", None)];
    printable.attachments[0].size = 1_200_000;
    for message in [alone, photos, printable] {
        harness::tell(&mut window, &clock, owls, harness::told(message));
    }
    let identity = terms::ServerIdentity { name: Some("Night Owls".into()), colour: None, picture: None };
    let limits = terms::FileLimits { attachment: Some(50 << 20), account: Some(1 << 30) };
    harness::tell(&mut window, &clock, owls, PlaceMessage::Server(ServerMessage::Greeted { identity, limits }));
    for shot in &SHOTS {
        harness::tell(&mut window, &clock, owls, PlaceMessage::Server(ServerMessage::FileReady(shot.thumbnail)));
    }
    then(&mut window, &clock);
    let mut drawn = Drawn::new(window, design::Scheme::Dark, size);
    crate::common::settle(&mut drawn);
    for painted in drawn.shown.painted() {
        if let ui::Painted::Picture { picture, .. } = painted {
            match SHOTS.iter().find(|shot| shot.file == picture || shot.thumbnail == picture) {
                Some(shot) => drawn.shown.picture(&painted, shot.image()),
                // The board waiting to send, as the host reads it from its file.
                None => drawn.shown.picture(&painted, BOARD.image()),
            }
        }
    }
    drawn
}

#[test]
fn the_files_the_strip_the_drop_and_the_viewer_are_the_references() {
    let files = slint::PhysicalSize::new(720, 640);
    let sending = |window: &mut Window, clock: &Clock| {
        let (map, board) = (dropped(window, clock, "map-pack.zip"), dropped(window, clock, "board.png"));
        uploaded(window, clock, map, Ok(Uploaded::Sent { sent: 4_100_000, of: 12_000_000 }));
        uploaded(window, clock, board, Ok(Uploaded::Sent { sent: 860_000, of: 860_000 }));
        uploaded(window, clock, board, Ok(Uploaded::Kept(file(0x18))));
    };
    crate::common::part_both(&mut canvas_files(sending, files), &Part::component("PendingStrip"), "chat-files");
    let refused = |window: &mut Window, clock: &Clock| {
        for (name, refusal) in
            [("season-recap.mp4", FileRefusal::TooLarge), ("all-photos.zip", FileRefusal::AccountFull)]
        {
            let upload = dropped(window, clock, name);
            uploaded(window, clock, upload, Err(terms::FileError::Refused { kind: FileKind::Attachment, refusal }));
        }
    };
    crate::common::part_both(&mut canvas_files(refused, files), &Part::component("ChatPane"), "chat-files-refused");
    let over = |window: &mut Window, clock: &Clock| drop(window.update(WindowMessage::FilesHovered(true), clock.at()));
    crate::common::part_both(&mut canvas_files(over, files), &Part::component("ChatPane"), "chat-files-drop");
    let viewing = |window: &mut Window, clock: &Clock| {
        let owls = harness::id(window, 0);
        let view = DiscussionMessage::View { message: harness::message_id(2), file: DICE.file };
        harness::tell(window, clock, owls, harness::discussion(view));
        harness::tell(window, clock, owls, PlaceMessage::Server(ServerMessage::FileReady(DICE.file)));
    };
    crate::common::part_both(
        &mut canvas_files(viewing, slint::PhysicalSize::new(1280, 768)),
        &Part::component("Viewer"),
        "chat-files-viewer",
    );
}
