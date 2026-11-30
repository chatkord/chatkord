//! The Rust side of the `.slint` files, as Slint generates it.
#![expect(
    missing_docs,
    unreachable_pub,
    unnameable_types,
    clippy::unwrap_used,
    clippy::panic,
    clippy::todo,
    reason = "code Slint generates, which unwraps what its compiler proved present"
)]

slint::include_modules!();
