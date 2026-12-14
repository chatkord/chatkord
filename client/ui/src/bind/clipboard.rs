//! The clipboard: the text the model asks to be copied, and that the window wrote it.

use crate::{AppWindow, Copying, Send};
use screens::{Window, WindowMessage};
use slint::{ComponentHandle, SharedString};

/// Sets the text `window` asks to be copied: none while it asks for none.
pub(super) fn show(window: &Window, ui: &AppWindow) {
    let global = ui.global::<Copying<'_>>();
    let now = SharedString::from(window.copying().unwrap_or_default());
    super::update(&global.get_text(), now, |now| global.set_text(now));
}

/// The copy written, said to the model.
pub(super) fn wire(ui: &AppWindow, send: &Send) {
    let sent = send.clone();
    ui.global::<Copying<'_>>().on_copied(move || sent(WindowMessage::Copied(Ok(()))));
}
