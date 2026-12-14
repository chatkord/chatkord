//! A channel's settings window › Permissions: the chosen override's words, and the popout that adds an override.

use super::access::{Lists, Naming, add_menu, walk};
use super::overrides;
use super::shared::send_page;
use super::{phrase, said};
use crate::bind::Held;
use crate::{
    AccessAddView, AccessGroupView, AccessSheet, AccessSheetView, AccessWordView, AppWindow, Loads, Send, TriChoice,
};
use proto::rules::{Grant, Overwrite};
use screens::frame::{EditorShown, Frame, SettingsShown};
use screens::{
    AccessMessage, ChannelWindow, Loaded, OverrideRow, PageMessage, Place, SettingsRow, Whom, Window, WindowMessage,
};
use slint::{ComponentHandle, ModelRc, SharedString, VecModel};
use std::cell::RefCell;
use std::rc::Rc;
use words::{Phrase, Sentence, Text};

/// The tab's lists and what pressing their rows asks for.
pub(super) struct Models {
    groups: Rc<VecModel<AccessGroupView>>,
    group_rows: RefCell<Vec<Rc<VecModel<AccessWordView>>>>,
    /// The grant of each word of each group, by place.
    grants: RefCell<Vec<Vec<Grant>>>,
    /// Whom each override of the list is.
    rows: RefCell<Vec<Whom>>,
    /// The override the editor shows.
    chosen: RefCell<Option<Whom>>,
    /// The popout's offers.
    lists: Lists,
}

impl Models {
    pub(super) fn new() -> Models {
        Models {
            groups: Rc::new(VecModel::default()),
            group_rows: RefCell::new(Vec::new()),
            grants: RefCell::new(Vec::new()),
            rows: RefCell::new(Vec::new()),
            chosen: RefCell::new(None),
            lists: Lists::new(),
        }
    }
}

/// A cell as the model keeps it: none for inherit.
fn choice(state: TriChoice) -> Option<Overwrite> {
    match state {
        TriChoice::Deny => Some(Overwrite::Deny),
        TriChoice::Inherit => None,
        TriChoice::Allow => Some(Overwrite::Allow),
    }
}

fn cell(state: Option<Overwrite>) -> TriChoice {
    match state {
        Some(Overwrite::Deny) => TriChoice::Deny,
        None => TriChoice::Inherit,
        Some(Overwrite::Allow) => TriChoice::Allow,
    }
}

/// The tab of `open`.
pub(super) fn view(
    window: &Window,
    place: &Place,
    open: &ChannelWindow,
    frame: &Frame,
    models: &Models,
    held: &Held,
) -> AccessSheetView {
    let words = window.words();
    let Some(access) = open.access() else { return AccessSheetView::default() };
    match access.read() {
        Loaded::Loading => return AccessSheetView { loads: Loads::Loading, ..AccessSheetView::default() },
        Loaded::Failed(_) => {
            return AccessSheetView {
                loads: Loads::Failed,
                failed: said(words.say(&Sentence::NoAnswer(place.server().shown().to_string()))),
                ..AccessSheetView::default()
            };
        }
        Loaded::Ready(()) => {}
    }
    let listed: Vec<OverrideRow> = place.access_rows();
    *models.rows.borrow_mut() = listed.iter().map(|row| row.whom.clone()).collect();
    *models.chosen.borrow_mut() = listed.iter().find(|row| row.chosen).map(|row| row.whom.clone());
    let narrow = window.settings_shown(frame) != SettingsShown::Beside;
    let shown = window.editor_shown(frame);
    let mut view = AccessSheetView {
        loads: Loads::Ready,
        rows: overrides::access_rows(window, place, held, &listed),
        list: shown == Some(EditorShown::List),
        list_heading: phrase(words, Phrase::AccessOverrides),
        list_action: phrase(words, Phrase::AddOverride),
        locked_note: said(words.text(Text::RoleLocked)),
        narrow,
        back: if narrow { phrase(words, Phrase::BackToOverrides) } else { SharedString::default() },
        deny_label: phrase(words, Phrase::Deny),
        inherit_label: phrase(words, Phrase::Inherit),
        allow_label: phrase(words, Phrase::Allow),
        groups: ModelRc::from(models.groups.clone()),
        ..AccessSheetView::default()
    };
    if let Some(menu) = place.channel_add_menu() {
        let naming = Naming::of(place, words, held);
        let query = access.adding().unwrap_or_default();
        let shown = add_menu(&menu, Phrase::AddOverride, query, &naming, &models.lists);
        view.add = AccessAddView {
            open: access.adding().is_some(),
            title: shown.title,
            find: phrase(words, Phrase::SearchRolesOrMembers),
            find_name: phrase(words, Phrase::SearchRolesOrMembersName),
            query: shown.query,
            clear: shown.clear,
            roles_heading: shown.roles_heading,
            members_heading: shown.members_heading,
            roles: shown.roles,
            members: shown.members,
            has_active: shown.has_active,
            active: shown.active,
            active_option: shown.active_option,
            none: if menu.roles.is_empty() && menu.members.is_empty() {
                phrase(words, Phrase::NoMatches)
            } else {
                shown.none
            },
        };
    }
    let Some(editor) = place.access_editor(words).filter(|_| shown == Some(EditorShown::Editor)) else {
        models.grants.borrow_mut().clear();
        crate::bind::rows(&models.groups, std::iter::empty());
        return view;
    };
    view.editing = true;
    view.title = said(words.say(&editor.title));
    view.note = phrase(words, editor.note);
    view.locked = editor.locked;
    if editor.removable {
        view.remove = phrase(words, Phrase::RemoveOverride);
    }
    view.set_all = said(words.text(Text::SetAllNote));
    view.all_settled = editor.all.is_some();
    view.all = cell(editor.all.flatten());
    view.search_label = phrase(words, Phrase::SearchPermissionsEllipsis);
    view.search_clear = phrase(words, Phrase::ClearSearch);
    view.query = said(access.query());
    if editor.none_found {
        view.none_found = phrase(words, Phrase::NoPermissionsFound);
    }
    let mut asks = Vec::new();
    let mut kept = models.group_rows.borrow_mut();
    let mut groups = Vec::new();
    for (at, group) in editor.groups.iter().enumerate() {
        let mut shown = Vec::new();
        let mut asked = Vec::new();
        for word in &group.rows {
            shown.push(AccessWordView {
                label: phrase(words, word.label),
                note: word.line.map(|line| said(words.text(line))).unwrap_or_default(),
                state: cell(word.state),
                may_deny: word.offered[0],
                may_inherit: word.offered[1],
                may_allow: word.offered[2],
                enabled: word.enabled,
                why: word.why.map(|why| said(words.text(why))).unwrap_or_default(),
            });
            asked.push(word.grant);
        }
        if kept.len() <= at {
            kept.push(Rc::new(VecModel::default()));
        }
        crate::bind::rows(&kept[at], shown);
        groups.push(AccessGroupView { heading: phrase(words, group.heading), words: ModelRc::from(kept[at].clone()) });
        asks.push(asked);
    }
    drop(kept);
    crate::bind::rows(&models.groups, groups);
    *models.grants.borrow_mut() = asks;
    view
}

