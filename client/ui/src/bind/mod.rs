//! How `screens` reaches the window, one module per screen: each computes its view from the model, every word said
//! already, and sets it on that screen's global only when it changed (`show`), and makes each of that global's
//! callbacks the window's message (`wire`). The `.slint` side lays out and looks; it decides nothing.

mod bottom_bar;
mod call;
mod call_cards;
mod call_chat;
mod call_panels;
mod channel_glyph;
mod clipboard;
mod details;
mod dialogs;
mod door;
mod favourites;
mod floating;
mod frame;
mod full_screen;
mod header_end;
mod home;
mod keyed;
mod marked;
mod members;
mod menus;
mod new_pill;
mod pane;
mod passages;
mod person_card;
mod picker;
mod place;
mod place_body;
mod place_chat;
mod place_held;
mod place_rows;
pub(crate) mod pop_out;
mod quick;
mod rail;
mod said;
mod search;
mod secret;
pub(crate) mod settings;
mod tip;
mod toast;
mod user_panel;

use crate::picture::Pictures;
use crate::{AppWindow, Send};
use screens::Window;
use screens::frame::Room;
use slint::{ComponentHandle, Model, VecModel};
use std::cell::{Cell, RefCell};

/// What the binding keeps between shows, shared with the callbacks: the picture slots, what each door holds that
/// Slint may not, and the zoom the room is measured in.
pub(crate) struct Held {
    /// Which slot holds each picture shown.
    pub(crate) pictures: RefCell<Pictures>,
    /// What each door holds.
    doors: RefCell<door::Doors>,
    /// What the place's screens hold.
    placed: place_held::Placed,
    /// What the call's page, layers and panel hold.
    call: RefCell<call::Kept>,
    /// What the full-screen share holds.
    full: RefCell<full_screen::Kept>,
    /// What the floating card holds.
    floating: RefCell<floating::Kept>,
    /// What the pop-out window holds.
    pop_out: RefCell<pop_out::Kept>,
    /// What Favourites' pane holds.
    favourites: RefCell<favourites::Kept>,
    /// What Home's pane holds.
    home: RefCell<home::Kept>,
    /// What the quick switcher holds.
    quick: RefCell<quick::Kept>,
    /// What the bottom bar and the person's own page hold.
    bottom: RefCell<bottom_bar::Kept>,
    /// What the user panel holds.
    user_panel: RefCell<user_panel::Kept>,
    /// The bodies of words outside the timeline that can be selected.
    passages: passages::Kept,
    /// What the open dialog holds.
    dialogs: RefCell<dialogs::Kept>,
    /// What the settings' pages hold.
    settings: settings::Kept,
    /// The window's zoom, which the frame's room is measured without.
    pub(crate) zoom: Cell<f32>,
    /// The look set last.
    pub(crate) look: Cell<Option<crate::theme::Look>>,
}

impl Held {
    /// Nothing shown yet, at no zoom.
    pub(crate) fn new() -> Held {
        Held {
            pictures: RefCell::new(Pictures::new()),
            doors: RefCell::new(door::Doors::new()),
            placed: place_held::Placed::new(),
            call: RefCell::new(call::Kept::new()),
            full: RefCell::new(full_screen::Kept::new()),
            floating: RefCell::new(floating::Kept::new()),
            pop_out: RefCell::new(pop_out::Kept::new()),
            favourites: RefCell::new(favourites::Kept::new()),
            home: RefCell::new(home::Kept::new()),
            quick: RefCell::new(quick::Kept::new()),
            bottom: RefCell::new(bottom_bar::Kept::new()),
            user_panel: RefCell::new(user_panel::Kept::new()),
            passages: passages::Kept::new(),
            dialogs: RefCell::new(dialogs::Kept::new()),
            settings: settings::Kept::new(),
            zoom: Cell::new(design::Zoom::DEFAULT.factor()),
            look: Cell::new(None),
        }
    }
}

/// The zoomed length `value` as `design`'s unzoomed pixels, which the model measures in.
pub(crate) fn unzoomed(value: f32, zoom: f32) -> f32 {
    if zoom > 0.0 { value / zoom } else { value }
}

/// The room the window gives its frame, in `design`'s unzoomed pixels: its logical size over the zoom.
pub(crate) fn room(window: &slint::Window, zoom: f32) -> Room {
    let size = window.size().to_logical(window.scale_factor());
    Room { width: unzoomed(size.width, zoom), height: unzoomed(size.height, zoom) }
}

/// Shows `window` on `ui`, every screen in turn.
pub(crate) fn show(window: &Window, ui: &AppWindow, held: &Held) {
    let room = room(ui.window(), held.zoom.get());
    settings::behind(window, ui, held);
    held.pictures.borrow_mut().begin();
    frame::show(window, ui, room, held);
    door::show(window, ui, room, held);
    rail::show(window, ui, held);
    pane::show(window, ui, held);
    user_panel::show(window, ui, held);
    home::show(window, ui, held);
    favourites::show(window, ui, held);
    quick::show(window, ui, held);
    bottom_bar::show(window, ui, held);
    search::show(window, ui, held);
    header_end::show(window, ui, held);
    place::show(window, ui, held);
    members::show(window, ui, held);
    call::show(window, ui, held);
    call_chat::show(window, ui, held);
    full_screen::show(window, ui, held);
    floating::show(window, ui, room, held);
    dialogs::show(window, ui, held);
    settings::show(window, ui, room, held);
    toast::show(window, ui);
    clipboard::show(window, ui);
    // A popup is placed once, where it is shown: what it hangs from is laid out first.
    menus::show(window, ui, held);
    passages::show(window, ui, held);
    held.pictures.borrow_mut().end();
}

