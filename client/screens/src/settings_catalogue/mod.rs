//! The person's settings, said once: each page the list offers, its sections and rows, the words each is named and
//! searched by, and which control each row is. The list, every page and the search read it.

mod rows;
pub mod search;
mod table;

use crate::SettingsTarget;
use words::{Phrase, Text};

pub use rows::{Choice, Control, RowDid, Said, Step};
pub use table::{CATALOGUE, entry, row};

macro_rules! ids {
    ($(#[$meta:meta])* $name:ident { $($(#[$variant_meta:meta])* $variant:ident),* $(,)? }) => {
        $(#[$meta])*
        #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
        pub enum $name {
            $($(#[$variant_meta])* $variant),*
        }

        impl $name {
            /// Every one, in the order declared.
            pub const ALL: [$name; [$($name::$variant),*].len()] = [$($name::$variant),*];
        }
    };
}

ids! {
    /// A section of a page: a heading and the rows under it, which the search finds and shows as a card.
    SectionId {
        /// Profile: the account's name, picture and colour.
        ProfileCustomization,
        /// Account: the password.
        SignInDetails,
        /// Account: deleting the account.
        DangerZone,
        /// Appearance: the preview of messages.
        Preview,
        /// Appearance: where the theme moved to.
        Theme,
        /// Appearance: the zoom.
        AppZoomLevel,
        /// Appearance: how messages are drawn.
        Messages,
        /// Themes: the base theme.
        BaseTheme,
        /// Notifications: desktop popups.
        General,
        /// Notifications: the window's own sounds.
        Sounds,
        /// Chat: how links are shown.
        Display,
        /// Voice and video: the devices and what the microphone goes through.
        Audio,
        /// Voice and video: the camera.
        Video,
        /// Accessibility: whether the window moves.
        Motion,
        /// Language: the language the window is said in.
        InterfaceLanguage,
        /// Desktop: how the window starts and closes.
        DesktopWindow,
        /// Advanced: updates and the debug report.
        AdvancedDesktop,
        /// Licences: this build.
        Client,
        /// Licences: what it is built with.
        BuiltWith,
    }
}

ids! {
    /// A row of a page: one control, or one part the page draws itself.
    RowId {
        /// Profile: the username, which cannot change.
        Username,
        /// Profile: the name others see.
        DisplayName,
        /// Profile: the pronouns others see.
        Pronouns,
        /// Profile: the picture others see.
        Avatar,
        /// Profile: the banner behind the profile card.
        Banner,
        /// Profile: the colour others see.
        AccentColor,
        /// Profile: the words about oneself.
        AboutMe,
        /// Account: change the password.
        Password,
        /// Account: delete the account.
        DeleteAccount,
        /// Appearance: the preview of messages.
        MessagesPreview,
        /// Appearance: the pointer to Themes.
        ThemeLink,
        /// Appearance: the zoom's steps.
        AppZoom,
        /// Appearance: the message text size's steps.
        ChatFontSize,
        /// Appearance: the space between messages' steps.
        GroupSpacing,
        /// Themes: the choice of theme.
        BaseTheme,
        /// Notifications: desktop popups.
        DesktopNotifications,
        /// Notifications: the window's own sounds.
        EventSounds,
        /// Notifications: the sound a message makes.
        MessageSounds,
        /// Chat: previews of links.
        SendPreviews,
        /// Voice and video: the microphone.
        InputDevice,
        /// Voice and video: the speaker.
        OutputDevice,
        /// Voice and video: play a test sound.
        TestSound,
        /// Voice and video: how loud the microphone is.
        InputVolume,
        /// Voice and video: automatic gain.
        AutomaticGain,
        /// Voice and video: echo cancellation.
        EchoCancellation,
        /// Voice and video: noise suppression.
        NoiseSuppression,
        /// Voice and video: the noise gate.
        NoiseGate,
        /// Voice and video: the gate's threshold.
        GateThreshold,
        /// Voice and video: the threshold from the room.
        GateFromRoom,
        /// Voice and video: the microphone's test and meter.
        MicTest,
        /// Voice and video: the camera.
        Camera,
        /// Voice and video: mirror the camera.
        MirrorCamera,
        /// Voice and video: the camera's preview and test.
        CameraTest,
        /// Voice and video: the picture asked of the camera.
        CameraQuality,
        /// Voice and video: the pictures a second asked of the camera.
        CameraFrameRate,
        /// Accessibility: follow the system's motion preference.
        SyncReducedMotion,
        /// Accessibility: reduce motion.
        ReduceMotion,
        /// Language: the choice of language.
        InterfaceLanguage,
        /// Desktop: open at sign-in.
        LaunchAtLogin,
        /// Desktop: open in the tray at sign-in.
        StartMinimized,
        /// Desktop: the window comes back at its size and place.
        RememberWindow,
        /// Desktop: the icon in the tray.
        ShowTrayIcon,
        /// Desktop: minimising sends the window to the tray.
        MinimizeToTray,
        /// Desktop: closing keeps Chatkord in the tray.
        CloseToTray,
        /// Advanced: no automatic updates.
        DisableAutoUpdates,
        /// Advanced: check for or restart into an update.
        CheckForUpdates,
        /// Advanced: the client's debug report.
        DebugReport,
        /// Licences: the client's version, protocol, licence and source.
        ClientFacts,
        /// Licences: what it is built with.
        BuiltWith,
    }
}

/// How the list groups the pages.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Group {
    /// The open server's account.
    YourAccount,
    /// This device's.
    AppSettings,
}

/// The icon a page has in the list.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PageIcon {
    /// Account.
    Shield,
    /// Appearance.
    PaintBrush,
    /// Themes.
    Swatches,
    /// Notifications.
    Bell,
    /// Chat.
    ChatCircle,
    /// Voice and video.
    Microphone,
    /// Accessibility.
    PersonSimpleCircle,
    /// Language.
    Translate,
    /// Desktop.
    Desktop,
    /// Advanced.
    Gear,
    /// Profile, and a server's Members.
    User,
    /// Licences, and a server's About.
    Info,
    /// A server's Emoji.
    Smiley,
    /// A server's or a channel's Webhooks.
    WebhooksLogo,
    /// Invites.
    Ticket,
    /// A server's Bans.
    Prohibit,
    /// What's new.
    Sparkle,
    /// Submit feedback.
    ChatCircleDots,
}

/// What a page is named.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PageName {
    /// Always the same words.
    Fixed(Phrase),
    /// The desktop app's, named by the system the window runs on.
    DesktopApp,
}

/// What a page, a section or a row needs of the window to be offered.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Needs {
    /// Nothing.
    Always,
    /// The open server is signed in.
    SignedIn,
    /// The system offers startup and the tray.
    Startup,
    /// The build updates itself.
    Updates,
    /// The probe has heard the room.
    Room,
    /// Settings stand beside their list, as at the desktop shape.
    Beside,
}

