//! The system the window runs on and what the settings' footer says of this build.

use super::*;
use crate::settings_catalogue::Said;
use words::Phrase;

/// The system the window runs on, as the host reads it once at the start.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct SystemSaid {
    /// Its name and release as it names itself (a distribution's pretty name, Windows' product name).
    pub name: String,
    /// Its kernel's or build's version.
    pub version: String,
    /// The processor's architecture, `std::env::consts::ARCH`.
    pub arch: String,
    /// Which desktop it is, which names the app's settings page.
    pub os: Os,
}

/// Which desktop the window is on.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Os {
    /// A Linux desktop.
    Linux,
    /// Windows.
    Windows,
    /// Any other.
    #[default]
    Other,
}

impl Window {
    /// The system the window is on, as the host told it.
    pub fn system(&self) -> &SystemSaid {
        &self.system
    }

    /// The system told: kept for the footer and the app's page name.
    pub(super) fn on_system(&mut self, said: SystemSaid) -> Vec<Ask> {
        self.system = said;
        Vec::new()
    }

    /// What the system asks for, told: kept for the motion sync switch and the System theme's circle.
    pub(super) fn on_system_appearance(&mut self, asked: design::Appearance) -> Vec<Ask> {
        self.system_appearance = asked;
        Vec::new()
    }

    /// The scheme the System theme draws now, whichever theme is chosen.
    pub fn system_scheme(&self) -> design::Scheme {
        design::Preference::System.resolve(self.system_appearance)
    }

    /// The words that name `page` in the list and on its heading: the desktop's by the system the window is on.
    pub fn page_name(&self, page: &crate::settings_catalogue::PageEntry) -> Phrase {
        match page.name {
            crate::settings_catalogue::PageName::Fixed(phrase) => phrase,
            crate::settings_catalogue::PageName::DesktopApp => match self.system.os {
                Os::Linux => Phrase::LinuxApp,
                Os::Windows => Phrase::WindowsApp,
                Os::Other => Phrase::DesktopApp,
            },
        }
    }

    /// The footer's lines, in order.
    pub fn client_info(&self) -> Vec<Said> {
        let channel = match channel::THIS.channel {
            channel::Channel::Stable => Phrase::ChannelStable,
            channel::Channel::Dev => Phrase::ChannelDev,
        };
        let stated = self.stated();
        let mut lines = vec![
            Said::Sentence(Sentence::DesktopBuild {
                channel: self.words().phrase(channel).into_owned(),
                version: stated.version.clone(),
            }),
            Said::Sentence(Sentence::ProtocolLine(stated.protocol)),
        ];
        if !self.system.name.is_empty() {
            lines.push(Said::Sentence(Sentence::SystemLine {
                name: self.system.name.clone(),
                version: self.system.version.clone(),
                arch: self.system.arch.clone(),
            }));
        }
        if let Some(place) = self.account().filter(|place| place.signed_in())
            && let Some(build) = place.build()
        {
            lines.push(Said::Sentence(Sentence::ServerBuildLine {
                server: place.server().shown().to_string(),
                build: build.to_string(),
            }));
        }
        lines
    }

    /// The footer pressed: its lines go on the clipboard, one a line.
    pub(super) fn copy_client_info(&mut self) -> Vec<Ask> {
        let words = self.words();
        let text = self.client_info().iter().map(|line| line.say(words)).collect::<Vec<_>>().join("\n");
        self.desk.copying = Some(Copying { place: None, text: Secret::new(text), what: Copied::ClientInfo });
        Vec::new()
    }
}
