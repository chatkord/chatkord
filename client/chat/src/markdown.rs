//! The markdown messages are written in: `**bold**`, `*italic*` and `_italic_`, `__underline__`, `~~strike~~`, `` `code` ``, fenced
//! blocks, `> ` quote lines, `||spoiler||` and `\` escapes. Our own small parser, since CommonMark differs on `__` and
//! has no spoiler: code is found first and is verbatim, marks are atoms whose markers are literal, and every marker
//! used is left out of the pieces drawn.

use std::ops::Range;

use design::Syntax;

use crate::ansi::{self, Ansi};
use crate::block::{Alert, Ctx, Line, Lines};
use crate::table::{self, Cell, Source, Table, TableId};

/// How a run is drawn.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct Style {
    /// `**bold**`.
    pub bold: bool,
    /// `*italic*` or `_italic_`.
    pub italic: bool,
    /// `__underline__`.
    pub underline: bool,
    /// `~~strike~~`.
    pub strike: bool,
    /// In code, inline or a fenced block; none outside code.
    pub code: Option<Code>,
    /// Hidden until revealed, with every run of the same spoiler; none outside a spoiler.
    pub spoiler: Option<SpoilerId>,
    /// On a `> ` quote line.
    pub quote: bool,
    /// What its line is beside words: a heading, subtext, a list item; none on a line of words.
    pub line: Option<Line>,
    /// In an alert, its title line and its body.
    pub alert: Option<Alert>,
    /// In a highlighted block: what its stretch of code is; none where it is plain.
    pub syntax: Option<Syntax>,
    /// In an `ansi` block: the colours its escape sequences set; none where they set none.
    pub ansi: Option<Ansi>,
    /// One emoji, drawn in the emoji font.
    pub emoji: bool,
    /// A time token `<t:1618936830:f>`, whose text the reader's own time zone says; none outside one.
    pub time: Option<Time>,
    /// The table this run is the place of: its text is the table as written, which a front end draws as a table.
    pub table: Option<TableId>,
    /// In the shown text of a masked link `[text](url)`, which opens its target; none outside one.
    pub masked: Option<MaskedId>,
    /// Written as `<https://…>`: its brackets stand outside the link and are not drawn, and the link earns no card.
    pub bracketed: bool,
}

/// One masked link of a body: every run of its shown text carries it, and the body holds its target.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct MaskedId(pub(crate) usize);

/// A masked link `[shown](target)` of a body, in bytes: its shown text is drawn as the link and the rest of its form is
/// left out.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Form {
    pub(crate) whole: Range<usize>,
    pub(crate) shown: Range<usize>,
}

/// How a time token says its moment.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum TimeStyle {
    /// The moment itself, on the reader's calendar and clock.
    Moment(MomentStyle),
    /// `R`: how long ago or from now.
    Relative,
}

/// How a time token says the moment itself.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum MomentStyle {
    /// `t`: the clock to the minute.
    ShortTime,
    /// `T`: the clock to the second.
    LongTime,
    /// `d`: the date in digits.
    ShortDate,
    /// `D`: the date with its month named.
    LongDate,
    /// `f`, and a token with no style: the date and the clock to the minute.
    ShortDateTime,
    /// `F`: the weekday, the date and the clock to the minute.
    LongDateTime,
    /// `s`: the date in digits and the clock to the minute.
    ShortDateShortTime,
    /// `S`: the date in digits and the clock to the second.
    ShortDateMediumTime,
}

/// A moment a message names, to be said where the reader is.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Time {
    /// Seconds since the epoch.
    pub seconds: i64,
    /// How it is said.
    pub style: TimeStyle,
}

/// A span of time a relative time token counts in.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Unit {
    /// A second.
    Second,
    /// A minute.
    Minute,
    /// An hour.
    Hour,
    /// A day.
    Day,
    /// Seven days.
    Week,
    /// Thirty days.
    Month,
    /// 365 days.
    Year,
}

/// How far a moment is from another, in the largest whole unit.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Elapsed {
    /// How many of `unit`.
    pub count: u64,
    /// The unit.
    pub unit: Unit,
    /// The moment was before the other one.
    pub past: bool,
}

impl Time {
    /// How far this moment is from `now`, in seconds since the epoch: the largest whole unit among years of 365 days,
    /// months of 30, weeks, days, hours, minutes and seconds.
    pub fn elapsed(self, now: i64) -> Elapsed {
        let apart = self.seconds.saturating_sub(now);
        let seconds = apart.unsigned_abs();
        let (unit, size) = match seconds {
            31_536_000.. => (Unit::Year, 31_536_000),
            2_592_000.. => (Unit::Month, 2_592_000),
            604_800.. => (Unit::Week, 604_800),
            86_400.. => (Unit::Day, 86_400),
            3_600.. => (Unit::Hour, 3_600),
            60.. => (Unit::Minute, 60),
            _ => (Unit::Second, 1),
        };
        Elapsed { count: seconds / size, unit, past: apart < 0 }
    }
}

impl Time {
    /// The first whole second, in seconds since the epoch, at which a relative token says something other than it
    /// does at `now`; none for a token that names its moment itself, which never changes.
    pub fn next_change(self, now: i64) -> Option<i64> {
        if self.style != TimeStyle::Relative {
            return None;
        }
        let Elapsed { count, unit, past } = self.elapsed(now);
        let (size, larger) = match unit {
            Unit::Second => (1, Some(60)),
            Unit::Minute => (60, Some(3_600)),
            Unit::Hour => (3_600, Some(86_400)),
            Unit::Day => (86_400, Some(604_800)),
            Unit::Week => (604_800, Some(2_592_000)),
            Unit::Month => (2_592_000, Some(31_536_000)),
            Unit::Year => (31_536_000, None),
        };
        let count = i64::try_from(count).ok()?;
        if past {
            let more = count.checked_add(1)?.checked_mul(size)?;
            self.seconds.checked_add(larger.map_or(more, |larger| more.min(larger)))
        } else {
            self.seconds.checked_sub(count.checked_mul(size)?)?.checked_add(1)
        }
    }
}

