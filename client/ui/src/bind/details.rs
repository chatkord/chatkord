//! A phone's channel sheet: what the window's `details` says, and the presses it sends back.

use super::place_held::{phrase, said};
use crate::{AppWindow, Details, DetailsTab as SheetTab, DetailsView as Sheet, DiscussionSlot, PinsView, Send};
use screens::{DetailsMessage, DetailsTab, Window, WindowMessage};
use slint::ComponentHandle;
use words::{Phrase, Sentence};

/// Sets the channel sheet of `window`; `pins` are the channel's, which its Pins tab lists in place of the popover.
pub(super) fn show(window: &Window, ui: &AppWindow, pins: PinsView) {
    let words = window.words();
    let view = match window.details() {
        None => Sheet::default(),
        Some(shown) => Sheet {
            open: true,
            title: said(words.say(&Sentence::ChannelDetails(shown.name.clone()))),
            name: said(&shown.name),
            private: shown.private,
            kind: phrase(words, shown.kind),
            close: phrase(words, Phrase::Close),
            topic: shown.topic.as_deref().map(said).unwrap_or_default(),
            unfolded: shown.open.unfolded,
            expand: phrase(words, Phrase::ExpandChannelTopic),
            collapse: phrase(words, Phrase::CollapseChannelTopic),
            bell: shown.muted.is_some(),
            muted: shown.muted == Some(true),
            mute: phrase(words, if shown.muted == Some(true) { Phrase::UnmuteAction } else { Phrase::MuteAction }),
            search: shown.search,
            search_label: phrase(words, Phrase::SearchAction),
            more: phrase(words, Phrase::MoreActions),
            tab: match shown.open.tab {
                DetailsTab::Members => SheetTab::Members,
                DetailsTab::Pins => SheetTab::Pins,
            },
            members: phrase(words, Phrase::Members),
            pins_label: phrase(words, Phrase::Pins),
            sections: phrase(words, Phrase::ChannelDetailsSections),
            pins,
            slot: DiscussionSlot::Content,
        },
    };
    let global = ui.global::<Details<'_>>();
    super::update(&global.get_view(), view, |now| global.set_view(now));
}

/// The sheet's callbacks.
pub(super) fn wire(ui: &AppWindow, send: &Send) {
    let global = ui.global::<Details<'_>>();
    let act = |send: &Send| {
        let send = send.clone();
        move |message| send(WindowMessage::DetailsAct(message))
    };
    let sent = act(send);
    global.on_tab(move |tab| {
        sent(DetailsMessage::Tab(match tab {
            SheetTab::Members => DetailsTab::Members,
            SheetTab::Pins => DetailsTab::Pins,
        }));
    });
    let sent = act(send);
    global.on_fold(move || sent(DetailsMessage::Fold));
    let sent = act(send);
    global.on_bell(move || sent(DetailsMessage::Bell));
    let sent = act(send);
    global.on_search(move || sent(DetailsMessage::Search));
    let sent = act(send);
    global.on_more(move || sent(DetailsMessage::More));
    let sent = send.clone();
    global.on_close(move || sent(WindowMessage::CloseMenu));
    let sent = act(send);
    global.on_topic(move || sent(DetailsMessage::Topic));
}
