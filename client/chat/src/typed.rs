//! What is typed in the search field, read by its grammar: free words and `key:value` filters, one owner
//! both ways. A key says which field of the wire's `Search` it fills, if any; a key the wire lacks is read and kept
//! but fills nothing, and is never offered.

use jiff::civil::Date;
use jiff::tz::TimeZone;
use proto::rules::Holding;
use terms::{MemberId, TimelineId};

/// The quotation marks a value may be wrapped in.
const QUOTES: [char; 7] = ['"', '\u{201c}', '\u{201d}', '\u{201f}', '\u{2033}', '\u{00ab}', '\u{00bb}'];

/// The earliest year a date word names.
const YEAR_FLOOR: i16 = 2015;

/// Which field of the wire's `Search` a key fills.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Fill {
    /// `author_ids`.
    AuthorIds,
    /// `has`.
    Has,
    /// `sent_after`.
    SentAfter,
    /// `sent_before`.
    SentBefore,
    /// `pinned`.
    Pinned,
    /// `timeline_id`.
    TimelineId,
}

/// What a key's value is chosen from, as the suggestions offer it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Chosen {
    /// A member.
    Member,
    /// A channel.
    Channel,
    /// A date or a period.
    Date,
    /// One of a few words.
    Word,
    /// Anything typed.
    Free,
}

/// A filter's key: the whole set, the wire's part of it filling a field.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Key {
    /// `from:`, the author.
    From,
    /// `mentions:`.
    Mentions,
    /// `in:`, a channel.
    In,
    /// `has:`, what a message holds.
    Has,
    /// `before:`.
    Before,
    /// `on:`, as `during:`.
    On,
    /// `during:`.
    During,
    /// `after:`.
    After,
    /// `pinned:`.
    Pinned,
    /// `author-type:`.
    AuthorType,
    /// `link:`, a link's host.
    Link,
    /// `filename:`.
    Filename,
    /// `ext:`, a file's extension.
    Ext,
    /// `sort:`.
    Sort,
    /// `order:`.
    Order,
    /// `embed-type:`.
    EmbedType,
    /// `embed-provider:`.
    EmbedProvider,
    /// `mature:`.
    Mature,
    /// `last:`.
    Last,
    /// `beforeid:`.
    BeforeId,
    /// `afterid:`.
    AfterId,
    /// `any:`.
    Any,
    /// `scope:`.
    Scope,
}

impl Key {
    /// Every key, in the order the filters are listed.
    pub const ALL: [Key; 23] = [
        Key::From,
        Key::Mentions,
        Key::Has,
        Key::Before,
        Key::On,
        Key::During,
        Key::After,
        Key::In,
        Key::Pinned,
        Key::AuthorType,
        Key::Link,
        Key::Filename,
        Key::Ext,
        Key::Sort,
        Key::Order,
        Key::EmbedType,
        Key::EmbedProvider,
        Key::Mature,
        Key::Last,
        Key::BeforeId,
        Key::AfterId,
        Key::Any,
        Key::Scope,
    ];

