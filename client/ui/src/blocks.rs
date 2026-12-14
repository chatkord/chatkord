//! What each paragraph of a body is beyond its words, and so where its lines stand and how much room it asks for:
//! a heading, subtext, a list item, an alert's title and words, a quote, a code block.

use crate::flow::Setting;
use chat::{Alert, Code, FenceId, Flow, Item, Line};

/// What a paragraph is.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Kind {
    /// Words.
    Words,
    /// A line of a fenced code block.
    Code(FenceId),
    /// A heading of a level, 1 the largest.
    Heading(u8),
    /// Subtext.
    Subtext,
    /// A list item.
    Item(Item),
    /// An alert's first line, which says its kind.
    Title,
    /// The empty line a table stands on, the `n`th table of the flow.
    Table(usize),
}

/// What is drawn before a list item's words.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Mark {
    /// A filled disc.
    Disc,
    /// A ring.
    Circle,
    /// A filled square.
    Square,
    /// A number as its list counts, with its stop.
    Number(String),
}

/// The box a list item's mark stands in, left of its words.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Marker {
    pub(crate) mark: Mark,
    /// The box's left edge.
    pub(crate) left: f32,
    /// The box's width.
    pub(crate) width: f32,
}

/// What stands round some paragraphs: one box to every run of paragraphs that share it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Boxed {
    /// A fenced code block's box.
    Code(FenceId),
    /// An alert, behind its bar.
    Alert(Alert),
}

/// A paragraph of a body.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Para {
    pub(crate) kind: Kind,
    pub(crate) quote: bool,
    pub(crate) alert: Option<Alert>,
    /// Where its lines start, from the body's left.
    pub(crate) left: f32,
    /// How far from the body's right they stop.
    pub(crate) right: f32,
    /// What its first line starts with, for an item.
    pub(crate) marker: Option<Marker>,
}

impl Para {
    /// The box it is in, if any.
    pub(crate) fn boxed(&self) -> Option<Boxed> {
        match (self.kind, self.alert) {
            (Kind::Code(fence), _) => Some(Boxed::Code(fence)),
            (_, Some(alert)) => Some(Boxed::Alert(alert)),
            _ => None,
        }
    }
}

/// The room a list of numbers takes before its words, as wide as its largest number.
fn numbered_width(words: f32, digits: u8) -> f32 {
    words * (design::LIST_NUMBER_EM + design::LIST_DIGIT_EM * f32::from(digits))
}

/// What each paragraph of `flow`'s text, between line breaks, is.
pub(crate) fn paras(flow: &Flow, setting: &Setting) -> Vec<Para> {
    let mut start = 0;
    let mut widths: Vec<f32> = Vec::new();
    flow.text()
        .split('\n')
        .map(|paragraph| {
            let range = start..start + paragraph.len();
            start = range.end + 1;
            if let Some(table) = flow.tables().iter().position(|table| table.at == range.start && range.is_empty()) {
                widths.clear();
                return Para {
                    kind: Kind::Table(table),
                    quote: false,
                    alert: None,
                    left: 0.0,
                    right: 0.0,
                    marker: None,
                };
            }
            let ends = range.end.max(range.start + 1);
            let look = flow
                .spans()
                .iter()
                .find(|span| span.bytes.start < ends && span.bytes.end > range.start)
                .map(|span| span.look)
                .unwrap_or_default();
            let kind = match (look.code, look.line) {
                (Some(Code::Block(fence)), _) => Kind::Code(fence),
                (_, Some(Line::Heading(level))) => Kind::Heading(level),
                (_, Some(Line::Subtext)) => Kind::Subtext,
                (_, Some(Line::Item(item))) => Kind::Item(item),
                (_, Some(Line::AlertTitle)) => Kind::Title,
                _ => Kind::Words,
            };
            let (mut left, right) = match (kind, look.alert, look.quote) {
                (Kind::Code(_), _, _) => (design::CODE_BLOCK_INSET, design::CODE_BLOCK_INSET),
                (_, Some(_), _) => (design::ALERT_INSET, design::ALERT_PAD_END),
                (_, None, true) => (setting.quote_indent, 0.0),
                (_, None, false) => (0.0, 0.0),
            };
            let mut marker = None;
            if let Kind::Item(item) = kind {
                let depth = usize::from(item.depth);
                let width = match item.ordinal {
                    Some(_) => numbered_width(setting.words.size, item.digits),
                    None => design::LIST_INDENT,
                };
                widths.resize(depth, design::LIST_INDENT);
                widths.truncate(depth + 1);
                widths.push(width);
                let inside: f32 = widths.iter().sum();
                marker = Some(Marker {
                    mark: match (item.ordinal, depth % 3) {
                        (Some(number), level) => Mark::Number(numbered(number, level)),
                        (None, 0) => Mark::Disc,
                        (None, 1) => Mark::Circle,
                        (None, _) => Mark::Square,
                    },
                    left: left + inside - width,
                    width,
                });
                left += inside;
            } else {
                widths.clear();
            }
            Para { kind, quote: look.quote, alert: look.alert, left, right, marker }
        })
        .collect()
}

