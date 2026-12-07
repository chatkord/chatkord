//! Appearance › Messages: the preview at each end of the scale and a channel's rows at the largest size.

use choices::LookPick;
use design::{MessageSize, RunGap};
use i_slint_backend_testing::AccessibleRole;
use screens::{DevicePage, WindowMessage};

use crate::common::now;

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
    let ends = [
        ("smallest", vec![LookPick::MessageSize(size(12)), LookPick::RunGap(gap(0))]),
        ("default", vec![]),
        ("largest", vec![LookPick::MessageSize(size(24)), LookPick::RunGap(gap(24))]),
    ];
    for (name, picks) in ends {
        let (mut window, _) = screens::harness::chatting(&screens::harness::Clock(std::time::Instant::now()));
        drop(window.update(WindowMessage::OpenDevice(DevicePage::Appearance), now()));
        crate::common::part_both(
            &mut picked(window, &picks),
            &ui::headless::Part::component("MessagesPreviewPart"),
            &format!("messages-preview-{name}"),
        );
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
        harness::said(1, 1, ADA, "who's around tonight?"),
        harness::said(2, 2, "bo", "yes! give me ten minutes"),
        harness::said(3, 3, "bo", "and a long one that wraps once the text is large enough to need a second line"),
    ];
    let page = chat::Page { messages, older: false, newer: false, revision: 3 };
    drop(harness::tell(&mut window, &clock, owls, harness::first_page(page)));
    crate::common::part_both(
        &mut picked(window, &[LookPick::MessageSize(size(24))]),
        &ui::headless::Part::component("MessageList"),
        "messages-rows-24",
    );
}

/// A day line opens the run under it: that run's first message adds no space between runs of its own, while the
/// next run's first message does, so only the chosen space tells them apart.
#[test]
fn a_run_under_a_day_line_takes_no_space_between_runs() {
    use screens::harness::{self, ADA, Clock};
    let clock = Clock(std::time::Instant::now());
    let (mut window, owls) = harness::chatting(&clock);
    harness::people_listed(&mut window, &clock, owls);
    let messages = vec![harness::said(1, 1, ADA, "who's around tonight?"), harness::said(2, 2, "bo", "me")];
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

/// The preview is the person's five messages drawn by the timeline's own rows, as Fluxer's: their name shown where a
/// run starts, on the first and on the one sent ten minutes later, and nowhere else.
#[test]
fn the_preview_is_the_persons_messages_in_two_runs() {
    let (mut window, _) = screens::harness::chatting(&screens::harness::Clock(std::time::Instant::now()));
    drop(window.update(WindowMessage::OpenDevice(DevicePage::Appearance), now()));
    let starts: Vec<bool> = screens::preview().map(|message| message.starts_run).collect();
    assert_eq!(starts, [true, false, false, true, false], "Fluxer's two groups");
    let name = window.settings_list().and_then(|list| list.profile).map(|profile| profile.name).expect("signed in");
    let drawn = picked(window, &[]);
    let card = crate::common::part(&drawn, "MessagesPreviewPart");
    let inside = |found: &crate::common::Found| found.at.y >= card.at.y && found.at.y < card.at.y + card.size.height;
    let named = crate::common::parts(&drawn, "Text")
        .into_iter()
        .filter(|found| inside(found) && found.element.accessible_label().is_some_and(|text| text == name.as_str()))
        .count();
    assert_eq!(named, 2, "the name over each run");
}
