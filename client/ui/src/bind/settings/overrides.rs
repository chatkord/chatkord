//! A tab's own list in the sidebar's place: the roles, or a channel's overrides, as rows, and what a drag of one carries.

use super::access::Naming;
use super::reorder;
use super::shared::send_page;
use super::{phrase, said};
use crate::bind::Held;
use crate::bind::place_held::rgb;
use crate::{AvatarView, OverrideRowView, OverridesView, Settings};
use screens::channel_window::access::RowKind;
use screens::{Moved, OverrideList, OverrideRow, Overrides, PageMessage, Place, RoleRow, RolesMessage, Window};
use slint::{ComponentHandle, DataTransfer, ModelRc, VecModel};
use std::rc::Rc;
use terms::RoleId;
use words::{Phrase, Text, Words};

/// The rows of the roles list: each role by its colour dot. The default role is the one that is neither locked nor
/// movable: it stands last and is never dragged.
pub(in crate::bind) fn rows(_window: &Window, roles: &[RoleRow]) -> ModelRc<OverrideRowView> {
    let rows = roles.iter().map(|role| OverrideRowView {
        name: said(&role.name),
        colour: role.colour.map(|colour| rgb(screens::colour::rgb(colour))).unwrap_or_default(),
        coloured: role.colour.is_some(),
        locked: role.locked,
        current: role.chosen,
        everyone: !role.movable && !role.locked,
        member: false,
        avatar: AvatarView::default(),
    });
    ModelRc::new(VecModel::from(rows.collect::<Vec<_>>()))
}

/// The rows of a channel's overrides: `@everyone` first, then roles, then members by their picture.
pub(in crate::bind) fn access_rows(
    window: &Window,
    place: &Place,
    held: &Held,
    rows: &[OverrideRow],
) -> ModelRc<OverrideRowView> {
    let naming = Naming::of(place, window.words(), held);
    let made = rows.iter().map(|row| {
        let whom = naming.whom(&row.name, &row.look);
        OverrideRowView {
            name: whom.name,
            colour: whom.colour,
            coloured: whom.coloured,
            locked: row.locked,
            current: row.chosen,
            everyone: row.kind == RowKind::Everyone,
            member: !whom.role,
            avatar: whom.avatar,
        }
    });
    ModelRc::new(VecModel::from(made.collect::<Vec<_>>()))
}

/// What `overrides` says to the sidebar: whether the tab's list stands in its place, the way back to it, and the words.
pub(super) fn view(overrides: Overrides, words: &Words) -> OverridesView {
    let (list, shown) = match overrides {
        Overrides::None => return OverridesView::default(),
        Overrides::Shown(list) => (list, true),
        Overrides::Dismissed(list) => (list, false),
    };
    let access = list == OverrideList::Access;
    let back = match (shown, list) {
        (true, _) => Phrase::BackToSettings,
        (false, OverrideList::Roles) => Phrase::BackToRoles,
        (false, OverrideList::Access) => Phrase::BackToOverrides,
    };
    OverridesView {
        shown,
        dismissed: !shown,
        access,
        back: phrase(words, back),
        heading: phrase(words, if access { Phrase::AccessOverrides } else { Phrase::Roles }),
        action: phrase(words, if access { Phrase::AddOverride } else { Phrase::CreateRole }),
        locked_note: said(words.text(Text::RoleLocked)),
    }
}

/// The overrides' drag callbacks: a row carries its place, and a drop on a row moves it there, above or below that
/// row, where the roles' order lets this account move it.
pub(super) fn wire(ui: &crate::AppWindow, held: &Rc<Held>, send: &crate::Send) {
    let global = ui.global::<Settings<'_>>();
    global.on_override_drag_data(|index| reorder::drag_data(usize::try_from(index).ok()));
    let kept = held.clone();
    global.on_override_may_drop(move |data, index, below| landing(&kept, &data, index, below).is_some());
    let (sent, kept) = (send.clone(), held.clone());
    global.on_override_dropped(move |data, index, below| {
        if let Some(moved) = landing(&kept, &data, index, below) {
            send_page(&kept, &sent, PageMessage::Roles(RolesMessage::Move(moved)));
        }
    });
}

/// Where the row `data` carries would go dropped on the row at `index`, in its lower half when `below`: nowhere when
/// it carries no row, would stay where it stands, or the roles' order keeps it from there.
fn landing(held: &Held, data: &DataTransfer, index: i32, below: bool) -> Option<Moved<RoleId>> {
    let from = *data.user_data()?.downcast::<usize>().ok()?;
    let gap = usize::try_from(index).ok()? + usize::from(below);
    // A drop where the row already stands moves nothing.
    if gap == from || gap == from + 1 {
        return None;
    }
    let to = if gap > from { gap - 1 } else { gap };
    super::roles::allowed(&held.settings.roles, from, to)
}
