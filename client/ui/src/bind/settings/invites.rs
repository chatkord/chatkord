//! Server settings › Invites and a channel's Invites tab: the invites that still work, each with Revoke.

use super::shared::{send_page, slate};
use super::{phrase, said};
use crate::bind::Held;
use crate::bind::place_held::{Colouring, palette, person_avatar, rgb};
use crate::{AppWindow, InviteRowView, InvitesSheet, InvitesSheetView, Loads, OfferView, Send};
use screens::{InviteDates, ListedInvite, Loaded, Lobby, Mark, PageMessage, Place, Slate, Window, WindowMessage};
use slint::{ComponentHandle, ModelRc, SharedString, VecModel};
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use terms::{ChannelId, InviteId};
use words::{Phrase, Sentence, Text};

/// The page's list and what Revoke on each row asks for.
pub(super) struct Models {
    invites: Rc<VecModel<InviteRowView>>,
    offers: Rc<VecModel<OfferView>>,
    ids: RefCell<Vec<InviteId>>,
    dates: Cell<InviteDates>,
    /// The channel a channel's tab is of, which its Create invite is for.
    scope: RefCell<Option<ChannelId>>,
}

impl Models {
    pub(super) fn new() -> Models {
        Models {
            invites: Rc::new(VecModel::default()),
            offers: Rc::new(VecModel::default()),
            ids: RefCell::new(Vec::new()),
            dates: Cell::new(InviteDates::default()),
            scope: RefCell::new(None),
        }
    }
}

/// An invite's channel: its name, whether it is a voice channel, and its category's name or that it has none; none
/// where it is not listed.
fn placed(place: &Place, channel: &ChannelId, words: &words::Words) -> Option<(String, bool, SharedString)> {
    let Some(Lobby::Ready(list)) = place.lobby() else { return None };
    let (name, voice) = match list.find(channel)? {
        screens::ListEntry::Text(text) => (text.name.clone(), false),
        screens::ListEntry::Voice(voice) => (voice.name.clone(), true),
        screens::ListEntry::Category(_) => return None,
    };
    let category = list
        .placed
        .get(channel)
        .and_then(|placed| list.categories.iter().find(|category| Some(&category.id) == placed.category.as_ref()))
        .map_or_else(|| phrase(words, Phrase::NoCategory), |category| said(&category.name));
    Some((name, voice, category))
}

fn row(
    window: &Window,
    place: &Place,
    held: &Held,
    invite: &ListedInvite,
    dates: InviteDates,
    wall: i64,
) -> InviteRowView {
    let words = window.words();
    let name = invite
        .inviter
        .as_ref()
        .and_then(|user| place.name_of(user))
        .unwrap_or_else(|| words.phrase(Phrase::FormerMember).into_owned());
    let face = invite.inviter.as_ref().map(|user| {
        let picked = place.directory().person(user).and_then(|person| person.colour);
        person_avatar(
            &name,
            Colouring::Called(screens::colour_of(user, picked)),
            place.picture_of(user),
            false,
            &palette(held),
            &mut held.pictures.borrow_mut(),
        )
    });
    let roles = place.role_list();
    let granted = invite.role.as_ref().map(|id| {
        let colour = roles.role(id).and_then(|role| role.colour);
        (roles.granted_name(Some(id), words), colour)
    });
    let landing = invite.channel.as_ref().and_then(|id| placed(place, id, words));
    let (channel, voice, kind) = landing.unwrap_or_default();
    InviteRowView {
        has_inviter: face.is_some(),
        inviter: face.unwrap_or_default(),
        inviter_name: said(&name),
        note: said(invite.note.as_deref().unwrap_or_default()),
        role: said(granted.as_ref().map(|(name, _)| name.as_str()).unwrap_or_default()),
        role_coloured: granted.as_ref().is_some_and(|(_, colour)| colour.is_some()),
        role_colour: granted
            .and_then(|(_, colour)| colour)
            .map(|colour| rgb(screens::colour::rgb(colour)))
            .unwrap_or_default(),
        channel: said(channel),
        channel_voice: voice,
        kind,
        uses: said(words.say(&invite.used())),
        date: said(words.say(&invite.date(dates, wall))),
        revoke_name: phrase(words, Phrase::RevokeInvite),
    }
}

