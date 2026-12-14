//! The window's frame in its viewport: the rail, the server pane, the content and the members column. At the mobile
//! shape the content stands alone and the rail and the pane open together as one drawer; at the desktop shape the pane
//! docks while the rail, a rule, the pane at its least, a rule and the content's least fit, and is a drawer at the
//! rail's edge below that. The members column docks beside a docked pane's content while the content keeps its least
//! beside it (in a call, while the grid keeps its least card), else its toggle opens it over the content for a moment.

use choices::{CallChat, CallChatShown, Controls, Members, MembersShown, PaneWidth};
use design::{
    BORDER_WIDTH, BOTTOM_BAR_HEIGHT, BRAND_PANE_WIDTH, CALL_CARD_BUTTON, CALL_CARD_GAP, CALL_CARD_MEDIA, CALL_CARD_PAD,
    COMPOSER_PAD_Y, COMPOSER_PAD_Y_MOBILE, CONTENT_LEAST, DEVICE_COLUMN_WIDTH, FORM_WIDTH, HIT_TARGET, MESSAGE_SIDE,
    MESSAGE_SIDE_NARROW, MESSAGE_SIDE_NARROW_BELOW, PANE_HEADER_HEIGHT, PANE_LEAST, PANE_MOST, PERSON_CARD_WIDTH,
    PREVIEW_COLUMN_LEAST, RAIL_FOOT_PAD, RAIL_WIDTH, SETTINGS_HEADER_HEIGHT, SETTINGS_HEADER_NARROW_HEIGHT,
    SETTINGS_MOBILE_PAGE_MOST, SIGNAL_BOX, STAGE_BAR_ROOM, Space, THREAD_CHANNEL_LEAST, THREAD_WIDTH, TILE_LEAST,
    TypeStyle, USER_PANEL_BOTTOM, USER_PANEL_ROW, USER_PANEL_SIDE,
};

use crate::viewport::{Shape, Viewport};

/// The room the window gives its frame, in logical pixels after the zoom.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Room {
    /// Across.
    pub width: f32,
    /// Down.
    pub height: f32,
}

/// What a splitter did: the one between the pane and the content, or the one on the members column's edge.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum PanePick {
    /// Dragged to this width; kept only once let go.
    To(f32),
    /// Let go: the width it was dragged to is kept.
    Let,
    /// An arrow key that makes the column narrower: toward the rail for the pane, toward the window's edge for the
    /// members.
    Narrower,
    /// An arrow key that makes it wider.
    Wider,
    /// A double press: back to its width at the start.
    Reset,
}

/// Whether the members column is over the content where it cannot dock: opened by its toggle, for a moment.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum MembersOver {
    /// Put away.
    #[default]
    Shut,
    /// Over the content.
    Open,
}

impl MembersOver {
    /// The other one: what a toggle makes of it.
    #[must_use]
    pub const fn toggled(self) -> MembersOver {
        match self {
            MembersOver::Shut => MembersOver::Open,
            MembersOver::Open => MembersOver::Shut,
        }
    }
}

/// What the members column asks of the frame where the open place shows one.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MembersAsk {
    /// Open or closed where it docks, and its width, as this device keeps them.
    pub kept: Members,
    /// Whether it is over the content where it cannot dock.
    pub over: MembersOver,
    /// The cards in the grid of the call the content shows; none outside a call.
    pub call: Option<usize>,
    /// The search's results are open: they stand in the column's place, [`design::SEARCH_RESULTS_WIDTH`] wide, and
    /// open it wherever the members' toggle left it.
    pub results: bool,
}

/// What a call's chat column asks of the frame where a call shows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CallChatAsk {
    /// Open or closed, and its width, as this device keeps them.
    pub kept: CallChat,
    /// Whether it is over the call where it cannot dock.
    pub over: MembersOver,
    /// The cards in the call's grid.
    pub cards: usize,
}

/// The members column, or a call's chat column, as the frame draws it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum MembersColumn {
    /// Beside the content, this wide, the content narrowed by it and a rule.
    Docked(f32),
    /// Over the content at the window's edge, this wide.
    Over(f32),
}

/// How the frame folds the rail and the pane beside the content.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Fold {
    /// The rail and the pane beside the content.
    Docked,
    /// The rail beside the content; the pane opens as a drawer at the rail's edge.
    PaneDrawer,
    /// The content alone; the rail and the pane open together as one drawer.
    Drawer,
}

/// Whether a folded frame's drawer is open.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Drawer {
    /// Put away.
    #[default]
    Shut,
    /// Over the content.
    Open,
}

/// The frame at one room: its fold, whether its drawer shows, and how wide the pane and the content are drawn.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Frame {
    /// The viewport the frame was made for: the whole window.
    pub view: Viewport,
    /// How the rail and the pane fold.
    pub fold: Fold,
    /// Open only while the frame is folded.
    pub drawer: Drawer,
    /// The pane's width as drawn: the kept width while it fits, less while docked in a narrow window, and in a drawer
    /// never so wide that less than a target of the content shows beside it; none where the open place shows none.
    pub pane: Option<f32>,
    /// The content's width.
    pub content: f32,
    /// The widest the splitter may drag the pane now, so the content keeps its least.
    pub pane_most: f32,
    /// The members column, where it shows.
    pub members: Option<MembersColumn>,
    /// The column holds the search's results where the members would stand.
    pub results: bool,
    /// A call's chat column, where it shows; the members column shows beside a call only while this does not.
    pub call_chat: Option<MembersColumn>,
    /// The user panel floated over the rail and the pane, where it shows.
    pub panel: Option<UserPanel>,
    /// The room the mobile bottom bar and its rule take at the window's foot; none where it does not show.
    pub bottom: Option<f32>,
    /// The room above and under the composer's field inside its box: 13, 8 at the mobile shape.
    pub composer_pad: f32,
}

/// The user panel's place: floated over the foot of the rail and the pane, in logical pixels.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct UserPanel {
    /// Its left edge in the window.
    pub x: f32,
    /// Its width.
    pub width: f32,
    /// The room under it to the window's foot.
    pub bottom: f32,
    /// Its height: its row, and the call card over it while a call is live or dropped.
    pub height: f32,
    /// Its buttons roll in as the pointer comes: a pointer at the desktop width.
    pub rolls: bool,
}

/// The rows the call card holds under its state row and place line.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CardRows {
    /// Nothing more: neither the camera nor the share is offered.
    Place,
    /// The media row, holding the camera or the share or both.
    Media,
}

impl CardRows {
    /// The call card's height: its padding, the state row (the signal's box or a button, whichever is taller), the
    /// place line and the media row where it shows, each under the last by the card's gap.
    pub fn height(self) -> f32 {
        let media = match self {
            CardRows::Place => 0.0,
            CardRows::Media => CALL_CARD_GAP + CALL_CARD_MEDIA,
        };
        2.0 * CALL_CARD_PAD
            + SIGNAL_BOX.max(CALL_CARD_BUTTON)
            + CALL_CARD_GAP
            + TypeStyle::Caption.line_height()
            + media
    }
}

/// The room the rail and its rule take.
const RAIL: f32 = RAIL_WIDTH + BORDER_WIDTH;

