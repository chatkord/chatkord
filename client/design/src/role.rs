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
        /// A settings page beside its list: the raised ground in dark, the lightest in light.
        Page,
        /// The frame round the panes: the server rail.
        Chrome,
        /// What floats or is filled in: a menu, popover, tooltip, field, select, a secondary button.
        Overlay,
        /// The composer and a code block.
        Inset,
        /// A box quoting what a dialog is about, such as a link's whole address: the third background.
        Tertiary,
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
        /// An on-notice button's ground under the pointer: its white ground, thinning to the notice.
        OnNoticeHover,
        /// The same, pressed.
        OnNoticePressed,
        /// A phone's "Dismiss" on a notice bar: white words at 80 %.
        NoticeGhostText,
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
        /// An alert's words.
        ChatText,
        /// A code block's words, before any highlight.
        CodeText,
        /// A code block's ground.
        CodeBlock,
        /// A code block's edge: translucent.
        CodeBlockEdge,
        /// A table's edge and the rule under each of its rows: translucent.
        TableEdge,
        /// A table's header row.
        TableHeader,
        /// A table's first, third and every other odd row.
        TableRowOdd,
        /// A table's second and every other even row.
        TableRowEven,
        /// A Note alert's bar and title.
        AlertNote,
        /// A Tip alert's bar and title.
        AlertTip,
        /// An Important alert's bar and title.
        AlertImportant,
        /// A Warning alert's bar and title.
        AlertWarning,
        /// A Caution alert's bar and title.
        AlertCaution,
        /// The ALT badge's ground on a picture: black at 95 %.
        AltBadge,
        /// The ALT badge's letters.
        AltBadgeText,
        /// The chip with "Spoiler" on a message's covered file.
        SpoilerChip,
        /// The cover over a message's spoiler file: black at 20 % (10 % in light).
        SpoilerCover,
        /// The same under the pointer: black at 30 % (15 % in light).
        SpoilerCoverHover,
        /// The pill over a composer tile marked as a spoiler: black at 60 %.
        SpoilerPill,
        /// The same under the pointer: black at 80 %.
        SpoilerPillHover,
        /// The pill's letters.
        SpoilerPillText,
    }
}

listed! {
    /// The colours a reaction chip is painted with.
    #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
    pub enum ChipRole {
        /// Another's chip's ground.
        Fill,
        /// Its edge: none in dark.
        Edge,
        /// Its count.
        Ink,
        /// Its ground under the pointer.
        FillHover,
        /// Its edge under the pointer.
        EdgeHover,
        /// One's own chip's edge: the accent, thin in light.
        OwnEdge,
        /// Its count.
        OwnInk,
    }
}

