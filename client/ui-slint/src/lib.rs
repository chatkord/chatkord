//! The Rust side of the `.slint` files, as Slint generates it, alone in a crate so an edit of `ui`'s own Rust never
//! recompiles it.
// Cargo's `--all-targets` checks the library's test build despite `test = false`; it holds no test, so there the
// generated code is left out rather than compiled a second time.
#![cfg_attr(not(test), expect(missing_docs, unnameable_types, clippy::panic, reason = "code Slint generates"))]
// The interpreter's wrappers under `live` hold no compiled component, so these lints find nothing there.
#![cfg_attr(
    not(any(test, feature = "live")),
    expect(
        unreachable_pub,
        clippy::unwrap_used,
        clippy::todo,
        reason = "code Slint generates, which unwraps what its compiler proved present"
    )
)]

#[cfg(not(test))]
slint::include_modules!();

/// The mark every host's app icon is drawn from.
pub const MARK: &str = include_str!("../assets/icons/chatkord-mark.svg");

/// The folder of the `.slint` files, which the design loop watches.
#[cfg(feature = "live")]
pub const SLINT_DIR: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/slint");
