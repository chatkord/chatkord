//! Server settings › Webhooks: the server's webhooks in a table, New webhook as the page's action, and the dialogs the
//! page is in.

use super::shared::{Action, Chrome, send_page};
use super::{phrase, said};
use crate::bind::Held;
use crate::bind::place::centre;
use crate::bind::place_held::{Colouring, palette, person_avatar};
use crate::{
    AppWindow, Loads, MenuChoice, NoteTone, NoteView, OfferView, Send, WebhookDialogShows, WebhookDialogView,
    WebhookRowView, WebhooksSheet, WebhooksSheetView,
};
use screens::chat;
use screens::webhooks::{Act, Confirming, FormField, Made, Making, Message as Said, Stage, Webhooks};
use screens::{Loaded, Mark, Offer, PageMessage, Place, Slate, Window, WindowMessage};
use slint::{ComponentHandle, ModelRc, SharedString, VecModel};
use std::cell::RefCell;
use std::rc::Rc;
use terms::{ChannelId, WebhookId};
use words::{Phrase, Sentence, Text, Words};

/// The page's lists and what pressing their rows asks for.
pub(super) struct Models {
    hooks: Rc<VecModel<WebhookRowView>>,
    ids: RefCell<Vec<WebhookId>>,
    heads: Rc<VecModel<SharedString>>,
    channels: Rc<VecModel<MenuChoice>>,
    channel_ids: RefCell<Vec<ChannelId>>,
    everyone: RefCell<Option<Said>>,
    offers: Rc<VecModel<OfferView>>,
    offered: RefCell<Vec<Offer>>,
}

impl Models {
    pub(super) fn new() -> Models {
        Models {
            hooks: Rc::new(VecModel::default()),
            ids: RefCell::new(Vec::new()),
            heads: Rc::new(VecModel::default()),
            channels: Rc::new(VecModel::default()),
            channel_ids: RefCell::new(Vec::new()),
            everyone: RefCell::new(None),
            offers: Rc::new(VecModel::default()),
            offered: RefCell::new(Vec::new()),
        }
    }
}

/// What the heading line adds on the server's webhooks page: the note of the page, and New webhook; a channel's
/// window carries its own heading in the page.
pub(super) fn chrome(window: &Window, place: &Place) -> Chrome {
    if place.channel_window().is_some_and(|open| open.webhooks().is_some()) {
        return Chrome::default();
    }
    let make = WindowMessage::At(place.id(), screens::PlaceMessage::Page(PageMessage::Webhooks(Said::Make)));
    let words = window.words();
    Chrome {
        action: Some(Action::of(phrase(words, Phrase::NewWebhook), make)),
        description: said(words.text(Text::WebhooksNote)),
        ..Chrome::default()
    }
}

fn under(making: &Making, field: FormField, words: &Words) -> NoteView {
    match making.said_under(field) {
        Some(sentence) => NoteView { tone: NoteTone::Refusal, said: said(words.say(&sentence)) },
        None => NoteView { tone: NoteTone::None, said: SharedString::default() },
    }
}

fn making_dialog(place: &Place, making: &Making, models: &Models, words: &Words) -> WebhookDialogView {
    let channels = place.webhook_channels().unwrap_or_default();
    crate::bind::rows(
        &models.channels,
        channels.iter().map(|channel| MenuChoice {
            label: said(format!("#{}", channel.name)),
            note: SharedString::default(),
            chosen: making.channel() == Some(channel.id),
            danger: false,
            ..MenuChoice::default()
        }),
    );
    *models.channel_ids.borrow_mut() = channels.iter().map(|channel| channel.id.clone()).collect();
    let shown = channels
        .iter()
        .find(|channel| making.channel() == Some(channel.id))
        .map_or_else(|| phrase(words, Phrase::WebhookChannelLabel), |channel| said(format!("#{}", channel.name)));
    let turn = place.webhook_everyone_turn(making);
    let enabled = turn.is_some();
    *models.everyone.borrow_mut() = turn;
    WebhookDialogView {
        shows: WebhookDialogShows::Making,
        title: phrase(words, Phrase::NewWebhook),
        cancel: phrase(words, Phrase::Cancel),
        line: phrase(words, Phrase::NewWebhookLine),
        name_label: phrase(words, Phrase::WebhookNameLabel),
        name: said(making.name()),
        name_placeholder: phrase(words, Phrase::WebhookExample),
        name_note: under(making, FormField::Name, words),
        name_invalid: making.name_refused(),
        channel_label: phrase(words, Phrase::WebhookChannelLabel),
        channel_shown: shown,
        channels: ModelRc::from(models.channels.clone()),
        channel_open: making.channel_menu_open(),
        channel_note: under(making, FormField::Channel, words),
        everyone_label: phrase(words, Phrase::MayMentionEveryone),
        everyone_note: phrase(words, Phrase::MayMentionEveryoneLine),
        everyone: making.mention_everyone(),
        everyone_enabled: enabled,
        create: phrase(words, Phrase::CreateWebhook),
        asking: making.asking(),
        ..WebhookDialogView::default()
    }
}

