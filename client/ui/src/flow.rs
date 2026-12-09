//! A message body laid out on Slint's own fonts: a [`Flow`] broken into lines by parley, and handed to Slint as
//! positioned pieces (runs of text, grounds, pictures, press areas), with the pointer's spot and a selection's
//! rectangles read back from the same layout. A body shaped once is held per row, so a new width only breaks it again.

use crate::theme;
use crate::{
    BodyGround, BodyGroundKind, BodyInk, BodyLaid, BodyPicture, BodyPress, BodyRect, BodyRun, BodySetting, BodyStroke,
};
use chat::{Code, Flow, Ground, Look, Press, Span};
use design::{MarkLook, Palette, Rgb, Weight};
use parley::style::{FontFamily, FontFamilyName, FontStyle, FontWeight, LineHeight};
use parley::{
    Affinity, BoundingBox, BreakReason, Cursor, FontContext, InlineBox, InlineBoxKind, Layout, LayoutContext,
    PositionedLayoutItem, Selection, StyleProperty, VerticalAlign, YieldData,
};
use screens::Spot;
use slint::fontique_012::fontique::GenericFamily;
use slint::{ModelRc, SharedString, VecModel};
use std::borrow::Cow;
use std::cell::RefCell;
use std::collections::HashMap;
use std::ops::Range;
use std::rc::Rc;

/// The id of the inline box that makes the room between the edited box's space and its mark: the custom emoji's boxes
/// are numbered from zero, so this is none of theirs.
const EDITED_GAP_BOX: u64 = u64::MAX;

/// The most bodies held at once, the one used longest ago going first: every row of the three panes' timelines,
/// each held whole, and the pins and the search's besides.
const MOST_HELD: usize = 4 * screens::chat::MAX_KEPT;

/// One type style as the window gives it, in logical pixels.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Typed {
    /// The size of the letters.
    pub(crate) size: f32,
    /// The height of a line.
    pub(crate) line_height: f32,
    /// How heavy it is set.
    pub(crate) weight: f32,
    /// The typeface's name.
    pub(crate) family: String,
}

/// What a body is set in: the message's words, its code's typeface, and the mark that says it was edited.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Setting {
    /// The words, whose size and line the others follow.
    pub(crate) words: Typed,
    /// Code, whose typeface counts.
    pub(crate) code: Typed,
    /// The box the mark stands in: the space before it and its line, set in the words' own line.
    pub(crate) stamp: Typed,
    /// The mark itself.
    pub(crate) mark: Typed,
    /// What the mark says; empty while the message was not edited.
    pub(crate) edited: String,
    /// The room between the box's space and the mark.
    pub(crate) edited_gap: f32,
    /// How far a quote's lines stand in, its bar in the room they leave.
    pub(crate) quote_indent: f32,
    /// How far a code block's lines stand in from each side of its box.
    pub(crate) code_inset: f32,
    /// The room inside a code block's box above and below its lines.
    pub(crate) code_pad: f32,
    /// The room between a block and what is beside it.
    pub(crate) block_gap: f32,
}

impl From<&crate::TypeLook> for Typed {
    fn from(look: &crate::TypeLook) -> Typed {
        Typed {
            size: look.size,
            line_height: look.line_height,
            weight: look.weight as f32,
            family: look.family.to_string(),
        }
    }
}

impl From<&BodySetting> for Setting {
    fn from(setting: &BodySetting) -> Setting {
        Setting {
            words: (&setting.words).into(),
            code: (&setting.code).into(),
            stamp: (&setting.stamp).into(),
            mark: (&setting.edited_mark).into(),
            edited: setting.edited.to_string(),
            edited_gap: setting.edited_gap,
            quote_indent: setting.quote_indent,
            code_inset: setting.code_inset,
            code_pad: setting.code_pad,
            block_gap: setting.block_gap,
        }
    }
}

/// What a piece is drawn in.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Ink {
    /// Words.
    Primary,
    /// The "(edited)" mark.
    Secondary,
    /// A mark or a link.
    Accent,
    /// A role's mention: its colour, where that reads on its ground.
    Picked(Rgb),
}

/// What a ground is behind.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Backing {
    /// A mention, a role without a colour or a channel.
    Mark,
    /// A role's mention: its colour thinly, with a hairline inside.
    Picked(MarkLook),
    /// Code.
    Code,
    /// A spoiler still hidden.
    Hidden,
    /// A spoiler pressed open.
    Shown,
    /// A quote's bar, in the room its lines stand in from.
    Quote,
    /// A code block's box, behind all its lines.
    CodeBlock,
}

/// A layout broken at a width, with the text it lays out and what each of its paragraphs is.
#[derive(Clone, Copy)]
struct Laid<'a> {
    layout: &'a Layout<()>,
    full: &'a str,
    blocks: &'a [Block],
    width: f32,
}

/// What a paragraph of a body is, which decides where its lines stand.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Block {
    /// Words.
    Words,
    /// A quote: its lines stand in, its bar in the room they leave.
    Quote,
    /// A code block: its lines stand in from both sides of a box with room above and below them.
    Code,
}

/// A stretch of one line drawn in one look.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct RunAt {
    /// Its letters.
    pub(crate) text: String,
    /// Where its first letter starts.
    pub(crate) x: f32,
    /// Where its baseline is.
    pub(crate) baseline: f32,
    /// Its advance and one line of room, so no ink that overhangs is cut.
    pub(crate) width: f32,
    /// The size of its letters.
    pub(crate) size: f32,
    /// How heavy.
    pub(crate) weight: f32,
    /// The typeface.
    pub(crate) family: String,
    /// Slanted.
    pub(crate) italic: bool,
    /// The colour it is drawn in.
    pub(crate) ink: Ink,
}

/// An underline or a strike through a stretch of one line, where and as thick as its font says.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct StrokeAt {
    /// Its box.
    pub(crate) rect: Rect,
    /// The colour of the letters it marks.
    pub(crate) ink: Ink,
}

/// A rectangle of a line behind a stretch of it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct GroundAt {
    /// What it is behind.
    pub(crate) backing: Backing,
    /// Its box: the stretch's advance by the line's height.
    pub(crate) rect: Rect,
}

/// A custom emoji's picture.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct PictureAt {
    /// The slot of `Pictures` that holds it.
    pub(crate) slot: i32,
    /// Its box.
    pub(crate) rect: Rect,
}

