//! The window's look set on its globals: every colour role of a scheme from `design::Palette`, the scheme's
//! shadows, whether movement is welcome, and the zoom every size is multiplied by.

use crate::{Colors, Motion, ShadowLook, Shadows, Zoom};
use design::{Lift, MotionPreference, Palette, Rgb, Rgba, Role, Scheme, Shadow};
use slint::{ComponentHandle, Global, ModelRc, VecModel};

/// `rgb` as a Slint colour.
pub(crate) fn rgb(rgb: Rgb) -> slint::Color {
    slint::Color::from_rgb_u8(rgb.r, rgb.g, rgb.b)
}

pub(crate) fn rgba(rgba: Rgba) -> slint::Color {
    slint::Color::from_argb_u8(rgba.alpha, rgba.rgb.r, rgba.rgb.g, rgba.rgb.b)
}

/// What the window looks like now, set on its globals only when it changes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Look {
    /// The scheme the system or the person picked.
    pub scheme: Scheme,
    /// The zoom the person picked.
    pub zoom: design::Zoom,
    /// Whether the system asks for less movement.
    pub motion: MotionPreference,
}

/// `lift`'s layers in `scheme` at `zoom`.
fn layers(lift: Lift, scheme: Scheme, zoom: f32) -> ModelRc<ShadowLook> {
    let layers: Vec<ShadowLook> = lift
        .layers(scheme)
        .iter()
        .map(|Shadow { offset_y, blur, spread, color }| ShadowLook {
            offset_y: offset_y * zoom,
            blur: blur * zoom,
            spread: spread * zoom,
            color: rgba(*color),
        })
        .collect();
    ModelRc::new(VecModel::from(layers))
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
    let palette = Palette::new(look.scheme);
    let colors = window.global::<Colors<'_>>();
    let roles: Vec<slint::Color> = Role::all().map(|role| rgba(palette.color(role))).collect();
    colors.set_roles(ModelRc::new(VecModel::from(roles)));
    colors.set_selection(rgba(palette.selection()));
    colors.set_scrim(rgba(palette.scrim()));
    colors.set_dialog_scrim(rgba(palette.dialog_scrim()));
    let zoom = look.zoom.factor();
    let shadows = window.global::<Shadows<'_>>();
    shadows.set_menu(layers(Lift::Menu, look.scheme, zoom));
    shadows.set_tooltip(layers(Lift::Tooltip, look.scheme, zoom));
    shadows.set_dialog(layers(Lift::Dialog, look.scheme, zoom));
    shadows.set_toast(layers(Lift::Toast, look.scheme, zoom));
    shadows.set_knob(layers(Lift::Knob, look.scheme, zoom));
    shadows.set_handle(layers(Lift::Handle, look.scheme, zoom));
    shadows.set_thumb(layers(Lift::Thumb, look.scheme, zoom));
    shadows.set_new_pill(layers(Lift::NewPill, look.scheme, zoom));
    shadows.set_switcher(layers(Lift::Switcher, look.scheme, zoom));
    shadows.set_hud(layers(Lift::Hud, look.scheme, zoom));
    window.global::<Motion<'_>>().set_reduced(look.motion == MotionPreference::Reduced);
    window.global::<Zoom<'_>>().set_factor(zoom);
}