fn row_at(held: &Held, index: i32) -> Option<Whom> {
    usize::try_from(index).ok().and_then(|at| held.settings.channel_access.rows.borrow().get(at).cloned())
}

/// The tab's callbacks.
pub(super) fn wire(ui: &AppWindow, send: &Send, held: &Rc<Held>) {
    let global = ui.global::<AccessSheet<'_>>();
    let say =
        |held: &Rc<Held>, send: &Send, message: AccessMessage| send_page(held, send, PageMessage::Access(message));
    let (sent, kept) = (send.clone(), held.clone());
    global.on_choose(move |index| {
        if let Some(whom) = row_at(&kept, index) {
            say(&kept, &sent, AccessMessage::Choose(whom));
        }
    });
    let (sent, kept) = (send.clone(), held.clone());
    global.on_row_menu(move |index| {
        if let (Some(place), Some(whom)) = (kept.settings.place.get(), row_at(&kept, index)) {
            sent(WindowMessage::RowMenu(place, SettingsRow::Override(whom)));
        }
    });
    let (sent, kept) = (send.clone(), held.clone());
    global.on_add(move || say(&kept, &sent, AccessMessage::AddOpen));
    let (sent, kept) = (send.clone(), held.clone());
    global.on_add_closed(move || say(&kept, &sent, AccessMessage::AddClose));
    let (sent, kept) = (send.clone(), held.clone());
    global.on_add_searched(move |text| say(&kept, &sent, AccessMessage::AddQuery(text.to_string())));
    let (sent, kept) = (send.clone(), held.clone());
    global.on_add_picked(move |role, index| {
        if let Some(whom) = kept.settings.channel_access.lists.offer(role, index) {
            say(&kept, &sent, AccessMessage::Add(whom));
        }
    });
    let (sent, kept) = (send.clone(), held.clone());
    global.on_add_keyed(move |key| {
        let lists = &kept.settings.channel_access.lists;
        match walk(key) {
            Some(key) => say(&kept, &sent, AccessMessage::AddMove(key, lists.rows())),
            None => {
                if let Some(whom) = lists.active() {
                    say(&kept, &sent, AccessMessage::Add(whom));
                }
            }
        }
    });
    let (sent, kept) = (send.clone(), held.clone());
    global.on_remove(move || {
        let chosen = kept.settings.channel_access.chosen.borrow().clone();
        if let Some(whom) = chosen {
            say(&kept, &sent, AccessMessage::Remove(whom));
        }
    });
    let (sent, kept) = (send.clone(), held.clone());
    global.on_back(move || say(&kept, &sent, AccessMessage::Back));
    let (sent, kept) = (send.clone(), held.clone());
    global.on_set_all(move |state| say(&kept, &sent, AccessMessage::SetAll(choice(state))));
    let (sent, kept) = (send.clone(), held.clone());
    global.on_set(move |group, index, state| {
        let grant = usize::try_from(group).ok().zip(usize::try_from(index).ok()).and_then(|(group, at)| {
            kept.settings.channel_access.grants.borrow().get(group).and_then(|grants| grants.get(at)).copied()
        });
        if let Some(grant) = grant {
            say(&kept, &sent, AccessMessage::Set(grant, choice(state)));
        }
    });
    let (sent, kept) = (send.clone(), held.clone());
    global.on_query_edited(move |text| say(&kept, &sent, AccessMessage::Query(text.to_string())));
}
