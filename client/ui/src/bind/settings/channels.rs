//! Server settings › Channels: every category and channel in the server's order beside the chosen channel: its name, its
//! category, who sees it and who writes in it, and its words one by one under Advanced permissions.

use super::access::{self, Naming, access_card, add_menu};
use super::reorder;
use super::shared::{Action, Chrome, send_page};
use super::{phrase, said};
use crate::bind::Held;
use crate::{
    AddFor, AppWindow, ChannelEditing, ChannelEntryView, ChannelMark, ChannelsDid, ChannelsLayout, ChannelsSheet,
    ChannelsSheetView, Loads, MenuChoice, Send, TargetView, Verdict, VerdictRowView, VerdictsView,
};
use proto::rules::{Grant, Kind, Overwrite};
use screens::channel_settings::{
    AccessViews, Adding, AdvancedView, ChannelSettings, EditorView, Fold, Message as Channels, Shows, TargetKind,
};
use screens::{
    Access, ChannelAction, ChannelList, ListEntry, ListKey, Lobby, LobbyMessage, Moved, NameFieldMessage, PageMessage,
    Place, PlaceMessage, Sight, Whom, Window, WindowMessage,
};
use slint::{ComponentHandle, ModelRc, SharedString, VecModel};
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use terms::{CategoryId, ChannelId};
use words::{Phrase, Sentence, Text, Words};

/// What the editor is for.
#[derive(Clone)]
enum Chosen {
    Channel(ChannelId),
    Category(CategoryId),
}

/// What a press of an add menu's rows asks for.
#[derive(Clone, Copy)]
enum MenuFor {
    Access(Access),
    Advanced,
}

/// A word's row of verdicts: the word, and what each of Deny, Inherit and Allow sets it to where it can be pressed.
type Verdicts = (Grant, [Option<Option<Overwrite>>; 3]);

/// The page's lists and what pressing their rows asks for.
pub(super) struct Models {
    entries: Rc<VecModel<ChannelEntryView>>,
    keys: RefCell<Vec<ListKey>>,
    categories: Rc<VecModel<MenuChoice>>,
    category_ids: RefCell<Vec<CategoryId>>,
    lists: access::Lists,
    adding: Cell<Option<MenuFor>>,
    targets: Rc<VecModel<TargetView>>,
    target_whom: RefCell<Vec<Whom>>,
    rows: Rc<VecModel<VerdictRowView>>,
    verdicts: RefCell<Vec<Option<Verdicts>>>,
    chosen: RefCell<Option<Chosen>>,
}

impl Models {
    pub(super) fn new() -> Models {
        Models {
            entries: Rc::new(VecModel::default()),
            keys: RefCell::new(Vec::new()),
            categories: Rc::new(VecModel::default()),
            category_ids: RefCell::new(Vec::new()),
            lists: access::Lists::new(),
            adding: Cell::new(None),
            targets: Rc::new(VecModel::default()),
            target_whom: RefCell::new(Vec::new()),
            rows: Rc::new(VecModel::default()),
            verdicts: RefCell::new(Vec::new()),
            chosen: RefCell::new(None),
        }
    }
}

/// What the page sends, as the open place's.
fn page(place: &Place, message: Channels) -> WindowMessage {
    WindowMessage::At(place.id(), PlaceMessage::Page(PageMessage::Channels(message)))
}

/// What the heading line adds on the channels page: Create category and Create channel, or Back to the list.
pub(super) fn chrome(window: &Window, place: &Place, frame: &screens::frame::Frame) -> Chrome {
    let words = window.words();
    let shows = window.channels_shown(frame).unwrap_or(Shows::Beside);
    if shows == Shows::Channel {
        return Chrome {
            back: Some((phrase(words, Phrase::Channels), page(place, Channels::Back))),
            ..Chrome::default()
        };
    }
    let has_categories = match place.lobby() {
        Some(Lobby::Ready(list)) => !list.categories.is_empty(),
        _ => false,
    };
    let mut create = Action::of(phrase(words, Phrase::CreateChannel), WindowMessage::CreateChannel(place.id()));
    // A channel lives in a category: with none listed there is nowhere to make one.
    create.enabled = has_categories;
    Chrome {
        action: Some(create),
        also: Some(Action::of(phrase(words, Phrase::CreateCategory), WindowMessage::CreateCategory(place.id()))),
        description: phrase(words, Phrase::ChannelsDragLine),
        ..Chrome::default()
    }
}

