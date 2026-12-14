//! A watched screen's own window beside the main one: no frame, above the other windows where the system lets a
//! program ask (Windows, X11; Wayland lets it not), a quarter of the display it opens on.

use app::Run;
use slint::ComponentHandle;
use slint::winit_030::WinitWindowAccessor;

/// Shows the screen's own window titled `title`, or hides it for none; false where it could not be shown. It opens at
/// its size on the display the main window is on, and keeps the size the person gave it while it stays out.
pub(crate) fn follow(run: &Run, title: Option<&str>) -> bool {
    let out = run.pop_out();
    let Some(title) = title else {
        if out.hide().is_err() {
            report::note!(warn, "the screen's own window could not be hidden");
        }
        return true;
    };
    out.set_named(title.into());
    if !out.window().is_visible() {
        let display = run
            .window()
            .with_winit_window(|window| {
                window.current_monitor().map(|monitor| monitor.size().to_logical::<f32>(monitor.scale_factor()).width)
            })
            .flatten()
            .unwrap_or_default();
        let (width, height) = design::pop_out_size(display);
        out.window().set_size(slint::LogicalSize::new(width, height));
    }
    out.show().is_ok()
}
