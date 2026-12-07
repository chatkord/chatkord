//! The window as the core is told it: its room, what a person points with, and the shape decided from them, Fluxer's
//! desktop or mobile, from which every region, overlay and press is decided.

use std::time::Duration;

use design::{
    LONG_PRESS_CLICK_IGNORED, LONG_PRESS_HOLD, LONG_PRESS_LIT, LONG_PRESS_SLOP, OVERLAY_EDGE_4, OVERLAY_EDGE_8,
    OVERLAY_EDGE_12, OVERLAY_EDGE_16, OVERLAY_EDGE_BELOW_4, OVERLAY_EDGE_BELOW_8, OVERLAY_EDGE_BELOW_12,
};

use crate::frame::Room;

/// The window width a desktop-shaped window turns mobile below, as Fluxer's.
pub const MOBILE_BELOW: f32 = 640.0;

/// The window width a mobile-shaped window turns desktop again from, as Fluxer's: between the two it keeps its shape.
pub const DESKTOP_FROM: f32 = 768.0;

/// What a person mainly points with on this device, as the system says.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Input {
    /// A mouse or touchpad: hover, a secondary click.
    #[default]
    Pointer,
    /// A finger: no hover; a long press in place of a secondary click.
    Touch,
}

/// The shape every region is decided at.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Shape {
    /// Fluxer's desktop: the regions side by side, overlays hung at what opened them.
    #[default]
    Desktop,
    /// Fluxer's mobile: one screen at a time, overlays as sheets from the bottom.
    Mobile,
}

impl Shape {
    /// The shape after a window `width` wide with `input`, from this one: touch is always mobile; a desktop window
    /// turns mobile below [`MOBILE_BELOW`] and a mobile one desktop from [`DESKTOP_FROM`], so a drag between the two
    /// never flips it.
    #[must_use]
    pub fn after(self, width: f32, input: Input) -> Shape {
        match (input, self) {
            (Input::Touch, _) => Shape::Mobile,
            (Input::Pointer, Shape::Desktop) if width < MOBILE_BELOW => Shape::Mobile,
            (Input::Pointer, Shape::Mobile) if width >= DESKTOP_FROM => Shape::Desktop,
            (Input::Pointer, kept) => kept,
        }
    }
}

/// The window as the core is told it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Viewport {
    /// The room the window gives its frame, in logical pixels after the zoom.
    pub room: Room,
    /// What a person points with.
    pub input: Input,
    /// The shape decided from the shape before, the room and the input.
    pub shape: Shape,
}

/// What kind of thing opens over the window.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Overlay {
    /// A list of actions on something: a server's, a channel's, a category's, a message's, a person's.
    Menu,
    /// Content about something, hung from it: a person's card, a picture's about.
    Popover,
    /// A grid to choose from: emoji, reactions.
    Picker,
    /// A question the window waits on: a confirmation, a form.
    Dialog,
}

/// How an overlay is drawn.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OverlayForm {
    /// Hung at what opened it, kept inside the window.
    Anchored,
    /// Up from the window's bottom edge, the window's width.
    Sheet,
    /// In the window's middle over a scrim, at its own width.
    Centred,
    /// In the window's middle over a scrim, at most `design::DIALOG_MOBILE_MOST` wide and kept
    /// `design::DIALOG_MOBILE_SIDE` from each side, its corners `design::DIALOG_MOBILE_RADIUS`: Fluxer's dialog on mobile.
    Narrow,
}

/// A long press as the front end measures it, Fluxer's.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LongPress {
    /// How long the finger rests before it is a long press.
    pub hold: Duration,
    /// How far it may move before the press is let go.
    pub slop: f32,
    /// How long it rests before its row shows pressed.
    pub lit: Duration,
    /// How long after a long press its release's click is ignored.
    pub click_ignored: Duration,
}

/// What a press held so far is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Held {
    /// Down, not yet shown.
    Pressed,
    /// Shown pressed, not yet long.
    Lit,
    /// Long: what it opens opens now.
    Long,
    /// Moved past the slop: a scroll or a drag, not a press.
    Cancelled,
}

