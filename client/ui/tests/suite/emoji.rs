//! Emoji as a message draws them: words have no colour, every kind of emoji is drawn in colour inside the words' box
//! from the bundled set, and a server's own emoji is its picture, painted in the line where its name stands.

use chat::{Body, Mark, MarkKind};
use i_slint_backend_testing::{AccessibleRole, ElementHandle};
use proto::files::FileId;
use proto::rules::Grant;
use screens::harness::{self, ADA};
use screens::{EmojiMessage, PlaceMessage, ServerEmoji, ServerMessage, WindowMessage};
use slint::{Image, Rgb8Pixel, Rgba8Pixel, SharedPixelBuffer};
use ui::Painted;
use ui::headless::Drawn;

use crate::common::{SIZE, go, shown};

const READ: [Grant; 2] = [Grant::ChannelRead, Grant::SendMessage];

/// #general with Ada's message at place 2 saying `body`.
fn saying(body: Body) -> Drawn {
    let mut message = harness::said(2, 6, ADA, "");
    message.body = Some(body);
    shown(crate::fixtures::chatting_with(message, &READ))
}

/// A whole coordinate in the window as a pixel's index.
#[expect(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "a coordinate inside the window: whole, positive and far below usize's bound"
)]
fn pixel(whole: f32) -> usize {
    whole.max(0.0).round() as usize
}

/// The box of the message's words, which a screen reader reads as `said`: left, top, right and bottom.
fn words_box(drawn: &Drawn, said: &str) -> [usize; 4] {
    let words = ElementHandle::find_by_accessible_label(drawn.shown.component(), said)
        .find(|element| element.accessible_role() == Some(AccessibleRole::Text))
        .unwrap_or_else(|| panic!("no words {said:?}"));
    let (at, size) = (words.absolute_position(), words.size());
    [pixel(at.x), pixel(at.y), pixel(at.x + size.width), pixel(at.y + size.height)]
}

/// How many pixels in `area` of `pixels` match `wanted`.
fn counted(pixels: &[Rgb8Pixel], [left, top, right, bottom]: [usize; 4], wanted: impl Fn(Rgb8Pixel) -> bool) -> usize {
    let width = SIZE.width as usize;
    (top..bottom).flat_map(|y| (left..right).map(move |x| y * width + x)).filter(|at| wanted(pixels[*at])).count()
}

/// Visibly coloured, not a grey.
fn coloured(pixel: Rgb8Pixel) -> bool {
    const LEAST_CHANNEL_SPREAD: u8 = 40;
    pixel.r.abs_diff(pixel.g) > LEAST_CHANNEL_SPREAD || pixel.g.abs_diff(pixel.b) > LEAST_CHANNEL_SPREAD
}

#[test]
fn words_have_no_colour_and_every_kind_of_emoji_has_some_inside_their_box() {
    let plain = saying(Body::plain("Aa"));
    assert_eq!(
        counted(&plain.draw(), words_box(&plain, "Aa"), coloured),
        0,
        "a colour test that fires on words proves nothing"
    );
    // A face, a base with its tone, a family joined by ZWJs, a flag, a keycap and a symbol made an emoji.
    for emoji in [
        "\u{1F642}",
        "\u{1F44D}\u{1F3FD}",
        "\u{1F468}\u{200D}\u{1F469}\u{200D}\u{1F467}",
        "\u{1F1EC}\u{1F1F7}",
        "#\u{FE0F}\u{20E3}",
        "\u{2764}\u{FE0F}",
    ] {
        let drawn = saying(Body::plain(emoji));
        // A drawn glyph at the message's size colours dozens of pixels; a blank or a one-colour one none.
        let count = counted(&drawn.draw(), words_box(&drawn, emoji), coloured);
        assert!(count > 30, "{emoji}: only {count} coloured pixels");
    }
}

/// What the host paints a picture, which nothing else in a channel is.
const ORANGE: Rgba8Pixel = Rgba8Pixel { r: 0xC2, g: 0x6A, b: 0x2E, a: 255 };

#[test]
fn a_server_emojis_picture_is_painted_in_its_line() {
    let text = "a :owl: b";
    let owl = chat::EmojiId::parse("e-owl").unwrap();
    let file = FileId::from_bytes([5; FileId::LEN]);
    let body = Body::new(text, vec![Mark { range: 2..7, kind: MarkKind::CustomEmoji(owl.clone()) }]).unwrap();
    let mut drawn = saying(body);
    let owls = harness::id(&drawn.window, 0);
    let added = ServerEmoji { id: owl, name: proto::rules::emoji_name("owl").unwrap(), file, made_by: None };
    go(&mut drawn, WindowMessage::At(owls, PlaceMessage::Emoji(EmojiMessage::Added(added))));
    go(&mut drawn, WindowMessage::At(owls, PlaceMessage::Server(ServerMessage::FileReady(file))));
    let painted = drawn.shown.painted();
    let held = painted.iter().find(|each| matches!(each, Painted::Picture { picture, .. } if *picture == file));
    let pixels = [ORANGE.r, ORANGE.g, ORANGE.b, ORANGE.a].repeat(64);
    let picture = Image::from_rgba8(SharedPixelBuffer::<Rgba8Pixel>::clone_from_slice(&pixels, 8, 8));
    drawn.shown.picture(held.expect("the emoji's picture is shown"), picture);
    let area = words_box(&drawn, text);
    let line = pixel(drawn.window.look().messages.size.line_height(design::TypeStyle::Message));
    assert!((area[3] - area[1]).abs_diff(line) <= 1, "one line, as tall as the words': {area:?}");
    let orange = counted(&drawn.draw(), area, |pixel| (pixel.r, pixel.g, pixel.b) == (ORANGE.r, ORANGE.g, ORANGE.b));
    // A picture of the line's height less its padding covers well over a hundred pixels; a missing one none.
    assert!(orange > 100, "only {orange} pixels of the picture in the line");
}
