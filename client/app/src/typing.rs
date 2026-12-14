//! How often the screens are told that the person used the window.

use std::time::{Duration, Instant};

/// The least time between two tellings of input: a pointer moves many times a second, and the screens need no more
/// than one.
const TELL_EVERY: Duration = Duration::from_secs(1);

/// When input was last told to the screens.
#[derive(Default)]
pub(crate) struct Throttle {
    told: Option<Instant>,
}

impl Throttle {
    /// Whether input at `now` is to be told: the first, and then one in each [`TELL_EVERY`].
    pub(crate) fn tell(&mut self, now: Instant) -> bool {
        let due = self.told.is_none_or(|told| now.saturating_duration_since(told) >= TELL_EVERY);
        if due {
            self.told = Some(now);
        }
        due
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn input_is_told_at_most_once_a_second() {
        let start = Instant::now();
        let mut throttle = Throttle::default();
        assert!(throttle.tell(start), "the first");
        assert!(!throttle.tell(start + Duration::from_millis(999)));
        assert!(throttle.tell(start + TELL_EVERY), "a second after the last told");
        assert!(!throttle.tell(start + TELL_EVERY + Duration::from_millis(1)));
    }
}