impl LongPress {
    /// What a press held `held` long that has moved `moved` from where it went down is: moving past the slop
    /// cancels it whatever its time.
    #[must_use]
    pub fn held(&self, held: Duration, moved: f32) -> Held {
        if moved > self.slop {
            Held::Cancelled
        } else if held >= self.hold {
            Held::Long
        } else if held >= self.lit {
            Held::Lit
        } else {
            Held::Pressed
        }
    }

    /// Whether a click `since` after a long press fired is its release's, ignored.
    #[must_use]
    pub fn ignores_click(&self, since: Duration) -> bool {
        since < self.click_ignored
    }
}

impl Viewport {
    /// The viewport of a window with no shape before: mobile below [`MOBILE_BELOW`] or under touch, as Fluxer starts.
    #[must_use]
    pub fn first(room: Room, input: Input) -> Viewport {
        Viewport::after(Shape::Desktop, room, input)
    }

    /// The viewport of `room` and `input` for a window that was `last`.
    #[must_use]
    pub fn after(last: Shape, room: Room, input: Input) -> Viewport {
        Viewport { room, input, shape: last.after(room.width, input) }
    }

    /// How `overlay` is drawn at this shape: at the mobile shape a menu, popover or picker is a sheet; a dialog
    /// stays in the middle at both, narrowed at the mobile shape, as Fluxer's.
    #[must_use]
    pub fn overlay(&self, overlay: Overlay) -> OverlayForm {
        match (self.shape, overlay) {
            (Shape::Desktop, Overlay::Dialog) => OverlayForm::Centred,
            (Shape::Mobile, Overlay::Dialog) => OverlayForm::Narrow,
            (Shape::Desktop, Overlay::Menu | Overlay::Popover | Overlay::Picker) => OverlayForm::Anchored,
            (Shape::Mobile, Overlay::Menu | Overlay::Popover | Overlay::Picker) => OverlayForm::Sheet,
        }
    }

    /// How far an anchored overlay keeps from the window's edges, as Fluxer's adaptive padding: tighter in a small
    /// window, by the window's lesser side.
    #[must_use]
    pub fn overlay_edge(&self) -> f32 {
        let side = self.room.width.min(self.room.height);
        if side < OVERLAY_EDGE_BELOW_4 {
            OVERLAY_EDGE_4
        } else if side < OVERLAY_EDGE_BELOW_8 {
            OVERLAY_EDGE_8
        } else if side < OVERLAY_EDGE_BELOW_12 {
            OVERLAY_EDGE_12
        } else {
            OVERLAY_EDGE_16
        }
    }

    /// Whether resting the pointer on something opens what it shows on hover: only at the desktop shape.
    #[must_use]
    pub fn hover_opens(&self) -> bool {
        self.shape == Shape::Desktop
    }