    /// The key as typed, without its colon.
    pub fn text(self) -> &'static str {
        match self {
            Key::From => "from",
            Key::Mentions => "mentions",
            Key::In => "in",
            Key::Has => "has",
            Key::Before => "before",
            Key::On => "on",
            Key::During => "during",
            Key::After => "after",
            Key::Pinned => "pinned",
            Key::AuthorType => "author-type",
            Key::Link => "link",
            Key::Filename => "filename",
            Key::Ext => "ext",
            Key::Sort => "sort",
            Key::Order => "order",
            Key::EmbedType => "embed-type",
            Key::EmbedProvider => "embed-provider",
            Key::Mature => "mature",
            Key::Last => "last",
            Key::BeforeId => "beforeid",
            Key::AfterId => "afterid",
            Key::Any => "any",
            Key::Scope => "scope",
        }
    }

    /// Whether a minus in front of it keeps its meaning: it says "not".
    pub fn excludable(self) -> bool {
        matches!(
            self,
            Key::From
                | Key::Mentions
                | Key::In
                | Key::Has
                | Key::EmbedType
                | Key::EmbedProvider
                | Key::Link
                | Key::Filename
                | Key::Ext
        )
    }

    /// The fields of `Search` it fills, none while the wire lacks what it asks (ROADMAP 424a, 424b and 300 add them).
    pub fn fills(self, exclude: bool) -> &'static [Fill] {
        match (self, exclude) {
            (Key::From, false) => &[Fill::AuthorIds],
            (Key::Has, false) => &[Fill::Has],
            (Key::Before, _) => &[Fill::SentBefore],
            (Key::After, _) => &[Fill::SentAfter],
            (Key::On | Key::During, _) => &[Fill::SentAfter, Fill::SentBefore],
            (Key::Pinned, _) => &[Fill::Pinned],
            (Key::In, false) => &[Fill::TimelineId],
            _ => &[],
        }
    }

    /// Whether the suggestions offer it: it fills a field, and the server serves each field it fills.
    pub fn offered(self, serves: impl Fn(Fill) -> bool) -> bool {
        let fills = self.fills(false);
        !fills.is_empty() && fills.iter().all(|fill| serves(*fill))
    }

    /// What its value is chosen from.
    pub fn chosen(self) -> Chosen {
        match self {
            Key::From | Key::Mentions => Chosen::Member,
            Key::In => Chosen::Channel,
            Key::Before | Key::On | Key::During | Key::After => Chosen::Date,
            Key::Has | Key::Pinned | Key::AuthorType | Key::Sort | Key::Order => Chosen::Word,
            _ => Chosen::Free,
        }
    }

    /// What a `has:` or a `pinned:` is offered as: the words its value is chosen from, none for another key.
    pub fn words(self) -> Vec<&'static str> {
        match self {
            Key::Has => HAS_WORDS.iter().map(|(word, _)| *word).collect(),
            Key::Pinned => vec!["true", "false"],
            _ => Vec::new(),
        }
    }

    fn of(text: &str) -> Option<Key> {
        let lower = text.to_lowercase();
        Key::ALL.into_iter().find(|key| key.text() == lower)
    }
}

/// What a `has:` is offered as, with the wire's kind of it.
pub const HAS_WORDS: [(&str, Holding); 3] =
    [("image", Holding::Picture), ("link", Holding::Link), ("file", Holding::File)];

/// One filter as typed.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Filter {
    /// Its key.
    pub key: Key,
    /// Whether it says "not".
    pub exclude: bool,
    /// Its value, unquoted; empty while it is still to be typed.
    pub value: String,
}

/// A stretch of what is typed.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Part {
    /// A word to find in a message, as typed.
    Word(String),
    /// A filter.
    Filter(Filter),
}

/// A typed search: its words and filters in the order typed.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Typed {
    /// Its parts.
    pub parts: Vec<Part>,
}

/// Who and what a typed name stands for, as the window knows them.
pub trait Names {
    /// The members named `name`, whatever the capitals: every one that bears it.
    fn members(&self, name: &str) -> Vec<MemberId>;
    /// This account.
    fn me(&self) -> Option<MemberId>;
    /// The timeline of the channel named `name`.
    fn channel(&self, name: &str) -> Option<TimelineId>;
}

/// A search as the wire asks it: the fields the typed filters fill.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Fields {
    /// The words to find, joined by spaces.
    pub words: String,
    /// `author_ids`.
    pub author_ids: Vec<MemberId>,
    /// `has`.
    pub has: Vec<Holding>,
    /// `sent_after`.
    pub sent_after: Option<i64>,
    /// `sent_before`.
    pub sent_before: Option<i64>,
    /// `pinned`.
    pub pinned: Option<bool>,
    /// The channels' timelines, a list; the wire's `timeline_id` holds one of them at most.
    pub timelines: Vec<TimelineId>,
}

fn quoted(value: &str) -> String {
    if !value.chars().any(|ch| ch == ' ' || ch == '\\' || QUOTES.contains(&ch)) {
        return value.to_owned();
    }
    let mut out = String::from('"');
    for ch in value.chars() {
        if ch == '"' || ch == '\\' {
            out.push('\\');
        }
        out.push(ch);
    }
    out.push('"');
    out
}

/// The filter key at the start of `text`, with where its value starts.
fn key_at(text: &[char]) -> Option<(Key, bool, usize)> {
    let exclude = text.first() == Some(&'-');
    let from = usize::from(exclude);
    let colon = text[from..].iter().position(|ch| *ch == ':' || *ch == ' ')? + from;
    if text[colon] != ':' || colon == from {
        return None;
    }
    let key = Key::of(&text[from..colon].iter().collect::<String>())?;
    (!exclude || key.excludable()).then_some((key, exclude, colon + 1))
}

