//! A sentence's styled words: the runs it is drawn in. A catalog sets a word in a style by calling `STRONG` or
//! `DANGER` on it where its language needs the word; the call wraps the word in marks Fluent carries through its
//! output untouched, and the runs are read back from them. A sentence read as plain text has the marks removed.

use std::borrow::Cow;

/// Opens a [`Style::Strong`] run. The marks are noncharacters, which no text a person writes is made to hold.
pub(crate) const STRONG_OPENS: char = '\u{FDD0}';
/// Opens a [`Style::Danger`] run.
pub(crate) const DANGER_OPENS: char = '\u{FDD1}';
/// Closes the run the latest mark opened.
pub(crate) const CLOSES: char = '\u{FDD2}';

/// How a run is set.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Style {
    /// As the words around it.
    Plain,
    /// Bold, as a name is where a sentence says whom it is about.
    Strong,
    /// Bold in the danger ink, as the word is that says an action cannot be taken back.
    Danger,
}

impl Style {
    /// The style a catalog's function sets its argument in.
    pub(crate) fn of_function(name: &str) -> Option<Style> {
        match name {
            "STRONG" => Some(Style::Strong),
            "DANGER" => Some(Style::Danger),
            _ => None,
        }
    }

    /// The mark that opens a run of this style; none for plain text, which is what lies between runs.
    pub(crate) const fn opens(self) -> Option<char> {
        match self {
            Style::Plain => None,
            Style::Strong => Some(STRONG_OPENS),
            Style::Danger => Some(DANGER_OPENS),
        }
    }
}

/// A stretch of a sentence set in one style.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Run {
    /// How it is set.
    pub style: Style,
    /// Its words, never empty.
    pub text: String,
}

/// Whether `mark` opens or closes a run.
fn marks(mark: char) -> bool {
    matches!(mark, STRONG_OPENS | DANGER_OPENS | CLOSES)
}

/// `said` without the marks of its runs.
pub(crate) fn plain(said: Cow<'_, str>) -> Cow<'_, str> {
    if said.contains(marks) { Cow::Owned(said.chars().filter(|mark| !marks(*mark)).collect()) } else { said }
}

/// `value` as a function sets it, so no mark of its own can open or close a run beyond it.
pub(crate) fn wrapped(style: Style, value: &str) -> String {
    let opens = style.opens().into_iter();
    opens.chain(value.chars().filter(|mark| !marks(*mark))).chain(Some(CLOSES)).collect()
}

/// Whether `value` holds a mark, which a value a person supplied must not.
pub(crate) fn holds_marks(value: &str) -> bool {
    value.contains(marks)
}

/// `value` without its marks.
pub(crate) fn scrubbed(value: &str) -> String {
    value.chars().filter(|mark| !marks(*mark)).collect()
}

/// The runs of `said`, a run inside another taking the stronger style, none empty.
pub(crate) fn read(said: &str) -> Vec<Run> {
    let mut runs = Vec::new();
    let mut open: Vec<Style> = Vec::new();
    let mut text = String::new();
    let mut flush = |text: &mut String, open: &[Style]| {
        if !text.is_empty() {
            let style = open.iter().copied().max().unwrap_or(Style::Plain);
            runs.push(Run { style, text: std::mem::take(text) });
        }
    };
    for letter in said.chars() {
        let style = match letter {
            STRONG_OPENS => Some(Style::Strong),
            DANGER_OPENS => Some(Style::Danger),
            CLOSES => None,
            other => {
                text.push(other);
                continue;
            }
        };
        flush(&mut text, &open);
        match style {
            Some(style) => open.push(style),
            None => {
                open.pop();
            }
        }
    }
    flush(&mut text, &open);
    runs
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn runs_are_read_in_order_and_a_nested_one_takes_the_stronger_style() {
        let said = format!("a {}b{} c {}d{}e{}", STRONG_OPENS, CLOSES, DANGER_OPENS, STRONG_OPENS, CLOSES);
        let said = format!("{said}{CLOSES}");
        let run = |style, text: &str| Run { style, text: text.into() };
        assert_eq!(
            read(&said),
            [
                run(Style::Plain, "a "),
                run(Style::Strong, "b"),
                run(Style::Plain, " c "),
                run(Style::Danger, "d"),
                run(Style::Danger, "e"),
            ]
        );
    }

    #[test]
    fn a_function_sets_only_its_argument_and_plain_text_has_no_marks() {
        let value = wrapped(Style::Strong, &format!("x{STRONG_OPENS}y{CLOSES}"));
        assert_eq!(read(&value), [Run { style: Style::Strong, text: "xy".into() }]);
        assert_eq!(plain(Cow::Owned(format!("a {value} b"))), "a xy b");
        assert_eq!(read(""), []);
    }
}
