//! The crop a person makes of a picture before it is sent: what frame of it is kept, as a value the dialog edits and
//! [`render`] cuts. CPU-bound: [`for_crop`] and [`render`] run on the blocking pool.

use crate::{Decoded, NotKept, SENT_ALLOC, SHOWN_SIDE, before_upload, reader};
use image::{DynamicImage, ImageDecoder, ImageFormat};
use proto::files::{
    FileKind, PICTURE_DECODE_BYTES, PICTURE_SIDE, PICTURE_UPLOAD_SIDE, PROFILE_BANNER_MAX_HEIGHT,
    PROFILE_BANNER_MAX_WIDTH, PictureType, SERVER_BANNER_MAX_HEIGHT, SERVER_BANNER_MAX_WIDTH, SERVER_BANNER_TALLEST,
    SERVER_BANNER_WIDEST,
};
use std::io::Cursor;
use terms::FileError;

/// What a crop makes: its aspect, its round or square frame, its largest output, and whether its height moves.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Target {
    /// A member's picture: a round frame on a square.
    Avatar,
    /// A server's picture: a round frame on a square.
    ServerIcon,
    /// A member's profile banner, in the aspect the server keeps.
    ProfileBanner,
    /// A server's banner, whose height a person sets between the server's widest and tallest.
    ServerBanner,
}

impl Target {
    /// The target a picture of `kind` is cropped for; none for a kind that is not a picture or banner.
    pub fn of(kind: FileKind) -> Option<Target> {
        match kind {
            FileKind::ProfilePicture => Some(Target::Avatar),
            FileKind::ServerPicture => Some(Target::ServerIcon),
            FileKind::ProfileBanner => Some(Target::ProfileBanner),
            FileKind::ServerBanner => Some(Target::ServerBanner),
            FileKind::Emoji | FileKind::Thumbnail | FileKind::Attachment => None,
        }
    }

    /// The kind of file a crop for this target is sent as.
    pub fn kind(self) -> FileKind {
        match self {
            Target::Avatar => FileKind::ProfilePicture,
            Target::ServerIcon => FileKind::ServerPicture,
            Target::ProfileBanner => FileKind::ProfileBanner,
            Target::ServerBanner => FileKind::ServerBanner,
        }
    }

    /// Width over height of its frame, `height` being a server banner's [`Crop::tall`] (the others ignore it).
    pub fn aspect(self, height: f32) -> f32 {
        match self {
            Target::Avatar | Target::ServerIcon => 1.0,
            Target::ProfileBanner => PROFILE_BANNER_MAX_WIDTH as f32 / PROFILE_BANNER_MAX_HEIGHT as f32,
            Target::ServerBanner => SERVER_BANNER_TALLEST.0 as f32 / SERVER_BANNER_TALLEST.1 as f32 / height,
        }
    }

    /// The largest width and height it is rendered at: what the server keeps, so more would be waste.
    pub fn most(self) -> (u32, u32) {
        match self {
            Target::Avatar | Target::ServerIcon => (PICTURE_SIDE, PICTURE_SIDE),
            Target::ProfileBanner => (PROFILE_BANNER_MAX_WIDTH, PROFILE_BANNER_MAX_HEIGHT),
            Target::ServerBanner => (SERVER_BANNER_MAX_WIDTH, SERVER_BANNER_MAX_HEIGHT),
        }
    }

    /// Whether it is shown in a round frame.
    pub fn round(self) -> bool {
        matches!(self, Target::Avatar | Target::ServerIcon)
    }
}

/// A rectangle of the upright source, in its pixels.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Frame {
    /// Distance from the left edge.
    pub x: f32,
    /// Distance from the top edge.
    pub y: f32,
    /// Width.
    pub width: f32,
    /// Height.
    pub height: f32,
}

/// How far a picture is turned clockwise, in quarters.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Turn {
    Upright,
    Quarter,
    Half,
    ThreeQuarters,
}

impl Turn {
    /// A quarter further.
    fn next(self) -> Turn {
        match self {
            Turn::Upright => Turn::Quarter,
            Turn::Quarter => Turn::Half,
            Turn::Half => Turn::ThreeQuarters,
            Turn::ThreeQuarters => Turn::Upright,
        }
    }

