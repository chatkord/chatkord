//! The product's screens and what carries out what they ask: launched once the instance is held, updated with what
//! the window, its host and the errands say, and shown in the window after each turn.

use std::sync::Arc;
use std::time::{Duration, Instant};

use design::Appearance;
use errands::Runner;
use errands::mailbox::Inbox;
use platform::Platform;
use proto::video::Video;
use screens::{PlaceMessage, ServerMessage, Window, WindowMessage};

use crate::frames::Tally;
use crate::full_screen::FullScreen;
use crate::gpu::Gpu;
use crate::held::Held;
use crate::run::{Closing, Showing, Start};
use crate::tiles::Tiles;
use crate::typing::Throttle;
use crate::unhosted::Unhosted;
use crate::wakes::Waker;
use crate::watchdog::{self, Exit, Watch};

/// The product's screens (getting in, every server's channels, a call) and what carries out what they ask.
pub(crate) struct Product {
    window: Window,
    runner: Runner<Held>,
    inbox: Inbox,
    /// What the tray icon's name and menu show now.
    tray_menu: screens::TrayMenu,
    /// The badge the launcher's count on the app's icon shows now.
    launcher: screens::Badge,
    /// What the device is kept awake for now.
    awake: screens::Awake,
    /// Where what the window draws stood when the tray, the badge and what is kept awake were last derived.
    derived: Option<screens::Revision>,
    /// Where it stood when the window was last shown it.
    drawn: Option<screens::Revision>,
    /// The look the window was last given.
    look: Option<ui::theme::Look>,
    /// The system's appearance, which a scheme the person left to the system follows.
    appearance: Appearance,
    /// Whether the window is over the whole monitor, as asked and as its windowing system says.
    full_screen: FullScreen,
    /// The title of the screen's own window as last asked of the host, while there is one.
    out: Option<String>,
    /// When the screens were last told of the person's input.
    typed: Throttle,
    /// The frames drawn this second, for a measurement to read.
    frames: Tally,
    /// The images the window is given where it places a picture.
    tiles: Tiles,
    /// Whether the window was asked to draw since the host was last told.
    asked: bool,
    /// Whether the window was laid out again since the last frame.
    laid_out: bool,
    /// The deadline for the first picture, until it is shown.
    starting: Option<Watch>,
    /// The deadline for the process to end once the window has closed.
    exiting: Arc<Exit>,
    /// What ends the process once that deadline passes.
    end_run: fn(),
}

impl Product {
    /// The screens launched as an earlier run left them, with what the errands carry out started: what an earlier
    /// run learned is read before the first picture, on the errands' own runtime, and `screens` alone decides what
    /// is worth starting.
    pub(crate) fn launch(start: Start, gpu: &Gpu, waker: &Waker, appearance: Appearance) -> Result<Product, Unhosted> {
        let Start { platform, log, earlier, exit, at_sign_in, handover, starting, exiting, end_run, backend: _ } =
            start;
        let (mailbox, inbox) = errands::mailbox::mailbox(waker.told());
        let held = Held::new(&waker.pictured(), gpu.painting.clone(), waker.clone());
        let mut runner = Runner::new(platform.clone(), mailbox, held).map_err(|_| Unhosted::Scene)?;
        runner.warm();
        // The notes of this run, which a debug report holds.
        runner.keep_log(log, earlier);
        if let Some(exit) = exit {
            runner.mark_exit(exit);
        }
        let (window, mut todo, startup) = remembered(&runner, &platform);
        let mut window = window.folding(runner.block_on(platform::folds::kept(&platform)));
        window = window.searching(runner.block_on(platform::searches::kept(&platform)));
        runner.starts_calls(window.next_call());
        let machine = screens::Machine {
            system: platform::system::section(&platform::system::read())
                .unwrap_or_else(|_| report::Section::absent("System")),
            graphics: gpu.graphics.clone(),
        };
        window.update(WindowMessage::Machine(machine), errands::moment(Instant::now()));
        let system = platform::system::read();
        let said = screens::SystemSaid {
            name: system.name.to_string(),
            version: system.version.to_string(),
            arch: std::env::consts::ARCH.to_string(),
            os: if cfg!(windows) {
                screens::Os::Windows
            } else if cfg!(target_os = "linux") {
                screens::Os::Linux
            } else {
                screens::Os::Other
            },
        };
        window.update(WindowMessage::System(said), errands::moment(Instant::now()));
        window.update(WindowMessage::SystemAppearance(appearance), errands::moment(Instant::now()));
        let languages = WindowMessage::SystemLanguages(platform::language::preferred());
        window.update(languages, errands::moment(Instant::now()));
        let icon = startup.map(|startup| startup.tray_icon).unwrap_or_default();
        let tray = runner.show_tray(window.tray_menu(), icon);
        window.update(WindowMessage::TrayShown(tray), errands::moment(Instant::now()));
        if runner.earlier_run_ended_badly() {
            todo.extend(window.update(WindowMessage::EarlierRunEnded, errands::moment(Instant::now())));
        }
        let zone = platform::zone::local();
        window.update(WindowMessage::Zone(zone.clone()), errands::moment(Instant::now()));
        runner.keep_the_day(zone);
        if at_sign_in && startup.is_some_and(|startup| startup.starts_hidden(tray)) {
            errands::Host::hide(runner.host());
        }
        runner.find_updates(handover);
        runner.watch_session_end();
        #[cfg(unix)]
        runner.watch_terminate();
        for asked in todo {
            runner.start(asked);
        }
        let tray_menu = window.tray_menu();
        Ok(Product {
            window,
            runner,
            inbox,
            tray_menu,
            launcher: screens::Badge::default(),
            awake: screens::Awake::default(),
            derived: None,
            drawn: None,
            look: None,
            appearance,
            full_screen: FullScreen::default(),
            out: None,
            typed: Throttle::default(),
            frames: Tally::default(),
            tiles: Tiles::new(&gpu.device, &gpu.queue),
            asked: false,
            laid_out: false,
            starting,
            exiting,
            end_run,
        })
    }

