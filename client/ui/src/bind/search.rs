//! The search of the open server: the field in each header's toolbar and the results column it opens.

use super::Held;
use super::marked::{marked, plain};
use super::place_held::{Colouring, face, palette, person_avatar, phrase, said, shown_colouring, shown_name, unmarked};
use crate::{
    AppWindow, FoundCardView, FoundFileView, OfferView, SearchBody, SearchView, Send, ServerSearch, SlateMark,
    SlateReach, SlateView, SuggestKind, SuggestRow, SuggestView,
};
use screens::chat::MessageId;
use screens::chat::{Day, Entry, Key, Section};
use screens::{FoundIn, Pane, Place, PlaceId, PlaceMessage, SearchMessage, SearchStage, Walk, Window, WindowMessage};
use slint::{ComponentHandle, ModelRc, SharedString, VecModel};
use std::rc::Rc;
use words::{Phrase, Sentence, Text};

/// What the search holds that Slint may not.
pub(super) struct Kept {
    /// The server the search is of, and the pane it searches.
    place: Option<(PlaceId, Pane)>,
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
    /// The suggestions under the field.
    suggested: Rc<VecModel<SuggestRow>>,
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
            suggested: Rc::new(VecModel::default()),
        }
    }
}

/// The state card of a search with nothing to list.
fn state(
    mark: SlateMark,
    title: SharedString,
    body: SharedString,
    offers: &Rc<VecModel<OfferView>>,
    retry: Option<SharedString>,
    waiting: SharedString,
) -> SlateView {
    super::rows(offers, retry.into_iter().map(|label| OfferView { label, primary: true }));
    SlateView {
        shown: true,
        reach: SlateReach::Panel,
        mark,
        title,
        body,
        offers: ModelRc::from(offers.clone()),
        waiting,
    }
}

/// What a key says about its value, under the key in the list of keys.
fn hint(key: Key) -> Option<Phrase> {
    match key {
        Key::From => Some(Phrase::HintUser),
        Key::Has => Some(Phrase::HintHas),
        Key::Before | Key::On | Key::During | Key::After => Some(Phrase::HintDate),
        Key::In => Some(Phrase::HintChannel),
        Key::Pinned => Some(Phrase::HintPinned),
        _ => None,
    }
}

