//! The Rust side of the `.slint` files, as Slint generates it.
#![expect(missing_docs, unnameable_types, clippy::panic, reason = "code Slint generates")]
// The interpreter's wrappers under `live` hold no compiled component, so these lints find nothing there.
#![cfg_attr(
    not(feature = "live"),
    expect(
        unreachable_pub,
        clippy::unwrap_used,
        clippy::todo,
        reason = "code Slint generates, which unwraps what its compiler proved present"
    )
)]

slint::include_modules!();
