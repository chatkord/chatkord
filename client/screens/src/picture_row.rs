//! A picture row, a server's on Overview and in the set-up dialog and this account's on its page: Choose a picture, or
//! Change picture and Remove once one is held; Uploading… while one goes up; the refusal in one sentence under the
//! row. What it holds is the server's or the account's picture, or one sent and waiting for the dialog's Save.

use proto::files::{FileId, FileKind};
use std::sync::Arc;
use terms::FileError;
use terms::LinkError;

/// The row.
#[derive(Clone, Debug, PartialEq)]
pub struct PictureRow {
    held: Option<FileId>,
    kind: FileKind,
    stage: Stage,
    refused: Option<Refused>,
}

#[derive(Clone, Debug, PartialEq)]
enum Stage {
    Nothing,
    Picking,
    Reading(Arc<[u8]>),
    Cropping(Box<Cropping>),
    Uploading,
}

/// A picture picked and read, in the crop dialog.
#[derive(Clone, Debug, PartialEq)]
pub struct Cropping {
    bytes: Arc<[u8]>,
    crop: portrait::Crop,
}

impl Cropping {
    /// The crop now.
    pub fn crop(&self) -> &portrait::Crop {
        &self.crop
    }
}

/// What a person does in the crop dialog.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum CropMessage {
    /// Dragged by this much, in fractions of the frame.
    Pan(f32, f32),
    /// The zoom slider moved to this.
    Zoom(f32),
    /// A wheel or a pinch: zoom by this factor about this point of the frame (fractions).
    ZoomAt(f32, f32, f32),
    /// The height slider moved to this (a server's banner).
    Height(f32),
    /// Rotate clockwise.
    Rotate,
    /// Reset.
    Reset,
    /// Cancel, Escape or a press outside.
    Cancel,
    /// Skip cropping: send the picture as picked.
    Skip,
    /// Save.
    Save,
}

/// What the row is waiting on.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Doing {
    /// Nothing: the row's buttons can be pressed.
    #[default]
    Nothing,
    /// The system's picker is open.
    Picking,
    /// The picture picked is read to crop.
    Reading,
    /// The crop dialog is open on it.
    Cropping,
    /// A picture is going up.
    Uploading,
}

/// Why the last picture was not taken.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Refused {
    /// The picture could not be read, checked or sent.
    File(FileError),
    /// The server refused to set the picture the row held.
    Link(LinkError),
}

impl Refused {
    /// What a person reads of it.
    pub fn sentence(&self) -> words::Sentence {
        match self {
            Self::File(failed) => words::failure::file(failed),
            Self::Link(failed) => words::failure::said(failed),
        }
    }
}

/// What the system's picker came to, as the host read it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Picked {
    /// The picker was closed with nothing picked.
    Nothing,
    /// The bytes of the file picked, as read from disk.
    File(Vec<u8>),
    /// The picker could not be opened, or what was picked could not be read.
    Unreadable,
}

/// What a person does on the row, and what the host answers.
#[derive(Clone, Debug)]
pub enum Message {
    /// Choose a picture, or Change picture, on the row.
    Choose,
    /// Remove on the row.
    Remove,
    /// The system's picker closed.
    Picked(Picked),
    /// The upload ended: the server's id for the picture, or why it was not taken.
    Uploaded(Result<FileId, FileError>),
    /// The picture picked, read to crop: its upright width and height, or why it could not be.
    Read(Result<(u32, u32), FileError>),
    /// Something done in the crop dialog.
    Crop(CropMessage),
}

/// What the row asks of the host.
#[derive(Clone, Debug, PartialEq)]
pub enum Ask {
    /// Open the system's picker.
    Pick,
    /// Read these bytes upright, to crop.
    Read(Arc<[u8]>),
    /// Check, cut to the crop if there is one, and send these bytes, and fetch back what the server made of them.
    Upload(Arc<[u8]>, Option<portrait::Crop>),
    /// The row now holds this picture, or none.
    Hold(Option<FileId>),
}