/// The latest moment a time token names, in seconds: the end of the range a calendar holds.
const LATEST_TIME: i64 = 8_640_000_000_000;

/// The longest a time token's inside may be, its seconds' digits and `:` with a style letter, so a `<t:` never makes
/// the reader look further for its `>`.
const LONGEST_TIME_INNER: usize = "8640000000000:R".len();

/// The time token `text` starts with, `<t:` seconds, optionally `:` and a style letter, `>`: it and its length in bytes.
fn time_token(text: &str) -> Option<(Time, usize)> {
    let inner = text.strip_prefix("<t:")?;
    let close = inner.bytes().take(LONGEST_TIME_INNER + 1).position(|byte| byte == b'>')?;
    let (seconds, style) = match inner.get(..close)?.split_once(':') {
        Some((seconds, style)) => (seconds, Some(style)),
        None => (inner.get(..close)?, None),
    };
    if seconds.is_empty() || !seconds.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    let seconds: i64 = seconds.parse().ok().filter(|seconds| (1..=LATEST_TIME).contains(seconds))?;
    let style = match style {
        Some("R") => TimeStyle::Relative,
        None | Some("f") => TimeStyle::Moment(MomentStyle::ShortDateTime),
        Some("t") => TimeStyle::Moment(MomentStyle::ShortTime),
        Some("T") => TimeStyle::Moment(MomentStyle::LongTime),
        Some("d") => TimeStyle::Moment(MomentStyle::ShortDate),
        Some("D") => TimeStyle::Moment(MomentStyle::LongDate),
        Some("F") => TimeStyle::Moment(MomentStyle::LongDateTime),
        Some("s") => TimeStyle::Moment(MomentStyle::ShortDateShortTime),
        Some("S") => TimeStyle::Moment(MomentStyle::ShortDateMediumTime),
        Some(_) => return None,
    };
    Some((Time { seconds, style }, "<t:".len() + close + 1))
}

/// Which code a run is in.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Code {
    /// `` `inline` ``, in the line.
    Inline,
    /// A fenced block of its own lines; its language word is not shown.
    Block(FenceId),
}

/// One fenced block of a body: two blocks back to back are two, each in its own box.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct FenceId(usize);

/// One spoiler of a body: every run that carries it is revealed together.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct SpoilerId(usize);

/// A stretch of the text drawn one way: its bytes, its style, and the mark it is part of.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Piece {
    pub(crate) bytes: Range<usize>,
    pub(crate) style: Style,
    pub(crate) mark: Option<usize>,
}

#[derive(Clone, Debug)]
enum Token {
    Text(Range<usize>),
    Delim {
        at: usize,
        ch: char,
    },
    Code(Range<usize>),
    /// A fenced block: its shown content and the language word its fence named.
    Block(Range<usize>, Option<Range<usize>>),
    /// A mark: its index, and whether the text writes it as an autolink `<https://…>`, its brackets left out.
    Mark(usize, bool),
    /// A masked link, by its place among the body's.
    Masked(usize),
    Time(Range<usize>, Time),
    /// A table, which stands for its lines.
    Table(Box<Source>),
}

/// What a text reads as: the pieces to draw, and the tables they stand for.
pub(crate) struct Read {
    pub(crate) pieces: Vec<Piece>,
    pub(crate) tables: Vec<Table>,
}

/// The pieces of `text` to draw in order, `marks` its marks in bytes, sorted and apart.
pub(crate) fn pieces(text: &str, marks: &[Range<usize>]) -> Vec<Piece> {
    read(text, marks, &[]).pieces
}

/// `text` read once, `forms` its masked links sorted and apart: its pieces and its tables.
pub(crate) fn read(text: &str, marks: &[Range<usize>], forms: &[Form]) -> Read {
    let (tokens, lists) = tokens(text, marks, forms, 0, true);
    let mut out = Out { text, marks, forms, pieces: Vec::new(), tables: Vec::new(), spoilers: 0, fences: 0 };
    let mut from = 0;
    while from < tokens.len() {
        let ctx = tokens.get(from).map(|(_, ctx)| ctx.settled(&lists)).unwrap_or_default();
        let base = Style { quote: ctx.quote, line: ctx.line, alert: ctx.alert, ..Style::default() };
        if let Some((Token::Block(range, language), _)) = tokens.get(from) {
            out.block(range, language.as_ref(), Style { line: None, ..base });
            from += 1;
            continue;
        }
        if let Some((Token::Table(source), _)) = tokens.get(from) {
            out.table(source, Style { line: None, ..base });
            from += 1;
            continue;
        }
        let to = tokens
            .iter()
            .enumerate()
            .skip(from)
            .find(|(_, (token, c))| c.settled(&lists) != ctx || matches!(token, Token::Block(..) | Token::Table(..)))
            .map_or(tokens.len(), |(at, _)| at);
        let segment: Vec<Token> = tokens.get(from..to).unwrap_or_default().iter().map(|(t, _)| t.clone()).collect();
        out.inline(&segment, 0, segment.len(), base);
        from = to;
    }
    Read { pieces: out.pieces, tables: out.tables }
}

fn char_at(text: &str, at: usize) -> Option<char> {
    text.get(at..).and_then(|rest| rest.chars().next())
}

fn char_before(text: &str, at: usize) -> Option<char> {
    text.get(..at).and_then(|head| head.chars().next_back())
}