/// The narrowest room the pane docks in.
pub const DOCKS_FROM: f32 = RAIL + PANE_LEAST + BORDER_WIDTH + CONTENT_LEAST;

/// What settings show, decided by the shape and, at the mobile shape, by where the person is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SettingsShown {
    /// The list of pages beside the open page, in a card: the desktop shape.
    Beside,
    /// The list alone, the whole window: the mobile shape.
    List,
    /// The open page alone, the whole window, with Back to the list: the mobile shape.
    Page,
}

/// Where a settings header's Back goes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SettingsBack {
    /// To the list, from a page shown alone.
    List,
    /// Out of settings, from the list shown alone.
    Leave,
}

/// A settings header: how tall it is, its Back, and whether it has Close.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SettingsBar {
    /// Its height.
    pub height: f32,
    /// Its Back, where it has one.
    pub back: Option<SettingsBack>,
    /// Whether Close ends it: at the desktop shape only; at the mobile shape Back is the only way.
    pub close: bool,
}

impl SettingsShown {
    /// The room on either side of a settings page's column in a window `width` wide: the step for the width
    /// beside the list, 16 where the list or the page is alone.
    pub fn gutter(self, width: f32) -> f32 {
        match self {
            SettingsShown::Page | SettingsShown::List => Space::L.px(),
            SettingsShown::Beside => settings_step(width).gutter.of(width),
        }
    }

    /// The header over what shows.
    pub fn bar(self) -> SettingsBar {
        match self {
            SettingsShown::Beside => SettingsBar { height: SETTINGS_HEADER_HEIGHT, back: None, close: true },
            SettingsShown::List => {
                SettingsBar { height: SETTINGS_HEADER_NARROW_HEIGHT, back: Some(SettingsBack::Leave), close: false }
            }
            SettingsShown::Page => {
                SettingsBar { height: SETTINGS_HEADER_NARROW_HEIGHT, back: Some(SettingsBack::List), close: false }
            }
        }
    }
}

/// A size that is a share of a length, held between two bounds: CSS's `clamp(least, share, most)`.
#[derive(Clone, Copy, Debug)]
struct Clamp {
    least: f32,
    share: f32,
    most: f32,
}

impl Clamp {
    const fn new(least: f32, share: f32, most: f32) -> Clamp {
        Clamp { least, share, most }
    }

    fn of(self, length: f32) -> f32 {
        (self.share * length).clamp(self.least, self.most)
    }
}

/// The settings card's sizes from one of the window widths up: its margins across (of the window's width) and
/// down (of its height), the page's gutter (of the window's width) and the column's most (of the page's width).
#[derive(Clone, Copy, Debug)]
struct SettingsStep {
    from: f32,
    across: Clamp,
    down: Clamp,
    gutter: Clamp,
    column: Clamp,
}

/// The steps, widest last.
const SETTINGS_STEPS: [SettingsStep; 6] = [
    SettingsStep {
        from: 0.0,
        across: Clamp::new(12.0, 0.02, 24.0),
        down: Clamp::new(8.0, 0.015, 16.0),
        gutter: Clamp::new(16.0, 0.03, 24.0),
        column: Clamp::new(640.0, 0.9, 800.0),
    },
    SettingsStep {
        from: 768.0,
        across: Clamp::new(24.0, 0.04, 64.0),
        down: Clamp::new(12.0, 0.02, 24.0),
        gutter: Clamp::new(20.0, 0.04, 32.0),
        column: Clamp::new(640.0, 0.9, 800.0),
    },
    SettingsStep {
        from: 1024.0,
        across: Clamp::new(32.0, 0.06, 96.0),
        down: Clamp::new(16.0, 0.025, 32.0),
        gutter: Clamp::new(24.0, 0.05, 48.0),
        column: Clamp::new(740.0, 0.85, 960.0),
    },
    SettingsStep {
        from: 1440.0,
        across: Clamp::new(48.0, 0.08, 128.0),
        down: Clamp::new(20.0, 0.03, 40.0),
        gutter: Clamp::new(32.0, 0.06, 64.0),
        column: Clamp::new(820.0, 0.8, 1040.0),
    },
    SettingsStep {
        from: 1920.0,
        across: Clamp::new(64.0, 0.1, 200.0),
        down: Clamp::new(24.0, 0.035, 48.0),
        gutter: Clamp::new(40.0, 0.07, 80.0),
        column: Clamp::new(900.0, 0.75, 1120.0),
    },
    SettingsStep {
        from: 2560.0,
        across: Clamp::new(96.0, 0.12, 320.0),
        down: Clamp::new(28.0, 0.04, 56.0),
        gutter: Clamp::new(48.0, 0.08, 96.0),
        column: Clamp::new(1000.0, 0.7, 1200.0),
    },
];

/// The step a window `width` wide takes: the widest whose start it reaches.
fn settings_step(width: f32) -> SettingsStep {
    let mut step = SETTINGS_STEPS[0];
    for each in SETTINGS_STEPS {
        if width >= each.from {
            step = each;
        }
    }
    step
}

/// The card's width at most, of the window's width.
const SETTINGS_CARD_MOST: Clamp = Clamp::new(960.0, 0.96, 1400.0);

/// The settings list's width beside a page, of the window's width.
const SETTINGS_NAV: Clamp = Clamp::new(252.0, 0.24, 320.0);

/// The card's corner, of the window's width.
const SETTINGS_CARD_RADIUS: Clamp = Clamp::new(8.0, 0.01, 12.0);

/// The card settings are drawn in over the window, in logical pixels before the zoom.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SettingsCard {
    /// Its left edge in the window.
    pub x: f32,
    /// Its top edge.
    pub y: f32,
    /// Its width, its edge included.
    pub width: f32,
    /// Its height, its edge included.
    pub height: f32,
    /// Its corner; none where it is the whole window.
    pub radius: f32,
}

impl SettingsCard {
    /// The card in `view`: the whole window at the mobile shape; at the desktop shape inside the margins for the
    /// window's step, at most its share of the window across, less its edge, and centred.
    pub fn of(view: Viewport) -> SettingsCard {
        let Room { width: w, height: h } = view.room;
        if view.shape == Shape::Mobile {
            return SettingsCard { x: 0.0, y: 0.0, width: w, height: h, radius: 0.0 };
        }
        let (across, down) = settings_margins(w, h);
        // The card is its room less 2 px both ways, its edge inside.
        let width = (w - 2.0 * across).min(SETTINGS_CARD_MOST.of(w)) - 2.0 * BORDER_WIDTH;
        let height = h - 2.0 * down - 2.0 * BORDER_WIDTH;
        SettingsCard { x: (w - width) / 2.0, y: (h - height) / 2.0, width, height, radius: SETTINGS_CARD_RADIUS.of(w) }
    }
}

/// The card's margins across and down in a window `width` by `height`, at its step.
fn settings_margins(width: f32, height: f32) -> (f32, f32) {
    let step = settings_step(width);
    (step.across.of(width), step.down.of(height))
}

/// What a tab with a list of its own shows in the page: the editor alone on desktop (the list is in the sidebar's place
/// or put away), on mobile the list, or the editor once a row is chosen.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EditorShown {
    /// The list of roles or overrides.
    List,
    /// The chosen role's or override's editor.
    Editor,
}