impl PictureRow {
    /// A row of a `kind` of picture, holding `held`.
    pub(crate) fn of(kind: FileKind, held: Option<FileId>) -> PictureRow {
        PictureRow { held, kind, stage: Stage::Nothing, refused: None }
    }

    /// A row of a server's picture, holding `held`.
    pub(crate) fn new(held: Option<FileId>) -> PictureRow {
        PictureRow::of(FileKind::ServerPicture, held)
    }

    /// A row of this account's own picture, holding `held`.
    pub(crate) fn profile(held: Option<FileId>) -> PictureRow {
        PictureRow::of(FileKind::ProfilePicture, held)
    }

    /// Whose picture the row is: what an upload from it is checked as.
    pub fn kind(&self) -> FileKind {
        self.kind
    }

    /// The picture the row holds; none when it holds none.
    pub fn held(&self) -> Option<FileId> {
        self.held
    }

    /// What the row is waiting on; while it waits, a press does nothing.
    pub fn doing(&self) -> Doing {
        match self.stage {
            Stage::Nothing => Doing::Nothing,
            Stage::Picking => Doing::Picking,
            Stage::Reading(_) => Doing::Reading,
            Stage::Cropping(_) => Doing::Cropping,
            Stage::Uploading => Doing::Uploading,
        }
    }

    /// The crop dialog's state, while one is open on this row.
    pub fn cropping(&self) -> Option<&Cropping> {
        match &self.stage {
            Stage::Cropping(cropping) => Some(cropping),
            Stage::Nothing | Stage::Picking | Stage::Reading(_) | Stage::Uploading => None,
        }
    }

    /// Why the last picture was not taken, until the next is picked or the picture removed.
    pub fn refused(&self) -> Option<&Refused> {
        self.refused.as_ref()
    }

    pub(crate) fn update(&mut self, message: Message) -> Option<Ask> {
        let stage = std::mem::replace(&mut self.stage, Stage::Nothing);
        match (stage, message) {
            (Stage::Nothing, Message::Choose) => {
                self.stage = Stage::Picking;
                Some(Ask::Pick)
            }
            (Stage::Nothing, Message::Remove) => {
                self.refused = None;
                self.held = None;
                Some(Ask::Hold(None))
            }
            (Stage::Picking, Message::Picked(Picked::Nothing)) => None,
            (Stage::Picking, Message::Picked(Picked::Unreadable)) => {
                self.refused = Some(Refused::File(FileError::Unreadable { kind: self.kind }));
                None
            }
            (Stage::Picking, Message::Picked(Picked::File(bytes))) => {
                self.refused = None;
                let bytes: Arc<[u8]> = bytes.into();
                if portrait::Target::of(self.kind).is_some() {
                    self.stage = Stage::Reading(bytes.clone());
                    Some(Ask::Read(bytes))
                } else {
                    self.stage = Stage::Uploading;
                    Some(Ask::Upload(bytes, None))
                }
            }
            (Stage::Reading(bytes), Message::Read(Ok((width, height)))) => {
                let Some(target) = portrait::Target::of(self.kind) else {
                    self.stage = Stage::Uploading;
                    return Some(Ask::Upload(bytes, None));
                };
                let crop = portrait::Crop::new(target, width, height);
                self.stage = Stage::Cropping(Box::new(Cropping { bytes, crop }));
                None
            }
            (Stage::Reading(_), Message::Read(Err(failed))) => {
                self.refused = Some(Refused::File(failed));
                None
            }
            (Stage::Cropping(mut cropping), Message::Crop(message)) => {
                let crop = cropping.crop;
                match message {
                    CropMessage::Pan(dx, dy) => cropping.crop = crop.panned(dx, dy),
                    CropMessage::Zoom(zoom) => cropping.crop = crop.zoomed(zoom),
                    CropMessage::ZoomAt(factor, x, y) => cropping.crop = crop.zoomed_at(factor, (x, y)),
                    CropMessage::Height(tall) => cropping.crop = crop.heightened(tall),
                    CropMessage::Rotate => cropping.crop = crop.turned(),
                    CropMessage::Reset => cropping.crop = crop.reset(),
                    CropMessage::Cancel => return None,
                    CropMessage::Skip if crop.fits() => {
                        self.stage = Stage::Uploading;
                        return Some(Ask::Upload(cropping.bytes, None));
                    }
                    CropMessage::Skip => {}
                    CropMessage::Save => {
                        self.stage = Stage::Uploading;
                        return Some(Ask::Upload(cropping.bytes, Some(crop)));
                    }
                }
                self.stage = Stage::Cropping(cropping);
                None
            }
            (Stage::Uploading, Message::Uploaded(Ok(id))) => {
                self.held = Some(id);
                Some(Ask::Hold(Some(id)))
            }
            (Stage::Uploading, Message::Uploaded(Err(failed))) => {
                self.refused = Some(Refused::File(failed));
                None
            }
            // A press while waiting, or an answer to nothing asked: nothing, and the stage stays.
            (
                stage,
                Message::Choose
                | Message::Remove
                | Message::Picked(_)
                | Message::Uploaded(_)
                | Message::Read(_)
                | Message::Crop(_),
            ) => {
                self.stage = stage;
                None
            }
        }
    }

