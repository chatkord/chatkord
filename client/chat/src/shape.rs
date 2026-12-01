//! What decides a row's height before it is laid out: what kind of row it is, how many lines its words take at each
//! width a line may hold, and the parts of fixed height it carries. No size is known here: [`crate::Heights`] learns
//! each from the rows measured.

use crate::message::Message;
use crate::rows::{Row, RowKey};

/// How many widths of a line, in characters, the lines of words are counted at.
pub(crate) const WIDTHS: usize = 21;

/// The characters a line holds at width `at`: from 12, each about 19 % more, to about 380, a narrow window's to a
/// wide screen's.
fn per_line(at: usize) -> f32 {
    let step = at as f32 / 4.0;
    12.0 * step.exp2()
}

/// How many of a shape's measures there are: its kind's four, its lines, and [`PARTS`].
pub(crate) const FEATURES: usize = KINDS + 1 + PARTS;

const KINDS: usize = 4;

/// The parts of fixed height a message row may carry, as [`Shape::fixed`] counts them.
const PARTS: usize = 10;

/// What kind of row it is, which decides the room round its words.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Kind {
    /// A day line.
    Day,
    /// A message that starts a run, its author's name over it and the space between runs above it.
    Opens,
    /// A message that starts a run under a day line, which stands in for the space between runs.
    OpensUnderDay,
    /// A message that carries a run on.
    CarriesOn,
}

/// A row as its height depends on it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Shape {
    kind: Kind,
    /// The lines its words take at each width of [`per_line`].
    lines: [u32; WIDTHS],
    /// How many of each part it carries: a reply's quoted line, one picture, a grid of them, the grid's rows past two,
    /// files, a link card, its description, its picture, reactions, a thread's chip.
    fixed: [f32; PARTS],
}

impl Shape {
    /// The shape of `message`, starting a run or not, under a day line or not.
    fn of_message(message: &Message, kind: Kind) -> Shape {
        let mut fixed = [0.0; PARTS];
        let mut lines = [0_u32; WIDTHS];
        let Some(body) = &message.body else {
            // A deleted message says so on one line, and shows nothing it carried.
            return Shape { kind, lines: [1; WIDTHS], fixed };
        };
        if !body.text().is_empty() {
            for paragraph in body.text().split('\n') {
                let chars = paragraph.chars().count() as f32;
                for (at, count) in lines.iter_mut().enumerate() {
                    #[expect(
                        clippy::cast_possible_truncation,
                        clippy::cast_sign_loss,
                        reason = "a whole count of lines"
                    )]
                    let wrapped = (chars / per_line(at)).ceil().max(1.0) as u32;
                    *count = count.saturating_add(wrapped);
                }
            }
        }
        let pictures =
            message.attachments.iter().filter(|file| file.picture.and_then(|p| p.thumbnail).is_some()).count();
        let files = message.attachments.len() - pictures;
        let across = if pictures == 4 { 2 } else { 3 };
        let present = |shown: bool| if shown { 1.0 } else { 0.0 };
        let count = |many: usize| many as f32;
        fixed[0] = present(message.reply.is_some());
        fixed[1] = present(pictures == 1);
        fixed[2] = present(pictures > 1);
        fixed[3] = count(pictures.div_ceil(across).saturating_sub(2));
        fixed[4] = count(files);
        fixed[5] = present(message.preview.is_some());
        fixed[6] = present(message.preview.as_ref().is_some_and(|card| !card.description.is_empty()));
        fixed[7] = present(message.preview.as_ref().is_some_and(|card| card.picture.is_some()));
        fixed[8] = present(!message.reactions.is_empty());
        fixed[9] = present(message.thread.is_some());
        Shape { kind, lines, fixed }
    }

    /// Its measures with its words wrapped at width `at` of [`per_line`]: which kind it is, its lines, its parts.
    pub(crate) fn features(&self, at: usize) -> [f64; FEATURES] {
        let mut features = [0.0; FEATURES];
        let kind = match self.kind {
            Kind::Day => 0,
            Kind::Opens => 1,
            Kind::OpensUnderDay => 2,
            Kind::CarriesOn => 3,
        };
        features[kind] = 1.0;
        features[KINDS] = f64::from(self.lines.get(at).copied().unwrap_or_default());
        for (feature, part) in features[KINDS + 1..].iter_mut().zip(self.fixed) {
            *feature = f64::from(part);
        }
        features
    }

    /// Which of [`Shape::features`] is a kind of row, whose prior is a whole row's height.
    pub(crate) fn is_kind(feature: usize) -> bool {
        feature < KINDS
    }
}

/// The shape of each of `rows`, a list's rows in order, by its key.
pub fn shapes(rows: &[Row<'_>]) -> Vec<(RowKey, Shape)> {
    let mut before = None;
    rows.iter()
        .map(|row| {
            let shape = match row {
                Row::Day(_) => Shape { kind: Kind::Day, lines: [0; WIDTHS], fixed: [0.0; PARTS] },
                Row::Message { message, starts_run: false } => Shape::of_message(message, Kind::CarriesOn),
                Row::Message { message, starts_run: true } if matches!(before, Some(Row::Day(_))) => {
                    Shape::of_message(message, Kind::OpensUnderDay)
                }
                Row::Message { message, starts_run: true } => Shape::of_message(message, Kind::Opens),
            };
            before = Some(*row);
            (row.key(), shape)
        })
        .collect()
}