    /// What the window, its host or the errands said, carried into the screens; what they ask is started.
    pub(crate) fn update(&mut self, messages: Vec<WindowMessage>) {
        for message in messages {
            for todo in self.window.update(message, errands::moment(Instant::now())) {
                self.runner.start(todo);
            }
        }
        if self.window.moved_since(&mut self.derived) {
            self.follow_outside();
        }
    }

    /// What the errands told since the last turn.
    pub(crate) fn drain(&mut self) {
        let told = self.inbox.drain();
        self.update(told);
    }

    /// Shows the tray's menu, the launcher's badge and what is kept awake as the window has them now, each told only
    /// where it changed.
    fn follow_outside(&mut self) {
        let menu = self.window.tray_menu();
        if menu != self.tray_menu {
            self.runner.update_tray(menu.clone());
            self.tray_menu = menu;
        }
        let badge = self.window.badge();
        if badge != self.launcher {
            self.runner.update_launcher(badge);
            self.launcher = badge;
        }
        let awake = self.window.awake();
        if awake != self.awake {
            self.runner.update_awake(awake, &self.window.words().phrase(words::Phrase::KeepingAwake));
            self.awake = awake;
        }
    }

    /// The look the window is to have now.
    fn look_now(&self) -> ui::theme::Look {
        look(self.window.look(), self.appearance)
    }

    /// Gives `shown` what changed since it was last given anything: the look, the screens, the pictures they place,
    /// whether the window is over the whole monitor.
    pub(crate) fn present(&mut self, shown: &ui::Shown) {
        let look = self.look_now();
        if self.look != Some(look) {
            if self.look.is_some_and(|before| before.zoom != look.zoom) {
                report::note!(info, "zoom changed", percent = look.zoom.percent());
            }
            shown.look(look);
            self.look = Some(look);
            // The room is in unzoomed pixels: a new zoom changes it with no change of the window's size.
            self.window.set_room(shown.room());
            self.asked = true;
        }
        // What the window places and the host does not hold is told to every server, once, and may move the screens.
        while self.window.moved_since(&mut self.drawn) {
            shown.show(&self.window);
            self.laid_out = true;
            self.asked = true;
            let (_, missed) = self.tiles.place(shown, self.runner.host(), true);
            self.tell_missed(&missed);
        }
        if let Some(full) = self.full_screen.want(self.window.full_screen().is_some()) {
            shown.window().set_fullscreen(full);
        }
    }

    /// Asks every server for `missed`, which the window placed and the host does not hold.
    fn tell_missed(&mut self, missed: &[proto::files::FileId]) {
        if missed.is_empty() {
            return;
        }
        let told: Vec<WindowMessage> = self
            .window
            .places()
            .iter()
            .map(|place| WindowMessage::At(place.id(), PlaceMessage::Server(ServerMessage::Missing(missed.to_vec()))))
            .collect();
        self.update(told);
    }

    /// A picture arrived in a slot a tile shows: each tile given its newest.
    pub(crate) fn pictured(&mut self, shown: &ui::Shown) {
        if self.tiles.pictured(shown, self.runner.host()) {
            self.asked = true;
        }
    }