fn mark_of(kind: Kind, private: bool) -> ChannelMark {
    match (kind, private) {
        (Kind::Text, false) => ChannelMark::Text,
        (Kind::Text, true) => ChannelMark::TextPrivate,
        (Kind::Voice, false) => ChannelMark::Voice,
        (Kind::Voice, true) => ChannelMark::VoicePrivate,
    }
}

/// The words of the chosen target, flat: a heading row for each group, then its words.
fn verdict_rows(advanced: &AdvancedView, words: &Words, models: &Models) {
    let mut rows = Vec::new();
    let mut asks = Vec::new();
    for (heading, group) in &advanced.groups {
        rows.push(VerdictRowView { heading: phrase(words, *heading), ..VerdictRowView::default() });
        asks.push(None);
        for row in group {
            let (name, line) = screens::grant_words(row.word);
            let chosen = row.choices.iter().position(|choice| choice.state == row.now).unwrap_or_default();
            rows.push(VerdictRowView {
                heading: SharedString::default(),
                label: phrase(words, name),
                note: phrase(words, line),
                locks_out: if row.locks_out { phrase(words, Phrase::WouldNotSee) } else { SharedString::default() },
                verdicts: VerdictsView {
                    deny: phrase(words, Phrase::Deny),
                    inherit: phrase(words, Phrase::Inherit),
                    allow: phrase(words, Phrase::Allow),
                    chosen: match chosen {
                        0 => Verdict::Deny,
                        1 => Verdict::Inherit,
                        _ => Verdict::Allow,
                    },
                    deny_on: row.choices[0].off.is_none(),
                    inherit_on: row.choices[1].off.is_none(),
                    allow_on: row.choices[2].off.is_none(),
                },
            });
            asks.push(Some((row.word, row.choices.map(|choice| choice.off.is_none().then_some(choice.state)))));
        }
    }
    crate::bind::rows(&models.rows, rows);
    *models.verdicts.borrow_mut() = asks;
}

/// The list in its order.
fn entries(list: &ChannelList, settings: &ChannelSettings, words: &Words, models: &Models) {
    let (chosen, chosen_category) = (settings.chosen(), settings.chosen_category());
    let private = phrase(words, Phrase::PrivateMark);
    let ordered = list.in_order();
    let views: Vec<ChannelEntryView> = ordered
        .iter()
        .map(|entry| {
            let key = said(entry.key().spelled());
            match entry {
                ListEntry::Category(category) => ChannelEntryView {
                    name: said(&category.name),
                    mark: ChannelMark::Category,
                    chosen: chosen_category == Some(&category.id),
                    private_label: SharedString::default(),
                    movable: true,
                    key,
                    inset: false,
                },
                ListEntry::Text(text) => ChannelEntryView {
                    name: said(&text.name),
                    mark: mark_of(Kind::Text, list.sight(&text.id) == Sight::Private),
                    chosen: chosen == Some(&text.id),
                    private_label: private.clone(),
                    movable: true,
                    key,
                    inset: true,
                },
                ListEntry::Voice(voice) => ChannelEntryView {
                    name: said(&voice.name),
                    mark: mark_of(Kind::Voice, list.sight(&voice.id) == Sight::Private),
                    chosen: chosen == Some(&voice.id),
                    private_label: private.clone(),
                    movable: true,
                    key,
                    inset: true,
                },
            }
        })
        .collect();
    crate::bind::rows(&models.entries, views);
    *models.keys.borrow_mut() = ordered.iter().map(ListEntry::key).collect();
}

fn fill_name(view: &mut ChannelsSheetView, place: &Place, name: &screens::NameField, words: &Words) {
    let note = name.note().said(place.server().shown());
    view.name = said(name.typed());
    view.name_invalid = note.as_ref().is_some_and(screens::FieldSaid::refuses);
    view.name_note = crate::bind::said::note(note.as_ref(), words);
}

