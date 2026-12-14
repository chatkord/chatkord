//! A rail folder's menu: what is done to the folder as a whole.

use super::*;
use choices::{Folder, FolderId};

/// What an entry of a folder's menu does.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FolderPick {
    /// Every server in it marked read, each asked on its own.
    MarkRead,
    /// Its settings open: its name, its colour, and deleting it.
    Settings,
}

/// An entry of a folder's menu, as it is drawn.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FolderEntry {
    /// What choosing it does.
    pub pick: FolderPick,
    /// Its words.
    pub said: Phrase,
    /// It cannot be chosen now.
    pub disabled: bool,
    /// A rule sets it off from the entries above.
    pub rule_before: bool,
}

/// A folder's menu while it is open.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FolderMenuView {
    /// The folder it is about.
    pub folder: FolderId,
    /// The folder's name as the rail shows it.
    pub name: String,
    /// Its entries in order.
    pub entries: Vec<FolderEntry>,
}

impl Window {
    /// A folder's menu asked for from its tile: it opens, or closes while it is open on that folder.
    pub(super) fn on_folder_menu(&mut self, id: FolderId) -> Vec<Ask> {
        self.desk.menu = match self.desk.menu {
            Some(menu::Opened::Folder(open)) if open == id => None,
            _ => self.arranged().folder_of(id).map(|_| menu::Opened::Folder(id)),
        };
        Vec::new()
    }

    /// The folder's menu while it is open on a folder the rail still holds.
    pub fn folder_menu(&self) -> Option<FolderMenuView> {
        let Some(menu::Opened::Folder(id)) = self.desk.menu else { return None };
        let arranged = self.arranged();
        let folder = arranged.folder_of(id)?;
        Some(FolderMenuView {
            folder: id,
            name: self.folder_name(folder),
            entries: vec![
                FolderEntry {
                    pick: FolderPick::MarkRead,
                    said: Phrase::MarkFolderAsRead,
                    disabled: self.folder_readable(folder).is_empty(),
                    rule_before: false,
                },
                FolderEntry {
                    pick: FolderPick::Settings,
                    said: Phrase::FolderSettings,
                    disabled: false,
                    rule_before: true,
                },
            ],
        })
    }

    /// The servers of `folder` with something unread that can read it all at once.
    fn folder_readable(&self, folder: &Folder) -> Vec<PlaceId> {
        servers_read::readable(folder.servers().iter().filter_map(|url| self.place_of(url)))
    }

    /// An entry of the folder's menu: the menu closes, and what it names opens.
    pub(super) fn on_folder_pick(&mut self, pick: FolderPick) -> Vec<Ask> {
        let Some(open) = self.folder_menu() else { return Vec::new() };
        if open.entries.iter().any(|entry| entry.pick == pick && entry.disabled) {
            return Vec::new();
        }
        self.desk.menu = None;
        match pick {
            FolderPick::MarkRead => {
                let Some(folder) = self.arranged().folder_of(open.folder).cloned() else { return Vec::new() };
                self.mark_servers_read(self.folder_readable(&folder))
            }
            FolderPick::Settings => self.open_folder_settings(open.folder),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::rail_folders::tests::{folder_of, gathered};
    use super::*;
    use crate::harness::Clock;
    use std::time::Instant;

    #[test]
    fn a_folders_menu_offers_mark_read_off_while_none_is_unread_then_its_settings_and_a_second_ask_puts_it_away() {
        let clock = Clock(Instant::now());
        let (mut window, ..) = gathered(&clock);
        let folder = folder_of(&window).id;
        window.update(Message::FolderMenu(folder), clock.at());
        let open = window.folder_menu().expect("the menu");
        let said: Vec<_> =
            open.entries.iter().map(|entry| (entry.pick, entry.said, entry.disabled, entry.rule_before)).collect();
        assert_eq!(
            said,
            [
                (FolderPick::MarkRead, Phrase::MarkFolderAsRead, true, false),
                (FolderPick::Settings, Phrase::FolderSettings, false, true)
            ],
            "Mark folder as read is off while none is unread"
        );
        assert_eq!(open.name, "Night Owls and Book club", "named as the rail names it");
        window.update(Message::FolderMenu(folder), clock.at());
        assert!(window.folder_menu().is_none(), "asked again, it closes");
        window.update(Message::FolderMenu(folder), clock.at());
        window.update(Message::FolderPick(FolderPick::Settings), clock.at());
        assert!(
            window.folder_menu().is_none() && window.folder_settings().is_some(),
            "Folder settings opens its dialog"
        );
    }

    #[test]
    fn mark_folder_as_read_asks_each_server_with_something_unread_on_its_own_and_one_refused_says_one_line() {
        use crate::harness::{Op, channel_id, channels_holding, is, offering, refused, tell};
        use proto::chatkord_v1::{ErrorCode, Feature};
        let clock = Clock(Instant::now());
        let (mut window, owls, books) = gathered(&clock);
        let folder = folder_of(&window).id;
        for at in [owls, books] {
            offering(&mut window, &clock, at, &[Feature::ChannelListView]);
        }
        let mut listed = channels_holding(Default::default());
        listed.standings.get_mut(&channel_id("general")).expect("general").unread = 2;
        tell(&mut window, &clock, owls, place::Message::Lobby(place::LobbyMessage::Channels(Ok(Box::new(listed)))));
        window.update(Message::FolderMenu(folder), clock.at());
        assert!(!window.folder_menu().unwrap().entries[0].disabled, "one server has something unread");
        let todo = window.update(Message::FolderPick(FolderPick::MarkRead), clock.at());
        assert!(
            matches!(&todo[..], [Ask::At(at, ask)] if *at == owls && is(ask, Op::MarkServerRead)),
            "only the server with something unread is asked: {todo:?}"
        );
        assert!(window.folder_menu().is_none(), "the menu closes");
        let refusal = place::Message::Read(crate::ReadMessage::Marked(Err(refused(ErrorCode::Internal))));
        tell(&mut window, &clock, owls, refusal);
        assert!(window.toast().is_some(), "a server that refuses says one line");
        assert!(tell(&mut window, &clock, books, place::Message::Read(crate::ReadMessage::Marked(Ok(())))).is_empty());
    }
}
