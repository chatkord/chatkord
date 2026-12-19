//! The colour of every role in each scheme: own values, and what has no token of its own mixed from the
//! tokens.

use crate::color::{Oklch, Ratio, Rgb, Rgba};
use crate::role::{
    AccentRole, Border, ButtonRole, ChipRole, Content, ControlRole, DestructiveRole, MarkupRole, PresenceRole, Role,
    ShellRole, Status, StatusRole, Surface,
};
use crate::scheme::Scheme;

/// The accent of every window: brand colour.
pub const BRAND: Rgb = Rgb::hex(0x413CDD);

/// A mark drawn in a picked colour (a role's mention): its text, the ground under it and the edge inside it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MarkLook {
    /// The text, in the colour as picked.
    pub text: Rgb,
    /// The ground: the colour at a tenth.
    pub ground: Rgba,
    /// A hairline inside the ground: the colour at three tenths.
    pub edge: Rgba,
}

/// Every colour of one scheme.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Palette {
    scheme: Scheme,
}

const fn solid(hex: u32) -> Rgba {
    Rgba::new(Rgb::hex(hex), u8::MAX)
}

const fn thin(hex: u32, alpha: u8) -> Rgba {
    Rgba::new(Rgb::hex(hex), alpha)
}

/// One value in each scheme: dark, then light.
const fn per(scheme: Scheme, dark: Rgba, light: Rgba) -> Rgba {
    match scheme {
        Scheme::Dark => dark,
        Scheme::Light => light,
    }
}

impl Palette {
    /// The palette of `scheme`.
    pub const fn new(scheme: Scheme) -> Palette {
        Palette { scheme }
    }

    /// The scheme it was made for.
    pub const fn scheme(&self) -> Scheme {
        self.scheme
    }