fn language(c: char) -> bool {
    c.is_ascii_alphanumeric() || matches!(c, '_' | '+' | '-' | '.' | '#')
}

struct Scan<'a> {
    text: &'a str,
    marks: &'a [Range<usize>],
}

impl Scan<'_> {
    fn mark_at(&self, at: usize) -> Option<usize> {
        self.marks.binary_search_by_key(&at, |mark| mark.start).ok()
    }

    /// The next byte at or after `at` outside every mark.
    fn outside(&self, at: usize) -> usize {
        let after = self.marks.partition_point(|mark| mark.end <= at);
        self.marks.get(after).filter(|mark| mark.start <= at).map_or(at, |mark| mark.end)
    }

    /// How many backticks start at `at`, stopping at a mark.
    fn ticks(&self, at: usize) -> usize {
        let bytes = self.text.as_bytes();
        let mut n = 0;
        while bytes.get(at + n) == Some(&b'`') && (n == 0 || self.mark_at(at + n).is_none()) {
            n += 1;
        }
        n
    }

    /// The first run of exactly `n` backticks at or after `from`, outside marks.
    fn closing_ticks(&self, from: usize, n: usize) -> Option<usize> {
        let mut at = self.outside(from);
        while at < self.text.len() {
            if self.text.as_bytes().get(at) == Some(&b'`') {
                let run = self.ticks(at);
                if run == n {
                    return Some(at);
                }
                at = self.outside(at + run);
            } else {
                at = self.outside(at + char_at(self.text, at).map_or(1, char::len_utf8));
            }
        }
        None
    }

    /// A fenced block opened by the three backticks at `at`: its shown content, the language word of its fence and
    /// where it ends.
    fn block(&self, at: usize) -> Option<(Range<usize>, Option<Range<usize>>, usize)> {
        let text = self.text;
        let mut start = at + 3;
        let word_end = text.get(start..)?.find(|c: char| !language(c)).map_or(text.len(), |end| start + end);
        let language = (word_end > start && text.as_bytes().get(word_end) == Some(&b'\n')).then_some(start..word_end);
        if language.is_some() {
            start = word_end + 1;
        }
        while text.as_bytes().get(start) == Some(&b'\n') {
            start += 1;
        }
        let close = self.fence(start).filter(|&close| close > start)?;
        let mut end = close;
        while end > start && text.as_bytes().get(end - 1) == Some(&b'\n') {
            end -= 1;
        }
        (end > start).then_some((start..end, language, close + 3))
    }

    /// The first three backticks at or after `from`, outside marks, which close a block.
    fn fence(&self, from: usize) -> Option<usize> {
        let mut at = self.outside(from);
        while at < self.text.len() {
            if self.text.get(at..).is_some_and(|rest| rest.starts_with("```")) {
                return Some(at);
            }
            at = self.outside(at + char_at(self.text, at).map_or(1, char::len_utf8));
        }
        None
    }
}

/// The tokens of `text` from `from`, each with what its line is, and the width of each ordered list; `blocks` says
/// whether a line may open a block (a heading, a list, a fence, a table), which the words of a table's cell may not.
fn tokens(
    text: &str,
    marks: &[Range<usize>],
    forms: &[Form],
    from: usize,
    blocks: bool,
) -> (Vec<(Token, Ctx)>, Vec<u8>) {
    let scan = Scan { text, marks };
    let mut out: Vec<(Token, Ctx)> = Vec::new();
    let mut lines = Lines::default();
    let push_text = |out: &mut Vec<(Token, Ctx)>, range: Range<usize>, quote: Ctx| {
        if let Some((Token::Text(last), q)) = out.last_mut()
            && *q == quote
            && last.end == range.start
        {
            last.end = range.end;
            return;
        }
        out.push((Token::Text(range), quote));
    };
    let (mut at, mut line_start, mut quote) = (from, blocks, Ctx::default());
    while let Some(c) = char_at(text, at) {
        if line_start {
            line_start = false;
            let (ctx, skip) = if scan.mark_at(at).is_none() { lines.start(text, at) } else { (Ctx::default(), 0) };
            quote = ctx;
            if skip > 0 {
                at += skip;
                continue;
            }
            if ctx == Ctx::default()
                && scan.mark_at(at).is_none()
                && let Some((source, end)) = table::source(text, marks, at)
            {
                out.push((Token::Table(Box::new(source)), ctx));
                at = end;
                continue;
            }
        }
        if let Ok(form) = forms.binary_search_by_key(&at, |form| form.whole.start)
            && forms.get(form).is_some_and(|form| form.whole.end <= text.len())
        {
            out.push((Token::Masked(form), quote));
            at = forms.get(form).map_or(text.len(), |form| form.whole.end);
            continue;
        }
        if let Some(mark) = scan.mark_at(at) {
            out.push((Token::Mark(mark, false), quote));
            at = marks.get(mark).map_or(text.len(), |range| range.end);
            continue;
        }
        let next = char_at(text, at + c.len_utf8());
        match c {
            '\n' => {
                push_text(&mut out, at..at + 1, quote);
                line_start = blocks;
                at += 1;
            }
            '\\' if next.is_some_and(|n| n.is_ascii_punctuation()) && scan.mark_at(at + 1).is_none() => {
                push_text(&mut out, at + 1..at + 2, quote);
                at += 2;
            }
            '`' => {
                let run = scan.ticks(at);
                if let Some((content, language, end)) = (run >= 3 && blocks).then(|| scan.block(at)).flatten() {
                    out.push((Token::Block(content, language), quote));
                    at = end;
                } else if let Some(close) = scan.closing_ticks(at + run, run).filter(|&close| close > at + run) {
                    out.push((Token::Code(at + run..close), quote));
                    at = close + run;
                } else {
                    push_text(&mut out, at..at + run, quote);
                    at += run;
                }
            }
            '<' if let Some((time, len)) = time_token(text.get(at..).unwrap_or_default())
                .filter(|(_, len)| !marks.iter().any(|mark| mark.start < at + len && at < mark.end)) =>
            {
                out.push((Token::Time(at..at + len, time), quote));
                at += len;
            }
            // An autolink `<https://…>`: the brackets stand in the text and are not drawn, what they hold is the link.
            '<' if let Some(mark) = scan.mark_at(at + 1)
                && marks.get(mark).is_some_and(|range| {
                    text.get(range.end..range.end + 1) == Some(">")
                        && text.get(range.start..range.end).and_then(proto::rules::LinkTarget::parse).is_some()
                }) =>
            {
                out.push((Token::Mark(mark, true), quote));
                at = marks.get(mark).map_or(text.len(), |range| range.end) + 1;
            }
            '*' if next.is_some_and(|n| n == '\u{FE0F}' || n == '\u{20E3}') => {
                push_text(&mut out, at..at + 1, quote);
                at += 1;
            }
            '*' | '_' | '~' | '|' => {
                out.push((Token::Delim { at, ch: c }, quote));
                at += 1;
            }
            _ => {
                push_text(&mut out, at..at + c.len_utf8(), quote);
                at += c.len_utf8();
            }
        }
    }
    (out, lines.lists)
}

