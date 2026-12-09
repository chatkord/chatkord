//! The palette is Fluxer's: each value as Fluxer writes it, and each colour Fluxer mixes recomputed from the tokens
//! it mixes.

use design::{
    AccentRole, BRAND, Blend, Border, ButtonRole, Content, ControlRole, DestructiveRole, MarkupRole, Palette, Ratio,
    Rgb, Rgba, Role, Scheme, Status, StatusRole, Surface,
};

/// Fluxer's `color-mix(in srgb, a share, b)`, premultiplied as a browser mixes.
#[expect(clippy::cast_possible_truncation, clippy::cast_sign_loss, reason = "a mix of two bytes' shares is a byte")]
fn mix(a: Rgba, share: f64, b: Rgba) -> Rgba {
    let (wa, wb) = (f64::from(a.alpha) / 255.0 * share, f64::from(b.alpha) / 255.0 * (1.0 - share));
    let alpha = wa + wb;
    let channel = |x: u8, y: u8| ((f64::from(x) * wa + f64::from(y) * wb) / alpha).round() as u8;
    Rgba::new(
        Rgb::new(channel(a.rgb.r, b.rgb.r), channel(a.rgb.g, b.rgb.g), channel(a.rgb.b, b.rgb.b)),
        (alpha * 255.0).round() as u8,
    )
}

/// Within one step of each channel and of alpha: Fluxer's values are rounded where they are written.
fn near(found: Rgba, wanted: Rgba) -> bool {
    found.rgb.r.abs_diff(wanted.rgb.r) <= 1
        && found.rgb.g.abs_diff(wanted.rgb.g) <= 1
        && found.rgb.b.abs_diff(wanted.rgb.b) <= 1
        && found.alpha.abs_diff(wanted.alpha) <= 1
}

fn solid(hex: u32) -> Rgba {
    Rgba::new(Rgb::hex(hex), u8::MAX)
}

fn thin(hex: u32, alpha: u8) -> Rgba {
    Rgba::new(Rgb::hex(hex), alpha)
}

fn within(found: Rgb, wanted: Rgb) -> bool {
    found.r.abs_diff(wanted.r) <= 1 && found.g.abs_diff(wanted.g) <= 1 && found.b.abs_diff(wanted.b) <= 1
}

#[test]
fn the_accent_is_fluxers_brand_with_white_on_it() {
    assert_eq!(BRAND, Rgb::hex(0x413CDD));
    for scheme in Scheme::ALL {
        let p = Palette::new(scheme);
        assert_eq!(p.color(Role::Accent(AccentRole::Fill)), Rgba::new(BRAND, 255), "{scheme:?}");
        assert_eq!(p.color(Role::Accent(AccentRole::OnFill)), solid(0xFFFFFF), "{scheme:?}");
        assert_eq!(p.color(Role::Accent(AccentRole::FillHover)), solid(0x3732C8), "{scheme:?}");
        assert_eq!(p.color(Role::Accent(AccentRole::FillPressed)), solid(0x3B36C7), "{scheme:?}");
    }
}

#[test]
fn hover_and_pressed_are_fluxers_thin_layers() {
    let (dark, light) = (Palette::new(Scheme::Dark), Palette::new(Scheme::Light));
    assert_eq!(dark.color(Role::Surface(Surface::Hover)), thin(0xFFFFFF, 13));
    assert_eq!(dark.color(Role::Surface(Surface::Pressed)), thin(0xFFFFFF, 26));
    assert_eq!(light.color(Role::Surface(Surface::Hover)), thin(0x17191C, 13));
    assert_eq!(light.color(Role::Surface(Surface::Pressed)), thin(0x17191C, 26));
    for (palette, wanted) in [(dark, 0x252429), (light, 0xE0E2E4)] {
        let raised = palette.color(Role::Surface(Surface::Raised)).rgb;
        let seen = palette.color(Role::Surface(Surface::Hover)).over(raised, Blend::Gamma);
        assert!(within(seen, Rgb::hex(wanted)), "{:?}: {seen:?}", palette.scheme());
    }
}

