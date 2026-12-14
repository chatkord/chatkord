//! The escape sequences of an `ansi` code block: its text cut into stretches of one look each, the sequences left out
//! of what is shown and copied. Colours are the sixteen of [`AnsiColour`], bold and underline; every other sequence is
//! dropped whole, never shown raw.

use std::ops::Range;

use design::AnsiColour;

/// How a stretch of an `ansi` block is drawn.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct Ansi {
    /// The colour of its letters; none draws them in the code's own.
    pub ink: Option<AnsiColour>,
    /// The colour of the ground behind them; none draws no ground.
    pub ground: Option<AnsiColour>,
}

/// What the sequences so far have set.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct State {
    pub(crate) look: Ansi,
    pub(crate) bold: bool,
    pub(crate) underline: bool,
}

/// The eight colours a code in `0..8` names, then their bright forms in `8..16`.
fn colour(index: u32) -> Option<AnsiColour> {
    AnsiColour::ALL.get(usize::try_from(index).ok()?).copied()
}

impl State {
    /// Applies the parameters of one `m` sequence; the extended colours' own parameters are skipped with them.
    fn apply(&mut self, params: &[Option<u32>]) {
        let mut at = 0;
        while let Some(&code) = params.get(at) {
            at += 1;
            let Some(code) = code else { continue };
            match code {
                0 => *self = State::default(),
                1 => self.bold = true,
                22 => self.bold = false,
                4 => self.underline = true,
                24 => self.underline = false,
                30..=37 => self.look.ink = colour(code - 30),
                90..=97 => self.look.ink = colour(code - 90 + 8),
                39 => self.look.ink = None,
                40..=47 => self.look.ground = colour(code - 40),
                100..=107 => self.look.ground = colour(code - 100 + 8),
                49 => self.look.ground = None,
                38 | 48 => {
                    at += match params.get(at) {
                        Some(Some(5)) => 2,
                        Some(Some(2)) => 4,
                        _ => 0,
                    };
                }
                _ => {}
            }
        }
    }
}

/// The length of the sequence introducer at the start of `rest`: an escape and `[`, its picture, or the one-character
/// form.
fn introducer(rest: &str) -> Option<usize> {
    ["\u{1b}[", "\u{241b}[", "\u{9b}"].iter().find(|start| rest.starts_with(**start)).map(|start| start.len())
}

/// The length of the operating system command at the start of `rest`, through its terminator (a bell, an escape and
/// `\`, or the one-character form), or to the end where it has none: its title or link is never text.
fn operating_system_command(rest: &str) -> Option<usize> {
    let start = ["\u{1b}]", "\u{9d}"].iter().find(|start| rest.starts_with(**start))?.len();
    let body = rest.get(start..).unwrap_or_default();
    let end = body
        .char_indices()
        .find_map(|(at, c)| match c {
            '\u{7}' | '\u{9c}' => Some(at + c.len_utf8()),
            '\u{1b}' if body.get(at + 1..).is_some_and(|after| after.starts_with('\\')) => Some(at + 2),
            _ => None,
        })
        .unwrap_or(body.len());
    Some(start + end)
}

