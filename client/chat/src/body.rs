//! A message's text as it is shown: the plain text, the marks beside it, and the styled runs the two make.

use std::ops::Range;

use crate::block::Line;
use crate::mark::{EmojiId, Mark, MarkKind, MarksRefused, byte_ranges};
use crate::markdown::{Code, FenceId, Form, Piece, Style, read};
use crate::table::{Cell, Table, TableId};

/// What a list item's words stand behind where a line is flat.
const ITEM_BULLET: &str = "\u{2022} ";

/// The most emoji a message of emoji alone may hold and still be drawn large.
pub const MOST_JUMBO: usize = 30;

/// A message's text with its marks, its markdown read once when it is made, so a client that draws no style still
/// shows every word.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Body {
    text: String,
    marks: Vec<Mark>,
    pieces: Vec<Piece>,
    tables: Vec<Table>,
    /// The target of each masked link, in bytes of `text`, by [`MaskedId`](crate::MaskedId).
    targets: Vec<Range<usize>>,
}

/// What a run is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RunKind<'a> {
    /// Text, its markers already left out.
    Plain,
    /// Part or all of a mark's text: a mention, a role, everyone, a channel, a custom emoji's `:name:`, a link.
    Mark(&'a MarkKind),
}

/// How a flat run is drawn: what of a [`Style`] survives where blocks cannot stand.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct FlatStyle {
    /// Bold, a heading's included.
    pub bold: bool,
    /// Italic.
    pub italic: bool,
    /// Underlined.
    pub underline: bool,
    /// Struck through.
    pub strike: bool,
    /// Inline or block code, set in the code font.
    pub code: bool,
}

impl FlatStyle {
    fn of(style: Style) -> FlatStyle {
        FlatStyle {
            bold: style.bold || matches!(style.line, Some(Line::Heading(_))),
            italic: style.italic,
            underline: style.underline,
            strike: style.strike,
            code: style.code.is_some(),
        }
    }
}

/// A stretch of the flat text drawn one way.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FlatRun {
    /// Its text.
    pub text: String,
    /// How it is drawn.
    pub style: FlatStyle,
}

fn push(out: &mut Vec<FlatRun>, text: &str, style: FlatStyle) {
    if text.is_empty() {
        return;
    }
    match out.last_mut() {
        Some(last) if last.style == style => last.text.push_str(text),
        _ => out.push(FlatRun { text: text.to_owned(), style }),
    }
}

/// `pieces` with every white space run one space and none at either end, each word in its own style.
fn collapsed<'a>(pieces: impl IntoIterator<Item = (&'a str, FlatStyle)>) -> Vec<FlatRun> {
    let mut out: Vec<FlatRun> = Vec::new();
    let mut gap = false;
    for (text, style) in pieces {
        gap |= text.starts_with(char::is_whitespace);
        let mut any = false;
        for word in text.split_whitespace() {
            if gap && let Some(last) = out.last() {
                let between = if last.style == style { style } else { FlatStyle::default() };
                push(&mut out, " ", between);
            }
            push(&mut out, word, style);
            gap = true;
            any = true;
        }
        if any {
            gap = text.ends_with(char::is_whitespace);
        }
    }
    out
}

/// A stretch of a body drawn one way.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Run<'a> {
    /// Its text.
    pub text: &'a str,
    /// How it is drawn.
    pub style: Style,
    /// What it is.
    pub kind: RunKind<'a>,
    /// Where it goes where it is the shown text of a masked link; none for any other run.
    pub target: Option<&'a str>,
}

impl Body {
    /// A body of text with no marks; its markdown still styles it.
    pub fn plain(text: impl Into<String>) -> Body {
        Body::trusted(text.into(), Vec::new(), &[])
    }

    /// A body of text and its marks, which must lie in it sorted and apart.
    pub fn new(text: impl Into<String>, marks: Vec<Mark>) -> Result<Body, MarksRefused> {
        let text = text.into();
        let bytes = byte_ranges(&text, &marks)?;
        Ok(Body::trusted(text, marks, &bytes))
    }

