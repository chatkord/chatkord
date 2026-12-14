//! What ends a header of the open server's view besides its own buttons: the members column's toggle and, while this
//! account's own call is shown, the call's controls.

use super::Held;
use super::place_held::phrase;
use crate::{AppWindow, ControlsView, HeaderControls, Send};
use screens::{CallMessage, Over, Place, PlaceId, PlaceMessage, Window, WindowMessage};
use slint::ComponentHandle;
use std::rc::Rc;
use words::Phrase;

/// What the controls hold that Slint may not.
pub(super) struct Kept {
    /// The server the controls are of.
    place: Option<PlaceId>,
}

impl Kept {
    /// No server.
    pub(super) fn new() -> Kept {
        Kept { place: None }
    }
}

/// The controls at a header's end.
fn controls(window: &Window, place: &Place, members_open: bool) -> ControlsView {
    let words = window.words();
    let call = place.own_call();
    let chat = place.call_chat().is_some();
    ControlsView {
        members: phrase(words, if members_open { Phrase::HideMembers } else { Phrase::ShowMembers }),
        members_open,
        call: call.is_some(),
        voice: phrase(words, Phrase::VoiceOptions),
        voice_open: call.is_some_and(|call| call.open() == Some(Over::View)),
        audio: phrase(words, Phrase::AudioControls),
        audio_open: call.is_some_and(|call| call.open() == Some(Over::Audio)),
        chat: phrase(words, if chat { Phrase::HideCallChat } else { Phrase::ShowCallChat }),
        chat_open: chat,
        chat_dot: place.call_chat_dot(),
    }
}

/// Whether the members column shows beside `place`'s content now, or would where the search's results stand in its
/// place: the toggle says the members' own state.
fn members_shown(window: &Window, place: &Place, room: screens::frame::Room) -> bool {
    let frame = window.members_frame(room);
    let thread = place.thread().filter(|_| place.panel() == screens::Panel::Discussion).map(|_| frame.thread_column());
    frame.members.is_some() && frame.members_shown(thread)
}

/// Sets the controls of `window`.
pub(super) fn show(window: &Window, ui: &AppWindow, held: &Held) {
    let mut kept = held.placed.controls.borrow_mut();
    let view = match window.open() {
        None => {
            kept.place = None;
            ControlsView::default()
        }
        Some(place) => {
            let room = super::room(ui.window(), held.zoom.get());
            kept.place = Some(place.id());
            controls(window, place, members_shown(window, place, room))
        }
    };
    let global = ui.global::<HeaderControls<'_>>();
    super::update(&global.get_view(), view, |now| global.set_view(now));
}

/// The controls' own callbacks.
pub(super) fn wire(ui: &AppWindow, send: &Send, held: &Rc<Held>) {
    let global = ui.global::<HeaderControls<'_>>();
    let sent = send.clone();
    global.on_members(move || sent(WindowMessage::ToggleMembers));
    let (sent, kept) = (send.clone(), held.clone());
    global.on_voice(move || {
        if let Some(id) = kept.placed.controls.borrow().place {
            sent(WindowMessage::At(id, PlaceMessage::Call(CallMessage::ViewMenu)));
        }
    });
    let (sent, kept) = (send.clone(), held.clone());
    global.on_audio(move || {
        if let Some(id) = kept.placed.controls.borrow().place {
            sent(WindowMessage::At(id, PlaceMessage::Call(CallMessage::AudioControls)));
        }
    });
    let sent = send.clone();
    global.on_chat(move || sent(WindowMessage::ToggleCallChat));
}
