//! The crop dialog's view: derived from whichever picture row is cropping, so a dialog the row sits in stays open
//! under it.

use super::*;
use crate::picture_row::PictureRow;
use crate::viewport::Shape;
use design::{CROP_STAGE, CROP_STAGE_SHORT, CROP_STAGE_SHORT_BELOW};
use portrait::{Crop, Target};
use proto::files::{
    PICTURE_SIDE, PROFILE_BANNER_MIN_HEIGHT, PROFILE_BANNER_MIN_WIDTH, SERVER_BANNER_MIN_WIDTH, SERVER_BANNER_TALLEST,
};

/// Whose picture is being cropped, which names the dialog and its Save.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CropFor {
    /// This account's picture.
    Avatar,
    /// This account's profile banner.
    ProfileBanner,
    /// A server's picture.
    ServerIcon,
    /// A server's banner.
    ServerBanner,
}

impl CropFor {
    fn of(target: Target) -> CropFor {
        match target {
            Target::Avatar => CropFor::Avatar,
            Target::ProfileBanner => CropFor::ProfileBanner,
            Target::ServerIcon => CropFor::ServerIcon,
            Target::ServerBanner => CropFor::ServerBanner,
        }
    }

    /// The dialog's title.
    pub fn title(self) -> Phrase {
        match self {
            CropFor::Avatar => Phrase::CropAvatar,
            CropFor::ProfileBanner => Phrase::CropProfileBanner,
            CropFor::ServerIcon => Phrase::CropServerIcon,
            CropFor::ServerBanner => Phrase::CropBanner,
        }
    }

    /// The dialog's Save.
    pub fn save(self) -> Phrase {
        match self {
            CropFor::Avatar => Phrase::SaveAvatar,
            CropFor::ServerIcon => Phrase::SaveIcon,
            CropFor::ProfileBanner | CropFor::ServerBanner => Phrase::SaveBanner,
        }
    }

    /// The line under the title: what to do, the least size and the aspect.
    pub fn description(self, words: &Words) -> String {
        let said = match self {
            CropFor::Avatar => Sentence::CropAvatarDescription(PICTURE_SIDE),
            CropFor::ServerIcon => Sentence::CropIconDescription(PICTURE_SIDE),
            CropFor::ProfileBanner => {
                let (width, height) = (PROFILE_BANNER_MIN_WIDTH, PROFILE_BANNER_MIN_HEIGHT);
                let (across, down) = lowest(width, height);
                Sentence::CropBannerDescription { width, height, across, down }
            }
            CropFor::ServerBanner => {
                let (across, down) = SERVER_BANNER_TALLEST;
                let height = SERVER_BANNER_MIN_WIDTH * down / across;
                let (across, down) = lowest(across, down);
                Sentence::CropBannerDescription { width: SERVER_BANNER_MIN_WIDTH, height, across, down }
            }
        };
        words.say(&said)
    }
}

/// `across`:`down` in lowest terms.
fn lowest(across: u32, down: u32) -> (u32, u32) {
    let (mut a, mut b) = (across, down);
    while b != 0 {
        (a, b) = (b, a % b);
    }
    (across / a, down / a)
}

/// The crop dialog, as drawn: open while some picture row crops.
#[derive(Clone, Debug, PartialEq)]
pub struct CropView {
    /// The server whose row it is.
    pub place: PlaceId,
    /// Whose picture.
    pub of: CropFor,
    /// The crop now, for its slider values (`zoom()`, `tall()`).
    pub crop: Crop,
    /// The frame as fractions of the upright, turned picture: `crop.frame_share()`.
    pub frame: (f32, f32, f32, f32),
    /// The frame's aspect, width over height.
    pub aspect: f32,
    /// Quarter turns clockwise, 0 to 3.
    pub turns: u8,
    /// The frame is round: a picture, not a banner.
    pub round: bool,
    /// Reset is offered: something changed.
    pub edited: bool,
    /// Skip cropping shows: the picture already has the aspect.
    pub skips: bool,
    /// The height slider shows: a server's banner.
    pub heightens: bool,
    /// The stage's height, by the window's height.
    pub stage: f32,
    /// Drawn as a sheet: the mobile shape.
    pub mobile: bool,
}

impl Window {
    /// The crop dialog, while a picture row is cropping: the set-up dialog's, else the open server's account page's
    /// or Overview's.
    pub fn cropping(&self) -> Option<CropView> {
        let from_dialog = self.desk.dialog.as_ref().and_then(|open| match &open.asking {
            Asking::SetUp(first) => Some((open.place, first.picture())),
            _ => None,
        });
        let from_page = self.open().and_then(|place| {
            let rows = place.account().map(|account| [account.picture(), account.banner()]).or_else(|| {
                place.settings().and_then(|settings| settings.overview()).map(|o| [o.picture(), o.banner()])
            })?;
            rows.into_iter().map(|row| (place.id(), row)).find(|(_, row)| row.cropping().is_some())
        });
        let (place, row) = from_dialog.filter(|(_, row)| row.cropping().is_some()).or(from_page)?;
        self.view_of(place, row)
    }

    fn view_of(&self, place: PlaceId, row: &PictureRow) -> Option<CropView> {
        let crop = *row.cropping()?.crop();
        let target = crop.target();
        let short = self.layout.room.is_some_and(|room| room.height <= CROP_STAGE_SHORT_BELOW);
        Some(CropView {
            place,
            of: CropFor::of(target),
            frame: crop.frame_share(),
            aspect: crop.aspect(),
            turns: crop.turns(),
            round: target.round(),
            edited: crop.edited(),
            skips: crop.fits(),
            heightens: target == Target::ServerBanner,
            stage: if short { CROP_STAGE_SHORT } else { CROP_STAGE },
            mobile: self.layout.shape == Shape::Mobile,
            crop,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::frame::Room;
    use crate::harness::Clock;

    fn window_of_height(height: f32) -> Window {
        let clock = Clock(Instant::now());
        let (mut window, _) = Window::launch(Vec::new(), None, clock.0);
        window.set_room(Room { width: 1200.0, height });
        window
    }

    #[test]
    fn the_stage_is_short_in_a_short_window() {
        let at = |height| window_of_height(height).layout.room.map(|room| room.height <= CROP_STAGE_SHORT_BELOW);
        assert_eq!(at(CROP_STAGE_SHORT_BELOW), Some(true));
        assert_eq!(at(CROP_STAGE_SHORT_BELOW + 1.0), Some(false));
        assert_eq!(lowest(PROFILE_BANNER_MIN_WIDTH, PROFILE_BANNER_MIN_HEIGHT), (17, 6));
    }
}
