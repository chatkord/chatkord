//! Server settings › Overview: the icon, the colour, the name and the banner, what the server offers, and the owner's
//! transfer of it.

use super::shared::{self, colour_picker, named_picture_row, send_page};
use super::{phrase, said};
use crate::bind::Held;
use crate::bind::place_held::{Colouring, palette, person_avatar, rgb, standing};
use crate::picture::Painted;
use crate::{
    AppWindow, AvatarView, CandidateView, FeatureView, NoteTone, NoteView, OverviewDid, OverviewSheet,
    OverviewSheetView, Send,
};
use proto::rules::Switch;
use screens::picture_row::{Doing, Message as RowMessage};
use screens::{NameProblem, Overview, OverviewMessage, PageMessage, Place, Stand, TransferMessage, Window};
use slint::{ComponentHandle, ModelRc, SharedString, VecModel};
use std::cell::RefCell;
use std::rc::Rc;
use terms::MemberId;
use words::{Phrase, Sentence};

/// The page's lists, and what pressing each switch and each member offered asks.
pub(super) struct Models {
    features: Rc<VecModel<FeatureView>>,
    asks: RefCell<Vec<Option<(Switch, bool)>>>,
    candidates: Rc<VecModel<CandidateView>>,
    members: RefCell<Vec<MemberId>>,
}

impl Models {
    pub(super) fn new() -> Models {
        Models {
            features: Rc::new(VecModel::default()),
            asks: RefCell::new(Vec::new()),
            candidates: Rc::new(VecModel::default()),
            members: RefCell::new(Vec::new()),
        }
    }
}

/// The server's picture as the row shows it: its file where the row holds one, else its letter on the colour being
/// picked, so the pick shows where it will be seen.
fn avatar(place: &Place, open: &Overview, held: &Held) -> AvatarView {
    let name = place.server().shown();
    let picked = screens::colour::rgb(open.colour().picked());
    let busy = open.picture().doing() != Doing::Nothing;
    let (glyph, letters, letters_share) = standing(Stand::server(name));
    let slot = open.picture().held().map(|picture| {
        held.pictures.borrow_mut().slot(&Painted::Picture { picture, radius: design::Radius::Full, faint: busy })
    });
    AvatarView {
        name: said(name),
        letters,
        letters_share,
        glyph,
        fill: rgb(picked),
        ink: rgb(design::readable_on(picked)),
        square: false,
        faint: 1.0,
        pictured: slot.is_some(),
        picture: slot.unwrap_or_default(),
    }
}

/// The banner as its row shows it: its file where the row holds one, else the server's colour.
fn banner(place: &Place, open: &Overview, held: &Held) -> AvatarView {
    let busy = open.banner().doing() != Doing::Nothing;
    let slot = open.banner().held().map(|picture| {
        held.pictures.borrow_mut().slot(&Painted::Picture { picture, radius: design::Radius::None, faint: busy })
    });
    AvatarView { pictured: slot.is_some(), picture: slot.unwrap_or_default(), ..avatar(place, open, held) }
}

