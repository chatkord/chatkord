//! How each component looks in each state, as roles. A front end resolves a role through the palette and never
//! picks a colour.

use crate::color::Rgb;
use crate::listed;
use crate::role::{
    AccentRole, Border, ButtonRole, Content, ControlRole, DestructiveRole, PresenceRole, Role, ShellRole, Status,
    StatusRole, Surface,
};
use crate::scale::{BADGE_PAD_X, BADGE_PAD_Y, BORDER_WIDTH, RING_WIDTH, Radius};

listed! {
    /// What a button is for.
    #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
    pub enum ButtonVariant {
        /// The one main action of a view, in the server's accent.
        Primary,
        /// An ordinary action, with an edge.
        Secondary,
        /// A destructive action: solid danger.
        Danger,
        /// An action with no weight of its own: a toolbar's.
        Ghost,
        /// A lesser action beside a stronger one, in muted text until a pointer is on it: a picture's Remove.
        Quiet,
        /// A glyph at the end of a field or a row, in tertiary ink until a pointer is on it: Show password, a
        /// banned member's More.
        Faint,
        /// A round glyph on a raised ground that sinks a step under the pointer or while its menu is open: a
        /// member's More.
        Chip,
        /// An action inside a line of text, in the accent's text colour, underlined under the pointer.
        Link,
        /// A destructive action's words in the danger colour, with no weight of their own: remove a notice.
        DangerText,
        /// A glyph on the scrim over a picture: a card's bar of controls, light in both schemes.
        OnScrim,
        /// An action on an operator's notice bar: white ground, the notice's own ink.
        OnNotice,
        /// A text action on an operator's notice bar: the notice's own ink, no ground but a hover's. A phone's Dismiss.
        OnNoticeText,
        /// An action with an edge on a picture's black ground, light in both schemes: a card's Stop sharing.
        OnPicture,
        /// The glyph after a message's reaction chips that adds one, in tertiary ink on no ground until the pointer
        /// or its open picker lights both.
        React,
        /// A glyph floating over the picture viewer's media on its own dark ground with a hairline edge, light in
        /// both schemes, the glyph muted until the pointer lights it: the viewer's step arrows.
        Hud,
    }
}

listed! {
    /// What a pointer, the keyboard's focus or the work in hand is doing to a control: a control the focus is on
    /// is drawn as under the pointer.
    #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
    pub enum Interaction {
        /// Neither under the pointer nor pressed.
        Idle,
        /// Under the pointer, or under the keyboard's focus.
        Hover,
        /// Pressed, by a pointer or a key.
        Pressed,
        /// Cannot be used now: drawn as at rest, dimmed whole by the front end.
        Disabled,
        /// The action is under way: it looks as it did, takes no input, and says so in its label.
        Loading,
    }
}

/// The roles a button is painted with. `None` is nothing painted there.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ButtonLook {
    /// The ground behind the label, if it has one.
    pub fill: Option<Role>,
    /// The label and its icon.
    pub text: Role,
    /// The edge round it, if it has one.
    pub border: Option<Role>,
}

/// Every button's corners.
pub const BUTTON_RADIUS: Radius = Radius::L;

/// The corners of a card or a panel on the window.
pub const CARD_RADIUS: Radius = Radius::L;
/// The corners of a person's tile in a call.
pub const TILE_RADIUS: Radius = Radius::L;
/// A menu's corners.
pub const MENU_RADIUS: Radius = Radius::L;
/// A dialog's corners.
pub const DIALOG_RADIUS: Radius = Radius::L;

const fn surface(surface: Surface) -> Option<Role> {
    Some(Role::Surface(surface))
}