/// A value from the start of `text`: to the first space outside quotes, unquoted and unescaped; and its length.
fn value_at(text: &[char]) -> (String, usize) {
    let (mut value, mut inside, mut escaped, mut at) = (String::new(), false, false, 0);
    while let Some(&ch) = text.get(at) {
        if escaped {
            escaped = false;
            value.push(ch);
        } else if ch == '\\' {
            escaped = true;
        } else if QUOTES.contains(&ch) {
            inside = !inside;
        } else if ch == ' ' && !inside {
            break;
        } else {
            value.push(ch);
        }
        at += 1;
    }
    (value, at)
}

impl Typed {
    /// What `text` says. Every text is one: a word that is no `key:` is a word.
    pub fn parse(text: &str) -> Typed {
        let chars: Vec<char> = text.chars().collect();
        let (mut parts, mut at) = (Vec::new(), 0);
        while at < chars.len() {
            if chars[at] == ' ' {
                at += 1;
                continue;
            }
            let Some((key, exclude, value_from)) = key_at(&chars[at..]) else {
                let end = chars[at..].iter().position(|ch| *ch == ' ').map_or(chars.len(), |n| at + n);
                parts.push(Part::Word(chars[at..end].iter().collect()));
                at = end;
                continue;
            };
            let mut start = at + value_from;
            while chars.get(start) == Some(&' ') {
                start += 1;
            }
            // Spaces after the colon belong to the value, unless what follows is the next filter.
            let pending = start >= chars.len() || (start > at + value_from && key_at(&chars[start..]).is_some());
            if pending {
                parts.push(Part::Filter(Filter { key, exclude, value: String::new() }));
                at += value_from;
            } else {
                let (value, length) = value_at(&chars[start..]);
                parts.push(Part::Filter(Filter { key, exclude, value }));
                at = start + length;
            }
        }
        Typed { parts }
    }

    /// The filters, in the order typed.
    pub fn filters(&self) -> impl Iterator<Item = &Filter> {
        self.parts.iter().filter_map(|part| match part {
            Part::Filter(filter) => Some(filter),
            Part::Word(_) => None,
        })
    }

    /// The words, joined by spaces.
    pub fn words(&self) -> String {
        let words: Vec<&str> = self
            .parts
            .iter()
            .filter_map(|part| match part {
                Part::Word(word) => Some(word.as_str()),
                Part::Filter(_) => None,
            })
            .collect();
        words.join(" ")
    }

    /// The fields of `Search` it fills: a filter whose value names nothing known and a key the wire lacks fill
    /// nothing. `now` is seconds since the epoch.
    pub fn fields(&self, names: &dyn Names, zone: &TimeZone, now: i64) -> Fields {
        let mut fields = Fields { words: self.words(), ..Fields::default() };
        for filter in self.filters().filter(|filter| !filter.value.is_empty()) {
            if filter.key.fills(filter.exclude).is_empty() {
                continue;
            }
            match filter.key {
                Key::From => {
                    for name in split(&filter.value) {
                        let ids = if name.eq_ignore_ascii_case("@me") {
                            names.me().into_iter().collect()
                        } else {
                            names.members(&name)
                        };
                        for id in ids {
                            if !fields.author_ids.contains(&id) {
                                fields.author_ids.push(id);
                            }
                        }
                    }
                }
                Key::Has => {
                    for word in split(&filter.value) {
                        let held = HAS_WORDS.iter().find(|(name, _)| name.eq_ignore_ascii_case(&word));
                        if let Some((_, holding)) = held.filter(|(_, holding)| !fields.has.contains(holding)) {
                            fields.has.push(*holding);
                        }
                    }
                }
                Key::Pinned => {
                    fields.pinned = match filter.value.to_lowercase().as_str() {
                        "true" | "yes" | "1" => Some(true),
                        "false" | "no" | "0" => Some(false),
                        _ => fields.pinned,
                    };
                }
                Key::In => {
                    for timeline in split(&filter.value).iter().filter_map(|name| names.channel(name)) {
                        if !fields.timelines.contains(&timeline) {
                            fields.timelines.push(timeline);
                        }
                    }
                }
                Key::Before | Key::After | Key::On | Key::During => {
                    let Some((start, end)) = span(&filter.value, zone, now) else { continue };
                    match filter.key {
                        Key::Before => fields.sent_before = Some(start),
                        Key::After => fields.sent_after = Some(end),
                        _ => {
                            fields.sent_after = Some(start);
                            fields.sent_before = Some(if end > start { end } else { start + 86_400 });
                        }
                    }
                }
                _ => {}
            }
        }
        fields
    }
}

