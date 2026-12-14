//! Who sees a channel and who writes in it, as the channel settings and the create dialog both draw it: the names of
//! roles and members, an access's card and the one menu that adds to it.

use super::{phrase, said};
use crate::bind::Held;
use crate::bind::place_held::{Colouring, palette, person_avatar};
use crate::{AccessCardView, AddMenuView, ListedWhomView, PickKey, WhomView};
use design::Palette;
use screens::channel_settings::{AccessView, AddMenu, Look, Removal, Shown, Switch};
use screens::picker::Move;
use screens::{Access, Place, Whom};
use slint::{ModelRc, SharedString, VecModel};
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use words::{Phrase, Sentence, Words};

/// What the lists of an access and its add menu hold between shows, and what pressing their rows asks for.
pub(in crate::bind) struct Lists {
    /// The rows of the two accesses, who sees it and who writes in it.
    pub(in crate::bind) sight: Rc<VecModel<ListedWhomView>>,
    pub(in crate::bind) writing: Rc<VecModel<ListedWhomView>>,
    /// Whom each of those rows is, the two accesses in that order.
    pub(in crate::bind) listed: RefCell<[Vec<Whom>; 2]>,
    /// The roles and members the open add menu offers, and whom each is.
    roles: Rc<VecModel<WhomView>>,
    members: Rc<VecModel<WhomView>>,
    offered: RefCell<(Vec<Whom>, Vec<Whom>)>,
    /// Whom Enter picks: the option the keys have reached.
    active: RefCell<Option<Whom>>,
    /// How many options the open add menu offers, which a key moving the active one says.
    rows: Cell<usize>,
}

impl Lists {
    /// Nothing listed or offered.
    pub(in crate::bind) fn new() -> Lists {
        Lists {
            sight: Rc::new(VecModel::default()),
            writing: Rc::new(VecModel::default()),
            listed: RefCell::new([Vec::new(), Vec::new()]),
            roles: Rc::new(VecModel::default()),
            members: Rc::new(VecModel::default()),
            offered: RefCell::new((Vec::new(), Vec::new())),
            active: RefCell::new(None),
            rows: Cell::new(0),
        }
    }

    /// The menu as it stands while none is open: its models, empty of offers.
    pub(in crate::bind) fn closed(&self, words: &Words) -> AddMenuView {
        AddMenuView {
            button: phrase(words, Phrase::AddRoleOrMember),
            title: phrase(words, Phrase::AddToChannel),
            roles: ModelRc::from(self.roles.clone()),
            members: ModelRc::from(self.members.clone()),
            ..AddMenuView::default()
        }
    }

    /// Whom the offer at `index` of the roles (`role`) or the members is.
    pub(in crate::bind) fn offer(&self, role: bool, index: i32) -> Option<Whom> {
        let offered = self.offered.borrow();
        let list = if role { &offered.0 } else { &offered.1 };
        usize::try_from(index).ok().and_then(|at| list.get(at).cloned())
    }

    /// How many options the open add menu offers.
    pub(in crate::bind) fn rows(&self) -> usize {
        self.rows.get()
    }

    /// Whom Enter picks in the open add menu.
    pub(in crate::bind) fn active(&self) -> Option<Whom> {
        self.active.borrow().clone()
    }

    /// Whom the row at `index` of the access (`writing`, else who sees it) lists.
    pub(in crate::bind) fn row(&self, writing: bool, index: i32) -> Option<Whom> {
        let listed = self.listed.borrow();
        usize::try_from(index).ok().and_then(|at| listed[usize::from(writing)].get(at).cloned())
    }
}

/// What the lists call a role or member: "You", or the name.
pub(in crate::bind) fn name_of(shown: &Shown, words: &Words) -> String {
    match shown {
        Shown::You => words.phrase(Phrase::YouListed).into_owned(),
        Shown::Name(name) => name.clone(),
    }
}

/// How the lists name and draw roles and members for the account at `place`.
pub(in crate::bind) struct Naming<'a> {
    pub(in crate::bind) words: &'a Words,
    palette: Rc<Palette>,
    held: &'a Held,
    own: String,
}