    /// The window drew a frame, which took `cpu`: the start's deadline is met, the second's frames counted, and a
    /// tile laid out at another size is drawn at it.
    pub(crate) fn rendered(&mut self, shown: &ui::Shown, cpu: Duration) {
        if let Some(starting) = self.starting.take() {
            starting.cancel();
        }
        let laid_out = std::mem::take(&mut self.laid_out);
        if let Some(second) = self.frames.count(cpu, laid_out, Instant::now()) {
            second.note();
        }
        let (gave, missed) = self.tiles.place(shown, self.runner.host(), false);
        self.asked |= gave;
        self.tell_missed(&missed);
    }

    /// Whether the window was asked to draw since this was last asked.
    pub(crate) fn take_asked(&mut self) -> bool {
        std::mem::take(&mut self.asked)
    }

    /// Whether the window shows on the display: not minimised, covered whole or kept in the tray.
    pub(crate) fn shown(&mut self, shown: bool) {
        // A run kept in the tray has no first picture: it is started once it is hidden.
        if !shown && let Some(starting) = self.starting.take() {
            starting.cancel();
        }
        if shown != self.window.shown() {
            if shown {
                report::note!(info, "the window shows");
            } else {
                report::note!(info, "the window is hidden: its pictures are lent nothing");
            }
        }
        self.runner.host().own().show(shown);
        self.runner.host().own_camera().show(shown);
        self.update(vec![WindowMessage::Shown(shown)]);
    }

    /// The window took the keyboard's focus, or lost it.
    pub(crate) fn focused(&mut self, focused: bool) {
        self.update(vec![if focused { WindowMessage::Focused } else { WindowMessage::FocusLost }]);
    }

    /// The person used the window: told about once a second.
    pub(crate) fn typed(&mut self) {
        if self.typed.tell(Instant::now()) {
            self.update(vec![WindowMessage::Input]);
        }
    }

    /// Files are dragged over the window, or have left it.
    pub(crate) fn files_hovered(&mut self, hovered: bool) {
        self.update(vec![WindowMessage::FilesHovered(hovered)]);
    }

    /// A file let go over the window.
    pub(crate) fn file_dropped(&mut self, path: std::path::PathBuf) {
        self.update(vec![WindowMessage::FilesDropped(vec![path])]);
    }

    /// The window gives its frame `room` now, which the screens fold within.
    pub(crate) fn room(&mut self, room: screens::frame::Room) {
        self.window.set_room(room);
    }

    /// The system's appearance changed.
    pub(crate) fn appearance(&mut self, appearance: Appearance) {
        self.appearance = appearance;
        self.window.update(WindowMessage::SystemAppearance(appearance), errands::moment(Instant::now()));
    }

    /// The window was minimised: where the person chose it, it goes to the tray.
    pub(crate) fn minimised(&mut self) {
        self.update(vec![WindowMessage::Minimised]);
    }

    /// The windowing system says whether the window is over the whole monitor now; where it gave a full screen back
    /// by itself, the screens leave it.
    pub(crate) fn over_monitor(&mut self, over: bool) {
        if !self.full_screen.over(over) {
            return;
        }
        if let Some(full) = self.window.full_screen() {
            let leave = PlaceMessage::Call(screens::CallMessage::LeaveFullScreen);
            self.update(vec![WindowMessage::At(full.place, leave)]);
        }
    }

    /// The person or the system asked to close the window: whether it closes now. One kept open closes later, when
    /// [`Product::closing`] says so.
    pub(crate) fn close_asked(&mut self) -> Closing {
        self.update(vec![WindowMessage::CloseAsked]);
        self.closing()
    }

    /// Whether the window is to close now.
    pub(crate) fn closing(&self) -> Closing {
        self.runner.host().closing()
    }

    /// Whether the window is to show or the run to be kept in the tray.
    pub(crate) fn showing(&self) -> Showing {
        self.runner.host().showing()
    }

    /// A later launch asked the window to come forward, whether it was shown or kept in the tray.
    pub(crate) fn forwarded(&self) {
        errands::Host::show(self.runner.host());
    }

    /// The window closed: the connections part within their own bounds, and what follows (threads that do not end)
    /// is held to the exit's deadline.
    pub(crate) fn closed(&mut self) {
        self.exiting.arm(watchdog::EXIT_WITHIN, self.end_run);
        self.runner.part();
    }

