//! A server's Notification settings dialog: its Mute row, how much it notifies, and what it suppresses.

use crate::bind::said::{phrase, said};
use crate::{AppWindow, MenuChoice, NotifyDid, NotifyForm, NotifyFormView, OptionView, Send};
use proto::notify::Level;
use screens::{MuteFor, NotifyMessage, Place, PlaceId, PlaceMessage, Window, WindowMessage, level_phrase};
use slint::{ComponentHandle, ModelRc, SharedString, VecModel};
use std::cell::Cell;
use std::rc::Rc;
use words::{Phrase, Sentence};

/// What the dialog keeps between shows: its lists' models and the server it is about.
pub(super) struct Models {
    durations: Rc<VecModel<MenuChoice>>,
    levels: Rc<VecModel<OptionView>>,
    place: Cell<Option<PlaceId>>,
}

impl Models {
    pub(super) fn new() -> Models {
        Models { durations: Rc::new(VecModel::default()), levels: Rc::new(VecModel::default()), place: Cell::new(None) }
    }
}

/// The server whose dialog is open, and its title.
pub(super) fn open(window: &Window) -> Option<(&Place, SharedString)> {
    let place = window.open().filter(|place| place.notify_dialog().is_some())?;
    let title = window.words().say(&Sentence::NotificationsFrom(place.server().shown().to_string()));
    Some((place, said(title)))
}

/// The dialog of `place`.
pub(super) fn view(window: &Window, place: &Place, models: &Models) -> NotifyFormView {
    let words = window.words();
    let name = place.server().shown().to_string();
    models.place.set(Some(place.id()));
    let dialog = place.notify_dialog().unwrap_or_default();
    let settings = place.notifying().map(|notifying| notifying.server).unwrap_or_default();
    let muted = window.wall().is_some_and(|now| place.server_muted(now));
    crate::bind::rows(
        &models.durations,
        MuteFor::ALL
            .into_iter()
            .map(|span| MenuChoice { label: phrase(words, span.phrase()), ..MenuChoice::default() }),
    );
    crate::bind::rows(
        &models.levels,
        Level::ALL.into_iter().map(|level| OptionView {
            label: phrase(words, level_phrase(level)),
            note: if level == Level::Mentions {
                phrase(words, Phrase::NotifyMentionsNote)
            } else {
                SharedString::default()
            },
            ticked: level == settings.level,
            away: false,
        }),
    );
    NotifyFormView {
        mute_title: said(words.say(&if muted {
            Sentence::UnmuteServer(name.clone())
        } else {
            Sentence::MuteServer(name)
        })),
        mute_note: phrase(words, Phrase::MuteServerNote),
        mute_button: phrase(words, if muted { Phrase::UnmuteAction } else { Phrase::MuteAction }),
        muted,
        durations: ModelRc::from(models.durations.clone()),
        durations_open: dialog.mute_menu,
        about: phrase(words, Phrase::NotifyMeAbout),
        levels: ModelRc::from(models.levels.clone()),
        everyone_label: phrase(words, Phrase::SuppressEveryone),
        everyone: settings.suppress_everyone,
        roles_label: phrase(words, Phrase::SuppressRoles),
        roles: settings.suppress_roles,
        done: phrase(words, Phrase::Done),
    }
}

/// The dialog's callbacks.
pub(super) fn wire(ui: &AppWindow, send: &Send, held: &Rc<crate::bind::Held>) {
    let global = ui.global::<NotifyForm<'_>>();
    let tell = |held: &Rc<crate::bind::Held>, send: &Send, message: NotifyMessage| {
        if let Some(id) = held.dialogs.borrow().notify.place.get() {
            send(WindowMessage::At(id, PlaceMessage::Notify(message)));
        }
    };
    let (sent, kept) = (send.clone(), held.clone());
    global.on_did(move |did| {
        tell(
            &kept,
            &sent,
            match did {
                NotifyDid::Done => NotifyMessage::CloseDialog,
                NotifyDid::Unmute | NotifyDid::MuteMenu => NotifyMessage::MuteRow,
                NotifyDid::CloseMuteMenu => NotifyMessage::CloseMuteMenu,
                NotifyDid::SuppressEveryone => NotifyMessage::SuppressEveryone,
                NotifyDid::SuppressRoles => NotifyMessage::SuppressRoles,
            },
        );
    });
    let (sent, kept) = (send.clone(), held.clone());
    global.on_duration_chose(move |index| {
        let span = usize::try_from(index).ok().and_then(|at| MuteFor::ALL.get(at).copied());
        if let Some(span) = span {
            tell(&kept, &sent, NotifyMessage::MuteServer(span));
        }
    });
    let (sent, kept) = (send.clone(), held.clone());
    global.on_level_picked(move |index| {
        let level = usize::try_from(index).ok().and_then(|at| Level::ALL.get(at).copied());
        if let Some(level) = level {
            tell(&kept, &sent, NotifyMessage::ServerLevel(level));
        }
    });
}
