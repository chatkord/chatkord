//! The searches this device ran lately at one server, latest first, that the header's search field offers again.

use proto::rules::MAX_SEARCH_CHARS;

/// How many searches are kept at one server.
pub const RECENT_SEARCHES: usize = 10;

/// What a server's search field remembers on this device.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct SearchHistory {
    /// Latest first, each once, none empty or past [`MAX_SEARCH_CHARS`], at most [`RECENT_SEARCHES`].
    searches: Vec<String>,
}

/// Whether `text` is a search worth keeping: something besides white space, within what a search may hold.
fn keepable(text: &str) -> bool {
    !text.is_empty() && text.chars().count() <= MAX_SEARCH_CHARS
}

impl SearchHistory {
    /// The history `searches` makes, latest first: one that is empty, too long or a repeat of an earlier is refused,
    /// and those past [`RECENT_SEARCHES`] are not taken.
    pub fn new(searches: impl IntoIterator<Item = String>) -> SearchHistory {
        let mut kept: Vec<String> = Vec::with_capacity(RECENT_SEARCHES);
        for search in searches {
            let search = search.trim().to_owned();
            if kept.len() == RECENT_SEARCHES {
                break;
            }
            if keepable(&search) && !kept.contains(&search) {
                kept.push(search);
            }
        }
        SearchHistory { searches: kept }
    }

    /// The searches kept, latest first.
    pub fn searches(&self) -> &[String] {
        &self.searches
    }

    /// Whether none is kept.
    pub fn is_empty(&self) -> bool {
        self.searches.is_empty()
    }

    /// `text` ran now: first, once, the oldest going past the most. Whether the history changed; a search that is
    /// empty or too long is refused and changes nothing.
    pub fn ran(&mut self, text: &str) -> bool {
        let text = text.trim();
        if !keepable(text) || self.searches.first().is_some_and(|first| first == text) {
            return false;
        }
        self.searches.retain(|held| held != text);
        self.searches.insert(0, text.to_owned());
        self.searches.truncate(RECENT_SEARCHES);
        true
    }

    /// Every search forgotten. Whether any was kept.
    pub fn clear(&mut self) -> bool {
        let had = !self.searches.is_empty();
        self.searches.clear();
        had
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_search_comes_first_once_and_the_oldest_goes_past_the_most() {
        let mut history = SearchHistory::default();
        for at in 0..=RECENT_SEARCHES {
            assert!(history.ran(&format!("word{at}")));
        }
        assert_eq!(history.searches().len(), RECENT_SEARCHES);
        assert_eq!(history.searches().last().map(String::as_str), Some("word1"), "the first run went");
        assert!(history.ran("word5"));
        assert_eq!(history.searches().first().map(String::as_str), Some("word5"));
        assert_eq!(history.searches().iter().filter(|held| *held == "word5").count(), 1);
        assert!(!history.ran("  word5 "), "the latest again changes nothing");
    }

    #[test]
    fn an_empty_or_too_long_search_is_refused() {
        let mut history = SearchHistory::default();
        assert!(!history.ran("   "));
        assert!(!history.ran(&"a".repeat(MAX_SEARCH_CHARS + 1)));
        assert!(history.is_empty());
        assert!(history.ran(&"a".repeat(MAX_SEARCH_CHARS)));
    }

    #[test]
    fn loading_refuses_what_a_search_may_not_be_and_stops_at_the_most() {
        let long = "a".repeat(MAX_SEARCH_CHARS + 1);
        let loaded = SearchHistory::new(["one".to_owned(), String::new(), long, "one".to_owned(), "two".to_owned()]);
        assert_eq!(loaded.searches(), ["one", "two"]);
        let many = SearchHistory::new((0..RECENT_SEARCHES + 4).map(|at| at.to_string()));
        assert_eq!(many.searches().len(), RECENT_SEARCHES);
        assert_eq!(many.searches()[0], "0");
    }

    #[test]
    fn clearing_forgets_all_and_says_whether_any_was_kept() {
        let mut history = SearchHistory::new(["one".to_owned()]);
        assert!(history.clear());
        assert!(history.is_empty());
        assert!(!history.clear());
    }
}