/// A stretch of one line that a press on it answers.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct PressAt {
    /// Which press of the body it is, in order.
    pub(crate) at: usize,
    /// Its box.
    pub(crate) rect: Rect,
    /// What a screen reader says, for the press's first stretch; empty for the others.
    pub(crate) label: String,
}

/// A box in the body's own pixels.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Rect {
    /// Left.
    pub(crate) x: f32,
    /// Top.
    pub(crate) y: f32,
    /// Width.
    pub(crate) width: f32,
    /// Height.
    pub(crate) height: f32,
}

/// A body laid out at one width.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Pieces {
    /// How tall it is.
    pub(crate) height: f32,
    /// Its text.
    pub(crate) runs: Vec<RunAt>,
    /// What stands behind it.
    pub(crate) grounds: Vec<GroundAt>,
    /// Its custom emoji.
    pub(crate) pictures: Vec<PictureAt>,
    /// What can be pressed.
    pub(crate) presses: Vec<PressAt>,
    /// The underlines and strikes through its text.
    pub(crate) strokes: Vec<StrokeAt>,
    /// The "(edited)" mark's box, which a tooltip stands over.
    pub(crate) edited: Option<Rect>,
    /// Where each of its lines ends, down from its top, in order.
    pub(crate) line_feet: Vec<f32>,
}

/// A body held: its flow, what its emoji and spoiler need, and its shaped layout as last broken.
struct Entry {
    flow: Flow,
    /// Each span's look when it is a role's in a colour of its own, as the palette draws it.
    looks: Vec<Option<MarkLook>>,
    revision: i32,
    pictures: Vec<Option<i32>>,
    hidden: String,
    used: u64,
    shaped: Option<Shaped>,
}

/// A body shaped for one setting, and what it was last broken and laid out at.
struct Shaped {
    setting: Setting,
    text: String,
    /// What each paragraph, between line breaks, is.
    blocks: Vec<Block>,
    layout: Layout<()>,
    broken: Option<(u32, Pieces)>,
}

/// Everything held on this thread: parley's contexts over Slint's fonts, and the bodies by row.
struct Held {
    fonts: FontContext,
    scratch: LayoutContext<()>,
    emoji_family: String,
    entries: HashMap<String, Entry>,
    tick: u64,
    revision: i32,
}

impl Held {
    fn new() -> Held {
        let mut collection = slint::fontique_012::shared_collection();
        let first = collection.generic_families(GenericFamily::Emoji).next();
        let emoji_family = first.and_then(|id| collection.family_name(id).map(str::to_owned)).unwrap_or_default();
        Held {
            fonts: FontContext { collection, source_cache: Default::default() },
            scratch: LayoutContext::new(),
            emoji_family,
            entries: HashMap::new(),
            tick: 0,
            revision: 0,
        }
    }
}

thread_local! {
    static HELD: RefCell<Option<Held>> = const { RefCell::new(None) };
}

/// Runs `then` on this thread's held bodies, made on first use; nothing where they are in use already.
fn held<R>(then: impl FnOnce(&mut Held) -> R) -> Option<R> {
    HELD.with(|cell| {
        let mut slot = cell.try_borrow_mut().ok()?;
        Some(then(slot.get_or_insert_with(Held::new)))
    })
}

/// Holds `flow` for the row `key`, with the slot of each custom emoji's picture (in the flow's order, none where it
/// has none yet), what a screen reader says of a hidden spoiler, and the palette its roles' colours are drawn from.
/// The revision it returns is what a layout is asked for: it stays while the body and its colours do not change, so a
/// layout kept stays.
pub(crate) fn hold(key: &str, flow: Flow, pictures: Vec<Option<i32>>, hidden: &str, palette: &Palette) -> i32 {
    let looks = flow
        .spans()
        .iter()
        .map(|span| match span.ground {
            Some(Ground::Role(Some(colour))) => Some(palette.mark(screens::colour::rgb(colour))),
            _ => None,
        })
        .collect();
    held(|held| {
        held.tick += 1;
        let used = held.tick;
        if let Some(entry) = held.entries.get_mut(key) {
            entry.used = used;
            if entry.flow == flow && entry.looks == looks && entry.pictures == pictures && entry.hidden == hidden {
                return entry.revision;
            }
        }
        held.revision = held.revision.wrapping_add(1);
        let revision = held.revision;
        let hidden = hidden.to_owned();
        held.entries.insert(key.to_owned(), Entry { flow, looks, revision, pictures, hidden, used, shaped: None });
        if held.entries.len() > MOST_HELD
            && let Some(oldest) = held.entries.iter().min_by_key(|(_, entry)| entry.used).map(|(key, _)| key.clone())
        {
            held.entries.remove(&oldest);
        }
        revision
    })
    .unwrap_or_default()
}

/// The body held for `key` is still shown, by a row kept as it was: it goes after those no longer shown.
pub(crate) fn touch(key: &str) {
    held(|held| {
        held.tick += 1;
        if let Some(entry) = held.entries.get_mut(key) {
            entry.used = held.tick;
        }
    });
}

/// What the press numbered `index` of the body `key` does.
pub(crate) fn press(key: &str, index: usize) -> Option<Press> {
    held(|held| {
        let entry = held.entries.get(key)?;
        entry.flow.spans().iter().filter_map(|span| span.press.as_ref()).nth(index).cloned()
    })
    .flatten()
}

/// The body `key` as it is drawn at `width` in `setting`: shaped again only when its setting changed, broken again
/// only when its width did.
pub(crate) fn laid(key: &str, width: f32, setting: &Setting) -> Option<Pieces> {
    held(|held| {
        let Held { fonts, scratch, emoji_family, entries, .. } = held;
        let entry = entries.get_mut(key)?;
        entry.fitted(fonts, scratch, emoji_family, width, setting).cloned()
    })
    .flatten()
}

/// Where the pointer at `(x, y)` of the body `key` is in its text, by the layout drawn last.
pub(crate) fn spot(key: &str, x: f32, y: f32) -> Option<Spot> {
    held(|held| {
        let entry = held.entries.get(key)?;
        let layout = &entry.shaped.as_ref()?.layout;
        Some(spot_in(layout, &entry.flow, x, y))
    })
    .flatten()
}

