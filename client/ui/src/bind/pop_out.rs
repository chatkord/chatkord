//! The window of its own for one watched screen or camera: what it shows, what its bar sends and the look it is drawn
//! in. It is a second `Window`, so it keeps its own copies of the window's globals, and the host paints its picture
//! into its own `PopOut` global, not a slot of `Pictures`; its look is set by `theme::apply` as the main window's is.

use super::call::{moved, rested, said};
use super::call_panels::volume;
use super::{Held, update};
use crate::picture::Painted;
use crate::{Glyph, Opens, PopOut, PopOutView, PopOutWindow, Send, ToolView};
use proto::video::Video;
use screens::{CallMessage, Lens, PlaceId, PlaceMessage, Window, WindowMessage};
use slint::{ComponentHandle, ModelRc, VecModel};
use std::rc::Rc;
use terms::MemberId;
use words::{Phrase, Sentence};

/// What the pop-out holds that Slint may not: whose it is, and what each tool of its bar sends.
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

/// The picture a pop-out of `window` shows, which the host paints and hands to [`paint`]; none while no window is out.
pub(crate) fn painted(window: &Window) -> Option<Painted> {
    let out = window.pop_out()?;
    let user_id = out.screen.user_id.clone();
    Some(match out.screen.video {
        Video::Screen => Painted::Screen { user_id, lens: Lens::WHOLE, corners: design::Radius::None },
        Video::Camera => Painted::Camera { user_id },
    })
}

/// Sets the picture the host painted.
pub(crate) fn paint(ui: &PopOutWindow, image: slint::Image) {
    ui.global::<PopOut<'_>>().set_picture(image);
}

/// Shows what `window` has out in `ui`.
pub(crate) fn show(window: &Window, ui: &PopOutWindow, held: &Held) {
    let global = ui.global::<PopOut<'_>>();
    let mut kept = held.pop_out.borrow_mut();
    let words = window.words();
    let Some(out) = window.pop_out() else {
        kept.at = None;
        update(&global.get_view(), PopOutView::default(), |now| global.set_view(now));
        // The last picture goes with the window, so its texture is let go.
        global.set_picture(slint::Image::default());
        return;
    };
    let (place, shown) = (out.place, out.screen);
    let id = place.id();
    let at = |message: CallMessage| WindowMessage::At(id, PlaceMessage::Call(message));
    let tool = |glyph: Glyph, name: Phrase| ToolView {
        glyph,
        label: said(words.phrase(name)),
        held: false,
        opens: Opens::None,
    };
    let mut tools = Vec::new();
    let mut sends = Vec::new();
    // A screen's sound is its own; a camera has none, so its Volume is the person's.
    match shown.video {
        Video::Screen => {
            if shown.sound.is_some() {
                tools.push(tool(Glyph::Volume, Phrase::Volume));
                sends.push(at(CallMessage::ShareSound(shown.user_id.clone())));
            }
        }
        Video::Camera => {
            tools.push(tool(Glyph::Volume, Phrase::Volume));
            sends.push(WindowMessage::PersonMenu(id, shown.user_id.clone()));
        }
    }
    tools.push(tool(Glyph::Close, Phrase::Close));
    sends.push(at(CallMessage::PopIn));
    super::rows(&kept.model, tools);
    kept.tools = sends;
    kept.at = Some((id, shown.user_id.clone()));
    let name = shown.name.to_string();
    let sound_open = shown.sound.is_some_and(|sound| sound.open);
    let view = PopOutView {
        name: said(words.say(&match shown.video {
            Video::Screen => Sentence::ScreenOf(name.clone()),
            Video::Camera => Sentence::CameraOf(name.clone()),
        })),
        screen: shown.video == Video::Screen,
        tools: ModelRc::from(kept.model.clone()),
        sound_open,
        sound_title: said(words.say(&Sentence::SoundFromScreen(name))),
        volume: volume(place, words, shown.user_id, choices::Audio::Share, words.phrase(Phrase::Volume).into_owned()),
    };
    update(&global.get_view(), view, |now| global.set_view(now));
}

/// The callbacks of the pop-out.
pub(crate) fn wire(ui: &PopOutWindow, send: &Send, held: &Rc<Held>) {
    let global = ui.global::<PopOut<'_>>();
    let (sent, kept) = (send.clone(), held.clone());
    global.on_tool(move |index| {
        let pressed = kept.pop_out.borrow().tools.get(usize::try_from(index).unwrap_or(usize::MAX)).cloned();
        if let Some(message) = pressed {
            sent(message);
        }
    });
    let (sent, kept) = (send.clone(), held.clone());
    global.on_dismissed(move || {
        if let Some((id, _)) = kept.pop_out.borrow().at.clone() {
            sent(WindowMessage::At(id, PlaceMessage::Call(CallMessage::CloseOver)));
        }
    });
    let (sent, kept) = (send.clone(), held.clone());
    global.on_sound_moved(move |percent| {
        let at = kept.pop_out.borrow().at.clone();
        if let Some((id, user)) = at {
            moved(&kept, &sent, id, user, choices::Audio::Share, u16::try_from(percent.max(0)).unwrap_or(100));
        }
    });
    let (sent, kept) = (send.clone(), held.clone());
    global.on_sound_released(move || {
        if let Some(message) = rested(&kept) {
            sent(message);
        }
    });
    let (sent, kept) = (send.clone(), held.clone());
    global.on_sound_mute(move || {
        let at = kept.pop_out.borrow().at.clone();
        if let Some((id, user)) = at {
            sent(WindowMessage::At(id, PlaceMessage::Call(CallMessage::MuteForMe(user, choices::Audio::Share))));
        }
    });
}
