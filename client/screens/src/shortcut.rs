//! The window's own key shortcuts, owned once: which keys do what, the keys as a hint under a button shows them, and the
//! press that makes one happen.

use words::Phrase;

/// One key of a shortcut.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Key {
    /// Control.
    Control,
    /// Shift.
    Shift,
    /// A letter or a sign, in lowercase where it is a letter.
    Char(char),
}

/// A key's cap as a hint draws it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Cap {
    /// A key named by a word, said in the catalog.
    Word(Phrase),
    /// A letter in capitals, or a sign.
    Letter(char),
}

impl Key {
    /// Its cap.
    pub fn cap(self) -> Cap {
        match self {
            Key::Control => Cap::Word(Phrase::KeyCtrl),
            Key::Shift => Cap::Word(Phrase::KeyShift),
            Key::Char(key) => Cap::Letter(key.to_ascii_uppercase()),
        }
    }
}

/// What a key press says: the modifiers held and the key's letter or sign, as the toolkit reports them.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Press {
    /// Control is held.
    pub control: bool,
    /// Shift is held.
    pub shift: bool,
    /// Alt is held.
    pub alt: bool,
    /// The key, in any case.
    pub key: char,
}

/// A shortcut of the user panel, which its buttons' tooltips show as a hint.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Shortcut {
    /// Mute or unmute the microphone.
    Mute,
    /// Deafen or undeafen.
    Deafen,
    /// Open the user settings.
    Settings,
    /// Copy the open channel's link.
    CopyChannelLink,
}

impl Shortcut {
    /// Every shortcut.
    pub const ALL: [Shortcut; 4] = [Shortcut::Mute, Shortcut::Deafen, Shortcut::Settings, Shortcut::CopyChannelLink];

    /// Its keys, in the order a hint shows them: the defaults.
    pub const fn keys(self) -> &'static [Key] {
        match self {
            Shortcut::Mute => &[Key::Control, Key::Shift, Key::Char('m')],
            Shortcut::Deafen => &[Key::Control, Key::Shift, Key::Char('d')],
            Shortcut::Settings => &[Key::Control, Key::Char(',')],
            Shortcut::CopyChannelLink => &[Key::Control, Key::Shift, Key::Char('l')],
        }
    }

    /// The shortcut `press` is, if it is one.
    pub fn of(press: Press) -> Option<Shortcut> {
        let key = press.key.to_ascii_lowercase();
        Shortcut::ALL.into_iter().find(|shortcut| {
            let keys = shortcut.keys();
            !press.alt
                && press.control == keys.contains(&Key::Control)
                && press.shift == keys.contains(&Key::Shift)
                && keys.contains(&Key::Char(key))
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn press(control: bool, shift: bool, key: char) -> Press {
        Press { control, shift, alt: false, key }
    }

    #[test]
    fn each_shortcut_is_the_press_of_its_own_keys_and_nothing_else() {
        for shortcut in Shortcut::ALL {
            let keys = shortcut.keys();
            let key = keys.iter().find_map(|key| if let Key::Char(key) = key { Some(*key) } else { None }).unwrap();
            let held = |wanted| keys.contains(&wanted);
            let exact = press(held(Key::Control), held(Key::Shift), key);
            assert_eq!(Shortcut::of(exact), Some(shortcut));
            assert_eq!(Shortcut::of(Press { key: key.to_ascii_uppercase(), ..exact }), Some(shortcut), "any case");
            assert_eq!(Shortcut::of(Press { alt: true, ..exact }), None, "Alt makes another press");
            assert_eq!(Shortcut::of(Press { control: !exact.control, ..exact }), None);
            assert_eq!(Shortcut::of(Press { shift: !exact.shift, ..exact }), None);
        }
        assert_eq!(Shortcut::of(press(true, true, 'k')), None);
    }

    #[test]
    fn a_hint_reads_ctrl_shift_m_as_the_hint_shows_it() {
        let caps: Vec<_> = Shortcut::Mute.keys().iter().map(|key| key.cap()).collect();
        assert_eq!(caps, [Cap::Word(Phrase::KeyCtrl), Cap::Word(Phrase::KeyShift), Cap::Letter('M')]);
        assert_eq!(Shortcut::Settings.keys().last().map(|key| key.cap()), Some(Cap::Letter(',')));
    }
}