struct Out<'a> {
    text: &'a str,
    marks: &'a [Range<usize>],
    forms: &'a [Form],
    pieces: Vec<Piece>,
    tables: Vec<Table>,
    spoilers: usize,
    fences: usize,
}

/// What a rule that matched at a delimiter adds: its opener's length, its closer's index and length, and the style.
struct Matched {
    open: usize,
    close: usize,
    close_len: usize,
    style: Style,
}

impl Out<'_> {
    /// A table: each of its cells read as a line of words, and its lines as one piece that stands for it.
    fn table(&mut self, source: &Source, style: Style) {
        let rows = source
            .rows
            .iter()
            .map(|row| row.iter().map(|range| self.cell(range)).collect::<Vec<Cell>>())
            .collect::<Vec<_>>();
        let id = TableId(self.tables.len());
        self.tables.push(Table { aligns: source.aligns.clone(), rows });
        self.pieces.push(Piece { bytes: source.whole.clone(), style: Style { table: Some(id), ..style }, mark: None });
    }

    fn cell(&mut self, range: &Range<usize>) -> Cell {
        let text = self.text.get(..range.end).unwrap_or(self.text);
        let (tokens, _) = tokens(text, self.marks, self.forms, range.start, false);
        let segment: Vec<Token> = tokens.into_iter().map(|(token, _)| token).collect();
        let outer = std::mem::take(&mut self.pieces);
        self.inline(&segment, 0, segment.len(), Style::default());
        Cell { pieces: std::mem::replace(&mut self.pieces, outer) }
    }

    fn inline(&mut self, tokens: &[Token], lo: usize, hi: usize, style: Style) {
        let mut p = lo;
        while p < hi {
            match tokens.get(p) {
                Some(Token::Delim { at, .. }) => match self.rule(tokens, p, hi, style) {
                    Some(matched) => {
                        self.inline(tokens, p + matched.open, matched.close, matched.style);
                        p = matched.close + matched.close_len;
                    }
                    None => {
                        self.range(*at..at + 1, style);
                        p += 1;
                    }
                },
                Some(Token::Text(range)) => {
                    self.range(range.clone(), style);
                    p += 1;
                }
                Some(Token::Code(range)) => {
                    self.range(range.clone(), Style { code: Some(Code::Inline), ..style });
                    p += 1;
                }
                Some(Token::Block(range, language)) => {
                    self.block(range, language.as_ref(), style);
                    p += 1;
                }
                Some(Token::Table(source)) => {
                    self.table(source, style);
                    p += 1;
                }
                Some(Token::Time(range, time)) => {
                    self.pieces.push(Piece {
                        bytes: range.clone(),
                        style: Style { time: Some(*time), ..style },
                        mark: None,
                    });
                    p += 1;
                }
                Some(Token::Masked(form)) => {
                    self.masked(*form, style);
                    p += 1;
                }
                Some(Token::Mark(mark, bracketed)) => {
                    if let Some(range) = self.marks.get(*mark) {
                        self.push(range.clone(), Style { bracketed: *bracketed, ..style }, Some(*mark));
                    }
                    p += 1;
                }
                None => break,
            }
        }
    }

    /// The shown text of masked link `form`, its own markup read, every run of it opening the link's target.
    fn masked(&mut self, form: usize, style: Style) {
        let Some(Form { shown, .. }) = self.forms.get(form) else { return };
        let text = self.text.get(..shown.end).unwrap_or(self.text);
        let (tokens, _) = tokens(text, self.marks, &[], shown.start, false);
        let segment: Vec<Token> = tokens.into_iter().map(|(token, _)| token).collect();
        self.inline(&segment, 0, segment.len(), Style { masked: Some(MaskedId(form)), ..style });
    }

    fn rule(&mut self, tokens: &[Token], p: usize, hi: usize, style: Style) -> Option<Matched> {
        let Some(&Token::Delim { ch, .. }) = tokens.get(p) else { return None };
        let doubled = pair(tokens, p, ch, hi);
        let double = |close: usize, style: Style| Matched { open: 2, close, close_len: 2, style };
        match ch {
            '*' => doubled
                .then(|| double_close(tokens, p + 2, hi, '*', true))
                .flatten()
                .map(|close| double(close, Style { bold: true, ..style }))
                .or_else(|| self.single(tokens, p, hi, '*', style)),
            '_' => doubled
                .then(|| double_close(tokens, p + 2, hi, '_', true))
                .flatten()
                .map(|close| double(close, Style { underline: true, ..style }))
                .or_else(|| self.single(tokens, p, hi, '_', style)),
            '~' => doubled
                .then(|| double_close(tokens, p + 2, hi, '~', false))
                .flatten()
                .map(|close| double(close, Style { strike: true, ..style })),
            _ => {
                let close = doubled.then(|| double_close(tokens, p + 2, hi, '|', false)).flatten()?;
                self.spoilers += 1;
                Some(double(close, Style { spoiler: Some(SpoilerId(self.spoilers)), ..style }))
            }
        }
    }

    /// `*italic*` or `_italic_` opened at `p`: content may hold doubled markers whole, and the first lone marker
    /// decides, closing only when nothing blank is inside its edges (and, for `_`, no word goes on past it).
    fn single(&self, tokens: &[Token], p: usize, hi: usize, ch: char, style: Style) -> Option<Matched> {
        let Token::Delim { at, .. } = tokens.get(p)? else { return None };
        if self.blank_after(tokens, p) {
            return None;
        }
        if ch == '_' && char_before(self.text, *at).is_some_and(char::is_alphanumeric) {
            return None;
        }
        let mut q = p + 1;
        while q < hi {
            match tokens.get(q) {
                Some(Token::Delim { ch: c, at: close_at }) if *c == ch => {
                    if pair(tokens, q, ch, hi) {
                        q += 2;
                        continue;
                    }
                    let blank_before = self.blank_before(tokens, q);
                    let word_after = ch == '_' && char_at(self.text, close_at + 1).is_some_and(char::is_alphanumeric);
                    let ok = q > p + 1 && !blank_before && !word_after;
                    return ok.then_some(Matched {
                        open: 1,
                        close: q,
                        close_len: 1,
                        style: Style { italic: true, ..style },
                    });
                }
                _ => q += 1,
            }
        }
        None
    }

    fn blank_after(&self, tokens: &[Token], p: usize) -> bool {
        match tokens.get(p + 1) {
            Some(Token::Text(range)) => char_at(self.text, range.start).is_none_or(char::is_whitespace),
            Some(_) => false,
            None => true,
        }
    }

    fn blank_before(&self, tokens: &[Token], q: usize) -> bool {
        match q.checked_sub(1).and_then(|before| tokens.get(before)) {
            Some(Token::Text(range)) => char_before(self.text, range.end).is_none_or(char::is_whitespace),
            Some(_) => false,
            None => true,
        }
    }

    /// The content of the body's next fenced block in `style`, each stretch of one syntax class apart when its fence
    /// named a language that is known; a stretch never ends inside a mark.
    fn block(&mut self, content: &Range<usize>, language: Option<&Range<usize>>, style: Style) {
        self.fences += 1;
        let style = Style { code: Some(Code::Block(FenceId(self.fences))), ..style };
        let named = language.and_then(|word| self.text.get(word.clone()));
        if named.is_some_and(|word| word.eq_ignore_ascii_case("ansi"))
            && let Some(code) = self.text.get(content.clone())
        {
            for (stretch, state) in ansi::stretches(code) {
                let ansi = (state.look != Ansi::default()).then_some(state.look);
                let (from, to) = (content.start + stretch.start, content.start + stretch.end);
                self.range(from..to, Style { ansi, bold: state.bold, underline: state.underline, ..style });
            }
            return;
        }
        let classes = language
            .and_then(|word| self.text.get(word.clone()))
            .zip(self.text.get(content.clone()))
            .and_then(|(word, code)| crate::highlight::highlight(code, word));
        let Some(classes) = classes else { return self.range(content.clone(), style) };
        let mut from = content.start;
        for (stretch, class) in classes {
            let mut end = content.start + stretch.end;
            if let Some(mark) = self.marks.iter().find(|mark| mark.start < end && end < mark.end) {
                end = mark.end;
            }
            if from < end {
                self.range(from..end, Style { syntax: class, ..style });
                from = end;
            }
        }
    }

    /// `range` in `style`, split around the marks inside it.
    fn range(&mut self, range: Range<usize>, style: Style) {
        let mut from = range.start;
        let inside: Vec<(usize, Range<usize>)> = self
            .marks
            .iter()
            .enumerate()
            .filter(|(_, mark)| range.start <= mark.start && mark.end <= range.end)
            .map(|(at, mark)| (at, mark.clone()))
            .collect();
        for (index, mark) in inside {
            if from < mark.start {
                self.push(from..mark.start, style, None);
            }
            from = mark.end;
            self.push(mark, style, Some(index));
        }
        if from < range.end {
            self.push(from..range.end, style, None);
        }
    }

    fn push(&mut self, bytes: Range<usize>, style: Style, mark: Option<usize>) {
        let Some(text) = self.text.get(bytes.clone()) else { return };
        for (part, emoji) in crate::emoji::clusters(text) {
            let bytes = bytes.start + part.start..bytes.start + part.end;
            let style = Style { emoji, ..style };
            if let Some(last) = self.pieces.last_mut()
                && !emoji
                && mark.is_none()
                && last.mark.is_none()
                && last.style == style
                && last.bytes.end == bytes.start
            {
                last.bytes.end = bytes.end;
                continue;
            }
            self.pieces.push(Piece { bytes, style, mark });
        }
    }
}