    /// The server refused to set what the row held: the row says so and shows the server's again.
    pub(crate) fn not_set(&mut self, server: Option<FileId>, failed: LinkError) {
        self.held = server;
        self.refused = Some(Refused::Link(failed));
    }

    /// The server's picture changed, here or on another device; a row that is busy keeps what it is doing.
    pub(crate) fn follow(&mut self, server: Option<FileId>) {
        if self.stage == Stage::Nothing {
            self.held = server;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use proto::files::FileRefusal;

    const OWL: FileId = FileId::from_bytes([7; FileId::LEN]);

    #[test]
    fn a_picked_picture_is_read_cropped_and_sent() {
        let mut row = PictureRow::new(None);
        assert_eq!(row.update(Message::Choose), Some(Ask::Pick));
        assert_eq!(row.update(Message::Choose), None, "one picker at a time");
        let png: Arc<[u8]> = Arc::from(&b"png"[..]);
        assert_eq!(row.update(Message::Picked(Picked::File(b"png".to_vec()))), Some(Ask::Read(png.clone())));
        assert_eq!(row.update(Message::Read(Ok((512, 512)))), None);
        assert_eq!(row.doing(), Doing::Cropping);
        assert_eq!(row.update(Message::Remove), None, "nothing is removed while one is cropped");
        assert_eq!(row.update(Message::Crop(CropMessage::Rotate)), None);
        let turned = row.cropping().map(|cropping| *cropping.crop());
        assert_eq!(turned.map(|crop| crop.turns()), Some(1));
        assert_eq!(row.update(Message::Crop(CropMessage::Save)), Some(Ask::Upload(png, turned)));
        assert_eq!(row.doing(), Doing::Uploading);
        assert_eq!(row.update(Message::Remove), None, "nothing is removed while one goes up");
        assert_eq!(row.update(Message::Uploaded(Ok(OWL))), Some(Ask::Hold(Some(OWL))));
        assert_eq!((row.held(), row.doing()), (Some(OWL), Doing::Nothing));
        assert_eq!(row.update(Message::Remove), Some(Ask::Hold(None)));
        assert_eq!(row.held(), None);
    }

    #[test]
    fn a_closed_picker_asks_nothing_and_a_refusal_is_said_until_the_next_try() {
        let mut row = PictureRow::new(Some(OWL));
        row.update(Message::Choose);
        assert_eq!(row.update(Message::Picked(Picked::Nothing)), None);
        assert_eq!((row.held(), row.doing(), row.refused()), (Some(OWL), Doing::Nothing, None));
        row.update(Message::Choose);
        row.update(Message::Picked(Picked::File(Vec::new())));
        row.update(Message::Read(Ok((512, 512))));
        row.update(Message::Crop(CropMessage::Save));
        let big = FileError::Refused { kind: FileKind::ServerPicture, refusal: FileRefusal::TooLarge };
        assert_eq!(row.update(Message::Uploaded(Err(big.clone()))), None);
        assert_eq!(row.refused().map(|refused| refused.sentence()), Some(words::Sentence::PictureTooLarge));
        assert_eq!(row.held(), Some(OWL), "the picture held stays");
        row.update(Message::Choose);
        row.update(Message::Picked(Picked::File(Vec::new())));
        assert_eq!(row.refused(), None, "a new try clears it");
    }

    #[test]
    fn what_the_picker_could_not_read_is_said() {
        let mut row = PictureRow::new(None);
        row.update(Message::Choose);
        row.update(Message::Picked(Picked::Unreadable));
        assert_eq!(
            row.refused().map(|refused| refused.sentence().in_english()),
            Some("That picture can’t be read. Choose another one.".into())
        );
    }

    #[test]
    fn a_row_is_made_of_the_kind_it_is_and_checks_its_upload_as_that() {
        for kind in [FileKind::ServerPicture, FileKind::ServerBanner, FileKind::ProfilePicture, FileKind::ProfileBanner]
        {
            let mut row = PictureRow::of(kind, Some(OWL));
            assert_eq!((row.kind(), row.held()), (kind, Some(OWL)));
            row.update(Message::Choose);
            row.update(Message::Picked(Picked::Unreadable));
            assert_eq!(row.refused(), Some(&Refused::File(FileError::Unreadable { kind })));
        }
    }

    #[test]
    fn a_change_from_elsewhere_moves_a_row_that_is_not_busy() {
        let mut row = PictureRow::new(None);
        row.follow(Some(OWL));
        assert_eq!(row.held(), Some(OWL));
        row.update(Message::Choose);
        row.follow(None);
        assert_eq!(row.held(), Some(OWL), "a row picking keeps what it shows");
    }

    fn cropping(kind: FileKind, width: u32, height: u32) -> PictureRow {
        let mut row = PictureRow::of(kind, Some(OWL));
        row.update(Message::Choose);
        row.update(Message::Picked(Picked::File(vec![1])));
        row.update(Message::Read(Ok((width, height))));
        row
    }

    #[test]
    fn skip_is_offered_only_for_a_picture_of_the_aspect() {
        let mut fits = cropping(FileKind::ServerPicture, 512, 512);
        assert!(matches!(fits.update(Message::Crop(CropMessage::Skip)), Some(Ask::Upload(_, None))));
        assert_eq!(fits.doing(), Doing::Uploading);
        let mut wide = cropping(FileKind::ProfileBanner, 700, 240);
        assert_eq!(wide.update(Message::Crop(CropMessage::Skip)), None, "Skip is ignored");
        assert_eq!(wide.doing(), Doing::Cropping);
    }

    #[test]
    fn cancel_drops_the_crop_and_keeps_what_was_held() {
        let mut row = cropping(FileKind::ServerPicture, 512, 512);
        assert_eq!(row.update(Message::Crop(CropMessage::Cancel)), None);
        assert_eq!((row.held(), row.doing(), row.cropping()), (Some(OWL), Doing::Nothing, None));
    }

    #[test]
    fn a_picture_that_cannot_be_read_says_so() {
        let mut row = PictureRow::new(Some(OWL));
        row.update(Message::Choose);
        row.update(Message::Picked(Picked::File(vec![1])));
        let failed = FileError::Unreadable { kind: FileKind::ServerPicture };
        assert_eq!(row.update(Message::Read(Err(failed.clone()))), None);
        assert_eq!((row.doing(), row.refused()), (Doing::Nothing, Some(&Refused::File(failed))));
    }
}