/// The narrowest settings page Appearance keeps its preview beside its choices in.
pub const PREVIEW_BESIDE_FROM: f32 = DEVICE_COLUMN_WIDTH + Space::Xl.px() + PREVIEW_COLUMN_LEAST;

/// Where Settings › Appearance shows the preview of what its choices change, decided by the page's room.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PreviewShown {
    /// Beside the choices.
    Beside,
    /// Under them.
    Under,
}

/// The window width the profile preview stands beside the form from.
pub const PROFILE_BESIDE_FROM: f32 = 1024.0;

/// The room between the profile form and the preview under it.
const PROFILE_GAP_UNDER: f32 = 24.0;

/// The room between the profile form and the preview beside it: `clamp(32, 3% of the window, 56)`.
const PROFILE_GAP_BESIDE: Clamp = Clamp::new(32.0, 0.03, 56.0);

/// Where the profile page stands the preview of the person's card, decided by the window's width.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PreviewStand {
    /// Beside the form, which takes two parts to its one.
    Beside,
    /// Under the form, centred.
    Under,
}

impl PreviewStand {
    /// The room between the form and the preview in a window `width` wide.
    pub fn gap(self, width: f32) -> f32 {
        match self {
            PreviewStand::Beside => PROFILE_GAP_BESIDE.of(width),
            PreviewStand::Under => PROFILE_GAP_UNDER,
        }
    }
}

/// The narrowest window the first run's door keeps its side beside the form in.
pub const SIDE_BY_SIDE_FROM: f32 = BRAND_PANE_WIDTH + BORDER_WIDTH + FORM_WIDTH + 2.0 * Space::L.px();

/// Whether the door in a window `width` wide keeps its side beside the form; narrower, the side is folded away.
pub fn door_side_by_side(width: f32) -> bool {
    width >= SIDE_BY_SIDE_FROM
}

/// The room either side of a text channel's messages in `pane` drawn `width` wide.
pub fn message_side(pane: crate::Pane, width: f32) -> f32 {
    match pane {
        crate::Pane::Thread | crate::Pane::CallChat => Space::L.px(),
        crate::Pane::Content | crate::Pane::Home if width < MESSAGE_SIDE_NARROW_BELOW => MESSAGE_SIDE_NARROW,
        crate::Pane::Content | crate::Pane::Home => MESSAGE_SIDE,
    }
}

/// The room the stage keeps under its grid: the gutter, and the call bar's room under it; a bar shown only while
/// wanted floats over the stage instead.
pub fn bar_room(controls: Controls) -> f32 {
    match controls {
        Controls::Always => Space::L.px() + STAGE_BAR_ROOM,
        Controls::WhileHovered => Space::L.px(),
    }
}

/// How the thread open beside a channel is laid out in the room the content has.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ThreadColumn {
    /// The thread's width: [`THREAD_WIDTH`], or the whole room where it covers the channel.
    pub width: f32,
    /// What the channel keeps beside it.
    pub channel: f32,
    /// The members column shows too: it goes while the channel would keep less than [`THREAD_CHANNEL_LEAST`].
    pub members: bool,
    /// The room is too narrow for both: the thread covers the channel, its back arrow closes it.
    pub covers: bool,
}

/// How far an arrow key moves the splitter.
pub const PANE_STEP: f32 = Space::S.px();

/// Whether a call of `cards` keeps its least card in content `width` wide in a room `height` tall: its stage, the
/// content less its insets, under the call's header and over its call bar.
fn call_fits(cards: usize, width: f32, height: f32) -> bool {
    let stage_width = width - 2.0 * Space::L.px();
    let stage_height = height - PANE_HEADER_HEIGHT - Space::L.px() - bar_room(Controls::Always);
    crate::call::voice::grid(cards, stage_width, stage_height, Space::M.px(), TILE_LEAST).is_some_and(|grid| grid.fits)
}

impl Frame {
    /// The frame in `view` for a pane kept `pane` wide, none where the open place shows none, with its drawer as
    /// `drawer` says while folded, and the members column `members` asks, none where the open place shows none.
    pub fn of(view: Viewport, pane: Option<PaneWidth>, drawer: Drawer, members: Option<MembersAsk>) -> Frame {
        let room = view.room;
        let fold = Frame::fold(view);
        let docked_room = room.width - RAIL - BORDER_WIDTH - CONTENT_LEAST;
        let pane_most = docked_room.clamp(PANE_LEAST, PANE_MOST);
        let composer_pad = if view.shape == Shape::Mobile { COMPOSER_PAD_Y_MOBILE } else { COMPOSER_PAD_Y };
        let frame = match fold {
            Fold::Docked => {
                let pane = pane.map(|pane| pane.px().min(pane_most));
                let content = room.width - RAIL - pane.map_or(0.0, |pane| pane + BORDER_WIDTH);
                Frame {
                    view,
                    fold,
                    drawer: Drawer::Shut,
                    pane,
                    content,
                    pane_most,
                    members: None,
                    results: false,
                    call_chat: None,
                    panel: None,
                    bottom: None,
                    composer_pad,
                }
            }
            Fold::PaneDrawer | Fold::Drawer => {
                let content = if fold == Fold::Drawer { room.width } else { room.width - RAIL };
                let pane = pane.map(|pane| pane.px().min(room.width - RAIL - HIT_TARGET).max(PANE_LEAST));
                Frame {
                    view,
                    fold,
                    drawer,
                    pane,
                    content,
                    pane_most,
                    members: None,
                    results: false,
                    call_chat: None,
                    panel: None,
                    bottom: None,
                    composer_pad,
                }
            }
        };
        match members {
            Some(ask) => frame.with_members(room, ask),
            None => frame,
        }
    }

    /// This frame with the members column `ask` asks: docked, the content narrowed by it, while the content keeps its
    /// least beside it (in a call, while the grid keeps its least card, unless the call holds it even without the
    /// column); else over the content while its toggle opened it there.
    fn with_members(self, room: Room, ask: MembersAsk) -> Frame {
        let (width, open, over) = if ask.results {
            (design::SEARCH_RESULTS_WIDTH, true, MembersOver::Open)
        } else {
            (design::MEMBERS_WIDTH, ask.kept.shown == MembersShown::Open, ask.over)
        };
        let (members, content) = self.column(room, width, open, over, ask.call);
        Frame { members, content, results: ask.results && members.is_some(), ..self }
    }

    /// This frame with a call's chat column, as `ask` asks: by the members column's rule, the call's grid for the
    /// content, and in its place, so the members column goes while it shows.
    pub fn with_call_chat(self, room: Room, ask: Option<CallChatAsk>) -> Frame {
        let Some(ask) = ask else { return self };
        let open = ask.kept.shown == CallChatShown::Open;
        let (content, members) = match self.members {
            Some(MembersColumn::Docked(width)) => (self.content + width + BORDER_WIDTH, None),
            Some(MembersColumn::Over(_)) | None => (self.content, self.members),
        };
        let unmembered = Frame { content, members, ..self };
        let (call_chat, content) = unmembered.column(room, ask.kept.width.px(), open, ask.over, Some(ask.cards));
        match call_chat {
            Some(_) => Frame { call_chat, content, members: None, results: false, ..unmembered },
            None => self,
        }
    }

