//! The window drawn by the software renderer into memory, with the model behind it the host's loop would run: how the
//! tests and the design check draw a state.
#![expect(clippy::unwrap_used, clippy::panic, reason = "a harness: a failed step ends the run with its message")]

use crate::theme::Look;
use design::{MotionPreference, Scheme, Zoom};
use i_slint_backend_testing::{AccessibleRole, ElementHandle, ElementRoot};
use i_slint_core::item_tree::{ItemRc, ItemTreeRc};
use i_slint_core::window::{PopupWindowLocation, WindowInner};
use screens::{Moment, Window, WindowMessage};
use slint::platform::software_renderer::{MinimalSoftwareWindow, RepaintBufferType};
use slint::platform::{Clipboard, Platform, WindowAdapter};
use slint::{ComponentHandle, LogicalPosition, LogicalSize, PhysicalSize, PlatformError, Rgb8Pixel};
use std::cell::RefCell;
use std::fs::File;
use std::io::BufWriter;
use std::ops::ControlFlow;
use std::path::Path;
use std::rc::Rc;

thread_local! {
    /// The windows Slint asked the platform for, in order: a `Shown`'s main window first, then a watched screen's own.
    static WINDOWS: RefCell<Vec<Rc<MinimalSoftwareWindow>>> = const { RefCell::new(Vec::new()) };
    /// The system clipboard as this thread's windows see it.
    static CLIPBOARD: RefCell<Option<String>> = const { RefCell::new(None) };
    /// The time the windows' timers and animations read: it moves only by [`wait`], so a frame is the same however
    /// long it took to come.
    static CLOCK: std::cell::Cell<std::time::Duration> = const { std::cell::Cell::new(std::time::Duration::ZERO) };
}

/// Lets `span` pass for the windows' timers and animations, as that long on a host would.
pub fn wait(span: std::time::Duration) {
    CLOCK.with(|clock| clock.set(clock.get() + span));
}

/// Puts `text` on the clipboard, as another app would.
pub fn clip(text: &str) {
    CLIPBOARD.with(|clipboard| *clipboard.borrow_mut() = Some(text.to_owned()));
}

/// What is on the clipboard, if anything was put there.
pub fn clipped() -> Option<String> {
    CLIPBOARD.with(|clipboard| clipboard.borrow().clone())
}

/// A platform whose windows are drawn by the software renderer into memory.
struct Headless;

impl Platform for Headless {
    fn create_window_adapter(&self) -> Result<Rc<dyn WindowAdapter>, PlatformError> {
        let window = MinimalSoftwareWindow::new(RepaintBufferType::NewBuffer);
        WINDOWS.with(|all| all.borrow_mut().push(window.clone()));
        Ok(window)
    }

    fn set_clipboard_text(&self, text: &str, clipboard: Clipboard) {
        if clipboard == Clipboard::DefaultClipboard {
            clip(text);
        }
    }

    fn clipboard_text(&self, clipboard: Clipboard) -> Option<String> {
        (clipboard == Clipboard::DefaultClipboard).then(clipped).flatten()
    }

    fn duration_since_start(&self) -> std::time::Duration {
        CLOCK.with(std::cell::Cell::get)
    }
}

/// Makes the headless platform this thread's, with the bundled fonts: Slint keeps a platform per thread, and the
/// test runner gives each test its own.
fn start() {
    thread_local! {
        static STARTED: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
    }
    if !STARTED.replace(true) {
        slint::platform::set_platform(Box::new(Headless)).unwrap();
        crate::fonts::install();
    }
}

/// A model shown in the headless window, and what the window said that the model has not taken yet.
pub struct Drawn {
    /// The model, as the host's loop holds it.
    pub window: Window,
    /// What shows it.
    pub shown: crate::Shown,
    size: PhysicalSize,
    /// The frame's size in the pixels it is drawn in: `size` at the window's scale.
    drawn: PhysicalSize,
    /// Pixels a logical pixel is drawn as.
    scale: f32,
    adapter: Rc<MinimalSoftwareWindow>,
    out: Rc<MinimalSoftwareWindow>,
    said: Rc<RefCell<Vec<WindowMessage>>>,
}

impl Drawn {
    /// `window` shown in `scheme` at the default zoom, with motion reduced so a frame is still,
    /// in a window of `size` logical pixels at a scale of one.
    pub fn new(window: Window, scheme: Scheme, size: PhysicalSize) -> Drawn {
        Drawn::scaled(window, scheme, size, 1.0)
    }

