//! The catalogue's pages, sections and rows, in the order the list and the pages show them.

use super::{
    Group, Kind, Needs, Note, PageEntry, PageIcon, PageName, RowEntry, RowId, SectionEntry, SectionId, SelectWidth,
    SubEntry,
};
use crate::{DevicePage, SettingsTarget};
use words::{Phrase, Text};

const fn bare(rows: &'static [RowEntry]) -> SubEntry {
    SubEntry { heading: None, rows }
}

const fn under(heading: Phrase, rows: &'static [RowEntry]) -> SubEntry {
    SubEntry { heading: Some(heading), rows }
}

/// Every page the person's settings have, in the list's order.
pub static CATALOGUE: [PageEntry; 12] = [
    PageEntry {
        target: SettingsTarget::Profile,
        group: None,
        icon: PageIcon::User,
        name: PageName::Fixed(Phrase::Profile),
        needs: Needs::SignedIn,
        sections: &[SectionEntry::new(
            SectionId::ProfileCustomization,
            Some(Phrase::ProfileCustomization),
            &[bare(&[
                RowEntry::new(RowId::Username, Phrase::UsernameLabel, Kind::Value),
                RowEntry::new(RowId::DisplayName, Phrase::DisplayName, Kind::Part),
                RowEntry::new(RowId::Pronouns, Phrase::Pronouns, Kind::Part),
                RowEntry::new(RowId::Avatar, Phrase::Avatar, Kind::Part),
                RowEntry::new(RowId::Banner, Phrase::BannerLabel, Kind::Part),
                RowEntry::new(RowId::AccentColor, Phrase::AccentColor, Kind::Part),
                RowEntry::new(RowId::AboutMe, Phrase::AboutMe, Kind::Part),
            ])],
        )
        .described(Note::Text(Text::ProfileCustomizationNote))
        .previewed()],
    },
    PageEntry {
        target: SettingsTarget::Account,
        group: Some(Group::YourAccount),
        icon: PageIcon::Shield,
        name: PageName::Fixed(Phrase::Account),
        needs: Needs::SignedIn,
        sections: &[
            SectionEntry::new(
                SectionId::SignInDetails,
                Some(Phrase::SignInDetails),
                &[bare(&[RowEntry::new(RowId::Password, Phrase::PasswordLabel, Kind::Button)])],
            )
            .found_by(Text::SearchSignInDetails)
            .carded(),
            SectionEntry::new(
                SectionId::DangerZone,
                Some(Phrase::DangerZone),
                &[bare(&[RowEntry::new(RowId::DeleteAccount, Phrase::DeleteAccount, Kind::Button).noted(Note::Said)])],
            )
            .found_by(Text::SearchDangerZone)
            .carded(),
        ],
    },
    PageEntry {
        target: SettingsTarget::Device(DevicePage::Appearance),
        group: Some(Group::AppSettings),
        icon: PageIcon::PaintBrush,
        name: PageName::Fixed(Phrase::Appearance),
        needs: Needs::Always,
        sections: &[
            SectionEntry::new(
                SectionId::Preview,
                None,
                &[bare(&[RowEntry::new(RowId::MessagesPreview, Phrase::PreviewLabel, Kind::Part)
                    .untitled()
                    .needing(Needs::Beside)])],
            ),
            SectionEntry::new(
                SectionId::Theme,
                Some(Phrase::ThemeLabel),
                &[bare(&[RowEntry::new(RowId::ThemeLink, Phrase::ThemeMoved, Kind::Part).untitled()])],
            )
            .found_by(Text::SearchTheme),
            SectionEntry::new(
                SectionId::AppZoomLevel,
                Some(Phrase::AppZoomLevel),
                &[bare(&[RowEntry::new(RowId::AppZoom, Phrase::AppZoomLevel, Kind::Steps).untitled()])],
            )
            .found_by(Text::SearchAppZoomLevel),
            SectionEntry::new(
                SectionId::Messages,
                Some(Phrase::MessagesHeading),
                &[bare(&[
                    RowEntry::new(RowId::ChatFontSize, Phrase::ChatFontSize, Kind::Steps),
                    RowEntry::new(RowId::GroupSpacing, Phrase::RunGapLabel, Kind::Steps),
                ])],
            )
            .found_by(Text::SearchMessagesPage),
        ],
    },
    PageEntry {
        target: SettingsTarget::Device(DevicePage::Themes),
        group: Some(Group::AppSettings),
        icon: PageIcon::Swatches,
        name: PageName::Fixed(Phrase::Themes),
        needs: Needs::Always,
        sections: &[SectionEntry::new(
            SectionId::BaseTheme,
            Some(Phrase::BaseTheme),
            &[bare(&[RowEntry::new(RowId::BaseTheme, Phrase::BaseTheme, Kind::Part).untitled()])],
        )
        .found_by(Text::SearchBaseTheme)],
    },
    PageEntry {
        target: SettingsTarget::Device(DevicePage::Notifications),
        group: Some(Group::AppSettings),
        icon: PageIcon::Bell,
        name: PageName::Fixed(Phrase::Notifications),
        needs: Needs::Always,
        sections: &[
            SectionEntry::new(
                SectionId::General,
                Some(Phrase::General),
                &[bare(&[RowEntry::new(
                    RowId::DesktopNotifications,
                    Phrase::EnableDesktopNotifications,
                    Kind::Switch,
                )
                .noted(Note::Text(Text::EnableDesktopNotificationsNote))])],
            )
            .found_by(Text::SearchNotificationsGeneral),
            SectionEntry::new(
                SectionId::Sounds,
                Some(Phrase::Sounds),
                &[bare(&[
                    RowEntry::new(RowId::EventSounds, Phrase::EventSounds, Kind::Switch),
                    RowEntry::new(RowId::MessageSounds, Phrase::MessageSounds, Kind::Switch)
                        .noted(Note::Phrase(Phrase::MessageSoundsNote)),
                ])],
            )
            .found_by(Text::SearchSounds),
        ],
    },
    PageEntry {
        target: SettingsTarget::Device(DevicePage::Chat),
        group: Some(Group::AppSettings),
        icon: PageIcon::ChatCircle,
        name: PageName::Fixed(Phrase::Chat),
        needs: Needs::Always,
        sections: &[SectionEntry::new(
            SectionId::Display,
            Some(Phrase::DisplayHeading),
            &[under(
                Phrase::LinkPreviews,
                &[RowEntry::new(RowId::SendPreviews, Phrase::ShowPreviews, Kind::Switch)
                    .noted(Note::Text(Text::ShowPreviewsNote))],
            )],
        )
        .found_by(Text::SearchChatDisplay)],
    },
    PageEntry {
        target: SettingsTarget::Device(DevicePage::VoiceAndVideo),
        group: Some(Group::AppSettings),
        icon: PageIcon::Microphone,
        name: PageName::Fixed(Phrase::VoiceAndVideo),
        needs: Needs::Always,
        sections: &[
            SectionEntry::new(
                SectionId::Audio,
                Some(Phrase::Audio),
                &[
                    under(
                        Phrase::InputAndOutput,
                        &[
                            RowEntry::new(RowId::InputDevice, Phrase::InputDevice, Kind::Select(SelectWidth::Wide)),
                            RowEntry::new(RowId::OutputDevice, Phrase::OutputDevice, Kind::Select(SelectWidth::Wide)),
                            RowEntry::new(RowId::TestSound, Phrase::PlayTestSound, Kind::Button).untitled(),
                        ],
                    ),
                    under(
                        Phrase::Volume,
                        &[RowEntry::new(RowId::InputVolume, Phrase::InputVolume, Kind::Slider).noted(Note::Said)],
                    ),
                    under(
                        Phrase::VoiceProcessing,
                        &[
                            RowEntry::new(RowId::AutomaticGain, Phrase::AutomaticGainControl, Kind::Switch)
                                .noted(Note::Phrase(Phrase::AutomaticGainControlNote)),
                            RowEntry::new(RowId::EchoCancellation, Phrase::EchoCancellation, Kind::Switch)
                                .noted(Note::Phrase(Phrase::EchoCancellationHint)),
                            RowEntry::new(
                                RowId::NoiseSuppression,
                                Phrase::NoiseSuppression,
                                Kind::Select(SelectWidth::Medium),
                            )
                            .noted(Note::Said),
                            RowEntry::new(RowId::NoiseGate, Phrase::NoiseGate, Kind::Switch)
                                .noted(Note::Phrase(Phrase::NoiseGateHint)),
                            RowEntry::new(RowId::GateThreshold, Phrase::GateThreshold, Kind::Slider),
                            RowEntry::new(RowId::GateFromRoom, Phrase::SetFromRoom, Kind::Button)
                                .untitled()
                                .needing(Needs::Room),
                        ],
                    ),
                    under(Phrase::MicTest, &[RowEntry::new(RowId::MicTest, Phrase::MicTest, Kind::Part).untitled()]),
                ],
            )
            .found_by(Text::SearchAudio),
            SectionEntry::new(
                SectionId::Video,
                Some(Phrase::Video),
                &[bare(&[
                    RowEntry::new(RowId::Camera, Phrase::Camera, Kind::Select(SelectWidth::Wide)),
                    RowEntry::new(RowId::MirrorCamera, Phrase::MirrorCamera, Kind::Switch),
                    RowEntry::new(RowId::CameraTest, Phrase::TestCamera, Kind::Part).untitled(),
                    RowEntry::new(RowId::CameraQuality, Phrase::CameraQuality, Kind::Select(SelectWidth::Small)),
                    RowEntry::new(RowId::CameraFrameRate, Phrase::CameraFrameRate, Kind::Select(SelectWidth::Small)),
                ])],
            )
            .found_by(Text::SearchVideo),
        ],
    },
    PageEntry {
        target: SettingsTarget::Device(DevicePage::Accessibility),
        group: Some(Group::AppSettings),
        icon: PageIcon::PersonSimpleCircle,
        name: PageName::Fixed(Phrase::Accessibility),
        needs: Needs::Always,
        sections: &[SectionEntry::new(
            SectionId::Motion,
            Some(Phrase::Motion),
            &[bare(&[
                RowEntry::new(RowId::SyncReducedMotion, Phrase::SyncReducedMotion, Kind::Switch)
                    .noted(Note::Text(Text::SyncReducedMotionNote)),
                RowEntry::new(RowId::ReduceMotion, Phrase::ReduceMotion, Kind::Switch).noted(Note::Said),
            ])],
        )
        .found_by(Text::SearchMotion)],
    },
    PageEntry {
        target: SettingsTarget::Device(DevicePage::Language),
        group: Some(Group::AppSettings),
        icon: PageIcon::Translate,
        name: PageName::Fixed(Phrase::LanguageLabel),
        needs: Needs::Always,
        sections: &[SectionEntry::new(
            SectionId::InterfaceLanguage,
            Some(Phrase::InterfaceLanguage),
            &[bare(&[RowEntry::new(
                RowId::InterfaceLanguage,
                Phrase::InterfaceLanguageSelect,
                Kind::Select(SelectWidth::Full),
            )
            .untitled()])],
        )
        .found_by(Text::SearchLanguage)],
    },
    PageEntry {
        target: SettingsTarget::Device(DevicePage::Desktop),
        group: Some(Group::AppSettings),
        icon: PageIcon::Desktop,
        name: PageName::DesktopApp,
        needs: Needs::Startup,
        sections: &[SectionEntry::new(
            SectionId::DesktopWindow,
            Some(Phrase::DesktopWindow),
            &[bare(&[
                RowEntry::new(RowId::LaunchAtLogin, Phrase::LaunchAtLogin, Kind::Switch),
                RowEntry::new(RowId::StartMinimized, Phrase::StartMinimized, Kind::Switch)
                    .noted(Note::Phrase(Phrase::StartMinimizedNote)),
                RowEntry::new(RowId::RememberWindow, Phrase::RememberWindow, Kind::Switch),
                RowEntry::new(RowId::ShowTrayIcon, Phrase::ShowTrayIcon, Kind::Switch),
                RowEntry::new(RowId::MinimizeToTray, Phrase::MinimizeToTray, Kind::Switch),
                RowEntry::new(RowId::CloseToTray, Phrase::CloseToTray, Kind::Switch),
            ])],
        )
        .described(Note::Said)
        .found_by(Text::SearchDesktopWindow)],
    },
    PageEntry {
        target: SettingsTarget::Device(DevicePage::Advanced),
        group: Some(Group::AppSettings),
        icon: PageIcon::Gear,
        name: PageName::Fixed(Phrase::Advanced),
        needs: Needs::Always,
        sections: &[SectionEntry::new(
            SectionId::AdvancedDesktop,
            Some(Phrase::AdvancedDesktop),
            &[bare(&[
                RowEntry::new(RowId::DisableAutoUpdates, Phrase::DisableAutomaticUpdates, Kind::Switch)
                    .needing(Needs::Updates),
                RowEntry::new(RowId::CheckForUpdates, Phrase::CheckForUpdates, Kind::Button).noted(Note::Said),
                RowEntry::new(RowId::DebugReport, Phrase::DebugReport, Kind::Button).noted(Note::Said),
            ])],
        )
        .found_by(Text::SearchAdvancedDesktop)],
    },
    PageEntry {
        target: SettingsTarget::Device(DevicePage::Licences),
        group: None,
        icon: PageIcon::Info,
        name: PageName::Fixed(Phrase::Licences),
        needs: Needs::Always,
        sections: &[
            SectionEntry::new(
                SectionId::Client,
                Some(Phrase::AboutClient),
                &[bare(&[RowEntry::new(RowId::ClientFacts, Phrase::AboutClient, Kind::Part).untitled()])],
            ),
            SectionEntry::new(
                SectionId::BuiltWith,
                Some(Phrase::BuiltWith),
                &[bare(&[RowEntry::new(RowId::BuiltWith, Phrase::BuiltWith, Kind::Part).untitled()])],
            )
            .described(Note::Phrase(Phrase::BuiltWithBody)),
        ],
    },
];

/// The page `target` leads to; none for a server's page.
pub fn entry(target: SettingsTarget) -> Option<&'static PageEntry> {
    CATALOGUE.iter().find(|page| page.target == target)
}

/// The row `id`, found by walking the catalogue.
pub fn row(id: RowId) -> Option<&'static RowEntry> {
    CATALOGUE.iter().flat_map(PageEntry::rows).find(|row| row.id == id)
}
