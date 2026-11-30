//! Our own picker's stills as pixels Slint shares, by their id, made once when the errands list the sources: a refresh
//! replaces them all, and says so by its count, so the images made from the last ones are let go.

use std::collections::HashMap;
use std::sync::{Arc, Mutex};

use screens::Painting;

use crate::pictures::{Pixels, pixels};

/// The pictures the picker shows now, by their id, and how many times they were replaced.
#[derive(Clone, Default)]
pub(crate) struct Stills(Arc<Mutex<Made>>);

#[derive(Default)]
struct Made {
    /// Counts each [`Stills::replace`].
    times: u64,
    pixels: HashMap<Painting, Pixels>,
}

impl Stills {
    /// The pixels of `painting`, with the count of the replace that made them.
    pub(crate) fn get(&self, painting: Painting) -> Option<(u64, Pixels)> {
        self.0.lock().ok().and_then(|made| Some((made.times, made.pixels.get(&painting)?.clone())))
    }

    /// Holds `made` in place of every picture held before; one whose length is not its size's is left out.
    pub(crate) fn replace(&self, made: Vec<errands::Still>) {
        let held = made
            .into_iter()
            .filter_map(|still| Some((still.painting, pixels(still.width, still.height, &still.rgba)?)))
            .collect();
        if let Ok(mut made) = self.0.lock() {
            made.times = made.times.wrapping_add(1);
            made.pixels = held;
        }
    }
}
