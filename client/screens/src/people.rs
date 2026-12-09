//! How a name and a state are said: what stands in a picture's place, and the
//! word for what someone in a call is doing.

use design::{PersonColour, Presence, Swatch};
use proto::rules::Colour;
use terms::MemberId;
use unicode_segmentation::UnicodeSegmentation;
use words::Phrase;

/// What stands in a picture's place where its owner chose none.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Stand {
    /// A person: the user glyph, never letters.
    Glyph,
    /// A server: the first letter of each word of its name, in capitals, with what is neither a letter nor a space.
    Letter(String),
}

impl Stand {
    /// What stands for a person.
    pub const fn person() -> Stand {
        Stand::Glyph
    }

    /// What stands for a server called `name`: a possessive 's dropped, each run of letters, digits and underscores
    /// becomes its first grapheme, upper-cased by Unicode's rule, what is neither stays and spaces go; "?" when
    /// nothing is left. A letter is a whole grapheme (an accented letter, an emoji with its modifiers), never part of
    /// one.
    pub fn server(name: &str) -> Stand {
        let graphemes: Vec<&str> = name.graphemes(true).collect();
        let mut letters = String::new();
        let mut in_word = false;
        let mut at = 0;
        while let Some(&grapheme) = graphemes.get(at) {
            let possessive = matches!(grapheme, "'" | "\u{2019}")
                && graphemes.get(at + 1) == Some(&"s")
                && graphemes.get(at + 2).is_some_and(|next| next.starts_with(char::is_whitespace));
            if possessive {
                at += 2;
                in_word = false;
                continue;
            }
            let first = grapheme.chars().next().unwrap_or(' ');
            let word = first.is_alphanumeric() || first == '_';
            if word && !in_word {
                letters.push_str(&grapheme.to_uppercase());
            } else if !word && !first.is_whitespace() {
                letters.push_str(grapheme);
            }
            in_word = word;
            at += 1;
        }
        if letters.is_empty() {
            letters.push('?');
        }
        Stand::Letter(letters)
    }

    /// The size its letters are set at, as a share of the picture's side: by how many there are; none for the glyph.
    pub fn letters_share(&self) -> f32 {
        match self {
            Stand::Glyph => 0.0,
            Stand::Letter(letters) => design::acronym_share(letters.graphemes(true).count()),
        }
    }
}

/// Which of the six colours an account is, from its id: the same on every device, because the function is fixed (FNV-1a),
/// never the standard library's seeded hasher.
pub(crate) fn swatch_of(user_id: &MemberId) -> Swatch {
    swatch_of_text(user_id.as_str())
}

/// The swatch of an account whose id is `text`, for a name with no account known behind it yet.
pub(crate) fn swatch_of_text(text: &str) -> Swatch {
    let hash = text
        .bytes()
        .fold(0xcbf2_9ce4_8422_2325_u64, |hash, byte| (hash ^ u64::from(byte)).wrapping_mul(0x0100_0000_01b3));
    let at = usize::try_from(hash % Swatch::ALL.len() as u64).unwrap_or(0);
    Swatch::ALL[at]
}

/// A person's colour: the one they picked, else their id's swatch.
pub fn colour_of(user_id: &MemberId, picked: Option<Colour>) -> PersonColour {
    picked.map_or_else(
        || PersonColour::Swatch(swatch_of(user_id)),
        |picked| PersonColour::Picked(crate::colour::rgb(picked)),
    )
}

/// The colour the profile's picker starts from for one who picked none: their swatch.
pub(crate) fn unpicked(user_id: &MemberId) -> Colour {
    let fill = swatch_of(user_id).fill();
    Colour::new(fill.r, fill.g, fill.b)
}

/// The word on a badge for what someone is doing.
pub const fn presence_phrase(presence: Presence) -> Phrase {
    match presence {
        Presence::Online => Phrase::PresenceOnline,
        Presence::Speaking => Phrase::PresenceSpeaking,
        Presence::Muted => Phrase::PresenceMuted,
        Presence::Deafened => Phrase::PresenceDeafened,
        Presence::MutedByAdmin => Phrase::PresenceMutedByAdmin,
        Presence::Connecting => Phrase::PresenceConnecting,
        Presence::Failed => Phrase::PresenceFailed,
        Presence::Live => Phrase::PresenceLive,
        Presence::Reconnecting => Phrase::PresenceReconnecting,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::harness::ADA;
    use crate::harness::member;

    /// Pinned: a colour that moved between releases would change who looks like whom on every device.
    #[test]
    fn an_account_has_the_same_colour_on_every_device_and_every_colour_is_used() {
        assert_eq!(swatch_of(&member(ADA)), Swatch::Violet);
        assert_eq!(swatch_of(&member("grace")), Swatch::Indigo);
        assert_eq!(swatch_of(&member("bo")), Swatch::Teal);
        let used: std::collections::HashSet<_> = (0..60).map(|n| swatch_of(&member(&format!("account-{n}")))).collect();
        assert_eq!(used.len(), Swatch::ALL.len(), "sixty accounts reach all six colours");
    }

    #[test]
    fn a_server_stands_for_each_words_first_letter_and_a_person_for_the_glyph() {
        let letter = |name: &str| Stand::Letter(name.into());
        assert_eq!(Stand::server("Ada Lovelace"), letter("AL"), "each word's first letter");
        assert_eq!(Stand::server("Night Owls"), letter("NO"));
        assert_eq!(Stand::server("Ελένη Παπά"), letter("ΕΠ"));
        assert_eq!(Stand::server("  spaced   out  "), letter("SO"), "spaces go");
        assert_eq!(Stand::server("Ada's lab"), letter("AL"), "a possessive 's is dropped");
        assert_eq!(Stand::server("Ada\u{2019}s lab"), letter("AL"), "with either apostrophe");
        assert_eq!(Stand::server("Ada's"), letter("A'S"), "only before a space");
        assert_eq!(Stand::server("rock-n-roll"), letter("R-N-R"), "what is no letter stays");
        assert_eq!(Stand::server("e\u{301}lan vital"), letter("E\u{301}V"), "an accent stays with its letter");
        assert_eq!(Stand::server("👨‍👩‍👧 family"), letter("👨‍👩‍👧F"), "a joined emoji is one");
        assert_eq!(Stand::server("ǆ"), letter("Ǆ"), "capitalised by Unicode's rule, not ASCII's");
        for nothing in ["", "   "] {
            assert_eq!(Stand::server(nothing), letter("?"), "{nothing:?} has nothing to show");
        }
        assert_eq!(Stand::person(), Stand::Glyph, "never letters, whatever the name");
    }

    #[test]
    fn a_servers_letters_are_set_by_how_many_there_are() {
        let at_48 = |name: &str| Stand::server(name).letters_share() * 48.0;
        assert_eq!(
            [at_48("Owls"), at_48("Night Owls"), at_48("a b c"), at_48("a b c d e f g")],
            [18.0, 18.0, 16.0, 10.0]
        );
        assert_eq!(at_48("👨‍👩‍👧 family"), 18.0, "a joined emoji counts once");
        assert_eq!(Stand::person().letters_share(), 0.0);
    }

    #[test]
    fn every_presence_has_its_word() {
        for presence in Presence::ALL {
            assert!(!presence_phrase(presence).in_english().is_empty(), "{presence:?}");
        }
        let words: Vec<_> = Presence::ALL.iter().map(|p| presence_phrase(*p).in_english()).collect();
        for (at, word) in words.iter().enumerate() {
            assert!(!words[..at].contains(word), "{word} is on two badges");
        }
    }
}