    /// How many quarters.
    fn quarters(self) -> u8 {
        match self {
            Turn::Upright => 0,
            Turn::Quarter => 1,
            Turn::Half => 2,
            Turn::ThreeQuarters => 3,
        }
    }

    /// It lies on its side: its width is the picture's height.
    fn sideways(self) -> bool {
        matches!(self, Turn::Quarter | Turn::ThreeQuarters)
    }
}

/// A crop of a picture `width`×`height` (upright) to a `target`: how far in, where, how turned, and a server banner's
/// height. Every change keeps the frame covered by the picture.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Crop {
    target: Target,
    width: u32,
    height: u32,
    zoom: f32,
    pan: (f32, f32),
    turn: Turn,
    tall: f32,
}

impl Crop {
    /// The least zoom: the frame is the largest the picture holds.
    pub const ZOOM_LEAST: f32 = 1.0;
    /// The most zoom.
    pub const ZOOM_MOST: f32 = 3.0;
    /// Zoom moves in this step.
    pub const ZOOM_STEP: f32 = 0.01;
    /// A server banner's least height, as a share of its tallest.
    pub const TALL_LEAST: f32 = SERVER_BANNER_TALLEST.0 as f32 / SERVER_BANNER_WIDEST.0 as f32;
    /// A server banner's most height, its tallest.
    pub const TALL_MOST: f32 = 1.0;
    /// A server banner's height moves in this step.
    pub const TALL_STEP: f32 = 0.01;

    /// The whole frame, not moved nor turned, of a picture `width` by `height` upright.
    pub fn new(target: Target, width: u32, height: u32) -> Crop {
        Crop {
            target,
            width,
            height,
            zoom: Self::ZOOM_LEAST,
            pan: (0.0, 0.0),
            turn: Turn::Upright,
            tall: Self::TALL_MOST,
        }
    }

    /// What it is cropped for.
    pub fn target(&self) -> Target {
        self.target
    }

    /// How far in, from [`Self::ZOOM_LEAST`] to [`Self::ZOOM_MOST`].
    pub fn zoom(&self) -> f32 {
        self.zoom
    }

    /// [`Self::zoom`] in whole percent, 100 to 300.
    pub fn zoom_percent(&self) -> u16 {
        percent(self.zoom)
    }

    /// Quarter turns clockwise, 0 to 3.
    pub fn turns(&self) -> u8 {
        self.turn.quarters()
    }

    /// A server banner's height, from [`Self::TALL_LEAST`] to [`Self::TALL_MOST`].
    pub fn tall(&self) -> f32 {
        self.tall
    }

    /// [`Self::tall`] in whole percent.
    pub fn tall_percent(&self) -> u16 {
        percent(self.tall)
    }

    /// How far the frame's centre is from the picture's, in the upright source's pixels.
    pub fn pan(&self) -> (f32, f32) {
        self.pan
    }

    /// The picture's width and height as the crop sees it: after its turns.
    pub fn source(&self) -> (u32, u32) {
        if self.turn.sideways() { (self.height, self.width) } else { (self.width, self.height) }
    }

    /// Its frame's width over height at the current height.
    pub fn aspect(&self) -> f32 {
        self.target.aspect(self.tall)
    }

    /// The same, zoomed to `zoom`: kept to the step and between the least and the most.
    pub fn zoomed(self, zoom: f32) -> Crop {
        if !zoom.is_finite() {
            return self;
        }
        let stepped = (zoom / Self::ZOOM_STEP).round() * Self::ZOOM_STEP;
        Crop { zoom: stepped.clamp(Self::ZOOM_LEAST, Self::ZOOM_MOST), ..self }.covered()
    }

    /// The same, zoomed by `factor` with the point `at` (a fraction of the frame each way) kept where it is.
    pub fn zoomed_at(self, factor: f32, at: (f32, f32)) -> Crop {
        if !factor.is_finite() {
            return self;
        }
        let old = self.frame();
        let next = self.zoomed(self.zoom * factor);
        let ratio = self.zoom / next.zoom;
        let (width, height) = (old.width * ratio, old.height * ratio);
        let at = (at.0.clamp(0.0, 1.0), at.1.clamp(0.0, 1.0));
        let (x, y) = (old.x + at.0 * (old.width - width), old.y + at.1 * (old.height - height));
        let (source_width, source_height) = self.source_f32();
        let pan = (x + width / 2.0 - source_width / 2.0, y + height / 2.0 - source_height / 2.0);
        Crop { pan, ..next }.covered()
    }

