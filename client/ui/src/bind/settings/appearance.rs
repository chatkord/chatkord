//! Settings › Appearance: the theme, the zoom, More contrast and how messages are drawn.

use super::{phrase, said};
use crate::bind::Held;
use crate::bind::place_held::{Colouring, palette, person_avatar};
use crate::{AppearanceDid, AppearanceView, AvatarView, MenuChoice, PreviewLine, Send, Settings};
use choices::{LookPick, Previews, ZoomPick};
use design::{Contrast, MessageSize, Preference, RunGap, TypeStyle, Zoom};
use screens::{LanguageSaid, Window, WindowMessage, theme_phrase};
use slint::{ModelRc, SharedString, VecModel};
use std::rc::Rc;
use words::{Phrase, Sentence, Text};

const THEMES: [Preference; 3] = [Preference::System, Preference::Light, Preference::Dark];

/// The page's lists, whose rows change one by one.
pub(super) struct Models {
    themes: Rc<VecModel<MenuChoice>>,
    sizes: Rc<VecModel<MenuChoice>>,
    gaps: Rc<VecModel<MenuChoice>>,
    size_names: Rc<VecModel<SharedString>>,
    gap_names: Rc<VecModel<SharedString>>,
    preview: Rc<VecModel<PreviewLine>>,
    languages: Rc<VecModel<MenuChoice>>,
}

impl Models {
    pub(super) fn new() -> Models {
        Models {
            themes: Rc::new(VecModel::default()),
            sizes: Rc::new(VecModel::default()),
            gaps: Rc::new(VecModel::default()),
            size_names: Rc::new(VecModel::default()),
            gap_names: Rc::new(VecModel::default()),
            preview: Rc::new(VecModel::default()),
            languages: Rc::new(VecModel::default()),
        }
    }
}

/// The page for `window` in `frame`, its message sizes and gaps zoomed by `zoom`.
pub(super) fn view(
    window: &Window,
    frame: &screens::frame::Frame,
    models: &Models,
    held: &Held,
    zoom: f32,
) -> AppearanceView {
    let words = window.words();
    let look = window.look();
    crate::bind::rows(
        &models.themes,
        THEMES.map(|theme| MenuChoice {
            label: phrase(words, theme_phrase(theme)),
            chosen: theme == look.theme,
            ..MenuChoice::default()
        }),
    );
    crate::bind::rows(
        &models.sizes,
        MessageSize::all().map(|size| MenuChoice {
            label: said(size.px().to_string()),
            chosen: size == look.messages.size,
            ..MenuChoice::default()
        }),
    );
    crate::bind::rows(
        &models.gaps,
        RunGap::all().map(|gap| MenuChoice {
            label: said(gap.px().to_string()),
            chosen: gap == look.messages.gap,
            ..MenuChoice::default()
        }),
    );
    crate::bind::rows(
        &models.size_names,
        MessageSize::all().map(|size| said(words.say(&Sentence::Pixels(u32::from(size.px()))))),
    );
    crate::bind::rows(
        &models.gap_names,
        RunGap::all().map(|gap| said(words.say(&Sentence::Pixels(u32::from(gap.px()))))),
    );
    let mut lines = Vec::new();
    let colours = palette(held);
    for run in screens::PREVIEW {
        let author = words.phrase(run.author);
        let avatar = person_avatar(
            &author,
            Colouring::Called(run.colour),
            None,
            false,
            &colours,
            &mut held.pictures.borrow_mut(),
        );
        for (at, line) in run.lines.iter().enumerate() {
            let first = at == 0;
            lines.push(PreviewLine {
                author: if first { phrase(words, run.author) } else { SharedString::default() },
                stamp: if first { said(words.clock(run.at)) } else { SharedString::default() },
                said: phrase(words, *line),
                avatar: if first { avatar.clone() } else { AvatarView::default() },
            });
        }
    }
    crate::bind::rows(&models.preview, lines);
    let language_shown = crate::bind::said::language_choices(window, &models.languages);
    AppearanceView {
        preview_place: match window.preview_shown(frame) {
            screens::frame::PreviewShown::Beside => crate::PreviewPlace::Beside,
            screens::frame::PreviewShown::Under => crate::PreviewPlace::Under,
        },
        language_label: phrase(words, Phrase::LanguageLabel),
        language_shown,
        languages: ModelRc::from(models.languages.clone()),
        language_open: window.language_menu_open(),
        display_heading: phrase(words, Phrase::DisplayHeading),
        theme_label: phrase(words, Phrase::ThemeLabel),
        themes: ModelRc::from(models.themes.clone()),
        zoom_label: phrase(words, Phrase::ZoomLabel),
        zoom_percent: said(words.percent(look.zoom.percent())),
        zoom_out: phrase(words, Phrase::ZoomOut),
        zoom_in: phrase(words, Phrase::ZoomIn),
        zoom_out_enabled: look.zoom.zoomed_out().is_some(),
        zoom_in_enabled: look.zoom.zoomed_in().is_some(),
        zoom_reset: if look.zoom == Zoom::DEFAULT { SharedString::default() } else { phrase(words, Phrase::ZoomReset) },
        zoom_keys: phrase(words, Phrase::ZoomKeys),
        contrast_label: phrase(words, Phrase::MoreContrast),
        contrast: look.contrast == Contrast::More,
        messages_heading: phrase(words, Phrase::MessagesHeading),
        size_label: phrase(words, Phrase::MessageSizeLabel),
        sizes: ModelRc::from(models.sizes.clone()),
        size_names: ModelRc::from(models.size_names.clone()),
        gap_names: ModelRc::from(models.gap_names.clone()),
        size_note: said(words.say(&Sentence::MessageSizeNote(MessageSize::DEFAULT.px()))),
        gap_label: phrase(words, Phrase::RunGapLabel),
        gaps: ModelRc::from(models.gaps.clone()),
        gap_note: said(words.say(&Sentence::RunGapNote(RunGap::DEFAULT.px()))),
        previews_label: phrase(words, Phrase::ShowPreviews),
        previews_note: said(words.text(Text::ShowPreviewsNote)),
        previews: look.previews == Previews::On,
        preview_label: phrase(words, Phrase::PreviewLabel),
        preview_size: f32::from(look.messages.size.px()) * zoom,
        preview_stamp: look.messages.size.size(TypeStyle::Stamp) * zoom,
        preview_gap: f32::from(look.messages.gap.px()) * zoom,
        preview: ModelRc::from(models.preview.clone()),
    }
}

