//! The open tab's form when it holds a change not yet saved: what leaving it would lose, so leaving is refused with a
//! flash until it is saved or reset.

use super::*;
use crate::AccountPage;

/// What a person did on the unsaved changes bar.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum UnsavedMessage {
    /// The open form put back to what the server last said.
    Reset,
    /// The open form's one edit sent.
    Save,
}

/// The unsaved changes bar.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Unsaved {
    /// Whether it flashes now: a leave was refused a moment ago.
    pub flashing: bool,
    /// Whether a save is out: both buttons wait for its answer.
    pub saving: bool,
}

/// Whether `message` would leave the open tab's form.
fn leaves(message: &Message) -> bool {
    use place::PageMessage::{
        ChannelPage, CloseAccount, CloseChannelSettings, CloseSettings, OpenAccount, OpenChannelSettings, Settings,
    };
    match message {
        Message::OpenSettings
        | Message::OpenDevice(_)
        | Message::CloseDevice
        | Message::SettingsList
        | Message::Rail(_)
        | Message::Open(_)
        | Message::SettingsSearch(SearchMessage::Open(_)) => true,
        Message::At(_, place::Message::Page(page)) => matches!(
            page,
            OpenAccount(AccountPage::Account)
                | CloseAccount
                | Settings(_)
                | CloseSettings
                | OpenChannelSettings(_)
                | ChannelPage(_)
                | CloseChannelSettings
        ),
        _ => false,
    }
}

impl Window {
    /// The bar, while the account page's form holds a change not yet saved.
    pub fn unsaved(&self) -> Option<Unsaved> {
        let form = self.account()?.editing().filter(|form| form.unsaved())?;
        Some(Unsaved {
            flashing: self.layout.unsaved_flash.is_some_and(|until| until > self.times.now),
            saving: form.saving(),
        })
    }

    /// A leave refused at `at`: the bar flashes for [`design::UNSAVED_FLASH`] and the message does nothing. Choosing
    /// the tab already open is no leave.
    pub(super) fn refuse_leaving(&mut self, message: &Message, at: Moment) -> bool {
        if self.unsaved().is_none() || !leaves(message) || self.stays(message) {
            return false;
        }
        self.layout.unsaved_flash = Some(at.now + design::UNSAVED_FLASH);
        true
    }

    /// Whether `message` names the tab or page the open form is on.
    fn stays(&self, message: &Message) -> bool {
        use place::PageMessage::{ChannelPage, Settings};
        let Message::At(id, place::Message::Page(page)) = message else { return false };
        let Some(place) = self.place(*id) else { return false };
        match page {
            Settings(tab) => place.settings().is_some_and(|open| open.page() == *tab),
            ChannelPage(tab) => place.channel_window().is_some_and(|open| open.page() == *tab),
            _ => false,
        }
    }

