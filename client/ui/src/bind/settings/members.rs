//! Server settings › Members: the members or the banned, found by the search, each with what this account may do.

use super::shared::send_page;
use super::{phrase, said};
use crate::bind::Held;
use crate::bind::place_held::{Colouring, palette, person_avatar, rgb};
use crate::{AppWindow, Loads, MemberMenuShows, MemberRowView, MembersSheet, MembersSheetView, MenuChoice, Send};
use screens::{
    Loaded, MemberAction, MemberMenu, MemberTab, MembersMessage, PageMessage, Place, ServerSettings, Window,
    WindowMessage,
};
use slint::{ComponentHandle, ModelRc, VecModel};
use std::cell::RefCell;
use std::rc::Rc;
use terms::MemberId;
use words::{Phrase, Sentence};

/// The page's lists and what pressing their rows asks for.
pub(super) struct Models {
    tabs: Rc<VecModel<MenuChoice>>,
    members: Rc<VecModel<MemberRowView>>,
    ids: RefCell<Vec<MemberId>>,
    unbans: RefCell<Vec<Option<MemberAction>>>,
    choices: Rc<VecModel<MenuChoice>>,
    asks: RefCell<Vec<MemberAction>>,
    open_member: RefCell<Option<MemberId>>,
}

impl Models {
    pub(super) fn new() -> Models {
        Models {
            tabs: Rc::new(VecModel::default()),
            members: Rc::new(VecModel::default()),
            ids: RefCell::new(Vec::new()),
            unbans: RefCell::new(Vec::new()),
            choices: Rc::new(VecModel::default()),
            asks: RefCell::new(Vec::new()),
            open_member: RefCell::new(None),
        }
    }
}

/// The page of `place`, open on `settings`, its search beside the choice of what it lists where `search_beside`.
pub(super) fn view(
    window: &Window,
    place: &Place,
    settings: &ServerSettings,
    search_beside: bool,
    models: &Models,
    held: &Held,
) -> MembersSheetView {
    let words = window.words();
    let all = match settings.members() {
        Loaded::Loading => {
            return MembersSheetView {
                loads: Loads::Loading,
                list_label: phrase(words, Phrase::Members),
                loading: phrase(words, Phrase::LoadingList),
                ..MembersSheetView::default()
            };
        }
        Loaded::Failed(_) => {
            return MembersSheetView {
                loads: Loads::Failed,
                failed: said(words.say(&Sentence::NoAnswer(place.server().shown().to_string()))),
                ..MembersSheetView::default()
            };
        }
        Loaded::Ready(members) => members,
    };
    let finding = settings.finding();
    let (count, banned) = screens::member_counts(all);
    crate::bind::rows(
        &models.tabs,
        [
            MenuChoice {
                label: said(words.say(&Sentence::MembersCount(count))),
                chosen: finding.tab() == MemberTab::Members,
                ..MenuChoice::default()
            },
            MenuChoice {
                label: said(words.say(&Sentence::BannedCount(banned))),
                chosen: finding.tab() == MemberTab::Banned,
                ..MenuChoice::default()
            },
        ],
    );
    let asker = place.role_place();
    let grants = place.grants();
    let list = place.role_list();
    let shown = finding.shown(all);
    let colours = palette(held);
    let rows: Vec<MemberRowView> = shown
        .iter()
        .map(|member| {
            let avatar = person_avatar(
                &member.name,
                Colouring::Called(screens::colour_of(&member.user_id, member.colour)),
                place.picture_of(&member.user_id),
                false,
                &colours,
                &mut held.pictures.borrow_mut(),
            );
            MemberRowView {
                avatar,
                name: said(&member.name),
                caption: said(words.say(&member.caption(list))),
                has_roles: !member.roles(list, asker, grants).is_empty(),
                roles_title: said(words.say(&Sentence::RolesFor(member.name.clone()))),
                has_more: !member.more(asker, grants).is_empty(),
                more_label: said(words.say(&Sentence::MoreFor(member.name.clone()))),
                unban: member
                    .unban(asker, grants)
                    .map(|unban| said(words.say(&unban.said(&member.name))))
                    .unwrap_or_default(),
            }
        })
        .collect();
    crate::bind::rows(&models.members, rows);
    *models.ids.borrow_mut() = shown.iter().map(|member| member.user_id.clone()).collect();
    *models.unbans.borrow_mut() = shown.iter().map(|member| member.unban(asker, grants)).collect();
    let (menu, menu_row) = match finding.menu() {
        Some((who, kind)) => {
            let at = shown.iter().position(|member| member.user_id == *who);
            let shows = match kind {
                MemberMenu::Roles => MemberMenuShows::Roles,
                MemberMenu::More => MemberMenuShows::More,
            };
            at.map_or((MemberMenuShows::None, 0), |at| (shows, i32::try_from(at).unwrap_or(0)))
        }
        None => (MemberMenuShows::None, 0),
    };
    let open =
        finding.menu().and_then(|(who, kind)| shown.iter().find(|member| member.user_id == *who).map(|m| (*m, kind)));
    let mut asks = Vec::new();
    let mut ruled = false;
    let choices: Vec<MenuChoice> = match open {
        Some((member, MemberMenu::Roles)) => member
            .roles(list, asker, grants)
            .into_iter()
            .map(|role| {
                asks.push(role.action());
                MenuChoice {
                    label: said(&role.name),
                    chosen: role.held,
                    boxed: true,
                    dotted: true,
                    coloured: role.colour.is_some(),
                    colour: role.colour.map(|colour| rgb(screens::colour::rgb(colour))).unwrap_or_default(),
                    ..MenuChoice::default()
                }
            })
            .collect(),
        Some((member, MemberMenu::More)) => member
            .more(asker, grants)
            .into_iter()
            .map(|action| {
                let choice = MenuChoice {
                    label: said(words.say(&action.said(&member.name))),
                    danger: action.danger(),
                    rule_before: action.danger() && !std::mem::replace(&mut ruled, true),
                    ..MenuChoice::default()
                };
                asks.push(action);
                choice
            })
            .collect(),
        None => Vec::new(),
    };
    crate::bind::rows(&models.choices, choices);
    *models.asks.borrow_mut() = asks;
    *models.open_member.borrow_mut() = finding.menu().map(|(who, _)| who.clone());
    MembersSheetView {
        loads: Loads::Ready,
        search_beside,
        tabs_label: phrase(words, Phrase::WhoToList),
        tabs: ModelRc::from(models.tabs.clone()),
        search_label: phrase(words, Phrase::SearchMembers),
        search_placeholder: phrase(words, Phrase::SearchByName),
        search: said(finding.query()),
        search_clear: phrase(words, Phrase::ClearSearch),
        list_label: phrase(words, Phrase::Members),
        members: ModelRc::from(models.members.clone()),
        none: said(words.say(&finding.none_said())),
        roles_label: phrase(words, Phrase::Roles),
        menu,
        menu_row,
        menu_choices: ModelRc::from(models.choices.clone()),
        ..MembersSheetView::default()
    }
}