/// The rectangles of `range` of the body `key` at `width` in `setting`, one a line.
pub(crate) fn selection(key: &str, width: f32, setting: &Setting, range: Range<usize>) -> Vec<Rect> {
    held(|held| {
        let Held { fonts, scratch, emoji_family, entries, .. } = held;
        let entry = entries.get_mut(key)?;
        entry.fitted(fonts, scratch, emoji_family, width, setting)?;
        let shaped = entry.shaped.as_ref()?;
        Some(rects(&shaped.layout, &entry.flow.snapped(range)))
    })
    .flatten()
    .unwrap_or_default()
}

impl Entry {
    /// The pieces at `width` in `setting`, made if they are not the last made.
    fn fitted(
        &mut self,
        fonts: &mut FontContext,
        scratch: &mut LayoutContext<()>,
        emoji_family: &str,
        width: f32,
        setting: &Setting,
    ) -> Option<&Pieces> {
        let Entry { flow, looks, pictures, hidden, shaped, .. } = self;
        if shaped.as_ref().is_none_or(|shaped| shaped.setting != *setting) {
            *shaped = Some(shape(fonts, scratch, flow, setting));
        }
        let shaped = shaped.as_mut()?;
        let bits = width.to_bits();
        if shaped.broken.as_ref().is_none_or(|(at, _)| *at != bits) {
            break_lines(&mut shaped.layout, width, &shaped.blocks, setting);
            let laid = Laid { layout: &shaped.layout, full: &shaped.text, blocks: &shaped.blocks, width };
            let marked = Marked { flow, looks };
            let pieces = pieces_of(&laid, &marked, pictures, hidden, setting, emoji_family);
            shaped.broken = Some((bits, pieces));
        }
        shaped.broken.as_ref().map(|(_, pieces)| pieces)
    }
}

/// The families a text names: the one asked for, then the system's, as Slint asks for them.
fn families(family: &str) -> FontFamily<'static> {
    FontFamily::List(Cow::Owned(vec![
        FontFamilyName::Named(Cow::Owned(family.to_owned())),
        FontFamilyName::Generic(GenericFamily::SystemUi),
        FontFamilyName::Generic(GenericFamily::SansSerif),
    ]))
}

/// The families of a Unicode emoji: the emoji font first.
fn emoji_families(family: &str) -> FontFamily<'static> {
    FontFamily::List(Cow::Owned(vec![
        FontFamilyName::Generic(GenericFamily::Emoji),
        FontFamilyName::Named(Cow::Owned(family.to_owned())),
        FontFamilyName::Generic(GenericFamily::SystemUi),
    ]))
}

/// The size inline code is set at, in proportion to the words.
fn code_size(words: f32, code: Option<Code>) -> f32 {
    match code {
        Some(Code::Block) => words * design::CODE_BLOCK_EM,
        Some(Code::Inline) | None => words * design::CODE_INLINE_EM,
    }
}

/// Where a custom emoji's box has its baseline, so the box is centred on the line the words make: the words' own
/// baseline less half the room the box leaves.
fn emoji_baseline(fonts: &mut FontContext, scratch: &mut LayoutContext<()>, setting: &Setting, side: f32) -> f32 {
    let words = &setting.words;
    let mut builder = scratch.ranged_builder(fonts, "x", 1.0, false);
    builder.push_default(families(&words.family));
    builder.push_default(StyleProperty::FontSize(words.size));
    builder.push_default(StyleProperty::FontWeight(FontWeight::new(words.weight)));
    builder.push_default(StyleProperty::LineHeight(LineHeight::Absolute(words.line_height)));
    let mut plain: Layout<()> = builder.build("x");
    plain.break_all_lines(None);
    let baseline = plain.lines().next().map_or(0.0, |line| line.metrics().baseline);
    baseline - (plain.height() - side) / 2.0
}

/// `flow` and the stamp after it shaped in `setting`, every custom emoji an inline box.
fn shape(fonts: &mut FontContext, scratch: &mut LayoutContext<()>, flow: &Flow, setting: &Setting) -> Shaped {
    let words = &setting.words;
    let side = words.size * design::CUSTOM_EMOJI_EM;
    let baseline = if flow.emojis().is_empty() { 0.0 } else { emoji_baseline(fonts, scratch, setting, side) };
    let mut text = flow.text().to_owned();
    let stamp_from = text.len();
    let mark_from = (!setting.edited.is_empty()).then(|| {
        text.push(' ');
        let from = text.len();
        text.push_str(&setting.edited);
        from
    });
    // Unquantised advances scale linearly, so logical pixels at 1.0 are Slint's at any scale, and break the same.
    let mut builder = scratch.ranged_builder(fonts, &text, 1.0, false);
    builder.push_default(families(&words.family));
    builder.push_default(StyleProperty::FontSize(words.size));
    builder.push_default(StyleProperty::FontWeight(FontWeight::new(words.weight)));
    builder.push_default(StyleProperty::LineHeight(LineHeight::Absolute(words.line_height)));
    for span in flow.spans() {
        let range = span.bytes.clone();
        if let Some(code) = span.look.code {
            builder.push(families(&setting.code.family), range.clone());
            builder.push(StyleProperty::FontSize(code_size(words.size, Some(code))), range.clone());
        } else if span.look.emoji {
            builder.push(emoji_families(&words.family), range.clone());
        }
        if let Some(weight) = weight_of(span) {
            builder.push(StyleProperty::FontWeight(FontWeight::new(weight)), range.clone());
        }
        if span.look.italic {
            builder.push(StyleProperty::FontStyle(FontStyle::Italic), range);
        }
    }
    if let Some(mark_from) = mark_from {
        for (typed, range) in [(&setting.stamp, stamp_from..mark_from), (&setting.mark, mark_from..text.len())] {
            builder.push(families(&typed.family), range.clone());
            builder.push(StyleProperty::FontSize(typed.size), range.clone());
            builder.push(StyleProperty::FontWeight(FontWeight::new(typed.weight)), range);
        }
        builder.push_inline_box(InlineBox {
            id: EDITED_GAP_BOX,
            kind: InlineBoxKind::InFlow,
            index: mark_from,
            width: setting.edited_gap,
            height: 0.0,
            baseline: None,
            vertical_align: VerticalAlign::default(),
        });
    }
    for (id, emoji) in flow.emojis().iter().enumerate() {
        let id = u64::try_from(id).unwrap_or_default();
        let index = if flow.text().is_char_boundary(emoji.at) { emoji.at } else { 0 };
        builder.push_inline_box(InlineBox {
            id,
            kind: InlineBoxKind::InFlow,
            index,
            width: side,
            height: side,
            baseline: Some(baseline),
            vertical_align: VerticalAlign::default(),
        });
    }
    let layout = builder.build(&text);
    Shaped { setting: setting.clone(), text, blocks: blocks_of(flow), layout, broken: None }
}

