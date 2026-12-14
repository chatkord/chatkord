//! Bodies of words outside the timeline that can be selected, a topic and a bio: the body flow tells which of them the
//! pointer is in by the key it is laid out under, and the model's [`Passage`] it is. What is selected is painted where
//! the flow was pressed.

use super::{Held, update};
use crate::{AppWindow, BodyFlows, Send};
use screens::{Passage, PassageMessage, Window, WindowMessage};
use slint::{ComponentHandle, SharedString};
use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

/// What the passages shown hold.
pub(super) struct Kept {
    /// The passage each body flow's key is of, as last drawn.
    of: RefCell<HashMap<String, Passage>>,
    /// The key of the flow the pointer was last pressed in, which is where the selection is painted.
    pressed: RefCell<String>,
    /// The key of the flow whose code block's copy button was last pressed, which is where it says it copied.
    copied: RefCell<String>,
}

impl Kept {
    /// Nothing shown.
    pub(super) fn new() -> Kept {
        Kept {
            of: RefCell::new(HashMap::new()),
            pressed: RefCell::new(String::new()),
            copied: RefCell::new(String::new()),
        }
    }

    /// The body flow under `key` shows `passage`.
    pub(super) fn note(&self, key: &str, passage: Passage) {
        self.of.borrow_mut().insert(key.to_owned(), passage);
    }
}

/// Sets which flow paints the selection and which stretch of its text it is.
pub(super) fn show(window: &Window, ui: &AppWindow, held: &Held) {
    let global = ui.global::<BodyFlows<'_>>();
    let pressed = held.passages.pressed.borrow();
    let chosen = window
        .passage_held()
        .filter(|passage| held.passages.of.borrow().get(pressed.as_str()) == Some(passage))
        .and_then(|passage| window.passage_selection(passage));
    let (key, start, end) = match chosen {
        Some(range) => (
            SharedString::from(pressed.as_str()),
            i32::try_from(range.start).unwrap_or_default(),
            i32::try_from(range.end).unwrap_or_default(),
        ),
        None => (SharedString::default(), 0, 0),
    };
    update(&global.get_passage_key(), key, |now| global.set_passage_key(now));
    update(&global.get_passage_start(), start, |now| global.set_passage_start(now));
    update(&global.get_passage_end(), end, |now| global.set_passage_end(now));
    let copied = held.passages.copied.borrow();
    let code = held
        .passages
        .of
        .borrow()
        .get(copied.as_str())
        .and_then(|passage| window.passage_code_copied(passage, window.now()))
        .and_then(|nth| i32::try_from(nth).ok());
    let (key, nth) = match code {
        Some(nth) => (SharedString::from(copied.as_str()), nth),
        None => (SharedString::default(), 0),
    };
    update(&global.get_code_key(), key, |now| global.set_code_key(now));
    update(&global.get_code_nth(), nth, |now| global.set_code_nth(now));
}

/// The pointer's presses, drags and copies in a passage.
pub(super) fn wire(ui: &AppWindow, send: &Send, held: &Rc<Held>) {
    let global = ui.global::<BodyFlows<'_>>();
    let (sent, kept) = (send.clone(), held.clone());
    global.on_passage_pressed(move |key, x, y| {
        let passage = kept.passages.of.borrow().get(key.as_str()).cloned();
        let spot = crate::flow::spot(&key, x, y);
        if let (Some(passage), Some(spot)) = (passage, spot) {
            *kept.passages.pressed.borrow_mut() = key.to_string();
            sent(WindowMessage::Passage(PassageMessage::Pressed { passage, spot }));
        }
    });
    let sent = send.clone();
    global.on_passage_dragged(move |key, x, y| {
        if let Some(spot) = crate::flow::spot(&key, x, y) {
            sent(WindowMessage::Passage(PassageMessage::Dragged(spot)));
        }
    });
    let sent = send.clone();
    global.on_passage_released(move || sent(WindowMessage::Passage(PassageMessage::Released)));
    let (sent, kept) = (send.clone(), held.clone());
    global.on_passage_code_copy(move |key, nth| {
        let passage = kept.passages.of.borrow().get(key.as_str()).cloned();
        if let (Some(passage), Ok(block)) = (passage, usize::try_from(nth)) {
            *kept.passages.copied.borrow_mut() = key.to_string();
            sent(WindowMessage::Passage(PassageMessage::CopyCode { passage, block }));
        }
    });
    let sent = send.clone();
    global.on_passage_copy(move || sent(WindowMessage::Passage(PassageMessage::Copy)));
}
