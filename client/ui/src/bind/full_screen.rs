//! A watched screen over the whole display: its picture, whose it is, how to leave and the way out.

use super::call::said;
use super::{Held, unzoomed, update};
use crate::picture::Painted;
use crate::{AppWindow, FullScreen as FullScreenGlobal, FullView, Glyph, Opens, Send, ToolView};
use screens::{CallMessage, Lens, PlaceId, PlaceMessage, Window, WindowMessage};
use slint::{ComponentHandle, ModelRc, VecModel};
use std::rc::Rc;
use terms::MemberId;
use words::{Phrase, Sentence};

/// What the full screen holds that Slint may not: whose screen, in which place, and what each tool sends.
pub(super) struct Kept {
    at: Option<(PlaceId, MemberId)>,
    tools: Vec<WindowMessage>,
    model: Rc<VecModel<ToolView>>,
}

impl Kept {
    pub(super) fn new() -> Kept {
        Kept { at: None, tools: Vec::new(), model: Rc::default() }
    }
}

/// Shows the watched screen that fills the display, or nothing.
pub(super) fn show(window: &Window, ui: &AppWindow, held: &Held) {
    let global = ui.global::<FullScreenGlobal<'_>>();
    let mut kept = held.full.borrow_mut();
    let words = window.words();
    let Some(full) = window.full_screen() else {
        kept.at = None;
        update(&global.get_view(), FullView::default(), |now| global.set_view(now));
        return;
    };
    let user_id = full.screen.user_id.clone();
    let zoomed = full.zoom.is_some();
    let (zoom_glyph, zoom_said) =
        if zoomed { (Glyph::ZoomOut, Phrase::StopZooming) } else { (Glyph::ZoomIn, Phrase::ZoomPicture) };
    let at = |message: CallMessage| WindowMessage::At(full.place, PlaceMessage::Call(message));
    kept.tools = vec![at(CallMessage::ToggleZoom(user_id.clone())), at(CallMessage::LeaveFullScreen)];
    super::rows(
        &kept.model,
        [
            ToolView { glyph: zoom_glyph, label: said(words.phrase(zoom_said)), held: false, opens: Opens::None },
            ToolView {
                glyph: Glyph::Minimize,
                label: said(words.phrase(Phrase::LeaveFullScreen)),
                held: false,
                opens: Opens::None,
            },
        ],
    );
    let painted = Painted::Screen {
        user_id: user_id.clone(),
        lens: full.zoom.unwrap_or(Lens::WHOLE),
        corners: design::Radius::None,
    };
    let picture = held.pictures.borrow_mut().slot(&painted);
    let name = full.screen.name.to_string();
    kept.at = Some((full.place, user_id));
    let view = FullView {
        name: said(words.say(&Sentence::ScreenOf(name.clone()))),
        said: said(words.say(&Sentence::FullScreenOf(name))),
        hint: said(words.phrase(Phrase::PressEscToLeave)),
        zoom: full.zoom.map(|lens| said(words.percent(lens.percent()))).unwrap_or_default(),
        zoomed,
        controls: full.controls,
        picture,
        tools: ModelRc::from(kept.model.clone()),
    };
    update(&global.get_view(), view, |now| global.set_view(now));
}

/// The callbacks of the full screen.
pub(super) fn wire(ui: &AppWindow, send: &Send, held: &Rc<Held>) {
    let global = ui.global::<FullScreenGlobal<'_>>();
    let message = |held: &Held, message: CallMessage| {
        held.full.borrow().at.as_ref().map(|(id, _)| WindowMessage::At(*id, PlaceMessage::Call(message)))
    };
    let (sent, kept) = (send.clone(), held.clone());
    global.on_leave(move || {
        if let Some(message) = message(&kept, CallMessage::LeaveFullScreen) {
            sent(message);
        }
    });
    let (sent, kept) = (send.clone(), held.clone());
    global.on_stirred(move || {
        if let Some(message) = message(&kept, CallMessage::Stirred) {
            sent(message);
        }
    });
    let (sent, kept) = (send.clone(), held.clone());
    global.on_tool(move |index| {
        let pressed = kept.full.borrow().tools.get(usize::try_from(index).unwrap_or(usize::MAX)).cloned();
        if let Some(message) = pressed {
            sent(message);
        }
    });
    let (sent, kept) = (send.clone(), held.clone());
    global.on_wheel(move |notches, x, y, width, height| {
        let zoom = kept.zoom.get();
        let notches = i8::try_from(notches.clamp(-8, 8)).unwrap_or_default();
        let wheel = CallMessage::ZoomWheel {
            notches,
            at: (unzoomed(x, zoom), unzoomed(y, zoom)),
            area: (unzoomed(width, zoom), unzoomed(height, zoom)),
        };
        if let Some(message) = message(&kept, wheel) {
            sent(message);
        }
    });
    let (sent, kept) = (send.clone(), held.clone());
    global.on_panned(move |dx, dy, width, height| {
        let zoom = kept.zoom.get();
        let pan = CallMessage::Pan {
            by: (unzoomed(dx, zoom), unzoomed(dy, zoom)),
            area: (unzoomed(width, zoom), unzoomed(height, zoom)),
        };
        if let Some(message) = message(&kept, pan) {
            sent(message);
        }
    });
}
