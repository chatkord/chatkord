//! The top bar across the pane and the content: the search of the open server and the controls at its end, and the
//! search layer the pill opens.

use super::Held;
use super::place_held::{face, palette, person_avatar, phrase, said, shown_colouring, shown_name, unmarked};
use crate::{
    AppWindow, Bar, BarView, CentreMark, CentreView, ControlsView, FoundCardView, FoundFileView, OfferView, SearchBody,
    SearchView, Send,
};
use screens::chat::MessageId;
use screens::{
    CallMessage, FoundIn, Over, Panel, Place, PlaceId, PlaceMessage, SearchMessage, SearchStage, Window, WindowMessage,
};
use slint::{ComponentHandle, ModelRc, SharedString, VecModel};
use std::rc::Rc;
use words::{Phrase, Sentence, Text};

/// What the bar holds that Slint may not.
pub(super) struct Kept {
    /// The server the bar is for.
    place: Option<PlaceId>,
    /// The message each card found opens.
    messages: Vec<MessageId>,
    /// The message each file found opens.
    files: Vec<MessageId>,
    /// The cards the view reads.
    cards: Rc<VecModel<FoundCardView>>,
    /// The files the view reads.
    listed: Rc<VecModel<FoundFileView>>,
    /// The offers of the state card.
    offers: Rc<VecModel<OfferView>>,
}

impl Kept {
    /// Nothing found.
    pub(super) fn new() -> Kept {
        Kept {
            place: None,
            messages: Vec::new(),
            files: Vec::new(),
            cards: Rc::new(VecModel::default()),
            listed: Rc::new(VecModel::default()),
            offers: Rc::new(VecModel::default()),
        }
    }
}

/// The state card of a search with nothing to list.
fn state(
    mark: CentreMark,
    title: SharedString,
    body: SharedString,
    offers: &Rc<VecModel<OfferView>>,
    retry: Option<SharedString>,
    waiting: SharedString,
) -> CentreView {
    super::rows(offers, retry.into_iter().map(|label| OfferView { label, primary: true }));
    CentreView { shown: true, mark, title, body, offers: ModelRc::from(offers.clone()), waiting }
}

