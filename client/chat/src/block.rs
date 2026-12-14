//! What a line of a message is by how it opens: a heading, subtext, a list item, a quote or an alert's line. The
//! markers are left out of the text drawn; the line keeps what they said.

/// The most levels a list nests.
pub const MOST_LEVELS: u8 = 9;

/// The widest a number of an ordered list's item is read, in digits.
const MOST_DIGITS: usize = 9;

/// How a line is set apart from the words round it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Line {
    /// `# ` to `#### ` and its words: the level, 1 the largest.
    Heading(u8),
    /// `-# ` and its words, small and muted.
    Subtext,
    /// A list item.
    Item(Item),
    /// The first line of an alert, `[!NOTE]`: the alert's kind is the style's.
    AlertTitle,
}

/// A list item.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Item {
    /// How many lists it is inside: 0 at the margin, [`MOST_LEVELS`] less one at most.
    pub depth: u8,
    /// Its number in an ordered list, the first as written and the rest counting on; none in an unordered one.
    pub ordinal: Option<u32>,
    /// The digits of the largest number in its list, so every item of an ordered list stands as far in; 0 in an
    /// unordered list.
    pub digits: u8,
}

/// What an alert is, by its first line `[!NOTE]`, `[!TIP]`, `[!IMPORTANT]`, `[!WARNING]` or `[!CAUTION]`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Alert {
    /// `[!NOTE]`.
    Note,
    /// `[!TIP]`.
    Tip,
    /// `[!IMPORTANT]`.
    Important,
    /// `[!WARNING]`.
    Warning,
    /// `[!CAUTION]`.
    Caution,
}

impl Alert {
    /// The alert `line` names, in any case, with blanks round it.
    fn named(line: &str) -> Option<Alert> {
        let word = line.trim().strip_prefix("[!")?.strip_suffix(']')?;
        [
            ("note", Alert::Note),
            ("tip", Alert::Tip),
            ("important", Alert::Important),
            ("warning", Alert::Warning),
            ("caution", Alert::Caution),
        ]
        .into_iter()
        .find(|(name, _)| word.eq_ignore_ascii_case(name))
        .map(|(_, alert)| alert)
    }
}

/// What a line is, before its list is known to its end.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct Ctx {
    pub(crate) quote: bool,
    pub(crate) alert: Option<Alert>,
    pub(crate) line: Option<Line>,
    /// For an item, which list of the body it is in.
    pub(crate) list: usize,
}

impl Ctx {
    /// The line with its list's width known.
    pub(crate) fn settled(self, lists: &[u8]) -> Ctx {
        match self.line {
            Some(Line::Item(item)) if item.ordinal.is_some() => Ctx {
                line: Some(Line::Item(Item { digits: lists.get(self.list).copied().unwrap_or(1), ..item })),
                ..self
            },
            _ => self,
        }
    }
}

/// An item of a list still going, by its depth.
#[derive(Clone, Copy, Debug)]
struct Level {
    ordered: bool,
    ordinal: u32,
    list: usize,
}

/// What the lines read so far say of the next.
#[derive(Debug, Default)]
pub(crate) struct Lines {
    rest_quote: bool,
    quoted_before: bool,
    alert: Option<Alert>,
    levels: Vec<Option<Level>>,
    /// The widest number of each ordered list, in digits.
    pub(crate) lists: Vec<u8>,
}

fn blank(text: &str) -> bool {
    text.lines().next().is_none_or(|line| line.trim().is_empty())
}

fn digits(mut number: u32) -> u8 {
    let mut count = 1;
    while number >= 10 {
        number /= 10;
        count += 1;
    }
    count
}

