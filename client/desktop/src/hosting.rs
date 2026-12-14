//! What the desktop does with the run's windows on Slint's winit backend: the window's place kept between runs, its
//! icon and the id the desktop knows it by, what winit says of it (a file dropped, the focus, a minimise), its hiding
//! to the tray, its coming forward, and whether it is seen at all.

use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::time::Duration;

use app::{Hosting, Run, Showing};
use platform::activation::Activation;
use slint::ComponentHandle;
use slint::winit_030::{CustomApplicationHandler, EventResult, WinitWindowAccessor, winit};
use winit::event::{ElementState, WindowEvent};
use winit::keyboard::ModifiersState;

use crate::keys::{self, Shortcut};
use crate::shape::{Shape, keep_shape, last_shape, over_monitor};

/// The application id a desktop groups the window under (Wayland's app id, X11's class), as the desktop entry names it.
#[cfg(target_os = "linux")]
const APP_ID: &str = channel::THIS.id;

/// How long a frame asked of the main window may go ungiven before the window is taken as hidden: Wayland tells a
/// client nothing of its minimise or of a workspace switch, it only stops giving it frames.
const STALL: Duration = Duration::from_secs(1);

/// How long the window rests after a move or a resize before its shape is kept, so a drag keeps it once.
const SETTLED: Duration = Duration::from_millis(600);

/// What says whether the main window is seen: each way of knowing it, and what the run was last told.
#[derive(Clone, Copy, Default)]
struct Seen {
    /// The windowing system said the window is minimised or covered whole.
    occluded: bool,
    /// A frame asked of the window went ungiven for [`STALL`]: it is taken as hidden until a frame comes.
    stalled: bool,
    /// Windows paints a minimised window when asked and says nothing of its minimise but its size.
    minimised: bool,
    /// What the run was last told.
    told: Option<bool>,
}

/// The desktop's side of the run, shared by the hooks Slint calls.
struct State {
    platform: platform::Platform,
    /// The main window, once it is made.
    main: RefCell<Option<slint::Weak<ui::AppWindow>>>,
    /// How the main window stands, once it was made or given the last run's shape.
    shape: Cell<Option<Shape>>,
    /// Whether the last run's shape was looked for, which is done once, as the loop first runs.
    placed: Cell<bool>,
    seen: Cell<Seen>,
    /// The run is kept in the tray: the window is gone and nothing is seen.
    in_tray: Cell<bool>,
    /// A window was asked to show and winit has not said anything of it yet.
    fresh: Cell<bool>,
    /// A forward asked before the window was made, with the desktop's token where it gave one.
    forward: RefCell<Option<Option<Activation>>>,
    /// Runs out once a frame asked went ungiven for [`STALL`].
    stall: slint::Timer,
    /// Runs out [`SETTLED`] after the window was last moved or resized, when its shape is kept.
    settling: slint::Timer,
    /// The modifier keys held, which a key's own event does not carry.
    held: Cell<ModifiersState>,
}

impl State {
    /// Tells the run whether the main window is seen, as every way of knowing it says, when that changed.
    fn tell(&self, run: &Run) {
        if self.in_tray.get() {
            return;
        }
        let mut seen = self.seen.get();
        let shown = !seen.occluded && !seen.stalled && !seen.minimised;
        if seen.told != Some(shown) {
            seen.told = Some(shown);
            run.shown(shown);
        }
        self.seen.set(seen);
    }

    fn change(&self, run: &Run, change: impl FnOnce(&mut Seen)) {
        let mut seen = self.seen.get();
        change(&mut seen);
        self.seen.set(seen);
        self.tell(run);
    }

