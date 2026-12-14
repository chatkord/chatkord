//! A folder a test works in, gone when the test is: no run leaves a file behind, and one a killed run left is swept.

use std::ops::Deref;
use std::path::{Path, PathBuf};
use std::sync::Once;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::{Duration, SystemTime};

/// Every folder made here starts with this, so a sweep touches nothing else in the temp directory.
const PREFIX: &str = "chatkord-";

/// A folder older than this was left by a run that was killed: no test lasts a day, and a live one is never this old.
const STALE: Duration = Duration::from_secs(24 * 60 * 60);

/// A fresh, empty folder in the temp directory, removed when dropped.
pub struct Scratch {
    path: PathBuf,
    keep_on_panic: bool,
}

impl Scratch {
    /// Makes `chatkord-<what>-<pid>-<n>` empty; the first one of a process also sweeps what a killed run left.
    pub fn new(what: &str) -> Self {
        static MADE: AtomicUsize = AtomicUsize::new(0);
        let n = MADE.fetch_add(1, Ordering::Relaxed);
        Self::at(format!("{PREFIX}{what}-{}-{n}", std::process::id()))
    }

    /// Makes `chatkord-<what>` empty, the same folder at every run: for what the system records by its path, as
    /// Windows records a program's notification-area icon, so runs add no record. One test alone may use a `what`.
    pub fn fixed(what: &str) -> Self {
        Self::at(format!("{PREFIX}{what}"))
    }

    fn at(name: String) -> Self {
        static SWEPT: Once = Once::new();
        SWEPT.call_once(|| sweep(&std::env::temp_dir(), SystemTime::now()));
        let path = std::env::temp_dir().join(name);
        let _ = std::fs::remove_dir_all(&path);
        std::fs::create_dir_all(&path).expect("a scratch folder");
        Self { path, keep_on_panic: false }
    }

    /// Keeps the folder, and says where it is, when it is dropped while its thread unwinds: a failed test's files are
    /// what its reader looks at.
    #[must_use]
    pub fn keep_on_panic(mut self) -> Self {
        self.keep_on_panic = true;
        self
    }

    /// The folder.
    pub fn path(&self) -> &Path {
        &self.path
    }
}

impl Deref for Scratch {
    type Target = Path;

    fn deref(&self) -> &Path {
        &self.path
    }
}

impl AsRef<Path> for Scratch {
    fn as_ref(&self) -> &Path {
        &self.path
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        if self.keep_on_panic && std::thread::panicking() {
            #[expect(clippy::print_stderr, reason = "a failing test's output is where its reader looks for the files")]
            {
                eprintln!("the test's files are kept in {}", self.path.display());
            }
        } else {
            let _ = std::fs::remove_dir_all(&self.path);
        }
    }
}

/// Removes the folders in `root` a test made (`chatkord-<what>-<pid>-<n>`, or `chatkord-<what>-<pid>` as tests named
/// them before this module) that were last changed over a day
/// before `now`; what else is there, and any error, is left alone.
fn sweep(root: &Path, now: SystemTime) {
    let Ok(entries) = std::fs::read_dir(root) else { return };
    for entry in entries.flatten() {
        let made = entry.file_name().to_str().is_some_and(is_made_here);
        let stale = entry
            .metadata()
            .ok()
            .filter(std::fs::Metadata::is_dir)
            .and_then(|meta| meta.modified().ok())
            .and_then(|changed| now.duration_since(changed).ok())
            .is_some_and(|age| age > STALE);
        if made && stale {
            let _ = std::fs::remove_dir_all(entry.path());
        }
    }
}

/// Whether `name` is `chatkord-<what>-<pid>`, with or without a `-<n>` after it.
fn is_made_here(name: &str) -> bool {
    let Some((what, pid)) = name.strip_prefix(PREFIX).and_then(|rest| rest.rsplit_once('-')) else { return false };
    let what = match what.rsplit_once('-') {
        Some((before, owner)) if owner.parse::<u32>().is_ok() => before,
        _ => what,
    };
    pid.parse::<u32>().is_ok() && !what.is_empty()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_scratch_is_empty_when_made_and_gone_when_dropped() {
        let scratch = Scratch::new("tier-gone");
        let path = scratch.path().to_path_buf();
        assert!(path.is_dir());
        std::fs::write(scratch.join("file"), b"x").expect("a file");
        drop(scratch);
        assert!(!path.exists());
    }

    #[test]
    fn two_scratches_of_one_name_are_two_folders() {
        let (one, two) = (Scratch::new("tier-pair"), Scratch::new("tier-pair"));
        assert_ne!(one.path(), two.path());
    }

    #[test]
    fn a_failing_test_keeps_a_folder_that_asked_to_be_kept() {
        let kept = Scratch::new("tier-kept").keep_on_panic();
        let path = kept.path().to_path_buf();
        let unwound = std::thread::spawn(move || {
            let _held = kept;
            panic!("the test failed");
        })
        .join();
        assert!(unwound.is_err());
        assert!(path.is_dir(), "the failed test's folder is kept");
        let _ = std::fs::remove_dir_all(&path);
    }

    #[test]
    fn a_stale_folder_is_swept_and_a_fresh_one_is_not() {
        let root = Scratch::new("tier-sweep");
        let made = root.join("chatkord-old-1-0");
        let named_before = root.join("chatkord-settings-41");
        let other = root.join("chatkord-ui-refs");
        let file = root.join("chatkord-file-1-0");
        for dir in [&made, &named_before, &other] {
            std::fs::create_dir(dir).expect("a folder");
        }
        std::fs::write(&file, b"x").expect("a file");

        sweep(root.path(), SystemTime::now());
        assert!(made.is_dir() && named_before.is_dir(), "a fresh folder stays");

        sweep(root.path(), SystemTime::now() + STALE * 2);
        assert!(!made.exists() && !named_before.exists(), "a stale one is swept, however a test named it");
        assert!(other.is_dir() && file.is_file(), "only folders this module names are swept");
    }
}
