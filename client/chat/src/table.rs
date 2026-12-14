//! A markdown table as a block of its own: a header row, a delimiter row that says each column's alignment, and the
//! rows after it, every row as wide as the header. Its cells are the same styled pieces a line of words is.

use std::ops::Range;

use crate::markdown::Piece;

/// The most columns a table may have; a header with more is text.
pub const MOST_COLUMNS: usize = 20;

/// The most rows a table may have, its header among them; one with more is text.
pub const MOST_ROWS: usize = 100;

/// How a column's words stand in its cells, by the delimiter row's `:` on either side of its dashes.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Align {
    /// No colon: the reader's start, as left.
    #[default]
    None,
    /// `:--`.
    Left,
    /// `:-:`.
    Centre,
    /// `--:`.
    Right,
}

/// One table of a body.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct TableId(pub(crate) usize);

/// One cell: the pieces of its words, the markers left out, read like a line of a message.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Cell {
    pub(crate) pieces: Vec<Piece>,
}

/// A table read from a body: its columns' alignments and its rows, the header first, each as many cells as the header.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Table {
    pub(crate) aligns: Vec<Align>,
    pub(crate) rows: Vec<Vec<Cell>>,
}

impl Table {
    /// How each column's words stand.
    pub fn aligns(&self) -> &[Align] {
        &self.aligns
    }

    /// Every row, the header first; each has [`Table::aligns`]'s length in cells.
    pub fn rows(&self) -> &[Vec<Cell>] {
        &self.rows
    }
}

/// A table found in the text, as byte ranges of it.
#[derive(Clone, Debug)]
pub(crate) struct Source {
    pub(crate) aligns: Vec<Align>,
    /// Each row's cells, the header first, trimmed; an empty range is an empty cell.
    pub(crate) rows: Vec<Vec<Range<usize>>>,
    /// From the header's line start to the last row's end, its line break left out.
    pub(crate) whole: Range<usize>,
}

/// One line of the text.
struct Line {
    /// Where its text starts, its leading blanks left out.
    start: usize,
    /// Where it ends, trailing blanks left out.
    end: usize,
}

/// The lines of `text` from the line starting at `at`, read only as far as they are asked for.
fn lines_from(text: &str, at: usize) -> impl Iterator<Item = Line> + '_ {
    let mut next = Some(at);
    std::iter::from_fn(move || {
        let from = next?;
        let end = text.get(from..).and_then(|rest| rest.find('\n')).map_or(text.len(), |newline| from + newline);
        next = (end < text.len()).then_some(end + 1);
        let raw = text.get(from..end).unwrap_or_default();
        let left = raw.trim_start();
        let start = from + (raw.len() - left.len());
        Some(Line { start, end: start + left.trim_end().len() })
    })
}

/// A line that ends a table's body rather than being a row: a heading, a quote, a list item, subtext.
fn breaks(line: &str) -> bool {
    let bytes = line.as_bytes();
    match bytes.first() {
        None => false,
        Some(b'#' | b'>' | b'-' | b'*') => true,
        Some(first) if first.is_ascii_digit() => bytes.iter().take(4).skip(1).any(|byte| *byte == b'.'),
        Some(_) => false,
    }
}

fn is_row(line: &str) -> bool {
    line.contains('|') && !breaks(line)
}

/// The cells of the line `line`, as trimmed byte ranges: split at each `|` outside a mark and not escaped, the
/// outer ones left out.
fn cells(text: &str, marks: &[Range<usize>], line: &Line) -> Vec<Range<usize>> {
    let bytes = text.as_bytes();
    let start = line.start + usize::from(bytes.get(line.start) == Some(&b'|'));
    let end = if line.end > start && bytes.get(line.end - 1) == Some(&b'|') && !escaped(bytes, line.end - 1, start) {
        line.end - 1
    } else {
        line.end
    };
    if start >= end {
        return Vec::new();
    }
    let mut out = Vec::new();
    let (mut from, mut at) = (start, start);
    while at < end {
        if let Some(mark) = marks.get(marks.partition_point(|mark| mark.end <= at)).filter(|mark| mark.start <= at) {
            at = mark.end.max(at + 1);
            continue;
        }
        match bytes.get(at) {
            Some(b'\\') if bytes.get(at + 1) == Some(&b'|') && at + 1 < end => at += 2,
            Some(b'|') => {
                out.push(trimmed(text, from..at));
                at += 1;
                from = at;
            }
            _ => at += 1,
        }
    }
    out.push(trimmed(text, from..end.max(from)));
    out
}

fn escaped(bytes: &[u8], at: usize, floor: usize) -> bool {
    at > floor && bytes.get(at - 1) == Some(&b'\\')
}

fn trimmed(text: &str, range: Range<usize>) -> Range<usize> {
    let raw = text.get(range.clone()).unwrap_or_default();
    let left = raw.trim_start();
    let start = range.start + (raw.len() - left.len());
    start..start + left.trim_end().len()
}