/// The tab of `place`: the server's invites, or those of `scope`'s channel.
pub(super) fn view(
    window: &Window,
    place: &Place,
    scope: Option<&ChannelId>,
    models: &Models,
    held: &Held,
) -> InvitesSheetView {
    let words = window.words();
    let scoped = scope.is_some();
    let (read, dates): (Loaded<Vec<&ListedInvite>>, InviteDates) = match (place.channel_window(), place.settings()) {
        (Some(open), _) if scoped => (open.invites(), *open.invite_dates()),
        (_, Some(open)) => (
            match open.invites() {
                Loaded::Loading => Loaded::Loading,
                Loaded::Failed(why) => Loaded::Failed(why.clone()),
                Loaded::Ready(listed) => Loaded::Ready(listed.iter().collect()),
            },
            *open.invite_dates(),
        ),
        _ => (Loaded::Loading, InviteDates::default()),
    };
    models.dates.set(dates);
    *models.scope.borrow_mut() = scope.cloned();
    let created = dates == InviteDates::Created;
    let mut view = InvitesSheetView {
        loads: Loads::Loading,
        table: phrase(words, Phrase::Invites),
        description: if scoped {
            phrase(words, Phrase::ChannelInvitesNote)
        } else {
            said(words.text(Text::InvitesNote))
        },
        create: if scoped { phrase(words, Phrase::CreateInvite) } else { SharedString::default() },
        dates_label: phrase(words, Phrase::ShowCreatedDate),
        created,
        inviter_head: phrase(words, Phrase::Inviter),
        channel_head: phrase(words, Phrase::WebhookChannelHead),
        uses_head: phrase(words, Phrase::UsesColumn),
        date_head: phrase(words, if created { Phrase::CreatedColumn } else { Phrase::ExpiresColumn }),
        scoped,
        invites: ModelRc::from(models.invites.clone()),
        loading: phrase(words, Phrase::LoadingList),
        ..InvitesSheetView::default()
    };
    match read {
        Loaded::Loading => {}
        Loaded::Failed(_) => {
            view.loads = Loads::Failed;
            let failed =
                Slate::failed_list(Phrase::InvitesFailed, Sentence::NoAnswer(place.server().shown().to_string()));
            view.slate = slate(&failed, window, &models.offers);
        }
        Loaded::Ready(listed) => {
            view.loads = Loads::Ready;
            let wall = window.wall().unwrap_or_default();
            crate::bind::rows(
                &models.invites,
                listed.iter().map(|invite| row(window, place, held, invite, dates, wall)),
            );
            *models.ids.borrow_mut() = listed.iter().map(|invite| invite.id.clone()).collect();
            if listed.is_empty() {
                let body = Some(Sentence::Text(if scoped { Text::ChannelNoInvites } else { Text::ServerNoInvites }));
                view.slate =
                    slate(&Slate::without_listed(Mark::Invites, Phrase::NoInviteLinks, body), window, &models.offers);
            }
        }
    }
    view
}

/// The page's callbacks.
pub(super) fn wire(ui: &AppWindow, send: &Send, held: &Rc<Held>) {
    let global = ui.global::<InvitesSheet<'_>>();
    let (sent, kept) = (send.clone(), held.clone());
    global.on_slate_offered(move |_| send_page(&kept, &sent, PageMessage::AskAgain));
    let (sent, kept) = (send.clone(), held.clone());
    global.on_revoke(move |index| {
        let id = usize::try_from(index).ok().and_then(|at| kept.settings.invites.ids.borrow().get(at).cloned());
        if let (Some(place), Some(id)) = (kept.settings.place.get(), id) {
            sent(WindowMessage::DeleteInvite(place, id));
        }
    });
    let (sent, kept) = (send.clone(), held.clone());
    global.on_create_invite(move || {
        let scope = kept.settings.invites.scope.borrow().clone();
        if let (Some(place), Some(channel)) = (kept.settings.place.get(), scope) {
            sent(WindowMessage::InviteTo(place, channel));
        }
    });
    let (sent, kept) = (send.clone(), held.clone());
    global.on_dates_toggled(move || {
        let dates = kept.settings.invites.dates.get().toggled();
        send_page(&kept, &sent, PageMessage::InviteDates(dates));
    });
}
