//! The descriptors this process holds, marked so a child started later does not inherit them.

use rustix::io::{FdFlags, fcntl_getfd, fcntl_setfd};
use std::os::fd::{BorrowedFd, RawFd};

/// The first descriptor marked: 0, 1 and 2 are the standard streams a child is meant to inherit.
const FIRST: RawFd = 3;

/// Marks every open descriptor from 3 up close-on-exec, so no child this process starts holds one of its own. The
/// AppImage runtime leaves its handle to the old mount open without the mark, which a package started after an
/// update would keep mounted. A descriptor opened later by this process is its own to mark. Call it before any
/// thread starts.
pub fn children_inherit_nothing() {
    let Ok(mut listed) = std::fs::read_dir("/proc/self/fd") else { return };
    let open: Vec<RawFd> = listed
        .by_ref()
        .flatten()
        .filter_map(|entry| entry.file_name().to_str().and_then(|name| name.parse().ok()))
        .filter(|fd| *fd >= FIRST)
        .collect();
    for fd in open {
        // SAFETY: every listed descriptor stays open while borrowed: the listing's own is held until the loop ends,
        // and no other thread runs yet to close one.
        let borrowed = unsafe { BorrowedFd::borrow_raw(fd) };
        if let Ok(flags) = fcntl_getfd(borrowed) {
            let _ = fcntl_setfd(borrowed, flags | FdFlags::CLOEXEC);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::os::fd::AsFd;

    #[test]
    fn a_descriptor_open_without_the_mark_has_it_afterwards() {
        let file = std::fs::File::open("/proc/self/exe").unwrap();
        let held = rustix::io::fcntl_dupfd_cloexec(file.as_fd(), 3).unwrap();
        fcntl_setfd(&held, FdFlags::empty()).unwrap();
        assert!(!fcntl_getfd(&held).unwrap().contains(FdFlags::CLOEXEC));
        children_inherit_nothing();
        assert!(fcntl_getfd(&held).unwrap().contains(FdFlags::CLOEXEC));
    }
}