impl Lines {
    /// The line that starts at `at` of `text`, and how many bytes of its markers to leave out.
    pub(crate) fn start(&mut self, text: &str, at: usize) -> (Ctx, usize) {
        let rest = text.get(at..).unwrap_or_default();
        let (mut ctx, mut skip) = (Ctx::default(), 0);
        let mut quoted = self.rest_quote;
        if !quoted {
            if rest.starts_with(">>> ") {
                self.rest_quote = true;
                (quoted, skip) = (true, 4);
            } else if rest.starts_with("> ") {
                (quoted, skip) = (true, 2);
            }
        }
        let first = quoted && !self.quoted_before;
        self.quoted_before = quoted;
        if !quoted {
            self.alert = None;
        } else if first {
            self.alert = rest.get(skip..).and_then(|line| Alert::named(line.lines().next().unwrap_or_default()));
            if self.alert.is_some() {
                ctx.line = Some(Line::AlertTitle);
            }
        }
        ctx.alert = self.alert;
        ctx.quote = quoted && self.alert.is_none();
        if ctx.line.is_none()
            && let Some((line, used, list)) = self.block(rest.get(skip..).unwrap_or_default())
        {
            ctx.line = Some(line);
            ctx.list = list;
            skip += used;
        }
        if !matches!(ctx.line, Some(Line::Item(_))) {
            self.levels.clear();
        }
        (ctx, skip)
    }

    /// The heading, subtext or item `line` opens, its markers' length in bytes, and its list.
    fn block(&mut self, line: &str) -> Option<(Line, usize, usize)> {
        let hashes = line.bytes().take_while(|&b| b == b'#').count();
        if (1..=4).contains(&hashes) && line.get(hashes..).is_some_and(|rest| rest.starts_with(' ') && !blank(rest)) {
            return Some((Line::Heading(u8::try_from(hashes).ok()?), hashes + 1, 0));
        }
        if let Some(rest) = line.strip_prefix("-# ").filter(|rest| !blank(rest)) {
            return Some((Line::Subtext, line.len() - rest.len(), 0));
        }
        let spaces = line.bytes().take_while(|&b| b == b' ').count();
        let after = line.get(spaces..)?;
        let depth = u8::try_from(spaces / 2).ok()?.min(MOST_LEVELS - 1);
        let (marker, number) = if let Some(rest) = after.strip_prefix("- ").or_else(|| after.strip_prefix("* ")) {
            (after.len() - rest.len(), None)
        } else {
            let count = after.bytes().take_while(u8::is_ascii_digit).count();
            let rest = (1..=MOST_DIGITS).contains(&count).then(|| after.get(count..)).flatten()?;
            rest.starts_with(". ").then_some(())?;
            (count + 2, Some(after.get(..count)?.parse::<u32>().ok()?))
        };
        if blank(after.get(marker..)?) {
            return None;
        }
        let ordered = number.is_some();
        self.levels.truncate(usize::from(depth) + 1);
        let before = self.levels.get(usize::from(depth)).copied().flatten().filter(|level| level.ordered == ordered);
        let (ordinal, list) = match (number, before) {
            (Some(_), Some(level)) => (Some(level.ordinal.saturating_add(1)), level.list),
            (Some(first), None) => (Some(first), self.new_list()),
            (None, Some(level)) => (None, level.list),
            (None, None) => (None, self.new_list()),
        };
        if let Some(number) = ordinal
            && let Some(widest) = self.lists.get_mut(list)
        {
            *widest = (*widest).max(digits(number));
        }
        let level = Level { ordered, ordinal: ordinal.unwrap_or(0), list };
        self.levels.resize(usize::from(depth), None);
        self.levels.push(Some(level));
        Some((Line::Item(Item { depth, ordinal, digits: 0 }), spaces + marker, list))
    }