    /// A body of marks already checked against the text, at `bytes`.
    pub(crate) fn trusted(text: String, marks: Vec<Mark>, bytes: &[Range<usize>]) -> Body {
        let (forms, targets) = masked_forms(&text, &marks, bytes);
        let crate::markdown::Read { pieces, tables } = read(&text, bytes, &forms);
        Body { text, marks, pieces, tables, targets }
    }

    /// The text as it is shown where blocks cannot stand, in the runs that keep its look: markers left out, a heading
    /// bold, a list item behind a `\u{2022}`, a code block on one line, a table's cells joined by ` | ` a row to a line,
    /// a spoiler's words left out. Lines stay lines; neighbours alike are one run.
    pub fn flat(&self) -> Vec<FlatRun> {
        let mut out = Vec::new();
        let mut at_start = true;
        for run in self.runs() {
            if let Some(table) = run.style.table.and_then(|id| self.table(id)) {
                for (nth, row) in table.rows.iter().enumerate() {
                    if nth > 0 {
                        push(&mut out, "\n", FlatStyle::default());
                    }
                    self.row_flat(row, &mut out);
                }
                at_start = false;
                continue;
            }
            let style = FlatStyle::of(run.style);
            if at_start && matches!(run.style.line, Some(Line::Item(_))) {
                push(&mut out, ITEM_BULLET, FlatStyle::default());
            }
            at_start = run.text.ends_with('\n');
            if run.style.spoiler.is_some() {
                if at_start {
                    push(&mut out, "\n", FlatStyle::default());
                }
            } else if matches!(run.style.code, Some(Code::Block(_))) {
                let one: String = run.text.chars().map(|c| if c == '\n' { ' ' } else { c }).collect();
                push(&mut out, &one, style);
            } else {
                push(&mut out, run.text, style);
            }
        }
        out
    }

    /// [`Body::flat`] as one string.
    pub fn flat_text(&self) -> String {
        self.flat().into_iter().map(|run| run.text).collect()
    }

    fn row_flat(&self, row: &[Cell], out: &mut Vec<FlatRun>) {
        for (nth, cell) in row.iter().enumerate() {
            if nth > 0 {
                push(out, " | ", FlatStyle::default());
            }
            let words = self.cell_runs(cell).map(|run| (run.text, FlatStyle::of(run.style)));
            for run in collapsed(words) {
                push(out, &run.text, run.style);
            }
        }
    }

    /// The text as it is shown, markers left out, on one line, in runs: whitespace runs, line breaks among them, become
    /// one space, none at either end.
    pub fn shown_runs(&self) -> Vec<FlatRun> {
        collapsed(self.flat().iter().map(|run| (run.text.as_str(), run.style)))
    }

    /// The text as it is shown, markers left out, on one line: whitespace runs, line breaks among them, become one space.
    pub fn shown(&self) -> String {
        self.shown_runs().into_iter().map(|run| run.text).collect()
    }

    /// The first line of the text as it is shown, markers left out, trimmed; `None` where every line is blank.
    pub fn first_line_shown(&self) -> Option<String> {
        self.flat_text().lines().map(str::trim).find(|line| !line.is_empty()).map(str::to_owned)
    }

    /// The text of the body's `nth` fenced code block from its start, as its copy button puts it on the clipboard: its
    /// lines as shown, an `ansi` block's sequences left out; none where it has no such block.
    pub fn code_block(&self, nth: usize) -> Option<String> {
        let fenced = || {
            self.runs().filter_map(|run| match run.style.code {
                Some(Code::Block(fence)) => Some((fence, run.text)),
                Some(Code::Inline) | None => None,
            })
        };
        let mut fences: Vec<FenceId> = fenced().map(|(fence, _)| fence).collect();
        fences.dedup();
        let wanted = *fences.get(nth)?;
        Some(fenced().filter(|(fence, _)| *fence == wanted).map(|(_, text)| text).collect())
    }

    /// The text as written, every marker and every mark's text in it.
    pub fn text(&self) -> &str {
        &self.text
    }

    /// Its marks, sorted and apart.
    pub fn marks(&self) -> &[Mark] {
        &self.marks
    }