impl std::fmt::Display for Typed {
    fn fmt(&self, out: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        for (index, part) in self.parts.iter().enumerate() {
            if index > 0 {
                out.write_str(" ")?;
            }
            match part {
                Part::Word(word) => out.write_str(word)?,
                Part::Filter(filter) => write!(out, "{filter}")?,
            }
        }
        Ok(())
    }
}

impl std::fmt::Display for Filter {
    fn fmt(&self, out: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let minus = if self.exclude { "-" } else { "" };
        write!(out, "{minus}{}:{}", self.key.text(), quoted(&self.value))
    }
}

/// A value's items: split at commas outside quotes, each trimmed.
fn split(value: &str) -> Vec<String> {
    let (mut items, mut item, mut inside) = (Vec::new(), String::new(), false);
    for ch in value.chars() {
        match ch {
            ch if QUOTES.contains(&ch) => inside = !inside,
            ',' if !inside => items.push(std::mem::take(&mut item)),
            ch => item.push(ch),
        }
    }
    items.push(item);
    items.into_iter().map(|item| item.trim().to_owned()).filter(|item| !item.is_empty()).collect()
}

const MONTHS: [&str; 12] = [
    "january",
    "february",
    "march",
    "april",
    "may",
    "june",
    "july",
    "august",
    "september",
    "october",
    "november",
    "december",
];
const WEEKDAYS: [&str; 7] = ["monday", "tuesday", "wednesday", "thursday", "friday", "saturday", "sunday"];

/// The date words a person may type, newest year first: what the Date options complete.
pub fn date_words(today: Date) -> Vec<String> {
    let years = (YEAR_FLOOR..=today.year()).rev().map(|year| year.to_string());
    let words = ["today", "yesterday", "week", "month", "year"].into_iter().map(str::to_owned);
    words.chain(years).chain(MONTHS.map(str::to_owned)).chain(WEEKDAYS.map(str::to_owned)).collect()
}

fn midnight(date: Date, zone: &TimeZone) -> Option<i64> {
    zone.to_zoned_datetime(date.at(0, 0, 0, 0)).ok().map(|zoned| zoned.timestamp().as_second())
}

fn day(date: Date, zone: &TimeZone) -> Option<(i64, i64)> {
    Some((midnight(date, zone)?, midnight(date.tomorrow().ok()?, zone)?))
}

