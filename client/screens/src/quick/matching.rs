//! How well a typed query fits a name, as the quick switcher ranks: case and accents folded, tiers by how the name holds
//! the query.

use unicode_normalization::UnicodeNormalization;

/// How a name holds a query, best first.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Fit {
    /// Its letters in order, with others between.
    Letters,
    /// Every word of the query somewhere in it.
    Words,
    /// The query inside it.
    Inside,
    /// It starts with the query.
    Start,
    /// It is the query.
    Equal,
}

impl Fit {
    /// Its score for a channel, a server or a page.
    pub const fn score(self) -> f32 {
        match self {
            Fit::Equal => 10.0,
            Fit::Start => 7.0,
            Fit::Inside => 5.0,
            Fit::Words => 3.0,
            Fit::Letters => 1.0,
        }
    }

    /// Its score for a person: no tier for equal or for words.
    pub const fn score_of_person(self) -> f32 {
        match self {
            Fit::Equal | Fit::Start => 10.0,
            Fit::Inside | Fit::Words => 5.0,
            Fit::Letters => 1.0,
        }
    }
}

/// `text` in lower case with its accents taken off, whitespace trimmed.
pub fn fold(text: &str) -> String {
    text.trim().nfd().filter(|letter| !is_accent(*letter)).flat_map(char::to_lowercase).collect()
}

/// A combining mark of Unicode's first block of them, which an accent is.
fn is_accent(letter: char) -> bool {
    ('\u{0300}'..='\u{036f}').contains(&letter)
}

/// How `name` holds `query`, both as typed; none when it does not. An empty query fits nothing.
pub fn fit(query: &str, name: &str) -> Option<Fit> {
    let (query, name) = (fold(query), fold(name));
    if query.is_empty() {
        return None;
    }
    if name == query {
        Some(Fit::Equal)
    } else if name.starts_with(&query) {
        Some(Fit::Start)
    } else if name.contains(&query) {
        Some(Fit::Inside)
    } else if query.split_whitespace().count() > 1 && query.split_whitespace().all(|word| name.contains(word)) {
        Some(Fit::Words)
    } else if in_order(&query, &name) {
        Some(Fit::Letters)
    } else {
        None
    }
}

/// Whether the letters of `query`, spaces aside, stand in `name` in that order.
fn in_order(query: &str, name: &str) -> bool {
    let mut letters = name.chars();
    query.chars().filter(|letter| !letter.is_whitespace()).all(|wanted| letters.any(|held| held == wanted))
}

/// The words of `query` that `name` does not hold: what is left to match against another name.
pub fn left_over(query: &str, name: &str) -> Vec<String> {
    let name = fold(name);
    fold(query).split_whitespace().filter(|word| !name.contains(word)).map(str::to_owned).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_name_is_held_by_its_tier_equal_start_inside_words_letters() {
        assert_eq!(fit("general", "General"), Some(Fit::Equal));
        assert_eq!(fit("gen", "general"), Some(Fit::Start));
        assert_eq!(fit("era", "general"), Some(Fit::Inside));
        assert_eq!(fit("night game", "game night"), Some(Fit::Words));
        assert_eq!(fit("gnrl", "general"), Some(Fit::Letters));
        assert_eq!(fit("xyz", "general"), None);
        assert_eq!(fit("  ", "general"), None, "an empty query fits nothing");
        let scores: Vec<f32> = [Fit::Equal, Fit::Start, Fit::Inside, Fit::Words, Fit::Letters].map(Fit::score).into();
        assert_eq!(scores, [10.0, 7.0, 5.0, 3.0, 1.0]);
        assert_eq!(
            [Fit::Equal, Fit::Start, Fit::Inside, Fit::Words, Fit::Letters].map(Fit::score_of_person),
            [10.0, 10.0, 5.0, 5.0, 1.0]
        );
    }

    #[test]
    fn case_and_accents_fold_so_cafe_finds_a_cafe() {
        assert_eq!(fit("cafe", "Café"), Some(Fit::Equal));
        assert_eq!(fit("CAFÉ", "cafe au lait"), Some(Fit::Start));
        assert_eq!(fit("ΑΘΗΝΑ", "αθηνα"), Some(Fit::Equal));
    }

    #[test]
    fn the_words_a_name_does_not_hold_are_left_over_for_another_name() {
        assert_eq!(left_over("general night owls", "general"), ["night", "owls"]);
        assert!(left_over("general", "general").is_empty());
    }
}