#[test]
fn a_primary_buttons_edge_is_the_brand_mixed_with_white() {
    for scheme in Scheme::ALL {
        let p = Palette::new(scheme);
        let wanted = mix(p.color(Role::Accent(AccentRole::Fill)), 0.82, solid(0xFFFFFF));
        assert!(near(p.color(Role::Button(ButtonRole::PrimaryEdge)), wanted), "{scheme:?}");
    }
}

#[test]
fn a_secondary_buttons_hover_is_its_ground_mixed_with_the_text() {
    for scheme in Scheme::ALL {
        let p = Palette::new(scheme);
        let wanted = mix(p.color(Role::Surface(Surface::Overlay)), 0.94, p.color(Role::Content(Content::Primary)));
        assert!(near(p.color(Role::Button(ButtonRole::SecondaryFillHover)), wanted), "{scheme:?}");
    }
}

#[test]
fn dangers_text_is_its_fill_mixed_with_the_text() {
    for scheme in Scheme::ALL {
        let p = Palette::new(scheme);
        let wanted = mix(
            p.color(Role::Status(Status::Danger, StatusRole::Fill)),
            0.78,
            p.color(Role::Content(Content::Primary)),
        );
        assert!(near(p.color(Role::Status(Status::Danger, StatusRole::Text)), wanted), "{scheme:?}");
    }
}

#[test]
fn a_status_tint_is_its_colour_thinly_over_the_overlay() {
    for scheme in Scheme::ALL {
        let p = Palette::new(scheme);
        let overlay = p.color(Role::Surface(Surface::Overlay));
        for status in Status::ALL {
            let source = match (status, scheme) {
                (Status::Warning, Scheme::Dark) => solid(0xF6BB09),
                (Status::Warning, Scheme::Light) => solid(0xDAA60B),
                (Status::Info, _) => p.color(Role::Accent(AccentRole::Text)),
                _ => p.color(Role::Status(status, StatusRole::Fill)),
            };
            let wanted = mix(source, 0.08, overlay);
            assert!(near(p.color(Role::Status(status, StatusRole::Tint)), wanted), "{status:?} in {scheme:?}");
        }
    }
}

#[test]
fn a_danger_buttons_fill_is_fluxers_danger_mixed_with_the_window() {
    for scheme in Scheme::ALL {
        let p = Palette::new(scheme);
        let wanted = mix(solid(0xDC383A), 0.92, p.color(Role::Surface(Surface::Toast)));
        assert!(near(p.color(Role::Destructive(DestructiveRole::Fill)), wanted), "{scheme:?}");
    }
}

#[test]
fn the_scroller_is_mixed_from_the_text_steps() {
    let (dark, light) = (Palette::new(Scheme::Dark), Palette::new(Scheme::Light));
    let c = |p: &Palette, role| p.color(role);
    let inset = c(&dark, Role::Surface(Surface::Inset));
    assert!(near(
        c(&dark, Role::Control(ControlRole::Scroller)),
        mix(inset, 0.35, c(&dark, Role::Content(Content::Tertiary)))
    ));
    assert!(near(
        c(&dark, Role::Control(ControlRole::ScrollerHover)),
        mix(inset, 0.25, c(&dark, Role::Content(Content::Secondary)))
    ));
    let dialog = c(&light, Role::Border(Border::Dialog));
    assert!(near(
        c(&light, Role::Control(ControlRole::Scroller)),
        mix(dialog, 0.40, c(&light, Role::Content(Content::Secondary)))
    ));
    assert!(near(
        c(&light, Role::Control(ControlRole::ScrollerHover)),
        mix(dialog, 0.30, c(&light, Role::Content(Content::Primary)))
    ));
}

