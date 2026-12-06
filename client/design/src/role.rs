//! Every colour a screen may paint, named by what it is for. A view asks for a role, never for a colour, so a
//! scheme changes every screen at once.

use crate::listed;

listed! {
    /// What things sit on, from the window's own background up to a menu over everything.
    #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
    pub enum Surface {
        /// The window and the chat.
        Base,
        /// The side pane, the settings list, a dialog's card.
        Raised,
        /// A settings page beside its list: the raised ground in dark, the lightest in light, as Fluxer's.
        Page,
        /// The frame round the panes: the server rail and the account strip.
        Chrome,
        /// What floats or is filled in: a menu, popover, tooltip, field, select, a secondary button.
        Overlay,
        /// The composer and a code block.
        Inset,
        /// A card set into a page or a sheet: a list's card in server settings, the cards of a person's mobile sheet.
        Well,
        /// A toast.
        Toast,
        /// Laid over whatever is under the pointer: translucent, so it answers on every ground.
        Hover,
        /// The same while pressed, and under a selected row.
        Pressed,
    }
}

listed! {
    /// Text and icons on a surface.
    #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
    pub enum Content {
        /// Most text and icons.
        Primary,
        /// A section's description, an inactive tab.
        Secondary,
        /// A setting's note, a dialog's description, a shortcut.
        Muted,
        /// A placeholder, a field's icon, a menu's caret.
        Tertiary,
        /// What cannot be used now.
        Disabled,
    }
}

listed! {
    /// The edges a screen draws.
    #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
    pub enum Border {
        /// A divider, and the edge of a menu, field, tooltip or secondary button: translucent.
        Subtle,
        /// A focused field's edge, an open select's.
        Focus,
        /// A dialog's edge.
        Dialog,
    }
}

listed! {
    /// The colours of the accent.
    #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
    pub enum AccentRole {
        /// A primary button, a chosen item, a checked box.
        Fill,
        /// The fill under the pointer.
        FillHover,
        /// The fill while pressed.
        FillPressed,
        /// Text and icons on any of the three fills.
        OnFill,
        /// A link, a mention, accented text on a surface.
        Text,
        /// A quiet ground in the accent: one's own reaction, a welcome.
        Tint,
        /// That ground under the pointer.
        TintHover,
    }
}

listed! {
    /// The kinds of news a screen gives.
    #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
    pub enum Status {
        /// Something went well, or is as it should be.
        Success,
        /// Something needs a look, but still works.
        Warning,
        /// Something failed, or is about to be lost.
        Danger,
        /// Something worth knowing, neither good nor bad.
        Info,
    }
}

listed! {
    /// The colours each status gives.
    #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
    pub enum StatusRole {
        /// A banner's or a badge's background.
        Fill,
        /// Text and icons on that fill.
        OnFill,
        /// The status said in text on a surface, such as a field's error.
        Text,
        /// A quiet ground for a box in that status: an invite that stopped working, a server that did not answer.
        Tint,
    }
}

listed! {
    /// The colours of a presence dot.
    #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
    pub enum PresenceRole {
        /// Signed in and about.
        Online,
        /// Away.
        Idle,
        /// Not to be disturbed.
        DoNotDisturb,
        /// Signed in nowhere, or invisible.
        Offline,
    }
}

listed! {
    /// A destructive action's button (remove, leave, stop): its fill, under the pointer and pressed, and its text.
    #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
    pub enum DestructiveRole {
        /// The button's fill.
        Fill,
        /// Its fill under the pointer.
        FillHover,
        /// Its fill while it is pressed.
        FillPressed,
        /// Its text and icon on any of the three.
        OnFill,
    }
}

listed! {
    /// The colours a button takes beyond the surfaces and the accent.
    #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
    pub enum ButtonRole {
        /// A primary button's edge.
        PrimaryEdge,
        /// That edge under the pointer and pressed.
        PrimaryEdgeHover,
        /// A secondary button's words and icon.
        SecondaryText,
        /// A secondary button's fill under the pointer and pressed.
        SecondaryFillHover,
        /// Its edge then.
        SecondaryEdgeHover,
        /// A danger button's edge.
        DangerEdge,
        /// That edge under the pointer and pressed.
        DangerEdgeHover,
        /// A ghost button's fill under the pointer: its text colour, thin.
        GhostHover,
        /// The same, pressed.
        GhostPressed,
    }
}