    /// [`Drawn::new`] on a monitor that draws a logical pixel as `scale` of its own.
    pub fn scaled(mut window: Window, scheme: Scheme, size: PhysicalSize, scale: f32) -> Drawn {
        start();
        WINDOWS.with(|all| all.borrow_mut().clear());
        let said = Rc::new(RefCell::new(Vec::new()));
        let heard = said.clone();
        let send: crate::Send = Rc::new(move |message| heard.borrow_mut().push(message));
        let shown = crate::Shown::new(&send).unwrap();
        let (adapter, out) = WINDOWS.with(|all| (all.borrow()[0].clone(), all.borrow()[1].clone()));
        let drawn = size.to_logical(1.0).to_physical(scale);
        adapter.dispatch_event(slint::platform::WindowEvent::ScaleFactorChanged { scale_factor: scale });
        adapter.set_size(drawn);
        shown.look(Look { scheme, zoom: Zoom::DEFAULT, motion: MotionPreference::Reduced });
        window.set_room(shown.room());
        // Up before what it shows, as a host's window is: what opens with the state is placed in a laid-out window.
        shown.component().show().unwrap();
        shown.show(&window);
        Drawn { window, shown, size, drawn, scale, adapter, out, said }
    }

    /// The window's size, in logical pixels.
    pub fn size(&self) -> PhysicalSize {
        self.size
    }

    /// What the window said since it was last asked or settled, which the model is not given, but for the room the
    /// channel list reports each time it is laid out again: what a person presses is not that.
    pub fn said(&self) -> Vec<WindowMessage> {
        let said: Vec<_> = self.said.borrow_mut().drain(..).collect();
        said.into_iter().filter(|message| !matches!(message, WindowMessage::PaneScrolled { .. })).collect()
    }

    /// One frame: timers run, the window laid out and drawn.
    pub fn draw(&self) -> Vec<Rgb8Pixel> {
        render(&self.adapter, self.drawn)
    }

    /// Whether the window is at rest: with its timers run it has nothing to draw and nothing to say, and no animation
    /// or timer of no delay waits on the next turn, so a host's loop would sleep.
    pub fn rests(&self) -> bool {
        slint::platform::update_timers_and_animations();
        let mut pixels = vec![Rgb8Pixel::default(); (self.drawn.width * self.drawn.height) as usize];
        let drew = self.adapter.draw_if_needed(|renderer| {
            renderer.render(&mut pixels, self.drawn.width as usize);
        });
        !drew
            && self.said.borrow().is_empty()
            && slint::platform::duration_until_next_timer_update() != Some(std::time::Duration::ZERO)
            && !self.shown.component().window().has_active_animations()
    }

    /// The one element the window shows that `part` names; the test fails naming how many there were otherwise.
    pub fn found(&self, part: &Part<'_>) -> Found {
        resolve(self, part).unwrap_or_else(|why| panic!("{why}"))
    }

    /// The window as it stands now cut to `area` grown by `margin` logical pixels on each side, inside the window, in
    /// the pixels it is drawn in: one part of a screen as a frame, with where it was cut.
    #[expect(clippy::cast_possible_truncation, clippy::cast_sign_loss, reason = "a point inside the window")]
    pub fn crop(&self, area: &Found, margin: f32) -> crate::refs::Frame {
        let edge = |logical: f32, most: u32| ((logical * self.scale).round().max(0.0) as u32).min(most);
        let (width, height) = (self.drawn.width, self.drawn.height);
        let (left, top) = (edge(area.at.x - margin, width), edge(area.at.y - margin, height));
        let right = edge(area.at.x + area.size.width + margin, width);
        let bottom = edge(area.at.y + area.size.height + margin, height);
        let pixels = self.draw();
        let rows = (top..bottom).flat_map(|y| {
            let start = (y * width) as usize;
            pixels[start + left as usize..start + right as usize].to_vec()
        });
        crate::refs::Frame {
            size: PhysicalSize::new(right - left, bottom - top),
            pixels: rows.collect(),
            at: Some((left, top)),
        }
    }