/// The words under a heading or a row.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Note {
    /// Words that fit a line.
    Phrase(Phrase),
    /// Words longer than a line.
    Text(Text),
    /// What the row's state says of itself.
    Said,
}

/// How wide a select stands.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SelectWidth {
    /// A short word or two.
    Small,
    /// A name.
    Medium,
    /// A device's name.
    Wide,
    /// The whole column.
    Full,
}

/// Which control a row is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    /// On or off.
    Switch,
    /// One of a list.
    Select(SelectWidth),
    /// A slider over a few named steps.
    Steps,
    /// A slider over a range.
    Slider,
    /// A press.
    Button,
    /// A fixed value.
    Value,
    /// Drawn by its page.
    Part,
}

/// A page of the person's settings.
#[derive(Clone, Copy, Debug)]
pub struct PageEntry {
    /// Where it leads; never a server's page.
    pub target: SettingsTarget,
    /// How the list groups it; none where it is reached another way.
    pub group: Option<Group>,
    /// Its icon in the list.
    pub icon: PageIcon,
    /// What it is named.
    pub name: PageName,
    /// What it needs to be offered.
    pub needs: Needs,
    /// Its sections, top down.
    pub sections: &'static [SectionEntry],
}

/// How a section's rows stand.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SectionLook {
    /// On the page, apart.
    Plain,
    /// In one card, a rule between them.
    Card,
    /// Beside the person's own card as it would be saved.
    Previewed,
}

/// A heading and what is under it.
#[derive(Clone, Copy, Debug)]
pub struct SectionEntry {
    /// Which it is.
    pub id: SectionId,
    /// Its heading; none for the page's top, above its first heading.
    pub heading: Option<Phrase>,
    /// What is said under the heading.
    pub description: Option<Note>,
    /// The words the search finds it by, a comma-separated list as the language says it.
    pub keywords: Option<Text>,
    /// Its rows, in runs each under a sub-heading of its own.
    pub subs: &'static [SubEntry],
    /// How its rows stand.
    pub look: SectionLook,
}

/// A run of rows under one small heading.
#[derive(Clone, Copy, Debug)]
pub struct SubEntry {
    /// Its heading, none for rows straight under the section's.
    pub heading: Option<Phrase>,
    /// Its rows.
    pub rows: &'static [RowEntry],
}

/// One row.
#[derive(Clone, Copy, Debug)]
pub struct RowEntry {
    /// Which it is.
    pub id: RowId,
    /// What it is named.
    pub label: Phrase,
    /// Whether the label shows; else only a screen reader says it, its heading naming it.
    pub titled: bool,
    /// The words under it.
    pub note: Option<Note>,
    /// Which control it is.
    pub kind: Kind,
    /// The words the search finds it by.
    pub keywords: Option<Text>,
    /// What it needs to be offered.
    pub needs: Needs,
}

impl RowEntry {
    /// A row with its label shown, no note, no keywords, always offered.
    pub(crate) const fn new(id: RowId, label: Phrase, kind: Kind) -> RowEntry {
        RowEntry { id, label, titled: true, note: None, kind, keywords: None, needs: Needs::Always }
    }

