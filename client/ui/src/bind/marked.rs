//! A body's flattened words handed to Slint's `StyledText` in the styles they keep, every character of them its own and
//! none read as markup.

use screens::chat::{Body, FlatRun, FlatStyle};
use slint::StyledText;

/// A body's words as lines, markers and spoilers left out, in the styles they keep: a heading and the marks in a line.
pub(super) fn marked(body: &Body) -> StyledText {
    styled(&body.flat())
}

/// `text` as it is, in no style.
pub(super) fn plain(text: &str) -> StyledText {
    StyledText::from_plain_text(text)
}

/// `runs` as Slint draws them. Markdown is the one way in, so every character outside code is a numeric reference,
/// which no markdown rule reads as a marker, white space or indent; neighbours are parted so their markers never meet.
fn styled(runs: &[FlatRun]) -> StyledText {
    let markdown = runs.iter().map(markdown_of).collect::<Vec<_>>().join(PARTING);
    StyledText::from_markdown(&markdown)
        .unwrap_or_else(|_| plain(&runs.iter().map(|run| run.text.as_str()).collect::<String>()))
}

/// An empty underline between two runs: `**a**` then `*b*` would otherwise be read as one `***` marker.
const PARTING: &str = "<u></u>";

fn markdown_of(run: &FlatRun) -> String {
    let FlatStyle { bold, italic, underline, strike, code } = run.style;
    let mut said = if code { code_of(&run.text) } else { referenced(&run.text) };
    for (on, marker) in [(bold, "**"), (italic, "*"), (strike, "~~")] {
        if on {
            said = format!("{marker}{said}{marker}");
        }
    }
    if underline { format!("<u>{said}</u>") } else { said }
}

fn referenced(text: &str) -> String {
    text.chars().map(|c| format!("&#{};", u32::from(c))).collect()
}

/// Code spans a line each, fenced by one backtick more than the longest run in it and padded by the space a code span
/// drops; a stretch of only spaces is set as words, since a code span keeps it whole only where nothing else is.
fn code_of(text: &str) -> String {
    let lines = text.split('\n').map(|line| {
        if line.chars().all(|c| c == ' ') {
            return referenced(line);
        }
        let longest = line.split(|c| c != '`').map(str::len).max().unwrap_or(0);
        let fence = "`".repeat(longest + 1);
        format!("{fence} {line} {fence}")
    });
    lines.collect::<Vec<_>>().join(&referenced("\n"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use i_slint_core::styled_text::get_raw_text;

    fn run(text: &str, style: FlatStyle) -> FlatRun {
        FlatRun { text: text.to_owned(), style }
    }

    fn style(bits: u8) -> FlatStyle {
        FlatStyle {
            bold: bits & 1 != 0,
            italic: bits & 2 != 0,
            underline: bits & 4 != 0,
            strike: bits & 8 != 0,
            code: bits & 16 != 0,
        }
    }

    #[test]
    fn every_character_of_every_run_reaches_slint_as_itself_whatever_the_styles_beside_it() {
        let texts =
            ["x", "*a*", "[l](u)", "<u>t</u>", "\\n", "  # h", "`c`", "``", "&amp;", "a\n\n    b", "1. ~~s~~ _i_ |"];
        for first in 0..32 {
            for second in 0..32 {
                for text in texts {
                    let runs = [run(text, style(first)), run("y.", style(second))];
                    let shown = styled(&runs);
                    assert_eq!(get_raw_text(&shown), format!("{text}y."), "{runs:?}");
                    assert_ne!(shown, plain(&format!("{text}y.")), "{runs:?} fell back to plain");
                }
            }
        }
    }

    #[test]
    fn neighbouring_marks_keep_their_own_styles() {
        let bold = FlatStyle { bold: true, ..FlatStyle::default() };
        let italic = FlatStyle { italic: true, ..FlatStyle::default() };
        let shown = format!("{:?}", styled(&[run("a", bold), run("b", italic)]));
        assert!(
            shown.contains("range: 0..1, style: Strong") && shown.contains("range: 1..2, style: Emphasis"),
            "{shown}"
        );
    }

    #[test]
    fn a_body_with_slints_interpolation_mark_is_its_plain_words() {
        let text = "a \u{e541} b";
        let shown = styled(&[run(text, FlatStyle { bold: true, ..FlatStyle::default() })]);
        assert_eq!(get_raw_text(&shown), text);
    }
}