/// Access, the add menu that is open, and Advanced permissions, set into `view`.
fn access_parts(
    view: &mut ChannelsSheetView,
    access: AccessViews,
    settings: &ChannelSettings,
    naming: &Naming<'_>,
    models: &Models,
) {
    let words = naming.words;
    let AccessViews { private, read_only, stay, advanced } = access;
    view.has_access = true;
    view.access_heading = phrase(words, Phrase::Access);
    let (card, whom) = access_card(&private, naming, &models.lists.sight);
    view.sight_card = card;
    let mut listed = [whom, Vec::new()];
    if let Some(read_only) = &read_only {
        let (card, whom) = access_card(read_only, naming, &models.lists.writing);
        view.has_writing = true;
        view.writing_card = card;
        listed[1] = whom;
    }
    *models.lists.listed.borrow_mut() = listed;
    view.stay = if stay { phrase(words, Phrase::YouStay) } else { SharedString::default() };
    let query = settings.query();
    let open = [
        (private.adding.as_ref(), AddFor::Sight, MenuFor::Access(Access::Private), Phrase::AddRoleOrMember),
        (
            read_only.as_ref().and_then(|read_only| read_only.adding.as_ref()),
            AddFor::Writing,
            MenuFor::Access(Access::ReadOnly),
            Phrase::AddRoleOrMember,
        ),
        (advanced.adding.as_ref(), AddFor::Advanced, MenuFor::Advanced, Phrase::Add),
    ]
    .into_iter()
    .find_map(|(menu, which, asks, button)| menu.map(|menu| (menu, which, asks, button)));
    models.adding.set(open.as_ref().map(|(_, _, asks, _)| *asks));
    match open {
        Some((menu, which, _, button)) => {
            view.adding = which;
            view.menu = add_menu(menu, button, query, naming, &models.lists);
        }
        None => {
            view.menu = models.lists.closed(words);
        }
    }
    view.advanced_open = advanced.fold == Fold::Open;
    if !view.advanced_open {
        return;
    }
    view.advanced_line = said(words.text(Text::AdvancedLine));
    view.add_target = phrase(words, Phrase::Add);
    view.whose_words = phrase(words, Phrase::WhoseWords);
    let chosen = advanced.targets.iter().find(|target| target.chosen).map(|target| naming.called(&target.name));
    crate::bind::rows(
        &models.targets,
        advanced.targets.iter().map(|target| TargetView {
            whom: naming.whom(&target.name, &target.look),
            everyone: if target.kind == TargetKind::Everyone {
                phrase(words, Phrase::Everyone)
            } else {
                SharedString::default()
            },
            chosen: target.chosen,
        }),
    );
    *models.target_whom.borrow_mut() = advanced.targets.iter().map(|target| target.whom.clone()).collect();
    view.locked = advanced.locked.as_ref().map(|locked| said(words.say(locked))).unwrap_or_default();
    view.lacks = if advanced.lacks { phrase(words, Phrase::OnlyWordsYouHold) } else { SharedString::default() };
    verdict_rows(&advanced, words, models);
    if let (true, Some(chosen)) = (advanced.removable, chosen) {
        view.remove_target = said(words.say(&Sentence::RemoveFromChannel(chosen)));
    }
}