fn made_dialog(place: &Place, made: &Made, words: &Words) -> WebhookDialogView {
    let hook = made.webhook();
    let channel = place.channel_name(hook.channel()).unwrap_or_default().to_owned();
    WebhookDialogView {
        shows: WebhookDialogShows::Made,
        title: said(words.say(&Sentence::WebhookUrlFor(hook.name().to_owned()))),
        posts_in: said(words.say(&Sentence::WebhookPostsIn(channel))),
        url_label: phrase(words, Phrase::WebhookUrl),
        url: said(made.url().expose()),
        copy: phrase(words, if made.copied() { Phrase::CopiedMark } else { Phrase::Copy }),
        once: phrase(words, Phrase::WebhookUrlOnce),
        done: phrase(words, Phrase::Done),
        ..WebhookDialogView::default()
    }
}

fn confirm_dialog(confirming: &Confirming, words: &Words) -> WebhookDialogView {
    let name = confirming.webhook().name().to_owned();
    let (title, body, action, danger) = match confirming.act() {
        Act::Regenerate => {
            (Sentence::RegenerateWebhookTitle(name), Phrase::RegenerateWebhookBody, Phrase::RegenerateUrl, false)
        }
        Act::Delete => (Sentence::DeleteWebhookTitle(name), Phrase::DeleteWebhookBody, Phrase::DeleteWebhook, true),
    };
    WebhookDialogView {
        shows: WebhookDialogShows::Confirming,
        title: said(words.say(&title)),
        cancel: phrase(words, Phrase::Cancel),
        body: phrase(words, body),
        problem: confirming.refused().map(|failed| said(words.say(&words::failure::said(failed)))).unwrap_or_default(),
        confirm: phrase(words, action),
        danger,
        asking: confirming.asking(),
        ..WebhookDialogView::default()
    }
}

/// The page of `place`, open on `open`.
pub(super) fn view(
    window: &Window,
    place: &Place,
    open: &Webhooks,
    scope: Option<&ChannelId>,
    models: &Models,
    held: &Held,
) -> WebhooksSheetView {
    let words = window.words();
    let scoped = scope.is_some();
    let (heading, description, create) = if scoped {
        (
            phrase(words, Phrase::Webhooks),
            said(words.text(Text::ChannelWebhooksNote)),
            phrase(words, Phrase::CreateWebhook),
        )
    } else {
        Default::default()
    };
    let dialog = match open.stage() {
        Stage::Listed => WebhookDialogView::default(),
        Stage::Making(making) => making_dialog(place, making, models, words),
        Stage::Made(made) => made_dialog(place, made, words),
        Stage::Confirming(confirming) => confirm_dialog(confirming, words),
    };
    let dialog = WebhookDialogView { close: phrase(words, Phrase::Close), ..dialog };
    crate::bind::rows(
        &models.heads,
        [Phrase::WebhookNameHead, Phrase::WebhookChannelHead, Phrase::WebhookMadeByHead, Phrase::WebhookMadeHead]
            .into_iter()
            .filter(|head| !scoped || *head != Phrase::WebhookChannelHead)
            .map(|head| phrase(words, head)),
    );
    let listed = match open.list() {
        Loaded::Loading => {
            return WebhooksSheetView {
                loads: Loads::Loading,
                table: phrase(words, Phrase::Webhooks),
                heads: ModelRc::from(models.heads.clone()),
                loading: phrase(words, Phrase::LoadingList),
                scoped,
                heading,
                description,
                create,
                dialog,
                ..WebhooksSheetView::default()
            };
        }
        Loaded::Failed(_) => {
            let failed =
                Slate::failed_list(Phrase::WebhooksFailed, Sentence::NoAnswer(place.server().shown().to_string()));
            let (slate, offered) = centre(&failed, window, &models.offers);
            *models.offered.borrow_mut() = offered;
            return WebhooksSheetView {
                loads: Loads::Failed,
                slate,
                scoped,
                heading,
                description,
                create,
                dialog,
                ..WebhooksSheetView::default()
            };
        }
        Loaded::Ready(listed) => listed,
    };
    let today = window.today();
    let colours = palette(held);
    let rows: Vec<WebhookRowView> = listed
        .iter()
        .map(|hook| {
            let by = hook
                .made_by()
                .and_then(|user_id| place.name_of(user_id))
                .unwrap_or_else(|| words.phrase(Phrase::FormerMember).into_owned());
            let face = hook.made_by().map(|user_id| {
                let picked = place.directory().person(user_id).and_then(|person| person.colour);
                person_avatar(
                    &by,
                    Colouring::Called(screens::colour_of(user_id, picked)),
                    place.picture_of(user_id),
                    false,
                    &colours,
                    &mut held.pictures.borrow_mut(),
                )
            });
            WebhookRowView {
                name: said(hook.name()),
                regenerate_name: said(words.say(&Sentence::RegenerateWebhookName(hook.name().to_string()))),
                delete_name: said(words.say(&Sentence::DeleteWebhookName(hook.name().to_string()))),
                channel: place.channel_name(hook.channel()).map(|name| said(format!("#{name}"))).unwrap_or_default(),
                has_by: face.is_some(),
                by: face.unwrap_or_default(),
                by_name: said(&by),
                made: chat::local(hook.created_at(), window.zone())
                    .map(|at| said(words.say(&Sentence::MadeOn { day: at.date(), today })))
                    .unwrap_or_default(),
            }
        })
        .collect();
    crate::bind::rows(&models.hooks, rows);
    *models.ids.borrow_mut() = listed.iter().map(|hook| hook.id().clone()).collect();
    let (slate, offered) = if listed.is_empty() {
        let nothing = if scoped {
            Slate::without_listed(Mark::Webhooks, Phrase::NoWebhooks, Some(Sentence::Text(Text::ChannelNoWebhooks)))
                .offering(Offer::CreateWebhook)
        } else {
            Slate::without_listed(Mark::Webhooks, Phrase::NoWebhooks, None)
        };
        centre(&nothing, window, &models.offers)
    } else {
        Default::default()
    };
    *models.offered.borrow_mut() = offered;
    WebhooksSheetView {
        loads: Loads::Ready,
        slate,
        table: phrase(words, Phrase::Webhooks),
        heads: ModelRc::from(models.heads.clone()),
        hooks: ModelRc::from(models.hooks.clone()),
        scoped,
        heading,
        description,
        create,
        regenerate: phrase(words, Phrase::RegenerateUrl),
        delete: phrase(words, Phrase::Delete),
        dialog,
        ..WebhooksSheetView::default()
    }
}

