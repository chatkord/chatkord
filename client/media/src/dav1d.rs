//! Which dav1d this process runs as AV1's software decoder: libwebrtc's archive carries one of its own.

use std::ffi::{CStr, c_char};

// dav1d's `const char *dav1d_version(void)`: a constant of the library, with no arguments and no state.
unsafe extern "C" {
    #[link_name = "dav1d_version"]
    safe fn version() -> *const c_char;
}

/// The version dav1d states of itself, as its build named it (`1.5.5-0-g6c7bee6`).
pub fn dav1d_version() -> &'static CStr {
    // SAFETY: dav1d returns a pointer to a static, NUL-terminated string.
    unsafe { CStr::from_ptr(version()) }
}
