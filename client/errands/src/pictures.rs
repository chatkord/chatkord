//! A picture of a server or of a member: sent from a file picked, or fetched, and kept in this device's cache; and
//! where a place's pictures are held.

use crate::host::Host;
use crate::mailbox::Mailbox;
use link::Link;
use proto::files::{FileId, FileKind};
use screens::{PlaceId, PlaceMessage, ServerMessage, WindowMessage};
use std::sync::Arc;

/// Where a place's pictures are held, and who is told of each the host lets go to make room.
pub(crate) struct Holding<H> {
    /// The host that holds them.
    pub(crate) host: Arc<H>,
    /// The place they are held for.
    pub(crate) place: PlaceId,
    /// Who is told.
    pub(crate) mailbox: Mailbox,
}

impl<H: Host> Holding<H> {
    /// Holds `square` to paint wherever `picture` is shown.
    pub(crate) async fn picture(&self, picture: FileId, square: portrait::Square) {
        let gone = self.host.hold_picture(self.place, picture, square);
        self.let_go(gone).await;
    }

    /// Holds a fetched file's `picture` to paint wherever `file` is shown.
    pub(crate) async fn file(&self, file: FileId, picture: portrait::Decoded) {
        let gone = self.host.hold_file(self.place, file, picture);
        self.let_go(gone).await;
    }

    /// Holds a picture read back by its kind: a square as a picture, a banner as a file.
    pub(crate) async fn kept(&self, id: FileId, kept: portrait::Kept) {
        match kept {
            portrait::Kept::Square(square) => self.picture(id, square).await,
            portrait::Kept::Banner(decoded) => self.file(id, decoded).await,
        }
    }

    async fn let_go(&self, gone: Vec<(PlaceId, FileId)>) {
        for (place, file) in gone {
            self.mailbox.tell(WindowMessage::At(place, PlaceMessage::Server(ServerMessage::LetGo(file)))).await;
        }
    }
}

/// A picked picture cut to `crop` when it has one, checked as the server checks one of `kind` (on the blocking pool),
/// sent, and what the server kept of it fetched back, kept in the cache and held to paint; its file's id.
pub(crate) async fn upload_picture(
    platform: &platform::Platform,
    link: Option<Link>,
    kind: FileKind,
    bytes: Arc<[u8]>,
    crop: Option<portrait::Crop>,
    holding: Holding<impl Host>,
) -> Result<FileId, terms::FileError> {
    use terms::FileError;
    let link = link.ok_or(FileError::Reach(terms::LinkError::Offline))?;
    let checked = crate::errand::blocking(report::word!("check a picture"), move || {
        let sent = match crop {
            Some(crop) => portrait::render(&bytes, &crop)?,
            None => bytes.to_vec(),
        };
        portrait::before_upload(&sent, kind).map(|()| sent)
    })
    .await;
    let bytes = checked.map_err(|_| FileError::Unreadable { kind })??;
    let picture = link.upload(kind, bytes).await?;
    let fetched = link.fetch(kind, picture).await?;
    let kept = platform::cache::keep_picture(platform, picture, kind, fetched)
        .await
        .map_err(|_| FileError::Unreadable { kind })?;
    holding.kept(picture, kept).await;
    Ok(picture)
}

/// A picture of `kind` fetched from the server and kept in the cache; what to paint.
pub(crate) async fn fetch_picture(
    platform: &platform::Platform,
    link: Option<Link>,
    kind: FileKind,
    picture: FileId,
) -> Result<portrait::Kept, terms::FileError> {
    use terms::FileError;
    let link = link.ok_or(FileError::Reach(terms::LinkError::Offline))?;
    let bytes = link.fetch(kind, picture).await?;
    platform::cache::keep_picture(platform, picture, kind, bytes).await.map_err(|_| FileError::Unreadable { kind })
}
