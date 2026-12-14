//! A message body laid out on Slint's own fonts: a [`Flow`] broken into lines by parley, and handed to Slint as
//! positioned pieces (runs of text, grounds, pictures, press areas), with the pointer's spot and a selection's
//! rectangles read back from the same layout. A body shaped once is held per row, so a new width only breaks it again,
//! unless a table begins or stops being scrolled across, whose scroll bar takes room under it.

use crate::blocks::{self, Boxed, Mark, Para};
use crate::theme;
use crate::{
    BodyAlert, BodyGround, BodyGroundKind, BodyIcon, BodyInk, BodyLaid, BodyPicture, BodyPress, BodyRect, BodyRun,
    BodySetting, BodyStroke, BodyTable, BodyTime,
};
use chat::{Alert, Align, Code, Flow, Ground, Line, Look, Press, Span, Tabled};
use design::{MarkLook, Palette, Rgb, Weight};
use parley::style::{FontFamily, FontFamilyName, FontStyle, FontWeight, LineHeight, OverflowWrap};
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

/// The id of the inline box the first table stands in, the others numbered on from it: past any custom emoji's.
const TABLE_BOX: u64 = 1 << 32;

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
    /// The room between a block and what is beside it.
    pub(crate) block_gap: f32,
    /// What an alert's title says for each kind, in the order of [`ALERTS`].
    pub(crate) alert_titles: Vec<String>,
}

/// The kinds of alert, in the order their titles are numbered.
pub(crate) const ALERTS: [Alert; 5] = [Alert::Note, Alert::Tip, Alert::Important, Alert::Warning, Alert::Caution];

/// A kind of alert as Slint names it.
fn alert_drawn(alert: Alert) -> BodyAlert {
    match alert {
        Alert::Note => BodyAlert::Note,
        Alert::Tip => BodyAlert::Tip,
        Alert::Important => BodyAlert::Important,
        Alert::Warning => BodyAlert::Warning,
        Alert::Caution => BodyAlert::Caution,
    }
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
            block_gap: setting.block_gap,
            alert_titles: Vec::new(),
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
    /// An alert's words.
    Chat,
    /// An alert's title, in its kind's colour.
    Alert(Alert),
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
    /// The ground an `ansi` code block's sequences set behind a stretch, in its scheme's colour.
    Ansi(Rgb),
    /// A time token's faint ground.
    Time,
    /// An alert's bar, in its kind's colour.
    Alert(Alert),
    /// A list's filled disc.
    Disc,
    /// A list's ring.
    Circle,
    /// A list's filled square.
    Square,
    /// A table's header row.
    TableHeader,
    /// An odd row of a table's body.
    TableOdd,
    /// An even row of a table's body.
    TableEven,
    /// The rule under a table's row.
    TableRule,
}

/// A layout broken at a width, with the text it lays out and what each of its paragraphs is.
#[derive(Clone, Copy)]
struct Laid<'a> {
    layout: &'a Layout<()>,
    full: &'a str,
    blocks: &'a [Para],
    width: f32,
    tables: &'a [TableLaid],
    /// The widest a code block's box is.
    most: f32,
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
    /// Set against the right edge of its box, whose left is `x` and width `width`.
    pub(crate) align_end: bool,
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

/// The icon of an alert's title.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct IconAt {
    /// Which kind of alert it is the icon of.
    pub(crate) alert: Alert,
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
    /// The whole address a masked link goes to, which a tooltip under the pointer reads.
    pub(crate) address: Option<String>,
}

/// A stretch of one line that is a time token, which a tooltip stands over.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct TimeAt {
    /// What the tooltip reads: the full date and time, the relative time under it.
    pub(crate) tip: String,
    /// Its box.
    pub(crate) rect: Rect,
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

/// A table's place in a body: its box, as wide as the body at most, and how wide it is whole.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct TableAt {
    /// Where it stands.
    pub(crate) rect: Rect,
    /// How wide it is whole, which the box scrolls across.
    pub(crate) content: f32,
    /// How tall it is, which is the box's height but for the scroll bar's rail under it while it scrolls across.
    pub(crate) tall: f32,
    /// Its cells' pieces, from its own top left.
    pub(crate) pieces: Pieces,
}

/// A table laid out, which the width it is shown at does not change.
#[derive(Clone, Debug, PartialEq)]
struct TableLaid {
    width: f32,
    height: f32,
    pieces: Pieces,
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
    /// An alert title's icons.
    pub(crate) icons: Vec<IconAt>,
    /// What can be pressed.
    pub(crate) presses: Vec<PressAt>,
    /// The underlines and strikes through its text.
    pub(crate) strokes: Vec<StrokeAt>,
    /// The "(edited)" mark's box, which a tooltip stands over.
    pub(crate) edited: Option<Rect>,
    /// The time tokens' boxes, each with its tooltip.
    pub(crate) times: Vec<TimeAt>,
    /// The tables standing in it.
    pub(crate) tables: Vec<TableAt>,
    /// Each code block's box, in order, which its copy button stands in.
    pub(crate) codes: Vec<Rect>,
    /// Where each of its lines ends, down from its top, in order.
    pub(crate) line_feet: Vec<f32>,
}

/// The colours a span's palette gives it: a role's mention's look, a highlighted or `ansi` code's ink, and the
/// ground an `ansi` code sets.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct Inked {
    mark: Option<MarkLook>,
    code: Option<Rgb>,
    ground: Option<Rgb>,
}

/// A body held: its flow, what its emoji and spoiler need, and its shaped layout as last broken.
struct Entry {
    flow: Flow,
    /// Each span's look when it is a role's in a colour of its own, as the palette draws it.
    looks: Vec<Inked>,
    /// The same for the spans of each cell of each table, by table, row and cell.
    table_looks: Vec<Vec<Vec<Vec<Inked>>>>,
    revision: i32,
    pictures: Vec<Option<i32>>,
    hidden: String,
    used: u64,
    shaped: Option<Shaped>,
}

/// A body shaped for one setting and the tables a width scrolls across, and what it was last broken and laid out at.
struct Shaped {
    setting: Setting,
    text: String,
    /// What each paragraph, between line breaks, is.
    blocks: Vec<Para>,
    layout: Layout<()>,
    tables: Vec<TableLaid>,
    /// Which tables are wider than the width it was shaped for, each standing over its scroll bar's rail.
    across: Vec<bool>,
    /// The width and the widest code block it was broken at, as bits, and what that made.
    broken: Option<((u32, u32), Pieces)>,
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
    let looks = inked(&flow, palette);
    let table_looks: Vec<Vec<Vec<Vec<Inked>>>> = flow
        .tables()
        .iter()
        .map(|table| table.rows.iter().map(|row| row.iter().map(|cell| inked(cell, palette)).collect()).collect())
        .collect();
    held(|held| {
        held.tick += 1;
        let used = held.tick;
        if let Some(entry) = held.entries.get_mut(key) {
            entry.used = used;
            if entry.flow == flow
                && entry.looks == looks
                && entry.table_looks == table_looks
                && entry.pictures == pictures
                && entry.hidden == hidden
            {
                return entry.revision;
            }
        }
        held.revision = held.revision.wrapping_add(1);
        let revision = held.revision;
        let hidden = hidden.to_owned();
        held.entries
            .insert(key.to_owned(), Entry { flow, looks, table_looks, revision, pictures, hidden, used, shaped: None });
        if held.entries.len() > MOST_HELD
            && let Some(oldest) = held.entries.iter().min_by_key(|(_, entry)| entry.used).map(|(key, _)| key.clone())
        {
            held.entries.remove(&oldest);
        }
        revision
    })
    .unwrap_or_default()
}