/// The look of a button variant in an interaction. One that cannot be used looks as at rest; the
/// front end dims it.
pub const fn button(variant: ButtonVariant, interaction: Interaction) -> ButtonLook {
    let pressed = matches!(interaction, Interaction::Pressed);
    let hover = matches!(interaction, Interaction::Hover);
    match variant {
        ButtonVariant::Primary => {
            let (fill, edge) = match interaction {
                Interaction::Hover => (AccentRole::FillHover, ButtonRole::PrimaryEdgeHover),
                Interaction::Pressed => (AccentRole::FillPressed, ButtonRole::PrimaryEdgeHover),
                Interaction::Idle | Interaction::Loading | Interaction::Disabled => {
                    (AccentRole::Fill, ButtonRole::PrimaryEdge)
                }
            };
            ButtonLook {
                fill: Some(Role::Accent(fill)),
                text: Role::Accent(AccentRole::OnFill),
                border: Some(Role::Button(edge)),
            }
        }
        ButtonVariant::Secondary => {
            if hover || pressed {
                ButtonLook {
                    fill: Some(Role::Button(ButtonRole::SecondaryFillHover)),
                    text: Role::Button(ButtonRole::SecondaryText),
                    border: Some(Role::Button(ButtonRole::SecondaryEdgeHover)),
                }
            } else {
                ButtonLook {
                    fill: surface(Surface::Overlay),
                    text: Role::Button(ButtonRole::SecondaryText),
                    border: Some(Role::Border(Border::Subtle)),
                }
            }
        }
        ButtonVariant::Danger => {
            let (fill, edge) = match interaction {
                Interaction::Hover => (DestructiveRole::FillHover, ButtonRole::DangerEdgeHover),
                Interaction::Pressed => (DestructiveRole::FillPressed, ButtonRole::DangerEdgeHover),
                Interaction::Idle | Interaction::Loading | Interaction::Disabled => {
                    (DestructiveRole::Fill, ButtonRole::DangerEdge)
                }
            };
            ButtonLook {
                fill: Some(Role::Destructive(fill)),
                text: Role::Destructive(DestructiveRole::OnFill),
                border: Some(Role::Button(edge)),
            }
        }
        ButtonVariant::Ghost => {
            ButtonLook { fill: ghost_fill(interaction), text: Role::Content(Content::Primary), border: None }
        }
        ButtonVariant::Quiet => ButtonLook {
            fill: ghost_fill(interaction),
            text: Role::Content(if hover || pressed { Content::Primary } else { Content::Muted }),
            border: None,
        },
        ButtonVariant::Faint => ButtonLook {
            fill: ghost_fill(interaction),
            text: Role::Content(if hover || pressed { Content::Primary } else { Content::Tertiary }),
            border: None,
        },
        ButtonVariant::Chip => ButtonLook {
            fill: surface(if hover || pressed { Surface::Well } else { Surface::Raised }),
            text: Role::Content(if hover || pressed { Content::Primary } else { Content::Tertiary }),
            border: None,
        },
        ButtonVariant::React => ButtonLook {
            fill: if hover || pressed { surface(Surface::Hover) } else { None },
            text: Role::Content(if hover || pressed { Content::Primary } else { Content::Tertiary }),
            border: None,
        },
        ButtonVariant::Link => ButtonLook { fill: None, text: Role::Accent(AccentRole::Text), border: None },
        ButtonVariant::DangerText => ButtonLook {
            fill: ghost_fill(interaction),
            text: Role::Status(Status::Danger, StatusRole::Text),
            border: None,
        },
        ButtonVariant::OnScrim => ButtonLook { fill: scrim_fill(interaction), text: Role::OnScrim, border: None },
        ButtonVariant::OnPicture => {
            ButtonLook { fill: scrim_fill(interaction), text: Role::OnScrim, border: Some(Role::PictureEdge) }
        }
        ButtonVariant::Hud => ButtonLook {
            fill: Some(if hover || pressed { Role::HudHover } else { Role::HudGround }),
            text: if hover || pressed { Role::OnHud } else { Role::OnHudMuted },
            border: Some(Role::HudEdge),
        },
        ButtonVariant::OnNotice => ButtonLook {
            fill: Some(match interaction {
                Interaction::Hover => Role::Button(ButtonRole::OnNoticeHover),
                Interaction::Pressed => Role::Button(ButtonRole::OnNoticePressed),
                Interaction::Idle | Interaction::Loading | Interaction::Disabled => Role::OnNotice,
            }),
            text: Role::Notice,
            border: None,
        },
        ButtonVariant::OnNoticeText => {
            ButtonLook { fill: scrim_fill(interaction), text: Role::Button(ButtonRole::NoticeGhostText), border: None }
        }
    }
}