    /// The bar's reset or save.
    pub(super) fn on_unsaved(&mut self, message: UnsavedMessage, _at: Moment) -> Vec<Ask> {
        let Some(id) = self.account().map(Place::id) else { return Vec::new() };
        let Some(place) = self.places.iter_mut().find(|place| place.id() == id) else { return Vec::new() };
        match message {
            UnsavedMessage::Reset => {
                place.reset_unsaved();
                Vec::new()
            }
            UnsavedMessage::Save => place.save_unsaved().into_iter().map(|ask| Ask::At(id, ask)).collect(),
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
        let typed = crate::ProfileMessage::DisplayName("Ada L".into());
        tell(&mut window, clock, owls, place::Message::Page(place::PageMessage::Profile(typed)));
        window
    }

    #[test]
    fn a_typed_display_name_is_unsaved_until_reset() {
        let clock = Clock(Instant::now());
        let mut window = typing(&clock);
        assert_eq!(window.unsaved(), Some(Unsaved { flashing: false, saving: false }));
        window.update(Message::Unsaved(UnsavedMessage::Reset), clock.at());
        assert!(window.unsaved().is_none());
    }

    #[test]
    fn saving_asks_the_one_edit_and_greys_the_bar_until_answered() {
        let clock = Clock(Instant::now());
        let mut window = typing(&clock);
        let owls = id(&window, 0);
        let todo = window.update(Message::Unsaved(UnsavedMessage::Save), clock.at());
        assert!(
            todo.iter().any(|done| matches!(done, Ask::At(at, ask) if *at == owls && ask.op().is_some())),
            "{todo:?}"
        );
        assert_eq!(window.unsaved(), Some(Unsaved { flashing: false, saving: true }));
        let again = window.update(Message::Unsaved(UnsavedMessage::Save), clock.at());
        assert!(again.is_empty(), "a second press while one is out asks nothing");
        let taken = place::PageMessage::Saved { form: crate::Form::Profile, answer: Ok(()) };
        tell(&mut window, &clock, owls, place::Message::Page(taken));
        assert!(window.unsaved().is_none(), "the server's answer made the edit what it keeps");
    }

    #[test]
    fn leaving_while_unsaved_is_refused_and_flashes_for_300_ms() {
        let clock = Clock(Instant::now());
        let mut window = typing(&clock);
        window.update(Message::OpenDevice(DevicePage::Appearance), clock.at());
        assert_eq!(window.settings_target(), Some(SettingsTarget::Profile));
        assert_eq!(window.unsaved(), Some(Unsaved { flashing: true, saving: false }));
        let later = Clock(clock.0 + Duration::from_millis(300));
        window.update(Message::Tick, later.at());
        assert_eq!(window.unsaved(), Some(Unsaved { flashing: false, saving: false }));
    }

    #[test]
    fn at_the_mobile_shape_back_is_refused_while_unsaved_and_the_header_flashes() {
        let clock = Clock(Instant::now());
        let mut window = typing(&clock);
        let narrow = Room { width: 480.0, height: 800.0 };
        window.set_room(narrow);
        let shown = |window: &Window| window.settings_shown(&window.frame(narrow));
        assert_eq!(shown(&window), SettingsShown::Page);
        assert_eq!(window.unsaved(), Some(Unsaved { flashing: false, saving: false }));
        window.update(Message::SettingsList, clock.at());
        assert_eq!(shown(&window), SettingsShown::Page, "Back is refused");
        assert_eq!(window.unsaved(), Some(Unsaved { flashing: true, saving: false }));
        window.update(Message::Unsaved(UnsavedMessage::Reset), clock.at());
        window.update(Message::SettingsList, clock.at());
        assert_eq!(shown(&window), SettingsShown::List, "once nothing is unsaved Back goes");
    }

    #[test]
    fn every_page_message_that_leaves_a_form_is_refused() {
        use place::PageMessage::{ChannelPage, CloseChannelSettings, OpenChannelSettings};
        let clock = Clock(Instant::now());
        let mut window = typing(&clock);
        let owls = id(&window, 0);
        let general = place::ListKey::Channel(crate::harness::channel_id(crate::harness::GENERAL));
        for leave in [OpenChannelSettings(general), ChannelPage(crate::ChannelPage::Invites), CloseChannelSettings] {
            let todo = window.update(Message::At(owls, place::Message::Page(leave)), clock.at());
            assert!(
                todo.iter().all(|ask| matches!(ask, Ask::WakeAt(_))),
                "only the flash's end is woken for: {todo:?}"
            );
            assert_eq!(window.settings_target(), Some(SettingsTarget::Profile));
            assert!(window.unsaved().is_some_and(|bar| bar.flashing));
        }
    }

    #[test]
    fn the_bar_follows_the_open_tabs_form_alone() {
        let clock = Clock(Instant::now());
        let mut window = typing(&clock);
        let owls = id(&window, 0);
        assert!(window.unsaved().is_some());
        window.update(Message::Unsaved(UnsavedMessage::Reset), clock.at());
        assert!(window.unsaved().is_none());
        tell(&mut window, &clock, owls, place::Message::Page(place::PageMessage::OpenAccount(AccountPage::Account)));
        assert!(window.unsaved().is_none(), "the account tab holds no form");
        window.update(Message::OpenDevice(DevicePage::Appearance), clock.at());
        assert!(window.unsaved().is_none(), "nor does a device page");
    }

    #[test]
    fn a_refused_save_leaves_the_edit_and_says_why() {
        let clock = Clock(Instant::now());
        let mut window = typing(&clock);
        let owls = id(&window, 0);
        window.update(Message::Unsaved(UnsavedMessage::Save), clock.at());
        let refused =
            place::PageMessage::Saved { form: crate::Form::Profile, answer: Err(terms::LinkError::Unanswered) };
        tell(&mut window, &clock, owls, place::Message::Page(refused));
        assert_eq!(
            window.unsaved(),
            Some(Unsaved { flashing: false, saving: false }),
            "the edit stays, and may be sent again"
        );
        let toast = window.toast().expect("a toast says why");
        assert_eq!(toast.telling.kind, design::Status::Danger);
    }

    #[test]
    fn choosing_another_role_is_not_leaving() {
        use crate::harness::{ADMIN_PLACE, ADMIN_ROLE, MEMBER_ROLE, placed_holding, role_id, roles_listed};
        let clock = Clock(Instant::now());
        let (mut window, owls) =
            placed_holding(&clock, ADMIN_PLACE, proto::rules::Grants::from_words(&["MANAGE_ROLES"]));
        roles_listed(&mut window, &clock, owls);
        let page = |message| place::Message::Page(message);
        tell(&mut window, &clock, owls, page(place::PageMessage::Settings(crate::Page::Roles)));
        tell(
            &mut window,
            &clock,
            owls,
            page(place::PageMessage::Roles(crate::RolesMessage::Choose(role_id(MEMBER_ROLE)))),
        );
        tell(&mut window, &clock, owls, page(place::PageMessage::Roles(crate::RolesMessage::Name("Newcomers".into()))));
        assert!(window.unsaved().is_some(), "a role edited is the roles draft's change");
        window.update(
            Message::At(owls, page(place::PageMessage::Roles(crate::RolesMessage::Choose(role_id(ADMIN_ROLE))))),
            clock.at(),
        );
        assert_eq!(window.unsaved().map(|bar| bar.flashing), Some(false), "choosing is not refused");
        window.update(Message::At(owls, page(place::PageMessage::Settings(crate::Page::About))), clock.at());
        assert_eq!(window.unsaved().map(|bar| bar.flashing), Some(true), "another tab is");
        let again =
            window.update(Message::At(owls, page(place::PageMessage::Settings(crate::Page::Roles))), clock.at());
        assert!(
            again.iter().all(|ask| !matches!(ask, Ask::At(..))),
            "the tab already open is no leave and reloads nothing"
        );
    }
}