    /// Fails unless `part` of the window as it stands now, with [`design::REF_MARGIN`] round it, is the reference image
    /// `name` ([`crate::refs::assert`]); a part the window does not wholly show fails too.
    pub fn matches_part(&self, part: &Part<'_>, name: &str) {
        let found = resolve(self, part).unwrap_or_else(|why| panic!("{name}: {why}"));
        let (width, height) = (self.drawn.width as f32 / self.scale, self.drawn.height as f32 / self.scale);
        let shown = found.at.x >= -0.5
            && found.at.y >= -0.5
            && found.at.x + found.size.width <= width + 0.5
            && found.at.y + found.size.height <= height + 0.5;
        assert!(shown, "{name}: the part at {:?}, {:?} runs past the window's {width}x{height}", found.at, found.size);
        crate::refs::assert(name, &self.part_frame(part, &found));
    }

    /// The frame `part` is checked as: a layer cut to its own bounds and its shadow ([`design::LAYER_MARGIN`]) with no
    /// place, any other part with [`design::REF_MARGIN`] round it and where it was cut.
    pub fn part_frame(&self, part: &Part<'_>, found: &Found) -> crate::refs::Frame {
        if matches!(part, Part::Layer(_)) {
            let mut frame = self.crop(found, design::LAYER_MARGIN);
            frame.at = None;
            frame
        } else {
            self.crop(found, design::REF_MARGIN)
        }
    }

    /// The frame of `part` as it stands now, as a reference image would be checked.
    pub fn frame_of(&self, part: &Part<'_>) -> crate::refs::Frame {
        let found = self.found(part);
        self.part_frame(part, &found)
    }

    /// Fails unless the whole window as it stands now is the reference image `name` ([`crate::refs::assert`]).
    pub fn matches_window(&self, name: &str) {
        crate::refs::assert(name, &crate::refs::Frame::new(self.drawn, self.draw()));
    }

    /// One frame of a watched screen's own window, shown at `size`.
    pub fn draw_pop_out(&self, size: PhysicalSize) -> Vec<Rgb8Pixel> {
        self.out.set_size(size);
        self.shown.pop_out().show().unwrap();
        render(&self.out, size)
    }

    /// Draws, hands the model what the window said and shows it again, as the host's loop does, until the window
    /// says nothing more and no timer is due; the last frame.
    pub fn settle(&mut self, at: impl Fn() -> Moment) -> Vec<Rgb8Pixel> {
        // As a host does before each turn: a window resized since is told its room, which may change its shape.
        self.window.set_room(self.shown.room());
        self.shown.show(&self.window);
        for _ in 0..SETTLE_MOST {
            let pixels = self.draw();
            let said: Vec<_> = self.said.borrow_mut().drain(..).collect();
            if said.is_empty() {
                // A timer of no delay is the window waiting a turn of the loop, as a popup waits to be placed.
                if slint::platform::duration_until_next_timer_update() != Some(std::time::Duration::ZERO) {
                    return pixels;
                }
                continue;
            }
            for message in said {
                self.window.set_room(self.shown.room());
                self.window.update(message, at());
            }
            self.shown.show(&self.window);
        }
        panic!("the window kept talking after {SETTLE_MOST} frames");
    }
}

impl Drop for Drawn {
    // The platform holds a shown window until it is hidden: hidden, it goes with this.
    fn drop(&mut self) {
        self.shown.component().hide().unwrap();
        self.shown.pop_out().hide().unwrap();
    }
}

/// A frame of `adapter` at `size`: timers run, the window laid out and drawn.
fn render(adapter: &MinimalSoftwareWindow, size: PhysicalSize) -> Vec<Rgb8Pixel> {
    let mut pixels = vec![Rgb8Pixel::default(); (size.width * size.height) as usize];
    slint::platform::update_timers_and_animations();
    adapter.request_redraw();
    adapter.draw_if_needed(|renderer| {
        renderer.render(&mut pixels, size.width as usize);
    });
    pixels
}

/// A control the window shows: the element, and where its box is in the window.
pub struct Found {
    /// What Slint's testing backend reads and acts on.
    pub element: ElementHandle,
    /// The middle of its box, in the window (a popup's elements where the popup shows them).
    pub centre: LogicalPosition,
    /// Its box's top left, in the window.
    pub at: LogicalPosition,
    /// Its box's size.
    pub size: LogicalSize,
}

