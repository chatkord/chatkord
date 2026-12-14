//! The tooltip layer: where `screens` lays a tooltip, for the box of its control and its own.

use super::{Held, unzoomed};
use crate::{AppWindow, TipPoint, TipSide, Tips};
use screens::tip_place::{Rect, Side, tip_place};
use slint::ComponentHandle;

pub(super) fn wire(ui: &AppWindow, held: &std::rc::Rc<Held>) {
    let kept = held.clone();
    ui.global::<Tips<'_>>().on_place(
        move |x, y, width, height, tip_width, tip_height, window_width, window_height, side| {
            let zoom = kept.zoom.get();
            let side = match side {
                TipSide::Top => Side::Top,
                TipSide::End => Side::End,
                TipSide::Bottom => Side::Bottom,
            };
            let anchor = Rect::new(unzoomed(x, zoom), unzoomed(y, zoom), unzoomed(width, zoom), unzoomed(height, zoom));
            let (at_x, at_y) = tip_place(
                anchor,
                (unzoomed(tip_width, zoom), unzoomed(tip_height, zoom)),
                (unzoomed(window_width, zoom), unzoomed(window_height, zoom)),
                side,
            );
            TipPoint { x: at_x * zoom, y: at_y * zoom }
        },
    );
}