/// The alignment a delimiter cell says: dashes between optional colons.
fn align(text: &str, cell: &Range<usize>) -> Option<Align> {
    let value = text.get(cell.clone())?;
    if !value.contains('-') || !value.bytes().all(|byte| matches!(byte, b' ' | b':' | b'-' | b'|')) {
        return None;
    }
    Some(match (value.starts_with(':'), value.ends_with(':')) {
        (true, true) => Align::Centre,
        (true, false) => Align::Left,
        (false, true) => Align::Right,
        (false, false) => Align::None,
    })
}

/// `row` as `columns` cells: missing ones empty, the extra ones joined into the last, pipes and all.
fn fitted(row: Vec<Range<usize>>, columns: usize, at: usize) -> Vec<Range<usize>> {
    let mut row = row;
    if row.len() > columns
        && let Some(last) = row.last().map(|last| last.end)
        && let Some(keep) = row.get_mut(columns - 1)
    {
        keep.end = last;
    }
    row.truncate(columns);
    row.resize(columns, at..at);
    row
}

/// The table that starts at the line starting at `at` of `text`, with `marks` (sorted, apart) as atoms: a header with
/// a `|`, a delimiter row of only `-`, `:`, `|` and blanks as wide as the header, and at least one row with a `|` that
/// is not a heading, quote, list item or subtext line. A table past [`MOST_COLUMNS`] or [`MOST_ROWS`] is none.
pub(crate) fn source(text: &str, marks: &[Range<usize>], at: usize) -> Option<(Source, usize)> {
    let word = |line: &Line| text.get(line.start..line.end).unwrap_or_default();
    let mut lines = lines_from(text, at);
    let header = lines.next().filter(|header| word(header).contains('|'))?;
    let (delimiter, first) = (lines.next()?, lines.next()?);
    let delimiting = word(&delimiter);
    if !delimiting.contains('|')
        || !delimiting.bytes().all(|byte| matches!(byte, b' ' | b':' | b'-' | b'|' | b'\\' | b'\t' | b'\r'))
        || !is_row(word(&first))
    {
        return None;
    }
    let head = cells(text, marks, &header);
    if head.iter().all(Range::is_empty) {
        return None;
    }
    let aligns = cells(text, marks, &delimiter).iter().map(|cell| align(text, cell)).collect::<Option<Vec<Align>>>()?;
    if aligns.is_empty() || aligns.len() != head.len() || aligns.len() > MOST_COLUMNS {
        return None;
    }
    let columns = aligns.len();
    let mut rows = vec![head];
    let mut end = header.end;
    for line in std::iter::once(first).chain(lines).take_while(|line| is_row(word(line))).take(MOST_ROWS) {
        rows.push(fitted(cells(text, marks, &line), columns, line.start));
        end = line.end;
    }
    if rows.len() > MOST_ROWS {
        return None;
    }
    Some((Source { aligns, rows, whole: at..end }, end))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::body::{Body, RunKind};
    use crate::mark::{Mark, MarkKind};
    use terms::MemberId;

    const ADA: &str = "ada";

    fn table_of(body: &Body) -> Option<&Table> {
        body.runs().find_map(|run| run.style.table).and_then(|id| body.table(id))
    }

    fn said(body: &Body, cell: &Cell) -> String {
        body.cell_runs(cell).map(|run| run.text).collect()
    }

    fn row(body: &Body, table: &Table, at: usize) -> Vec<String> {
        table.rows().get(at).map(|cells| cells.iter().map(|cell| said(body, cell)).collect()).unwrap_or_default()
    }

    #[test]
    fn a_header_a_delimiter_row_and_rows_make_a_table_with_each_columns_alignment() {
        let body =
            Body::plain("| Book | Host | Date | Pages |\n| :--- | :-: | --: | --- |\n| Owls | grace | 9 Jan | 12 |");
        let table = table_of(&body).expect("a table");
        assert_eq!(table.aligns(), [Align::Left, Align::Centre, Align::Right, Align::None]);
        assert_eq!(table.rows().len(), 2);
        assert_eq!(row(&body, table, 0), ["Book", "Host", "Date", "Pages"]);
        assert_eq!(row(&body, table, 1), ["Owls", "grace", "9 Jan", "12"]);
    }

    #[test]
    fn the_outer_pipes_are_optional_and_the_words_round_a_table_stay_words() {
        let body = Body::plain("before\na | b\n-|-\n1 | 2\nafter");
        let table = table_of(&body).expect("a table");
        assert_eq!(row(&body, table, 1), ["1", "2"]);
        let texts: Vec<(&str, bool)> = body.runs().map(|run| (run.text, run.style.table.is_some())).collect();
        assert_eq!(texts, [("before\n", false), ("a | b\n-|-\n1 | 2", true), ("\nafter", false)]);
    }

    #[test]
    fn a_row_is_as_wide_as_the_header_short_ones_padded_and_long_ones_kept_in_the_last_cell() {
        let body = Body::plain("| a | b | c |\n|---|---|---|\n| 1 |\n| 1 | 2 | 3 | 4 | 5 |\n| 1 | 2 | 3 |");
        let table = table_of(&body).expect("a table");
        assert_eq!(table.rows().len(), 4);
        assert_eq!(row(&body, table, 1), ["1", "", ""]);
        assert_eq!(row(&body, table, 2), ["1", "2", "3 | 4 | 5"]);
        assert!(table.rows().iter().all(|cells| cells.len() == 3));
    }

    #[test]
    fn a_cell_reads_its_marks_and_a_mention_whole_and_an_escaped_pipe_as_a_pipe() {
        let text = "| who | what |\n|---|---|\n| **bold** @Ada | a \\| b |";
        let at = text.find("@Ada").unwrap();
        let ada = Mark { range: at..at + 4, kind: MarkKind::Mention(MemberId::parse(ADA).unwrap()) };
        let body = Body::new(text, vec![ada]).unwrap();
        let table = table_of(&body).expect("a table");
        let cell = table.rows().get(1).and_then(|cells| cells.first()).expect("a cell");
        let runs: Vec<(&str, bool, bool)> = body
            .cell_runs(cell)
            .map(|run| (run.text, run.style.bold, matches!(run.kind, RunKind::Mark(MarkKind::Mention(_)))))
            .collect();
        assert_eq!(runs, [("bold", true, false), (" ", false, false), ("@Ada", false, true)]);
        assert_eq!(row(&body, table, 1)[1], "a | b");
    }

    #[test]
    fn a_link_in_a_cell_is_among_the_bodys_links_in_reading_order() {
        let text = "http://example.invalid/a\n| x | y |\n|---|---|\n| http://example.invalid/b | 2 |\nhttp://example.invalid/c";
        let link = |url: &str| {
            let at = text.find(url).unwrap();
            Mark { range: at..at + url.len(), kind: MarkKind::Link }
        };
        let marks =
            ["http://example.invalid/a", "http://example.invalid/b", "http://example.invalid/c"].map(link).to_vec();
        let body = Body::new(text, marks).unwrap();
        assert!(table_of(&body).is_some());
        let links: Vec<&str> = body.links().collect();
        assert_eq!(links, ["http://example.invalid/a", "http://example.invalid/b", "http://example.invalid/c"]);
    }

    #[test]
    fn a_pipe_in_a_mark_does_not_split_a_cell() {
        let text = "| link | b |\n|---|---|\n| http://example.invalid/a|b | 2 |";
        let at = text.find("http").unwrap();
        let link = Mark { range: at..at + "http://example.invalid/a|b".len(), kind: MarkKind::Link };
        let body = Body::new(text, vec![link]).unwrap();
        let table = table_of(&body).expect("a table");
        assert_eq!(row(&body, table, 1), ["http://example.invalid/a|b", "2"]);
    }

    #[test]
    fn a_cell_holds_words_alone_never_a_heading_a_list_or_a_fence() {
        let body = Body::plain("| a | b |\n|---|---|\n| # not | - not |\n| ```x``` | > no |");
        let table = table_of(&body).expect("a table");
        let styled = |at: usize| {
            table.rows().get(at).into_iter().flatten().flat_map(|cell| body.cell_runs(cell)).any(|run| {
                run.style.line.is_some() || run.style.quote || matches!(run.style.code, Some(crate::Code::Block(_)))
            })
        };
        assert!(!styled(1) && !styled(2));
        assert_eq!(row(&body, table, 1), ["# not", "- not"]);
    }

    #[test]
    fn a_pipe_line_that_is_no_table_stays_text() {
        for text in [
            "a | b",
            "a | b\n--|--",
            "a | b\n--|--\n",
            "a | b\nnot a delimiter | row\nc | d",
            "a | b\n--|--\n- c | d",
            "a | b\n--|--\n> c | d",
            "a | b\n--|--\n1. c | d",
            "a | b | c\n--|--\n1 | 2 | 3",
            "no pipes\n---\nhere | there",
            "| |\n|-|\n| 1 |",
        ] {
            let body = Body::plain(text);
            assert!(table_of(&body).is_none(), "{text:?}");
        }
    }

    #[test]
    fn a_table_past_its_columns_or_rows_is_text_whole_and_one_at_the_most_is_a_table() {
        let columns = |count: usize| {
            let cells = |word: &str| vec![word; count].join("|");
            Body::plain(format!("{}\n{}\n{}", cells("a"), cells("-"), cells("1")))
        };
        assert!(table_of(&columns(MOST_COLUMNS)).is_some());
        assert!(table_of(&columns(MOST_COLUMNS + 1)).is_none(), "refused, not cut");
        let rows = |count: usize| Body::plain(format!("a|b\n-|-\n{}", vec!["1|2"; count - 1].join("\n")));
        assert!(table_of(&rows(MOST_ROWS)).is_some());
        assert!(table_of(&rows(MOST_ROWS + 1)).is_none(), "refused, not cut");
    }
}
