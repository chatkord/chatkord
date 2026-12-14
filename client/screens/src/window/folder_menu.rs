//! A rail folder's menu: what is done to the folder as a whole.

use super::*;
use choices::FolderId;

/// What an entry of a folder's menu does.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FolderPick {
    /// Its settings open: its name, its colour, and deleting it.
    Settings,
}

/// A folder's menu while it is open.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FolderMenuView {
    /// The folder it is about.
    pub folder: FolderId,
    /// The folder's name as the rail shows it.
    pub name: String,
    /// Its entries in order, each with its words.
    pub entries: Vec<(FolderPick, Phrase)>,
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
            entries: vec![(FolderPick::Settings, Phrase::FolderSettings)],
        })
    }

    /// An entry of the folder's menu: the menu closes, and what it names opens.
    pub(super) fn on_folder_pick(&mut self, pick: FolderPick) -> Vec<Ask> {
        let Some(open) = self.folder_menu() else { return Vec::new() };
        self.desk.menu = None;
        match pick {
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
    fn a_folders_menu_offers_its_settings_alone_and_a_second_ask_puts_it_away() {
        let clock = Clock(Instant::now());
        let (mut window, ..) = gathered(&clock);
        let folder = folder_of(&window).id;
        window.update(Message::FolderMenu(folder), clock.at());
        let open = window.folder_menu().expect("the menu");
        assert_eq!(open.entries, vec![(FolderPick::Settings, Phrase::FolderSettings)]);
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
}