/// The colour of a button's icon: its look's text at rest whatever the pointer does, so only its ground answers the
/// pointer; a HUD glyph and the Add reaction smiley alone light with their text.
pub const fn button_glyph(variant: ButtonVariant, interaction: Interaction) -> Role {
    match variant {
        ButtonVariant::Hud | ButtonVariant::React => button(variant, interaction).text,
        ButtonVariant::Primary
        | ButtonVariant::Secondary
        | ButtonVariant::Danger
        | ButtonVariant::Ghost
        | ButtonVariant::Quiet
        | ButtonVariant::Faint
        | ButtonVariant::Chip
        | ButtonVariant::Link
        | ButtonVariant::DangerText
        | ButtonVariant::OnScrim
        | ButtonVariant::OnPicture
        | ButtonVariant::OnNotice
        | ButtonVariant::OnNoticeText => button(variant, Interaction::Idle).text,
    }
}

/// The fill a ghost or quiet button takes: none at rest, its text colour thin under the pointer.
const fn ghost_fill(interaction: Interaction) -> Option<Role> {
    match interaction {
        Interaction::Hover => Some(Role::Button(ButtonRole::GhostHover)),
        Interaction::Pressed => Some(Role::Button(ButtonRole::GhostPressed)),
        Interaction::Idle | Interaction::Loading | Interaction::Disabled => None,
    }
}

/// The fill a button on a picture takes: none at rest, white thin under the pointer.
const fn scrim_fill(interaction: Interaction) -> Option<Role> {
    match interaction {
        Interaction::Hover => Some(Role::ScrimHover),
        Interaction::Pressed => Some(Role::ScrimPressed),
        Interaction::Idle | Interaction::Loading | Interaction::Disabled => None,
    }
}

listed! {
    /// What a text field is doing.
    #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
    pub enum InputState {
        /// Neither under the pointer nor focused.
        Idle,
        /// Under the pointer.
        Hover,
        /// Where the keyboard's typing goes.
        Focused,
        /// Cannot be typed in now.
        Disabled,
    }
}

/// The roles a text field is painted with, and how thick its edge is.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct InputLook {
    /// The ground the text is typed on.
    pub fill: Role,
    /// What is typed.
    pub text: Role,
    /// The hint shown while it is empty.
    pub placeholder: Role,
    /// The edge round it.
    pub border: Role,
    /// How thick that edge is, in logical pixels.
    pub border_width: f32,
}

/// Every text field's corners.
pub const INPUT_RADIUS: Radius = Radius::L;

/// A search field's corners.
pub const SEARCH_RADIUS: Radius = Radius::L;

/// The roles the text an input method is composing is drawn with, over the focused field it goes into.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PreeditLook {
    /// The ground behind the composed text.
    pub fill: Role,
    /// The composed text.
    pub text: Role,
    /// How thick its underline is, in logical pixels.
    pub underline_width: f32,
}

/// The focused field's own fill and text, underlined as every system marks composing text; the clause being
/// converted is drawn in the selection colour.
pub const fn preedit() -> PreeditLook {
    let field = input(InputState::Focused, false);
    PreeditLook { fill: field.fill, text: field.text, underline_width: RING_WIDTH }
}

