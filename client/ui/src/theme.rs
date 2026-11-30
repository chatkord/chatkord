//! The window's look set on its globals: every colour role of a scheme, accent and contrast from `design::Palette`,
//! the shadows of that scheme, whether movement is welcome, and the zoom every size is multiplied by.

use crate::{Colors, Motion, ShadowLook, Shadows, Zoom};
use design::{Accent, Contrast, Elevation, MotionPreference, Palette, Rgb, Rgba, Role, Scheme, Shadow};
use slint::{ComponentHandle, Global, ModelRc, VecModel};

/// `rgb` as a Slint colour.
pub(crate) fn rgb(rgb: Rgb) -> slint::Color {
    slint::Color::from_rgb_u8(rgb.r, rgb.g, rgb.b)
}

fn rgba(rgba: Rgba) -> slint::Color {
    slint::Color::from_argb_u8(rgba.alpha, rgba.rgb.r, rgba.rgb.g, rgba.rgb.b)
}

/// What the window looks like now, set on its globals only when it changes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Look {
    /// The scheme the system or the person picked.
    pub scheme: Scheme,
    /// The window's accent.
    pub accent: Accent,
    /// The contrast the person picked.
    pub contrast: Contrast,
    /// The zoom the person picked.
    pub zoom: design::Zoom,
    /// Whether the system asks for less movement.
    pub motion: MotionPreference,
}

/// `elevation`'s shadow in `scheme` at `zoom`; a transparent one where it casts none.
fn shadow(elevation: Elevation, scheme: Scheme, zoom: f32) -> ShadowLook {
    let Shadow { offset_y, blur, alpha } =
        elevation.shadow(scheme).unwrap_or(Shadow { offset_y: 0.0, blur: 0.0, alpha: 0 });
    ShadowLook { offset_y: offset_y * zoom, blur: blur * zoom, color: slint::Color::from_argb_u8(alpha, 0, 0, 0) }
}

/// Sets `look` on `window`'s globals: the palette in `Role::all()`'s order, which the generated `Colors` reads by
/// place, the scheme's shadows, the motion asked for, and the zoom. Every window has its own copy of them: the main
/// window's and a watched screen's own.
pub fn apply<W>(window: &W, look: Look)
where
    W: ComponentHandle,
    for<'a> Colors<'a>: Global<'a, W>,
    for<'a> Shadows<'a>: Global<'a, W>,
    for<'a> Motion<'a>: Global<'a, W>,
    for<'a> Zoom<'a>: Global<'a, W>,
{
    let palette = Palette::with_contrast(look.scheme, look.accent, look.contrast);
    let colors = window.global::<Colors<'_>>();
    let roles: Vec<slint::Color> = Role::all().map(|role| rgb(palette.color(role))).collect();
    colors.set_roles(ModelRc::new(VecModel::from(roles)));
    colors.set_selection(rgba(palette.selection()));
    colors.set_scrim(rgba(palette.scrim()));
    colors.set_dialog_scrim(rgba(palette.dialog_scrim()));
    let zoom = look.zoom.factor();
    let shadows = window.global::<Shadows<'_>>();
    shadows.set_raised(shadow(Elevation::Raised, look.scheme, zoom));
    shadows.set_overlay(shadow(Elevation::Overlay, look.scheme, zoom));
    window.global::<Motion<'_>>().set_reduced(look.motion == MotionPreference::Reduced);
    window.global::<Zoom<'_>>().set_factor(zoom);
}
