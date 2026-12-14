//! Settings › Appearance: the preview of messages as they are drawn now; the rest of the page is the generic rows.

use super::{phrase, said};
use crate::bind::Held;
use crate::bind::place_held::{face, palette};
use crate::{AvatarView, MessageRowView, PreviewCardView, TimelineRow};
use screens::Window;
use screens::chat::{Around, Body};
use slint::{ModelRc, SharedString, VecModel};
use std::rc::Rc;
use words::Phrase;

/// The preview's rows, which change one by one.
pub(super) struct Models {
    preview: Rc<VecModel<MessageRowView>>,
}

impl Models {
    pub(super) fn new() -> Models {
        Models { preview: Rc::new(VecModel::default()) }
    }
}

/// The preview for `window`, its messages by `author` (their name and picture), its gaps zoomed by `zoom`.
pub(super) fn view(
    window: &Window,
    models: &Models,
    held: &Held,
    zoom: f32,
    author: Option<(&str, AvatarView)>,
) -> PreviewCardView {
    let words = window.words();
    let look = window.look();
    let (name, avatar) =
        author.map_or((SharedString::default(), AvatarView::default()), |(name, avatar)| (said(name), avatar));
    let hidden = words.phrase(Phrase::SpoilerHidden);
    let around = Around {
        opens: &|_| false,
        colour: &|_| None,
        revealed: &|_| false,
        pictured: &|_| false,
        hidden: &hidden,
        time: &|_| None,
    };
    let colours = palette(held);
    let rows: Vec<MessageRowView> = screens::preview()
        .enumerate()
        .map(|(index, message)| {
            let made = super::super::place_body::made(
                format!("preview:{index}"),
                &Body::plain(words.phrase(message.said)),
                &around,
                &colours,
                &|_| None,
            );
            let stamp = words.clock(message.at);
            let body_said = said(made.said);
            MessageRowView {
                key: said(format!("preview:{index}")),
                kind: TimelineRow::Message,
                starts_run: message.starts_run,
                spaced: message.starts_run && index > 0,
                author: name.clone(),
                face: face(avatar.clone(), None),
                stamp: said(&stamp),
                said: said(format!("{name}, {stamp}, {body_said}")),
                body_key: SharedString::from(made.key),
                body_revision: made.revision,
                body_said,
                has_body: true,
                ..MessageRowView::default()
            }
        })
        .collect();
    crate::bind::rows(&models.preview, rows);
    PreviewCardView {
        label: phrase(words, Phrase::PreviewLabel),
        factor: look.messages.size.factor(),
        gap: look.messages.gap.space() * zoom,
        rows: ModelRc::from(models.preview.clone()),
    }
}
