//! The search of the open server: the field in each header's toolbar and the results column it opens, or on a phone
//! the sheet that holds both.

use super::Held;
use super::marked::{marked, plain};
use super::place_held::{Colouring, face, palette, person_avatar, phrase, said, shown_colouring, shown_name, unmarked};
use crate::{
    AppWindow, FoundCardView, FoundFileView, MenuChoice, OfferView, ScopeGlyph, SearchBody, SearchView, Send,
    ServerSearch, SlateMark, SlateReach, SlateView, SuggestKind, SuggestRow, SuggestView,
};
use choices::SearchScope;
use screens::chat::{Day, Entry, Key, Section};
use screens::chat::{Found, MessageId};
use screens::{
    FoundFile, FoundIn, Pane, Place, PlaceId, PlaceMessage, RoamMessage, SearchMessage, SearchStage, Walk, Window,
    WindowMessage,
};
use slint::{ComponentHandle, ModelRc, SharedString, VecModel};
use std::rc::Rc;
use words::{Phrase, Sentence, Text};

/// What the search holds that Slint may not.
pub(super) struct Kept {
    /// The server the search is of, and the pane it searches.
    place: Option<(PlaceId, Pane)>,
    /// What each card found opens.
    messages: Vec<Opens>,
    /// What each file found opens.
    files: Vec<Opens>,
    /// Whether the results are those of a search of more than one server.
    roaming: bool,
    /// The cards the view reads.
    cards: Rc<VecModel<FoundCardView>>,
    /// The files the view reads.
    listed: Rc<VecModel<FoundFileView>>,
    /// The offers of the state card.
    offers: Rc<VecModel<OfferView>>,
    /// The suggestions under the field.
    suggested: Rc<VecModel<SuggestRow>>,
    /// The scope menu's rows.
    scopes: Rc<VecModel<MenuChoice>>,
    /// The glyph of each row.
    glyphs: Rc<VecModel<ScopeGlyph>>,
    /// The scope each row chooses.
    scoped: Vec<SearchScope>,
}

impl Kept {
    /// Nothing found.
    pub(super) fn new() -> Kept {
        Kept {
            place: None,
            messages: Vec::new(),
            files: Vec::new(),
            roaming: false,
            cards: Rc::new(VecModel::default()),
            listed: Rc::new(VecModel::default()),
            offers: Rc::new(VecModel::default()),
            suggested: Rc::new(VecModel::default()),
            scopes: Rc::new(VecModel::default()),
            glyphs: Rc::new(VecModel::default()),
            scoped: Vec::new(),
        }
    }
}

