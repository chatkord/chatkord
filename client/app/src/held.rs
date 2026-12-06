//! What the window holds for the errands to fill: the call's picture slots, each waking the loop to paint it, the
//! servers' and the people's pictures and our own picker's stills as pixels, and whether the window closes or hides.

use std::collections::HashMap;
use std::sync::{Arc, Mutex};

use errands::mailbox::Wake;
use proto::video::Video;
use terms::MemberId;
use ui::Painted;

use crate::pictures::{Pictures, Pixels, pixels};
use crate::run::{Closing, Showing};
use crate::stills::Stills;
use crate::wakes::Woke;

/// The slot of each picture sent in the call, made the first time the call puts a picture of it, waking the loop to
/// paint it.
#[derive(Clone)]
pub(crate) struct Screens {
    slots: Arc<Mutex<HashMap<(MemberId, Video), call::Slot>>>,
    wake: Wake,
}

impl Screens {
    pub(crate) fn new(wake: Wake) -> Screens {
        Screens { slots: Arc::default(), wake }
    }

    pub(crate) fn slot(&self, user_id: &MemberId, video: Video) -> Option<call::Slot> {
        self.slots.lock().ok().and_then(|slots| slots.get(&(user_id.clone(), video)).cloned())
    }

    /// The slot of `user_id`'s picture of `video`, made now if it has none yet.
    fn make(&self, user_id: &MemberId, video: Video) -> call::Slot {
        let made = || waking(&self.wake);
        match self.slots.lock() {
            Ok(mut slots) => slots.entry((user_id.clone(), video)).or_insert_with(made).clone(),
            // Nobody paints it, but the call still has somewhere to put it.
            Err(_) => made(),
        }
    }

    /// The call is over: its screens' slots go with it.
    fn clear(&self) {
        if let Ok(mut slots) = self.slots.lock() {
            slots.clear();
        }
    }
}

/// A slot whose every picture calls `wake`.
pub(crate) fn waking(wake: &Wake) -> call::Slot {
    let slot = call::Slot::new();
    let wake = Arc::clone(wake);
    slot.wake_with(move || wake());
    slot
}

/// The window's side of the errands.
pub(crate) struct Held {
    screens: Screens,
    /// This account's own screen.
    own: call::Slot,
    /// This account's own camera, while it is on.
    own_camera: call::Slot,
    /// The GPU the window paints with, which a screen's decoder decodes onto.
    painting: picture::Painting,
    /// The pictures held by their file for the servers that asked: the servers', people's, emoji and thumbnails.
    pub(crate) pictures: Pictures,
    /// Our own picker's pictures.
    pub(crate) stills: Stills,
    /// The picture being cropped, with the count of the hold that made it, while the crop dialog is open.
    cropping: Mutex<(u64, Option<Pixels>)>,
    /// Whether the window is to close: the window said quit.
    closing: Mutex<Closing>,
    /// Whether the window is shown or the run kept in the tray, as the window last said.
    showing: Mutex<Showing>,
    /// Wakes the loop: to bring the window forward, with the desktop's token where it gave one, or to follow what the
    /// errands said of closing and showing.
    waker: crate::Waker,
}

impl Held {
    /// What the errands fill, the call's slots waking the loop with `wake`, the rest with `waker`.
    pub(crate) fn new(wake: &Wake, painting: picture::Painting, waker: crate::Waker) -> Held {
        Held {
            screens: Screens::new(Arc::clone(wake)),
            own: waking(wake),
            own_camera: waking(wake),
            painting,
            pictures: Pictures::default(),
            stills: Stills::default(),
            cropping: Mutex::new((0, None)),
            closing: Mutex::new(Closing::Stay),
            showing: Mutex::new(Showing::Window),
            waker,
        }
    }

    /// The slot this account's own screen is previewed in.
    pub(crate) fn own(&self) -> &call::Slot {
        &self.own
    }

    /// The slot this account's own camera is previewed in.
    pub(crate) fn own_camera(&self) -> &call::Slot {
        &self.own_camera
    }

    /// The slot the picture `painted` shows arrives in, where it is one the call sends and the call has put one.
    pub(crate) fn feed(&self, painted: &Painted) -> Option<call::Slot> {
        match painted {
            Painted::Screen { user_id, .. } => self.screens.slot(user_id, Video::Screen),
            Painted::Camera { user_id } => self.screens.slot(user_id, Video::Camera),
            Painted::OwnScreen(_) => Some(self.own.clone()),
            Painted::OwnCamera(..) => Some(self.own_camera.clone()),
            Painted::Still(..) | Painted::Cropping | Painted::Picture { .. } => None,
        }
    }

    /// The picture being cropped, with the count of the hold that made it.
    pub(crate) fn cropping(&self) -> Option<(u64, Pixels)> {
        let held = self.cropping.lock().ok()?;
        Some((held.0, held.1.clone()?))
    }

    /// The crop is closed: its picture goes, so it is not held while nobody crops.
    pub(crate) fn drop_cropping(&self) {
        if let Ok(mut held) = self.cropping.lock() {
            held.1 = None;
        }
    }

    pub(crate) fn closing(&self) -> Closing {
        self.closing.lock().map(|closing| *closing).unwrap_or_default()
    }

    pub(crate) fn showing(&self) -> Showing {
        self.showing.lock().map(|showing| *showing).unwrap_or_default()
    }

    fn set_showing(&self, now: Showing) {
        if let Ok(mut showing) = self.showing.lock() {
            *showing = now;
        }
        self.waker.send(Woke::Told);
    }
}

impl errands::Host for Held {
    fn slot(&self, user_id: &MemberId, video: Video) -> call::Slot {
        self.screens.make(user_id, video)
    }

    fn clear_slots(&self) {
        self.screens.clear();
    }

    fn own_screen(&self) -> call::Slot {
        self.own.clone()
    }

    fn own_camera(&self) -> call::Slot {
        self.own_camera.clone()
    }

    fn painting(&self) -> picture::Painting {
        self.painting.clone()
    }

    fn hold_picture(
        &self,
        place: screens::PlaceId,
        picture: proto::files::FileId,
        square: portrait::Square,
    ) -> Vec<(screens::PlaceId, proto::files::FileId)> {
        self.pictures.hold(place, picture, square)
    }

    fn hold_file(
        &self,
        place: screens::PlaceId,
        file: proto::files::FileId,
        picture: portrait::Decoded,
    ) -> Vec<(screens::PlaceId, proto::files::FileId)> {
        self.pictures.hold_file(place, file, &picture)
    }

    fn hold_cropping(&self, picture: portrait::Decoded) {
        let made = pixels(picture.width, picture.height, &picture.rgba);
        if let Ok(mut held) = self.cropping.lock() {
            *held = (held.0.wrapping_add(1), made);
        }
    }

    fn clear_pictures(&self, place: screens::PlaceId) {
        self.pictures.clear(place);
    }

    fn hold_stills(&self, stills: Vec<errands::Still>) {
        self.stills.replace(stills);
    }

    fn icon(&self, side: u32) -> Option<Vec<u8>> {
        ui::app_icon::rgba(side).ok()
    }

    fn quit(&self) {
        if let Ok(mut closing) = self.closing.lock() {
            *closing = Closing::Now;
        }
        self.waker.send(Woke::Told);
    }

    fn hide(&self) {
        self.set_showing(Showing::Tray);
    }

    fn show(&self) {
        self.set_showing(Showing::Window);
    }

    fn come_forward(&self, activation: Option<platform::activation::Activation>) {
        self.waker.forward(activation, None);
    }
}
