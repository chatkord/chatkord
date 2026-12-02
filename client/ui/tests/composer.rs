//! The composer takes what is typed into it.
#![cfg(feature = "testing")]
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    reason = "a test crate: a failed step is the test failing"
)]

use i_slint_backend_testing::{AccessibleRole, ElementHandle};
use slint::platform::{PointerEventButton, WindowEvent};
use slint::{ComponentHandle, LogicalPosition, LogicalSize};
use std::cell::RefCell;
use std::rc::Rc;
use ui::{AppWindow, Chat, ContentShows, Frame, Place, PlaceShows, Showing};

const PLACEHOLDER: &str = "Message #general";

/// The window showing a channel the person may write in.
fn channel() -> AppWindow {
    i_slint_backend_testing::init_no_event_loop();
    ui::fonts::install();
    let app = AppWindow::new().unwrap();
    app.window().set_size(LogicalSize::new(1280.0, 800.0));
    let mut frame = app.global::<Frame<'_>>().get_view();
    frame.showing = Showing::App;
    frame.content = ContentShows::Place;
    app.global::<Frame<'_>>().set_view(frame);
    let mut place = app.global::<Place<'_>>().get_view();
    place.shows = PlaceShows::Discussion;
    app.global::<Place<'_>>().set_view(place);
    let mut content = app.global::<Chat<'_>>().get_content();
    content.composer.writable = true;
    content.composer.placeholder = PLACEHOLDER.into();
    app.global::<Chat<'_>>().set_content(content);
    app.show().unwrap();
    app
}

#[test]
fn the_composer_takes_a_click_and_what_is_typed() {
    let app = channel();
    let drafts = Rc::new(RefCell::new(Vec::<String>::new()));
    let seen = drafts.clone();
    app.global::<Chat<'_>>().on_draft(move |_, text| seen.borrow_mut().push(text.into()));
    let field = ElementHandle::find_by_accessible_label(&app, PLACEHOLDER)
        .find(|element| element.accessible_role() == Some(AccessibleRole::TextInput))
        .unwrap();
    assert!(field.size().width > 0.0, "the field has no width: {:?}", field.size());

    let (at, size) = (field.absolute_position(), field.size());
    let middle = LogicalPosition::new(at.x + size.width / 2.0, at.y + size.height / 2.0);
    let window = app.window();
    window.dispatch_event(WindowEvent::PointerMoved { position: middle });
    window.dispatch_event(WindowEvent::PointerPressed { position: middle, button: PointerEventButton::Left });
    window.dispatch_event(WindowEvent::PointerReleased { position: middle, button: PointerEventButton::Left });
    for key in ["h", "i"] {
        window.dispatch_event(WindowEvent::KeyPressed { text: key.into() });
        window.dispatch_event(WindowEvent::KeyReleased { text: key.into() });
    }

    assert_eq!(field.accessible_value().as_deref(), Some("hi"));
    assert_eq!(*drafts.borrow(), ["h", "hi"]);
}
