//! The crop dialog: the picture being cropped under the frame the model holds, drawn over whichever dialog or page the
//! picture was picked on. Slint only scales what the model decides; each move goes back as the row's `CropMessage`.

use crate::bind::place_held::{phrase, said};
use crate::picture::{Painted, WITHHELD};
use crate::{AppWindow, CropFormView, Dialogs, Send};
use screens::picture_row::{CropMessage, Message as RowMessage};
use screens::{PageMessage, PlaceId, PlaceMessage, Window, WindowMessage};
use slint::ComponentHandle;
use std::cell::Cell;
use std::rc::Rc;
use words::Phrase;

/// What the open dialog's callbacks need: the server whose row crops.
pub(super) struct Kept {
    place: Cell<Option<PlaceId>>,
}

impl Kept {
    /// Nothing open.
    pub(super) fn new() -> Kept {
        Kept { place: Cell::new(None) }
    }
}

/// The dialog's view, with the server it is for kept in `kept`.
pub(super) fn view(window: &Window, held: &crate::bind::Held, kept: &Kept) -> CropFormView {
    let words = window.words();
    let Some(shown) = window.cropping() else {
        kept.place.set(None);
        return CropFormView::default();
    };
    kept.place.set(Some(shown.place));
    let slot = held.pictures.borrow_mut().slot(&Painted::Cropping);
    let (x, y, across, down) = shown.frame;
    let zoom = held.zoom.get();
    CropFormView {
        open: true,
        title: phrase(words, shown.of.title()),
        close: phrase(words, Phrase::Close),
        description: said(shown.of.description(words)),
        stage: shown.stage * zoom,
        picture: slot.max(0),
        pictured: slot != WITHHELD,
        frame_x: x,
        frame_y: y,
        frame_w: across,
        frame_h: down,
        aspect: shown.aspect,
        turns: i32::from(shown.turns),
        round: shown.round,
        mobile: shown.mobile,
        edited: shown.edited,
        skips: shown.skips,
        heightens: shown.heightens,
        zoom: shown.crop.zoom(),
        zoom_least: portrait::Crop::ZOOM_LEAST,
        zoom_most: portrait::Crop::ZOOM_MOST,
        zoom_step: portrait::Crop::ZOOM_STEP,
        tall: shown.crop.tall(),
        tall_least: portrait::Crop::TALL_LEAST,
        tall_most: portrait::Crop::TALL_MOST,
        tall_step: portrait::Crop::TALL_STEP,
        zoom_label: phrase(words, Phrase::CropZoom),
        zoom_said: said(words.percent(shown.crop.zoom_percent())),
        height_label: phrase(words, Phrase::CropHeight),
        height_said: said(words.percent(shown.crop.tall_percent())),
        rotate: phrase(words, Phrase::RotateClockwise),
        reset: phrase(words, Phrase::Reset),
        cancel: phrase(words, Phrase::Cancel),
        skip: phrase(words, Phrase::SkipCropping),
        save: phrase(words, shown.of.save()),
    }
}

/// `message` for the row that crops, as the window's.
fn said_by(place: PlaceId, message: CropMessage) -> WindowMessage {
    let row = RowMessage::Crop(message);
    WindowMessage::At(place, PlaceMessage::Page(PageMessage::Picture(row)))
}

/// The dialog's callbacks.
pub(super) fn wire(ui: &AppWindow, send: &Send, held: &Rc<crate::bind::Held>) {
    let global = ui.global::<Dialogs<'_>>();
    let by = |make: fn(f32, f32, f32) -> CropMessage| {
        let (sent, kept) = (send.clone(), held.clone());
        move |a: f32, b: f32, c: f32| {
            if let Some(place) = kept.dialogs.borrow().crop.place.get() {
                sent(said_by(place, make(a, b, c)));
            }
        }
    };
    let panned = by(|dx, dy, _| CropMessage::Pan(dx, dy));
    global.on_crop_panned(move |dx, dy| panned(dx, dy, 0.0));
    let zoomed = by(|zoom, _, _| CropMessage::Zoom(zoom));
    global.on_crop_zoomed(move |to| zoomed(to, 0.0, 0.0));
    let zoomed_at = by(CropMessage::ZoomAt);
    global.on_crop_zoomed_at(zoomed_at);
    let heightened = by(|tall, _, _| CropMessage::Height(tall));
    global.on_crop_heightened(move |tall| heightened(tall, 0.0, 0.0));
    let plain = |message: CropMessage| {
        let (sent, kept) = (send.clone(), held.clone());
        move || {
            if let Some(place) = kept.dialogs.borrow().crop.place.get() {
                sent(said_by(place, message));
            }
        }
    };
    global.on_crop_rotated(plain(CropMessage::Rotate));
    global.on_crop_reset(plain(CropMessage::Reset));
    global.on_crop_cancel(plain(CropMessage::Cancel));
    global.on_crop_skip(plain(CropMessage::Skip));
    global.on_crop_save(plain(CropMessage::Save));
}
