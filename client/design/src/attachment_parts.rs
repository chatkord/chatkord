//! A message's files and pictures as the canvas draws them: a picture's thumbnail and the grid of several, a
//! file's card, the composer's strip of files to send, the drop over a channel and the picture viewer.

crate::sized! {
    /// Every one-number length here by its name, as a toolkit's tokens are generated from.
    ATTACHMENT_SIZES: f32;
    /// One picture's thumbnail, in logical pixels.
    pub const PICTURE_ONE_WIDTH: f32 = 180.0;
    /// Its height.
    pub const PICTURE_ONE_HEIGHT: f32 = 135.0;
    /// The box several pictures share as a grid, in logical pixels.
    pub const PICTURE_GRID_WIDTH: f32 = 300.0;
    /// Its height.
    pub const PICTURE_GRID_HEIGHT: f32 = 150.0;
    /// A file's card under its message, in logical pixels.
    pub const FILE_CARD_WIDTH: f32 = 360.0;
    /// The link bar's picture or file mark, square, in logical pixels.
    pub const PENDING_PREVIEW: f32 = 40.0;
    /// The card that says a drop attaches, in logical pixels.
    pub const DROP_CARD_WIDTH: f32 = 380.0;
    /// The tile with the paperclip on that card, square, in logical pixels.
    pub const DROP_TILE: f32 = 64.0;
    /// The dashed accent edge of that card, in logical pixels.
    pub const DROP_EDGE: f32 = 2.0;
    /// The inset of the ALT badge from its picture's bottom and end corner.
    pub const ALT_BADGE_INSET: f32 = 6.0;
    /// The room each side of the ALT badge's letters.
    pub const ALT_BADGE_PAD_X: f32 = 3.0;
    /// The room above and below them.
    pub const ALT_BADGE_PAD_Y: f32 = 1.0;
    /// The badge's corners.
    pub const ALT_BADGE_RADIUS: f32 = 3.0;
    /// The space between its letters: 0.12em of 8.8.
    pub const ALT_BADGE_TRACKING: f32 = 1.056;
    /// The room each side of the word on a spoiler cover's chip.
    pub const SPOILER_CHIP_PAD_X: f32 = 8.0;
    /// The room above and below it.
    pub const SPOILER_CHIP_PAD_Y: f32 = 4.0;
    /// The chip's corners.
    pub const SPOILER_CHIP_RADIUS: f32 = 4.0;
    /// A tile of the composer's strip, square.
    pub const TILE_WIDTH: f32 = 200.0;
    /// Its corners and its picture's.
    pub const TILE_CORNER: f32 = 8.0;
    /// The room round its picture and between its parts.
    pub const TILE_PAD: f32 = 8.0;
    /// A file's mark on it, square.
    pub const TILE_FILE_MARK: f32 = 40.0;
    /// How far under the tile's top its menu opens.
    pub const TILE_MENU_TOP: f32 = 40.0;
    /// The least height of the name and what is said of the file under its picture; a refusal wrapping takes more.
    pub const TILE_NAME_ROOM: f32 = 34.0;
    /// The strip's room beside its tiles.
    pub const TILE_STRIP_SIDE: f32 = 10.0;
    /// The strip's room above them.
    pub const TILE_STRIP_TOP: f32 = 16.0;
    /// The space between two tiles.
    pub const TILE_GAP: f32 = 24.0;
    /// The room each side of the "Spoiler" pill's word.
    pub const TILE_PILL_PAD_X: f32 = 14.0;
    /// The room above and below it.
    pub const TILE_PILL_PAD_Y: f32 = 6.0;
    /// The pill's corners.
    pub const TILE_PILL_RADIUS: f32 = 20.0;
    /// The room the picture viewer keeps above the picture for its bar, in logical pixels.
    pub const VIEWER_BAR_ROOM: f32 = 72.0;
    /// Each of the viewer's step arrows, square, in logical pixels.
    pub const VIEWER_STEP: f32 = 48.0;
    /// Its corners.
    pub const VIEWER_STEP_RADIUS: f32 = 18.0;
    /// Its room from the side of the media's area.
    pub const VIEWER_STEP_INSET: f32 = 6.0;
}
