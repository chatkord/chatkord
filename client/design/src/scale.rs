//! Sizes and times, in logical pixels and durations: the host multiplies by the window's scale
//! factor, so a token means the same size on every screen.

use crate::color::{Rgb, Rgba};
use crate::listed;
use crate::role::Surface;
use crate::scheme::Scheme;

/// The most lines the composer grows to before it scrolls.
pub const COMPOSER_ROWS: u16 = 8;
/// The most faces a rail tooltip's voice row shows before it counts the rest.
pub const RAIL_TIP_FACES: usize = 3;
/// The most faces a folded category's row, or a joined channel's under it, shows before it counts the rest.
pub const FOLDED_FACES: usize = 5;
/// The most lines of a bio a person's card shows; the rest is the profile's.
pub const PERSON_CARD_BIO_LINES: u16 = 5;
/// A dashed edge's dash and the gap after it, as the rail's add tile draws them: an add button's edge.
pub const DASH: [f32; 2] = [4.0, 3.0];
/// The narrowest screen every screen fits, inside the frame the system draws, in logical pixels before the zoom:
/// GNOME's least for an adaptive app, and a phone's.
pub const NARROWEST: (f32, f32) = (360.0, 294.0);
/// A released desktop window's least, desktop app's: wider than the mobile shape begins, so it never turns.
pub const DESKTOP_LEAST: (f32, f32) = (800.0, 600.0);
/// The window's least: a test build's narrows to [`NARROWEST`] so the mobile shape can be drawn and driven.
pub const WINDOW_LEAST: (f32, f32) = if cfg!(debug_assertions) { NARROWEST } else { DESKTOP_LEAST };

/// Room kept round a part a reference image checks, in logical pixels, so the part's edge and its shadow are in the
/// picture.
pub const REF_MARGIN: f32 = 8.0;
/// Room kept round a layer's reference image: none, since its shadow falls on whatever window is behind it, and a
/// picture that held that would be redrawn by a change to the window.
pub const LAYER_MARGIN: f32 = 0.0;

/// The colour picker's area of saturation and brightness.
pub const COLOUR_PICKER_AREA: (f32, f32) = (240.0, 150.0);

/// A person's picture wherever it carries their status dot (the members column, a conversation's row, the account
/// bar): one size, so the picture, the dot and its place on it are the same on every one.
pub const PRESENCE_PICTURE: AvatarSize = AvatarSize::M;
/// The bar across a do not disturb dot, its width and height as shares of the dot's width, in its middle.
pub const DO_NOT_DISTURB_BAR_SHARE: (f32, f32) = (0.6, 0.2);

/// A person's tile in the strip under a watched screen.
pub const STRIP_TILE: (f32, f32) = (132.0, 76.0);
/// The floating card that keeps a pinned screen playing while its call is out of view.
pub const FLOAT_CARD: (f32, f32) = (320.0, 180.0);
/// A watched screen's own window, at its least: as small as a corner of the display while still a picture.
pub const POP_OUT_LEAST: (f32, f32) = (160.0, 90.0);
/// That window as it opens, at its largest: a quarter of the display's width, never past this.
pub const POP_OUT_MOST: (f32, f32) = (960.0, 540.0);

/// A watched screen's own window as it opens on a display `display` wide: a quarter of it, within
/// [`POP_OUT_LEAST`] and [`POP_OUT_MOST`], at the picture's 16:9.
pub fn pop_out_size(display: f32) -> (f32, f32) {
    let width = (display / 4.0).clamp(POP_OUT_LEAST.0, POP_OUT_MOST.0);
    (width, width * POP_OUT_MOST.1 / POP_OUT_MOST.0)
}

/// The sizes a server's letters are set at on a 48 picture, by how many there are: one or two at 18, then 16, 14, 12
/// and, from six, 10.
const ACRONYM_SIZES: [f32; 6] = [18.0, 18.0, 16.0, 14.0, 12.0, 10.0];

/// The size a server's letters are set at, as a share of its picture's side, by how many letters there are.
pub fn acronym_share(letters: usize) -> f32 {
    let at = letters.clamp(1, ACRONYM_SIZES.len()) - 1;
    ACRONYM_SIZES.get(at).map_or(ACRONYM_SIZES[0], |size| size / 48.0)
}

/// How much of the size `nominal` (a share of the side, [`acronym_share`]'s) the letters are shrunk to fit the picture,
/// when they are `width` wide at that size, as a share of the side: step down to the largest listed size that
/// fits, and only past the smallest, a scale to fit exactly. At most 1.
pub fn acronym_fit(nominal: f32, width: f32) -> f32 {
    if width <= 0.0 || nominal <= 0.0 {
        return 1.0;
    }
    let most = ACRONYM_FIT_SHARE * nominal / width;
    if nominal <= most {
        return 1.0;
    }
    let stepped = ACRONYM_SIZES.iter().map(|size| size / 48.0).find(|&size| size < nominal && size <= most);
    stepped.unwrap_or(most) / nominal
}

/// A card's corners in the picker.
pub const SOURCE_CARD_RADIUS: Radius = Radius::L;
/// The corners of the picture in a picker's card.
pub const SOURCE_STILL_RADIUS: Radius = Radius::M;
/// The corners of that icon.
pub const SOURCE_ICON_RADIUS: Radius = Radius::S;

listed! {
    /// How big an icon is drawn.
    #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
    pub enum IconSize {
        /// The glyph inside a mark on a picture: the rail's call mark.
        Mark,
        /// The alert circle before a refusal under a field.
        Field,
        /// The glyph before a line of a popover, in one column, and a search field's clear.
        Line,
        /// An icon beside a line of text, and a small glyph button's: a reply's close, a row's remove.
        S,
        /// The call bar's controls, and a password's reveal.
        Bar,
        /// A button's icon beside its label, and a message's tools.
        M,
        /// A composer button's glyph.
        Composer,
        /// The mark on a card or a notice, and a header's glyph button: a call's end, a server not answering.
        L,
    }
}

impl IconSize {
    /// The icon's side, in logical pixels.
    pub const fn px(self) -> f32 {
        match self {
            IconSize::Mark => 11.0,
            IconSize::Field => 12.0,
            IconSize::Line => 14.0,
            IconSize::S => 16.0,
            IconSize::Bar => 18.0,
            IconSize::M => 20.0,
            IconSize::Composer => 22.0,
            IconSize::L => 24.0,
        }
    }
}

listed! {
    /// How wide a dialog is, three: a question, a form, a wide editor.
    #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
    pub enum DialogWidth {
        /// A question or a short form: 440.
        Small,
        /// A form with a picture or a list: 600.
        Medium,
        /// An editor: 800.
        Large,
    }
}

impl DialogWidth {
    /// Its width, in logical pixels.
    pub const fn px(self) -> f32 {
        match self {
            Self::Small => 440.0,
            Self::Medium => 600.0,
            Self::Large => 800.0,
        }
    }

    /// The least its panel is tall: a small one 200 only with a footer of buttons, the others 400.
    pub const fn least_height(self, footed: bool) -> f32 {
        match self {
            Self::Small if footed => 200.0,
            Self::Small => 0.0,
            Self::Medium | Self::Large => 400.0,
        }
    }
}

listed! {
    /// How big a person's or a server's picture is.
    #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
    pub enum AvatarSize {
        /// A member's dot beside a name in a narrow list of overrides.
        Dot,
        /// A person beside a quoted line: a reply's author, who added a server's emoji.
        Mark,
        /// A person listed under a voice channel.
        Xs,
        /// A small picture beside a line of text.
        S,
        /// A person on a list's row (a server's members).
        Row,
        /// A step above a row's.
        M,
        /// A server's picture on the rail.
        Rail,
        /// The author of a run of messages, beside its first.
        Author,
        /// A server's picture on a panel about it.
        L,
        /// A person's own picture on their profile, beside their colour; a server's on Overview and in its set-up.
        Profile,
        /// A person on a tile in a call, and alone on it.
        Tile,
        /// A server's icon as its Overview previews it, round.
        Brand,
        /// A person alone in a call, on their tile.
        Alone,
    }
}

impl AvatarSize {
    /// The picture's side, in logical pixels.
    pub const fn px(self) -> f32 {
        match self {
            AvatarSize::Dot => 12.0,
            AvatarSize::Mark => 16.0,
            AvatarSize::Xs => 20.0,
            AvatarSize::S => 24.0,
            AvatarSize::Row => 28.0,
            AvatarSize::M => 32.0,
            AvatarSize::Author => 40.0,
            AvatarSize::Rail => 44.0,
            AvatarSize::L => 48.0,
            AvatarSize::Profile => 56.0,
            AvatarSize::Tile => 72.0,
            AvatarSize::Brand => 80.0,
            AvatarSize::Alone => 104.0,
        }
    }

    /// The type its initials are set in: the largest that sits well inside the picture.
    pub const fn initials(self) -> TypeStyle {
        match self {
            AvatarSize::Dot => TypeStyle::Pip,
            AvatarSize::Mark | AvatarSize::Xs | AvatarSize::S => TypeStyle::Caption,
            AvatarSize::Row | AvatarSize::M => TypeStyle::SmallStrong,
            AvatarSize::Author => TypeStyle::Title,
            AvatarSize::Rail | AvatarSize::L => TypeStyle::Title,
            AvatarSize::Profile => TypeStyle::Heading,
            AvatarSize::Tile => TypeStyle::Display,
            AvatarSize::Brand => TypeStyle::ProfileInitials,
            AvatarSize::Alone => TypeStyle::DisplayLarge,
        }
    }

    /// Where a status dot sits on this picture, from table of its picture sizes; a size it has no row for takes
    /// the next smaller row's.
    pub const fn presence(self) -> DotPlace {
        let (dot, cut, inset) = match self {
            AvatarSize::Dot | AvatarSize::Mark => (10.0, 5.0, 3.0),
            AvatarSize::Xs => (10.0, 6.0, 3.0),
            AvatarSize::S | AvatarSize::Row => (10.0, 7.0, 4.0),
            AvatarSize::M => (10.0, 8.0, 5.0),
            AvatarSize::Author => (12.0, 9.0, 6.0),
            AvatarSize::Rail | AvatarSize::L => (14.0, 10.0, 6.0),
            AvatarSize::Profile | AvatarSize::Tile => (16.0, 11.0, 7.0),
            AvatarSize::Brand | AvatarSize::Alone => (16.0, 11.2, 12.0),
        };
        DotPlace { dot, cut, inset }
    }
}

/// A status dot's place on a picture: it and the cut round it in the colour of the ground are both centred `inset` in
/// from the picture's lower right corner.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DotPlace {
    /// The dot's side.
    pub dot: f32,
    /// The radius of the cut round the dot.
    pub cut: f32,
    /// How far the common centre is in from the picture's right and bottom edges.
    pub inset: f32,
}

/// A ring that glows: its width, and a halo of its own colour at `alpha` blurred over `blur`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Glow {
    /// The ring's width, in logical pixels.
    pub width: f32,
    /// How far its halo spreads, in logical pixels.
    pub blur: f32,
    /// How strong its halo is: 0 is none, 255 the ring's own colour.
    pub alpha: u8,
}

/// Round someone who is speaking.
pub const SPEAKING_GLOW: Glow = Glow { width: 3.0, blur: 18.0, alpha: 115 };

/// A line graph over time: its plot, its line's width, the scale's column at the plot's right, and the row of marks
/// under it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Trace {
    /// The plot's height, in logical pixels; it takes the width the scale's column leaves.
    pub plot: f32,
    /// The line's width, in logical pixels.
    pub stroke: f32,
    /// The scale's column at the plot's right, its numbers inset by [`Space::S`] less [`Space::Xxs`].
    pub scale: f32,
    /// The marks' row under the plot, the gap above it included.
    pub marks: f32,
}

/// The round trip of the last minutes, in the connection popover, as the canvas draws it: a 64 px plot, a
/// 1.5 px line, a 36 px scale and a 20 px row of minutes.
pub const ROUND_TRIP_TRACE: Trace = Trace { plot: 64.0, stroke: 1.5, scale: 36.0, marks: 20.0 };

listed! {
    /// Gaps and padding.
    #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
    pub enum Space {
        /// The smallest gap: between lines of one small group, or added to a larger step.
        Xxs,
        /// The second step.
        Xs,
        /// Between the second and the third: an icon's gap to its label.
        XsPlus,
        /// The third step.
        S,
        /// The fourth step.
        M,
        /// The fifth step.
        L,
        /// Between the fifth and the sixth: a toast's sides.
        LPlus,
        /// The sixth step.
        Xl,
        /// The widest gap.
        Xxl,
    }
}

impl Space {
    /// The gap, in logical pixels.
    pub const fn px(self) -> f32 {
        match self {
            Space::Xxs => 2.0,
            Space::Xs => 4.0,
            Space::XsPlus => 6.0,
            Space::S => 8.0,
            Space::M => 12.0,
            Space::L => 16.0,
            Space::LPlus => 20.0,
            Space::Xl => 24.0,
            Space::Xxl => 32.0,
        }
    }
}

listed! {
    /// How tall a list's row is, by what it lists.
    #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
    pub enum RowDensity {
        /// A person or a channel in the pane's lists.
        Compact,
        /// A member of a list that is read as a table.
        Standard,
        /// A row that carries a picture and two lines.
        Roomy,
    }
}

impl RowDensity {
    /// The row's height, in logical pixels.
    pub const fn px(self) -> f32 {
        match self {
            RowDensity::Compact => 28.0,
            RowDensity::Standard => 32.0,
            RowDensity::Roomy => 44.0,
        }
    }
}

listed! {
    /// Corner rounding.
    #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
    pub enum Radius {
        /// Square corners.
        None,
        /// The least rounding.
        S,
        /// The second step.
        M,
        /// The third step.
        L,
        /// The fourth step.
        Xl,
        /// The most rounding short of a pill.
        Xxl,
        /// A pill or a circle: half the shorter side, whatever the size.
        Full,
    }
}

impl Radius {
    /// The radius, in logical pixels.
    pub const fn px(self) -> f32 {
        match self {
            Radius::None => 0.0,
            Radius::S => 4.0,
            Radius::M => 6.0,
            Radius::L => 8.0,
            Radius::Xl => 12.0,
            Radius::Xxl => 16.0,
            // Renderers clamp a radius to half the shorter side.
            Radius::Full => 9999.0,
        }
    }
}

listed! {
    /// How heavy a text is set.
    #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
    pub enum Weight {
        /// A quiet line that says there is none.
        Light,
        /// Running text.
        Regular,
        /// A field's name.
        Medium,
        /// Stressed text and titles.
        SemiBold,
        /// Titles, the product's name and the largest initials.
        Bold,
    }
}

impl Weight {
    /// Its number on the 100 to 900 scale a font's weights are named on.
    pub const fn number(self) -> u16 {
        match self {
            Weight::Light => 300,
            Weight::Regular => 400,
            Weight::Medium => 500,
            Weight::SemiBold => 600,
            Weight::Bold => 700,
        }
    }
}

/// Which typeface a text is set in: the one for words, the monospaced one for numbers and addresses, or the colour
/// emoji one, which no [`TypeStyle`] names and an emoji run alone is set in.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Face {
    /// For words.
    Sans,
    /// Monospaced, for numbers and addresses.
    Mono,
    /// Colour emoji.
    Emoji,
}

impl Face {
    /// The family name its bundled font file registers, which a text names to be set in it.
    pub const fn family(self) -> &'static str {
        match self {
            Face::Sans => "IBM Plex Sans Var",
            Face::Mono => "IBM Plex Mono",
            Face::Emoji => "Twemoji Mozilla",
        }
    }
}

