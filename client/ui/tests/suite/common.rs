//! What every test of the suite drives the window with: a state shown, its controls found by what a screen reader
//! names them, pressed with the pointer or by their action, keys typed, and what the window said read back.

use std::time::Instant;

use design::Scheme;
use i_slint_backend_testing::AccessibleRole;
use screens::harness::Clock;
use screens::{Moment, Window, WindowMessage};
use slint::platform::{Key, PointerEventButton, WindowEvent};
use slint::{ComponentHandle, LogicalPosition, PhysicalSize, SharedString};
pub(crate) use ui::headless::Found;
use ui::headless::{self, Drawn, Part, shown_elements};

/// The window's size, the canvas's.
pub(crate) const SIZE: PhysicalSize = PhysicalSize::new(1280, 800);

/// A window's width at which a server page's list stands beside its editor in the settings column.
pub(crate) const BESIDE_WIDTH: u32 = 1440;

/// Now, as the harness's clock tells it.
pub(crate) fn now() -> Moment {
    Clock(Instant::now()).at()
}

/// `window` shown in the dark scheme at [`SIZE`], settled: what showing it said given to the model and shown again.
pub(crate) fn shown(window: Window) -> Drawn {
    let mut drawn = Drawn::new(window, Scheme::Dark, SIZE);
    drawn.settle(now);
    drawn
}

/// What the window said given to the model, and the window shown again, until it says nothing more.
pub(crate) fn settle(drawn: &mut Drawn) {
    drawn.settle(now);
}

/// Every element of `role` named `label` that shows in the main window, a popup's included, in the order visited:
/// one with no size or outside the window is not shown.
pub(crate) fn all(drawn: &Drawn, role: AccessibleRole, label: &str) -> Vec<Found> {
    shown_elements(drawn)
        .into_iter()
        .filter(|found| {
            found.element.accessible_role() == Some(role)
                && found.element.accessible_label().is_some_and(|own| own == label)
        })
        .collect()
}

/// Every element of `role` the window shows, whatever it is named.
pub(crate) fn all_of(drawn: &Drawn, role: AccessibleRole) -> Vec<Found> {
    shown_elements(drawn).into_iter().filter(|found| found.element.accessible_role() == Some(role)).collect()
}

/// The one element of `role` named `label` the window shows; the test fails naming every control shown when there
/// is none, or more than one.
pub(crate) fn control(drawn: &Drawn, role: AccessibleRole, label: &str) -> Found {
    let mut found = all(drawn, role, label);
    match found.len() {
        1 => found.remove(0),
        0 => panic!("no {role:?} named {label:?}; shown: {:#?}", labels(drawn)),
        more => panic!(
            "{more} of {role:?} named {label:?}, at {:?}; shown: {:#?}",
            found.iter().map(|one| (one.at, one.size, one.element.type_name())).collect::<Vec<_>>(),
            labels(drawn)
        ),
    }
}

/// The one element of `role` named `label` inside `area`'s box, as `control` finds one in the window: what two
/// places of the window both show, as the call bar's Mute and the account's.
pub(crate) fn control_in(drawn: &Drawn, area: &Found, role: AccessibleRole, label: &str) -> Found {
    let mut found: Vec<Found> = all(drawn, role, label).into_iter().filter(|found| found.inside(area)).collect();
    match found.len() {
        1 => found.remove(0),
        0 => panic!(
            "no {role:?} named {label:?} inside {:?}; shown: {:#?}",
            area.element.accessible_label(),
            labels(drawn)
        ),
        more => panic!("{more} of {role:?} named {label:?} inside {:?}", area.element.accessible_label()),
    }
}

/// The content beside the side pane: the call's stage and its bar, where a call is open.
pub(crate) fn stage(drawn: &Drawn) -> Found {
    let mut found: Vec<Found> = shown_elements(drawn)
        .into_iter()
        .filter(|found| found.element.accessible_role() == Some(AccessibleRole::Main))
        .collect();
    assert_eq!(found.len(), 1, "one content beside the pane: {:#?}", labels(drawn));
    found.remove(0)
}

/// The side pane of the open server, named by it.
pub(crate) fn pane(drawn: &Drawn) -> Found {
    let name = drawn.window.open().map(|place| place.server().shown().to_string()).unwrap_or_default();
    control(drawn, AccessibleRole::Navigation, &name)
}

/// Whether the window shows an element of `role` named `label`.
pub(crate) fn shows(drawn: &Drawn, role: AccessibleRole, label: &str) -> bool {
    !all(drawn, role, label).is_empty()
}

/// Every element with a role the window shows, as `role label`, for a failure to name what there was.
pub(crate) fn labels(drawn: &Drawn) -> Vec<String> {
    shown_elements(drawn)
        .into_iter()
        .filter_map(|found| {
            let role = found.element.accessible_role().filter(|role| *role != AccessibleRole::None)?;
            Some(format!("{role:?} {}", found.element.accessible_label().unwrap_or_default()))
        })
        .collect()
}

