//! The mobile bottom bar, and the person's own page that shows above it while its You tab is chosen.

use super::Held;
use super::person_card;
use super::place_held::{Colouring, face, palette, person_avatar, phrase};
use crate::{AppWindow, BottomBar, BottomBarView, Send, TabKind, TabView, You};
use screens::{Clicked, PersonCardPick, PlaceId, Tab, Window, WindowMessage};
use slint::{ComponentHandle, ModelRc, VecModel};
use std::rc::Rc;
use words::Phrase;

/// What the bar and the page hold that Slint may not.
pub(super) struct Kept {
    /// The tabs shown.
    tabs: Rc<VecModel<TabView>>,
    /// The lists the own card keeps.
    card: person_card::Models,
    /// The server the own page's card is at, where a link in its bio opens.
    account: Option<PlaceId>,
}

impl Kept {
    /// Nothing shown.
    pub(super) fn new() -> Kept {
        Kept { tabs: Rc::new(VecModel::default()), card: person_card::Models::new(), account: None }
    }
}

/// The tab `tab` as Slint names it.
fn kind(tab: Tab) -> TabKind {
    match tab {
        Tab::Home => TabKind::Home,
        Tab::Voice => TabKind::Voice,
        Tab::You => TabKind::You,
    }
}

/// Sets the bar and the page of `window`.
pub(super) fn show(window: &Window, ui: &AppWindow, held: &Held) {
    let bar = ui.global::<BottomBar<'_>>();
    let you = ui.global::<You<'_>>();
    let mut kept = held.bottom.borrow_mut();
    let Some(tabs) = window.tabs() else {
        super::rows(&kept.tabs, []);
        super::update(&bar.get_view(), BottomBarView::default(), |now| bar.set_view(now));
        return;
    };
    let words = window.words();
    let picture = window.account().and_then(|place| {
        let me = place.me()?;
        let colouring = place.own_colour().map_or(Colouring::Plain, Colouring::Called);
        let avatar = person_avatar(
            place.shown().unwrap_or_default(),
            colouring,
            place.picture_of(me),
            false,
            &palette(held),
            &mut held.pictures.borrow_mut(),
        );
        Some(face(avatar, window.account_line(place.id())))
    });
    super::rows(
        &kept.tabs,
        tabs.shown.iter().map(|&tab| TabView {
            kind: kind(tab),
            label: phrase(words, tab.phrase()),
            chosen: tab == tabs.chosen,
        }),
    );
    let view = BottomBarView {
        label: phrase(words, Phrase::PrimaryNavigation),
        tabs: ModelRc::from(kept.tabs.clone()),
        you: picture.unwrap_or_default(),
    };
    super::update(&bar.get_view(), view, |now| bar.set_view(now));
    kept.account = window.account().map(screens::Place::id);
    let own = window.you().zip(window.account());
    match own {
        Some((card, place)) => {
            let shown = person_card::view(window, place, held, &card, "you", &kept.card);
            super::update(&you.get_card(), shown, |now| you.set_card(now));
            super::update(&you.get_settings_label(), phrase(words, Phrase::OpenSettings), |now| {
                you.set_settings_label(now);
            });
            super::update(&you.get_status_label(), phrase(words, Phrase::OpenAvatar), |now| {
                you.set_status_label(now);
            });
        }
        None => super::update(&you.get_card(), Default::default(), |now| you.set_card(now)),
    }
}

/// The bar's and the page's own callbacks.
pub(super) fn wire(ui: &AppWindow, send: &Send, held: &Rc<Held>) {
    let bar = ui.global::<BottomBar<'_>>();
    let sent = send.clone();
    bar.on_pressed(move |tab| {
        sent(WindowMessage::Tab(match tab {
            TabKind::Home => Tab::Home,
            TabKind::Voice => Tab::Voice,
            TabKind::You => Tab::You,
        }));
    });
    let you = ui.global::<You<'_>>();
    let sent = send.clone();
    you.on_settings(move || sent(WindowMessage::OpenSettings));
    let sent = send.clone();
    you.on_status_sheet(move || sent(WindowMessage::PersonCardPick(PersonCardPick::StatusSheet)));
    let sent = send.clone();
    you.on_profile(move || sent(WindowMessage::PersonCardPick(PersonCardPick::Profile)));
    let sent = send.clone();
    you.on_act(move || sent(WindowMessage::PersonCardPick(PersonCardPick::Foot)));
    let (sent, kept) = (send.clone(), held.clone());
    you.on_bio_linked(move |key, at| {
        let Some(place) = kept.bottom.borrow().account else { return };
        let pressed = usize::try_from(at).ok().and_then(|at| crate::flow::press(&key, at));
        let Some(clicked) = pressed.and_then(Clicked::of) else { return };
        sent(WindowMessage::Clicked(place, clicked));
    });
}