    /// What winit said of the main window, carried to the run; whether it was one of the window's own keys, which
    /// Slint is then not given.
    fn event(&self, run: &Run, window: &winit::window::Window, event: &WindowEvent) -> bool {
        if self.fresh.replace(false) {
            self.made(window);
        }
        let normal = !window.is_maximized() && window.is_minimized() != Some(true) && !over_monitor(window);
        match event {
            WindowEvent::Resized(size) => {
                self.reshape(|shape| shape.resized(*size, window.scale_factor(), normal));
                let was = self.seen.get().minimised;
                self.change(run, |seen| seen.minimised = window.is_minimized() == Some(true));
                if !was && self.seen.get().minimised {
                    run.minimised();
                }
                run.over_monitor(over_monitor(window));
            }
            WindowEvent::Moved(position) => self.reshape(|shape| shape.moved(*position, normal)),
            WindowEvent::Occluded(occluded) => self.change(run, |seen| seen.occluded = *occluded),
            WindowEvent::Focused(focused) => run.focused(*focused),
            WindowEvent::HoveredFile(_) => run.files_hovered(true),
            WindowEvent::HoveredFileCancelled => run.files_hovered(false),
            WindowEvent::DroppedFile(path) => run.file_dropped(path.clone()),
            WindowEvent::ModifiersChanged(held) => self.held.set(held.state()),
            WindowEvent::KeyboardInput { event, .. } => {
                run.typed();
                let own = (event.state == ElementState::Pressed)
                    .then(|| keys::shortcut(event.physical_key, &event.logical_key, self.held.get()))
                    .flatten();
                if let Some(own) = own {
                    pressed(run, own);
                    return true;
                }
            }
            WindowEvent::MouseInput { .. }
            | WindowEvent::MouseWheel { .. }
            | WindowEvent::CursorMoved { .. }
            | WindowEvent::Touch(_) => run.typed(),
            _ => {}
        }
        false
    }

    /// Keeps the shape once the window has rested, again after each move or resize that follows.
    fn settle(this: &Rc<State>, run: &Run) {
        if this.in_tray.get() {
            return;
        }
        let (state, run) = (Rc::downgrade(this), run.clone());
        this.settling.start(slint::TimerMode::SingleShot, SETTLED, move || {
            if let Some(state) = state.upgrade()
                && !state.in_tray.get()
            {
                state.keep(&run);
            }
        });
    }

    fn reshape(&self, change: impl FnOnce(&mut Shape)) {
        if let Some(mut shape) = self.shape.get() {
            change(&mut shape);
            self.shape.set(Some(shape));
        }
    }

    /// A window was made for the main one: what Slint makes a window again without (its icon) is given it, its shape
    /// is followed from here, and a forward asked meanwhile raises it.
    fn made(&self, window: &winit::window::Window) {
        window.set_window_icon(icon(64));
        #[cfg(windows)]
        winit::platform::windows::WindowExtWindows::set_taskbar_icon(window, icon(256));
        if self.shape.get().is_none() {
            self.shape.set(Some(Shape::of(window)));
        }
        if let Some(activation) = self.forward.take() {
            raise(window, activation);
        }
    }

    /// Keeps the main window's shape for the next run and for its next window, while it is made.
    fn keep(&self, run: &Run) {
        let Some(shape) = self.shape.get() else { return };
        run.window().with_winit_window(|window| {
            let shape = Shape { maximized: window.is_maximized(), ..shape };
            self.shape.set(Some(shape));
            keep_shape(&self.platform, shape, window);
        });
    }
}

/// Brings `window` forward: on Wayland the desktop's token raises it, without one it only flashes; Windows lets it
/// rise since the launch that asked handed it the foreground.
fn raise(window: &winit::window::Window, activation: Option<Activation>) {
    let raised = activation.is_some_and(|token| platform::raise::raise(window, &token).is_ok());
    if !raised {
        window.set_minimized(false);
        window.focus_window();
        window.request_user_attention(Some(winit::window::UserAttentionType::Informational));
    }
}

/// The app icon `side` pixels square. Wayland takes none from a window: its desktop entry names it.
fn icon(side: u32) -> Option<winit::window::Icon> {
    let drawn = ui::app_icon::rgba(side).map_err(|_| report::note!(error, "the window's icon was not drawn")).ok()?;
    // winit's error is its own text.
    winit::window::Icon::from_rgba(drawn, side, side)
        .map_err(|_| report::note!(error, "the window's icon was refused"))
        .ok()
}

/// What every window is made with: its icon, and the id the desktop knows it by.
fn attributes(attributes: winit::window::WindowAttributes) -> winit::window::WindowAttributes {
    let attributes = attributes.with_window_icon(icon(64));
    // The taskbar shows its button larger than the title bar's icon.
    #[cfg(windows)]
    let attributes = winit::platform::windows::WindowAttributesExtWindows::with_taskbar_icon(attributes, icon(256));
    #[cfg(target_os = "linux")]
    let attributes = {
        let attributes = winit::platform::wayland::WindowAttributesExtWayland::with_name(attributes, APP_ID, APP_ID);
        winit::platform::x11::WindowAttributesExtX11::with_name(attributes, APP_ID, APP_ID)
    };
    attributes
}

/// Gives the main window the last run's shape as the loop first runs, before Slint makes the window: the monitors a
/// shape is fitted to are known only then.
struct Placing(Rc<State>);