/// What each paragraph of `flow`'s text, between line breaks, is.
fn blocks_of(flow: &Flow) -> Vec<Block> {
    let mut start = 0;
    flow.text()
        .split('\n')
        .map(|paragraph| {
            let range = start..start + paragraph.len();
            start = range.end + 1;
            let ends = range.end.max(range.start + 1);
            let mut spans = flow.spans().iter().filter(|span| span.bytes.start < ends && span.bytes.end > range.start);
            if spans.clone().any(|span| span.look.code == Some(Code::Block)) {
                Block::Code
            } else if spans.any(|span| span.look.quote) {
                Block::Quote
            } else {
                Block::Words
            }
        })
        .collect()
}

/// The room before the first line of paragraph `at`: a code block's padding, and a gap where it meets other words.
fn room_before(blocks: &[Block], at: usize, setting: &Setting) -> f32 {
    let (this, before) = (blocks.get(at).copied(), at.checked_sub(1).and_then(|before| blocks.get(before)).copied());
    match (before, this) {
        (None, Some(Block::Code)) => setting.code_pad,
        (Some(Block::Code), Some(Block::Code)) | (None, _) => 0.0,
        (Some(_), Some(Block::Code)) => setting.block_gap + setting.code_pad,
        (Some(Block::Code), _) => setting.code_pad + setting.block_gap,
        (Some(_), _) => 0.0,
    }
}

/// Breaks `layout` into lines `width` wide: a quote's lines stand in by its indent, a code block's from both sides,
/// with room above and below the block.
fn break_lines(layout: &mut Layout<()>, width: f32, blocks: &[Block], setting: &Setting) {
    // parley asserts a line is no wider than its layout, which a width that is no number fails.
    let width = if width.is_finite() { width.max(0.0) } else { f32::MAX };
    let mut lines = layout.break_lines();
    lines.state_mut().set_layout_max_advance(width);
    let (mut paragraph, mut first) = (0, true);
    loop {
        let (left, right) = match blocks.get(paragraph) {
            Some(Block::Quote) => (setting.quote_indent, 0.0),
            Some(Block::Code) => (setting.code_inset, setting.code_inset),
            Some(Block::Words) | None => (0.0, 0.0),
        };
        let left = left.clamp(0.0, width);
        let state = lines.state_mut();
        state.set_line_x(left);
        state.set_line_max_advance((width - left - right).max(0.0));
        if first {
            let y = state.line_y() + f64::from(room_before(blocks, paragraph, setting));
            state.set_line_y(y);
            first = false;
        }
        match lines.break_next() {
            None => break,
            Some(YieldData::LineBreak(line)) => {
                if line.reason == BreakReason::Explicit {
                    paragraph += 1;
                    first = true;
                }
            }
            Some(YieldData::MaxHeightExceeded(_) | YieldData::InlineBoxBreak(_)) => {
                // Neither comes: no line has a height limit and no box is ours to place; the rest breaks plainly.
                lines.break_remaining(width);
                return;
            }
        }
    }
    lines.finish();
}

/// A parley coordinate as the pixel it is.
#[expect(clippy::cast_possible_truncation, reason = "a layout's pixels are far inside what a float holds exactly")]
fn pixel(value: f64) -> f32 {
    value as f32
}

/// The left and right edges of `range`, which lies on one line, by parley's own selection geometry.
fn extent(layout: &Layout<()>, range: Range<usize>) -> Option<(f32, f32)> {
    let selection = Selection::new(
        Cursor::from_byte_index(layout, range.start, Affinity::Downstream),
        Cursor::from_byte_index(layout, range.end, Affinity::Upstream),
    );
    let mut edges: Option<(f64, f64)> = None;
    selection.geometry_with(layout, |rect: BoundingBox, _| {
        edges = Some(edges.map_or((rect.x0, rect.x1), |(left, right)| (left.min(rect.x0), right.max(rect.x1))));
    });
    edges.map(|(left, right)| (pixel(left), pixel(right)))
}

/// The rectangles `range` makes, one a line.
fn rects(layout: &Layout<()>, range: &Range<usize>) -> Vec<Rect> {
    if range.start >= range.end {
        return Vec::new();
    }
    let selection = Selection::new(
        Cursor::from_byte_index(layout, range.start, Affinity::Downstream),
        Cursor::from_byte_index(layout, range.end, Affinity::Upstream),
    );
    selection
        .geometry(layout)
        .into_iter()
        .map(|(rect, _)| Rect {
            x: pixel(rect.x0),
            y: pixel(rect.y0),
            width: pixel(rect.x1 - rect.x0),
            height: pixel(rect.y1 - rect.y0),
        })
        .collect()
}

/// What stands where the pointer is, as offsets of the flow's text.
fn spot_in(layout: &Layout<()>, flow: &Flow, x: f32, y: f32) -> Spot {
    let text = flow.text();
    let clamp = |range: Range<usize>| flow.snapped(range.start.min(text.len())..range.end.min(text.len()));
    let index = Cursor::from_point(layout, x, y).index();
    let at = flow.snapped(index..index).start;
    let word = clamp(Selection::word_from_point(layout, x, y).text_range());
    let before = text.get(..at).unwrap_or_default();
    let after = text.get(at..).unwrap_or_default();
    let start = before.rfind('\n').map_or(0, |newline| newline + 1);
    let end = after.find('\n').map_or(text.len(), |newline| at + newline);
    Spot { at, word, paragraph: start..end }
}

/// The weight a span is set in where it is not the words': bold, else a mention's, a role's or a channel's (a link
/// is in the words'); none in code, which has its own.
fn weight_of(span: &Span) -> Option<f32> {
    let weight = match (span.look.code, span.look.bold, span.ground) {
        (Some(_), _, _) | (None, false, Some(Ground::Link) | None) => return None,
        (None, true, _) => Weight::Bold,
        (None, false, Some(_)) => Weight::SemiBold,
    };
    Some(f32::from(weight.number()))
}

/// A flow with each span's look when it is a role's in a colour of its own.
struct Marked<'a> {
    flow: &'a Flow,
    looks: &'a [Option<MarkLook>],
}