fn hook_at(held: &Held, index: i32) -> Option<WebhookId> {
    usize::try_from(index).ok().and_then(|at| held.settings.webhooks.ids.borrow().get(at).cloned())
}

/// The page's callbacks.
pub(super) fn wire(ui: &AppWindow, send: &Send, held: &Rc<Held>) {
    let global = ui.global::<WebhooksSheet<'_>>();
    let say = |held: &Rc<Held>, send: &Send, message: Said| send_page(held, send, PageMessage::Webhooks(message));
    let (sent, kept) = (send.clone(), held.clone());
    global.on_regenerate(move |index| {
        if let Some(id) = hook_at(&kept, index) {
            say(&kept, &sent, Said::Regenerate(id));
        }
    });
    let (sent, kept) = (send.clone(), held.clone());
    global.on_delete(move |index| {
        if let Some(id) = hook_at(&kept, index) {
            say(&kept, &sent, Said::Delete(id));
        }
    });
    let (sent, kept) = (send.clone(), held.clone());
    global.on_create(move || say(&kept, &sent, Said::Make));
    let (sent, kept) = (send.clone(), held.clone());
    global.on_slate_offered(move |index| {
        let offer = usize::try_from(index).ok().and_then(|at| kept.settings.webhooks.offered.borrow().get(at).cloned());
        match offer {
            Some(Offer::TryAgainList) => say(&kept, &sent, Said::Retry),
            Some(Offer::CreateWebhook) => say(&kept, &sent, Said::Make),
            _ => {}
        }
    });
    let (sent, kept) = (send.clone(), held.clone());
    global.on_named(move |text| say(&kept, &sent, Said::Name(text.to_string())));
    let (sent, kept) = (send.clone(), held.clone());
    global.on_submit(move || say(&kept, &sent, Said::Submit));
    let (sent, kept) = (send.clone(), held.clone());
    global.on_channel_toggle(move || say(&kept, &sent, Said::ChannelMenu));
    let (sent, kept) = (send.clone(), held.clone());
    global.on_channel_closed(move || say(&kept, &sent, Said::CloseChannelMenu));
    let (sent, kept) = (send.clone(), held.clone());
    global.on_channel_chose(move |index| {
        let id =
            usize::try_from(index).ok().and_then(|at| kept.settings.webhooks.channel_ids.borrow().get(at).cloned());
        if let Some(id) = id {
            say(&kept, &sent, Said::Channel(id));
        }
    });
    let (sent, kept) = (send.clone(), held.clone());
    global.on_everyone_toggled(move || {
        let turn = kept.settings.webhooks.everyone.borrow().clone();
        if let Some(turn) = turn {
            say(&kept, &sent, turn);
        }
    });
    let (sent, kept) = (send.clone(), held.clone());
    global.on_copy_url(move || say(&kept, &sent, Said::CopyUrl));
    let (sent, kept) = (send.clone(), held.clone());
    global.on_confirm(move || say(&kept, &sent, Said::Confirm));
    let (sent, kept) = (send.clone(), held.clone());
    global.on_cancel(move || say(&kept, &sent, Said::Cancel));
}
