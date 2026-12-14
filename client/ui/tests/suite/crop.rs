//! The crop dialog a picked picture opens: its buttons in order, Reset offered once something moved, Skip
//! cropping only for a picture of the aspect, the Save that names what is saved, and the frame cut from the fitted
//! picture.

use i_slint_backend_testing::AccessibleRole;
use proto::rules::{Grant, Place as RolePlace};
use screens::picture_row::{CropMessage, Message as Row, Picked};
use screens::{AccountPage, PageMessage, PlaceId, PlaceMessage, ProfileMessage, WindowMessage};
use ui::headless::Drawn;
use words::{Phrase, Sentence};

use crate::common::{control, go, now, part, shown, shows, texts};
use crate::fixtures::{WORDS, first, listed, tell, voices};

const BUTTON: AccessibleRole = AccessibleRole::Button;

/// A row's message told to the page that is busy with it.
fn row(drawn: &mut Drawn, id: PlaceId, message: Row) {
    go(drawn, WindowMessage::At(id, PlaceMessage::Page(PageMessage::Picture(message))));
}

/// Settings › Profile of the account at a server, its avatar picked and read at `across` by `down`.
fn avatar_read(across: u32, down: u32) -> (Drawn, PlaceId) {
    let mut window = listed(voices());
    let id = first(&window);
    tell(&mut window, id, PlaceMessage::Page(PageMessage::OpenAccount(AccountPage::Profile)));
    tell(&mut window, id, PlaceMessage::Page(PageMessage::Avatar(Row::Choose)));
    let mut drawn = shown(window);
    row(&mut drawn, id, Row::Picked(Picked::File(vec![0; 16])));
    row(&mut drawn, id, Row::Read(Ok((across, down))));
    (drawn, id)
}

/// The dialog's buttons by the left edge they stand at, left to right: their names.
fn buttons(drawn: &Drawn, names: &[&str]) -> Vec<String> {
    let mut found: Vec<_> = names
        .iter()
        .filter(|name| shows(drawn, BUTTON, name))
        .map(|name| ((control(drawn, BUTTON, name).at.x), (*name).to_owned()))
        .collect();
    found.sort_by(|a, b| a.0.total_cmp(&b.0));
    found.into_iter().map(|(_, name)| name).collect()
}

#[test]
fn the_crop_dialog_offers_reset_cancel_skip_and_save() {
    let names = ["Reset", "Cancel", "Skip cropping", "Save avatar"];
    let (mut drawn, id) = avatar_read(1200, 800);
    assert_eq!(buttons(&drawn, &names), ["Reset", "Cancel", "Save avatar"], "no Skip for a picture that is not square");
    assert_eq!(control(&drawn, BUTTON, "Reset").element.accessible_enabled(), Some(false), "nothing moved yet");
    row(&mut drawn, id, Row::Crop(CropMessage::Zoom(1.5)));
    assert_eq!(
        control(&drawn, BUTTON, "Reset").element.accessible_enabled(),
        Some(true),
        "zoomed, so it can be undone"
    );

    let (drawn, _) = avatar_read(512, 512);
    assert_eq!(
        buttons(&drawn, &names),
        ["Reset", "Cancel", "Skip cropping", "Save avatar"],
        "a picture of the aspect may skip cropping, between Cancel and Save"
    );
}

#[test]
fn each_picture_names_what_the_crop_saves() {
    let (mut drawn, id) = avatar_read(1200, 800);
    row(&mut drawn, id, Row::Crop(CropMessage::Cancel));
    assert!(!shows(&drawn, BUTTON, "Save avatar"), "Cancel closes the dialog");

    let mut window = listed(voices());
    let id = first(&window);
    tell(&mut window, id, PlaceMessage::Page(PageMessage::OpenAccount(AccountPage::Profile)));
    tell(&mut window, id, PlaceMessage::Page(PageMessage::Profile(ProfileMessage::Banner(Row::Choose))));
    let mut drawn = shown(window);
    row(&mut drawn, id, Row::Picked(Picked::File(vec![0; 16])));
    row(&mut drawn, id, Row::Read(Ok((1360, 480))));
    assert!(shows(&drawn, BUTTON, "Save banner"), "the profile banner: {:#?}", crate::common::labels(&drawn));

    let mut window = listed(voices());
    let id = first(&window);
    let grants = Grant::ALL.into_iter().collect();
    tell(&mut window, id, PlaceMessage::Session(screens::SessionMessage::Standing { place: RolePlace::OWNER, grants }));
    window.update(WindowMessage::Open(id), now());
    let identity = terms::ServerIdentity { name: Some("Night Owls".into()), colour: None, picture: None };
    let greeted = screens::ServerMessage::Greeted { identity, limits: terms::FileLimits::default() };
    tell(&mut window, id, PlaceMessage::Server(greeted));
    window.update(WindowMessage::Pick(id, screens::Pick::Page(screens::Page::Overview)), now());
    tell(&mut window, id, PlaceMessage::Page(PageMessage::Picture(Row::Choose)));
    let mut drawn = shown(window);
    row(&mut drawn, id, Row::Picked(Picked::File(vec![0; 16])));
    row(&mut drawn, id, Row::Read(Ok((900, 900))));
    assert!(shows(&drawn, BUTTON, "Save icon"), "the server's icon: {:#?}", crate::common::labels(&drawn));
}

