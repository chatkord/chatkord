//! Files fetched from a server, kept on this device by their id (a file never changes, so its id is its
//! version): `<cache>/chatkord/files/<id>`, written whole and checked again whenever it is read. The folder is named
//! by [`Platform`]; a program that named none keeps nothing.

use std::path::{Path, PathBuf};

use crate::state::FOLDER;
use crate::{Platform, Unavailable, blocking};
use portrait::{Kept, NotKept};
use proto::files::{FileId, FileKind};

const FILES: &str = "files";

/// The system's cache directory: `XDG_CACHE_HOME`, else `$HOME/.cache` on Linux; `LOCALAPPDATA` on Windows. Only a
/// path stated from the root counts.
#[cfg(target_os = "linux")]
pub(crate) fn directory() -> Option<PathBuf> {
    from_env("XDG_CACHE_HOME").or_else(|| from_env("HOME").map(|home| home.join(".cache")))
}

#[cfg(target_os = "windows")]
pub(crate) fn directory() -> Option<PathBuf> {
    from_env("LOCALAPPDATA")
}

#[cfg(not(any(target_os = "linux", target_os = "windows")))]
pub(crate) fn directory() -> Option<PathBuf> {
    None
}

fn from_env(name: &str) -> Option<PathBuf> {
    std::env::var(name).ok().map(PathBuf::from).filter(|stated| stated.is_absolute())
}

fn path_in(folder: &Path, id: FileId) -> PathBuf {
    folder.join(FOLDER).join(FILES).join(id.to_string())
}

/// Takes away the partial files a dead run left among the pictures.
pub(crate) fn sweep(platform: &Platform, running: impl Fn(u32) -> bool, started: std::time::SystemTime) -> usize {
    platform.cache().map_or(0, |here| {
        crate::partial::sweep(&here.join(FOLDER).join(FILES), crate::partial::SUFFIX, running, started)
    })
}

/// The picture of `kind` kept for `id`, if one is and it still reads as one; one that does not is taken away, to be
/// fetched again.
pub async fn picture(platform: &Platform, id: FileId, kind: FileKind) -> Option<Kept> {
    let here = platform.cache()?.to_path_buf();
    blocking(move || Ok(picture_in(&here, id, kind))).await.ok().flatten()
}

/// Checks a fetched picture of `kind` and keeps it for `id`: its pixels, or [`NotKept`] when it is not what the server
/// keeps for that kind. Keeping it is best effort: a device with no cache folder still gets the pixels.
pub async fn keep_picture(platform: &Platform, id: FileId, kind: FileKind, bytes: Vec<u8>) -> Result<Kept, NotKept> {
    let here = platform.cache().map(Path::to_path_buf);
    blocking(move || {
        let kept = portrait::kept(&bytes, kind);
        if let (Ok(_), Some(here)) = (&kept, here) {
            let _ = write_in(&here, id, &bytes);
        }
        Ok(kept)
    })
    .await
    .unwrap_or(Err(NotKept))
}

/// Takes away what is kept for `id`: a picture the server replaced.
pub async fn forget(platform: &Platform, id: FileId) {
    let Some(here) = platform.cache().map(Path::to_path_buf) else { return };
    let _ = blocking(move || {
        let _ = std::fs::remove_file(path_in(&here, id));
        Ok(())
    })
    .await;
}

/// Everything kept, taken away; nothing kept is done already.
pub(crate) fn remove(platform: &Platform) -> Result<(), Unavailable> {
    match platform.cache() {
        Some(here) => crate::removed(&here.join(FOLDER)),
        None => Ok(()),
    }
}

fn picture_in(folder: &Path, id: FileId, kind: FileKind) -> Option<Kept> {
    let path = path_in(folder, id);
    let bytes = std::fs::read(&path).ok()?;
    match portrait::kept(&bytes, kind) {
        Ok(kept) => Some(kept),
        Err(NotKept) => {
            let _ = std::fs::remove_file(path);
            None
        }
    }
}

/// Writes `bytes` beside `path` and renames them over it, so a reader never sees half a file.
fn whole(path: &Path, bytes: &[u8]) -> Result<(), Unavailable> {
    let parent = path.parent().ok_or(Unavailable)?;
    std::fs::create_dir_all(parent).map_err(|_| Unavailable)?;
    let mut partial = path.as_os_str().to_owned();
    partial.push(format!(".{}{}", std::process::id(), crate::partial::SUFFIX));
    std::fs::write(&partial, bytes).map_err(|_| Unavailable)?;
    std::fs::rename(&partial, path).map_err(|_| Unavailable)
}