    /// The colour `role` is painted in, with its alpha: a translucent role is drawn over what is under it.
    pub const fn color(&self, role: Role) -> Rgba {
        let s = self.scheme;
        match role {
            Role::Surface(surface) => surface_color(s, surface),
            Role::Content(content) => content_color(s, content),
            Role::Border(Border::Subtle) => per(s, thin(0xC9C5D3, 38), thin(0x5C6370, 56)),
            Role::Border(Border::Focus) => per(s, thin(0xC9C5D3, 56), thin(0x5C6370, 82)),
            Role::Border(Border::Dialog) => per(s, solid(0x2F2C36), solid(0xD9DBE0)),
            Role::Accent(accent) => accent_color(s, accent),
            Role::Status(status, part) => status_color(s, status, part),
            Role::Presence(presence) => presence_color(s, presence),
            Role::Destructive(part) => destructive_color(s, part),
            Role::Button(part) => button_color(s, part),
            Role::Control(part) => control_color(s, part),
            Role::Markup(MarkupRole::Mention) => per(s, thin(0x6CCFF9, 51), thin(0x099DDC, 51)),
            Role::Markup(MarkupRole::Quote) => solid(0x66678D),
            Role::Markup(MarkupRole::ReplySpine) => per(s, solid(0xA9A6AE), solid(0x4F5561)),
            Role::Markup(MarkupRole::ChatText) => per(s, solid(0xEEEDF0), solid(0x30343B)),
            Role::Markup(MarkupRole::CodeText) => per(s, solid(0xE8E2E8), solid(0x614A5B)),
            Role::Markup(MarkupRole::CodeBlock) => per(s, solid(0x211F26), solid(0xF9F9FA)),
            Role::Markup(MarkupRole::CodeBlockEdge) => per(s, thin(0xA19AAD, 71), thin(0x5E5968, 56)),
            Role::Markup(MarkupRole::TableEdge) => per(s, thin(0x7A738C, 51), thin(0x5C6370, 38)),
            Role::Markup(MarkupRole::TableHeader) => per(s, solid(0x2A2730), solid(0xDEE0E4)),
            Role::Markup(MarkupRole::TableRowOdd) => per(s, solid(0x0C0B0E), solid(0xFBFBFC)),
            Role::Markup(MarkupRole::TableRowEven) => per(s, solid(0x1A181E), solid(0xEBECEF)),
            Role::Markup(MarkupRole::AlertNote) => per(s, solid(0x6CCFF9), solid(0x099DDC)),
            Role::Markup(MarkupRole::AlertTip) => per(s, solid(0x20C578), solid(0x12A159)),
            Role::Markup(MarkupRole::AlertImportant) => per(s, solid(0xBA5AF2), solid(0x9C13EC)),
            Role::Markup(MarkupRole::AlertWarning) => per(s, solid(0xF7C222), solid(0xDAA60B)),
            Role::Markup(MarkupRole::AlertCaution) => per(s, solid(0xE64C4F), solid(0xE61920)),
            Role::Markup(MarkupRole::AltBadge) => thin(0x000000, 242),
            Role::Markup(MarkupRole::AltBadgeText | MarkupRole::SpoilerPillText) => solid(0xFFFFFF),
            Role::Markup(MarkupRole::SpoilerChip) => per(s, thin(0x1A181E, 77), thin(0xEBECEF, 77)),
            Role::Markup(MarkupRole::SpoilerCover) => per(s, thin(0x000000, 51), thin(0x000000, 26)),
            Role::Markup(MarkupRole::SpoilerCoverHover) => per(s, thin(0x000000, 77), thin(0x000000, 38)),
            Role::Markup(MarkupRole::SpoilerPill) => thin(0x000000, 153),
            Role::Markup(MarkupRole::SpoilerPillHover) => thin(0x000000, 204),
            Role::Chip(part) => chip_color(s, part),
            Role::Shell(part) => shell_color(s, part),
            Role::OwnerCrown => solid(0xD8B36F),
            Role::Notice => solid(0x4285F4),
            Role::NoticeCloseHover => thin(0xFFFFFF, 38),
            Role::OnNotice => solid(0xFFFFFF),
            Role::Focus => solid(0x00B0F4),
            Role::NoColour => solid(0x99AAB5),
            Role::Speaking => per(s, solid(0x1DAF6B), solid(0x1FAD6B)),
            Role::OnScrim => solid(0xFFFFFF),
            Role::OnScrimDanger => solid(0xE53734),
            Role::OnScrimDisabled => thin(0xFFFFFF, 128),
            Role::ScrimHover => thin(0xFFFFFF, 26),
            Role::ScrimPressed => thin(0xFFFFFF, 13),
            Role::HudGround => thin(0x000000, 148),
            Role::HudEdge => thin(0xFFFFFF, 28),
            Role::HudHover => thin(0xFFFFFF, 33),
            Role::OnHudMuted => thin(0xFFFFFF, 184),
            Role::OnHud => thin(0xFFFFFF, 235),
            Role::PictureGround => solid(0x000000),
            Role::PictureEdge => thin(0xFFFFFF, 199),
            Role::RadioEdge => solid(0x413CDD),
            Role::CropShade => thin(0x2F3136, 153),
            Role::Notch => thin(0xFFFFFF, 153),
            Role::NotchOnLight => thin(0x000000, 102),
            Role::NotchOnDark => thin(0xFFFFFF, 179),
        }
    }

    /// The highlight behind selected text.
    pub const fn selection(&self) -> Rgba {
        per(self.scheme, thin(0x6CCFF9, 89), thin(0x0D7FF2, 51))
    }

    /// The layer under words on a picture: black at 78 %.
    pub const fn scrim(&self) -> Rgba {
        thin(0x000000, 199)
    }

    /// The layer a dialog lays over the window it shuts away: black at 85 %.
    pub const fn dialog_scrim(&self) -> Rgba {
        thin(0x000000, 217)
    }

    /// A mark in a picked colour, drawn as a role's mention is, its text kept readable on this scheme's base
    /// surface.
    pub fn mark(&self, picked: Rgb) -> MarkLook {
        MarkLook { text: self.readable(picked), ground: Rgba::new(picked, 26), edge: Rgba::new(picked, 77) }
    }

    /// `picked` as text on the base surface: itself where it reads, else moved in lightness toward the primary text
    /// step's, in steps of a hundredth, to the first that does.
    fn readable(&self, picked: Rgb) -> Rgb {
        let ground = self.color(Role::Surface(Surface::Base)).rgb;
        if Ratio::between(picked, ground).meets(Ratio::TEXT) {
            return picked;
        }
        let primary = self.color(Role::Content(Content::Primary)).rgb;
        let (from, to) = (picked.to_oklch(), primary.to_oklch().l);
        let direction = if to > from.l { READABLE_STEP } else { -READABLE_STEP };
        (1..)
            .map(|step| from.l + f64::from(step) * direction)
            .take_while(|l| (*l - to) * direction < 0.0)
            .map(|l| Oklch { l, ..from }.to_rgb())
            .find(|candidate| Ratio::between(*candidate, ground).meets(Ratio::TEXT))
            .unwrap_or(primary)
    }
}