listed! {
    /// The type scale. Every text a screen shows is one of these.
    #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
    pub enum TypeStyle {
        /// The smallest text: a badge's word, a status line, a note.
        Caption,
        /// A field's note beside its name: "✓ Long enough".
        CaptionStrong,
        /// The heading over a group of a list of pages or of people.
        Section,
        /// The members column's heading over Online and Offline: 14 on a line of 16, 600.
        MemberHeading,
        /// A field's name, above it.
        Label,
        /// A line smaller than the body: an error under a field, a footer, a menu's item.
        Small,
        /// A menu's item that removes or leaves something.
        SmallStrong,
        /// A reaction chip's count: 16 on a line of 16, 600, beyond the chat's own font scaling.
        ChipCount,
        /// Running text.
        Body,
        /// Running text that is stressed: a row's name, a field's name on a page, a button's words.
        BodyStrong,
        /// The title of a pane, a column or a conversation, on its header's line.
        HeaderTitle,
        /// A channel's topic on its header's line, after its name: 13/18.
        HeaderTopic,
        /// The title of a popover or a panel that hangs over the window.
        PanelTitle,
        /// A number or an address: a latency, a time, a server's address.
        Mono,
        /// A number in a table's row: an invite's uses and its countdown.
        MonoRow,
        /// A long monospaced text, and an id beside a name: a licence's text and its id.
        MonoCaption,
        /// A dialog's or a panel's title.
        Title,
        /// A page's or a card's heading.
        Heading,
        /// The title of a page of settings, over its content on the line that holds the page's actions.
        PageTitle,
        /// A part's heading within a page: About Chatkord's "Built with".
        Subheading,
        /// A sub-heading within a settings section, over its rows.
        SettingsSub,
        /// A settings card's title and a section's title.
        PageHeader,
        /// The same where the card is the whole window.
        PageHeaderNarrow,
        /// A settings row's name, a narrow list's row, Back.
        RowTitle,
        /// A settings row's note.
        RowNote,
        /// A section's or a page's description under its title.
        SectionNote,
        /// A person's bio on their card.
        Bio,
        /// The label over a card shown as a preview of what a form would save.
        PreviewLabel,
        /// A permission's name in an editor's list: a row's name, set tighter.
        PermissionTitle,
        /// A permission's note under its name in an editor's list: 1.3 leading.
        PermissionNote,
        /// The title atop a server's or a channel's tab of invites, webhooks or bans.
        TabTitle,
        /// A person's name on a list's row.
        MemberName,
        /// A member's name in the members column's row: 16 on a line of 20, 500.
        MemberRowName,
        /// The initials in the smallest picture, a dot beside a name.
        Pip,
        /// The initials on a person's tile in a call.
        Display,
        /// The same, alone on it.
        DisplayLarge,
        /// The initials on a person's picture on their card and profile.
        ProfileInitials,
        /// The product's name beside its logo.
        Wordmark,
        /// What is typed in a field or shown in a select.
        Field,
        /// A dialog's title.
        DialogTitle,
        /// A toast's words.
        Toast,
        /// A toast's words at the mobile shape: 14/19.
        ToastMobile,
        /// The words of the connection bar across the top of a server's area: 14 at 600.
        Nag,
        /// The words of a notice bar on a phone, and its "Learn more"'s: 12 at 600.
        NagMobile,
        /// The cross that closes a notice bar: 20, bold.
        NagClose,
        /// A rule a field must keep, kept or not: 14/17.5.
        Rule,
        /// A segmented tab.
        Tab,
        /// A radio option's name.
        OptionLabel,
        /// A search suggestion's title: a member's or a channel's name, a day.
        SuggestTitle,
        /// A key's or a value's chip in the search suggestions: 13 at 1.2, 500.
        SuggestChip,
        /// A value under a slider's mark.
        SliderMark,
        /// What the build is and the links under it, at the settings list's foot.
        Footnote,
        /// The server's name atop its settings list, as 1.067rem.
        ListTitle,
        /// A message's words in a text channel: the body's size, a little more leading for running lines.
        Message,
        /// A person's name on their card.
        CardName,
        /// A person's name atop their profile.
        ProfileName,
        /// A person's name atop their profile's mobile sheet: 24/32 700.
        SheetName,
        /// The account's username under its name on the You page: 16, 500.
        SheetUsername,
        /// The words of the You page's Edit profile: 16, 500.
        SheetAction,
        /// An action's words in the group on one's own card: 13, 1.25 leading.
        CardAction,
        /// The username under a person's name on their own popover: 14/18.
        CardUsername,
        /// The title of a settings page's empty state, "No settings found": 18/28.
        EmptyTitle,
        /// The words under an empty state's title: 14 at 1.5 leading.
        EmptyNote,
        /// The title of a status slate: 18/24 600.
        SlateTitle,
        /// The title of Home's empty view: 20/28 600.
        SlateHomeTitle,
        /// A line that says there is none: no roles; italic.
        Muted,
        /// The name over a run of one author's messages.
        Author,
        /// A message's time beside its author, and in the gutter of one that carries a run on.
        Stamp,
        /// The heading over Home's list of conversations: 14/18 600.
        HomeHeading,
        /// A conversation's name on Home's list: 16/20 500.
        HomeName,
        /// A day line's label: 12/16 500.
        DayLabel,
        /// The numbers of a voice channel's count against its limit: 12 at 500, on a 16 line (its 14 is under 1.2).
        VoiceCount,
        /// The word on the New tag, set in capitals: 10/13 700 with its tracking.
        NewTag,
        /// The "+n" after a rail tooltip's faces: 10/13 600.
        FaceCount,
        /// A tab's label in the mobile bottom bar: 10/15 600, the 1.5 leading the body hands down.
        TabLabel,
        /// The box the "(edited)" mark is set in, which gives it its line: 12 on the message's line.
        EditedBox,
        /// The "(edited)" mark itself: 10 on the message's line.
        EditedMark,
        /// The name in the user panel: 14/18 500.
        UserName,
        /// The status line under that name: 11/14 500.
        UserStatus,
        /// The call card's state, "Connected": 14/18 600.
        CallState,
        /// The count in a rail tile's mention badge: 11 at 600 on the body's 1.5 leading.
        MentionBadge,
        /// A rail tile's tooltip name: 16 at 1.4, 600.
        RailTipName,
        /// A rail tile's tooltip counts: 13 at 1.2, on the tooltip's 500.
        RailTipStat,
        /// A key's cap in a key hint: 11 on a line of its own height, 600.
        KeyCap,
        /// A line under the name in a rail tile's tooltip: 14 on the tooltip's 18, 500.
        RailTipNote,
        /// The name over a reply, in its quoted line: 14 on a line of 18, 600.
        ReplyName,
        /// What a reply quotes, on its quoted line: 14 on a line of 18.
        ReplyText,
        /// A key in the quick switcher's button: 10 at 500.
        QuickKey,
        /// A quick switcher row's title: 13/16 600.
        QuickTitle,
        /// The title of a row with something unread: 13/16 700.
        QuickTitleUnread,
        /// A channel row's category in the quick switcher: 9/16 600.
        QuickCategory,
        /// A quick switcher section's heading: 11 on 16, 600.
        QuickHeading,
        /// The username under a conversation's name in the quick switcher: 12/16 300.
        QuickSecond,
        /// A row's name in the quick switcher's mobile sheet: 15/18 500.
        QuickSheetTitle,
        /// A row's second line in that sheet: 13/16.
        QuickSheetSecond,
        /// A section's heading in that sheet: 12/16 600.
        QuickSheetHeading,
        /// A channel's name atop its mobile sheet: 18/28 600.
        ChannelSheetName,
        /// The line under that name and the channel's topic in that sheet: 14/20.
        ChannelSheetLine,
        /// A quick action's words in that sheet: 11/16 500.
        QuickAction,
        /// A tab's words in that sheet: 16/24 500.
        SheetTab,
        /// A group's heading over a conversation's people in that sheet: 14/20 600.
        SheetGroup,
        /// A person's name on a conversation's people in that sheet: 16/24 500.
        SheetPerson,
        /// The ALT badge on a picture: 0.55rem (8.8) at 600, on a line of 12.
        AltBadge,
        /// The "Spoiler" pill on a tile in the composer: 15 at 600, on a line of 18.
        SpoilerPill,
        /// The word on a badge, such as Live: 10 at 600 on a line of its own height.
        Badge,
        /// A voice seat's name in the channel list: 13 at 500, on a line of 20.
        SeatName,
    }
}

impl TypeStyle {
    /// The type's size, in logical pixels; a message's own styles at the default [`crate::MessageSize`].
    pub const fn size(self) -> f32 {
        match self {
            TypeStyle::Caption
            | TypeStyle::CaptionStrong
            | TypeStyle::MonoCaption
            | TypeStyle::QuickSecond
            | TypeStyle::QuickSheetHeading
            | TypeStyle::NagMobile => 12.0,
            TypeStyle::QuickSheetSecond => 13.0,
            TypeStyle::QuickCategory => 9.0,
            TypeStyle::AltBadge => 8.8,
            TypeStyle::ChannelSheetName => 18.0,
            TypeStyle::ChannelSheetLine => 14.0,
            TypeStyle::QuickAction => 11.0,
            TypeStyle::SheetTab | TypeStyle::SheetPerson => 16.0,
            TypeStyle::ChipCount => 16.0,
            TypeStyle::SheetGroup => 14.0,
            TypeStyle::SpoilerPill => 15.0,
            TypeStyle::Badge => 10.0,
            TypeStyle::SeatName => 13.0,
            TypeStyle::QuickTitle | TypeStyle::QuickTitleUnread => 13.0,
            TypeStyle::Stamp
            | TypeStyle::Muted
            | TypeStyle::DayLabel
            | TypeStyle::EditedBox
            | TypeStyle::VoiceCount => 12.0,
            TypeStyle::NewTag
            | TypeStyle::FaceCount
            | TypeStyle::TabLabel
            | TypeStyle::EditedMark
            | TypeStyle::QuickKey => 10.0,
            TypeStyle::Label
            | TypeStyle::Small
            | TypeStyle::SmallStrong
            | TypeStyle::Mono
            | TypeStyle::CardAction
            | TypeStyle::HeaderTopic => 13.0,
            TypeStyle::Section
            | TypeStyle::MemberHeading
            | TypeStyle::RowTitle
            | TypeStyle::RowNote
            | TypeStyle::SectionNote
            | TypeStyle::PreviewLabel
            | TypeStyle::PermissionTitle
            | TypeStyle::Field
            | TypeStyle::Bio
            | TypeStyle::MonoRow
            | TypeStyle::CardUsername
            | TypeStyle::EmptyNote
            | TypeStyle::HomeHeading
            | TypeStyle::UserName
            | TypeStyle::CallState
            | TypeStyle::RailTipNote
            | TypeStyle::ToastMobile
            | TypeStyle::Nag
            | TypeStyle::Rule
            | TypeStyle::ReplyName
            | TypeStyle::ReplyText
            | TypeStyle::Tab => 14.0,
            TypeStyle::RailTipStat | TypeStyle::SuggestChip => 13.0,
            TypeStyle::PermissionNote => 12.0,
            TypeStyle::MemberName | TypeStyle::QuickSheetTitle => 15.0,
            TypeStyle::Pip => 7.0,
            TypeStyle::SliderMark
            | TypeStyle::Footnote
            | TypeStyle::UserStatus
            | TypeStyle::MentionBadge
            | TypeStyle::QuickHeading
            | TypeStyle::KeyCap => 11.0,
            TypeStyle::ListTitle => 17.0,
            TypeStyle::OptionLabel | TypeStyle::SuggestTitle | TypeStyle::SettingsSub => 15.0,
            TypeStyle::PageHeader | TypeStyle::DialogTitle | TypeStyle::EmptyTitle | TypeStyle::SlateTitle => 18.0,
            TypeStyle::Body
            | TypeStyle::BodyStrong
            | TypeStyle::HeaderTitle
            | TypeStyle::PanelTitle
            | TypeStyle::Message
            | TypeStyle::Author
            | TypeStyle::MemberRowName
            | TypeStyle::HomeName
            | TypeStyle::SheetUsername
            | TypeStyle::SheetAction
            | TypeStyle::RailTipName
            | TypeStyle::PageHeaderNarrow
            | TypeStyle::Toast => 16.0,
            TypeStyle::Subheading => 17.0,
            TypeStyle::Title
            | TypeStyle::CardName
            | TypeStyle::TabTitle
            | TypeStyle::SlateHomeTitle
            | TypeStyle::NagClose => 20.0,
            TypeStyle::ProfileName | TypeStyle::SheetName => 24.0,
            TypeStyle::Heading | TypeStyle::PageTitle | TypeStyle::Wordmark => 22.0,
            TypeStyle::Display => 28.0,
            TypeStyle::DisplayLarge => 40.0,
            TypeStyle::ProfileInitials => 32.0,
        }
    }

    /// The height of one line of it, in logical pixels.
    pub const fn line_height(self) -> f32 {
        match self {
            TypeStyle::Caption
            | TypeStyle::CaptionStrong
            | TypeStyle::MemberHeading
            | TypeStyle::MonoCaption
            | TypeStyle::Muted
            | TypeStyle::QuickKey
            | TypeStyle::QuickTitle
            | TypeStyle::QuickTitleUnread
            | TypeStyle::QuickCategory
            | TypeStyle::QuickHeading
            | TypeStyle::QuickSecond
            | TypeStyle::QuickSheetSecond
            | TypeStyle::QuickSheetHeading
            | TypeStyle::DayLabel
            | TypeStyle::VoiceCount
            | TypeStyle::ChipCount => 16.0,
            TypeStyle::NewTag | TypeStyle::FaceCount => 13.0,
            TypeStyle::TabLabel => 15.0,
            TypeStyle::Label
            | TypeStyle::Small
            | TypeStyle::SmallStrong
            | TypeStyle::Mono
            | TypeStyle::Tab
            | TypeStyle::HomeHeading
            | TypeStyle::UserName
            | TypeStyle::CallState
            | TypeStyle::RailTipNote
            | TypeStyle::ReplyName
            | TypeStyle::ReplyText
            | TypeStyle::QuickSheetTitle
            | TypeStyle::CardUsername => 18.0,
            TypeStyle::SliderMark | TypeStyle::Footnote | TypeStyle::UserStatus => 14.0,
            TypeStyle::MentionBadge => 16.5,
            TypeStyle::KeyCap => 11.0,
            TypeStyle::AltBadge => 12.0,
            TypeStyle::ChannelSheetName => 28.0,
            TypeStyle::ChannelSheetLine => 20.0,
            TypeStyle::QuickAction => 16.0,
            TypeStyle::SheetTab | TypeStyle::SheetPerson => 24.0,
            TypeStyle::SheetGroup => 20.0,
            TypeStyle::SpoilerPill => 18.0,
            TypeStyle::Badge => 10.0,
            TypeStyle::SeatName => 20.0,
            TypeStyle::RailTipName => 22.4,
            TypeStyle::RailTipStat | TypeStyle::SuggestChip => 15.6,
            TypeStyle::ListTitle => 22.0,
            TypeStyle::PermissionTitle => 17.5,
            TypeStyle::PermissionNote => 15.6,
            TypeStyle::CardAction => 16.25,
            TypeStyle::SheetName => 32.0,
            TypeStyle::Pip => 9.0,
            TypeStyle::EmptyNote => 21.0,
            TypeStyle::TabTitle | TypeStyle::EmptyTitle => 28.0,
            TypeStyle::SlateHomeTitle => 30.0,
            TypeStyle::Field
            | TypeStyle::MemberName
            | TypeStyle::DialogTitle
            | TypeStyle::MonoRow
            | TypeStyle::HomeName
            | TypeStyle::SheetUsername
            | TypeStyle::SheetAction
            | TypeStyle::SuggestTitle => 20.0,
            TypeStyle::SettingsSub => 19.5,
            TypeStyle::SectionNote => 18.9,
            TypeStyle::OptionLabel | TypeStyle::PreviewLabel | TypeStyle::Bio => 21.0,
            TypeStyle::HeaderTopic => 18.0,
            TypeStyle::Toast => 22.0,
            TypeStyle::ToastMobile => 19.0,
            TypeStyle::Nag => 20.0,
            TypeStyle::NagClose => 20.0,
            TypeStyle::NagMobile => 16.0,
            TypeStyle::Rule => 17.5,
            TypeStyle::Section
            | TypeStyle::Body
            | TypeStyle::BodyStrong
            | TypeStyle::PanelTitle
            | TypeStyle::RowTitle
            | TypeStyle::RowNote
            | TypeStyle::MemberRowName => 20.0,
            TypeStyle::Message
            | TypeStyle::Author
            | TypeStyle::Stamp
            | TypeStyle::EditedBox
            | TypeStyle::EditedMark => 22.0,
            TypeStyle::HeaderTitle
            | TypeStyle::Title
            | TypeStyle::CardName
            | TypeStyle::Subheading
            | TypeStyle::PageHeader
            | TypeStyle::SlateTitle
            | TypeStyle::PageHeaderNarrow => 24.0,
            TypeStyle::Heading | TypeStyle::PageTitle | TypeStyle::Wordmark => 28.0,
            TypeStyle::ProfileName => 30.0,
            TypeStyle::Display => 36.0,
            TypeStyle::DisplayLarge => 50.0,
            TypeStyle::ProfileInitials => 40.0,
        }
    }

    /// How heavy it is set.
    pub const fn weight(self) -> Weight {
        match self {
            TypeStyle::Caption
            | TypeStyle::Small
            | TypeStyle::Body
            | TypeStyle::ReplyText
            | TypeStyle::Mono
            | TypeStyle::MonoRow
            | TypeStyle::MonoCaption
            | TypeStyle::Message
            | TypeStyle::Stamp
            | TypeStyle::RowNote
            | TypeStyle::SectionNote
            | TypeStyle::PermissionNote
            | TypeStyle::Bio
            | TypeStyle::HeaderTopic
            | TypeStyle::Field
            | TypeStyle::CardUsername
            | TypeStyle::EmptyNote
            | TypeStyle::EditedMark
            | TypeStyle::Rule
            | TypeStyle::QuickSheetSecond
            | TypeStyle::ChannelSheetLine
            | TypeStyle::Footnote => Weight::Regular,
            TypeStyle::Muted | TypeStyle::QuickSecond => Weight::Light,
            TypeStyle::Label
            | TypeStyle::HeaderTitle
            | TypeStyle::Author
            | TypeStyle::RowTitle
            | TypeStyle::PermissionTitle
            | TypeStyle::OptionLabel
            | TypeStyle::PreviewLabel
            | TypeStyle::CardName
            | TypeStyle::CardAction
            | TypeStyle::HomeName
            | TypeStyle::SheetUsername
            | TypeStyle::SheetAction
            | TypeStyle::DayLabel
            | TypeStyle::VoiceCount
            | TypeStyle::UserName
            | TypeStyle::UserStatus
            | TypeStyle::RailTipNote
            | TypeStyle::RailTipStat
            | TypeStyle::SuggestChip
            | TypeStyle::QuickKey
            | TypeStyle::SeatName
            | TypeStyle::QuickSheetTitle
            | TypeStyle::SuggestTitle
            | TypeStyle::QuickAction
            | TypeStyle::SheetTab
            | TypeStyle::SheetPerson
            | TypeStyle::MemberRowName
            | TypeStyle::ListTitle => Weight::Medium,
            TypeStyle::CaptionStrong
            | TypeStyle::SmallStrong
            | TypeStyle::BodyStrong
            | TypeStyle::PanelTitle
            | TypeStyle::PageHeader
            | TypeStyle::PageHeaderNarrow
            | TypeStyle::Section
            | TypeStyle::MemberHeading
            | TypeStyle::DialogTitle
            | TypeStyle::Toast
            | TypeStyle::ToastMobile
            | TypeStyle::Nag
            | TypeStyle::NagMobile
            | TypeStyle::Tab
            | TypeStyle::SettingsSub
            | TypeStyle::ProfileName
            | TypeStyle::TabTitle
            | TypeStyle::EmptyTitle
            | TypeStyle::SlateTitle
            | TypeStyle::SlateHomeTitle
            | TypeStyle::MemberName
            | TypeStyle::Pip
            | TypeStyle::ProfileInitials
            | TypeStyle::HomeHeading
            | TypeStyle::FaceCount
            | TypeStyle::TabLabel
            | TypeStyle::EditedBox
            | TypeStyle::CallState
            | TypeStyle::ReplyName
            | TypeStyle::MentionBadge
            | TypeStyle::RailTipName
            | TypeStyle::KeyCap
            | TypeStyle::QuickTitle
            | TypeStyle::AltBadge
            | TypeStyle::SpoilerPill
            | TypeStyle::Badge
            | TypeStyle::QuickCategory
            | TypeStyle::QuickHeading
            | TypeStyle::QuickSheetHeading
            | TypeStyle::ChannelSheetName
            | TypeStyle::SheetGroup
            | TypeStyle::ChipCount
            | TypeStyle::SliderMark => Weight::SemiBold,
            TypeStyle::Title
            | TypeStyle::Heading
            | TypeStyle::PageTitle
            | TypeStyle::Subheading
            | TypeStyle::Wordmark
            | TypeStyle::SheetName
            | TypeStyle::NewTag
            | TypeStyle::Display
            | TypeStyle::QuickTitleUnread
            | TypeStyle::DisplayLarge
            | TypeStyle::NagClose => Weight::Bold,
        }
    }

