//! Highlighting of a fenced block: its text cut into stretches of one class each, found once when the body is made.
//! The classes carry no colour: a front end paints them in its scheme's ink.

use std::ops::Range;
use std::sync::OnceLock;

use design::Syntax;
use syntect::parsing::{Scope, ScopeStack, SyntaxReference, SyntaxSet};

/// The most characters of a block that are highlighted; a longer one is drawn plain.
pub(crate) const MOST_CHARACTERS: usize = 50_000;

/// The longest line, in bytes, that is parsed: a longer one is drawn plain, so no single line costs more than this.
const MOST_LINE: usize = 4_000;

/// Each scope prefix and the class of what it covers; the first that matches the innermost scope that matches any wins,
/// so a more specific prefix stands before a shorter one it contains.
const CLASSES: &[(&str, Syntax)] = &[
    ("comment", Syntax::Comment),
    ("string", Syntax::String),
    ("constant.character.escape", Syntax::String),
    ("constant.numeric", Syntax::Number),
    ("constant", Syntax::Constant),
    ("support.constant", Syntax::Constant),
    ("keyword.operator", Syntax::Operator),
    ("keyword", Syntax::Keyword),
    ("storage", Syntax::Keyword),
    ("entity.name.function", Syntax::Function),
    ("support.function", Syntax::Function),
    ("entity.name.tag", Syntax::Tag),
    ("punctuation.definition.tag", Syntax::Tag),
    ("entity.other.attribute-name", Syntax::Attribute),
    ("support.type.property-name", Syntax::Attribute),
    ("entity.name", Syntax::Type),
    ("entity.other.inherited-class", Syntax::Type),
    ("support.class", Syntax::Type),
    ("support.type", Syntax::Type),
    ("variable.parameter", Syntax::Variable),
];

struct Table {
    syntaxes: SyntaxSet,
    classes: Vec<(Scope, Syntax)>,
}

fn table() -> &'static Table {
    static TABLE: OnceLock<Table> = OnceLock::new();
    TABLE.get_or_init(|| Table {
        syntaxes: two_face::syntax::extra_newlines(),
        classes: CLASSES.iter().filter_map(|(scope, class)| Some((Scope::new(scope).ok()?, *class))).collect(),
    })
}

fn class_of(stack: &ScopeStack, classes: &[(Scope, Syntax)]) -> Option<Syntax> {
    stack
        .as_slice()
        .iter()
        .rev()
        .find_map(|scope| classes.iter().find(|(prefix, _)| prefix.is_prefix_of(*scope)).map(|(_, class)| *class))
}

fn syntax_of<'a>(syntaxes: &'a SyntaxSet, language: &str) -> Option<&'a SyntaxReference> {
    let language = language.to_ascii_lowercase();
    if language == "text" {
        return None;
    }
    syntaxes.find_syntax_by_token(&language).filter(|syntax| syntax.name != "Plain Text")
}

/// `code` in `language` as consecutive stretches that together are all of it, each with its class; none where the
/// language is unknown, the code is past [`MOST_CHARACTERS`], or the highlighter gave up (its stretch from there on,
/// and every line past [`MOST_LINE`], is plain).
pub(crate) fn highlight(code: &str, language: &str) -> Option<Vec<(Range<usize>, Option<Syntax>)>> {
    if code.chars().take(MOST_CHARACTERS + 1).count() > MOST_CHARACTERS {
        return None;
    }
    let Table { syntaxes, classes } = table();
    let syntax = syntax_of(syntaxes, language)?;
    let mut parse = syntect::parsing::ParseState::new(syntax);
    let mut stack = ScopeStack::new();
    let mut out: Vec<(Range<usize>, Option<Syntax>)> = Vec::new();
    let mut push = |range: Range<usize>, class: Option<Syntax>| {
        if range.is_empty() {
            return;
        }
        match out.last_mut() {
            Some((last, kept)) if *kept == class && last.end == range.start => last.end = range.end,
            _ => out.push((range, class)),
        }
    };
    let mut at = 0;
    let mut failed = false;
    for line in code.split_inclusive('\n') {
        let end = at + line.len();
        let ops = if failed || line.len() > MOST_LINE { None } else { parse.parse_line(line, syntaxes).ok() };
        let Some(ops) = ops else {
            failed |= line.len() <= MOST_LINE;
            push(at..end, None);
            at = end;
            continue;
        };
        let mut done = 0;
        for (offset, op) in ops {
            let offset = offset.clamp(done, line.len());
            push(at + done..at + offset, class_of(&stack, classes));
            done = offset;
            failed |= stack.apply(&op).is_err();
        }
        push(at + done..end, class_of(&stack, classes));
        at = end;
    }
    Some(out)
}