#[test]
fn the_frame_is_the_largest_of_its_aspect_in_the_picture_fitted_to_the_stage() {
    let mut window = listed(voices());
    let id = first(&window);
    tell(&mut window, id, PlaceMessage::Page(PageMessage::OpenAccount(AccountPage::Profile)));
    tell(&mut window, id, PlaceMessage::Page(PageMessage::Profile(ProfileMessage::Banner(Row::Choose))));
    let mut drawn = shown(window);
    row(&mut drawn, id, Row::Picked(Picked::File(vec![0; 16])));
    row(&mut drawn, id, Row::Read(Ok((1200, 800))));
    let stage = part(&drawn, "Stage");
    let edge = design::CROP_FRAME_EDGE;
    let fitted = (stage.size.width - 2.0 * edge).min((stage.size.height - 2.0 * edge) * 1.5);
    let frame = part(&drawn, "FrameEdge");
    assert!(
        (frame.size.width - (fitted + 2.0 * edge)).abs() < 1.0,
        "as wide as the fitted picture {fitted}: {:?}",
        frame.size
    );
    assert!((frame.size.height - (fitted * 6.0 / 17.0 + 2.0 * edge)).abs() < 1.0, "17:6: {:?}", frame.size);
}

/// Which picture is being cropped, to draw the dialog of.
#[derive(Clone, Copy, Debug)]
enum Cropping {
    Avatar,
    ServerIcon,
    ProfileBanner,
    ServerBanner,
}

/// The crop dialog of `of` open on a picture read at 1200 by 1200.
fn cropping(of: Cropping) -> Drawn {
    let mut window = listed(voices());
    let id = first(&window);
    match of {
        Cropping::Avatar => {
            tell(&mut window, id, PlaceMessage::Page(PageMessage::OpenAccount(AccountPage::Profile)));
            tell(&mut window, id, PlaceMessage::Page(PageMessage::Avatar(Row::Choose)));
        }
        Cropping::ProfileBanner => {
            tell(&mut window, id, PlaceMessage::Page(PageMessage::OpenAccount(AccountPage::Profile)));
            tell(&mut window, id, PlaceMessage::Page(PageMessage::Profile(ProfileMessage::Banner(Row::Choose))));
        }
        Cropping::ServerIcon | Cropping::ServerBanner => {
            let grants = Grant::ALL.into_iter().collect();
            let standing = screens::SessionMessage::Standing { place: RolePlace::OWNER, grants };
            tell(&mut window, id, PlaceMessage::Session(standing));
            window.update(WindowMessage::Open(id), now());
            let identity = terms::ServerIdentity { name: Some("Night Owls".into()), colour: None, picture: None };
            let greeted = screens::ServerMessage::Greeted { identity, limits: terms::FileLimits::default() };
            tell(&mut window, id, PlaceMessage::Server(greeted));
            window.update(WindowMessage::Pick(id, screens::Pick::Page(screens::Page::Overview)), now());
            let asked = match of {
                Cropping::ServerBanner => PageMessage::Overview(screens::OverviewMessage::Banner(Row::Choose)),
                _ => PageMessage::Picture(Row::Choose),
            };
            tell(&mut window, id, PlaceMessage::Page(asked));
        }
    }
    let mut drawn = shown(window);
    row(&mut drawn, id, Row::Picked(Picked::File(vec![0; 16])));
    row(&mut drawn, id, Row::Read(Ok((1200, 1200))));
    drawn
}

const EACH_CROP: [(Cropping, Phrase); 4] = [
    (Cropping::Avatar, Phrase::CropAvatar),
    (Cropping::ServerIcon, Phrase::CropServerIcon),
    (Cropping::ProfileBanner, Phrase::CropProfileBanner),
    (Cropping::ServerBanner, Phrase::CropBanner),
];

#[test]
fn each_crop_dialog_is_titled_with_its_own_phrase() {
    for (of, title) in EACH_CROP {
        let drawn = cropping(of);
        let title = WORDS.phrase(title).to_string();
        assert!(texts(&drawn).contains(&title), "{of:?} titled {title:?}: {:?}", texts(&drawn));
    }
}

#[test]
fn each_crop_dialogs_description_names_its_target_and_recommended_size_and_a_banners_aspect() {
    use proto::files::{PICTURE_SIDE, PROFILE_BANNER_MIN_HEIGHT, PROFILE_BANNER_MIN_WIDTH, SERVER_BANNER_MIN_WIDTH};
    let banner = |width, height, across, down| Sentence::CropBannerDescription { width, height, across, down };
    let wanted = [
        (Cropping::Avatar, Sentence::CropAvatarDescription(PICTURE_SIDE)),
        (Cropping::ServerIcon, Sentence::CropIconDescription(PICTURE_SIDE)),
        (Cropping::ProfileBanner, banner(PROFILE_BANNER_MIN_WIDTH, PROFILE_BANNER_MIN_HEIGHT, 17, 6)),
        (Cropping::ServerBanner, banner(SERVER_BANNER_MIN_WIDTH, SERVER_BANNER_MIN_WIDTH * 9 / 16, 16, 9)),
    ];
    for (of, sentence) in wanted {
        let drawn = cropping(of);
        let said = WORDS.say(&sentence);
        let found = texts(&drawn);
        assert!(found.contains(&said), "{of:?} says {said:?}: {found:?}");
    }
}