    /// The target of each link that may earn a card, in order, those in a table's cells among them: a link mark's own
    /// text unless written `<…>`, a masked link's address once, whatever its shown text holds.
    pub fn links(&self) -> impl Iterator<Item = &str> {
        let mut last = None;
        self.every_run().filter_map(move |run| match (run.style.masked, run.kind) {
            (Some(id), _) if last == Some(id) => None,
            (Some(id), _) => {
                last = Some(id);
                run.target
            }
            (None, RunKind::Mark(MarkKind::Link)) if !run.style.bracketed => Some(run.text),
            (None, RunKind::Mark(_) | RunKind::Plain) => None,
        })
    }

    /// Whether the body is emoji alone, between one and [`MOST_JUMBO`] of them with at most whitespace between, and no
    /// style: such a message is drawn large. A custom emoji `pictured` says it has no picture is its `:name:`, which is
    /// text.
    pub fn jumbo(&self, pictured: impl Fn(&EmojiId) -> bool) -> bool {
        let plain = Style::default();
        let mut emoji = 0;
        for run in self.runs() {
            match run.kind {
                RunKind::Mark(MarkKind::CustomEmoji(id)) if run.style == plain && pictured(id) => emoji += 1,
                RunKind::Plain if run.style == Style { emoji: true, ..plain } => emoji += 1,
                RunKind::Plain if run.style == plain && run.text.trim().is_empty() => {}
                RunKind::Plain | RunKind::Mark(_) => return false,
            }
        }
        (1..=MOST_JUMBO).contains(&emoji)
    }

    /// The stretches to draw, in order: markdown's markers left out, each emoji alone, a mark never split by style.
    pub fn runs(&self) -> impl Iterator<Item = Run<'_>> {
        self.runs_of(&self.pieces)
    }

    /// The table a run's [`Style::table`](crate::Style::table) names.
    pub fn table(&self, id: TableId) -> Option<&Table> {
        self.tables.get(id.0)
    }

    /// The stretches of a table's `cell` to draw, in order, as [`Body::runs`] are.
    pub fn cell_runs<'a>(&'a self, cell: &'a Cell) -> impl Iterator<Item = Run<'a>> {
        self.runs_of(&cell.pieces)
    }

    /// Every stretch in reading order: [`Body::runs`], a table's run giving way to its cells' runs, the header first,
    /// row by row.
    pub fn every_run(&self) -> impl Iterator<Item = Run<'_>> {
        self.runs_of(self.pieces.iter().flat_map(|piece| {
            let table = piece.style.table.and_then(|id| self.table(id));
            let cells = table.into_iter().flat_map(|table| table.rows.iter().flatten()).flat_map(|cell| &cell.pieces);
            table.is_none().then_some(piece).into_iter().chain(cells)
        }))
    }

    fn runs_of<'a>(&'a self, pieces: impl IntoIterator<Item = &'a Piece>) -> impl Iterator<Item = Run<'a>> {
        pieces.into_iter().filter_map(|piece| {
            let kind = match piece.mark {
                Some(mark) => RunKind::Mark(&self.marks.get(mark)?.kind),
                None => RunKind::Plain,
            };
            let target =
                piece.style.masked.and_then(|id| self.targets.get(id.0)).and_then(|at| self.text.get(at.clone()));
            Some(Run { text: self.text.get(piece.bytes.clone())?, style: piece.style, kind, target })
        })
    }
}

