#![deny(unsafe_code)]
// A released window opens no console beside it on Windows; a debug build keeps one for its log lines.
#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]
//! The Chatkord window on Linux and Windows: getting in, every server's voice channels and a call, run by `app` on
//! Slint's winit backend, with the desktop's own tray, window place and file drop. The token it is given is kept in
//! the system keyring.

use std::ffi::OsString;
use std::process::ExitCode;
use std::sync::Arc;

use platform::Platform;

mod hosting;
mod keys;
mod pop_out;
mod shape;

/// What a launch was asked to do.
#[derive(Debug, PartialEq, Eq)]
enum Run {
    /// Open the window.
    Window,
    /// Open as the desktop starts it at sign-in: in the tray, where that is chosen.
    AtSignIn,
    /// Take away all this device keeps for Chatkord: an uninstall's clean slate.
    Forget,
    /// Run the command line these words name, and no window.
    #[cfg(target_os = "linux")]
    CommandLine(Vec<OsString>),
}

/// The launch's arguments: none, or exactly `--forget` or `--autostart`; on Linux any other words are the command
/// line's, and elsewhere no launch.
fn run_from(args: impl Iterator<Item = OsString>) -> Option<Run> {
    let args: Vec<OsString> = args.collect();
    match args.as_slice() {
        [] => Some(Run::Window),
        [one] if one == "--forget" => Some(Run::Forget),
        [one] if one == platform::startup::AUTOSTART_ARGUMENT => Some(Run::AtSignIn),
        #[cfg(target_os = "linux")]
        _ => Some(Run::CommandLine(args)),
        #[cfg(not(target_os = "linux"))]
        _ => None,
    }
}

/// Why `--forget` left something in place.
#[derive(Debug, report::Public)]
enum Unforgotten {
    Running,
    Refused,
}

impl std::fmt::Display for Unforgotten {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let product = channel::THIS.product;
        match self {
            Unforgotten::Running => write!(f, "{product} is running, so nothing was removed."),
            Unforgotten::Refused => write!(f, "{product} could not remove everything it keeps on this device."),
        }
    }
}

/// A setup an earlier update kept is still open while it ends, so it is removed on a thread of its own, retrying.
#[cfg(windows)]
fn sweep_setup() {
    const PAUSE: std::time::Duration = std::time::Duration::from_secs(1);
    const MOST: u32 = 30;
    let sweeping = std::thread::Builder::new().name("sweep-setup".into()).spawn(|| {
        if update::sweep(PAUSE, MOST).is_err() {
            report::note!(warn, "the setup an earlier update kept was not removed");
        }
    });
    if sweeping.is_err() {
        report::note!(warn, "the setup an earlier update kept was not looked for");
    }
}

/// Takes away the tokens, cache and folder, refused while a window runs.
fn forget(platform: &Platform) -> Result<(), Unforgotten> {
    match platform::instance::claim(platform, None) {
        Ok(Some(held)) => platform::forget::everything(platform, held).map_err(|_| Unforgotten::Refused),
        Ok(None) => Ok(()),
        Err(_) => Err(Unforgotten::Running),
    }
}