impl Found {
    /// The box that holds every one of `parts`, with the first of them as its element; none for no part.
    pub fn span(parts: &[Found]) -> Option<Found> {
        let first = parts.first()?;
        let (mut left, mut top, mut right, mut bottom) = (f32::MAX, f32::MAX, f32::MIN, f32::MIN);
        for part in parts {
            left = left.min(part.at.x);
            top = top.min(part.at.y);
            right = right.max(part.at.x + part.size.width);
            bottom = bottom.max(part.at.y + part.size.height);
        }
        let (width, height) = (right - left, bottom - top);
        Some(Found {
            element: first.element.clone(),
            centre: LogicalPosition::new(left + width / 2.0, top + height / 2.0),
            at: LogicalPosition::new(left, top),
            size: LogicalSize::new(width, height),
        })
    }

    /// Whether its box is within the box of `area`, to half a pixel.
    pub fn inside(&self, area: &Found) -> bool {
        self.at.x >= area.at.x - 0.5
            && self.at.y >= area.at.y - 0.5
            && self.at.x + self.size.width <= area.at.x + area.size.width + 0.5
            && self.at.y + self.size.height <= area.at.y + area.size.height + 0.5
    }
}

/// Every element of the main window that shows, with its box in the window, a popup's included: one with no size or
/// outside the window is not shown.
pub fn shown_elements(drawn: &Drawn) -> Vec<Found> {
    let size = LogicalSize::new(drawn.size().width as f32, drawn.size().height as f32);
    laid(drawn.shown.component())
        .into_iter()
        .filter_map(|(element, corner)| {
            let (place, extent) = (element.absolute_position(), element.size());
            let (x, y) = corner.unwrap_or_default();
            let at = LogicalPosition::new(x + place.x, y + place.y);
            let inside = extent.width > 0.0
                && extent.height > 0.0
                && at.x < size.width
                && at.y < size.height
                && at.x + extent.width > 0.0
                && at.y + extent.height > 0.0;
            inside.then(|| Found {
                element,
                centre: LogicalPosition::new(at.x + extent.width / 2.0, at.y + extent.height / 2.0),
                at,
                size: extent,
            })
        })
        .collect()
}