    /// A column `width` wide at the content's edge: docked, the content narrowed by it and a rule, while the content
    /// keeps its least beside it (with `call`'s cards, while the grid keeps its least card, unless the call holds it
    /// even without the column) and it is kept `open`; else over the content while its toggle opened it there. The
    /// column, and the content's width beside it.
    fn column(
        &self,
        room: Room,
        width: f32,
        open: bool,
        over: MembersOver,
        call: Option<usize>,
    ) -> (Option<MembersColumn>, f32) {
        let beside = self.content - width - BORDER_WIDTH;
        let fits = |content: f32| call.is_none_or(|cards| call_fits(cards, content, room.height));
        let docks = self.fold == Fold::Docked && beside >= CONTENT_LEAST && (fits(beside) || !fits(self.content));
        let column = match (docks, open, over) {
            (true, true, _) => Some(MembersColumn::Docked(width)),
            (true, false, _) | (false, _, MembersOver::Shut) => None,
            (false, _, MembersOver::Open) => Some(MembersColumn::Over(width.min(self.content))),
        };
        let content = match column {
            Some(MembersColumn::Docked(_)) => beside,
            Some(MembersColumn::Over(_)) | None => self.content,
        };
        (column, content)
    }

    /// This frame with the user panel over the rail and the pane, `shown` where an account stands behind it and with
    /// the call card holding `card` over its row: docked, or while the pane's drawer is open, from the rail's edge across the
    /// pane (at its least where the server shown has none); none at the mobile shape, where the bottom bar has the tabs.
    pub fn with_user_panel(self, shown: bool, card: Option<CardRows>) -> Frame {
        let reaches = match self.fold {
            Fold::Docked => true,
            Fold::PaneDrawer => self.drawer == Drawer::Open,
            Fold::Drawer => false,
        };
        if !shown || !reaches {
            return self;
        }
        let pane = self.pane.unwrap_or(PANE_LEAST);
        let panel = UserPanel {
            x: USER_PANEL_SIDE,
            width: RAIL + pane + BORDER_WIDTH - 2.0 * USER_PANEL_SIDE,
            bottom: USER_PANEL_BOTTOM,
            height: USER_PANEL_ROW + card.map_or(0.0, CardRows::height),
            rolls: self.view.input == crate::viewport::Input::Pointer
                && self.view.room.width >= crate::viewport::DESKTOP_FROM,
        };
        Frame { panel: Some(panel), ..self }
    }

    /// The room the rail and the pane's list keep clear at their foot: the pad, and the user panel with the room under
    /// it where one floats over them.
    pub fn foot(&self) -> f32 {
        RAIL_FOOT_PAD + self.panel.map_or(0.0, |panel| panel.height + panel.bottom)
    }

    /// This frame with the mobile bottom bar under it, where `shown`.
    pub fn with_bottom_bar(self, shown: bool) -> Frame {
        Frame { bottom: shown.then_some(BOTTOM_BAR_HEIGHT + BORDER_WIDTH), ..self }
    }

    /// Whether a call's chat column docks.
    pub fn call_chat_docks(&self) -> bool {
        matches!(self.call_chat, Some(MembersColumn::Docked(_)))
    }

    /// Whether the members column docks where the open place shows one.
    pub fn members_dock(&self) -> bool {
        matches!(self.members, Some(MembersColumn::Docked(_)))
    }

    /// How the frame folds in `view`: the content alone at the mobile shape; at the desktop shape the pane docked
    /// where it and the content's least fit beside the rail, else a drawer at the rail's edge.
    pub fn fold(view: Viewport) -> Fold {
        match view.shape {
            Shape::Mobile => Fold::Drawer,
            Shape::Desktop if view.room.width >= DOCKS_FROM => Fold::Docked,
            Shape::Desktop => Fold::PaneDrawer,
        }
    }

    /// The card settings are drawn in.
    pub fn settings_card(&self) -> SettingsCard {
        SettingsCard::of(self.view)
    }

    /// The list's width beside a page, where `shown` has it there: its share of the window.
    pub fn settings_nav(&self, shown: SettingsShown) -> Option<f32> {
        (shown == SettingsShown::Beside).then(|| SETTINGS_NAV.of(self.view.room.width))
    }

    /// The room a settings page has, its gutters included: the card less the list beside it and its rule.
    fn settings_pane(&self, shown: SettingsShown) -> f32 {
        self.settings_card().width - self.settings_nav(shown).map_or(0.0, |nav| nav + BORDER_WIDTH)
    }

    /// The room a settings page's content has between its gutters, as `shown` lays settings out.
    pub fn settings_page(&self, shown: SettingsShown) -> f32 {
        self.settings_pane(shown) - 2.0 * shown.gutter(self.view.room.width)
    }

    /// The widest a form page's column stands between its gutters: the step of the page's room beside the list,
    /// [`SETTINGS_MOBILE_PAGE_MOST`] alone, never wider than the page's room.
    pub fn settings_column(&self, shown: SettingsShown) -> f32 {
        let pane = self.settings_pane(shown);
        let most = match shown {
            SettingsShown::Beside => settings_step(self.view.room.width).column.of(pane),
            SettingsShown::List | SettingsShown::Page => SETTINGS_MOBILE_PAGE_MOST,
        };
        pane.min(most) - 2.0 * shown.gutter(self.view.room.width)
    }

    /// Where the profile page stands its preview: beside the form in a window from [`PROFILE_BESIDE_FROM`] wide.
    pub fn profile_stand(&self) -> PreviewStand {
        if self.view.room.width >= PROFILE_BESIDE_FROM { PreviewStand::Beside } else { PreviewStand::Under }
    }

    /// How wide the preview's column is beside the form in a settings column `column` wide: the form takes two parts
    /// to its one of what the gap leaves, and it is never narrower than the card it holds.
    pub fn profile_preview_width(&self, column: f32) -> f32 {
        let gap = self.profile_stand().gap(self.view.room.width);
        ((column - gap) / 3.0).max(PERSON_CARD_WIDTH)
    }

    /// Whether the pane is in a drawer.
    pub fn folded(&self) -> bool {
        self.fold != Fold::Docked
    }

    /// Whether the drawer is over the content now.
    pub fn drawer_open(&self) -> bool {
        self.folded() && self.drawer == Drawer::Open
    }

    /// The room the rail and its rule take at the window's left: none where the rail is in the drawer.
    pub fn rail_room(&self) -> f32 {
        if self.fold == Fold::Drawer { 0.0 } else { RAIL }
    }

    /// The room a docked pane and its rule take beside the rail: none while the pane is in a drawer.
    pub fn pane_room(&self) -> f32 {
        self.pane.filter(|_| !self.folded()).map_or(0.0, |pane| pane + BORDER_WIDTH)
    }

    /// The room a docked members column and its rule take at the window's right edge.
    pub fn members_room(&self) -> f32 {
        match self.members {
            Some(MembersColumn::Docked(width)) => width + BORDER_WIDTH,
            Some(MembersColumn::Over(_)) | None => 0.0,
        }
    }

