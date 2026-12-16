//! A run on Slint's loop: the window made on the GPU chosen here, what its host, the window and other threads say
//! queued and carried into the product one turn at a time, and what the product then wants of its host's windows.
//!
//! Everything reaches the product through one queue, emptied on the loop's thread (by a timer for what that thread said,
//! by one task on Slint's executor for other threads), so nothing Slint or a host calls synchronously ever finds the
//! product already in use.

use std::cell::{OnceCell, RefCell};
use std::collections::VecDeque;
use std::path::PathBuf;
use std::rc::{Rc, Weak};
use std::sync::Arc;
use std::time::{Duration, Instant};

use platform::activation::Activation;
use screens::WindowMessage;
use slint::ComponentHandle;

use crate::gpu::Gpu;
use crate::product::Product;
use crate::unhosted::{Failure, Unhosted};
use crate::wakes::{Wakes, Woke};
use crate::watchdog::{Exit, Watch};

/// Whether the main window shows or the run is kept in the tray with no window.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Showing {
    /// In the main window.
    #[default]
    Window,
    /// In the tray: the window is gone, the run goes on.
    Tray,
}

/// Whether the main window closes now.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Closing {
    /// It closes, and the run ends.
    Now,
    /// It stays open.
    #[default]
    Stay,
}

/// What a run starts from, once the host holds this device's one instance.
pub struct Start {
    /// The folders the run keeps its state in.
    pub platform: platform::Platform,
    /// The ring of this run's notes, which a debug report holds.
    pub log: report::Ring,
    /// The earlier run's log, where one was kept.
    pub earlier: Option<platform::logs::Earlier>,
    /// Where this run says it closed.
    pub end: Option<platform::logs::EndMark>,
    /// The desktop started this run at sign-in, where it may start in the tray.
    pub at_sign_in: bool,
    /// Where an update leaves the package a restart starts.
    pub handover: errands::Handover,
    /// The deadline for the first picture, which the first frame drawn or a start into the tray meets.
    pub starting: Option<Watch>,
    /// The deadline for the process to end once the window has closed.
    pub exiting: Arc<Exit>,
    /// What ends the process once that deadline passes.
    pub end_run: fn(),
    /// The Slint backend the host's windowing system is reached through: "winit" on the desktop.
    pub backend: &'static str,
}

/// What a host does with its own windows, which a run asks of it: the desktop's tray, its pop-out and what its
/// windowing system says. Each call is made on the loop's thread, between the product's turns.
pub trait Hosting {
    /// Adds what the host's backend needs to Slint's selection, before any window is made.
    fn select(&mut self, selector: slint::BackendSelector) -> slint::BackendSelector;
    /// Once, after the window is made and before the loop runs: where the host hooks its windowing system's events
    /// onto it.
    fn hosted(&mut self, run: &Run);
    /// The main window is to show, or to go with the run kept in the tray.
    fn show(&mut self, run: &Run, showing: Showing);
    /// The shown window is to come forward, with the desktop's token to take the focus where it gave one.
    fn come_forward(&mut self, run: &Run, activation: Option<Activation>);
    /// A watched screen wants a window of its own with this title, or none any more; false where it could not be
    /// opened.
    fn pop_out(&mut self, run: &Run, title: Option<&str>) -> bool;
    /// The main window was asked to draw a frame.
    fn asked(&mut self, run: &Run);
    /// The main window drew a frame.
    fn drawn(&mut self, run: &Run);
    /// The run ends, its window still made: what outlives the run is kept now.
    fn ending(&mut self, run: &Run);
}

/// What the window, its host or the loop's own thread said, waiting for the product's next turn.
enum Input {
    Message(WindowMessage),
    Woke(Woke),
    Shown(bool),
    Focused(bool),
    Typed,
    FilesHovered(bool),
    FileDropped(PathBuf),
    Room(screens::frame::Room),
    OverMonitor(bool),
    Minimised,
    OutClosed,
    CloseAsked,
    Quit,
    Rendered(Duration),
}

/// What the loop's own thread said, waiting for the product's next turn, and the timer that gives the turn.
struct Queue {
    inputs: RefCell<VecDeque<Input>>,
    // Not the loop's channel: its wake is a message Windows ranks above painting, and a scroll told at each step of its
    // animation woke the loop again before it drew, so no frame came until the scroll ended.
    turn: slint::Timer,
    /// The run the turn is given to, once it is made.
    run: OnceCell<Weak<Shared>>,
}