listed! {
    /// The colours of the shell's own parts: the rail, the user panel, the call card and the "New" pill.
    #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
    pub enum ShellRole {
        /// A rail tile's ground where it has no picture, and the add and Home tiles'.
        RailItem,
        /// A folder's colour while none was chosen, and the mark showing where a drop on the rail lands.
        FolderAccent,
        /// The user panel's ground.
        PanelControl,
        /// The 1 px ring inset in the user panel's edge.
        PanelRing,
        /// A danger tooltip's ground.
        TipDangerFill,
        /// A danger tooltip's edge: the danger status at 32 %.
        TipDangerEdge,
        /// A danger tooltip's words.
        TipDangerText,
        /// A user panel button's icon at rest.
        ControlButtonText,
        /// A muted or deafened user panel button's icon.
        DangerText,
        /// A muted conversation's tile on the rail, and its tooltip's fainter words.
        TertiaryMuted,
        /// The "New" pill for an unread row out of view; a mention's is the danger status.
        NewPill,
        /// The Live pill's ground: red 220 38 38, the same in both schemes.
        LiveBadge,
        /// A voice seat's mark of what a moderator did (a mute or deafen): red 239 68 68.
        ModeratedMark,
        /// The edge under the call card, between it and the user panel's person.
        CallCardEdge,
        /// A user panel button's icon under the pointer.
        ControlButtonHoverText,
        /// Under the user panel's person while the pointer is on it or its card is open: the primary text at 3 %.
        PanelPersonHover,
        /// Under a user panel or call card button the pointer is on: its resting icon colour at 10 %.
        ControlButtonHover,
        /// Under a muted or deafened user panel button: the danger text at 10 %.
        DangerWash,
        /// The same while the pointer is on it: 20 %.
        DangerWashHover,
        /// Under a user panel button that cannot be used while the pointer is on it: the danger text at 15 %.
        DangerWashDisabledHover,
        /// Under a selected call card button while the pointer is on it: the primary text at 12 %. Selected itself is
        /// [`Surface::Pressed`] with the primary text.
        SelectedHover,
        /// A call card camera or share button at rest: the hover surface at 70 %, edged by [`Surface::Hover`] and,
        /// under the pointer, by [`Surface::Pressed`].
        MediaRest,
        /// A call card camera or share button that is on: the success colour at 15 %.
        MediaOn,
        /// The edge of one that is on: the success colour at 30 %.
        MediaOnEdge,
        /// An on one under the pointer: the success colour at 20 %.
        MediaOnHover,
        /// A key's cap in a key hint: the secondary ground in dark, near black in light.
        KeyCapGround,
        /// The letters on it: the secondary text in dark, the text on dark in light.
        KeyCapText,
        /// The connection bar's ground: a neutral, the same in both schemes.
        NagGround,
        /// The words on it.
        NagText,
        /// The quick switcher's selected row: the subtle edge's colour in dark, the hover wash in light.
        SwitcherSelected,
        /// The quick switcher's field's ground.
        SwitcherField,
        /// The ground of the glyph badge on a channel's row in the quick switcher.
        SwitcherBadge,
        /// The ground of the round button that opens the switcher at the mobile shape.
        SwitcherOpener,
        /// The ground of a phone header's round button under a pointer or a finger: the tertiary surface with a tenth of
        /// the primary text over it.
        RoundToolHover,
        /// The chosen tab of a mobile sheet, its words, glyph and the line under it: the brand's light step in dark, the
        /// brand in light.
        SheetTab,
        /// A quick action's ground in a channel's mobile sheet: the well in dark, the hover modifier in light.
        QuickAction,
        /// A category's heading in the channel list at rest: text-tertiary-muted in dark, text-primary in light.
        HeadingRest,
        /// The dimming atop a server's banner, under the header's name: black at 30 %.
        BannerShade,
        /// The shadow under the server's name over its banner: black at 90 %.
        BannerShadow,
        /// The server's name and caret once the list has scrolled over its banner: white in dark, text-primary in light.
        BannerScrolledText,
        /// The shadow under them then: black at 90 % in dark, none in light.
        BannerScrolledShadow,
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
    /// A colour of a reaction chip.
    Chip(ChipRole),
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
    /// A colour of the shell's own parts.
    Shell(ShellRole),
    /// The crown after the owner's name in the members list: the same in both schemes.
    OwnerCrown,
    /// A control on a picture that cannot be used.
    OnScrimDisabled,
    /// Under a control on a picture while the pointer is on it.
    ScrimHover,
    /// The same while pressed.
    ScrimPressed,
    /// The ground of a control floating over the picture viewer's media: black at 58 %, in both schemes.
    HudGround,
    /// Its hairline edge: white at 11 %.
    HudEdge,
    /// Its ground while the pointer is on it or it is pressed: white at 13 %.
    HudHover,
    /// Its glyph at rest: white at 72 %.
    OnHudMuted,
    /// Its glyph under the pointer: white at 92 %.
    OnHud,
    /// The ground a shared screen or a camera is drawn on: black in both schemes.
    PictureGround,
    /// The edge of a control on a picture.
    PictureEdge,
    /// The chosen radio's edge.
    RadioEdge,
    /// The picture outside the crop's frame.
    CropShade,
    /// The grab mark atop a profile's sheet, on a banner of no colour of its own.
    Notch,
    /// That mark on a light banner.
    NotchOnLight,
    /// That mark on a dark banner.
    NotchOnDark,
    /// An operator's notice bar's ground: the notice's blue, the same in both schemes.
    Notice,
    /// The button that closes an operator's notice bar, under the pointer: white at 15 %.
    NoticeCloseHover,
    /// An operator's notice bar's words and its "Learn more" ground: white in both schemes.
    OnNotice,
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
        let chips = ChipRole::ALL.into_iter().map(Role::Chip);
        let shell = ShellRole::ALL.into_iter().map(Role::Shell);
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
            .chain(chips)
            .chain(shell)
            .chain([
                Role::OwnerCrown,
                Role::Focus,
                Role::NoColour,
                Role::Speaking,
                Role::OnScrim,
                Role::OnScrimDanger,
                Role::OnScrimDisabled,
                Role::ScrimHover,
                Role::ScrimPressed,
                Role::HudGround,
                Role::HudEdge,
                Role::HudHover,
                Role::OnHudMuted,
                Role::OnHud,
                Role::PictureGround,
                Role::PictureEdge,
                Role::RadioEdge,
                Role::CropShade,
                Role::Notch,
                Role::NotchOnLight,
                Role::NotchOnDark,
                Role::Notice,
                Role::NoticeCloseHover,
                Role::OnNotice,
            ])
    }
}
