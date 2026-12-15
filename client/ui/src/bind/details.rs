//! A phone's channel or conversation sheet: what the window's `details` says, and the presses it sends back.

use super::Held;
use super::place_held::{Colouring, face, palette, person_avatar, phrase, said};
use crate::{
    AppWindow, Details, DetailsTab as SheetTab, DetailsView as Sheet, DiscussionSlot, FaceView, PinsView, Send,
    SheetPersonView,
};
use screens::{
    DetailsMessage, DetailsSubject, DetailsTab, PersonFrom, PlaceId, RosterLine, StatusWord, Window, WindowMessage,
};
use slint::{ComponentHandle, ModelRc, SharedString, VecModel};
use std::rc::Rc;
use terms::MemberId;
use words::{Phrase, Sentence};

/// What the sheet holds that Slint may not: a conversation's people and whose line each is.
pub(super) struct Kept {
    /// The server the people are at.
    place: Option<PlaceId>,
    /// Whose line each is; none for a heading.
    ids: Vec<Option<MemberId>>,
    /// The lines the view reads.
    people: Rc<VecModel<SheetPersonView>>,
}

impl Kept {
    /// Nothing shown yet.
    pub(super) fn new() -> Kept {
        Kept { place: None, ids: Vec::new(), people: Rc::new(VecModel::default()) }
    }
}

/// Sets the sheet of `window`; `pins` are its discussion's, which its Pins tab lists in place of the popover, acted on
/// in `slot`.
pub(super) fn show(window: &Window, ui: &AppWindow, held: &Held, (pins, slot): (PinsView, DiscussionSlot)) {
    let words = window.words();
    let mut kept = held.placed.details.borrow_mut();
    let lines = people(window, held, &mut kept);
    super::rows(&kept.people, lines);
    let view = match window.details() {
        None => Sheet::default(),
        Some(shown) => {
            let (title, private, kind, topic, person, face) = match &shown.subject {
                DetailsSubject::Channel { private, kind, topic } => (
                    Sentence::ChannelDetails(shown.name.clone()),
                    *private,
                    phrase(words, *kind),
                    topic.as_deref().map(said).unwrap_or_default(),
                    false,
                    FaceView::default(),
                ),
                DetailsSubject::Person(who) => (
                    Sentence::DirectMessageDetails(shown.name.clone()),
                    false,
                    SharedString::default(),
                    SharedString::default(),
                    true,
                    person_face(window, held, shown.open.place, &shown.name, who.as_ref()),
                ),
            };
            Sheet {
                open: true,
                title: said(words.say(&title)),
                name: said(&shown.name),
                private,
                kind,
                close: phrase(words, Phrase::Close),
                topic,
                person,
                face,
                people: ModelRc::from(kept.people.clone()),
                unfolded: shown.open.unfolded,
                expand: phrase(words, Phrase::ExpandChannelTopic),
                collapse: phrase(words, Phrase::CollapseChannelTopic),
                bell: shown.muted.is_some(),
                muted: shown.muted == Some(true),
                mute: phrase(words, if shown.muted == Some(true) { Phrase::UnmuteAction } else { Phrase::MuteAction }),
                search: shown.search,
                search_label: phrase(words, Phrase::SearchAction),
                more: phrase(words, Phrase::MoreActions),
                tab: match shown.open.tab {
                    DetailsTab::Members => SheetTab::Members,
                    DetailsTab::Pins => SheetTab::Pins,
                },
                members: phrase(words, Phrase::Members),
                pins_label: phrase(words, Phrase::Pins),
                sections: phrase(words, Phrase::ChannelDetailsSections),
                pins,
                slot,
            }
        }
    };
    let global = ui.global::<Details<'_>>();
    super::update(&global.get_view(), view, |now| global.set_view(now));
}

/// The sheet's callbacks.
pub(super) fn wire(ui: &AppWindow, send: &Send, held: &Rc<Held>) {
    let global = ui.global::<Details<'_>>();
    let act = |send: &Send| {
        let send = send.clone();
        move |message| send(WindowMessage::DetailsAct(message))
    };
    let sent = act(send);
    global.on_tab(move |tab| {
        sent(DetailsMessage::Tab(match tab {
            SheetTab::Members => DetailsTab::Members,
            SheetTab::Pins => DetailsTab::Pins,
        }));
    });
    let sent = act(send);
    global.on_fold(move || sent(DetailsMessage::Fold));
    let sent = act(send);
    global.on_bell(move || sent(DetailsMessage::Bell));
    let sent = act(send);
    global.on_search(move || sent(DetailsMessage::Search));
    let sent = act(send);
    global.on_more(move || sent(DetailsMessage::More));
    let sent = send.clone();
    global.on_close(move || sent(WindowMessage::CloseMenu));
    let sent = act(send);
    global.on_topic(move || sent(DetailsMessage::Topic));
    let (sent, kept) = (send.clone(), held.clone());
    global.on_person(move |index| {
        let kept = kept.placed.details.borrow();
        let Some(id) = kept.place else { return };
        let Some(Some(user_id)) = usize::try_from(index).ok().and_then(|at| kept.ids.get(at)) else { return };
        sent(WindowMessage::Person(id, user_id.clone(), PersonFrom::Press));
    });
}

/// The lines of a conversation's people, as the members column builds its own, the account's own marked; none for a
/// channel's sheet or none open.
fn people(window: &Window, held: &Held, kept: &mut Kept) -> Vec<SheetPersonView> {
    let (Some(roster), Some(open)) = (window.details_people(), window.details()) else {
        kept.place = None;
        kept.ids.clear();
        return Vec::new();
    };
    let me = place_of(window, open.open.place).and_then(screens::Place::me);
    let palette = palette(held);
    let you = phrase(window.words(), Phrase::YouMarked);
    kept.place = Some(open.open.place);
    kept.ids = roster
        .lines
        .iter()
        .map(|line| match line {
            RosterLine::Heading(..) => None,
            RosterLine::Member(member) => Some(member.user_id.clone()),
        })
        .collect();
    roster
        .lines
        .iter()
        .zip(&kept.ids)
        .map(|(line, user_id)| SheetPersonView {
            line: super::members::build(line, window.words(), &palette, held).0,
            after: if user_id.as_ref().is_some_and(|id| Some(id) == me) {
                you.clone()
            } else {
                SharedString::default()
            },
        })
        .collect()
}

/// The other person's picture and status dot, as the header shows them; the plain picture for someone gone.
fn person_face(window: &Window, held: &Held, id: PlaceId, name: &str, who: Option<&MemberId>) -> FaceView {
    let place = place_of(window, id);
    let colouring = who.map_or(Colouring::Plain, |user_id| {
        let picked = place.and_then(|place| place.directory().person(user_id)).and_then(|person| person.colour);
        Colouring::Called(screens::colour_of(user_id, picked))
    });
    let picture = who.and_then(|user_id| place.and_then(|place| place.picture_of(user_id)));
    let avatar = person_avatar(name, colouring, picture, false, &palette(held), &mut held.pictures.borrow_mut());
    let status = who.and_then(|user_id| place.map(|place| StatusWord::of(place.directory().presence(user_id))));
    face(avatar, status)
}

/// The server `id`, while the window holds it.
fn place_of(window: &Window, id: PlaceId) -> Option<&screens::Place> {
    window.places().iter().find(|place| place.id() == id)
}
