//! A picture opened from a message shows over the window: its thumbnail while the original is fetched, the original
//! once the host holds it.

use std::time::Instant;

use chat::{Attachment, Picture};
use i_slint_backend_testing::AccessibleRole;
use proto::files::{AttachmentName, FileId, MediaType, PictureType};
use screens::harness::{self, ADA, Clock};
use screens::{DiscussionMessage, PlaceMessage, ServerMessage, Window, WindowMessage};
use slint::{Image, Rgba8Pixel, SharedPixelBuffer};
use ui::Painted;
use ui::headless::Drawn;

use crate::common::{SIZE, control, now, settle, shown};

const NAME: &str = "board.jpg";
/// What the host paints a picture, which nothing else the window shows is.
const GREEN: Rgba8Pixel = Rgba8Pixel { r: 40, g: 200, b: 90, a: 255 };
const RED: Rgba8Pixel = Rgba8Pixel { r: 220, g: 40, b: 40, a: 255 };

fn file(byte: u8) -> FileId {
    FileId::from_bytes([byte; FileId::LEN])
}

/// #general with a message whose picture, `original` with its `thumbnail`, is open in the viewer.
fn viewing(original: FileId, thumbnail: FileId) -> Window {
    let clock = Clock(Instant::now());
    let (mut window, owls) = harness::chatting(&clock);
    let mut message = harness::said(2, 6, ADA, "the board");
    message.attachments = vec![Attachment {
        file: original,
        name: AttachmentName::parse(NAME).unwrap(),
        size: 1000,
        media: MediaType::Picture(PictureType::Jpeg),
        picture: Some(Picture { width: 800, height: 600, thumbnail: Some(thumbnail) }),
        alt: None,
        cover: proto::rules::Cover::Plain,
    }];
    let told = DiscussionMessage::Told { timeline: harness::general_timeline(), message: Box::new(message.clone()) };
    window.update(WindowMessage::At(owls, PlaceMessage::Discussion(told)), clock.at());
    let view = DiscussionMessage::View { message: message.id.clone(), file: original };
    window.update(WindowMessage::At(owls, PlaceMessage::Discussion(view)), clock.at());
    window
}

/// The files of the pictures the window shows now.
fn pictures(drawn: &Drawn) -> Vec<FileId> {
    drawn
        .shown
        .painted()
        .into_iter()
        .filter_map(|painted| match painted {
            Painted::Picture { picture, .. } => Some(picture),
            _ => None,
        })
        .collect()
}

/// Paints `file` in `colour` wherever the window shows it; whether it shows anywhere.
fn paint(drawn: &Drawn, file: FileId, colour: Rgba8Pixel) -> bool {
    let pixels = [colour.r, colour.g, colour.b, colour.a].repeat(64);
    let image = Image::from_rgba8(SharedPixelBuffer::<Rgba8Pixel>::clone_from_slice(&pixels, 8, 8));
    let painted = drawn.shown.painted();
    let held: Vec<_> = painted
        .iter()
        .filter(|painted| matches!(painted, Painted::Picture { picture, .. } if *picture == file))
        .collect();
    for each in &held {
        drawn.shown.picture(each, image.clone());
    }
    !held.is_empty()
}

/// Whether the middle of the viewer's picture is green.
fn green_in_the_middle(drawn: &Drawn) -> bool {
    let viewer = control(drawn, AccessibleRole::Groupbox, NAME);
    let (x, y) = (viewer.centre.x as u32, (viewer.at.y + viewer.size.height * 0.4) as u32);
    let pixel = drawn.draw()[(y * SIZE.width + x) as usize];
    (pixel.r, pixel.g, pixel.b) == (GREEN.r, GREEN.g, GREEN.b)
}

#[test]
fn a_viewed_picture_shows_its_thumbnail_while_the_original_is_fetched_and_the_original_once_held() {
    let (original, thumbnail) = (file(1), file(2));
    let mut drawn = shown(viewing(original, thumbnail));
    assert!(pictures(&drawn).contains(&thumbnail), "{:?}", drawn.shown.painted());
    assert!(!pictures(&drawn).contains(&original), "not held yet");
    assert!(paint(&drawn, thumbnail, GREEN) && green_in_the_middle(&drawn), "the thumbnail fills the middle");

    let owls = harness::id(&drawn.window, 0);
    let ready = WindowMessage::At(owls, PlaceMessage::Server(ServerMessage::FileReady(original)));
    drawn.window.update(ready, now());
    drawn.shown.show(&drawn.window);
    settle(&mut drawn);
    assert!(pictures(&drawn).contains(&original), "{:?}", drawn.shown.painted());
    paint(&drawn, thumbnail, RED);
    assert!(paint(&drawn, original, GREEN) && green_in_the_middle(&drawn), "the original fills the middle");
}

/// The viewer's popup takes the focus from the composer as it shows, so Escape is the viewer's.
#[test]
fn escape_closes_a_viewer_opened_while_the_composer_holds_the_focus() {
    let (original, thumbnail) = (file(1), file(2));
    let mut window = viewing(original, thumbnail);
    let owls = harness::id(&window, 0);
    window.update(WindowMessage::At(owls, PlaceMessage::Discussion(DiscussionMessage::CloseViewer)), now());
    let mut drawn = shown(window);
    let message =
        drawn.window.places()[0].discussion().and_then(|open| open.timeline()?.last()).map(|said| said.id.clone());
    let view = DiscussionMessage::View { message: message.expect("the picture's message"), file: original };
    drawn.window.update(WindowMessage::At(owls, PlaceMessage::Discussion(view)), now());
    drawn.shown.show(&drawn.window);
    settle(&mut drawn);
    crate::common::key(&drawn, slint::platform::Key::Escape);
    let said = crate::common::said(&drawn);
    let closed = said.iter().any(|message| {
        matches!(message, WindowMessage::At(_, PlaceMessage::Discussion(DiscussionMessage::CloseViewer)))
    });
    assert!(closed, "{said:?}");
}
