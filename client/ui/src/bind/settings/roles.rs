//! Server settings › Roles: the chosen role's name, colour and permissions; the list of roles is the sidebar's.

use super::overrides;
use super::shared::{self, colour_picker, send_page};
use super::{phrase, said};
use crate::bind::Held;
use crate::{
    AppWindow, Loads, NoteTone, NoteView, RoleEditing, RolesSheet, RolesSheetView, Send, WordGroupView, WordRowView,
};
use proto::rules::Grant;
use screens::frame::{EditorShown, Frame, SettingsShown};
use screens::{
    Loaded, Moved, PageMessage, Place, RoleKind, RoleOrder, RoleProblem, RolesMessage, SettingsRow, Window,
    WindowMessage,
};
use slint::{ComponentHandle, ModelRc, SharedString, VecModel};
use std::cell::RefCell;
use std::rc::Rc;
use terms::RoleId;
use words::{Phrase, Sentence, Text, Words};

/// What pressing a word's switch asks for: the grant and whether the role is to hold it; `None` for a grant this
/// account may not give, whose switch asks for nothing.
type Switch = Option<(Grant, bool)>;

/// The page's lists and what pressing their rows asks for.
pub(super) struct Models {
    ids: RefCell<Vec<RoleId>>,
    /// The order as last shown, which judges what a drag or a key may move.
    order: RefCell<RoleOrder>,
    words: Rc<VecModel<WordGroupView>>,
    /// The words of each group, kept so a group's model is the same between shows.
    group_rows: RefCell<Vec<Rc<VecModel<WordRowView>>>>,
    /// What each switch of each group asks for, by place.
    grants: RefCell<Vec<Vec<Switch>>>,
}

impl Models {
    pub(super) fn new() -> Models {
        Models {
            ids: RefCell::new(Vec::new()),
            order: RefCell::new(RoleOrder::default()),
            words: Rc::new(VecModel::default()),
            group_rows: RefCell::new(Vec::new()),
            grants: RefCell::new(Vec::new()),
        }
    }
}

/// What the heading line adds on the roles page: on a narrow window the way back to the list.
pub(super) fn chrome(window: &Window, place: &Place, frame: &Frame) -> super::shared::Chrome {
    let words = window.words();
    let back = window.editor_shown(frame) == Some(EditorShown::Editor)
        && window.settings_shown(frame) != SettingsShown::Beside;
    if !back {
        return super::shared::Chrome::default();
    }
    let page = WindowMessage::At(place.id(), screens::PlaceMessage::Page(PageMessage::Roles(RolesMessage::Back)));
    super::shared::Chrome { back: Some((phrase(words, Phrase::Roles), page)), ..super::shared::Chrome::default() }
}

fn problem(problem: RoleProblem, name: &str, server: &str, words: &Words) -> SharedString {
    said(match problem {
        RoleProblem::Empty => words.phrase(Phrase::RoleNameRequired).into_owned(),
        RoleProblem::TooLong => words.say(&Sentence::TextTooLong),
        RoleProblem::Characters => words.phrase(Phrase::PlainTextOnly).into_owned(),
        RoleProblem::Full => words.say(&Sentence::TooManyRoles),
        RoleProblem::NotAllowed => words.say(&Sentence::CantChangeRole(name.to_owned())),
        RoleProblem::TooManyTries => words.phrase(Phrase::TooManyTries).into_owned(),
        RoleProblem::NoAnswer => words.say(&Sentence::NoAnswer(server.to_owned())),
    })
}