/// The ink a span's letters are drawn in; `look` is its role's colours, if it has them.
fn ink_of(span: &Span, look: Option<MarkLook>) -> Ink {
    match (span.veil, span.ground, look) {
        (None, Some(_), Some(look)) => Ink::Picked(look.text),
        (None, Some(_), None) => Ink::Accent,
        (Some(_), _, _) | (None, None, _) => Ink::Primary,
    }
}

/// What a span's ground is, if it has one; `look` is its role's colours, if it has them.
fn backing_of(span: &Span, look: Option<MarkLook>) -> Option<Backing> {
    match (span.veil, span.ground, span.look.code) {
        (Some(veil), _, _) if veil.hidden => Some(Backing::Hidden),
        (Some(_), _, _) => Some(Backing::Shown),
        (None, Some(Ground::Link), _) => None,
        (None, Some(_), _) => Some(look.map_or(Backing::Mark, Backing::Picked)),
        (None, None, Some(Code::Inline)) => Some(Backing::Code),
        (None, None, Some(Code::Block) | None) => None,
    }
}

/// The pieces of `layout`, already broken: each line's stretches by the flow's spans, then its custom emoji.
fn pieces_of(
    laid: &Laid<'_>,
    marked: &Marked<'_>,
    pictures: &[Option<i32>],
    hidden: &str,
    setting: &Setting,
    emoji_family: &str,
) -> Pieces {
    let Laid { layout, full, blocks, width } = *laid;
    let Marked { flow, looks } = *marked;
    let words = &setting.words;
    let text = flow.text();
    let mut out = Pieces { height: layout.height(), ..Pieces::default() };
    // A code block's box: the top and bottom of the lines it holds so far.
    let mut code: Option<(f32, f32)> = None;
    let boxed = |out: &mut Pieces, (top, bottom): (f32, f32)| {
        let across = if width.is_finite() { width } else { layout.width() };
        let rect =
            Rect { x: 0.0, y: top - setting.code_pad, width: across, height: bottom - top + 2.0 * setting.code_pad };
        out.grounds.push(GroundAt { backing: Backing::CodeBlock, rect });
    };
    let mark_from = text.len() + ' '.len_utf8();
    let mut firsts = vec![true; flow.spans().len()];
    let press_of: Vec<Option<usize>> = flow
        .spans()
        .iter()
        .scan(0_usize, |count, span| {
            Some(span.press.as_ref().map(|_| {
                *count += 1;
                *count - 1
            }))
        })
        .collect();
    for line in layout.lines() {
        let metrics = *line.metrics();
        let lines = line.text_range();
        let (top, height) = (metrics.block_min_coord, metrics.block_max_coord - metrics.block_min_coord);
        out.line_feet.push(metrics.block_max_coord);
        let paragraph = full.get(..lines.start).map_or(0, |before| before.matches('\n').count());
        match (blocks.get(paragraph), code) {
            (Some(Block::Code), Some((first, _))) => code = Some((first, top + height)),
            (Some(Block::Code), None) => code = Some((top, top + height)),
            (_, Some(held)) => {
                boxed(&mut out, held);
                code = None;
            }
            (_, None) => {}
        }
        let mut quoted = false;
        for (index, span) in flow.spans().iter().enumerate() {
            let look = looks.get(index).copied().flatten();
            let from = span.bytes.start.max(lines.start);
            let mut to = span.bytes.end.min(lines.end);
            while to > from && text.get(from..to).is_some_and(|piece| piece.ends_with(['\n', '\r'])) {
                to -= 1;
            }
            if from >= to {
                continue;
            }
            let Some((left, right)) = extent(layout, from..to) else { continue };
            let rect = Rect { x: left, y: top, width: right - left, height };
            if span.look.quote && !quoted {
                quoted = true;
                out.grounds.push(GroundAt {
                    backing: Backing::Quote,
                    rect: Rect { x: 0.0, width: setting.quote_indent, ..rect },
                });
            }
            if let Some(backing) = backing_of(span, look) {
                out.grounds.push(GroundAt { backing, rect });
            }
            if !span.veil.is_some_and(|veil| veil.hidden) {
                let letters = text.get(from..to).unwrap_or_default();
                let ink = ink_of(span, look);
                out.runs.push(run_of(letters, span, ink, rect, metrics.baseline, setting, emoji_family));
                out.strokes.extend(strokes_of(&line, from, span, ink, rect, metrics.baseline));
            }
            if let (Some(press), Some(at)) = (span.press.as_ref(), press_of.get(index).copied().flatten()) {
                let first = firsts.get(index).copied().unwrap_or(false);
                if let Some(slot) = firsts.get_mut(index) {
                    *slot = false;
                }
                let label = match (first, press) {
                    (false, _) => String::new(),
                    (true, Press::Spoiler(_)) => hidden.to_owned(),
                    (true, _) => text.get(span.bytes.clone()).unwrap_or_default().to_owned(),
                };
                out.presses.push(PressAt { at, rect, label });
            }
        }
        let from = lines.start.max(mark_from);
        if from < lines.end && !setting.edited.is_empty() {
            let letters = full.get(from..lines.end).unwrap_or_default().trim_end_matches(['\n', '\r']);
            if let Some((left, right)) = extent(layout, from..lines.end) {
                let mark = &setting.mark;
                out.runs.push(RunAt {
                    text: letters.to_owned(),
                    x: left,
                    baseline: metrics.baseline,
                    width: right - left + words.line_height,
                    size: mark.size,
                    weight: mark.weight,
                    family: mark.family.clone(),
                    italic: false,
                    ink: Ink::Secondary,
                });
                out.edited = Some(Rect { x: left, y: top, width: right - left, height });
            }
        }
        for item in line.items() {
            if let PositionedLayoutItem::InlineBox(placed) = item {
                let slot = usize::try_from(placed.id).ok().and_then(|id| pictures.get(id).copied().flatten());
                let shown = usize::try_from(placed.id)
                    .ok()
                    .and_then(|id| flow.emojis().get(id))
                    .is_some_and(|emoji| !emoji.hidden);
                if let (Some(slot), true) = (slot, shown) {
                    out.pictures.push(PictureAt {
                        slot,
                        rect: Rect { x: placed.x, y: placed.y, width: placed.width, height: placed.height },
                    });
                }
            }
        }
    }
    if let Some(held) = code {
        boxed(&mut out, held);
        out.height += setting.code_pad;
    }
    out
}

