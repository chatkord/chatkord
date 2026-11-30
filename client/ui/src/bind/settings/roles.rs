//! Server settings › Roles: the roles in their order beside the chosen role's name, colour and words.

use super::reorder;
use super::shared::{self, Action, Chrome, colour_picker, send_page};
use super::{phrase, said};
use crate::bind::Held;
use crate::bind::place_held::rgb;
use crate::{
    AppWindow, Loads, RoleEditing, RoleMark, RoleRowView, RolesLayout, RolesSheet, RolesSheetView, Send, WordGroupView,
    WordRowView,
};
use proto::rules::Grant;
use screens::frame::{Frame, RolesShown};
use screens::{
    FieldSaid, Loaded, Moved, NameFieldMessage, PageMessage, Place, RoleKind, RoleList, RolesMessage, Window,
    WindowMessage,
};
use slint::{ComponentHandle, ModelRc, SharedString, VecModel};
use std::cell::RefCell;
use std::rc::Rc;
use terms::RoleId;
use words::{Phrase, Sentence, Text};

/// What pressing a word's switch asks for: the grant and whether the role is to hold it; `None` for a grant this
/// account may not give, whose switch asks for nothing.
type Switch = Option<(Grant, bool)>;

/// The page's lists and what pressing their rows asks for.
pub(super) struct Models {
    roles: Rc<VecModel<RoleRowView>>,
    ids: RefCell<Vec<RoleId>>,
    /// The list and this account's place, which say where a role may go.
    order: RefCell<Option<(RoleList, proto::rules::Place)>>,
    words: Rc<VecModel<WordGroupView>>,
    /// The words of each group, kept so a group's model is the same between shows.
    group_rows: RefCell<Vec<Rc<VecModel<WordRowView>>>>,
    /// What each switch of each group asks for, by place.
    grants: RefCell<Vec<Vec<Switch>>>,
}

impl Models {
    pub(super) fn new() -> Models {
        Models {
            roles: Rc::new(VecModel::default()),
            ids: RefCell::new(Vec::new()),
            order: RefCell::new(None),
            words: Rc::new(VecModel::default()),
            group_rows: RefCell::new(Vec::new()),
            grants: RefCell::new(Vec::new()),
        }
    }
}

/// What the heading line adds on the roles page.
pub(super) fn chrome(window: &Window, place: &Place, frame: &Frame) -> Chrome {
    let words = window.words();
    let Some(shown) = window.roles_shown(frame) else { return Chrome::default() };
    let page =
        |message: RolesMessage| WindowMessage::At(place.id(), screens::PlaceMessage::Page(PageMessage::Roles(message)));
    match shown {
        RolesShown::Role => {
            Chrome { back: Some((phrase(words, Phrase::Roles), page(RolesMessage::Back))), ..Chrome::default() }
        }
        RolesShown::Beside | RolesShown::List => Chrome {
            action: Some(Action::of(phrase(words, Phrase::CreateRole), WindowMessage::CreateRole(place.id()))),
            description: said(format!("{} {}", words.phrase(Phrase::RolesHint), words.phrase(Phrase::RolesHintMove))),
            ..Chrome::default()
        },
    }
}