/// The period a date word or a date names, as seconds since the epoch: from its first second to the next period's.
fn one_span(word: &str, zone: &TimeZone, now: i64) -> Option<(i64, i64)> {
    let today = crate::local(now, zone)?.date();
    let lower = word.trim().to_lowercase();
    match lower.as_str() {
        "" => return None,
        "today" => return day(today, zone),
        "yesterday" => return day(today.yesterday().ok()?, zone),
        "week" => {
            let back = i64::from(today.weekday().to_monday_zero_offset());
            let first = today.checked_sub(jiff::Span::new().days(back)).ok()?;
            return Some((midnight(first, zone)?, midnight(first.checked_add(jiff::Span::new().days(7)).ok()?, zone)?));
        }
        "month" => {
            let first = today.first_of_month();
            return Some((
                midnight(first, zone)?,
                midnight(first.checked_add(jiff::Span::new().months(1)).ok()?, zone)?,
            ));
        }
        "year" => {
            let first = Date::new(today.year(), 1, 1).ok()?;
            return Some((midnight(first, zone)?, midnight(Date::new(today.year() + 1, 1, 1).ok()?, zone)?));
        }
        _ => {}
    }
    if let Some(month) = MONTHS.iter().position(|name| *name == lower) {
        let first = Date::new(today.year(), i8::try_from(month + 1).ok()?, 1).ok()?;
        return Some((midnight(first, zone)?, midnight(first.checked_add(jiff::Span::new().months(1)).ok()?, zone)?));
    }
    if let Some(index) = WEEKDAYS.iter().position(|name| *name == lower) {
        let back = i64::from(today.weekday().to_monday_zero_offset());
        let first = today.checked_sub(jiff::Span::new().days(back)).ok()?;
        return day(first.checked_add(jiff::Span::new().days(i64::try_from(index).ok()?)).ok()?, zone);
    }
    if lower.len() == 4 && lower.bytes().all(|byte| byte.is_ascii_digit()) {
        let year: i16 = lower.parse().ok().filter(|year| (YEAR_FLOOR..=today.year()).contains(year))?;
        return Some((midnight(Date::new(year, 1, 1).ok()?, zone)?, midnight(Date::new(year + 1, 1, 1).ok()?, zone)?));
    }
    let (date, time) = lower.split_once(['t', '_', ' ']).map_or((lower.as_str(), None), |(d, t)| (d, Some(t)));
    let digits: String = date.chars().filter(char::is_ascii_digit).collect();
    let separated = date.chars().all(|ch| ch.is_ascii_digit() || ch == '-') && (date.len() == 10 || date.len() == 8);
    if !separated || digits.len() != 8 {
        return None;
    }
    let year: i16 = digits.get(0..4)?.parse().ok()?;
    let (month, day_of): (i8, i8) = (digits.get(4..6)?.parse().ok()?, digits.get(6..8)?.parse().ok()?);
    let date = Date::new(year, month, day_of).ok()?;
    let Some(time) = time else { return day(date, zone) };
    let (hour, minute) = time.split_once(':')?;
    let at = date.at(hour.parse().ok()?, minute.parse().ok()?, 0, 0);
    let second = zone.to_zoned_datetime(at).ok()?.timestamp().as_second();
    Some((second, second))
}

/// The seconds a `before:`, `after:` or `during:` value spans: one period, or two joined by `..`.
fn span(value: &str, zone: &TimeZone, now: i64) -> Option<(i64, i64)> {
    let Some((first, last)) = value.split_once("..") else { return one_span(value, zone, now) };
    Some((one_span(first, zone, now)?.0, one_span(last, zone, now)?.1))
}

#[cfg(test)]
mod tests {
    use super::*;

    const ADA: &str = "ada";
    const GENERAL: &str = "general";
    const RANDOM: &str = "random";

    struct Known;

    impl Names for Known {
        fn members(&self, name: &str) -> Vec<MemberId> {
            if name.eq_ignore_ascii_case("Ada Lovelace") || name.eq_ignore_ascii_case(ADA) {
                MemberId::parse(ADA).into_iter().collect()
            } else {
                Vec::new()
            }
        }
        fn me(&self) -> Option<MemberId> {
            MemberId::parse("me")
        }
        fn channel(&self, name: &str) -> Option<TimelineId> {
            [GENERAL, RANDOM].into_iter().find(|known| name.eq_ignore_ascii_case(known)).and_then(TimelineId::parse)
        }
    }

    // 2026-12-14 12:00 UTC, a Monday.
    const NOW: i64 = 1_797_249_600;

    fn fields(text: &str) -> Fields {
        Typed::parse(text).fields(&Known, &TimeZone::UTC, NOW)
    }

    #[test]
    fn what_is_typed_reads_into_words_and_filters_and_prints_back_to_the_same_text() {
        for text in [
            "dice night",
            "from:ada has:link dice",
            "from:\"Ada Lovelace\" -in:general after:2026-01-01",
            "pinned:true",
            "from:",
            "has:image,file before:2026-12-01..2026-12-05 sort:relevance",
        ] {
            assert_eq!(Typed::parse(text).to_string(), text, "{text}");
        }
        assert_eq!(Typed::parse("  from:   ada   dice ").to_string(), "from:ada dice", "spaces are one");
        assert_eq!(Typed::parse("nokey:value from:ada").words(), "nokey:value", "an unknown key is a word");
        let quoted = Typed::parse("from:\"Ada \\\"Bug\\\" Lovelace\"");
        assert_eq!(quoted.filters().next().map(|filter| filter.value.as_str()), Some("Ada \"Bug\" Lovelace"));
        assert_eq!(Typed::parse(&quoted.to_string()), quoted);
        let pending = Typed::parse("from: has:link");
        assert_eq!(pending.filters().map(|filter| filter.value.as_str()).collect::<Vec<_>>(), ["", "link"]);
    }