/// The masked links `proto::rules::masked_links` finds in `text` that this body draws as their shown text, and each
/// one's target. A link whose target the server did not mark is as written, and so is one whose form holds a code span
/// or a line break, which markdown owns.
fn masked_forms(text: &str, marks: &[Mark], bytes: &[Range<usize>]) -> (Vec<Form>, Vec<Range<usize>>) {
    if !marks.iter().any(|mark| mark.kind == MarkKind::Link) {
        return (Vec::new(), Vec::new());
    }
    proto::rules::masked_links(text)
        .into_iter()
        .filter(|masked| {
            let linked = bytes.binary_search_by_key(&masked.target().start, |range| range.start);
            let marked = linked.ok().is_some_and(|at| {
                bytes.get(at) == Some(&masked.target()) && marks.get(at).is_some_and(|mark| mark.kind == MarkKind::Link)
            });
            marked && !text.get(masked.whole()).is_none_or(|whole| whole.contains(['`', '\n']))
        })
        .map(|masked| (Form { whole: masked.whole(), shown: masked.shown() }, masked.target()))
        .unzip()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::markdown::Code;
    use terms::MemberId;

    const ADA: &str = "ada";

    #[test]
    fn runs_carry_a_mark_whole_inside_markdown() {
        let ada = MarkKind::Mention(MemberId::parse(ADA).unwrap());
        let body = Body::new("hi **@Ada_x_** `code` 🙂", vec![Mark { range: 5..12, kind: ada.clone() }]).unwrap();
        let runs: Vec<(&str, RunKind<'_>, bool, Option<Code>, bool)> =
            body.runs().map(|run| (run.text, run.kind, run.style.bold, run.style.code, run.style.emoji)).collect();
        assert_eq!(
            runs,
            vec![
                ("hi ", RunKind::Plain, false, None, false),
                ("@Ada_x_", RunKind::Mark(&ada), true, None, false),
                (" ", RunKind::Plain, false, None, false),
                ("code", RunKind::Plain, false, Some(Code::Inline), false),
                (" ", RunKind::Plain, false, None, false),
                ("🙂", RunKind::Plain, false, None, true),
            ]
        );
        assert_eq!(body.text(), "hi **@Ada_x_** `code` 🙂", "the text keeps every marker");
        assert_eq!(body.shown(), "hi @Ada_x_ code 🙂", "shown, the markers are gone");
    }

    #[test]
    fn a_message_of_emoji_alone_is_large_up_to_thirty() {
        let owl = || owl_mark(0..5);
        let all = |_: &EmojiId| true;
        assert!(Body::plain("🙂").jumbo(all));
        assert!(Body::plain(" 🙂 👍🏽\n🇬🇷 ").jumbo(all), "whitespace between is nothing");
        assert!(Body::new(":owl:", vec![owl()]).unwrap().jumbo(all));
        assert!(!Body::new(":owl:", vec![owl()]).unwrap().jumbo(|_| false), "an emoji with no picture is its text");
        assert!(Body::plain("🙂".repeat(30)).jumbo(all));
        assert!(!Body::plain("🙂".repeat(31)).jumbo(all), "past thirty");
        for not in ["", "  ", "hi 🙂", "**🙂**", "||🙂||", "> 🙂", "`🙂`", "🙂 https://example.invalid", "© 2026"]
        {
            assert!(!Body::plain(not).jumbo(all), "{not:?}");
        }
    }

    fn owl_mark(range: Range<usize>) -> Mark {
        Mark { range, kind: MarkKind::CustomEmoji(EmojiId::parse("e1").unwrap()) }
    }

    fn run(text: &str, style: FlatStyle) -> FlatRun {
        FlatRun { text: text.to_owned(), style }
    }

    #[test]
    fn a_heading_is_bold_and_the_marks_of_a_line_keep_their_look_in_the_flat_runs() {
        let bold = FlatStyle { bold: true, ..FlatStyle::default() };
        let plain = FlatStyle::default();
        assert_eq!(Body::plain("# Big\nthen").flat(), vec![run("Big\n", bold), run("then", plain)]);
        let marks = Body::plain("a **b** *c* ~~d~~ __e__ `f`").flat();
        assert_eq!(
            marks.iter().map(|run| run.text.as_str()).collect::<Vec<_>>(),
            ["a ", "b", " ", "c", " ", "d", " ", "e", " ", "f"]
        );
        assert!(marks[1].style.bold && marks[3].style.italic && marks[5].style.strike);
        assert!(marks[7].style.underline && marks[9].style.code);
    }

    #[test]
    fn a_code_block_a_list_item_and_a_spoiler_are_runs_of_their_own_in_the_flat_text() {
        let code = Body::plain("```rs\nlet x;\nfn y\n```").flat();
        assert_eq!(code, vec![run("let x; fn y", FlatStyle { code: true, ..FlatStyle::default() })]);
        assert_eq!(Body::plain("- a\n- **b**").flat_text(), "\u{2022} a\n\u{2022} b");
        assert_eq!(Body::plain("x ||hidden|| y").flat_text(), "x  y");
    }

    #[test]
    fn a_table_is_runs_with_its_cells_marks_between_plain_separators() {
        let flat = Body::plain("| a | **b** |\n|---|---|\n| 1 | 2 |").flat();
        let texts: Vec<&str> = flat.iter().map(|run| run.text.as_str()).collect();
        assert_eq!(texts, ["a | ", "b", "\n1 | 2"]);
        assert!(flat[1].style.bold);
    }

    #[test]
    fn the_shown_runs_are_one_line_in_one_space_each_and_each_word_in_its_own_style() {
        let bold = FlatStyle { bold: true, ..FlatStyle::default() };
        let plain = FlatStyle::default();
        let shown = Body::plain("# Big \n\n  then  **go**  now ").shown_runs();
        assert_eq!(shown, vec![run("Big", bold), run(" then ", plain), run("go", bold), run(" now", plain)]);
    }

    #[test]
    fn shown_is_one_line() {
        assert_eq!(Body::plain("one\n\n  two   three").shown(), "one two three");
    }

    #[test]
    fn the_first_line_shown_leaves_the_markers_out_and_skips_blank_lines() {
        let body = Body::plain("\n  **bold** and `code` ||secret||\nsecond");
        assert_eq!(body.first_line_shown().as_deref(), Some("bold and code"), "a spoiler's words stay hidden");
        assert_eq!(Body::plain(" \n ").first_line_shown(), None);
    }

    fn flat(text: &str) -> String {
        Body::plain(text).flat_text()
    }

    #[test]
    fn a_heading_and_a_quote_are_their_words_on_their_lines() {
        assert_eq!(flat("# Big\nthen\n> said\n> twice\nend"), "Big\nthen\nsaid\ntwice\nend");
        assert_eq!(Body::plain("# Big\nthen").shown(), "Big then");
    }

    #[test]
    fn a_list_item_stands_behind_a_bullet_at_every_level_and_number() {
        assert_eq!(
            flat("- a\n  - b\n1. one\n2. two\nplain"),
            "\u{2022} a\n\u{2022} b\n\u{2022} one\n\u{2022} two\nplain"
        );
        assert_eq!(Body::plain("- a\n- b").shown(), "\u{2022} a \u{2022} b");
    }

    #[test]
    fn a_code_block_is_one_line() {
        assert_eq!(flat("```rs\nlet x;\nfn y\n```\nafter"), "let x; fn y\nafter");
        assert_eq!(Body::plain("```rs\nlet x;\nfn y\n```\nafter").shown(), "let x; fn y after");
    }

    #[test]
    fn a_code_blocks_copied_text_is_its_lines_without_the_fence_or_its_ansi_sequences() {
        let body = Body::plain("a `b`\n```rs\nlet x;\nfn y\n```\n```ansi\n\u{1b}[31mred\u{1b}[0m and **not**\n```");
        assert_eq!(body.code_block(0).as_deref(), Some("let x;\nfn y"));
        assert_eq!(body.code_block(1).as_deref(), Some("red and **not**"));
        assert_eq!(body.code_block(2), None);
        assert_eq!(Body::plain("`inline`").code_block(0), None);
    }

    #[test]
    fn a_table_is_its_cells_joined_a_row_to_a_line() {
        let body = Body::plain("before\n| a | **b** |\n|---|:-:|\n| 1 | `2` |\nafter");
        assert_eq!(body.flat_text(), "before\na | b\n1 | 2\nafter");
        assert_eq!(body.shown(), "before a | b 1 | 2 after");
        assert_eq!(body.first_line_shown().as_deref(), Some("before"));
    }

    #[test]
    fn a_spoiler_stays_hidden_beside_a_table_and_a_cell_cannot_hold_one() {
        let body = Body::plain("||before||\n| a | b |\n|---|---|\n| 1 | 2 ||x |\n\n||after|| end");
        assert_eq!(body.shown(), "a | b 1 | 2 ||x end");
        assert!(!body.flat_text().contains("before") && !body.flat_text().contains("after"));
        assert!(!body.shown().contains("---"), "the table is never its raw markdown");
    }

    const DOCS: &str = "https://example.invalid/docs";

    /// `text` with the link marks the server would send: every link the shared rule finds, text ASCII.
    fn served(text: &str) -> Body {
        let marks = crate::link::find(text).into_iter().map(|range| Mark { range, kind: MarkKind::Link }).collect();
        Body::new(text, marks).unwrap()
    }

    #[test]
    fn a_masked_link_is_its_shown_text_with_its_own_markup_and_opens_its_target() {
        let body = served(&format!("see [the **new** docs]({DOCS}) now"));
        let runs: Vec<(&str, bool, Option<&str>)> =
            body.runs().map(|run| (run.text, run.style.bold, run.target)).collect();
        assert_eq!(
            runs,
            vec![
                ("see ", false, None),
                ("the ", false, Some(DOCS)),
                ("new", true, Some(DOCS)),
                (" docs", false, Some(DOCS)),
                (" now", false, None),
            ]
        );
        assert_eq!(body.shown(), "see the new docs now", "the brackets, the parentheses and the address are left out");
        assert_eq!(body.links().collect::<Vec<_>>(), vec![DOCS], "one link, its target");
    }

    #[test]
    fn a_masked_link_in_angle_brackets_and_one_in_a_list_or_quote_is_drawn_masked() {
        let body = served(&format!("> - [docs](<{DOCS}>) and [more]({DOCS}#a)"));
        assert_eq!(body.shown(), "\u{2022} docs and more", "the quote and the list item keep their own shape");
        assert_eq!(body.links().collect::<Vec<_>>(), vec![DOCS, &format!("{DOCS}#a")]);
    }

    #[test]
    fn shown_text_naming_another_place_is_not_masked_and_its_target_stays_a_link() {
        let text = format!("[https://other.invalid/x]({DOCS})");
        let body = served(&text);
        assert_eq!(body.shown(), text, "the form is its own text");
        assert!(body.runs().all(|run| run.target.is_none()));
        assert!(body.links().any(|link| link == DOCS), "the address is a plain link, opening what it says");
    }

    #[test]
    fn a_form_inside_code_stays_verbatim_and_one_with_code_inside_stays_as_written() {
        let inline = served(&format!("`[docs]({DOCS})`"));
        assert_eq!(inline.shown(), format!("[docs]({DOCS})"));
        assert!(inline.runs().all(|run| run.target.is_none()));
        let fenced = served(&format!("```\n[docs]({DOCS})\n```"));
        assert_eq!(fenced.shown(), format!("[docs]({DOCS})"));
        let within = served(&format!("[a `b` c]({DOCS})"));
        assert_eq!(within.shown(), format!("[a b c]({DOCS})"), "code is the markdown's: the form is as written");
        assert!(within.runs().all(|run| run.target.is_none()));
    }

    #[test]
    fn a_form_whose_target_the_server_did_not_mark_is_as_written() {
        let body = Body::plain(format!("[docs]({DOCS})"));
        assert_eq!(body.shown(), format!("[docs]({DOCS})"));
    }

    #[test]
    fn a_masked_link_stands_in_a_table_cell_and_is_one_line_flat() {
        let body = served(&format!("| a | b |\n|---|---|\n| [docs]({DOCS}) | 2 |"));
        assert_eq!(body.shown(), "a | b docs | 2");
        assert_eq!(body.links().collect::<Vec<_>>(), vec![DOCS]);
    }

    #[test]
    fn marks_that_do_not_fit_the_text_are_refused() {
        let link = |range| Mark { range, kind: MarkKind::Link };
        assert_eq!(Body::new("abc", vec![link(0..9)]), Err(MarksRefused::OutOfRange));
        assert_eq!(Body::new("abc", vec![link(1..3), link(0..1)]), Err(MarksRefused::Overlapping));
    }
}