    /// The same, moved by `dx` and `dy`, fractions of the frame, right and down.
    pub fn panned(self, dx: f32, dy: f32) -> Crop {
        if !dx.is_finite() || !dy.is_finite() {
            return self;
        }
        let frame = self.frame();
        let pan = (self.pan.0 + dx * frame.width, self.pan.1 + dy * frame.height);
        Crop { pan, ..self }.covered()
    }

    /// The same, turned a quarter clockwise: moved back to the centre, zoom kept.
    pub fn turned(self) -> Crop {
        Crop { turn: self.turn.next(), pan: (0.0, 0.0), ..self }
    }

    /// The same at height `tall`, only for a server banner: kept to the step and between [`Self::TALL_LEAST`] and
    /// [`Self::TALL_MOST`].
    pub fn heightened(self, tall: f32) -> Crop {
        if self.target != Target::ServerBanner || !tall.is_finite() {
            return self;
        }
        let stepped = (tall / Self::TALL_STEP).round() * Self::TALL_STEP;
        Crop { tall: stepped.clamp(Self::TALL_LEAST, Self::TALL_MOST), ..self }.covered()
    }

    /// Whether anything differs from [`Crop::new`].
    pub fn edited(&self) -> bool {
        *self != self.reset()
    }

    /// The crop as [`Crop::new`] made it.
    pub fn reset(&self) -> Crop {
        Crop::new(self.target, self.width, self.height)
    }

    /// Whether the picture already has the target's aspect, within a pixel of rounding: cropping may be skipped.
    pub fn fits(&self) -> bool {
        let (width, height) = self.source_f32();
        let (kept_width, kept_height) = Self::largest(width, height, self.target.aspect(Self::TALL_MOST));
        width - kept_width <= 1.0 && height - kept_height <= 1.0
    }

    /// What is kept: the largest rectangle of the aspect the picture holds, divided by the zoom, centred and moved.
    pub fn frame(&self) -> Frame {
        let (source_width, source_height) = self.source_f32();
        let (width, height) = Self::largest(source_width, source_height, self.aspect());
        let (width, height) = (width / self.zoom, height / self.zoom);
        Frame {
            x: (source_width - width) / 2.0 + self.pan.0,
            y: (source_height - height) / 2.0 + self.pan.1,
            width,
            height,
        }
    }

    /// The frame as fractions of the upright source: `(x, y, width, height)`.
    pub fn frame_share(&self) -> (f32, f32, f32, f32) {
        let (source_width, source_height) = self.source_f32();
        let frame = self.frame();
        (frame.x / source_width, frame.y / source_height, frame.width / source_width, frame.height / source_height)
    }

    fn source_f32(&self) -> (f32, f32) {
        let (width, height) = self.source();
        (width as f32, height as f32)
    }

    fn largest(width: f32, height: f32, aspect: f32) -> (f32, f32) {
        if width >= height * aspect { (height * aspect, height) } else { (width, width / aspect) }
    }

    /// The pan, brought back to where the frame is inside the picture.
    fn covered(mut self) -> Crop {
        let frame = self.frame();
        let (source_width, source_height) = self.source_f32();
        let (room_x, room_y) =
            (((source_width - frame.width) / 2.0).max(0.0), ((source_height - frame.height) / 2.0).max(0.0));
        self.pan = (self.pan.0.clamp(-room_x, room_x), self.pan.1.clamp(-room_y, room_y));
        self
    }
}

