//! The window's generated Rust stays small enough for one rustc to build it beside the desktop.

/// The most bytes Slint's generated `app.rs` may reach. At 61.4 MB its one rustc peaked at 8.0 GiB, so near 100 MB
/// about 13 GiB; `heaviest_gb` in `scripts/gate/budget.toml` follows the code as it grows toward this.
const GENERATED_MOST: u64 = 100_000_000;

#[test]
fn the_generated_window_stays_within_its_budget() {
    let path = concat!(env!("OUT_DIR"), "/app.rs");
    let size = std::fs::metadata(path).unwrap().len();
    assert!(
        size <= GENERATED_MOST,
        "Slint generated {size} B, past {GENERATED_MOST} B: a component whose root binds opacity, visible or a \
         drop shadow, or that a use gives children, is copied into every use with each `if` and `for` in it; move \
         such a binding inside it, and its conditional parts into components of their own"
    );
}
