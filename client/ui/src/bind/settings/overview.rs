//! Server settings › Overview: the picture, the name and the colour, what the server offers, and where it is hosted.

use super::shared::{self, colour_picker, picture_row, send_page};
use super::{phrase, said};
use crate::bind::Held;
use crate::bind::place_held::rgb;
use crate::picture::Painted;
use crate::{
    AppWindow, AvatarView, FeatureView, HostingFieldView, HostingShows, NoteTone, NoteView, OverviewDid, OverviewSheet,
    OverviewSheetView, Send,
};
use proto::rules::Switch;
use screens::hosting::{AddressLine, Field, Fields, Message as HostingMessage};
use screens::picture_row::{Doing, Message as RowMessage};
use screens::{FieldSaid, Loaded, NameFieldMessage, Overview, OverviewMessage, PageMessage, Place, Window};
use slint::{ComponentHandle, ModelRc, SharedString, VecModel};
use std::cell::RefCell;
use std::rc::Rc;
use words::{Phrase, Sentence, Words};

/// The page's lists, and what pressing each switch of the first asks.
pub(super) struct Models {
    features: Rc<VecModel<FeatureView>>,
    asks: RefCell<Vec<Option<(Switch, bool)>>>,
    numbers: Rc<VecModel<HostingFieldView>>,
}

impl Models {
    pub(super) fn new() -> Models {
        Models {
            features: Rc::new(VecModel::default()),
            asks: RefCell::new(Vec::new()),
            numbers: Rc::new(VecModel::default()),
        }
    }
}

/// The server's picture as the row shows it: its file where the row holds one, else its letter on the colour being
/// picked, so the pick shows where it will be seen.
fn avatar(place: &Place, open: &Overview, held: &Held) -> AvatarView {
    let name = place.server().shown();
    let picked = screens::colour::rgb(open.colour().picked());
    let busy = open.picture().doing() != Doing::Nothing;
    let slot = open.picture().held().map(|picture| {
        held.pictures.borrow_mut().slot(&Painted::Picture { picture, radius: design::RAIL_RADIUS, faint: busy })
    });
    AvatarView {
        name: said(name),
        letters: said(screens::initials(name).chars().take(1).collect::<String>()),
        fill: rgb(picked),
        ink: rgb(design::readable_on(picked)),
        square: true,
        faint: 1.0,
        pictured: slot.is_some(),
        picture: slot.unwrap_or_default(),
    }
}

/// A hosting field as the form shows it.
fn field(fields: &Fields, field: Field, words: &Words) -> HostingFieldView {
    let note = fields.said(field);
    let unlimited = fields.unlimited(field);
    let (name, unit) = match field {
        Field::Address => (Phrase::PublicAddress, None),
        Field::Number(number) => (Phrase::hosting_label(number), (!unlimited).then_some(Phrase::UnitMb)),
    };
    HostingFieldView {
        name: phrase(words, name),
        aside: if matches!(field, Field::Number(_)) && field.optional() {
            phrase(words, Phrase::Optional)
        } else {
            SharedString::default()
        },
        text: said(fields.typed(field)),
        placeholder: if unlimited { phrase(words, Phrase::NoLimit) } else { SharedString::default() },
        unit: unit.map(|unit| phrase(words, unit)).unwrap_or_default(),
        invalid: note.as_ref().is_some_and(FieldSaid::refuses),
        note: crate::bind::said::note(note.as_ref(), words),
        mono: field == Field::Address,
    }
}