/// One stretch of one line as a run.
fn run_of(
    letters: &str,
    span: &Span,
    ink: Ink,
    rect: Rect,
    baseline: f32,
    setting: &Setting,
    emoji_family: &str,
) -> RunAt {
    let Look { italic, code, emoji, .. } = span.look;
    let words = &setting.words;
    let (family, size, weight) = match code {
        Some(code) => (setting.code.family.clone(), code_size(words.size, Some(code)), setting.code.weight),
        None if emoji && !emoji_family.is_empty() => (emoji_family.to_owned(), words.size, words.weight),
        None => (words.family.clone(), words.size, weight_of(span).unwrap_or(words.weight)),
    };
    RunAt {
        text: letters.to_owned(),
        x: rect.x,
        baseline,
        width: rect.width + words.line_height,
        size,
        weight,
        family,
        italic,
        ink,
    }
}

/// The underline and the strike a stretch of a line takes, from the metrics of the font its first letter is set in.
fn strokes_of(
    line: &parley::Line<'_, ()>,
    from: usize,
    span: &Span,
    ink: Ink,
    rect: Rect,
    baseline: f32,
) -> Vec<StrokeAt> {
    let underline = span.look.underline || span.ground == Some(Ground::Link);
    if !underline && !span.look.strike {
        return Vec::new();
    }
    let font = line.items().find_map(|item| match item {
        PositionedLayoutItem::GlyphRun(glyphs) if glyphs.run().text_range().contains(&from) => {
            Some(*glyphs.run().font_metrics())
        }
        PositionedLayoutItem::GlyphRun(_) | PositionedLayoutItem::InlineBox(_) => None,
    });
    let Some(font) = font else { return Vec::new() };
    let stroke = |offset: f32, size: f32| StrokeAt { rect: Rect { y: baseline - offset, height: size, ..rect }, ink };
    let mut strokes = Vec::new();
    if underline {
        strokes.push(stroke(font.underline_offset, font.underline_size));
    }
    if span.look.strike {
        strokes.push(stroke(font.strikethrough_offset, font.strikethrough_size));
    }
    strokes
}

impl Ink {
    /// The ink as Slint draws it, and the colour of a picked one (transparent for the others, which read a token).
    fn drawn(self) -> (BodyInk, slint::Color) {
        match self {
            Ink::Primary => (BodyInk::Primary, slint::Color::default()),
            Ink::Secondary => (BodyInk::Secondary, slint::Color::default()),
            Ink::Accent => (BodyInk::Accent, slint::Color::default()),
            Ink::Picked(colour) => (BodyInk::Picked, theme::rgb(colour)),
        }
    }
}

impl Backing {
    /// The ground as Slint draws it, and the colour and edge of a picked one (transparent for the others, which read a
    /// token).
    fn drawn(self) -> (BodyGroundKind, slint::Color, slint::Color) {
        let token = |kind| (kind, slint::Color::default(), slint::Color::default());
        match self {
            Backing::Mark => token(BodyGroundKind::Mark),
            Backing::Picked(look) => (BodyGroundKind::Picked, theme::rgba(look.ground), theme::rgba(look.edge)),
            Backing::Code => token(BodyGroundKind::Code),
            Backing::Hidden => token(BodyGroundKind::Hidden),
            Backing::Shown => token(BodyGroundKind::Shown),
            Backing::Quote => token(BodyGroundKind::Quote),
            Backing::CodeBlock => token(BodyGroundKind::CodeBlock),
        }
    }
}

impl From<Rect> for BodyRect {
    fn from(rect: Rect) -> BodyRect {
        BodyRect { x: rect.x, y: rect.y, width: rect.width, height: rect.height }
    }
}

/// A font weight as Slint names it.
#[expect(clippy::cast_possible_truncation, reason = "a font weight is at most a thousand")]
fn whole(weight: f32) -> i32 {
    weight.round() as i32
}

/// A model of `items` that a repeater reads.
fn model<T: Clone + 'static>(items: Vec<T>) -> ModelRc<T> {
    ModelRc::from(Rc::new(VecModel::from(items)))
}

impl From<Pieces> for BodyLaid {
    fn from(pieces: Pieces) -> BodyLaid {
        BodyLaid {
            height: pieces.height,
            runs: model(
                pieces
                    .runs
                    .into_iter()
                    .map(|run| {
                        let (ink, picked) = run.ink.drawn();
                        BodyRun {
                            text: SharedString::from(run.text),
                            x: run.x,
                            baseline: run.baseline,
                            width: run.width,
                            size: run.size,
                            weight: whole(run.weight),
                            family: SharedString::from(run.family),
                            italic: run.italic,
                            ink,
                            picked,
                        }
                    })
                    .collect(),
            ),
            grounds: model(
                pieces
                    .grounds
                    .into_iter()
                    .map(|ground| {
                        let (kind, picked, edge) = ground.backing.drawn();
                        BodyGround { kind, picked, edge, rect: ground.rect.into() }
                    })
                    .collect(),
            ),
            pictures: model(
                pieces
                    .pictures
                    .into_iter()
                    .map(|picture| BodyPicture { picture: picture.slot, rect: picture.rect.into() })
                    .collect(),
            ),
            strokes: model(
                pieces
                    .strokes
                    .into_iter()
                    .map(|stroke| {
                        let (ink, picked) = stroke.ink.drawn();
                        BodyStroke { rect: stroke.rect.into(), ink, picked }
                    })
                    .collect(),
            ),
            presses: model(
                pieces
                    .presses
                    .into_iter()
                    .map(|press| BodyPress {
                        at: i32::try_from(press.at).unwrap_or_default(),
                        rect: press.rect.into(),
                        first: !press.label.is_empty(),
                        label: SharedString::from(press.label),
                    })
                    .collect(),
            ),
            line_feet: model(pieces.line_feet),
            edited_shown: pieces.edited.is_some(),
            edited: pieces.edited.map(BodyRect::from).unwrap_or_default(),
        }
    }
}

/// The rectangles of a selection as a model Slint reads.
pub(crate) fn rect_model(rects: Vec<Rect>) -> ModelRc<BodyRect> {
    model(rects.into_iter().map(BodyRect::from).collect())
}

