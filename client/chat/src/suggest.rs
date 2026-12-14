//! What the search field offers while a filter is typed, decided from the
//! word under the caret: which section, which entries, and the text taking one makes, printed by the grammar
//! ([`Filter`]'s `Display`). A key the server does not serve is never offered ([`Key::offered`]).

use crate::typed::{Chosen, Fill, Filter, Key, date_words};
use jiff::civil::DateTime;
use terms::{MemberId, TimelineId};

/// The most members or channels offered at once.
const MOST_VALUES: usize = 12;
/// The most date words offered once a word is typed.
const MOST_DATES: usize = 10;
/// The most filters offered once a word is typed.
const MOST_FILTERS: usize = 15;
/// The most recent searches offered under the keys.
const MOST_RECENT: usize = 5;

/// Which group of entries is offered, by the key the word under the caret is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Section {
    /// The keys: "Search filters".
    Filters,
    /// The members, for `from:`: "Users".
    Users,
    /// The channels, for `in:`: "Channels".
    Channels,
    /// A day or a date word, for a date key: "Date options".
    Dates,
    /// The words a key's value is one of: "Values".
    Values,
}

/// A date offered before any is typed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Day {
    /// The day it is: its date.
    Today,
    /// The day before: its date.
    Yesterday,
    /// This minute: its date and time.
    Now,
}

/// One entry of a section.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Entry {
    /// A key, typed as `key:`.
    Filter(Key),
    /// A member, typed as their name.
    Member {
        /// Who.
        id: MemberId,
        /// The name they are typed as.
        name: String,
    },
    /// A channel, typed as its name.
    Channel {
        /// Its timeline.
        timeline: TimelineId,
        /// The name it is typed as.
        name: String,
    },
    /// A date: `day` names it where it is one of the three offered first; else the word typed toward is its own name.
    Date {
        /// Which of the first three it is, none for a word.
        day: Option<Day>,
        /// What is typed: a date, a date and time, or a word.
        value: String,
    },
    /// One word of a key's values.
    Value(&'static str),
    /// A search run lately, typed as it was: taking it replaces the whole text and asks it at once.
    Recent(String),
}

/// What the suggestions are made from, as the window knows it.
pub struct Pool<'a> {
    /// Whether the server serves the wire field a key fills.
    pub serves: &'a dyn Fn(Fill) -> bool,
    /// The members the window holds, with the names they are typed as.
    pub members: Vec<(MemberId, String)>,
    /// The channels the window holds, with the names they are typed as.
    pub channels: Vec<(TimelineId, String)>,
    /// Now, where the person is.
    pub now: DateTime,
    /// The searches run lately at this server, latest first; the first [`MOST_RECENT`] are offered under the keys.
    pub recent: Vec<String>,
}

/// The suggestions for the word under the caret.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Suggestions {
    /// Which section they are.
    pub section: Section,
    /// The key being completed; none for the list of keys.
    pub key: Option<Key>,
    /// Where the word under the caret starts and ends, in characters of the text.
    pub word: (usize, usize),
    /// The entries, in the order shown; never none.
    pub entries: Vec<Entry>,
}

/// What taking an entry makes of the field.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Taken {
    /// The field's new text.
    pub text: String,
    /// Where the caret goes, in characters.
    pub caret: usize,
    /// Whether the search is asked at once: a value is complete, a key is not.
    pub submit: bool,
}

fn matches_in(term: &str, names: impl Iterator<Item = String>, most: usize) -> Vec<String> {
    let term = term.to_lowercase();
    let (mut exact, mut prefixed, mut inside) = (Vec::new(), Vec::new(), Vec::new());
    for name in names {
        let lower = name.to_lowercase();
        if lower == term {
            exact.push(name);
        } else if lower.starts_with(&term) {
            prefixed.push(name);
        } else if lower.contains(&term) {
            inside.push(name);
        }
    }
    exact.into_iter().chain(prefixed).chain(inside).take(most).collect()
}

/// Whether the letters of `needle` stand in `hay` in that order.
fn scattered(needle: &str, hay: &str) -> bool {
    let mut rest = hay.chars();
    needle.chars().all(|ch| rest.any(|held| held == ch))
}