fn main() -> ExitCode {
    // The AppImage runtime leaves descriptors open that a package started after an update would inherit.
    #[cfg(target_os = "linux")]
    platform::descriptors::children_inherit_nothing();
    let args: Vec<OsString> = std::env::args_os().skip(1).collect();
    if let Some(helped) = picture::run_hidden(&args).or_else(|| media::run_hidden(&args)) {
        return helped;
    }
    // The command line's watch and share open Vulkan devices too; where no state folder is named, a launch asks the
    // address again. Naming it reads the environment and starts no thread.
    let platform = Platform::system();
    #[expect(unsafe_code, reason = "the loader reads which drivers to load from the environment alone")]
    // SAFETY: no other thread exists: main has started none, and nothing before this line starts one.
    let drivers = platform.folder().map(|state| unsafe { picture::leave_out_sleeping(&state) });
    #[expect(unsafe_code, reason = "libva reads which VA-API drivers to try first from the environment alone")]
    // SAFETY: still no other thread exists.
    let va_drivers = unsafe { media::order_va_drivers(platform.folder().as_deref()) };
    #[expect(unsafe_code, reason = "the desktop's launch token is spent by this run, not handed to the ones it starts")]
    // SAFETY: still no other thread exists.
    let launched = unsafe { platform::activation::Activation::take_from_env() };
    let run = run_from(args.into_iter());
    #[cfg(target_os = "linux")]
    if let Some(Run::CommandLine(args)) = run {
        return cli::main(args.into_iter());
    }
    let log = app::logging::start();
    if let Some(drivers) = drivers {
        drivers.note();
    }
    va_drivers.note();
    // The operating system's credential store; without one the session token is neither read nor
    // kept, so a saved sign-in is never offered and the next run has to type a password again.
    platform::keyring::use_system();
    let Some(run) = run else {
        report::note!(error, "usage: chatkord [--forget | --autostart]");
        return ExitCode::from(2);
    };
    if run == Run::Forget {
        // The uninstaller reads the exit code.
        return match forget(&platform) {
            Ok(()) => ExitCode::SUCCESS,
            Err(why) => {
                report::note!(error, "the data was not forgotten", why = why);
                ExitCode::FAILURE
            }
        };
    }
    // A run that shows no first picture in time says so and ends, with the window's first frame as the end of the wait.
    let starting =
        app::watchdog::start(app::watchdog::START_WITHIN, || alert_start(words::failure::Start::TooSlow), end_run);
    // One window per person on this device: a later launch asks this one to come forward and ends. Held until
    // the process ends.
    let mut earlier = None;
    let mut end = None;
    // Held to the end of the process, as the instance is.
    let mut _crashes = None;
    let started = std::time::SystemTime::now();
    let mut instance = match platform::instance::claim(&platform, launched.as_ref()) {
        Ok(held) => {
            match platform::logs::open(&platform, started, std::process::id()) {
                Ok(opened) => {
                    _crashes = app::logging::keep_this_run(opened.log, opened.end.clone());
                    earlier = opened.earlier;
                    end = Some(opened.end);
                }
                Err(_) => report::note!(warn, "this run's log could not be kept"),
            }
            held
        }
        Err(platform::instance::Elsewhere::Told) => {
            report::note!(info, "Chatkord is already running; its window was asked to come forward");
            return ExitCode::SUCCESS;
        }
        Err(platform::instance::Elsewhere::Silent) => {
            report::note!(warn, "Chatkord is already running");
            return ExitCode::FAILURE;
        }
        Err(platform::instance::Elsewhere::Unanswered) => {
            report::note!(warn, "Chatkord is already running, and its window did not answer");
            return ExitCode::FAILURE;
        }
    };
    // The run that holds the window takes away what a killed one left half written.
    let swept = platform::partial::swept(&platform, started);
    if swept > 0 {
        report::note!(info, "a killed run's partial files were taken away", files = swept);
    }
    #[cfg(windows)]
    sweep_setup();
    if platform::launcher::keep(&platform).is_err() {
        report::note!(warn, "the launcher was not told which program this window is");
    }
    let (waker, wakes) = app::wakes();
    if let Some(held) = &mut instance
        && held.answer(move |activation, reply| waker.forward(activation, Some(reply))).is_err()
    {
        report::note!(warn, "a later launch cannot reach this window");
    }
    // The package a restart starts, once this run has let its window go.
    let handover = errands::Handover::default();
    let exiting = Arc::<app::watchdog::Exit>::default();
    let start = app::Start {
        platform: platform.clone(),
        log,
        earlier,
        end,
        at_sign_in: run == Run::AtSignIn,
        handover: handover.clone(),
        starting,
        exiting: Arc::clone(&exiting),
        end_run,
        backend: "winit",
    };
    let outcome = app::run(start, wakes, Box::new(hosting::Desktop::new(platform)));
    match (handover.take(), instance) {
        // The new run claims the window this one held; started while it is held, it would knock here and end.
        (Some(next), held) => {
            let start = || {
                if let Err(why) = next.start() {
                    report::note!(warn, "the updated Chatkord did not start", why = why);
                }
            };
            match held {
                Some(held) => held.hand_over(start),
                None => start(),
            }
        }
        (None, held) => drop(held),
    }
    match outcome {
        Ok(()) => ExitCode::SUCCESS,
        Err(app::Failure::Unhosted(why)) => {
            // Its sentence waits for the person, however long they take to read it.
            exiting.disarm();
            unhosted(why)
        }
        Err(app::Failure::Loop(_)) => failed(),
    }
}

/// The window could not be hosted: said in the log for the operator and in one sentence for the person, and the run
/// ends in failure.
fn unhosted(why: app::Unhosted) -> ExitCode {
    report::operator!(error, "the window could not be hosted", why = why);
    alert_start(why.start());
    ExitCode::from(2)
}

/// Tells the person in one plain sentence, in their language, why the run cannot start.
fn alert_start(failed: words::failure::Start) {
    let words = words::Words::new(words::Language::negotiate(&platform::language::preferred()));
    let body = words.said(&words::Sentence::Phrase(words::failure::start(failed)));
    platform::alert::fatal(channel::THIS.product, &body);
}

/// Ends the process now, in failure: what a deadline does once its time has passed, with nothing left that could end
/// it any better.
#[expect(clippy::exit, reason = "a deadline passed with the run stuck: nothing is left to unwind")]
fn end_run() {
    std::process::exit(1);
}

/// The window's loop could not run: said, and the run ends in failure.
fn failed() -> ExitCode {
    // The loop's error is the windowing system's own text; only that the loop failed is kept.
    report::note!(error, "the window's loop could not run");
    ExitCode::FAILURE
}

#[cfg(test)]
mod tests {
    use super::{Run, run_from};
    use std::ffi::OsString;

    fn run(args: &[&str]) -> Option<Run> {
        run_from(args.iter().map(OsString::from))
    }

    #[test]
    fn a_launch_opens_the_window_or_forgets() {
        assert_eq!(run(&[]), Some(Run::Window));
        assert_eq!(run(&["--forget"]), Some(Run::Forget));
        assert_eq!(run(&["--autostart"]), Some(Run::AtSignIn));
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn on_linux_any_other_words_are_the_command_line() {
        for words in [
            &["register", "example.invalid", "ada"][..],
            &["member", "list", "example.invalid", "ada"],
            &["--forget", "--forget"],
            &["--quit"],
            &["https://example.invalid/join#code"],
        ] {
            let args = words.iter().map(OsString::from).collect();
            assert_eq!(run(words), Some(Run::CommandLine(args)), "{words:?}");
        }
    }

    #[cfg(not(target_os = "linux"))]
    #[test]
    fn elsewhere_any_other_words_are_refused() {
        assert_eq!(run(&["--forget", "--forget"]), None);
        assert_eq!(run(&["--quit"]), None);
        assert_eq!(run(&["https://example.invalid/join#code"]), None);
        assert_eq!(run(&["register", "example.invalid", "ada"]), None);
    }
}