impl CustomApplicationHandler for Placing {
    fn resumed(&mut self, event_loop: &winit::event_loop::ActiveEventLoop) -> EventResult {
        let state = &self.0;
        if !state.placed.replace(true)
            && let Some(shape) = last_shape(&state.platform, event_loop)
            && let Some(main) = state.main.borrow().as_ref().and_then(slint::Weak::upgrade)
        {
            shape.give(main.window());
            state.shape.set(Some(shape));
        }
        EventResult::Propagate
    }
}

/// The desktop's windows for a run.
pub(crate) struct Desktop(Rc<State>);

impl Desktop {
    /// The desktop's side of a run whose window's place is kept in `platform`'s folders.
    pub(crate) fn new(platform: platform::Platform) -> Self {
        Self(Rc::new(State {
            platform,
            main: RefCell::new(None),
            shape: Cell::new(None),
            placed: Cell::new(false),
            seen: Cell::new(Seen::default()),
            in_tray: Cell::new(false),
            fresh: Cell::new(false),
            forward: RefCell::new(None),
            stall: slint::Timer::default(),
            settling: slint::Timer::default(),
            held: Cell::new(ModifiersState::empty()),
        }))
    }
}

/// One of the window's own keys, sent as the key binding in Slint that the layout could not reach sends it.
fn pressed(run: &Run, shortcut: Shortcut) {
    match shortcut {
        Shortcut::Zoom(step) => run.component().invoke_zoom(step),
        Shortcut::Switcher => run.component().global::<ui::Quick<'_>>().invoke_toggle(),
        Shortcut::Search => run.component().global::<ui::ServerSearch<'_>>().invoke_search_focus(),
    }
}

impl Hosting for Desktop {
    fn select(&mut self, selector: slint::BackendSelector) -> slint::BackendSelector {
        selector
            .with_winit_window_attributes_hook(attributes)
            .with_winit_custom_application_handler(Placing(Rc::clone(&self.0)))
    }

    fn hosted(&mut self, run: &Run) {
        *self.0.main.borrow_mut() = Some(run.component().as_weak());
        let (state, hooked) = (Rc::clone(&self.0), run.clone());
        run.window().on_winit_window_event(move |window, event| {
            if matches!(event, WindowEvent::Resized(_) | WindowEvent::Moved(_)) {
                State::settle(&state, &hooked);
            }
            match window.with_winit_window(|winit_window| state.event(&hooked, winit_window, event)) {
                Some(true) => EventResult::PreventDefault,
                Some(false) | None => EventResult::Propagate,
            }
        });
        let quit = run.clone();
        if platform::event_target::keep(move || quit.quit()).is_err() {
            report::note!(warn, "the event loop's own window could not be kept from the system's close");
        }
    }

    fn show(&mut self, run: &Run, showing: Showing) {
        match showing {
            Showing::Window => {
                self.0.in_tray.set(false);
                self.0.seen.set(Seen::default());
                self.0.fresh.set(true);
                if run.component().show().is_err() {
                    report::note!(error, "the window could not be shown");
                }
            }
            Showing::Tray => {
                self.0.keep(run);
                self.0.in_tray.set(true);
                self.0.stall.stop();
                // Wayland cannot hide a window: Slint lets go of it, and makes it again when it shows.
                if run.component().hide().is_err() {
                    report::note!(error, "the window could not be hidden");
                }
            }
        }
    }

    fn come_forward(&mut self, run: &Run, activation: Option<Activation>) {
        let mut activation = Some(activation);
        run.window().with_winit_window(|window| {
            if let Some(activation) = activation.take() {
                raise(window, activation);
            }
        });
        if let Some(activation) = activation {
            *self.0.forward.borrow_mut() = Some(activation);
        }
    }

    fn pop_out(&mut self, run: &Run, title: Option<&str>) -> bool {
        crate::pop_out::follow(run, title)
    }

    fn asked(&mut self, run: &Run) {
        let state = &self.0;
        if state.in_tray.get() || state.stall.running() || state.seen.get().stalled {
            return;
        }
        let (stalled, run) = (Rc::downgrade(state), run.clone());
        state.stall.start(slint::TimerMode::SingleShot, STALL, move || {
            if let Some(state) = stalled.upgrade() {
                state.change(&run, |seen| seen.stalled = true);
            }
        });
    }

    fn drawn(&mut self, run: &Run) {
        self.0.stall.stop();
        if self.0.seen.get().stalled {
            self.0.change(run, |seen| seen.stalled = false);
        }
    }

    fn ending(&mut self, run: &Run) {
        // A run in the tray kept its shape as it went there.
        if !self.0.in_tray.get() {
            self.0.keep(run);
        }
    }
}