/// What pressing a match opens.
enum Opens {
    /// A match of the server's own search, by its message.
    Here(MessageId),
    /// A match of a search of many servers, with the server it was found at.
    There(PlaceId, Box<Found>),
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

/// Where the search column stands.
enum Stage {
    Blank,
    Waiting,
    Failed,
    Found,
}

/// Whether the search is the one of a conversation.
fn in_conversation(window: &Window) -> bool {
    window.finding().is_some_and(|(_, pane)| pane == Pane::Home)
}

/// The glyph a scope is drawn with.
fn glyph_of(scope: SearchScope, in_conversation: bool) -> ScopeGlyph {
    match scope {
        SearchScope::Current if in_conversation => ScopeGlyph::Chat,
        SearchScope::Current => ScopeGlyph::Channel,
        SearchScope::AllServers => ScopeGlyph::Globe,
        SearchScope::AllDms => ScopeGlyph::Chat,
        SearchScope::OpenDms => ScopeGlyph::Dots,
        SearchScope::AllDmsAndServers | SearchScope::OpenDmsAndServers => ScopeGlyph::Users,
    }
}

/// The scope menu's rows and the scope's button: what the magnifier says and the menu lists.
fn scope_view(window: &Window, kept: &mut Kept) -> (SharedString, bool, bool) {
    let words = window.words();
    let current = window.search_scope();
    let in_conversation = in_conversation(window);
    let label = |scope: SearchScope| {
        let phrase = match scope {
            SearchScope::Current if in_conversation => Phrase::SearchScopeCurrentDm,
            SearchScope::Current => Phrase::SearchScopeCurrentServer,
            SearchScope::AllServers => Phrase::SearchScopeAllServers,
            SearchScope::AllDms => Phrase::SearchScopeAllDms,
            SearchScope::OpenDms => Phrase::SearchScopeOpenDms,
            SearchScope::AllDmsAndServers => Phrase::SearchScopeAllDmsServers,
            SearchScope::OpenDmsAndServers => Phrase::SearchScopeOpenDmsServers,
        };
        words.phrase(phrase).into_owned()
    };
    kept.scoped = window.search_scopes();
    let rows = kept.scoped.iter().map(|scope| MenuChoice {
        label: said(label(*scope)),
        chosen: *scope == current,
        radio: true,
        ..Default::default()
    });
    super::rows(&kept.scopes, rows);
    super::rows(&kept.glyphs, kept.scoped.iter().map(|scope| glyph_of(*scope, in_conversation)));
    (said(words.say(&Sentence::SearchScope(label(current)))), !current.is_current(), window.search_scope_menu())
}

/// A match as a card: where it was written, who by and when, with `opens` for a press on it.
fn card(
    window: &Window,
    held: &Held,
    (place, found): (&Place, &Found),
    pane_open: Option<&screens::Discussion>,
    server: Option<&str>,
) -> Option<FoundCardView> {
    let words = window.words();
    let message = &found.message;
    let body = message.body.as_ref()?;
    let shown = match pane_open {
        Some(open) => place.author(open, &message.author),
        None => place.author_of_found(found),
    };
    let author = shown_name(&shown, words);
    let avatar = person_avatar(
        &author,
        shown_colouring(&shown),
        shown.picture,
        false,
        &palette(held),
        &mut held.pictures.borrow_mut(),
    );
    let at = screens::chat::local(message.created_at, window.zone())
        .map(|at| words.say(&Sentence::PinnedAt { at, today: window.today() }))
        .unwrap_or_default();
    let (text, shown) = if body.text().is_empty() {
        let alone = words.phrase(Phrase::FilesAlone).into_owned();
        (alone.clone(), plain(&alone))
    } else {
        (unmarked(body, false), marked(body))
    };
    Some(FoundCardView {
        place: placed(window, place, found, server).map(said).unwrap_or_default(),
        name: said(&author),
        face: face(avatar, None),
        said: said(format!("{author}, {at}, {text}")),
        at: said(at),
        text: shown,
    })
}

/// Where a match was written, with the server's name before it where several servers are searched.
fn placed(window: &Window, place: &Place, found: &Found, server: Option<&str>) -> Option<String> {
    let words = window.words();
    let here = match place.found_in(found) {
        FoundIn::Channel(channel) => Some(format!("#{channel}")),
        FoundIn::Thread(channel) => Some(words.say(&Sentence::SearchInThread(channel))),
        FoundIn::Person(person) => Some(person.unwrap_or_else(|| words.phrase(Phrase::FormerMember).into_owned())),
        FoundIn::Unknown => None,
    };
    match (server, here) {
        (Some(server), Some(here)) => Some(format!("{server} \u{b7} {here}")),
        (Some(server), None) => Some(server.to_owned()),
        (None, here) => here,
    }
}

/// A file found as a row.
fn file_row(window: &Window, place: &Place, file: FoundFile<'_>, server: Option<&str>) -> FoundFileView {
    let words = window.words();
    let note = screens::chat::local(file.found.message.created_at, window.zone()).map(|at| {
        words.say(&Sentence::FoundFile {
            size: file.attached.size,
            place: placed(window, place, file.found, server).unwrap_or_default(),
            at,
            today: window.today(),
        })
    });
    FoundFileView {
        name: said(file.attached.name.as_str()),
        jump: said(words.say(&Sentence::JumpTo(file.attached.name.as_str().to_owned()))),
        note: note.map(said).unwrap_or_default(),
        picture: file.picture(),
    }
}

/// The search of `place`, as its field and its results column show it; the results are the window's where it searches
/// more than one server.
fn search_view(window: &Window, (place, pane): (&Place, Pane), held: &Held, kept: &mut Kept) -> SearchView {
    let words = window.words();
    let Some(search) = place.search_of(pane) else {
        kept.messages.clear();
        kept.files.clear();
        kept.roaming = false;
        super::rows(&kept.cards, std::iter::empty());
        super::rows(&kept.listed, std::iter::empty());
        return SearchView::default();
    };
    let in_conversation = in_conversation(window);
    let name = if window.mobile() {
        phrase(words, Phrase::SearchAction)
    } else if in_conversation {
        phrase(words, Phrase::SearchField)
    } else {
        said(words.say(&Sentence::SearchMessages(place.server().shown().to_string())))
    };
    let roamed = window.roamed();
    let (mut cards, mut messages) = (Vec::new(), Vec::new());
    let (mut listed, mut files) = (Vec::new(), Vec::new());
    let (stage, more, notes) = match &roamed {
        Some(roamed) => {
            for hit in &roamed.hits {
                let server = hit.place.server().shown().to_string();
                if let Some(view) = card(window, held, (hit.place, hit.found), None, Some(&server)) {
                    cards.push(view);
                    messages.push(Opens::There(hit.place.id(), Box::new(hit.found.clone())));
                }
            }
            for (at, file) in roamed.files() {
                let server = at.server().shown().to_string();
                listed.push(file_row(window, at, file, Some(&server)));
                files.push(Opens::There(at.id(), Box::new(file.found.clone())));
            }
            let stage = match (roamed.failed, roamed.asking && cards.is_empty() && listed.is_empty()) {
                (true, _) => Stage::Failed,
                (false, true) => Stage::Waiting,
                (false, false) => Stage::Found,
            };
            let names = |places: &[&screens::Place]| {
                let names: Vec<String> = places.iter().map(|at| at.server().shown().to_string()).collect();
                (!names.is_empty()).then(|| names.join(", "))
            };
            let unnarrowed = names(&roamed.unnarrowed).map(|servers| match roamed.scope.among() {
                choices::SearchAmong::Conversations => Sentence::SearchUnnarrowedDms(servers),
                choices::SearchAmong::Channels | choices::SearchAmong::Everything => {
                    Sentence::SearchUnnarrowedChannels(servers)
                }
            });
            let lines: Vec<String> = [names(&roamed.unreached).map(Sentence::SearchUnreached), unnarrowed]
                .into_iter()
                .flatten()
                .map(|line| words.say(&line))
                .collect();
            (stage, roamed.more, said(lines.join("\n")))
        }
        None => {
            if let SearchStage::Found { .. } = &search.stage {
                let open = place.in_pane(pane);
                for found in search.messages() {
                    if let Some(view) = card(window, held, (place, found), open, None) {
                        cards.push(view);
                        messages.push(Opens::Here(found.message.id.clone()));
                    }
                }
                for file in search.files() {
                    listed.push(file_row(window, place, file, None));
                    files.push(Opens::Here(file.found.message.id.clone()));
                }
            }
            let stage = match &search.stage {
                SearchStage::Blank => Stage::Blank,
                SearchStage::Waiting { .. } | SearchStage::Asking(_) => Stage::Waiting,
                SearchStage::Failed { .. } => Stage::Failed,
                SearchStage::Found { .. } => Stage::Found,
            };
            (stage, search.more(), SharedString::default())
        }
    };
    let nothing = matches!(stage, Stage::Found) && cards.is_empty() && listed.is_empty();
    kept.roaming = roamed.is_some();
    kept.messages = messages;
    kept.files = files;
    super::rows(&kept.cards, cards);
    super::rows(&kept.listed, listed);
    let finds = said(words.text(Text::SearchFinds));
    let (body, centre) = match &stage {
        Stage::Blank => (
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
        Stage::Found if nothing => (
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
        Stage::Found => (SearchBody::Found, SlateView::default()),
        Stage::Failed => (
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
        Stage::Waiting => (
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
    let results_title = match &stage {
        Stage::Waiting => phrase(words, Phrase::SearchWaiting),
        Stage::Found if !nothing => {
            said(words.say(&Sentence::SearchCount(u32::try_from(kept.messages.len()).unwrap_or(u32::MAX))))
        }
        Stage::Blank | Stage::Found | Stage::Failed => phrase(words, Phrase::SearchResults),
    };
    let count = |count: usize| said(words.count(u64::try_from(count).unwrap_or(u64::MAX)));
    let (suggest, caret_at) = suggest_view(window, (place, pane), held, kept);
    let (scope_label, scope_badge, scope_open) = scope_view(window, kept);
    let sheet = window.search_sheet();
    SearchView {
        sheet: sheet.is_some(),
        sheet_results: sheet.is_some_and(|open| open.results),
        run: phrase(words, Phrase::SearchAction),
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
        more: if more { phrase(words, Phrase::ShowMore) } else { SharedString::default() },
        notes,
        jump: phrase(words, Phrase::Jump),
        scope_label,
        scope_badge,
        scope_open,
        scope_choices: ModelRc::from(kept.scopes.clone()),
        scope_glyphs: ModelRc::from(kept.glyphs.clone()),
        scope_glyph: glyph_of(window.search_scope(), in_conversation),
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

/// What pressing the match at `index` of the cards, or of the files, sends.
fn opening(held: &Held, index: i32, files: bool) -> Option<WindowMessage> {
    let kept = held.placed.search.borrow();
    let at = usize::try_from(index).ok()?;
    let opens = if files { kept.files.get(at)? } else { kept.messages.get(at)? };
    Some(match opens {
        Opens::There(id, found) => WindowMessage::Roam(RoamMessage::Open(*id, found.clone())),
        Opens::Here(message) => {
            let (id, pane) = kept.place?;
            WindowMessage::At(id, searching(pane, SearchMessage::OpenFound(message.clone())))
        }
    })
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
        if kept.placed.search.borrow().roaming {
            sent(WindowMessage::Roam(RoamMessage::Close));
        } else if let Some(message) = at(&kept, SearchMessage::Close) {
            sent(message);
        }
    });
    let sent = send.clone();
    global.on_sheet_open(move || sent(WindowMessage::SearchSheet));
    let sent = send.clone();
    global.on_sheet_close(move || sent(WindowMessage::CloseSearchSheet));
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
        if kept.placed.search.borrow().roaming {
            sent(WindowMessage::Roam(RoamMessage::Retry));
        } else if let Some(message) = at(&kept, SearchMessage::Retry) {
            sent(message);
        }
    });
    let (sent, kept) = (send.clone(), held.clone());
    global.on_search_more(move || {
        if kept.placed.search.borrow().roaming {
            sent(WindowMessage::Roam(RoamMessage::More));
        } else if let Some(message) = at(&kept, SearchMessage::More) {
            sent(message);
        }
    });
    let (sent, kept) = (send.clone(), held.clone());
    global.on_jump(move |index| {
        if let Some(message) = opening(&kept, index, false) {
            sent(message);
        }
    });
    let (sent, kept) = (send.clone(), held.clone());
    global.on_jump_file(move |index| {
        if let Some(message) = opening(&kept, index, true) {
            sent(message);
        }
    });
    let sent = send.clone();
    global.on_search_scope_menu(move || sent(WindowMessage::SearchScopeMenu));
    let (sent, kept) = (send.clone(), held.clone());
    global.on_search_scope(move |index| {
        let chosen = usize::try_from(index).ok().and_then(|at| kept.placed.search.borrow().scoped.get(at).copied());
        if let Some(scope) = chosen {
            sent(WindowMessage::SearchScope(scope));
        }
    });
}