#[test]
fn a_role_mark_is_its_colour_at_a_tenth_with_an_edge_at_three() {
    for scheme in Scheme::ALL {
        for picked in [Rgb::hex(0xE2A6FF), Rgb::hex(0x101010), Rgb::hex(0xF0F0F0)] {
            let look = Palette::new(scheme).mark(picked);
            assert_eq!((look.ground.rgb, look.ground.alpha), (picked, 26));
            assert_eq!((look.edge.rgb, look.edge.alpha), (picked, 77));
        }
    }
}

#[test]
fn a_picked_colour_too_dark_for_the_ground_is_lifted_until_it_reads() {
    let dark = Palette::new(Scheme::Dark);
    let base = dark.color(Role::Surface(Surface::Base)).rgb;
    let primary = dark.color(Role::Content(Content::Primary)).rgb;
    for picked in [Rgb::hex(0x202020), Rgb::hex(0x2A1F5E)] {
        let look = dark.mark(picked);
        assert_ne!(look.text, picked, "{picked:?} does not read on {base:?}");
        assert!(Ratio::between(look.text, base).meets(Ratio::TEXT), "{picked:?} became {:?}", look.text);
        let (was, now) = (picked.to_oklch(), look.text.to_oklch());
        assert!(now.l > was.l && now.l < primary.to_oklch().l, "{was:?} lifted to {now:?}");
        assert_eq!((look.ground.rgb, look.edge.rgb), (picked, picked), "the ground and edge stay as picked");
    }
    let light = Palette::new(Scheme::Light);
    let pale = Rgb::hex(0xE8E8B0);
    let look = light.mark(pale);
    assert!(Ratio::between(look.text, light.color(Role::Surface(Surface::Base)).rgb).meets(Ratio::TEXT));
    assert!(look.text.to_oklch().l < pale.to_oklch().l, "a pale colour darkens on the light ground");
}

#[test]
fn a_readable_picked_colour_is_kept() {
    for (scheme, picked) in [(Scheme::Dark, Rgb::hex(0xE2A6FF)), (Scheme::Light, Rgb::hex(0x101010))] {
        assert_eq!(Palette::new(scheme).mark(picked).text, picked, "{scheme:?}");
    }
}

#[test]
fn the_picture_ground_is_black_and_what_is_on_it_white_in_both_schemes() {
    for scheme in Scheme::ALL {
        let p = Palette::new(scheme);
        assert_eq!(p.color(Role::PictureGround), solid(0x000000), "{scheme:?}");
        assert_eq!(p.color(Role::OnScrim), solid(0xFFFFFF), "{scheme:?}");
    }
}

#[test]
fn a_menus_danger_hover_is_danger_thinly_over_the_hover() {
    for scheme in Scheme::ALL {
        let p = Palette::new(scheme);
        let wanted =
            mix(p.color(Role::Status(Status::Danger, StatusRole::Fill)), 0.06, p.color(Role::Surface(Surface::Hover)));
        assert!(near(p.color(Role::Control(ControlRole::MenuDangerHover)), wanted), "{scheme:?}");
    }
}

#[test]
fn a_mention_and_a_quote_are_fluxers_own() {
    let dark = Palette::new(Scheme::Dark);
    assert_eq!(dark.color(Role::Markup(MarkupRole::Mention)), thin(0x6CCFF9, 51));
    assert_eq!(dark.color(Role::Markup(MarkupRole::Quote)), solid(0x66678D));
}

/// A settings page stands on `--background-secondary` in dark and on `--background-primary` in light, as Fluxer's
/// `.desktopContent`.
#[test]
fn a_settings_page_is_fluxers_secondary_ground_in_dark_and_primary_in_light() {
    let (dark, light) = (Palette::new(Scheme::Dark), Palette::new(Scheme::Light));
    assert_eq!(dark.color(Role::Surface(Surface::Page)), dark.color(Role::Surface(Surface::Raised)));
    assert_eq!(light.color(Role::Surface(Surface::Page)), solid(0xFBFBFC));
}