    /// The long press, offered only to touch: a pointer has its secondary click.
    #[must_use]
    pub fn long_press(&self) -> Option<LongPress> {
        (self.input == Input::Touch).then_some(LongPress {
            hold: LONG_PRESS_HOLD,
            slop: LONG_PRESS_SLOP,
            lit: LONG_PRESS_LIT,
            click_ignored: LONG_PRESS_CLICK_IGNORED,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn room(width: f32) -> Room {
        Room { width, height: 800.0 }
    }

    fn ms(millis: u64) -> Duration {
        Duration::from_millis(millis)
    }

    #[test]
    fn a_released_desktop_window_at_its_least_is_never_mobile() {
        let (width, height) = design::DESKTOP_LEAST;
        for last in [Shape::Desktop, Shape::Mobile] {
            assert_eq!(Viewport::after(last, Room { width, height }, Input::Pointer).shape, Shape::Desktop);
        }
    }

    #[test]
    fn a_desktop_window_turns_mobile_below_640_and_a_mobile_one_desktop_only_from_768() {
        assert_eq!(Shape::Desktop.after(640.0, Input::Pointer), Shape::Desktop);
        assert_eq!(Shape::Desktop.after(639.9, Input::Pointer), Shape::Mobile);
        assert_eq!(Shape::Desktop.after(767.0, Input::Pointer), Shape::Desktop);
        assert_eq!(Shape::Mobile.after(640.0, Input::Pointer), Shape::Mobile);
        assert_eq!(Shape::Mobile.after(767.9, Input::Pointer), Shape::Mobile);
        assert_eq!(Shape::Mobile.after(768.0, Input::Pointer), Shape::Desktop);
    }

    #[test]
    fn a_first_window_is_mobile_exactly_below_640() {
        assert_eq!(Viewport::first(room(639.9), Input::Pointer).shape, Shape::Mobile);
        assert_eq!(Viewport::first(room(640.0), Input::Pointer).shape, Shape::Desktop);
        assert_eq!(Viewport::first(room(700.0), Input::Pointer).shape, Shape::Desktop);
    }

    #[test]
    fn touch_is_mobile_at_every_width() {
        for width in [360.0, 767.0, 768.0, 2560.0] {
            for shape in [Shape::Desktop, Shape::Mobile] {
                assert_eq!(shape.after(width, Input::Touch), Shape::Mobile);
            }
        }
        assert_eq!(Viewport::first(room(2560.0), Input::Touch).shape, Shape::Mobile);
    }

    #[test]
    fn deciding_again_at_the_same_width_keeps_the_shape() {
        for width in [360.0, 639.0, 640.0, 700.0, 767.0, 768.0, 1280.0] {
            for shape in [Shape::Desktop, Shape::Mobile] {
                let once = shape.after(width, Input::Pointer);
                assert_eq!(once.after(width, Input::Pointer), once);
            }
        }
    }

    #[test]
    fn each_overlay_takes_fluxers_form_at_each_shape() {
        let desktop = Viewport::first(room(1280.0), Input::Pointer);
        let mobile = Viewport::first(room(360.0), Input::Pointer);
        for overlay in [Overlay::Menu, Overlay::Popover, Overlay::Picker] {
            assert_eq!(desktop.overlay(overlay), OverlayForm::Anchored);
            assert_eq!(mobile.overlay(overlay), OverlayForm::Sheet);
        }
        assert_eq!(desktop.overlay(Overlay::Dialog), OverlayForm::Centred);
        assert_eq!(mobile.overlay(Overlay::Dialog), OverlayForm::Narrow);
    }

    #[test]
    fn an_overlay_keeps_fluxers_edge_by_the_windows_lesser_side() {
        let edge = |width, height| Viewport::first(Room { width, height }, Input::Pointer).overlay_edge();
        assert_eq!(edge(1280.0, 399.0), OVERLAY_EDGE_4);
        assert_eq!(edge(1280.0, 400.0), OVERLAY_EDGE_8);
        assert_eq!(edge(767.0, 1000.0), OVERLAY_EDGE_8);
        assert_eq!(edge(1280.0, 768.0), OVERLAY_EDGE_12);
        assert_eq!(edge(1023.0, 1000.0), OVERLAY_EDGE_12);
        assert_eq!(edge(1280.0, 1024.0), OVERLAY_EDGE_16);
        assert_eq!(edge(300.0, 1200.0), OVERLAY_EDGE_4);
    }

    #[test]
    fn hover_opens_only_at_the_desktop_shape() {
        assert!(Viewport::first(room(1280.0), Input::Pointer).hover_opens());
        assert!(!Viewport::first(room(360.0), Input::Pointer).hover_opens());
        assert!(!Viewport::first(room(1280.0), Input::Touch).hover_opens());
    }

    #[test]
    fn a_long_press_is_offered_only_to_touch() {
        assert_eq!(Viewport::first(room(1280.0), Input::Pointer).long_press(), None);
        assert_eq!(
            Viewport::first(room(360.0), Input::Touch).long_press(),
            Some(LongPress { hold: ms(500), slop: 10.0, lit: ms(100), click_ignored: ms(750) })
        );
    }

    #[test]
    fn a_long_press_lights_at_100_ms_fires_at_500_ms_and_is_cancelled_past_10_px() {
        let press = Viewport::first(room(360.0), Input::Touch).long_press().expect("touch offers a long press");
        assert_eq!(press.held(ms(99), 0.0), Held::Pressed);
        assert_eq!(press.held(ms(100), 0.0), Held::Lit);
        assert_eq!(press.held(ms(499), 10.0), Held::Lit);
        assert_eq!(press.held(ms(500), 10.0), Held::Long);
        assert_eq!(press.held(ms(50), 10.01), Held::Cancelled);
        assert_eq!(press.held(ms(600), 10.01), Held::Cancelled);
        assert!(press.ignores_click(ms(749)));
        assert!(!press.ignores_click(ms(750)));
    }
}