/// The page of `place`, open on `open`.
pub(super) fn view(window: &Window, place: &Place, open: &Overview, models: &Models, held: &Held) -> OverviewSheetView {
    let words = window.words();
    let toggles = open.switches();
    crate::bind::rows(
        &models.features,
        toggles.iter().map(|(switch, on)| {
            let (name, line) = Phrase::switch(*switch);
            FeatureView { label: phrase(words, name), note: said(words.text(line)), on: *on, enabled: true }
        }),
    );
    *models.asks.borrow_mut() = toggles.iter().map(|(switch, on)| Some((*switch, !on))).collect();
    let name_note = open.name_problem().map(|problem| NoteView {
        tone: NoteTone::Refusal,
        said: match problem {
            NameProblem::TooLong => said(words.say(&Sentence::TextTooLong)),
            NameProblem::Characters => phrase(words, Phrase::PlainTextOnly),
        },
    });
    let colours = palette(held);
    let me = place.me();
    let people: Vec<(MemberId, String)> =
        place.directory().people().map(|(id, named)| (id.clone(), named.name.clone())).collect();
    let found = me
        .map(|me| {
            open.transfer().candidates(people.iter().map(|(id, name)| (id, name.as_str())), me, place.role_place())
        })
        .unwrap_or_default();
    let face = |id: &MemberId, name: &str, held: &Held| {
        let picked = place.directory().person(id).and_then(|person| person.colour);
        CandidateView {
            name: said(name),
            avatar: person_avatar(
                name,
                Colouring::Called(screens::colour_of(id, picked)),
                place.picture_of(id),
                false,
                &colours,
                &mut held.pictures.borrow_mut(),
            ),
        }
    };
    crate::bind::rows(&models.candidates, found.iter().map(|one| face(&one.id, &one.name, held)));
    *models.members.borrow_mut() = found.iter().map(|one| one.id.clone()).collect();
    let picked = open.transfer().picked().and_then(|id| place.name_of(id).map(|name| face(id, &name, held)));
    let owner = place.role_place().is_owner();
    OverviewSheetView {
        branding_heading: phrase(words, Phrase::Branding),
        icon_label: phrase(words, Phrase::IconLabel),
        picture: named_picture_row(
            open.picture(),
            avatar(place, open, held),
            Phrase::UploadIcon,
            Phrase::Remove,
            words,
        ),
        banner_label: phrase(words, Phrase::BannerLabel),
        banner: named_picture_row(
            open.banner(),
            banner(place, open, held),
            Phrase::UploadBanner,
            Phrase::Remove,
            words,
        ),
        name_label: phrase(words, Phrase::ServerNameLabel),
        name: said(open.name()),
        name_placeholder: phrase(words, Phrase::ServerNamePlaceholder),
        name_invalid: name_note.is_some(),
        name_note: name_note.unwrap_or_default(),
        colour: colour_picker(phrase(words, Phrase::ColourLabel), SharedString::default(), open.colour(), words),
        features_heading: phrase(words, Phrase::Features),
        features: ModelRc::from(models.features.clone()),
        features_note: phrase(words, Phrase::SwitchesNote),
        transfer: owner,
        transfer_heading: phrase(words, Phrase::TransferServerOwnership),
        transfer_note: said(words.text(words::Text::TransferOwnershipNote)),
        transfer_query: said(open.transfer().query()),
        transfer_placeholder: phrase(words, Phrase::SearchMembers),
        transfer_clear: phrase(words, Phrase::ClearSearch),
        candidates: ModelRc::from(models.candidates.clone()),
        transfer_none: if found.is_empty() && !open.transfer().query().is_empty() {
            phrase(words, Phrase::NoMatches)
        } else {
            SharedString::default()
        },
        has_picked: picked.is_some(),
        picked: picked.unwrap_or_default(),
        unpick: phrase(words, Phrase::Remove),
        transfer_button: phrase(words, Phrase::TransferOwnership),
        ..OverviewSheetView::default()
    }
}

/// The page's callbacks.
pub(super) fn wire(ui: &AppWindow, send: &Send, held: &Rc<Held>) {
    let global = ui.global::<OverviewSheet<'_>>();
    let (sent, kept) = (send.clone(), held.clone());
    global.on_did(move |did| {
        let message = match did {
            OverviewDid::PictureChoose => PageMessage::Picture(RowMessage::Choose),
            OverviewDid::PictureRemove => PageMessage::Picture(RowMessage::Remove),
            OverviewDid::BannerChoose => PageMessage::Overview(OverviewMessage::Banner(RowMessage::Choose)),
            OverviewDid::BannerRemove => PageMessage::Overview(OverviewMessage::Banner(RowMessage::Remove)),
            OverviewDid::Unpick => PageMessage::Overview(OverviewMessage::Transfer(TransferMessage::Unpick)),
            OverviewDid::Transfer => PageMessage::Overview(OverviewMessage::Transfer(TransferMessage::Ask)),
        };
        send_page(&kept, &sent, message);
    });
    let (sent, kept) = (send.clone(), held.clone());
    global.on_name_edited(move |text| {
        send_page(&kept, &sent, PageMessage::Overview(OverviewMessage::Name(text.to_string())));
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
    global.on_query_edited(move |text| {
        let message = OverviewMessage::Transfer(TransferMessage::Query(text.to_string()));
        send_page(&kept, &sent, PageMessage::Overview(message));
    });
    let (sent, kept) = (send.clone(), held.clone());
    global.on_candidate_chose(move |index| {
        let member =
            usize::try_from(index).ok().and_then(|at| kept.settings.overview.members.borrow().get(at).cloned());
        if let Some(member) = member {
            let message = OverviewMessage::Transfer(TransferMessage::Pick(member));
            send_page(&kept, &sent, PageMessage::Overview(message));
        }
    });
}
