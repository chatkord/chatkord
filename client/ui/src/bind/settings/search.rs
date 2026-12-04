//! What a search of the settings found: a card for each page that matched, folded or open on the rows that did.

use super::rows::{self, Models as RowModels, Pool};
use super::{nav_icon, phrase, said};
use crate::bind::Held;
use crate::{FoundView, OpenView, RowView, Send, Settings, SettingsCardView};
use screens::settings_catalogue::{Kind, RowEntry, SectionId, entry, row};
use screens::{FoundItem, PageFound, SettingsSearchMessage, SettingsTarget, Window, WindowMessage};
use slint::{ModelRc, SharedString, VecModel};
use std::cell::RefCell;
use std::rc::Rc;
use words::{Phrase, Sentence, Text};

/// The most chips a card shows before it says how many more matched.
const CHIPS: usize = 3;

/// What the results keep between shows: their cards' models and which page each card is.
pub(super) struct Models {
    cards: Rc<VecModel<SettingsCardView>>,
    chips: Pool<SharedString>,
    rows: Pool<RowView>,
    opens: Pool<OpenView>,
    targets: RefCell<Vec<SettingsTarget>>,
}

impl Models {
    pub(super) fn new() -> Models {
        Models {
            cards: Rc::new(VecModel::default()),
            chips: Pool::new(),
            rows: Pool::new(),
            opens: Pool::new(),
            targets: RefCell::new(Vec::new()),
        }
    }
}

/// The name a found item is listed by: a section's heading or a row's label.
fn label(target: SettingsTarget, item: FoundItem) -> Option<Phrase> {
    match item {
        FoundItem::Row(id) => row(id).map(|row| row.label),
        FoundItem::Section(id) => section_heading(target, id),
    }
}

fn section_heading(target: SettingsTarget, id: SectionId) -> Option<Phrase> {
    entry(target)?.sections.iter().find(|section| section.id == id).and_then(|section| section.heading)
}

/// The results of the applied search, none while there is none.
pub(super) fn view(window: &Window, models: &Models, rows_made: &RowModels) -> FoundView {
    let words = window.words();
    let Some(found) = window.settings_found() else {
        return FoundView::default();
    };
    let count = |count: usize| u32::try_from(count).unwrap_or(u32::MAX);
    let total: usize = found.pages.iter().map(|page| page.items.len()).sum();
    let mut cards = Vec::with_capacity(found.pages.len());
    let mut targets = Vec::with_capacity(found.pages.len());
    for (at, page) in found.pages.iter().enumerate() {
        cards.push(card(window, models, rows_made, at, page));
        targets.push(page.target);
    }
    *models.targets.borrow_mut() = targets;
    crate::bind::rows(&models.cards, cards);
    FoundView {
        line: crate::bind::said::say(
            words,
            &Sentence::SettingsFound { results: count(total), pages: count(found.pages.len()) },
        ),
        cards: ModelRc::from(models.cards.clone()),
        empty_title: phrase(words, Phrase::NoSettingsFound),
        empty_hint: said(words.text(Text::NoSettingsFoundHint)),
    }
}

fn card(window: &Window, models: &Models, rows_made: &RowModels, at: usize, page: &PageFound) -> SettingsCardView {
    let words = window.words();
    let names: Vec<SharedString> =
        page.items.iter().filter_map(|item| label(page.target, *item)).map(|name| phrase(words, name)).collect();
    let count = u32::try_from(page.items.len()).unwrap_or(u32::MAX);
    let chips = models.chips.at(at);
    crate::bind::rows(&chips, names.iter().take(CHIPS).cloned());
    let (mut live, mut opens): (Vec<RowView>, Vec<OpenView>) = (Vec::new(), Vec::new());
    for item in &page.items {
        let found_row: Option<&RowEntry> = match item {
            FoundItem::Row(id) => row(*id),
            FoundItem::Section(_) => None,
        };
        let control = found_row.and_then(|made| window.row(made.id).map(|control| (made, control)));
        match (item, control) {
            (FoundItem::Row(_), Some((made, control))) if made.kind != Kind::Part => {
                live.push(rows::row_view(window, made, &control, rows_made));
            }
            _ => {
                if let Some(name) = label(page.target, *item) {
                    opens.push(OpenView {
                        label: phrase(words, name),
                        row: i32::try_from(opens.len()).unwrap_or(i32::MAX),
                    });
                }
            }
        }
    }
    let live_model = models.rows.at(at);
    crate::bind::rows(&live_model, live);
    let opens_model = models.opens.at(at);
    crate::bind::rows(&opens_model, opens);
    SettingsCardView {
        icon: entry(page.target).map(|entry| nav_icon(entry.icon)).unwrap_or_default(),
        name: entry(page.target).map(|entry| phrase(words, window.page_name(entry))).unwrap_or_default(),
        count: crate::bind::said::say(words, &Sentence::SettingsMatches(count)),
        chips: ModelRc::from(chips),
        more: if names.len() > CHIPS {
            crate::bind::said::say(
                words,
                &Sentence::SettingsMore(u32::try_from(names.len() - CHIPS).unwrap_or(u32::MAX)),
            )
        } else {
            SharedString::default()
        },
        open: page.open,
        rows: ModelRc::from(live_model),
        opens: ModelRc::from(opens_model),
        open_page: phrase(words, Phrase::OpenPage),
    }
}

/// The search's own callbacks.
pub(super) fn wire(global: &Settings<'_>, send: &Send, held: &Rc<Held>) {
    let sent = send.clone();
    global.on_search_edited(move |text| {
        sent(WindowMessage::SettingsSearch(SettingsSearchMessage::Typed(text.to_string())));
    });
    let sent = send.clone();
    global.on_search_cleared(move || sent(WindowMessage::SettingsSearch(SettingsSearchMessage::Cleared)));
    let (sent, kept) = (send.clone(), held.clone());
    global.on_card_toggled(move |index| {
        if let Some(target) = target(&kept, index) {
            sent(WindowMessage::SettingsSearch(SettingsSearchMessage::Card(target)));
        }
    });
    let (sent, kept) = (send.clone(), held.clone());
    global.on_card_open(move |index, _| {
        if let Some(target) = target(&kept, index) {
            sent(WindowMessage::SettingsSearch(SettingsSearchMessage::Open(target)));
        }
    });
}

fn target(held: &Held, index: i32) -> Option<SettingsTarget> {
    usize::try_from(index).ok().and_then(|at| held.settings.search.targets.borrow().get(at).copied())
}
