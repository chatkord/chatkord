//! The searches run in each server's header field, kept on this device for the next run under the server's address:
//! what was searched at one server is not offered at another. Only a server with a search kept is written.

use crate::state::{change_kept, read_kept};
use crate::{Platform, Unavailable};
use choices::SearchHistory;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use terms::ServerUrl;

const FILE: &str = "searches";

/// The section: each server's address, then its searches, latest first.
#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize, Serialize)]
#[serde(transparent)]
struct Held(BTreeMap<String, Vec<serde_json::Value>>);

impl crate::kept::Section for Held {
    const NAME: &'static str = FILE;
    const FORMAT: u32 = 1;
}

/// Each server's history by its address; an entry of another shape is passed over, a server left with none is none.
fn histories(held: Held) -> BTreeMap<String, SearchHistory> {
    held.0
        .into_iter()
        .map(|(server, searches)| {
            let words = searches.into_iter().filter_map(|value| serde_json::from_value::<String>(value).ok());
            (server, SearchHistory::new(words))
        })
        .filter(|(_, history)| !history.is_empty())
        .collect()
}

/// `held` with `server`'s history `history`; a server with none is taken out.
fn keep_in(held: &mut Held, server: &str, history: &SearchHistory) {
    if history.is_empty() {
        held.0.remove(server);
    } else {
        let searches = history.searches().iter().map(|search| serde_json::Value::String(search.clone()));
        held.0.insert(server.to_owned(), searches.collect());
    }
}

/// Every server's searches, by its address; none where nothing was kept or the file cannot be read.
pub async fn kept(platform: &Platform) -> BTreeMap<String, SearchHistory> {
    histories(read_kept::<Held>(platform).await)
}

/// Keeps `history` as the searches run at `server`, in place of those kept before.
pub async fn keep(platform: &Platform, server: ServerUrl, history: SearchHistory) -> Result<(), Unavailable> {
    change_kept::<Held, _>(platform, move |held| keep_in(held, server.as_str(), &history)).await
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

    #[test]
    fn searches_kept_read_back_at_their_server_alone_and_none_leaves_the_file() {
        let folder = Scratch::new("searches-kept");
        let mut held = Held::default();
        keep_in(&mut held, OWLS, &history(&["from:ada", "game night"]));
        write_kept_in(&folder, &held).unwrap();
        assert_eq!(
            kept_text_in::<Held>(&folder),
            json_sorted(r#"{"wss://chat.example.invalid/v1":["from:ada","game night"]}"#)
        );
        let read = histories(read_kept_in(&folder));
        assert_eq!(read[OWLS], history(&["from:ada", "game night"]));
        assert!(!read.contains_key(BOOKS), "what was searched at one server is not offered at another");
        keep_in(&mut held, OWLS, &SearchHistory::default());
        assert_eq!(held, Held::default(), "a server with none is not written");
    }

    #[test]
    fn an_entry_that_is_no_search_or_a_file_past_the_bound_is_passed_over_or_cut_by_the_type() {
        let folder = Scratch::new("searches-odd");
        let many: Vec<String> = (0..choices::RECENT_SEARCHES + 3).map(|at| format!("\"w{at}\"")).collect();
        let text = format!(r#"{{"{OWLS}":[7,"",{{}},"one","one",{}],"{BOOKS}":[""]}}"#, many.join(","));
        raw_kept_in::<Held>(&folder, &text).unwrap();
        let read = histories(read_kept_in(&folder));
        assert_eq!(read[OWLS].searches().len(), choices::RECENT_SEARCHES);
        assert_eq!(read[OWLS].searches()[0], "one");
        assert!(!read.contains_key(BOOKS));
        raw_kept_in::<Held>(&folder, r#"{"wss://chat.example.invalid/v1":"one"}"#).unwrap();
        assert!(histories(read_kept_in(&folder)).is_empty(), "a section that does not read is its default");
    }
}