/// The page of `place`.
pub(super) fn view(window: &Window, place: &Place, frame: &Frame, models: &Models) -> RolesSheetView {
    let words = window.words();
    let Some(roles) = place.roles() else { return RolesSheetView::default() };
    let shown = window.roles_shown(frame).unwrap_or(RolesShown::Beside);
    let layout = match shown {
        RolesShown::Beside => RolesLayout::Beside,
        RolesShown::List => RolesLayout::List,
        RolesShown::Role => RolesLayout::Role,
    };
    let list = match roles.listed() {
        Loaded::Loading => return RolesSheetView { loads: Loads::Loading, ..RolesSheetView::default() },
        Loaded::Failed(_) => {
            return RolesSheetView {
                loads: Loads::Failed,
                failed: said(words.say(&Sentence::NoAnswer(place.server().shown().to_string()))),
                ..RolesSheetView::default()
            };
        }
        Loaded::Ready(list) => list,
    };
    let asker = place.role_place();
    let chosen = roles.chosen().map(|role| &role.id);
    crate::bind::rows(
        &models.roles,
        list.iter().map(|role| RoleRowView {
            name: said(&role.name),
            note: match role.kind {
                RoleKind::Owner => phrase(words, Phrase::ServerOwner),
                RoleKind::Default => phrase(words, Phrase::Everyone),
                RoleKind::Made => SharedString::default(),
            },
            coloured: role.colour.is_some(),
            colour: role.colour.map(|colour| rgb(screens::colour::rgb(colour))).unwrap_or_default(),
            mark: if role.movable(asker) {
                RoleMark::Grip
            } else if role.changeable(asker) {
                RoleMark::None
            } else {
                RoleMark::Lock
            },
            chosen: chosen == Some(&role.id),
        }),
    );
    *models.ids.borrow_mut() = list.iter().map(|role| role.id.clone()).collect();
    let mut order = models.order.borrow_mut();
    if order.as_ref().is_none_or(|(kept, at)| kept != roles.list() || *at != asker) {
        *order = Some((roles.list().clone(), asker));
    }
    drop(order);
    let mut view = RolesSheetView {
        loads: Loads::Ready,
        layout,
        list_label: phrase(words, Phrase::RolesHighestFirst),
        roles: ModelRc::from(models.roles.clone()),
        words: ModelRc::from(models.words.clone()),
        ..RolesSheetView::default()
    };
    let Some(role) = roles.chosen() else {
        models.grants.borrow_mut().clear();
        crate::bind::rows(&models.words, std::iter::empty());
        return view;
    };
    view.title = said(&role.name);
    view.title_coloured = role.colour.is_some();
    view.title_colour = role.colour.map(|colour| rgb(screens::colour::rgb(colour))).unwrap_or_default();
    let Some(editor) = roles.editor().filter(|_| role.changeable(asker)) else {
        view.editing = RoleEditing::Locked;
        view.locked = match role.kind {
            RoleKind::Owner => said(words.text(Text::OwnerRoleBody)),
            RoleKind::Made | RoleKind::Default => said(words.say(&Sentence::RoleLocked(role.name.clone()))),
        };
        models.grants.borrow_mut().clear();
        crate::bind::rows(&models.words, std::iter::empty());
        return view;
    };
    view.editing = RoleEditing::Open;
    if role.kind == RoleKind::Default {
        view.default_note = phrase(words, Phrase::DefaultRoleBody);
    }
    let note = editor.name().note().said(place.server().shown());
    view.name_label = phrase(words, Phrase::RoleName);
    view.name = said(editor.name().typed());
    view.name_invalid = note.as_ref().is_some_and(FieldSaid::refuses);
    view.name_note = crate::bind::said::note(note.as_ref(), words);
    view.colour = colour_picker(
        phrase(words, Phrase::ColourLabel),
        phrase(words, Phrase::RoleColourHelp),
        editor.colour(),
        words,
    );
    let grants = place.grants();
    if !grants.holds_all(proto::rules::Grants::every()) {
        view.only_held = phrase(words, Phrase::GiveOnlyHeld);
    }
    let mut groups = Vec::new();
    let mut asks = Vec::new();
    let mut kept = models.group_rows.borrow_mut();
    for (at, (heading, group)) in screens::WORD_GROUPS.iter().enumerate() {
        let mut rows = Vec::new();
        let mut asked = Vec::new();
        for grant in *group {
            let (name, line) = screens::grant_words(*grant);
            let on = role.grants.holds(*grant);
            let may = grants.holds(*grant);
            rows.push(WordRowView { label: phrase(words, name), note: phrase(words, line), on, enabled: may });
            asked.push(may.then_some((*grant, !on)));
        }
        if kept.len() <= at {
            kept.push(Rc::new(VecModel::default()));
        }
        crate::bind::rows(&kept[at], rows);
        groups.push(WordGroupView { heading: phrase(words, *heading), words: ModelRc::from(kept[at].clone()) });
        asks.push(asked);
    }
    drop(kept);
    crate::bind::rows(&models.words, groups);
    *models.grants.borrow_mut() = asks;
    if role.movable(asker) {
        view.delete = phrase(words, Phrase::DeleteRole);
        view.delete_action = phrase(words, Phrase::Delete);
    }
    view
}

