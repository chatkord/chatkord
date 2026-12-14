//! A channel's topic opened whole: its markdown laid out by the body flow as a bio is, a link in it pressed as a
//! message's is.

use crate::bind::person_card;
use crate::{AppWindow, Dialogs, Send, TopicFormView};
use screens::{Clicked, Passage, PlaceId, Window, WindowMessage};
use slint::{ComponentHandle, SharedString};
use std::cell::RefCell;
use std::rc::Rc;

/// What the open topic holds that its callbacks need.
pub(super) struct Kept {
    /// The server it is open at, and the key its body is laid out under.
    open: RefCell<Option<(PlaceId, String)>>,
}

impl Kept {
    /// Nothing open.
    pub(super) fn new() -> Kept {
        Kept { open: RefCell::new(None) }
    }
}

/// The title of the dialog while a topic is open: the channel's name behind a `#`.
pub(super) fn open(window: &Window) -> Option<SharedString> {
    window.topic_dialog().map(|shown| SharedString::from(shown.title))
}

/// The dialog's body, with what its callbacks need kept in `kept`.
pub(super) fn view(window: &Window, held: &crate::bind::Held, kept: &Kept) -> TopicFormView {
    let shown = window.topic_dialog();
    let place = shown.as_ref().and_then(|shown| window.places().iter().find(|place| place.id() == shown.place));
    let (Some(shown), Some(place)) = (shown, place) else {
        *kept.open.borrow_mut() = None;
        return TopicFormView::default();
    };
    let key = format!("topic:{}", shown.channel.as_str());
    let (laid, revision, said) = person_card::bio(
        window,
        place,
        held,
        key.clone(),
        shown.topic,
        Some(Passage::Topic(shown.place, shown.channel.clone())),
    );
    *kept.open.borrow_mut() = Some((shown.place, key));
    TopicFormView { key: laid, revision, said }
}

/// The dialog's callbacks.
pub(super) fn wire(ui: &AppWindow, send: &Send, held: &Rc<crate::bind::Held>) {
    let global = ui.global::<Dialogs<'_>>();
    let (sent, kept) = (send.clone(), held.clone());
    global.on_topic_linked(move |at| {
        let open = kept.dialogs.borrow().topic.open.borrow().clone();
        let Some((place, key)) = open else { return };
        let pressed = usize::try_from(at).ok().and_then(|at| crate::flow::press(&key, at));
        let Some(clicked) = pressed.and_then(Clicked::of) else { return };
        sent(WindowMessage::Clicked(place, clicked));
    });
}