/// Written beside its name and renamed over it, so a reader never sees half a file.
fn write_in(folder: &Path, id: FileId, bytes: &[u8]) -> Result<(), Unavailable> {
    whole(&path_in(folder, id), bytes)
}

#[cfg(test)]
mod tests {
    use super::*;
    use proto::files::PICTURE_SIDE;
    use tier::Scratch;

    const ID: &str = "0fa1000000000000000000000000ff10";

    fn png(side: u32) -> Vec<u8> {
        let picture = image::RgbaImage::from_pixel(side, side, image::Rgba([120, 30, 60, 255]));
        let mut bytes = std::io::Cursor::new(Vec::new());
        picture.write_to(&mut bytes, image::ImageFormat::Png).unwrap();
        bytes.into_inner()
    }

    fn png_sized(width: u32, height: u32) -> Vec<u8> {
        let picture = image::RgbaImage::from_pixel(width, height, image::Rgba([120, 30, 60, 255]));
        let mut bytes = std::io::Cursor::new(Vec::new());
        picture.write_to(&mut bytes, image::ImageFormat::Png).unwrap();
        bytes.into_inner()
    }

    #[test]
    fn a_profile_banner_is_kept_and_read_back_by_its_kind() {
        let dir = Scratch::new("cache-banner");
        let platform = Platform::default().cache_in(dir.to_path_buf());
        let id = FileId::parse(ID).unwrap();
        let runtime = tokio::runtime::Builder::new_current_thread().build().unwrap();
        runtime.block_on(async {
            let kept = keep_picture(&platform, id, FileKind::ProfileBanner, png_sized(680, 240)).await;
            assert!(kept.is_ok(), "a banner is not refused for not being a square");
            let Ok(Kept::Banner(decoded)) = kept else { panic!("a banner is kept as a banner") };
            assert_eq!(decoded.width, 680);
            let read = picture_in(&dir, id, FileKind::ProfileBanner);
            assert_eq!(read, Some(Kept::Banner(decoded)));
        });
    }

    #[test]
    fn a_kept_picture_reads_back_whole_and_a_spoiled_one_is_taken_away() {
        let dir = Scratch::new("cache-round");
        let id = FileId::parse(ID).unwrap();
        assert_eq!(picture_in(&dir, id, FileKind::ProfilePicture), None, "nothing kept yet");
        write_in(&dir, id, &png(PICTURE_SIDE)).unwrap();
        let kept = picture_in(&dir, id, FileKind::ProfilePicture).expect("kept");
        assert_eq!(kept, Kept::Square(portrait::after_fetch(&png(PICTURE_SIDE)).unwrap()));
        assert!(!dir.join(FOLDER).join(FILES).join(format!("{id}.part")).exists(), "no half file is left");

        std::fs::write(path_in(&dir, id), b"not a picture").unwrap();
        assert_eq!(picture_in(&dir, id, FileKind::ProfilePicture), None, "a file that no longer reads is not shown");
        assert!(!path_in(&dir, id).exists(), "and is taken away, to be fetched again");
    }

    #[test]
    fn only_a_picture_the_server_makes_is_kept() {
        let dir = Scratch::new("cache-keep");
        let platform = Platform::default().cache_in(dir.to_path_buf());
        let id = FileId::parse(ID).unwrap();
        let runtime = tokio::runtime::Builder::new_current_thread().build().unwrap();
        runtime.block_on(async {
            assert_eq!(
                keep_picture(&platform, id, FileKind::ProfilePicture, png(PICTURE_SIDE - 1)).await,
                Err(NotKept)
            );
            assert_eq!(picture(&platform, id, FileKind::ProfilePicture).await, None, "a refused picture is not kept");
            let kept = keep_picture(&platform, id, FileKind::ProfilePicture, png(PICTURE_SIDE)).await.expect("kept");
            assert_eq!(picture(&platform, id, FileKind::ProfilePicture).await, Some(kept));
            forget(&platform, id).await;
            assert_eq!(picture(&platform, id, FileKind::ProfilePicture).await, None, "forgotten");
        });
    }
}