/// How far a mark's text moves in lightness at each try to read on the surface.
const READABLE_STEP: f64 = 0.01;

/// The shell's own colours: tokens for the rail, the user panel, the call card and the "New" pill.
const fn shell_color(s: Scheme, part: ShellRole) -> Rgba {
    match part {
        ShellRole::RailItem => per(s, solid(0x29262F), solid(0xE5E6E9)),
        ShellRole::FolderAccent => per(s, solid(0xB0ADFF), solid(0x413CDD)),
        ShellRole::PanelControl => per(s, solid(0x201E24), solid(0xF2F3F4)),
        ShellRole::PanelRing => per(s, thin(0xC9C5D3, 8), thin(0x5C6370, 11)),
        ShellRole::TipDangerFill => per(s, solid(0x392930), solid(0xF9EBEC)),
        ShellRole::TipDangerEdge => per(s, thin(0xE53734, 82), thin(0xE53734, 82)),
        ShellRole::TipDangerText => per(s, solid(0xE8605F), solid(0xBA3332)),
        ShellRole::ControlButtonText => per(s, solid(0xCECBD4), solid(0x737B8C)),
        ShellRole::DangerText => per(s, solid(0xE84D4A), solid(0xD92629)),
        ShellRole::TertiaryMuted => per(s, solid(0x9D97AA), solid(0x7E8696)),
        ShellRole::NewPill => solid(0x484B51),
        ShellRole::LiveBadge => solid(0xDC2626),
        ShellRole::ModeratedMark => solid(0xEF4444),
        ShellRole::CallCardEdge => per(s, thin(0xC9C5D3, 17), thin(0x5C6370, 25)),
        ShellRole::ControlButtonHoverText => per(s, solid(0xF4F4F6), solid(0x2E3138)),
        ShellRole::PanelPersonHover => per(s, thin(0xF4F4F6, 8), thin(0x22252A, 8)),
        ShellRole::ControlButtonHover => per(s, thin(0xCECBD4, 26), thin(0x737B8C, 26)),
        ShellRole::DangerWash => per(s, thin(0xE84D4A, 26), thin(0xD92629, 26)),
        ShellRole::DangerWashHover => per(s, thin(0xE84D4A, 51), thin(0xD92629, 51)),
        ShellRole::DangerWashDisabledHover => per(s, thin(0xE84D4A, 38), thin(0xD92629, 38)),
        ShellRole::SelectedHover => per(s, thin(0xF4F4F6, 31), thin(0x22252A, 31)),
        ShellRole::MediaRest => per(s, thin(0xFFFFFF, 9), thin(0x17191C, 9)),
        ShellRole::MediaOn => per(s, thin(0x1DAF6B, 38), thin(0x1FAD6B, 38)),
        ShellRole::MediaOnEdge => per(s, thin(0x1DAF6B, 77), thin(0x1FAD6B, 77)),
        ShellRole::KeyCapGround => per(s, solid(0x1A181E), solid(0x2E2E2E)),
        ShellRole::NagGround => solid(0x4E5058),
        ShellRole::NagText => solid(0xFFFFFF),
        ShellRole::KeyCapText => per(s, solid(0xE5E4E9), solid(0xFAFAFA)),
        ShellRole::MediaOnHover => per(s, thin(0x1DAF6B, 51), thin(0x1FAD6B, 51)),
        ShellRole::SwitcherSelected => per(s, thin(0xC9C5D3, 38), thin(0x17191C, 13)),
        ShellRole::SwitcherField => per(s, solid(0x0C0B0E), solid(0xEBECEF)),
        ShellRole::SwitcherBadge => per(s, solid(0x2A2730), solid(0xDEE0E4)),
        ShellRole::SwitcherOpener => per(s, solid(0x29262F), solid(0xDCDEE2)),
        ShellRole::RoundToolHover => per(s, solid(0x3E3C44), solid(0xCBCDD1)),
        ShellRole::SheetTab => per(s, solid(0xB0ADFF), solid(0x413CDD)),
        ShellRole::QuickAction => per(s, solid(0x232028), thin(0x17191C, 13)),
        ShellRole::HeadingRest => per(s, solid(0x9D97AA), solid(0x22252A)),
        ShellRole::BannerShade => thin(0x000000, 77),
        ShellRole::BannerShadow => thin(0x000000, 230),
        ShellRole::BannerScrolledText => per(s, solid(0xFFFFFF), solid(0x22252A)),
        ShellRole::BannerScrolledShadow => per(s, thin(0x000000, 230), thin(0x000000, 0)),
    }
}