impl<'a> Naming<'a> {
    pub(in crate::bind) fn of(place: &'a Place, words: &'a Words, held: &'a Held) -> Naming<'a> {
        let own =
            place.me().and_then(|me| place.name_of(me)).unwrap_or_else(|| words.phrase(Phrase::YouListed).into_owned());
        Naming { words, palette: palette(held), held, own }
    }

    /// Who a sentence names: this account by the name others see it by.
    pub(in crate::bind) fn called(&self, shown: &Shown) -> String {
        match shown {
            Shown::You => self.own.clone(),
            Shown::Name(name) => name.clone(),
        }
    }

    pub(in crate::bind) fn whom(&self, shown: &Shown, look: &Look) -> WhomView {
        let name = said(name_of(shown, self.words));
        match look {
            Look::Role(colour) => WhomView {
                name,
                role: true,
                coloured: colour.is_some(),
                colour: colour
                    .map(|colour| crate::bind::place_held::rgb(screens::colour::rgb(colour)))
                    .unwrap_or_default(),
                avatar: crate::AvatarView::default(),
            },
            Look::Person(colour, picture) => WhomView {
                name,
                role: false,
                coloured: false,
                colour: slint::Color::default(),
                avatar: person_avatar(
                    &self.called(shown),
                    Colouring::Called(*colour),
                    *picture,
                    false,
                    &self.palette,
                    &mut self.held.pictures.borrow_mut(),
                ),
            },
        }
    }
}

/// An access of the channel as its card shows it, and whom it lists.
pub(in crate::bind) fn access_card(
    access: &AccessView,
    naming: &Naming<'_>,
    listed: &Rc<VecModel<ListedWhomView>>,
) -> (AccessCardView, Vec<Whom>) {
    let words = naming.words;
    let (name, line, caption) = match access.access {
        Access::Private => (Phrase::PrivateChannel, Phrase::PrivateChannelLine, Phrase::WhoCanSee),
        Access::ReadOnly => (Phrase::ReadOnly, Phrase::ReadOnlyLine, Phrase::WhoCanWrite),
    };
    crate::bind::rows(
        listed,
        access.listed.iter().map(|row| ListedWhomView {
            whom: naming.whom(&row.name, &row.look),
            remove: match row.removal {
                Removal::Offered | Removal::LocksOut => {
                    said(words.say(&Sentence::RemoveTarget(name_of(&row.name, words))))
                }
                Removal::Fixed => SharedString::default(),
            },
            why: if row.removal == Removal::LocksOut {
                phrase(words, Phrase::WouldNotSee)
            } else {
                SharedString::default()
            },
        }),
    );
    let card = AccessCardView {
        label: phrase(words, name),
        note: phrase(words, line),
        on: access.on == Switch::On,
        caption: phrase(words, caption),
        listed: ModelRc::from(listed.clone()),
    };
    (card, access.listed.iter().map(|row| row.whom.clone()).collect())
}

/// The move of the active option a key of the search field asks; none for Enter, which picks it.
pub(in crate::bind) fn walk(key: PickKey) -> Option<Move> {
    match key {
        PickKey::Next => Some(Move::Next),
        PickKey::Previous => Some(Move::Previous),
        PickKey::First => Some(Move::First),
        PickKey::Last => Some(Move::Last),
        PickKey::PageNext => Some(Move::PageNext),
        PickKey::PagePrevious => Some(Move::PagePrevious),
        PickKey::Enter => None,
    }
}

/// The one add menu `menu` is, said for the button `button`.
pub(in crate::bind) fn add_menu(
    menu: &AddMenu,
    button: Phrase,
    query: &str,
    naming: &Naming<'_>,
    lists: &Lists,
) -> AddMenuView {
    let words = naming.words;
    crate::bind::rows(&lists.roles, menu.roles.iter().map(|offer| naming.whom(&offer.name, &offer.look)));
    crate::bind::rows(&lists.members, menu.members.iter().map(|offer| naming.whom(&offer.name, &offer.look)));
    *lists.offered.borrow_mut() = (
        menu.roles.iter().map(|offer| offer.whom.clone()).collect(),
        menu.members.iter().map(|offer| offer.whom.clone()).collect(),
    );
    let reached = menu.active.and_then(|at| menu.offer(at));
    *lists.active.borrow_mut() = reached.map(|offer| offer.whom.clone());
    lists.rows.set(menu.rows());
    AddMenuView {
        has_active: menu.active.is_some(),
        active: menu.active.and_then(|at| i32::try_from(at).ok()).unwrap_or_default(),
        active_option: reached.map(|offer| said(name_of(&offer.name, words))).unwrap_or_default(),
        button: phrase(words, button),
        title: phrase(words, Phrase::AddToChannel),
        roles: ModelRc::from(lists.roles.clone()),
        members: ModelRc::from(lists.members.clone()),
        roles_heading: phrase(words, Phrase::Roles),
        members_heading: phrase(words, Phrase::Members),
        find: phrase(words, Phrase::FindAMember),
        query: said(query),
        clear: phrase(words, Phrase::ClearSearch),
        none: menu.none.as_ref().map(|none| said(words.say(none))).unwrap_or_default(),
    }
}
