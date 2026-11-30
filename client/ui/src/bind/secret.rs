//! A password field as every screen binds it: Slint is told only how many characters it holds and what to draw, a bullet
//! for each, or while revealed the text;
//! each key comes back here and makes the `Secret` the field holds anew, the old one zeroing as it goes.

use super::said::{phrase, said};
use crate::SecretView;
use slint::SharedString;
use terms::Secret;
use words::{Phrase, Words};

/// What stands in for each character while the text is hidden.
const BULLET: char = '\u{2022}';

/// What a password field shows of `value`, named `label`, with `placeholder` while empty, drawn refused when
/// `invalid`.
pub(super) fn view(
    words: &Words,
    label: Phrase,
    placeholder: SharedString,
    value: &Secret,
    revealed: bool,
    invalid: bool,
) -> SecretView {
    let text = value.expose();
    let characters = text.chars().count();
    SecretView {
        label: phrase(words, label),
        placeholder,
        length: i32::try_from(characters).unwrap_or(i32::MAX),
        revealed,
        shown: if revealed { said(text) } else { SharedString::from(BULLET.to_string().repeat(characters)) },
        reveal_label: phrase(words, if revealed { Phrase::HidePassword } else { Phrase::ShowPassword }),
        invalid,
    }
}

/// `before` with the characters of a key's or a paste's `text` a password holds added, up to its first line break;
/// none for a key that types none (an arrow, a function key, which Slint sends as a private-use character, or a
/// control).
pub(super) fn typed(before: &Secret, text: &str) -> Option<Secret> {
    let line = text.split(['\n', '\r']).next().unwrap_or_default();
    let mut added = line.chars().filter(|c| !c.is_control() && !('\u{E000}'..='\u{F8FF}').contains(c)).peekable();
    added.peek()?;
    let before = before.expose();
    // Made as large as it will be, so no smaller copy of the password is left behind unzeroed.
    let mut whole = String::with_capacity(before.len() + line.len());
    whole.push_str(before);
    whole.extend(added);
    Some(Secret::new(whole))
}

/// `before` without its last character, or empty when `whole`.
pub(super) fn erased(before: &Secret, whole: bool) -> Secret {
    let before = before.expose();
    let left = match before.char_indices().last() {
        Some((at, _)) if !whole => before.get(..at).unwrap_or_default(),
        _ => "",
    };
    Secret::new(left.to_owned())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_paste_adds_its_first_line_only() {
        let before = Secret::new("ab".to_owned());
        let after = typed(&before, "cd\r\nnot this").map(|secret| secret.expose().to_owned());
        assert_eq!(after.as_deref(), Some("abcd"));
        assert!(typed(&before, "\nonly later lines").is_none(), "an empty first line types nothing");
    }
}