/// The search of `place`, as the bar and its layer show it.
fn search_view(window: &Window, place: &Place, held: &Held, kept: &mut Kept) -> SearchView {
    let words = window.words();
    let Some(search) = place.search() else {
        kept.messages.clear();
        kept.files.clear();
        super::rows(&kept.cards, std::iter::empty());
        super::rows(&kept.listed, std::iter::empty());
        return SearchView::default();
    };
    let name = said(words.say(&Sentence::SearchMessages(place.server().shown().to_string())));
    let today = window.today();
    let palette = palette(held);
    let placed = |found: &screens::chat::Found| match place.found_in(found) {
        FoundIn::Channel(channel) => Some(format!("#{channel}")),
        FoundIn::Thread(channel) => Some(words.say(&Sentence::SearchInThread(channel))),
        FoundIn::Person(person) => Some(person.unwrap_or_else(|| words.phrase(Phrase::FormerMember).into_owned())),
        FoundIn::Unknown => None,
    };
    let (mut cards, mut messages) = (Vec::new(), Vec::new());
    let (mut listed, mut files) = (Vec::new(), Vec::new());
    if let SearchStage::Found { .. } = &search.stage {
        for found in search.messages() {
            let message = &found.message;
            let Some(body) = message.body.as_ref() else { continue };
            let Some(open) = place.discussion() else { continue };
            let shown = place.author(open, &message.author);
            let author = shown_name(&shown, words);
            let avatar = person_avatar(
                &author,
                shown_colouring(&shown),
                shown.picture,
                false,
                &palette,
                &mut held.pictures.borrow_mut(),
            );
            let at = screens::chat::local(message.created_at, window.zone())
                .map(|at| words.say(&Sentence::PinnedAt { at, today }))
                .unwrap_or_default();
            let text = if body.text().is_empty() {
                words.phrase(Phrase::FilesAlone).into_owned()
            } else {
                unmarked(body, false)
            };
            cards.push(FoundCardView {
                place: placed(found).map(said).unwrap_or_default(),
                name: said(&author),
                face: face(avatar, None),
                said: said(format!("{author}, {at}, {text}")),
                at: said(at),
                text: said(text),
            });
            messages.push(message.id.clone());
        }
        for file in search.files() {
            let message = &file.found.message;
            let note = screens::chat::local(message.created_at, window.zone()).map(|at| {
                words.say(&Sentence::FoundFile {
                    size: file.attached.size,
                    place: placed(file.found).unwrap_or_default(),
                    at,
                    today,
                })
            });
            listed.push(FoundFileView {
                name: said(file.attached.name.as_str()),
                jump: said(words.say(&Sentence::JumpTo(file.attached.name.as_str().to_owned()))),
                note: note.map(said).unwrap_or_default(),
                picture: file.picture(),
            });
            files.push(message.id.clone());
        }
    }
    let nothing = matches!(&search.stage, SearchStage::Found { .. }) && cards.is_empty() && listed.is_empty();
    kept.messages = messages;
    kept.files = files;
    super::rows(&kept.cards, cards);
    super::rows(&kept.listed, listed);
    let finds = said(words.text(Text::SearchFinds));
    let (body, centre) = match &search.stage {
        SearchStage::Blank => (
            SearchBody::Start,
            state(
                CentreMark::Search,
                phrase(words, Phrase::SearchStart),
                finds,
                &kept.offers,
                None,
                SharedString::default(),
            ),
        ),
        SearchStage::Found { .. } if nothing => (
            SearchBody::Nothing,
            state(
                CentreMark::Search,
                said(words.say(&Sentence::SearchNothing(search.searched().to_owned()))),
                finds,
                &kept.offers,
                None,
                SharedString::default(),
            ),
        ),
        SearchStage::Found { .. } => (SearchBody::Found, CentreView::default()),
        SearchStage::Failed { .. } => (
            SearchBody::Failed,
            state(
                CentreMark::Failed,
                phrase(words, Phrase::SearchFailed),
                SharedString::default(),
                &kept.offers,
                Some(phrase(words, Phrase::TryAgain)),
                SharedString::default(),
            ),
        ),
        SearchStage::Waiting { .. } | SearchStage::Asking(_) => (
            SearchBody::Waiting,
            state(
                CentreMark::Waiting,
                phrase(words, Phrase::SearchWaiting),
                SharedString::default(),
                &kept.offers,
                None,
                phrase(words, Phrase::SearchWaiting),
            ),
        ),
    };
    let count = |count: usize| said(words.count(u64::try_from(count).unwrap_or(u64::MAX)));
    SearchView {
        offered: true,
        open: search.open,
        name: name.clone(),
        hint: phrase(words, Phrase::SearchShortcut),
        placeholder: said(words.phrase(Phrase::SearchPlaceholder)),
        typed: said(&search.typed),
        clear: phrase(words, Phrase::ClearSearch),
        close: phrase(words, Phrase::Close),
        body,
        state: centre,
        messages_heading: said(format!("{} {}", words.phrase(Phrase::MessagesHeading), count(kept.messages.len()))),
        files_heading: said(format!("{} {}", words.phrase(Phrase::FilesHeading), count(kept.files.len()))),
        no_messages: phrase(words, Phrase::NoMessagesFound),
        no_files: phrase(words, Phrase::NoFilesFound),
        messages: ModelRc::from(kept.cards.clone()),
        files: ModelRc::from(kept.listed.clone()),
        more: if search.more() { phrase(words, Phrase::ShowMore) } else { SharedString::default() },
        jump: phrase(words, Phrase::Jump),
    }
}

/// The controls at the bar's end.
fn controls(window: &Window, place: &Place, members_open: bool) -> ControlsView {
    let words = window.words();
    let call = place.own_call();
    let chat = place.call_chat().is_some();
    ControlsView {
        members: phrase(words, if members_open { Phrase::HideMembers } else { Phrase::ShowMembers }),
        members_open,
        call: call.is_some(),
        voice: phrase(words, Phrase::VoiceOptions),
        voice_open: call.is_some_and(|call| call.open() == Some(Over::View)),
        audio: phrase(words, Phrase::AudioControls),
        audio_open: call.is_some_and(|call| call.open() == Some(Over::Audio)),
        chat: phrase(words, if chat { Phrase::HideCallChat } else { Phrase::ShowCallChat }),
        chat_open: chat,
        chat_dot: place.call_chat_dot(),
    }
}