/// The picture of `bytes` upright, decoded within the bounds a picture is sent under.
fn upright(bytes: &[u8]) -> Result<DynamicImage, NotKept> {
    let format = match PictureType::sniff(bytes).ok_or(NotKept)? {
        PictureType::Png => ImageFormat::Png,
        PictureType::Jpeg => ImageFormat::Jpeg,
        PictureType::WebP => ImageFormat::WebP,
    };
    let mut decoder = reader(bytes, format, PICTURE_UPLOAD_SIDE, SENT_ALLOC).into_decoder().map_err(|_| NotKept)?;
    let (width, height) = decoder.dimensions();
    let orientation = decoder.orientation().unwrap_or(image::metadata::Orientation::NoTransforms);
    // The decode, its RGBA copy and the turned copy are held at once.
    let rgba = u64::from(width) * u64::from(height) * 4;
    if decoder.total_bytes().saturating_add(rgba.saturating_mul(2)) > PICTURE_DECODE_BYTES {
        return Err(NotKept);
    }
    let mut picture = DynamicImage::from_decoder(decoder).map_err(|_| NotKept)?;
    picture.apply_orientation(orientation);
    Ok(picture)
}

/// The PNG of `bytes` cut to `crop`: turned, framed, and scaled down to at most what its target keeps (never up).
/// A picture past the bounds a picture is sent under is [`FileError::Unreadable`]; one read and then not cut to `crop`
/// or not written again is [`FileError::Uncropped`]. Run it on the blocking pool.
pub fn render(bytes: &[u8], crop: &Crop) -> Result<Vec<u8>, FileError> {
    let kind = crop.target.kind();
    let picture = upright(bytes).map_err(|NotKept| FileError::Unreadable { kind })?;
    if (picture.width(), picture.height()) != (crop.width, crop.height) {
        return Err(FileError::Uncropped { kind });
    }
    let picture = match crop.turn {
        Turn::Upright => picture,
        Turn::Quarter => picture.rotate90(),
        Turn::Half => picture.rotate180(),
        Turn::ThreeQuarters => picture.rotate270(),
    };
    let frame = crop.frame();
    let (source_width, source_height) = (picture.width(), picture.height());
    let width = pixels(frame.width, 1, source_width);
    let height = pixels(frame.height, 1, source_height);
    let x = pixels(frame.x, 0, source_width - width);
    let y = pixels(frame.y, 0, source_height - height);
    let cut = picture.crop_imm(x, y, width, height);
    let (most_width, most_height) = crop.target.most();
    let cut = if width > most_width || height > most_height {
        let scale = (most_width as f32 / width as f32).min(most_height as f32 / height as f32);
        let scaled_width = pixels(width as f32 * scale, 1, most_width);
        let scaled_height = pixels(height as f32 * scale, 1, most_height);
        cut.resize_exact(scaled_width, scaled_height, image::imageops::FilterType::Lanczos3)
    } else {
        cut
    };
    let mut out = Cursor::new(Vec::new());
    cut.write_to(&mut out, ImageFormat::Png).map_err(|_| FileError::Uncropped { kind })?;
    Ok(out.into_inner())
}

/// `share` in whole percent; a share is never under 0 nor over 3, so it fits.
#[expect(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "a float cast to u16 saturates (NaN to 0), and a share is held between 0 and 3"
)]
fn percent(share: f32) -> u16 {
    (share * 100.0).round() as u16
}

/// `length` rounded to whole pixels, held between `least` and `most`.
#[expect(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "a float cast to u32 saturates (NaN to 0) and the result is clamped at once"
)]
fn pixels(length: f32, least: u32, most: u32) -> u32 {
    (length.round() as u32).clamp(least, most)
}

/// A picked picture read to be cropped.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Cropped {
    /// The upright picture's width in pixels.
    pub width: u32,
    /// The upright picture's height in pixels.
    pub height: u32,
    /// The picture, at most [`SHOWN_SIDE`] on a side, to paint under the frame.
    pub preview: Decoded,
}

/// A picked picture of `kind` checked as it would be sent ([`before_upload`], the same refusals), then read upright
/// and scaled for a preview. Run it on the blocking pool.
pub fn for_crop(bytes: &[u8], kind: FileKind) -> Result<Cropped, FileError> {
    before_upload(bytes, kind)?;
    let unreadable = |_| FileError::Unreadable { kind };
    let picture = upright(bytes).map_err(unreadable)?;
    let (width, height) = (picture.width(), picture.height());
    let preview = if width.max(height) > SHOWN_SIDE {
        picture.resize(SHOWN_SIDE, SHOWN_SIDE, image::imageops::FilterType::Triangle)
    } else {
        picture
    };
    let (preview_width, preview_height) = (preview.width(), preview.height());
    let preview = Decoded { width: preview_width, height: preview_height, rgba: preview.into_rgba8().into_raw() };
    Ok(Cropped { width, height, preview })
}

