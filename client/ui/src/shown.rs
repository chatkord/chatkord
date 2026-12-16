//! The window shown: the Slint component, wired to whoever owns the model, and shown again after each update.

use crate::bind::{self, Held};
use crate::picture::Painted;
use crate::{AppWindow, Pictures, PopOutWindow, Send, theme};
use screens::frame::Room;
use slint::ComponentHandle;
use std::cell::RefCell;
use std::rc::Rc;

/// The window shown: the Slint component and what binds it, and a watched screen's own window beside it, which the
/// host shows and hides.
pub struct Shown {
    ui: AppWindow,
    out: PopOutWindow,
    /// The picture the screen's own window shows now, while one is out.
    out_painted: RefCell<Option<Painted>>,
    held: Rc<Held>,
}

impl Shown {
    /// The window, its callbacks wired to `send`. Fails as Slint does when no backend or renderer is there.
    pub fn new(send: &Send) -> Result<Shown, slint::PlatformError> {
        let ui = AppWindow::new()?;
        let out = PopOutWindow::new()?;
        let held = Rc::new(Held::new());
        ui.global::<Pictures<'_>>().set_slots(held.pictures.borrow().model());
        bind::pop_out::wire(&out, send, &held);
        bind::wire(&ui, send, &held);
        Ok(Shown { ui, out, out_painted: RefCell::new(None), held })
    }

    /// Shows `window` as it is now; called after every update. A property is set only when its value changed, and a
    /// list's rows one by one.
    pub fn show(&self, window: &screens::Window) {
        bind::show(window, &self.ui, &self.held);
        bind::pop_out::show(window, &self.out, &self.held);
        *self.out_painted.borrow_mut() = bind::pop_out::painted(window);
    }

    /// Sets the look (scheme, zoom, motion), when it changed.
    pub fn look(&self, look: theme::Look) {
        if self.held.look.get() != Some(look) {
            self.held.look.set(Some(look));
            self.held.zoom.set(look.zoom.factor());
            theme::apply(&self.ui, look);
            theme::apply(&self.out, look);
            bind::settings::look_changed(&self.ui, &self.held);
        }
    }

    /// The Slint window, for the host's events, size and visibility.
    pub fn window(&self) -> &slint::Window {
        self.ui.window()
    }

    /// The component, for a host that needs its handle (run, hide, show).
    pub fn component(&self) -> &AppWindow {
        &self.ui
    }

    /// A decoded picture of `painted`'s stream for its tile, set each frame the host has a new one; a picture no view
    /// shows is dropped.
    pub fn picture(&self, painted: &Painted, image: slint::Image) {
        if self.out_painted.borrow().as_ref() == Some(painted) {
            bind::pop_out::paint(&self.out, image.clone());
        }
        self.held.pictures.borrow().paint(painted, image);
    }

    /// How many rows of the panes' lists were built since this was made, which a test of what a scroll costs reads.
    #[cfg(feature = "testing")]
    pub fn rows_made(&self) -> u64 {
        bind::rows_made(&self.held)
    }

    /// Every picture a view shows now, the screen's own window's among them: what the host paints, each by
    /// [`Shown::picture`].
    pub fn painted(&self) -> Vec<Painted> {
        let mut painted = self.held.pictures.borrow().shown();
        if let Some(out) = self.out_painted.borrow().as_ref()
            && !painted.contains(out)
        {
            painted.push(out.clone());
        }
        painted
    }

    /// A watched screen's own window, which the host shows while the screens want it (titled by
    /// [`PopOutWindow::set_named`]) and hides once they do not; what it shows is set with the main window's.
    pub fn pop_out(&self) -> &PopOutWindow {
        &self.out
    }

    /// The room the window gives its frame now, in `design`'s unzoomed pixels: what the host tells the model by
    /// `screens::Window::set_room` before each update.
    pub fn room(&self) -> Room {
        bind::room(self.ui.window(), self.held.zoom.get())
    }

    /// Calls `changed` with the new room each time the window's size changes, so the host tells the model and shows
    /// it again.
    pub fn on_room(&self, changed: impl Fn(Room) + 'static) {
        let (ui, held) = (self.ui.as_weak(), self.held.clone());
        self.ui.on_room_changed(move || {
            if let Some(ui) = ui.upgrade() {
                changed(bind::room(ui.window(), held.zoom.get()));
            }
        });
    }
}
