//! Settings › Notifications: popups, the do-not-disturb status and the window's own sounds.

use super::{phrase, said};
use crate::{NotificationsDid, NotificationsView, Send, Settings};
use choices::{EventSounds, MessageSounds, Popups};
use screens::{StatusMessage, Window, WindowMessage};
use words::Phrase;

/// The page for `window`.
pub(super) fn view(window: &Window) -> NotificationsView {
    let words = window.words();
    NotificationsView {
        popups_label: phrase(words, Phrase::ShowPopups),
        popups_note: phrase(words, Phrase::ShowPopupsNote),
        popups: window.popups() == Popups::On,
        quiet_label: phrase(words, Phrase::DoNotDisturb),
        quiet_note: said(words.say(&window.do_not_disturb_note())),
        choose_status: phrase(words, Phrase::ChooseStatus),
        event_label: phrase(words, Phrase::EventSounds),
        event_sounds: window.event_sounds() == EventSounds::On,
        message_label: phrase(words, Phrase::MessageSounds),
        message_note: phrase(words, Phrase::MessageSoundsNote),
        message_sounds: window.message_sounds() == MessageSounds::On,
    }
}

/// The page's callbacks.
pub(super) fn wire(global: &Settings<'_>, send: &Send) {
    let sent = send.clone();
    global.on_notifications_did(move |did| {
        sent(match did {
            NotificationsDid::Popups => WindowMessage::TogglePopups,
            NotificationsDid::ChooseStatus => WindowMessage::Status(StatusMessage::Choose),
            NotificationsDid::EventSounds => WindowMessage::ToggleEventSounds,
            NotificationsDid::MessageSounds => WindowMessage::ToggleMessageSounds,
        });
    });
}
