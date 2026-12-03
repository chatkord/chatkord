//! A display name typed on the profile page and not yet saved: what leaving it would lose, so leaving is refused
//! with a flash until it is saved or reset.

use super::*;
use crate::AccountPage;

/// What a person did on the unsaved changes bar.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum UnsavedMessage {
    /// The typed name put back to the saved one.
    Reset,
    /// The typed name saved, as Enter does.
    Save,
}

/// The unsaved changes bar.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Unsaved {
    /// Whether it flashes now: a leave was refused a moment ago.
    pub flashing: bool,
}

/// Whether `message` would leave the profile page.
fn leaves(message: &Message) -> bool {
    use place::PageMessage::{CloseAccount, CloseSettings, OpenAccount, Settings};
    match message {
        Message::OpenSettings
        | Message::OpenDevice(_)
        | Message::CloseDevice
        | Message::SettingsList
        | Message::Rail(_)
        | Message::Open(_)
        | Message::SettingsSearch(SearchMessage::Open(_)) => true,
        Message::At(_, place::Message::Page(page)) => {
            matches!(page, OpenAccount(AccountPage::Account) | CloseAccount | Settings(_) | CloseSettings)
        }
        _ => false,
    }
}

impl Window {
    /// The bar, while the open account's typed name is a change not yet saved.
    pub fn unsaved(&self) -> Option<Unsaved> {
        self.open()?.account().filter(|account| account.unsaved())?;
        Some(Unsaved { flashing: self.layout.unsaved_flash.is_some_and(|until| until > self.times.now) })
    }

    /// A leave refused at `at`: the bar flashes for [`design::UNSAVED_FLASH`] and the message does nothing.
    pub(super) fn refuse_leaving(&mut self, message: &Message, at: Moment) -> bool {
        if self.unsaved().is_none() || !leaves(message) {
            return false;
        }
        self.layout.unsaved_flash = Some(at.now + design::UNSAVED_FLASH);
        true
    }

    /// The bar's reset or save.
    pub(super) fn on_unsaved(&mut self, message: UnsavedMessage, at: Moment) -> Vec<Ask> {
        let Some(id) = self.open().map(Place::id) else { return Vec::new() };
        match message {
            UnsavedMessage::Reset => {
                if let Some(place) = self.places.iter_mut().find(|place| place.id() == id) {
                    place.reset_account_name();
                }
                Vec::new()
            }
            UnsavedMessage::Save => {
                self.at(id, place::Message::Page(place::PageMessage::Name(crate::NameFieldMessage::Save)), at)
            }
        }
    }

    /// When the flash ends, while it shows.
    pub(super) fn flash_due(&self) -> Option<Instant> {
        self.layout.unsaved_flash
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::AccountPage;
    use crate::harness::{Clock, id, tell, two_signed_in};
    use std::time::{Duration, Instant};

    fn typing(clock: &Clock) -> Window {
        let mut window = two_signed_in(clock);
        let owls = id(&window, 0);
        tell(&mut window, clock, owls, place::Message::Page(place::PageMessage::OpenAccount(AccountPage::Profile)));
        let typed = crate::NameFieldMessage::Typed("Ada L".into());
        tell(&mut window, clock, owls, place::Message::Page(place::PageMessage::Name(typed)));
        window
    }

    #[test]
    fn a_typed_display_name_is_unsaved_until_saved_or_reset() {
        let clock = Clock(Instant::now());
        let mut window = typing(&clock);
        assert!(window.unsaved().is_some());
        window.update(Message::Unsaved(UnsavedMessage::Reset), clock.at());
        assert!(window.unsaved().is_none());
        let typed = crate::NameFieldMessage::Typed("Ada M".into());
        let owls = id(&window, 0);
        tell(&mut window, &clock, owls, place::Message::Page(place::PageMessage::Name(typed)));
        assert!(window.unsaved().is_some());
        window.update(Message::Unsaved(UnsavedMessage::Save), clock.at());
        assert!(window.unsaved().is_none(), "asked, so it is no longer a change to lose");
    }

    #[test]
    fn leaving_while_unsaved_is_refused_and_flashes_for_300_ms() {
        let clock = Clock(Instant::now());
        let mut window = typing(&clock);
        window.update(Message::OpenDevice(DevicePage::Appearance), clock.at());
        assert_eq!(window.settings_target(), Some(SettingsTarget::Profile));
        assert_eq!(window.unsaved(), Some(Unsaved { flashing: true }));
        let later = Clock(clock.0 + Duration::from_millis(300));
        window.update(Message::Tick, later.at());
        assert_eq!(window.unsaved(), Some(Unsaved { flashing: false }));
    }
}
