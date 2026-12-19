//! What the reference draws that this client now draws alike, colour for colour, taken from its tokens.

use design::{AccentRole, ChipRole, Interaction, Palette, Role, Scheme};

/// A colour as a catalogue row writes it: `RRGGBB`, or `RRGGBB@P%` for a share of opacity.
#[expect(clippy::cast_possible_truncation, clippy::cast_sign_loss, reason = "a share of 255 is a byte")]
fn fx(text: &str) -> design::Rgba {
    let (hex, share) = text.split_once('@').map_or((text, 100.0), |(hex, share)| {
        (hex, share.trim_end_matches('%').parse::<f64>().unwrap_or_else(|_| panic!("a share in {text}")))
    });
    let rgb = design::Rgb::hex(u32::from_str_radix(hex, 16).unwrap_or_else(|_| panic!("a hex in {text}")));
    design::Rgba::new(rgb, (share * 2.55).round() as u8)
}

/// Within one step of each channel and of alpha: values are rounded where they are written.
fn near(found: design::Rgba, wanted: design::Rgba) -> bool {
    found.rgb.r.abs_diff(wanted.rgb.r) <= 1
        && found.rgb.g.abs_diff(wanted.rgb.g) <= 1
        && found.rgb.b.abs_diff(wanted.rgb.b) <= 1
        && found.alpha.abs_diff(wanted.alpha) <= 1
}

fn holds(rows: &[(Role, &str, &str)]) {
    for (role, dark, light) in rows {
        for (scheme, wanted) in [(Scheme::Dark, dark), (Scheme::Light, light)] {
            let found = Palette::new(scheme).color(*role);
            assert!(near(found, fx(wanted)), "{role:?} in {scheme:?}: {found:?}, the reference's {wanted}");
        }
    }
}

#[test]
fn a_chips_colours_are_the_references_in_both_schemes() {
    holds(&[
        (Role::Chip(ChipRole::Fill), "1A181E", "E7E8F0"),
        (Role::Chip(ChipRole::Edge), "000000@0%", "E5E6F1"),
        (Role::Chip(ChipRole::Ink), "B1ACBB", "22252A"),
        (Role::Chip(ChipRole::FillHover), "FFFFFF@5%", "E6E7F0"),
        (Role::Chip(ChipRole::EdgeHover), "C9C5D3@15%", "D7D7ED"),
        (Role::Chip(ChipRole::OwnEdge), "413CDD", "413CDD@45%"),
        (Role::Chip(ChipRole::OwnInk), "FAFAFA", "413CDD"),
    ]);
    // The parts are painted with those roles: another's on its own fill, one's own on the accent's tint.
    let rest = design::reaction(false, Interaction::Idle);
    assert_eq!(
        (rest.fill, rest.text, rest.edge),
        (Role::Chip(ChipRole::Fill), Role::Chip(ChipRole::Ink), Role::Chip(ChipRole::Edge))
    );
    let hover = design::reaction(false, Interaction::Hover);
    assert_eq!(
        (hover.fill, hover.text, hover.edge),
        (Role::Chip(ChipRole::FillHover), Role::Chip(ChipRole::Ink), Role::Chip(ChipRole::EdgeHover))
    );
    let own = design::reaction(true, Interaction::Idle);
    assert_eq!(
        (own.fill, own.text, own.edge),
        (Role::Accent(AccentRole::Tint), Role::Chip(ChipRole::OwnInk), Role::Chip(ChipRole::OwnEdge))
    );
    let own_hover = design::reaction(true, Interaction::Hover);
    assert_eq!(own_hover.fill, Role::Accent(AccentRole::TintHover));
    assert_eq!((own_hover.text, own_hover.edge), (Role::Chip(ChipRole::OwnInk), Role::Chip(ChipRole::OwnEdge)));
}