/// The page of `place`.
pub(super) fn view(
    window: &Window,
    place: &Place,
    frame: &screens::frame::Frame,
    models: &Models,
    held: &Held,
) -> ChannelsSheetView {
    let words = window.words();
    let shows = window.channels_shown(frame).unwrap_or(Shows::Beside);
    let layout = match shows {
        Shows::Beside => ChannelsLayout::Beside,
        Shows::List => ChannelsLayout::List,
        Shows::Channel => ChannelsLayout::Channel,
    };
    let (list, settings) = match (place.lobby(), place.channel_settings()) {
        (Some(Lobby::Ready(list)), Some(settings)) => (list, settings),
        (Some(Lobby::Failed(_)), _) => {
            return ChannelsSheetView {
                loads: Loads::Failed,
                failed: said(words.say(&Sentence::NoAnswer(place.server().shown().to_string()))),
                ..ChannelsSheetView::default()
            };
        }
        _ => return ChannelsSheetView { loads: Loads::Loading, ..ChannelsSheetView::default() },
    };
    if list.categories.is_empty() {
        return ChannelsSheetView {
            loads: Loads::Ready,
            no_categories: phrase(words, Phrase::NoCategoriesYet),
            no_categories_body: phrase(words, Phrase::NoCategoriesBody),
            ..ChannelsSheetView::default()
        };
    }
    entries(list, settings, words, models);
    let mut view = ChannelsSheetView {
        loads: Loads::Ready,
        layout,
        list_label: phrase(words, Phrase::ChannelsInOrder),
        entries: ModelRc::from(models.entries.clone()),
        categories: ModelRc::from(models.categories.clone()),
        targets: ModelRc::from(models.targets.clone()),
        rows: ModelRc::from(models.rows.clone()),
        advanced_label: phrase(words, Phrase::AdvancedPermissions),
        ..ChannelsSheetView::default()
    };
    models.adding.set(None);
    if let Some((id, name)) = settings.chosen_category().zip(settings.category_name()) {
        let Some(listed) = list.categories.iter().find(|listed| listed.id == *id) else { return view };
        *models.chosen.borrow_mut() = Some(Chosen::Category(id.clone()));
        view.editing = ChannelEditing::Category;
        view.title = said(&listed.name);
        view.name_label = phrase(words, Phrase::CategoryName);
        fill_name(&mut view, place, name, words);
        view.delete = phrase(words, Phrase::DeleteCategory);
        view.delete_action = phrase(words, Phrase::Delete);
        return view;
    }
    let Some(editor) = place.channel_editor() else { return view };
    let EditorView { channel, kind, name, category, access } = editor;
    *models.chosen.borrow_mut() = Some(Chosen::Channel(channel.clone()));
    view.editing = ChannelEditing::Channel;
    view.title = match list.find(&channel) {
        Some(ListEntry::Text(text)) => said(&text.name),
        Some(ListEntry::Voice(voice)) => said(&voice.name),
        Some(ListEntry::Category(_)) | None => SharedString::default(),
    };
    view.title_mark = mark_of(kind, list.sight(&channel) == Sight::Private);
    view.name_label = phrase(words, Phrase::ChannelName);
    fill_name(&mut view, place, name, words);
    view.delete = phrase(words, Phrase::DeleteChannel);
    view.delete_action = phrase(words, Phrase::Delete);
    view.category_label = phrase(words, Phrase::CategoryLabel);
    view.category_shown = list
        .categories
        .iter()
        .find(|listed| listed.id == category)
        .map(|listed| said(&listed.name))
        .unwrap_or_default();
    crate::bind::rows(
        &models.categories,
        list.categories.iter().map(|listed| MenuChoice {
            label: said(&listed.name),
            note: SharedString::default(),
            chosen: listed.id == category,
            danger: false,
            ..MenuChoice::default()
        }),
    );
    *models.category_ids.borrow_mut() = list.categories.iter().map(|listed| listed.id.clone()).collect();
    view.category_open = settings.category_menu_open();
    if let Some(access) = access {
        let naming = Naming::of(place, words, held);
        access_parts(&mut view, access, settings, &naming, models);
    }
    view
}

