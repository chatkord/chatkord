//! The call's chat column: it names itself for a screen reader and hosts the call's channel's discussion, which is the
//! discussion's own component and binding.

use super::{Held, update};
use crate::{AppWindow, CallChat, CallChatView};
use screens::Window;
use slint::ComponentHandle;

/// Names the column after the call it sits beside.
pub(super) fn show(window: &Window, ui: &AppWindow, _held: &Held) {
    let global = ui.global::<CallChat<'_>>();
    let label = window
        .open()
        .and_then(|place| place.call())
        .map(|call| window.words().say(&words::Sentence::In(call.channel.name.clone())))
        .unwrap_or_default();
    update(&global.get_view(), CallChatView { label: label.as_str().into() }, |now| global.set_view(now));
}