    fn new_list(&mut self) -> usize {
        self.lists.push(1);
        self.lists.len() - 1
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn read(text: &str) -> Vec<(Option<Line>, bool, Option<Alert>, usize)> {
        let mut lines = Lines::default();
        let mut out: Vec<(Ctx, usize)> = Vec::new();
        let mut at = 0;
        while at < text.len() {
            let (ctx, skip) = lines.start(text, at);
            out.push((ctx, skip));
            at += text.get(at..).and_then(|rest| rest.find('\n')).map_or(text.len(), |end| end + 1);
        }
        out.into_iter()
            .map(|(ctx, skip)| {
                let ctx = ctx.settled(&lines.lists);
                (ctx.line, ctx.quote, ctx.alert, skip)
            })
            .collect()
    }

    fn item(depth: u8, ordinal: Option<u32>, digits: u8) -> Option<Line> {
        Some(Line::Item(Item { depth, ordinal, digits }))
    }

    #[test]
    fn a_heading_is_one_to_four_hashes_a_space_and_words() {
        assert_eq!(read("# a")[0].0, Some(Line::Heading(1)));
        assert_eq!(read("#### a")[0], (Some(Line::Heading(4)), false, None, 5));
        for not in ["##### a", "#a", "# ", "#   ", "#"] {
            assert_eq!(read(not)[0].0, None, "{not:?}");
        }
    }

    #[test]
    fn subtext_is_a_dash_hash_space_and_words() {
        assert_eq!(read("-# a")[0], (Some(Line::Subtext), false, None, 3));
        assert_eq!(read("-# ")[0].0, None);
        assert_eq!(read("-#a")[0].0, None);
    }

    #[test]
    fn a_list_item_stands_in_by_two_spaces_a_level_to_nine_levels() {
        assert_eq!(read("- a")[0], (item(0, None, 0), false, None, 2));
        assert_eq!(read("* a")[0].0, item(0, None, 0));
        assert_eq!(read("    - a")[0], (item(2, None, 0), false, None, 6));
        assert_eq!(read("  - a")[0].0, item(1, None, 0));
        assert_eq!(read(&format!("{}- a", " ".repeat(40)))[0].0, item(8, None, 0), "nine levels at most");
        for not in ["-a", "- ", "-", "1.a", "1234567890. a", "a. b"] {
            assert_eq!(read(not)[0].0, None, "{not:?}");
        }
    }

    #[test]
    fn an_ordered_list_keeps_its_first_number_and_counts_on() {
        let lines = read("8. a\n1. b\n1. c\ntext\n1. d");
        let found: Vec<_> = lines.iter().map(|line| line.0).collect();
        assert_eq!(
            found,
            [item(0, Some(8), 2), item(0, Some(9), 2), item(0, Some(10), 2), None, item(0, Some(1), 1)],
            "each list is as wide as its own largest number"
        );
    }

    #[test]
    fn a_nested_list_is_its_own_and_the_outer_one_goes_on_after_it() {
        let found: Vec<_> = read("1. a\n  - b\n  - c\n2. d").iter().map(|line| line.0).collect();
        assert_eq!(
            found,
            [item(0, Some(1), 1), item(1, None, 0), item(1, None, 0), item(0, Some(2), 1)],
            "the outer list's second item is 2"
        );
    }

    #[test]
    fn a_quote_is_a_line_or_the_rest() {
        let lines = read("> a\nb\n>>> c\nd");
        assert_eq!(lines.iter().map(|line| line.1).collect::<Vec<_>>(), [true, false, true, true]);
        assert_eq!(lines.first().map(|line| line.3), Some(2));
        assert_eq!(lines.get(2).map(|line| line.3), Some(4));
        assert!(!read(">>>no")[0].1);
    }

    #[test]
    fn an_alert_is_a_quote_whose_first_line_names_it_in_any_case() {
        let lines = read("> [!note]\n> words\n> - item\nafter");
        assert_eq!(lines[0], (Some(Line::AlertTitle), false, Some(Alert::Note), 2));
        assert_eq!(lines[1], (None, false, Some(Alert::Note), 2));
        assert_eq!(lines[2].0, item(0, None, 0), "a list inside it");
        assert_eq!(lines[2].2, Some(Alert::Note));
        assert_eq!(lines[3], (None, false, None, 0), "it ends with the quote");
        for (word, alert) in [
            ("TIP", Alert::Tip),
            ("Important", Alert::Important),
            ("WARNING", Alert::Warning),
            ("caution", Alert::Caution),
        ] {
            assert_eq!(read(&format!("> [!{word}]"))[0].2, Some(alert));
        }
        assert_eq!(read("> [!other]")[0], (None, true, None, 2));
        assert_eq!(read("> a\n> [!NOTE]")[1].2, None, "only a quote's first line says it");
        assert_eq!(read(">>> [!TIP]\nx")[1].2, Some(Alert::Tip));
    }

    #[test]
    fn a_second_alert_needs_a_line_that_is_not_a_quote_between() {
        let joined = read("> [!NOTE]\n> a\n> [!TIP]\n> b");
        assert_eq!(joined[2].2, Some(Alert::Note), "one quote is one alert, the second label is its words");
        assert_eq!(joined[2].0, None);
        let apart = read("> [!NOTE]\n> a\n\n> [!TIP]\n> b");
        assert_eq!(apart[3], (Some(Line::AlertTitle), false, Some(Alert::Tip), 2));
    }
}
