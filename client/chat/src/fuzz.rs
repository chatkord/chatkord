//! The fuzz target's entry for what the client reads of a message's `ansi` code block.

use crate::ansi::stretches;
use crate::body::Body;

/// An `ansi` block's code, whatever the bytes: its stretches stand in order, none empty or overlapping, each on
/// character boundaries with no escape in it, no more of them than the code has escapes and introducers, plus one; the
/// same code in a message's fence is read, and copied without an escape.
pub fn ansi_block(data: &[u8]) {
    let code = String::from_utf8_lossy(data);
    let said = stretches(&code);
    let mut end = 0;
    for (range, _) in &said {
        assert!(end <= range.start && range.start < range.end, "a stretch out of order or empty: {range:?}");
        let text = code.get(range.clone());
        assert!(text.is_some(), "a stretch off a character's boundary: {range:?}");
        assert!(text.is_none_or(|text| !text.contains(['\u{1b}', '\u{9b}'])), "an escape shown: {text:?}");
        end = range.end;
    }
    assert!(end <= code.len(), "a stretch past the code's end");
    let most = code.matches(['\u{1b}', '\u{9b}', '\u{241b}']).count() + 1;
    assert!(said.len() <= most, "{} stretches from {most} sequences at most", said.len());
    let copied = Body::plain(format!("```ansi\n{code}\n```")).code_block(0);
    // A fence inside the code may close the block, and what follows it is not `ansi`.
    let whole = !code.contains(['`', '~']);
    assert!(!whole || copied.is_none_or(|text| !text.contains(['\u{1b}', '\u{9b}'])), "an escape copied");
}

#[cfg(test)]
mod tests {
    use super::ansi_block;
    use std::path::{Path, PathBuf};

    fn seeds(target: &str) -> std::io::Result<Vec<(PathBuf, Vec<u8>)>> {
        proto::fuzz::seeds(&Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fuzz/seeds"), target)
    }

    #[test]
    fn every_kept_ansi_block_is_cut_without_showing_a_sequence() {
        let kept = seeds("ansi_block").expect("the seeds");
        assert!(!kept.is_empty(), "the seeds are where the test looks");
        for (_, input) in kept {
            ansi_block(&input);
        }
    }
}