    /// The title of the window of its own the screens want beside the main one, while they want one: a watched
    /// screen's.
    fn out_now(&self) -> Option<String> {
        let out = self.window.pop_out()?;
        let name = out.screen.name.to_string();
        let sentence = match out.screen.video {
            Video::Screen => words::Sentence::ScreenOf(name),
            Video::Camera => words::Sentence::CameraOf(name),
        };
        // The system draws the title, so it gets no marks our shaping hides.
        Some(self.window.words().said(&sentence))
    }

    /// The screen's own window wanted now, when that changed since it was last asked: its title, or none to close it.
    pub(crate) fn out_changed(&mut self) -> Option<Option<String>> {
        let out = self.out_now();
        (out != self.out).then(|| {
            self.out.clone_from(&out);
            out
        })
    }

    /// The person or the system asked to close the screen's own window, or it could not be opened. The title last
    /// asked is kept, so the window the screens no longer want once it is back in its call is hidden.
    pub(crate) fn out_closed(&mut self) {
        if let Some(out) = self.window.pop_out() {
            let back = PlaceMessage::Call(screens::CallMessage::PopIn);
            self.update(vec![WindowMessage::At(out.place.id(), back)]);
        }
    }
}

/// The look of a window `chosen` by the person on a system of `appearance`: the scheme the person chose, else the
/// system's, and the motion the system asks for unless the person chose their own.
fn look(chosen: choices::Look, appearance: Appearance) -> ui::theme::Look {
    ui::theme::Look {
        scheme: chosen.theme.resolve(appearance),
        zoom: chosen.zoom,
        motion: chosen.motion.resolve(appearance.motion),
    }
}

/// The screens launched from what `platform` keeps, each choice as the person left it, what they ask first, and how
/// the person chose the window to start.
fn remembered(runner: &Runner<Held>, platform: &Platform) -> (Window, Vec<screens::Ask>, Option<choices::Startup>) {
    let rows = runner.block_on(platform::state::servers(platform));
    let open = runner.block_on(platform::state::opened(platform));
    let (mut window, todo) = Window::launch(errands::opened_at(rows), open.as_ref(), Instant::now());
    window.set_input(platform::input::primary());
    let chosen = runner.block_on(platform::voice::choice(platform));
    let share = runner.block_on(platform::share::quality(platform));
    let look = runner.block_on(platform::look::look(platform));
    let volumes = runner.block_on(platform::volume::kept(platform));
    let startup = runner.block_on(platform::startup::startup(platform));
    let camera = runner.block_on(platform::camera::settings(platform));
    let window = window.remembering(
        choices::Remembered {
            microphone: chosen.microphone,
            speaker: chosen.speaker,
            next_call: choices::State { mic_muted: chosen.muted, deafened: chosen.deafened },
            share,
            look,
            event_sounds: chosen.event_sounds,
            message_sounds: chosen.message_sounds,
            popups: chosen.popups,
            processing: chosen.processing,
            startup,
            camera,
            language: runner.block_on(platform::language::chosen(platform)).map(choices::LanguageTag::from),
            auto_update: runner.block_on(platform::auto_update::auto_update(platform)),
            emoji: runner.block_on(platform::emoji::picks(platform)),
            rail: runner.block_on(platform::rail::kept(platform)),
        },
        volumes,
    );
    (window, todo, startup)
}

#[cfg(test)]
mod tests {
    use super::look;
    use design::{Appearance, MotionPreference, Preference, Scheme, Zoom};

    #[test]
    fn the_system_says_the_motion_and_the_person_the_scheme_and_the_zoom() {
        let zoom = Zoom::of_percent(150).unwrap();
        let chosen = choices::Look { theme: Preference::Dark, zoom, ..choices::Look::default() };
        let light = |motion| Appearance { scheme: Some(Scheme::Light), motion };
        let reduced = look(chosen, light(MotionPreference::Reduced));
        assert_eq!((reduced.scheme, reduced.motion, reduced.zoom), (Scheme::Dark, MotionPreference::Reduced, zoom));
        assert_eq!(look(chosen, light(MotionPreference::Full)).motion, MotionPreference::Full);
        let own = choices::Look { motion: choices::Motion::Own(MotionPreference::Reduced), ..chosen };
        assert_eq!(look(own, light(MotionPreference::Full)).motion, MotionPreference::Reduced);
        let full = choices::Look { motion: choices::Motion::Own(MotionPreference::Full), ..chosen };
        assert_eq!(look(full, light(MotionPreference::Reduced)).motion, MotionPreference::Full);
        let left_to_the_system = choices::Look { theme: Preference::System, ..chosen };
        assert_eq!(look(left_to_the_system, light(MotionPreference::Full)).scheme, Scheme::Light);
    }
}
