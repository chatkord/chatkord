//! The Edit attachment dialog: a file of the composer's strip, its name, the alt text that describes it and whether it
//! is shown covered as a spoiler; and Edit alt text, the same dialog's alt text alone, for a picture already sent.

use super::*;
use crate::place::AttachState;
use crate::place::{DiscussionMessage, Pane, Upload};
use proto::files::{AttachmentName, FileId};
use proto::rules::{AltText, Cover, MAX_ALT_CHARS};

/// What is done in the Edit attachment dialog.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum AttachmentEdit {
    /// The alt text typed.
    Alt(String),
    /// "Mark as spoiler" pressed.
    Spoiler,
}

/// The file the dialog describes: one of the strip, whose name and cover go too, or a picture sent, whose alt text
/// alone is the server's to change.
#[derive(Debug)]
enum Describing {
    Strip { upload: Upload, name: AttachmentName, spoiler: bool },
    Sent { message: MessageId, file: FileId, save: SentSave },
}

/// Where Save stands for a picture sent: the server answers before the dialog closes.
#[derive(Debug)]
enum SentSave {
    Unasked,
    Asked,
    Refused(Sentence),
}

/// A file being described: one of the composer's strip, or a picture already sent.
#[derive(Debug)]
pub struct EditingAttachment {
    pane: Pane,
    file: Describing,
    alt: String,
    opened: (String, bool),
}

impl EditingAttachment {
    /// The name it is sent with, which the field shows and which the server fixes when the file goes up; none for a
    /// picture already sent, whose dialog is Edit alt text and shows no name.
    pub fn name(&self) -> Option<&str> {
        match &self.file {
            Describing::Strip { name, .. } => Some(name.as_str()),
            Describing::Sent { .. } => None,
        }
    }

    /// The alt text as it is typed now.
    pub fn alt(&self) -> &str {
        &self.alt
    }

    /// How many more characters the alt text takes.
    pub fn left(&self) -> usize {
        MAX_ALT_CHARS - self.alt.chars().count()
    }

    /// "Mark as spoiler" is on; none for a picture already sent, whose cover is not the dialog's.
    pub fn spoiler(&self) -> Option<bool> {
        match &self.file {
            Describing::Strip { spoiler, .. } => Some(*spoiler),
            Describing::Sent { .. } => None,
        }
    }

    /// A picture sent's alt text was asked of the server, which has not answered yet: nothing in it can be changed.
    pub fn saving(&self) -> bool {
        matches!(self.file, Describing::Sent { save: SentSave::Asked, .. })
    }

    /// Why the server did not take the alt text Save asked last, until it is asked again.
    pub fn refused(&self) -> Option<&Sentence> {
        match &self.file {
            Describing::Sent { save: SentSave::Refused(why), .. } => Some(why),
            Describing::Strip { .. } | Describing::Sent { .. } => None,
        }
    }

    /// Whether Save does something now: the alt text is none or one the wire takes, and none is being saved.
    pub fn ready(&self) -> bool {
        !self.saving() && (self.alt.trim().is_empty() || AltText::parse(&self.alt).is_ok())
    }

    /// The alt text Save gives: none where it is blank.
    fn described(&self) -> Option<AltText> {
        AltText::parse(&self.alt).ok()
    }
}

impl Confirming for EditingAttachment {
    fn holds_outside(&self) -> bool {
        self.saving() || (self.alt.as_str(), self.spoiler().unwrap_or(false)) != (self.opened.0.as_str(), self.opened.1)
    }

    fn holds_cancel(&self) -> bool {
        self.saving()
    }

    fn said(&mut self, said: DialogMessage) -> Next {
        if self.saving() {
            return Next::Stays;
        }
        match said {
            DialogMessage::Attachment(AttachmentEdit::Alt(typed)) => {
                if typed.chars().count() <= MAX_ALT_CHARS {
                    self.alt = typed;
                }
                Next::Stays
            }
            DialogMessage::Attachment(AttachmentEdit::Spoiler) => {
                if let Describing::Strip { spoiler, .. } = &mut self.file {
                    *spoiler = !*spoiler;
                }
                Next::Stays
            }
            // A picture sent's Save is the window's: it asks the server from what the discussion holds now.
            DialogMessage::Confirm => match &self.file {
                Describing::Strip { upload, spoiler, .. } if self.ready() => {
                    let described = DiscussionMessage::Describe {
                        upload: *upload,
                        alt: self.described(),
                        cover: Cover::of_wire(*spoiler),
                    };
                    Next::Telling(self.pane.carrying(described))
                }
                Describing::Strip { .. } | Describing::Sent { .. } => Next::Stays,
            },
            _ => Next::Stays,
        }
    }
}