fn syntax(key: Key) -> String {
    format!("{}:", key.text())
}

impl Suggestions {
    /// What is offered for the word ending at `caret` (in characters) in `text`, none where the word is no key's, no
    /// key's start and no value's of an offered key, or nothing matches it.
    pub fn at(text: &str, caret: usize, pool: &Pool<'_>) -> Option<Suggestions> {
        let chars: Vec<char> = text.chars().collect();
        let end = caret.min(chars.len());
        let start = chars[..end].iter().rposition(|ch| ch.is_whitespace()).map_or(0, |at| at + 1);
        let word: String = chars[start..end].iter().collect();
        let lower = word.to_lowercase();
        let offered: Vec<Key> = Key::ALL.into_iter().filter(|key| key.offered(|fill| (pool.serves)(fill))).collect();
        let at = |section, key, entries: Vec<Entry>| {
            (!entries.is_empty()).then_some(Suggestions { section, key, word: (start, end), entries })
        };
        if let Some(key) = offered.iter().copied().find(|key| lower.starts_with(&syntax(*key))) {
            let term: String = word.chars().skip(syntax(key).chars().count()).collect();
            return match key.chosen() {
                Chosen::Date => at(Section::Dates, Some(key), dates(&term, pool.now)),
                Chosen::Word => {
                    let lowered = term.to_lowercase();
                    let words = key.words().into_iter().filter(|word| word.contains(&lowered));
                    at(Section::Values, Some(key), words.map(Entry::Value).collect())
                }
                Chosen::Member => {
                    let names = pool.members.iter().map(|(_, name)| name.clone());
                    let found = matches_in(&term, names, MOST_VALUES);
                    let entries = found.into_iter().flat_map(|name| {
                        pool.members
                            .iter()
                            .filter(move |(_, held)| *held == name)
                            .take(1)
                            .map(|(id, name)| Entry::Member { id: id.clone(), name: name.clone() })
                    });
                    at(Section::Users, Some(key), entries.collect())
                }
                Chosen::Channel => {
                    let names = pool.channels.iter().map(|(_, name)| name.clone());
                    let found = matches_in(&term, names, MOST_VALUES);
                    let entries =
                        found.into_iter().flat_map(|name| {
                            pool.channels.iter().filter(move |(_, held)| *held == name).take(1).map(
                                |(timeline, name)| Entry::Channel { timeline: timeline.clone(), name: name.clone() },
                            )
                        });
                    at(Section::Channels, Some(key), entries.collect())
                }
                Chosen::Free => None,
            };
        }
        let keys = offered.into_iter().filter(|key| syntax(*key).contains(&lower));
        let keys: Vec<Entry> = if lower.is_empty() {
            let recent = pool.recent.iter().take(MOST_RECENT).cloned().map(Entry::Recent);
            keys.map(Entry::Filter).chain(recent).collect()
        } else {
            keys.map(Entry::Filter).take(MOST_FILTERS).collect()
        };
        at(Section::Filters, None, keys)
    }

    /// Where the recent searches start among the entries: after the keys, which are all before them.
    pub fn recent_from(&self) -> Option<usize> {
        self.entries.iter().position(|entry| matches!(entry, Entry::Recent(_)))
    }

    /// The entry the keys start on: the first of a value's, none of the keys' until an arrow moves to one.
    pub fn starts_on(&self) -> Option<usize> {
        (self.section != Section::Filters).then_some(0)
    }

    /// The text taking entry `index` makes, the word under the caret replaced by the entry printed as a filter.
    pub fn take(&self, text: &str, index: usize) -> Option<Taken> {
        let entry = self.entries.get(index)?;
        let (key, value) = match entry {
            Entry::Filter(key) => (*key, String::new()),
            Entry::Member { name, .. } | Entry::Channel { name, .. } => (self.key?, name.clone()),
            Entry::Date { value, .. } => (self.key?, value.clone()),
            Entry::Value(word) => (self.key?, (*word).to_owned()),
            Entry::Recent(search) => {
                let caret = search.chars().count();
                return Some(Taken { text: search.clone(), caret, submit: true });
            }
        };
        let printed = Filter { key, exclude: false, value }.to_string();
        let chars: Vec<char> = text.chars().collect();
        let before: String = chars[..self.word.0.min(chars.len())].iter().collect();
        let after: String = chars[self.word.1.min(chars.len())..].iter().collect();
        let submit = !matches!(entry, Entry::Filter(_));
        let space = if submit && !after.starts_with(char::is_whitespace) { " " } else { "" };
        let caret = before.chars().count() + printed.chars().count() + usize::from(submit);
        Some(Taken { text: format!("{before}{printed}{space}{after}"), caret, submit })
    }
}

