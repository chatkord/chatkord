//! Where a tooltip lies: [`TOOLTIP_GAP`] from its control, on its usual side, turned to the other side where
//! it would leave the window, then moved the least distance that keeps it whole.

use design::TOOLTIP_GAP;

/// A box in the window's coordinates, in logical pixels.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Rect {
    /// Its left edge.
    pub x: f32,
    /// Its top edge.
    pub y: f32,
    /// Its width.
    pub width: f32,
    /// Its height.
    pub height: f32,
}

impl Rect {
    /// The box with its corner at (`x`, `y`) and this `width` and `height`.
    pub const fn new(x: f32, y: f32, width: f32, height: f32) -> Self {
        Self { x, y, width, height }
    }
}

/// Which side of its control a tooltip prefers.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Side {
    /// Above it: the default.
    Top,
    /// Below it, for a link's address, turned above where it would leave the window.
    Bottom,
    /// At its end: a rail tile's.
    End,
}

/// The top left corner of a tooltip `size` big for the control at `anchor` inside `window`, as (x, y).
pub fn tip_place(anchor: Rect, size: (f32, f32), window: (f32, f32), side: Side) -> (f32, f32) {
    let (width, height) = size;
    let (x, y) = match side {
        Side::Top => {
            let above = anchor.y - TOOLTIP_GAP - height;
            let y = if above < 0.0 { anchor.y + anchor.height + TOOLTIP_GAP } else { above };
            (anchor.x + (anchor.width - width) / 2.0, y)
        }
        Side::Bottom => {
            let below = anchor.y + anchor.height + TOOLTIP_GAP;
            let y = if below + height > window.1 { anchor.y - TOOLTIP_GAP - height } else { below };
            (anchor.x + (anchor.width - width) / 2.0, y)
        }
        Side::End => {
            let after = anchor.x + anchor.width + TOOLTIP_GAP;
            let x = if after + width > window.0 { anchor.x - TOOLTIP_GAP - width } else { after };
            (x, anchor.y + (anchor.height - height) / 2.0)
        }
    };
    (x.min(window.0 - width).max(0.0), y.min(window.1 - height).max(0.0))
}

#[cfg(test)]
mod tests {
    use super::*;

    const WINDOW: (f32, f32) = (1000.0, 700.0);
    const SIZE: (f32, f32) = (80.0, 32.0);

    #[test]
    fn above_its_control_eight_away_and_centred_on_it() {
        let anchor = Rect::new(300.0, 300.0, 40.0, 40.0);
        assert_eq!(tip_place(anchor, SIZE, WINDOW, Side::Top), (280.0, 260.0));
    }

    #[test]
    fn at_the_windows_top_it_turns_under_its_control() {
        let anchor = Rect::new(300.0, 10.0, 40.0, 40.0);
        assert_eq!(tip_place(anchor, SIZE, WINDOW, Side::Top), (280.0, 58.0));
    }

    #[test]
    fn at_a_side_of_the_window_it_moves_the_least_to_stay_whole() {
        assert_eq!(tip_place(Rect::new(0.0, 300.0, 20.0, 20.0), SIZE, WINDOW, Side::Top).0, 0.0);
        assert_eq!(tip_place(Rect::new(990.0, 300.0, 10.0, 20.0), SIZE, WINDOW, Side::Top).0, 920.0);
    }

    #[test]
    fn below_its_control_eight_away_and_above_it_where_the_window_ends() {
        let anchor = Rect::new(300.0, 300.0, 40.0, 20.0);
        assert_eq!(tip_place(anchor, SIZE, WINDOW, Side::Bottom), (280.0, 328.0));
        let low = Rect::new(300.0, 660.0, 40.0, 20.0);
        assert_eq!(tip_place(low, SIZE, WINDOW, Side::Bottom), (280.0, 620.0));
    }

    #[test]
    fn at_the_end_it_is_eight_from_the_control_and_centred_on_it() {
        let anchor = Rect::new(0.0, 100.0, 72.0, 48.0);
        assert_eq!(tip_place(anchor, SIZE, WINDOW, Side::End), (80.0, 108.0));
    }

    #[test]
    fn at_the_end_with_no_room_it_turns_to_the_controls_start() {
        let anchor = Rect::new(940.0, 100.0, 50.0, 50.0);
        assert_eq!(tip_place(anchor, SIZE, WINDOW, Side::End).0, 852.0);
    }

    #[test]
    fn a_tooltip_taller_than_the_window_is_at_its_top() {
        let anchor = Rect::new(300.0, 300.0, 40.0, 40.0);
        assert_eq!(tip_place(anchor, (80.0, 900.0), WINDOW, Side::End).1, 0.0);
    }
}
