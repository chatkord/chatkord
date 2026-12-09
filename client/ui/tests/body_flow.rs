//! A message's words, laid out in Rust and drawn as pieces: they take the height their width gives, and each link and
//! mention in them is one button a screen reader can press.
#![cfg(feature = "testing")]
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    reason = "a test crate: a failed step is the test failing"
)]

use design::Scheme;
use i_slint_backend_testing::{AccessibleRole, ElementHandle};
use screens::chat::{Body, Mark, MarkKind};
use screens::harness::{Clock, chatting, said, tell, told};
use slint::PhysicalSize;
use std::time::Instant;
use terms::MemberId;

use screens::harness::ADA;
const LINK: &str = "https://example.invalid/a";
const LINE: f32 = design::TypeStyle::Message.line_height();

/// `see @Ada and <link> ` and then words enough to fill several lines of a narrow window.
fn words() -> (String, Vec<Mark>) {
    let mut text = format!("see @Ada and {LINK} ");
    text.push_str(&"the voice channel is ready for everyone to join ".repeat(8));
    let marks = vec![
        Mark { range: 4..8, kind: MarkKind::Mention(MemberId::parse(ADA).unwrap()) },
        Mark { range: 13..13 + LINK.len(), kind: MarkKind::Link },
    ];
    (text, marks)
}

/// A window of `width` showing the channel with that message in it.
fn drawn(width: u32) -> (ui::headless::Drawn, Clock) {
    let clock = Clock(Instant::now());
    let (mut window, owls) = chatting(&clock);
    let (text, marks) = words();
    let mut message = said(2, 6, ADA, &text);
    message.body = Some(Body::new(text, marks).unwrap());
    tell(&mut window, &clock, owls, told(message));
    let mut drawn = ui::headless::Drawn::new(window, Scheme::Dark, PhysicalSize::new(width, 700));
    drawn.settle(|| clock.at());
    (drawn, clock)
}

/// The height of the message's words, which a screen reader reads as the whole text.
fn height(drawn: &ui::headless::Drawn) -> f32 {
    let (text, _) = words();
    ElementHandle::find_by_accessible_label(drawn.shown.component(), &text).next().unwrap().size().height
}

#[test]
fn the_words_take_the_height_their_width_gives_with_no_binding_loop() {
    let (wide, _) = drawn(1100);
    let (narrow, _) = drawn(700);
    let (tall, short) = (height(&narrow), height(&wide));
    // A binding loop leaves a property at its default, which is no height at all; a laid body is whole lines.
    assert!(short >= LINE && tall > short, "{tall} at the narrow width, {short} at the wide");
    for height in [tall, short] {
        assert!((height / LINE - (height / LINE).round()).abs() < 0.01, "{height} is not whole lines of {LINE}");
    }
}

#[test]
fn each_link_and_mention_is_one_button_with_its_label() {
    let (drawn, _) = drawn(700);
    let app = drawn.shown.component();
    for label in ["@Ada", LINK] {
        let buttons = ElementHandle::find_by_accessible_label(app, label)
            .filter(|element| element.accessible_role() == Some(AccessibleRole::Button))
            .count();
        assert_eq!(buttons, 1, "buttons labelled {label:?}");
    }
}

/// A whole coordinate in the window as a pixel's index.
#[expect(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "a coordinate inside the window: whole, positive and far below usize's bound"
)]
fn pixel(whole: f32) -> usize {
    whole as usize
}

#[test]
fn a_link_is_underlined_across_its_whole_width() {
    let (drawn, _) = drawn(1100);
    let pixels = drawn.draw();
    let link = ElementHandle::find_by_accessible_label(drawn.shown.component(), LINK)
        .find(|element| element.accessible_role() == Some(AccessibleRole::Button))
        .unwrap();
    let (at, size) = (link.absolute_position(), link.size());
    let (left, right) = (pixel(at.x.ceil()) + 1, pixel((at.x + size.width).floor()) - 1);
    let ground = pixels[pixel(at.y.floor()) * 1100 + left - 3];
    // Letters never ink a whole row from the first to the last; an underline does.
    let underlined = (pixel(at.y.floor())..pixel((at.y + size.height).ceil()))
        .any(|y| (left..right).all(|x| pixels[y * 1100 + x] != ground));
    assert!(underlined, "no row under {LINK} is inked from {left} to {right}");
}