/// The page's callbacks.
pub(super) fn wire(ui: &AppWindow, send: &Send, held: &Rc<Held>) {
    let global = ui.global::<ChannelsSheet<'_>>();
    let say = |held: &Rc<Held>, send: &Send, message: Channels| send_page(held, send, PageMessage::Channels(message));
    let (sent, kept) = (send.clone(), held.clone());
    global.on_did(move |did| match did {
        ChannelsDid::Back => say(&kept, &sent, Channels::Back),
        ChannelsDid::NameSaved => say(&kept, &sent, Channels::Name(NameFieldMessage::Save)),
        ChannelsDid::NameLeft => say(&kept, &sent, Channels::NameLeft),
        ChannelsDid::CategoryMenu => say(&kept, &sent, Channels::CategoryMenu),
        ChannelsDid::CloseCategoryMenu => say(&kept, &sent, Channels::CloseCategoryMenu),
        ChannelsDid::SightSwitch => say(&kept, &sent, Channels::Switch(Access::Private)),
        ChannelsDid::WritingSwitch => say(&kept, &sent, Channels::Switch(Access::ReadOnly)),
        ChannelsDid::AdvancedToggle => say(&kept, &sent, Channels::Advanced),
        ChannelsDid::RemoveTarget => say(&kept, &sent, Channels::RemoveTarget),
        ChannelsDid::Delete => {
            let chosen = kept.settings.channels.chosen.borrow().clone();
            if let (Some(id), Some(chosen)) = (kept.settings.place.get(), chosen) {
                sent(match chosen {
                    Chosen::Channel(channel) => WindowMessage::Channel(id, ChannelAction::Delete, channel),
                    Chosen::Category(category) => WindowMessage::Category(id, ChannelAction::Delete, category),
                });
            }
        }
    });
    let (sent, kept) = (send.clone(), held.clone());
    global.on_chose(move |index| {
        let key = usize::try_from(index).ok().and_then(|at| kept.settings.channels.keys.borrow().get(at).cloned());
        match key {
            Some(ListKey::Category(id)) => say(&kept, &sent, Channels::ChooseCategory(id)),
            Some(ListKey::Channel(id)) => say(&kept, &sent, Channels::Choose(id)),
            None => {}
        }
    });
    let (sent, kept) = (send.clone(), held.clone());
    global.on_moved(move |from, to| {
        let keys = kept.settings.channels.keys.borrow();
        let at = |index: i32| usize::try_from(index).ok();
        let (Some(from), Some(to)) = (at(from), at(to)) else { return };
        let Some(key) = keys.get(from).cloned() else { return };
        let before = if from < to { keys.get(to + 1) } else { keys.get(to) }.cloned();
        drop(keys);
        if let Some(id) = kept.settings.place.get() {
            sent(WindowMessage::At(id, PlaceMessage::Lobby(LobbyMessage::Move(Moved { key, before }))));
        }
    });
    global.on_drag_data(|key| reorder::drag_data(ListKey::parse(&key)));
    let kept = held.clone();
    global.on_may_drop(move |data, index, below| {
        reorder::dropped(&kept.settings.channels.keys.borrow(), &data, index, below).is_some()
    });
    let (sent, kept) = (send.clone(), held.clone());
    global.on_dropped(move |data, index, below| {
        let moved = reorder::dropped(&kept.settings.channels.keys.borrow(), &data, index, below);
        if let (Some(moved), Some(id)) = (moved, kept.settings.place.get()) {
            sent(WindowMessage::At(id, PlaceMessage::Lobby(LobbyMessage::Move(moved))));
        }
    });
    let (sent, kept) = (send.clone(), held.clone());
    global.on_name_edited(move |text| say(&kept, &sent, Channels::Name(NameFieldMessage::Typed(text.to_string()))));
    let (sent, kept) = (send.clone(), held.clone());
    global.on_category_chose(move |index| {
        let id =
            usize::try_from(index).ok().and_then(|at| kept.settings.channels.category_ids.borrow().get(at).cloned());
        if let Some(id) = id {
            say(&kept, &sent, Channels::Category(id));
        }
    });
    let (sent, kept) = (send.clone(), held.clone());
    global.on_add_toggled(move |target| {
        let adding = match target {
            AddFor::Sight => Adding::Access(Access::Private),
            AddFor::Writing => Adding::Access(Access::ReadOnly),
            AddFor::Advanced => Adding::Advanced,
            AddFor::None => return,
        };
        say(&kept, &sent, Channels::Adding(adding));
    });
    let (sent, kept) = (send.clone(), held.clone());
    global.on_add_dismissed(move || {
        let adding = match kept.settings.channels.adding.get() {
            Some(MenuFor::Access(access)) => Adding::Access(access),
            Some(MenuFor::Advanced) => Adding::Advanced,
            None => return,
        };
        say(&kept, &sent, Channels::Adding(adding));
    });
    let (sent, kept) = (send.clone(), held.clone());
    global.on_add_searched(move |text| say(&kept, &sent, Channels::Query(text.to_string())));
    let (sent, kept) = (send.clone(), held.clone());
    global.on_add_picked(move |role, index| {
        let lists = &kept.settings.channels.lists;
        let (Some(whom), Some(adding)) = (lists.offer(role, index), kept.settings.channels.adding.get()) else {
            return;
        };
        say(
            &kept,
            &sent,
            match adding {
                MenuFor::Access(access) => Channels::Allow(access, whom),
                MenuFor::Advanced => Channels::AddTarget(whom),
            },
        );
    });
    let (sent, kept) = (send.clone(), held.clone());
    global.on_removed(move |writing, index| {
        let access = if writing { Access::ReadOnly } else { Access::Private };
        if let Some(whom) = kept.settings.channels.lists.row(writing, index) {
            say(&kept, &sent, Channels::Remove(access, whom));
        }
    });
    let (sent, kept) = (send.clone(), held.clone());
    global.on_target_chose(move |index| {
        let whom =
            usize::try_from(index).ok().and_then(|at| kept.settings.channels.target_whom.borrow().get(at).cloned());
        if let Some(whom) = whom {
            say(&kept, &sent, Channels::Target(whom));
        }
    });
    let (sent, kept) = (send.clone(), held.clone());
    global.on_verdict(move |row, which| {
        let asked = usize::try_from(row)
            .ok()
            .and_then(|at| kept.settings.channels.verdicts.borrow().get(at).cloned().flatten());
        let state = usize::try_from(which).ok();
        if let (Some((word, states)), Some(which)) = (asked, state)
            && let Some(Some(state)) = states.get(which)
        {
            say(&kept, &sent, Channels::Set(word, *state));
        }
    });
}
