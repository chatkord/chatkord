//! A fatal fault of this process (a bad access, a bus error, an illegal instruction, a floating-point trap or an abort on
//! Linux; an unhandled exception, a heap corruption, a pure call, an invalid parameter or the C runtime's `abort` on
//! Windows) marked in this run's [`EndMark`] before the system ends it, so the next run offers its report; a kill or the
//! session's end, which no handler is told of, marks nothing. What the system does next (a core dump, its own report) it
//! still does. Windows' fast fail (Rust's own abort, a security check, a DLL's own C runtime) reaches no handler in the
//! process, so it marks nothing.

use crate::Unavailable;
use crate::logs::{Crash, EndMark};

/// Watches for a fatal fault while held: the process's one handler, held until it ends.
#[must_use = "a fatal fault is marked only while the watch is held"]
pub struct Watch(crash_handler::CrashHandler);

/// Marks `end` crashed at a fatal fault from now on, while the returned watch is held.
pub fn watch(end: EndMark) -> Result<Watch, Unavailable> {
    let marked = move |_: &crash_handler::CrashContext| {
        end.crashed(Crash::Fault);
        crash_handler::CrashEventResult::Handled(false)
    };
    #[expect(unsafe_code, reason = "the handler runs in a process that faulted, inside a signal handler on Linux")]
    // SAFETY: the handler makes one write to a file opened before, without allocating or locking: async-signal-safe.
    let event = unsafe { crash_handler::make_crash_event(marked) };
    crash_handler::CrashHandler::attach(event).map(Watch).map_err(|_| Unavailable)
}