listed! {
    /// The colours of the form controls.
    #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
    pub enum ControlRole {
        /// A switch's track while off.
        SwitchOff,
        /// A checkbox's and a radio's edge.
        CheckEdge,
        /// A radio's fill while not chosen.
        RadioFill,
        /// A chosen radio's edge.
        RadioEdgeOn,
        /// A slider's track.
        SliderTrack,
        /// The far end of a slider's filled part, which runs from the accent.
        SliderFillEnd,
        /// A slider handle's edge.
        SliderHandleEdge,
        /// That edge under the pointer.
        SliderHandleEdgeHover,
        /// A scroll bar's thumb.
        Scroller,
        /// It under the pointer or dragged.
        ScrollerHover,
        /// A permission's deny button while chosen: the danger status over the form surface.
        TriStateDeny,
        /// A permission's allow button while chosen: the online status over the form surface.
        TriStateAllow,
        /// A menu's danger item under the pointer.
        MenuDangerHover,
    }
}

listed! {
    /// The colours of marked-up text in a message.
    #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
    pub enum MarkupRole {
        /// A mention's ground: a person, a role without a colour, a channel.
        Mention,
        /// A quote's bar.
        Quote,
        /// The line from a reply to what it answers.
        ReplySpine,
    }
}

/// One colour a screen may paint.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Role {
    /// What things sit on.
    Surface(Surface),
    /// Text and icons on a surface.
    Content(Content),
    /// An edge.
    Border(Border),
    /// A colour of the accent.
    Accent(AccentRole),
    /// A colour of a status.
    Status(Status, StatusRole),
    /// A presence dot's colour.
    Presence(PresenceRole),
    /// A destructive action's button.
    Destructive(DestructiveRole),
    /// A colour a button takes beyond the surfaces and the accent.
    Button(ButtonRole),
    /// A colour of a form control.
    Control(ControlRole),
    /// A colour of marked-up text.
    Markup(MarkupRole),
    /// The ring round what holds the keyboard's focus.
    Focus,
    /// A role with no colour of its own: its dot, its picker's start.
    NoColour,
    /// The ring round someone speaking.
    Speaking,
    /// Text and icons on a picture or its scrim.
    OnScrim,
    /// A muted or deafened mark on a picture.
    OnScrimDanger,
    /// A control on a picture that cannot be used.
    OnScrimDisabled,
    /// Under a control on a picture while the pointer is on it.
    ScrimHover,
    /// The same while pressed.
    ScrimPressed,
    /// The ground a shared screen or a camera is drawn on: black in both schemes.
    PictureGround,
    /// The edge of a control on a picture.
    PictureEdge,
    /// The chosen radio's edge: Fluxer's.
    RadioEdge,
    /// The picture outside the crop's frame: Fluxer's.
    CropShade,
    /// The grab mark atop a profile's sheet, on a banner of no colour of its own: Fluxer's.
    Notch,
    /// That mark on a light banner: Fluxer's.
    NotchOnLight,
    /// That mark on a dark banner: Fluxer's.
    NotchOnDark,
}

impl Role {
    /// Every role, once.
    pub fn all() -> impl Iterator<Item = Role> {
        let surfaces = Surface::ALL.into_iter().map(Role::Surface);
        let content = Content::ALL.into_iter().map(Role::Content);
        let borders = Border::ALL.into_iter().map(Role::Border);
        let accent = AccentRole::ALL.into_iter().map(Role::Accent);
        let status = Status::ALL
            .into_iter()
            .flat_map(|status| StatusRole::ALL.into_iter().map(move |part| Role::Status(status, part)));
        let presence = PresenceRole::ALL.into_iter().map(Role::Presence);
        let destructive = DestructiveRole::ALL.into_iter().map(Role::Destructive);
        let buttons = ButtonRole::ALL.into_iter().map(Role::Button);
        let controls = ControlRole::ALL.into_iter().map(Role::Control);
        let markup = MarkupRole::ALL.into_iter().map(Role::Markup);
        surfaces
            .chain(content)
            .chain(borders)
            .chain(accent)
            .chain(status)
            .chain(presence)
            .chain(destructive)
            .chain(buttons)
            .chain(controls)
            .chain(markup)
            .chain([
                Role::Focus,
                Role::NoColour,
                Role::Speaking,
                Role::OnScrim,
                Role::OnScrimDanger,
                Role::OnScrimDisabled,
                Role::ScrimHover,
                Role::ScrimPressed,
                Role::PictureGround,
                Role::PictureEdge,
                Role::RadioEdge,
                Role::CropShade,
                Role::Notch,
                Role::NotchOnLight,
                Role::NotchOnDark,
            ])
    }
}