#[cfg(test)]
mod tests {
    use super::*;
    use chat::{Around, Body, EmojiId, Mark, MarkKind};
    use proto::rules::Colour;
    use terms::{MemberId, RoleId};

    const KEY: &str = "content/1";
    use screens::harness::ADA;

    fn typed(style: design::TypeStyle) -> Typed {
        Typed {
            size: style.size(),
            line_height: style.line_height(),
            weight: f32::from(style.weight().number()),
            family: style.face().family().to_owned(),
        }
    }

    fn setting(edited: &str) -> Setting {
        Setting {
            words: typed(design::TypeStyle::Message),
            code: typed(design::TypeStyle::Mono),
            stamp: typed(design::TypeStyle::EditedBox),
            mark: typed(design::TypeStyle::EditedMark),
            edited: edited.to_owned(),
            edited_gap: design::EDITED_GAP,
            quote_indent: 16.0,
            code_inset: 12.0,
            code_pad: 8.0,
            block_gap: 2.0,
        }
    }

    /// Slint's testing backend with the bundled fonts, which parley's context then reads.
    fn start() {
        i_slint_backend_testing::init_no_event_loop();
        crate::fonts::install();
    }

    fn palette() -> Palette {
        Palette::new(design::Scheme::Dark)
    }

    fn flow_of(body: &Body) -> Flow {
        Flow::new(
            body,
            &Around {
                opens: &|_| false,
                colour: &|_| None,
                revealed: &|_| false,
                pictured: &|_| true,
                hidden: "a spoiler",
            },
        )
    }

    /// `ok :owl: @Ada`: text `ok  @Ada`, an emoji box at 3, the mention at 4..8.
    fn with_emoji_and_mention() -> Flow {
        let ada = MemberId::parse(ADA).unwrap();
        let owl = Mark { range: 3..8, kind: MarkKind::CustomEmoji(EmojiId::parse("e1").unwrap()) };
        let mention = Mark { range: 9..13, kind: MarkKind::Mention(ada) };
        flow_of(&Body::new("ok :owl: @Ada", vec![owl, mention]).unwrap())
    }

    #[test]
    fn a_selections_rectangles_are_parleys_and_the_words_after_an_emoji_box_start_after_it() {
        start();
        let flow = with_emoji_and_mention();
        assert_eq!(flow.text(), "ok  @Ada");
        hold(KEY, flow.clone(), vec![Some(7)], "a spoiler", &palette());
        let setting = setting("");
        let pieces = laid(KEY, 400.0, &setting).unwrap();
        let picture = pieces.pictures.first().unwrap();
        let mention = pieces.runs.iter().find(|run| run.ink == Ink::Accent).unwrap();
        assert!(picture.rect.x + picture.rect.width <= mention.x + 0.01, "{picture:?} against {mention:?}");
        let rects = selection(KEY, 400.0, &setting, 0..flow.text().len());
        assert_eq!(rects.len(), 1, "one line, one rectangle");
        let each = rects.first().unwrap();
        let words = pieces.runs.first().unwrap();
        assert!((each.x - words.x).abs() < 0.01, "{each:?} against {words:?}");
        assert!(each.x + each.width + 0.01 >= mention.x + mention.width - setting.words.line_height);
        assert!(picture.rect.x >= each.x && picture.rect.x + picture.rect.width <= each.x + each.width + 0.01);
    }

    #[test]
    fn a_mark_at_a_line_end_keeps_its_ground_with_its_text() {
        start();
        let ada = MemberId::parse(ADA).unwrap();
        let body =
            Body::new("one two three @Ada four five", vec![Mark { range: 14..18, kind: MarkKind::Mention(ada) }])
                .unwrap();
        hold(KEY, flow_of(&body), Vec::new(), "a spoiler", &palette());
        let setting = setting("");
        for width in [40.0, 70.0, 90.0, 110.0, 130.0, 400.0] {
            let pieces = laid(KEY, width, &setting).unwrap();
            let ground = pieces.grounds.iter().find(|ground| ground.backing == Backing::Mark).unwrap();
            let run = pieces.runs.iter().find(|run| run.ink == Ink::Accent).unwrap();
            assert!((ground.rect.x - run.x).abs() < 0.01, "at {width}: {ground:?} against {run:?}");
            let advance = run.width - setting.words.line_height;
            assert!((ground.rect.width - advance).abs() < 0.01, "at {width}: the ground is not as wide as its text");
            assert!(
                (ground.rect.y..ground.rect.y + ground.rect.height).contains(&run.baseline),
                "at {width}: the text is on another line than its ground: {ground:?} against {run:?}"
            );
        }
    }

    #[test]
    fn a_roles_mention_is_semi_bold_in_its_colour_on_its_tint_and_a_colourless_one_in_the_accent() {
        start();
        let (regulars, quiet) = (RoleId::parse("14").unwrap(), RoleId::parse("15").unwrap());
        let lilac = Colour::new(0xE2, 0xA6, 0xFF);
        let marks = vec![
            Mark { range: 0..9, kind: MarkKind::Role(regulars.clone()) },
            Mark { range: 10..16, kind: MarkKind::Role(quiet) },
        ];
        let body = Body::new("@Regulars @Quiet", marks).unwrap();
        let colour = |role: &RoleId| (*role == regulars).then_some(lilac);
        let around =
            Around { opens: &|_| false, colour: &colour, revealed: &|_| false, pictured: &|_| true, hidden: "" };
        let flow = Flow::new(&body, &around);
        let palette = palette();
        hold(KEY, flow, Vec::new(), "", &palette);
        let pieces = laid(KEY, 400.0, &setting("")).unwrap();
        let look = palette.mark(screens::colour::rgb(lilac));
        let inks: Vec<Ink> = pieces.runs.iter().filter(|run| run.text.starts_with('@')).map(|run| run.ink).collect();
        assert_eq!(inks, vec![Ink::Picked(look.text), Ink::Accent]);
        let semi_bold = f32::from(Weight::SemiBold.number());
        assert!(pieces.runs.iter().filter(|run| run.text.starts_with('@')).all(|run| run.weight == semi_bold));
        let grounds: Vec<Backing> = pieces.grounds.iter().map(|ground| ground.backing).collect();
        assert_eq!(grounds, vec![Backing::Picked(look), Backing::Mark]);
    }

