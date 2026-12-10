//! The design loop's watch of the `.slint` files, under the dev-only `live` feature: Slint's wrappers load the files
//! at run time there, so a redraw after a save needs no rustc.

use notify::{EventKind, RecursiveMode, Watcher};
use std::path::Path;
use std::time::Duration;

/// How long a save's burst of events is gathered into one redraw.
const SETTLE: Duration = Duration::from_millis(150);

/// Whether an event changed a file. The interpreter's own reads are events too, and redrawing on one would loop.
#[must_use]
pub fn changed(kind: &EventKind) -> bool {
    matches!(kind, EventKind::Create(_) | EventKind::Modify(_) | EventKind::Remove(_))
}

/// Calls `redraw` once for each burst of changes under `dir`, for as long as the process runs.
///
/// # Errors
/// The watcher could not start or could not watch `dir`.
pub fn watch(dir: &Path, mut redraw: impl FnMut()) -> notify::Result<()> {
    let (tx, rx) = std::sync::mpsc::channel();
    let mut watcher = notify::recommended_watcher(tx)?;
    watcher.watch(dir, RecursiveMode::Recursive)?;
    while let Ok(first) = rx.recv() {
        std::thread::sleep(SETTLE);
        let burst = std::iter::once(first).chain(rx.try_iter());
        if burst.fold(false, |any, event| any | event.is_ok_and(|event| changed(&event.kind))) {
            redraw();
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::changed;
    use notify::EventKind;
    use notify::event::{AccessKind, AccessMode, CreateKind, DataChange, MetadataKind, ModifyKind, RenameMode};

    #[test]
    fn a_read_is_no_change() {
        for kind in [
            AccessKind::Open(AccessMode::Read),
            AccessKind::Read,
            AccessKind::Close(AccessMode::Read),
            AccessKind::Close(AccessMode::Write),
        ] {
            assert!(!changed(&EventKind::Access(kind)), "{kind:?}");
        }
    }

    #[test]
    fn a_write_a_create_a_rename_and_a_touch_are_changes() {
        for kind in [
            EventKind::Modify(ModifyKind::Data(DataChange::Any)),
            EventKind::Create(CreateKind::File),
            EventKind::Modify(ModifyKind::Name(RenameMode::To)),
            EventKind::Modify(ModifyKind::Metadata(MetadataKind::Any)),
        ] {
            assert!(changed(&kind), "{kind:?}");
        }
    }
}
