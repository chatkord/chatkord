//! What every host runs on Slint: the product's screens and the errands that carry out what they ask, the window
//! `ui` draws them in, on one GPU device the decoders decode onto and the window paints with, and the decoded pictures
//! shown from it. A host (the desktop's, Android's) brings its backend and its own windows through [`Hosting`] and
//! drives a [`Run`] with what its windowing system says.
#![forbid(unsafe_code)]
// Clippy reads this lint's level at the crate alone, so the lines under other crates' targets a test sends are
// excused here.
#![cfg_attr(test, expect(clippy::disallowed_macros, reason = "a test sends lines under other crates' targets"))]

mod frames;
mod full_screen;
mod gpu;
mod held;
pub mod logging;
mod pictures;
mod product;
mod run;
mod stills;
mod tiles;
mod typing;
mod unhosted;
mod video;
mod wakes;
pub mod watchdog;

pub use gpu::graphics;
pub use run::{Closing, Hosting, Run, Showing, Start, run};
pub use unhosted::{Failure, Unhosted};
pub use wakes::{Waker, Wakes, wakes};
