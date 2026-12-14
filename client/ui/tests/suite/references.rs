//! The reference images and the tests that check them agree: every PNG in `tests/refs` is named by a check of the
//! suite. Tests run one to a process, so no run sees every name; the suite's own sources hold them as string literals,
//! and this reads those. It is a test of the suite's own files, in the crate that owns them: a reference no test
//! checks goes stale unseen, and a changed name leaves its old picture behind.

use std::collections::BTreeSet;
use std::path::Path;

/// A part of a reference's name, as a check's literal gives it.
#[derive(Debug, PartialEq)]
enum Piece {
    /// Text that stands as written.
    Fixed(String),
    /// A scheme's name, which a check puts in as `light` or `dark`.
    Scheme,
    /// Any one of the literals the suite writes elsewhere, a state's name from its table.
    Named,
}

/// The string literals of `source`, comments and character literals left out.
fn literals(source: &str) -> Vec<String> {
    let chars: Vec<char> = source.chars().collect();
    let (mut found, mut at) = (Vec::new(), 0);
    while at < chars.len() {
        match chars[at] {
            '/' if chars.get(at + 1) == Some(&'/') => {
                while at < chars.len() && chars[at] != '\n' {
                    at += 1;
                }
            }
            '\'' if chars.get(at + 1) == Some(&'"') && chars.get(at + 2) == Some(&'\'') => at += 3,
            '"' => {
                let mut text = String::new();
                at += 1;
                while at < chars.len() && chars[at] != '"' {
                    if chars[at] == '\\' {
                        at += 1;
                    }
                    text.extend(chars.get(at));
                    at += 1;
                }
                found.push(text);
                at += 1;
            }
            _ => at += 1,
        }
    }
    found
}

/// What a literal says of a reference's name: its text, with each `{..}` a piece of its own.
fn pieces(literal: &str) -> Vec<Piece> {
    let mut pieces = Vec::new();
    let mut rest = literal;
    while let Some((before, after)) = rest.split_once('{') {
        let Some((inner, tail)) = after.split_once('}') else { break };
        if !before.is_empty() {
            pieces.push(Piece::Fixed(before.to_owned()));
        }
        let scheme = inner.is_empty() || inner.contains("scheme") || inner.contains("word(");
        pieces.push(if scheme { Piece::Scheme } else { Piece::Named });
        rest = tail;
    }
    if !rest.is_empty() {
        pieces.push(Piece::Fixed(rest.to_owned()));
    }
    pieces
}

/// Whether `name` is what `pieces` spell, the `Named` ones as any of `known`.
fn spells(pieces: &[Piece], name: &str, known: &BTreeSet<String>) -> bool {
    let Some((first, rest)) = pieces.split_first() else { return name.is_empty() };
    match first {
        Piece::Fixed(text) => name.strip_prefix(text.as_str()).is_some_and(|after| spells(rest, after, known)),
        Piece::Scheme => ["light", "dark"]
            .iter()
            .any(|scheme| name.strip_prefix(scheme).is_some_and(|after| spells(rest, after, known))),
        Piece::Named => {
            known.iter().any(|word| name.strip_prefix(word.as_str()).is_some_and(|after| spells(rest, after, known)))
        }
    }
}

/// Whether a check of the suite can name the reference `name`: a literal that spells it, or spells it before the
/// scheme a check adds.
fn is_checked(name: &str, all: &[Vec<Piece>], known: &BTreeSet<String>) -> bool {
    all.iter().any(|pieces| {
        spells(pieces, name, known)
            || ["-light", "-dark"]
                .iter()
                .any(|scheme| name.strip_suffix(scheme).is_some_and(|stem| spells(pieces, stem, known)))
    })
}

#[test]
fn every_reference_image_is_checked_by_a_test() {
    let suite = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests").join("suite");
    let mut all = Vec::new();
    let mut known = BTreeSet::new();
    for entry in std::fs::read_dir(&suite).unwrap() {
        let path = entry.unwrap().path();
        if path.extension().is_none_or(|extension| extension != "rs") || path.ends_with("references.rs") {
            continue;
        }
        for literal in literals(&std::fs::read_to_string(&path).unwrap()) {
            let plain = literal.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-');
            if plain && literal.len() <= 40 {
                known.insert(literal.clone());
            }
            let spelled = pieces(&literal);
            let letters: usize = spelled
                .iter()
                .map(|piece| {
                    if let Piece::Fixed(text) = piece {
                        text.chars().filter(char::is_ascii_lowercase).count()
                    } else {
                        0
                    }
                })
                .sum();
            if letters >= 3 && !literal.contains(char::is_whitespace) {
                all.push(spelled);
            }
        }
    }
    let refs = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests").join("refs");
    let mut orphans = Vec::new();
    for entry in std::fs::read_dir(&refs).unwrap() {
        let path = entry.unwrap().path();
        let name = path.file_stem().unwrap().to_string_lossy().into_owned();
        if !is_checked(&name, &all, &known) {
            orphans.push(name);
        }
    }
    orphans.sort();
    assert!(orphans.is_empty(), "references no test checks, to be deleted: {orphans:#?}");
}

#[test]
fn a_literal_is_split_into_what_it_spells_and_what_a_check_puts_in() {
    let known = BTreeSet::from(["listed".to_owned(), String::new()]);
    let spelled = pieces("frame-{kind}-{shut}");
    assert_eq!(spelled.len(), 4, "{spelled:?}");
    assert!(spells(&pieces("app-{name}-{scheme}"), "app-listed-dark", &BTreeSet::from(["listed".to_owned()])));
    assert!(!spells(&pieces("app-{name}-{scheme}"), "app-other-dark", &BTreeSet::from(["listed".to_owned()])));
    assert_eq!(literals("a(\"one\", '\"', \"two\" /* x */); // \"no\"\n\"three\""), ["one", "two", "three"]);
    assert!(is_checked("tooltip-dark", &[pieces("tooltip")], &known), "a scheme is added to a bare name");
    assert!(!is_checked("tooltip-dusk", &[pieces("tooltip")], &known));
}