/// Whether the delimiter at `p` and the one after it, both before `hi`, are one doubled marker.
fn pair(tokens: &[Token], p: usize, ch: char, hi: usize) -> bool {
    if p + 1 >= hi {
        return false;
    }
    match (tokens.get(p), tokens.get(p + 1)) {
        (Some(Token::Delim { at, ch: a }), Some(Token::Delim { at: next, ch: b })) => {
            *a == ch && *b == ch && *next == at + 1
        }
        _ => false,
    }
}

/// The first doubled `ch` before `hi` closing content that starts at `from`, which may not be empty; with
/// `third_passes`, one followed by a third `ch` passes on.
fn double_close(tokens: &[Token], from: usize, hi: usize, ch: char, third_passes: bool) -> Option<usize> {
    (from + 1..hi).find(|&q| pair(tokens, q, ch, hi) && !(third_passes && pair(tokens, q + 1, ch, hi)))
}

#[cfg(test)]
#[expect(clippy::single_range_in_vec_init, reason = "a run's one range is the fixture, not a range of numbers")]
mod tests {
    use super::*;

    /// The text drawn, each piece as `[text|flags]` where flags are b i u s c(ode) k(block) q x(spoiler) e m(ark).
    fn drawn(text: &str, marks: &[Range<usize>]) -> String {
        pieces(text, marks)
            .iter()
            .map(|piece| {
                let style = piece.style;
                let flags: String = [
                    (style.bold, 'b'),
                    (style.italic, 'i'),
                    (style.underline, 'u'),
                    (style.strike, 's'),
                    (style.code == Some(Code::Inline), 'c'),
                    (matches!(style.code, Some(Code::Block(_))), 'k'),
                    (style.quote, 'q'),
                    (style.spoiler.is_some(), 'x'),
                    (style.emoji, 'e'),
                    (piece.mark.is_some(), 'm'),
                    (style.bracketed, 'a'),
                ]
                .iter()
                .filter(|(on, _)| *on)
                .map(|(_, flag)| *flag)
                .collect();
                format!("[{}|{flags}]", text.get(piece.bytes.clone()).unwrap())
            })
            .collect()
    }