    /// Whether it is one of a message's own styles, which [`crate::MessageSize`] sets at the person's size.
    pub const fn in_message(self) -> bool {
        matches!(
            self,
            TypeStyle::Message | TypeStyle::Author | TypeStyle::Stamp | TypeStyle::EditedBox | TypeStyle::EditedMark
        )
    }

    /// Whether the style is slanted.
    pub const fn italic(self) -> bool {
        matches!(self, TypeStyle::Muted)
    }

    /// The typeface it is set in.
    pub const fn face(self) -> Face {
        match self {
            TypeStyle::Mono | TypeStyle::MonoRow | TypeStyle::MonoCaption => Face::Mono,
            TypeStyle::Message
            | TypeStyle::Author
            | TypeStyle::MemberRowName
            | TypeStyle::Stamp
            | TypeStyle::Caption
            | TypeStyle::CaptionStrong
            | TypeStyle::Section
            | TypeStyle::MemberHeading
            | TypeStyle::Label
            | TypeStyle::Small
            | TypeStyle::SmallStrong
            | TypeStyle::Wordmark
            | TypeStyle::Body
            | TypeStyle::BodyStrong
            | TypeStyle::HeaderTitle
            | TypeStyle::HeaderTopic
            | TypeStyle::PanelTitle
            | TypeStyle::Title
            | TypeStyle::Heading
            | TypeStyle::PageTitle
            | TypeStyle::Subheading
            | TypeStyle::SettingsSub
            | TypeStyle::PageHeader
            | TypeStyle::PageHeaderNarrow
            | TypeStyle::RowTitle
            | TypeStyle::RowNote
            | TypeStyle::SectionNote
            | TypeStyle::Bio
            | TypeStyle::PreviewLabel
            | TypeStyle::PermissionTitle
            | TypeStyle::Field
            | TypeStyle::DialogTitle
            | TypeStyle::Toast
            | TypeStyle::ToastMobile
            | TypeStyle::Nag
            | TypeStyle::NagMobile
            | TypeStyle::NagClose
            | TypeStyle::Rule
            | TypeStyle::Tab
            | TypeStyle::OptionLabel
            | TypeStyle::SliderMark
            | TypeStyle::Footnote
            | TypeStyle::ListTitle
            | TypeStyle::CardName
            | TypeStyle::ProfileName
            | TypeStyle::SheetName
            | TypeStyle::SheetUsername
            | TypeStyle::SheetAction
            | TypeStyle::CardAction
            | TypeStyle::CardUsername
            | TypeStyle::PermissionNote
            | TypeStyle::TabTitle
            | TypeStyle::EmptyTitle
            | TypeStyle::SlateTitle
            | TypeStyle::SlateHomeTitle
            | TypeStyle::EmptyNote
            | TypeStyle::MemberName
            | TypeStyle::Pip
            | TypeStyle::Muted
            | TypeStyle::HomeHeading
            | TypeStyle::HomeName
            | TypeStyle::DayLabel
            | TypeStyle::VoiceCount
            | TypeStyle::NewTag
            | TypeStyle::FaceCount
            | TypeStyle::TabLabel
            | TypeStyle::EditedBox
            | TypeStyle::EditedMark
            | TypeStyle::UserName
            | TypeStyle::UserStatus
            | TypeStyle::CallState
            | TypeStyle::MentionBadge
            | TypeStyle::RailTipNote
            | TypeStyle::ReplyName
            | TypeStyle::ReplyText
            | TypeStyle::RailTipName
            | TypeStyle::RailTipStat
            | TypeStyle::SuggestChip
            | TypeStyle::KeyCap
            | TypeStyle::QuickKey
            | TypeStyle::QuickTitle
            | TypeStyle::QuickTitleUnread
            | TypeStyle::QuickCategory
            | TypeStyle::QuickHeading
            | TypeStyle::QuickSecond
            | TypeStyle::QuickSheetTitle
            | TypeStyle::QuickSheetSecond
            | TypeStyle::QuickSheetHeading
            | TypeStyle::AltBadge
            | TypeStyle::SpoilerPill
            | TypeStyle::Badge
            | TypeStyle::SeatName
            | TypeStyle::SuggestTitle
            | TypeStyle::Display
            | TypeStyle::DisplayLarge
            | TypeStyle::ChannelSheetName
            | TypeStyle::ChannelSheetLine
            | TypeStyle::QuickAction
            | TypeStyle::SheetTab
            | TypeStyle::SheetGroup
            | TypeStyle::SheetPerson
            | TypeStyle::ProfileInitials
            | TypeStyle::ChipCount => Face::Sans,
        }
    }
}

/// One layer of a shadow, in logical pixels.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Shadow {
    /// How far below the shape it falls.
    pub offset_y: f32,
    /// How far it blurs.
    pub blur: f32,
    /// How much larger than the shape it is cast, or smaller where negative.
    pub spread: f32,
    /// Its colour.
    pub color: Rgba,
}

/// How far something stands above the window.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Elevation {
    /// On the window itself.
    Flat,
    /// A panel or a card on the window.
    Raised,
    /// Floating over everything: a menu, a dialog, a tooltip.
    Overlay,
}

impl Elevation {
    /// The surface it is painted on.
    pub const fn surface(self) -> Surface {
        match self {
            Elevation::Flat => Surface::Base,
            Elevation::Raised => Surface::Raised,
            Elevation::Overlay => Surface::Overlay,
        }
    }
}

const fn layer(offset_y: f32, blur: f32, spread: f32, alpha: u8) -> Shadow {
    Shadow { offset_y, blur, spread, color: Rgba::new(Rgb::BLACK, alpha) }
}

const MENU_DARK: [Shadow; 1] = [layer(8.0, 16.0, 0.0, 61)];
const MENU_LIGHT: [Shadow; 1] = [layer(8.0, 16.0, 0.0, 36)];
const TOOLTIP_DARK: [Shadow; 1] = [layer(8.0, 16.0, 0.0, 56)];
const TOOLTIP_LIGHT: [Shadow; 1] = [layer(8.0, 16.0, 0.0, 31)];
const DIALOG: [Shadow; 2] = [layer(8.0, 24.0, -4.0, 64), layer(20.0, 48.0, -8.0, 51)];
const TOAST: [Shadow; 2] = [layer(4.0, 6.0, -4.0, 26), layer(10.0, 15.0, -3.0, 26)];
const KNOB: [Shadow; 1] = [layer(1.0, 2.0, 0.0, 51)];
const HANDLE: [Shadow; 1] = [layer(6.0, 14.0, 0.0, 46)];
const THUMB: [Shadow; 1] = [layer(1.0, 2.0, 0.0, 20)];
const SWITCHER: [Shadow; 2] = [layer(10.0, 20.0, 0.0, 38), layer(4.0, 8.0, 0.0, 26)];
const NEW_PILL: [Shadow; 2] = [layer(10.0, 20.0, -12.0, 191), layer(4.0, 6.0, -2.0, 115)];
const HUD: [Shadow; 1] = [layer(10.0, 28.0, 0.0, 107)];

listed! {
    /// What a floating thing is, which sets the shadow it casts.
    #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
    pub enum Lift {
        /// A menu, a popover, a select's list.
        Menu,
        /// A tooltip.
        Tooltip,
        /// A dialog and the settings card.
        Dialog,
        /// A toast.
        Toast,
        /// A switch's knob.
        Knob,
        /// A slider's handle.
        Handle,
        /// The chosen tab's thumb on a segmented track.
        Thumb,
        /// The rail's "New" pill.
        NewPill,
        /// The quick switcher's box: the largest shadow.
        Switcher,
        /// A control floating over the picture viewer's media.
        Hud,
    }
}