/// A list's number as it counts at a depth: decimal, then lower-case letters, then lower-case roman numerals, with
/// its stop.
fn numbered(number: u32, level: usize) -> String {
    match level {
        0 => format!("{number}."),
        1 => format!("{}.", letters(number)),
        _ => format!("{}.", roman(number)),
    }
}

fn letters(mut number: u32) -> String {
    let mut out = Vec::new();
    while number > 0 {
        number -= 1;
        out.push(char::from(b'a' + u8::try_from(number % 26).unwrap_or_default()));
        number /= 26;
    }
    out.iter().rev().collect()
}

fn roman(mut number: u32) -> String {
    const DIGITS: [(u32, &str); 13] = [
        (1000, "m"),
        (900, "cm"),
        (500, "d"),
        (400, "cd"),
        (100, "c"),
        (90, "xc"),
        (50, "l"),
        (40, "xl"),
        (10, "x"),
        (9, "ix"),
        (5, "v"),
        (4, "iv"),
        (1, "i"),
    ];
    if number > 3999 {
        return number.to_string();
    }
    let mut out = String::new();
    for (value, digits) in DIGITS {
        while number >= value {
            out.push_str(digits);
            number -= value;
        }
    }
    out
}

/// The room above a paragraph that is first in its body or has `before` above it.
fn above(para: &Para, first: bool) -> f32 {
    match para.kind {
        Kind::Heading(_) if first => design::HEADING_ABOVE_FIRST,
        Kind::Heading(_) => design::HEADING_ABOVE,
        _ => 0.0,
    }
}

/// The room below a paragraph.
fn below(para: &Para) -> f32 {
    match para.kind {
        Kind::Heading(_) => design::HEADING_BELOW,
        Kind::Title => design::ALERT_TITLE_BELOW,
        Kind::Table(_) => design::TABLE_BELOW,
        _ => 0.0,
    }
}

/// How far a box's edge is from the lines inside it.
pub(crate) fn pad(boxed: Boxed) -> f32 {
    match boxed {
        Boxed::Code(_) => design::CODE_BLOCK_PAD,
        Boxed::Alert(_) => design::ALERT_PAD,
    }
}

/// The room between a box and what is beside it.
fn gap(boxed: Boxed, setting: &Setting) -> f32 {
    match boxed {
        Boxed::Code(_) => setting.block_gap,
        Boxed::Alert(_) => design::ALERT_GAP,
    }
}

/// The room before the first line of paragraph `at`, from the foot of the one before it: what each asks for, the
/// larger of the two as margins meet, and the padding of a box that ends or begins between them.
pub(crate) fn room_before(paras: &[Para], at: usize, setting: &Setting) -> f32 {
    let Some(this) = paras.get(at) else { return 0.0 };
    let opens = this.boxed();
    let Some(before) = at.checked_sub(1).and_then(|before| paras.get(before)) else {
        return above(this, true) + opens.map_or(0.0, pad);
    };
    // A table's own room below it is all a heading after it leaves.
    let after_table = matches!(before.kind, Kind::Table(_));
    let mut room = below(before).max(if after_table { 0.0 } else { above(this, false) });
    if matches!((before.kind, this.kind), (Kind::Item(_), Kind::Item(_))) {
        room = room.max(design::LIST_GAP);
    }
    let closes = before.boxed().filter(|boxed| Some(*boxed) != opens);
    let opens = opens.filter(|boxed| Some(*boxed) != before.boxed());
    for boxed in closes.into_iter().chain(opens) {
        room = room.max(gap(boxed, setting));
    }
    if let (Some(Boxed::Code(_)), Some(Boxed::Code(_))) = (closes, opens) {
        room = room.max(design::CODE_BLOCK_BELOW);
    }
    room + closes.map_or(0.0, pad) + opens.map_or(0.0, pad)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_number_counts_by_depth_in_digits_letters_and_roman_numerals() {
        assert_eq!(numbered(3, 0), "3.");
        assert_eq!(numbered(3, 1), "c.");
        assert_eq!(numbered(27, 1), "aa.");
        assert_eq!(numbered(14, 2), "xiv.");
        assert_eq!(numbered(4000, 2), "4000.");
    }
}