    #[test]
    fn each_key_names_the_wire_field_it_fills_and_one_the_wire_lacks_fills_none() {
        let fills: Vec<(Key, bool, Vec<Fill>)> = Key::ALL
            .into_iter()
            .flat_map(|key| [(key, false), (key, true)])
            .filter(|(key, exclude)| !exclude || key.excludable())
            .map(|(key, exclude)| (key, exclude, key.fills(exclude).to_vec()))
            .filter(|(_, _, fills)| !fills.is_empty())
            .collect();
        assert_eq!(
            fills,
            [
                (Key::From, false, vec![Fill::AuthorIds]),
                (Key::Has, false, vec![Fill::Has]),
                (Key::Before, false, vec![Fill::SentBefore]),
                (Key::On, false, vec![Fill::SentAfter, Fill::SentBefore]),
                (Key::During, false, vec![Fill::SentAfter, Fill::SentBefore]),
                (Key::After, false, vec![Fill::SentAfter]),
                (Key::In, false, vec![Fill::TimelineId]),
                (Key::Pinned, false, vec![Fill::Pinned]),
            ]
        );
        assert!(Key::Mentions.fills(false).is_empty() && Key::From.fills(true).is_empty());
    }

    #[test]
    fn only_a_key_that_fills_a_field_the_server_serves_is_offered() {
        let all: Vec<Key> = Key::ALL.into_iter().filter(|key| key.offered(|_| true)).collect();
        assert_eq!(all, [Key::From, Key::Has, Key::Before, Key::On, Key::During, Key::After, Key::In, Key::Pinned]);
        let no_dates: Vec<Key> =
            Key::ALL.into_iter().filter(|key| key.offered(|fill| fill != Fill::SentBefore)).collect();
        assert_eq!(no_dates, [Key::From, Key::Has, Key::After, Key::In, Key::Pinned]);
    }

    #[test]
    fn the_typed_filters_fill_the_search_and_what_names_nothing_fills_nothing() {
        let found = fields("dice from:\"Ada Lovelace\",@me has:link,image,nothing pinned:false in:general in:other");
        assert_eq!(found.words, "dice");
        assert_eq!(found.author_ids, [MemberId::parse(ADA).unwrap(), MemberId::parse("me").unwrap()]);
        assert_eq!(found.has, [Holding::Link, Holding::Picture]);
        assert_eq!((found.pinned, found.timelines), (Some(false), TimelineId::parse(GENERAL).into_iter().collect()));
        let channels = fields("in:nowhere,general in:random in:GENERAL").timelines;
        assert_eq!(channels, [GENERAL, RANDOM].map(|name| TimelineId::parse(name).unwrap()), "each named");
        let none = fields("from:stranger in:nowhere pinned:maybe after:someday mentions:ada -from:ada");
        assert_eq!(none, Fields { words: String::new(), ..Fields::default() });
    }

    #[test]
    fn dates_name_the_seconds_they_bound() {
        let day = 86_400;
        let today = NOW - NOW % day;
        assert_eq!((fields("after:today").sent_after, fields("after:today").sent_before), (Some(today + day), None));
        assert_eq!(fields("before:today").sent_before, Some(today));
        let yesterday = fields("during:yesterday");
        assert_eq!((yesterday.sent_after, yesterday.sent_before), (Some(today - day), Some(today)));
        let monday = fields("on:monday");
        assert_eq!((monday.sent_after, monday.sent_before), (Some(today), Some(today + day)));
        let range = fields("during:2026-12-01..2026-12-02");
        assert_eq!(range.sent_before.zip(range.sent_after).map(|(before, after)| before - after), Some(2 * day));
        let instant = fields("during:2026-12-14T09:30");
        assert_eq!(instant.sent_after, Some(today + 9 * 3_600 + 1_800));
        assert_eq!(instant.sent_before, instant.sent_after.map(|after| after + day));
        assert_eq!(fields("after:2014").sent_after, None, "before the floor");
        assert_eq!(fields("after:20261201").sent_after, fields("after:2026-12-01").sent_after);
    }
}