impl Lift {
    /// Its shadow's layers in `scheme`, the nearest first.
    pub const fn layers(self, scheme: Scheme) -> &'static [Shadow] {
        match (self, scheme) {
            (Lift::Menu, Scheme::Dark) => &MENU_DARK,
            (Lift::Menu, Scheme::Light) => &MENU_LIGHT,
            (Lift::Tooltip, Scheme::Dark) => &TOOLTIP_DARK,
            (Lift::Tooltip, Scheme::Light) => &TOOLTIP_LIGHT,
            (Lift::Dialog, _) => &DIALOG,
            (Lift::Toast, _) => &TOAST,
            (Lift::Knob, _) => &KNOB,
            (Lift::Handle, _) => &HANDLE,
            (Lift::Thumb, _) => &THUMB,
            (Lift::NewPill, _) => &NEW_PILL,
            (Lift::Switcher, _) => &SWITCHER,
            (Lift::Hud, _) => &HUD,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dialog_widths_are_the_designs() {
        assert_eq!(
            [DialogWidth::Small, DialogWidth::Medium, DialogWidth::Large].map(DialogWidth::px),
            [440.0, 600.0, 800.0]
        );
        assert_eq!(DialogWidth::Small.least_height(true), 200.0);
        assert_eq!(DialogWidth::Small.least_height(false), 0.0);
        assert_eq!(DialogWidth::Medium.least_height(false), 400.0);
        assert_eq!(DialogWidth::Large.least_height(true), 400.0);
    }

    #[test]
    fn a_servers_letters_shrink_as_they_grow_in_number() {
        let at_48 = [0, 1, 2, 3, 4, 5, 6, 9].map(|count| acronym_share(count) * 48.0);
        assert_eq!(at_48, [18.0, 18.0, 18.0, 16.0, 14.0, 12.0, 10.0, 10.0]);
    }

    #[test]
    fn letters_too_wide_step_down_to_the_largest_size_that_fits_then_scale() {
        let at_48 = |nominal: f32, width_px: f32| acronym_fit(nominal / 48.0, width_px / 48.0) * nominal;
        assert_eq!(at_48(18.0, 30.0), 18.0, "narrow letters keep their size");
        assert_eq!(at_48(18.0, 40.0), 18.0, "exactly the fit stays");
        assert_eq!(at_48(18.0, 44.0), 16.0, "a step down is a listed size");
        assert!((at_48(18.0, 50.0) - 14.0).abs() < 1e-4, "14 at 50 wide at 18 is 38.9");
        let scaled = at_48(10.0, 80.0);
        assert!(scaled < 10.0 && (scaled * 80.0 / 10.0 - 40.0).abs() < 1e-3, "past the smallest it scales to fit");
        assert_eq!(acronym_fit(0.3, 0.0), 1.0, "nothing measured is nothing to fit");
    }

    #[test]
    fn the_scales_grow_and_text_fits_its_line() {
        let spaces =
            [Space::Xxs, Space::Xs, Space::XsPlus, Space::S, Space::M, Space::L, Space::LPlus, Space::Xl, Space::Xxl]
                .map(Space::px);
        assert!(spaces.windows(2).all(|pair| pair[0] < pair[1]));
        for style in TypeStyle::ALL {
            // A dialog's title, a key's cap, a badge's word (`line-height: 1`) and the members column's heading,
            // 14 on 16 as its list draws it, tighter than the rest; a notice's cross, a glyph on its own line; and a
            // reaction chip's count, 16 on 16, which the chip's own height lines out.
            if !matches!(
                style,
                TypeStyle::DialogTitle
                    | TypeStyle::KeyCap
                    | TypeStyle::Badge
                    | TypeStyle::MemberHeading
                    | TypeStyle::NagClose
                    | TypeStyle::ChipCount
            ) {
                assert!(style.line_height() >= style.size() * 1.2, "{style:?}");
            }
            if !matches!(style, TypeStyle::Display | TypeStyle::DisplayLarge | TypeStyle::ProfileInitials) {
                assert!(style.line_height() <= HIT_TARGET, "{style:?}: a line fits a target");
            }
        }
    }

    #[test]
    fn a_screens_own_window_opens_at_a_quarter_of_the_display_within_its_bounds() {
        assert_eq!(pop_out_size(1920.0), (480.0, 270.0));
        assert_eq!(pop_out_size(480.0), POP_OUT_LEAST, "a narrow display: its least");
        assert_eq!(pop_out_size(7680.0), POP_OUT_MOST, "a very wide one: its most");
        assert_eq!(pop_out_size(0.0), POP_OUT_LEAST, "a display it could not read");
    }
}

crate::sized! {
    /// Every size above by its name, as a toolkit's tokens are generated from.
    SIZES: f32;
    /// The window's size on a first run, before one was kept: the canvas's frame, which every screen is drawn at.
    pub const WINDOW_FIRST_WIDTH: f32 = 1280.0;
    /// Its height.
    pub const WINDOW_FIRST_HEIGHT: f32 = 800.0;
    /// The smallest target a pointer or a finger is asked to hit.
    pub const HIT_TARGET: f32 = 32.0;
    /// A glyph button on a card in the strip under a pinned one, smaller than a hit target as Sharkord's strip draws it,
    /// so a strip card's bar keeps every control.
    pub const SMALL_TARGET: f32 = 24.0;
    /// The widest a form is made, so a line of it stays easy to read and a sign-in is not a wall of fields.
    pub const FORM_WIDTH: f32 = 420.0;
    /// A state line's height: one line across the foot of the area it is about.
    pub const STATE_LINE_HEIGHT: f32 = 32.0;
    /// The dot of a state line, a toast and a callout, in the colour of their kind.
    pub const STATUS_DOT: f32 = 8.0;
    /// A connection bar's height: one line across the top of a server's area.
    pub const NAG_HEIGHT: f32 = 36.0;
    /// An operator's notice bar's least height on a phone: its words and their actions.
    pub const NAG_HEIGHT_MOBILE: f32 = 48.0;
    /// The room an operator's notice bar keeps at its end, where its cross sits.
    pub const NAG_END_ROOM: f32 = 40.0;
    /// An operator's notice bar's "Learn more" chip: its height.
    pub const NAG_CHIP_HEIGHT: f32 = 26.0;
    /// Its words' room above and below.
    pub const NAG_CHIP_PAD_Y: f32 = 3.0;
    /// And before and after.
    pub const NAG_CHIP_PAD_X: f32 = 7.0;
    /// Its corners.
    pub const NAG_CHIP_RADIUS: f32 = 4.0;
    /// The room between an operator's notice's words and its "Learn more", on a line of its own.
    pub const NAG_CHIP_GAP: f32 = 12.0;
    /// And when it drops under the wrapped words.
    pub const NAG_CHIP_GAP_WRAPPED: f32 = 8.0;
    /// The side of the button that closes an operator's notice bar.
    pub const NAG_CLOSE_TARGET: f32 = 28.0;
    /// Its distance from the bar's end.
    pub const NAG_CLOSE_END: f32 = 8.0;
    /// An operator's notice bar's room above and below its words.
    pub const NAG_PAD_Y: f32 = 4.0;
    /// And at its sides.
    pub const NAG_PAD_X: f32 = 8.0;
    /// A phone notice bar's room on every side.
    pub const NAG_PAD_MOBILE: f32 = 8.0;
    /// The height of the notice form's message box: its three lines and their room.
    pub const NOTICE_MESSAGE_HEIGHT: f32 = 84.0;
    /// The bar down the start of a callout, in its kind's colour.
    pub const CALLOUT_BAR: f32 = 4.0;
    /// The room above and below a callout's words.
    pub const CALLOUT_PAD_Y: f32 = 6.0;
    /// The room between a callout's bar and its icon.
    pub const CALLOUT_PAD_START: f32 = 16.0;
    /// The room after a callout's words.
    pub const CALLOUT_PAD_END: f32 = 12.0;
    /// The room round the composer's box, on every side.
    pub const FOOTER_INSET: f32 = 6.0;
    /// What a one-line composer takes at the foot of a channel, with its gutters, which a toast floats above.
    pub const COMPOSER_ROOM: f32 = 2.0 * COMPOSER_PAD_Y + HIT_TARGET + 2.0 * FOOTER_INSET;
    /// The room above and below the composer's field inside its box, at the desktop shape.
    pub const COMPOSER_PAD_Y: f32 = 13.0;
    /// The same at the mobile shape.
    pub const COMPOSER_PAD_Y_MOBILE: f32 = 8.0;
    /// The room each side of the composer's field and buttons inside its box.
    pub const COMPOSER_PAD_X: f32 = 8.0;
    /// The room between the composer's field and its buttons, and between the buttons.
    pub const COMPOSER_GAP: f32 = 4.0;
    /// The room above and below the field's one line of text inside the field: a one-line field is a hit target.
    pub const COMPOSER_TEXT_INSET: f32 = 5.0;
    /// The room each side of the words inside the composer's field.
    pub const COMPOSER_FIELD_PAD_X: f32 = 4.0;
    /// The room a discussion's list keeps under its last message, where the typing line is drawn over it.
    pub const TYPING_LINE_HEIGHT: f32 = Space::Xl.px();
    /// The share of the window's width a toast is at most wide, so a long sentence wraps: 90 %.
    pub const TOAST_MOST_SHARE: f32 = 0.9;
    /// How far below the window's top a toast stands: 1.5rem.
    pub const TOAST_TOP: f32 = 24.0;
    /// The same at the mobile shape: 1rem.
    pub const TOAST_TOP_MOBILE: f32 = 16.0;
    /// How far below a settings page's header a toast stands, which the header would otherwise cover.
    pub const TOAST_BELOW_HEADER: f32 = 12.0;
    /// How far above its place a toast starts before it comes in.
    pub const TOAST_RISE: f32 = 30.0;
    /// The room each side of a toast's content at the mobile shape.
    pub const TOAST_PAD_X_MOBILE: f32 = 16.0;
    /// The room above and below a toast's content at the mobile shape.
    pub const TOAST_PAD_Y_MOBILE: f32 = 10.0;
    /// The widest a centre panel's column is.
    pub const CENTRE_WIDTH: f32 = 420.0;
    /// A centre panel's round mark.
    pub const CENTRE_MARK: f32 = 64.0;
    /// The round mark of a column's smaller empty state.
    pub const CENTRE_MARK_SMALL: f32 = 40.0;
    /// The badge on a control of a call that failed.
    pub const FAULT_BADGE: f32 = 14.0;
    /// A text field's and a select's least height.
    pub const FIELD_HEIGHT: f32 = 44.0;
    /// A compact select's height.
    pub const SELECT_COMPACT_HEIGHT: f32 = 34.0;
    /// The least and the widest a small select at a settings row's end is.
    pub const SELECT_SMALL_LEAST: f32 = 128.0;
    /// Its widest.
    pub const SELECT_SMALL_MOST: f32 = 192.0;
    /// The least a medium one is.
    pub const SELECT_MEDIUM_LEAST: f32 = 176.0;
    /// Its widest.
    pub const SELECT_MEDIUM_MOST: f32 = 288.0;
    /// The least a wide one is.
    pub const SELECT_WIDE_LEAST: f32 = 288.0;
    /// Its widest.
    pub const SELECT_WIDE_MOST: f32 = 448.0;
    /// What a titled select adds to its chosen words' width: its padding, its caret and the room it leaves.
    pub const SELECT_HUG_PAD: f32 = 64.0;
    /// The square a select's caret stands in.
    pub const SELECT_CARET: f32 = 28.0;
    /// A button's height.
    pub const BUTTON_HEIGHT: f32 = 36.0;
    /// A small button's height.
    pub const BUTTON_SMALL_HEIGHT: f32 = 34.0;
    /// A compact button's height.
    pub const BUTTON_COMPACT_HEIGHT: f32 = 32.0;
    /// A tiny button's height.
    pub const BUTTON_TINY_HEIGHT: f32 = 26.0;
    /// A button's least width.
    pub const BUTTON_LEAST: f32 = 72.0;
    /// A small button's least width.
    pub const BUTTON_SMALL_LEAST: f32 = 56.0;
    /// A compact button's least width.
    pub const BUTTON_COMPACT_LEAST: f32 = 52.0;
    /// The room each side of a button's words.
    pub const BUTTON_PAD: f32 = 12.0;
    /// The same on a small and a compact button.
    pub const BUTTON_PAD_TIGHT: f32 = 10.0;
    /// The same on a tiny button.
    pub const BUTTON_PAD_TINY: f32 = 7.0;
    /// The room between a dialog's heading, the lines of its body and its buttons.
    pub const DIALOG_GAP: f32 = Space::M.px() + Space::Xxs.px();
    /// A menu's least width.
    pub const MENU_LEAST: f32 = 208.0;
    /// A menu's widest.
    pub const MENU_MOST: f32 = 344.0;
    /// A server header's popout's least width.
    pub const HEADER_POPOUT_WIDTH: f32 = 288.0;
    /// The room inside a server header's popout's card.
    pub const HEADER_POPOUT_INSET: f32 = 8.0;
    /// The room between a server header's popout's rows.
    pub const HEADER_POPOUT_GAP: f32 = 2.0;
    /// The room inside a menu's card.
    pub const MENU_INSET: f32 = 6.0;
    /// The room each side of a menu item's words.
    pub const MENU_ITEM_PAD: f32 = 8.0;
    /// The circle behind the mark a dialog opens with: 3rem.
    pub const DIALOG_MARK_CIRCLE: f32 = 48.0;
    /// A tooltip's widest.
    pub const TOOLTIP_MOST: f32 = 190.0;
    /// An alt text's tooltip's widest: 20rem.
    pub const TOOLTIP_ALT_MOST: f32 = 320.0;
    /// A link's address's tooltip's widest, its padding in: `xl`.
    pub const TOOLTIP_ADDRESS_MOST: f32 = 350.0;
    /// The room each side of a tooltip's words.
    pub const TOOLTIP_PAD_X: f32 = 10.0;
    /// The room above and below a tooltip's words.
    pub const TOOLTIP_PAD_Y: f32 = 7.0;
    /// The room between a tooltip and the control it names: `padding`.
    pub const TOOLTIP_GAP: f32 = 8.0;
    /// A menu whose rows carry a long name and a note under it, as a device's.
    pub const MENU_WIDE_WIDTH: f32 = 340.0;
    /// A submenu's width, beside the item that opens it.
    pub const SUBMENU_WIDTH: f32 = 240.0;
    /// The dot beside a channel with unread messages.
    pub const UNREAD_DOT: f32 = 8.0;
    /// How far before its row a list's unread pill stands, clear of the row's edge.
    pub const UNREAD_PILL_OUT: f32 = 4.0;
    /// The room between two rows of the channel list: 1.
    pub const LIST_ROW_GAP: f32 = 1.0;
    /// The room above a category's heading in the channel list.
    pub const LIST_HEADING_ABOVE: f32 = Space::Xs.px();
    /// The room above the channel list's first row and below its last.
    pub const PANE_LIST_PAD: f32 = Space::M.px();
    /// The rule between the threads row and the channels: a pad each side of its line.
    pub const PANE_RULE_HEIGHT: f32 = 2.0 * Space::S.px() + BORDER_WIDTH;
    /// The room between a channel's row and the people listed under it, and between them.
    pub const PANE_SEAT_GAP: f32 = Space::Xxs.px();
    /// A voice channel's count against its limit: its height, 1rem.
    pub const VOICE_COUNT_HEIGHT: f32 = 16.0;
    /// The cell of the members now in the room, its border within.
    pub const VOICE_COUNT_USERS: f32 = 28.0;
    /// The cell of the room's limit, on the selected ground.
    pub const VOICE_COUNT_LIMIT: f32 = 20.0;
    /// How far the limit cell's slanted edge reaches into the users' cell.
    pub const VOICE_COUNT_NOTCH: f32 = 5.0;
    /// The room between the count and the end of the row's content.
    pub const VOICE_COUNT_END: f32 = 4.0;
    /// How high the dimming at the top of a server's banner reaches, under the header's name.
    pub const BANNER_SHADE: f32 = 40.0;
    /// The server's name atop the channel list, and its banner picture's tallest share of the window's height.
    pub const BANNER_MOST_SHARE: f32 = 0.3;
    /// How far the list scrolls over the banner before the header's own ground is all in.
    pub const BANNER_FADE: f32 = 16.0;
    /// The header's ground once the banner has scrolled away.
    pub const BANNER_GROUND_OPACITY: f32 = 0.72;
    /// The accent bar down the left of a message that calls the reader.
    pub const CALLED_BAR: f32 = 2.0;
    /// A count of mentions on its pill: its height, and its least width.
    pub const MENTION_BADGE: f32 = 20.0;
    /// The room each side of a mention count inside its pill.
    pub const MENTION_BADGE_PAD_X: f32 = 6.0;
    /// The corners of a mention pill.
    pub const MENTION_BADGE_RADIUS: f32 = 6.0;
    /// How far a mention pill stands out past its tile's bottom end.
    pub const MENTION_BADGE_OUT: f32 = 4.0;
    /// The size a mention pill grows from as it arrives, as a share of its own.
    pub const MENTION_BADGE_FROM_SCALE: f32 = 0.85;
    /// The ring of the rail's ground cut round a badge, parting it from its tile.
    pub const BADGE_CUTOUT: f32 = 3.0;
    /// A menu item's height.
    pub const MENU_ITEM_HEIGHT: f32 = 32.0;
    /// The server rail at the window's edge.
    pub const RAIL_WIDTH: f32 = 72.0;
    /// The server pane beside the rail at its narrowest: what its user panel's controls need.
    pub const PANE_LEAST: f32 = 248.0;
    /// The server pane's width before a person drags it.
    pub const PANE_WIDTH: f32 = 320.0;
    /// The widest the server pane may be dragged.
    pub const PANE_MOST: f32 = 480.0;
    /// The narrowest the content is left beside the rail and a docked pane: narrower, the pane folds into a drawer.
    pub const CONTENT_LEAST: f32 = 360.0;
    /// The button that clears a search field, a square set in the field's end.
    pub const FIELD_CLEAR: f32 = 28.0;
    /// The search field in a header's toolbar, at its widest.
    pub const SEARCH_FIELD_WIDTH: f32 = 244.0;
    /// The search field in a header with room for it and no more.
    pub const SEARCH_FIELD_MEDIUM: f32 = 144.0;
    /// What a compact header keeps for its title and way back when its search field opens over the buttons: the field
    /// is the header's width less this, at most [`SEARCH_FIELD_WIDTH`].
    pub const SEARCH_COMPACT_ROOM: f32 = 128.0;
    /// The search field's height.
    pub const SEARCH_FIELD_HEIGHT: f32 = 36.0;
    /// The room between the header's search field's edge and its magnifier, and at its end.
    pub const SEARCH_FIELD_PAD: f32 = 10.0;
    /// The scope's badge at the magnifier's corner: its side.
    pub const SEARCH_SCOPE_BADGE: f32 = 12.0;
    /// How far the scope's badge stands out past the magnifier's bottom-start corner.
    pub const SEARCH_SCOPE_BADGE_OUT: f32 = 4.0;
    /// The glyph inside the scope's badge.
    pub const SEARCH_SCOPE_BADGE_GLYPH: f32 = 8.0;
    /// The room between the search field and the suggestions hung under it.
    pub const SUGGEST_GAP: f32 = 8.0;
    /// The narrowest the suggestions are, the field's width where wider.
    pub const SUGGEST_LEAST: f32 = 380.0;
    /// The widest the suggestions are.
    pub const SUGGEST_MOST: f32 = 480.0;
    /// What the window keeps free beside the suggestions, each side, 16, so they are at most the window less 32.
    pub const SUGGEST_EDGE: f32 = 16.0;
    /// The room above and below an entry's words, and the room round a key's chip.
    pub const SUGGEST_PAD_Y: f32 = 3.0;
    /// The room above and below a section's heading.
    pub const SUGGEST_HEADING_PAD_Y: f32 = 2.0;
    /// The room between a section's heading and its first entry, besides the heading's own.
    pub const SUGGEST_HEADING_BELOW: f32 = 2.0;
    /// The icon before a section's heading.
    pub const SUGGEST_HEADING_ICON: f32 = 14.0;
    /// The icon before the keys' heading, smaller than another section's.
    pub const SUGGEST_KEYS_ICON: f32 = 12.0;
    /// The trash can in the recent searches' Clear.
    pub const SUGGEST_CLEAR_ICON: f32 = 10.0;
    /// The recent searches' Clear's corners.
    pub const SUGGEST_CLEAR_RADIUS: f32 = 3.0;
    /// A channel's icon in an entry.
    pub const SUGGEST_CHANNEL_ICON: f32 = 20.0;
    /// The width a header keeps for its title and way back before any of its toolbar.
    pub const TOOLBAR_BASE: f32 = 360.0;
    /// The room each toolbar button takes from a header's width, the gap beside it counted.
    pub const TOOLBAR_SLOT: f32 = 40.0;
    /// The room either side of the bullet between a channel's name and its topic in the header.
    pub const HEADER_TOPIC_GAP: f32 = 8.0;
    /// The room kept after a header's topic.
    pub const HEADER_TOPIC_END: f32 = 20.0;
    /// How far a header's topic fades into the header's ground where it is cut.
    pub const HEADER_TOPIC_FADE: f32 = 40.0;
    /// The members column beside the content: fixed width.
    pub const MEMBERS_WIDTH: f32 = 264.0;
    /// The room between a member's picture and their name in the members column's row.
    pub const MEMBERS_ROW_GAP: f32 = 10.0;
    /// An offline member's row in the members column, drawn at this while the pointer is off it and nothing it opens
    /// is open; the account's own row is never dimmed.
    pub const MEMBERS_DIM: f32 = 0.3;
    /// The search's results beside the content, in the members column's place.
    pub const SEARCH_RESULTS_WIDTH: f32 = 420.0;
    /// A field that sits at the end of a setting's row, as the Do not disturb choice does.
    pub const SETTING_FIELD_WIDTH: f32 = 190.0;
    /// The field of a custom value beside its slider: an invite's number of people, a share's bitrate.
    pub const CUSTOM_FIELD_WIDTH: f32 = 72.0;
    /// The room a field keeps clear at its end for the unit laid over it: "Verbindungen" at the small size, padded.
    pub const FIELD_UNIT_ROOM: f32 = 104.0;
    /// The thread beside the channel in the content area, as the canvas has it.
    pub const THREAD_WIDTH: f32 = 360.0;
    /// The least room a channel keeps beside its thread: with less, the members column goes while the thread is open, and
    /// where the thread alone fits it covers the channel.
    pub const THREAD_CHANNEL_LEAST: f32 = 420.0;
    /// A call's chat column beside it as it starts, after a reset, and at its narrowest, as Sharkord's.
    pub const CALL_CHAT_LEAST: f32 = 360.0;
    /// The widest a call's chat column may be dragged, as Sharkord's.
    pub const CALL_CHAT_MOST: f32 = 600.0;
    /// The dot on a call header's Chat button while its channel holds unread messages, and the ring of ground round it.
    pub const CALL_CHAT_DOT: f32 = 8.0;
    /// The ring of ground round [`CALL_CHAT_DOT`], parting it from the button.
    pub const CALL_CHAT_DOT_RING: f32 = 2.0;
    /// The room either side of a text channel's messages; [`MESSAGE_SIDE_NARROW`] in a narrow content.
    pub const MESSAGE_SIDE: f32 = 16.0;
    /// The same, where the content is narrower than [`MESSAGE_SIDE_NARROW_BELOW`].
    pub const MESSAGE_SIDE_NARROW: f32 = 12.0;
    /// The content's width under which a text channel's sides narrow.
    pub const MESSAGE_SIDE_NARROW_BELOW: f32 = 480.0;
    /// The space above and below each message, inside what its row measures.
    pub const MESSAGE_PAD: f32 = 2.0;
    /// A day line's height.
    pub const DAY_LINE: f32 = 20.0;
    /// The room each side of a day line.
    pub const DAY_LINE_PAD: f32 = 20.0;
    /// The space above a day line; the message under it adds none of its own between runs.
    pub const DAY_LINE_ABOVE: f32 = 16.0;
    /// The space under a day line, above the message it opens.
    pub const DAY_LINE_BELOW: f32 = 16.0;
    /// A button on the bar over a hovered message.
    pub const MESSAGE_TOOL: f32 = 28.0;
    /// The room round the buttons of that bar, inside its border.
    pub const MESSAGE_BAR_PAD: f32 = 2.0;
    /// How far in from the row's right edge that bar stands.
    pub const MESSAGE_BAR_RIGHT: f32 = 14.0;
    /// How far that bar rises over the top of its row.
    pub const MESSAGE_BAR_RISE: f32 = 12.0;
    /// The room under a conversation's introduction, below its last words.
    pub const DM_INTRO_BOTTOM: f32 = 32.0;
    /// The space between the parts of a conversation's introduction: its picture, its name, its words.
    pub const DM_INTRO_GAP: f32 = 19.0;
    /// The extra space between a conversation's introduction's name and its words.
    pub const DM_INTRO_SPACE: f32 = 5.0;
    /// The room each side of a day line's label, between it and the rules.
    pub const DAY_LABEL_PAD: f32 = 12.0;
    /// The thickness of the rules of a day line and of the New line.
    pub const DIVIDER_RULE: f32 = 2.0;
    /// How strongly a day line's rules show, as a share of their colour.
    pub const DIVIDER_RULE_OPACITY: f32 = 0.3;
    /// How strongly the rules of a day line that carries New, and of the New line, show.
    pub const UNREAD_RULE_OPACITY: f32 = 0.4;
    /// The New line's height when it stands alone.
    pub const NEW_LINE: f32 = 16.0;
    /// The room each side of the New line.
    pub const NEW_LINE_PAD: f32 = 16.0;
    /// The space above the New line.
    pub const NEW_LINE_ABOVE: f32 = 9.0;
    /// The space under the New line, above the message it opens.
    pub const NEW_LINE_BELOW: f32 = 9.0;
    /// The room each side of the New tag's word.
    pub const NEW_TAG_PAD: f32 = 8.0;
    /// The corners of the New tag.
    pub const NEW_TAG_RADIUS: f32 = 3.0;
    /// How strongly the New tag's ground shows.
    pub const NEW_TAG_OPACITY: f32 = 0.9;
    /// The room between the New tag's letters.
    pub const NEW_TAG_TRACKING: f32 = 0.5;
    /// The grip over the rule between the pane and the content that a pointer drags to resize the pane.
    pub const SPLITTER_GRIP: f32 = 8.0;
    /// The accent line a drag draws where it would land: down a splitter's grip while held, across a list's gap.
    pub const DRAG_LINE: f32 = 2.0;
    /// How far the pointer moves with the button held before a press on a row becomes a drag of it.
    pub const DRAG_START: f32 = 4.0;
    /// How near a list's top or bottom edge a drag held there scrolls the list toward it.
    pub const DRAG_EDGE: f32 = 32.0;
    /// How fast a drag held at a list's edge scrolls it, in pixels a second; slower the farther from the edge.
    pub const DRAG_SCROLL: f32 = 600.0;
    /// How far a finger may move on a press before it is no longer a long press.
    pub const LONG_PRESS_SLOP: f32 = 10.0;
    /// The widest a settings page shown alone stands, its gutters included, as phone page.
    pub const SETTINGS_MOBILE_PAGE_MOST: f32 = 696.0;
    /// The pane's header (the server's name) and the content's header.
    pub const PANE_HEADER_HEIGHT: f32 = 56.0;
    /// The content header's height at the mobile shape.
    pub const PANE_HEADER_HEIGHT_MOBILE: f32 = 64.0;
    /// A phone header's round filled button.
    pub const ROUND_TOOL: f32 = 40.0;
    /// The height of a settings card's header, beside the page's list.
    pub const SETTINGS_HEADER_HEIGHT: f32 = 60.0;
    /// The same where the card is the whole window and the header is narrower.
    pub const SETTINGS_HEADER_NARROW_HEIGHT: f32 = 56.0;
    /// The button that closes settings, a square.
    pub const SETTINGS_CLOSE_SIZE: f32 = 34.0;
    /// The Back button of a page shown alone.
    pub const SETTINGS_BACK_HEIGHT: f32 = 32.0;
    /// The settings list's search field.
    pub const SETTINGS_SEARCH_HEIGHT: f32 = 34.0;
    /// The settings search's empty state: its least height.
    pub const SETTINGS_EMPTY_HEIGHT: f32 = 128.0;
    /// Its widest.
    pub const SETTINGS_EMPTY_WIDTH: f32 = 320.0;
    /// Appearance's messages preview: a card this tall, what does not fit cut off.
    pub const MESSAGES_PREVIEW_HEIGHT: f32 = 176.0;
    /// The fade at that card's foot into its ground.
    pub const MESSAGES_PREVIEW_FADE: f32 = 32.0;
    /// A base theme's circle on Themes.
    pub const THEME_CIRCLE: f32 = 56.0;
    /// Its edge.
    pub const THEME_CIRCLE_EDGE: f32 = 2.0;
    /// The icon on a settings list's item, drawn in 1.25rem box.
    pub const SETTINGS_NAV_ICON: f32 = 20.0;
    /// The room between a settings list's items, and between a group's title and its first: 0.1875rem.
    pub const SETTINGS_NAV_GAP: f32 = 3.0;
    /// Under a settings list group's title: 0.1875rem padding and 0.0625rem margin.
    pub const SETTINGS_NAV_TITLE_BELOW: f32 = 4.0;
    /// A settings page's pill in that list.
    pub const NAV_ITEM_HEIGHT: f32 = 34.0;
    /// A switch's track.
    pub const SWITCH_WIDTH: f32 = 44.0;
    /// The switch's track height.
    pub const SWITCH_HEIGHT: f32 = 24.0;
    /// The knob on it.
    pub const SWITCH_KNOB: f32 = 20.0;
    /// The room round a switch's knob: what the knob leaves of the track's height.
    pub const SWITCH_PAD: f32 = (SWITCH_HEIGHT - SWITCH_KNOB) / 2.0;
    /// A slider's rail, the line its handle runs along.
    pub const SLIDER_RAIL: f32 = 6.0;
    /// The round handle on it.
    pub const SLIDER_HANDLE: f32 = 16.0;
    /// A slider's height, its handle and the room a pointer takes it in.
    pub const SLIDER_HEIGHT: f32 = 26.0;
    /// A slider handle's edge.
    pub const SLIDER_HANDLE_EDGE: f32 = 2.0;
    /// A slider's handle while dragged is drawn this much larger.
    pub const SLIDER_DRAG_SCALE: f32 = 1.06;
    /// The dash under a step slider's rail at each stop, as mark: its height.
    pub const SLIDER_DASH: f32 = 8.0;
    /// Its width.
    pub const SLIDER_DASH_WIDTH: f32 = 2.0;
    /// The room between a stop's dash and its figure under it.
    pub const SLIDER_DASH_GAP: f32 = 3.0;
    /// The room a slider's marks take above its rail.
    pub const SLIDER_MARK_SPACE: f32 = 24.0;
    /// The square reset button in a slider's heading.
    pub const SLIDER_RESET: f32 = 24.0;
    /// The least width of a settings row's slider beside its name: 14rem.
    pub const SLIDER_ROW_LEAST: f32 = 224.0;
    /// The width it asks for there: 18rem.
    pub const SLIDER_ROW_WANTED: f32 = 288.0;
    /// The figure beside a volume's slider, room for "100 %".
    pub const VOLUME_FIGURE: f32 = 44.0;
    /// A radio mark's ring.
    pub const RADIO_SIZE: f32 = 18.0;
    /// The thickness of a radio mark's ring.
    pub const RADIO_RING: f32 = 0.9;
    /// A check box's side, beside a choice of which any are taken.
    pub const CHECK_BOX: f32 = 24.0;
    /// The small check box's side.
    pub const CHECK_BOX_SMALL: f32 = 18.0;
    /// The edge of a check box not ticked.
    pub const CHECK_BOX_EDGE: f32 = 1.0;
    /// The check inside a checked box.
    pub const CHECK_MARK: f32 = 18.0;
    /// The check inside a checked small box: three quarters of the box rounded down.
    pub const CHECK_MARK_SMALL: f32 = 13.0;
    /// A check box's corners: rounded, never so far as to read as a radio's circle.
    pub const CHECK_BOX_RADIUS: f32 = 3.0;
    /// The dot a chosen radio mark holds.
    pub const RADIO_DOT: f32 = 7.2;
    /// The mark on a switch's knob while on.
    pub const SWITCH_CHECK: f32 = 12.0;
    /// The mark on a switch's knob while off.
    pub const SWITCH_CROSS: f32 = 10.0;
    /// A segmented track's corners.
    pub const SEGMENT_RADIUS: f32 = 10.0;
    /// The room round a segmented track's tabs.
    pub const SEGMENT_PAD: f32 = 3.0;
    /// The keyboard's focus ring, drawn outside the control at its corners plus this.
    pub const FOCUS_RING: f32 = 4.0;
    /// A dialog's close button.
    pub const CLOSE_SIZE: f32 = 32.0;
    /// A button, field, select, switch or menu item that cannot be used is drawn at this.
    pub const CONTROL_DIM: f32 = 0.5;
    /// A slider that cannot be used is drawn at this.
    pub const SLIDER_DIM: f32 = 0.55;
    /// A radio that cannot be used is drawn at this.
    pub const RADIO_DIM: f32 = 0.55;
    /// A check box that cannot be used is drawn at this.
    pub const CHECK_DIM: f32 = 0.6;
    /// A menu's divider is drawn at this.
    pub const MENU_RULE_DIM: f32 = 0.55;
    /// A dialog's close button that cannot be used is drawn at this.
    pub const CLOSE_DIM: f32 = 0.5;
    /// A dialog's close button while pressed is drawn at this.
    pub const CLOSE_PRESSED_DIM: f32 = 0.8;
    /// The column of cards on a settings page made of cards: this device's pages and a server's About.
    pub const DEVICE_COLUMN_WIDTH: f32 = 440.0;
    /// The camera's preview on the voice settings page: 16:9 across that column, inside its box's edge and row inset.
    pub const CAMERA_PREVIEW_HEIGHT: f32 = (DEVICE_COLUMN_WIDTH - 2.0 * (BORDER_WIDTH + ROW_INSET)) * 9.0 / 16.0;
    /// The bar that shows how loud the microphone is.
    pub const LEVEL_BAR_HEIGHT: f32 = 8.0;
    /// The mark on that bar where the noise gate opens.
    pub const LEVEL_MARK_WIDTH: f32 = 2.0;
    /// The circle that turns while something is waited for.
    pub const SPINNER_SIZE: f32 = 28.0;
    /// The most of a licence's text About Chatkord shows before it scrolls.
    pub const LICENCE_TEXT_HEIGHT: f32 = 220.0;
    /// The most of a debug report the dialog lists before it scrolls.
    pub const REPORT_TEXT_HEIGHT: f32 = 320.0;
    /// The hue strip under that area.
    pub const COLOUR_PICKER_HUE_HEIGHT: f32 = 14.0;
    /// The round handle on the area and on the strip.
    pub const COLOUR_PICKER_HANDLE: f32 = 14.0;
    /// The thickness of the ring round that handle.
    pub const COLOUR_PICKER_HANDLE_RING: f32 = 2.0;
    /// The panel that holds the colour picker.
    pub const COLOUR_PICKER_WIDTH: f32 = 268.0;
    /// The zoom's percent between its − and +, so the buttons stay put as it changes.
    pub const ZOOM_FIGURE: f32 = 56.0;
    /// The least width a row's name keeps beside its buttons; narrower, the buttons go on a line under it.
    pub const ROW_WORDS_LEAST: f32 = 160.0;
    /// The list of a server's roles or channels on its page, beside the editor of the one chosen.
    pub const ROLE_LIST_WIDTH: f32 = 280.0;
    /// The widest a wide settings page stands: the list of roles or channels, its gap and the editor beside it.
    pub const SETTINGS_WIDE_MOST: f32 = 1040.0;
    /// The side inset of a row in a box: a settings row, a table row, a menu-like row.
    pub const ROW_INSET: f32 = Space::M.px() + Space::Xxs.px();
    /// The emoji table's Added by column: the adder's picture and name.
    pub const EMOJI_BY_WIDTH: f32 = 220.0;
    /// The emoji table's column of a row's two buttons, Rename and Delete.
    pub const EMOJI_ACTIONS_WIDTH: f32 = 72.0;
    /// A row of the list of conversations or of threads.
    pub const ROLL_ROW_HEIGHT: f32 = 64.0;
    /// The same where it carries a note under its preview: a thread's replies and channel.
    pub const ROLL_ROW_NOTED_HEIGHT: f32 = 84.0;
    /// A row of those lists.
    pub const SETTINGS_ROW_HEIGHT: f32 = 44.0;
    /// A category's heading in the channels list.
    pub const SETTINGS_HEADING_ROW_HEIGHT: f32 = 38.0;
    /// The swatch that opens the colour picker, as wide as it is long.
    pub const SWATCH_WIDTH: f32 = 64.0;
    /// The least room Appearance keeps for its preview beside the form; with less, the preview goes under it.
    pub const PREVIEW_COLUMN_LEAST: f32 = 320.0;
    /// The room inside a choice's pill on a track, either side of its words.
    pub const CHOICE_INSET: f32 = Space::M.px() + Space::Xxs.px();
    /// A small button inside a field, such as Copy in a copied value's.
    pub const INLINE_ACTION_HEIGHT: f32 = 30.0;
    /// A panel in the content area: a server's sign-in, its connecting and not-answering notices.
    pub const PANEL_WIDTH: f32 = 380.0;
    /// A tile of the rail, a server's picture centred in it.
    pub const RAIL_TILE: f32 = 48.0;
    /// The room between the rail's tiles.
    pub const RAIL_GAP: f32 = 6.0;
    /// The pill's height at the chosen item's edge on the rail.
    pub const RAIL_PILL_CHOSEN: f32 = 40.0;
    /// The pill's height beside an item the pointer, or the keyboard's focus, is on.
    pub const RAIL_PILL_POINTED: f32 = 20.0;
    /// The pill's height beside an item with unread messages.
    pub const RAIL_PILL_UNREAD: f32 = 8.0;
    /// The width of the track the pill moves in, at the rail's start edge.
    pub const RAIL_PILL_TRACK: f32 = 8.0;
    /// The pill's width.
    pub const RAIL_PILL_WIDTH: f32 = 5.6;
    /// How far the track stands outside the rail's start edge.
    pub const RAIL_PILL_OUT: f32 = 2.4;
    /// The share of a tile's side its corners are rounded by while it is chosen, pointed at or has its menu open.
    pub const RAIL_SQUARE_SHARE: f32 = 0.3;
    /// The room between the servers listed under an open folder's head.
    pub const RAIL_FOLDER_GAP: f32 = 1.0;
    /// The width of the ground an open folder's head and servers stand on.
    pub const RAIL_FOLDER_GROUND: f32 = 52.0;
    /// The share of a tile's side the open folder's ground is rounded by.
    pub const RAIL_FOLDER_GROUND_SHARE: f32 = 0.32;
    /// The share of a tile's side a folder's tile is rounded by under the pointer or while a server in it is shown.
    pub const RAIL_FOLDER_POINTED_SHARE: f32 = 0.24;
    /// How much larger a closed folder's ground grows under the pointer.
    pub const RAIL_FOLDER_POINTED_SCALE: f32 = 1.03;
    /// The room round the grid of a closed folder's servers.
    pub const RAIL_FOLDER_GRID_PAD: f32 = 4.0;
    /// The room between its servers.
    pub const RAIL_FOLDER_GRID_GAP: f32 = 2.0;
    /// The share of the folder tile's own corners a server's picture in its grid is rounded by.
    pub const RAIL_FOLDER_MINI_SHARE: f32 = 0.38;
    /// The open folder's icon.
    pub const RAIL_FOLDER_ICON: f32 = 24.0;
    /// The line a drop on the rail shows above or below a tile: its height.
    pub const RAIL_DROP_LINE: f32 = 2.0;
    /// The ring a drop onto a tile shows round it: its width, and how far it stands out.
    pub const RAIL_DROP_RING: f32 = 2.0;
    /// The room above the rail's first row.
    pub const RAIL_TOP_PAD: f32 = 4.0;
    /// The room under the rail's last row, beside what the user panel covers.
    pub const RAIL_FOOT_PAD: f32 = 8.0;
    /// The rule between the conversations and the servers: its width.
    pub const RAIL_DIVIDER_WIDTH: f32 = 32.0;
    /// Its height.
    pub const RAIL_DIVIDER_HEIGHT: f32 = 2.0;
    /// Its corners.
    pub const RAIL_DIVIDER_RADIUS: f32 = 1.0;
    /// How far above its place a conversation's row starts as it arrives and ends as it leaves.
    pub const RAIL_DM_SLIDE: f32 = 88.0;
    /// The ring of a badge on a server that cannot be reached: its size.
    pub const RAIL_ERROR_MARK: f32 = 16.0;
    /// How far the call badge stands out past its tile's top end.
    pub const RAIL_CALL_OUT: f32 = 6.0;
    /// The icon in the call badge.
    pub const RAIL_CALL_ICON: f32 = 12.0;
    /// The "New" pill's distance from the rail's edge.
    pub const NEW_PILL_EDGE: f32 = 8.0;
    /// The room above and below the "New" pill's word.
    pub const NEW_PILL_PAD_Y: f32 = 4.0;
    /// The room each side of the "New" pill's word.
    pub const NEW_PILL_PAD_X: f32 = 12.0;
    /// How far the "New" pill starts off its edge as it arrives.
    pub const NEW_PILL_SHIFT: f32 = 10.0;
    /// The size the "New" pill grows from as it arrives, as a share of its own.
    pub const NEW_PILL_FROM_SCALE: f32 = 0.96;
    /// The size the "New" pill grows to under the pointer, as a share of its own.
    pub const NEW_PILL_POINTED_SCALE: f32 = 1.05;
    /// How far clear of the rail's edge a click on the "New" pill scrolls its row.
    pub const NEW_PILL_CLEAR: f32 = 12.0;
    /// The widest a rail tile's tooltip content is, and the fixed width it is set at.
    pub const RAIL_TIP_WIDTH: f32 = 260.0;
    /// The least it is.
    pub const RAIL_TIP_LEAST: f32 = 220.0;
    /// The room between the lines of a rail tooltip.
    pub const RAIL_TIP_GAP: f32 = 6.0;
    /// A face in a rail tooltip's voice rows.
    pub const RAIL_TIP_FACE: f32 = 28.0;
    /// How far apart a rail tooltip's faces start: the face less its overlap.
    pub const RAIL_TIP_STEP: f32 = 18.0;
    /// The ring of the tooltip's ground round each face.
    pub const RAIL_TIP_RING: f32 = 1.0;
    /// The room between a rail tooltip's rows.
    pub const RAIL_TIP_ROW_GAP: f32 = 6.0;
    /// A face in the row a folded category, or the call's channel under it, shows its people as.
    pub const FOLDED_FACE: f32 = 28.0;
    /// How much of a folded row's face the next one covers, as a share of its side.
    pub const FOLDED_FACE_OVERLAP_SHARE: f32 = 0.35;
    /// The ring of the pane's ground round each of those faces.
    pub const FOLDED_FACE_RING: f32 = 1.4;
    /// The room each side of a folded category's row of faces, and the end of the call's channel's.
    pub const FOLDED_ROW_MARGIN: f32 = Space::S.px();
    /// The room round what such a row holds: along the row.
    pub const FOLDED_ROW_PAD_X: f32 = Space::S.px();
    /// The room above and below what it holds.
    pub const FOLDED_ROW_PAD_Y: f32 = Space::Xs.px();
    /// The room between its speaker and its faces.
    pub const FOLDED_ROW_GAP: f32 = Space::XsPlus.px();
    /// How far the call's channel's row of faces starts in, and the room above it.
    pub const FOLDED_CHANNEL_MARGIN_START: f32 = Space::Xl.px();
    /// The room above the call's channel's row of faces.
    pub const FOLDED_CHANNEL_MARGIN_TOP: f32 = Space::Xs.px();
    /// A role's colour as a dot: in the list of roles, in a member's Roles menu and at the head of the role's editor.
    pub const COLOUR_DOT: f32 = 10.0;
    /// The badge for voice activity on a server, at its tile's top end.
    pub const RAIL_CALL_MARK: f32 = 20.0;
    /// How faint a server not signed in is drawn.
    pub const RAIL_DIM: f32 = 0.45;
    /// How faint a muted conversation's tile is drawn: its own, not the dim of a server not signed in.
    pub const RAIL_MUTED_DIM: f32 = 0.5;
    /// The room between the online count and the member count in a rail tooltip.
    pub const RAIL_TIP_STAT_GAP: f32 = 10.0;
    /// The bar that stands for the online count while it loads: its width.
    pub const RAIL_TIP_ONLINE_BAR: f32 = 34.0;
    /// The bar that stands for the member count while it loads: its width.
    pub const RAIL_TIP_MEMBERS_BAR: f32 = 40.0;
    /// The height of both bars; their corners are a pill's, half of it.
    pub const RAIL_TIP_BAR_HEIGHT: f32 = 11.0;
    /// The corners of both bars.
    pub const RAIL_TIP_BAR_RADIUS: f32 = RAIL_TIP_BAR_HEIGHT / 2.0;
    /// The room beside the rail and the pane's edge the floating user panel keeps, at its sides.
    pub const USER_PANEL_SIDE: f32 = 6.0;
    /// The room under the floating user panel.
    pub const USER_PANEL_BOTTOM: f32 = 7.0;
    /// The user panel's corners.
    pub const USER_PANEL_RADIUS: f32 = 8.0;
    /// The user panel's person row: its least height.
    pub const USER_PANEL_ROW: f32 = 58.0;
    /// The room above and below the user panel's row.
    pub const USER_PANEL_PAD_Y: f32 = 13.0;
    /// The room before the user panel's picture.
    pub const USER_PANEL_PAD_START: f32 = 14.0;
    /// The room after the user panel's last button.
    pub const USER_PANEL_PAD_END: f32 = 8.0;
    /// The room between the user panel's person and its buttons.
    pub const USER_PANEL_GAP: f32 = 12.0;
    /// A user panel button, a square.
    pub const USER_PANEL_BUTTON: f32 = 32.0;
    /// The corners of a user panel button.
    pub const USER_PANEL_BUTTON_RADIUS: f32 = 6.0;
    /// The room between the user panel's buttons.
    pub const USER_PANEL_BUTTON_GAP: f32 = 4.0;
    /// The icon in a user panel button.
    pub const USER_PANEL_BUTTON_ICON: f32 = 20.0;
    /// The picture in the user panel.
    pub const USER_PANEL_AVATAR: f32 = 32.0;
    /// How far the wash under the pointer reaches past the user panel's person, on every side.
    pub const USER_PANEL_WASH_INSET: f32 = 4.0;
    /// The corners of that wash.
    pub const USER_PANEL_WASH_RADIUS: f32 = 10.0;
    /// The room inside the call card, on every side.
    pub const CALL_CARD_PAD: f32 = 8.0;
    /// The room between the call card's lines.
    pub const CALL_CARD_GAP: f32 = 12.0;
    /// The room between the call card's signal and its words.
    pub const CALL_CARD_ROW_GAP: f32 = 8.0;
    /// The box the signal's glyph stands in.
    pub const SIGNAL_BOX: f32 = 24.0;
    /// A button of the call card, a square.
    pub const CALL_CARD_BUTTON: f32 = 32.0;
    /// The room between the call card's buttons.
    pub const CALL_CARD_BUTTON_GAP: f32 = 8.0;
    /// A camera or share button of the call card, a square.
    pub const CALL_CARD_MEDIA: f32 = 32.0;
    /// The room between those.
    pub const CALL_CARD_MEDIA_GAP: f32 = 4.0;
    /// The custom status dialog's width, as medium.
    pub const CUSTOM_STATUS_WIDTH: f32 = 457.0;
    /// The round button that opens the custom status' emoji picker.
    pub const CUSTOM_STATUS_EMOJI: f32 = 32.0;
    /// The bottom bar at the mobile shape, its edge not counted.
    pub const BOTTOM_BAR_HEIGHT: f32 = 60.0;
    /// The icon of a bottom bar tab.
    pub const BOTTOM_TAB_ICON: f32 = 24.0;
    /// The room between a tab's icon and its label.
    pub const BOTTOM_TAB_GAP: f32 = 4.0;
    /// The room round a tab.
    pub const BOTTOM_TAB_PAD: f32 = 8.0;
    /// The room above Home's list of conversations.
    pub const HOME_LIST_PAD_TOP: f32 = 16.0;
    /// The room each side of and under Home's list.
    pub const HOME_LIST_PAD: f32 = 8.0;
    /// The room between Home's heading and its rows, and between rows.
    pub const HOME_LIST_GAP: f32 = 8.0;
    /// Home's heading row's height.
    pub const HOME_HEADING: f32 = 24.0;
    /// A conversation's row on Home.
    pub const HOME_ROW: f32 = 42.0;
    /// The room each side of a row's contents.
    pub const HOME_ROW_PAD: f32 = 8.0;
    /// The room between a row's picture and its words.
    pub const HOME_ROW_GAP: f32 = 12.0;
    /// The pill that marks an unread conversation of Home: its width and its height.
    pub const HOME_UNREAD_PILL: f32 = 8.0;
    /// How far before a row's start an unread conversation's pill begins.
    pub const HOME_UNREAD_PILL_OUT: f32 = 12.0;
    /// A favourite's row in the Favourites list.
    pub const FAVOURITE_ROW: f32 = 36.0;
    /// How much of its colour a muted favourite keeps.
    pub const FAVOURITE_MUTED_OPACITY: f32 = 0.5;
    /// A category's heading in the Favourites list.
    pub const FAVOURITE_HEADING: f32 = 32.0;
    /// The room above and below a line of the Favourites list: a favourite's, a heading's, a server's note.
    pub const FAVOURITE_PAD_Y: f32 = 6.0;
    /// The round badge at a favourite's picture's lower end that holds its channel's glyph.
    pub const FAVOURITE_BADGE: f32 = 14.0;
    /// How tall the list of the Add favorite channels dialog is before it scrolls.
    pub const FAVOURITE_ADD_LIST: f32 = 320.0;
    /// The caret bar of a heading in the empty Favourites list's loading skeleton: 0.75rem.
    pub const FAVOURITE_SKELETON_CARET: f32 = 12.0;
    /// A heading's label bar in that skeleton, its height: 0.625rem.
    pub const FAVOURITE_SKELETON_HEADING: f32 = 10.0;
    /// A row's icon bar in that skeleton: 1.25rem.
    pub const FAVOURITE_SKELETON_ICON: f32 = 20.0;
    /// A row's label bar in that skeleton, its height: 0.75rem.
    pub const FAVOURITE_SKELETON_LABEL: f32 = 12.0;
    /// The dot of a row of the status menu.
    pub const STATUS_MENU_DOT: f32 = 14.0;
    /// The caret that ends a status menu row that opens its durations.
    pub const STATUS_MENU_CARET: f32 = 14.0;
    /// How far the status menu stands from the card whose status row opens it: 8 from the row's end and its
    /// 16 margin, less the room the row stands inside the card's foot.
    pub const STATUS_MENU_AWAY: f32 = 8.0 + 16.0 - PERSON_CARD_FOOT_SIDE;
    /// How far the durations of a status stand from the status menu's row that opens them.
    pub const STATUS_EXPIRY_AWAY: f32 = 6.0;
    /// The room between the keys of a key hint.
    pub const KEY_HINT_GAP: f32 = 2.0;
    /// A key's cap: its least width and its height.
    pub const KEY_CAP_LEAST: f32 = 20.0;
    /// A key's cap: its height.
    pub const KEY_CAP_HEIGHT: f32 = 20.0;
    /// The room each side of a key's letters.
    pub const KEY_CAP_PAD_X: f32 = 5.0;
    /// A key cap's corners.
    pub const KEY_CAP_RADIUS: f32 = 4.0;
    /// The room between a tooltip's label and its key hint.
    pub const KEY_HINT_TIP_GAP: f32 = 6.0;
    /// The quick switcher's box: its widest, at most the window's.
    pub const QUICK_WIDTH: f32 = 576.0;
    /// Its list's height, which does not change with the count.
    pub const QUICK_LIST: f32 = 320.0;
    /// Its box's corners.
    pub const QUICK_RADIUS: f32 = 12.0;
    /// The room round its field.
    pub const QUICK_FIELD_BAND: f32 = 12.0;
    /// Its field's least height.
    pub const QUICK_FIELD_HEIGHT: f32 = 44.0;
    /// Its field's corners.
    pub const QUICK_FIELD_RADIUS: f32 = 8.0;
    /// The room each side of a section and above its first, below its last.
    pub const QUICK_SECTION_PAD: f32 = 4.0;
    /// A section's heading: the room above and below its words, and each side of them.
    pub const QUICK_HEADING_PAD_Y: f32 = 4.0;
    /// See [`QUICK_HEADING_PAD_Y`].
    pub const QUICK_HEADING_PAD_X: f32 = 8.0;
    /// The room under a heading.
    pub const QUICK_HEADING_BELOW: f32 = 2.0;
    /// A row's height.
    pub const QUICK_ROW: f32 = 36.0;
    /// A row's corners.
    pub const QUICK_ROW_RADIUS: f32 = 4.0;
    /// The room between rows.
    pub const QUICK_ROW_GAP: f32 = 2.0;
    /// The room each side of a row's contents.
    pub const QUICK_ROW_PAD: f32 = 8.0;
    /// The room between a row's picture and its words.
    pub const QUICK_ROW_FACE_GAP: f32 = 10.0;
    /// A row's picture.
    pub const QUICK_FACE: f32 = 24.0;
    /// The room after a row's title before its badge and second words.
    pub const QUICK_TITLE_GAP: f32 = 6.0;
    /// The most a row's server name is wide.
    pub const QUICK_SERVER_MOST: f32 = 160.0;
    /// The glyph's badge on a channel row's server picture, and how far it stands out past the picture's corner.
    pub const QUICK_BADGE: f32 = 13.5;
    /// See [`QUICK_BADGE`].
    pub const QUICK_BADGE_OUT: f32 = 2.25;
    /// The glyph in that badge.
    pub const QUICK_BADGE_GLYPH: f32 = 9.0;
    /// A settings page's, Home's or a link's icon in its row.
    pub const QUICK_ICON: f32 = 20.0;
    /// The footer's room above and below its words, and each side.
    pub const QUICK_FOOTER_PAD_Y: f32 = 8.0;
    /// See [`QUICK_FOOTER_PAD_Y`].
    pub const QUICK_FOOTER_PAD_X: f32 = 12.0;
    /// A prefix's cap in the footer: its height and least width.
    pub const QUICK_PREFIX_CAP: f32 = 20.0;
    /// The room each side of a prefix's letter.
    pub const QUICK_PREFIX_CAP_PAD: f32 = 4.0;
    /// The room between the footer's words and its caps.
    pub const QUICK_FOOTER_GAP: f32 = 4.0;
    /// The room between the words of "no match" and its hint.
    pub const QUICK_NONE_GAP: f32 = 4.0;
    /// The button atop Home's list that opens the switcher: its row's height and corners.
    pub const QUICK_BUTTON_HEIGHT: f32 = 28.0;
    /// See [`QUICK_BUTTON_HEIGHT`].
    pub const QUICK_BUTTON_RADIUS: f32 = 6.0;
    /// The room each side of the band that holds it.
    pub const QUICK_BUTTON_BAND: f32 = 8.0;
    /// The room before and after the button's words.
    pub const QUICK_BUTTON_PAD_START: f32 = 12.0;
    /// See [`QUICK_BUTTON_PAD_START`].
    pub const QUICK_BUTTON_PAD_END: f32 = 8.0;
    /// The room between its words and its keys.
    pub const QUICK_BUTTON_GAP: f32 = 8.0;
    /// The button's keys: each cap's height, least width and the room each side of its letter.
    pub const QUICK_KEY_HEIGHT: f32 = 18.0;
    /// See [`QUICK_KEY_HEIGHT`].
    pub const QUICK_KEY_PAD: f32 = 4.0;
    /// The quick switcher's mobile sheet: the room each side of its field, its sections and its rows.
    pub const QUICK_SHEET_SIDE: f32 = 12.0;
    /// The room between its handle and its field, and between one section and the next.
    pub const QUICK_SHEET_GAP: f32 = 12.0;
    /// The room under its last section, past the safe area.
    pub const QUICK_SHEET_FOOT: f32 = 20.0;
    /// Its field's least height.
    pub const QUICK_SHEET_FIELD: f32 = 52.0;
    /// The room round a row's contents, and its corners.
    pub const QUICK_SHEET_ROW_PAD: f32 = 4.0;
    /// See [`QUICK_SHEET_ROW_PAD`].
    pub const QUICK_SHEET_ROW_RADIUS: f32 = 6.0;
    /// The room between a row's picture and its words.
    pub const QUICK_SHEET_FACE_GAP: f32 = 8.0;
    /// A row's picture, and the room its page, house or link icon takes.
    pub const QUICK_SHEET_FACE: f32 = 32.0;
    /// See [`QUICK_SHEET_FACE`].
    pub const QUICK_SHEET_ICON: f32 = 28.0;
    /// The room between a row's name and its second line.
    pub const QUICK_SHEET_LINES_GAP: f32 = 1.0;
    /// The room between rows, and under a section's heading.
    pub const QUICK_SHEET_ROW_GAP: f32 = 5.6;
    /// The room above and below the words for no match, and each side of them.
    pub const QUICK_SHEET_NONE_PAD_Y: f32 = 32.0;
    /// See [`QUICK_SHEET_NONE_PAD_Y`].
    pub const QUICK_SHEET_NONE_PAD_X: f32 = 16.0;
    /// The mobile opener on Home's header: its round button's side.
    pub const QUICK_OPENER: f32 = 32.0;
    /// The room before Home's mobile header's title, and after its button.
    pub const HOME_MOBILE_HEADER_START: f32 = 16.0;
    /// See [`HOME_MOBILE_HEADER_START`].
    pub const HOME_MOBILE_HEADER_END: f32 = 8.0;
    /// How faint a loading bar is drawn: default.
    pub const SKELETON_OPACITY: f32 = 0.45;
    /// The angle of the light that crosses a loading bar, in degrees.
    pub const SKELETON_SHIMMER_DEGREES: f32 = 105.0;
    /// How much of the primary text colour the light is at its middle.
    pub const SKELETON_SHIMMER_SHARE: f32 = 0.07;
    /// How wide the light's band is, in bars' widths.
    pub const SKELETON_SHIMMER_WIDTH_SHARE: f32 = 2.0;
    /// Where the band's start stands as a pass begins, in bars' widths from the bar's start.
    pub const SKELETON_SHIMMER_FROM_SHARE: f32 = -0.5;
    /// Where it stands as a pass ends.
    pub const SKELETON_SHIMMER_TO_SHARE: f32 = 1.5;
    /// The share of a letterless picture's side the person glyph is drawn at.
    pub const AVATAR_GLYPH_SHARE: f32 = 0.625;
    /// The most of a picture's side a server's letters may span: 40 of 48, scaled down to fit past it.
    pub const ACRONYM_FIT_SHARE: f32 = 40.0 / 48.0;
    /// The crown after the owner's name in the members list.
    pub const OWNER_CROWN: f32 = 14.0;
    /// The room between the name and the crown.
    pub const OWNER_CROWN_GAP: f32 = 4.0;
    /// How far the crown is moved down from the name's line: a tenth of its size.
    pub const OWNER_CROWN_DROP: f32 = 1.4;
    /// The room between a message and the "(edited)" mark after it.
    pub const EDITED_GAP: f32 = 1.0;
    /// How faint an offline person's picture is drawn on a list whose row is not dimmed as a whole, and a pane's faint
    /// row.
    pub const OFFLINE_DIM: f32 = 0.5;
    /// The dot that says a person's status beside a word, in their popover and the status menu; on a picture it is
    /// [`AvatarSize::presence`]'s, by the picture's size.
    pub const PRESENCE_DOT: f32 = 10.0;
    /// The width of a hollow (offline) dot's ring, as a share of the dot's width.
    pub const STATUS_HOLLOW_SHARE: f32 = 0.2;
    /// The disc cut from an away dot's top left, as a share of the dot's width: a crescent, so away is told by its shape as
    /// well as its colour.
    pub const AWAY_NOTCH_SHARE: f32 = 0.8;
    /// How far up and left of the dot's centre the away notch's centre is, as a share of the dot's width.
    pub const AWAY_NOTCH_AT_SHARE: f32 = 0.2;
    /// The room a field leaves at its end for a small button inside it (Paste).
    pub const INLINE_ACTION_WIDTH: f32 = 72.0;
    /// The welcome window's side panel: the logo, the name and what the product is.
    pub const BRAND_PANE_WIDTH: f32 = 300.0;
    /// The narrowest a person's tile in a call is worth drawing; below it the grid scrolls instead.
    pub const TILE_LEAST: f32 = 160.0;
    /// A call's round control, in the call bar and in the side pane (a hit target).
    pub const CALL_BUTTON: f32 = 40.0;
    /// The call bar's Leave, wider than the other controls.
    pub const LEAVE_WIDTH: f32 = 58.0;
    /// The arrow beside the call bar's mute, which opens the lists of microphones and speakers.
    pub const CALL_ARROW_WIDTH: f32 = 28.0;
    /// The hairline between groups of controls in the call bar.
    pub const CALL_BAR_DIVIDER_HEIGHT: f32 = 28.0;
    /// The hairline between a call pane's channel and its count.
    pub const CALL_HEADER_DIVIDER_HEIGHT: f32 = 18.0;
    /// The column a watched share's card sits in.
    pub const SHARE_CARD_WIDTH: f32 = 300.0;
    /// Where a name's pill sits from the corner of a person's tile or a screen's card.
    pub const PILL_INSET: f32 = 10.0;
    /// The call bar's padding, and the gap between its controls.
    pub const STAGE_BAR_PAD: f32 = 6.0;
    /// The room the stage leaves under its grid for the call bar, after the gutter the grid keeps on every side.
    pub const STAGE_BAR_ROOM: f32 = 80.0;
    /// The least a pinned card is left tall over the strip: shorter, the strip folds away by itself.
    pub const STAGE_LEAST_HEIGHT: f32 = 160.0;
    /// Where the floating card starts, and goes back to on Reset position: this far from the right and bottom edges.
    pub const FLOAT_INSET: f32 = 20.0;
    /// The edge of that window, which has no frame, that resizes it; inside it a drag moves the window.
    pub const POP_OUT_GRIP: f32 = 8.0;
    /// The popover that opens from a person's card, and the room the call's other panels keep.
    pub const INFO_PANEL_WIDTH: f32 = 280.0;
    /// How far under its card's top the popover about a screen's picture hangs.
    pub const ABOUT_HANG: f32 = 56.0;
    /// How far in from its card's end that popover's end is.
    pub const ABOUT_END_INSET: f32 = 10.0;
    /// The room kept between that popover and the call bar under it.
    pub const ABOUT_BAR_GAP: f32 = 8.0;
    /// Whose sound a row of Audio controls is: the name and a screen's glyph, cut past it.
    pub const SOUND_NAME_WIDTH: f32 = 96.0;
    /// Our own picker of what to share.
    pub const PICKER_WIDTH: f32 = 720.0;
    /// How tall the picker's grid of cards may be before it scrolls: the canvas's dialog is at most 620 tall.
    pub const PICKER_GRID_HEIGHT: f32 = 418.0;
    /// An application's icon beside its title in the picker.
    pub const SOURCE_ICON: f32 = 20.0;
    /// Every scroll bar's clear rail.
    pub const SCROLL_RAIL: f32 = 10.0;
    /// The slim pill in the middle of a scroll bar's rail.
    pub const SCROLLER: f32 = 4.0;
    /// How far that row is set in.
    pub const PERSON_ROW_INDENT: f32 = 26.0;
    /// A voice seat's row under its channel: 3 above and below its 20 picture.
    pub const SEAT_ROW_HEIGHT: f32 = 26.0;
    /// The room between a seat's picture, its name and its marks: 6.
    pub const SEAT_GAP: f32 = 6.0;
    /// The room between a seat's marks: 4.
    pub const SEAT_MARKS_GAP: f32 = 4.0;
    /// The room each side of a badge's word: Live pill's.
    pub const BADGE_PAD_X: f32 = 6.0;
    /// The room above and below it.
    pub const BADGE_PAD_Y: f32 = 2.0;
    /// The width of a control's edge.
    pub const BORDER_WIDTH: f32 = 1.0;
    /// The width of an emphasised edge: a chosen card's, the ring round a rail picture or a presence dot.
    pub const RING_WIDTH: f32 = 2.0;
    /// A dot of the typing line's three, round.
    pub const TYPING_DOT: f32 = 5.0;
    /// The room between them.
    pub const TYPING_DOT_GAP: f32 = 3.0;
    /// A dot's opacity between pulses, of its full colour.
    pub const TYPING_DIM: f32 = 0.35;
    /// The section tree's vertical line, from the tree's left edge.
    pub const SECTION_TREE_LINE_X: f32 = 21.0;
    /// A section row's label, from the tree's left edge.
    pub const SECTION_TREE_LABEL_X: f32 = 39.0;
    /// A section row of the settings tree.
    pub const SECTION_ROW_HEIGHT: f32 = 30.0;
    /// A section row's padding above and below its label.
    pub const SECTION_ROW_PAD_Y: f32 = 4.0;
    /// A section row's padding either side of its label.
    pub const SECTION_ROW_PAD_X: f32 = 10.0;
    /// A section row's corner.
    pub const SECTION_ROW_RADIUS: f32 = 6.0;
    /// The room between section rows.
    pub const SECTION_ROW_GAP: f32 = 2.0;
    /// The room above a page's section rows in the tree: a margin of 3 and its list's gap of 3.
    pub const SECTION_TREE_ABOVE: f32 = 6.0;
    /// The room below a page's section rows in the tree.
    pub const SECTION_TREE_BELOW: f32 = 4.0;
    /// The chevron of a page in the section tree.
    pub const SECTION_CHEVRON: f32 = 16.0;
    /// How far above a section's top the scroll may be for the section to count as reached, and a press scrolls to.
    pub const SCROLL_SPY_OFFSET: f32 = 24.0;
    /// The slack the scroll is compared with a section's top by, and within which a press's scroll holds its mark.
    pub const SCROLL_SPY_EPSILON: f32 = 2.0;
    /// A role or member row in a channel's list of access overrides.
    pub const OVERRIDE_ROW_HEIGHT: f32 = 32.0;
    /// A row of the Add override popout's list.
    pub const OVERRIDE_OFFER_HEIGHT: f32 = 30.0;
    /// An override row's padding above and below.
    pub const OVERRIDE_ROW_PAD_Y: f32 = 6.0;
    /// An override row's padding either side.
    pub const OVERRIDE_ROW_PAD_X: f32 = 8.0;
    /// An override row's corner.
    pub const OVERRIDE_ROW_RADIUS: f32 = 4.0;
    /// The room between an override row's dot and its name.
    pub const OVERRIDE_ROW_GAP: f32 = 8.0;
    /// A role's colour as a dot in a row of a role or member list.
    pub const ROLE_DOT: f32 = 12.0;
    /// A role row's padding above and below in the narrow shape.
    pub const OVERRIDE_MOBILE_PAD_Y: f32 = 10.0;
    /// A role row's padding either side in the narrow shape.
    pub const OVERRIDE_MOBILE_PAD_X: f32 = 12.0;
    /// A role row's corner in the narrow shape.
    pub const OVERRIDE_MOBILE_RADIUS: f32 = 6.0;
    /// The room between one role row and the next in the narrow shape.
    pub const OVERRIDE_MOBILE_GAP: f32 = 4.0;
    /// The room between a role list's heading and its rows in the narrow shape.
    pub const OVERRIDE_MOBILE_ROLES_GAP: f32 = 12.0;
    /// The same for a channel's list of access overrides.
    pub const OVERRIDE_MOBILE_OVERRIDES_GAP: f32 = 16.0;
    /// A row of a role list or of access overrides in the narrow shape.
    pub const OVERRIDE_MOBILE_ROW: f32 = 40.0;
    /// The target of the button that shows a typed secret.
    pub const REVEAL_BUTTON: f32 = 30.0;
    /// The widest the words of an empty state's sentence run.
    pub const SLATE_TEXT: f32 = 512.0;
    /// The icon atop an empty state.
    pub const SLATE_ICON: f32 = 44.0;
    /// The least height of an empty state that fills its page: 20rem.
    pub const SLATE_FULL: f32 = 320.0;
    /// The icon of Home's empty view: 4rem.
    pub const SLATE_HOME_ICON: f32 = 64.0;
    /// The widest the sentence of Home's empty view runs: 28rem.
    pub const SLATE_HOME_TEXT: f32 = 448.0;
    /// The button at the end of a banned member's row.
    pub const BAN_MORE_BUTTON: f32 = 32.0;
    /// The round button at the end of a member's row that opens its menu.
    pub const MEMBER_MORE_BUTTON: f32 = 28.0;
    /// The room between a colour field's swatch and the picker under it.
    pub const COLOUR_PICKER_GAP: f32 = 8.0;
    /// The room a floating thing keeps from a window's edge in a window under 400 wide.
    pub const OVERLAY_EDGE_4: f32 = 4.0;
    /// The same in a window under 768 wide.
    pub const OVERLAY_EDGE_8: f32 = 8.0;
    /// The same in a window under 1024 wide.
    pub const OVERLAY_EDGE_12: f32 = 12.0;
    /// The same in a wider window.
    pub const OVERLAY_EDGE_16: f32 = 16.0;
    /// The window side under which the edge is [`OVERLAY_EDGE_4`].
    pub const OVERLAY_EDGE_BELOW_4: f32 = 400.0;
    /// The window side under which the edge is [`OVERLAY_EDGE_8`].
    pub const OVERLAY_EDGE_BELOW_8: f32 = 768.0;
    /// The window side under which the edge is [`OVERLAY_EDGE_12`].
    pub const OVERLAY_EDGE_BELOW_12: f32 = 1024.0;
    /// The room between one group of an editor's permissions and the next.
    pub const PERMISSION_GROUPS_GAP: f32 = 18.0;
    /// The width of the role editor's colour field beside its name.
    pub const ROLE_COLOUR_FIELD_WIDTH: f32 = 240.0;
    /// The least width of the role editor's colour field.
    pub const ROLE_COLOUR_FIELD_LEAST: f32 = 200.0;
    /// The swatch that opens the role editor's colour popover.
    pub const ROLE_COLOUR_SWATCH: f32 = 48.0;
    /// The role editor's colour popover.
    pub const COLOUR_POPOVER_WIDTH: f32 = 260.0;
    /// The room inside that popover.
    pub const COLOUR_POPOVER_PAD: f32 = Space::L.px() + Space::Xs.px();
    /// That popover's area of saturation and brightness, its height.
    pub const COLOUR_AREA: f32 = 160.0;
    /// That popover's hue strip.
    pub const COLOUR_HUE: f32 = 16.0;
    /// The round handle on that popover's area and strip.
    pub const COLOUR_THUMB: f32 = 18.0;
    /// One button of a permission's deny, neutral and allow choice.
    pub const TRI_STATE_CELL: f32 = 32.0;
    /// The icon in one of those buttons.
    pub const TRI_STATE_ICON: f32 = 16.0;
    /// The corner of that choice.
    pub const TRI_STATE_RADIUS: f32 = 8.0;
    /// The room between a permission's words and its choice.
    pub const PERMISSION_ROW_GAP: f32 = 12.0;
    /// A permission row's padding above and below.
    pub const PERMISSION_ROW_PAD_Y: f32 = 6.0;
    /// The invites table's Inviter column.
    pub const INVITE_INVITER_WIDTH: f32 = 170.0;
    /// The Inviter column of a channel's invites table, which has no Channel column.
    pub const INVITE_INVITER_WIDE: f32 = 190.0;
    /// The least width of the invites table's Channel column, which takes what the others leave.
    pub const INVITE_CHANNEL_LEAST: f32 = 130.0;
    /// The invites table's Uses column.
    pub const INVITE_USES_WIDTH: f32 = 90.0;
    /// The invites table's Expires column.
    pub const INVITE_EXPIRES_WIDTH: f32 = 140.0;
    /// The round button that revokes an invite, on its card's corner: the canvas's.
    pub const INVITE_REVOKE_SIZE: f32 = 30.0;
    /// The cross inside that button: the canvas's.
    pub const INVITE_REVOKE_GLYPH: f32 = 12.0;
    /// How far that button stands outside its card, to the right and above: the canvas's.
    pub const INVITE_REVOKE_OVERHANG: f32 = 8.0;
    /// The dot before the role an invite gives, on its inviter's card: the canvas's.
    pub const INVITE_ROLE_DOT: f32 = 8.0;
    /// A server's banner as its settings preview it, its width: the canvas's.
    pub const BANNER_PREVIEW_WIDTH: f32 = 360.0;
    /// That preview's height: the canvas's.
    /// A banner's preview under its buttons: the canvas's.
    pub const BANNER_PREVIEW_HEIGHT: f32 = 120.0;
    /// The least height of a field of several lines: the canvas's.
    pub const TEXT_AREA_HEIGHT: f32 = 96.0;
    /// The column at a field of several lines' end that holds its count: the canvas's.
    pub const TEXT_AREA_ACTIONS: f32 = 48.0;
    /// The round mark at the end of a menu's radio item.
    pub const MENU_RADIO: f32 = 16.0;
    /// The dot inside a chosen radio mark.
    pub const MENU_RADIO_DOT: f32 = 6.0;
    /// The room between a menu slider's words and its rail.
    pub const MENU_SLIDER_GAP: f32 = 4.0;
    /// The room above and below a menu slider item's content.
    pub const MENU_SLIDER_PAD_Y: f32 = 6.0;
    /// A menu slider's own height.
    pub const MENU_SLIDER_HEIGHT: f32 = 20.0;
    /// A menu slider's rail thickness.
    pub const MENU_SLIDER_TRACK: f32 = 4.0;
    /// A menu slider's handle size.
    pub const MENU_SLIDER_HANDLE: f32 = 12.0;
    /// How far a menu slider reaches past its item's padding on each side.
    pub const MENU_SLIDER_BLEED: f32 = 8.0;
    /// The room between a slider's words and its rail in a mobile menu sheet.
    pub const MENU_SHEET_SLIDER_GAP: f32 = 12.0;
    /// The room round a slider item in a mobile menu sheet.
    pub const MENU_SHEET_SLIDER_PAD: f32 = 16.0;
    /// The size a dialog starts at as it opens, as a share of its own.
    pub const DIALOG_OPEN_SCALE: f32 = 0.98;
    /// The room round a dialog's heading.
    pub const DIALOG_HEADER_PAD: f32 = 16.0;
    /// The room between the buttons of a dialog's footer.
    pub const DIALOG_FOOTER_GAP: f32 = 8.0;
    /// A person's card's width.
    pub const PERSON_CARD_WIDTH: f32 = 300.0;
    /// The coloured edge round a person's card.
    pub const PERSON_CARD_EDGE: f32 = 2.5;
    /// A person's card as a popout: 300 of content inside its edge on each side; the profile preview keeps 300.
    pub const PERSON_POPOUT_WIDTH: f32 = PERSON_CARD_WIDTH + 2.0 * PERSON_CARD_EDGE;
    /// The height of a person's card's header, banner and picture.
    pub const PERSON_CARD_HEADER: f32 = 140.0;
    /// The height of the banner in a person's card.
    pub const PERSON_CARD_BANNER: f32 = 105.0;
    /// A person's picture on their card.
    pub const PERSON_CARD_PICTURE: f32 = 80.0;
    /// How far in from the card's edge that picture stands.
    pub const PERSON_CARD_PICTURE_X: f32 = 10.0;
    /// How far down the header that picture stands.
    pub const PERSON_CARD_PICTURE_Y: f32 = 55.0;
    /// The ring round that picture.
    pub const PERSON_CARD_RING: f32 = 3.2;
    /// The room between the lines of a person's card.
    pub const PERSON_CARD_GAP: f32 = 8.0;
    /// The room above a person's card's lines, under its header.
    pub const PERSON_CARD_TOP: f32 = 8.0;
    /// The room each side of a person's card's lines.
    pub const PERSON_CARD_SIDE: f32 = 16.0;
    /// The room above a person's pronouns on their card.
    pub const PERSON_CARD_PRONOUNS_ABOVE: f32 = 4.0;
    /// The room above a person's card's foot.
    pub const PERSON_CARD_FOOT_ABOVE: f32 = 16.0;
    /// The room each side of a person's card's foot.
    pub const PERSON_CARD_FOOT_SIDE: f32 = 12.0;
    /// The room under a person's card's last line, foot or none: card's own.
    pub const PERSON_CARD_BOTTOM: f32 = 12.0;
    /// The icon of an action on a person's card.
    pub const PERSON_CARD_ACTION_ICON: f32 = 20.0;
    /// The room above and below a person's voice activity on their card.
    pub const VOICE_ACTIVITY_PAD_Y: f32 = 12.0;
    /// The room each side of a person's voice activity on their card.
    pub const VOICE_ACTIVITY_PAD_X: f32 = 14.0;
    /// The room between a voice activity's label and its channel.
    pub const VOICE_ACTIVITY_GAP: f32 = 4.0;
    /// The room between a voice activity's channel icon and its name.
    pub const VOICE_ACTIVITY_CONTEXT_GAP: f32 = 6.0;
    /// A voice activity's channel icon.
    pub const VOICE_ACTIVITY_ICON: f32 = 16.0;
    /// The room between one's own card's group of actions and the button under it.
    pub const OWN_CARD_FOOT_GAP: f32 = 12.0;
    /// The room inside an action of one's own card, across.
    pub const OWN_CARD_ACTION_PAD_X: f32 = 12.0;
    /// The same, down.
    pub const OWN_CARD_ACTION_PAD_Y: f32 = 10.0;
    /// The room between an action's icon, words and chevron on one's own card.
    pub const OWN_CARD_ACTION_GAP: f32 = 10.0;
    /// The box an action's icon stands in on one's own card.
    pub const OWN_CARD_ACTION_ICON: f32 = 22.0;
    /// The status dot of one's own card's status row.
    pub const OWN_CARD_STATUS_DOT: f32 = 14.0;
    /// The statuses to choose from, beside one's own card: width.
    pub const STATUS_MENU_WIDTH: f32 = 280.0;
    /// The durations of a status, beside the row that opens them: width.
    pub const STATUS_EXPIRY_WIDTH: f32 = 220.0;
    /// The widest a person's profile dialog is.
    pub const PROFILE_DIALOG_MOST: f32 = 640.0;
    /// The coloured edge round a person's profile dialog.
    pub const PROFILE_DIALOG_EDGE: f32 = 4.0;
    /// A person's picture on their profile.
    pub const PROFILE_PICTURE: f32 = 120.0;
    /// The ring round that picture.
    pub const PROFILE_RING: f32 = 4.8;
    /// The room round the names under a profile's banner.
    pub const PROFILE_HEADER_PAD: f32 = 16.0;
    /// The least a profile's names row is tall.
    pub const PROFILE_HEADER_LEAST: f32 = 38.0;
    /// The room between the buttons of a profile.
    pub const PROFILE_BUTTON_GAP: f32 = 8.0;
    /// The room between the sections of a profile.
    pub const PROFILE_SECTION_GAP: f32 = 20.0;
    /// The room under a profile's lines before the next.
    pub const PROFILE_CONTENT_GAP: f32 = 12.0;
    /// A profile's banner's height as a share of its width: seven in twenty.
    pub const PROFILE_BANNER_ASPECT_SHARE: f32 = 0.35;
    /// A profile dialog's height as a share of its width: thirteen in ten.
    pub const PROFILE_HEIGHT_SHARE: f32 = 1.3;
    /// The width at which a profile's sizes are as drawn: narrower, they shrink with it.
    pub const PROFILE_SCALE_BASE: f32 = 600.0;
    /// The room round the words of a note field.
    pub const NOTE_PAD: f32 = 4.0;
    /// The least a note field is tall: two lines, its padding and its edge.
    pub const NOTE_LEAST_HEIGHT: f32 = 42.0;
    /// The most a note field is tall: eight lines, its padding and its edge.
    pub const NOTE_MOST_HEIGHT: f32 = 138.0;
    /// The top corners of a profile's mobile sheet.
    pub const PROFILE_SHEET_RADIUS: f32 = 24.0;
    /// The height of the banner in a profile's mobile sheet.
    pub const PROFILE_SHEET_BANNER: f32 = 184.0;
    /// The width of the grab mark atop a profile's mobile sheet.
    pub const PROFILE_SHEET_NOTCH_WIDTH: f32 = 40.0;
    /// The height of that mark.
    pub const PROFILE_SHEET_NOTCH_HEIGHT: f32 = 4.0;
    /// The room above that mark.
    pub const PROFILE_SHEET_NOTCH_ABOVE: f32 = 12.0;
    /// A person's picture in a profile's mobile sheet.
    pub const PROFILE_SHEET_PICTURE: f32 = 80.0;
    /// The ring round that picture.
    pub const PROFILE_SHEET_RING: f32 = 4.0;
    /// How far in from the sheet's edge the picture's ring stands, the picture inside it.
    pub const PROFILE_SHEET_PICTURE_X: f32 = 16.0;
    /// How far that picture rises over the banner.
    pub const PROFILE_SHEET_PICTURE_RISE: f32 = 40.0;
    /// The room each side of a profile's mobile sheet's lines.
    pub const PROFILE_SHEET_SIDE: f32 = 16.0;
    /// The room above a profile's mobile sheet's lines, from the banner's foot.
    pub const PROFILE_SHEET_TOP: f32 = 48.0;
    /// How much of the window's height a profile's mobile sheet takes.
    pub const PROFILE_SHEET_HEIGHT_SHARE: f32 = 0.9;
    /// The corners of a section's card in a profile's mobile sheet.
    pub const PROFILE_SHEET_CARD_RADIUS: f32 = 12.0;
    /// The round of an action in a profile's mobile sheet.
    pub const PROFILE_SHEET_ACTION_ICON: f32 = 48.0;
    /// The round of the edit button on a profile's mobile sheet.
    pub const PROFILE_SHEET_PENCIL: f32 = 32.0;
    /// A button's height in a profile's mobile sheet.
    pub const PROFILE_SHEET_BUTTON: f32 = 40.0;
    /// The You page's Edit profile button: 12 above and under a 20 line.
    pub const PROFILE_SHEET_EDIT: f32 = 44.0;
    /// The room round a button in a profile's mobile sheet.
    pub const PROFILE_SHEET_BUTTON_INSET: f32 = 16.0;
    /// The room each side of a channel's mobile sheet's parts, and above and under them.
    pub const CHANNEL_SHEET_SIDE: f32 = 16.0;
    /// The round that holds a channel's mark atop its mobile sheet.
    pub const CHANNEL_SHEET_MARK: f32 = 48.0;
    /// The room between a channel sheet's quick actions.
    pub const CHANNEL_SHEET_ACTION_GAP: f32 = 8.0;
    /// The room over and under a quick action's glyph and words.
    pub const CHANNEL_SHEET_ACTION_PAD: f32 = 10.0;
    /// The corners of a quick action.
    pub const CHANNEL_SHEET_ACTION_RADIUS: f32 = 12.0;
    /// The line under the chosen tab of a channel sheet, and under all of them.
    pub const CHANNEL_SHEET_TAB_EDGE: f32 = 2.0;
    /// The room over and under a channel sheet's tab.
    pub const CHANNEL_SHEET_TAB_PAD: f32 = 12.0;
    /// The height of a channel sheet's topic folded to its three lines.
    pub const CHANNEL_SHEET_TOPIC_FOLDED: f32 = 60.0;
    /// The room between a channel sheet's name and its topic.
    pub const CHANNEL_SHEET_TOPIC_GAP: f32 = 12.0;
    /// The room between a channel sheet's glyph before its name and the name.
    pub const CHANNEL_SHEET_NAME_GAP: f32 = 6.0;
    /// The round close of a mobile sheet, and its room from the sheet's top and end.
    pub const SHEET_CLOSE: f32 = 36.0;
    /// See `SHEET_CLOSE`.
    pub const SHEET_CLOSE_INSET: f32 = 12.0;
    /// The room each side of a channel sheet's tab's words.
    pub const CHANNEL_SHEET_TAB_SIDE: f32 = 16.0;
    /// A person's row on a conversation's mobile sheet: their picture 40 and 16 above and under it.
    pub const SHEET_PERSON_ROW: f32 = 72.0;
    /// The room above the note's sheet, which stands as tall as the window less this: 2.125rem.
    pub const NOTE_SHEET_TOP_GAP: f32 = 34.0;
    /// The room under and over a mobile sheet's title row.
    pub const SHEET_HEADER_PAD: f32 = 12.0;
    /// The least width of each end of a mobile sheet's title row, which its Back, Save or close stand in: 2.75rem.
    pub const SHEET_HEADER_SLOT: f32 = 44.0;
    /// The search field atop a phone's search sheet: 2.75rem tall.
    pub const SEARCH_SHEET_FIELD: f32 = 44.0;
    /// The room between that field's edge and its magnifier: 0.875rem.
    pub const SEARCH_SHEET_FIELD_PAD: f32 = 14.0;
    /// How tall one line of the note sheet's text is: the field keeps the browser's `line-height: normal`, which
    /// for 16 px IBM Plex Sans is its ascent and descent rounded, 16 and 4.
    pub const NOTE_SHEET_LINE: f32 = 20.0;
    /// The rows of text the note sheet's field is at least, and at most, tall.
    pub const NOTE_SHEET_LEAST_ROWS: f32 = 6.0;
    /// See [`NOTE_SHEET_LEAST_ROWS`].
    pub const NOTE_SHEET_MOST_ROWS: f32 = 12.0;
    /// The room inside the note sheet's field: 0.75rem.
    pub const NOTE_SHEET_PAD: f32 = 12.0;
    /// The square a picture is cropped in.
    pub const CROP_STAGE: f32 = 350.0;
    /// That square on a short window.
    pub const CROP_STAGE_SHORT: f32 = 200.0;
    /// The window height under which the crop stage is the short one.
    pub const CROP_STAGE_SHORT_BELOW: f32 = 800.0;
    /// The edge of the crop's frame.
    pub const CROP_FRAME_EDGE: f32 = 5.0;
    /// The corners of a banner's crop frame.
    pub const CROP_BANNER_RADIUS: f32 = 4.0;
    /// The room above and below the crop's controls row.
    pub const CROP_ROW_PAD_Y: f32 = 16.0;
    /// The room each side of the crop's controls row.
    pub const CROP_ROW_PAD_X: f32 = 24.0;
    /// The room between the crop's controls.
    pub const CROP_ROW_GAP: f32 = 24.0;
    /// The room between the crop's sliders, and between its controls stacked at the mobile shape.
    pub const CROP_SLIDERS_GAP: f32 = 16.0;
    /// The room between a crop slider and the pictures either side of it.
    pub const CROP_SLIDER_ICONS_GAP: f32 = 10.0;
    /// The room between a crop slider's name and the slider under it.
    pub const CROP_SLIDER_LABEL_GAP: f32 = 4.0;
    /// The least the crop's zoom slider is wide.
    pub const CROP_SLIDER_LEAST: f32 = 120.0;
    /// The small picture before the crop's zoom slider.
    pub const CROP_ICON_SMALL: f32 = 12.0;
    /// The large picture after the crop's zoom slider.
    pub const CROP_ICON_LARGE: f32 = 24.0;
    /// The width of a tick of the crop's zoom slider.
    pub const CROP_BAR_WIDTH: f32 = 12.0;
    /// The height of a short tick of the crop's zoom slider.
    pub const CROP_BAR_SHORT: f32 = 6.0;
    /// The height of a tall tick of the crop's zoom slider.
    pub const CROP_BAR_TALL: f32 = 16.0;
    /// How strongly a short tick shows, as a share.
    pub const CROP_BAR_SHORT_DIM: f32 = 0.6;
    /// How strongly a tall tick shows, as a share.
    pub const CROP_BAR_TALL_DIM: f32 = 0.9;
    /// The round of the crop's rotate button.
    pub const CROP_ROTATE: f32 = 32.0;
    /// The room round the rotate button's icon.
    pub const CROP_ROTATE_PAD: f32 = 6.0;
    /// The widest a dialog is at the mobile shape, whatever its width.
    pub const DIALOG_MOBILE_MOST: f32 = 400.0;
    /// The least room each side of a dialog at the mobile shape.
    pub const DIALOG_MOBILE_SIDE: f32 = 16.0;
    /// The corners of a dialog at the mobile shape.
    pub const DIALOG_MOBILE_RADIUS: f32 = 16.0;
    /// The room between the crop's stage and its controls.
    pub const CROP_BODY_GAP: f32 = 16.0;
    /// The room under the crop's description, over the gap to its stage.
    pub const CROP_DESCRIPTION_BELOW: f32 = 16.0;
    /// The room before the rotate button beside the sliders.
    pub const CROP_ROTATE_BEFORE: f32 = 8.0;
    /// How far a code block's copy button stands from the box's top and end: 0.25 rem.
    pub const CODE_COPY_INSET: f32 = 4.0;
    /// The room round a code block's copy button's icon: 0.25 rem.
    pub const CODE_COPY_PAD: f32 = 4.0;
}

crate::sized! {
    /// Every time above by its name, as a toolkit's tokens are generated from.
    TIMES: std::time::Duration;
    /// How soon after a press another on the same message counts as its double, then its triple: the longest of the
    /// systems' defaults, which a person's setting would replace.
    pub const DOUBLE_PRESS_WITHIN: std::time::Duration = std::time::Duration::from_millis(500);
    /// How long a toast of good or plain news stays; held while the pointer is on it.
    pub const TOAST_SUCCESS_FOR: std::time::Duration = std::time::Duration::from_secs(3);
    /// How long a toast of a failure or a warning stays; held while the pointer is on it.
    pub const TOAST_FAILURE_FOR: std::time::Duration = std::time::Duration::from_secs(5);
    /// How long a toast that offers an action stays, long enough to press; held while the pointer is on it.
    pub const TOAST_ACTION_FOR: std::time::Duration = std::time::Duration::from_secs(10);
    /// How long a toast takes to come in from above; none under reduced motion.
    pub const TOAST_IN: std::time::Duration = std::time::Duration::from_millis(200);
    /// How long a reaction chip's count takes to slide when it changes, up for one more, down for one less; none
    /// under reduced motion.
    pub const COUNT_SLIDE: std::time::Duration = std::time::Duration::from_millis(200);
    /// How long a full screen's controls and the pointer stay after the pointer or a key last moved, as Sharkord's do.
    pub const FULL_SCREEN_CALM: std::time::Duration = std::time::Duration::from_secs(3);
    /// How long a person's voice, or a server's connection, may be on its way before it says it is connecting: one as it
    /// should go says nothing.
    pub const CONNECTING_AFTER: std::time::Duration = std::time::Duration::from_secs(1);
    /// How long "connecting" stays once shown: a state shown for less reads as a flicker.
    pub const CONNECTING_HELD: std::time::Duration = std::time::Duration::from_millis(500);
    /// How long the waiting circle takes to turn once.
    pub const SPIN_TURN: std::time::Duration = std::time::Duration::from_secs(1);
    /// How long one dot takes to brighten and fade, as the canvas's typing line.
    pub const TYPING_PULSE: std::time::Duration = std::time::Duration::from_millis(1200);
    /// How much later each dot pulses than the one before it.
    pub const TYPING_STAGGER: std::time::Duration = std::time::Duration::from_millis(200);
    /// How long a tooltip waits before it shows where it waits 200 ms, as a time token's.
    pub const TIP_QUICK_AFTER: std::time::Duration = std::time::Duration::from_millis(200);
    /// How long a spoiler cover takes to darken under the pointer: 100 ms.
    pub const SPOILER_COVER: std::time::Duration = std::time::Duration::from_millis(100);
    /// How long a composer tile's pill and its buttons take to change: 200 ms.
    pub const TILE_PILL: std::time::Duration = std::time::Duration::from_millis(200);
    /// How long a tooltip waits before it shows where it waits 500 ms; elsewhere it shows at once.
    pub const TIP_SLOW_AFTER: std::time::Duration = std::time::Duration::from_millis(500);
    /// The same where it waits 750 ms, as a timestamp's.
    pub const TIP_SLOWER_AFTER: std::time::Duration = std::time::Duration::from_millis(750);
    /// How long a finger rests on a row before the press is a long press.
    pub const LONG_PRESS_HOLD: std::time::Duration = std::time::Duration::from_millis(500);
    /// How long a press rests before its row shows pressed, so a scroll's touch does not flash it.
    pub const LONG_PRESS_LIT: std::time::Duration = std::time::Duration::from_millis(100);
    /// How long after a long press the click its release makes is ignored.
    pub const LONG_PRESS_CLICK_IGNORED: std::time::Duration = std::time::Duration::from_millis(750);
    /// How long after the last keystroke the settings search applies what is typed.
    pub const SETTINGS_SEARCH_DEBOUNCE: std::time::Duration = std::time::Duration::from_millis(300);
    /// How long the unsaved-changes bar flashes when a person tries to leave it.
    pub const UNSAVED_FLASH: std::time::Duration = std::time::Duration::from_millis(300);
    /// How long the mobile settings' header takes to fade out, and the next to fade in, between the list and a page, as
    /// The same; none under reduced motion.
    pub const SETTINGS_HEADER_FADE: std::time::Duration = std::time::Duration::from_millis(80);
    /// The same for the content under that header; none under reduced motion.
    pub const SETTINGS_CONTENT_FADE: std::time::Duration = std::time::Duration::from_millis(150);
    /// How long the narrow settings header takes to fade to the unsaved-changes words and back.
    pub const UNSAVED_FADE: std::time::Duration = std::time::Duration::from_millis(250);
    /// How long a page's section rows take to open or close in the tree.
    pub const SECTION_TREE_OPEN: std::time::Duration = std::time::Duration::from_millis(250);
    /// How long the tree's mark takes to slide to the section in view, and the page to glide to a section pressed there.
    pub const SECTION_MARK_SLIDE: std::time::Duration = std::time::Duration::from_millis(250);
    /// How long the word Copied stays in place of Copy.
    pub const COPIED_FOR: std::time::Duration = std::time::Duration::from_secs(3);
    /// How long a code block's copy button says Copied.
    pub const CODE_COPIED_FOR: std::time::Duration = std::time::Duration::from_secs(2);
    /// How long a code block's copy button takes to show under the pointer or focus: normal transition.
    pub const CODE_COPY_FADE: std::time::Duration = std::time::Duration::from_millis(200);
    /// How long a code block's copy button's ground and ink take to change under the pointer: fast one.
    pub const CODE_COPY_CHANGE: std::time::Duration = std::time::Duration::from_millis(100);
    /// How long ownership transfer's button counts down before it works.
    pub const TRANSFER_COUNTDOWN: std::time::Duration = std::time::Duration::from_secs(10);
    /// How long a channel's override panel takes to fade in.
    pub const OVERRIDE_PANEL_FADE: std::time::Duration = std::time::Duration::from_millis(200);
    /// How long a button's look takes to change under the pointer.
    pub const BUTTON_CHANGE: std::time::Duration = std::time::Duration::from_millis(120);
    /// How long a header button's ink and the search field's edge take to change.
    pub const TOOL_CHANGE: std::time::Duration = std::time::Duration::from_millis(100);
    /// How long a member's More takes to change its ground and ink.
    pub const MEMBER_MORE_CHANGE: std::time::Duration = std::time::Duration::from_millis(200);
    /// How long a text field's edge and fill take to change.
    pub const FIELD_CHANGE: std::time::Duration = std::time::Duration::from_millis(150);
    /// How long a dialog takes to open.
    pub const DIALOG_OPEN: std::time::Duration = std::time::Duration::from_millis(120);
    /// How long a scroll bar stays shown after the last scroll.
    pub const SCROLLER_LINGER: std::time::Duration = std::time::Duration::from_millis(1000);
    /// How long a scroll bar takes to show or to go.
    pub const SCROLLER_FADE: std::time::Duration = std::time::Duration::from_millis(150);
    /// How long a person card's actions take to show under the pointer, or to go.
    pub const CARD_ACTIONS_FADE: std::time::Duration = std::time::Duration::from_millis(300);
    /// How long a rail tile takes to change its corners, round to square and back.
    pub const RAIL_SHAPE: std::time::Duration = std::time::Duration::from_millis(70);
    /// How long a folder's tile takes to change its ground and its corners.
    pub const RAIL_FOLDER: std::time::Duration = std::time::Duration::from_millis(120);
    /// How long an opened folder's servers take to unfold under its head; none with reduced motion.
    pub const RAIL_FOLDER_OPEN: std::time::Duration = std::time::Duration::from_millis(200);
    /// How long the rail's pill takes to grow or shrink.
    pub const RAIL_PILL: std::time::Duration = std::time::Duration::from_millis(200);
    /// How long an unread conversation's row takes to slide in under Home.
    pub const RAIL_DM_IN: std::time::Duration = std::time::Duration::from_millis(260);
    /// How long a read conversation's row takes to slide out.
    pub const RAIL_DM_OUT: std::time::Duration = std::time::Duration::from_millis(200);
    /// How long after a conversation is read its row is removed, once it has slid out.
    pub const RAIL_DM_GONE: std::time::Duration = std::time::Duration::from_millis(320);
    /// How long the "New" pill takes to arrive at the rail's edge.
    pub const NEW_PILL_IN: std::time::Duration = std::time::Duration::from_millis(180);
    /// How long the "New" pill takes to leave.
    pub const NEW_PILL_OUT: std::time::Duration = std::time::Duration::from_millis(160);
    /// How long the add tile's edge takes to change under the pointer.
    pub const ADD_EDGE: std::time::Duration = std::time::Duration::from_millis(70);
    /// How long the user panel's status takes to roll up to the username under the pointer.
    pub const USER_ROLL: std::time::Duration = std::time::Duration::from_millis(220);
    /// How long the pointer rests on a status menu row before its durations open.
    pub const STATUS_SUB_OPEN: std::time::Duration = std::time::Duration::from_millis(200);
    /// How long the status menu stays after the pointer leaves it.
    pub const STATUS_MENU_CLOSE: std::time::Duration = std::time::Duration::from_millis(120);
    /// How long one pass of the light over a loading bar takes, at a constant speed.
    pub const SKELETON_SHIMMER: std::time::Duration = std::time::Duration::from_millis(3200);
    /// How long a mention pill takes to arrive: the settling of spring, as its curve draws it.
    pub const MENTION_BADGE_IN: std::time::Duration = std::time::Duration::from_millis(300);
}

/// A cubic Bezier easing: the two control points of a CSS `cubic-bezier(x1, y1, x2, y2)`, from (0, 0) to (1, 1).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Curve([f32; 4]);

impl Curve {
    /// The curve through control points (`x1`, `y1`) and (`x2`, `y2`).
    pub const fn bezier(x1: f32, y1: f32, x2: f32, y2: f32) -> Curve {
        Curve([x1, y1, x2, y2])
    }