/// `moved`, where the list as last shown lets this account make it.
fn allowed(models: &Models, moved: Option<Moved<RoleId>>) -> Option<Moved<RoleId>> {
    let order = models.order.borrow();
    let (list, asker) = order.as_ref()?;
    moved.filter(|moved| list.may_move(moved, *asker))
}

/// The page's callbacks.
pub(super) fn wire(ui: &AppWindow, send: &Send, held: &Rc<Held>) {
    let global = ui.global::<RolesSheet<'_>>();
    let (sent, kept) = (send.clone(), held.clone());
    global.on_chose(move |index| {
        let id = usize::try_from(index).ok().and_then(|at| kept.settings.roles.ids.borrow().get(at).cloned());
        if let Some(id) = id {
            send_page(&kept, &sent, PageMessage::Roles(RolesMessage::Choose(id)));
        }
    });
    let (sent, kept) = (send.clone(), held.clone());
    global.on_moved(move |from, to| {
        let ids = kept.settings.roles.ids.borrow();
        let at = |index: i32| usize::try_from(index).ok();
        let (Some(from), Some(to)) = (at(from), at(to)) else { return };
        let Some(key) = ids.get(from).cloned() else { return };
        // Dropped further down, a role sits after the one it lands on; further up, before it.
        let before = if from < to { ids.get(to + 1) } else { ids.get(to) }.cloned();
        drop(ids);
        if let Some(moved) = allowed(&kept.settings.roles, Some(Moved { key, before })) {
            send_page(&kept, &sent, PageMessage::Roles(RolesMessage::Move(moved)));
        }
    });
    let kept = held.clone();
    global.on_drag_data(move |index| reorder::drag_data(&kept.settings.roles.ids.borrow(), index));
    let kept = held.clone();
    global.on_may_drop(move |data, index, below| {
        let roles = &kept.settings.roles;
        allowed(roles, reorder::dropped(&roles.ids.borrow(), &data, index, below)).is_some()
    });
    let (sent, kept) = (send.clone(), held.clone());
    global.on_dropped(move |data, index, below| {
        let roles = &kept.settings.roles;
        let moved = allowed(roles, reorder::dropped(&roles.ids.borrow(), &data, index, below));
        if let Some(moved) = moved {
            send_page(&kept, &sent, PageMessage::Roles(RolesMessage::Move(moved)));
        }
    });
    let (sent, kept) = (send.clone(), held.clone());
    global.on_name_edited(move |text| {
        let typed = NameFieldMessage::Typed(text.to_string());
        send_page(&kept, &sent, PageMessage::Roles(RolesMessage::Name(typed)));
    });
    let (sent, kept) = (send.clone(), held.clone());
    global.on_name_saved(move || {
        send_page(&kept, &sent, PageMessage::Roles(RolesMessage::Name(NameFieldMessage::Save)));
    });
    let (sent, kept) = (send.clone(), held.clone());
    global.on_name_left(move || send_page(&kept, &sent, PageMessage::Roles(RolesMessage::NameLeft)));
    let (sent, kept) = (send.clone(), held.clone());
    global.on_colour(move |act, x, y, text| {
        send_page(&kept, &sent, PageMessage::Roles(RolesMessage::Colour(shared::pick(act, x, y, &text))));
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
    global.on_delete(move || {
        if let Some(id) = kept.settings.place.get() {
            sent(WindowMessage::DeleteRole(id));
        }
    });
}