impl Queue {
    fn push(&self, input: Input) {
        self.inputs.borrow_mut().push_back(input);
        if !self.turn.running()
            && let Some(run) = self.run.get().cloned()
        {
            self.turn.start(slint::TimerMode::SingleShot, Duration::ZERO, move || {
                if let Some(shared) = run.upgrade() {
                    Run(shared).pump();
                }
            });
        }
    }

    fn pop(&self) -> Option<Input> {
        self.inputs.borrow_mut().pop_front()
    }
}

/// The product and what the host does with its windows, borrowed for one turn at a time.
struct Inner {
    product: Product,
    hosting: Box<dyn Hosting>,
    /// Whether the main window shows or the run is kept in the tray, as the host was last asked.
    showing: Showing,
    /// The desktop's token handed over while in the tray, for the window that shows next.
    activation: Option<Activation>,
    /// Why the run cannot go on, once it cannot.
    failed: Option<Unhosted>,
    /// The run has ended: nothing more is carried in.
    ended: bool,
}

struct Shared {
    shown: ui::Shown,
    queue: Rc<Queue>,
    inner: RefCell<Option<Inner>>,
}

/// A run on the loop's thread: what a host tells it, and the window it is shown in.
#[derive(Clone)]
pub struct Run(Rc<Shared>);

impl Run {
    /// The main window.
    pub fn window(&self) -> &slint::Window {
        self.0.shown.window()
    }

    /// The main window's component.
    pub fn component(&self) -> &ui::AppWindow {
        self.0.shown.component()
    }

    /// A watched screen's own window, which the host shows while the product wants it.
    pub fn pop_out(&self) -> &ui::PopOutWindow {
        self.0.shown.pop_out()
    }

    /// Whether the main window shows on the display: not minimised, covered whole or kept in the tray.
    pub fn shown(&self, shown: bool) {
        self.0.queue.push(Input::Shown(shown));
    }

    /// The main window took the keyboard's focus, or lost it.
    pub fn focused(&self, focused: bool) {
        self.0.queue.push(Input::Focused(focused));
    }

    /// The person used the window: a key, a click, a wheel turn, a pointer move or a touch.
    pub fn typed(&self) {
        self.0.queue.push(Input::Typed);
    }

    /// Files are dragged over the window, or have left it.
    pub fn files_hovered(&self, hovered: bool) {
        self.0.queue.push(Input::FilesHovered(hovered));
    }

    /// A file let go over the window.
    pub fn file_dropped(&self, path: PathBuf) {
        self.0.queue.push(Input::FileDropped(path));
    }

    /// Whether the window is over the whole monitor now, as its windowing system says after each resize: what tells
    /// a full screen the system gave back by itself.
    pub fn over_monitor(&self, over: bool) {
        self.0.queue.push(Input::OverMonitor(over));
    }

    /// The main window was minimised, by the person or the system.
    pub fn minimised(&self) {
        self.0.queue.push(Input::Minimised);
    }

    /// The person or the system closed the screen's own window.
    pub fn out_closed(&self) {
        self.0.queue.push(Input::OutClosed);
    }

    /// The system ended the loop's own window, which no person sees: the run ends as a quit does.
    pub fn quit(&self) {
        self.0.queue.push(Input::Quit);
    }

    /// Gives the product everything queued, one turn, unless a turn is under way, which takes it instead.
    fn pump(&self) {
        let Ok(mut inner) = self.0.inner.try_borrow_mut() else { return };
        let Some(inner) = inner.as_mut().filter(|inner| !inner.ended) else {
            self.0.queue.inputs.borrow_mut().clear();
            return;
        };
        loop {
            while let Some(input) = self.0.queue.pop() {
                inner.take(self, input);
                if inner.ended {
                    return;
                }
            }
            inner.after(self);
            if inner.ended || self.0.queue.inputs.borrow().is_empty() {
                return;
            }
        }
    }
}