/// The part of a window a reference image checks: the box of what it names, which the picture is cut to.
pub enum Part<'a> {
    /// The one element that is, or inherits, the component of this name.
    Component(&'a str),
    /// The one element of this role named this.
    Control(AccessibleRole, &'a str),
    /// The box that holds both parts.
    Span(Box<Part<'a>>, Box<Part<'a>>),
    /// A layer over the window (a dialog, menu, popover or sheet): cut to its own bounds, with no place in the window.
    Layer(Box<Part<'a>>),
}

impl<'a> Part<'a> {
    /// The one element that is, or inherits, the component `name`.
    pub fn component(name: &'a str) -> Part<'a> {
        Part::Component(name)
    }

    /// The one element of `role` named `label`.
    pub fn control(role: AccessibleRole, label: &'a str) -> Part<'a> {
        Part::Control(role, label)
    }

    /// The box that holds this part and `other`.
    pub fn span(self, other: Part<'a>) -> Part<'a> {
        Part::Span(Box::new(self), Box::new(other))
    }

    /// This part as a layer over the window: its picture is cut to its own bounds and keeps no place, so a change
    /// to the window behind it redraws nothing.
    pub fn layered(self) -> Part<'a> {
        Part::Layer(Box::new(self))
    }
}

/// The box `part` names in `drawn`'s window; the words of a failure when there is not exactly one element for it.
fn resolve(drawn: &Drawn, part: &Part<'_>) -> Result<Found, String> {
    let one = |mut found: Vec<Found>, what: String| match found.len() {
        1 => Ok(found.remove(0)),
        more => Err(format!(
            "{more} elements for {what}, at {:?}",
            found.iter().map(|one| (one.at, one.size)).collect::<Vec<_>>()
        )),
    };
    match part {
        Part::Component(name) => {
            let (found, others): (Vec<Found>, Vec<Found>) =
                shown_elements(drawn).into_iter().partition(|found| is_a(&found.element, name));
            if found.is_empty() {
                let mut named: Vec<String> =
                    others.iter().filter_map(|found| found.element.type_name()).map(String::from).collect();
                named.sort();
                named.dedup();
                return Err(format!("no element is a {name}; the shown components are {named:?}"));
            }
            one(found, (*name).to_owned())
        }
        Part::Control(role, label) => {
            let found = shown_elements(drawn).into_iter().filter(|found| {
                found.element.accessible_role() == Some(*role)
                    && found.element.accessible_label().is_some_and(|own| own == *label)
            });
            one(found.collect(), format!("{role:?} named {label:?}"))
        }
        Part::Layer(inner) => resolve(drawn, inner),
        Part::Span(left, right) => {
            let both = [resolve(drawn, left)?, resolve(drawn, right)?];
            Found::span(&both).ok_or_else(|| "no box".to_owned())
        }
    }
}

/// Frames a window is given to stop telling the model about itself.
const SETTLE_MOST: usize = 20;

/// Writes `pixels`, a frame of `size`, as a PNG at `path`.
pub fn write(path: &Path, pixels: &[Rgb8Pixel], size: PhysicalSize) {
    write_noted(path, pixels, size, None);
}

/// [`write`], with `note`'s text under its keyword in the PNG's text chunk.
pub(crate) fn write_noted(path: &Path, pixels: &[Rgb8Pixel], size: PhysicalSize, note: Option<(&str, String)>) {
    let bytes: Vec<u8> = pixels.iter().flat_map(|pixel| [pixel.r, pixel.g, pixel.b]).collect();
    let file = File::create(path).unwrap_or_else(|why| panic!("{}: {why}", path.display()));
    let mut encoder = png::Encoder::new(BufWriter::new(file), size.width, size.height);
    encoder.set_color(png::ColorType::Rgb);
    encoder.set_depth(png::BitDepth::Eight);
    if let Some((keyword, text)) = note {
        encoder.add_text_chunk(keyword.to_owned(), text).unwrap();
    }
    encoder.write_header().unwrap().write_image_data(&bytes).unwrap();
}

/// Whether `element` is, or inherits, the component `name`.
pub fn is_a(element: &ElementHandle, name: &str) -> bool {
    element.type_name().is_some_and(|own| own == name)
        || element.bases().is_some_and(|mut bases| bases.any(|base| base == name))
}

/// An open popup an element shows in.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Popup {
    /// Its corner in the window.
    pub corner: (f32, f32),
    /// How many popups open now were opened before it.
    pub opened: usize,
}

/// Every element of `component`'s window that Slint's testing backend visits, in its order, each with the window's
/// corner of the open popup it shows in; none for one in the window itself.
pub fn laid(component: &impl ComponentHandle) -> Vec<(ElementHandle, Option<(f32, f32)>)> {
    laid_in_popups(component).into_iter().map(|(element, popup)| (element, popup.map(|popup| popup.corner))).collect()
}

/// Every element as [`laid`] gives them, each with the open popup it shows in; none for one in the window itself.
pub fn laid_in_popups(component: &impl ComponentHandle) -> Vec<(ElementHandle, Option<Popup>)> {
    let (elements, items) = walked(component);
    elements.into_iter().zip(items.into_iter().map(|(_, popup)| popup)).collect()
}

/// The element that has the keyboard focus in `component`'s window, the first of those its item holds.
pub fn focused(component: &impl ComponentHandle) -> Option<ElementHandle> {
    let focus = WindowInner::from_pub(component.window()).focus_item.borrow().upgrade()?;
    let (elements, items) = walked(component);
    let at = items.iter().position(|(item, _)| *item == focus)?;
    elements.into_iter().nth(at)
}

/// The name a screen reader is told of what holds the focus in `component`'s window, as Slint's accessibility
/// bridge finds it: the focused item's nearest accessible one, or the descendant its `accessible-delegate-focus` names.
pub fn announced(component: &impl ComponentHandle) -> Option<slint::SharedString> {
    use i_slint_core::accessibility::{
        AccessibleStringProperty, accessible_descendents, accessible_focus_delegate_position, nearest_accessible_item,
    };
    let focus = WindowInner::from_pub(component.window()).focus_item.borrow().upgrade()?;
    let parent = nearest_accessible_item(focus);
    let item = accessible_focus_delegate_position(&parent)
        .and_then(|position| accessible_descendents(&parent).nth(position))
        .unwrap_or(parent);
    item.accessible_string_property(AccessibleStringProperty::Label)
}

/// What a screen reader is given as the text of the field named `label`, as Slint's accessibility bridge finds it:
/// whether the text input it exposes is a password's, and that input's text as it is read, a password's masked.
/// None when no field of that name exposes a text input.
pub fn read_text(component: &impl ComponentHandle, label: &str) -> Option<(bool, String)> {
    use i_slint_core::accessibility::{AccessibleStringProperty, find_exposed_text_input};
    use i_slint_core::item_rendering::{PlainOrStyledText, RenderString};
    let (_, items) = walked(component);
    items.iter().find_map(|(item, _)| {
        if item.accessible_string_property(AccessibleStringProperty::Label)? != label {
            return None;
        }
        let (_, input) = find_exposed_text_input(item)?;
        let input = input.as_pin_ref();
        let PlainOrStyledText::Plain(text) = RenderString::text(input) else { return None };
        Some((input.is_password(), text.to_string()))
    })
}

/// An item, and the open popup it shows in; none for one in the window itself.
type Placed = (ItemRc, Option<Popup>);

/// The elements the testing backend visits, and beside each the item it is of and its popup.
fn walked(component: &impl ComponentHandle) -> (Vec<ElementHandle>, Vec<Placed>) {
    let mut elements = Vec::new();
    component.root_element().visit_descendants(|element| {
        elements.push(element);
        ControlFlow::<()>::Continue(())
    });
    let popups: Vec<_> = WindowInner::from_pub(component.window())
        .active_popups()
        .iter()
        .enumerate()
        .filter_map(|(opened, popup)| {
            let PopupWindowLocation::ChildWindow(at) = popup.location else { return None };
            Some((popup.parent_item.upgrade()?, popup.component.clone(), Popup { corner: (at.x, at.y), opened }))
        })
        .collect();
    let mut items = Vec::with_capacity(elements.len());
    items_under(&ItemRc::new_root(component.item_tree()), &popups, None, &mut items);
    assert_eq!(items.len(), elements.len(), "the walk visits what the testing backend visits");
    (elements, items)
}

/// The item of every element under `root`, with its popup, pushed in the order the testing backend visits
/// them: an item's open popups first, then its own elements, skipping an item clipped out of sight as it does.
fn items_under(root: &ItemRc, popups: &[(ItemRc, ItemTreeRc, Popup)], popup: Option<Popup>, out: &mut Vec<Placed>) {
    let attached = |item: &ItemRc, out: &mut Vec<Placed>| {
        for (parent, tree, open) in popups {
            if parent == item {
                items_under(&ItemRc::new_root(tree.clone()), popups, Some(*open), out);
            }
        }
    };
    attached(root, out);
    root.visit_descendants(|item| {
        if item.is_visible() {
            attached(item, out);
            out.extend(std::iter::repeat_n((item.clone(), popup), item.element_count().unwrap_or_default()));
        }
        ControlFlow::<()>::Continue(())
    });
}

/// A mouse wheel turned by `delta_y` logical pixels with the pointer at `at`, as the system hands a notch to the
/// window: in the middle of a gesture, so a list scrolls by its own animation rather than at once.
pub fn wheeled(component: &impl ComponentHandle, at: slint::LogicalPosition, delta_y: f32) {
    let wheel = i_slint_core::input::BackendMouseEvent::Wheel {
        position: i_slint_core::lengths::LogicalPoint::new(at.x, at.y),
        delta_x: 0.0,
        delta_y,
        phase: i_slint_core::input::TouchPhase::Moved,
    };
    component.window().dispatch_event(slint::platform::WindowEvent::internal(wheel));
}

/// The least size `component`'s window lays out to, in logical pixels: what a host's windowing system is given as the
/// window's minimum.
pub fn least(component: &impl ComponentHandle) -> (f32, f32) {
    let tree = WindowInner::from_pub(component.window()).component();
    let tree = ItemTreeRc::borrow_pin(&tree);
    let along = |orientation| tree.as_ref().layout_info(orientation).min;
    (along(i_slint_core::layout::Orientation::Horizontal), along(i_slint_core::layout::Orientation::Vertical))
}

/// `text` an input method is composing in the field that has the keyboard, the part `marked` of it selected, as the
/// system hands it to the window before it is committed.
pub fn composing(component: &impl ComponentHandle, text: &str, marked: Option<std::ops::Range<i32>>) {
    let event = i_slint_core::input::InternalKeyEvent {
        event_type: i_slint_core::input::KeyEventType::UpdateComposition,
        preedit_text: text.into(),
        preedit_selection: marked,
        ..Default::default()
    };
    component
        .window()
        .dispatch_event(slint::platform::WindowEvent::internal(i_slint_core::platform::InternalEvent::Key(event)));
}