    /// The control points as `[x1, y1, x2, y2]`.
    pub const fn points(self) -> [f32; 4] {
        self.0
    }
}

crate::sized! {
    /// Every curve above by its name, as a toolkit's easings are generated from.
    CURVES: Curve;
    /// The curve of [`RAIL_SHAPE`]: CSS `ease-out`.
    pub const RAIL_SHAPE_CURVE: Curve = Curve::bezier(0.0, 0.0, 0.58, 1.0);
    /// The curve of [`RAIL_PILL`].
    pub const RAIL_PILL_CURVE: Curve = Curve::bezier(0.25, 0.1, 0.25, 1.0);
    /// The curve of [`RAIL_FOLDER_OPEN`].
    pub const RAIL_FOLDER_OPEN_CURVE: Curve = Curve::bezier(0.25, 0.1, 0.25, 1.0);
    /// The curve of [`RAIL_DM_IN`].
    pub const RAIL_DM_IN_CURVE: Curve = Curve::bezier(0.165, 0.84, 0.44, 1.0);
    /// The curve of [`RAIL_DM_OUT`].
    pub const RAIL_DM_OUT_CURVE: Curve = Curve::bezier(0.645, 0.045, 0.355, 1.0);
    /// The curve of [`MENTION_BADGE_IN`]: ease-out-back, since a toolkit has no spring: it overshoots a little as
    /// does.
    pub const MENTION_BADGE_CURVE: Curve = Curve::bezier(0.34, 1.56, 0.64, 1.0);
}