    /// The thread's column beside a channel in this frame's content, where a thread is open in a discussion: beside
    /// the channel while it keeps its least, using the members column's room too where that is what it takes, else
    /// over the channel.
    pub fn thread_column(&self) -> ThreadColumn {
        let beside = |room: f32| room - THREAD_WIDTH - BORDER_WIDTH;
        if beside(self.content) >= THREAD_CHANNEL_LEAST {
            return ThreadColumn {
                width: THREAD_WIDTH,
                channel: beside(self.content),
                members: self.members.is_some(),
                covers: false,
            };
        }
        let whole = self.content + self.members_room();
        if beside(whole) >= THREAD_CHANNEL_LEAST {
            return ThreadColumn { width: THREAD_WIDTH, channel: beside(whole), members: false, covers: false };
        }
        ThreadColumn { width: whole, channel: 0.0, members: false, covers: true }
    }

    /// How wide the channel's header and messages are drawn: beside a thread they keep what the thread leaves, else
    /// the whole content.
    pub fn channel_width(&self, thread: Option<ThreadColumn>) -> f32 {
        thread.filter(|thread| !thread.covers).map_or(self.content, |thread| thread.channel)
    }

    /// Whether the members column shows beside the channel, a thread open `thread` or not.
    pub fn members_open(&self, thread: Option<ThreadColumn>) -> bool {
        self.members.is_some() && self.members_shown(thread)
    }

