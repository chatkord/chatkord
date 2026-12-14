//! What the settings pages draw alike: a picture row, a colour picker, and the message a page of the open server sends.

use super::{phrase, said};
use crate::bind::Held;
use crate::{AvatarView, ColourAct, ColourPickerView, OfferView, PictureRowView, SlateView};
use screens::colour::{Message as PickMessage, Picker, rgb};
use screens::picture_row::{Doing, PictureRow};
use screens::{PageMessage, PlaceMessage, Slate, Window, WindowMessage};
use slint::{SharedString, VecModel};
use std::rc::Rc;
use words::{Phrase, Words};

/// What a page of the open server sends: `message`, as that place's.
pub(super) fn page(held: &Held, message: PageMessage) -> Option<WindowMessage> {
    let id = held.settings.place.get()?;
    Some(WindowMessage::At(id, PlaceMessage::Page(message)))
}

/// `message` sent as the open place's page message, when a place is open.
pub(super) fn send_page(held: &Held, send: &crate::Send, message: PageMessage) {
    if let Some(message) = page(held, message) {
        send(message);
    }
}

/// `slate` as the status slate of a settings page, its buttons in `offers`.
pub(super) fn slate(slate: &Slate, window: &Window, offers: &Rc<VecModel<OfferView>>) -> SlateView {
    crate::bind::place::centre(slate, window, offers).0
}

/// The row of a picture for `avatar`, with the buttons of `row`.
pub(in crate::bind) fn picture_row(row: &PictureRow, avatar: AvatarView, words: &Words) -> PictureRowView {
    let busy = row.doing() != Doing::Nothing;
    let held = row.held().is_some();
    PictureRowView {
        avatar,
        uploading: if row.doing() == Doing::Uploading {
            phrase(words, Phrase::Uploading)
        } else {
            SharedString::default()
        },
        choose: phrase(words, if held { Phrase::ChangePicture } else { Phrase::ChoosePicture }),
        remove: if held { phrase(words, Phrase::RemovePicture) } else { SharedString::default() },
        busy,
        refusal: row.refused().map(|refused| said(words.say(&refused.sentence()))).unwrap_or_default(),
    }
}

/// The row of a picture whose buttons have words of their own, `choose` always and `remove` while one is held.
pub(super) fn named_picture_row(
    row: &PictureRow,
    avatar: AvatarView,
    choose: Phrase,
    remove: Phrase,
    words: &Words,
) -> PictureRowView {
    let mut view = picture_row(row, avatar, words);
    view.choose = phrase(words, choose);
    if row.held().is_some() {
        view.remove = phrase(words, remove);
    }
    view
}

/// A fraction of the picker's range in the single precision a drawn handle needs.
#[expect(
    clippy::cast_possible_truncation,
    reason = "a fraction of 0 to 1 is no less exact in single precision than it is drawn"
)]
fn single(fraction: f64) -> f32 {
    fraction as f32
}

/// The picker of `picker`, called `name`, with `help` under its swatch.
pub(in crate::bind) fn colour_picker(
    name: SharedString,
    help: SharedString,
    picker: &Picker,
    words: &Words,
) -> ColourPickerView {
    let hsv = picker.hsv();
    let picked = rgb(picker.picked());
    ColourPickerView {
        name,
        help,
        swatch: crate::bind::said::rgb(picked),
        ink: crate::bind::said::rgb(design::readable_on(picked)),
        written: said(picker.picked().to_string()),
        open: picker.is_open(),
        hue: single(hsv.hue / 360.0),
        saturation: single(hsv.saturation),
        value: single(hsv.value),
        hex: said(picker.typed()),
        hex_invalid: picker.typed_refused(),
        hex_hint: phrase(words, Phrase::ColourHexHint),
        open_label: phrase(words, Phrase::ColourOpen),
        area_label: phrase(words, Phrase::ColourArea),
        hue_label: phrase(words, Phrase::ColourHue),
        hex_label: phrase(words, Phrase::ColourHex),
        reset: phrase(words, Phrase::Reset),
        done: phrase(words, Phrase::Done),
    }
}

/// What a picker's `act` with its point and text is, as the picker's own message.
pub(in crate::bind) fn pick(act: ColourAct, x: f32, y: f32, text: &str) -> PickMessage {
    match act {
        ColourAct::Toggle => PickMessage::Toggle,
        ColourAct::Area => PickMessage::Area { x: f64::from(x), y: f64::from(y) },
        ColourAct::Hue => PickMessage::Hue(f64::from(x)),
        ColourAct::Typed => PickMessage::Typed(text.to_string()),
        ColourAct::Reset => PickMessage::Reset,
        ColourAct::Done => PickMessage::Done,
    }
}

/// A page's main action on the heading line.
pub(super) struct Action {
    /// Its words.
    pub(super) label: SharedString,
    /// Whether it can be pressed now.
    pub(super) enabled: bool,
    /// What it sends.
    pub(super) message: WindowMessage,
}

impl Action {
    /// An action that can be pressed.
    pub(super) fn of(label: SharedString, message: WindowMessage) -> Action {
        Action { label, enabled: true, message }
    }
}

/// What a server's page adds to the settings' heading line: a main action, or a Back in place of its title, each with
/// the message it sends, and a note beside the action.
#[derive(Default)]
pub(super) struct Chrome {
    /// The page's main action, such as Create role, and another beside it.
    pub(super) action: Option<Action>,
    pub(super) also: Option<Action>,
    /// The heading's Back to the page's list, in place of its title.
    pub(super) back: Option<(SharedString, WindowMessage)>,
    /// What the page says of itself under its heading.
    pub(super) description: SharedString,
    /// What is said beside the action, and whether it warns.
    pub(super) note: SharedString,
    pub(super) warns: bool,
}
