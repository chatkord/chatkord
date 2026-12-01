//! Windows: the executable the setup installed, updated by the release's setup run over it unseen once this run has
//! ended, as Inno Setup's updaters do; the setup opens the new run when it is done (`scripts/package/windows.iss`).
//! The update writes nothing into the install: the setup is fetched and kept in this user's temporary directory.

use super::Target;
use crate::error::UpdateError;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::Duration;
use tempfile::TempPath;

/// The uninstaller Inno Setup writes beside what it installed: a run without one is not from the setup's install.
const UNINSTALLER: &str = "unins000.exe";

/// The fetched setup's name where it is kept, replaced by the next update's: this channel's own, so two installs
/// never stage the same file.
pub(crate) fn setup_name() -> String {
    format!("{}-setup.exe", channel::THIS.id)
}

/// The setup's own switch for an update: it opens the new run once it is installed, which a person's silent install
/// does not.
const UPDATE_SWITCH: &str = "/update";

/// How the setup is run: no window, no question, no restart of Windows, and as an update.
const SETUP_ARGUMENTS: [&str; 4] = ["/VERYSILENT", "/SUPPRESSMSGBOXES", "/NORESTART", UPDATE_SWITCH];

/// This run's executable, when the setup installed it.
pub(super) async fn running() -> Result<PathBuf, UpdateError> {
    installed(std::env::current_exe().map_err(|_| UpdateError::NotPackaged)?).await
}

/// `file`, when the setup's uninstaller is beside it.
async fn installed(file: PathBuf) -> Result<PathBuf, UpdateError> {
    match tokio::fs::metadata(file.with_file_name(UNINSTALLER)).await {
        Ok(metadata) if metadata.is_file() => Ok(file),
        Ok(_) | Err(_) => Err(UpdateError::NotPackaged),
    }
}

/// Where a download is staged and the setup kept: this user's temporary directory, whatever the install's.
pub(super) fn staging(_: &Path) -> PathBuf {
    std::env::temp_dir()
}

/// Where `target`'s fetched setup is kept.
fn setup(target: &Target) -> PathBuf {
    target.staging.join(setup_name())
}

/// `file` made the setup [`start`] runs, over the one an earlier update kept. The install is untouched.
pub(super) fn replace(file: TempPath, target: &Target) -> Result<(), UpdateError> {
    // No directory sync: std opens no directory as a file on Windows; the setup was synced whole before its rename.
    file.persist(setup(target)).map_err(|failed| UpdateError::of_disk(&failed.error))
}

/// Removes the setup an earlier update kept, which the next run has no use for: the setup may still be ending, so a
/// removal it holds up is tried again after `pause`, at most `most` times in all. A setup already gone is removed; one
/// written again meanwhile, by an update fetched since, is left to run.
pub fn sweep(pause: Duration, most: u32) -> std::io::Result<()> {
    removed(&std::env::temp_dir().join(setup_name()), pause, most)
}

/// `kept` removed, waiting `pause` after each attempt a running setup refuses, up to `most` attempts, while it is
/// the file it was at the first.
fn removed(kept: &Path, pause: Duration, most: u32) -> std::io::Result<()> {
    let written = |kept: &Path| std::fs::metadata(kept).and_then(|kept| kept.modified());
    let first = match written(kept) {
        Err(failed) if failed.kind() == ErrorKind::NotFound => return Ok(()),
        first => first?,
    };
    let mut attempt = 1;
    loop {
        if written(kept).is_ok_and(|now| now != first) {
            return Ok(());
        }
        match std::fs::remove_file(kept) {
            Err(failed) if failed.kind() == ErrorKind::NotFound => return Ok(()),
            Err(failed) if attempt < most && in_use(&failed) => {
                attempt += 1;
                std::thread::sleep(pause);
            }
            done => return done,
        }
    }
}

/// Whether a removal failed because the file is open elsewhere: access denied or a sharing violation.
fn in_use(failed: &std::io::Error) -> bool {
    const ACCESS_DENIED: i32 = 5;
    const SHARING_VIOLATION: i32 = 32;
    failed.kind() == ErrorKind::PermissionDenied
        || matches!(failed.raw_os_error(), Some(ACCESS_DENIED | SHARING_VIOLATION))
}

/// The setup at `setup` run as [`SETUP_ARGUMENTS`] say, with no input.
fn command(setup: &Path) -> Command {
    let mut command = Command::new(setup);
    command.args(SETUP_ARGUMENTS).stdin(Stdio::null());
    command
}