impl Window {
    /// Edit attachment on a file of the strip of the discussion `pane` names: its dialog opens, and the file's menu goes.
    pub(super) fn edit_attachment(&mut self, id: PlaceId, pane: Pane, upload: Upload, at: Moment) -> Vec<Ask> {
        let editing = self.place(id).and_then(|place| {
            let composing = place.composing(&place.in_pane(pane)?.compose)?;
            let file = composing.files().iter().find(|file| file.upload == upload)?;
            if matches!(file.state, AttachState::Refused(_)) {
                return None;
            }
            let alt = file.alt.as_ref().map(|alt| alt.as_str().to_owned()).unwrap_or_default();
            let spoiler = file.cover == Cover::Spoiler;
            let file = Describing::Strip { upload, name: file.name.clone(), spoiler };
            Some(EditingAttachment { pane, file, opened: (alt.clone(), spoiler), alt })
        });
        if let Some(editing) = editing {
            self.desk.dialog = Some(Open::Place(Dialog { place: id, asking: Asking::Attachment(editing), call: None }));
        }
        self.at(id, pane.carrying(DiscussionMessage::CloseFileMenu), at)
    }

    /// Edit alt text on a picture of a sent message of the discussion `pane` names, which this account wrote: its
    /// dialog opens, and the picture's menu goes.
    pub(super) fn edit_alt(
        &mut self,
        id: PlaceId,
        pane: Pane,
        message: MessageId,
        file: FileId,
        at: Moment,
    ) -> Vec<Ask> {
        let editing = self.place(id).and_then(|place| {
            let open = place.in_pane(pane)?;
            let held = open.timeline()?.get(&message).filter(|held| place.may_edit(pane, held))?;
            let sent = held.attachments.iter().find(|sent| sent.file == file && sent.picture.is_some())?;
            let alt = sent.alt.as_ref().map(|alt| alt.as_str().to_owned()).unwrap_or_default();
            Some(EditingAttachment {
                pane,
                file: Describing::Sent { message, file, save: SentSave::Unasked },
                opened: (alt.clone(), false),
                alt,
            })
        });
        if let Some(editing) = editing {
            self.desk.dialog = Some(Open::Place(Dialog { place: id, asking: Asking::Attachment(editing), call: None }));
        }
        self.at(id, pane.carrying(DiscussionMessage::CloseMenu), at)
    }

    /// The Edit alt text dialog of a picture sent is open, so Save is the window's.
    pub(super) fn describing_sent(&self) -> bool {
        matches!(
            self.desk.place_dialog().map(|dialog| &dialog.asking),
            Some(Asking::Attachment(EditingAttachment { file: Describing::Sent { .. }, .. }))
        )
    }

    /// Save in Edit alt text: the message's edit is asked with the picture's alt text changed, the dialog waiting for
    /// the answer; where the message is no longer there, the dialog says so.
    pub(super) fn save_alt(&mut self) -> Vec<Ask> {
        let Some(dialog) = self.desk.place_dialog() else { return Vec::new() };
        let Asking::Attachment(editing) = &dialog.asking else { return Vec::new() };
        let Describing::Sent { message, file, .. } = &editing.file else { return Vec::new() };
        if !editing.ready() {
            return Vec::new();
        }
        let id = dialog.place;
        let asked = self.place(id).and_then(|place| place.alt_edit(editing.pane, message, *file, editing.described()));
        let Some(Dialog { asking: Asking::Attachment(editing), .. }) = self.desk.place_dialog_mut() else {
            return Vec::new();
        };
        let Describing::Sent { save, .. } = &mut editing.file else { return Vec::new() };
        match asked {
            Some(asked) => {
                *save = SentSave::Asked;
                vec![Ask::At(id, asked)]
            }
            None => {
                *save = SentSave::Refused(Sentence::Phrase(Phrase::AltNotUpdatedGone));
                Vec::new()
            }
        }
    }

    /// The server's answer to an edit of a picture's alt text at server `id`: the dialog that asked it closes once it
    /// is taken, which its discussion then shows and a toast says, and stays saying why it was not.
    pub(super) fn alt_changed(
        &mut self,
        id: PlaceId,
        changed: Result<Box<chat::Message>, LinkError>,
        at: Moment,
    ) -> Vec<Ask> {
        let asked = match self.desk.place_dialog_mut() {
            Some(Dialog { place, asking: Asking::Attachment(editing), .. }) if *place == id && editing.saving() => {
                Some(editing)
            }
            _ => None,
        };
        let Some(editing) = asked else {
            return self.at(id, place::Message::Discussion(DiscussionMessage::AltChanged(changed)), at);
        };
        match changed {
            Ok(message) => {
                let pane = editing.pane;
                self.desk.dialog = None;
                self.at(id, pane.carrying(DiscussionMessage::AltChanged(Ok(message))), at)
            }
            Err(failed) => {
                if let Describing::Sent { save, .. } = &mut editing.file {
                    *save = SentSave::Refused(words::failure::alt_not_updated(&failed));
                }
                Vec::new()
            }
        }
    }
}