    #[test]
    fn a_link_is_underlined_below_its_baseline_and_struck_words_are_crossed_above_it() {
        start();
        let body =
            Body::new("see https://example.invalid/a and ~~gone~~", vec![Mark { range: 4..29, kind: MarkKind::Link }])
                .unwrap();
        hold(KEY, flow_of(&body), Vec::new(), "", &palette());
        let pieces = laid(KEY, 400.0, &setting("")).unwrap();
        let link = pieces.runs.iter().find(|run| run.ink == Ink::Accent).unwrap();
        assert_eq!(link.weight, setting("").words.weight, "a link is set in the words' weight, not a mark's");
        let under = pieces.strokes.iter().find(|stroke| stroke.ink == Ink::Accent).unwrap();
        assert!((under.rect.x - link.x).abs() < 0.01, "{under:?} against {link:?}");
        assert!(under.rect.y > link.baseline && under.rect.height > 0.0, "{under:?} against {link:?}");
        let struck = pieces.strokes.iter().find(|stroke| stroke.ink == Ink::Primary).unwrap();
        assert!(struck.rect.y + struck.rect.height < link.baseline, "{struck:?} is not above the baseline");
    }

    #[test]
    fn a_new_width_breaks_again_and_the_pointer_finds_the_word_it_is_over() {
        start();
        hold(KEY, flow_of(&Body::plain("alpha beta gamma delta")), Vec::new(), "", &palette());
        let setting = setting("");
        let wide = laid(KEY, 400.0, &setting).unwrap();
        let narrow = laid(KEY, 60.0, &setting).unwrap();
        assert!(narrow.height > wide.height, "{} against {}", narrow.height, wide.height);
        let at = spot(KEY, 2.0, 2.0).unwrap();
        assert_eq!((at.at, at.word.start, at.paragraph), (0, 0, 0..22));
        assert!((5..=6).contains(&at.word.end), "the word is {:?}", at.word);
    }

    #[test]
    fn every_line_of_a_quote_stands_in_by_the_indent_and_its_bar_is_in_the_room_left() {
        start();
        hold(KEY, flow_of(&Body::plain("plain\n> one two three four five six seven")), Vec::new(), "", &palette());
        let setting = setting("");
        let pieces = laid(KEY, 90.0, &setting).unwrap();
        let (first, rest) = pieces.runs.split_first().unwrap();
        assert!(first.x.abs() < 0.01, "the plain line stands at the edge: {first:?}");
        assert!(rest.len() > 1, "the quote wraps: {rest:?}");
        for run in rest {
            assert!((run.x - setting.quote_indent).abs() < 0.01, "{run:?}");
            // A line's closing space may hang past the edge, as it is drawn as nothing; its letters may not.
            let letters = run.text.trim_end();
            hold("content/letters", flow_of(&Body::plain(letters)), Vec::new(), "", &palette());
            let alone = laid("content/letters", f32::INFINITY, &setting).unwrap();
            let advance = alone.runs[0].width - setting.words.line_height;
            assert!(run.x + advance <= 90.0 + 0.01, "{run:?}: its letters keep inside the width");
        }
        let bars: Vec<_> = pieces.grounds.iter().filter(|ground| ground.backing == Backing::Quote).collect();
        assert_eq!(bars.len(), rest.len(), "one bar a quoted line");
        assert!(bars.iter().all(|bar| bar.rect.x == 0.0 && bar.rect.width == setting.quote_indent));
    }

    #[test]
    fn a_code_block_is_one_box_its_lines_stand_in_from_and_the_words_round_it_keep_clear() {
        start();
        let body = Body::plain("before\n```\nlet one = 1;\nlet two = 2;\n```\nafter");
        hold(KEY, flow_of(&body), Vec::new(), "", &palette());
        let setting = setting("");
        let pieces = laid(KEY, 400.0, &setting).unwrap();
        let boxes: Vec<_> = pieces.grounds.iter().filter(|ground| ground.backing == Backing::CodeBlock).collect();
        let [code_box] = boxes[..] else { panic!("one box for the block: {boxes:?}") };
        assert!(pieces.grounds.iter().all(|ground| ground.backing != Backing::Code), "no ground a line");
        assert!((code_box.rect.width - 400.0).abs() < 0.01, "the box runs the body's width: {code_box:?}");
        let code: Vec<_> = pieces.runs.iter().filter(|run| run.family == setting.code.family).collect();
        assert_eq!(code.len(), 2, "{code:?}");
        let (top, bottom) = (code_box.rect.y, code_box.rect.y + code_box.rect.height);
        for run in &code {
            assert!((run.x - setting.code_inset).abs() < 0.01, "{run:?} stands in from the box's side");
            assert!(run.baseline - setting.words.size > top + setting.code_pad - 0.01, "{run:?} under the box's top");
            assert!(run.baseline < bottom - setting.code_pad, "{run:?} above the box's bottom");
        }
        let words = |said: &str| pieces.runs.iter().find(|run| run.text == said).unwrap();
        assert!(words("before").baseline < top - setting.block_gap, "the words before end above the box");
        assert!(words("after").baseline - setting.words.size > bottom, "the words after start below the box");
    }

    #[test]
    fn the_edited_mark_follows_the_words_smaller_with_a_box_to_rest_a_tooltip_on() {
        start();
        hold(KEY, flow_of(&Body::plain("hello")), Vec::new(), "", &palette());
        let pieces = laid(KEY, 400.0, &setting("(edited)")).unwrap();
        let mark = pieces.runs.iter().find(|run| run.ink == Ink::Secondary).unwrap();
        let words = pieces.runs.first().unwrap();
        assert!(mark.x > words.x + 1.0, "{mark:?} after {words:?}");
        assert!(
            (mark.size - design::TypeStyle::EditedMark.size()).abs() < f32::EPSILON,
            "{mark:?} is set in the mark's own style, not the box's"
        );
        let edited = pieces.edited.expect("the mark has a box");
        assert!((edited.x - mark.x).abs() < 0.01, "{edited:?} stands where the mark does: {mark:?}");
        assert!(edited.width > 1.0 && edited.height > 1.0, "{edited:?}");
    }

    #[test]
    fn a_message_never_edited_has_no_mark_box() {
        start();
        hold(KEY, flow_of(&Body::plain("hello")), Vec::new(), "", &palette());
        let pieces = laid(KEY, 400.0, &setting("")).unwrap();
        assert_eq!(pieces.edited, None);
        assert!(pieces.runs.iter().all(|run| run.ink != Ink::Secondary), "{:?}", pieces.runs);
    }
}