    #[test]
    fn each_marker_styles_its_text_and_is_hidden() {
        assert_eq!(drawn("a **b** c", &[]), "[a |][b|b][ c|]");
        assert_eq!(drawn("*i* _j_", &[]), "[i|i][ |][j|i]");
        assert_eq!(drawn("__u__ ~~s~~", &[]), "[u|u][ |][s|s]");
        assert_eq!(drawn("plain text", &[]), "[plain text|]");
    }

    fn timed(text: &str) -> Vec<(String, Option<Time>)> {
        pieces(text, &[])
            .iter()
            .map(|piece| (text.get(piece.bytes.clone()).unwrap().to_owned(), piece.style.time))
            .collect()
    }

    #[test]
    fn a_time_token_is_one_piece_with_its_moment_and_style() {
        let at = |seconds, style| Some(Time { seconds, style });
        assert_eq!(
            timed("at <t:1618936830:t>!"),
            [
                ("at ".into(), None),
                ("<t:1618936830:t>".into(), at(1_618_936_830, TimeStyle::Moment(MomentStyle::ShortTime))),
                ("!".into(), None)
            ]
        );
        let letters = [
            ('t', TimeStyle::Moment(MomentStyle::ShortTime)),
            ('T', TimeStyle::Moment(MomentStyle::LongTime)),
            ('d', TimeStyle::Moment(MomentStyle::ShortDate)),
            ('D', TimeStyle::Moment(MomentStyle::LongDate)),
            ('f', TimeStyle::Moment(MomentStyle::ShortDateTime)),
            ('F', TimeStyle::Moment(MomentStyle::LongDateTime)),
            ('s', TimeStyle::Moment(MomentStyle::ShortDateShortTime)),
            ('S', TimeStyle::Moment(MomentStyle::ShortDateMediumTime)),
            ('R', TimeStyle::Relative),
        ];
        for (letter, style) in letters {
            assert_eq!(timed(&format!("<t:5:{letter}>")), [(format!("<t:5:{letter}>"), at(5, style))]);
        }
        assert_eq!(
            timed("<t:5>"),
            [("<t:5>".into(), at(5, TimeStyle::Moment(MomentStyle::ShortDateTime)))],
            "no style is `f`"
        );
        assert_eq!(drawn("**<t:5>**", &[]), "[<t:5>|b]", "it takes the style round it");
    }

    #[test]
    fn what_is_not_a_time_token_is_text() {
        for text in [
            "<t:>",
            "<t:0>",
            "<t:-5>",
            "<t:5:x>",
            "<t:5:>",
            "<t:5:t:t>",
            "<t:a>",
            "<t:8640000000001>",
            "<t:5",
            "`<t:5>`",
        ] {
            assert!(pieces(text, &[]).iter().all(|piece| piece.style.time.is_none()), "{text}");
        }
    }

    #[test]
    fn a_time_is_said_from_now_in_its_largest_whole_unit() {
        let time = Time { seconds: 1_000_000, style: TimeStyle::Relative };
        let elapsed = |now: i64| time.elapsed(now);
        assert_eq!(elapsed(1_000_000 - 59), Elapsed { count: 59, unit: Unit::Second, past: false });
        assert_eq!(elapsed(1_000_000 + 60), Elapsed { count: 1, unit: Unit::Minute, past: true });
        assert_eq!(elapsed(1_000_000 + 7_200), Elapsed { count: 2, unit: Unit::Hour, past: true });
        assert_eq!(elapsed(1_000_000 - 86_400 * 6), Elapsed { count: 6, unit: Unit::Day, past: false });
        assert_eq!(elapsed(1_000_000 - 86_400 * 7), Elapsed { count: 1, unit: Unit::Week, past: false });
        assert_eq!(elapsed(1_000_000 - 86_400 * 30), Elapsed { count: 1, unit: Unit::Month, past: false });
        assert_eq!(elapsed(1_000_000 + 86_400 * 800), Elapsed { count: 2, unit: Unit::Year, past: true });
        assert_eq!(elapsed(1_000_000).count, 0);
    }