/// `target`'s kept setup run as a new process, which this one does not wait for: it outlives this run, closing nothing
/// once this run has let its window go.
pub(super) fn start(target: &Target) -> Result<(), UpdateError> {
    let started = command(&setup(target)).spawn();
    started.map(drop).map_err(|failed| UpdateError::NotStarted(failed.kind()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::ffi::OsStr;

    #[tokio::test]
    async fn a_run_is_from_the_install_only_with_the_setups_uninstaller_beside_it() {
        let directory = tempfile::tempdir().unwrap();
        let file = directory.path().join("Chatkord.exe");
        std::fs::write(&file, b"the installed window").unwrap();
        assert_eq!(installed(file.clone()).await, Err(UpdateError::NotPackaged));
        std::fs::create_dir(directory.path().join(UNINSTALLER)).unwrap();
        assert_eq!(installed(file.clone()).await, Err(UpdateError::NotPackaged), "a directory is no uninstaller");
        std::fs::remove_dir(directory.path().join(UNINSTALLER)).unwrap();
        std::fs::write(directory.path().join(UNINSTALLER), b"the uninstaller").unwrap();
        assert_eq!(installed(file.clone()).await, Ok(file));
    }

    #[test]
    fn a_download_is_staged_in_this_users_temporary_directory_not_the_install() {
        let target = Target::at(PathBuf::from(r"C:\Programs\Chatkord\Chatkord.exe")).unwrap();
        assert_eq!(setup(&target), std::env::temp_dir().join(format!("{}-setup.exe", channel::THIS.id)));
    }

    #[test]
    fn the_kept_setup_is_run_unseen_as_an_update() {
        let command = command(Path::new(r"C:\Temp\chatkord-setup.exe"));
        assert_eq!(command.get_program(), OsStr::new(r"C:\Temp\chatkord-setup.exe"));
        let arguments: Vec<&OsStr> = command.get_args().collect();
        assert_eq!(arguments, ["/VERYSILENT", "/SUPPRESSMSGBOXES", "/NORESTART", "/update"]);
    }

    #[test]
    fn a_kept_setup_is_gone_after_the_sweep_and_none_kept_is_no_failure() {
        let directory = tempfile::tempdir().unwrap();
        let kept = directory.path().join(setup_name());
        std::fs::write(&kept, b"an update's setup").unwrap();
        removed(&kept, Duration::from_millis(1), 1).unwrap();
        assert!(!kept.exists());
        removed(&kept, Duration::from_millis(1), 1).unwrap();
    }

    #[test]
    fn a_setup_written_again_while_the_last_one_ends_is_left_to_run() {
        use std::os::windows::fs::OpenOptionsExt;
        let directory = tempfile::tempdir().unwrap();
        let kept = directory.path().join(setup_name());
        std::fs::write(&kept, b"the last update's setup").unwrap();
        let held = std::fs::OpenOptions::new().read(true).write(true).share_mode(1).open(&kept).unwrap();
        let sweeping = {
            let kept = kept.clone();
            std::thread::spawn(move || removed(&kept, Duration::from_millis(10), 500))
        };
        std::thread::sleep(Duration::from_millis(50));
        held.set_modified(std::time::SystemTime::now() + Duration::from_secs(60)).unwrap();
        drop(held);
        assert!(sweeping.join().unwrap().is_ok());
        assert!(kept.exists(), "the setup an update fetched since is kept");
    }

    #[test]
    fn a_setup_still_open_is_removed_once_it_is_let_go() {
        use std::os::windows::fs::OpenOptionsExt;
        let directory = tempfile::tempdir().unwrap();
        let kept = directory.path().join("setup.exe");
        std::fs::write(&kept, b"a setup that is ending").unwrap();
        let held = std::fs::OpenOptions::new().read(true).share_mode(1).open(&kept).unwrap();
        let sweeping = {
            let kept = kept.clone();
            std::thread::spawn(move || removed(&kept, Duration::from_millis(10), 500))
        };
        std::thread::sleep(Duration::from_millis(100));
        assert!(kept.exists(), "a setup that is open is not removed");
        drop(held);
        assert!(sweeping.join().unwrap().is_ok());
        assert!(!kept.exists());
    }

    #[test]
    fn a_setup_that_stays_open_is_given_up_on_after_the_most_attempts() {
        use std::os::windows::fs::OpenOptionsExt;
        let directory = tempfile::tempdir().unwrap();
        let kept = directory.path().join("setup.exe");
        std::fs::write(&kept, b"a setup that never ends").unwrap();
        let _held = std::fs::OpenOptions::new().read(true).share_mode(1).open(&kept).unwrap();
        assert!(removed(&kept, Duration::from_millis(1), 3).is_err());
        assert!(kept.exists());
    }

    #[tokio::test]
    async fn a_setup_put_in_place_replaces_the_one_kept_and_leaves_the_install() {
        let (install, staging) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
        let target = Target::at(install.path().join("Chatkord.exe")).unwrap().staged_in(staging.path().to_path_buf());
        std::fs::write(target.file(), b"the installed window").unwrap();
        std::fs::write(setup(&target), b"an earlier update's setup").unwrap();
        let fetched = target.staged().await.unwrap();
        assert_eq!(fetched.path().parent(), Some(staging.path()));
        std::fs::write(fetched.path(), b"this update's setup").unwrap();
        replace(fetched.into_temp_path(), &target).unwrap();
        assert_eq!(std::fs::read(setup(&target)).unwrap(), b"this update's setup");
        assert_eq!(std::fs::read_dir(staging.path()).unwrap().count(), 1);
        assert_eq!(std::fs::read(target.file()).unwrap(), b"the installed window");
        assert_eq!(std::fs::read_dir(install.path()).unwrap().count(), 1);
    }
}
