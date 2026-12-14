//! How a message's styled text is drawn beside its words, as the canvas's Chat board draws markdown: code
//! smaller and in its own box, a quote behind a bar, a mention on a halo, a server's emoji as a picture in the line.

/// Inline code's size, in proportion to the message's.
pub const CODE_INLINE_EM: f32 = 0.86;
/// A block of code's size, in proportion to the message's: 12 px at 16 px, 0.75 em.
pub const CODE_BLOCK_EM: f32 = 0.75;
/// A block of code's line, in proportion to its own size: 16 px at 12 px, 1.333333.
pub const CODE_BLOCK_LINE: f32 = 1.333_333;
/// The widest a block of code's box is, in proportion to the window's width: 50vw.
pub const CODE_BLOCK_MOST_SHARE: f32 = 0.5;
/// How far a block of code's lines stand in from each side of its box, in logical pixels: 0.875 rem.
pub const CODE_BLOCK_INSET: f32 = 14.0;
/// The room inside a block of code's box above and below its lines, in logical pixels: 0.875 rem padding and
/// 0.25 rem round its code.
pub const CODE_BLOCK_PAD: f32 = 18.0;
/// A server emoji's side in a message's line, in proportion to the message's size: 22 px at 16 px, as tall as its
/// line.
pub const CUSTOM_EMOJI_EM: f32 = 1.375;
/// An emoji's side in a message of emoji alone, in proportion to the message's size: 48 px at 16 px, 3 rem.
pub const JUMBO_EMOJI_EM: f32 = 3.0;
/// The bar a quote's lines stand behind, in logical pixels.
pub const QUOTE_BAR: f32 = 4.0;
/// The halo round a mention, a channel or inline code beyond its letters, each side, in logical pixels.
pub const MARK_PAD: f32 = 2.0;
/// The corners of a time token's ground, in logical pixels: 0.1875 rem.
pub const TIME_RADIUS: f32 = 3.0;
/// The space between a body's blocks (a paragraph, a quote, a block of code), in logical pixels.
pub const BLOCK_GAP: f32 = 2.0;
/// The room between a block of code and another right below it, in logical pixels: 0.75 rem.
pub const CODE_BLOCK_BELOW: f32 = 12.0;
/// The corners of a mention's, a channel's, inline code's and a spoiler's ground, in logical pixels.
pub const MARK_RADIUS: f32 = 4.0;

/// A heading's size in proportion to the message's, by its level 1 to 4: 22, 20, 18 and 16 px at 16 px.
pub const HEADING_EM: [f32; 4] = [1.375, 1.25, 1.125, 1.0];
/// A heading's line, in proportion to its own size.
pub const HEADING_LINE: f32 = 1.2;
/// The room above a heading, and above one at a message's start, in logical pixels.
pub const HEADING_ABOVE: f32 = 20.0;
/// The room above a heading at a message's start, in logical pixels.
pub const HEADING_ABOVE_FIRST: f32 = 4.0;
/// The room below a heading, in logical pixels.
pub const HEADING_BELOW: f32 = 12.0;
/// Subtext's size in proportion to the message's: 13 px at 16 px.
pub const SUBTEXT_EM: f32 = 0.8125;
/// Subtext's and an alert title's line, in proportion to its own size.
pub const SUBTEXT_LINE: f32 = 1.375;
/// How far a list's items stand in for an unordered list, in logical pixels.
pub const LIST_INDENT: f32 = 20.0;
/// An ordered list's width before its digits, in proportion to the message's size.
pub const LIST_NUMBER_EM: f32 = 0.65;
/// An ordered list's width for each digit of its largest number, in proportion to the message's size.
pub const LIST_DIGIT_EM: f32 = 0.6;
/// The room between a list's items and above a nested list, in logical pixels.
pub const LIST_GAP: f32 = 4.0;
/// A list's bullet, a disc, a ring or a square, its side in logical pixels.
pub const LIST_BULLET: f32 = 6.0;
/// The room between an ordered list's number and its words, in logical pixels.
pub const LIST_NUMBER_GAP: f32 = 6.0;
/// An alert's bar, in logical pixels: its width and its radius.
pub const ALERT_BAR: f32 = 4.0;
/// How far an alert's words stand in from its left edge, in logical pixels: its bar and the room after it.
pub const ALERT_INSET: f32 = 16.0;
/// An alert's room right of its words, in logical pixels.
pub const ALERT_PAD_END: f32 = 12.0;
/// An alert's room above and below its lines, in logical pixels.
pub const ALERT_PAD: f32 = 6.0;
/// The room above and below an alert, in logical pixels.
pub const ALERT_GAP: f32 = 4.0;
/// An alert title's size in proportion to the message's: 15 px at 16 px.
pub const ALERT_TITLE_EM: f32 = 0.9375;
/// The room between an alert's title and its words, in logical pixels.
pub const ALERT_TITLE_BELOW: f32 = 4.0;
/// The room between an alert title's icon and its word, in logical pixels.
pub const ALERT_TITLE_GAP: f32 = 6.0;
/// A table's size in proportion to the message's: 14 px at 16 px.
pub const TABLE_EM: f32 = 0.875;
/// A table's line, in proportion to its own size.
pub const TABLE_LINE: f32 = 1.4;
/// A table cell's room round its words, left and right, in logical pixels.
pub const TABLE_CELL_X: f32 = 12.0;
/// A table cell's room round its words, above and below, in logical pixels.
pub const TABLE_CELL_Y: f32 = 8.0;
/// A table's edge and the rule under each of its rows but the last, in logical pixels.
pub const TABLE_EDGE: f32 = 1.0;
/// A table's corners, in logical pixels.
pub const TABLE_RADIUS: f32 = 6.0;
/// The narrowest a table's column is, its cells' room included, in logical pixels: 5 rem.
pub const TABLE_MIN_CELL: f32 = 80.0;
/// The room below a table that has something after it, in logical pixels: 0.75 rem.
pub const TABLE_BELOW: f32 = 12.0;