/// The look of a text field: edge, which turns stronger with focus and danger's with a fault; never thicker.
/// One that cannot be typed in looks as at rest; the front end dims it.
pub const fn input(state: InputState, invalid: bool) -> InputLook {
    let border = match (state, invalid) {
        (InputState::Disabled, _) => Role::Border(Border::Subtle),
        (_, true) => Role::Status(Status::Danger, StatusRole::Fill),
        (InputState::Focused, false) => Role::Border(Border::Focus),
        (InputState::Idle | InputState::Hover, false) => Role::Border(Border::Subtle),
    };
    InputLook {
        fill: Role::Surface(Surface::Overlay),
        text: Role::Content(Content::Primary),
        placeholder: Role::Content(Content::Tertiary),
        border,
        border_width: BORDER_WIDTH,
    }
}

/// The roles a list row is painted with.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RowLook {
    /// The ground behind the row, if it has one.
    pub fill: Option<Role>,
    /// Its words and icons.
    pub text: Role,
    /// The row is set in the strong weight: a selected row is told by weight as well as by its fill.
    pub strong: bool,
}

/// Every row's corners.
pub const ROW_RADIUS: Radius = Radius::M;

listed! {
    /// A pill among pills: one choice of a few, or one page of a few.
    #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
    pub enum PillKind {
        /// A segmented tab on a track: the chosen one raised in the primary text, the others in the secondary.
        Choice,
        /// In a page list: the current one on the pressed surface, never strong.
        Page,
        /// On a track of what to do to something, the choice that takes it away: chosen, on the danger tint in the
        /// danger text.
        Denied,
        /// On that track, the choice that leaves it as it is: chosen, raised in the inset surface in ordinary text.
        Kept,
        /// On that track, the choice that gives it: chosen, on the success tint in the success text.
        Allowed,
    }
}

/// The look of a pill, chosen (or current) or not, in an interaction. One not chosen is quiet until the pointer is
/// on it; a chosen one is told by weight as well as by its fill, but for a list's current page, by its fill alone.
pub const fn pill(kind: PillKind, chosen: bool, interaction: Interaction) -> RowLook {
    let quiet = Role::Content(Content::Muted);
    let primary = Role::Content(Content::Primary);
    match (kind, chosen, interaction) {
        (_, _, Interaction::Disabled) => RowLook { fill: None, text: Role::Content(Content::Disabled), strong: chosen },
        // A segmented tab: the chosen one raised in the primary text, the others in the secondary until
        // pressed, never filled under the pointer, every one at the tab's own weight.
        (PillKind::Choice, true, _) => RowLook { fill: surface(Surface::Raised), text: primary, strong: true },
        (PillKind::Choice, false, Interaction::Pressed) => RowLook { fill: None, text: primary, strong: true },
        (PillKind::Choice, false, _) => RowLook { fill: None, text: Role::Content(Content::Secondary), strong: true },
        (PillKind::Page, true, _) => RowLook { fill: surface(Surface::Pressed), text: primary, strong: false },
        (PillKind::Denied, true, Interaction::Idle | Interaction::Loading) => RowLook {
            fill: Some(Role::Status(Status::Danger, StatusRole::Tint)),
            text: Role::Status(Status::Danger, StatusRole::Text),
            strong: true,
        },
        (PillKind::Kept, true, Interaction::Idle | Interaction::Loading) => {
            RowLook { fill: surface(Surface::Inset), text: primary, strong: true }
        }
        (PillKind::Allowed, true, Interaction::Idle | Interaction::Loading) => RowLook {
            fill: Some(Role::Status(Status::Success, StatusRole::Tint)),
            text: Role::Status(Status::Success, StatusRole::Text),
            strong: true,
        },
        // Under the pointer or the keyboard's focus a chosen one answers too.
        (PillKind::Kept, true, Interaction::Hover) => {
            RowLook { fill: surface(Surface::Hover), text: primary, strong: true }
        }
        (PillKind::Denied, true, Interaction::Hover) => RowLook {
            fill: surface(Surface::Hover),
            text: Role::Status(Status::Danger, StatusRole::Text),
            strong: true,
        },
        (PillKind::Allowed, true, Interaction::Hover) => RowLook {
            fill: surface(Surface::Hover),
            text: Role::Status(Status::Success, StatusRole::Text),
            strong: true,
        },
        (_, true, Interaction::Pressed) => RowLook { fill: surface(Surface::Pressed), text: primary, strong: true },
        (_, false, Interaction::Idle | Interaction::Loading) => RowLook { fill: None, text: quiet, strong: false },
        (_, false, Interaction::Hover) => RowLook { fill: surface(Surface::Hover), text: primary, strong: false },
        (_, false, Interaction::Pressed) => RowLook { fill: surface(Surface::Pressed), text: primary, strong: false },
    }
}

