//! The menu of a row in a settings tab's own list: a role's of the roles page, or an override's of a channel's
//! Permissions tab.

use super::menu::Opened;
use super::*;
use crate::AccessRowKind as RowKind;

/// A row of a settings list, by what it is.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SettingsRow {
    /// A role of the roles page.
    Role(terms::RoleId),
    /// An override of the open channel's Permissions tab.
    Override(place::Whom),
}

/// A settings row's menu, open.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RowMenu {
    /// The server whose page it is.
    pub place: PlaceId,
    /// The row it was opened on.
    pub row: SettingsRow,
}

/// What an item of a settings row's menu does.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RowPick {
    /// Delete role: the role goes at once, with no question.
    DeleteRole,
    /// Remove role, or Remove user: the override is taken out of the edited set.
    RemoveOverride,
}

/// An item of a settings row's menu, as it is drawn.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RowItem {
    /// What choosing it does.
    pub pick: RowPick,
    /// Its words.
    pub said: Phrase,
    /// It deletes: drawn in the danger colour.
    pub danger: bool,
}

/// A settings row's menu as drawn: where it is open, its title and its items.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RowMenuView {
    /// Where it is open.
    pub menu: RowMenu,
    /// The row's name.
    pub title: String,
    /// Its items, in order; never none.
    pub items: Vec<RowItem>,
}

impl Window {
    /// The settings row's menu open, as drawn; none where its row no longer offers one.
    pub fn row_menu(&self) -> Option<RowMenuView> {
        let Some(Opened::Row(menu)) = self.desk.menu.as_ref() else { return None };
        let place = self.place(menu.place)?;
        let (title, items) = match &menu.row {
            SettingsRow::Role(id) => {
                let row = place.roles()?.rows().into_iter().find(|row| row.id == *id)?;
                let role = place.role_list().role(id)?;
                let offered = role.kind == crate::RoleKind::Made
                    && role.changeable(place.role_place())
                    && place.grants().holds(Grant::ManageRoles);
                (
                    row.name,
                    offered.then_some(RowItem { pick: RowPick::DeleteRole, said: Phrase::DeleteRole, danger: true }),
                )
            }
            SettingsRow::Override(whom) => {
                let row = place.access_rows().into_iter().find(|row| row.whom == *whom)?;
                let said = match row.kind {
                    RowKind::Member => Phrase::RemoveUserOverride,
                    RowKind::Role | RowKind::Everyone => Phrase::RemoveRoleOverride,
                };
                let title = match row.name {
                    crate::channel_settings::Shown::Name(name) => name,
                    crate::channel_settings::Shown::You => String::new(),
                };
                (title, row.removable.then_some(RowItem { pick: RowPick::RemoveOverride, said, danger: true }))
            }
        };
        let items = Vec::from_iter(items);
        (!items.is_empty()).then(|| RowMenuView { menu: menu.clone(), title, items })
    }

    /// A settings row's menu opened by a right press, a long press or the menu key: the row is chosen, as the
    /// editor's, and the menu opens where the row has an item; a row with none is only chosen.
    pub(super) fn open_row_menu(&mut self, id: PlaceId, row: SettingsRow, at: Moment) -> Vec<Ask> {
        let chosen = match &row {
            SettingsRow::Role(role) => place::PageMessage::Roles(crate::RolesMessage::Choose(role.clone())),
            SettingsRow::Override(whom) => place::PageMessage::Access(crate::AccessMessage::Choose(whom.clone())),
        };
        let todo = self.at(id, place::Message::Page(chosen), at);
        self.desk.menu = Some(Opened::Row(RowMenu { place: id, row }));
        self.desk.toast = None;
        if self.row_menu().is_none() {
            self.desk.menu = None;
        }
        todo
    }

