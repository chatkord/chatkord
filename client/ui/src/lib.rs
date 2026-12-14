//! The window every system shows, on Slint: `ui-slint`'s generated components and screens, re-exported, and the
//! binding that hands them `screens`' values and takes back what a person did. It decides nothing and holds no OS code, so every host (the desktop's, Android's) shows the same
//! window.
//!
//! A host makes a [`Shown`] with what to do with each [`screens::WindowMessage`], shows the model after every update,
//! sets the [`theme::Look`], tells the model the room the window has ([`Shown::room`], [`Shown::on_room`]), and paints
//! each picture a view shows ([`Shown::painted`], [`Shown::picture`]).
#![forbid(unsafe_code)]

pub mod app_icon;
mod bind;
mod blocks;
mod flow;
pub mod fonts;
#[cfg(feature = "testing")]
pub mod headless;
#[cfg(feature = "live")]
pub mod live;
mod picture;
#[cfg(feature = "testing")]
pub mod refs;
mod shown;
pub mod theme;

pub use picture::Painted;
pub use shown::Shown;
pub use ui_slint::*;

/// What a person did, as the window's message, handed to whoever owns the model.
pub type Send = std::rc::Rc<dyn Fn(screens::WindowMessage)>;