#[cfg(test)]
mod tests {
    use std::time::{Duration, Instant};

    use super::*;

    fn classes(code: &str, language: &str) -> Vec<(String, Option<Syntax>)> {
        highlight(code, language)
            .unwrap_or_default()
            .into_iter()
            .map(|(range, class)| (code.get(range).unwrap_or_default().to_owned(), class))
            .collect()
    }

    fn of(stretches: &[(String, Option<Syntax>)], text: &str) -> Option<Syntax> {
        stretches.iter().find(|(stretch, _)| stretch.contains(text)).and_then(|(_, class)| *class)
    }

    #[test]
    fn rust_is_cut_by_what_each_stretch_is_and_the_stretches_make_the_whole() {
        let code = "// hi\nfn main() { let s = \"x\"; let n = 42; }\n";
        let found = classes(code, "rs");
        assert_eq!(found.iter().map(|(text, _)| text.as_str()).collect::<String>(), code);
        assert_eq!(of(&found, "// hi"), Some(Syntax::Comment));
        assert_eq!(of(&found, "fn"), Some(Syntax::Keyword));
        assert_eq!(of(&found, "main"), Some(Syntax::Function));
        assert_eq!(of(&found, "\"x\""), Some(Syntax::String));
        assert_eq!(of(&found, "42"), Some(Syntax::Number));
    }

    #[test]
    fn a_language_is_found_by_its_alias_in_any_case() {
        for word in ["py", "Python", "js", "JS", "c++", "sh", "json", "ts", "toml"] {
            assert!(highlight("a\n", word).is_some(), "{word}");
        }
    }

    #[test]
    fn an_unknown_language_and_text_are_plain() {
        for word in ["text", "TEXT", "nosuchlanguage", ""] {
            assert!(highlight("fn a() {}", word).is_none(), "{word:?}");
        }
    }

    #[test]
    fn a_block_past_fifty_thousand_characters_is_plain() {
        let most = "a".repeat(MOST_CHARACTERS);
        assert!(highlight(&most, "rs").is_some());
        assert!(highlight(&format!("{most}a"), "rs").is_none());
        let wide = "é".repeat(MOST_CHARACTERS);
        assert!(highlight(&wide, "rs").is_some(), "counted in characters, not bytes");
    }

    #[test]
    fn a_line_past_the_longest_parsed_is_plain_and_the_next_still_highlighted() {
        let long = "int y; ".repeat(MOST_LINE / 7 + 1);
        let found = classes(&format!("{long}\nint x;\n"), "c");
        assert_eq!(found.first(), Some(&(format!("{long}\n"), None)));
        assert!(found.get(1).is_some_and(|(text, class)| text == "int" && class.is_some()), "{:?}", found.get(1));
    }

    #[test]
    fn a_pathological_block_is_bounded_in_time_and_still_whole() {
        let cases = [
            ("rs", "(".repeat(MOST_CHARACTERS)),
            ("json", "[".repeat(MOST_CHARACTERS)),
            ("html", "<a ".repeat(MOST_CHARACTERS / 3)),
            ("rs", format!("\"{}", "\\".repeat(MOST_CHARACTERS - 1))),
            ("py", "\"\"\"".repeat(MOST_CHARACTERS / 3)),
            ("js", format!("/*{}", "a*".repeat(MOST_CHARACTERS / 2 - 2))),
            ("rs", "{\n".repeat(MOST_CHARACTERS / 2)),
            ("c", "a".repeat(MOST_LINE + 1) + "\nint x;\n"),
        ];
        for (language, code) in cases {
            let started = Instant::now();
            let found = highlight(&code, language);
            let took = started.elapsed();
            assert!(took < Duration::from_secs(20), "{language}: {took:?}");
            if let Some(found) = found {
                assert_eq!(found.iter().map(|(range, _)| range.len()).sum::<usize>(), code.len(), "{language}");
            }
        }
    }
}
