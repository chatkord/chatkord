//! Why a run could not host its window, and why a run ended without one: the operator's words in `Display`, the
//! person's through `words::failure`.

use std::fmt;

use words::failure::Start;

/// Why the window could not be hosted.
#[derive(Clone, Copy, Debug, PartialEq, Eq, report::Public)]
pub enum Unhosted {
    /// No GPU here can paint the window.
    NoGpu,
    /// The GPU would not give a device with what the window needs.
    NoDevice,
    /// Slint took neither the host's backend nor its renderer on that device: the GPU gave its device, so the window
    /// system refused, as one with no display to reach does.
    NoBackend,
    /// The window was not made.
    NoWindow,
    /// The device the window paints with was lost: Slint is handed one device and takes no other.
    DeviceLost,
    /// What carries out the screens' errands could not be made.
    Scene,
}

impl Unhosted {
    /// What of it a person can act on.
    pub fn start(self) -> Start {
        match self {
            Self::NoGpu | Self::NoDevice | Self::DeviceLost => Start::NoGraphics,
            Self::NoBackend | Self::NoWindow => Start::NoWindow,
            Self::Scene => Start::Other,
        }
    }
}

impl fmt::Display for Unhosted {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::NoGpu => "no GPU here can paint the window",
            Self::NoDevice => "the GPU gave no device with what the window needs",
            Self::NoBackend => "Slint took neither the backend nor the renderer on the GPU's device",
            Self::NoWindow => "the window was not made",
            Self::DeviceLost => "the GPU device the window paints with was lost",
            Self::Scene => "the errands' runtime could not be made",
        })
    }
}

impl std::error::Error for Unhosted {}

/// Why a run ended without running to its close: its event loop failed, or its window could not be hosted.
#[derive(Debug)]
pub enum Failure {
    /// Slint's event loop failed.
    Loop(slint::PlatformError),
    /// The window could not be hosted.
    Unhosted(Unhosted),
}

impl fmt::Display for Failure {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Loop(why) => write!(f, "the window's loop failed: {why}"),
            Self::Unhosted(why) => fmt::Display::fmt(why, f),
        }
    }
}

impl std::error::Error for Failure {}

impl From<Unhosted> for Failure {
    fn from(why: Unhosted) -> Self {
        Self::Unhosted(why)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use words::{Language, Words};

    const EVERY: [Unhosted; 6] = [
        Unhosted::NoGpu,
        Unhosted::NoDevice,
        Unhosted::NoBackend,
        Unhosted::NoWindow,
        Unhosted::DeviceLost,
        Unhosted::Scene,
    ];

    #[test]
    fn every_reason_a_window_was_not_hosted_has_a_sentence_in_every_language() {
        for language in Language::all() {
            let words = Words::new(language);
            for why in EVERY {
                let said = words.phrase(words::failure::start(why.start()));
                assert!(said.contains(' ') && !said.starts_with("start-"), "{} {why:?}: {said}", language.tag());
            }
        }
    }

    #[test]
    fn a_graphics_failure_is_not_said_as_a_window_failure() {
        assert_eq!(Unhosted::NoGpu.start(), Start::NoGraphics);
        assert_eq!(Unhosted::DeviceLost.start(), Start::NoGraphics);
        assert_eq!(Unhosted::NoWindow.start(), Start::NoWindow);
        assert_eq!(Unhosted::NoBackend.start(), Start::NoWindow, "a window system that refused, past a device given");
    }
}