/// The roles a switch is painted with: the track it runs along and the knob on it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SwitchLook {
    /// The track the knob runs along.
    pub track: Role,
    /// The knob.
    pub knob: Role,
}

/// A switch, on or off: the accent's fill when on, grey when off, the knob white on both.
pub const fn switch(on: bool, interaction: Interaction) -> SwitchLook {
    let hovered = matches!(interaction, Interaction::Hover | Interaction::Pressed);
    let track = match (on, hovered) {
        (true, false) => Role::Accent(AccentRole::Fill),
        (true, true) => Role::Accent(AccentRole::FillHover),
        (false, _) => Role::Control(ControlRole::SwitchOff),
    };
    SwitchLook { track, knob: Role::Accent(AccentRole::OnFill) }
}

/// The roles a slider is painted with: its rail up to the handle, the rest of it, and the handle.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SliderLook {
    /// The rail from the start up to the handle: how much is set.
    pub filled: Role,
    /// Where the filled part's gradient ends.
    pub filled_end: Role,
    /// The rail past the handle.
    pub rest: Role,
    /// The handle.
    pub handle: Role,
    /// The handle's edge.
    pub edge: Role,
}

/// A slider: a gradient from the accent up to its white handle, track past it.
pub const fn slider(interaction: Interaction) -> SliderLook {
    let edge = match interaction {
        Interaction::Hover | Interaction::Pressed => ControlRole::SliderHandleEdgeHover,
        Interaction::Idle | Interaction::Loading | Interaction::Disabled => ControlRole::SliderHandleEdge,
    };
    SliderLook {
        filled: Role::Accent(AccentRole::Fill),
        filled_end: Role::Control(ControlRole::SliderFillEnd),
        rest: Role::Control(ControlRole::SliderTrack),
        handle: Role::OnScrim,
        edge: Role::Control(edge),
    }
}

/// The roles a card that is chosen by a press is painted with (a source in our own picker).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CardLook {
    /// The card's ground.
    pub fill: Role,
    /// Its edge.
    pub edge: Role,
    /// How thick that edge is, in logical pixels.
    pub edge_width: f32,
}

/// A card chosen by a press: on the raised surface with the subtle edge, the pointer's fills and the focus edge under
/// it; selected, on the selected fill (a selected row's) in the accent's edge.
pub const fn source_card(selected: bool, interaction: Interaction) -> CardLook {
    let fill = match (selected, interaction) {
        (_, Interaction::Pressed) | (true, Interaction::Hover) => Surface::Pressed,
        (true, _) | (false, Interaction::Hover) => Surface::Hover,
        (false, Interaction::Idle | Interaction::Disabled | Interaction::Loading) => Surface::Raised,
    };
    let (edge, edge_width) = match (selected, interaction) {
        (true, _) => (Role::Accent(AccentRole::Fill), RING_WIDTH),
        (false, Interaction::Hover | Interaction::Pressed) => (Role::Border(Border::Focus), BORDER_WIDTH),
        (false, Interaction::Idle | Interaction::Disabled | Interaction::Loading) => {
            (Role::Border(Border::Subtle), BORDER_WIDTH)
        }
    };
    CardLook { fill: Role::Surface(fill), edge, edge_width }
}

