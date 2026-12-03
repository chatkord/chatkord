//! Whether the window moves: as the system asks, or as the person chose on this device.

use design::MotionPreference;

/// Motion as the person chose it; the default follows the system.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Motion {
    /// As the system asks.
    #[default]
    System,
    /// The person's own: reduced or not.
    Own(MotionPreference),
}

impl Motion {
    /// What the window draws by, with the system asking for `system`.
    #[must_use]
    pub fn resolve(self, system: MotionPreference) -> MotionPreference {
        match self {
            Motion::System => system,
            Motion::Own(own) => own,
        }
    }

    /// The sync switch flipped: leaving the system keeps what it asked for as the person's own.
    #[must_use]
    pub fn synced_toggled(self, system: MotionPreference) -> Motion {
        match self {
            Motion::System => Motion::Own(system),
            Motion::Own(_) => Motion::System,
        }
    }

    /// Reduce motion flipped; nothing while the system decides.
    #[must_use]
    pub fn reduce_toggled(self) -> Motion {
        match self {
            Motion::System => Motion::System,
            Motion::Own(MotionPreference::Reduced) => Motion::Own(MotionPreference::Full),
            Motion::Own(MotionPreference::Full) => Motion::Own(MotionPreference::Reduced),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn following_the_system_draws_what_it_asks() {
        assert_eq!(Motion::System.resolve(MotionPreference::Reduced), MotionPreference::Reduced);
        assert_eq!(Motion::System.resolve(MotionPreference::Full), MotionPreference::Full);
        assert_eq!(Motion::Own(MotionPreference::Full).resolve(MotionPreference::Reduced), MotionPreference::Full);
    }

    #[test]
    fn leaving_the_system_keeps_its_preference_as_the_persons_own() {
        assert_eq!(Motion::System.synced_toggled(MotionPreference::Reduced), Motion::Own(MotionPreference::Reduced));
        assert_eq!(Motion::Own(MotionPreference::Reduced).synced_toggled(MotionPreference::Full), Motion::System);
    }

    #[test]
    fn reduce_flips_only_the_persons_own() {
        assert_eq!(Motion::System.reduce_toggled(), Motion::System);
        assert_eq!(Motion::Own(MotionPreference::Full).reduce_toggled(), Motion::Own(MotionPreference::Reduced));
        assert_eq!(Motion::Own(MotionPreference::Reduced).reduce_toggled(), Motion::Own(MotionPreference::Full));
    }
}