/// What each span of `flow` is inked in where its own palette says: a role's colours, a highlighted code's ink.
fn inked(flow: &Flow, palette: &Palette) -> Vec<Inked> {
    flow.spans()
        .iter()
        .map(|span| Inked {
            mark: match span.ground {
                Some(Ground::Role(Some(colour))) => Some(palette.mark(screens::colour::rgb(colour))),
                _ => None,
            },
            code: span
                .look
                .syntax
                .map(|syntax| palette.syntax(syntax))
                .or_else(|| span.look.ansi?.ink.map(|ink| palette.ansi_ink(ink))),
            ground: span.look.ansi.and_then(|ansi| ansi.ground).map(|ground| palette.ansi_ground(ground)),
        })
        .collect()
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
        entry.flow.presses().nth(index).cloned()
    })
    .flatten()
}

/// The body `key` as it is drawn at `width` in `setting`, a code block's box at most `most` wide: shaped again only
/// when its setting changed or a table began or stopped being scrolled across, broken again only when a width did.
pub(crate) fn laid(key: &str, width: f32, most: f32, setting: &Setting) -> Option<Pieces> {
    held(|held| {
        let Held { fonts, scratch, emoji_family, entries, .. } = held;
        let entry = entries.get_mut(key)?;
        entry.fitted(fonts, scratch, emoji_family, (width, most), setting).cloned()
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

/// The rectangles of `range` of the body `key` at `width` in `setting`, a code block at most `most` wide, one a line.
pub(crate) fn selection(key: &str, width: f32, most: f32, setting: &Setting, range: Range<usize>) -> Vec<Rect> {
    held(|held| {
        let Held { fonts, scratch, emoji_family, entries, .. } = held;
        let entry = entries.get_mut(key)?;
        entry.fitted(fonts, scratch, emoji_family, (width, most), setting)?;
        let shaped = entry.shaped.as_ref()?;
        Some(rects(&shaped.layout, &entry.flow.snapped(range)))
    })
    .flatten()
    .unwrap_or_default()
}

impl Entry {
    /// The pieces at `width`, a code block at most `most` wide, in `setting`, made if they are not the last made.
    fn fitted(
        &mut self,
        fonts: &mut FontContext,
        scratch: &mut LayoutContext<()>,
        emoji_family: &str,
        (width, most): (f32, f32),
        setting: &Setting,
    ) -> Option<&Pieces> {
        let Entry { flow, looks, table_looks, pictures, hidden, shaped, .. } = self;
        let tables = match shaped.take() {
            Some(held) if held.setting == *setting => {
                if held.across == across(&held.tables, width) {
                    *shaped = Some(held);
                    None
                } else {
                    Some(held.tables)
                }
            }
            _ => {
                let mut kit = Kit { fonts, scratch, emoji_family, hidden };
                Some(lay_tables(&mut kit, flow, table_looks, pictures, setting))
            }
        };
        if let Some(tables) = tables {
            let across = across(&tables, width);
            *shaped = Some(shape(fonts, scratch, flow, setting, (tables, across)));
        }
        let shaped = shaped.as_mut()?;
        let bits = (width.to_bits(), most.to_bits());
        if shaped.broken.as_ref().is_none_or(|(at, _)| *at != bits) {
            break_lines(&mut shaped.layout, (width, most), &shaped.blocks, setting);
            let laid = Laid {
                layout: &shaped.layout,
                full: &shaped.text,
                blocks: &shaped.blocks,
                width,
                tables: &shaped.tables,
                most,
            };
            let marked = Marked { flow, looks, press_base: 0 };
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

/// How a line's own kind sets its letters, where it is not the words': a heading, subtext or an alert's title.
struct Face {
    size: f32,
    weight: f32,
    line_height: f32,
}

/// The face a line of this kind is set in over the words.
fn face_of(line: Option<Line>, words: &Typed) -> Option<Face> {
    let semi = f32::from(Weight::SemiBold.number());
    let (size, weight, line_height) = match line? {
        Line::Heading(level) => {
            let em = design::HEADING_EM.get(usize::from(level).saturating_sub(1)).copied().unwrap_or(1.0);
            (words.size * em, semi, design::HEADING_LINE)
        }
        Line::Subtext => (words.size * design::SUBTEXT_EM, words.weight, design::SUBTEXT_LINE),
        Line::AlertTitle => (words.size * design::ALERT_TITLE_EM, semi, design::SUBTEXT_LINE),
        Line::Item(_) => return None,
    };
    Some(Face { size, weight, line_height: size * line_height })
}

/// The size inline code is set at, in proportion to the words.
fn code_size(words: f32, code: Option<Code>) -> f32 {
    match code {
        Some(Code::Block(_)) => words * design::CODE_BLOCK_EM,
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
fn shape(
    fonts: &mut FontContext,
    scratch: &mut LayoutContext<()>,
    flow: &Flow,
    setting: &Setting,
    (tables, across): (Vec<TableLaid>, Vec<bool>),
) -> Shaped {
    let words = &setting.words;
    let side = words.size * if flow.jumbo() { design::JUMBO_EMOJI_EM } else { design::CUSTOM_EMOJI_EM };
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
    // The root's line is the least a line stands on (CSS's strut), so it is none: each stretch says its own, a code
    // block's shorter than the words', as each block is its own.
    builder.push_default(StyleProperty::LineHeight(LineHeight::Absolute(0.0)));
    builder.push(StyleProperty::LineHeight(LineHeight::Absolute(words.line_height)), 0..text.len());
    for span in flow.spans() {
        let range = span.bytes.clone();
        let face = face_of(span.look.line, words);
        let size = face.as_ref().map_or(words.size, |face| face.size);
        if let Some(face) = &face {
            builder.push(StyleProperty::FontSize(face.size), range.clone());
            builder.push(StyleProperty::FontWeight(FontWeight::new(face.weight)), range.clone());
            builder.push(StyleProperty::LineHeight(LineHeight::Absolute(face.line_height)), range.clone());
        }
        if let Some(code) = span.look.code {
            let code_size = code_size(size, Some(code));
            builder.push(families(&setting.code.family), range.clone());
            builder.push(StyleProperty::FontSize(code_size), range.clone());
            builder.push(StyleProperty::FontWeight(FontWeight::new(setting.code.weight)), range.clone());
            if let Code::Block(_) = code {
                // A block's long line wraps, a word longer than the line among it, and never scrolls.
                builder.push(
                    StyleProperty::LineHeight(LineHeight::Absolute(code_size * design::CODE_BLOCK_LINE)),
                    range.clone(),
                );
                builder.push(StyleProperty::OverflowWrap(OverflowWrap::Anywhere), range.clone());
            }
        } else if span.look.emoji {
            builder.push(emoji_families(&words.family), range.clone());
            if flow.jumbo() {
                builder.push(StyleProperty::FontSize(side), range.clone());
                builder.push(StyleProperty::LineHeight(LineHeight::Absolute(side)), range.clone());
            }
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
    for (id, ((table, laid), scrolled)) in flow.tables().iter().zip(&tables).zip(&across).enumerate() {
        let index = if flow.text().is_char_boundary(table.at) { table.at } else { 0 };
        builder.push_inline_box(InlineBox {
            id: TABLE_BOX + u64::try_from(id).unwrap_or_default(),
            kind: InlineBoxKind::InFlow,
            index,
            width: 0.0,
            height: laid.height + if *scrolled { design::SCROLL_RAIL } else { 0.0 },
            baseline: None,
            vertical_align: VerticalAlign::TOP,
        });
    }
    let layout = builder.build(&text);
    let blocks = blocks::paras(flow, setting);
    Shaped { setting: setting.clone(), text, blocks, layout, tables, across, broken: None }
}

/// Which of `tables` are wider than `width`, so scrolled across with a bar under them that takes its own room.
fn across(tables: &[TableLaid], width: f32) -> Vec<bool> {
    tables.iter().map(|table| width.is_finite() && table.width > width).collect()
}

/// Breaks `layout` into lines `width` wide: a quote's lines stand in by its indent, a code block's from both sides of
/// its box, which is at most `most` wide, with room above and below the block.
fn break_lines(layout: &mut Layout<()>, (width, most): (f32, f32), blocks: &[Para], setting: &Setting) {
    // parley asserts a line is no wider than its layout, which a width that is no number fails.
    let width = if width.is_finite() { width.max(0.0) } else { f32::MAX };
    let narrowed = if most.is_finite() { (width - most.max(0.0)).max(0.0) } else { 0.0 };
    let mut lines = layout.break_lines();
    lines.state_mut().set_layout_max_advance(width);
    let (mut paragraph, mut first) = (0, true);
    loop {
        let (left, right) = blocks.get(paragraph).map_or((0.0, 0.0), |para| {
            (para.left, para.right + if matches!(para.boxed(), Some(Boxed::Code(_))) { narrowed } else { 0.0 })
        });
        let left = left.clamp(0.0, width);
        let state = lines.state_mut();
        state.set_line_x(left);
        state.set_line_max_advance((width - left - right).max(0.0));
        if first {
            let y = state.line_y() + f64::from(blocks::room_before(blocks, paragraph, setting));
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
/// is in the words'); in code none, which has its own, but an `ansi` block's bold.
fn weight_of(span: &Span) -> Option<f32> {
    let weight = match (span.look.code, span.look.bold, span.ground) {
        (Some(Code::Block(_)), true, _) => Weight::Bold,
        (Some(_), _, _) | (None, false, Some(Ground::Link | Ground::Masked | Ground::Time) | None) => return None,
        (None, true, _) => Weight::Bold,
        (None, false, Some(_)) => Weight::SemiBold,
    };
    Some(f32::from(weight.number()))
}

/// A flow with each span's look when it is a role's in a colour of its own.
struct Marked<'a> {
    flow: &'a Flow,
    looks: &'a [Inked],
    /// How many presses come before this flow's own, in the body they are numbered in.
    press_base: usize,
}

/// The ink a span's letters are drawn in; `inked` is its role's colours or its highlighted code's ink, if it has them.
fn ink_of(span: &Span, inked: Inked) -> Ink {
    match (span.veil, span.ground, inked.mark, inked.code) {
        (None, None, _, Some(code)) => Ink::Picked(code),
        (None, Some(Ground::Time), _, _) => Ink::Primary,
        (None, Some(_), Some(look), _) => Ink::Picked(look.text),
        (None, Some(_), None, _) => Ink::Accent,
        (Some(_), _, _, _) | (None, None, _, None) => match (span.look.line, span.look.alert) {
            (Some(Line::AlertTitle), Some(alert)) => Ink::Alert(alert),
            (Some(Line::Subtext), _) => Ink::Secondary,
            (_, Some(_)) => Ink::Chat,
            _ => Ink::Primary,
        },
    }
}

/// What a span's ground is, if it has one; `inked` is its role's colours or its `ansi` ground, if it has them.
fn backing_of(span: &Span, inked: Inked) -> Option<Backing> {
    let look = inked.mark;
    match (span.veil, span.ground, span.look.code) {
        (Some(veil), _, _) if veil.hidden => Some(Backing::Hidden),
        (Some(_), _, _) => Some(Backing::Shown),
        (None, Some(Ground::Link | Ground::Masked), _) => None,
        (None, Some(Ground::Time), _) => Some(Backing::Time),
        (None, Some(_), _) => Some(look.map_or(Backing::Mark, Backing::Picked)),
        (None, None, Some(Code::Inline)) => Some(Backing::Code),
        (None, None, Some(Code::Block(_))) => inked.ground.map(Backing::Ansi),
        (None, None, None) => None,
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
    let Laid { layout, full, blocks, width, tables, most } = *laid;
    let Marked { flow, looks, press_base } = *marked;
    let words = &setting.words;
    let text = flow.text();
    // parley's height sums its lines' own heights, leaving out the room `break_lines` puts above a block.
    let lines_tall: f32 = layout.lines().map(|line| line.metrics().line_height).sum();
    let room = layout.lines().last().map_or(0.0, |last| last.metrics().block_max_coord) - lines_tall;
    let mut out = Pieces { height: layout.height() + room.max(0.0), ..Pieces::default() };
    // A box: what it holds, the top and bottom of the lines it holds so far, and where its ground goes among the
    // grounds, under those of its lines.
    let mut open: Option<(Boxed, f32, f32, usize)> = None;
    let boxed = |out: &mut Pieces, (kind, top, bottom, under): (Boxed, f32, f32, usize)| {
        let pad = blocks::pad(kind);
        let across = if width.is_finite() { width } else { layout.width() };
        let (backing, across) = match kind {
            Boxed::Code(_) => (Backing::CodeBlock, if most.is_finite() { across.min(most.max(0.0)) } else { across }),
            Boxed::Alert(alert) => (Backing::Alert(alert), design::ALERT_BAR),
        };
        let rect = Rect { x: 0.0, y: top - pad, width: across, height: bottom - top + 2.0 * pad };
        if backing == Backing::CodeBlock {
            out.codes.push(rect);
        }
        out.grounds.insert(under.min(out.grounds.len()), GroundAt { backing, rect });
    };
    let mut last_paragraph = None;
    let face = EmojiFace {
        family: emoji_family,
        size: if flow.jumbo() { words.size * design::JUMBO_EMOJI_EM } else { words.size },
    };
    let mark_from = text.len() + ' '.len_utf8();
    let mut firsts = vec![true; flow.spans().len()];
    let press_of: Vec<Option<usize>> = flow
        .spans()
        .iter()
        .scan(press_base, |count, span| {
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
        let para = blocks.get(paragraph);
        match (para.and_then(Para::boxed), open) {
            (Some(now), Some((held, first, _, under))) if now == held => {
                open = Some((held, first, top + height, under));
            }
            (Some(now), held) => {
                if let Some(held) = held {
                    boxed(&mut out, held);
                }
                open = Some((now, top, top + height, out.grounds.len()));
            }
            (None, Some(held)) => {
                boxed(&mut out, held);
                open = None;
            }
            (None, None) => {}
        }
        if last_paragraph != Some(paragraph) {
            last_paragraph = Some(paragraph);
            if let Some(marker) = para.and_then(|para| para.marker.as_ref()) {
                push_marker(&mut out, marker, (top, height, metrics.baseline), setting);
            }
        }
        let mut quoted = false;
        for (index, span) in flow.spans().iter().enumerate() {
            let inked = looks.get(index).copied().unwrap_or_default();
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
            if let (Some(Line::AlertTitle), Some(alert)) = (span.look.line, span.look.alert) {
                push_title(&mut out, alert, rect, metrics.baseline, setting);
                continue;
            }
            if span.look.quote && !quoted {
                quoted = true;
                out.grounds.push(GroundAt {
                    backing: Backing::Quote,
                    rect: Rect { x: 0.0, width: setting.quote_indent, ..rect },
                });
            }
            if let Some(backing) = backing_of(span, inked) {
                out.grounds.push(GroundAt { backing, rect });
            }
            if let Some(stamp) = span.stamp.as_ref().filter(|_| span.veil.is_none_or(|veil| !veil.hidden)) {
                out.times.push(TimeAt { tip: stamp.tip.clone(), rect });
            }
            if !span.veil.is_some_and(|veil| veil.hidden) {
                let letters = text.get(from..to).unwrap_or_default();
                let ink = ink_of(span, inked);
                out.runs.push(run_of(letters, span, ink, rect, metrics.baseline, setting, &face));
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
                let address = match (span.ground, press) {
                    (Some(Ground::Masked), Press::Link(address)) => Some(address.clone()),
                    _ => None,
                };
                out.presses.push(PressAt { at, rect, label, address });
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
                    align_end: false,
                });
                out.edited = Some(Rect { x: left, y: top, width: right - left, height });
            }
        }
        for item in line.items() {
            if let PositionedLayoutItem::InlineBox(placed) = item {
                if let Some(table) =
                    usize::try_from(placed.id.wrapping_sub(TABLE_BOX)).ok().and_then(|index| tables.get(index))
                {
                    let shown = if width.is_finite() { width.min(table.width) } else { table.width };
                    out.tables.push(TableAt {
                        rect: Rect { x: placed.x, y: placed.y, width: shown, height: placed.height },
                        content: table.width,
                        tall: table.height,
                        pieces: table.pieces.clone(),
                    });
                    continue;
                }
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
    if let Some(held) = open {
        boxed(&mut out, held);
        out.height += blocks::pad(held.0);
        if matches!(held.0, Boxed::Alert(_)) {
            out.height += design::ALERT_GAP;
        }
    }
    out
}

/// What laying out a table's cells borrows: the fonts and what a flow's pieces are drawn with.
struct Kit<'a> {
    fonts: &'a mut FontContext,
    scratch: &'a mut LayoutContext<()>,
    emoji_family: &'a str,
    hidden: &'a str,
}

/// One cell of a table, laid out on one line.
struct Measured {
    pieces: Pieces,
    width: f32,
    height: f32,
}

/// The tables of `flow`, each laid out to its natural size; `looks` is each cell's spans' inks, by table, row, cell, and
/// `pictures` the slot of each custom emoji of the flow and then of its cells.
fn lay_tables(
    kit: &mut Kit<'_>,
    flow: &Flow,
    looks: &[Vec<Vec<Vec<Inked>>>],
    pictures: &[Option<i32>],
    setting: &Setting,
) -> Vec<TableLaid> {
    let mut bases = Bases {
        presses: flow.spans().iter().filter(|span| span.press.is_some()).count(),
        pictures: flow.emojis().len(),
    };
    flow.tables()
        .iter()
        .enumerate()
        .map(|(at, table)| {
            lay_table(kit, table, (looks.get(at).map_or(&[][..], Vec::as_slice), pictures), setting, &mut bases)
        })
        .collect()
}

/// How many presses and custom emoji pictures come before the next table cell's, in the order a body's are numbered.
struct Bases {
    presses: usize,
    pictures: usize,
}

/// `table` as wide as its widest cells (at least the least a column is) and as tall as its rows: the edge round it, a
/// ground behind each row, a rule under each but the last, and each cell's words where its column's alignment puts them.
/// `bases` is how many presses and pictures come before its first cell's, and is left past its last's.
fn lay_table(
    kit: &mut Kit<'_>,
    table: &Tabled,
    (looks, pictures): (&[Vec<Vec<Inked>>], &[Option<i32>]),
    setting: &Setting,
    bases: &mut Bases,
) -> TableLaid {
    let words = &setting.words;
    let size = words.size * design::TABLE_EM;
    let typed =
        |weight: f32| Typed { size, line_height: size * design::TABLE_LINE, weight, family: words.family.clone() };
    let body = Setting { words: typed(words.weight), edited: String::new(), ..setting.clone() };
    let head = Setting { words: typed(f32::from(Weight::SemiBold.number())), ..body.clone() };
    let (pad_x, pad_y, edge) = (design::TABLE_CELL_X, design::TABLE_CELL_Y, design::TABLE_EDGE);
    let mut grid: Vec<Vec<Measured>> = Vec::new();
    for (row_at, row) in table.rows.iter().enumerate() {
        let set = if row_at == 0 { &head } else { &body };
        let mut cells = Vec::new();
        for (cell_at, flow) in row.iter().enumerate() {
            let inks = looks.get(row_at).and_then(|row| row.get(cell_at)).map_or(&[][..], Vec::as_slice);
            let mut shaped = shape(kit.fonts, kit.scratch, flow, set, (Vec::new(), Vec::new()));
            break_lines(&mut shaped.layout, (f32::INFINITY, f32::INFINITY), &shaped.blocks, set);
            let laid = Laid {
                layout: &shaped.layout,
                full: &shaped.text,
                blocks: &shaped.blocks,
                width: f32::INFINITY,
                tables: &[],
                most: f32::INFINITY,
            };
            let marked = Marked { flow, looks: inks, press_base: bases.presses };
            let held = pictures.get(bases.pictures..).unwrap_or_default();
            let pieces = pieces_of(&laid, &marked, held, kit.hidden, set, kit.emoji_family);
            bases.presses += flow.spans().iter().filter(|span| span.press.is_some()).count();
            bases.pictures += flow.emojis().len();
            cells.push(Measured {
                width: shaped.layout.width(),
                height: pieces.height.max(set.words.line_height),
                pieces,
            });
        }
        grid.push(cells);
    }
    let columns: Vec<f32> = (0..table.aligns.len())
        .map(|at| {
            let widest = grid.iter().filter_map(|row| row.get(at)).map(|cell| cell.width).fold(0.0, f32::max);
            (widest + 2.0 * pad_x).max(design::TABLE_MIN_CELL)
        })
        .collect();
    let inner: f32 = columns.iter().sum();
    let mut merged = Pieces::default();
    let mut y = edge;
    let rows = grid.len();
    for (row_at, row) in grid.into_iter().enumerate() {
        let last = row_at + 1 == rows;
        let tall = row.iter().map(|cell| cell.height).fold(0.0, f32::max) + 2.0 * pad_y;
        let backing = match row_at {
            0 => Backing::TableHeader,
            at if at % 2 == 1 => Backing::TableOdd,
            _ => Backing::TableEven,
        };
        let rule = if last { 0.0 } else { edge };
        merged.grounds.push(GroundAt { backing, rect: Rect { x: edge, y, width: inner, height: tall + rule } });
        if !last {
            merged.grounds.push(GroundAt {
                backing: Backing::TableRule,
                rect: Rect { x: edge, y: y + tall, width: inner, height: edge },
            });
        }
        let mut x = edge;
        for (at, cell) in row.into_iter().enumerate() {
            let column = columns.get(at).copied().unwrap_or_default();
            let room = column - 2.0 * pad_x;
            let along = match table.aligns.get(at) {
                Some(Align::Centre) => (room - cell.width) / 2.0,
                Some(Align::Right) => room - cell.width,
                Some(Align::None | Align::Left) | None => 0.0,
            };
            let down = (tall - 2.0 * pad_y - cell.height) / 2.0;
            merged.append(cell.pieces.shifted(x + pad_x + along.max(0.0), y + pad_y + down.max(0.0)));
            x += column;
        }
        y += tall + rule;
    }
    TableLaid { width: inner + 2.0 * edge, height: y + edge, pieces: merged }
}

impl Pieces {
    /// Every piece moved right by `dx` and down by `dy`.
    fn shifted(mut self, dx: f32, dy: f32) -> Pieces {
        let moved = |rect: &mut Rect| {
            rect.x += dx;
            rect.y += dy;
        };
        for run in &mut self.runs {
            run.x += dx;
            run.baseline += dy;
        }
        self.grounds.iter_mut().for_each(|ground| moved(&mut ground.rect));
        self.pictures.iter_mut().for_each(|picture| moved(&mut picture.rect));
        self.icons.iter_mut().for_each(|icon| moved(&mut icon.rect));
        self.presses.iter_mut().for_each(|press| moved(&mut press.rect));
        self.strokes.iter_mut().for_each(|stroke| moved(&mut stroke.rect));
        self.times.iter_mut().for_each(|time| moved(&mut time.rect));
        self
    }

    /// `other`'s pieces added after these.
    fn append(&mut self, other: Pieces) {
        self.runs.extend(other.runs);
        self.grounds.extend(other.grounds);
        self.pictures.extend(other.pictures);
        self.icons.extend(other.icons);
        self.presses.extend(other.presses);
        self.strokes.extend(other.strokes);
        self.times.extend(other.times);
    }
}

/// A list item's mark in the box left of its words: a shape centred on its first line, or its number set against the
/// box's right, short of the words by the number's gap.
fn push_marker(out: &mut Pieces, marker: &blocks::Marker, line: (f32, f32, f32), setting: &Setting) {
    let (top, height, baseline) = line;
    let words = &setting.words;
    let bullet = design::LIST_BULLET;
    let shape = Rect {
        x: marker.left + (marker.width - bullet) / 2.0,
        y: top + (height - bullet) / 2.0,
        width: bullet,
        height: bullet,
    };
    match &marker.mark {
        Mark::Disc => out.grounds.push(GroundAt { backing: Backing::Disc, rect: shape }),
        Mark::Circle => out.grounds.push(GroundAt { backing: Backing::Circle, rect: shape }),
        Mark::Square => out.grounds.push(GroundAt { backing: Backing::Square, rect: shape }),
        Mark::Number(number) => out.runs.push(RunAt {
            text: number.clone(),
            x: marker.left,
            baseline,
            width: (marker.width - design::LIST_NUMBER_GAP).max(0.0),
            size: words.size,
            weight: words.weight,
            family: words.family.clone(),
            italic: false,
            ink: Ink::Primary,
            align_end: true,
        }),
    }
}

/// An alert's title: its icon, and its kind said in its colour, in place of the `[!NOTE]` written.
fn push_title(out: &mut Pieces, alert: Alert, line: Rect, baseline: f32, setting: &Setting) {
    let words = &setting.words;
    let size = words.size * design::ALERT_TITLE_EM;
    out.icons.push(IconAt {
        alert,
        rect: Rect { x: line.x, y: line.y + (line.height - size) / 2.0, width: size, height: size },
    });
    let said = ALERTS.iter().position(|kind| *kind == alert).and_then(|at| setting.alert_titles.get(at));
    out.runs.push(RunAt {
        text: said.cloned().unwrap_or_default(),
        x: line.x + size + design::ALERT_TITLE_GAP,
        baseline,
        width: size * 12.0,
        size,
        weight: f32::from(Weight::SemiBold.number()),
        family: words.family.clone(),
        italic: false,
        ink: Ink::Alert(alert),
        align_end: false,
    });
}

/// How a flow sets its emoji: the emoji font's family, empty where the system has none, and their size.
struct EmojiFace<'a> {
    family: &'a str,
    size: f32,
}

/// One stretch of one line as a run.
fn run_of(
    letters: &str,
    span: &Span,
    ink: Ink,
    rect: Rect,
    baseline: f32,
    setting: &Setting,
    face: &EmojiFace<'_>,
) -> RunAt {
    let Look { italic, code, emoji, .. } = span.look;
    let words = &setting.words;
    let line = face_of(span.look.line, words);
    let (base, base_weight) = line.map_or((words.size, words.weight), |line| (line.size, line.weight));
    let (family, size, weight) = match code {
        Some(code) => {
            (setting.code.family.clone(), code_size(base, Some(code)), weight_of(span).unwrap_or(setting.code.weight))
        }
        None if emoji && !face.family.is_empty() => (face.family.to_owned(), face.size, words.weight),
        None => {
            let size = if emoji { face.size } else { base };
            (words.family.clone(), size, weight_of(span).unwrap_or(base_weight))
        }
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
        align_end: false,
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
    let underline = span.look.underline || matches!(span.ground, Some(Ground::Link | Ground::Masked));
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
    /// The kind of alert whose colour an ink is, for the others the first.
    fn alert(self) -> BodyAlert {
        match self {
            Ink::Alert(alert) => alert_drawn(alert),
            _ => BodyAlert::Note,
        }
    }

    /// The ink as Slint draws it, and the colour of a picked one (transparent for the others, which read a token).
    fn drawn(self) -> (BodyInk, slint::Color) {
        match self {
            Ink::Primary => (BodyInk::Primary, slint::Color::default()),
            Ink::Secondary => (BodyInk::Secondary, slint::Color::default()),
            Ink::Accent => (BodyInk::Accent, slint::Color::default()),
            Ink::Picked(colour) => (BodyInk::Picked, theme::rgb(colour)),
            Ink::Chat => (BodyInk::Chat, slint::Color::default()),
            Ink::Alert(_) => (BodyInk::Alert, slint::Color::default()),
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
            Backing::Ansi(ground) => (BodyGroundKind::Ansi, theme::rgb(ground), slint::Color::default()),
            Backing::Time => token(BodyGroundKind::Time),
            Backing::Alert(_) => token(BodyGroundKind::AlertBar),
            Backing::Disc => token(BodyGroundKind::Disc),
            Backing::Circle => token(BodyGroundKind::Circle),
            Backing::Square => token(BodyGroundKind::Square),
            Backing::TableHeader => token(BodyGroundKind::TableHeader),
            Backing::TableOdd => token(BodyGroundKind::TableOdd),
            Backing::TableEven => token(BodyGroundKind::TableEven),
            Backing::TableRule => token(BodyGroundKind::TableRule),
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

fn runs_model(runs: Vec<RunAt>) -> ModelRc<BodyRun> {
    model(
        runs.into_iter()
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
                    alert: run.ink.alert(),
                    align_end: run.align_end,
                    picked,
                }
            })
            .collect(),
    )
}

fn grounds_model(grounds: Vec<GroundAt>) -> ModelRc<BodyGround> {
    model(
        grounds
            .into_iter()
            .map(|ground| {
                let (kind, picked, edge) = ground.backing.drawn();
                let alert = match ground.backing {
                    Backing::Alert(alert) => alert_drawn(alert),
                    _ => BodyAlert::Note,
                };
                BodyGround { kind, picked, edge, alert, rect: ground.rect.into() }
            })
            .collect(),
    )
}

fn strokes_model(strokes: Vec<StrokeAt>) -> ModelRc<BodyStroke> {
    model(
        strokes
            .into_iter()
            .map(|stroke| {
                let (ink, picked) = stroke.ink.drawn();
                BodyStroke { rect: stroke.rect.into(), ink, alert: stroke.ink.alert(), picked }
            })
            .collect(),
    )
}

fn presses_model(presses: Vec<PressAt>) -> ModelRc<BodyPress> {
    model(
        presses
            .into_iter()
            .map(|press| BodyPress {
                at: i32::try_from(press.at).unwrap_or_default(),
                rect: press.rect.into(),
                first: !press.label.is_empty(),
                label: SharedString::from(press.label),
                address: SharedString::from(press.address.unwrap_or_default()),
            })
            .collect(),
    )
}

fn pictures_model(pictures: Vec<PictureAt>) -> ModelRc<BodyPicture> {
    model(
        pictures.into_iter().map(|picture| BodyPicture { picture: picture.slot, rect: picture.rect.into() }).collect(),
    )
}

fn times_model(times: Vec<TimeAt>) -> ModelRc<BodyTime> {
    model(
        times.into_iter().map(|time| BodyTime { tip: SharedString::from(time.tip), rect: time.rect.into() }).collect(),
    )
}

impl From<TableAt> for BodyTable {
    fn from(table: TableAt) -> BodyTable {
        let Pieces { runs, grounds, pictures, strokes, presses, times, .. } = table.pieces;
        BodyTable {
            rect: table.rect.into(),
            content_width: table.content,
            content_height: table.tall,
            edge: design::TABLE_EDGE,
            radius: design::TABLE_RADIUS,
            runs: runs_model(runs),
            grounds: grounds_model(grounds),
            pictures: pictures_model(pictures),
            strokes: strokes_model(strokes),
            presses: presses_model(presses),
            times: times_model(times),
        }
    }
}

impl From<Pieces> for BodyLaid {
    fn from(pieces: Pieces) -> BodyLaid {
        BodyLaid {
            height: pieces.height,
            runs: runs_model(pieces.runs),
            grounds: grounds_model(pieces.grounds),
            icons: model(
                pieces
                    .icons
                    .into_iter()
                    .map(|icon| BodyIcon { alert: alert_drawn(icon.alert), rect: icon.rect.into() })
                    .collect(),
            ),
            pictures: pictures_model(pieces.pictures),
            strokes: strokes_model(pieces.strokes),
            presses: presses_model(pieces.presses),
            times: times_model(pieces.times),
            tables: model(pieces.tables.into_iter().map(BodyTable::from).collect()),
            codes: model(pieces.codes.into_iter().map(BodyRect::from).collect()),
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
            block_gap: 2.0,
            alert_titles: Vec::new(),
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
                time: &|_| None,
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
    fn a_body_is_as_tall_as_its_last_line_stands_with_the_room_above_its_blocks() {
        start();
        let text = "> [!NOTE]\n> The room is on the second floor.\n\n> [!CAUTION]\n> The lift is out until Friday.";
        hold(KEY, flow_of(&Body::plain(text)), Vec::new(), "a spoiler", &palette());
        let pieces = laid(KEY, 600.0, f32::INFINITY, &setting("")).unwrap();
        let foot = pieces.line_feet.last().copied().unwrap();
        assert!(pieces.height >= foot, "the body ends at {} above its last line's foot at {foot}", pieces.height);
    }

    #[test]
    fn a_selections_rectangles_are_parleys_and_the_words_after_an_emoji_box_start_after_it() {
        start();
        let flow = with_emoji_and_mention();
        assert_eq!(flow.text(), "ok  @Ada");
        hold(KEY, flow.clone(), vec![Some(7)], "a spoiler", &palette());
        let setting = setting("");
        let pieces = laid(KEY, 400.0, f32::INFINITY, &setting).unwrap();
        let picture = pieces.pictures.first().unwrap();
        let mention = pieces.runs.iter().find(|run| run.ink == Ink::Accent).unwrap();
        assert!(picture.rect.x + picture.rect.width <= mention.x + 0.01, "{picture:?} against {mention:?}");
        let rects = selection(KEY, 400.0, f32::INFINITY, &setting, 0..flow.text().len());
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
            let pieces = laid(KEY, width, f32::INFINITY, &setting).unwrap();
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
    fn a_time_token_stands_on_a_faint_ground_in_the_words_ink_and_weight_with_its_tooltip_over_it() {
        start();
        let said = |time: chat::Time| {
            Some(chat::TimeSaid { text: format!("at {}", time.seconds), tip: format!("full {}\nago", time.seconds) })
        };
        let around = Around {
            opens: &|_| false,
            colour: &|_| None,
            revealed: &|_| false,
            pictured: &|_| true,
            hidden: "",
            time: &said,
        };
        hold(KEY, Flow::new(&Body::plain("meet <t:9:f> now"), &around), Vec::new(), "", &palette());
        let pieces = laid(KEY, 400.0, f32::INFINITY, &setting("")).unwrap();
        let grounds: Vec<Backing> = pieces.grounds.iter().map(|ground| ground.backing).collect();
        assert_eq!(grounds, vec![Backing::Time]);
        let run = pieces.runs.iter().find(|run| run.text == "at 9").unwrap();
        assert_eq!(run.ink, Ink::Primary, "not an accent: it is the message's own words");
        assert_eq!(run.weight, setting("").words.weight);
        let ground = pieces.grounds.first().unwrap();
        assert!((ground.rect.x - run.x).abs() < 0.01 && ground.rect.width > 0.0, "{ground:?} against {run:?}");
        let times: Vec<_> = pieces.times.iter().map(|time| (time.tip.as_str(), time.rect)).collect();
        assert_eq!(times, vec![("full 9\nago", ground.rect)], "the tooltip stands over the ground's own box");
    }

    #[test]
    fn a_masked_link_is_its_shown_text_underlined_in_the_accent_with_its_address_as_its_tooltip() {
        start();
        let (text, url) = ("see [the docs](https://example.invalid/a?b=1) now", "https://example.invalid/a?b=1");
        let at = text.find(url).unwrap();
        let body = Body::new(text, vec![Mark { range: at..at + url.len(), kind: MarkKind::Link }]).unwrap();
        let around = Around {
            opens: &|_| false,
            colour: &|_| None,
            revealed: &|_| false,
            pictured: &|_| true,
            hidden: "",
            time: &|_| None,
        };
        hold(KEY, Flow::new(&body, &around), Vec::new(), "", &palette());
        let pieces = laid(KEY, 400.0, f32::INFINITY, &setting("")).unwrap();
        let run = pieces.runs.iter().find(|run| run.text == "the docs").unwrap();
        assert_eq!(run.ink, Ink::Accent);
        assert!(pieces.runs.iter().all(|run| !run.text.contains("example")), "the rest of the form is left out");
        assert_eq!(pieces.strokes.len(), 1, "underlined as a link is");
        let addresses: Vec<_> = pieces.presses.iter().map(|press| press.address.as_deref()).collect();
        assert_eq!(addresses, vec![Some(url)], "the tooltip reads the whole address");
        assert!(pieces.times.is_empty());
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
        let around = Around {
            opens: &|_| false,
            colour: &colour,
            revealed: &|_| false,
            pictured: &|_| true,
            hidden: "",
            time: &|_| None,
        };
        let flow = Flow::new(&body, &around);
        let palette = palette();
        hold(KEY, flow, Vec::new(), "", &palette);
        let pieces = laid(KEY, 400.0, f32::INFINITY, &setting("")).unwrap();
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
        let pieces = laid(KEY, 400.0, f32::INFINITY, &setting("")).unwrap();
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
        let wide = laid(KEY, 400.0, f32::INFINITY, &setting).unwrap();
        let narrow = laid(KEY, 60.0, f32::INFINITY, &setting).unwrap();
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
        let pieces = laid(KEY, 90.0, f32::INFINITY, &setting).unwrap();
        let (first, rest) = pieces.runs.split_first().unwrap();
        assert!(first.x.abs() < 0.01, "the plain line stands at the edge: {first:?}");
        assert!(rest.len() > 1, "the quote wraps: {rest:?}");
        for run in rest {
            assert!((run.x - setting.quote_indent).abs() < 0.01, "{run:?}");
            // A line's closing space may hang past the edge, as it is drawn as nothing; its letters may not.
            let letters = run.text.trim_end();
            hold("content/letters", flow_of(&Body::plain(letters)), Vec::new(), "", &palette());
            let alone = laid("content/letters", f32::INFINITY, f32::INFINITY, &setting).unwrap();
            let advance = alone.runs[0].width - setting.words.line_height;
            assert!(run.x + advance <= 90.0 + 0.01, "{run:?}: its letters keep inside the width");
        }
        let bars: Vec<_> = pieces.grounds.iter().filter(|ground| ground.backing == Backing::Quote).collect();
        assert_eq!(bars.len(), rest.len(), "one bar a quoted line");
        assert!(bars.iter().all(|bar| bar.rect.x == 0.0 && bar.rect.width == setting.quote_indent));
    }

    #[test]
    fn a_message_of_emoji_alone_is_drawn_three_times_as_large_and_its_line_grows_with_it() {
        start();
        let setting = setting("");
        hold(KEY, flow_of(&Body::plain("hi 🙂")), Vec::new(), "", &palette());
        let small = laid(KEY, 400.0, f32::INFINITY, &setting).unwrap();
        hold(KEY, flow_of(&Body::plain("🙂 🙂")), Vec::new(), "", &palette());
        let large = laid(KEY, 400.0, f32::INFINITY, &setting).unwrap();
        let emoji = large.runs.iter().find(|run| run.text.contains('🙂')).unwrap();
        assert!((emoji.size - setting.words.size * design::JUMBO_EMOJI_EM).abs() < 0.01, "{emoji:?}");
        let alone = small.runs.iter().find(|run| run.text.contains('🙂')).unwrap();
        assert!((alone.size - setting.words.size).abs() < 0.01, "with words, as large as they are: {alone:?}");
        assert!(large.height >= setting.words.size * design::JUMBO_EMOJI_EM - 0.01, "{} high", large.height);
        assert!(large.height > small.height * 2.0);
    }

    #[test]
    fn a_code_block_is_one_box_its_lines_stand_in_from_and_the_words_round_it_keep_clear() {
        start();
        let body = Body::plain("before\n```\nlet one = 1;\nlet two = 2;\n```\nafter");
        hold(KEY, flow_of(&body), Vec::new(), "", &palette());
        let setting = setting("");
        let pieces = laid(KEY, 400.0, f32::INFINITY, &setting).unwrap();
        let boxes: Vec<_> = pieces.grounds.iter().filter(|ground| ground.backing == Backing::CodeBlock).collect();
        let [code_box] = boxes[..] else { panic!("one box for the block: {boxes:?}") };
        assert!(pieces.grounds.iter().all(|ground| ground.backing != Backing::Code), "no ground a line");
        assert!((code_box.rect.width - 400.0).abs() < 0.01, "the box runs the body's width: {code_box:?}");
        let code: Vec<_> = pieces.runs.iter().filter(|run| run.family == setting.code.family).collect();
        assert_eq!(code.len(), 2, "{code:?}");
        let (top, bottom) = (code_box.rect.y, code_box.rect.y + code_box.rect.height);
        for run in &code {
            assert!((run.x - design::CODE_BLOCK_INSET).abs() < 0.01, "{run:?} stands in from the box's side");
            assert!(run.baseline - run.size > top + design::CODE_BLOCK_PAD - 0.01, "{run:?} under the box's top");
            assert!(run.baseline < bottom - design::CODE_BLOCK_PAD, "{run:?} above the box's bottom");
        }
        let words = |said: &str| pieces.runs.iter().find(|run| run.text == said).unwrap();
        assert!(words("before").baseline < top - setting.block_gap, "the words before end above the box");
        assert!(words("after").baseline - setting.words.size > bottom, "the words after start below the box");
    }

    #[test]
    fn two_fenced_blocks_back_to_back_are_two_boxes_a_gap_apart() {
        start();
        let body = Body::plain("```\nlet one = 1;\n```\n```rs\nlet two = 2;\n```");
        hold(KEY, flow_of(&body), Vec::new(), "", &palette());
        let pieces = laid(KEY, 400.0, f32::INFINITY, &setting("")).unwrap();
        let boxes: Vec<_> = pieces.grounds.iter().filter(|ground| ground.backing == Backing::CodeBlock).collect();
        let [first, second] = boxes[..] else { panic!("a box for each block: {boxes:?}") };
        let gap = second.rect.y - (first.rect.y + first.rect.height);
        assert!((gap - design::CODE_BLOCK_BELOW).abs() < 0.01, "{gap} between {first:?} and {second:?}");
    }

    #[test]
    fn a_code_blocks_long_line_wraps_inside_its_box_at_most_as_wide_as_it_may_be_in_12_on_16() {
        start();
        let text = format!("```\n{} {}\n```", "x".repeat(300), "word ".repeat(40));
        hold(KEY, flow_of(&Body::plain(text)), Vec::new(), "", &palette());
        let pieces = laid(KEY, 800.0, 320.0, &setting("")).unwrap();
        let boxes: Vec<_> = pieces.grounds.iter().filter(|ground| ground.backing == Backing::CodeBlock).collect();
        let [code_box] = boxes[..] else { panic!("one box for the block: {boxes:?}") };
        assert!((code_box.rect.width - 320.0).abs() < 0.01, "the box is as wide as it may be: {code_box:?}");
        assert_eq!(pieces.codes, vec![code_box.rect], "its copy button stands in its box");
        let mut baselines: Vec<f32> = pieces.runs.iter().map(|run| run.baseline).collect();
        baselines.dedup();
        assert!(baselines.len() > 4, "the long word and the words after it wrap: {baselines:?}");
        for run in &pieces.runs {
            assert!((run.size - 12.0).abs() < 0.01, "{run:?} is 12");
            let right = run.x + run.width - setting("").words.line_height;
            // A space that ends a line hangs past it, as `pre-wrap`'s does.
            let hung = if run.text.ends_with(' ') { run.size } else { 0.0 };
            assert!(right - hung <= 320.0 - design::CODE_BLOCK_INSET + 0.5, "{run:?} ends at {right}");
        }
        for pair in baselines.windows(2) {
            assert!((pair[1] - pair[0] - 16.0).abs() < 0.01, "lines 16 apart: {baselines:?}");
        }
        let wide = laid(KEY, 800.0, f32::INFINITY, &setting("")).unwrap();
        let wide_box = wide.grounds.iter().find(|ground| ground.backing == Backing::CodeBlock).unwrap();
        assert!((wide_box.rect.width - 800.0).abs() < 0.01, "no window limit, the body's width: {wide_box:?}");
    }

    #[test]
    fn an_ansi_blocks_colours_are_the_schemes_its_ground_under_them_and_bold_is_bold() {
        start();
        let text = "```ansi\nplain \u{1b}[1;31mred\u{1b}[0m \u{1b}[44mon blue\u{1b}[0m\n```";
        let palette = palette();
        hold(KEY, flow_of(&Body::plain(text)), Vec::new(), "", &palette);
        let pieces = laid(KEY, 600.0, f32::INFINITY, &setting("")).unwrap();
        let shown: String = pieces.runs.iter().map(|run| run.text.as_str()).collect();
        assert_eq!(shown, "plain red on blue", "no sequence is shown");
        let red = pieces.runs.iter().find(|run| run.text == "red").unwrap();
        assert_eq!(red.ink, Ink::Picked(palette.ansi_ink(design::AnsiColour::Red)));
        assert!((red.weight - f32::from(Weight::Bold.number())).abs() < 0.01, "{red:?}");
        let plain = pieces.runs.iter().find(|run| run.text == "plain ").unwrap();
        assert_eq!(plain.ink, Ink::Primary);
        let blue = Backing::Ansi(palette.ansi_ground(design::AnsiColour::Blue));
        let at = |backing: Backing| pieces.grounds.iter().position(|ground| ground.backing == backing);
        assert!(at(Backing::CodeBlock) < at(blue), "the box is drawn first: {:?}", pieces.grounds);
        assert_eq!(pieces.grounds.len(), 2, "{:?}", pieces.grounds);
    }

    #[test]
    fn the_edited_mark_follows_the_words_smaller_with_a_box_to_rest_a_tooltip_on() {
        start();
        hold(KEY, flow_of(&Body::plain("hello")), Vec::new(), "", &palette());
        let pieces = laid(KEY, 400.0, f32::INFINITY, &setting("(edited)")).unwrap();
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
        let pieces = laid(KEY, 400.0, f32::INFINITY, &setting("")).unwrap();
        assert_eq!(pieces.edited, None);
        assert!(pieces.runs.iter().all(|run| run.ink != Ink::Secondary), "{:?}", pieces.runs);
    }

    const TABLE: &str =
        "| Book | Host | Date |\n| :-- | :-: | --: |\n| The Long Night | grace | 9 Jan |\n| Owls | Bo | 23 Jan |";

    #[test]
    fn a_table_stands_on_a_line_of_its_own_as_wide_and_as_tall_as_its_cells() {
        start();
        hold(KEY, flow_of(&Body::plain(format!("before\n{TABLE}\nafter"))), Vec::new(), "", &palette());
        let setting = setting("");
        let pieces = laid(KEY, 600.0, f32::INFINITY, &setting).unwrap();
        let table = pieces.tables.first().expect("a table");
        let cell = setting.words.size * design::TABLE_EM * design::TABLE_LINE + 2.0 * design::TABLE_CELL_Y;
        let rows = 3.0 * cell + 2.0 * design::TABLE_EDGE;
        let tall = rows + 2.0 * design::TABLE_EDGE;
        assert!((table.rect.height - tall).abs() < 0.01, "{} against {tall}", table.rect.height);
        assert!(table.content > 3.0 * design::TABLE_MIN_CELL, "{}", table.content);
        assert!((table.rect.width - table.content).abs() < 0.01, "all of it fits in 600");
        let before = pieces.runs.iter().find(|run| run.text == "before").unwrap();
        let after = pieces.runs.iter().find(|run| run.text == "after").unwrap();
        assert!(table.rect.y > before.baseline, "{table:?} under {before:?}");
        assert!(
            (after.baseline - table.rect.y - table.rect.height) > design::TABLE_BELOW,
            "{} below the table's foot, {} of it room",
            after.baseline - table.rect.y - table.rect.height,
            design::TABLE_BELOW
        );
        let words: Vec<&str> = table.pieces.runs.iter().map(|run| run.text.as_str()).collect();
        assert_eq!(words, ["Book", "Host", "Date", "The Long Night", "grace", "9 Jan", "Owls", "Bo", "23 Jan"]);
    }

    #[test]
    fn a_table_is_scrolled_across_where_the_message_is_narrower_with_its_bar_under_it_and_every_column_is_at_least_80()
    {
        start();
        hold(KEY, flow_of(&Body::plain("a|b\n-|-\n1|2")), Vec::new(), "", &palette());
        let setting = setting("");
        let table = laid(KEY, 600.0, f32::INFINITY, &setting).unwrap().tables.remove(0);
        assert!((table.content - (2.0 * design::TABLE_MIN_CELL + 2.0 * design::TABLE_EDGE)).abs() < 0.01);
        assert!((table.rect.height - table.tall).abs() < 0.01, "no bar under a table that fits: {table:?}");
        hold(KEY, flow_of(&Body::plain(TABLE)), Vec::new(), "", &palette());
        let wide = laid(KEY, 600.0, f32::INFINITY, &setting).unwrap();
        let narrow = laid(KEY, 200.0, f32::INFINITY, &setting).unwrap();
        let (whole, narrow) = (wide.tables.first().expect("a table"), narrow.tables.first().expect("a table").clone());
        assert!((narrow.rect.width - 200.0).abs() < 0.01, "shown {} wide", narrow.rect.width);
        assert!(narrow.content > 200.0, "whole {} wide", narrow.content);
        assert!((narrow.tall - whole.tall).abs() < 0.01, "{narrow:?}");
        assert!(
            (narrow.rect.height - narrow.tall - design::SCROLL_RAIL).abs() < 0.01,
            "its scroll bar takes a rail of room under it: {} against {}",
            narrow.rect.height,
            narrow.tall
        );
        let again = laid(KEY, 600.0, f32::INFINITY, &setting).unwrap();
        assert!((again.height - wide.height).abs() < 0.01, "the rail goes once it fits again: {}", again.height);
    }

    #[test]
    fn a_cells_custom_emoji_is_its_picture_in_the_cell_and_its_time_has_its_tip_there() {
        start();
        let said = |time: chat::Time| {
            Some(chat::TimeSaid { text: format!("at {}", time.seconds), tip: format!("full {}", time.seconds) })
        };
        let around = Around {
            opens: &|_| false,
            colour: &|_| None,
            revealed: &|_| false,
            pictured: &|_| true,
            hidden: "",
            time: &said,
        };
        let text = "own :owl:\n\na|b\n-|-\n:owl:|<t:9:f>\nx|:owl: y";
        let mark = |at: usize| Mark { range: at..at + 5, kind: MarkKind::CustomEmoji(EmojiId::parse("e1").unwrap()) };
        let marks = text.match_indices(":owl:").map(|(at, _)| mark(at)).collect();
        let body = Body::new(text, marks).unwrap();
        let held = Flow::new(&body, &around);
        let slots = held.pictured().enumerate().map(|(at, _)| Some(7 + i32::try_from(at).unwrap())).collect();
        hold(KEY, held, slots, "", &palette());
        let setting = setting("");
        let pieces = laid(KEY, 800.0, f32::INFINITY, &setting).unwrap();
        let table = pieces.tables.first().expect("a table");
        let in_cells: Vec<i32> = table.pieces.pictures.iter().map(|picture| picture.slot).collect();
        assert_eq!(in_cells, vec![8, 9], "each cell's own picture, after the body's own");
        assert_eq!(pieces.pictures.iter().map(|picture| picture.slot).collect::<Vec<_>>(), vec![7]);
        let cell = design::TABLE_CELL_X;
        assert!(table.pieces.pictures.iter().all(|picture| picture.rect.x >= cell && picture.rect.width > 0.0));
        let tips: Vec<_> = table.pieces.times.iter().map(|time| time.tip.as_str()).collect();
        assert_eq!(tips, vec!["full 9"], "a time in a cell has its tooltip box");
    }

    #[test]
    fn a_cell_is_set_by_its_columns_alignment_and_the_header_is_semibold() {
        start();
        hold(KEY, flow_of(&Body::plain(TABLE)), Vec::new(), "", &palette());
        let table = laid(KEY, 800.0, f32::INFINITY, &setting("")).unwrap().tables.remove(0);
        let run = |text: &str| table.pieces.runs.iter().find(|run| run.text == text).unwrap().clone();
        let (left, centre, right) = (run("The Long Night"), run("grace"), run("9 Jan"));
        assert!(left.x < centre.x && centre.x < right.x, "{left:?} {centre:?} {right:?}");
        let (head, plain) = (run("Book"), run("Owls"));
        assert!(head.weight > plain.weight, "{head:?} against {plain:?}");
        assert!((head.size - design::TypeStyle::Message.size() * design::TABLE_EM).abs() < 0.01);
        let grounds: Vec<Backing> = table.pieces.grounds.iter().map(|ground| ground.backing).collect();
        assert_eq!(
            grounds,
            [Backing::TableHeader, Backing::TableRule, Backing::TableOdd, Backing::TableRule, Backing::TableEven]
        );
    }
}