/// surfaces.
const fn surface_color(s: Scheme, surface: Surface) -> Rgba {
    match surface {
        Surface::Base => per(s, solid(0x1E1D23), solid(0xF0F1F3)),
        Surface::Raised | Surface::Chrome => per(s, solid(0x1A181E), solid(0xEBECEF)),
        Surface::Page => per(s, solid(0x1A181E), solid(0xFBFBFC)),
        Surface::Overlay => per(s, solid(0x2A2730), solid(0xFBFBFC)),
        Surface::Inset => per(s, solid(0x242229), solid(0xF3F4F5)),
        Surface::Tertiary => per(s, solid(0x2A2730), solid(0xDEE0E4)),
        Surface::Well => per(s, solid(0x232028), solid(0xE6E7EA)),
        Surface::Toast => per(s, solid(0x0C0B0E), solid(0xFBFBFC)),
        Surface::Hover => per(s, thin(0xFFFFFF, 13), thin(0x17191C, 13)),
        Surface::Pressed => per(s, thin(0xFFFFFF, 26), thin(0x17191C, 26)),
    }
}

/// text steps.
const fn content_color(s: Scheme, content: Content) -> Rgba {
    match content {
        Content::Primary => per(s, solid(0xF4F4F6), solid(0x22252A)),
        Content::Secondary => per(s, solid(0xE5E4E9), solid(0x4E535F)),
        Content::Muted => per(s, solid(0xCECBD4), solid(0x616876)),
        Content::Tertiary => per(s, solid(0xB1ACBB), solid(0x6E7686)),
        Content::Disabled => per(s, solid(0x958FA3), solid(0x777F90)),
    }
}

/// The accent: the brand, with its hovers and its tints.
const fn accent_color(s: Scheme, accent: AccentRole) -> Rgba {
    match accent {
        AccentRole::Fill => Rgba::new(BRAND, u8::MAX),
        AccentRole::FillHover => solid(0x3732C8),
        AccentRole::FillPressed => solid(0x3B36C7),
        AccentRole::OnFill => solid(0xFFFFFF),
        AccentRole::Text => per(s, solid(0x6CCFF9), solid(0x099DDC)),
        AccentRole::Tint => per(s, solid(0x282562), solid(0xE5E4F8)),
        AccentRole::TintHover => per(s, solid(0x2D2979), solid(0xD9D9F6)),
    }
}

/// presence dots.
const fn presence_color(s: Scheme, presence: PresenceRole) -> Rgba {
    match presence {
        PresenceRole::Online => per(s, solid(0x1DAF6B), solid(0x1FAD6B)),
        PresenceRole::Idle => per(s, solid(0xF6BB09), solid(0xDAA60B)),
        PresenceRole::DoNotDisturb => per(s, solid(0xEF4343), solid(0xD92629)),
        PresenceRole::Offline => per(s, solid(0x9CA3B0), solid(0x818C98)),
    }
}

/// danger button fills.
const fn destructive_color(s: Scheme, part: DestructiveRole) -> Rgba {
    match part {
        DestructiveRole::Fill => per(s, solid(0xCB3437), solid(0xDE474A)),
        DestructiveRole::FillHover => per(s, solid(0xAF2628), solid(0xC2393B)),
        DestructiveRole::FillPressed => solid(0x941F21),
        DestructiveRole::OnFill => solid(0xFFFFFF),
    }
}

/// What a button takes beyond the surfaces and the accent.
const fn button_color(s: Scheme, part: ButtonRole) -> Rgba {
    match part {
        ButtonRole::PrimaryEdge => solid(0x635FE3),
        ButtonRole::PrimaryEdgeHover => solid(0x5753D1),
        ButtonRole::SecondaryText => per(s, solid(0xFFFFFF), solid(0x2E3138)),
        ButtonRole::SecondaryFillHover => per(s, solid(0x36343C), solid(0xEEEEEF)),
        ButtonRole::SecondaryEdgeHover => per(s, thin(0xBEB9C7, 64), thin(0x636A79, 80)),
        ButtonRole::DangerEdge => thin(0xDC383A, 179),
        ButtonRole::DangerEdgeHover => thin(0xBD282B, 184),
        ButtonRole::GhostHover => per(s, thin(0xF4F4F6, 31), thin(0x22252A, 31)),
        ButtonRole::GhostPressed => per(s, thin(0xF4F4F6, 15), thin(0x22252A, 15)),
        ButtonRole::OnNoticeHover => thin(0xFFFFFF, 217),
        ButtonRole::OnNoticePressed => thin(0xFFFFFF, 191),
        ButtonRole::NoticeGhostText => thin(0xFFFFFF, 204),
    }
}