/// The look of a row, selected or not, in an interaction.
/// A selected row is filled with the hover colour, so under the pointer it takes the pressed one.
pub const fn row(selected: bool, interaction: Interaction) -> RowLook {
    let primary = Role::Content(Content::Primary);
    match (selected, interaction) {
        (_, Interaction::Disabled) => RowLook { fill: None, text: Role::Content(Content::Disabled), strong: false },
        (false, Interaction::Idle | Interaction::Loading) => RowLook { fill: None, text: primary, strong: false },
        (true, Interaction::Idle | Interaction::Loading) => {
            RowLook { fill: surface(Surface::Hover), text: primary, strong: true }
        }
        (false, Interaction::Hover) => RowLook { fill: surface(Surface::Hover), text: primary, strong: false },
        (true, Interaction::Hover) | (_, Interaction::Pressed) => {
            RowLook { fill: surface(Surface::Pressed), text: primary, strong: selected }
        }
    }
}

/// A row whose action removes or leaves something (a menu's Leave): its name in the danger colour, on the danger's own
/// hover fill under the pointer, as menu.
pub const fn danger_row(interaction: Interaction) -> RowLook {
    let text = Role::Status(Status::Danger, StatusRole::Text);
    match interaction {
        Interaction::Disabled => row(false, interaction),
        Interaction::Idle | Interaction::Loading => RowLook { fill: None, text, strong: false },
        Interaction::Hover | Interaction::Pressed => {
            RowLook { fill: Some(Role::Control(ControlRole::MenuDangerHover)), text, strong: false }
        }
    }
}

/// The choice of a menu that is taken: on the accent's tint, its weight the others', under the pointer as any row.
pub const fn chosen_row(interaction: Interaction) -> RowLook {
    match interaction {
        Interaction::Idle | Interaction::Loading => {
            RowLook { fill: Some(Role::Accent(AccentRole::Tint)), text: Role::Content(Content::Primary), strong: false }
        }
        Interaction::Hover | Interaction::Pressed | Interaction::Disabled => row(false, interaction),
    }
}

/// A row of a tab's own list (roles, overrides): quiet until the pointer is on it, and while chosen filled with the
/// accent, its name on the fill.
pub const fn filled_row(selected: bool, interaction: Interaction) -> RowLook {
    match (selected, interaction) {
        (true, Interaction::Idle | Interaction::Loading) => {
            RowLook { fill: Some(Role::Accent(AccentRole::Fill)), text: Role::Accent(AccentRole::OnFill), strong: true }
        }
        (true, Interaction::Hover) => RowLook {
            fill: Some(Role::Accent(AccentRole::FillHover)),
            text: Role::Accent(AccentRole::OnFill),
            strong: true,
        },
        (true, Interaction::Pressed) => RowLook {
            fill: Some(Role::Accent(AccentRole::FillPressed)),
            text: Role::Accent(AccentRole::OnFill),
            strong: true,
        },
        _ => quiet_row(selected, interaction),
    }
}

/// A row that only answers a press: no fill in any state, its words as they were set.
pub const fn bare_row(_: Interaction) -> RowLook {
    RowLook { fill: None, text: Role::Content(Content::Primary), strong: false }
}

/// A row of the side pane: not selected, its name is quiet until the pointer is on it.
pub const fn quiet_row(selected: bool, interaction: Interaction) -> RowLook {
    match (selected, interaction) {
        (false, Interaction::Idle | Interaction::Loading) => {
            RowLook { fill: None, text: Role::Content(Content::Muted), strong: false }
        }
        _ => row(selected, interaction),
    }
}

listed! {
    /// What a person in a call, or the call itself, is doing: each is a word on its badge, so none is told by colour alone.
    #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
    pub enum Presence {
        /// In the call, not speaking.
        Online,
        /// Speaking now.
        Speaking,
        /// Their microphone is off.
        Muted,
        /// They hear nothing, and their microphone is off.
        Deafened,
        /// An administrator muted them for everyone.
        MutedByAdmin,
        /// The call is being joined.
        Connecting,
        /// The call could not be joined, or was lost.
        Failed,
        /// Sharing a screen.
        Live,
        /// The call was lost and is being joined again.
        Reconnecting,
    }
}

