//! Appearance › Messages: the text size and the space between groups are each a named group of choices, each choice
//! named in pixels and saying whether it is the one chosen, and a press sends its pick.

use choices::LookPick;
use design::{MessageSize, RunGap};
use i_slint_backend_testing::AccessibleRole;
use screens::{DevicePage, WindowMessage};
use words::{Phrase, Sentence};

use crate::common::{click, control, control_in, now, said, shown};
use crate::fixtures::{WORDS, launched};

const RADIO: AccessibleRole = AccessibleRole::RadioButton;

fn pixels(px: u16) -> String {
    WORDS.say(&Sentence::Pixels(u32::from(px)))
}

#[test]
fn the_messages_choices_name_their_steps_and_a_press_sends_one() {
    let mut window = launched(1);
    drop(window.update(WindowMessage::OpenDevice(DevicePage::Appearance), now()));
    let drawn = shown(window);
    let size = control(&drawn, AccessibleRole::Groupbox, &WORDS.phrase(Phrase::MessageSizeLabel));
    let gap = control(&drawn, AccessibleRole::Groupbox, &WORDS.phrase(Phrase::RunGapLabel));
    let chosen = |group, px| control_in(&drawn, group, RADIO, &pixels(px)).element.accessible_checked();
    assert_eq!(chosen(&size, MessageSize::DEFAULT.px()), Some(true));
    assert_eq!(chosen(&size, 24), Some(false));
    assert_eq!(chosen(&gap, RunGap::DEFAULT.px()), Some(true));
    assert_eq!(chosen(&gap, 0), Some(false));
    click(&drawn, control_in(&drawn, &size, RADIO, &pixels(24)).centre);
    click(&drawn, control_in(&drawn, &gap, RADIO, &pixels(0)).centre);
    let picked: Vec<LookPick> = said(&drawn)
        .into_iter()
        .filter_map(|each| if let WindowMessage::Look(pick) = each { Some(pick) } else { None })
        .collect();
    let wanted = [LookPick::MessageSize(MessageSize::of_px(24).unwrap()), LookPick::RunGap(RunGap::of_px(0).unwrap())];
    assert_eq!(picked, wanted);
}

fn size(px: u16) -> MessageSize {
    MessageSize::of_px(px).unwrap()
}

fn gap(px: u16) -> RunGap {
    RunGap::of_px(px).unwrap()
}

/// The canvas's window.
const WINDOW: slint::PhysicalSize = slint::PhysicalSize::new(1280, 768);

/// `window` shown at the canvas's size with `picks` picked.
fn picked(mut window: screens::Window, picks: &[LookPick]) -> ui::headless::Drawn {
    for pick in picks {
        drop(window.update(WindowMessage::Look(*pick), now()));
    }
    let mut drawn = ui::headless::Drawn::new(window, design::Scheme::Dark, WINDOW);
    crate::common::settle(&mut drawn);
    drawn
}

#[test]
fn the_preview_is_the_reference_at_each_end_of_the_scale() {
    for (name, picks) in [
        ("smallest", [LookPick::MessageSize(size(12)), LookPick::RunGap(gap(0))]),
        ("largest", [LookPick::MessageSize(size(24)), LookPick::RunGap(gap(24))]),
    ] {
        let (mut window, _) = screens::harness::chatting(&screens::harness::Clock(std::time::Instant::now()));
        drop(window.update(WindowMessage::OpenDevice(DevicePage::Appearance), now()));
        crate::common::matches_both(&mut picked(window, &picks), &format!("messages-preview-{name}"));
    }
}

/// A channel's rows at 24 px: the author, the time and the words grow together and a long line wraps.
#[test]
fn a_channels_rows_at_24_px_are_the_reference() {
    use screens::harness::{self, ADA, Clock};
    let clock = Clock(std::time::Instant::now());
    let (mut window, owls) = harness::chatting(&clock);
    harness::people_listed(&mut window, &clock, owls);
    let messages = vec![
        harness::said(1, 1, ADA, "who’s around tonight?"),
        harness::said(2, 2, "bo", "yes! give me ten minutes"),
        harness::said(3, 3, "bo", "and a long one that wraps once the text is large enough to need a second line"),
    ];
    let page = chat::Page { messages, older: false, newer: false, revision: 3 };
    drop(harness::tell(&mut window, &clock, owls, harness::first_page(page)));
    crate::common::matches_both(&mut picked(window, &[LookPick::MessageSize(size(24))]), "messages-rows-24");
}

/// A day line opens the run under it: that run's first message adds no space between runs of its own, while the
/// next run's first message does, so only the chosen space tells them apart.
#[test]
fn a_run_under_a_day_line_takes_no_space_between_runs() {
    use screens::harness::{self, ADA, Clock};
    let clock = Clock(std::time::Instant::now());
    let (mut window, owls) = harness::chatting(&clock);
    harness::people_listed(&mut window, &clock, owls);
    let messages = vec![harness::said(1, 1, ADA, "who’s around tonight?"), harness::said(2, 2, "bo", "me")];
    let page = chat::Page { messages, older: false, newer: false, revision: 2 };
    drop(harness::tell(&mut window, &clock, owls, harness::first_page(page)));
    let chosen = 24;
    let drawn = picked(window, &[LookPick::RunGap(gap(chosen))]);
    let mut rows = crate::common::all_of(&drawn, AccessibleRole::ListItem);
    rows.retain(|row| {
        row.element.accessible_label().is_some_and(|label| label.ends_with("tonight?") || label.ends_with(", me"))
    });
    let [under_day, next] = rows.as_slice() else { panic!("two message rows: {}", rows.len()) };
    let grown = next.size.height - under_day.size.height;
    assert!((grown - f32::from(chosen)).abs() < 1.0, "only the second run is spaced: {grown}");
}

/// Beside the settings, the preview stands at the top of its column and is as tall as its lines: its row is as tall
/// as the settings', and a preview stretched to it would part its lines.
#[test]
fn the_preview_beside_the_settings_keeps_its_own_height_at_the_top() {
    let (mut window, _) = screens::harness::chatting(&screens::harness::Clock(std::time::Instant::now()));
    drop(window.update(WindowMessage::OpenDevice(DevicePage::Appearance), now()));
    let drawn = picked(window, &[LookPick::MessageSize(size(12)), LookPick::RunGap(gap(0))]);
    let preview = control(&drawn, AccessibleRole::Groupbox, &WORDS.phrase(Phrase::PreviewLabel));
    let theme = control(&drawn, AccessibleRole::Groupbox, &WORDS.phrase(Phrase::ThemeLabel));
    let sizes = control(&drawn, AccessibleRole::Groupbox, &WORDS.phrase(Phrase::MessageSizeLabel));
    assert!(preview.at.x > theme.at.x + theme.size.width, "beside the settings: {:?} {:?}", preview.at, theme.at);
    assert!(preview.at.y < theme.at.y, "level with the first section: {} {}", preview.at.y, theme.at.y);
    let bottom = preview.at.y + preview.size.height;
    assert!(
        bottom < sizes.at.y,
        "as tall as its lines: ends at {bottom}, the settings' second section at {}",
        sizes.at.y
    );
}
