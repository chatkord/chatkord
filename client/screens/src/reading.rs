//! A time token said where the reader is: the one place a moment becomes words, so what a screen draws, what a tooltip
//! reads and what a selection counts its offsets in are one text.

use chat::{Body, Time, TimeSaid, TimeStyle, TimeZone};
use words::{Sentence, Words};

/// The reader's time, as a body asks it: their zone and the wall clock of the last update.
pub(crate) struct Reading<'a> {
    pub(crate) words: &'a Words,
    pub(crate) zone: &'a TimeZone,
    /// Seconds since the epoch when the window was last told; none before the first update.
    pub(crate) wall: Option<i64>,
}

impl Reading<'_> {
    /// `time` as the reader's clock says it, with its tooltip: the whole date and time to the second, and under it how
    /// long ago or from now when the wall clock is known. None where the moment is outside what a calendar holds, or
    /// a relative one has no clock to count from, which leaves the token as it was written.
    pub(crate) fn said(&self, time: Time) -> Option<TimeSaid> {
        let elapsed = self.wall.map(|wall| self.words.say(&Sentence::Elapsed(time.elapsed(wall))));
        let at = chat::local(time.seconds, self.zone);
        let text = match time.style {
            TimeStyle::Relative => elapsed.clone()?,
            TimeStyle::Moment(style) => self.words.say(&Sentence::Moment { at: at?, style }),
        };
        let full = at.map(|at| self.words.say(&Sentence::MomentFull(at)));
        let tip = match (full, elapsed) {
            (Some(full), Some(elapsed)) => format!("{full}\n{elapsed}"),
            (Some(only), None) | (None, Some(only)) => only,
            (None, None) => String::new(),
        };
        Some(TimeSaid { text, tip })
    }
}

/// The first second, since the epoch, at which a relative time token in `body` says something else than it does at
/// `wall`; none where it holds none.
pub(crate) fn next_change(body: &Body, wall: i64) -> Option<i64> {
    if !body.text().contains("<t:") {
        return None;
    }
    body.every_run().filter_map(|run| run.style.time?.next_change(wall)).min()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_relative_time_token_in_a_table_cell_changes_as_one_outside_does() {
        let body = Body::plain("| when |\n|---|\n| <t:900:R> |");
        assert_eq!(next_change(&body, 1000), next_change(&Body::plain("<t:900:R>"), 1000));
        assert!(next_change(&body, 1000).is_some());
    }
}