/// What a badge is painted with: a colour behind its word, set in [`crate::TypeStyle::Badge`] on a pill of the full radius.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BadgeLook {
    /// The badge's ground.
    pub fill: Role,
    /// Its word.
    pub text: Role,
    /// The room each side of its word.
    pub pad_x: f32,
    /// The room above and below it.
    pub pad_y: f32,
}

/// The look of a badge saying `presence`, in the colour of its kind of news.
pub const fn badge(presence: Presence) -> BadgeLook {
    let status = match presence {
        Presence::Online | Presence::Speaking => Status::Success,
        Presence::Connecting | Presence::Muted => Status::Info,
        Presence::Reconnecting | Presence::Deafened => Status::Warning,
        Presence::Failed | Presence::MutedByAdmin => Status::Danger,
        // Live pill is its own red, not the status colour.
        Presence::Live => {
            return BadgeLook {
                fill: Role::Shell(ShellRole::LiveBadge),
                text: Role::Status(Status::Danger, StatusRole::OnFill),
                pad_x: BADGE_PAD_X,
                pad_y: BADGE_PAD_Y,
            };
        }
    };
    BadgeLook {
        fill: Role::Status(status, StatusRole::Fill),
        text: Role::Status(status, StatusRole::OnFill),
        pad_x: BADGE_PAD_X,
        pad_y: BADGE_PAD_Y,
    }
}

listed! {
    /// A person's status as the dot beside their picture marks it: each by its shape as well as its colour.
    #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
    pub enum StatusMark {
        /// Signed in and about: a whole dot.
        Online,
        /// Idle: a crescent, its top left cut.
        Idle,
        /// Not to be disturbed: a bar across it.
        DoNotDisturb,
        /// Signed in on no device: a whole dot in the offline grey.
        Offline,
        /// The account's own invisible choice: a ring with nothing in it.
        Hollow,
    }
}

/// What is cut from a status dot, in the colour of the ground it stands on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StatusCut {
    /// Nothing.
    Whole,
    /// A disc at its top left, [`crate::AWAY_NOTCH_SHARE`] of the dot wide.
    Notch,
    /// A bar across its middle, [`crate::DO_NOT_DISTURB_BAR_SHARE`] of the dot.
    Bar,
    /// All inside its ring, [`RING_WIDTH`] wide.
    Hollow,
}

/// The roles a status dot is painted with: its colour and what is cut from it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct StatusLook {
    /// The dot, or its ring where it is hollow.
    pub fill: Role,
    /// What is cut from it.
    pub cut: StatusCut,
}

/// The look of the dot that marks `mark`.
pub const fn status_mark(mark: StatusMark) -> StatusLook {
    let (presence, cut) = match mark {
        StatusMark::Online => (PresenceRole::Online, StatusCut::Whole),
        StatusMark::Idle => (PresenceRole::Idle, StatusCut::Notch),
        StatusMark::DoNotDisturb => (PresenceRole::DoNotDisturb, StatusCut::Bar),
        StatusMark::Offline => (PresenceRole::Offline, StatusCut::Whole),
        StatusMark::Hollow => (PresenceRole::Offline, StatusCut::Hollow),
    };
    StatusLook { fill: Role::Presence(presence), cut }
}

/// The roles a picture of someone with no colour known is painted with: an app, a former member.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct AvatarLook {
    /// The disc.
    pub fill: Role,
    /// The initials on it.
    pub text: Role,
}

/// A picture with no colour known: grey with white initials.
pub const fn plain_avatar() -> AvatarLook {
    AvatarLook { fill: Role::NoColour, text: Role::OnScrim }
}

/// What a round control in a call stands for. The icon says how things are now, the colour what kind of control it is.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum CallControl {
    /// A control as it is: a microphone that is on.
    Rest,
    /// A control whose last use failed: as at rest, with a badge in the danger colour ([`fault_badge`]) until it is
    /// pressed or works again.
    Failed,
    /// Muted or deafened: a red tint.
    Off,
    /// Sharing: the accent's tint.
    Live,
    /// Leave in the call bar: solid red.
    Leave,
}