/// The words the window shows: every text element's, in the order visited.
pub(crate) fn texts(drawn: &Drawn) -> Vec<String> {
    shown_elements(drawn)
        .into_iter()
        .filter(|found| headless::is_a(&found.element, "Text") || headless::is_a(&found.element, "StyledText"))
        .filter_map(|found| found.element.accessible_label().map(|text| text.to_string()))
        .filter(|text| !text.is_empty())
        .collect()
}

/// The pointer pressed and let go on the middle of the control of `role` named `label`, then the window settled.
pub(crate) fn press(drawn: &mut Drawn, role: AccessibleRole, label: &str) {
    let centre = control(drawn, role, label).centre;
    click(drawn, centre);
    settle(drawn);
}

/// The control of `role` named `label` acted on as a screen reader or the keyboard does (its default action),
/// then the window settled.
pub(crate) fn act(drawn: &mut Drawn, role: AccessibleRole, label: &str) {
    control(drawn, role, label).element.invoke_accessible_default_action();
    settle(drawn);
}

/// The pointer moved to `at`, pressed and let go there, with no settling.
pub(crate) fn click(drawn: &Drawn, at: LogicalPosition) {
    let window = drawn.shown.component().window();
    let button = PointerEventButton::Left;
    window.dispatch_event(WindowEvent::PointerMoved { position: at });
    window.dispatch_event(WindowEvent::PointerPressed { position: at, button });
    window.dispatch_event(WindowEvent::PointerReleased { position: at, button });
}

/// The pointer moved to `at`, its right button pressed and let go there, with no settling.
pub(crate) fn right_click(drawn: &Drawn, at: LogicalPosition) {
    let window = drawn.shown.component().window();
    let button = PointerEventButton::Right;
    window.dispatch_event(WindowEvent::PointerMoved { position: at });
    window.dispatch_event(WindowEvent::PointerPressed { position: at, button });
    window.dispatch_event(WindowEvent::PointerReleased { position: at, button });
}

/// The pointer moved over `at`, with no settling.
pub(crate) fn hover(drawn: &Drawn, at: LogicalPosition) {
    drawn.shown.component().window().dispatch_event(WindowEvent::PointerMoved { position: at });
}

/// `text` typed, one key pressed and let go for each character, with no settling.
pub(crate) fn typed(drawn: &Drawn, text: &str) {
    for character in text.chars() {
        tap(drawn, SharedString::from(character.to_string()));
    }
}

/// A named key (Tab, Escape, Return, an arrow) pressed and let go, with no settling.
pub(crate) fn key(drawn: &Drawn, key: Key) {
    tap(drawn, key.into());
}

/// `key` pressed and let go while `held` (Control, Shift, Alt) is held, with no settling.
pub(crate) fn chord(drawn: &Drawn, held: Key, key: &str) {
    let window = drawn.shown.component().window();
    let held = SharedString::from(held);
    window.dispatch_event(WindowEvent::KeyPressed { text: held.clone() });
    tap(drawn, SharedString::from(key));
    window.dispatch_event(WindowEvent::KeyReleased { text: held });
}

/// What the window said since it was last read or settled, which the model is not given.
pub(crate) fn said(drawn: &Drawn) -> Vec<WindowMessage> {
    drawn.said()
}

// The timers due run after each key, as the event loop runs them between one event and the next.
fn tap(drawn: &Drawn, text: SharedString) {
    let window = drawn.shown.component().window();
    window.dispatch_event(WindowEvent::KeyPressed { text: text.clone() });
    window.dispatch_event(WindowEvent::KeyReleased { text });
    slint::platform::update_timers_and_animations();
}

/// Whether the keyboard's focus is on a control of `role` named `label` the main window shows: the part of it that
/// holds the focus lies in its box.
pub(crate) fn focus_on(drawn: &Drawn, role: AccessibleRole, label: &str) -> bool {
    let Some(focus) = headless::focused(drawn.shown.component()) else { return false };
    let at = focus.absolute_position();
    all(drawn, role, label).iter().any(|found| {
        at.x >= found.at.x - 0.5
            && at.y >= found.at.y - 0.5
            && at.x < found.at.x + found.size.width
            && at.y < found.at.y + found.size.height
    })
}

/// Longer than Slint's own tooltip waits (its `Tooltip`'s 500 ms default), which no token restates since none sets it.
pub(crate) const PAST_TOOLTIP_DELAY: std::time::Duration = std::time::Duration::from_millis(600);

/// Every element of `role` that shows in the main window, a popup's included, whatever its name.
pub(crate) fn every(drawn: &Drawn, role: AccessibleRole) -> Vec<Found> {
    shown_elements(drawn).into_iter().filter(|found| found.element.accessible_role() == Some(role)).collect()
}

/// The pointer pressed and let go on the control of `role` named `label`; what the window said, which the model is
/// not given.
pub(crate) fn pressed(drawn: &Drawn, role: AccessibleRole, label: &str) -> Vec<WindowMessage> {
    click(drawn, control(drawn, role, label).centre);
    said(drawn)
}