/// The page of `place`.
pub(super) fn view(window: &Window, place: &Place, frame: &Frame, models: &Models) -> RolesSheetView {
    let words = window.words();
    let Some(roles) = place.roles() else { return RolesSheetView::default() };
    match roles.listed() {
        Loaded::Loading => return RolesSheetView { loads: Loads::Loading, ..RolesSheetView::default() },
        Loaded::Failed(_) => {
            return RolesSheetView {
                loads: Loads::Failed,
                failed: said(words.say(&Sentence::NoAnswer(place.server().shown().to_string()))),
                ..RolesSheetView::default()
            };
        }
        Loaded::Ready(_) => {}
    }
    let rows = roles.rows();
    *models.ids.borrow_mut() = rows.iter().map(|row| row.id.clone()).collect();
    *models.order.borrow_mut() = roles.order();
    let narrow = window.settings_shown(frame) != SettingsShown::Beside;
    let shown = window.editor_shown(frame);
    let mut view = RolesSheetView {
        loads: Loads::Ready,
        rows: overrides::rows(window, &rows),
        words: ModelRc::from(models.words.clone()),
        list: shown == Some(EditorShown::List),
        list_heading: phrase(words, Phrase::Roles),
        list_action: phrase(words, Phrase::CreateRole),
        locked_note: said(words.text(Text::RoleLocked)),
        narrow,
        back: if narrow { phrase(words, Phrase::BackToRoles) } else { SharedString::default() },
        ..RolesSheetView::default()
    };
    let Some(editor) = roles.editor(words).filter(|_| shown == Some(EditorShown::Editor)) else {
        models.grants.borrow_mut().clear();
        crate::bind::rows(&models.words, std::iter::empty());
        return view;
    };
    let row = rows.iter().find(|row| row.id == editor.role);
    view.title = said(words.say(&Sentence::EditRole(editor.name.to_string())));
    view.note = phrase(words, Phrase::RoleEditorNote);
    let role_name = row.map(|row| row.name.clone()).unwrap_or_default();
    if editor.locked {
        view.editing = RoleEditing::Locked;
        view.locked = match editor.kind {
            RoleKind::Owner => said(words.text(Text::OwnerRoleBody)),
            RoleKind::Made | RoleKind::Default => said(words.text(Text::RoleAboveYours)),
        };
        models.grants.borrow_mut().clear();
        crate::bind::rows(&models.words, std::iter::empty());
        return view;
    }
    view.editing = RoleEditing::Open;
    if editor.kind == RoleKind::Default {
        view.default_note = phrase(words, Phrase::DefaultRoleBody);
    }
    view.display_heading = phrase(words, Phrase::DisplayHeading);
    view.name_label = phrase(words, Phrase::RoleName);
    view.name = said(editor.name);
    view.name_invalid = editor.name_problem.is_some();
    view.name_note = editor
        .name_problem
        .map(|found| NoteView {
            tone: NoteTone::Refusal,
            said: problem(found, &role_name, place.server().shown(), words),
        })
        .unwrap_or_default();
    view.colour_label = phrase(words, Phrase::RoleColor);
    view.colour_note = said(words.text(Text::RoleColorNote));
    let mut picker = colour_picker(phrase(words, Phrase::RoleColor), SharedString::default(), editor.picker, words);
    picker.written = said(editor.colour_typed);
    picker.hex = said(editor.colour_typed);
    picker.hex_invalid = editor.colour_refused;
    picker.hex_hint = said(words.text(Text::ColorInvalid));
    view.colour = picker;
    view.clear = phrase(words, Phrase::ClearPermissions);
    view.clear_note = said(words.text(Text::ClearPermissionsNote));
    view.permissions_heading = phrase(words, Phrase::Permissions);
    view.search_label = phrase(words, Phrase::SearchPermissions);
    view.search_clear = phrase(words, Phrase::ClearSearch);
    view.query = said(editor.query);
    if !place.grants().holds_all(proto::rules::Grants::every()) {
        view.only_held = phrase(words, Phrase::GiveOnlyHeld);
    }
    let mut groups = Vec::new();
    let mut asks = Vec::new();
    let mut kept = models.group_rows.borrow_mut();
    for (at, group) in editor.groups.iter().enumerate() {
        let mut shown = Vec::new();
        let mut asked = Vec::new();
        for word in &group.rows {
            let (name, line) = screens::grant_words(word.grant);
            shown.push(WordRowView {
                label: phrase(words, name),
                note: said(words.text(line)),
                on: word.on,
                enabled: word.enabled,
                why: word.why.map(|why| said(words.text(why))).unwrap_or_default(),
            });
            asked.push(word.enabled.then_some((word.grant, !word.on)));
        }
        if kept.len() <= at {
            kept.push(Rc::new(VecModel::default()));
        }
        crate::bind::rows(&kept[at], shown);
        groups.push(WordGroupView { heading: phrase(words, group.heading), words: ModelRc::from(kept[at].clone()) });
        asks.push(asked);
    }
    drop(kept);
    crate::bind::rows(&models.words, groups);
    *models.grants.borrow_mut() = asks;
    if editor.deletable {
        view.delete = phrase(words, Phrase::DeleteRole);
    }
    if editor.none_found {
        view.none_found = phrase(words, Phrase::NoPermissionsFound);
    }
    view
}

