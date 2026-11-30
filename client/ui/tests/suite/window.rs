//! The windows themselves: the least size each lays out to, which the host's windowing system holds them to, from the
//! design's scale and grown with the zoom; the system's own scale is Slint's and multiplies it.

use design::{POP_OUT_LEAST, WINDOW_LEAST, Zoom};
use slint::ComponentHandle;
use slint::platform::WindowEvent;
use ui::headless::least;

use crate::common::shown;
use crate::fixtures::launched;

#[test]
fn each_window_has_its_least_from_the_design_and_it_grows_with_the_zoom() {
    let drawn = shown(launched(0));
    assert_eq!(least(drawn.shown.component()), WINDOW_LEAST);
    assert_eq!(least(drawn.shown.pop_out()), POP_OUT_LEAST, "a screen's own window may be smaller");
    let zoom = Zoom::of_percent(200).unwrap();
    drawn.shown.look(ui::theme::Look {
        scheme: design::Scheme::Dark,
        accent: design::Accent::DEFAULT,
        contrast: design::Contrast::Standard,
        zoom,
        motion: design::MotionPreference::Reduced,
    });
    let grown = |(width, height): (f32, f32)| (width * zoom.factor(), height * zoom.factor());
    assert_eq!(least(drawn.shown.component()), grown(WINDOW_LEAST));
    assert_eq!(least(drawn.shown.pop_out()), grown(POP_OUT_LEAST));
    let window = drawn.shown.component().window();
    window.dispatch_event(WindowEvent::ScaleFactorChanged { scale_factor: 1.6 });
    assert_eq!(least(drawn.shown.component()), grown(WINDOW_LEAST), "a move to another monitor keeps the zoom");
    assert_eq!(drawn.shown.component().global::<ui::Zoom<'_>>().get_factor(), zoom.factor());
}
