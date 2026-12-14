//! A channel's messages show as soon as it opens.
#![cfg(feature = "testing")]
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    reason = "a test crate: a failed step is the test failing"
)]

mod headless;

use design::Scheme;
use i_slint_backend_testing::ElementHandle;
use screens::harness::{Clock, chatting};
use slint::PhysicalSize;
use std::time::Instant;

/// The window the channel is drawn in.
const WINDOW: PhysicalSize = PhysicalSize::new(960, 600);

#[test]
fn an_opened_channel_shows_its_messages() {
    let clock = Clock(Instant::now());
    let (window, _) = chatting(&clock);
    let mut drawn = headless::Drawn::new(window, Scheme::Dark, WINDOW);
    drawn.settle(|| clock.at());

    let app = drawn.shown.component();
    let list = ElementHandle::find_by_element_type_name(app, "MessageList").next().unwrap();
    let (top, bottom) = (list.absolute_position().y, list.absolute_position().y + list.size().height);
    let hello = ElementHandle::find_by_accessible_label(app, "hello").next();
    let at = hello.as_ref().map(|hello| (hello.absolute_position().y, hello.size().height));
    if let Some(out) = std::env::var_os("STATES_OUT") {
        headless::write(&std::path::Path::new(&out).join("timeline.png"), &drawn.draw(), WINDOW);
    }
    assert!(
        at.is_some_and(|(y, height)| top <= y && y + height <= bottom),
        "the message is at {at:?}, the list is {top}..{bottom}"
    );
}

/// The tools of the message under the pointer: the buttons drawn over the list.
fn tools(drawn: &headless::Drawn) -> Vec<ElementHandle> {
    let app = drawn.shown.component();
    let list = ElementHandle::find_by_element_type_name(app, "MessageList").next().unwrap();
    let (at, size) = (list.absolute_position(), list.size());
    ElementHandle::find_by_element_type_name(app, "IconButton")
        .filter(|button| {
            let inside = button.absolute_position();
            (at.x..at.x + size.width).contains(&inside.x) && (at.y..at.y + size.height).contains(&inside.y)
        })
        .collect()
}

/// The pointer moved to the middle of `element`, and the window drawn after it.
fn hover(drawn: &mut headless::Drawn, element: &ElementHandle, clock: &Clock) {
    let (at, size) = (element.absolute_position(), element.size());
    let position = slint::LogicalPosition::new(at.x + size.width / 2.0, at.y + size.height / 2.0);
    drawn.shown.window().dispatch_event(slint::platform::WindowEvent::PointerMoved { position });
    drawn.settle(|| clock.at());
}

#[test]
fn a_message_keeps_its_tools_while_the_pointer_is_over_its_text_or_them() {
    let clock = Clock(Instant::now());
    let (window, _) = chatting(&clock);
    let mut drawn = headless::Drawn::new(window, Scheme::Dark, WINDOW);
    drawn.settle(|| clock.at());
    assert!(tools(&drawn).is_empty(), "tools before the pointer came");

    let hello = ElementHandle::find_by_accessible_label(drawn.shown.component(), "hello").next().unwrap();
    hover(&mut drawn, &hello, &clock);
    let over_text = tools(&drawn);
    assert!(!over_text.is_empty(), "no tools with the pointer over the message's text");

    let last = over_text.last().unwrap().clone();
    hover(&mut drawn, &last, &clock);
    assert!(!tools(&drawn).is_empty(), "the tools went when the pointer reached them");
}