/// `code` as stretches of its own text, each with what the sequences before it set; a stretch is never empty.
pub(crate) fn stretches(code: &str) -> Vec<(Range<usize>, State)> {
    let mut out: Vec<(Range<usize>, State)> = Vec::new();
    let mut state = State::default();
    let mut from = 0;
    let mut at = 0;
    let mut push = |range: Range<usize>, state: State| {
        if range.is_empty() {
            return;
        }
        match out.last_mut() {
            Some((last, kept)) if *kept == state && last.end == range.start => last.end = range.end,
            _ => out.push((range, state)),
        }
    };
    while let Some(rest) = code.get(at..).filter(|rest| !rest.is_empty()) {
        if let Some(len) = operating_system_command(rest) {
            push(from..at, state);
            at += len;
            from = at;
            continue;
        }
        let Some(start) = introducer(rest) else {
            let Some(next) = rest.chars().next() else { break };
            // A lone escape is not text.
            if next == '\u{1b}' {
                push(from..at, state);
                from = at + next.len_utf8();
            }
            at += next.len_utf8();
            continue;
        };
        push(from..at, state);
        let body = rest.get(start..).unwrap_or_default();
        let params = body.find(|c: char| !matches!(c, '0'..='9' | ';' | ':' | '<'..='?')).unwrap_or(body.len());
        let after = body.get(params..).unwrap_or_default();
        let inter = after.find(|c: char| !matches!(c, ' '..='/')).unwrap_or(after.len());
        let finals = after.get(inter..).and_then(|tail| tail.chars().next()).filter(|c| matches!(c, '@'..='~'));
        let used = start + params + inter + finals.map_or(0, char::len_utf8);
        if finals == Some('m') && inter == 0 {
            let list: Vec<Option<u32>> = if params == 0 {
                vec![Some(0)]
            } else {
                body.get(..params).unwrap_or_default().split([';', ':']).map(|number| number.parse().ok()).collect()
            };
            state.apply(&list);
        }
        at += used;
        from = at;
    }
    push(from..code.len(), state);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn shown(code: &str) -> Vec<(&str, State)> {
        stretches(code).into_iter().map(|(range, state)| (code.get(range).unwrap(), state)).collect()
    }

    #[test]
    fn a_colour_holds_until_a_reset_and_the_sequences_are_not_shown() {
        let said = shown("plain \u{1b}[31mred\u{1b}[0m plain again \u{1b}[1;4;92mbold\u{1b}[22m under");
        let words: Vec<_> = said.iter().map(|(text, _)| *text).collect();
        assert_eq!(words, ["plain ", "red", " plain again ", "bold", " under"]);
        assert_eq!(said[0].1, State::default());
        assert_eq!(said[1].1.look.ink, Some(AnsiColour::Red));
        assert_eq!(said[2].1, State::default());
        assert_eq!(
            (said[3].1.look.ink, said[3].1.bold, said[3].1.underline),
            (Some(AnsiColour::BrightGreen), true, true)
        );
        assert_eq!((said[4].1.bold, said[4].1.underline), (false, true));
    }

    #[test]
    fn a_ground_is_set_and_taken_off_by_its_own_codes() {
        let said = shown("\u{1b}[44;37mon blue\u{1b}[49m off\u{1b}[39m");
        assert_eq!(said[0].1.look, Ansi { ink: Some(AnsiColour::White), ground: Some(AnsiColour::Blue) });
        assert_eq!(said[1].1.look, Ansi { ink: Some(AnsiColour::White), ground: None });
        assert_eq!(said.len(), 2);
    }

    #[test]
    fn an_empty_sequence_resets_and_every_form_of_the_introducer_counts() {
        let said = shown("\u{1b}[31ma\u{1b}[mb\u{241b}[32mc\u{9b}33md");
        let looks: Vec<_> = said.iter().map(|(text, state)| (*text, state.look.ink)).collect();
        assert_eq!(
            looks,
            [
                ("a", Some(AnsiColour::Red)),
                ("b", None),
                ("c", Some(AnsiColour::Green)),
                ("d", Some(AnsiColour::Yellow))
            ]
        );
    }

    #[test]
    fn an_unknown_code_an_extended_colour_and_another_sequence_are_dropped_and_not_shown() {
        let said = shown("\u{1b}[38;5;196mx\u{1b}[48;2;1;2;3my\u{1b}[7;3;9mz\u{1b}[2Jw\u{1b}[?25lv\u{1b}u\u{1b}[31");
        let words: String = said.iter().map(|(text, _)| *text).collect();
        assert_eq!(words, "xyzwvu");
        assert!(said.iter().all(|(_, state)| *state == State::default()), "nothing here sets a look we draw: {said:?}");
    }

    #[test]
    fn an_operating_system_command_is_dropped_through_its_terminator_and_not_shown() {
        let said =
            shown("a\u{1b}]0;title\u{7}b\u{1b}]8;;https://example.invalid\u{1b}\\c\u{9d}2;x\u{9c}d\u{1b}]0;never ends");
        let words: String = said.iter().map(|(text, _)| *text).collect();
        assert_eq!(words, "abcd");
    }

    #[test]
    fn a_parameter_too_large_for_a_number_is_ignored() {
        let said = shown("\u{1b}[99999999999999999999;31mx");
        assert_eq!(said[0].1.look.ink, Some(AnsiColour::Red));
    }

    #[test]
    fn a_block_of_many_sequences_makes_no_more_stretches_than_it_has_sequences_and_keeps_every_letter() {
        let code = "\u{1b}[31mx\u{1b}[32my".repeat(20_000);
        let said = stretches(&code);
        assert!(said.len() <= 40_000 + 1, "{}", said.len());
        let letters: String = said.iter().map(|(range, _)| code.get(range.clone()).unwrap()).collect();
        assert_eq!(letters, "xy".repeat(20_000));
    }

    #[test]
    fn text_without_sequences_is_one_stretch_and_nothing_is_none() {
        assert_eq!(stretches("a\nb"), [(0..3, State::default())]);
        assert!(stretches("").is_empty());
        assert!(stretches("\u{1b}[31m").is_empty());
    }
}