/// The suggestions of the field, and where the caret goes after one is taken.
fn suggest_view(
    window: &Window,
    (place, pane): (&Place, Pane),
    held: &Held,
    kept: &mut Kept,
) -> (SuggestView, Option<i32>) {
    let words = window.words();
    let Some(search) = place.search_of(pane) else { return (SuggestView::default(), None) };
    let at = search.place.and_then(|chars| {
        let byte = search.typed.char_indices().nth(chars).map_or(search.typed.len(), |(byte, _)| byte);
        i32::try_from(byte).ok()
    });
    let Some(shown) = place.suggestions(pane, window.wall().unwrap_or_default()) else {
        super::rows(&kept.suggested, std::iter::empty());
        return (SuggestView::default(), at);
    };
    let palette = palette(held);
    let (kind, heading) = match shown.section {
        Section::Filters => (SuggestKind::Filters, Phrase::SuggestFilters),
        Section::Users => (SuggestKind::Users, Phrase::SuggestUsers),
        Section::Channels => (SuggestKind::Channels, Phrase::Channels),
        Section::Dates => (SuggestKind::Dates, Phrase::SuggestDates),
        Section::Values => (SuggestKind::Values, Phrase::SuggestValues),
    };
    let row = |label: String, hint: String| SuggestRow {
        said: said(if hint.is_empty() { label.clone() } else { format!("{label}, {hint}") }),
        label: said(label),
        hint: said(hint),
        face: Default::default(),
        active: false,
        recent: false,
    };
    let rows: Vec<SuggestRow> = shown
        .entries
        .iter()
        .map(|entry| match entry {
            Entry::Filter(key) => {
                let note = hint(*key).map(|phrase| words.phrase(phrase).into_owned());
                row(format!("{}:", key.text()), note.unwrap_or_default())
            }
            Entry::Member { id, name } => {
                let colouring =
                    Colouring::Called(screens::colour_of(id, place.directory().person(id).and_then(|one| one.colour)));
                let avatar = person_avatar(
                    name,
                    colouring,
                    place.picture_of(id),
                    false,
                    &palette,
                    &mut held.pictures.borrow_mut(),
                );
                SuggestRow { face: face(avatar, None), ..row(name.clone(), String::new()) }
            }
            Entry::Channel { name, .. } => row(name.clone(), String::new()),
            Entry::Date { day, value } => match day {
                Some(day) => {
                    let label = match day {
                        Day::Today => Phrase::DayToday,
                        Day::Yesterday => Phrase::DayYesterday,
                        Day::Now => Phrase::DayNow,
                    };
                    row(words.phrase(label).into_owned(), value.clone())
                }
                None => row(value.clone(), String::new()),
            },
            Entry::Recent(search) => SuggestRow { recent: true, ..row(search.clone(), String::new()) },
            Entry::Value(word) => {
                let meaning = match (shown.key, *word) {
                    (Some(Key::Has), "image") => Some(Phrase::ValueImage),
                    (Some(Key::Has), "link") => Some(Phrase::ValueLink),
                    (Some(Key::Has), "file") => Some(Phrase::ValueFile),
                    _ => None,
                };
                row((*word).to_owned(), meaning.map(|phrase| words.phrase(phrase).into_owned()).unwrap_or_default())
            }
        })
        .collect();
    let active = search.highlighted(&shown);
    let rows = rows.into_iter().enumerate().map(|(index, row)| SuggestRow { active: active == Some(index), ..row });
    super::rows(&kept.suggested, rows);
    let view = SuggestView {
        shown: true,
        kind,
        heading: said(words.phrase(heading)),
        rows: ModelRc::from(kept.suggested.clone()),
        recent_from: i32::try_from(shown.recent_from().unwrap_or(shown.entries.len())).unwrap_or(i32::MAX),
        recent_heading: said(words.phrase(Phrase::SuggestRecent)),
        recent_clear: said(words.phrase(Phrase::SuggestClear)),
    };
    (view, at)
}