/// The form controls' own colours.
const fn control_color(s: Scheme, part: ControlRole) -> Rgba {
    match part {
        ControlRole::SwitchOff => solid(0x6B7280),
        ControlRole::CheckEdge => per(s, thin(0xD5D2DA, 112), solid(0x363A42)),
        ControlRole::RadioFill => per(s, thin(0x414044, 191), thin(0xF1F2F3, 187)),
        ControlRole::RadioEdgeOn => per(s, solid(0x413CDD), solid(0x3D38C2)),
        ControlRole::SliderTrack => per(s, solid(0x5B5C7C), solid(0x7C7D9C)),
        ControlRole::SliderFillEnd => per(s, solid(0xBDBAFF), solid(0x3430A4)),
        ControlRole::SliderHandleEdge => per(s, solid(0x171537), solid(0xD6D5F5)),
        ControlRole::SliderHandleEdgeHover => per(s, solid(0x2D2A8E), solid(0x8885E8)),
        ControlRole::Scroller => per(s, solid(0x7F7C88), solid(0x858A92)),
        ControlRole::ScrollerHover => per(s, solid(0xB5B3B9), solid(0x595C61)),
        ControlRole::TriStateDeny => per(s, solid(0xCF3534), solid(0xE84F4C)),
        ControlRole::TriStateAllow => per(s, solid(0x1F9F64), solid(0x39B67C)),
        ControlRole::MenuDangerHover => per(s, thin(0xF08F8D, 27), thin(0x8A2A29, 27)),
    }
}

/// The colours of a reaction chip: another's on its own fill and edge, one's own on the accent's.
const fn chip_color(s: Scheme, part: ChipRole) -> Rgba {
    match part {
        ChipRole::Fill => per(s, solid(0x1A181E), solid(0xE7E8F0)),
        ChipRole::Edge => per(s, thin(0x000000, 0), solid(0xE5E6F1)),
        ChipRole::Ink => per(s, solid(0xB1ACBB), solid(0x22252A)),
        ChipRole::FillHover => per(s, thin(0xFFFFFF, 13), solid(0xE6E7F0)),
        ChipRole::EdgeHover => per(s, thin(0xC9C5D3, 38), solid(0xD7D7ED)),
        ChipRole::OwnEdge => per(s, solid(0x413CDD), thin(0x413CDD, 115)),
        ChipRole::OwnInk => per(s, solid(0xFAFAFA), solid(0x413CDD)),
    }
}

/// status colours.
const fn status_color(s: Scheme, status: Status, part: StatusRole) -> Rgba {
    match (status, part) {
        (Status::Success, StatusRole::Fill | StatusRole::Text) => per(s, solid(0x1DAF6B), solid(0x1FAD6B)),
        (Status::Warning, StatusRole::Fill) => per(s, solid(0xF6BB09), solid(0xDAA60B)),
        (Status::Warning, StatusRole::Text) => per(s, solid(0xF7C222), solid(0xDAA60B)),
        (Status::Danger, StatusRole::Fill) => solid(0xE53734),
        (Status::Danger, StatusRole::Text) => per(s, solid(0xE8605F), solid(0xBA3332)),
        (Status::Info, StatusRole::Fill | StatusRole::Text) => per(s, solid(0x6CCFF9), solid(0x099DDC)),
        (Status::Success | Status::Danger, StatusRole::OnFill) => solid(0xFFFFFF),
        (Status::Warning | Status::Info, StatusRole::OnFill) => solid(0x0C0B0E),
        (Status::Success, StatusRole::Tint) => per(s, solid(0x293235), solid(0xE9F5F0)),
        (Status::Warning, StatusRole::Tint) => per(s, solid(0x3A332D), solid(0xF8F4E8)),
        (Status::Danger, StatusRole::Tint) => per(s, solid(0x392930), solid(0xF9EBEC)),
        (Status::Info, StatusRole::Tint) => per(s, solid(0x2F3540), solid(0xE7F4F9)),
    }
}
