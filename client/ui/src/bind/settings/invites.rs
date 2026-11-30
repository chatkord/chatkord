//! Server settings › Invites: the invites that still work, each with Delete, and New invite as the page's action.

use super::shared::{Action, Chrome};
use super::{phrase, said};
use crate::bind::Held;
use crate::{AppWindow, InviteRowView, InvitesSheet, InvitesSheetView, Loads, Send};
use screens::{Loaded, Pick, Place, Window, WindowMessage};
use slint::{ComponentHandle, ModelRc, SharedString, VecModel};
use std::cell::RefCell;
use std::rc::Rc;
use terms::InviteId;
use words::{Phrase, Sentence};

/// The page's lists and what Delete on each row asks for.
pub(super) struct Models {
    invites: Rc<VecModel<InviteRowView>>,
    ids: RefCell<Vec<InviteId>>,
    heads: Rc<VecModel<SharedString>>,
}

impl Models {
    pub(super) fn new() -> Models {
        Models {
            invites: Rc::new(VecModel::default()),
            ids: RefCell::new(Vec::new()),
            heads: Rc::new(VecModel::default()),
        }
    }
}

/// What the heading line adds on the invites page: New invite.
pub(super) fn chrome(window: &Window, place: &Place) -> Chrome {
    let new = Action::of(phrase(window.words(), Phrase::NewInvite), WindowMessage::Pick(place.id(), Pick::Invite));
    Chrome { action: Some(new), ..Chrome::default() }
}

/// The page of `place`, open on `settings`.
pub(super) fn view(
    window: &Window,
    place: &Place,
    settings: &screens::ServerSettings,
    models: &Models,
) -> InvitesSheetView {
    let words = window.words();
    crate::bind::rows(
        &models.heads,
        [Phrase::NoteLabel, Phrase::RoleLabel, Phrase::UsedHead, Phrase::EndsHead].map(|head| phrase(words, head)),
    );
    let listed = match settings.invites() {
        Loaded::Loading => {
            return InvitesSheetView {
                loads: Loads::Loading,
                table: phrase(words, Phrase::Invites),
                heads: ModelRc::from(models.heads.clone()),
                loading: phrase(words, Phrase::LoadingList),
                ..InvitesSheetView::default()
            };
        }
        Loaded::Failed(_) => {
            return InvitesSheetView {
                loads: Loads::Failed,
                failed: said(words.say(&Sentence::NoAnswer(place.server().shown().to_string()))),
                ..InvitesSheetView::default()
            };
        }
        Loaded::Ready(listed) => listed,
    };
    crate::bind::rows(
        &models.invites,
        listed.iter().map(|invite| InviteRowView {
            note: invite.note.as_deref().map_or_else(|| phrase(words, Phrase::NoNote), said),
            role: said(place.role_list().granted_name(invite.role.as_ref(), words)),
            used: said(words.say(&Sentence::Used { used: invite.used, of: invite.of })),
            ends: said(words.say(&Sentence::Ends(invite.ends))),
        }),
    );
    *models.ids.borrow_mut() = listed.iter().map(|invite| invite.id.clone()).collect();
    InvitesSheetView {
        loads: Loads::Ready,
        table: phrase(words, Phrase::Invites),
        heads: ModelRc::from(models.heads.clone()),
        invites: ModelRc::from(models.invites.clone()),
        none: phrase(words, Phrase::NoInvites),
        delete: phrase(words, Phrase::Delete),
        ..InvitesSheetView::default()
    }
}

/// The page's callbacks.
pub(super) fn wire(ui: &AppWindow, send: &Send, held: &Rc<Held>) {
    let global = ui.global::<InvitesSheet<'_>>();
    let (sent, kept) = (send.clone(), held.clone());
    global.on_delete(move |index| {
        let id = usize::try_from(index).ok().and_then(|at| kept.settings.invites.ids.borrow().get(at).cloned());
        if let (Some(place), Some(id)) = (kept.settings.place.get(), id) {
            sent(WindowMessage::DeleteInvite(place, id));
        }
    });
}