/// The member at `row`.
fn member_at(held: &Held, row: i32) -> Option<MemberId> {
    usize::try_from(row).ok().and_then(|at| held.settings.members.ids.borrow().get(at).cloned())
}

/// The page's callbacks.
pub(super) fn wire(ui: &AppWindow, send: &Send, held: &Rc<Held>) {
    let global = ui.global::<MembersSheet<'_>>();
    let (sent, kept) = (send.clone(), held.clone());
    global.on_tab_picked(move |index| {
        let tab = match index {
            0 => Some(MemberTab::Members),
            1 => Some(MemberTab::Banned),
            _ => None,
        };
        if let Some(tab) = tab {
            send_page(&kept, &sent, PageMessage::Members(MembersMessage::Tab(tab)));
        }
    });
    let (sent, kept) = (send.clone(), held.clone());
    global.on_searched(move |text| {
        send_page(&kept, &sent, PageMessage::Members(MembersMessage::Search(text.to_string())));
    });
    let (sent, kept) = (send.clone(), held.clone());
    global.on_search_cleared(move || send_page(&kept, &sent, PageMessage::Members(MembersMessage::ClearSearch)));
    for kind in [MemberMenu::Roles, MemberMenu::More] {
        let (sent, kept) = (send.clone(), held.clone());
        let pressed = move |row: i32| {
            if let Some(who) = member_at(&kept, row) {
                send_page(&kept, &sent, PageMessage::Members(MembersMessage::Menu(who, kind)));
            }
        };
        match kind {
            MemberMenu::Roles => global.on_roles_pressed(pressed),
            MemberMenu::More => global.on_more_pressed(pressed),
        }
    }
    let (sent, kept) = (send.clone(), held.clone());
    global.on_menu_dismissed(move || send_page(&kept, &sent, PageMessage::Members(MembersMessage::CloseMenu)));
    let (sent, kept) = (send.clone(), held.clone());
    global.on_menu_chose(move |index| {
        let action = usize::try_from(index).ok().and_then(|at| kept.settings.members.asks.borrow().get(at).cloned());
        let who = kept.settings.members.open_member.borrow().clone();
        if let (Some(place), Some(action), Some(who)) = (kept.settings.place.get(), action, who) {
            sent(WindowMessage::Member(place, action, who));
        }
    });
    let (sent, kept) = (send.clone(), held.clone());
    global.on_unban(move |row| {
        let action = usize::try_from(row).ok().and_then(|at| kept.settings.members.unbans.borrow().get(at).cloned());
        if let (Some(place), Some(Some(action)), Some(who)) = (kept.settings.place.get(), action, member_at(&kept, row))
        {
            sent(WindowMessage::Member(place, action, who));
        }
    });
}