impl Inner {
    /// One thing said, carried into the product.
    fn take(&mut self, run: &Run, input: Input) {
        let product = &mut self.product;
        match input {
            Input::Message(message) => product.update(vec![message]),
            Input::Woke(Woke::Told) => product.drain(),
            Input::Woke(Woke::Pictured) => product.pictured(&run.0.shown),
            Input::Woke(Woke::Forward(activation, reply)) => {
                self.forward(run, activation);
                // The later launch that knocked is told once it was handled: it waits for that, and a window the
                // loop cannot reach never says it.
                if let Some(reply) = reply {
                    reply.done();
                }
            }
            Input::Woke(Woke::Appearance(appearance)) => product.appearance(appearance),
            Input::Woke(Woke::Lost) => self.fail(run, Unhosted::DeviceLost),
            Input::Shown(shown) => product.shown(shown),
            Input::Focused(focused) => product.focused(focused),
            Input::Typed => product.typed(),
            Input::FilesHovered(hovered) => product.files_hovered(hovered),
            Input::FileDropped(path) => product.file_dropped(path),
            Input::Room(room) => product.room(room),
            Input::OverMonitor(over) => product.over_monitor(over),
            Input::Minimised => product.minimised(),
            Input::OutClosed => product.out_closed(),
            Input::CloseAsked => {
                if product.close_asked() == Closing::Now {
                    self.end(run);
                }
            }
            Input::Quit => self.end(run),
            Input::Rendered(cpu) => {
                product.rendered(&run.0.shown, cpu);
                self.hosting.drawn(run);
            }
        }
    }

    /// A later launch's or a popup click's ask to come forward: a window kept in the tray shows, with the token
    /// handed to it; a shown one is raised.
    fn forward(&mut self, run: &Run, activation: Option<Activation>) {
        match self.showing {
            Showing::Tray => {
                self.activation = activation;
                self.product.forwarded();
            }
            Showing::Window => self.hosting.come_forward(run, activation),
        }
    }

    /// After a turn: the run ends if the product said quit; the window follows where the product wants it, what it
    /// shows, and its own window for a watched screen.
    fn after(&mut self, run: &Run) {
        if self.product.closing() == Closing::Now {
            return self.end(run);
        }
        self.follow_showing(run);
        self.product.present(&run.0.shown);
        if let Some(out) = self.product.out_changed()
            && !self.hosting.pop_out(run, out.as_deref())
        {
            report::note!(error, "the screen's own window could not be made");
            self.product.out_closed();
        }
        if self.product.take_asked() {
            // Asked even where nothing Slint draws changed, so a frame that does not come says the window is hidden.
            run.window().request_redraw();
            self.hosting.asked(run);
        }
    }

    /// Shows the main window or keeps the run in the tray, as the product wants now.
    fn follow_showing(&mut self, run: &Run) {
        let showing = self.product.showing();
        if showing == self.showing {
            return;
        }
        self.showing = showing;
        self.hosting.show(run, showing);
        match showing {
            Showing::Tray => self.product.shown(false),
            Showing::Window => {
                self.product.shown(true);
                if let Some(activation) = self.activation.take() {
                    self.hosting.come_forward(run, Some(activation));
                }
            }
        }
    }

    /// Ends the run because its window cannot be hosted: the reason is kept for [`run`] to return.
    fn fail(&mut self, run: &Run, why: Unhosted) {
        report::note!(error, "cannot host", why = why);
        self.failed.get_or_insert(why);
        self.end(run);
    }

    /// The run ends, once, however it ended: what outlives it kept, its connections parting, the loop let go. Nothing
    /// is drawn from here: what closing tells the screens is not shown as something that happened to the person.
    fn end(&mut self, run: &Run) {
        if std::mem::replace(&mut self.ended, true) {
            return;
        }
        self.hosting.ending(run);
        self.product.closed();
        // An error here is a loop that already ended, which is what was asked.
        let _ = slint::quit_event_loop();
    }
}

