//! What a person mainly points with on this system: a pointer on Linux and Windows, where the window is a desktop's.

/// The device's main input.
pub fn primary() -> screens::viewport::Input {
    screens::viewport::Input::Pointer
}