/// The search of `place`, as its field and its results column show it.
fn search_view(window: &Window, (place, pane): (&Place, Pane), held: &Held, kept: &mut Kept) -> SearchView {
    let words = window.words();
    let Some(search) = place.search_of(pane) else {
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
            let Some(open) = place.in_pane(pane) else { continue };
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
            let (text, shown) = if body.text().is_empty() {
                let alone = words.phrase(Phrase::FilesAlone).into_owned();
                (alone.clone(), plain(&alone))
            } else {
                (unmarked(body, false), marked(body))
            };
            cards.push(FoundCardView {
                place: placed(found).map(said).unwrap_or_default(),
                name: said(&author),
                face: face(avatar, None),
                said: said(format!("{author}, {at}, {text}")),
                at: said(at),
                text: shown,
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
                SlateMark::Search,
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
                SlateMark::Search,
                said(words.say(&Sentence::SearchNothing(search.searched().to_owned()))),
                finds,
                &kept.offers,
                None,
                SharedString::default(),
            ),
        ),
        SearchStage::Found { .. } => (SearchBody::Found, SlateView::default()),
        SearchStage::Failed { .. } => (
            SearchBody::Failed,
            state(
                SlateMark::Failed,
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
                SlateMark::Waiting,
                phrase(words, Phrase::SearchWaiting),
                SharedString::default(),
                &kept.offers,
                None,
                phrase(words, Phrase::SearchWaiting),
            ),
        ),
    };
    let results_title = match &search.stage {
        SearchStage::Waiting { .. } | SearchStage::Asking(_) => phrase(words, Phrase::SearchWaiting),
        SearchStage::Found { .. } if !nothing => {
            said(words.say(&Sentence::SearchCount(u32::try_from(kept.messages.len()).unwrap_or(u32::MAX))))
        }
        SearchStage::Blank | SearchStage::Found { .. } | SearchStage::Failed { .. } => {
            phrase(words, Phrase::SearchResults)
        }
    };
    let count = |count: usize| said(words.count(u64::try_from(count).unwrap_or(u64::MAX)));
    let (suggest, caret_at) = suggest_view(window, (place, pane), held, kept);
    SearchView {
        suggest,
        caret_placed: caret_at.is_some(),
        caret_at: caret_at.unwrap_or_default(),
        offered: true,
        name: name.clone(),
        field: phrase(words, Phrase::SearchField),
        placeholder: said(words.phrase(Phrase::SearchPlaceholder)),
        typed: said(&search.typed),
        clear: phrase(words, Phrase::ClearSearch),
        close: phrase(words, Phrase::Close),
        results_title,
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

/// Sets the search of `window`.
pub(super) fn show(window: &Window, ui: &AppWindow, held: &Held) {
    let mut kept = held.placed.search.borrow_mut();
    let view = match window.finding() {
        None => {
            kept.place = None;
            SearchView::default()
        }
        Some((place, pane)) => {
            kept.place = Some((place.id(), pane));
            search_view(window, (place, pane), held, &mut kept)
        }
    };
    let global = ui.global::<ServerSearch<'_>>();
    super::update(&global.get_view(), view, |now| global.set_view(now));
}

/// `message` for the search in `pane`.
fn searching(pane: Pane, message: SearchMessage) -> PlaceMessage {
    match pane {
        Pane::Home => PlaceMessage::HomeSearch(message),
        Pane::Content | Pane::CallChat | Pane::Thread => PlaceMessage::Search(message),
    }
}

/// The server, its pane, and what `index` of `list` opens.
fn found_at(held: &Held, index: i32, files: bool) -> Option<((PlaceId, Pane), MessageId)> {
    let kept = held.placed.search.borrow();
    let at = usize::try_from(index).ok()?;
    let id = if files { kept.files.get(at)? } else { kept.messages.get(at)? };
    Some((kept.place?, id.clone()))
}

/// The search's own callbacks.
pub(super) fn wire(ui: &AppWindow, send: &Send, held: &Rc<Held>) {
    let global = ui.global::<ServerSearch<'_>>();
    let at = |kept: &Held, message: SearchMessage| {
        kept.placed.search.borrow().place.map(|(id, pane)| WindowMessage::At(id, searching(pane, message)))
    };
    let (sent, kept) = (send.clone(), held.clone());
    global.on_search_run(move || {
        if let Some(message) = at(&kept, SearchMessage::Run) {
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
    global.on_search_caret(move |byte| {
        if let Some(message) = at(&kept, SearchMessage::Caret(usize::try_from(byte).unwrap_or_default())) {
            sent(message);
        }
    });
    let (sent, kept) = (send.clone(), held.clone());
    global.on_search_walk(move |forward| {
        let walk = if forward { Walk::Next } else { Walk::Previous };
        if let Some(message) = at(&kept, SearchMessage::Walk(walk)) {
            sent(message);
        }
    });
    let (sent, kept) = (send.clone(), held.clone());
    global.on_search_take(move |index| {
        if let Some(message) = at(&kept, SearchMessage::Take(usize::try_from(index).unwrap_or_default())) {
            sent(message);
        }
    });
    let (sent, kept) = (send.clone(), held.clone());
    global.on_search_quiet(move || {
        if let Some(message) = at(&kept, SearchMessage::Quiet) {
            sent(message);
        }
    });
    let (sent, kept) = (send.clone(), held.clone());
    global.on_search_focused(move || {
        if let Some(message) = at(&kept, SearchMessage::Focus) {
            sent(message);
        }
    });
    let (sent, kept) = (send.clone(), held.clone());
    global.on_search_clear_recent(move || {
        if let Some(message) = at(&kept, SearchMessage::ClearRecent) {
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
        if let Some(((id, pane), message)) = found_at(&kept, index, false) {
            sent(WindowMessage::At(id, searching(pane, SearchMessage::OpenFound(message))));
        }
    });
    let (sent, kept) = (send.clone(), held.clone());
    global.on_jump_file(move |index| {
        if let Some(((id, pane), message)) = found_at(&kept, index, true) {
            sent(WindowMessage::At(id, searching(pane, SearchMessage::OpenFound(message))));
        }
    });
}
