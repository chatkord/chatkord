//! The window's generated Rust stays small enough for one rustc to build it beside the desktop.

/// The most bytes Slint's generated `app.rs` may reach. Near 49.6 MB its one rustc peaked at 6.0 GB, so near
/// 100 MB about 12 GB, which `scripts/gate/budget.toml` states for the build budget; past this it outgrows that.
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
