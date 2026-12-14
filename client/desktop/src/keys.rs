//! The window's own keys by where they are on the keyboard, read from winit before Slint sees them: the zoom's
//! (Ctrl+= or + zooms in, Ctrl+- out, Ctrl+0 resets), Ctrl+K, which opens the quick switcher, and Ctrl+F, which opens the search. Slint
//! matches a key binding by the character typed, which a layout that types another one there never sends (AZERTY's
//! `à` on the 0 key, a Greek layout's `κ` on K and `φ` on F).

use slint::winit_030::winit;
use winit::keyboard::{Key, KeyCode, ModifiersState, PhysicalKey};

/// What one of the window's own keys asks for.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Shortcut {
    /// A zoom step.
    Zoom(ui::ZoomKey),
    /// The quick switcher toggled.
    Switcher,
    /// The search opened.
    Search,
}

/// What a key pressed with `held` asks for: the command key alone (Shift aside for the zoom) and `=`, `+`, `-` or `0`
/// as typed, or the key the digit 0 or a keypad's +, - or 0 is on whatever it types; K or F where a Latin layout has
/// it when the layout types another script there.
pub(crate) fn shortcut(placed: PhysicalKey, typed: &Key, held: ModifiersState) -> Option<Shortcut> {
    if !held.control_key() || held.alt_key() || held.super_key() {
        return None;
    }
    let character = match typed {
        Key::Character(character) => Some(character.as_str()),
        Key::Named(_) | Key::Unidentified(_) | Key::Dead(_) => None,
    };
    let PhysicalKey::Code(code) = placed else { return zoom_typed(character).map(Shortcut::Zoom) };
    let zoom = match code {
        KeyCode::Digit0 | KeyCode::Numpad0 => Some(ui::ZoomKey::Reset),
        KeyCode::NumpadAdd => Some(ui::ZoomKey::In),
        KeyCode::NumpadSubtract => Some(ui::ZoomKey::Out),
        _ => zoom_typed(character),
    };
    if let Some(zoom) = zoom {
        return Some(Shortcut::Zoom(zoom));
    }
    let latin = character.and_then(|typed| typed.chars().next()).filter(char::is_ascii_alphabetic);
    let lettered = |wanted: char, at: KeyCode| match latin {
        Some(letter) => letter.eq_ignore_ascii_case(&wanted),
        None => code == at,
    };
    if held.shift_key() {
        return None;
    }
    if lettered('k', KeyCode::KeyK) {
        Some(Shortcut::Switcher)
    } else if lettered('f', KeyCode::KeyF) {
        Some(Shortcut::Search)
    } else {
        None
    }
}

/// The zoom step a character asks for.
fn zoom_typed(character: Option<&str>) -> Option<ui::ZoomKey> {
    match character? {
        "=" | "+" => Some(ui::ZoomKey::In),
        "-" => Some(ui::ZoomKey::Out),
        "0" => Some(ui::ZoomKey::Reset),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const CONTROL: ModifiersState = ModifiersState::CONTROL;

    fn pressed(typed: &str, at: KeyCode, held: ModifiersState) -> Option<Shortcut> {
        shortcut(PhysicalKey::Code(at), &Key::Character(typed.into()), held)
    }

    #[test]
    fn a_zoom_key_is_its_place_on_the_keyboard_so_azerty_needs_no_shift() {
        let zoom = |key| Some(Shortcut::Zoom(key));
        assert_eq!(pressed("=", KeyCode::Equal, CONTROL), zoom(ui::ZoomKey::In));
        assert_eq!(pressed("+", KeyCode::NumpadAdd, CONTROL), zoom(ui::ZoomKey::In));
        assert_eq!(pressed("-", KeyCode::Minus, CONTROL), zoom(ui::ZoomKey::Out));
        assert_eq!(pressed("0", KeyCode::Digit0, CONTROL), zoom(ui::ZoomKey::Reset));
        assert_eq!(pressed("à", KeyCode::Digit0, CONTROL), zoom(ui::ZoomKey::Reset), "AZERTY's 0 key");
        assert_eq!(pressed("-", KeyCode::Digit6, CONTROL), zoom(ui::ZoomKey::Out), "AZERTY's minus");
        assert_eq!(pressed("0", KeyCode::Numpad0, CONTROL), zoom(ui::ZoomKey::Reset));
        assert_eq!(pressed("à", KeyCode::Digit0, ModifiersState::empty()), None, "no command key");
        assert_eq!(pressed("à", KeyCode::Digit0, CONTROL | ModifiersState::ALT), None, "AltGr held");
        assert_eq!(pressed("é", KeyCode::Digit2, CONTROL), None, "another key");
    }

    #[test]
    fn ctrl_k_is_the_switcher_and_ctrl_f_the_search_on_a_latin_layout_and_on_one_that_types_another_script_there() {
        assert_eq!(pressed("k", KeyCode::KeyK, CONTROL), Some(Shortcut::Switcher));
        assert_eq!(pressed("κ", KeyCode::KeyK, CONTROL), Some(Shortcut::Switcher), "a Greek layout's K");
        assert_eq!(pressed("f", KeyCode::KeyF, CONTROL), Some(Shortcut::Search));
        assert_eq!(pressed("φ", KeyCode::KeyF, CONTROL), Some(Shortcut::Search), "a Greek layout's F");
        assert_eq!(pressed("f", KeyCode::KeyF, CONTROL | ModifiersState::SHIFT), None, "Shift held");
        assert_eq!(pressed("κ", KeyCode::KeyK, ModifiersState::empty()), None, "no command key");
        assert_eq!(pressed("k", KeyCode::KeyK, CONTROL | ModifiersState::SHIFT), None, "Shift held");
        assert_eq!(pressed("λ", KeyCode::KeyL, CONTROL), None, "another key");
        assert_eq!(pressed("t", KeyCode::KeyK, CONTROL), None, "a Latin layout's own letter there");
    }
}