/// Whether the members column shows beside `place`'s content now.
pub(super) fn members_shown(window: &Window, place: &Place, room: screens::frame::Room) -> bool {
    let frame = window.frame(room);
    let thread = place.thread().filter(|_| place.panel() == Panel::Discussion).map(|_| frame.thread_column());
    frame.members.is_some() && frame.members_shown(thread)
}

/// Sets the bar of `window`.
pub(super) fn show(window: &Window, ui: &AppWindow, held: &Held) {
    let mut kept = held.placed.bar.borrow_mut();
    let view = match window.open() {
        None => {
            kept.place = None;
            BarView::default()
        }
        Some(place) => {
            let room = super::room(ui.window(), held.zoom.get());
            kept.place = Some(place.id());
            let search = search_view(window, place, held, &mut kept);
            BarView { search, controls: controls(window, place, members_shown(window, place, room)) }
        }
    };
    let global = ui.global::<Bar<'_>>();
    super::update(&global.get_view(), view, |now| global.set_view(now));
}

/// The server and what `index` of `list` opens.
fn found_at(held: &Held, index: i32, files: bool) -> Option<(PlaceId, MessageId)> {
    let kept = held.placed.bar.borrow();
    let at = usize::try_from(index).ok()?;
    let id = if files { kept.files.get(at)? } else { kept.messages.get(at)? };
    Some((kept.place?, id.clone()))
}

/// The bar's own callbacks.
pub(super) fn wire(ui: &AppWindow, send: &Send, held: &Rc<Held>) {
    let global = ui.global::<Bar<'_>>();
    let at = |kept: &Held, message: SearchMessage| {
        kept.placed.bar.borrow().place.map(|id| WindowMessage::At(id, PlaceMessage::Search(message)))
    };
    let (sent, kept) = (send.clone(), held.clone());
    global.on_search_open(move || {
        if let Some(message) = at(&kept, SearchMessage::Open) {
            sent(message);
        }
    });
    let (sent, kept) = (send.clone(), held.clone());
    global.on_search_close(move || {
        if let Some(message) = at(&kept, SearchMessage::Close) {
            sent(message);
        }
    });
    let (sent, kept) = (send.clone(), held.clone());
    global.on_search_typed(move |text| {
        if let Some(message) = at(&kept, SearchMessage::Type(text.to_string())) {
            sent(message);
        }
    });
    let (sent, kept) = (send.clone(), held.clone());
    global.on_search_clear(move || {
        if let Some(message) = at(&kept, SearchMessage::Clear) {
            sent(message);
        }
    });
    let (sent, kept) = (send.clone(), held.clone());
    global.on_search_retry(move || {
        if let Some(message) = at(&kept, SearchMessage::Retry) {
            sent(message);
        }
    });
    let (sent, kept) = (send.clone(), held.clone());
    global.on_search_more(move || {
        if let Some(message) = at(&kept, SearchMessage::More) {
            sent(message);
        }
    });
    let (sent, kept) = (send.clone(), held.clone());
    global.on_jump(move |index| {
        if let Some((id, message)) = found_at(&kept, index, false) {
            sent(WindowMessage::At(id, PlaceMessage::Search(SearchMessage::OpenFound(message))));
        }
    });
    let (sent, kept) = (send.clone(), held.clone());
    global.on_jump_file(move |index| {
        if let Some((id, message)) = found_at(&kept, index, true) {
            sent(WindowMessage::At(id, PlaceMessage::Search(SearchMessage::OpenFound(message))));
        }
    });
    let sent = send.clone();
    global.on_members(move || sent(WindowMessage::ToggleMembers));
    let (sent, kept) = (send.clone(), held.clone());
    global.on_voice(move || {
        if let Some(id) = kept.placed.bar.borrow().place {
            sent(WindowMessage::At(id, PlaceMessage::Call(CallMessage::ViewMenu)));
        }
    });
    let (sent, kept) = (send.clone(), held.clone());
    global.on_audio(move || {
        if let Some(id) = kept.placed.bar.borrow().place {
            sent(WindowMessage::At(id, PlaceMessage::Call(CallMessage::AudioControls)));
        }
    });
    let sent = send.clone();
    global.on_chat(move || sent(WindowMessage::ToggleCallChat));
}