/// The page's callbacks.
pub(super) fn wire(global: &Settings<'_>, send: &Send) {
    let sent = send.clone();
    global.on_appearance_did(move |did| {
        let pick = match did {
            AppearanceDid::ZoomOut => LookPick::Zoom(ZoomPick::Out),
            AppearanceDid::ZoomIn => LookPick::Zoom(ZoomPick::In),
            AppearanceDid::ZoomReset => LookPick::Zoom(ZoomPick::Reset),
            AppearanceDid::MoreContrast => LookPick::MoreContrast,
            AppearanceDid::Previews => LookPick::Previews,
        };
        sent(WindowMessage::Look(pick));
    });
    let sent = send.clone();
    global.on_theme_picked(move |index| {
        let theme = usize::try_from(index).ok().and_then(|at| THEMES.get(at));
        if let Some(theme) = theme {
            sent(WindowMessage::Look(LookPick::Theme(*theme)));
        }
    });
    let sent = send.clone();
    global.on_size_picked(move |index| {
        let size = usize::try_from(index).ok().and_then(|at| MessageSize::all().nth(at));
        if let Some(size) = size {
            sent(WindowMessage::Look(LookPick::MessageSize(size)));
        }
    });
    let sent = send.clone();
    global.on_gap_picked(move |index| {
        let gap = usize::try_from(index).ok().and_then(|at| RunGap::all().nth(at));
        if let Some(gap) = gap {
            sent(WindowMessage::Look(LookPick::RunGap(gap)));
        }
    });
    let sent = send.clone();
    global.on_language_toggle(move || sent(LanguageSaid::Toggle.into()));
    let sent = send.clone();
    global.on_language_dismissed(move || sent(LanguageSaid::Close.into()));
    let sent = send.clone();
    global.on_language_chose(move |index| {
        if let Some(message) = crate::bind::said::language_chose(index) {
            sent(message);
        }
    });
}
