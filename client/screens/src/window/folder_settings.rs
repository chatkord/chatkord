//! A rail folder's settings: its name and colour, saved together, or the folder deleted, its servers left in its place.
//! The window's own dialog, as a folder is none of its servers'.

use super::*;
use crate::colour::{self, Picker};
use choices::{FOLDER_NAME_MOST, Folder, FolderId};
use proto::rules::Colour;

/// A folder's settings being changed: its name as typed and its colour as picked.
#[derive(Debug)]
pub struct FolderSettings {
    id: FolderId,
    name: String,
    /// The name and colour as they were when it opened, so a press outside loses nothing changed.
    kept: (String, Option<Colour>),
    colour: Picker,
}

impl FolderSettings {
    /// Settings open on `folder`, its colour picked over `fallback`, the theme's while it has none.
    fn new(folder: &Folder, fallback: Colour) -> FolderSettings {
        let name = folder.name.clone().unwrap_or_default();
        FolderSettings {
            id: folder.id,
            kept: (name.clone(), folder.colour),
            name,
            colour: Picker::new(folder.colour, fallback),
        }
    }

    /// Whether a press outside would lose something: a name or colour changed, or the picker open.
    fn changed(&self) -> bool {
        self.colour.is_open() || (self.name.as_str(), self.colour.current()) != (self.kept.0.as_str(), self.kept.1)
    }
}

/// A folder's settings as drawn.
#[derive(Debug)]
pub struct FolderSettingsView<'a> {
    /// The name as typed; empty while it has none of its own.
    pub name: &'a str,
    /// What the name field shows while empty: the name made of its servers'.
    pub placeholder: String,
    /// The colour's field, on the theme's while none is picked.
    pub colour: &'a Picker,
}

impl Window {
    /// The settings of folder `id` open over the window.
    pub(super) fn open_folder_settings(&mut self, id: FolderId) -> Vec<Ask> {
        let arranged = self.arranged();
        let Some(folder) = arranged.folder_of(id) else { return Vec::new() };
        let accent = design::Palette::new(self.voice.look.theme.resolve(self.system_appearance))
            .color(design::Role::Shell(design::ShellRole::FolderAccent))
            .rgb;
        let fallback = Colour::new(accent.r, accent.g, accent.b);
        self.desk.dialog = Some(Open::Folder(FolderSettings::new(folder, fallback)));
        Vec::new()
    }

