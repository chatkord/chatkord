//! How Chatkord starts with this device and how its window stands: the switches of Settings › Startup and window, and
//! whether the desktop shows a tray for them. Where and how each is kept is the host's.

/// Whether Chatkord opens when the person signs in to this device. The desktop's own entry is the fact: the host
/// reads it and writes it, and keeps no copy.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, report::Public)]
pub enum AtSignIn {
    /// It opens at sign-in.
    Opens,
    /// It does not.
    #[default]
    Not,
}

/// Where a start at sign-in opens. Any other start opens the window.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, report::Public)]
pub enum StartsIn {
    /// The window, as any start does.
    #[default]
    Window,
    /// The tray alone, where the desktop shows one.
    Tray,
}

/// What closing the window does where the desktop shows a tray; where it shows none, closing quits.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, report::Public)]
pub enum CloseTo {
    /// The window goes and Chatkord keeps running in the tray, a call with it.
    #[default]
    Tray,
    /// Chatkord quits, asking first during a call.
    Quit,
}

/// Whether the window comes back at the size and place it was left at.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, report::Public)]
pub enum WindowMemory {
    /// It does, on a monitor that is still there.
    #[default]
    Kept,
    /// It opens as the system places it, and nothing of its place is kept.
    Forgotten,
}

/// Whether Chatkord puts its icon in the tray.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, report::Public)]
pub enum TrayIcon {
    /// It does, where the desktop shows a tray.
    #[default]
    Shown,
    /// It does not, so nothing goes to the tray.
    Hidden,
}

/// What minimising the window does where the desktop shows a tray.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, report::Public)]
pub enum MinimizeTo {
    /// The window minimises as the system does.
    #[default]
    Taskbar,
    /// The window goes to the tray, as a close does.
    Tray,
}

/// Whether the desktop shows Chatkord's tray icon now.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Tray {
    /// It does: the window can go to it.
    Shown,
    /// The person chose to show none.
    Hidden,
    /// It shows none, or not yet.
    #[default]
    Absent,
}

/// How Chatkord starts and closes on this device, on a system that offers the choice.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Startup {
    /// Whether it opens at sign-in.
    pub at_sign_in: AtSignIn,
    /// Where such a start opens.
    pub starts_in: StartsIn,
    /// What closing the window does.
    pub close_to: CloseTo,
    /// Whether the window comes back as it was left.
    pub window_memory: WindowMemory,
    /// Whether the tray icon is shown.
    pub tray_icon: TrayIcon,
    /// What minimising does.
    pub minimize_to: MinimizeTo,
}

impl Startup {
    /// The first switch flipped; where a start at sign-in opens is kept either way.
    pub fn toggled_at_sign_in(self) -> Startup {
        let at_sign_in = match self.at_sign_in {
            AtSignIn::Opens => AtSignIn::Not,
            AtSignIn::Not => AtSignIn::Opens,
        };
        Startup { at_sign_in, ..self }
    }

    /// The second switch flipped, which is offered only while the first is on and holds its value while it is off.
    pub fn toggled_starts_in(self) -> Startup {
        let starts_in = match (self.at_sign_in, self.starts_in) {
            (AtSignIn::Opens, StartsIn::Window) => StartsIn::Tray,
            (AtSignIn::Opens, StartsIn::Tray) => StartsIn::Window,
            (AtSignIn::Not, held) => held,
        };
        Startup { starts_in, ..self }
    }

    /// The third switch flipped.
    pub fn toggled_close_to(self) -> Startup {
        let close_to = match self.close_to {
            CloseTo::Tray => CloseTo::Quit,
            CloseTo::Quit => CloseTo::Tray,
        };
        Startup { close_to, ..self }
    }

    /// The fourth switch flipped.
    pub fn toggled_window_memory(self) -> Startup {
        let window_memory = match self.window_memory {
            WindowMemory::Kept => WindowMemory::Forgotten,
            WindowMemory::Forgotten => WindowMemory::Kept,
        };
        Startup { window_memory, ..self }
    }

    /// The fifth switch flipped; the choices that need the icon are held while it is hidden.
    pub fn toggled_tray_icon(self) -> Startup {
        let tray_icon = match self.tray_icon {
            TrayIcon::Shown => TrayIcon::Hidden,
            TrayIcon::Hidden => TrayIcon::Shown,
        };
        Startup { tray_icon, ..self }
    }