/// Runs the product in a window `hosting` hosts, from `start`, until its window closes or it cannot go on; `wakes` is
/// what other threads tell the loop through, made before so the host could wire a later launch to it.
pub fn run(start: Start, wakes: Wakes, mut hosting: Box<dyn Hosting>) -> Result<(), Failure> {
    let Wakes { waker, received } = wakes;
    let lost = waker.clone();
    let gpu = Gpu::made(move || lost.send(Woke::Lost))?;
    gpu.select(start.backend, |selector| hosting.select(selector))?;
    // The typefaces every screen is drawn in, and the emoji: bundled, so a screen looks the same on every system.
    ui::fonts::install();
    let queue = Rc::new(Queue { inputs: RefCell::default(), turn: slint::Timer::default(), run: OnceCell::new() });
    let send: ui::Send = {
        let queue = Rc::clone(&queue);
        Rc::new(move |message| queue.push(Input::Message(message)))
    };
    // Slint's error is its own text: only that no window was made is kept.
    let shown = ui::Shown::new(&send).map_err(|_| Unhosted::NoWindow)?;
    shown.component().set_product(channel::THIS.product.into());
    let appearance = platform::appearance::read();
    let watch = {
        let waker = waker.clone();
        platform::appearance::watch(move |changed| waker.send(Woke::Appearance(changed)))
    };
    let product = Product::launch(start, &gpu, &waker, appearance)?;
    let shared = Rc::new(Shared { shown, queue, inner: RefCell::new(None) });
    let _ = shared.queue.run.set(Rc::downgrade(&shared));
    let run = Run(Rc::clone(&shared));
    hook(&run);
    hosting.hosted(&run);
    run.0.queue.push(Input::Room(run.0.shown.room()));
    let mut inner = Inner { product, hosting, showing: Showing::Window, activation: None, failed: None, ended: false };
    // Made hidden, shown once the run knows whether it starts in the tray.
    match inner.product.showing() {
        Showing::Tray => {
            inner.showing = Showing::Tray;
            inner.product.shown(false);
        }
        Showing::Window => inner.hosting.show(&run, Showing::Window),
    }
    *shared.inner.borrow_mut() = Some(inner);
    let task = {
        let run = run.clone();
        slint::spawn_local(async move {
            while let Ok(woke) = received.recv().await {
                take(&run, woke);
                while let Ok(more) = received.try_recv() {
                    take(&run, more);
                }
                run.pump();
            }
        })
    };
    if task.is_err() {
        report::note!(error, "the loop takes no task, so nothing another thread says reaches the window");
    }
    run.pump();
    let ran = slint::run_event_loop_until_quit();
    // A desktop whose session ends closes its display under the loop, which then ends in an error with the run still
    // going: it is ended all the same, so its calls are left rather than dropped.
    if ran.is_err() {
        report::note!(warn, "the window's display went away; leaving every server");
    }
    let inner = shared.inner.borrow_mut().take();
    let failed = inner.and_then(|mut inner| {
        inner.end(&run);
        inner.failed
    });
    drop(watch);
    drop(gpu);
    match (ran, failed) {
        (_, Some(why)) => Err(Failure::Unhosted(why)),
        (Err(why), None) => Err(Failure::Loop(why)),
        (Ok(()), None) => Ok(()),
    }
}

/// What another thread said, queued for the product's next turn.
fn take(run: &Run, woke: Woke) {
    run.0.queue.inputs.borrow_mut().push_back(Input::Woke(woke));
}

/// What the window itself says, queued: the room it gives its frame, a close asked of it or of the screen's own window,
/// and each frame drawn with what it took.
fn hook(run: &Run) {
    let queue = Rc::clone(&run.0.queue);
    run.0.shown.on_room(move |room| queue.push(Input::Room(room)));
    let queue = Rc::clone(&run.0.queue);
    run.window().on_close_requested(move || {
        // Decided on the product's next turn, which ends the run or keeps it in the tray.
        queue.push(Input::CloseAsked);
        slint::CloseRequestResponse::KeepWindowShown
    });
    let queue = Rc::clone(&run.0.queue);
    run.pop_out().window().on_close_requested(move || {
        // The screen goes back into its call on the product's next turn, which then hides this window.
        queue.push(Input::OutClosed);
        slint::CloseRequestResponse::KeepWindowShown
    });
    let queue = Rc::clone(&run.0.queue);
    let mut began: Option<Instant> = None;
    let notified = run.window().set_rendering_notifier(move |state, _| match state {
        slint::RenderingState::BeforeRendering => began = Some(Instant::now()),
        slint::RenderingState::AfterRendering => {
            let cpu = began.take().map_or(Duration::ZERO, |began| began.elapsed());
            queue.push(Input::Rendered(cpu));
        }
        _ => {}
    });
    if notified.is_err() {
        report::note!(warn, "the window says nothing of its frames, so none is counted");
    }
}