#[cfg(test)]
mod tests {
    use super::*;
    use image::{Rgba, RgbaImage};
    use proto::files::FileRefusal;

    fn png(width: u32, height: u32) -> Vec<u8> {
        let mut bytes = Cursor::new(Vec::new());
        RgbaImage::from_pixel(width, height, Rgba([10, 200, 90, 255])).write_to(&mut bytes, ImageFormat::Png).unwrap();
        bytes.into_inner()
    }

    fn side_of(bytes: &[u8]) -> (u32, u32) {
        let read = image::load_from_memory(bytes).unwrap();
        (read.width(), read.height())
    }

    fn near(left: f32, right: f32) {
        assert!((left - right).abs() < 0.5, "{left} is not {right}");
    }

    #[test]
    fn what_a_crop_renders_is_a_png() {
        let rendered = render(&png(400, 200), &Crop::new(Target::Avatar, 400, 200)).unwrap();
        assert_eq!(rendered[..8], [0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A]);
        assert_eq!(image::guess_format(&rendered).unwrap(), ImageFormat::Png);
    }

    #[test]
    fn the_frame_is_the_largest_of_the_aspect_at_zoom_one() {
        let avatar = Crop::new(Target::Avatar, 1000, 500).frame();
        assert_eq!((avatar.x, avatar.y, avatar.width, avatar.height), (250.0, 0.0, 500.0, 500.0));
        let banner = Crop::new(Target::ProfileBanner, 1000, 500).frame();
        near(banner.width, 1000.0);
        near(banner.height, 1000.0 / (2048.0 / 723.0));
        near(banner.y, (500.0 - banner.height) / 2.0);
        let wide = Crop::new(Target::ServerBanner, 1000, 1000).frame();
        near(wide.height, 1000.0 * 9.0 / 16.0);
        let widest = Crop::new(Target::ServerBanner, 1000, 1000).heightened(0.5).frame();
        near(widest.height, 1000.0 * 9.0 / 32.0);
    }

    #[test]
    fn pan_is_clamped_so_the_frame_stays_covered() {
        let crop = Crop::new(Target::Avatar, 1000, 500);
        assert_eq!(crop.panned(10.0, 0.0).frame().x, 500.0);
        assert_eq!(crop.panned(-10.0, 0.0).frame().x, 0.0);
        assert_eq!(crop.panned(0.0, 10.0).frame().y, 0.0, "nothing to move up or down at zoom one");
        let near_in = crop.zoomed(3.0).panned(100.0, 100.0).frame();
        near(near_in.x + near_in.width, 1000.0);
        near(near_in.y + near_in.height, 500.0);
        let out = crop.zoomed(3.0).panned(100.0, 0.0).zoomed(1.0);
        assert_eq!(out.frame().x, 500.0, "zooming out keeps the frame inside, at the edge it was pushed to");
        let kept = crop.zoomed(2.0).zoomed_at(1.5, (0.0, 0.0)).frame();
        assert!(kept.x >= 0.0 && kept.y >= 0.0);
    }

    #[test]
    fn zoom_is_held_between_one_and_three_in_hundredths() {
        let crop = Crop::new(Target::Avatar, 1000, 500);
        assert_eq!(crop.zoomed(0.5).zoom(), 1.0);
        assert_eq!(crop.zoomed(3.7).zoom(), 3.0);
        assert!((crop.zoomed(1.234).zoom() - 1.23).abs() < 1e-4);
        let at = crop.zoomed(2.0).panned(0.3, 0.0);
        let before = at.frame();
        let point = before.x + 0.25 * before.width;
        let after = at.zoomed_at(1.5, (0.25, 0.5)).frame();
        near(after.x + 0.25 * after.width, point);
    }

