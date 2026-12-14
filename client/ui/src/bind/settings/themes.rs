//! Settings › Themes: the base theme, three circles each filled with the chat's ground in its scheme.

use super::{phrase, said};
use crate::{Send, Settings, ThemesView};
use choices::LookPick;
use design::{Palette, Preference, Role, Scheme, Surface};
use screens::{Window, WindowMessage};
use slint::{Color, ModelRc, SharedString, VecModel};
use std::rc::Rc;
use words::{Phrase, Text};

/// What the circles keep between shows.
pub(super) struct Models {
    names: Rc<VecModel<SharedString>>,
    tips: Rc<VecModel<SharedString>>,
    fills: Rc<VecModel<Color>>,
}

impl Models {
    pub(super) fn new() -> Models {
        Models {
            names: Rc::new(VecModel::default()),
            tips: Rc::new(VecModel::default()),
            fills: Rc::new(VecModel::default()),
        }
    }
}

/// The choice of base theme in `window`; the System circle is filled and described by the scheme the system asks for.
pub(super) fn view(window: &Window, models: &Models) -> ThemesView {
    let words = window.words();
    let chosen = window.look().theme;
    let system = window.system_scheme();
    let ground = |scheme: Scheme| crate::theme::rgba(Palette::new(scheme).color(Role::Surface(Surface::Base)));
    crate::bind::rows(
        &models.names,
        [Phrase::DarkTheme, Phrase::LightTheme, Phrase::ThemeSystemShort].map(|name| phrase(words, name)),
    );
    crate::bind::rows(
        &models.tips,
        [
            phrase(words, Phrase::UseDarkTheme),
            phrase(words, Phrase::UseLightTheme),
            said(words.text(if system == Scheme::Dark { Text::SystemDarkTheme } else { Text::SystemLightTheme })),
        ],
    );
    crate::bind::rows(&models.fills, [ground(Scheme::Dark), ground(Scheme::Light), ground(system)]);
    ThemesView {
        names: ModelRc::from(models.names.clone()),
        tips: ModelRc::from(models.tips.clone()),
        fills: ModelRc::from(models.fills.clone()),
        chosen: i32::try_from(chosen.shown_place()).unwrap_or_default(),
    }
}

/// The circles' callback.
pub(super) fn wire(global: &Settings<'_>, send: &Send) {
    let sent = send.clone();
    global.on_theme_picked(move |index| sent(WindowMessage::Look(LookPick::Theme(Preference::shown_at(index.into())))));
}