    /// The sixth switch flipped.
    pub fn toggled_minimize_to(self) -> Startup {
        let minimize_to = match self.minimize_to {
            MinimizeTo::Taskbar => MinimizeTo::Tray,
            MinimizeTo::Tray => MinimizeTo::Taskbar,
        };
        Startup { minimize_to, ..self }
    }

    /// Whether the switches that need the tray icon can be used: it is not chosen away.
    pub fn tray_switches_offered(self) -> bool {
        self.tray_icon == TrayIcon::Shown
    }

    /// Whether minimising the window sends it to the tray rather than the taskbar.
    pub fn minimizes_to_tray(self, tray: Tray) -> bool {
        self.minimize_to == MinimizeTo::Tray && tray == Tray::Shown
    }

    /// Whether a close goes to the tray rather than quitting.
    pub fn closes_to_tray(self, tray: Tray) -> bool {
        self.close_to == CloseTo::Tray && tray == Tray::Shown
    }

    /// Whether a start at sign-in opens in the tray alone, with no window.
    pub fn starts_hidden(self, tray: Tray) -> bool {
        self.at_sign_in == AtSignIn::Opens && self.starts_in == StartsIn::Tray && tray == Tray::Shown
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn turning_off_the_start_at_sign_in_keeps_its_start_in_the_tray_for_the_next_time_it_is_on() {
        let off = Startup::default();
        assert_eq!(off.toggled_starts_in(), off, "offered only with the first on");
        let on = off.toggled_at_sign_in().toggled_starts_in();
        assert_eq!((on.at_sign_in, on.starts_in), (AtSignIn::Opens, StartsIn::Tray));
        assert!(on.starts_hidden(Tray::Shown));
        assert!(!on.starts_hidden(Tray::Absent), "no tray, so the window opens");
        let held = on.toggled_at_sign_in();
        assert_eq!((held.at_sign_in, held.starts_in), (AtSignIn::Not, StartsIn::Tray));
        assert!(!held.starts_hidden(Tray::Shown), "it is a start at sign-in's alone");
        assert_eq!(held.toggled_starts_in(), held, "held, not flipped, while the first is off");
        assert_eq!(held.toggled_at_sign_in(), on);
    }

    #[test]
    fn a_close_goes_to_the_tray_only_where_one_is_shown_and_it_is_chosen() {
        let startup = Startup::default();
        assert!(startup.closes_to_tray(Tray::Shown), "on by default");
        assert!(!startup.closes_to_tray(Tray::Absent));
        assert!(!startup.toggled_close_to().closes_to_tray(Tray::Shown));
    }

    #[test]
    fn the_window_is_remembered_and_the_tray_icon_shown_by_default() {
        let startup = Startup::default();
        assert_eq!((startup.window_memory, startup.tray_icon), (WindowMemory::Kept, TrayIcon::Shown));
        assert_eq!(startup.minimize_to, MinimizeTo::Taskbar, "a minimise is the system's until chosen");
        assert_eq!(startup.toggled_window_memory().window_memory, WindowMemory::Forgotten);
        assert_eq!(startup.toggled_window_memory().toggled_window_memory(), startup);
        assert_eq!(startup.toggled_tray_icon().toggled_tray_icon(), startup);
    }

    #[test]
    fn a_minimise_goes_to_the_tray_only_where_one_is_shown_and_it_is_chosen() {
        let startup = Startup::default();
        assert!(!startup.minimizes_to_tray(Tray::Shown), "off by default");
        let chosen = startup.toggled_minimize_to();
        assert!(chosen.minimizes_to_tray(Tray::Shown));
        assert!(!chosen.minimizes_to_tray(Tray::Absent), "no tray, so the taskbar");
        assert!(!chosen.minimizes_to_tray(Tray::Hidden), "the icon chosen away, so the taskbar");
        assert!(!chosen.toggled_minimize_to().minimizes_to_tray(Tray::Shown));
    }

    #[test]
    fn the_choices_that_need_the_tray_icon_are_held_while_it_is_hidden_and_come_back_with_it() {
        let wanted = Startup::default().toggled_minimize_to().toggled_close_to().toggled_close_to();
        assert!(wanted.tray_switches_offered());
        let hidden = wanted.toggled_tray_icon();
        assert!(!hidden.tray_switches_offered());
        assert_eq!((hidden.minimize_to, hidden.close_to), (MinimizeTo::Tray, CloseTo::Tray), "held, not reset");
        assert!(!hidden.closes_to_tray(Tray::Hidden) && !hidden.minimizes_to_tray(Tray::Hidden));
        assert_eq!(hidden.toggled_tray_icon(), wanted);
    }
}