    #[test]
    fn a_relative_time_changes_at_the_second_it_says_something_else() {
        let time = Time { seconds: 1_000_000, style: TimeStyle::Relative };
        let nows = (0..400)
            .chain(3_500..3_700)
            .chain([86_340, 86_400, 604_700, 2_591_990])
            .flat_map(|apart| [1_000_000 - apart, 1_000_000 + apart]);
        for now in nows {
            let next = time.next_change(now).unwrap();
            assert!(next > now, "{now}: {next}");
            assert_eq!(time.elapsed(next - 1), time.elapsed(now), "unchanged until {next} from {now}");
            assert_ne!(time.elapsed(next), time.elapsed(now), "changed at {next} from {now}");
        }
        let moment = Time { seconds: 5, style: TimeStyle::Moment(MomentStyle::ShortTime) };
        assert_eq!(moment.next_change(0), None, "a moment named whole never changes");
    }

    #[test]
    fn markers_nest() {
        assert_eq!(drawn("***both***", &[]), "[both|bi]");
        assert_eq!(drawn("___both___", &[]), "[both|iu]");
        assert_eq!(drawn("*a **b** c*", &[]), "[a |i][b|bi][ c|i]");
        assert_eq!(drawn("**a *b* c**", &[]), "[a |b][b|bi][ c|b]");
        assert_eq!(drawn("~~**x**~~", &[]), "[x|bs]");
    }

    #[test]
    fn code_wins_and_is_verbatim() {
        assert_eq!(drawn("`**not bold**`", &[]), "[**not bold**|c]");
        assert_eq!(drawn("**a `b**` c**", &[]), "[a |b][b**|bc][ c|b]");
        assert_eq!(drawn("``a`b``", &[]), "[a`b|c]");
        assert_eq!(drawn("`\\*`", &[]), "[\\*|c]");
        assert_eq!(drawn("```rust\nfn main() {}\n```", &[]), "[fn|k][ |k][main|k][() {}|k]");
        assert_eq!(drawn("```\n**x**\n```after", &[]), "[**x**|k][after|]");
        assert_eq!(drawn("```one line```", &[]), "[one line|k]");
    }

    #[test]
    fn an_escape_makes_a_marker_literal_and_hides_its_backslash() {
        assert_eq!(drawn("\\*not\\*", &[]), "[*not|][*|]");
        assert_eq!(drawn("\\`x\\`", &[]), "[`x|][`|]");
        assert_eq!(drawn("a\\b", &[]), "[a\\b|]");
    }

    #[test]
    fn unclosed_or_blank_edged_markers_are_literal() {
        assert_eq!(drawn("**open", &[]), "[**open|]");
        assert_eq!(drawn("2 * 3 * 4", &[]), "[2 * 3 * 4|]");
        assert_eq!(drawn("snake_case_name", &[]), "[snake_case_name|]");
        assert_eq!(drawn("`open", &[]), "[`open|]");
        assert_eq!(drawn("~single~", &[]), "[~single~|]");
        assert_eq!(drawn("|one|", &[]), "[|one||]");
        assert_eq!(drawn("**a*", &[]), "[*|][a|i]");
    }

    #[test]
    fn a_spoiler_is_one_id_for_all_its_runs() {
        let found = pieces("||a **b**|| ||c||", &[]);
        let ids: Vec<Option<SpoilerId>> = found.iter().map(|piece| piece.style.spoiler).collect();
        assert_eq!(ids.len(), 4, "{found:?}");
        assert_eq!(ids.first(), ids.get(1));
        assert!(ids.get(2).is_some_and(Option::is_none), "the space between is no spoiler");
        assert_ne!(ids.first(), ids.get(3));
    }

    #[test]
    fn a_quote_line_is_quoted_without_its_prefix() {
        assert_eq!(drawn("> quoted\nnot", &[]), "[quoted\n|q][not|]");
        assert_eq!(drawn("> a\n> **b**", &[]), "[a\n|q][b|bq]");
        assert_eq!(drawn("a > b", &[]), "[a > b|]");
        assert_eq!(drawn(">no space", &[]), "[>no space|]");
    }

    /// Each piece as `text|line`, the line as heading `h1`, `sub`, item `i<depth>[:ordinal/digits]`, `title`; `q` a quote,
    /// `a` in an alert.
    fn lined(text: &str) -> Vec<String> {
        pieces(text, &[])
            .iter()
            .map(|piece| {
                let style = piece.style;
                let line = match style.line {
                    Some(Line::Heading(level)) => format!("h{level}"),
                    Some(Line::Subtext) => "sub".to_owned(),
                    Some(Line::Item(item)) => format!("i{}:{:?}/{}", item.depth, item.ordinal, item.digits),
                    Some(Line::AlertTitle) => "title".to_owned(),
                    None => String::new(),
                };
                format!(
                    "{}|{line}{}{}",
                    text.get(piece.bytes.clone()).unwrap().trim_end(),
                    if style.quote { " q" } else { "" },
                    if style.alert.is_some() { " a" } else { "" }
                )
            })
            .collect()
    }

    #[test]
    fn a_line_keeps_what_its_markers_said_and_markdown_goes_on_inside_it() {
        assert_eq!(lined("# Big **x**"), ["Big|h1", "x|h1"]);
        assert_eq!(drawn("# Big **x**", &[]), "[Big |][x|b]");
        assert_eq!(
            lined(
                "-# small
words"
            ),
            ["small|sub", "words|"]
        );
        assert_eq!(
            lined(
                "- a
  2. b"
            ),
            ["a|i0:None/0", "b|i1:Some(2)/1"]
        );
        assert_eq!(lined("> # Big"), ["Big|h1 q"]);
        assert_eq!(
            lined(
                "> [!TIP]
> - go
> words"
            ),
            ["[!TIP]|title a", "go|i0:None/0 a", "words| a"]
        );
        assert_eq!(
            lined(
                ">>> a
# b
c"
            ),
            ["a| q", "b|h1 q", "c| q"]
        );
    }

