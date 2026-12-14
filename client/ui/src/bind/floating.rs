//! The floating card: the pinned share of a call whose view is elsewhere, kept playing over the window and dragged
//! where it is wanted.

use super::call::said;
use super::call_cards::bare;
use super::{Held, update};
use crate::picture::Painted;
use crate::{AppWindow, CardFace, Floating as FloatingGlobal, FloatingView, Glyph, Opens, Send, ToolView};
use screens::{FloatMessage, Lens, PinnedShare, ShareState, Window, WindowMessage};
use slint::{ComponentHandle, ModelRc, VecModel};
use std::rc::Rc;
use words::{Phrase, Sentence};

/// What the floating card holds that Slint may not: where the model has it, and the drag under way.
pub(super) struct Kept {
    /// Its top left, in the model's unzoomed pixels.
    at: (f32, f32),
    /// Where the drag has taken it, until the model says.
    dragged: Option<(f32, f32)>,
    model: Rc<VecModel<ToolView>>,
}

impl Kept {
    pub(super) fn new() -> Kept {
        Kept { at: (0.0, 0.0), dragged: None, model: Rc::default() }
    }
}

/// The card's tools, left to right, and what each sends.
const TOOLS: [(Glyph, Phrase, FloatMessage); 3] = [
    (Glyph::GoToCall, Phrase::GoToCall, FloatMessage::GoToCall),
    (Glyph::ResetPosition, Phrase::ResetPosition, FloatMessage::Reset),
    (Glyph::Close, Phrase::Close, FloatMessage::Close),
];

/// Shows the floating card of `window` in `room`, or nothing.
pub(super) fn show(window: &Window, ui: &AppWindow, room: screens::frame::Room, held: &Held) {
    let global = ui.global::<FloatingGlobal<'_>>();
    let mut kept = held.floating.borrow_mut();
    let (words, zoom) = (window.words(), held.zoom.get());
    let Some(card) = window.floating(room) else {
        update(&global.get_view(), FloatingView::default(), |now| global.set_view(now));
        return;
    };
    kept.at = card.at;
    kept.dragged = None;
    // Someone's screen with their name, or this account's own as it goes out, titled as its own card is.
    let mut view = match card.screen {
        PinnedShare::Someone(screen) => {
            let mut view =
                bare(CardFace::Picture, words.say(&Sentence::ScreenOf(screen.name.to_string())), String::new());
            let painted =
                Painted::Screen { user_id: screen.user_id.clone(), lens: Lens::WHOLE, corners: design::TILE_RADIUS };
            view.picture = held.pictures.borrow_mut().slot(&painted);
            if screen.card.state == ShareState::Reconnecting {
                view.reconnecting = said(words.say(&Sentence::ReconnectingTo(screen.name.to_string())));
            }
            view
        }
        PinnedShare::Own => {
            let mut view = bare(CardFace::Picture, words.phrase(Phrase::YourScreen).to_string(), String::new());
            view.picture = held.pictures.borrow_mut().slot(&Painted::OwnScreen(design::TILE_RADIUS));
            view
        }
    };
    view.pictured = true;
    super::rows(
        &kept.model,
        TOOLS.map(|(glyph, name, _)| ToolView {
            glyph,
            label: said(words.phrase(name)),
            held: false,
            opens: Opens::None,
        }),
    );
    view.tools = ModelRc::from(kept.model.clone());
    let size = design::FLOAT_CARD;
    let shown = FloatingView {
        shown: true,
        x: card.at.0 * zoom,
        y: card.at.1 * zoom,
        width: size.0 * zoom,
        height: size.1 * zoom,
        card: view,
    };
    update(&global.get_view(), shown, |now| global.set_view(now));
}

/// The callbacks of the floating card.
pub(super) fn wire(ui: &AppWindow, send: &Send, held: &Rc<Held>) {
    let global = ui.global::<FloatingGlobal<'_>>();
    let sent = send.clone();
    global.on_tool(move |index| {
        if let Some((_, _, message)) = usize::try_from(index).ok().and_then(|at| TOOLS.get(at)) {
            sent(WindowMessage::Float(*message));
        }
    });
    let (sent, kept) = (send.clone(), held.clone());
    global.on_dragged(move |dx, dy| {
        let zoom = kept.zoom.get();
        let mut floating = kept.floating.borrow_mut();
        let from = floating.dragged.unwrap_or(floating.at);
        let to = (from.0 + super::unzoomed(dx, zoom), from.1 + super::unzoomed(dy, zoom));
        floating.dragged = Some(to);
        drop(floating);
        sent(WindowMessage::Float(FloatMessage::To(to.0, to.1)));
    });
}