/// Makes every screen's callbacks the window's messages, sent by `send`.
pub(crate) fn wire(ui: &AppWindow, send: &Send, held: &std::rc::Rc<Held>) {
    ui.global::<crate::AcronymFit<'_>>().on_scale(design::acronym_fit);
    frame::wire(ui, send, held);
    door::wire(ui, send, held);
    rail::wire(ui, send, held);
    pane::wire(ui, send, held);
    user_panel::wire(ui, send, held);
    home::wire(ui, send, held);
    favourites::wire(ui, send, held);
    favourites::wire_drag(ui, send, held);
    quick::wire(ui, send);
    bottom_bar::wire(ui, send, held);
    search::wire(ui, send, held);
    header_end::wire(ui, send, held);
    place::wire(ui, send, held);
    place_chat::wire(ui, send, held);
    members::wire(ui, send, held);
    details::wire(ui, send, held);
    menus::wire(ui, send, held);
    call::wire(ui, send, held);
    full_screen::wire(ui, send, held);
    floating::wire(ui, send, held);
    dialogs::wire(ui, send, held);
    settings::wire(ui, send, held);
    toast::wire(ui, send);
    tip::wire(ui, held);
    clipboard::wire(ui, send);
    passages::wire(ui, send, held);
}

/// How many rows of the panes' lists were built since the window was made: what a list only saying where it is
/// leaves as it was.
#[cfg(feature = "testing")]
pub(crate) fn rows_made(held: &Held) -> u64 {
    place_chat::rows_made(held)
}

/// Sets `now` by `set` unless it is what `shown` is already.
pub(crate) fn update<T: PartialEq>(shown: &T, now: T, set: impl FnOnce(T)) {
    if *shown != now {
        set(now);
    }
}

/// Makes `model` hold `rows`, each named by its key, and `keys` the key of each row `model` holds: a row whose key
/// stays keeps its place in Slint, and what it holds (its focus among it) however rows come and go around it; only a
/// row whose data changed is set again.
pub(crate) fn keyed<K: Eq + std::hash::Hash, T: Clone + PartialEq + 'static>(
    model: &VecModel<T>,
    keys: &mut Vec<K>,
    rows: impl IntoIterator<Item = (K, T)>,
) {
    let rows: Vec<(K, T)> = rows.into_iter().collect();
    let count = rows.len();
    let wanted: std::collections::HashSet<&K> = rows.iter().map(|(key, _)| key).collect();
    for at in (0..keys.len()).rev() {
        if !wanted.contains(&keys[at]) {
            keys.remove(at);
            model.remove(at);
        }
    }
    for (at, (key, row)) in rows.into_iter().enumerate() {
        match keys.iter().skip(at).position(|shown| *shown == key) {
            Some(ahead) => {
                for _ in 0..ahead {
                    keys.remove(at);
                    model.remove(at);
                }
                if model.row_data(at).is_none_or(|shown| shown != row) {
                    model.set_row_data(at, row);
                }
            }
            None => {
                keys.insert(at, key);
                model.insert(at, row);
            }
        }
    }
    keys.truncate(count);
    while model.row_count() > count {
        model.remove(model.row_count() - 1);
    }
}

/// Makes `model` hold `rows`, setting only the rows that changed and adding or removing the rest at its end.
pub(crate) fn rows<T: Clone + PartialEq + 'static>(model: &VecModel<T>, rows: impl IntoIterator<Item = T>) {
    let mut count = 0;
    for (at, row) in rows.into_iter().enumerate() {
        match model.row_data(at) {
            Some(shown) if shown == row => {}
            Some(_) => model.set_row_data(at, row),
            None => model.push(row),
        }
        count = at + 1;
    }
    while model.row_count() > count {
        model.remove(model.row_count() - 1);
    }
}

#[cfg(test)]
mod tests {
    use super::keyed;
    use slint::{Model, VecModel};

    fn held(model: &VecModel<&'static str>) -> Vec<&'static str> {
        model.iter().collect()
    }

    #[test]
    fn keyed_rows_end_as_given_however_they_came_and_went() {
        let lists: [&[(u8, &str)]; 7] = [
            &[(1, "a"), (2, "b"), (3, "c")],
            &[(0, "z"), (1, "a"), (2, "b"), (3, "c")],
            &[(0, "z"), (2, "b"), (3, "c")],
            &[(3, "c"), (0, "z"), (2, "b2")],
            &[(9, "rule"), (3, "c"), (9, "rule"), (2, "b2")],
            &[(2, "b2")],
            &[],
        ];
        let (model, mut keys) = (VecModel::default(), Vec::new());
        for list in lists {
            keyed(&model, &mut keys, list.iter().copied());
            assert_eq!(held(&model), list.iter().map(|(_, row)| *row).collect::<Vec<_>>());
            assert_eq!(keys, list.iter().map(|(key, _)| *key).collect::<Vec<_>>());
        }
    }
}