    #[test]
    fn a_mark_is_atomic_and_its_markers_literal() {
        assert_eq!(drawn("@a*b c* d", &[0..4]), "[@a*b|m][ c* d|]");
        assert_eq!(drawn("**@ada**", &[2..6]), "[@ada|bm]");
        assert_eq!(drawn("`@ada`", &[1..5]), "[@ada|cm]");
        assert_eq!(drawn("*a @b_c* d_", &[3..7]), "[a |i][@b_c|im][ d_|]");
    }

    #[test]
    fn a_bracketed_link_is_a_link_without_its_brackets() {
        let rules = "https://games.example.invalid/rules";
        let bracketed = format!("see <{rules}> now");
        let at = bracketed.find(rules).unwrap();
        assert_eq!(
            drawn(&bracketed, &[at..at + rules.len()]),
            format!("[see |][{rules}|ma][ now|]"),
            "the mark is the link, its brackets stand outside and are not drawn"
        );
        let plain = format!("see {rules} now");
        assert_eq!(
            drawn(&plain, &[4..4 + rules.len()]),
            format!("[see |][{rules}|m][ now|]"),
            "written plain, no flag"
        );
    }

    #[test]
    fn an_unclosed_or_spaced_bracket_is_drawn() {
        let rules = "https://games.example.invalid/rules";
        let mark = |text: &str| {
            let at = text.find(rules).unwrap();
            drawn(text, &[at..at + rules.len()])
        };
        assert_eq!(mark(&format!("<{rules}")), format!("[<|][{rules}|m]"), "unclosed");
        assert_eq!(mark(&format!("<{rules} >")), format!("[<|][{rules}|m][ >|]"), "a space before the close");
        assert_eq!(mark(&format!("< {rules} >")), format!("[< |][{rules}|m][ >|]"), "spaced both sides");
    }

    #[test]
    fn a_bracketed_link_in_code_stays_code() {
        let rules = "https://games.example.invalid/rules";
        let text = format!("try `<{rules}>` later");
        let at = text.find(rules).unwrap();
        assert_eq!(
            drawn(&text, &[at..at + rules.len()]),
            format!("[try |][<|c][{rules}|cm][>|c][ later|]"),
            "a code span keeps its brackets and its code, marking nothing"
        );
        assert!(
            pieces(&text, &[at..at + rules.len()]).iter().all(|piece| !piece.style.bracketed),
            "nothing inside code reads as an autolink"
        );
    }

    #[test]
    fn an_emoji_is_its_own_piece_everywhere() {
        assert_eq!(drawn("hi 🙂!", &[]), "[hi |][🙂|e][!|]");
        assert_eq!(drawn("**🙂**", &[]), "[🙂|be]");
        assert_eq!(drawn("`🙂`", &[]), "[🙂|ce]");
        assert_eq!(drawn("@a🙂", &[0..6]), "[@a|m][🙂|em]");
    }
}

#[cfg(test)]
mod highlighted {
    use super::*;

    #[test]
    fn a_fence_with_a_known_language_is_cut_by_class_and_one_without_is_whole() {
        let text = "```rs\nfn a() {}\n```";
        let found = pieces(text, &[]);
        assert!(found.len() > 1);
        assert!(found.iter().all(|piece| matches!(piece.style.code, Some(Code::Block(_)))));
        assert!(found.iter().any(|piece| piece.style.syntax == Some(Syntax::Keyword)));
        let shown: String = found.iter().filter_map(|piece| text.get(piece.bytes.clone())).collect();
        assert_eq!(shown, "fn a() {}");
        for plain in ["```\nfn a() {}\n```", "```nosuch\nfn a() {}\n```", "```text\nfn a() {}\n```"] {
            let found = pieces(plain, &[]);
            assert_eq!(found.len(), 1, "{plain}");
            assert_eq!(found[0].style.syntax, None);
        }
    }

    #[test]
    fn an_ansi_fence_is_cut_where_its_sequences_change_the_look_and_shows_none_of_them() {
        let text = "```ANSI\nplain \u{1b}[31;1mred bold\u{1b}[0m \u{1b}[4mline\u{1b}[0m\n```";
        let found = pieces(text, &[]);
        let shown: String = found.iter().filter_map(|piece| text.get(piece.bytes.clone())).collect();
        assert_eq!(shown, "plain red bold line");
        assert!(
            found.iter().all(|piece| matches!(piece.style.code, Some(Code::Block(_))) && piece.style.syntax.is_none())
        );
        let red = found.iter().find(|piece| text.get(piece.bytes.clone()) == Some("red bold")).unwrap();
        assert_eq!(red.style.ansi, Some(Ansi { ink: Some(design::AnsiColour::Red), ground: None }));
        assert!(red.style.bold && !red.style.underline);
        let line = found.iter().find(|piece| text.get(piece.bytes.clone()) == Some("line")).unwrap();
        assert!(line.style.underline && line.style.ansi.is_none());
    }

    #[test]
    fn a_mark_inside_a_highlighted_block_stays_whole() {
        let text = "```rs\nlet s = \"@Ada here\";\n```";
        let at = text.find("@Ada").unwrap();
        let mark = at..at + 4;
        let found = pieces(text, std::slice::from_ref(&mark));
        assert_eq!(
            found.iter().filter(|piece| piece.mark.is_some()).map(|piece| piece.bytes.clone()).collect::<Vec<_>>(),
            vec![mark]
        );
        let shown: String = found.iter().filter_map(|piece| text.get(piece.bytes.clone())).collect();
        assert_eq!(shown, "let s = \"@Ada here\";");
    }
}
