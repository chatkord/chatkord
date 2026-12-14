//! The toast: what `screens::Toast` says, the press that does its action or puts it away, and the pointer holding it.

use crate::{AppWindow, Send, Toast, ToastView, Tone};
use design::Status;
use screens::{Window, WindowMessage};
use slint::ComponentHandle;

/// What the toast shows for `window`: nothing while there is none.
fn view(window: &Window) -> ToastView {
    let Some(toast) = window.toast() else { return ToastView::default() };
    let words = window.words();
    ToastView {
        shown: true,
        tone: match toast.kind() {
            Status::Info if !toast.telling.dotted() => Tone::Plain,
            Status::Info => Tone::Info,
            Status::Success => Tone::Success,
            Status::Warning => Tone::Warning,
            Status::Danger => Tone::Danger,
        },
        said: words.say(toast.said()).as_str().into(),
        urgent: super::said::urgent(Some(toast.kind())),
        action: toast.action().map(|action| words.say(&action.said())).unwrap_or_default().as_str().into(),
    }
}

/// Sets the toast of `window`.
pub(super) fn show(window: &Window, ui: &AppWindow) {
    let global = ui.global::<Toast<'_>>();
    super::update(&global.get_view(), view(window), |now| global.set_view(now));
}

/// The toast's own callbacks.
pub(super) fn wire(ui: &AppWindow, send: &Send) {
    let global = ui.global::<Toast<'_>>();
    let sent = send.clone();
    global.on_pressed(move || sent(WindowMessage::ToastAct));
    let sent = send.clone();
    global.on_held(move |on| sent(WindowMessage::HoldToast(on)));
}
