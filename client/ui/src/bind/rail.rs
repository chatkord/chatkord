//! The rail: every server's picture with its marks, the add button and the settings gear.

use super::Held;
use super::place_held::{phrase, said, server_avatar};
use crate::{AppWindow, Rail, RailItemView, RailMark, RailView, Send};
use screens::{BadgeShown, MenuFrom, PlaceId, RailState, Window, WindowMessage};
use slint::{ComponentHandle, ModelRc, SharedString, VecModel};
use std::rc::Rc;
use words::{Phrase, Sentence, Words};

/// What the rail holds that Slint may not: each tile's server, by its place.
pub(super) struct Kept {
    /// The servers in the rail's order.
    ids: Vec<PlaceId>,
    /// The tiles the view reads.
    items: Rc<VecModel<RailItemView>>,
}

impl Kept {
    /// An empty rail.
    pub(super) fn new() -> Kept {
        Kept { ids: Vec::new(), items: Rc::new(VecModel::default()) }
    }
}

/// How a state says itself to a screen reader and in the tooltip, beside the server's name.
fn state_said(state: RailState, in_call: bool, words: &Words) -> Option<SharedString> {
    let said_as = match state {
        RailState::NotAnswering => Some(Phrase::RailNotAnswering),
        RailState::SignedOut => Some(Phrase::RailSignedOut),
        RailState::Connecting => Some(Phrase::RailConnecting),
        RailState::KeyChanged => Some(Phrase::RailIdentityChanged),
        RailState::Online | RailState::NewPassword => in_call.then_some(Phrase::RailInCall),
    };
    said_as.map(|said_as| phrase(words, said_as))
}

/// The tile of `place`.
fn tile(window: &Window, place: &screens::Place, open: Option<PlaceId>, held: &Held) -> RailItemView {
    let words = window.words();
    let state = place.rail();
    let faint = matches!(state, RailState::SignedOut | RailState::NewPassword);
    let badge = window.place_badge(place.id());
    let in_call = place.calling();
    let (mark, count) = match state {
        RailState::NotAnswering | RailState::KeyChanged => (RailMark::Warning, SharedString::default()),
        RailState::SignedOut | RailState::NewPassword => (RailMark::Quiet, SharedString::default()),
        RailState::Online | RailState::Connecting => match badge.shown {
            BadgeShown::Count(count) => (RailMark::Count, said(count.to_string())),
            BadgeShown::Dot => (RailMark::Unread, SharedString::default()),
            BadgeShown::Nothing if in_call => (RailMark::InCall, SharedString::default()),
            BadgeShown::Nothing => (RailMark::None, SharedString::default()),
        },
    };
    let name = place.server().shown();
    let label = match state_said(state, in_call, words) {
        Some(state) => said(format!("{name}, {state}")),
        None => said(name),
    };
    let said_as = match (mark, badge.shown) {
        (RailMark::Count, BadgeShown::Count(count)) if state_said(state, in_call, words).is_none() => {
            said(words.say(&Sentence::ChannelMentions(name.to_string(), count)))
        }
        (RailMark::Unread, _) if state_said(state, in_call, words).is_none() => {
            said(words.say(&Sentence::ChannelUnread(name.to_string())))
        }
        _ => label.clone(),
    };
    RailItemView {
        avatar: server_avatar(place, faint, &mut held.pictures.borrow_mut()),
        label,
        said: said_as,
        open: open == Some(place.id()),
        connecting: state == RailState::Connecting,
        mark,
        count,
        stale: badge.stale,
    }
}

/// Sets the rail of `window`.
pub(super) fn show(window: &Window, ui: &AppWindow, held: &Held) {
    let words = window.words();
    let open = window.open().map(screens::Place::id);
    let tiles: Vec<RailItemView> = window.places().iter().map(|place| tile(window, place, open, held)).collect();
    let mut kept = held.placed.rail.borrow_mut();
    kept.ids = window.places().iter().map(screens::Place::id).collect();
    super::rows(&kept.items, tiles);
    let gear = window.gear();
    let view = RailView {
        items: ModelRc::from(kept.items.clone()),
        add: phrase(words, Phrase::AddTitle),
        has_gear: gear.is_some(),
        gear: phrase(words, Phrase::SettingsLabel),
        gear_current: gear.is_some_and(|gear| gear.current),
    };
    let global = ui.global::<Rail<'_>>();
    super::update(&global.get_view(), view, |now| global.set_view(now));
}

/// The rail's own callbacks.
pub(super) fn wire(ui: &AppWindow, send: &Send, held: &Rc<Held>) {
    let global = ui.global::<Rail<'_>>();
    let (sent, kept) = (send.clone(), held.clone());
    global.on_open(move |index| {
        if let Some(id) = place_at(&kept, index) {
            sent(WindowMessage::Rail(id));
        }
    });
    let (sent, kept) = (send.clone(), held.clone());
    global.on_menu(move |index| {
        if let Some(id) = place_at(&kept, index) {
            sent(WindowMessage::Menu(id, MenuFrom::Rail));
        }
    });
    let sent = send.clone();
    global.on_add(move || sent(WindowMessage::Add));
    let sent = send.clone();
    global.on_settings(move || sent(WindowMessage::OpenSettings));
}

/// The server of the tile at `index`.
fn place_at(held: &Held, index: i32) -> Option<PlaceId> {
    let at = usize::try_from(index).ok()?;
    held.placed.rail.borrow().ids.get(at).copied()
}
