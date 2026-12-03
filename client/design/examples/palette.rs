//! Prints every role's colour in both schemes, so the design canvas can be kept to what the code paints.
#![expect(clippy::print_stdout, reason = "an example's output is what it prints")]

use design::{Palette, Role, Scheme};

fn main() {
    for scheme in Scheme::ALL {
        let palette = Palette::new(scheme);
        println!("{scheme:?}");
        for role in Role::all() {
            let c = palette.color(role);
            println!("  {role:?}: #{:02X}{:02X}{:02X}{:02X}", c.rgb.r, c.rgb.g, c.rgb.b, c.alpha);
        }
    }
}
