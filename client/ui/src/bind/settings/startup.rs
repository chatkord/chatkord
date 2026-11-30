//! Settings › Startup and window: opening at sign-in, in the tray, and what closing the window does.

use super::phrase;
use crate::{Send, Settings, StartupDid, StartupView};
use choices::{AtSignIn, CloseTo, StartsIn, Startup};
use screens::WindowMessage;
use words::{Phrase, Words};

/// The page for `startup`.
pub(super) fn view(startup: Startup, words: &Words) -> StartupView {
    let opens = startup.at_sign_in == AtSignIn::Opens;
    StartupView {
        at_sign_in_label: phrase(words, Phrase::AtSignIn),
        at_sign_in: opens,
        starts_label: phrase(words, Phrase::StartMinimized),
        starts_in_tray: startup.starts_in == StartsIn::Tray,
        starts_offered: opens,
        close_label: phrase(words, Phrase::CloseToTray),
        close_note: phrase(words, Phrase::CloseToTrayHint),
        close_to_tray: startup.close_to == CloseTo::Tray,
        no_tray: phrase(words, Phrase::NoTray),
    }
}

/// The page's callbacks.
pub(super) fn wire(global: &Settings<'_>, send: &Send) {
    let sent = send.clone();
    global.on_startup_did(move |did| {
        sent(match did {
            StartupDid::AtSignIn => WindowMessage::ToggleAtSignIn,
            StartupDid::StartsIn => WindowMessage::ToggleStartsIn,
            StartupDid::CloseTo => WindowMessage::ToggleCloseTo,
        });
    });
}