    /// The folder's settings while they are open.
    pub fn folder_settings(&self) -> Option<FolderSettingsView<'_>> {
        let Some(Open::Folder(open)) = self.desk.dialog.as_ref() else { return None };
        let arranged = self.arranged();
        let folder = arranged.folder_of(open.id)?;
        Some(FolderSettingsView {
            name: &open.name,
            placeholder: self.folder_generated_name(folder),
            colour: &open.colour,
        })
    }

    /// What is done in the folder's settings: Save keeps the name and the colour as one change, Delete folder removes it
    /// asking nothing, and Cancel, Escape or a press outside with nothing changed closes it.
    pub(super) fn on_folder_settings(&mut self, said: DialogMessage) -> Vec<Ask> {
        let Some(Open::Folder(open)) = self.desk.dialog.as_mut() else { return Vec::new() };
        let id = open.id;
        match said {
            DialogMessage::Named(name) => {
                if name.chars().count() <= FOLDER_NAME_MOST {
                    open.name = name;
                }
                Vec::new()
            }
            DialogMessage::Colour(message) => {
                open.colour.update(message);
                Vec::new()
            }
            DialogMessage::Outside if open.changed() => Vec::new(),
            DialogMessage::Cancel | DialogMessage::Outside => {
                self.desk.dialog = None;
                Vec::new()
            }
            DialogMessage::Confirm => {
                open.colour.update(colour::Message::Done);
                let (name, colour) = (open.name.clone(), open.colour.current());
                self.desk.dialog = None;
                let arranged = self.arranged();
                match arranged.renamed(id, &name).and_then(|named| named.recoloured(id, colour)) {
                    Ok(order) => self.keep_arrangement(order),
                    Err(_) => Vec::new(),
                }
            }
            DialogMessage::Remove => {
                self.desk.dialog = None;
                match self.arranged().removed(id) {
                    Ok(order) => self.keep_arrangement(order),
                    Err(_) => Vec::new(),
                }
            }
            DialogMessage::Password(_)
            | DialogMessage::Reveal
            | DialogMessage::AlsoDelete
            | DialogMessage::Invite(_)
            | DialogMessage::CopyTemporary
            | DialogMessage::SetUp(_)
            | DialogMessage::Making(_)
            | DialogMessage::Profile(_)
            | DialogMessage::Attachment(_) => Vec::new(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::rail_folders::tests::{folder_of, gathered};
    use super::*;
    use crate::harness::Clock;
    use std::time::Instant;

    fn opened(clock: &Clock) -> (Window, FolderId) {
        let (mut window, ..) = gathered(clock);
        let folder = folder_of(&window).id;
        window.update(Message::FolderMenu(folder), clock.at());
        window.update(Message::FolderPick(FolderPick::Settings), clock.at());
        (window, folder)
    }

    fn said(window: &mut Window, clock: &Clock, said: DialogMessage) -> Vec<Ask> {
        window.update(Message::Dialog(said), clock.at())
    }

    #[test]
    fn save_keeps_the_name_and_colour_as_one_change_and_a_blank_name_is_its_servers_again() {
        let clock = Clock(Instant::now());
        let (mut window, folder) = opened(&clock);
        let open = window.folder_settings().expect("open");
        assert_eq!((open.name, open.placeholder.as_str()), ("", "Night Owls and Book club"), "no name of its own");
        assert!(open.colour.current().is_none(), "the theme's colour while none is chosen");
        said(&mut window, &clock, DialogMessage::Named("Clubs".into()));
        said(&mut window, &clock, DialogMessage::Colour(colour::Message::Typed("#3d7fd6".into())));
        let todo = said(&mut window, &clock, DialogMessage::Confirm);
        let [Ask::Keep(Keep::Rail(order))] = &todo[..] else { panic!("one change kept: {todo:?}") };
        let kept = order.folder_of(folder).expect("the folder");
        assert_eq!(kept.name.as_deref(), Some("Clubs"));
        assert_eq!(kept.colour, Some(Colour::parse("#3d7fd6").expect("a colour")));
        assert!(window.folder_settings().is_none(), "Save closes it");
        assert_eq!(folder_of(&window).tile.tip.name, "Clubs", "the rail names it so");

        window.update(Message::FolderMenu(folder), clock.at());
        window.update(Message::FolderPick(FolderPick::Settings), clock.at());
        assert_eq!(window.folder_settings().map(|open| open.name), Some("Clubs"));
        said(&mut window, &clock, DialogMessage::Named("   ".into()));
        said(&mut window, &clock, DialogMessage::Confirm);
        assert_eq!(folder_of(&window).tile.tip.name, "Night Owls and Book club", "called by its servers again");
    }

    #[test]
    fn a_name_past_the_most_is_refused_where_it_is_typed() {
        let clock = Clock(Instant::now());
        let (mut window, _) = opened(&clock);
        said(&mut window, &clock, DialogMessage::Named("a".repeat(FOLDER_NAME_MOST)));
        said(&mut window, &clock, DialogMessage::Named("a".repeat(FOLDER_NAME_MOST + 1)));
        assert_eq!(window.folder_settings().map(|open| open.name.chars().count()), Some(FOLDER_NAME_MOST));
    }

    #[test]
    fn delete_folder_asks_nothing_and_leaves_its_servers_in_its_place() {
        let clock = Clock(Instant::now());
        let (mut window, folder) = opened(&clock);
        let todo = said(&mut window, &clock, DialogMessage::Remove);
        let [Ask::Keep(Keep::Rail(order))] = &todo[..] else { panic!("kept: {todo:?}") };
        assert!(order.folder_of(folder).is_none() && order.entries().len() == 2, "{order:?}");
        assert!(window.dialog().is_none() && window.folder_settings().is_none(), "no question asked");
    }

    #[test]
    fn a_press_outside_closes_it_only_while_nothing_changed() {
        let clock = Clock(Instant::now());
        let (mut window, _) = opened(&clock);
        said(&mut window, &clock, DialogMessage::Named("Clubs".into()));
        assert!(said(&mut window, &clock, DialogMessage::Outside).is_empty());
        assert!(window.folder_settings().is_some(), "a typed name keeps it");
        let todo = said(&mut window, &clock, DialogMessage::Cancel);
        assert!(todo.is_empty() && window.folder_settings().is_none(), "Cancel keeps nothing: {todo:?}");
        let (mut window, _) = opened(&clock);
        said(&mut window, &clock, DialogMessage::Outside);
        assert!(window.folder_settings().is_none(), "nothing changed: it closes");
    }
}
