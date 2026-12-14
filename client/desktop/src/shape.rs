//! How the main window stands: the shape kept between runs and given back to the next, and whether it covers its
//! monitor.

use slint::winit_030::winit;

/// A window's place and size, or a monitor's, in physical pixels.
pub(crate) type Placed = (winit::dpi::PhysicalPosition<i32>, winit::dpi::PhysicalSize<u32>);

/// Whether a window whose outer frame is `outer` covers the whole of `monitor`: the same place and the same size.
/// Where winit reports the state last asked for, this tells a window the window manager gave back from one it did not.
pub(crate) fn covers(outer: Placed, monitor: Placed) -> bool {
    outer == monitor
}

/// Whether `window` is over the whole of its monitor: winit says it is, and its frame is the monitor's. On Windows and
/// X11 winit says only what was last asked for, so a window manager that gave the window back is seen by its size.
pub(crate) fn over_monitor(window: &winit::window::Window) -> bool {
    let Some(monitor) = window.current_monitor() else { return false };
    let outer = window.outer_position().ok().map(|at| (at, window.outer_size()));
    window.fullscreen().is_some() && outer.is_none_or(|outer| covers(outer, (monitor.position(), monitor.size())))
}

/// How the main window stands, which the next run and the window shown from the tray again take on: the size and
/// place it has when neither maximized nor over the whole monitor, so it can be given back from either.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Shape {
    /// Logical, since a new window learns its monitor's scale only once it is shown.
    pub(crate) size: winit::dpi::LogicalSize<f64>,
    /// None where the system places windows itself, as Wayland does.
    pub(crate) position: Option<winit::dpi::PhysicalPosition<i32>>,
    pub(crate) maximized: bool,
}

impl Shape {
    /// The shape `window` has now.
    pub(crate) fn of(window: &winit::window::Window) -> Self {
        Self {
            size: window.inner_size().to_logical(window.scale_factor()),
            position: window.outer_position().ok(),
            maximized: window.is_maximized(),
        }
    }

    /// The window was made `size` at `scale_factor`, kept unless it is maximized or over the whole monitor (`normal`
    /// false), whose size is the monitor's.
    pub(crate) fn resized(&mut self, size: winit::dpi::PhysicalSize<u32>, scale_factor: f64, normal: bool) {
        if normal {
            self.size = size.to_logical(scale_factor);
        }
    }

    /// The window was moved to `position`, kept as [`Shape::resized`] keeps a size.
    pub(crate) fn moved(&mut self, position: winit::dpi::PhysicalPosition<i32>, normal: bool) {
        if normal {
            self.position = Some(position);
        }
    }

    /// The shape kept for the next run, on the monitor `window` stands on.
    fn kept(self, window: &winit::window::Window) -> platform::window::Placement {
        platform::window::Placement {
            width: self.size.width,
            height: self.size.height,
            at: self.position.map(|position| (position.x, position.y)),
            maximized: self.maximized,
            monitor: window.current_monitor().as_ref().map(monitor),
        }
    }

    /// Gives `window`, not made on the display yet, this shape to be made at.
    pub(crate) fn give(self, window: &slint::Window) {
        window.set_size(slint::LogicalSize::new(narrow(self.size.width), narrow(self.size.height)));
        if let Some(position) = self.position {
            window.set_position(slint::PhysicalPosition::new(position.x, position.y));
        }
        window.set_maximized(self.maximized);
    }
}

/// A window's side as Slint takes it.
#[expect(clippy::cast_possible_truncation, reason = "a window's side in logical pixels is far within f32's range")]
fn narrow(side: f64) -> f32 {
    side as f32
}

impl From<platform::window::Placement> for Shape {
    fn from(placement: platform::window::Placement) -> Self {
        Self {
            size: winit::dpi::LogicalSize::new(placement.width, placement.height),
            position: placement.at.map(|(x, y)| winit::dpi::PhysicalPosition::new(x, y)),
            maximized: placement.maximized,
        }
    }
}

/// A monitor as `platform::window` keeps it.
fn monitor(handle: &winit::monitor::MonitorHandle) -> platform::window::Monitor {
    let (at, size) = (handle.position(), handle.size());
    platform::window::Monitor { x: at.x, y: at.y, width: size.width, height: size.height, scale: handle.scale_factor() }
}

/// The shape the last run's window went at, fitted to the monitors there now; none before a first run ends, or where
/// the person chose not to have it remembered.
pub(crate) fn last_shape(
    platform: &platform::Platform,
    event_loop: &winit::event_loop::ActiveEventLoop,
) -> Option<Shape> {
    if !platform::startup::remembers_window(platform) {
        return None;
    }
    let monitors: Vec<_> = event_loop.available_monitors().map(|handle| monitor(&handle)).collect();
    platform::window::placement(platform, &monitors).map(Shape::from)
}

/// Keeps the main window's `shape` for the next run unless the person chose not to; a failure only costs the next run its place.
pub(crate) fn keep_shape(platform: &platform::Platform, shape: Shape, window: &winit::window::Window) {
    if !platform::startup::remembers_window(platform) {
        return;
    }
    if platform::window::keep(platform, shape.kept(window)).is_err() {
        report::note!(warn, "the window's place could not be kept for the next run");
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use winit::dpi::{LogicalSize, PhysicalPosition, PhysicalSize};

    #[test]
    fn a_window_covers_a_monitor_only_in_its_place_and_at_its_size() {
        let monitor = (PhysicalPosition::new(1920, 0), PhysicalSize::new(2560, 1440));
        assert!(covers(monitor, monitor));
        assert!(!covers((PhysicalPosition::new(1920, 0), PhysicalSize::new(1280, 800)), monitor), "a smaller window");
        assert!(!covers((PhysicalPosition::new(0, 0), PhysicalSize::new(2560, 1440)), monitor), "on another monitor");
        assert!(!covers((PhysicalPosition::new(1930, 10), PhysicalSize::new(2560, 1440)), monitor), "moved");
    }

    #[test]
    fn a_window_shown_again_opens_at_the_shape_it_had_before_it_was_maximized() {
        let (size, at) = (LogicalSize::new(1000.0, 600.0), PhysicalPosition::new(40, 30));
        let mut shape = Shape { size, position: Some(at), maximized: false };
        shape.resized(PhysicalSize::new(3840, 2052), 1.5, false);
        shape.moved(PhysicalPosition::new(0, 0), false);
        assert_eq!(shape, Shape { size, position: Some(at), maximized: false }, "maximized, the shape is kept");
        shape.resized(PhysicalSize::new(1800, 1200), 1.5, true);
        shape.moved(PhysicalPosition::new(90, 60), true);
        let (size, at) = (LogicalSize::new(1200.0, 800.0), PhysicalPosition::new(90, 60));
        assert_eq!(shape, Shape { size, position: Some(at), maximized: false });
        let placement = platform::window::Placement {
            width: 1200.0,
            height: 800.0,
            at: Some((90, 60)),
            maximized: true,
            monitor: None,
        };
        assert_eq!(Shape::from(placement), Shape { maximized: true, ..shape }, "the next run opens as it was kept");
    }
}
