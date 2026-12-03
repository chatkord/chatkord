//! Light or dark, and what the operating system says a person prefers. The host reads the system
//! and hands the answer in as an [`Appearance`]; nothing here asks the system.

use crate::listed;

listed! {
    /// The two schemes every colour is defined for.
    #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
    pub enum Scheme {
        /// Dark text on light grounds.
        Light,
        /// Light text on dark grounds.
        Dark,
    }
}

/// The person's own choice, which wins over the system's.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Preference {
    #[default]
    /// Whatever the operating system says.
    System,
    /// Always light.
    Light,
    /// Always dark.
    Dark,
}

impl Preference {
    /// The order Settings › Themes draws the choices in, as Fluxer does: dark, light, then the system's.
    pub const SHOWN: [Preference; 3] = [Preference::Dark, Preference::Light, Preference::System];

    /// The choice at `place` in [`Preference::SHOWN`], counted round: one before the first is the last, and one past
    /// the last is the first, as the arrow keys move it.
    pub fn shown_at(place: i64) -> Preference {
        let count = i64::try_from(Preference::SHOWN.len()).unwrap_or(1);
        let at = usize::try_from(place.rem_euclid(count)).unwrap_or_default();
        Preference::SHOWN.get(at).copied().unwrap_or_default()
    }

    /// Where this choice is in [`Preference::SHOWN`].
    pub fn shown_place(self) -> usize {
        Preference::SHOWN.iter().position(|each| *each == self).unwrap_or_default()
    }
}

/// Whether movement on screen is welcome.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum MotionPreference {
    #[default]
    /// Movement is welcome.
    Full,
    /// Less movement is asked for.
    Reduced,
}

/// What the operating system says, as read by the host. A system that says nothing about its
/// scheme leaves `scheme` absent.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Appearance {
    /// The scheme the system prefers, if it says.
    pub scheme: Option<Scheme>,
    /// Whether the system asks for less movement.
    pub motion: MotionPreference,
}

impl Preference {
    /// The scheme to draw: the person's choice, else the system's, else dark, because a call is
    /// often watched in a dim room and a sudden white window is the worse surprise.
    pub fn resolve(self, appearance: Appearance) -> Scheme {
        match (self, appearance.scheme) {
            (Preference::Light, _) => Scheme::Light,
            (Preference::Dark, _) => Scheme::Dark,
            (Preference::System, Some(system)) => system,
            (Preference::System, None) => Scheme::Dark,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_shown_choices_count_round_both_ways() {
        assert_eq!(Preference::shown_at(-1), Preference::System, "one before Dark is System");
        assert_eq!(Preference::shown_at(3), Preference::Dark, "one past System is Dark");
        for ((place, at), each) in (0_i64..).zip(0_usize..).zip(Preference::SHOWN) {
            assert_eq!(Preference::shown_at(place), each);
            assert_eq!(each.shown_place(), at);
        }
    }

    #[test]
    fn the_person_wins_then_the_system_then_dark() {
        let light_system = Appearance { scheme: Some(Scheme::Light), ..Appearance::default() };
        assert_eq!(Preference::Dark.resolve(light_system), Scheme::Dark);
        assert_eq!(Preference::System.resolve(light_system), Scheme::Light);
        assert_eq!(Preference::Light.resolve(Appearance::default()), Scheme::Light);
        assert_eq!(Preference::System.resolve(Appearance::default()), Scheme::Dark);
    }
}
