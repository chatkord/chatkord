//! The window driven as a person drives it: the core's own window shown through the binding, pressed and typed into
//! by what a screen reader names, and what it then shows or says. One binary, so `ui` is linked once.
#![cfg(feature = "testing")]
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    reason = "a test crate: a failed step is the test failing"
)]
#![allow(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "a test's points and pixels, all inside the window"
)]

mod access;
mod app;
mod appearance;
mod attachments;
mod call;
mod channel_window;
mod choosers;
mod common;
mod components;
mod composer;
mod crop;
mod door;
mod emoji;
mod emoji_page;
mod favourites;
mod fixtures;
mod focus;
mod folders;
mod forms;
mod header;
mod layers;
mod link_channels;
mod list_menus;
mod marks;
mod openers;
mod passages;
mod people;
mod popover;
mod previews;
mod quick;
mod rail;
mod reactions;
mod references;
mod reorder;
mod replies;
mod search;
mod secret;
mod settings;
mod share;
mod sources;
mod talk;
mod tiles;
mod viewer;
mod watched;
mod window;