    /// The same row with its label said to a screen reader only.
    pub(crate) const fn untitled(self) -> RowEntry {
        RowEntry { titled: false, ..self }
    }

    /// The same row with `note` under it.
    pub(crate) const fn noted(self, note: Note) -> RowEntry {
        RowEntry { note: Some(note), ..self }
    }

    /// The same row offered only where `needs` holds.
    pub(crate) const fn needing(self, needs: Needs) -> RowEntry {
        RowEntry { needs, ..self }
    }
}

impl SectionEntry {
    /// A section with a heading, no description, no keywords.
    pub(crate) const fn new(id: SectionId, heading: Option<Phrase>, subs: &'static [SubEntry]) -> SectionEntry {
        SectionEntry { id, heading, description: None, keywords: None, subs, look: SectionLook::Plain }
    }

    /// The same section with its rows in one card.
    pub(crate) const fn carded(self) -> SectionEntry {
        SectionEntry { look: SectionLook::Card, ..self }
    }

    /// The same section with its rows beside the person's own card.
    pub(crate) const fn previewed(self) -> SectionEntry {
        SectionEntry { look: SectionLook::Previewed, ..self }
    }

    /// The same section found by `keywords`.
    pub(crate) const fn found_by(self, keywords: Text) -> SectionEntry {
        SectionEntry { keywords: Some(keywords), ..self }
    }

    /// The same section with `description` under its heading.
    pub(crate) const fn described(self, description: Note) -> SectionEntry {
        SectionEntry { description: Some(description), ..self }
    }

    /// Every row of the section, in order.
    pub fn rows(&self) -> impl Iterator<Item = &'static RowEntry> {
        self.subs.iter().flat_map(|sub| sub.rows.iter())
    }
}

impl PageEntry {
    /// Every section's rows of the page, in order.
    pub fn rows(&self) -> impl Iterator<Item = &'static RowEntry> {
        self.sections.iter().flat_map(SectionEntry::rows)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::harness::{Clock, id, tell, two_signed_in};
    use crate::window::{DevicePage, Message};
    use crate::{AccountPage, Window, place};
    use choices::Remembered;
    use std::collections::BTreeMap;
    use std::time::Instant;

    #[test]
    fn every_row_and_section_is_in_the_catalogue_once() {
        for each in RowId::ALL {
            let met = CATALOGUE.iter().flat_map(|page| page.rows()).filter(|row| row.id == each).count();
            assert_eq!(met, 1, "{each:?}");
        }
        for each in SectionId::ALL {
            let met = CATALOGUE.iter().flat_map(|page| page.sections).filter(|section| section.id == each).count();
            assert_eq!(met, 1, "{each:?}");
        }
        let rows: usize = CATALOGUE.iter().map(|page| page.rows().count()).sum();
        let sections: usize = CATALOGUE.iter().map(|page| page.sections.len()).sum();
        assert_eq!((rows, sections), (RowId::ALL.len(), SectionId::ALL.len()));
    }

    #[test]
    fn profile_and_licences_are_unlisted_and_every_other_page_is_grouped() {
        for page in &CATALOGUE {
            let unlisted =
                matches!(page.target, SettingsTarget::Profile | SettingsTarget::Device(DevicePage::Licences));
            assert_eq!(page.group.is_none(), unlisted, "{:?}", page.target);
        }
    }

    #[test]
    fn every_row_but_a_part_has_a_control_of_its_kind() {
        let clock = Clock(Instant::now());
        let remembered = Remembered { startup: Some(choices::Startup::default()), ..Remembered::default() };
        let signed = two_signed_in(&clock);
        let mut window = signed.remembering(remembered, BTreeMap::new());
        let owls = id(&window, 0);
        let opens = [Some(AccountPage::Profile), Some(AccountPage::Account), None];
        for open in opens {
            match open {
                Some(page) => {
                    tell(&mut window, &clock, owls, place::Message::Page(place::PageMessage::OpenAccount(page)));
                }
                None => break,
            }
            check_open(&window);
        }
        for page in [
            DevicePage::Appearance,
            DevicePage::Themes,
            DevicePage::Notifications,
            DevicePage::Chat,
            DevicePage::VoiceAndVideo,
            DevicePage::Accessibility,
            DevicePage::Language,
            DevicePage::Desktop,
            DevicePage::Advanced,
            DevicePage::Licences,
        ] {
            window.update(Message::OpenDevice(page), clock.at());
            check_open(&window);
        }
    }

    fn check_open(window: &Window) {
        let target = window.settings_target().expect("a page is open");
        let page = entry(target).expect("the catalogue has it");
        for row in page.rows().filter(|row| row.needs == Needs::Always || row.needs == Needs::SignedIn) {
            let control = window.row(row.id).unwrap_or_else(|| panic!("{:?} on {target:?}", row.id));
            assert!(control.is(row.kind), "{:?}: {control:?} is not {:?}", row.id, row.kind);
        }
    }
}