/// The move of the role at `from` to the place `to`, where the order as last shown lets this account make it.
pub(super) fn allowed(models: &Models, from: usize, to: usize) -> Option<Moved<RoleId>> {
    let ids = models.ids.borrow();
    let key = ids.get(from)?.clone();
    // Dropped further down, a role sits after the one it lands on; further up, before it.
    let before = if from < to { ids.get(to + 1) } else { ids.get(to) }.cloned();
    Some(Moved { key, before }).filter(|moved| models.order.borrow().may(moved))
}

/// The page's callbacks.
pub(super) fn wire(ui: &AppWindow, send: &Send, held: &Rc<Held>) {
    let global = ui.global::<RolesSheet<'_>>();
    let (sent, kept) = (send.clone(), held.clone());
    global.on_choose(move |index| {
        let id = usize::try_from(index).ok().and_then(|at| kept.settings.roles.ids.borrow().get(at).cloned());
        if let Some(id) = id {
            send_page(&kept, &sent, PageMessage::Roles(RolesMessage::Choose(id)));
        }
    });
    let (sent, kept) = (send.clone(), held.clone());
    global.on_row_menu(move |index| {
        let id = usize::try_from(index).ok().and_then(|at| kept.settings.roles.ids.borrow().get(at).cloned());
        if let (Some(place), Some(id)) = (kept.settings.place.get(), id) {
            sent(WindowMessage::RowMenu(place, SettingsRow::Role(id)));
        }
    });
    let (sent, kept) = (send.clone(), held.clone());
    global.on_create(move || {
        if let Some(id) = kept.settings.place.get() {
            sent(WindowMessage::CreateRole(id));
        }
    });
    let (sent, kept) = (send.clone(), held.clone());
    global.on_moved(move |from, to| {
        let at = |index: i32| usize::try_from(index).ok();
        let (Some(from), Some(to)) = (at(from), at(to)) else { return };
        if let Some(moved) = allowed(&kept.settings.roles, from, to) {
            send_page(&kept, &sent, PageMessage::Roles(RolesMessage::Move(moved)));
        }
    });
    let (sent, kept) = (send.clone(), held.clone());
    global.on_name_edited(move |text| {
        send_page(&kept, &sent, PageMessage::Roles(RolesMessage::Name(text.to_string())));
    });
    let (sent, kept) = (send.clone(), held.clone());
    global.on_colour(move |act, x, y, text| match shared::pick(act, x, y, &text) {
        screens::colour::Message::Typed(text) => {
            send_page(&kept, &sent, PageMessage::Roles(RolesMessage::ColourTyped(text)));
        }
        other => send_page(&kept, &sent, PageMessage::Roles(RolesMessage::ColourPicker(other))),
    });
    let (sent, kept) = (send.clone(), held.clone());
    global.on_word_toggled(move |group, index| {
        let asked = usize::try_from(group).ok().zip(usize::try_from(index).ok()).and_then(|(group, at)| {
            kept.settings.roles.grants.borrow().get(group).and_then(|asks| asks.get(at)).copied()
        });
        if let Some(Some((grant, on))) = asked {
            send_page(&kept, &sent, PageMessage::Roles(RolesMessage::Word(grant, on)));
        }
    });
    let (sent, kept) = (send.clone(), held.clone());
    global.on_cleared(move || send_page(&kept, &sent, PageMessage::Roles(RolesMessage::Clear)));
    let (sent, kept) = (send.clone(), held.clone());
    global.on_query_edited(move |text| {
        send_page(&kept, &sent, PageMessage::Roles(RolesMessage::Query(text.to_string())))
    });
    let (sent, kept) = (send.clone(), held.clone());
    global.on_back(move || send_page(&kept, &sent, PageMessage::Roles(RolesMessage::Back)));
    let (sent, kept) = (send.clone(), held.clone());
    global.on_delete(move || {
        if let Some(id) = kept.settings.place.get() {
            sent(WindowMessage::DeleteRole(id));
        }
    });
}