    /// Whether the members column shows beside the content: where a thread is open `thread`, as it lays them out.
    pub fn members_shown(&self, thread: Option<ThreadColumn>) -> bool {
        thread.map_or(self.members.is_some(), |thread| thread.members)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::viewport::{DESKTOP_FROM, Input, MOBILE_BELOW};
    use design::NARROWEST;

    fn view(width: f32) -> Viewport {
        Viewport::first(Room { width, height: 600.0 }, Input::Pointer)
    }

    #[test]
    fn the_pane_docks_where_its_room_adds_up_and_the_rail_stays_at_the_desktop_shape() {
        for pane in [PaneWidth::LEAST, PaneWidth::default(), PaneWidth::MOST] {
            let at = |width| Frame::of(view(width), Some(pane), Drawer::Shut, None).fold;
            assert_eq!(at(DOCKS_FROM), Fold::Docked, "{pane:?}");
            assert_eq!(at(DOCKS_FROM - 1.0), Fold::PaneDrawer, "{pane:?}");
            assert_eq!(at(MOBILE_BELOW), Fold::PaneDrawer, "{pane:?}");
            assert_eq!(at(MOBILE_BELOW - 1.0), Fold::Drawer, "{pane:?}");
            let docked = Frame::of(view(DOCKS_FROM), Some(pane), Drawer::Shut, None);
            assert_eq!(docked.pane, Some(PANE_LEAST), "docking squeezes the pane to its least first: {pane:?}");
            assert_eq!(docked.content, CONTENT_LEAST, "and the content keeps exactly its least: {pane:?}");
        }
        let mobile = |width| Viewport::after(Shape::Mobile, Room { width, height: 600.0 }, Input::Pointer);
        assert_eq!(Frame::fold(mobile(DESKTOP_FROM - 1.0)), Fold::Drawer, "mobile until desktop wide again");
        assert_eq!(Frame::fold(mobile(DESKTOP_FROM)), Fold::Docked);
    }

    #[test]
    fn the_call_card_is_8_32_12_16_8_high_and_its_media_row_12_32_more() {
        assert_eq!(CardRows::Place.height(), 76.0);
        assert_eq!(CardRows::Media.height(), 120.0);
    }

    #[test]
    fn the_user_panel_floats_6_in_and_7_up_over_rail_and_pane() {
        let docked = Frame::of(view(1280.0), Some(PaneWidth::default()), Drawer::Shut, None);
        let panel = docked.with_user_panel(true, None).panel.expect("a panel");
        let pane = docked.pane.expect("a pane");
        assert_eq!((panel.x, panel.bottom, panel.height), (USER_PANEL_SIDE, USER_PANEL_BOTTOM, USER_PANEL_ROW));
        assert_eq!(panel.width, RAIL + pane + BORDER_WIDTH - 2.0 * USER_PANEL_SIDE);
        assert!(panel.rolls, "a pointer at the desktop width");
        let carded = docked.with_user_panel(true, Some(CardRows::Media)).panel.expect("a panel");
        assert_eq!(carded.height, USER_PANEL_ROW + CardRows::Media.height(), "the call card stands over its row");
        let bare = docked.with_user_panel(true, Some(CardRows::Place)).panel.map(|panel| panel.height);
        assert_eq!(
            bare,
            Some(USER_PANEL_ROW + CardRows::Place.height()),
            "a card without media is as tall as it holds"
        );
        let paneless = Frame::of(view(1280.0), None, Drawer::Shut, None).with_user_panel(true, None).panel;
        assert_eq!(paneless.map(|panel| panel.width), Some(RAIL + PANE_LEAST + BORDER_WIDTH - 2.0 * USER_PANEL_SIDE));
        assert_eq!(docked.with_user_panel(false, None).panel, None, "no account, no panel");
        assert_eq!(docked.foot(), RAIL_FOOT_PAD, "no panel: the pad alone");
        assert_eq!(
            docked.with_user_panel(true, Some(CardRows::Media)).foot(),
            RAIL_FOOT_PAD + USER_PANEL_ROW + CardRows::Media.height() + USER_PANEL_BOTTOM,
            "the panel, its call card and the room under it"
        );
        let kept = Viewport::after(Shape::Desktop, Room { width: DESKTOP_FROM - 1.0, height: 600.0 }, Input::Pointer);
        let drawn = Frame::of(kept, Some(PaneWidth::default()), Drawer::Open, None).with_user_panel(true, None).panel;
        assert!(drawn.is_some_and(|panel| !panel.rolls), "a desktop shape kept under the desktop width");
        let touch =
            Frame::of(Viewport::first(Room { width: 1280.0, height: 600.0 }, Input::Touch), None, Drawer::Open, None);
        assert_eq!(touch.with_user_panel(true, None).panel, None, "touch is the mobile shape, which has no panel");
    }

    #[test]
    fn the_mobile_shape_has_a_bottom_bar_and_no_panel() {
        let mobile = Viewport::after(Shape::Mobile, Room { width: 400.0, height: 800.0 }, Input::Touch);
        let frame = Frame::of(mobile, Some(PaneWidth::default()), Drawer::Open, None);
        assert_eq!(frame.with_user_panel(true, Some(CardRows::Media)).panel, None);
        assert_eq!(frame.with_bottom_bar(true).bottom, Some(BOTTOM_BAR_HEIGHT + BORDER_WIDTH));
        assert_eq!(frame.with_bottom_bar(false).bottom, None);
        assert_eq!(frame.composer_pad, COMPOSER_PAD_Y_MOBILE);
        let drawer = Frame::of(view(DOCKS_FROM - 1.0), Some(PaneWidth::default()), Drawer::Shut, None);
        assert_eq!(drawer.with_user_panel(true, None).panel, None, "a shut pane drawer leaves the rail alone");
    }

    #[test]
    fn the_rail_and_the_contents_least_fit_the_narrowest_desktop_window() {
        const { assert!(MOBILE_BELOW >= RAIL + CONTENT_LEAST) };
    }

    #[test]
    fn a_docked_pane_gives_up_width_before_the_content_loses_its_least() {
        for width in [DOCKS_FROM, 700.0, 800.0, 1280.0, 2560.0] {
            for pane in [PaneWidth::LEAST, PaneWidth::default(), PaneWidth::MOST] {
                let frame = Frame::of(view(width), Some(pane), Drawer::Shut, None);
                assert!(frame.content >= CONTENT_LEAST, "{width} {pane:?}: {frame:?}");
                assert!(
                    frame.pane.is_some_and(|drawn| drawn >= PANE_LEAST && drawn <= pane.px()),
                    "{width} {pane:?}: {frame:?}"
                );
                assert_eq!(
                    RAIL + frame.pane.unwrap_or_default() + BORDER_WIDTH + frame.content,
                    width,
                    "the row fills the room"
                );
            }
        }
        let wide = Frame::of(view(1280.0), Some(PaneWidth::MOST), Drawer::Shut, None);
        assert_eq!(wide.pane, Some(PANE_MOST), "with room, the kept width");
    }

    #[test]
    fn a_drawer_leaves_a_target_of_the_content_beside_it_even_in_the_least_window() {
        assert!(NARROWEST.0 >= RAIL + PANE_LEAST + HIT_TARGET, "the least window holds the widest drawer's least");
        for width in [NARROWEST.0, 360.0, MOBILE_BELOW - 1.0, MOBILE_BELOW, DOCKS_FROM - 1.0] {
            for pane in [PaneWidth::LEAST, PaneWidth::MOST] {
                let frame = Frame::of(view(width), Some(pane), Drawer::Open, None);
                assert!(frame.drawer_open());
                assert!(width - RAIL - frame.pane.unwrap_or_default() >= HIT_TARGET, "{width} {pane:?}: {frame:?}");
                assert!(frame.pane.is_some_and(|drawn| drawn >= PANE_LEAST), "{width} {pane:?}: {frame:?}");
            }
        }
    }

    #[test]
    fn a_drawer_is_open_only_while_the_frame_is_folded() {
        assert!(!Frame::of(view(1280.0), Some(PaneWidth::LEAST), Drawer::Open, None).drawer_open());
        assert!(Frame::of(view(500.0), Some(PaneWidth::LEAST), Drawer::Open, None).drawer_open());
        assert!(!Frame::of(view(500.0), Some(PaneWidth::LEAST), Drawer::Shut, None).drawer_open());
    }

    fn near(got: f32, want: f32) {
        assert!((got - want).abs() < 0.01, "{got} is not {want}");
    }

    fn window(width: f32, height: f32) -> Frame {
        Frame::of(Viewport::first(Room { width, height }, Input::Pointer), Some(PaneWidth::LEAST), Drawer::Shut, None)
    }

    #[test]
    fn the_settings_card_floats_in_its_margins_and_its_list_is_its_share_of_the_window() {
        let frame = window(1280.0, 768.0);
        let card = frame.settings_card();
        near(card.x, 77.8);
        near(card.y, 20.2);
        near(card.width, 1124.4);
        near(card.height, 727.6);
        near(card.radius, 12.0);
        near(frame.settings_nav(SettingsShown::Beside).unwrap_or_default(), 307.2);
        assert_eq!(frame.settings_nav(SettingsShown::Page), None, "a folded page has no list beside it");
    }

    #[test]
    fn the_settings_card_stops_at_its_widest_and_is_centred_there() {
        let frame = window(2400.0, 900.0);
        let card = frame.settings_card();
        near(card.width, 1398.0);
        near(card.x, 501.0);
        near(card.y, 32.5);
        near(card.height, 835.0);
        near(frame.settings_nav(SettingsShown::Beside).unwrap_or_default(), 320.0);
        near(window(700.0, 800.0).settings_nav(SettingsShown::Beside).unwrap_or_default(), 252.0);
    }

    #[test]
    fn settings_are_the_whole_window_at_the_mobile_shape_and_a_card_at_the_desktop_shape() {
        let card = window(639.0, 700.0).settings_card();
        assert_eq!((card.x, card.y, card.width, card.height), (0.0, 0.0, 639.0, 700.0));
        assert_eq!(card.radius, 0.0);
        let beside = window(640.0, 700.0).settings_card();
        assert!(beside.x > 0.0 && beside.width < 640.0, "floating from the desktop shape: {beside:?}");
        near(beside.radius, 8.0);
        let room = Room { width: 700.0, height: 700.0 };
        let kept =
            Frame::of(Viewport::after(Shape::Mobile, room, Input::Pointer), Some(PaneWidth::LEAST), Drawer::Shut, None);
        let card = kept.settings_card();
        assert_eq!((card.x, card.y, card.width, card.height), (0.0, 0.0, 700.0, 700.0));
    }

    #[test]
    fn the_settings_card_margins_step_at_each_of_the_widths() {
        let steps = [
            (700.0, (14.0, 12.0)),
            (767.0, (15.34, 12.0)),
            (768.0, (30.72, 16.0)),
            (1023.0, (40.92, 16.0)),
            (1024.0, (61.44, 20.0)),
            (1439.0, (86.34, 20.0)),
            (1440.0, (115.2, 24.0)),
            (1919.0, (128.0, 24.0)),
            (1920.0, (192.0, 28.0)),
            (2559.0, (200.0, 28.0)),
            (2560.0, (307.2, 32.0)),
            (3000.0, (320.0, 32.0)),
        ];
        for (width, (across, down)) in steps {
            let (got_across, got_down) = settings_margins(width, 800.0);
            near(got_across, across);
            near(got_down, down);
        }
    }

    #[test]
    fn the_profile_preview_stands_beside_the_form_from_1024_and_under_it_below() {
        assert_eq!(window(1023.0, 800.0).profile_stand(), PreviewStand::Under);
        assert_eq!(window(1024.0, 800.0).profile_stand(), PreviewStand::Beside);
        near(PreviewStand::Under.gap(1023.0), 24.0);
        near(PreviewStand::Beside.gap(1024.0), 32.0);
        near(PreviewStand::Beside.gap(1600.0), 48.0);
        near(PreviewStand::Beside.gap(3000.0), 56.0);
        near(window(1600.0, 800.0).profile_preview_width(1248.0), 400.0);
        near(window(1024.0, 800.0).profile_preview_width(700.0), 300.0);
    }

    #[test]
    fn the_cards_corner_follows_the_window_between_8_and_12() {
        near(window(640.0, 800.0).settings_card().radius, 8.0);
        near(window(1000.0, 800.0).settings_card().radius, 10.0);
        near(window(1280.0, 800.0).settings_card().radius, 12.0);
    }

    #[test]
    fn a_settings_page_s_room_is_the_card_less_the_list_beside_it_and_its_gutters() {
        let frame = window(1280.0, 768.0);
        let card = frame.settings_card();
        let nav = frame.settings_nav(SettingsShown::Beside).unwrap_or_default();
        near(
            frame.settings_page(SettingsShown::Beside),
            card.width - nav - BORDER_WIDTH - 2.0 * SettingsShown::Beside.gutter(1280.0),
        );
        let narrow = window(NARROWEST.0, 600.0);
        assert_eq!(narrow.settings_page(SettingsShown::Page), NARROWEST.0 - 2.0 * SettingsShown::Page.gutter(0.0));
    }

    #[test]
    fn the_gutter_steps_at_each_of_the_widths_beside_the_list_and_is_16_alone() {
        for shown in [SettingsShown::List, SettingsShown::Page] {
            near(shown.gutter(2000.0), 16.0);
        }
        let steps = [
            (100.0, 16.0),
            (640.0, 19.2),
            (767.0, 23.01),
            (768.0, 30.72),
            (1023.0, 32.0),
            (1024.0, 48.0),
            (1439.0, 48.0),
            (1440.0, 64.0),
            (1919.0, 64.0),
            (1920.0, 80.0),
            (2559.0, 80.0),
            (2560.0, 96.0),
        ];
        for (width, gutter) in steps {
            near(SettingsShown::Beside.gutter(width), gutter);
        }
    }

    #[test]
    fn a_form_column_stands_at_its_most_for_the_window() {
        near(window(700.0, 800.0).settings_column(SettingsShown::Beside), 375.0);
        near(window(1280.0, 800.0).settings_column(SettingsShown::Beside), 644.0);
        near(window(1919.0, 1080.0).settings_column(SettingsShown::Beside), 733.6);
        near(window(1920.0, 1080.0).settings_column(SettingsShown::Beside), 740.0);
        near(window(400.0, 800.0).settings_column(SettingsShown::Page), 368.0);
        let kept = Frame::of(
            Viewport::after(Shape::Mobile, Room { width: 760.0, height: 800.0 }, Input::Pointer),
            Some(PaneWidth::LEAST),
            Drawer::Shut,
            None,
        );
        near(kept.settings_column(SettingsShown::Page), 664.0);
    }

    #[test]
    fn a_page_shown_alone_has_back_and_no_close_and_the_lists_back_leaves() {
        assert_eq!(
            SettingsShown::Beside.bar(),
            SettingsBar { height: SETTINGS_HEADER_HEIGHT, back: None, close: true }
        );
        assert_eq!(
            SettingsShown::Page.bar(),
            SettingsBar { height: SETTINGS_HEADER_NARROW_HEIGHT, back: Some(SettingsBack::List), close: false }
        );
        assert_eq!(
            SettingsShown::List.bar(),
            SettingsBar { height: SETTINGS_HEADER_NARROW_HEIGHT, back: Some(SettingsBack::Leave), close: false }
        );
    }

    fn members(shown: MembersShown, over: MembersOver, call: Option<usize>) -> Option<MembersAsk> {
        Some(MembersAsk { kept: Members { shown }, over, call, results: false })
    }

    #[test]
    fn the_members_column_docks_exactly_where_the_content_keeps_its_least_beside_it_else_goes_over_it() {
        let width = design::MEMBERS_WIDTH;
        let from = DOCKS_FROM + width + BORDER_WIDTH;
        let at = |room_width: f32, over| {
            Frame::of(view(room_width), Some(PaneWidth::LEAST), Drawer::Shut, members(MembersShown::Open, over, None))
        };
        let docked = at(from, MembersOver::Shut);
        assert_eq!(docked.members, Some(MembersColumn::Docked(width)));
        assert_eq!(docked.content, CONTENT_LEAST, "the content keeps exactly its least");
        assert_eq!(at(from - 1.0, MembersOver::Shut).members, None, "a pixel less: it drops out");
        assert_eq!(at(from - 1.0, MembersOver::Open).members, Some(MembersColumn::Over(width)), "over, when asked");
        assert_eq!(at(from - 1.0, MembersOver::Open).content, from - 1.0 - RAIL - PANE_LEAST - BORDER_WIDTH);
        let closed = members(MembersShown::Closed, MembersOver::Shut, None);
        assert_eq!(Frame::of(view(1280.0), Some(PaneWidth::LEAST), Drawer::Shut, closed).members, None);
        let folded = Frame::of(
            view(DOCKS_FROM - 1.0),
            Some(PaneWidth::LEAST),
            Drawer::Shut,
            members(MembersShown::Open, MembersOver::Shut, None),
        );
        assert_eq!(folded.members, None, "never docked beside a pane in a drawer");
    }

    #[test]
    fn the_results_stand_in_the_members_place_wide_and_open_wherever_the_toggle_left_it() {
        let wide = design::SEARCH_RESULTS_WIDTH;
        let from = DOCKS_FROM + wide + BORDER_WIDTH;
        let at = |room_width: f32, shown| {
            let ask = MembersAsk { results: true, ..members(shown, MembersOver::Shut, None).expect("an ask") };
            Frame::of(view(room_width), Some(PaneWidth::LEAST), Drawer::Shut, Some(ask))
        };
        let docked = at(from, MembersShown::Closed);
        assert_eq!(docked.members, Some(MembersColumn::Docked(wide)), "open though the members were closed");
        assert!(docked.results);
        assert_eq!(docked.content, CONTENT_LEAST);
        let over = at(from - 1.0, MembersShown::Open);
        assert_eq!(over.members, Some(MembersColumn::Over(wide)), "a pixel less: over the content, never dropped");
        assert!(over.results);
        assert!(!Frame::of(view(from), Some(PaneWidth::LEAST), Drawer::Shut, None).results);
    }

    #[test]
    fn in_a_call_the_members_column_drops_out_where_the_grid_would_lose_its_least_card() {
        let room = Room { width: 1000.0, height: 400.0 };
        let ask = |cards| members(MembersShown::Open, MembersOver::Shut, Some(cards));
        let none = Frame::of(Viewport::first(room, Input::Pointer), Some(PaneWidth::LEAST), Drawer::Shut, None);
        let beside = none.content - design::MEMBERS_WIDTH - BORDER_WIDTH;
        assert!(call_fits(1, beside, room.height), "one card fits beside the column");
        assert!(
            Frame::of(Viewport::first(room, Input::Pointer), Some(PaneWidth::LEAST), Drawer::Shut, ask(1))
                .members_dock()
        );
        let crowd = (1..40)
            .find(|cards| call_fits(*cards, none.content, room.height) && !call_fits(*cards, beside, room.height));
        let crowd = crowd.expect("a call that fits only without the column");
        assert!(
            !Frame::of(Viewport::first(room, Input::Pointer), Some(PaneWidth::LEAST), Drawer::Shut, ask(crowd))
                .members_dock(),
            "{crowd} cards"
        );
        let crammed =
            (1..200).find(|cards| !call_fits(*cards, none.content, room.height)).expect("a call that never fits");
        assert!(
            Frame::of(Viewport::first(room, Input::Pointer), Some(PaneWidth::LEAST), Drawer::Shut, ask(crammed))
                .members_dock(),
            "a call that scrolls either way keeps the column"
        );
    }

    #[test]
    fn a_calls_chat_docks_while_the_grid_keeps_its_least_card_beside_it_else_goes_over_it_in_the_members_place() {
        let room = Room { width: 1400.0, height: 500.0 };
        let kept = CallChat { shown: CallChatShown::Open, ..CallChat::default() };
        let ask = |cards, over| Some(CallChatAsk { kept, over, cards });
        let call = |cards| members(MembersShown::Open, MembersOver::Shut, Some(cards));
        let plain = Frame::of(Viewport::first(room, Input::Pointer), Some(PaneWidth::LEAST), Drawer::Shut, None);
        let beside = plain.content - design::CALL_CHAT_LEAST - BORDER_WIDTH;
        let docked = Frame::of(Viewport::first(room, Input::Pointer), Some(PaneWidth::LEAST), Drawer::Shut, call(1))
            .with_call_chat(room, ask(1, MembersOver::Shut));
        assert_eq!(docked.call_chat, Some(MembersColumn::Docked(design::CALL_CHAT_LEAST)));
        assert_eq!(docked.content, beside, "the call is narrowed by the column alone");
        assert_eq!(docked.members, None, "the members column gives way to it");
        let crowd = (1..60)
            .find(|cards| call_fits(*cards, plain.content, room.height) && !call_fits(*cards, beside, room.height))
            .expect("a call that fits only without the column");
        let crowded = Frame::of(Viewport::first(room, Input::Pointer), Some(PaneWidth::LEAST), Drawer::Shut, None);
        assert_eq!(crowded.with_call_chat(room, ask(crowd, MembersOver::Shut)).call_chat, None, "{crowd} cards");
        assert_eq!(
            crowded.with_call_chat(room, ask(crowd, MembersOver::Open)).call_chat,
            Some(MembersColumn::Over(design::CALL_CHAT_LEAST)),
            "over the call once its button opened it"
        );
        let narrow = Room { width: DOCKS_FROM - 1.0, height: 600.0 };
        let folded = Frame::of(Viewport::first(narrow, Input::Pointer), Some(PaneWidth::LEAST), Drawer::Shut, None);
        let over = folded.with_call_chat(narrow, ask(1, MembersOver::Open)).call_chat;
        assert_eq!(over, Some(MembersColumn::Over(design::CALL_CHAT_LEAST)), "a folded frame never docks it");
        let closed = CallChatAsk { kept: CallChat::default(), over: MembersOver::Shut, cards: 1 };
        assert_eq!(plain.with_call_chat(room, Some(closed)).call_chat, None);
    }

    fn thread_frame(content: f32, members: Option<MembersColumn>) -> Frame {
        Frame { content, members, ..Frame::of(view(1280.0), Some(PaneWidth::LEAST), Drawer::Shut, None) }
    }

    #[test]
    fn a_thread_sits_beside_the_channel_exactly_where_the_channel_keeps_its_least_else_covers_it() {
        let from = THREAD_WIDTH + BORDER_WIDTH + THREAD_CHANNEL_LEAST;
        let docked = Some(MembersColumn::Docked(design::MEMBERS_WIDTH));
        for members in [None, docked] {
            let at = |content| thread_frame(content, members).thread_column();
            let beside = at(from);
            assert!(!beside.covers && beside.channel == THREAD_CHANNEL_LEAST, "at: {beside:?}");
            assert_eq!(beside.members, members.is_some(), "the members column stays while it fits");
        }
        let whole = |content| thread_frame(content, docked).thread_column();
        let gives_up = whole(from - 1.0);
        assert!(!gives_up.covers && !gives_up.members, "just below: the members column goes: {gives_up:?}");
        assert_eq!(gives_up.channel, from - 1.0 + design::MEMBERS_WIDTH + BORDER_WIDTH - THREAD_WIDTH - BORDER_WIDTH);
        let covers = thread_frame(from - 1.0, None).thread_column();
        assert!(covers.covers && covers.channel == 0.0 && covers.width == from - 1.0, "no room for both: {covers:?}");
        let over = thread_frame(from - 1.0, Some(MembersColumn::Over(design::MEMBERS_WIDTH))).thread_column();
        assert!(over.covers, "an over column gives the channel no room back");
        assert!(thread_frame(from + 1.0, docked).thread_column().members, "above: both stay");
    }

    #[test]
    fn the_members_column_shows_unless_a_thread_took_its_place() {
        let plain = thread_frame(1000.0, Some(MembersColumn::Docked(design::MEMBERS_WIDTH)));
        assert!(plain.members_shown(None));
        assert!(plain.members_shown(Some(plain.thread_column())));
        let tight = thread_frame(THREAD_WIDTH + BORDER_WIDTH + THREAD_CHANNEL_LEAST - 1.0, plain.members);
        assert!(!tight.members_shown(Some(tight.thread_column())));
        assert!(tight.members_shown(None));
    }

    #[test]
    fn the_rail_the_pane_and_the_members_take_their_room_only_where_docked() {
        let at = |width| Frame::of(view(width), Some(PaneWidth::LEAST), Drawer::Shut, None);
        assert_eq!(at(DOCKS_FROM).rail_room(), RAIL);
        assert_eq!(at(DOCKS_FROM).pane_room(), PANE_LEAST + BORDER_WIDTH);
        assert_eq!(at(DOCKS_FROM - 1.0).rail_room(), RAIL);
        assert_eq!(at(DOCKS_FROM - 1.0).pane_room(), 0.0);
        assert_eq!(at(MOBILE_BELOW).pane_room(), 0.0);
        assert_eq!(at(MOBILE_BELOW - 1.0).rail_room(), 0.0);
        let docked = thread_frame(1000.0, Some(MembersColumn::Docked(design::MEMBERS_WIDTH)));
        assert_eq!(docked.members_room(), design::MEMBERS_WIDTH + BORDER_WIDTH);
        assert_eq!(thread_frame(1000.0, Some(MembersColumn::Over(design::MEMBERS_WIDTH))).members_room(), 0.0);
    }

    #[test]
    fn messages_keep_a_narrower_side_below_the_narrow_width_but_a_thread_and_a_call_chat_never_do() {
        use crate::Pane;
        assert_eq!(message_side(Pane::Content, MESSAGE_SIDE_NARROW_BELOW - 1.0), MESSAGE_SIDE_NARROW);
        assert_eq!(message_side(Pane::Content, MESSAGE_SIDE_NARROW_BELOW), MESSAGE_SIDE);
        assert_eq!(message_side(Pane::Content, MESSAGE_SIDE_NARROW_BELOW + 1.0), MESSAGE_SIDE);
        for pane in [Pane::Thread, Pane::CallChat] {
            assert_eq!(message_side(pane, 100.0), Space::L.px());
        }
    }

    #[test]
    fn the_call_bar_keeps_its_room_only_while_always_shown() {
        assert_eq!(bar_room(Controls::Always), Space::L.px() + STAGE_BAR_ROOM);
        assert_eq!(bar_room(Controls::WhileHovered), Space::L.px());
    }

    #[test]
    fn the_door_keeps_its_side_exactly_where_the_side_and_the_form_fit_beside_each_other() {
        assert!(!door_side_by_side(SIDE_BY_SIDE_FROM - 1.0));
        assert!(door_side_by_side(SIDE_BY_SIDE_FROM));
        assert!(door_side_by_side(SIDE_BY_SIDE_FROM + 1.0));
    }

    #[test]
    fn the_splitter_never_drags_the_content_under_its_least() {
        let frame = Frame::of(view(800.0), Some(PaneWidth::LEAST), Drawer::Shut, None);
        assert_eq!(frame.pane_most, 800.0 - RAIL - BORDER_WIDTH - CONTENT_LEAST);
        assert_eq!(Frame::of(view(2000.0), Some(PaneWidth::LEAST), Drawer::Shut, None).pane_most, PANE_MOST);
    }
}
