//! How a run's end is told by the run after it, each ending a real child run: the test binary run again, started as
//! the desktop starts, that closes, panics, faults, aborts or is killed.

use platform::logs::{Crash, Ended};

unsafe extern "C" {
    /// The C runtime's `abort`, which this binary shares with the engine's C++ (one static runtime on Windows).
    safe fn abort() -> !;
}

/// What a child run does, by its word in [`CHILD`]: the test binary run again, as the desktop starts.
#[derive(Clone, Copy, Debug)]
enum Ending {
    Closes,
    Panics,
    Faults,
    Aborts,
    Waits,
}

/// The variable a child run reads its ending from, and the one naming the folder it keeps its log in.
const CHILD: &str = "CHATKORD_TEST_RUN_ENDS";
const CHILD_LOGS: &str = "CHATKORD_TEST_RUN_LOGS";
/// What a child that waits says once its run is watched.
const READY: &str = "the child run is watched";

impl Ending {
    const ALL: [Ending; 5] = [Ending::Closes, Ending::Panics, Ending::Faults, Ending::Aborts, Ending::Waits];

    fn word(self) -> String {
        format!("{self:?}")
    }
}

/// Starts as the desktop does (logging, this run's log and its crash watch) and ends as `ending` says.
#[expect(clippy::exit, reason = "a child run ends its process as the desktop's does, never returning to the harness")]
fn child(folder: &std::path::Path, ending: Ending) -> ! {
    let _ring = app::logging::start();
    let platform = platform::Platform::default().logs_in(folder.to_path_buf());
    let opened = platform::logs::open(&platform, std::time::SystemTime::now(), std::process::id()).unwrap();
    let _watch = app::logging::keep_this_run(opened.log, opened.end.clone()).expect("the crash watch");
    match ending {
        Ending::Closes => opened.end.closed(),
        Ending::Panics => panic!("a child run panics"),
        Ending::Faults => {
            // Not the null pointer itself, which a debug build's check turns into a panic.
            let unmapped = std::ptr::without_provenance_mut::<u8>(16);
            // SAFETY: none, on purpose: the write to the never-mapped first page faults, and the child ends with it.
            unsafe { unmapped.write_volatile(1) };
        }
        Ending::Aborts => abort(),
        Ending::Waits => {
            #[expect(clippy::print_stdout, reason = "the parent reads on the child's stdout that it is watched")]
            {
                println!("{READY}");
            }
            std::thread::sleep(std::time::Duration::from_secs(60));
        }
    }
    std::process::exit(0)
}

/// How a child run of `test` that ends as `ending` is told by the run after it; in the child, that run.
fn ended_after(test: &str, ending: Ending) -> Option<Ended> {
    use std::io::BufRead;
    if let Ok(word) = std::env::var(CHILD) {
        let ending = Ending::ALL.into_iter().find(|ending| ending.word() == word).expect("a child's ending");
        child(std::path::Path::new(&std::env::var_os(CHILD_LOGS).expect("a child's folder")), ending);
    }
    let folder = tier::Scratch::new(test);
    let mut run = std::process::Command::new(std::env::current_exe().unwrap())
        .args([&format!("run_end::{test}"), "--exact", "--nocapture"])
        .env(CHILD, ending.word())
        .env(CHILD_LOGS, &*folder)
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::null())
        .spawn()
        .unwrap();
    let said = std::io::BufReader::new(run.stdout.take().unwrap());
    if let Ending::Waits = ending {
        assert!(said.lines().map_while(Result::ok).any(|line| line == READY), "the child never said it was watched");
        run.kill().unwrap();
    } else {
        // Read to its end: a pipe closed early would fail the child's first line and end it before its run.
        said.lines().for_each(drop);
    }
    let status = run.wait().unwrap();
    assert_eq!(status.success(), matches!(ending, Ending::Closes), "{ending:?} ended {status}");
    let platform = platform::Platform::default().logs_in(folder.to_path_buf());
    let next = platform::logs::open(&platform, std::time::SystemTime::now(), std::process::id()).unwrap();
    next.earlier.map(|earlier| earlier.ended())
}

#[test]
fn a_run_that_panicked_is_told_crashed() {
    let ended = ended_after("a_run_that_panicked_is_told_crashed", Ending::Panics);
    assert_eq!(ended, Some(Ended::Crashed(Crash::Panic)));
}

#[test]
fn a_run_that_faulted_is_told_crashed() {
    let ended = ended_after("a_run_that_faulted_is_told_crashed", Ending::Faults);
    assert_eq!(ended, Some(Ended::Crashed(Crash::Fault)));
}

#[test]
fn a_run_that_aborted_is_told_crashed() {
    let ended = ended_after("a_run_that_aborted_is_told_crashed", Ending::Aborts);
    assert_eq!(ended, Some(Ended::Crashed(Crash::Fault)));
}

#[test]
fn a_run_killed_from_outside_is_told_ended_without_a_word() {
    let ended = ended_after("a_run_killed_from_outside_is_told_ended_without_a_word", Ending::Waits);
    assert_eq!(ended, Some(Ended::Silently));
}

#[test]
fn a_run_that_closed_is_told_closed() {
    assert_eq!(ended_after("a_run_that_closed_is_told_closed", Ending::Closes), Some(Ended::Closed));
}
