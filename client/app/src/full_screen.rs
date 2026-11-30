//! Whether the window is over the whole monitor: what the screens want, asked of the window once each time it
//! changes, and the system giving the window back by itself, told to the screens once.

/// What the window was last asked, and whether its windowing system last said it was over the whole monitor.
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct FullScreen {
    asked: bool,
    over: bool,
}

impl FullScreen {
    /// The screens want the window over the whole monitor, or not: what to ask of the window, where it changed.
    pub(crate) fn want(&mut self, wanted: bool) -> Option<bool> {
        (wanted != self.asked).then(|| {
            self.asked = wanted;
            wanted
        })
    }

    /// The windowing system says whether the window is over the whole monitor now: whether it gave back a full screen
    /// that was asked, once it had shown it, which the screens are then told. The window is already back, so it is
    /// not asked to leave again.
    pub(crate) fn over(&mut self, over: bool) -> bool {
        let ended = std::mem::replace(&mut self.over, over) && !over && self.asked;
        if ended {
            self.asked = false;
        }
        ended
    }
}

#[cfg(test)]
mod tests {
    use super::FullScreen;

    #[test]
    fn the_window_goes_full_screen_when_asked_and_back_when_not() {
        let mut full = FullScreen::default();
        assert_eq!(full.want(true), Some(true));
        assert_eq!(full.want(true), None, "asked once");
        assert!(!full.over(true), "the system made it so");
        assert_eq!(full.want(false), Some(false));
        assert_eq!(full.want(false), None, "nothing to leave");
        assert!(!full.over(false), "the system gave it back as asked");
    }

    #[test]
    fn a_full_screen_the_system_ended_is_told_once_and_not_before_it_was_shown() {
        let mut full = FullScreen::default();
        full.want(true);
        assert!(!full.over(false), "a resize before the system made it full");
        full.over(true);
        assert!(full.over(false), "the system ended it");
        assert!(!full.over(false), "told once");
        assert_eq!(full.want(false), None, "the screens let it go: the window is already back");
        assert_eq!(full.want(true), Some(true), "and it can be asked again");
    }

    #[test]
    fn enter_after_the_system_ended_a_full_screen_asks_again_each_time() {
        let mut full = FullScreen::default();
        for _ in 0..2 {
            assert_eq!(full.want(true), Some(true));
            full.over(true);
            assert!(full.over(false), "given back by the system");
            assert_eq!(full.want(false), None);
        }
    }
}
