//! The searches this device ran lately at one server, latest first, that the header's search field offers again: one
//! history for the server's channels, one for each conversation.

use proto::rules::MAX_SEARCH_CHARS;
use terms::ConversationId;

/// How many searches are kept at one server.
pub const RECENT_SEARCHES: usize = 10;

/// How many conversations at one server keep a history: the one used longest ago is forgotten for a new one.
pub const MOST_CONVERSATIONS: usize = 50;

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

/// Where a search is asked, and so whose history it adds to.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SearchOf {
    /// The server's channels together.
    Server,
    /// One conversation.
    Conversation(ConversationId),
}

/// Every history this device keeps for one server: its channels' one, and each conversation's own.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct SearchHistories {
    /// The server's channels together.
    server: SearchHistory,
    /// The conversations with a history, the one searched latest first, at most [`MOST_CONVERSATIONS`].
    conversations: Vec<(ConversationId, SearchHistory)>,
}

impl SearchHistories {
    /// The histories made of `server` and of `conversations`, latest used first: one with none kept is not taken, a
    /// repeated conversation is read once, and those past [`MOST_CONVERSATIONS`] are not taken.
    pub fn new(
        server: SearchHistory,
        conversations: impl IntoIterator<Item = (ConversationId, SearchHistory)>,
    ) -> SearchHistories {
        let mut kept: Vec<(ConversationId, SearchHistory)> = Vec::new();
        for (id, history) in conversations {
            if kept.len() == MOST_CONVERSATIONS {
                break;
            }
            if !history.is_empty() && kept.iter().all(|(held, _)| *held != id) {
                kept.push((id, history));
            }
        }
        SearchHistories { server, conversations: kept }
    }

    /// The server's channels' history.
    pub fn server(&self) -> &SearchHistory {
        &self.server
    }

    /// The conversations' histories, the one searched latest first.
    pub fn conversations(&self) -> impl Iterator<Item = (&ConversationId, &SearchHistory)> {
        self.conversations.iter().map(|(id, history)| (id, history))
    }

    /// Whether none is kept.
    pub fn is_empty(&self) -> bool {
        self.server.is_empty() && self.conversations.is_empty()
    }

    /// The history of `of`; empty where none is kept.
    pub fn of(&self, of: &SearchOf) -> &SearchHistory {
        static NONE: SearchHistory = SearchHistory { searches: Vec::new() };
        match of {
            SearchOf::Server => &self.server,
            SearchOf::Conversation(id) => {
                self.conversations.iter().find(|(held, _)| held == id).map_or(&NONE, |(_, history)| history)
            }
        }
    }

    /// `text` ran at `of`: see [`SearchHistory::ran`]. A conversation searched moves to the front of those kept.
    pub fn ran(&mut self, of: &SearchOf, text: &str) -> bool {
        match of {
            SearchOf::Server => self.server.ran(text),
            SearchOf::Conversation(id) => {
                let at = self.conversations.iter().position(|(held, _)| held == id);
                let mut history = at.map(|at| self.conversations.remove(at).1).unwrap_or_default();
                let changed = history.ran(text);
                if !history.is_empty() {
                    self.conversations.insert(0, (id.clone(), history));
                    self.conversations.truncate(MOST_CONVERSATIONS);
                }
                changed || at.is_some_and(|at| at != 0)
            }
        }
    }

    /// The history of `of` forgotten. Whether any was kept.
    pub fn clear(&mut self, of: &SearchOf) -> bool {
        match of {
            SearchOf::Server => self.server.clear(),
            SearchOf::Conversation(id) => {
                let before = self.conversations.len();
                self.conversations.retain(|(held, _)| held != id);
                self.conversations.len() != before
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn conversation(name: &str) -> ConversationId {
        ConversationId::parse(name).expect("a named conversation")
    }

    #[test]
    fn each_conversation_keeps_its_own_history_apart_from_the_servers() {
        let (ada, bob) = (SearchOf::Conversation(conversation("ada")), SearchOf::Conversation(conversation("bob")));
        let mut histories = SearchHistories::default();
        assert!(histories.ran(&SearchOf::Server, "dice"));
        assert!(histories.ran(&ada, "from:ada"));
        assert!(histories.ran(&bob, "picnic"));
        assert_eq!(histories.of(&SearchOf::Server).searches(), ["dice"]);
        assert_eq!(histories.of(&ada).searches(), ["from:ada"]);
        assert_eq!(histories.of(&bob).searches(), ["picnic"]);
        assert!(histories.clear(&ada));
        assert!(histories.of(&ada).is_empty());
        assert_eq!(histories.of(&bob).searches(), ["picnic"], "clearing one conversation leaves the others");
        assert!(!histories.clear(&ada));
    }

    #[test]
    fn the_conversation_searched_latest_comes_first_and_the_oldest_goes_past_the_most() {
        let mut histories = SearchHistories::default();
        for at in 0..=MOST_CONVERSATIONS {
            assert!(histories.ran(&SearchOf::Conversation(conversation(&format!("c{at}"))), "word"));
        }
        assert_eq!(histories.conversations().count(), MOST_CONVERSATIONS);
        assert!(histories.of(&SearchOf::Conversation(conversation("c0"))).is_empty(), "the first searched went");
        let first = SearchOf::Conversation(conversation("c1"));
        assert!(histories.ran(&first, "again"), "an older conversation searched moves to the front");
        assert_eq!(histories.conversations().next().map(|(id, _)| id), Some(&conversation("c1")));
        assert!(!histories.ran(&first, "again"), "the same again changes nothing");
    }

    #[test]
    fn loading_passes_over_a_repeated_conversation_or_one_with_none_and_stops_at_the_most() {
        let one = SearchHistory::new(["one".to_owned()]);
        let loaded = SearchHistories::new(
            SearchHistory::default(),
            [
                (conversation("ada"), one.clone()),
                (conversation("bob"), SearchHistory::default()),
                (conversation("ada"), SearchHistory::new(["two".to_owned()])),
            ],
        );
        assert_eq!(loaded.conversations().count(), 1);
        assert_eq!(loaded.of(&SearchOf::Conversation(conversation("ada"))), &one);
        let many = SearchHistories::new(
            SearchHistory::default(),
            (0..MOST_CONVERSATIONS + 3).map(|at| (conversation(&format!("c{at}")), one.clone())),
        );
        assert_eq!(many.conversations().count(), MOST_CONVERSATIONS);
    }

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