/// The page of `place`, open on `open`.
pub(super) fn view(window: &Window, place: &Place, open: &Overview, models: &Models, held: &Held) -> OverviewSheetView {
    let words = window.words();
    let name_said = open.name().note().said(place.server().shown());
    let toggles = open.switches();
    crate::bind::rows(
        &models.features,
        toggles.iter().map(|toggle| {
            let (name, line) = Phrase::switch(toggle.switch());
            crate::FeatureView {
                label: phrase(words, name),
                note: phrase(words, line),
                on: toggle.on(),
                enabled: !toggle.asking(),
            }
        }),
    );
    *models.asks.borrow_mut() =
        toggles.iter().map(|toggle| (!toggle.asking()).then_some((toggle.switch(), !toggle.on()))).collect();
    let refused = toggles.iter().find_map(|toggle| toggle.refused());
    let mut view = OverviewSheetView {
        server_heading: phrase(words, Phrase::ServerHeading),
        picture_label: phrase(words, Phrase::PictureLabel),
        picture: picture_row(open.picture(), avatar(place, open, held), words),
        name_label: phrase(words, Phrase::ServerName),
        name: said(open.name().typed()),
        name_placeholder: said(place.server().host()),
        name_note: crate::bind::said::note(name_said.as_ref(), words),
        name_invalid: name_said.as_ref().is_some_and(FieldSaid::refuses),
        colour: colour_picker(phrase(words, Phrase::ColourLabel), SharedString::default(), open.colour(), words),
        features_heading: phrase(words, Phrase::Features),
        features: ModelRc::from(models.features.clone()),
        features_refusal: refused.map(|failed| said(words.say(&words::failure::said(failed)))).unwrap_or_default(),
        features_note: phrase(words, Phrase::SwitchesNote),
        hosting_heading: phrase(words, Phrase::Hosting),
        hosting: HostingShows::Loading,
        try_again: phrase(words, Phrase::TryAgain),
        files_line: phrase(words, Phrase::HostingFilesLine),
        numbers: ModelRc::from(models.numbers.clone()),
        ..OverviewSheetView::default()
    };
    match open.hosting().facts() {
        Loaded::Loading => {}
        Loaded::Failed(_) => {
            view.hosting = HostingShows::Failed;
            view.hosting_failed = said(words.say(&Sentence::NoAnswer(place.server().shown().to_string())));
        }
        Loaded::Ready(fields) => {
            view.hosting = HostingShows::Ready;
            view.address = field(fields, Field::Address, words);
            let line = fields.address_line();
            view.address_note = NoteView {
                tone: if line == AddressLine::Empty { NoteTone::Warning } else { NoteTone::Help },
                said: said(words.said(&line.said())),
            };
            crate::bind::rows(&models.numbers, Field::NUMBERS.map(|number| field(fields, number, words)));
        }
    }
    view
}

/// The field at `index` of the form: the address first, then the numbers.
fn hosting_field(index: i32) -> Option<Field> {
    usize::try_from(index).ok().and_then(|at| Field::ALL.get(at).copied())
}

/// The page's callbacks.
pub(super) fn wire(ui: &AppWindow, send: &Send, held: &Rc<Held>) {
    let global = ui.global::<OverviewSheet<'_>>();
    let (sent, kept) = (send.clone(), held.clone());
    global.on_did(move |did| {
        let message = match did {
            OverviewDid::PictureChoose => PageMessage::Picture(RowMessage::Choose),
            OverviewDid::PictureRemove => PageMessage::Picture(RowMessage::Remove),
            OverviewDid::NameSave => PageMessage::Overview(OverviewMessage::Name(NameFieldMessage::Save)),
            OverviewDid::HostingReload => PageMessage::Overview(OverviewMessage::Hosting(HostingMessage::Reload)),
        };
        send_page(&kept, &sent, message);
    });
    let (sent, kept) = (send.clone(), held.clone());
    global.on_name_edited(move |text| {
        let typed = NameFieldMessage::Typed(text.to_string());
        send_page(&kept, &sent, PageMessage::Overview(OverviewMessage::Name(typed)));
    });
    let (sent, kept) = (send.clone(), held.clone());
    global.on_colour(move |act, x, y, text| {
        let message = OverviewMessage::Colour(shared::pick(act, x, y, &text));
        send_page(&kept, &sent, PageMessage::Overview(message));
    });
    let (sent, kept) = (send.clone(), held.clone());
    global.on_feature_toggled(move |index| {
        let asked = usize::try_from(index).ok().and_then(|at| kept.settings.overview.asks.borrow().get(at).copied());
        if let Some(Some((switch, on))) = asked {
            send_page(&kept, &sent, PageMessage::Overview(OverviewMessage::Switch(switch, on)));
        }
    });
    let (sent, kept) = (send.clone(), held.clone());
    global.on_hosting_edited(move |index, text| {
        if let Some(field) = hosting_field(index) {
            let typed = HostingMessage::Typed(field, text.to_string());
            send_page(&kept, &sent, PageMessage::Overview(OverviewMessage::Hosting(typed)));
        }
    });
    let (sent, kept) = (send.clone(), held.clone());
    global.on_hosting_saved(move |index| {
        if let Some(field) = hosting_field(index) {
            send_page(&kept, &sent, PageMessage::Overview(OverviewMessage::Hosting(HostingMessage::Save(field))));
        }
    });
}