impl CallControl {
    /// Every control.
    pub const ALL: [CallControl; 5] =
        [CallControl::Rest, CallControl::Failed, CallControl::Off, CallControl::Live, CallControl::Leave];
}

/// The roles a round call control is painted with.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CallLook {
    /// The control's ground.
    pub fill: Role,
    /// Its icon.
    pub icon: Role,
}

/// The look of a call control in an interaction: under the pointer or pressed, the neutral surface above its own and
/// the same icon colour, which the contract keeps readable on both; the solid Leave deepens instead.
pub const fn call_button(control: CallControl, interaction: Interaction) -> CallLook {
    if matches!(interaction, Interaction::Disabled | Interaction::Loading) {
        return CallLook { fill: Role::Surface(Surface::Hover), icon: Role::Content(Content::Disabled) };
    }
    let touched = matches!(interaction, Interaction::Hover | Interaction::Pressed);
    match (control, touched) {
        (CallControl::Rest | CallControl::Failed, false) => {
            CallLook { fill: Role::Surface(Surface::Hover), icon: Role::Content(Content::Primary) }
        }
        (CallControl::Rest | CallControl::Failed, true) => {
            CallLook { fill: Role::Surface(Surface::Pressed), icon: Role::Content(Content::Primary) }
        }
        (CallControl::Off, false) => CallLook {
            fill: Role::Status(Status::Danger, StatusRole::Tint),
            icon: Role::Status(Status::Danger, StatusRole::Text),
        },
        (CallControl::Off, true) => {
            CallLook { fill: Role::Surface(Surface::Pressed), icon: Role::Status(Status::Danger, StatusRole::Text) }
        }
        (CallControl::Live, false) => {
            CallLook { fill: Role::Accent(AccentRole::Tint), icon: Role::Accent(AccentRole::Text) }
        }
        (CallControl::Live, true) => {
            CallLook { fill: Role::Surface(Surface::Pressed), icon: Role::Accent(AccentRole::Text) }
        }
        (CallControl::Leave, false) => CallLook {
            fill: Role::Destructive(DestructiveRole::Fill),
            icon: Role::Destructive(DestructiveRole::OnFill),
        },
        (CallControl::Leave, true) => CallLook {
            fill: Role::Destructive(DestructiveRole::FillHover),
            icon: Role::Destructive(DestructiveRole::OnFill),
        },
    }
}

/// The badge on a control that failed: the danger colour behind its mark.
pub const fn fault_badge() -> CallLook {
    CallLook {
        fill: Role::Status(Status::Danger, StatusRole::Fill),
        icon: Role::Status(Status::Danger, StatusRole::OnFill),
    }
}

/// The edge round a notice of a kind.
pub const fn notice_edge(status: Status) -> Role {
    Role::Status(status, StatusRole::Fill)
}

/// Every rail item's corners, and a server's picture's: a rounded square, where a person is a circle.
pub const RAIL_RADIUS: Radius = Radius::Xxl;

/// The grab mark atop a profile's sheet, over a banner picture whose colour is `banner` or over a banner with none:
/// black on a colour more than half as luminous as white, white on a darker one..
pub fn notch(banner: Option<Rgb>) -> Role {
    match banner {
        Some(colour) if colour.luminance() > 0.5 => Role::NotchOnLight,
        Some(_) => Role::NotchOnDark,
        None => Role::Notch,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_sheets_notch_is_dark_on_a_light_banner_and_light_on_a_dark_one() {
        assert_eq!(notch(None), Role::Notch);
        assert_eq!(notch(Some(Rgb::hex(0xFFFF00))), Role::NotchOnLight);
        assert_eq!(notch(Some(Rgb::hex(0x5865F2))), Role::NotchOnDark);
        assert_eq!(notch(Some(Rgb::hex(0xBCBCBC))), Role::NotchOnLight);
        assert_eq!(notch(Some(Rgb::hex(0xBABABA))), Role::NotchOnDark);
    }
}