    #[test]
    fn zoom_and_height_are_said_in_whole_percent() {
        let crop = Crop::new(Target::ServerBanner, 1920, 1080).zoomed(2.345).heightened(0.5);
        assert_eq!((crop.zoom_percent(), crop.tall_percent()), (235, 50));
    }

    #[test]
    fn a_quarter_turn_swaps_the_source_sides() {
        let crop = Crop::new(Target::Avatar, 1000, 500);
        assert_eq!(crop.source(), (1000, 500));
        let turned = crop.turned();
        assert_eq!((turned.source(), turned.turns()), ((500, 1000), 1));
        assert_eq!(turned.turned().turned().turned().turns(), 0);
        assert_eq!(turned.zoomed(2.0).turned().zoom(), 2.0);
        assert!(turned.edited());
    }

    #[test]
    fn height_moves_only_the_server_banner() {
        let profile = Crop::new(Target::ProfileBanner, 1000, 500);
        assert_eq!(profile.heightened(0.5), profile);
        let server = Crop::new(Target::ServerBanner, 1000, 500).heightened(0.3);
        assert_eq!(server.tall(), 0.5);
        assert!((server.heightened(0.756).tall() - 0.76).abs() < 1e-4, "kept to the step");
        near(server.aspect() * 9.0, 32.0);
        assert!(server.edited() && !server.reset().edited());
    }

    #[test]
    fn each_target_renders_at_most_what_the_server_keeps() {
        let avatar = Crop::new(Target::Avatar, 4000, 4000);
        assert_eq!(side_of(&render(&png(4000, 4000), &avatar).unwrap()), (256, 256));
        let banner = Crop::new(Target::ProfileBanner, 4096, 1446);
        assert_eq!(side_of(&render(&png(4096, 1446), &banner).unwrap()), (2048, 723));
        let server = Crop::new(Target::ServerBanner, 4096, 2304);
        assert_eq!(side_of(&render(&png(4096, 2304), &server).unwrap()), (2048, 1152));
        assert_eq!(side_of(&render(&png(300, 300), &Crop::new(Target::Avatar, 300, 300)).unwrap()), (256, 256));
        assert_eq!(side_of(&render(&png(200, 200), &Crop::new(Target::Avatar, 200, 200)).unwrap()), (200, 200));
        let turned = Crop::new(Target::Avatar, 400, 200).turned();
        assert_eq!(side_of(&render(&png(400, 200), &turned).unwrap()), (200, 200));
    }

    #[test]
    fn a_picture_read_and_not_cut_to_its_crop_is_uncropped_not_unreadable() {
        let made_for_another = Crop::new(Target::ProfileBanner, 680, 240);
        assert_eq!(
            render(&png(600, 240), &made_for_another),
            Err(FileError::Uncropped { kind: FileKind::ProfileBanner })
        );
        assert!(render(&png(680, 240), &made_for_another).is_ok(), "the same picture is cut");
    }

    #[test]
    fn a_source_of_the_aspect_fits() {
        assert!(Crop::new(Target::ProfileBanner, 680, 240).fits());
        assert!(!Crop::new(Target::ProfileBanner, 700, 240).fits());
        assert!(Crop::new(Target::Avatar, 512, 512).fits());
        assert!(!Crop::new(Target::Avatar, 512, 400).fits());
    }

    #[test]
    fn a_picture_past_the_bounds_is_not_read_for_cropping() {
        let wide = png(PICTURE_UPLOAD_SIDE + 1, 1);
        assert_eq!(
            for_crop(&wide, FileKind::ProfilePicture),
            Err(FileError::Refused { kind: FileKind::ProfilePicture, refusal: FileRefusal::Unprocessable })
        );
        assert_eq!(
            render(&wide, &Crop::new(Target::Avatar, PICTURE_UPLOAD_SIDE + 1, 1)),
            Err(FileError::Unreadable { kind: FileKind::ProfilePicture })
        );
        let read = for_crop(&png(3000, 1000), FileKind::ServerBanner).unwrap();
        assert_eq!((read.width, read.height), (3000, 1000));
        assert_eq!((read.preview.width, read.preview.height), (SHOWN_SIDE, 683));
    }
}