fn dates(term: &str, now: DateTime) -> Vec<Entry> {
    let term = term.trim().to_lowercase();
    if term.is_empty() {
        let day = |day, value: String| Entry::Date { day: Some(day), value };
        let yesterday = now.date().yesterday().unwrap_or(now.date());
        return vec![
            day(Day::Today, now.date().to_string()),
            day(Day::Yesterday, yesterday.to_string()),
            day(Day::Now, format!("{}T{:02}:{:02}", now.date(), now.hour(), now.minute())),
        ];
    }
    let (mut exact, mut prefixed, mut spread) = (Vec::new(), Vec::new(), Vec::new());
    for word in date_words(now.date()) {
        let low = word.to_lowercase();
        if low == term {
            exact.push(word);
        } else if low.starts_with(&term) {
            prefixed.push(word);
        } else if scattered(&term, &low) {
            spread.push(word);
        }
    }
    exact
        .into_iter()
        .chain(prefixed)
        .chain(spread)
        .take(MOST_DATES)
        .map(|value| Entry::Date { day: None, value })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    const ADA: &str = "ada";
    const BO: &str = "bo";

    fn serves_all(_: Fill) -> bool {
        true
    }

    fn pool<'a>(serves: &'a dyn Fn(Fill) -> bool) -> Pool<'a> {
        Pool {
            serves,
            members: vec![
                (MemberId::parse(ADA).unwrap(), "Ada".into()),
                (MemberId::parse(BO).unwrap(), "Bo Peep".into()),
            ],
            channels: vec![
                (TimelineId::parse("tl-general").unwrap(), "general".into()),
                (TimelineId::parse("tl-music").unwrap(), "music".into()),
            ],
            now: jiff::civil::date(2026, 12, 14).at(9, 5, 0, 0),
            recent: vec!["from:ada game".into(), "night".into()],
        }
    }

    fn at(text: &str, caret: usize) -> Option<Suggestions> {
        Suggestions::at(text, caret, &pool(&serves_all))
    }

    fn keys(suggestions: &Suggestions) -> Vec<&'static str> {
        suggestions
            .entries
            .iter()
            .filter_map(|entry| match entry {
                Entry::Filter(key) => Some(key.text()),
                _ => None,
            })
            .collect()
    }

    #[test]
    fn an_empty_word_offers_every_key_the_wire_fills_and_a_typed_one_those_that_hold_it() {
        let all = at("", 0).unwrap();
        assert_eq!((all.section, all.key, all.starts_on()), (Section::Filters, None, None));
        assert_eq!(keys(&all), ["from", "has", "before", "on", "during", "after", "in", "pinned"]);
        assert_eq!(keys(&at("hello fr", 8).unwrap()), ["from"]);
        assert_eq!(keys(&at("a", 1).unwrap()), ["has", "after"]);
        assert_eq!(at("xyz", 3), None);
        assert_eq!(at("-fr", 3), None);
        assert_eq!(at("hello ", 6).unwrap().section, Section::Filters);
    }

    #[test]
    fn a_key_the_server_does_not_serve_or_the_wire_lacks_is_never_offered() {
        let no_pins = |fill: Fill| fill != Fill::Pinned;
        let held = Suggestions::at("", 0, &pool(&no_pins)).unwrap();
        assert!(!keys(&held).contains(&"pinned"));
        assert_eq!(Suggestions::at("pinned:", 7, &pool(&no_pins)), None);
        for lacking in ["mentions:", "sort:", "-from:", "scope:"] {
            assert_eq!(at(lacking, lacking.len()), None, "{lacking}");
        }
    }

    #[test]
    fn the_caret_picks_the_word_and_a_key_picks_the_section() {
        let users = at("from:", 5).unwrap();
        assert_eq!((users.section, users.key, users.starts_on()), (Section::Users, Some(Key::From), Some(0)));
        let names: Vec<_> = users
            .entries
            .iter()
            .map(|entry| match entry {
                Entry::Member { name, .. } => name.as_str(),
                _ => "",
            })
            .collect();
        assert_eq!(names, ["Ada", "Bo Peep"]);
        let narrowed = at("from:pe", 7).unwrap();
        assert_eq!(narrowed.entries.len(), 1);
        assert_eq!(at("in:mu", 5).unwrap().section, Section::Channels);
        assert_eq!(at("has:", 4).unwrap().section, Section::Values);
        assert_eq!(at("during:", 7).unwrap().section, Section::Dates);
        assert_eq!(at("pinned:t", 8).unwrap().entries, [Entry::Value("true")]);
        // The caret is in the first word of two: the second is not its word.
        let first = at("from:a in:", 6).unwrap();
        assert_eq!((first.section, first.word), (Section::Users, (0, 6)));
        assert_eq!(at("from:zzz", 8), None);
        assert_eq!(at("link:x", 6), None);
    }

    #[test]
    fn a_date_key_offers_three_days_then_the_words_it_matches() {
        let days = at("before:", 7).unwrap();
        let values: Vec<_> = days
            .entries
            .iter()
            .map(|entry| match entry {
                Entry::Date { day, value } => (*day, value.as_str()),
                _ => (None, ""),
            })
            .collect();
        assert_eq!(
            values,
            [
                (Some(Day::Today), "2026-12-14"),
                (Some(Day::Yesterday), "2026-12-13"),
                (Some(Day::Now), "2026-12-14T09:05")
            ]
        );
        let words = at("after:mond", 10).unwrap();
        assert_eq!(words.entries.first(), Some(&Entry::Date { day: None, value: "monday".into() }));
        assert!(words.entries.len() <= MOST_DATES);
    }

    #[test]
    fn an_empty_word_lists_the_recent_searches_after_the_keys_and_taking_one_replaces_the_text_and_asks_it() {
        let all = at("", 0).unwrap();
        assert_eq!(all.recent_from(), Some(8));
        assert_eq!(all.entries[8], Entry::Recent("from:ada game".into()));
        let taken = all.take("hello ", 8).unwrap();
        assert_eq!((taken.text.as_str(), taken.caret, taken.submit), ("from:ada game", 13, true));
        assert_eq!(at("hello ", 6).unwrap().recent_from(), Some(8), "any empty word, whatever the text before it");
        assert_eq!(at("fr", 2).unwrap().recent_from(), None, "a typed word offers keys alone");
        assert_eq!(at("from:", 5).unwrap().recent_from(), None);
        let none = Suggestions::at("", 0, &Pool { recent: Vec::new(), ..pool(&serves_all) }).unwrap();
        assert_eq!(none.recent_from(), None);
        let many = Pool { recent: (0..9).map(|at| at.to_string()).collect(), ..pool(&serves_all) };
        let shown = Suggestions::at("", 0, &many).unwrap();
        assert_eq!(shown.entries.len() - 8, MOST_RECENT, "only the first few are offered");
    }

    #[test]
    fn taking_an_entry_prints_the_filter_through_the_grammar_and_keeps_the_rest() {
        let from = at("hi fr", 5).unwrap();
        let taken = from.take("hi fr", 0).unwrap();
        assert_eq!((taken.text.as_str(), taken.caret, taken.submit), ("hi from:", 8, false));
        let text = "from:bo in:music";
        let member = at(text, 7).unwrap().take(text, 0).unwrap();
        assert_eq!((member.text.as_str(), member.caret, member.submit), (r#"from:"Bo Peep" in:music"#, 15, true));
        let tail = at("has:", 4).unwrap().take("has:", 2).unwrap();
        assert_eq!((tail.text.as_str(), tail.caret, tail.submit), ("has:file ", 9, true));
        let channel = at("x in:", 5).unwrap().take("x in:", 1).unwrap();
        assert_eq!(channel.text, "x in:music ");
        let day = at("on:", 3).unwrap().take("on:", 1).unwrap();
        assert_eq!(day.text, "on:2026-12-13 ");
    }
}
