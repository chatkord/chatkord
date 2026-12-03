//! The window drawn by the software renderer into memory, with the model behind it the host's loop would run: how the
//! tests and the design check draw a state.
#![expect(clippy::unwrap_used, clippy::panic, reason = "a harness: a failed step ends the run with its message")]

use crate::theme::Look;
use design::{MotionPreference, Scheme, Zoom};
use i_slint_backend_testing::{ElementHandle, ElementRoot};
use i_slint_core::item_tree::{ItemRc, ItemTreeRc};
use i_slint_core::window::{PopupWindowLocation, WindowInner};
use screens::{Moment, Window, WindowMessage};
use slint::platform::software_renderer::{MinimalSoftwareWindow, RepaintBufferType};
use slint::platform::{Clipboard, Platform, WindowAdapter};
use slint::{ComponentHandle, PhysicalSize, PlatformError, Rgb8Pixel};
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
        Drawn { window, shown, size, drawn, adapter, out, said }
    }

    /// The window's size, in logical pixels.
    pub fn size(&self) -> PhysicalSize {
        self.size
    }

    /// What the window said since it was last asked or settled, which the model is not given.
    pub fn said(&self) -> Vec<WindowMessage> {
        self.said.borrow_mut().drain(..).collect()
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

    /// Fails unless the window as it stands now is the reference image `name` ([`crate::refs::assert`]).
    pub fn matches(&self, name: &str) {
        crate::refs::assert(name, &crate::refs::Frame { size: self.size, pixels: self.draw() });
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

/// Frames a window is given to stop telling the model about itself.
const SETTLE_MOST: usize = 20;

/// Writes `pixels`, a frame of `size`, as a PNG at `path`.
pub fn write(path: &Path, pixels: &[Rgb8Pixel], size: PhysicalSize) {
    let bytes: Vec<u8> = pixels.iter().flat_map(|pixel| [pixel.r, pixel.g, pixel.b]).collect();
    let mut encoder = png::Encoder::new(BufWriter::new(File::create(path).unwrap()), size.width, size.height);
    encoder.set_color(png::ColorType::Rgb);
    encoder.set_depth(png::BitDepth::Eight);
    encoder.write_header().unwrap().write_image_data(&bytes).unwrap();
}

/// Whether `element` is, or inherits, the component `name`.
pub fn is_a(element: &ElementHandle, name: &str) -> bool {
    element.type_name().is_some_and(|own| own == name)
        || element.bases().is_some_and(|mut bases| bases.any(|base| base == name))
}

/// Every element of `component`'s window that Slint's testing backend visits, in its order, each with the window's
/// corner of the open popup it shows in; none for one in the window itself.
pub fn laid(component: &impl ComponentHandle) -> Vec<(ElementHandle, Option<(f32, f32)>)> {
    let (elements, items) = walked(component);
    elements.into_iter().zip(items.into_iter().map(|(_, corner)| corner)).collect()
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

/// An item, and the window's corner of the open popup it shows in; none for one in the window itself.
type Placed = (ItemRc, Option<(f32, f32)>);

/// The elements the testing backend visits, and beside each the item it is of and its popup's corner.
fn walked(component: &impl ComponentHandle) -> (Vec<ElementHandle>, Vec<Placed>) {
    let mut elements = Vec::new();
    component.root_element().visit_descendants(|element| {
        elements.push(element);
        ControlFlow::<()>::Continue(())
    });
    let popups: Vec<_> = WindowInner::from_pub(component.window())
        .active_popups()
        .iter()
        .filter_map(|popup| {
            let PopupWindowLocation::ChildWindow(at) = popup.location else { return None };
            Some((popup.parent_item.upgrade()?, popup.component.clone(), (at.x, at.y)))
        })
        .collect();
    let mut items = Vec::with_capacity(elements.len());
    items_under(&ItemRc::new_root(component.item_tree()), &popups, None, &mut items);
    assert_eq!(items.len(), elements.len(), "the walk visits what the testing backend visits");
    (elements, items)
}

/// The item of every element under `root`, with its popup's corner, pushed in the order the testing backend visits
/// them: an item's open popups first, then its own elements, skipping an item clipped out of sight as it does.
fn items_under(
    root: &ItemRc,
    popups: &[(ItemRc, ItemTreeRc, (f32, f32))],
    corner: Option<(f32, f32)>,
    out: &mut Vec<Placed>,
) {
    let attached = |item: &ItemRc, out: &mut Vec<Placed>| {
        for (parent, popup, at) in popups {
            if parent == item {
                items_under(&ItemRc::new_root(popup.clone()), popups, Some(*at), out);
            }
        }
    };
    attached(root, out);
    root.visit_descendants(|item| {
        if item.is_visible() {
            attached(item, out);
            out.extend(std::iter::repeat_n((item.clone(), corner), item.element_count().unwrap_or_default()));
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
