//! The popover about a watched screen flags a software decode in the warning's colour, and a hardware one not.

use std::time::Instant;

use design::{Accent, Contrast, Palette, Role, Scheme, Status, StatusRole};
use i_slint_backend_testing::AccessibleRole;
use screens::harness::{self, Clock, watching_bo};
use screens::{CallMessage, PlaceMessage, Route, ShareCard, Watched};

use crate::common::{SIZE, all, shown};
use crate::fixtures::WORDS;

/// How many pixels of the popover about `card` are in the warning's colour, or near it.
fn warned(card: &ShareCard) -> usize {
    let clock = Clock(Instant::now());
    let (mut window, place) = watching_bo(&clock);
    let mut tell = |message| harness::tell(&mut window, &clock, place, PlaceMessage::Call(message));
    tell(CallMessage::Watched(Watched::Card(card.clone())));
    tell(CallMessage::ToggleInfo(harness::member("bo")));
    let drawn = shown(window);
    let title = screens::About::watched(card, "Bo", &WORDS).title;
    // The card is named as its popover is: the popover is the one beside it.
    let mut popovers: Vec<_> = all(&drawn, AccessibleRole::Groupbox, &title)
        .into_iter()
        .filter(|found| ui::headless::is_a(&found.element, "InfoPanel"))
        .collect();
    assert_eq!(popovers.len(), 1, "one popover about the picture");
    let popover = popovers.remove(0);
    let warning = Palette::with_contrast(Scheme::Dark, Accent::DEFAULT, Contrast::Standard)
        .color(Role::Status(Status::Warning, StatusRole::Text));
    let (frame, width) = (drawn.draw(), SIZE.width as usize);
    (popover.at.y as usize..(popover.at.y + popover.size.height) as usize)
        .flat_map(|y| (popover.at.x as usize..(popover.at.x + popover.size.width) as usize).map(move |x| y * width + x))
        .filter(|at| {
            // The glyph's strokes are thinner than a pixel is wide: its ink is the warning's, blended a little.
            let pixel = frame[*at];
            pixel.r.abs_diff(warning.r) <= 48 && pixel.g.abs_diff(warning.g) <= 48 && pixel.b.abs_diff(warning.b) <= 48
        })
        .count()
}

#[test]
fn a_software_decode_is_flagged_in_the_warnings_colour_and_a_hardware_one_is_not() {
    let hardware = harness::picture_of("bo");
    assert!(matches!(hardware.decoder, Route::Hardware { .. }), "{hardware:?}");
    assert_eq!(warned(&hardware), 0, "hardware carries no warning");
    let software = warned(&ShareCard { decoder: Route::Software, ..hardware });
    assert!(software > 10, "software is marked: {software} pixels");
}