    /// An item of a settings row's menu: what the menu no longer offers does nothing.
    pub(super) fn row_pick(&mut self, id: PlaceId, row: SettingsRow, pick: RowPick, at: Moment) -> Vec<Ask> {
        let offered = self.row_menu().is_some_and(|open| {
            open.menu.place == id && open.menu.row == row && open.items.iter().any(|item| item.pick == pick)
        });
        self.desk.menu = None;
        if !offered {
            return Vec::new();
        }
        let message = match (row, pick) {
            (SettingsRow::Role(role), RowPick::DeleteRole) => {
                place::PageMessage::Roles(crate::RolesMessage::Delete(role))
            }
            (SettingsRow::Override(whom), RowPick::RemoveOverride) => {
                place::PageMessage::Access(crate::AccessMessage::Remove(whom))
            }
            (SettingsRow::Role(_), RowPick::RemoveOverride) | (SettingsRow::Override(_), RowPick::DeleteRole) => {
                return Vec::new();
            }
        };
        self.at(id, place::Message::Page(message), at)
    }

    /// The row's menu goes with its row: the page changed, or the row is gone.
    pub(super) fn settle_row_menu(&mut self) {
        if matches!(self.desk.menu, Some(Opened::Row(_))) && self.row_menu().is_none() {
            self.desk.menu = None;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::harness::{
        ADMIN_PLACE, Clock, GENERAL, channel_id, default_role_entry, placed_holding, role_entry, role_id, sends, tell,
        wire as proto_wire,
    };
    use crate::place::{ListKey, Whom};
    use proto::rules::{Grants, Place as RolePlace};
    use std::time::Instant;

    const OWNER: &str = "1";
    const ADMIN: &str = "2";
    const REGULARS: &str = "3";
    const MEMBER: &str = "4";

    fn roles_open() -> (Window, PlaceId, Clock) {
        let clock = Clock(Instant::now());
        let held = Grants::from_words(&["MANAGE_CHANNEL", "MANAGE_ROLES", "CHANNEL_READ"]);
        let (mut window, owls) = placed_holding(&clock, ADMIN_PLACE, held);
        let roles = vec![
            role_entry(OWNER, "Owner", RolePlace::OWNER, &[]),
            role_entry(ADMIN, "Admin", ADMIN_PLACE, &[]),
            role_entry(REGULARS, "Regulars", RolePlace::at(ADMIN_PLACE.position() + 1), &[]),
            default_role_entry(MEMBER, "Member", RolePlace::at(ADMIN_PLACE.position() + 2), &[]),
        ];
        tell(&mut window, &clock, owls, place::Message::Server(place::ServerMessage::RolesListed(Ok(roles))));
        tell(&mut window, &clock, owls, place::Message::Page(place::PageMessage::Settings(crate::Page::Roles)));
        (window, owls, clock)
    }

    fn role_row(id: &str) -> SettingsRow {
        SettingsRow::Role(role_id(id))
    }

    #[test]
    fn a_made_roles_menu_offers_delete_role_and_picking_it_deletes_at_once() {
        let (mut window, owls, clock) = roles_open();
        window.update(Message::RowMenu(owls, role_row(REGULARS)), clock.at());
        let view = window.row_menu().expect("a menu");
        assert_eq!(view.title, "Regulars");
        assert_eq!(view.items, [RowItem { pick: RowPick::DeleteRole, said: Phrase::DeleteRole, danger: true }]);
        let todo = window.update(Message::RowPick(owls, role_row(REGULARS), RowPick::DeleteRole), clock.at());
        assert!(window.row_menu().is_none() && window.dialog().is_none(), "no question is asked");
        let sent = |todo: &[Ask]| {
            todo.iter().any(
                |ask| matches!(ask, Ask::At(_, ask) if sends(ask, proto_wire::DeleteRole { role_id: REGULARS.into() })),
            )
        };
        assert!(sent(&todo), "{todo:?}");
    }

    #[test]
    fn opening_a_roles_menu_chooses_its_row() {
        let (mut window, owls, clock) = roles_open();
        window.update(Message::RowMenu(owls, role_row(REGULARS)), clock.at());
        let chosen = window.open().and_then(Place::roles).and_then(|roles| roles.chosen().map(|role| role.id.clone()));
        assert_eq!(chosen, Some(role_id(REGULARS)));
    }

    #[test]
    fn the_default_role_and_one_above_the_asker_offer_no_menu() {
        let (mut window, owls, clock) = roles_open();
        for locked in [MEMBER, ADMIN, OWNER] {
            window.update(Message::RowMenu(owls, role_row(locked)), clock.at());
            assert!(window.row_menu().is_none(), "{locked}");
            let todo = window.update(Message::RowPick(owls, role_row(locked), RowPick::DeleteRole), clock.at());
            assert!(todo.is_empty(), "{locked}: {todo:?}");
        }
    }

    #[test]
    fn a_menu_closes_when_its_row_goes() {
        let (mut window, owls, clock) = roles_open();
        window.update(Message::RowMenu(owls, role_row(REGULARS)), clock.at());
        let gone = vec![
            role_entry(OWNER, "Owner", RolePlace::OWNER, &[]),
            role_entry(ADMIN, "Admin", ADMIN_PLACE, &[]),
            default_role_entry(MEMBER, "Member", RolePlace::at(ADMIN_PLACE.position() + 2), &[]),
        ];
        tell(&mut window, &clock, owls, place::Message::Server(place::ServerMessage::RolesListed(Ok(gone))));
        assert!(window.row_menu().is_none() && window.menu().is_none() && window.list_menu().is_none());
    }

    fn access_open() -> (Window, PlaceId, Clock) {
        let (mut window, owls, clock) = roles_open();
        let key = ListKey::Channel(channel_id(GENERAL));
        tell(&mut window, &clock, owls, place::Message::Page(place::PageMessage::OpenChannelSettings(key)));
        let page = place::PageMessage::ChannelPage(crate::ChannelPage::Permissions);
        tell(&mut window, &clock, owls, place::Message::Page(page));
        let told = place::ServerMessage::Overwrites { channel: channel_id(GENERAL), listed: Ok(Vec::new()) };
        tell(&mut window, &clock, owls, place::Message::Server(told));
        for whom in [Whom::Role(role_id(REGULARS)), Whom::Member(crate::harness::member("bo"))] {
            tell(
                &mut window,
                &clock,
                owls,
                place::Message::Page(place::PageMessage::Access(crate::AccessMessage::Add(whom))),
            );
        }
        (window, owls, clock)
    }

    #[test]
    fn an_override_row_offers_remove_role_or_remove_user_by_its_kind_and_picking_it_removes_it() {
        let (mut window, owls, clock) = access_open();
        let regulars = Whom::Role(role_id(REGULARS));
        let bo = Whom::Member(crate::harness::member("bo"));
        let said = |window: &mut Window, whom: &Whom| {
            window.update(Message::RowMenu(owls, SettingsRow::Override(whom.clone())), clock.at());
            window.row_menu().map(|view| view.items.iter().map(|item| item.said).collect::<Vec<_>>())
        };
        assert_eq!(said(&mut window, &regulars), Some(vec![Phrase::RemoveRoleOverride]));
        assert_eq!(said(&mut window, &bo), Some(vec![Phrase::RemoveUserOverride]));
        window.update(Message::RowPick(owls, SettingsRow::Override(bo.clone()), RowPick::RemoveOverride), clock.at());
        assert!(window.row_menu().is_none());
        let rows = window.open().map(Place::access_rows).unwrap_or_default();
        assert!(rows.iter().all(|row| row.whom != bo), "removed from the edited set");
        assert!(rows.iter().any(|row| row.whom == regulars));
        assert!(window.unsaved().is_some(), "the bar shows");
    }

    #[test]
    fn the_default_role_override_offers_no_menu() {
        let (mut window, owls, clock) = access_open();
        let everyone = Whom::Role(role_id(MEMBER));
        window.update(Message::RowMenu(owls, SettingsRow::Override(everyone)), clock.at());
        assert!(window.row_menu().is_none());
    }
}
