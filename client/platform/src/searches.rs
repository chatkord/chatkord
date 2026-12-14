//! The searches run in each server's header field, kept on this device for the next run under the server's address:
//! what was searched at one server is not offered at another. Only a server with a search kept is written.

use crate::state::{change_kept, read_kept};
use crate::{Platform, Unavailable};
use choices::{SearchHistories, SearchHistory};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use terms::{ConversationId, ServerUrl};

const FILE: &str = "searches";

/// What one server's section holds: its channels' searches, then each conversation's, the one searched latest first.
/// A section written before conversations had their own is the channels' list alone.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(untagged)]
enum Entry {
    /// The channels' searches alone.
    Channels(Vec<serde_json::Value>),
    /// The channels' searches and the conversations'.
    Both {
        /// The channels', latest first.
        searches: Vec<serde_json::Value>,
        /// Each conversation's.
        conversations: Vec<Conversation>,
    },
}

/// One conversation's searches, latest first.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize, Serialize)]
struct Conversation {
    id: String,
    searches: Vec<serde_json::Value>,
}

/// The section: each server's address, then its searches.
#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize, Serialize)]
#[serde(transparent)]
struct Held(BTreeMap<String, Entry>);

impl crate::kept::Section for Held {
    const NAME: &'static str = FILE;
    const FORMAT: u32 = 1;
}

/// The history `searches` makes; an entry that is no search is passed over.
fn history(searches: Vec<serde_json::Value>) -> SearchHistory {
    SearchHistory::new(searches.into_iter().filter_map(|value| serde_json::from_value::<String>(value).ok()))
}

/// Each server's histories by its address; an entry of another shape is passed over, a server left with none is none.
fn histories(held: Held) -> BTreeMap<String, SearchHistories> {
    held.0
        .into_iter()
        .map(|(server, entry)| {
            let (server_searches, conversations) = match entry {
                Entry::Channels(searches) => (searches, Vec::new()),
                Entry::Both { searches, conversations } => (searches, conversations),
            };
            let conversations = conversations
                .into_iter()
                .filter_map(|held| Some((ConversationId::parse(&held.id)?, history(held.searches))));
            (server, SearchHistories::new(history(server_searches), conversations))
        })
        .filter(|(_, histories)| !histories.is_empty())
        .collect()
}

/// The searches of `history` as the file writes them.
fn written(history: &SearchHistory) -> Vec<serde_json::Value> {
    history.searches().iter().map(|search| serde_json::Value::String(search.clone())).collect()
}

/// `held` with `server`'s histories `histories`; a server with none is taken out.
fn keep_in(held: &mut Held, server: &str, histories: &SearchHistories) {
    if histories.is_empty() {
        held.0.remove(server);
    } else {
        let conversations = histories
            .conversations()
            .map(|(id, history)| Conversation { id: id.as_str().to_owned(), searches: written(history) })
            .collect();
        held.0.insert(server.to_owned(), Entry::Both { searches: written(histories.server()), conversations });
    }
}

/// Every server's searches, by its address; none where nothing was kept or the file cannot be read.
pub async fn kept(platform: &Platform) -> BTreeMap<String, SearchHistories> {
    histories(read_kept::<Held>(platform).await)
}

/// Keeps `histories` as the searches run at `server`, in place of those kept before.
pub async fn keep(platform: &Platform, server: ServerUrl, histories: SearchHistories) -> Result<(), Unavailable> {
    change_kept::<Held, _>(platform, move |held| keep_in(held, server.as_str(), &histories)).await
}

/// Forgets every search kept at `server`, a server this device no longer keeps.
pub async fn forget(platform: &Platform, server: ServerUrl) -> Result<(), Unavailable> {
    change_kept::<Held, _>(platform, move |held| {
        held.0.remove(server.as_str());
    })
    .await
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::state::{json_sorted, kept_text_in, raw_kept_in, read_kept_in, write_kept_in};
    use tier::Scratch;

    const OWLS: &str = "wss://chat.example.invalid/v1";
    const BOOKS: &str = "wss://books.example.invalid/v1";

    fn history(searches: &[&str]) -> SearchHistory {
        SearchHistory::new(searches.iter().map(|search| (*search).to_owned()))
    }

    fn conversation(id: &str) -> ConversationId {
        ConversationId::parse(id).expect("a named conversation")
    }

    #[test]
    fn searches_kept_read_back_at_their_server_alone_and_none_leaves_the_file() {
        let folder = Scratch::new("searches-kept");
        let mut held = Held::default();
        let kept = SearchHistories::new(
            history(&["from:ada", "game night"]),
            [(conversation("dm-ada"), history(&["picnic"]))],
        );
        keep_in(&mut held, OWLS, &kept);
        write_kept_in(&folder, &held).unwrap();
        assert_eq!(
            kept_text_in::<Held>(&folder),
            json_sorted(
                r#"{"wss://chat.example.invalid/v1":{"searches":["from:ada","game night"],"conversations":[{"id":"dm-ada","searches":["picnic"]}]}}"#
            )
        );
        let read = histories(read_kept_in(&folder));
        assert_eq!(read[OWLS], kept);
        assert!(!read.contains_key(BOOKS), "what was searched at one server is not offered at another");
        keep_in(&mut held, OWLS, &SearchHistories::default());
        assert_eq!(held, Held::default(), "a server with none is not written");
    }

    #[test]
    fn a_section_written_before_conversations_kept_their_own_reads_as_the_channels_alone() {
        let folder = Scratch::new("searches-old");
        raw_kept_in::<Held>(&folder, r#"{"wss://chat.example.invalid/v1":["one","two"]}"#).unwrap();
        let read = histories(read_kept_in(&folder));
        assert_eq!(read[OWLS], SearchHistories::new(history(&["one", "two"]), []));
    }

    #[test]
    fn an_entry_that_is_no_search_or_a_file_past_the_bound_is_passed_over_or_cut_by_the_type() {
        let folder = Scratch::new("searches-odd");
        let many: Vec<String> = (0..choices::RECENT_SEARCHES + 3).map(|at| format!("\"w{at}\"")).collect();
        let text = format!(
            r#"{{"{OWLS}":{{"searches":[7,"",{{}},"one","one",{}],"conversations":[{{"id":"","searches":["x"]}},{{"id":"dm-bob","searches":[1]}}]}},"{BOOKS}":[""]}}"#,
            many.join(",")
        );
        raw_kept_in::<Held>(&folder, &text).unwrap();
        let read = histories(read_kept_in(&folder));
        assert_eq!(read[OWLS].server().searches().len(), choices::RECENT_SEARCHES);
        assert_eq!(read[OWLS].server().searches()[0], "one");
        assert_eq!(read[OWLS].conversations().count(), 0, "no id, or no search, keeps nothing");
        assert!(!read.contains_key(BOOKS));
        raw_kept_in::<Held>(&folder, r#"{"wss://chat.example.invalid/v1":"one"}"#).unwrap();
        assert!(histories(read_kept_in(&folder)).is_empty(), "a section that does not read is its default");
    }
}