/// `message` given to the model, the window shown again and settled, and what that said dropped.
pub(crate) fn go(drawn: &mut Drawn, message: WindowMessage) {
    drop(drawn.window.update(message, now()));
    drawn.shown.show(&drawn.window);
    settle(drawn);
    drop(said(drawn));
}

/// The window as it stands now cut to `found`'s box grown by `margin` on each side, inside the window: one cell of a
/// sheet of states, which has no place of its own in the window.
pub(crate) fn cropped(drawn: &Drawn, found: &Found, margin: f32) -> ui::refs::Frame {
    let mut frame = drawn.crop(found, margin);
    frame.at = None;
    frame
}

/// `frames` side by side from the left, their tops in line, on black where one is shorter than the tallest.
pub(crate) fn side_by_side(frames: &[ui::refs::Frame]) -> ui::refs::Frame {
    let width = frames.iter().map(|frame| frame.size.width).sum();
    let height = frames.iter().map(|frame| frame.size.height).max().unwrap_or_default();
    let mut pixels = Vec::with_capacity((width * height) as usize);
    for y in 0..height {
        for frame in frames {
            let row = (y < frame.size.height).then(|| {
                let start = (y * frame.size.width) as usize;
                &frame.pixels[start..start + frame.size.width as usize]
            });
            match row {
                Some(row) => pixels.extend_from_slice(row),
                None => pixels.extend(std::iter::repeat_n(slint::Rgb8Pixel::default(), frame.size.width as usize)),
            }
        }
    }
    ui::refs::Frame::new(PhysicalSize::new(width, height), pixels)
}

/// The pointer gone from the window, as a reference is drawn unless it shows a hover, and the window settled.
pub(crate) fn pointer_gone(drawn: &mut Drawn) {
    drawn.shown.component().window().dispatch_event(WindowEvent::PointerExited);
    settle(drawn);
    drop(said(drawn));
}

/// `each` given the window in the light scheme, then the dark, with the scheme's name; the window is left dark, as
/// the suite shows it.
pub(crate) fn in_each_scheme(drawn: &Drawn, each: impl Fn(&Drawn, &str)) {
    for (scheme, name) in [(Scheme::Light, "light"), (Scheme::Dark, "dark")] {
        drawn.shown.look(ui::theme::Look {
            scheme,
            zoom: design::Zoom::DEFAULT,
            motion: design::MotionPreference::Reduced,
        });
        each(drawn, name);
    }
}

/// `part` of the window as it stands in each scheme, the pointer gone, is the reference `{name}-light` and
/// `{name}-dark`.
pub(crate) fn part_both(drawn: &mut Drawn, part: &Part<'_>, name: &str) {
    pointer_gone(drawn);
    in_each_scheme(drawn, |drawn, scheme| drawn.matches_part(part, &format!("{name}-{scheme}")));
}

/// `window` drawn in `scheme` at `size`, settled.
pub(crate) fn drawn_in(window: Window, scheme: Scheme, size: PhysicalSize) -> Drawn {
    let mut drawn = Drawn::new(window, scheme, size);
    settle(&mut drawn);
    drawn
}

/// `name` in `scheme`, lower-cased as the references are named.
pub(crate) fn named_in(name: &str, scheme: Scheme) -> String {
    format!("{name}-{scheme:?}").to_lowercase()
}

/// The box that holds every one of `parts`, as the first of them.
pub(crate) fn union(parts: &[Found]) -> Found {
    Found::span(parts).expect("a part to hold")
}

/// Every element the window shows that is, or inherits, the component `name`, in the order visited.
pub(crate) fn parts(drawn: &Drawn, name: &str) -> Vec<Found> {
    shown_elements(drawn).into_iter().filter(|found| headless::is_a(&found.element, name)).collect()
}

/// The one element the window shows of the component `name`; the test fails when there is none or more than one.
pub(crate) fn part(drawn: &Drawn, name: &str) -> Found {
    let mut found = parts(drawn, name);
    assert_eq!(found.len(), 1, "one {name}: {:?}", found.iter().map(|one| (one.at, one.size)).collect::<Vec<_>>());
    found.remove(0)
}

/// `frames` one under the other from the top, their left sides in line, on black where one is narrower than the widest.
pub(crate) fn stacked(frames: &[ui::refs::Frame]) -> ui::refs::Frame {
    let width = frames.iter().map(|frame| frame.size.width).max().unwrap_or_default();
    let height = frames.iter().map(|frame| frame.size.height).sum();
    let mut pixels = Vec::with_capacity((width * height) as usize);
    for frame in frames {
        for row in frame.pixels.chunks_exact(frame.size.width.max(1) as usize) {
            pixels.extend_from_slice(row);
            // The gutter under a narrower row carries that row's own edge colour, so it reads as its ground going on.
            let edge = row.last().copied().unwrap_or_default();
            pixels.extend(std::iter::repeat_n(edge, (width - frame.size.width) as usize));
        }
    }
    ui::refs::Frame::new(PhysicalSize::new(width, height), pixels)
}
